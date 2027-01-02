use crate::engine_supervisor::{Backend, RunOptions, Task, Transcript};
use crate::engine_supervisor::{
    CancelMark, DeviceInfo, DeviceSelector, EngineError, EngineSupervisor, LoadSpec, LoadedInfo,
    Unloading,
};
use crate::language_detection::{LanguageDecision, LanguageDetector, LanguageSource};
use crate::managers::audio::AudioRecordingManager;
use crate::managers::model::ModelManager;
use crate::notices::{self, Notice, NoticeCode, NoticeSource};
use crate::overlay;
use crate::settings::{get_settings, AppSettings, ModelUnloadTimeout};
use anyhow::Result;
use live::LiveSession;
use log::{debug, error, info, warn};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager};
use tauri_specta::Event;

mod dictation;
mod job;
mod live;
pub mod policy;

pub use job::ChunkControl;

const STREAM_PERF_LOG_INTERVAL: Duration = Duration::from_secs(5);

pub(crate) fn panic_payload_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown panic".to_string()
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ModelStateEvent {
    pub event_type: String,
    pub model_id: Option<String>,
    pub model_name: Option<String>,
    pub error: Option<String>,
}

/// Live transcription snapshot emitted to the overlay during a streaming run.
/// `committed` is the append-only, flicker-free prefix; `tentative` is the
/// volatile suffix the model may still rewrite.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct StreamTextEvent {
    pub committed: String,
    pub tentative: String,
}

/// Phase of the streaming overlay card, emitted to drive its UI state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum StreamPhase {
    /// Receiving audio / live text (or waiting for the stream to begin). Rust
    /// does not emit this today; the frontend starts in this phase and Rust only
    /// emits transitions away from it.
    Listening,
    /// Finalizing or post-processing — show a spinner.
    Working,
}

/// Semantic kind of "working" phase, used to localize the spinner label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "lowercase")]
pub enum StreamWorkKind {
    Transcribing,
    Polishing,
}

/// Emitted to switch the streaming overlay to a working spinner.
#[derive(Clone, Debug, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct StreamPhaseEvent {
    pub phase: StreamPhase,
    /// Present only when `phase` is `Working`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<StreamWorkKind>,
}

/// Commands sent to the streaming worker thread. Audio frames and the finalize
/// request travel the same channel so FIFO ordering guarantees every fed frame
/// is processed before finalize runs.
enum StreamCmd {
    Feed(QueuedAudio),
    /// Flush the live decode and reply with what it decoded, or `None` if
    /// there is no usable live result (caller should fall back to batch
    /// transcription). `Err(Cancelled)` if the finalize itself was cancelled.
    /// `samples` is the retained recording length, cross-checked with the
    /// actual accepted sample count before accepting native final output.
    Finalize {
        reply: mpsc::Sender<WorkerReply>,
        samples: usize,
    },
    Cancel,
}

const MAX_QUEUED_SAMPLES: u64 = 16_000 * 60 * 5;

/// Releases its queue budget on every receive/drop/cancel/error path.
struct QueuedAudio {
    pcm: Vec<f32>,
    samples: u64,
    budget: Arc<AtomicU64>,
}

impl QueuedAudio {
    fn into_pcm(mut self) -> Vec<f32> {
        std::mem::take(&mut self.pcm)
    }
}

impl Drop for QueuedAudio {
    fn drop(&mut self) {
        self.budget.fetch_sub(self.samples, Ordering::AcqRel);
    }
}

type WorkerReply = Result<Option<LiveOutput>, EngineError>;

enum LiveOutput {
    Native(Box<RunOutcome>),
    /// Transport loss invalidates the stream. Only complete batch recovery
    /// may produce a final transcript.
    RecoveryRequired,
}

/// Routes real-time audio frames to the active streaming worker. Shared between
/// the [`TranscriptionManager`] (opens/closes the route) and the audio recorder's
/// per-frame callback (feeds frames). The recorder holds an `Arc<StreamRouter>`
/// directly, so a frame with no stream pending costs a single relaxed atomic
/// load — no Tauri state lookup, no mutex lock.
pub struct StreamRouter {
    dropped: Arc<AtomicU64>,
    /// The active streaming worker's route, present from `start_stream`
    /// until `finalize_live`/`cancel_stream`.
    route: Mutex<Option<Route>>,
    /// True while a stream is pending or active (channel is open). The audio
    /// callback checks this first to avoid the mutex lock when no stream runs.
    open: Arc<AtomicBool>,
}

/// One streaming worker's command channel.
struct Route {
    tx: mpsc::SyncSender<StreamCmd>,
    queued: Arc<AtomicU64>,
    /// Set by `cancel_stream`, so the worker drops audio still queued ahead
    /// of the `Cancel` instead of decoding it.
    cancelled: Arc<AtomicBool>,
}

impl StreamRouter {
    fn new() -> Self {
        Self {
            dropped: Arc::new(AtomicU64::new(0)),
            route: Mutex::new(None),
            open: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Open a fresh command channel for a new streaming session, returning the
    /// receiver the worker should drain and its cancel flag. Caller must
    /// ensure no prior channel is still open.
    fn open(&self) -> (mpsc::Receiver<StreamCmd>, Arc<AtomicBool>) {
        // Enough frame slots for cold loading on slow hardware; the sample
        // budget below bounds PCM memory independently of recorder frame size.
        self.open_with_capacity(30_000)
    }

    fn open_with_capacity(&self, capacity: usize) -> (mpsc::Receiver<StreamCmd>, Arc<AtomicBool>) {
        let (tx, rx) = mpsc::sync_channel::<StreamCmd>(capacity);
        self.dropped.store(0, Ordering::Release);
        let cancelled = Arc::new(AtomicBool::new(false));
        *self.route.lock().unwrap() = Some(Route {
            tx,
            queued: Arc::new(AtomicU64::new(0)),
            cancelled: Arc::clone(&cancelled),
        });
        self.open.store(true, Ordering::Relaxed);
        (rx, cancelled)
    }

    /// Take the route out (closing the channel to new feeds), so the caller
    /// can send the final `Finalize`/`Cancel` command.
    fn take(&self) -> Option<Route> {
        self.open.store(false, Ordering::Relaxed);
        self.route.lock().unwrap().take()
    }

    /// Drop the channel and mark closed without sending a final command (used
    /// when the worker exits without a finalize/cancel handshake).
    fn clear(&self) {
        self.open.store(false, Ordering::Relaxed);
        *self.route.lock().unwrap() = None;
    }

    /// Forward a 16 kHz frame to the active streaming worker. Cheap no-op (a
    /// single relaxed atomic load) when no stream is pending.
    pub fn feed(&self, frame: &[f32]) {
        if !self.open.load(Ordering::Relaxed) {
            return;
        }
        if let Some(route) = self
            .route
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            let samples = frame.len() as u64;
            if samples > MAX_QUEUED_SAMPLES {
                self.dropped.fetch_add(samples, Ordering::Relaxed);
                return;
            }
            // Producers are serialized by route's delivery-thread mutex; only
            // consumer drops subtract concurrently. Reserve before allocating.
            let used = route.queued.fetch_add(samples, Ordering::AcqRel);
            if used + samples > MAX_QUEUED_SAMPLES {
                route.queued.fetch_sub(samples, Ordering::AcqRel);
                self.dropped.fetch_add(samples, Ordering::Relaxed);
                return;
            }
            let audio = QueuedAudio {
                pcm: frame.to_vec(),
                samples,
                budget: Arc::clone(&route.queued),
            };
            if route.tx.try_send(StreamCmd::Feed(audio)).is_err() {
                self.dropped
                    .fetch_add(frame.len() as u64, Ordering::Relaxed);
            }
        }
    }

    /// Whether a stream is pending or active.
    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }
}

/// RAII guard that clears the `is_loading` flag and notifies waiters on drop.
/// Ensures the loading flag is always reset, even on early returns or panics.
pub struct LoadingGuard {
    is_loading: Arc<Mutex<bool>>,
    loading_condvar: Arc<Condvar>,
}

