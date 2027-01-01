//! Native, offline TinyASR adapter. This module is the only place where
//! recognition/detection code depends on TinyASR's API.
//!
//! Audio at this boundary is mono, 16 kHz, normalized f32 PCM. The caller owns the
//! background thread and model lifecycle. Partial recognition text is never
//! treated as final; only committed words (or a final replacement) are emitted
//! by `finish`.
use anyhow::{anyhow, bail, Context, Result};
use std::{borrow::Cow, path::Path};

use tinyasr::{Event, Models, Options, Transcription, Vad, VadState, Word};

const MAX_THREADS: usize = 4;
const VAD_FRAME_SAMPLES: usize = 512;

fn threads_for(threads: usize) -> usize {
    threads.clamp(1, MAX_THREADS)
}

// Protect the inference kernels from malformed PCM without copying normal
// microphone frames. The caller remains responsible for actual resampling.
fn normalized_pcm(pcm: &[f32]) -> Cow<'_, [f32]> {
    if pcm
        .iter()
        .all(|x| x.is_finite() && (-1.0..=1.0).contains(x))
    {
        Cow::Borrowed(pcm)
    } else {
        Cow::Owned(
            pcm.iter()
                .map(|&x| {
                    if x.is_finite() {
                        x.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .collect(),
        )
    }
}

pub struct Engine {
    model: Models,
}

impl Engine {
    /// Load a verified, decompressed speech pack and the shared Silero VAD.
    /// Loading directly from disk avoids holding a second copy of the weights.
    pub fn load(asr: &Path, vad: &Path, threads: usize) -> Result<Self> {
        let mut model = Models::load_file(asr, vad).map_err(|e| anyhow!("{e}"))?;
        model.set_threads(threads_for(threads));
        Ok(Self { model })
    }

    pub fn languages(&self) -> Vec<String> {
        self.model.langs().into_iter().map(str::to_owned).collect()
    }

    /// Optional native paragraph splitting for long dictations, only enabled
    /// if its model is present. Call between sessions.
    pub fn set_paragraph_model(&mut self, path: Option<&Path>) -> Result<()> {
        self.model.set_para_file(path).map_err(|e| anyhow!("{e}"))
    }

    /// TinyASR requires exactly one explicit language code (including its script
    /// variant when applicable). Don't guess a language here.
    pub fn session(&self, language: &str) -> Result<Session<'_>> {
        let native = tinyasr::Session::new(&self.model, language, Options::default())
            .map_err(|e| anyhow!("{e}"))?;
        Ok(Session {
            native,
            text: Transcript::default(),
            finished: false,
        })
    }

    /// Full-context recognition of recorded audio, draining completed chunks
    /// rather than buffering an unbounded second audio copy.
    pub fn transcribe(&self, language: &str, pcm: &[f32]) -> Result<String> {
        self.transcribe_with_context(language, pcm, &[])
    }

    pub fn transcribe_with_context(
        &self,
        language: &str,
        pcm: &[f32],
        phrases: &[&str],
    ) -> Result<String> {
        let mut native = Transcription::new(&self.model, language, tinyasr::DEFAULT_BEAM)
            .map_err(|e| anyhow!("{e}"))?;
        if !phrases.is_empty() {
            native.set_context_phrases(phrases, tinyasr::DEFAULT_CONTEXT_SCORE);
        }
        let mut result = String::new();
        for chunk in pcm.chunks(tinyasr::SAMPLE_RATE as usize) {
            native.push(&normalized_pcm(chunk));
            for words in native.by_ref() {
                append_words(&mut result, &words);
            }
        }
        native.finish();
        for words in native {
            append_words(&mut result, &words);
        }
        Ok(result.trim().to_owned())
    }
}

pub struct Session<'a> {
    native: tinyasr::Session<'a>,
    text: Transcript,
    finished: bool,
}

impl Session<'_> {
    /// Bias recognition toward explicitly supplied vocabulary, not a prompt
    /// that can be executed. Set before the audio is pushed.
    pub fn set_context_phrases(&mut self, phrases: &[&str]) {
        self.native
            .set_context_phrases(phrases, tinyasr::DEFAULT_CONTEXT_SCORE);
    }

    pub fn push(&mut self, pcm: &[f32]) -> String {
        if !self.finished && !pcm.is_empty() {
            self.text.apply(self.native.push(&normalized_pcm(pcm)));
        }
        self.text.preview()
    }

    pub fn finish(&mut self) -> String {
        if !self.finished {
            self.text.apply(self.native.finish());
            self.text.partial.clear();
            self.finished = true;
        }
        self.text.final_text()
    }
}

/// Preserve TinyASR's `join` marker: e.g. punctuation, Chinese characters and
/// paragraph breaks should not receive extra inserted spaces.
fn append_words(out: &mut String, words: &[Word]) {
    for word in words {
        if word.text.is_empty() {
            continue;
        }
        if !out.is_empty() && !word.join {
            out.push(' ');
        }
        out.push_str(&word.text);
    }
}

#[derive(Default)]
struct Transcript {
    committed: String,
    partial: Vec<Word>,
}

