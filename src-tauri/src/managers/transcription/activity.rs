//! Observe speech without filtering the recorder's raw audio or delaying capture.

use crate::audio_toolkit::vad::{SpeechScorer, VAD_ONSET_MS};

/// Context retained on each side of speech. No interior pauses are removed.
pub(super) const CONTEXT: usize = 8_000;
const ONSET: usize = 16 * VAD_ONSET_MS as usize;
/// A detected gap this long between two confirmed speech runs is a pause
/// that a live window can be cut inside, well above word-internal stops.
const PAUSE: usize = 16 * 320;
/// After this much speech without a cut, a shorter gap is accepted so fast
/// continuous speech still seals and release never re-decodes a long stretch.
const LONG_RUN: usize = 8 * 16_000;
const SHORT_PAUSE: usize = 16 * 96;

pub(super) struct Activity {
    detector: Option<Box<dyn SpeechScorer>>,
    pending: Vec<f32>,
    received: usize,
    scored: usize,
    speech_end: Option<usize>,
    threshold: f32,
    onset_samples: usize,
    pauses: Vec<usize>,
}

impl Activity {
    pub fn new(detector: anyhow::Result<Box<dyn SpeechScorer>>, threshold: f32) -> Self {
        let detector = detector
            .map_err(|e| log::warn!("Speech guard unavailable: {e}"))
            .ok();
        Self {
            detector,
            pending: Vec::new(),
            received: 0,
            scored: 0,
            speech_end: None,
            threshold,
            onset_samples: 0,
            pauses: Vec::new(),
        }
    }

    pub fn push(&mut self, pcm: &[f32]) {
        self.received += pcm.len();
        let Some(detector) = &mut self.detector else {
            return;
        };
        self.pending.extend_from_slice(pcm);
        let size = detector.frame_samples();
        let whole = self.pending.len() / size * size;
        for frame in self.pending[..whole].chunks_exact(size) {
            self.scored += size;
            match detector.score(frame) {
                Ok(scores) if scores.len() == 1 && scores[0].is_finite() => {
                    let previous = self.speech_end;
                    observe_score(
                        self.threshold,
                        scores[0],
                        size,
                        self.scored,
                        &mut self.onset_samples,
                        &mut self.speech_end,
                    );
                    // A closed gap: speech resumed after a run of quiet frames.
                    if let (Some(before), Some(now)) = (previous, self.speech_end) {
                        let resumed = now.saturating_sub(self.onset_samples);
                        // shortcut: first >=96 ms gap after a long run, not the longest one; upgrade if cuts land mid-phrase.
                        let last = self.pauses.last().copied().unwrap_or(0);
                        let gap = if before >= last + LONG_RUN {
                            SHORT_PAUSE
                        } else {
                            PAUSE
                        };
                        if now != before && resumed >= before + gap {
                            self.pauses.push(before + (resumed - before) / 2);
                        }
                    }
                }
                result => {
                    log::warn!(
                        "Speech guard scoring failed; preserving unclassified audio: {result:?}"
                    );
                    self.detector = None;
                    self.pending.clear();
                    return;
                }
            }
        }
        self.pending.drain(..whole);
    }

    /// Score a short final frame with padding, counting only real onset samples.
    pub fn finish(&mut self) {
        if let Some(detector) = &mut self.detector {
            if !self.pending.is_empty() {
                let valid = self.pending.len();
                self.pending.resize(detector.frame_samples(), 0.0);
                match detector.score(&self.pending) {
                    Ok(scores) if scores.len() == 1 && scores[0].is_finite() => {
                        observe_score(
                            self.threshold,
                            scores[0],
                            valid,
                            self.received,
                            &mut self.onset_samples,
                            &mut self.speech_end,
                        );
                    }
                    _ => self.detector = None,
                }
                self.scored = self.received;
                self.pending.clear();
            }
        }
    }

    /// Unclassified input is never treated as either proven speech or quiet.
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Midpoints of closed pauses between confirmed speech, in raw coordinates.
    pub fn pauses(&self) -> &[usize] {
        &self.pauses
    }