impl Drop for LoadingGuard {
    fn drop(&mut self) {
        // Recover from a poisoned mutex instead of panicking —
        // a panic inside Drop calls abort().
        let mut is_loading = match self.is_loading.lock() {
            Ok(g) => g,
            Err(e) => {
                warn!("Recovered poisoned is_loading mutex during LoadingGuard drop — a panic occurred earlier this session");
                e.into_inner()
            }
        };
        *is_loading = false;
        self.loading_condvar.notify_all();
    }
}

/// RAII guard that clears the streaming worker flags on any worker exit -
/// normal return, early return, or a panic that unwinds the detached worker
/// thread. Tokens prevent an older worker from clearing a newer worker's
/// state if a start/finalize race ever slips through.
struct StreamWorkerGuard {
    worker_id: u64,
    active_stream_worker: Arc<AtomicU64>,
    stream_active: Arc<AtomicBool>,
}

impl Drop for StreamWorkerGuard {
    fn drop(&mut self) {
        if self.active_stream_worker.load(Ordering::Acquire) == self.worker_id {
            self.stream_active.store(false, Ordering::Release);
        }
        let _ = self.active_stream_worker.compare_exchange(
            self.worker_id,
            0,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }
}

#[derive(Clone)]
pub struct TranscriptionManager {
    /// The TinyASR engine: owns the worker process, its model, and
    /// recovery from crashes and hangs.
    engine: EngineSupervisor,
    model_manager: Arc<ModelManager>,
    app_handle: AppHandle,
    current_model_id: Arc<Mutex<Option<String>>>,
    last_activity: Arc<AtomicU64>,
    shutdown_signal: Arc<AtomicBool>,
    watcher_handle: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
    is_loading: Arc<Mutex<bool>>,
    loading_condvar: Arc<Condvar>,
    /// Routes real-time audio frames to the active streaming worker; see
    /// [`StreamRouter`]. Shared with the audio recorder so per-frame feeds skip
    /// Tauri state and the manager lock.
    router: Arc<StreamRouter>,
    /// True only while a TinyASR stream is actually in flight (set by
    /// the worker once the stream begins). Used for overlay/UI decisions.
    stream_active: Arc<AtomicBool>,
    /// Streaming uses three independent flags: router open = frames should
    /// route, worker active = no second worker may start, stream active = UI
    /// should show a live session.
    ///
    /// Monotonic id source for stream workers; zero means "no worker".
    next_stream_worker_id: Arc<AtomicU64>,
    /// Nonzero while a stream worker exists, even if it has not leased the engine
    /// yet. This prevents a second worker from starting after finalize/cancel
    /// closes the router but before the first worker has fully exited.
    active_stream_worker: Arc<AtomicU64>,
    /// True while a background job is queued or running. It holds the model,
    /// so one transcript is never written by two models.
    job_active: Arc<AtomicBool>,
    /// Omilia's spoken-language detector, loaded in this process on first
    /// use and unloaded with the model.
    language_detector: Arc<LanguageDetector>,
    cli_language_override: Arc<Mutex<Option<String>>>,
}

impl TranscriptionManager {
    pub fn new(app_handle: &AppHandle, model_manager: Arc<ModelManager>) -> Result<Self> {
        let manager = Self {
            engine: EngineSupervisor::new(false),
            model_manager,
            app_handle: app_handle.clone(),
            current_model_id: Arc::new(Mutex::new(None)),
            last_activity: Arc::new(AtomicU64::new(Self::now_ms())),
            shutdown_signal: Arc::new(AtomicBool::new(false)),
            watcher_handle: Arc::new(Mutex::new(None)),
            is_loading: Arc::new(Mutex::new(false)),
            loading_condvar: Arc::new(Condvar::new()),
            router: Arc::new(StreamRouter::new()),
            stream_active: Arc::new(AtomicBool::new(false)),
            next_stream_worker_id: Arc::new(AtomicU64::new(1)),
            active_stream_worker: Arc::new(AtomicU64::new(0)),
            job_active: Arc::new(AtomicBool::new(false)),
            language_detector: Arc::new(LanguageDetector::default()),
            cli_language_override: Arc::new(Mutex::new(None)),
        };

        // Start the idle watcher
        {
            let app_handle_cloned = app_handle.clone();
            let manager_cloned = manager.clone();
            let shutdown_signal = manager.shutdown_signal.clone();
            let handle = thread::spawn(move || {
                debug!("Idle watcher thread started");
                while !shutdown_signal.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_secs(10)); // Check every 10 seconds

                    // Check shutdown signal again after sleep
                    if shutdown_signal.load(Ordering::Relaxed) {
                        break;
                    }

                    let settings = get_settings(&app_handle_cloned);
                    let timeout = settings.model_unload_timeout;

                    // Skip Immediately — that variant is handled by
                    // maybe_unload_immediately() after each transcription.
                    // Treating it as 0s here would unload the model mid-recording.
                    if timeout == ModelUnloadTimeout::Immediately {
                        continue;
                    }

                    // While recording or transcribing a file, keep the idle
                    // timer fresh so the model is never unloaded mid-session.
                    let is_recording = app_handle_cloned
                        .try_state::<Arc<AudioRecordingManager>>()
                        .is_some_and(|a| a.is_recording());
                    if is_recording || manager_cloned.job_active() {
                        manager_cloned.touch_activity();
                        continue;
                    }

                    if let Some(limit_seconds) = timeout.to_seconds() {
                        let last = manager_cloned.last_activity.load(Ordering::Relaxed);
                        let now_ms = TranscriptionManager::now_ms();
                        let idle_ms = now_ms.saturating_sub(last);
                        let limit_ms = limit_seconds * 1000;

                        if idle_ms > limit_ms {
                            // idle -> unload
                            if manager_cloned.is_model_loaded() {
                                let unload_start = std::time::Instant::now();
                                info!(
                                    "Model idle for {}s (limit: {}s), unloading",
                                    idle_ms / 1000,
                                    limit_seconds
                                );
                                match manager_cloned.unload_model() {
                                    Ok(()) => {
                                        let unload_duration = unload_start.elapsed();
                                        info!(
                                            "Model unloaded due to inactivity (took {}ms)",
                                            unload_duration.as_millis()
                                        );
                                    }
                                    Err(e) => {
                                        error!("Failed to unload idle model: {}", e);
                                    }
                                }
                            }
                        }
                    }
                }
                debug!("Idle watcher thread shutting down gracefully");
            });
            *manager.watcher_handle.lock().unwrap() = Some(handle);
        }