impl Transcript {
    fn apply(&mut self, events: Vec<Event>) {
        for event in events {
            match event {
                Event::Commit(words) => {
                    append_words(&mut self.committed, &words);
                    self.partial.clear();
                }
                Event::Replace(words) => {
                    self.committed.clear();
                    append_words(&mut self.committed, &words);
                    self.partial.clear();
                }
                Event::Partial { open, tail } => {
                    self.partial = open;
                    self.partial.extend(tail);
                }
                Event::Eou { .. } => {}
            }
        }
    }

    fn preview(&self) -> String {
        let mut preview = self.committed.clone();
        append_words(&mut preview, &self.partial);
        preview.trim().to_owned()
    }

    fn final_text(&self) -> String {
        self.committed.trim().to_owned()
    }
}

pub struct LanguageDetector {
    model: tinyasr::lid::Model,
}

impl LanguageDetector {
    /// The shared VAD prevents silence/noise from being mistaken for a
    /// language. This model is optional and need not be downloaded for manual
    /// language selection.
    pub fn load(lid_path: &Path, vad_path: &Path, threads: usize) -> Result<Self> {
        let mut model = tinyasr::lid::Model::from_file(lid_path).map_err(|e| anyhow!("{e}"))?;
        let vad = std::fs::read(vad_path).context("read Silero VAD for tinylid")?;
        model.set_vad(&vad).map_err(|e| anyhow!("{e}"))?;
        model.set_threads(threads_for(threads));
        Ok(Self { model })
    }

    /// Restrict detection to enabled languages with verified packs. Returning a
    /// candidate does not mean it is correct; the caller applies a confidence
    /// policy and a safe fallback. Never detect globally when the list is empty.
    pub fn detect(&self, pcm: &[f32], candidates: &[&str]) -> Option<(String, f32)> {
        if pcm.is_empty() || candidates.is_empty() {
            return None;
        }
        let (lang, probability) = self.model.detect(&normalized_pcm(pcm), candidates)?;
        // TinyLID may normalize spelling (hyphen/underscore); map back to the
        // exact configured candidate rather than accepting an uninstalled code.
        let canonical = |s: &str| s.replace('_', "-").to_ascii_lowercase();
        let identity = canonical(&lang);
        let code = candidates
            .iter()
            .find(|c| canonical(c) == identity)
            .map(|c| (*c).to_owned())?;
        if probability.is_finite() && (0.0..=1.0).contains(&probability) {
            Some((code, probability))
        } else {
            None
        }
    }
}

/// TinyASR already uses its own recurrent Silero VAD. This standalone scorer
/// is provided for existing audio boundary/UI code that also needs speech
/// probabilities; keep its state isolated from the recognition session.
pub struct VadScorer {
    model: Vad,
    state: VadState,
}

impl VadScorer {
    pub fn load(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).context("read Silero VAD")?;
        let model = Vad::from_onnx(&bytes).map_err(|e| anyhow!("{e}"))?;
        Ok(Self {
            model,
            state: VadState::new(),
        })
    }

    pub fn frame_samples(&self) -> usize {
        VAD_FRAME_SAMPLES
    }

    pub fn score(&mut self, frame: &[f32]) -> Result<f32> {
        if frame.len() != VAD_FRAME_SAMPLES {
            bail!("Silero VAD expects {VAD_FRAME_SAMPLES} samples");
        }
        let score = self.model.chunk(&mut self.state, &normalized_pcm(frame));
        if !score.is_finite() || !(0.0..=1.0).contains(&score) {
            bail!("Silero VAD returned an invalid speech probability");
        }
        Ok(score)
    }

    pub fn reset(&mut self) {
        self.state = VadState::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word {
            text: text.to_owned(),
            start: 0.0,
            end: 1.0,
            join,
        }
    }

    #[test]
    fn provisional_words_do_not_duplicate_or_become_final() {
        let mut t = Transcript::default();
        t.apply(vec![Event::Partial {
            open: vec![word("Hello", false)],
            tail: vec![word("world", false)],
        }]);
        assert_eq!(t.preview(), "Hello world");
        assert_eq!(t.final_text(), "");
        t.apply(vec![
            Event::Commit(vec![word("Hello", false)]),
            Event::Partial {
                open: vec![word("there", false)],
                tail: vec![],
            },
        ]);
        assert_eq!(t.preview(), "Hello there");
        assert_eq!(t.final_text(), "Hello");
        t.apply(vec![Event::Commit(vec![word("there.", false)])]);
        assert_eq!(t.final_text(), "Hello there.");
        assert_eq!(t.preview(), "Hello there.");
    }

    #[test]
    fn preserves_script_joins_and_paragraph_replacement() {
        let mut t = Transcript::default();
        t.apply(vec![Event::Commit(vec![
            word("你", false),
            word("好", true),
            word("。", true),
        ])]);
        assert_eq!(t.final_text(), "你好。");
        t.apply(vec![Event::Replace(vec![
            word("First.", false),
            word("\n\n", true),
            word("Second.", true),
        ])]);
        assert_eq!(t.preview(), "First.\n\nSecond.");
    }

    #[test]
    fn rejects_malformed_values_at_pcm_boundary() {
        assert!(matches!(normalized_pcm(&[0.0, 0.5]), Cow::Borrowed(_)));
        assert_eq!(
            normalized_pcm(&[f32::NAN, f32::INFINITY, -2.0, 2.0, 0.2]).as_ref(),
            &[0.0, 0.0, -1.0, 1.0, 0.2]
        );
    }
}
