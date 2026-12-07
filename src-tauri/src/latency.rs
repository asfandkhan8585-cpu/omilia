//! Local, monotonic dictation measurements. No audio or transcript is retained.
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use tauri::{AppHandle, Manager, State};
use tauri_specta::Event;

#[derive(Clone, Debug, Serialize, Deserialize, Type)]
pub struct LatencyReport {
    pub session_id: u64,
    // Timestamps relative to coordinator input ingress, in milliseconds.
    pub key_down: f64,
    pub first_audio: Option<f64>,
    pub first_partial: Option<f64>,
    pub key_up: Option<f64>,
    pub final_text: Option<f64>,
    pub text_injected: Option<f64>,
    pub audio_ms: f64,
    pub first_partial_ms: Option<f64>,
    pub tail_ms: Option<f64>,
    pub inject_ms: Option<f64>,
    pub total_after_release_ms: Option<f64>,
    pub partial_count: u64,
    pub stream_mode: bool,
    pub fallback_used: bool,
}

impl Event for LatencyReport {
    const NAME: &'static str = "latency_report";
}

#[derive(Clone)]
pub struct LatencySession(Arc<Mutex<Timeline>>);

struct Timeline {
    id: u64,
    start: Instant,
    first_audio: Option<Instant>,
    first_partial: Option<Instant>,
    release: Option<Instant>,
    final_text: Option<Instant>,
    injected: Option<Instant>,
    samples: usize,
    partial_count: u64,
    stream_mode: bool,
    fallback_used: bool,
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|e| e.into_inner())
}

impl LatencySession {
    pub fn new(id: u64, start: Instant) -> Self {
        log::debug!("dictation_timestamp session_id={id} key_down=0");
        Self(Arc::new(Mutex::new(Timeline {
            id,
            start,
            first_audio: None,
            first_partial: None,
            release: None,
            final_text: None,
            injected: None,
            samples: 0,
            partial_count: 0,
            stream_mode: false,
            fallback_used: false,
        })))
    }

    /// Called on the recorder delivery thread, before VAD (never the hardware callback).
    pub fn audio(&self, samples: usize) {
        if samples == 0 {
            return;
        }
        let mut t = lock(&self.0);
        if t.first_audio.is_none() {
            t.first_audio = Some(Instant::now());
        }
        t.samples += samples;
    }

    pub fn partial(&self) {
        let mut t = lock(&self.0);
        t.first_partial.get_or_insert_with(Instant::now);
        t.partial_count += 1;
    }

    pub fn stream_started(&self) {
        lock(&self.0).stream_mode = true;
    }
    pub fn fallback(&self) {
        lock(&self.0).fallback_used = true;
    }
    pub fn release(&self, at: Instant) {
        lock(&self.0).release = Some(at);
    }
    pub fn final_text(&self) {
        lock(&self.0).final_text = Some(Instant::now());
    }
    pub fn injected(&self, at: Instant) {
        lock(&self.0).injected = Some(at);
    }

    pub(crate) fn audio_samples(&self) -> usize {
        lock(&self.0).samples
    }

    pub(crate) fn report(&self) -> LatencyReport {
        let t = lock(&self.0);
        let ms = |at: Instant| at.saturating_duration_since(t.start).as_secs_f64() * 1000.0;
        let elapsed = |end: Option<Instant>, begin: Option<Instant>| {
            end.zip(begin)
                .map(|(end, begin)| end.saturating_duration_since(begin).as_secs_f64() * 1000.0)
        };
        LatencyReport {
            session_id: t.id,
            key_down: 0.0,
            first_audio: t.first_audio.map(ms),
            first_partial: t.first_partial.map(ms),
            key_up: t.release.map(ms),
            final_text: t.final_text.map(ms),
            text_injected: t.injected.map(ms),
            audio_ms: t.samples as f64 / 16.0,
            first_partial_ms: t.first_partial.map(ms),
            tail_ms: elapsed(t.final_text, t.release),
            inject_ms: elapsed(t.injected, t.final_text),
            total_after_release_ms: elapsed(t.injected, t.release),
            partial_count: t.partial_count,
            stream_mode: t.stream_mode,
            fallback_used: t.fallback_used,
        }
    }
}

#[derive(Default)]
pub struct LatencyStore {
    active: Mutex<Option<LatencySession>>,
    history: Mutex<VecDeque<LatencyReport>>,
}

impl LatencyStore {
    pub fn begin(&self, session: LatencySession) {
        *lock(&self.active) = Some(session);
    }
    pub fn take(&self) -> Option<LatencySession> {
        lock(&self.active).take()
    }
    fn history(&self, n: usize) -> Vec<LatencyReport> {
        lock(&self.history)
            .iter()
            .rev()
            .take(n.min(50))
            .cloned()
            .collect()
    }
    fn save(&self, report: LatencyReport) {
        let mut history = lock(&self.history);
        if history.len() == 50 {
            history.pop_front();
        }
        history.push_back(report);
    }
}