        Ok(manager)
    }

    pub fn is_model_loaded(&self) -> bool {
        // A TinyASR pack stays loaded while it is busy, so a batch
        // run or stream in progress never reads as "unloaded".
        self.engine.loaded().is_some()
    }

    /// The engine gives up on a model by itself when its worker can't be
    /// restarted (e.g. the file is gone, or it crashes on CPU too). Keep the
    /// loaded model id and the UI in step, so the next use loads the model
    /// again and reports why it can't.
    fn forget_model_if_engine_dropped(&self, model_id: &str, error: &str) {
        if self.engine.loaded().is_some() {
            return;
        }
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            if current_model.as_deref() != Some(model_id) {
                return;
            }
            *current_model = None;
        }
        warn!(
            "Transcription model '{}' is no longer loaded: {}",
            model_id, error
        );
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "unloaded".to_string(),
                model_id: None,
                model_name: None,
                error: Some(error.to_string()),
            },
        );
    }

    /// Atomically check whether a model load is in progress and, if not, mark
    /// one as starting. Returns a [`LoadingGuard`] whose [`Drop`] impl will
    /// clear the flag and wake waiters. Returns `None` if a load is already in
    /// progress.
    pub fn try_start_loading(&self) -> Option<LoadingGuard> {
        let mut is_loading = self.is_loading.lock().unwrap();
        if *is_loading {
            return None;
        }
        *is_loading = true;
        Some(LoadingGuard {
            is_loading: self.is_loading.clone(),
            loading_condvar: self.loading_condvar.clone(),
        })
    }

    /// Unload the model. Returns once the TinyASR worker has exited,
    /// which frees all of its memory (e.g. before its file is deleted).
    pub fn unload_model(&self) -> Result<()> {
        let unload_start = std::time::Instant::now();
        debug!("Starting to unload model");
        self.begin_unload().wait();
        debug!(
            "Model unloaded manually (took {}ms)",
            unload_start.elapsed().as_millis()
        );
        Ok(())
    }

    /// Unload the model without waiting for the TinyASR worker to
    /// exit, so it never blocks the caller (e.g. the event loop) behind a
    /// transcription in progress. The model reads as unloaded at once.
    pub fn request_unload(&self) {
        drop(self.begin_unload());
    }

    /// Every state change of an unload, done now on the caller's thread: a
    /// dictation started right after sees no model and loads it again, and
    /// its load is queued behind this unload, so the unload can never affect
    /// it. Only the worker's exit is left to wait for.
    fn begin_unload(&self) -> Unloading {
        let unloading = self.engine.unload();
        self.language_detector.unload();
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            *current_model = None;
        }

        // Emit unloaded event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "unloaded".to_string(),
                model_id: None,
                model_name: None,
                error: None,
            },
        );
        unloading
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
    }

    /// Reset the idle timer to now.
    fn touch_activity(&self) {
        self.last_activity.store(Self::now_ms(), Ordering::Relaxed);
    }

    /// Unloads the model immediately if the setting is enabled and the model
    /// is loaded. Never waits for the worker to exit, so it is safe on any
    /// thread, including the event loop.
    pub fn maybe_unload_immediately(&self, context: &str) {
        // A file job keeps the model for its remaining chunks; it unloads
        // the model itself when it ends.
        if self.job_active() {
            return;
        }
        let settings = get_settings(&self.app_handle);
        if settings.model_unload_timeout == ModelUnloadTimeout::Immediately
            && self.is_model_loaded()
        {
            info!("Immediately unloading model after {}", context);
            self.request_unload();
        }
    }

    pub fn load_model(&self, model_id: &str) -> Result<()> {
        self.load_model_with_device(model_id, None)
    }

    /// Like [`load_model`](Self::load_model), but lets a caller hard-select the
    /// compute device for this one load by its TinyASR device
    /// registry index (the index shown by `--list-devices`). `None` keeps the
    /// persisted accelerator setting (which may be Auto). Only affects
    /// TinyASR models; the selection is not persisted.
    pub fn load_model_with_device(
        &self,
        model_id: &str,
        device_index: Option<usize>,
    ) -> Result<()> {
        let load_start = std::time::Instant::now();
        debug!("Starting to load model: {}", model_id);

        // Emit loading started event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "loading_started".to_string(),
                model_id: Some(model_id.to_string()),
                model_name: None,
                error: None,
            },
        );

        let model_info = match self.model_manager.get_model_info(model_id) {
            Some(model_info) => model_info,
            None => {
                let error_msg = format!("Model not found: {}", model_id);
                let _ = self.app_handle.emit(
                    "model-state-changed",
                    ModelStateEvent {
                        event_type: "loading_failed".to_string(),
                        model_id: Some(model_id.to_string()),
                        model_name: None,
                        error: Some(error_msg.clone()),
                    },
                );
                return Err(anyhow::anyhow!(error_msg));
            }
        };

        // Every failure after loading starts must emit a terminal event so the
        // frontend can never remain in its loading state.
        let emit_loading_failed = |error_msg: &str| {
            let _ = self.app_handle.emit(
                "model-state-changed",
                ModelStateEvent {
                    event_type: "loading_failed".to_string(),
                    model_id: Some(model_id.to_string()),
                    model_name: Some(model_info.name.clone()),
                    error: Some(error_msg.to_string()),
                },
            );
        };

        if !model_info.is_downloaded {
            let error_msg = "Model not downloaded";
            emit_loading_failed(error_msg);
            return Err(anyhow::anyhow!(error_msg));
        }

        let model_path = self
            .model_manager
            .get_model_path(model_id)
            .inspect_err(|error| emit_loading_failed(&error.to_string()))?;

        // Clear the id before loading: if the new load fails, status should
        // read "no loaded model", not the model the worker is replacing.
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            *current_model = None;
        }

        let vad_path = self.model_manager.vad_path().ok_or_else(|| {
            let error = "Silero VAD pack not downloaded";
            emit_loading_failed(error);
            anyhow::anyhow!(error)
        })?;
        let device = device_index
            .map(DeviceSelector::Index)
            .unwrap_or(DeviceSelector::Auto);
        self.engine
            .load(LoadSpec {
                path: model_path,
                vad_path,
                backend: Backend::Cpu,
                device,
            })
            .map_err(|error| {
                emit_loading_failed(&error.to_string());
                anyhow::anyhow!(error)
            })?;

        // Update the current model ID
        {
            let mut current_model = self.current_model_id.lock().unwrap();
            *current_model = Some(model_id.to_string());
        }

        // Reset idle timer so the watcher doesn't immediately unload a just-loaded model
        self.touch_activity();

        // Emit loading completed event
        let _ = self.app_handle.emit(
            "model-state-changed",
            ModelStateEvent {
                event_type: "loading_completed".to_string(),
                model_id: Some(model_id.to_string()),
                model_name: Some(model_info.name.clone()),
                error: None,
            },
        );
        // Only this code: the source's other notices aren't about the model.
        for source in [NoticeSource::Dictation, NoticeSource::Model] {
            notices::clear_matching(&self.app_handle, source, Some(NoticeCode::ModelLoadFailed));
        }

        let load_duration = load_start.elapsed();
        debug!(
            "Successfully loaded transcription model: {} (took {}ms)",
            model_id,
            load_duration.as_millis()
        );
        Ok(())
    }

    /// Starts loading the model in the background unless it's loaded or
    /// loading, and returns whether it did. Only a dictation sets
    /// `raise_notice`: file jobs and Settings report their own failures.
    pub fn initiate_model_load(&self, raise_notice: bool) -> bool {
        let mut is_loading = self.is_loading.lock().unwrap();
        if *is_loading {
            return false;
        }

        if self.is_model_loaded() {
            return false;
        }

        *is_loading = true;
        let self_clone = self.clone();
        thread::spawn(move || {
            let settings = get_settings(&self_clone.app_handle);
            let preload_id = self_clone
                .select_language(&settings, None)
                .ok()
                .flatten()
                .and_then(|decision| decision.language)
                .and_then(|code| {
                    self_clone
                        .model_manager
                        .resolve_language(&code)
                        .map(|(id, _)| id)
                })
                .unwrap_or(settings.selected_model);
            if let Err(e) = self_clone.load_model(&preload_id) {
                error!("Failed to load model {}: {}", preload_id, e);
                if raise_notice {
                    self_clone.raise_model_load_failed(&preload_id, &e);
                }
            }
            let mut is_loading = self_clone.is_loading.lock().unwrap();
            *is_loading = false;
            self_clone.loading_condvar.notify_all();
        });
        true
    }

    /// Ends when a model next loads.
    pub fn model_load_notice(
        &self,
        model_id: &str,
        error: &anyhow::Error,
        source: NoticeSource,
    ) -> Notice {
        let detail = match self.model_manager.get_model_info(model_id) {
            Some(model) => format!("{}: {error}", model.name),
            None => error.to_string(),
        };
        Notice::new(NoticeCode::ModelLoadFailed, source).with_detail(detail)
    }

    pub fn raise_model_load_failed(&self, model_id: &str, error: &anyhow::Error) {
        let notice = self.model_load_notice(model_id, error, NoticeSource::Dictation);
        // A recording in progress keeps the overlay; its transcription fails
        // next and reports that itself.
        if overlay::is_session_showing() {
            notices::raise_without_overlay(&self.app_handle, notice);
        } else {
            notices::raise(&self.app_handle, notice);
        }
    }

    pub fn get_current_model(&self) -> Option<String> {
        let current_model = self.current_model_id.lock().unwrap();
        current_model.clone()
    }

    /// The compute backend the currently-loaded engine is bound to, for
    /// diagnostics (e.g. confirming `--device-index` actually bound a GPU rather
    /// than falling back to CPU/auto); `None` when no model is loaded.
    pub fn current_backend(&self) -> Option<String> {
        self.engine.loaded().map(|info| info.backend)
    }

    /// Whether a file job is queued or running, which holds the model.
    pub fn job_active(&self) -> bool {
        self.job_active.load(Ordering::Acquire)
    }

    pub fn set_job_active(&self, active: bool) {
        self.job_active.store(active, Ordering::Release);
    }

    /// Refuses a model switch, unload or delete while a file job holds the
    /// model.
    pub fn ensure_model_unlocked(&self) -> std::result::Result<(), String> {
        if self.job_active() {
            return Err("The model can't change while a file is transcribing".to_string());
        }
        Ok(())
    }

    /// Whether a live streaming run is currently in flight.
    pub fn is_streaming(&self) -> bool {
        self.stream_active.load(Ordering::Acquire)
    }

    /// Shared handle to the stream router, used by the audio recorder to feed
    /// real-time frames without going through Tauri state on every frame.
    pub fn stream_router(&self) -> Arc<StreamRouter> {
        Arc::clone(&self.router)
    }

    /// Choose capture before opening the mic, including a cold model load.
    /// Only Qwen needs a full primary batch buffer; live recovery stays capped.
    pub fn recording_vad_policy(&self) -> crate::audio_toolkit::audio::VadPolicy {
        // Choose capture before arming the mic using only fast model
        // readiness metadata. Do not hash/load model files on key-down.
        // The worker validates actual assets before beginning recognition.
        let settings = get_settings(&self.app_handle);
        if settings.selected_language != "auto"
            || self.cli_language_override.lock().unwrap().is_some()
        {
            return policy::capture_policy(false);
        }
        let packs = self.model_manager.get_available_models();
        let detector_ready = packs
            .iter()
            .any(|pack| pack.is_downloaded && pack.supports_language_detection);
        if !detector_ready {
            return policy::capture_policy(false);
        }
        let installed: Vec<_> = packs
            .into_iter()
            .filter(|pack| pack.is_downloaded)
            .flat_map(|pack| pack.supported_languages)
            .collect();
        let candidates = auto_candidates(&settings.spoken_languages, |code| {
            let (_, exact) = self.model_manager.resolve_language(code)?;
            installed
                .iter()
                .find(|candidate| candidate.eq_ignore_ascii_case(&exact))
                .cloned()
        });
        // A real multilingual Auto session needs the raw clip as its primary
        // input. Fixed/fallback live sessions retain bounded recovery audio.
        policy::capture_policy(candidates.len() > 1)
    }

    /// Begin a recording's live decode on the held engine's session. Audio
    /// frames pushed via [`StreamRouter::feed`] (captured directly by the
    /// audio recorder) are streamed, with preview text emitted to the overlay
    /// as [`StreamTextEvent`]. Auto with multiple languages waits for release.
    ///
    /// Non-blocking: spawns a worker that waits for any in-progress model load,
    /// then begins the live decode the loaded model calls for. With none, the
    /// worker idles until finalize/cancel and reports `None` so the caller
    /// falls back to batch transcription. Frames sent before the decode begins
    /// queue on the channel and are not lost.
    pub fn start_stream(&self, latency: crate::latency::LatencySession) {
        if self.router.is_open() || self.active_stream_worker.load(Ordering::Acquire) != 0 {
            warn!("start_stream called while a stream worker is already active");
            return;
        }
        let worker_id = self.next_stream_worker_id.fetch_add(1, Ordering::Relaxed);
        if self
            .active_stream_worker
            .compare_exchange(0, worker_id, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            warn!("start_stream lost a race with another stream worker");
            return;
        }
        let (rx, cancelled) = self.router.open();
        self.stream_active.store(false, Ordering::Release);

        let manager = self.clone();
        thread::spawn(move || manager.run_stream_worker(rx, cancelled, worker_id, latency));
    }

    fn run_stream_worker(
        &self,
        rx: mpsc::Receiver<StreamCmd>,
        cancelled: Arc<AtomicBool>,
        worker_id: u64,
        latency: crate::latency::LatencySession,
    ) {
        let _worker = StreamWorkerGuard {
            worker_id,
            active_stream_worker: Arc::clone(&self.active_stream_worker),
            stream_active: Arc::clone(&self.stream_active),
        };

        // Wait for any in-progress model load to finish (start_stream races the
        // background load kicked off when recording starts).
        {
            let mut is_loading = self.is_loading.lock().unwrap();
            while *is_loading {
                is_loading = self.loading_condvar.wait(is_loading).unwrap();
            }
        }

        let settings = get_settings(&self.app_handle);
        if cancelled.load(Ordering::Acquire) {
            return;
        }
        let language = match self.select_language(&settings, None) {
            Ok(Some(language)) => language,
            _ => {
                // With multiple installed preferred languages Auto needs recorded
                // speech before choosing one pack. No guessed live transcription.
                self.router.clear();
                drain_until_finalize(rx);
                return;
            }
        };
        let Some(code) = language.language.as_deref() else {
            self.router.clear();
            drain_until_finalize(rx);
            return;
        };
        let model_id = match self.ensure_language_pack(code) {
            Ok(model_id) if !cancelled.load(Ordering::Acquire) => model_id,
            _ => {
                self.router.clear();
                drain_until_finalize(rx);
                return;
            }
        };

        // The loaded model (not the ModelManager copy) is the source of truth
        // for run-path capabilities.
        let Some(info) = self.engine.loaded() else {
            info!(
                "Live preview: model '{}' has no loaded TinyASR pack; \
                 streaming is unavailable, using batch transcription",
                model_id
            );
            self.router.clear();
            drain_until_finalize(rx);
            return;
        };
        let caps = &info.capabilities;
        info!(
            "Live preview: model '{}' arch='{}' variant='{}' supports_streaming={} \
             supports_translate={} languages={:?}",
            model_id,
            info.arch,
            info.variant,
            caps.supports_streaming,
            caps.supports_translate,
            caps.languages,
        );
        let Some(mut session) =
            LiveSession::begin(self, &info, &model_id, latency.clone(), &settings, language)
        else {
            // Nothing to decode live: the recording is transcribed in batch.
            self.router.clear();
            drain_until_finalize(rx);
            return;
        };
        self.touch_activity();

        loop {
            let cmd = match rx.recv_timeout(Duration::from_millis(30)) {
                Ok(cmd) => cmd,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            };
            match cmd {
                StreamCmd::Feed(pcm) => {
                    // Audio queued ahead of a cancel is dropped, not decoded.
                    if cancelled.load(Ordering::Acquire) {
                        continue;
                    }
                    self.touch_activity();
                    session.feed(pcm.into_pcm());
                }
                StreamCmd::Finalize { reply, samples } => {
                    let dropped = self.router.dropped.load(Ordering::Acquire);
                    let expected_samples = latency.audio_samples().max(samples);
                    let received = session.received_samples();
                    let incomplete = dropped > 0 || received != expected_samples;
                    if incomplete {
                        warn!("Live audio incomplete ({received}/{expected_samples}, {dropped} dropped); using batch fallback");
                    }
                    let result = session.finish().map(|out| {
                        if incomplete {
                            Some(LiveOutput::RecoveryRequired)
                        } else {
                            out
                        }
                    });
                    let _ = reply.send(result);
                    return;
                }
                // Dropping the session resets the worker's stream.
                StreamCmd::Cancel => return,
            }
        }
        // The channel closed without finalize/cancel; dropping the session
        // resets the worker's stream. `_worker` drops after, clearing this
        // worker's flags.
    }

    /// Flush the native live session. The accepted raw count must match
    /// the capture ledger; an incomplete stream requires batch recovery.
    ///
    /// `Ok(None)` means no usable live result exists and the caller should
    /// fall back to batch transcription. `Err` means the transcription was
    /// cancelled. There is no timeout here: waiting behind a model load is a
    /// queue position, not a failure (#1841), and the engine bounds the
    /// finalize itself by the audio it still has to decode.
    fn finalize_live(&self, recorded_samples: usize) -> Result<Option<LiveOutput>> {
        let Some(route) = self.router.take() else {
            return Ok(None);
        };
        let (reply_tx, reply_rx) = mpsc::channel();
        let finalize = StreamCmd::Finalize {
            reply: reply_tx,
            samples: recorded_samples,
        };
        if route.tx.send(finalize).is_err() {
            return Ok(None);
        }
        match reply_rx.recv() {
            Ok(Ok(outcome)) => Ok(outcome),
            Ok(Err(e)) => Err(e.into()),
            Err(_) => Ok(None),
        }
    }

    /// Abandon any live decode without producing text (e.g. on cancel). A
    /// chunk already decoding finishes; audio queued behind it is dropped.
    pub fn cancel_stream(&self) {
        if let Some(route) = self.router.take() {
            route.cancelled.store(true, Ordering::Release);
            // Never wait for a loading/slow decoder from the cancel handler.
            // If full, dropping the sender still disconnects after queued frames.
            let _ = route.tx.try_send(StreamCmd::Cancel);
        }
        self.stream_active.store(false, Ordering::Release);
    }

    /// Stop the transcription in progress (a batch run or stream finalize),
    /// and any queued behind it, for an explicit user cancel. The worker doing
    /// it is stopped; the model stays loaded and the next use starts a fresh
    /// worker for it.
    pub fn cancel_transcription(&self) {
        self.engine.cancel();
    }

    /// Emit a working-phase event to the streaming overlay (spinner + label).
    pub fn emit_stream_working(&self, kind: StreamWorkKind) {
        let _ = StreamPhaseEvent {
            phase: StreamPhase::Working,
            kind: Some(kind),
        }
        .emit(&self.app_handle);
    }

    /// Transcribe a whole clip in batch: a re-transcribed history entry, or
    /// a file from the CLI.
    pub fn transcribe(&self, audio: Vec<f32>) -> Result<String> {
        Ok(self.transcribe_batch(Instant::now(), audio)?.text)
    }

    /// Transcribe a finished recording: what its live decode produced, or a
    /// batch run of the whole recording when there is no live result.
    pub fn transcribe_recording(
        &self,
        samples: Vec<f32>,
        latency: Option<&crate::latency::LatencySession>,
    ) -> Result<Transcription> {
        let started = Instant::now();
        let live = self.finalize_live(samples.len())?;
        let fallback = !matches!(&live, Some(LiveOutput::Native(_)));
        if fallback {
            if let Some(latency) = latency {
                latency.fallback();
            }
        }
        let result = match live {
            Some(LiveOutput::Native(outcome)) => self.complete(started, samples, Some(*outcome)),
            Some(LiveOutput::RecoveryRequired) => {
                // A dropped preview frame invalidates all downstream raw
                // coordinates. Only a complete re-decode is safe to insert.
                let complete = latency.is_none_or(|t| t.audio_samples() <= samples.len());
                dictation::recover(None, complete, || self.transcribe_batch(started, samples))
            }
            None => {
                let complete = latency.is_none_or(|t| t.audio_samples() <= samples.len());
                dictation::recover(None, complete, || self.transcribe_batch(started, samples))
            }
        };
        if result.is_ok() {
            if let Some(latency) = latency {
                latency.final_text();
            }
        }
        result
    }

    fn transcribe_batch(&self, started: Instant, audio: Vec<f32>) -> Result<Transcription> {
        let mut engine =
            dictation::BatchEngine::new(|samples| self.complete(started, samples, None));
        dictation::run_engine(&mut engine, std::iter::once(audio), |partial| {
            emit_stream_text(&self.app_handle, "", &partial);
        })
    }

    /// The final text of one transcription, from its live result or else a
    /// batch run of `audio`. Every transcription finishes here.
    fn complete(
        &self,
        started: Instant,
        audio: Vec<f32>,
        live: Option<RunOutcome>,
    ) -> Result<Transcription> {
        #[cfg(debug_assertions)]
        if std::env::var("OMILIA_FORCE_TRANSCRIPTION_FAILURE").is_ok() {
            return Err(anyhow::anyhow!(
                "Simulated transcription failure (OMILIA_FORCE_TRANSCRIPTION_FAILURE)"
            ));
        }

        let audio_len = audio.len();
        debug!("Audio vector length: {}", audio_len);
        if audio.is_empty() {
            debug!("Empty audio vector");
            self.maybe_unload_immediately("empty audio");
            return Ok(Transcription {
                text: String::new(),
                language: None,
            });
        }

        let outcome = match live {
            Some(outcome) => outcome,
            None => self.decode_batch(audio)?,
        };
        let language = outcome
            .setup
            .spoken_language(outcome.model_detected_language.as_deref());
        let final_result = finish_text(outcome);

        // Real-time factor. Input PCM is 16 kHz mono, so audio length in seconds
        // is samples / 16000. `speedup` is audio_secs / elapsed_secs — e.g. 4.00x
        // means transcribed 4x faster than real time
        let elapsed_secs = started.elapsed().as_secs_f64();
        let audio_secs = audio_len as f64 / 16_000.0;
        let speedup = real_time_factor(audio_secs, elapsed_secs);
        info!(
            "Transcription completed in {:.2}s for {:.2}s of audio ({:.2}x real-time)",
            elapsed_secs, audio_secs, speedup
        );

        if final_result.is_empty() {
            info!("Transcription result is empty");
        } else {
            info!(
                "Transcription result: {}",
                crate::utils::redact_text(&final_result)
            );
        }

        self.maybe_unload_immediately("transcription");

        Ok(Transcription {
            text: final_result,
            language: Some(language),
        })
    }

    /// Decode a whole clip with the loaded model, loading it first if a load
    /// is under way.
    fn decode_batch(&self, audio: Vec<f32>) -> Result<RunOutcome> {
        // A cancel from here on (during the model-load wait or chunk planning
        // included) stops every run of this transcription.
        let mark = self.engine.cancel_mark();
        self.touch_activity();
        let batch = self.batch_context(&audio)?;
        self.transcribe_tinyasr(mark, batch, audio)
    }

    /// Waits out any model load, then reads what a batch transcription of
    /// `audio` runs with: the loaded model, the settings, and the language
    /// resolved for it.
    fn batch_context(&self, audio: &[f32]) -> Result<BatchContext> {
        {
            let mut is_loading = self.is_loading.lock().unwrap();
            while *is_loading {
                is_loading = self.loading_condvar.wait(is_loading).unwrap();
            }
        }
        let settings = get_settings(&self.app_handle);
        let language = self
            .select_language(&settings, Some(audio))?
            .ok_or_else(|| anyhow::anyhow!("No installed language selected"))?;
        let code = language
            .language
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("No recognition language"))?;
        let active_model = self.ensure_language_pack(code)?;
        let info = self
            .engine
            .loaded()
            .ok_or_else(|| anyhow::anyhow!("TinyASR pack is not loaded"))?;
        let setup = run_setup(&info, &settings, language);
        Ok(BatchContext {
            settings,
            active_model,
            setup,
        })
    }

    /// Headless --model is an explicit pack request. Use the supplied
    /// language or its manifest's default; never mutate the saved language.
    pub fn set_cli_language_override(&self, pack_id: &str, requested: Option<&str>) -> Result<()> {
        let pack = self
            .model_manager
            .get_model_info(pack_id)
            .filter(|pack| pack.is_downloaded)
            .ok_or_else(|| anyhow::anyhow!("Download TinyASR pack {pack_id} first"))?;
        let code = match requested {
            Some(language) => {
                let (owner, code) = self
                    .model_manager
                    .resolve_language(language)
                    .ok_or_else(|| anyhow::anyhow!("Unsupported CLI language {language}"))?;
                anyhow::ensure!(
                    owner == pack_id,
                    "Language {language} is not offered by {pack_id}"
                );
                code
            }
            None => pack
                .supported_languages
                .first()
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("No language offered by {pack_id}"))?,
        };
        *self.cli_language_override.lock().unwrap() = Some(code);
        Ok(())
    }

    /// Only the user's selected/installed languages are eligible. The fixed
    /// choice must never silently fall back to an unrelated installed pack.
    fn select_language(
        &self,
        settings: &AppSettings,
        audio: Option<&[f32]>,
    ) -> Result<Option<LanguageDecision>> {
        let installed = self.model_manager.installed_languages();
        let normalize = |code: &str| code.to_ascii_lowercase().replace('_', "-");
        let resolved = |code: &str| -> Option<String> {
            let (_, exact) = self.model_manager.resolve_language(code)?;
            installed
                .iter()
                .find(|candidate| normalize(candidate) == normalize(&exact))
                .cloned()
        };
        let override_code = self.cli_language_override.lock().unwrap().clone();
        let intent = override_code
            .as_deref()
            .unwrap_or(&settings.selected_language);
        if intent != "auto" {
            let language = resolved(intent)
                .ok_or_else(|| anyhow::anyhow!("Install the language pack for {} first", intent))?;
            if override_code.is_none() {
                anyhow::ensure!(
                    settings.spoken_languages.iter().any(|configured| {
                        resolved(configured)
                            .is_some_and(|exact| normalize(&exact) == normalize(&language))
                    }),
                    "Enable the selected language in Settings first: {intent}"
                );
            }
            return Ok(Some(LanguageDecision {
                language: Some(language),
                source: LanguageSource::Selected,
            }));
        }
        let fallback = settings
            .spoken_languages
            .iter()
            .find_map(|code| resolved(code))
            .ok_or_else(|| anyhow::anyhow!("Choose and download a preferred language first"))?;
        let candidates = auto_candidates(&settings.spoken_languages, resolved);
        if candidates.len() <= 1 {
            return Ok(Some(LanguageDecision {
                language: Some(fallback),
                source: LanguageSource::Selected,
            }));
        }
        let detector_paths = match (
            self.model_manager.language_detector_path(),
            self.model_manager.vad_path(),
        ) {
            (Some(lid), Some(vad)) => Some((lid, vad)),
            _ => None,
        };
        // Missing optional LID means the displayed fallback language can
        // stream immediately; no need to retain a full deferred batch clip.
        if let Some((lid, vad)) = detector_paths {
            let Some(audio) = audio else {
                return Ok(None);
            };
            // Native TinyLID itself finds speech with Silero. A silent or
            // uncertain opening must not force the fallback immediately.
            // Try non-overlapping windows over at most the first 30 seconds,
            // each bounded to at least 5 seconds except a short final tail.
            for segment in lid_windows(audio, settings.language_detection_window_samples()) {
                match self
                    .language_detector
                    .identify(&lid, &vad, segment, &candidates)
                {
                    Ok(Some((winner, probability)))
                        if probability.is_finite() && probability >= 0.50 =>
                    {
                        if let Some(language) = candidates
                            .iter()
                            .find(|code| normalize(code) == normalize(&winner))
                        {
                            return Ok(Some(LanguageDecision {
                                language: Some(language.clone()),
                                source: LanguageSource::Detected,
                            }));
                        }
                    }
                    Ok(_) => {}
                    Err(e) => {
                        warn!("TinyASR language detection unavailable: {e}");
                        break;
                    }
                }
            }
        }
        warn!("TinyLID missing or could not choose confidently; using first installed preferred language ({fallback})");
        Ok(Some(LanguageDecision {
            language: Some(fallback),
            source: LanguageSource::Fallback,
        }))
    }

    fn ensure_language_pack(&self, code: &str) -> Result<String> {
        let (model_id, _) = self
            .model_manager
            .resolve_language(code)
            .ok_or_else(|| anyhow::anyhow!("Unsupported language: {code}"))?;
        if self.get_current_model().as_deref() != Some(&model_id) || !self.is_model_loaded() {
            self.load_model(&model_id)?;
        }
        Ok(model_id)
    }

    fn transcribe_tinyasr(
        &self,
        mark: CancelMark,
        batch: BatchContext,
        audio: Vec<f32>,
    ) -> Result<RunOutcome> {
        let transcript = self
            .run_batch(mark, audio, &batch.setup.run_options, &batch.active_model)
            .map_err(engine_error)?;
        Ok(RunOutcome {
            setup: batch.setup,
            text: transcript.text,
            model_detected_language: transcript.language,
        })
    }

    /// One batch run of a transcription that began at `mark`, so a cancel
    /// since then stops it. Keeps the idle watcher from unloading the model
    /// between the runs of a chunked transcription.
    fn run_batch(
        &self,
        mark: CancelMark,
        pcm: Vec<f32>,
        run_options: &RunOptions,
        active_model: &str,
    ) -> Result<Transcript, EngineError> {
        self.touch_activity();
        self.engine.check_cancelled(mark)?;
        if self.get_current_model().as_deref() != Some(active_model) || !self.is_model_loaded() {
            self.load_model(active_model)
                .map_err(|error| EngineError::Failed(error.to_string()))?;
        }
        self.engine.check_cancelled(mark)?;
        self.engine
            .transcribe_since(mark, pcm, run_options.clone())
            .inspect_err(|e| {
                if !matches!(e, EngineError::Cancelled) {
                    self.forget_model_if_engine_dropped(active_model, &e.to_string());
                }
            })
    }
}

