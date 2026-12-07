//! Keep a short, memory-only lead-in while an open microphone is idle.
//! All work runs on handy-recorder's delivery thread or the start caller.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use handy_recorder::{AudioChunk, Sink};

use super::CaptureSink;

const HISTORY_SAMPLES: usize = 16_000;
// Include the block around key-down, allowing for device/delivery buffering.
const ONSET_MARGIN: Duration = Duration::from_millis(150);

struct Frame {
    received_at: Instant,
    samples: Vec<f32>,
    valid_frames: usize,
}

#[derive(Default)]
struct State {
    history: VecDeque<Frame>,
    history_samples: usize,
    active: Option<CaptureSink>,
}

/// Shared only with the recorder delivery thread, never its hardware callback.
#[derive(Clone, Default)]
pub struct WarmCapture(Arc<Mutex<State>>);

impl WarmCapture {
    /// Atomically replay the lead-in and hand off to live capture. Frames cannot
    /// overtake the history or appear twice. A rejected start returns its VAD.
    pub fn begin(
        &self,
        mut sink: CaptureSink,
        key_down: Instant,
    ) -> Result<(), (Box<CaptureSink>, &'static str)> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state.active.is_some() {
            return Err((Box::new(sink), "Recorder capture is already active"));
        }
        let cutoff = key_down.checked_sub(ONSET_MARGIN).unwrap_or(key_down);
        // Replay runs on the start caller, outside the recorder's usual sink
        // panic boundary. Keep a faulty callback from killing the coordinator.
        let replay = catch_unwind(AssertUnwindSafe(|| {
            for frame in state.history.drain(..) {
                if frame.received_at >= cutoff {
                    sink.process_chunk(AudioChunk {
                        samples: &frame.samples,
                        valid_frames: frame.valid_frames,
                        sample_rate: 16_000,
                        channels: 1,
                    });
                }
            }
        }));
        state.history_samples = 0;
        if replay.is_err() {
            return Err((
                Box::new(sink),
                "Buffered microphone audio processing panicked",
            ));
        }
        state.active = Some(sink);
        Ok(())
    }

    /// Call only after recorder.stop() has drained the hardware/resampler tail.
    pub fn take(&self) -> Option<CaptureSink> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active
            .take()
    }

    fn process_at(&self, chunk: AudioChunk<'_>, received_at: Instant) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sink) = &mut state.active {
            sink.process_chunk(chunk);
            return;
        }
        // The configured recorder delivers 16 kHz mono, at most 512 samples.
        // Bound idle storage even if a future caller sends a larger block.
        if chunk.samples.len() > HISTORY_SAMPLES || chunk.valid_frames == 0 {
            return;
        }
        while state.history_samples + chunk.samples.len() > HISTORY_SAMPLES {
            if let Some(old) = state.history.pop_front() {
                state.history_samples -= old.samples.len();
            } else {
                break;
            }
        }
        state.history_samples += chunk.samples.len();
        state.history.push_back(Frame {
            received_at,
            samples: chunk.samples.to_vec(),
            valid_frames: chunk.valid_frames,
        });
    }
}

