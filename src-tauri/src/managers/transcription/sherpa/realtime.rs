//! 160 ms feeder driven on the native worker, never the hardware callback.
use super::{DictationEngine, Transcription, CHUNK_SAMPLES};
use anyhow::{Context, Result};

pub(super) struct Feeder<'a> {
    engine: &'a mut dyn DictationEngine,
    tail: Vec<f32>,
    pub received: usize,
    pub chunks: usize,
    pub latest: String,
}

impl<'a> Feeder<'a> {
    pub fn new(engine: &'a mut dyn DictationEngine) -> Result<Self> {
        if let Err(error) = engine.start() {
            engine.cancel();
            return Err(error);
        }
        Ok(Self {
            engine,
            tail: Vec::with_capacity(CHUNK_SAMPLES),
            received: 0,
            chunks: 0,
            latest: String::new(),
        })
    }

    pub fn push(&mut self, mut samples: &[f32]) -> Result<()> {
        // Only the recovery copy is capped; live recognition keeps receiving.
        self.received = self
            .received
            .checked_add(samples.len())
            .context("Audio sample counter overflow")?;
        while !samples.is_empty() {
            let n = samples.len().min(CHUNK_SAMPLES - self.tail.len());
            self.tail.extend_from_slice(&samples[..n]);
            samples = &samples[n..];
            if self.tail.len() == CHUNK_SAMPLES {
                self.flush()?;
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        if self.tail.is_empty() {
            return Ok(());
        }
        let pcm = std::mem::replace(&mut self.tail, Vec::with_capacity(CHUNK_SAMPLES));
        self.engine.push_audio(pcm)?;
        self.chunks += 1;
        if let Some(text) = self.engine.poll_partial()? {
            self.latest = text;
        }
        Ok(())
    }

    pub fn finish(&mut self) -> Result<Transcription> {
        let tail_started = std::time::Instant::now();
        self.flush()?;
        let flush_ms = tail_started.elapsed().as_secs_f64() * 1000.0;
        let result = self.engine.finish();
        log::debug!(
            "Sherpa stop: tail_feed_ms={flush_ms:.2}, total_finish_ms={:.2}",
            tail_started.elapsed().as_secs_f64() * 1000.0
        );
        result
    }
}

impl Drop for Feeder<'_> {
    fn drop(&mut self) {
        self.engine.cancel();
    }
}

#[cfg(test)]
#[path = "realtime_tests.rs"]
mod tests;