/// What a batch transcription runs with, read once before its first run.
struct BatchContext {
    settings: AppSettings,
    active_model: String,
    setup: RunSetup,
}

/// A finished transcription.
pub struct Transcription {
    pub text: String,
    /// The language it ran in and how that was chosen; `None` when there was
    /// no audio to run.
    pub language: Option<LanguageDecision>,
}

/// What one transcription decoded (live or in batch), with how its runs were
/// set up, which post-processing needs to know.
struct RunOutcome {
    setup: RunSetup,
    text: String,
    /// The language the model itself detected, if it reported one.
    model_detected_language: Option<String>,
}

/// One transcription's final text: its output language resolved, then
/// post-processed.
fn finish_text(outcome: RunOutcome) -> String {
    outcome.text
}

/// How every run of one transcription (each chunk, or a whole clip) is
/// configured on the loaded model, and what post-processing needs to know.
struct RunSetup {
    run_options: RunOptions,
    language: LanguageDecision,
}

impl RunSetup {
    fn spoken_language(&self, _model_detected_language: Option<&str>) -> LanguageDecision {
        // Store the exact selected/detected language, not a later settings
        // value or a language inferred from the output text.
        self.language.clone()
    }
}

/// TinyASR is assigned precisely one manifest language and never translates.
fn run_setup(info: &LoadedInfo, settings: &AppSettings, language: LanguageDecision) -> RunSetup {
    let run_options = RunOptions {
        task: Task::Transcribe,
        language: tinyasr_language_hint(language.intent(), &info.capabilities.languages),
        target_language: None,
        vocabulary: vocabulary_for_model(info.supports_vocabulary, &settings.custom_words),
    };
    RunSetup {
        run_options,
        language,
    }
}

