//! Conservative final-text cleanup; never used for live hypotheses or audio.
//!
//! Repair lexicons/structure adapted from Mend (MIT, Oscar Dalton, 2026).
//! See THIRD_PARTY_NOTICES.md and docs/CLEANUP.md for provenance and limits.
use super::text::{normalize_transcription_output, remove_filler_words, OutputLanguageEvidence};
use once_cell::sync::Lazy;
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant};

const MAX_BYTES: usize = 32 * 1024;
// First use compiles the filler regexes (~15 ms measured); 5 ms made the
// first dictations silently skip cleanup. Still imperceptible at paste time.
const BUDGET: Duration = Duration::from_millis(50);

// Mend's SWAP_GROUPS (injector.py): only replace comparable, explicitly
// corrected values. Unlike a generative polisher, output is an input subsequence.
const SWAP_GROUPS: &[&[&str]] = &[
    &[
        "john", "sarah", "michael", "emily", "david", "rachel", "daniel", "laura", "kevin", "anna",
        "peter", "maria", "tom", "julia", "chris", "nina", "omar", "priya", "hannah", "marcus",
    ],
    &[
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ],
    &[
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ],
    &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "twenty", "thirty", "fifty",
    ],
    &["first", "second", "third", "fourth", "fifth"],
    &[
        "red", "blue", "green", "black", "white", "yellow", "purple", "orange", "grey",
    ],
    &[
        "office",
        "kitchen",
        "garage",
        "basement",
        "hallway",
        "lobby",
        "warehouse",
        "studio",
    ],
    &[
        "report", "invoice", "contract", "summary", "proposal", "agenda", "memo", "draft",
    ],
    &["morning", "afternoon", "evening", "tonight", "tomorrow"],
    &["north", "south", "east", "west"],
];

fn key(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_ascii_lowercase()
}

fn numeric(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_digit())
        && word
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ':'))
}

fn numberlike(word: &str) -> bool {
    numeric(word)
        || SWAP_GROUPS[3].contains(&word)
        || matches!(word, "hundred" | "thousand" | "million" | "billion")
}

fn same_group(left: &str, right: &str) -> bool {
    SWAP_GROUPS
        .iter()
        .any(|group| group.contains(&left) && group.contains(&right))
        || (numberlike(left) && numberlike(right))
}

fn protected(text: &str) -> bool {
    text.contains([
        '`', '"', '“', '”', '‘', '’', '=', '{', '}', '[', ']', '(', ')', '_', '\\', '/', '@', '\n',
        '\r',
    ]) || text.contains("://")
        || text.split_whitespace().any(|word| {
            if word.starts_with('\'') || word.ends_with('\'') {
                return true;
            }
            // Preserve domains, qualified identifiers, decimals and
            // hyphenated words before a filler can match a component.
            let mut chars = word.chars().peekable();
            let mut previous: Option<char> = None;
            while let Some(c) = chars.next() {
                if matches!(c, '.' | '-')
                    && previous.is_some_and(char::is_alphanumeric)
                    && chars.peek().is_some_and(|next| next.is_alphanumeric())
                {
                    return true;
                }
                previous = Some(c);
            }
            false
        })
}

struct CleanupJob {
    text: String,
    language: OutputLanguageEvidence,
    custom_fillers: Option<Vec<String>>,
    submitted: Instant,
    reply: SyncSender<String>,
}

// One reusable worker and one queued request maximum. A slow rule/compiler
// cannot block ASR finalization or accumulate threads behind later dictations.
static WORKER: Lazy<Option<SyncSender<CleanupJob>>> = Lazy::new(|| {
    let (sender, receiver) = mpsc::sync_channel::<CleanupJob>(1);
    std::thread::Builder::new()
        .name("offline-cleanup".into())
        .spawn(move || {
            while let Ok(job) = receiver.recv() {
                let remaining = BUDGET.saturating_sub(job.submitted.elapsed());
                if remaining.is_zero() {
                    continue;
                }
                let cleaned = clean_with_budget(
                    &job.text,
                    &job.language,
                    &job.custom_fillers,
                    true,
                    remaining,
                );
                let _ = job.reply.try_send(cleaned);
            }
        })
        .ok()
        .map(|_| sender)
});

