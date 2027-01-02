//! Conservative final-text cleanup; never used for live hypotheses or audio.
//!
//! Repair lexicons/structure adapted from Mend (MIT, Oscar Dalton, 2026).
//! See THIRD_PARTY_NOTICES.md and docs/CLEANUP.md for provenance and limits.
use super::text::{remove_filler_words, OutputLanguageEvidence};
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
        "ali", "hamza",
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
        return text.to_string();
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
            backtrack(&restart(text, start, budget), start, budget)
        } else {
            text.to_string()
        };
        if start.elapsed() >= budget {
            return text.to_string();
        }
        let corrected = english && repaired != text;
        let filtered = remove_filler_words(&repaired, language, custom_fillers, enabled);
        if start.elapsed() >= budget {
            return text.to_string();
        }
        // Repeated emphasis is ambiguous; do not apply the legacy triple-word
        // stutter deletion to intelligent cleanup.
        let normalized = filtered.split_whitespace().collect::<Vec<_>>().join(" ");
        let result = if english {
            let mut value = polish(&remove_obvious_repeats(&remove_parenthetical_fillers(
                &normalized,
            )));
            // Explicit correction separated by a pause yields a complete message.
            // Don't manufacture terminal punctuation for an uncorrected fragment.
            if corrected
                && text.contains(',')
                && value.split_whitespace().count() >= 3
                && value.ends_with(char::is_alphanumeric)
            {
                value.push('.');
            }
            format_spoken_list(&value)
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
        let scratch = words[i].2 == "scratch" && words.get(i + 1).is_some_and(|w| w.2 == "that");
        if scratch {
            if let (Some(left_i), Some(preposition), Some(right)) =
                (last_kept, words.get(i + 2), words.get(i + 3))
            {
                let left = &words[left_i];
                if left_i > 0
                    && matches!(preposition.2.as_str(), "to" | "at" | "on" | "in" | "for")
                    && words[left_i - 1].2 == preposition.2
                    && left.1.ends_with(',')
                    && same_group(&left.2, &right.2)
                    && left.2 != right.2
                    && !text[left.0 + left.1.len()..right.0].contains(['.', '!', '?', ';', ':'])
                    && !words.get(i + 4).is_some_and(|w| same_group(&right.2, &w.2))
                    && !(left_i > 1 && same_group(&words[left_i - 2].2, &left.2))
                {
                    result.push_str(&text[resume..left.0]);
                    resume = right.0;
                    last_kept = Some(i + 3);
                    i += 4;
                    continue;
                }
            }
        }
        let marker_len = match words[i].2.as_str() {
            "scratch" if scratch => 2,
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
fn restart(text: &str, start: Instant, budget: Duration) -> String {
    let mut current = text.to_string();
    for _ in 0..32 {
        if start.elapsed() >= budget {
            return text.to_string();
        }
        let words: Vec<(usize, &str, String)> = current
            .split_whitespace()
            .scan(0, |offset, word| {
                *offset += current[*offset..].find(word)?;
                let pair = (*offset, word, key(word));
                *offset += word.len();
                Some(pair)
            })
            .collect();
        let mut change = None;
        for i in 1..words.len().saturating_sub(1) {
            if start.elapsed() >= budget {
                return text.to_string();
            }
            let cue_len = match (words[i].2.as_str(), words.get(i + 1).map(|w| w.2.as_str())) {
                ("no", Some("wait" | "actually" | "sorry"))
                | ("i", Some("mean"))
                | ("scratch", Some("that")) => 2,
                ("basically", _) if words[i - 1].1.ends_with(',') && words[i].1.ends_with(',') => 1,
                ("you", Some("know"))
                    if words[i - 1].1.ends_with(',') && words[i + 1].1.ends_with(',') =>
                {
                    2
                }
                ("no" | "sorry" | "actually" | "wait", _) => 1,
                _ => 0,
            };
            let r = i + cue_len;
            if cue_len == 0 || r + 1 >= words.len() {
                continue;
            }
            // A question followed by an answer isn't an abandoned attempt.
            if words[i - 1].1.ends_with('?') {
                continue;
            }
            let found = (i.saturating_sub(12)..i.saturating_sub(1))
                .rev()
                .find(|&k| {
                    words[k].2 == words[r].2
                        && words[k + 1].2 == words[r + 1].2
                        && !words[k..i].iter().any(|w| w.1.ends_with('?'))
                });
            if let Some(k) = found {
                // A reported statement followed by a standalone "No" may
                // describe another person's reply, not a dictation restart.
                if cue_len == 1 && words[i].2 == "no" && words[i - 1].1.ends_with('.') && k > 0 {
                    continue;
                }
                // Must contain at least one superseded word; never strip a
                // bare "no" merely because a later word is repeated.
                let bracketed_redundancy =
                    matches!(words[i].2.as_str(), "basically" | "you") && i == k + 2;
                if i > k + 2 || bracketed_redundancy {
                    change = Some(format!(
                        "{}{}",
                        &current[..words[k].0],
                        &current[words[r].0..]
                    ));
                    break;
                }
            }
        }
        match change {
            Some(next) => current = next,
            None => return current,
        }
    }
    // Keep the original on an excessively complicated edit chain.
    text.to_string()
}

/// Remove unambiguous immediate subject restarts, not rhetorical emphasis.
/// A repeated verb/noun/adjective may intentionally alter the meaning.
fn remove_obvious_repeats(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut result = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let word = key(words[i]);
        if matches!(
            word.as_str(),
            "i" | "we" | "you" | "he" | "she" | "they" | "it"
        ) && (i == 0 || words[i - 1].ends_with(['.', '!', '?', ',']))
        {
            let mut next = i + 1;
            while next < words.len()
                && key(words[next]) == word
                && words[next - 1].chars().all(char::is_alphabetic)
            {
                next += 1;
            }
            if next > i + 1
                && next < words.len()
                && words[next].chars().next().is_some_and(char::is_alphabetic)
            {
                i = next - 1;
            }
        }
        result.push(words[i]);
        i += 1;
    }
    result.join(" ")
}

/// Only remove non-lexical, comma-delimited discourse asides. Ambiguous
/// leading phrases and verbs ("I like tea", "I mean what I say") stay intact.
fn remove_parenthetical_fillers(text: &str) -> String {
    static ASIDE: Lazy<Option<regex::Regex>> =
        Lazy::new(|| regex::Regex::new(r"(?i),\s*(you know|like|i mean)\s*,").ok());
    if text.ends_with('?') {
        return text.to_string();
    }
    let Some(pattern) = ASIDE.as_ref() else {
        return text.to_string();
    };
    let mut result = String::new();
    let mut cursor = 0;
    for matched in pattern.find_iter(text) {
        let before = text[..matched.start()]
            .split_whitespace()
            .next_back()
            .map(key);
        let after = text[matched.end()..].split_whitespace().next().map(key);
        // E.g. "I was, like, tired" and "the meeting will, I mean, start".
        // A subject plus "like" may mean the verb, while "like fifty" or
        // "like a million" can express a meaningful approximation.
        let auxiliary = before.as_deref().is_some_and(|word| {
            matches!(
                word,
                "am" | "is"
                    | "are"
                    | "was"
                    | "were"
                    | "be"
                    | "been"
                    | "will"
                    | "would"
                    | "should"
                    | "could"
                    | "can"
                    | "must"
            )
        });
        let approximately = after.as_deref().is_none_or(|word| {
            numberlike(word) || matches!(word, "a" | "an" | "about" | "half" | "almost")
        });
        if auxiliary && !approximately {
            result.push_str(&text[cursor..matched.start()]);
            cursor = matched.end();
        }
    }
    result.push_str(&text[cursor..]);
    result
}

/// Format an explicitly spoken ordered list, but never infer an item or
/// convert an ordinary story with ordinal words into bullets.
fn format_spoken_list(text: &str) -> String {
    static ORDINALS: Lazy<Option<regex::Regex>> =
        Lazy::new(|| regex::Regex::new(r"(?i)\b(first|second|third|fourth|fifth)\s*[:,]?\s+").ok());
    let lower = text.to_ascii_lowercase();
    if !lower.starts_with("here is the list:")
        && !lower.starts_with("here's the list:")
        && !lower.starts_with("the list is:")
    {
        return text.to_string();
    }
    let Some(ordinals) = ORDINALS.as_ref() else {
        return text.to_string();
    };
    let markers: Vec<_> = ordinals.captures_iter(text).collect();
    const NAMES: &[&str] = &["first", "second", "third", "fourth", "fifth"];
    if markers.len() < 2 || markers.len() > NAMES.len() {
        return text.to_string();
    }
    let Some(first) = markers[0].get(0) else {
        return text.to_string();
    };
    let header = text[..first.start()].trim();
    if !header.ends_with(':') {
        return text.to_string();
    }
    let mut formatted = header.to_string();
    for (i, capture) in markers.iter().enumerate() {
        let (Some(marker), Some(name)) = (capture.get(0), capture.get(1)) else {
            return text.to_string();
        };
        if !name.as_str().eq_ignore_ascii_case(NAMES[i]) {
            return text.to_string();
        }
        let end = markers
            .get(i + 1)
            .and_then(|m| m.get(0))
            .map_or(text.len(), |m| m.start());
        let item = text[marker.end()..end]
            .trim()
            .trim_end_matches([',', ';'])
            .trim();
        if item.is_empty() {
            return text.to_string();
        }
        formatted.push_str(&format!("\n{}. {}", i + 1, item));
    }
    formatted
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
    let mut sentence_start = true;
    for (i, word) in result.split_whitespace().enumerate() {
        if i > 0 {
            cased.push(' ');
        }
        if key(word) == "i" {
            cased.push_str(&word.replacen('i', "I", 1));
        } else if sentence_start && !word.chars().any(char::is_uppercase) {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                cased.extend(first.to_uppercase());
            }
            cased.extend(chars);
        } else {
            cased.push_str(word);
        }
        // A bare initial or short abbreviation doesn't establish a new
        // sentence. Existing punctuation comes from ASR.
        sentence_start = word.ends_with(['!', '?']) || (word.ends_with('.') && key(word).len() > 3);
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
    fn disabled_cleanup_preserves_raw_bytes() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let raw = "  um I I I want   tea\n";
        assert_eq!(clean_final_text(raw, &en, &None, false), raw);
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
    fn requested_dictation_examples() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        let clean = |raw| clean_with_budget(raw, &en, &None, true, Duration::from_secs(2));
        for (raw, expected) in [
            (
                "I want to go to Lahore, no actually I want to go to Karachi",
                "I want to go to Karachi.",
            ),
            ("Meet at 5, sorry, 6", "Meet at 6."),
            (
                "Send it to Ali, scratch that, to Hamza",
                "Send it to Hamza.",
            ),
            ("I I want", "I want"),
            ("Um, uh, uhm, er, ah, hmm, send it.", "Send it."),
            ("I was, like, tired.", "I was tired."),
            ("It is, you know, ready.", "It is ready."),
            (
                "The meeting will, I mean, start at noon.",
                "The meeting will start at noon.",
            ),
            ("I want, basically, I want tea.", "I want tea."),
            (
                "Here is the list: first apples, second oranges, third pears.",
                "Here is the list:\n1. apples\n2. oranges\n3. pears.",
            ),
        ] {
            assert_eq!(clean(raw), expected, "{raw}");
        }
    }

    #[test]
    fn ambiguous_or_meaningful_dictation_remains_intact() {
        let en = OutputLanguageEvidence::ModelDetected("en".into());
        for raw in [
            "I like tea",
            "No, I don't want it",
            "Do you know the answer?",
            "I mean what I say.",
            "I basically agree.",
            "There were, like, fifty guests.",
            "I, like, tea.",
            "It is, basically, done but not complete.",
            "No, no, no!",
            "Very very very important.",
            "That that happened surprised us.",
            "Do I want tea? No, I want coffee.",
            "I said send it to Ali. No, send it to Hamza.",
            "I came first and I left second.",
            "Please send it to Ali and Hamza.",
        ] {
            assert_eq!(
                clean_with_budget(raw, &en, &None, true, Duration::from_secs(2)),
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
