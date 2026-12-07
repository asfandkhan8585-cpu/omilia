use super::{AudioFrameCallback, CaptureSink, CaptureVad, LevelCallback, VadPolicy};
use crate::audio_toolkit::vad::{VadFrame, VoiceActivityDetector};
use handy_recorder::{AudioChunk, Sink};
use std::sync::{mpsc, Arc, Mutex};

/// Keeps frames whose first sample is non-zero, and records how the sink
/// configured it.
#[derive(Default)]
struct ScriptedVad {
    frame_samples: usize,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

impl VoiceActivityDetector for ScriptedVad {
    fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> anyhow::Result<VadFrame<'a>> {
        Ok(if frame[0] != 0.0 {
            VadFrame::Speech(frame)
        } else {
            VadFrame::Noise
        })
    }

    fn frame_samples(&self) -> usize {
        self.frame_samples
    }

    fn set_hangover_frames(&mut self, frames: usize) {
        *self.hangover.lock().unwrap() = Some(frames);
    }

    fn reset(&mut self) {
        *self.resets.lock().unwrap() += 1;
    }
}

const FRAME: usize = 4;

struct Harness {
    sink: CaptureSink,
    ready: mpsc::Receiver<()>,
    fed: Arc<Mutex<Vec<f32>>>,
    hangover: Arc<Mutex<Option<usize>>>,
    resets: Arc<Mutex<usize>>,
}

fn harness(policy: VadPolicy) -> Harness {
    harness_with_frame_samples(policy, FRAME)
}

fn harness_with_frame_samples(policy: VadPolicy, frame_samples: usize) -> Harness {
    harness_with_optional_detector(policy, frame_samples, true)
}

fn harness_with_optional_detector(
    policy: VadPolicy,
    frame_samples: usize,
    with_detector: bool,
) -> Harness {
    let vad = ScriptedVad {
        frame_samples,
        ..Default::default()
    };
    let hangover = Arc::clone(&vad.hangover);
    let resets = Arc::clone(&vad.resets);
    let fed = Arc::new(Mutex::new(Vec::new()));
    let on_audio: AudioFrameCallback = {
        let fed = Arc::clone(&fed);
        Arc::new(move |frame: &[f32]| fed.lock().unwrap().extend_from_slice(frame))
    };
    let on_levels: LevelCallback = Arc::new(|_| {});
    let (ready_tx, ready) = mpsc::channel();
    let sink = CaptureSink::new(
        with_detector.then(|| CaptureVad::new(Box::new(vad), 10, 20)),
        policy,
        on_levels,
        on_audio,
        ready_tx,
        None,
    );
    Harness {
        sink,
        ready,
        fed,
        hangover,
        resets,
    }
}

fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
    AudioChunk {
        samples,
        sample_rate: 16_000,
        channels: 1,
        valid_frames,
    }
}

#[test]
fn readiness_fires_once_on_the_first_chunk() {
    let mut h = harness(VadPolicy::Disabled);
    assert!(h.ready.try_recv().is_err());

    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));

    assert!(h.ready.try_recv().is_ok());
    // The sender is gone after the first chunk, so a second signal can't come.
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
}

#[test]
fn readiness_waiter_wakes_when_a_recording_ends_without_audio() {
    let h = harness(VadPolicy::Offline);
    let _ = h.sink.finish();
    assert!(h.ready.recv().is_err());
}

#[test]
fn disabled_vad_keeps_every_real_sample_and_drops_padding() {
    let mut h = harness(VadPolicy::Disabled);
    h.sink.process_chunk(chunk(&[1.0, 0.0, 2.0, 0.0], FRAME));
    // Final chunk: one real frame, three of zero padding.
    h.sink.process_chunk(chunk(&[3.0, 0.0, 0.0, 0.0], 1));

    let expected = vec![1.0, 0.0, 2.0, 0.0, 3.0];
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
    assert_eq!(
        *h.resets.lock().unwrap(),
        0,
        "a disabled policy leaves VAD alone"
    );
}

#[test]
fn a_recording_of_only_zeros_is_silent_input() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    assert!(h.sink.finish().input_silent);
}

#[test]
fn a_recording_stopped_before_any_audio_is_not_silent_input() {
    // A quick tap that ends before the device delivers its first chunk says
    // nothing about the microphone.
    let h = harness(VadPolicy::Offline);
    assert!(!h.sink.finish().input_silent);
}

#[test]
fn sound_counts_even_when_vad_drops_it() {
    let mut h = harness(VadPolicy::Offline);
    // Noise to the detector (its first sample is zero), but not silence.
    h.sink.process_chunk(chunk(&[0.0, 0.01, 0.0, 0.0], FRAME));
    let captured = h.sink.finish();
    assert!(captured.samples.is_empty());
    assert!(!captured.input_silent);
}