/// Preserve the raw input on panic, budget exhaustion or oversized input.
/// Bounded local work runs on one reusable worker, never on audio delivery.
/// The caller waits at most the remaining budget; busy queues fail open.
pub fn clean_final_text(
    text: &str,
    language: &OutputLanguageEvidence,
    custom_fillers: &Option<Vec<String>>,
    enabled: bool,
) -> String {
    if text.len() > MAX_BYTES || protected(text) {
        return text.to_string();
    }
    if !enabled {
        return normalize_transcription_output(text);
    }
    // Bound copying/compiling user overrides as well as built-in input.
    if custom_fillers
        .as_ref()
        .is_some_and(|words| words.len() > 32 || words.iter().any(|w| w.len() > 128))
    {
        return text.to_string();
    }
    let submitted = Instant::now();
    let Some(worker) = WORKER.as_ref() else {
        return text.to_string();
    };
    submit_cleanup(text, language, custom_fillers, submitted, worker)
}

fn submit_cleanup(
    text: &str,
    language: &OutputLanguageEvidence,
    custom_fillers: &Option<Vec<String>>,
    submitted: Instant,
    worker: &SyncSender<CleanupJob>,
) -> String {
    let (reply, receiver) = mpsc::sync_channel(1);
    let job = CleanupJob {
        text: text.to_string(),
        language: language.clone(),
        custom_fillers: custom_fillers.clone(),
        submitted,
        reply,
    };
    if worker.try_send(job).is_err() {
        return text.to_string();
    }
    receiver
        .recv_timeout(BUDGET.saturating_sub(submitted.elapsed()))
        .unwrap_or_else(|_| text.to_string())
}

fn clean_with_budget(
    text: &str,
    language: &OutputLanguageEvidence,
    custom_fillers: &Option<Vec<String>>,
    enabled: bool,
    budget: Duration,
) -> String {
    if text.len() > MAX_BYTES || (enabled && protected(text)) {
        return text.to_string();
    }
    let start = Instant::now();
    let result = std::panic::catch_unwind(|| {
        let ascii = text.chars().all(|c| !c.is_alphabetic() || c.is_ascii());
        let english = enabled
            && language
                .language()
                .is_some_and(|l| l.split(['-', '_']).next() == Some("en"))
            && ascii;
        // Short dictations rarely give text detection enough to name a
        // language; corrections only delete repeated input, so unknown is fine.
        let repaired = if english || (enabled && ascii && language.language().is_none()) {
            backtrack(&restart(text), start, budget)
        } else {
            text.to_string()
        };
        if start.elapsed() >= budget {
            return text.to_string();
        }
        let filtered = remove_filler_words(&repaired, language, custom_fillers, enabled);
        if start.elapsed() >= budget {
            return text.to_string();
        }
        // Repeated emphasis is ambiguous; do not apply the legacy triple-word
        // stutter deletion to intelligent cleanup.
        let normalized = filtered.split_whitespace().collect::<Vec<_>>().join(" ");
        let result = if english {
            polish(&normalized)
        } else {
            normalized
        };
        if start.elapsed() >= budget {
            text.to_string()
        } else {
            result
        }
    });
    result.unwrap_or_else(|_| text.to_string())
}