/// A batch run's error: a cancel stays recognisable as one.
fn engine_error(e: EngineError) -> anyhow::Error {
    match e {
        EngineError::Cancelled => EngineError::Cancelled.into(),
        e => anyhow::anyhow!("TinyASR transcription failed: {}", e),
    }
}

/// The language every chunk's model reported, if they all agree.
fn agreed_language(transcripts: &[Transcript]) -> Option<String> {
    let mut detected = transcripts.iter().map(|t| t.language.clone());
    detected
        .next()
        .flatten()
        .filter(|first| detected.all(|language| language.as_ref() == Some(first)))
}

fn emit_stream_text(app_handle: &AppHandle, committed: &str, tentative: &str) {
    let _ = StreamTextEvent {
        committed: committed.to_string(),
        tentative: tentative.to_string(),
    }
    .emit(app_handle);
}

fn lock_perf(perf: &Mutex<StreamPerf>) -> MutexGuard<'_, StreamPerf> {
    perf.lock().unwrap_or_else(|e| e.into_inner())
}

struct StreamPerf {
    feed_count: u64,
    emit_count: u64,
    streamed_samples: u64,
    stream_compute_elapsed: Duration,
    last_log: Instant,
    latest_revision: i32,
    latest_input_received_ms: i64,
    latest_audio_committed_ms: i64,
    latest_buffered_ms: i64,
}

