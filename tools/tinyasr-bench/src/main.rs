#[path = "../../../src-tauri/src/tinyasr_engine.rs"]
mod tinyasr_engine;
use anyhow::{bail, Result};
use std::{
    path::{Path, PathBuf},
    time::Instant,
};
use tinyasr_engine::{Engine, LanguageDetector, VadScorer};

fn read_pcm16_wav(path: &Path) -> Result<Vec<f32>> {
    let b = std::fs::read(path)?;
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        bail!("not a WAVE file");
    }
    let mut offset = 12;
    let mut fmt = false;
    while offset + 8 <= b.len() {
        let size = u32::from_le_bytes(b[offset + 4..offset + 8].try_into()?) as usize;
        let end = offset + 8 + size;
        if end > b.len() {
            bail!("truncated chunk");
        }
        let chunk = &b[offset + 8..end];
        match &b[offset..offset + 4] {
            b"fmt " if chunk.len() >= 16 => {
                fmt = u16::from_le_bytes(chunk[0..2].try_into()?) == 1
                    && u16::from_le_bytes(chunk[2..4].try_into()?) == 1
                    && u32::from_le_bytes(chunk[4..8].try_into()?) == 16000
                    && u16::from_le_bytes(chunk[14..16].try_into()?) == 16;
            }
            b"data" if fmt => {
                return Ok(chunk
                    .chunks_exact(2)
                    .map(|x| i16::from_le_bytes([x[0], x[1]]) as f32 / 32768.)
                    .collect())
            }
            _ => {}
        }
        offset = end + (size % 2);
    }
    bail!("missing 16k mono PCM16")
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() < 5 {
        bail!("usage: <pack> <vad> <lang> <wav> [<wav> ...]");
    }
    let start = Instant::now();
    let engine = Engine::load(Path::new(&args[1]), Path::new(&args[2]), 2)?;
    println!(
        "runtime_version={} load_ms={:.2} languages={:?}",
        tinyasr::version(),
        start.elapsed().as_secs_f64() * 1000.,
        engine.languages()
    );
    assert!(engine.session("").is_err());
    assert!(engine.session("en,ur").is_err());
    assert!(engine.session("zz-invalid").is_err());
    assert_eq!(engine.transcribe(&args[3], &[])?, "");
    let mut silence = engine.session(&args[3])?;
    silence.push(&vec![0.; 16000]);
    assert_eq!(silence.finish(), "");
    assert_eq!(silence.finish(), "");
    let mut vad = VadScorer::load(Path::new(&args[2]))?;
    let first = vad.score(&vec![0.; vad.frame_samples()])?;
    assert!(first < 0.5);
    assert!(vad.score(&[0.]).is_err());
    vad.reset();
    assert_eq!(first, vad.score(&vec![0.; vad.frame_samples()])?);
    let dir = PathBuf::from(&args[1]).parent().unwrap().to_owned();
    let lid = if dir.join("tinylid.bin").is_file() {
        Some(LanguageDetector::load(
            &dir.join("tinylid.bin"),
            Path::new(&args[2]),
            2,
        )?)
    } else {
        None
    };
    if let Some(ref lid) = lid {
        assert_eq!(lid.detect(&vec![0.; 16000], &["en", "ur"]), None);
        assert_eq!(lid.detect(&vec![0.; 16000], &[]), None);
    }
    for f in &args[4..] {
        let pcm = read_pcm16_wav(Path::new(f))?;
        println!(
            "fixture={} audio_seconds={:.2}",
            f,
            pcm.len() as f32 / 16000.
        );
        if let Some(ref lid) = lid {
            let t = Instant::now();
            let guess = lid.detect(&pcm, &["en", "ur"]);
            println!(
                "lid_ms={:.2} lid={:?}",
                t.elapsed().as_secs_f64() * 1000.,
                guess
            );
        }
        let t = Instant::now();
        let text = engine.transcribe(&args[3], &pcm)?;
        println!(
            "batch_ms={:.2} batch={:?}",
            t.elapsed().as_secs_f64() * 1000.,
            text
        );
        let t = Instant::now();
        let mut s = engine.session(&args[3])?;
        let mut first = None;
        let mut partials = 0;
        let mut prev = String::new();
        for (i, chunk) in pcm.chunks(2560).enumerate() {
            let p = s.push(chunk);
            if p != prev {
                partials += 1;
                if !p.is_empty() && first.is_none() {
                    first = Some((i + 1, t.elapsed().as_secs_f64() * 1000.));
                }
            }
            prev = p;
        }
        let stream_ms = t.elapsed().as_secs_f64() * 1000.;
        let t = Instant::now();
        let out = s.finish();
        let tail = t.elapsed().as_secs_f64() * 1000.;
        assert_eq!(out, s.finish());
        assert_eq!(out, s.push(&[0.1; 512]));
        assert!(!text.trim().is_empty());
        assert!(!out.trim().is_empty());
        println!(
            "first_partial={:?} partial_updates={} stream_push_ms={:.2} finish_ms={:.2} final={:?}",
            first, partials, stream_ms, tail, out
        );
    }
    Ok(())
}