impl Sink for WarmCapture {
    fn process_chunk(&mut self, chunk: AudioChunk<'_>) {
        self.process_at(chunk, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_toolkit::audio::VadPolicy;
    use std::sync::mpsc;

    fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
        AudioChunk {
            samples,
            valid_frames,
            sample_rate: 16_000,
            channels: 1,
        }
    }

    fn sink() -> (CaptureSink, mpsc::Receiver<()>, Arc<Mutex<Vec<f32>>>) {
        let (tx, rx) = mpsc::channel();
        let fed = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::clone(&fed);
        (
            CaptureSink::new(
                None,
                VadPolicy::Disabled,
                Arc::new(|_| {}),
                Arc::new(move |frame| output.lock().unwrap().extend_from_slice(frame)),
                tx,
                None,
            ),
            rx,
            fed,
        )
    }

    #[test]
    fn keydown_audio_survives_delayed_start_and_decoder_consumption_in_order() {
        let warm = WarmCapture::default();
        let key_down = Instant::now();
        warm.process_at(chunk(&[99.0; 4], 4), key_down - Duration::from_secs(2));
        warm.process_at(chunk(&[1.0; 4], 4), key_down - Duration::from_millis(20));
        warm.process_at(chunk(&[2.0; 4], 4), key_down + Duration::from_millis(60));
        let (sink, ready, fed) = sink();
        assert!(ready.try_recv().is_err());
        assert!(warm.begin(sink, key_down).is_ok());
        assert!(ready.try_recv().is_ok());
        warm.process_at(
            chunk(&[3.0, 0.0, 0.0, 0.0], 1),
            key_down + Duration::from_millis(100),
        );
        let expected = vec![1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0, 3.0];
        assert_eq!(warm.take().unwrap().finish().samples, expected);
        assert_eq!(*fed.lock().unwrap(), expected);
    }

    #[test]
    fn idle_history_is_bounded_and_never_fed_to_asr_until_start() {
        let warm = WarmCapture::default();
        let now = Instant::now();
        for _ in 0..100 {
            warm.process_at(chunk(&[0.5; 512], 512), now);
        }
        assert!(warm.0.lock().unwrap().history_samples <= HISTORY_SAMPLES);
        assert!(warm.take().is_none());
        let (sink, _, fed) = sink();
        assert!(fed.lock().unwrap().is_empty());
        assert!(warm.begin(sink, now).is_ok());
        assert!(!fed.lock().unwrap().is_empty());
    }

    #[test]
    fn cancelled_or_finished_session_never_reappears_in_the_next_take() {
        let warm = WarmCapture::default();
        let now = Instant::now();
        let (first, _, _) = sink();
        assert!(warm.begin(first, now).is_ok());
        warm.process_at(chunk(&[1.0; 4], 4), now);
        let (duplicate, _, _) = sink();
        assert!(warm.begin(duplicate, now).is_err());
        drop(warm.take());
        warm.process_at(chunk(&[2.0; 4], 4), now);
        let (next, _, _) = sink();
        assert!(warm.begin(next, now).is_ok());
        assert_eq!(warm.take().unwrap().finish().samples, vec![2.0; 4]);
    }

    #[test]
    fn empty_or_stale_history_cannot_signal_readiness() {
        let warm = WarmCapture::default();
        let now = Instant::now();
        warm.process_at(chunk(&[1.0; 4], 4), now - Duration::from_secs(2));
        let (sink, ready, _) = sink();
        assert!(warm.begin(sink, now).is_ok());
        assert!(ready.try_recv().is_err());
        assert!(warm.take().unwrap().finish().samples.is_empty());
        assert!(ready.recv().is_err());
    }

    #[test]
    fn replay_panic_does_not_poison_capture_or_disable_the_next_start() {
        let warm = WarmCapture::default();
        let now = Instant::now();
        warm.process_at(chunk(&[1.0; 4], 4), now);
        let (tx, _) = mpsc::channel();
        let faulty = CaptureSink::new(
            None,
            VadPolicy::Disabled,
            Arc::new(|_| {}),
            Arc::new(|_| panic!("faulty replay callback")),
            tx,
            None,
        );
        let (_, message) = warm.begin(faulty, now).err().unwrap();
        assert!(message.contains("panicked"));
        assert!(!warm.0.is_poisoned());
        assert_eq!(warm.0.lock().unwrap().history_samples, 0);
        let (next, _, _) = sink();
        assert!(warm.begin(next, now).is_ok());
        warm.process_at(chunk(&[2.0; 4], 4), now);
        assert_eq!(warm.take().unwrap().finish().samples, vec![2.0; 4]);
    }
}

#[cfg(test)]
#[path = "warm_tests.rs"]
mod regression_tests;
