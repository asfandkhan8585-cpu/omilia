use anyhow::Result;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use super::{check_whole_frames, SpeechScorer, VadFrame, VoiceActivityDetector};
use crate::tinyasr_engine::VadScorer;

pub struct SileroVad {
    session: Mutex<VadScorer>,
    frame_samples: usize,
    threshold: f32,
}

impl SileroVad {
    pub fn new<P: AsRef<Path>>(model_path: P, threshold: f32) -> Result<Self> {
        if !(0.0..=1.0).contains(&threshold) {
            anyhow::bail!("threshold must be between 0.0 and 1.0");
        }
        let scorer = VadScorer::load(model_path.as_ref())?;
        Ok(Self {
            frame_samples: scorer.frame_samples(),
            session: Mutex::new(scorer),
            threshold,
        })
    }
}

impl VoiceActivityDetector for SileroVad {
    fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> Result<VadFrame<'a>> {
        if frame.len() != self.frame_samples {
            anyhow::bail!(
                "expected {} samples, got {}",
                self.frame_samples,
                frame.len()
            );
        }
        if self.score(frame)?[0] > self.threshold {
            Ok(VadFrame::Speech(frame))
        } else {
            Ok(VadFrame::Noise)
        }
    }

    fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    fn reset(&mut self) {
        // Clear the Silero LSTM state and frame context so a new session
        // doesn't inherit recurrent context from the previous recording.
        self.session
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .reset();
    }
}

impl SpeechScorer for SileroVad {
    fn score(&mut self, frames: &[f32]) -> Result<Vec<f32>> {
        check_whole_frames(frames, self.frame_samples)?;
        let scorer = self
            .session
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner);
        frames
            .chunks_exact(self.frame_samples)
            .map(|frame| scorer.score(frame))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs the bundled model (see AGENTS.md); run with `--ignored`.
    #[test]
    #[ignore]
    fn scores_the_same_in_pieces_and_frame_by_frame() {
        let path = std::env::var("OMILIA_TEST_VAD")
            .expect("set OMILIA_TEST_VAD to the decompressed TinyASR Silero model");
        let mut vad = SileroVad::new(&path, 0.3).unwrap();
        let frame = vad.frame_samples();
        let pcm: Vec<f32> = (0..frame * 600)
            .map(|i| (i as f32 * 0.013).sin() * (i as f32 * 0.0007).cos() * 0.2)
            .collect();
        let whole = vad.score(&pcm).unwrap();
        assert_eq!(whole.len(), 600);

        let mut pieces = SileroVad::new(&path, 0.3).unwrap();
        let mut scored = pieces.score(&pcm[..frame * 250]).unwrap();
        scored.extend(pieces.score(&pcm[frame * 250..]).unwrap());
        assert_eq!(scored, whole);

        let mut by_frame = SileroVad::new(&path, 0.3).unwrap();
        let fed: Vec<f32> = pcm
            .chunks(frame)
            .flat_map(|chunk| by_frame.score(chunk).unwrap())
            .collect();
        assert_eq!(fed, whole);

        assert!(vad.score(&pcm[..frame + 1]).is_err());
    }
}