#[test]
fn vad_keeps_speech_frames_only() {
    let mut h = harness(VadPolicy::Offline);
    h.sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[2.0; FRAME], FRAME));

    let expected = [[1.0; FRAME], [2.0; FRAME]].concat();
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(h.sink.finish().samples, expected);
}

#[test]
fn each_recording_resets_the_detector_with_its_policys_hangover() {
    let offline = harness(VadPolicy::Offline);
    assert_eq!(*offline.hangover.lock().unwrap(), Some(10));
    assert_eq!(*offline.resets.lock().unwrap(), 1);

    let streaming = harness(VadPolicy::Streaming);
    assert_eq!(*streaming.hangover.lock().unwrap(), Some(20));
    assert_eq!(*streaming.resets.lock().unwrap(), 1);
}

#[test]
fn finish_returns_the_detector_for_the_next_recording() {
    let h = harness(VadPolicy::Offline);
    let captured = h.sink.finish();
    let vad = captured
        .vad
        .expect("a filtered recording returns its detector");
    assert_eq!(vad.frame_samples(), FRAME);
    assert_eq!(vad.hangover_for(VadPolicy::Streaming), 20);

    let (ready_tx, _ready) = mpsc::channel();
    let mut next = CaptureSink::new(
        Some(vad),
        VadPolicy::Streaming,
        Arc::new(|_| {}),
        Arc::new(|_| {}),
        ready_tx,
        None,
    );
    assert_eq!(*h.resets.lock().unwrap(), 2);
    assert_eq!(*h.hangover.lock().unwrap(), Some(20));
    next.process_chunk(chunk(&[2.0; FRAME], FRAME));
    assert_eq!(next.finish().samples, vec![2.0; FRAME]);
}

#[test]
fn streaming_raw_forwards_scripted_vad_noise_and_excludes_recorder_padding() {
    let mut h = harness(VadPolicy::StreamingRaw);
    // ScriptedVad would reject these first two frames as noise.
    h.sink.process_chunk(chunk(&[0.0, 0.25, 0.5, 0.75], FRAME));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    h.sink.process_chunk(chunk(&[1.0, 2.0, 0.0, 0.0], 2));
    let expected = vec![0.0, 0.25, 0.5, 0.75, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0];
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(*h.resets.lock().unwrap(), 0);
    assert_eq!(*h.hangover.lock().unwrap(), None);
    let captured = h.sink.finish();
    assert_eq!(captured.samples, expected);
    assert!(!captured.input_silent);
}

#[test]
fn streaming_raw_caps_fallback_at_five_minutes_but_forwards_all_real_samples() {
    const CAP: usize = 4_800_000;
    const FRAME_SAMPLES: usize = 16_000;
    let mut h = harness_with_optional_detector(VadPolicy::StreamingRaw, FRAME_SAMPLES, false);
    let expected: Vec<f32> = (0..CAP + FRAME_SAMPLES + 5).map(|n| n as f32).collect();
    // Leave three fallback slots, then cross the cap inside the next frame.
    let before_cap = CAP - 3;
    for real in expected[..before_cap].chunks(FRAME_SAMPLES) {
        let mut padded = vec![0.0; FRAME_SAMPLES];
        padded[..real.len()].copy_from_slice(real);
        h.sink.process_chunk(chunk(&padded, real.len()));
    }
    assert_eq!(h.sink.samples.len(), before_cap);
    assert_eq!(*h.fed.lock().unwrap(), expected[..before_cap]);
    for real in expected[before_cap..].chunks(FRAME_SAMPLES) {
        let mut padded = vec![0.0; FRAME_SAMPLES];
        padded[..real.len()].copy_from_slice(real);
        h.sink.process_chunk(chunk(&padded, real.len()));
        assert_eq!(h.sink.samples.len(), CAP);
    }
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert_eq!(*h.resets.lock().unwrap(), 0);
    let captured = h.sink.finish();
    assert_eq!(captured.samples.len(), CAP);
    assert_eq!(captured.samples, expected[..CAP]);
    assert!(!captured.input_silent);
}

#[test]
fn disabled_primary_batch_preserves_audio_beyond_the_live_recovery_cap() {
    const LIVE_RECOVERY_CAP: usize = 4_800_000;
    const FRAME_SAMPLES: usize = 16_000;
    let mut h = harness_with_optional_detector(VadPolicy::Disabled, FRAME_SAMPLES, false);
    let expected: Vec<f32> = (0..LIVE_RECOVERY_CAP + FRAME_SAMPLES + 5)
        .map(|n| n as f32)
        .collect();
    for real in expected.chunks(FRAME_SAMPLES) {
        let mut padded = vec![0.0; FRAME_SAMPLES];
        padded[..real.len()].copy_from_slice(real);
        h.sink.process_chunk(chunk(&padded, real.len()));
    }
    assert_eq!(*h.fed.lock().unwrap(), expected);
    assert!(h.ready.try_recv().is_ok());
    let captured = h.sink.finish();
    assert_eq!(captured.samples, expected);
    assert!(captured.samples.len() > LIVE_RECOVERY_CAP);
    assert!(captured.vad.is_none());
    assert!(!captured.input_silent);
}