impl StreamPerf {
    fn new() -> Self {
        Self {
            feed_count: 0,
            emit_count: 0,
            streamed_samples: 0,
            stream_compute_elapsed: Duration::ZERO,
            last_log: Instant::now(),
            latest_revision: 0,
            latest_input_received_ms: 0,
            latest_audio_committed_ms: 0,
            latest_buffered_ms: 0,
        }
    }

    fn record_feed(&mut self, samples: usize) {
        self.feed_count += 1;
        self.streamed_samples += samples as u64;
    }

    fn record_compute(&mut self, elapsed: Duration) {
        self.stream_compute_elapsed += elapsed;
    }

    fn record_update(&mut self, update: &crate::engine_supervisor::StreamUpdate) {
        self.latest_revision = update.revision;
        self.latest_input_received_ms = update.input_received_ms;
        self.latest_audio_committed_ms = update.audio_committed_ms;
        self.latest_buffered_ms = update.buffered_ms;
    }

    fn record_emit(&mut self) {
        self.emit_count += 1;
    }

    fn maybe_log(&mut self) {
        if self.last_log.elapsed() < STREAM_PERF_LOG_INTERVAL {
            return;
        }

        let audio_secs = self.audio_secs();
        let compute_secs = self.compute_secs();
        debug!(
            "Live preview perf: {:.2}s streamed audio, {:.2}s model compute ({:.2}x real-time), \
             input_received={:.2}s, committed_audio={:.2}s, buffered={}ms, revision={}, \
             {} frames fed, {} updates emitted",
            audio_secs,
            compute_secs,
            real_time_factor(audio_secs, compute_secs),
            self.latest_input_received_ms as f64 / 1000.0,
            self.latest_audio_committed_ms as f64 / 1000.0,
            self.latest_buffered_ms,
            self.latest_revision,
            self.feed_count,
            self.emit_count,
        );
        self.last_log = Instant::now();
    }