    /// Last confirmed speech plus its bounded release tail, in raw coordinates.
    pub fn end(&self) -> Option<usize> {
        if self.detector.is_none() {
            return Some(self.received);
        }
        self.speech_end
            .map(|end| (end + CONTEXT).min(self.received))
    }
}

fn observe_score(
    threshold: f32,
    score: f32,
    valid: usize,
    end: usize,
    onset: &mut usize,
    speech_end: &mut Option<usize>,
) {
    let continuing = speech_end.is_some_and(|previous| end.saturating_sub(previous) <= CONTEXT);
    // Strong evidence starts speech; weaker support sustains an already
    // confirmed utterance, avoiding cuts through soft endings or brief dips.
    let required = if continuing {
        threshold * 0.5
    } else {
        threshold
    };
    if score >= required {
        *onset = onset.saturating_add(valid);
        if continuing || *onset >= ONSET {
            *speech_end = Some(end);
        }
    } else {
        *onset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_toolkit::vad::{VadFrame, VoiceActivityDetector};

    struct Detector;
    impl VoiceActivityDetector for Detector {
        fn frame_samples(&self) -> usize {
            4
        }
        fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> anyhow::Result<VadFrame<'a>> {
            if frame.iter().any(|s| !s.is_finite()) {
                anyhow::bail!("bad input");
            }
            Ok(if frame.iter().any(|s| *s > 0.0) {
                VadFrame::Speech(frame)
            } else {
                VadFrame::Noise
            })
        }
    }
    impl SpeechScorer for Detector {
        fn score(&mut self, frame: &[f32]) -> anyhow::Result<Vec<f32>> {
            Ok(vec![if self.is_voice(frame)? { 1.0 } else { 0.0 }])
        }
    }
    fn activity() -> Activity {
        Activity::new(Ok(Box::new(Detector)), 0.5)
    }

    #[test]
    fn silence_does_not_advance_speech_but_resumed_speech_does() {
        let mut a = activity();
        a.push(&[0.0; 12]);
        assert_eq!(a.end(), None);
        a.push(&vec![0.00001; ONSET]);
        a.push(&vec![0.0; 20_000]);
        assert_eq!(a.end(), Some(12 + ONSET + CONTEXT));
        a.push(&vec![0.00001; ONSET]);
        assert_eq!(a.end(), Some(20_012 + 2 * ONSET));
    }

    #[test]
    fn closed_pauses_are_marked_mid_gap_but_short_stops_and_open_tails_are_not() {
        let mut a = activity();
        a.push(&vec![1.0; ONSET]);
        a.push(&vec![0.0; 1_600]); // 100 ms stop inside a phrase
        a.push(&vec![1.0; ONSET]);
        assert!(a.pauses().is_empty());
        let before = a.received;
        a.push(&vec![0.0; 6_400]); // 400 ms pause
        assert!(a.pauses().is_empty(), "an open trailing pause is not a cut");
        a.push(&vec![1.0; ONSET]);
        assert_eq!(a.pauses(), &[before + 3_200]);
        let before = a.received;
        a.push(&vec![0.0; 32_000]); // 2 s silence needs a fresh onset
        a.push(&vec![1.0; ONSET]);
        assert_eq!(a.pauses()[1], before + 16_000);
    }

    #[test]
    fn long_continuous_speech_accepts_a_shorter_gap() {
        let mut a = activity();
        a.push(&vec![1.0; 4 * 16_000]);
        a.push(&vec![0.0; 3_200]); // 200 ms gap early: too short
        a.push(&vec![1.0; 5 * 16_000]);
        assert!(a.pauses().is_empty());
        let before = a.received;
        a.push(&vec![0.0; 3_200]); // 200 ms gap after 9 s of speech
        a.push(&vec![1.0; ONSET]);
        assert_eq!(a.pauses(), &[before + 1_600]);
        a.push(&vec![0.0; 960]); // 60 ms is still a word-internal stop
        a.push(&vec![1.0; 9 * 16_000]);
        a.push(&vec![0.0; 960]);
        a.push(&vec![1.0; ONSET]);
        assert_eq!(a.pauses().len(), 1);
    }

    #[test]
    fn isolated_positive_frames_and_final_padding_cannot_confirm_speech() {
        let mut a = activity();
        a.push(&[1.0; 4]);
        a.push(&vec![0.0; 32_000]);
        assert_eq!(a.end(), None);
        let mut a = activity();
        a.push(&[1.0]);
        assert!(a.has_pending());
        a.finish();
        assert!(!a.has_pending());
        assert_eq!(a.end(), None);
    }

    #[test]
    fn a_final_partial_frame_keeps_confirmed_speech_and_never_acknowledges_unscored_audio() {
        let mut a = activity();
        a.push(&vec![1.0; ONSET]);
        a.push(&[1.0]);
        assert!(a.has_pending());
        a.finish();
        assert!(!a.has_pending());
        assert_eq!(a.end(), Some(ONSET + 1));
    }

    #[test]
    fn weaker_scores_sustain_confirmed_speech_but_cannot_start_it() {
        let mut onset = 0;
        let mut end = None;
        observe_score(0.5, 0.3, ONSET, ONSET, &mut onset, &mut end);
        assert_eq!(end, None);
        observe_score(0.5, 0.9, ONSET, 2 * ONSET, &mut onset, &mut end);
        assert_eq!(end, Some(2 * ONSET));
        observe_score(0.5, 0.3, ONSET, 3 * ONSET, &mut onset, &mut end);
        assert_eq!(end, Some(3 * ONSET));
        observe_score(
            0.5,
            0.3,
            ONSET,
            3 * ONSET + CONTEXT + 1,
            &mut onset,
            &mut end,
        );
        assert_eq!(end, Some(3 * ONSET));
    }

    #[test]
    fn detector_failure_preserves_all_subsequent_audio() {
        let mut a = activity();
        a.push(&[f32::NAN; 4]);
        a.push(&[0.0; 12]);
        assert_eq!(a.end(), Some(16));
        let mut a = Activity::new(Err(anyhow::anyhow!("unavailable")), 0.5);
        a.push(&[0.0; 12]);
        assert_eq!(a.end(), Some(12));
    }

    fn check_real_detector(threshold: f32, mut make: impl FnMut() -> Box<dyn SpeechScorer>) {
        let pcm = crate::audio_toolkit::read_wav_samples(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../tests/fixtures/synthetic-05s.wav"
        ))
        .unwrap();
        for gain in [1.0, 0.025] {
            let mut a = Activity::new(Ok(make()), threshold);
            for chunk in pcm.chunks(257) {
                a.push(&chunk.iter().map(|s| s * gain).collect::<Vec<_>>());
            }
            a.finish();
            assert!(a.end().is_some(), "lost synthetic speech at gain {gain}");
        }
        let mut a = Activity::new(Ok(make()), threshold);
        a.push(&pcm[..24_000]);
        a.finish();
        assert!(a.end().is_some(), "lost short synthetic phrase");
        let mut a = Activity::new(Ok(make()), threshold);
        a.push(&vec![0.0; 128_000]);
        a.finish();
        assert_eq!(a.end(), None);
    }

    #[test]
    fn earshot_preserves_soft_and_short_synthetic_speech_and_rejects_silence() {
        check_real_detector(0.5, || {
            Box::new(crate::audio_toolkit::EarshotVad::new(0.5).unwrap())
        });
    }

    /// Requires the installed native runtime and bundled VAD model.
    #[test]
    #[ignore]
    fn silero_preserves_soft_and_short_synthetic_speech_and_rejects_silence() {
        check_real_detector(0.3, || {
            Box::new(
                crate::audio_toolkit::SileroVad::new(
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/resources/models/silero-vad-v6.2-F32.gguf"
                    ),
                    0.3,
                )
                .unwrap(),
            )
        });
    }
}
