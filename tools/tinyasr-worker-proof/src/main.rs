//! Isolated subprocess integration proof, using Omilia's actual wire protocol,
//! worker, supervisor, allocator and native TinyASR adapter without Tauri.
//! These modules also contain app-only APIs, intentionally unused here.
#![allow(dead_code, unused_imports)]

#[path = "../../../src-tauri/src/engine_supervisor/mod.rs"]
mod engine_supervisor;
#[path = "../../../src-tauri/src/memory.rs"]
mod memory;
#[path = "../../../src-tauri/src/tinyasr_engine.rs"]
mod tinyasr_engine;

use anyhow::{ensure, Context, Result};
use engine_supervisor::*;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read_pcm16(path: &Path) -> Result<Vec<f32>> {
    let reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    ensure!(
        spec.sample_rate == 16_000
            && spec.channels == 1
            && spec.bits_per_sample == 16
            && spec.sample_format == hound::SampleFormat::Int,
        "expected a mono 16 kHz PCM16 WAV"
    );
    reader
        .into_samples::<i16>()
        .map(|sample| Ok(sample? as f32 / 32768.0))
        .collect()
}

// The supervisor's optional fixture tests use this entry point. The proof
// executable itself exercises the real supervisor, not a copy or stub.
#[cfg(test)]
mod audio_toolkit {
    pub fn read_wav_samples(path: std::path::PathBuf) -> anyhow::Result<Vec<f32>> {
        super::read_pcm16(&path)
    }
}

fn main() -> Result<()> {
    // The supervisor respawns this proof executable, then the actual worker
    // reads framed requests and f32 PCM through stdin and replies over stdout.
    if is_worker_invocation() {
        std::process::exit(run_worker());
    }

    let args: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        args.len() == 4,
        "Usage: omilia-tinyasr-worker-proof <ASR.tzf> <silero.onnx> <PCM16.wav> <language>"
    );

    let lang = args[3].to_str().context("non-Unicode language code")?;
    let model_path = Path::new(&args[0]);
    let vad_path = Path::new(&args[1]);
    let wav_path = Path::new(&args[2]);
    let pcm = read_pcm16(wav_path)?;
    ensure!(!pcm.is_empty(), "empty fixture");

    let engine = EngineSupervisor::new(false);
    let started = Instant::now();
    let info = engine.load(LoadSpec {
        path: model_path.to_path_buf(),
        vad_path: vad_path.to_path_buf(),
        backend: Backend::Cpu,
        device: DeviceSelector::Auto,
    })?;
    let load_ms = started.elapsed().as_millis();
    let devices = engine.devices().context("CPU device query failed")?;
    ensure!(
        devices.len() == 1 && !devices[0].is_gpu() && !info.on_gpu,
        "TinyASR worker must expose only CPU"
    );

    let run = RunOptions {
        language: Some(lang.into()),
        ..Default::default()
    };

    // Exactly one explicit pack language only; prohibit remote-protocol
    // clients from accidentally using auto or an old translation task.
    for invalid in [
        RunOptions {
            language: Some("xx".into()),
            ..Default::default()
        },
        RunOptions::default(),
        RunOptions {
            task: Task::Translate,
            target_language: Some("en".into()),
            ..run.clone()
        },
    ] {
        ensure!(
            engine.transcribe(pcm.clone(), invalid).is_err(),
            "invalid language/task reached recognition"
        );
    }

    let started = Instant::now();
    let batch = engine.transcribe(pcm.clone(), run.clone())?;
    let batch_ms = started.elapsed().as_millis();
    ensure!(!batch.text.trim().is_empty(), "empty batch transcript");
    ensure!(
        batch.language.as_deref() == Some(lang),
        "incorrect final language"
    );

    let updates = Arc::new(AtomicUsize::new(0));
    let update_counter = Arc::clone(&updates);
    let stream = engine.start_stream(run.clone(), StreamOptions::default(), move |progress| {
        if progress
            .text
            .is_some_and(|text| !text.full.trim().is_empty())
        {
            update_counter.fetch_add(1, Ordering::Relaxed);
        }
    })?;
    // Accelerated one-second frame batches: explicitly not a realtime mic test.
    for chunk in pcm.chunks(16_000) {
        stream.feed(chunk.to_vec());
    }
    let final_text = stream.finalize(true)?.context("no final stream result")?;
    ensure!(final_text.text.full == batch.text, "stream/batch mismatch");
    ensure!(
        final_text.language.as_deref() == Some(lang),
        "stream language changed"
    );

    let cancelled = engine.start_stream(run.clone(), StreamOptions::default(), |_| {})?;
    cancelled.feed(pcm[..pcm.len().min(16_000)].to_vec());
    engine.cancel();
    ensure!(
        matches!(cancelled.finalize(true), Err(EngineError::Cancelled)),
        "cancel produced or permitted a final result"
    );
    let sample_count = pcm.len();
    let restarted = engine.transcribe(pcm, run)?;
    ensure!(restarted.text == batch.text, "post-cancel result changed");

    // Record exact fixture identity and a transcript digest, not private audio.
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "fixture": wav_path.file_name().context("fixture filename")?.to_string_lossy(),
            "input_sha256": sha256(&std::fs::read(wav_path)?),
            "model_sha256": sha256(&std::fs::read(model_path)?),
            "silero_sha256": sha256(&std::fs::read(vad_path)?),
            "audio_seconds": sample_count as f64 / 16000.0,
            "language": lang,
            "reported_languages": info.capabilities.languages,
            "backend": info.backend,
            "compute_devices": devices.len(),
            "load_ms": load_ms,
            "batch_ms": batch_ms,
            "preview_updates": updates.load(Ordering::Relaxed),
            "transcript_sha256": sha256(batch.text.as_bytes()),
            "transcript_chars": batch.text.chars().count(),
            "batch_live_equal": true,
            "unknown_or_missing_language_rejected": true,
            "translation_rejected": true,
            "cancelled_without_final": true,
            "next_batch_equal": true,
        }))?
    );
    Ok(())
}