fn backtrack(text: &str, start: Instant, budget: Duration) -> String {
    // Keep byte spans into the input, so punctuation and the unrepaired tail
    // survive exactly. Deletions follow Mend's reparandum/interregnum/repair.
    let mut words = Vec::new();
    for (offset, word) in text.split_whitespace().scan(0, |offset, word| {
        let relative = text[*offset..].find(word)?;
        *offset += relative;
        let pair = (*offset, word);
        *offset += word.len();
        Some(pair)
    }) {
        if start.elapsed() >= budget {
            return text.to_string();
        }
        words.push((offset, word, key(word)));
    }
    let mut result = String::with_capacity(text.len());
    let mut resume = 0;
    let mut last_kept: Option<usize> = None;
    let mut i = 0;
    while i < words.len() {
        if start.elapsed() >= budget {
            return text.to_string();
        }
        let marker_len = match words[i].2.as_str() {
            "no" if words
                .get(i + 1)
                .is_some_and(|w| matches!(w.2.as_str(), "actually" | "wait")) =>
            {
                2
            }
            "i" if words.get(i + 1).is_some_and(|w| w.2 == "mean") => 2,
            "sorry" | "actually" => 1,
            _ => 0,
        };
        if let (Some(left_index), Some(right)) = (last_kept, words.get(i + marker_len)) {
            let left: &(usize, &str, String) = &words[left_index];
            let gap = &text[left.0 + left.1.len()..right.0];
            let sentence_end =
                left.1.ends_with(['.', '!', '?', ';', ':']) && !left.1.ends_with("...");
            let weak_marker =
                marker_len == 1 && !left.1.ends_with([',', '…']) && !left.1.ends_with("...");
            let modal = [left.2.as_str(), right.2.as_str()]
                .iter()
                .any(|w| matches!(*w, "may" | "march"))
                && !(left.1.starts_with(char::is_uppercase)
                    && right.1.starts_with(char::is_uppercase));
            // Adjacent comparable values may be a compound number/name/place.
            // Do not guess which prefix or suffix belongs to the correction.
            let compound = left_index
                .checked_sub(1)
                .is_some_and(|p| same_group(&words[p].2, &left.2))
                || words
                    .get(i + marker_len + 1)
                    .is_some_and(|w| same_group(&right.2, &w.2));
            if marker_len > 0
                && !sentence_end
                && !weak_marker
                && !modal
                && !compound
                && left.2 != right.2
                && !gap.contains(['.', '!', '?', ';', ':'])
                && same_group(&left.2, &right.2)
            {
                result.push_str(&text[resume..left.0]);
                resume = right.0;
                // A later repair may replace this repair again.
                last_kept = Some(i + marker_len);
                i += marker_len + 1;
                continue;
            }
        }
        last_kept = Some(i);
        i += 1;
    }
    result.push_str(&text[resume..]);
    result
}

/// Spoken restart: "Hamza is good, no, Hamza is bad" -> "Hamza is bad".
/// Only fires when the two words after the cue repeat two adjacent words
/// shortly before it, so the deleted span is a superseded attempt.
fn restart(text: &str) -> String {
    let words: Vec<(usize, String)> = text
        .split_whitespace()
        .scan(0, |offset, word| {
            *offset += text[*offset..].find(word)?;
            let pair = (*offset, key(word));
            *offset += word.len();
            Some(pair)
        })
        .collect();
    let mut i = 1;
    while i + 1 < words.len() {
        let cue_len = match (words[i].1.as_str(), words.get(i + 1).map(|w| w.1.as_str())) {
            ("no", Some("wait" | "actually" | "sorry")) | ("i", Some("mean")) => 2,
            ("no" | "sorry" | "actually" | "wait", _) => 1,
            _ => 0,
        };
        let r = i + cue_len;
        if cue_len > 0 && r + 1 < words.len() {
            let found = (i.saturating_sub(12)..i.saturating_sub(1))
                .rev()
                .find(|&k| words[k].1 == words[r].1 && words[k + 1].1 == words[r + 1].1);
            if let Some(k) = found {
                let repaired = format!("{}{}", &text[..words[k].0], &text[words[r].0..]);
                return restart(&repaired);
            }
        }
        i += 1;
    }
    text.to_string()
}