#[test]
fn detector_free_raw_capture_is_ready_on_silence_and_preserves_the_final_tail() {
    let mut h = harness_with_optional_detector(VadPolicy::StreamingRaw, FRAME, false);
    assert!(h.sink.vad.is_none());
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Empty));
    h.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    assert!(h.ready.try_recv().is_ok());
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    h.sink.process_chunk(chunk(&[0.0, 0.01, -0.02, 0.0], FRAME));
    h.sink.process_chunk(chunk(&[0.03, 0.04, 0.0, 0.0], 2));
    let expected = vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.01, -0.02, 0.0, 0.03, 0.04];
    assert_eq!(*h.fed.lock().unwrap(), expected);
    let captured = h.sink.finish();
    assert_eq!(captured.samples, expected);
    assert!(captured.vad.is_none());
    assert!(!captured.input_silent);
}

#[test]
fn detector_free_quick_tap_disconnects_readiness_without_claiming_silent_input() {
    let h = harness_with_optional_detector(VadPolicy::StreamingRaw, FRAME, false);
    let captured = h.sink.finish();
    assert_eq!(h.ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert!(captured.samples.is_empty());
    assert!(captured.vad.is_none());
    assert!(!captured.input_silent);
}

#[test]
fn detector_free_sessions_do_not_share_audio_or_readiness() {
    let mut first = harness_with_optional_detector(VadPolicy::StreamingRaw, FRAME, false);
    first.sink.process_chunk(chunk(&[1.0; FRAME], FRAME));
    assert!(first.ready.try_recv().is_ok());
    assert_eq!(first.sink.finish().samples, vec![1.0; FRAME]);

    let mut next = harness_with_optional_detector(VadPolicy::StreamingRaw, FRAME, false);
    assert_eq!(next.ready.try_recv(), Err(mpsc::TryRecvError::Empty));
    next.sink.process_chunk(chunk(&[0.0; FRAME], FRAME));
    assert!(next.ready.try_recv().is_ok());
    let captured = next.sink.finish();
    assert_eq!(captured.samples, vec![0.0; FRAME]);
    assert!(captured.input_silent);
}

#[test]
fn raw_microphone_delivery_and_levels_continue_through_a_long_pause_and_model_failure() {
    const FRAME_SAMPLES: usize = 512;
    const PHASE_FRAMES: usize = 625; // Twenty seconds at 16 kHz.
    let fed = Arc::new(Mutex::new(Vec::new()));
    let levels = Arc::new(Mutex::new(0_usize));
    let model_failed = Arc::new(Mutex::new(false));
    let successful_model_feeds = Arc::new(Mutex::new(0_usize));
    let (tx, ready) = mpsc::channel();
    let mut sink = CaptureSink::new(
        None,
        VadPolicy::StreamingRaw,
        {
            let levels = Arc::clone(&levels);
            Arc::new(move |_| *levels.lock().unwrap() += 1)
        },
        {
            let fed = Arc::clone(&fed);
            let model_failed = Arc::clone(&model_failed);
            let successful_model_feeds = Arc::clone(&successful_model_feeds);
            Arc::new(move |frame| {
                // A recognizer failure affects only recognition; it must never
                // stop accepting audio into the live delivery/recovery path.
                fed.lock().unwrap().extend_from_slice(frame);
                if !*model_failed.lock().unwrap() {
                    *successful_model_feeds.lock().unwrap() += 1;
                }
            })
        },
        tx,
        None,
    );
    let mut expected = Vec::with_capacity(3 * PHASE_FRAMES * FRAME_SAMPLES);
    for phase in 0..3 {
        let sample = match phase {
            0 => 0.2,
            1 => 0.0,
            _ => 0.00001,
        };
        let frame = vec![sample; FRAME_SAMPLES];
        for _ in 0..PHASE_FRAMES {
            sink.process_chunk(chunk(&frame, FRAME_SAMPLES));
            expected.extend_from_slice(&frame);
        }
        assert_eq!(fed.lock().unwrap().len(), expected.len());
        assert_eq!(*levels.lock().unwrap(), (phase + 1) * PHASE_FRAMES);
        if phase == 0 {
            assert!(ready.try_recv().is_ok());
            *model_failed.lock().unwrap() = true;
        }
    }
    assert_eq!(*successful_model_feeds.lock().unwrap(), PHASE_FRAMES);
    assert_eq!(ready.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(*fed.lock().unwrap(), expected);
    let captured = sink.finish();
    assert_eq!(captured.samples, expected);
    assert_eq!(captured.samples.len(), 60 * 16_000);
    assert!(!captured.input_silent);
}
