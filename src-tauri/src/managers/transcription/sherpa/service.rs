//! One warmed recognizer, exclusively owned by its persistent worker thread.
use super::{realtime::Feeder, SherpaEngine};
use crate::latency::LatencySession;
use crate::managers::model::ModelManager;
use crate::managers::transcription::{
    drain_until_finalize, emit_stream_text, LiveOutput, StreamCmd,
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;
use std::sync::{
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc, Arc,
};
use std::time::{Duration, Instant};

pub(crate) struct Service {
    tx: mpsc::Sender<Request>,
}

struct Request {
    rx: mpsc::Receiver<StreamCmd>,
    cancelled: Arc<AtomicBool>,
    latency: LatencySession,
    active: Arc<AtomicBool>,
    dropped: Arc<AtomicU64>,
    partial: Box<dyn FnMut(&str) + Send>,
    done: mpsc::Sender<()>,
}

impl Service {
    pub fn from_environment() -> Option<Arc<Self>> {
        let root = std::env::var_os("OMILIA_SHERPA_ASSETS")?;
        let (tx, rx) = mpsc::channel::<Request>();
        std::thread::spawn(move || {
            let mut engine = load(Path::new(&root));
            if let Err(error) = &engine {
                log::error!("Sherpa warmup failed: {error:#}");
            }
            for mut request in rx {
                match &mut engine {
                    Ok(engine) => run(engine, &mut request),
                    Err(_) => drain_until_finalize(request.rx),
                }
                let _ = request.done.send(());
            }
        });
        Some(Arc::new(Self { tx }))
    }

    pub(in crate::managers::transcription) fn run(
        &self,
        rx: mpsc::Receiver<StreamCmd>,
        cancelled: Arc<AtomicBool>,
        latency: LatencySession,
        active: Arc<AtomicBool>,
        dropped: Arc<AtomicU64>,
        app: tauri::AppHandle,
    ) {
        let (done, completed) = mpsc::channel();
        let partial = Box::new(move |text: &str| emit_stream_text(&app, "", text));
        if self
            .tx
            .send(Request {
                rx,
                cancelled,
                latency,
                active,
                dropped,
                partial,
                done,
            })
            .is_ok()
        {
            let _ = completed.recv();
        }
    }
}

fn load(root: &Path) -> Result<SherpaEngine> {
    #[derive(Deserialize)]
    struct Pins {
        runtime_sha256: String,
        onnxruntime_sha256: String,
        model_manifest_sha256: String,
    }
    let pins: Pins = serde_json::from_slice(&std::fs::read(root.join("preparation.json"))?)?;
    let dll = root.join("runtime/sherpa-onnx-c-api.dll");
    ModelManager::verify_sherpa_file(&dll, &pins.runtime_sha256)?;
    ModelManager::verify_sherpa_file(
        &root.join("runtime/onnxruntime.dll"),
        &pins.onnxruntime_sha256,
    )?;
    ModelManager::verify_sherpa_file(&root.join("model/model.json"), &pins.model_manifest_sha256)?;
    let models = tauri::async_runtime::block_on(ModelManager::prepare_sherpa_bundle(
        &root.join("model"),
        false,
    ))?;
    let engine = SherpaEngine::load(&dll, &models).context("Sherpa warmup")?;
    log::info!("Sherpa warm recognizer ready: {}", engine.api.version);
    Ok(engine)
}

fn run(engine: &mut SherpaEngine, request: &mut Request) {
    let mut feeder = match Feeder::new(engine) {
        Ok(feeder) => feeder,
        Err(error) => {
            log::error!("Sherpa stream start failed: {error:#}");
            while let Ok(cmd) = request.rx.recv() {
                match cmd {
                    StreamCmd::Finalize { reply, .. } => {
                        let _ = reply.send(Ok(None));
                        break;
                    }
                    StreamCmd::Cancel => break,
                    _ => {}
                }
            }
            return;
        }
    };
    request.active.store(true, Ordering::Release);
    request.latency.stream_started();
    let mut failed = false;
    let mut displayed = String::new();
    let mut last_emit = None;
    loop {
        match request.rx.recv_timeout(Duration::from_millis(34)) {
            Ok(StreamCmd::Feed(pcm)) => {
                let pcm = pcm.into_pcm();
                if !failed && !request.cancelled.load(Ordering::Acquire) {
                    if let Err(error) = feeder.push(&pcm) {
                        log::warn!("Sherpa feed failed: {error:#}");
                        failed = true;
                    }
                }
            }
            Ok(StreamCmd::Finalize { reply, .. }) => {
                let dropped = request.dropped.load(Ordering::Acquire);
                log::info!(
                    "Sherpa input finished: chunks={}, samples={}, dropped_samples={dropped}",
                    feeder.chunks,
                    feeder.received
                );
                let result = if request.cancelled.load(Ordering::Acquire) {
                    Err(crate::engine_supervisor::EngineError::Cancelled)
                } else if failed || dropped > 0 {
                    Ok(Some(LiveOutput::Recovery(feeder.latest.clone())))
                } else {
                    match feeder.finish() {
                        Ok(text) if !text.text.trim().is_empty() => {
                            Ok(Some(LiveOutput::Sherpa(text)))
                        }
                        Ok(_) => Ok(Some(LiveOutput::Recovery(feeder.latest.clone()))),
                        Err(error) => {
                            log::warn!("Sherpa finish failed: {error:#}");
                            Ok(Some(LiveOutput::Recovery(feeder.latest.clone())))
                        }
                    }
                };
                let _ = reply.send(result);
                return;
            }
            Ok(StreamCmd::Cancel) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if !request.cancelled.load(Ordering::Acquire)
            && feeder.latest != displayed
            && last_emit.is_none_or(|last: Instant| last.elapsed() >= Duration::from_millis(34))
        {
            request.latency.partial();
            (request.partial)(&feeder.latest);
            displayed.clone_from(&feeder.latest);
            last_emit = Some(Instant::now());
            log::debug!(
                "Sherpa partial: chunks={}, samples={}, key_held={}",
                feeder.chunks,
                feeder.received,
                request.latency.report().key_up.is_none()
            );
        }
    }
}

fn fixture_samples(wav: &Path) -> Result<Vec<f32>> {
    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    anyhow::ensure!(
        spec.channels == 1
            && spec.sample_rate == 16_000
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int
            && reader.duration() as usize <= super::MAX_SAMPLES,
        "Expected at most five minutes of mono PCM16 16 kHz audio"
    );
    Ok(reader
        .samples::<i16>()
        .map(|v| v.map(|s| f32::from(s) / 32768.0))
        .collect::<std::result::Result<_, _>>()?)
}

/// Real native stop proof, repeated-session soak, and forced bounded-queue drop.
/// Stop timings exclude load and use accelerated feeds, not physical hotkeys.
pub fn evaluate_controller_fixture(
    root: &Path,
    wav: &Path,
    iterations: usize,
) -> Result<serde_json::Value> {
    use crate::managers::transcription::{dictation, StreamRouter, Transcription};
    anyhow::ensure!((1..=200).contains(&iterations), "Soak count must be 1..200");
    let mut engine = load(root)?;
    let mut proof = Vec::new();
    let fixtures = wav.parent().context("Fixture directory is missing")?;
    let mut medians = Vec::new();
    for name in [
        "synthetic-05s.wav",
        "synthetic-30s.wav",
        "synthetic-60s.wav",
    ] {
        let samples = fixture_samples(&fixtures.join(name))?;
        let mut tails = Vec::new();
        let mut text = String::new();
        let mut early = true;
        for _ in 0..3 {
            let mut feeder = Feeder::new(&mut engine)?;
            let mut partial_before_end = false;
            for frame in samples.chunks(512) {
                feeder.push(frame)?;
                partial_before_end |=
                    !feeder.latest.trim().is_empty() && feeder.received < samples.len();
            }
            let released = Instant::now();
            text = feeder.finish()?.text;
            tails.push(released.elapsed().as_secs_f64() * 1000.0);
            early &= partial_before_end;
        }
        let mut ordered = tails.clone();
        ordered.sort_by(f64::total_cmp);
        medians.push(ordered[1]);
        proof.push(
            serde_json::json!({ "fixture":name, "text":text, "audio_ms":samples.len() as f64/16.0,
            "partial_before_end":early, "tail_runs_ms":tails, "median_tail_ms":ordered[1] }),
        );
    }
    let samples = fixture_samples(wav)?;
    anyhow::ensure!(
        !samples.is_empty() && samples.len() <= 160_000,
        "Soak needs a fixture of at most ten seconds"
    );
    let started = Instant::now();
    let mut first_text = None;
    let mut same_text = true;
    let mut forced_partial = String::new();
    let mut forced_drops = 0;
    let mut forced_report = None;
    // Last iteration deliberately fills ingress before processing 32 ms frames.
    for index in 0..=iterations {
        let forced = index == iterations;
        let router = StreamRouter::new();
        let (rx, cancelled) = if forced {
            router.open_with_capacity(128)
        } else {
            router.open()
        };
        let latency = LatencySession::new(index as u64, Instant::now());
        for frame in samples.chunks(if forced { 512 } else { 2560 }) {
            latency.audio(frame.len());
            router.feed(frame);
        }
        latency.release(Instant::now());
        let route = router.take().context("Soak route missing")?;
        let (reply, result) = mpsc::channel();
        let sample_count = samples.len();
        let finisher = std::thread::spawn(move || {
            route.tx.send(StreamCmd::Finalize {
                reply,
                samples: sample_count,
            })
        });
        let (done, _completed) = mpsc::channel();
        run(
            &mut engine,
            &mut Request {
                rx,
                cancelled,
                latency: latency.clone(),
                active: Arc::new(AtomicBool::new(false)),
                dropped: Arc::clone(&router.dropped),
                partial: Box::new(|_| {}),
                done,
            },
        );
        finisher
            .join()
            .map_err(|_| anyhow::anyhow!("Soak finalizer failed"))??;
        let output = result.recv()??.context("Native soak returned no result")?;
        if forced {
            let LiveOutput::Recovery(partial) = output else {
                anyhow::bail!("Forced queue drop did not request recovery");
            };
            forced_drops = router.dropped.load(Ordering::Acquire);
            anyhow::ensure!(
                forced_drops > 0 && !partial.trim().is_empty(),
                "Missing forced-drop partial"
            );
            latency.fallback();
            let recovered =
                dictation::recover(Some(partial), true, || -> Result<Transcription> {
                    anyhow::bail!("Deliberately forced batch decoder failure")
                })?;
            forced_partial = recovered.text;
            forced_report = Some(latency.report());
        } else {
            let LiveOutput::Sherpa(result) = output else {
                anyhow::bail!("Unexpected fallback during native soak");
            };
            anyhow::ensure!(
                router.dropped.load(Ordering::Acquire) == 0 && !result.text.trim().is_empty(),
                "Invalid native soak result"
            );
            if let Some(first) = &first_text {
                same_text &= first == &result.text;
            } else {
                first_text = Some(result.text);
            }
        }
        if index % 20 == 0 {
            log::info!("Native soak completed session {index}/{iterations}");
        }
    }
    let min = medians.iter().copied().fold(f64::INFINITY, f64::min);
    let max = medians.iter().copied().fold(0.0, f64::max);
    let early = proof.iter().all(|v| v["partial_before_end"] == true);
    Ok(
        serde_json::json!({ "runtime_version":engine.api.version, "onnxruntime_version":engine.api.onnx_version,
        "feed_mode":"accelerated_native_worker_proof", "proof":proof, "median_tail_spread_ms":max-min,
        "tail_gate_passed":max-min<=50.0, "soak_requested":iterations, "soak_completed":iterations,
        "soak_same_text":same_text, "soak_wall_ms":started.elapsed().as_secs_f64()*1000.0,
        "forced_drop_samples":forced_drops, "forced_batch_failure":true,
        "forced_recovered_partial":forced_partial, "forced_latency_report":forced_report,
        "passed":early && same_text && max-min<=50.0 }),
    )
}

/// Paced synthetic input through the production bounded router and worker.
/// Repeats a short fixture to ten seconds; it does not use a microphone/paste.
pub fn evaluate_paced_fixture(root: &Path, wav: &Path) -> Result<serde_json::Value> {
    use crate::managers::transcription::StreamRouter;
    use std::sync::Mutex;
    let mut reader = hound::WavReader::open(wav)?;
    let spec = reader.spec();
    anyhow::ensure!(
        spec.channels == 1
            && spec.sample_rate == 16_000
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "Expected 16 kHz mono PCM16 fixture"
    );
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|v| v.map(|s| f32::from(s) / 32768.0))
        .collect::<std::result::Result<_, _>>()?;
    anyhow::ensure!(
        !samples.is_empty() && samples.len() <= super::MAX_SAMPLES,
        "Invalid fixture duration"
    );
    let repeats = 160_000usize.div_ceil(samples.len());
    let audio: Vec<f32> = (0..repeats).flat_map(|_| samples.iter().copied()).collect();
    let audio_samples = audio.len();
    let mut engine = load(root)?;
    let router = Arc::new(StreamRouter::new());
    let (rx, cancelled) = router.open();
    let released = Arc::new(AtomicBool::new(false));
    let measurements = Arc::new(Mutex::new((0usize, None, false)));
    let observed = Arc::clone(&measurements);
    let release_observed = Arc::clone(&released);
    let start = Instant::now();
    let partial = Box::new(move |_text: &str| {
        if let Ok(mut stats) = observed.lock() {
            stats.0 += 1;
            stats
                .1
                .get_or_insert(start.elapsed().as_secs_f64() * 1000.0);
            stats.2 |= !release_observed.load(Ordering::Acquire);
        }
    });
    let producer_router = Arc::clone(&router);
    let producer = std::thread::spawn(move || -> Result<_> {
        for (index, frame) in audio.chunks(512).enumerate() {
            let deadline = start + Duration::from_millis(index as u64 * 32);
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
            producer_router.feed(frame);
        }
        let deadline = start + Duration::from_secs_f64(audio_samples as f64 / 16000.0);
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        released.store(true, Ordering::Release);
        let key_up = Instant::now();
        let route = producer_router.take().context("Missing paced route")?;
        let (reply, result) = mpsc::channel();
        route.tx.send(StreamCmd::Finalize {
            reply,
            samples: audio_samples,
        })?;
        Ok((key_up, result))
    });
    let (done, _done_rx) = mpsc::channel();
    let latency = LatencySession::new(0, start);
    run(
        &mut engine,
        &mut Request {
            rx,
            cancelled,
            latency,
            active: Arc::new(AtomicBool::new(false)),
            dropped: Arc::clone(&router.dropped),
            partial,
            done,
        },
    );
    let (key_up, result) = producer
        .join()
        .map_err(|_| anyhow::anyhow!("Paced producer failed"))??;
    let result = result.recv()??.context("Paced stream requested fallback")?;
    let LiveOutput::Sherpa(text) = result else {
        anyhow::bail!("Unexpected native engine result");
    };
    let stats = measurements
        .lock()
        .map_err(|_| anyhow::anyhow!("Paced measurements poisoned"))?;
    anyhow::ensure!(
        stats.2 && router.dropped.load(Ordering::Acquire) == 0,
        "No early partial or audio dropped"
    );
    Ok(
        serde_json::json!({ "text": text.text, "audio_ms": audio_samples as f64/16.0,
        "feed_mode": "paced_32ms_frames_through_live_worker", "stream_mode": true,
        "fallback_used": false, "partial_count": stats.0, "first_partial_ms": stats.1,
        "partial_before_release": stats.2, "dropped_samples": router.dropped.load(Ordering::Acquire),
        "tail_ms": key_up.elapsed().as_secs_f64()*1000.0, "runtime_version": engine.api.version,
        "onnxruntime_version": engine.api.onnx_version }),
    )
}