fn polish(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, ',' | '.' | '!' | '?' | ';' | ':') {
            while result.ends_with(' ') {
                result.pop();
            }
        }
        result.push(c);
    }
    // Casing is mechanical only. No inferred punctuation, grammar substitution,
    // contraction expansion, word insertion or generative rewriting.
    let mut cased = String::with_capacity(result.len());
    for (i, word) in result.split_whitespace().enumerate() {
        if i > 0 {
            cased.push(' ');
        }
        if key(word) == "i" {
            cased.push_str(&word.replacen('i', "I", 1));
        } else if i == 0 && !word.chars().any(char::is_uppercase) {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                cased.extend(first.to_uppercase());
            }
            cased.extend(chars);
        } else {
            cased.push_str(word);
        }
    }
    cased
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_budget_and_large_input_return_identical_raw_text() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um Monday no actually Tuesday";
        assert_eq!(
            clean_with_budget(raw, &en, &None, true, Duration::ZERO),
            raw
        );
        let large = "um ".repeat(MAX_BYTES);
        assert_eq!(clean_final_text(&large, &en, &None, true), large);
    }

    #[test]
    fn short_dictations_drop_fillers_and_restarts_without_language_evidence() {
        let clean = |raw| {
            clean_with_budget(
                raw,
                &OutputLanguageEvidence::Unknown,
                &None,
                true,
                Duration::from_secs(10),
            )
        };
        assert_eq!(clean("Um, I think we should go."), "I think we should go.");
        assert_eq!(clean("Uh, hello, ah, how are you?"), "Hello, how are you?");
        assert_eq!(clean("Hamza is good, no, Hamza is bad."), "Hamza is bad.");
        assert_eq!(clean("Hamza is good. No, Hamza is bad."), "Hamza is bad.");
        assert_eq!(clean("hamza is good no hamza is bad"), "hamza is bad");
        assert_eq!(
            clean("I said the report is ready, sorry, the report is late."),
            "I said the report is late."
        );
        // No repeated pair after the cue: keep everything.
        assert_eq!(
            clean("Is it ready? No, it is not."),
            "Is it ready? No, it is not."
        );
        assert_eq!(
            clean("There is no time to waste."),
            "There is no time to waste."
        );
        // Portuguese "um" (a/an) is not an interjection.
        assert_eq!(clean("Eu quero um carro."), "Eu quero um carro.");
    }

    #[test]
    fn english_cleanup_handles_restart_and_value_swap() {
        let en = OutputLanguageEvidence::TextDetected("en".into());
        let clean = |raw| clean_with_budget(raw, &en, &None, true, Duration::from_secs(10));
        assert_eq!(
            clean("Um, er, Hamza is good, no wait, Hamza is bad."),
            "Hamza is bad."
        );
        assert_eq!(
            clean("Send it on Monday, no actually Tuesday."),
            "Send it on Tuesday."
        );
    }

    #[test]
    fn disabled_cleanup_keeps_legacy_normalization_only() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        assert_eq!(
            clean_final_text("um Monday no actually Tuesday", &en, &None, false),
            "um Monday no actually Tuesday"
        );
    }

    fn test_job(text: &str, reply: SyncSender<String>) -> CleanupJob {
        CleanupJob {
            text: text.into(),
            language: OutputLanguageEvidence::ModelDetected("en".into()),
            custom_fillers: None,
            submitted: Instant::now(),
            reply,
        }
    }

    #[test]
    fn full_or_disconnected_worker_queue_returns_original_text() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um Monday no actually Tuesday";
        let (worker, receiver) = mpsc::sync_channel(1);
        let (reply, _reply_receiver) = mpsc::sync_channel(1);
        worker.try_send(test_job("already queued", reply)).unwrap();
        assert_eq!(
            submit_cleanup(raw, &en, &None, Instant::now(), &worker),
            raw
        );
        assert_eq!(receiver.try_recv().unwrap().text, "already queued");
        drop(receiver);
        assert_eq!(
            submit_cleanup(raw, &en, &None, Instant::now(), &worker),
            raw
        );
    }

    #[test]
    fn slow_worker_cannot_publish_a_late_reply_to_another_request() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um Monday no actually Tuesday";
        let (worker, receiver) = mpsc::sync_channel::<CleanupJob>(1);
        let (release, wait_for_release) = mpsc::channel();
        let server = std::thread::spawn(move || {
            let expired = receiver.recv().unwrap();
            // No reply can be sent until the caller has returned its raw text.
            wait_for_release.recv().unwrap();
            assert!(expired.reply.try_send("late result".into()).is_err());
            let next = receiver.recv().unwrap();
            next.reply.try_send("next result".into()).unwrap();
        });
        assert_eq!(
            submit_cleanup(raw, &en, &None, Instant::now(), &worker),
            raw
        );
        release.send(()).unwrap();
        let (reply, next_receiver) = mpsc::sync_channel(1);
        worker.send(test_job("next request", reply)).unwrap();
        assert_eq!(
            next_receiver.recv_timeout(Duration::from_secs(1)).unwrap(),
            "next result"
        );
        server.join().unwrap();
    }

    #[test]
    fn expired_queue_deadline_uses_original_text() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um Monday no actually Tuesday";
        let (worker, _receiver) = mpsc::sync_channel(1);
        assert_eq!(
            submit_cleanup(raw, &en, &None, Instant::now() - BUDGET, &worker),
            raw
        );
    }

    #[test]
    fn custom_fillers_override_defaults_without_disabling_backtrack() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um skip Monday no actually Tuesday";
        assert_eq!(
            clean_with_budget(
                raw,
                &en,
                &Some(vec!["skip".into()]),
                true,
                Duration::from_secs(10),
            ),
            "Um Tuesday"
        );
        assert_eq!(
            clean_with_budget(
                "um Monday no actually Tuesday",
                &en,
                &Some(vec![]),
                true,
                Duration::from_secs(10),
            ),
            "Um Tuesday"
        );
        assert_eq!(
            clean_final_text(raw, &en, &Some(vec!["skip".into()]), false),
            raw
        );
    }

    #[test]
    fn oversized_custom_overrides_skip_optional_work() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "um Monday no actually Tuesday";
        for custom in [vec!["um".into(); 33], vec!["x".repeat(129)]] {
            assert_eq!(clean_final_text(raw, &en, &Some(custom), true), raw);
        }
    }

    #[test]
    fn explicit_custom_filler_can_apply_without_language_evidence() {
        assert_eq!(
            clean_with_budget(
                "skip Monday no actually Tuesday",
                &OutputLanguageEvidence::Unknown,
                &Some(vec!["skip".into()]),
                true,
                Duration::from_secs(10),
            ),
            "Tuesday"
        );
    }

    #[test]
    fn protected_spans_preserve_fillers_repairs_and_spacing() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        for raw in [
            "um@example.org",
            "https://example.org/um/Monday",
            "She said \"um Monday no actually Tuesday\".",
            "The phrase is 'um Monday no wait Tuesday'.",
            "let um = 2;",
            "`um Monday no wait Tuesday`",
            "um\nMonday no actually Tuesday",
            "um\\Monday",
            "um [Monday no wait Tuesday]",
            "Visit um.example.org.",
            "Read um.module before editing.",
            "uh-oh",
            "um-like words",
            "The value is 3.14.",
        ] {
            assert_eq!(clean_final_text(raw, &en, &None, true), raw);
        }
    }

    #[test]
    fn meaning_safeguards() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        for raw in [
            "Monday no. actually Tuesday",
            "Monday no wait. Tuesday",
            "Monday; no wait Tuesday",
            "Monday: no actually Tuesday",
            "Monday (no actually Tuesday)",
            "my_variable",
            "Visit example.org/um/report",
            "iPhone works",
            "pH is low",
            "Very very very important.",
            "Order twenty one no wait thirty copies.",
            "Call Anna Maria no wait Sarah.",
            "Go north east no actually west.",
        ] {
            assert_eq!(
                clean_with_budget(raw, &en, &None, true, Duration::from_secs(10)),
                raw
            );
        }
    }

    #[test]
    fn independent_cleanup_corpus_and_lexical_preservation() {
        let cases: serde_json::Value =
            serde_json::from_str(include_str!("../../../tests/fixtures/cleanup.json")).unwrap();
        for case in cases.as_array().unwrap() {
            let language = case["language"]
                .as_str()
                .map_or(OutputLanguageEvidence::Unknown, |l| {
                    OutputLanguageEvidence::ModelDetected(l.into())
                });
            let input = case["input"].as_str().unwrap();
            let actual = clean_with_budget(input, &language, &None, true, Duration::from_secs(10));
            assert_eq!(actual, case["expected"].as_str().unwrap(), "{}", case["id"]);
            let words = |text: &str| {
                text.split(|c: char| !c.is_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .map(str::to_lowercase)
                    .collect::<Vec<_>>()
            };
            let source = words(input);
            let mut remaining = source.iter();
            for word in words(&actual) {
                assert!(
                    remaining.any(|original| original == &word),
                    "inserted/reordered word in {}",
                    case["id"]
                );
            }
        }
    }
}
