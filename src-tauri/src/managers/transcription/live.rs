//! TinyASR live decode with tentative preview and final-only output.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use crate::engine_supervisor::StreamOptions;
use log::{error, info};

use super::{
    emit_stream_text, lock_perf, LiveOutput, RunOutcome, RunSetup, StreamPerf,
    TranscriptionManager, WorkerReply,
};
use crate::engine_supervisor::{EngineError, LoadedInfo, StreamHandle, StreamProgress};
use crate::settings::AppSettings;

/// One recording's live decode.
pub(super) struct LiveSession<'a> {
    stream: StreamSession<'a>,
    setup: RunSetup,
}

type Decoded = (String, Option<String>);

impl<'a> LiveSession<'a> {
    pub(super) fn begin(
        tm: &'a TranscriptionManager,
        info: &LoadedInfo,
        model_id: &str,
        latency: crate::latency::LatencySession,
        settings: &AppSettings,
        language: crate::language_detection::LanguageDecision,
    ) -> Option<Self> {
        let setup = super::run_setup(info, settings, language);
        let stream = StreamSession::begin(tm, info, &setup, model_id, latency)?;
        Some(Self { stream, setup })
    }

    pub(super) fn feed(&mut self, pcm: Vec<f32>) {
        self.stream.feed(pcm);
    }

    pub(super) fn received_samples(&self) -> usize {
        lock_perf(&self.stream.perf).streamed_samples as usize
    }

    pub(super) fn finish(self) -> WorkerReply {
        Ok(self
            .stream
            .finish()?
            .map(|(text, model_detected_language)| {
                LiveOutput::Native(Box::new(RunOutcome {
                    setup: self.setup,
                    text,
                    model_detected_language,
                }))
            }))
    }
}

/// A stream the model decodes as audio arrives, with preview text emitted
/// to the overlay.
struct StreamSession<'a> {
    tm: &'a TranscriptionManager,
    model_id: String,
    stream: StreamHandle,
    perf: Arc<Mutex<StreamPerf>>,
}

impl<'a> StreamSession<'a> {
    fn begin(
        tm: &'a TranscriptionManager,
        info: &LoadedInfo,
        setup: &RunSetup,
        model_id: &str,
        latency: crate::latency::LatencySession,
    ) -> Option<Self> {
        // Feed results arrive on the engine's thread; this callback only
        // converts and emits preview text.
        let perf = Arc::new(Mutex::new(StreamPerf::new()));
        let on_progress = {
            let latency = latency.clone();
            let perf = Arc::clone(&perf);
            let app_handle = tm.app_handle.clone();
            move |progress: StreamProgress| {
                let mut perf = lock_perf(&perf);
                perf.record_compute(progress.elapsed);
                perf.record_update(&progress.update);
                if let Some(text) = progress.text {
                    if !text.committed.trim().is_empty() || !text.tentative.trim().is_empty() {
                        latency.partial();
                    }
                    perf.record_emit();
                    emit_stream_text(&app_handle, &text.committed, &text.tentative);
                }
                perf.maybe_log();
            }
        };

        // Native TinyASR streaming in the isolated worker. Transport failures
        // cause complete batch recovery, never an injection of partial text.
        let stream = match tm.engine.start_stream(
            setup.run_options.clone(),
            StreamOptions::default(),
            on_progress,
        ) {
            Ok(stream) => stream,
            Err(e) => {
                error!("Failed to begin stream: {}", e);
                tm.forget_model_if_engine_dropped(model_id, &e.to_string());
                return None;
            }
        };

        tm.stream_active.store(true, Ordering::Release);
        latency.stream_started();
        info!(
            "Live streaming transcription started (model '{}', backend '{}')",
            model_id, info.backend
        );
        Some(Self {
            tm,
            model_id: model_id.to_string(),
            stream,
            perf,
        })
    }

    fn feed(&mut self, pcm: Vec<f32>) {
        lock_perf(&self.perf).record_feed(pcm.len());
        self.stream.feed(pcm);
    }

    fn finish(self) -> Result<Option<Decoded>, EngineError> {
        let result = match self.stream.finalize(false) {
            // After finalize the committed prefix holds the full text;
            // display() = committed + tentative is the safe read.
            Ok(Some(finalized)) => {
                let mut perf = lock_perf(&self.perf);
                perf.record_compute(finalized.elapsed);
                perf.record_update(&finalized.update);
                if finalized.text.full.trim().is_empty() {
                    // A stream can miss what a run over the whole recording
                    // finds, so empty text retries in batch.
                    info!("Live transcription produced no text; retrying in batch");
                    Ok(None)
                } else {
                    Ok(Some((finalized.text.full, finalized.language)))
                }
            }
            Ok(None) => {
                error!(
                    "Live transcription could not be finalized; \
                     falling back to batch transcription"
                );
                self.tm.forget_model_if_engine_dropped(
                    &self.model_id,
                    "live transcription failed and the model could not be restarted",
                );
                Ok(None)
            }
            Err(e) => {
                info!("Live transcription finalize stopped: {}", e);
                Err(e)
            }
        };
        let chars = match &result {
            Ok(Some((text, _))) => text.len(),
            _ => 0,
        };
        lock_perf(&self.perf).log_finalized(chars);
        result
    }
}