    fn log_finalized(&self, chars: usize) {
        let audio_secs = self.audio_secs();
        let compute_secs = self.compute_secs();
        info!(
            "Live preview finalized in {:.2}s model compute for {:.2}s streamed audio ({:.2}x real-time): \
             input_received={:.2}s, committed_audio={:.2}s, buffered={}ms, revision={}, \
             {} frames fed, {} updates emitted, {} chars",
            compute_secs,
            audio_secs,
            real_time_factor(audio_secs, compute_secs),
            self.latest_input_received_ms as f64 / 1000.0,
            self.latest_audio_committed_ms as f64 / 1000.0,
            self.latest_buffered_ms,
            self.latest_revision,
            self.feed_count,
            self.emit_count,
            chars
        );
    }

    fn audio_secs(&self) -> f64 {
        self.streamed_samples as f64 / 16_000.0
    }

    fn compute_secs(&self) -> f64 {
        self.stream_compute_elapsed.as_secs_f64()
    }
}

fn real_time_factor(audio_secs: f64, compute_secs: f64) -> f64 {
    if compute_secs > 0.0 {
        audio_secs / compute_secs
    } else {
        0.0
    }
}

/// Resolve how confidently Omilia knows the language of the text produced by a
/// transcription run. The UI language is deliberately not part of this
/// decision.
/// Custom words provided as TinyASR native context phrases.
fn vocabulary_for_model(supports_vocabulary: bool, custom_words: &[String]) -> Vec<String> {
    if supports_vocabulary {
        custom_words.to_vec()
    } else {
        Vec::new()
    }
}

fn lid_windows(audio: &[f32], preferred_size: usize) -> impl Iterator<Item = &[f32]> {
    const RATE: usize = 16_000;
    let bounded = &audio[..audio.len().min(30 * RATE)];
    // At most six LID attempts, no overlapping work and no unbounded scan.
    bounded
        .chunks(preferred_size.clamp(5 * RATE, 30 * RATE))
        .filter(|chunk| chunk.len() >= RATE / 2)
}

fn auto_candidates(
    preferences: &[String],
    resolve: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    let mut candidates = Vec::new();
    for preference in preferences {
        if let Some(exact) = resolve(preference) {
            let Some(label) = crate::catalog::lid_identity(&exact) else {
                continue;
            };
            if !candidates
                .iter()
                .any(|existing: &String| crate::catalog::lid_identity(existing) == Some(label))
            {
                candidates.push(exact);
            }
        }
    }
    candidates
}

fn tinyasr_language_hint(requested: &str, model_languages: &[String]) -> Option<String> {
    let normalize = |code: &str| code.to_ascii_lowercase().replace('_', "-");
    model_languages
        .iter()
        .find(|candidate| normalize(candidate) == normalize(requested))
        .cloned()
}

/// Drain a stream command channel, ignoring fed audio, until the caller
/// finalizes or cancels. Used when streaming can't actually run (model not
/// loaded / not streaming-capable) so the finalize handshake still completes
/// and the caller falls back to batch transcription.
fn drain_until_finalize(rx: mpsc::Receiver<StreamCmd>) {
    while let Ok(cmd) = rx.recv() {
        match cmd {
            StreamCmd::Feed(_) => {}
            StreamCmd::Finalize { reply, .. } => {
                let _ = reply.send(Ok(None));
                break;
            }
            StreamCmd::Cancel => break,
        }
    }
}