/// Ownership follows the final paste thread so every terminal path reports once.
pub struct LatencyGuard(pub AppHandle, pub Option<LatencySession>);
impl Drop for LatencyGuard {
    fn drop(&mut self) {
        if let Some(session) = &self.1 {
            let report = session.report();
            log::debug!("dictation_timestamps: {report:?}");
            self.0.state::<LatencyStore>().save(report.clone());
            if let Err(e) = report.emit(&self.0) {
                log::warn!("Failed to emit latency report: {e}");
            }
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_latency_history(n: usize, store: State<'_, LatencyStore>) -> Vec<LatencyReport> {
    store.history(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn reports_monotonic_intervals_and_absent_stages() {
        let start = Instant::now();
        let session = LatencySession::new(7, start);
        {
            let mut t = lock(&session.0);
            t.samples = 80_000;
            t.first_audio = Some(start + Duration::from_millis(10));
            t.first_partial = Some(start + Duration::from_millis(180));
            t.release = Some(start + Duration::from_secs(5));
            t.final_text = Some(start + Duration::from_millis(5100));
            t.injected = Some(start + Duration::from_millis(5130));
        }
        let report = session.report();
        assert_eq!(report.audio_ms, 5000.0);
        assert_eq!(report.first_partial_ms, Some(180.0));
        assert_eq!(report.tail_ms, Some(100.0));
        assert_eq!(report.inject_ms, Some(30.0));
        assert_eq!(report.total_after_release_ms, Some(130.0));
        let missing = LatencySession::new(8, start).report();
        assert_eq!(missing.tail_ms, None);
        assert_eq!(missing.first_partial_ms, None);
        assert_eq!(missing.total_after_release_ms, None);
    }

    #[test]
    fn history_caps_orders_and_isolates_sessions() {
        let store = LatencyStore::default();
        let old = LatencySession::new(1, Instant::now());
        store.begin(old.clone());
        let detached = store.take().unwrap();
        store.begin(LatencySession::new(2, Instant::now()));
        detached.partial();
        detached.stream_started();
        detached.fallback();
        assert_eq!(old.report().partial_count, 1);
        assert!(old.report().stream_mode && old.report().fallback_used);
        assert_eq!(store.take().unwrap().report().partial_count, 0);
        for id in 0..55 {
            store.save(LatencySession::new(id, Instant::now()).report());
        }
        assert_eq!(store.history(100).len(), 50);
        assert_eq!(store.history(1)[0].session_id, 54);
        assert_eq!(store.history(100)[49].session_id, 5);
        assert!(store.history(0).is_empty());
    }

    #[test]
    fn capture_latency_counts_noise_before_vad_and_excludes_padding() {
        use crate::audio_toolkit::vad::{VadFrame, VoiceActivityDetector};
        use crate::audio_toolkit::{CaptureSink, CaptureVad, VadPolicy};
        use handy_recorder::{AudioChunk, Sink};
        use std::sync::mpsc;

        struct FirstSampleVad;
        impl VoiceActivityDetector for FirstSampleVad {
            fn push_frame<'a>(&'a mut self, frame: &'a [f32]) -> anyhow::Result<VadFrame<'a>> {
                Ok(if frame[0] == 0.0 {
                    VadFrame::Noise
                } else {
                    VadFrame::Speech(frame)
                })
            }
            fn frame_samples(&self) -> usize {
                4
            }
            fn set_hangover_frames(&mut self, _frames: usize) {}
            fn reset(&mut self) {}
        }

        let session = LatencySession::new(10, Instant::now());
        let (ready, _receiver) = mpsc::channel();
        let mut sink = CaptureSink::new(
            Some(CaptureVad::new(Box::new(FirstSampleVad), 0, 0)),
            VadPolicy::Offline,
            Arc::new(|_| {}),
            Arc::new(|_| {}),
            ready,
            Some(session.clone()),
        );
        fn chunk(samples: &[f32], valid_frames: usize) -> AudioChunk<'_> {
            AudioChunk {
                samples,
                sample_rate: 16_000,
                channels: 1,
                valid_frames,
            }
        }
        sink.process_chunk(chunk(&[0.0; 4], 0));
        assert_eq!(session.report().first_audio, None);
        sink.process_chunk(chunk(&[0.0, 0.01, 0.0, 0.0], 4));
        let first_audio = session.report().first_audio;
        assert!(first_audio.is_some());
        assert_eq!(session.report().audio_ms, 4.0 / 16.0);
        sink.process_chunk(chunk(&[1.0, 0.0, 0.0, 0.0], 1));
        assert_eq!(
            sink.finish().samples.len(),
            4,
            "VAD emits the padded speech frame"
        );
        assert_eq!(session.report().audio_ms, 5.0 / 16.0);
        assert_eq!(session.report().first_audio, first_audio);
        assert_eq!(session.report().first_partial, None);
    }
}
