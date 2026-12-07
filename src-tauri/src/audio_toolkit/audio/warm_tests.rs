use super::*;
use crate::audio_toolkit::audio::VadPolicy;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
    AudioChunk {
        samples,
        valid_frames,
        sample_rate: 16_000,
        channels: 1,
    }
}

fn counted_sink(policy: VadPolicy) -> (CaptureSink, Arc<AtomicUsize>) {
    let (ready, _) = mpsc::channel();
    let fed = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&fed);
    (
        CaptureSink::new(
            None,
            policy,
            Arc::new(|_| {}),
            Arc::new(move |frame| {
                count.fetch_add(frame.len(), Ordering::Relaxed);
            }),
            ready,
            None,
        ),
        fed,
    )
}

#[test]
fn concurrent_delivery_cannot_overtake_or_duplicate_the_replayed_onset() {
    let warm = WarmCapture::default();
    let now = Instant::now();
    warm.process_at(chunk(&[1.0; 4], 4), now);
    warm.process_at(chunk(&[2.0; 4], 4), now);

    let (ready_tx, _) = mpsc::channel();
    let (replaying_tx, replaying_rx) = mpsc::channel();
    let (resume_tx, resume_rx) = mpsc::channel();
    let resume_rx = Mutex::new(resume_rx);
    let fed = Arc::new(Mutex::new(Vec::new()));
    let output = Arc::clone(&fed);
    let sink = CaptureSink::new(
        None,
        VadPolicy::StreamingRaw,
        Arc::new(|_| {}),
        Arc::new(move |frame| {
            output.lock().unwrap().extend_from_slice(frame);
            if frame[0] == 1.0 {
                replaying_tx.send(()).unwrap();
                resume_rx
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
        }),
        ready_tx,
        None,
    );
    let arming = warm.clone();
    let starter = std::thread::spawn(move || assert!(arming.begin(sink, now).is_ok()));
    replaying_rx.recv_timeout(Duration::from_secs(5)).unwrap();

    let delivery = warm.clone();
    let (attempting_tx, attempting_rx) = mpsc::channel();
    let producer = std::thread::spawn(move || {
        attempting_tx.send(()).unwrap();
        delivery.process_at(chunk(&[3.0, 4.0, 0.0, 0.0], 2), now);
    });
    attempting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    resume_tx.send(()).unwrap();
    starter.join().unwrap();
    producer.join().unwrap();

    let expected = vec![1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0, 3.0, 4.0];
    assert_eq!(*fed.lock().unwrap(), expected);
    assert_eq!(warm.take().unwrap().finish().samples, expected);
}

#[test]
fn two_hundred_stop_or_cancel_cycles_keep_the_next_take_independent() {
    let warm = WarmCapture::default();
    let now = Instant::now();
    for take in 1..=200 {
        let value = take as f32;
        warm.process_at(chunk(&[value; 4], 4), now);
        let (sink, fed) = counted_sink(VadPolicy::StreamingRaw);
        assert!(warm.begin(sink, now).is_ok());
        warm.process_at(chunk(&[value, value, 0.0, 0.0], 2), now);
        let stopped = warm.take().unwrap();
        assert_eq!(fed.load(Ordering::Relaxed), 6);
        if take % 2 == 0 {
            // Cancellation discards the detached sink after capture has drained.
            drop(stopped);
        } else {
            assert_eq!(stopped.finish().samples, vec![value; 6]);
        }
        assert!(warm.take().is_none());
        assert_eq!(warm.0.lock().unwrap().history_samples, 0);
    }
}

#[test]
fn warm_handoff_preserves_live_recovery_cap_and_full_qwen_primary_audio() {
    const LIVE_CAP: usize = 16_000 * 60 * 5;
    let now = Instant::now();
    for policy in [VadPolicy::StreamingRaw, VadPolicy::Disabled] {
        let warm = WarmCapture::default();
        warm.process_at(chunk(&[0.1; 16_000], 16_000), now);
        let (sink, fed) = counted_sink(policy);
        assert!(warm.begin(sink, now).is_ok());
        for _ in 0..300 {
            warm.process_at(chunk(&[0.2; 16_000], 16_000), now);
        }
        warm.process_at(chunk(&[0.3; 16], 5), now);
        let captured = warm.take().unwrap().finish();
        assert_eq!(fed.load(Ordering::Relaxed), LIVE_CAP + 16_000 + 5);
        assert_eq!(&captured.samples[..16_000], &[0.1; 16_000]);
        assert_eq!(captured.samples[16_000], 0.2);
        if policy == VadPolicy::StreamingRaw {
            assert_eq!(captured.samples.len(), LIVE_CAP);
            assert_eq!(captured.samples.last(), Some(&0.2));
        } else {
            assert_eq!(captured.samples.len(), LIVE_CAP + 16_000 + 5);
            assert_eq!(&captured.samples[captured.samples.len() - 5..], &[0.3; 5]);
        }
        assert!(!captured.input_silent);
    }
}