/// Log the compute devices TinyASR registers.
///
/// Devices are listed by a transcription worker process (see
/// [`crate::engine_supervisor`]), so GPU driver initialization never runs in
/// the app process. Listing opens the GPU, which on macOS loads ggml's Metal
/// library and compiles it when the system shader cache does not hold it yet
/// (the first launch after an install or update), so the app calls this from
/// a background thread instead of its startup path.
pub fn report_compute_devices(tm: &TranscriptionManager) {
    match transcribe_compute_devices(&tm.engine) {
        Ok(devices) => info!(
            "TinyASR initialized with {} compute device(s): [{}]",
            devices.len(),
            devices
                .iter()
                .map(|d| format!("{} ({})", d.name, d.kind))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(e) => warn!("TinyASR compute devices are unavailable: {}", e),
    }
}

/// Human-readable list of the TinyASR compute devices, for the
/// `--list-devices` flag. The reported `index` is the value to pass to
/// `--device-index`. Errors if the devices could not be listed.
pub fn describe_compute_devices(tm: &TranscriptionManager) -> Result<Vec<String>> {
    Ok(transcribe_compute_devices(&tm.engine)?
        .into_iter()
        .map(|d| {
            let idx = d
                .index
                .map(|i| i.to_string())
                .unwrap_or_else(|| "-".to_string());
            let vram_mb = d.memory_total / (1024 * 1024);
            format!(
                "index={} kind={} name={} vram={}MB",
                idx,
                d.kind,
                d.label(),
                vram_mb
            )
        })
        .collect())
}

#[derive(Serialize, Clone, Debug, Type)]
pub struct GpuDeviceOption {
    pub id: String,
    pub name: String,
    pub total_vram_mb: usize,
}

/// The compute devices the latest worker listed. On a host without GPU
/// access every worker is CPU-only, so it lists no GPU.
fn transcribe_compute_devices(engine: &EngineSupervisor) -> Result<Vec<DeviceInfo>> {
    engine
        .devices()
        .ok_or_else(|| anyhow::anyhow!("compute devices could not be listed (see the log for why)"))
}

#[derive(Serialize, Clone, Debug, Type)]
pub struct AvailableAccelerators {
    pub transcribe: Vec<String>,
    pub gpu_devices: Vec<GpuDeviceOption>,
}

/// Return the accelerators available to this process on its current host.
pub fn get_available_accelerators(_tm: &TranscriptionManager) -> AvailableAccelerators {
    let transcribe_options = vec!["cpu".to_string()];

    AvailableAccelerators {
        transcribe: transcribe_options,
        gpu_devices: Vec::new(),
    }
}

impl Drop for TranscriptionManager {
    fn drop(&mut self) {
        // Skip shutdown unless this is the very last clone. TranscriptionManager
        // is cloned by initiate_model_load() and the watcher thread — those
        // clones dropping must not kill the watcher. The watcher thread holds
        // its own clone, so current_model_id's strong_count is always >= 2 while
        // the watcher is alive. (current_model_id is only ever cloned along with
        // the manager; shutdown_signal is not, since the watcher also holds a
        // standalone clone of it.) When it reaches 1, only this instance
        // remains and we can safely shut down.
        if Arc::strong_count(&self.current_model_id) > 1 {
            return;
        }

        // Signal the watcher thread to shutdown
        self.shutdown_signal.store(true, Ordering::Relaxed);

        // Wait for the thread to finish gracefully.
        // Use match instead of unwrap to avoid panicking if the mutex is
        // poisoned — a panic inside Drop calls abort().
        let mut guard = match self.watcher_handle.lock() {
            Ok(g) => g,
            Err(e) => {
                warn!("Recovered poisoned watcher_handle mutex during TranscriptionManager drop — a panic occurred earlier this session");
                e.into_inner()
            }
        };
        if let Some(handle) = guard.take() {
            if let Err(e) = handle.join() {
                warn!("Failed to join idle watcher thread: {:?}", e);
            } else {
                debug!("Idle watcher thread joined successfully");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_router_counts_dropped_samples_and_close_stops_new_feeds() {
        let router = StreamRouter::new();
        let (rx, cancelled) = router.open_with_capacity(128);
        for _ in 0..128 {
            router.feed(&[1.0, 2.0]);
        }
        router.feed(&[3.0, 4.0, 5.0]);
        assert_eq!(router.dropped.load(Ordering::Acquire), 3);
        let route = router.take().unwrap();
        route.cancelled.store(true, Ordering::Release);
        assert!(matches!(
            route.tx.try_send(StreamCmd::Cancel),
            Err(mpsc::TrySendError::Full(_))
        ));
        drop(route);
        router.feed(&[6.0]);
        assert_eq!(router.dropped.load(Ordering::Acquire), 3);
        assert!(cancelled.load(Ordering::Acquire));
        assert_eq!(
            rx.into_iter()
                .filter(|v| matches!(v, StreamCmd::Feed(_)))
                .count(),
            128
        );
    }

    #[test]
    fn router_bounds_audio_during_cold_load_and_releases_budget_on_receive() {
        let router = StreamRouter::new();
        let (rx, _) = router.open();
        let audio = vec![0.2; MAX_QUEUED_SAMPLES as usize];
        router.feed(&audio);
        router.feed(&[0.3]);
        assert_eq!(router.dropped.load(Ordering::Acquire), 1);
        let budget = Arc::clone(&router.route.lock().unwrap().as_ref().unwrap().queued);
        assert_eq!(budget.load(Ordering::Acquire), MAX_QUEUED_SAMPLES);
        let StreamCmd::Feed(pcm) = rx.recv().unwrap() else {
            panic!("expected audio");
        };
        assert_eq!(pcm.into_pcm().len(), audio.len());
        assert_eq!(budget.load(Ordering::Acquire), 0);
        router.feed(&[0.4]);
        assert_eq!(router.dropped.load(Ordering::Acquire), 1);
        drop(rx);
        assert_eq!(budget.load(Ordering::Acquire), 0);
        router.feed(&[0.4]);
        assert_eq!(budget.load(Ordering::Acquire), 0);
        assert_eq!(router.dropped.load(Ordering::Acquire), 2);
    }

    fn languages(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| (*code).to_string()).collect()
    }

    #[test]
    fn tinyasr_language_hint_preserves_the_selected_script() {
        let supported = languages(&["hi", "hi_deva", "ur"]);
        assert_eq!(
            tinyasr_language_hint("hi-Deva", &supported).as_deref(),
            Some("hi_deva")
        );
        assert_eq!(
            tinyasr_language_hint("ur", &supported).as_deref(),
            Some("ur")
        );
        assert_eq!(tinyasr_language_hint("ja", &supported), None);
        assert_eq!(tinyasr_language_hint("auto", &supported), None);
    }
    #[test]
    fn tinyasr_final_text_keeps_negation_repeats_and_other_language_words_in_raw() {
        let raw = "No, I don't want it. Um, I love Karachi. السلام علیکم";
        let setup = RunSetup {
            run_options: RunOptions {
                language: Some("en".into()),
                ..Default::default()
            },
            language: LanguageDecision {
                language: Some("en".into()),
                source: LanguageSource::Selected,
            },
        };
        let outcome = RunOutcome {
            setup,
            text: raw.to_owned(),
            model_detected_language: Some("en".into()),
        };
        assert_eq!(finish_text(outcome), raw);
    }
    #[test]
    fn auto_uses_only_resolved_configured_languages_and_first_script_variant() {
        let preferences = languages(&[
            "ur",
            "xx",
            "hi-Deva",
            "hi",
            "en",
            "ku-Kurmanji",
            "ku-Sorani",
        ]);
        let resolve = |code: &str| match code {
            "ur" | "hi-Deva" | "hi" | "ku-Kurmanji" | "ku-Sorani" => Some(code.to_string()),
            _ => None, // unsupported or not installed
        };
        assert_eq!(
            auto_candidates(&preferences, resolve),
            languages(&["ur", "hi-Deva", "ku-Kurmanji", "ku-Sorani"])
        );
    }

    #[test]
    fn actual_run_setup_never_translates_despite_legacy_saved_setting() {
        let info: LoadedInfo = serde_json::from_value(serde_json::json!({
            "arch": "tinyasr", "variant": "hi-mr-ur", "backend": "CPU", "device": "TinyASR CPU",
            "on_gpu": false, "capabilities": {
                "supports_streaming": true, "supports_translate": false,
                "supports_language_detect": false, "languages": ["hi", "hi_Deva", "ur"]
            }, "supports_initial_prompt": false,
            "supports_long_form": true, "supports_vocabulary": true,
        }))
        .unwrap();
        let settings = AppSettings {
            translate_to_english: true,
            ..Default::default()
        };
        let language = LanguageDecision {
            language: Some("hi-Deva".into()),
            source: LanguageSource::Selected,
        };
        let setup = run_setup(&info, &settings, language);
        assert_eq!(setup.run_options.language.as_deref(), Some("hi_Deva"));
        assert_eq!(setup.run_options.task, Task::Transcribe);
        assert!(setup.run_options.target_language.is_none());
        assert_eq!(
            setup.spoken_language(None).language.as_deref(),
            Some("hi-Deva")
        );
    }
    #[test]
    fn lid_retries_after_a_silent_opening_but_limits_the_scan_to_thirty_seconds() {
        let mut pcm = vec![0.0; 45 * 16_000];
        pcm[8 * 16_000] = 0.1;
        let spans: Vec<_> = lid_windows(&pcm, 5 * 16_000).collect();
        assert_eq!(spans.len(), 6);
        assert!(spans[0].iter().all(|sample| *sample == 0.0));
        assert!(spans[1].iter().any(|sample| *sample != 0.0));
        assert_eq!(
            spans.iter().map(|span| span.len()).sum::<usize>(),
            30 * 16_000
        );
        assert_eq!(lid_windows(&pcm[..7999], 1).count(), 0);
    }
}
