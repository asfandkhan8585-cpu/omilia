//! Batch-only ASR: bounded overlapping windows, local agreement previews and
//! compute-aware scheduling. This is incremental batch decoding, not a native stream.

use std::time::Duration;

const RATE: usize = 16_000;
const WINDOW: usize = 24 * RATE;
const INITIAL_WINDOW: usize = 12 * RATE;
const OVERLAP: usize = 4 * RATE;
const MAX_PENDING: usize = 64 * RATE;

pub(super) struct Request {
    pub audio: Vec<f32>,
    start: usize,
    end: usize,
    sealed: bool,
    pause_cut: bool,
}

pub(super) struct Incremental {
    pause_cuts: bool,
    audio: Vec<f32>,
    offset: usize,
    received: usize,
    decoded_end: usize,
    next_step: usize,
    window: usize,
    busy: bool,
    committed: String,
    hypothesis: String,
    stable: String,
    previous: String,
    needs_join: bool,
    aligned: bool,
    failed: bool,
    /// Once continuity is uncertain, previews are independent windows only.
    /// Keep the last reliable prefix separate for the final recovery ladder.
    recovery: Option<String>,
    /// Text that exactly covers raw audio before this sample, ending at a
    /// clean pause. Recovery re-decodes only the audio after it.
    checkpoint: (String, usize),
}

impl Incremental {
    pub fn new(pause_cuts: bool) -> Self {
        Self {
            pause_cuts,
            audio: Vec::new(),
            offset: 0,
            received: 0,
            decoded_end: 0,
            next_step: RATE,
            window: INITIAL_WINDOW,
            busy: false,
            committed: String::new(),
            hypothesis: String::new(),
            stable: String::new(),
            previous: String::new(),
            needs_join: false,
            aligned: true,
            failed: false,
            recovery: None,
            checkpoint: (String::new(), 0),
        }
    }

    pub fn push(&mut self, pcm: &[f32]) {
        self.received += pcm.len();
        if self.failed {
            return;
        }
        if self.audio.len().saturating_add(pcm.len()) > MAX_PENDING {
            self.require_recovery();
            // Keep previews current when inference falls behind. The recorder
            // still owns the complete, separately bounded recovery audio.
            if pcm.len() >= WINDOW {
                self.audio.clear();
                self.audio.extend_from_slice(&pcm[pcm.len() - WINDOW..]);
            } else {
                let discard = self.audio.len().saturating_sub(WINDOW - pcm.len());
                self.audio.drain(..discard);
                self.audio.extend_from_slice(pcm);
            }
            self.offset = self.received - self.audio.len();
            self.decoded_end = self.offset;
            self.window = WINDOW;
            // Keep `busy` until the old reply arrives; its start offset makes
            // it recognizable as stale before any subtraction or audio slice.
            return;
        }
        self.audio.extend_from_slice(pcm);
    }

    pub fn samples(&self) -> usize {
        self.received
    }
    pub fn failed(&self) -> bool {
        self.failed
    }

    fn require_recovery(&mut self) {
        if self.recovery.is_none() {
            self.recovery = Some(self.hypothesis.clone());
        }
        self.committed.clear();
        self.previous.clear();
        self.stable.clear();
        self.needs_join = false;
        self.aligned = false;
    }

    /// A decoder failure is not a microphone failure. Keep later previews
    /// alive, but require raw-audio recovery rather than certifying a gap.
    fn reject(&mut self, request: Request) {
        self.busy = false;
        if request.start != self.offset {
            return;
        }
        self.require_recovery();
        self.decoded_end = request.end;
        self.next_step = 2 * RATE;
        let decoded = request.end - self.offset;
        let retire = if request.pause_cut {
            decoded
        } else {
            decoded.saturating_sub(OVERLAP)
        };
        self.audio.drain(..retire);
        self.offset += retire;
    }

    /// Only one snapshot can be outstanding. Superseded preview requests are
    /// never queued; the next request uses the newest available audio.
    #[cfg(test)]
    pub fn request(&mut self, finalizing: bool) -> Option<Request> {
        self.request_until(finalizing, self.received, &[])
    }

    /// Quiet audio advances coverage, never text. Keep a bounded onset margin
    /// so resumed speech still has context, including after very long pauses.
    fn request_voiced(
        &mut self,
        finalizing: bool,
        speech_end: Option<usize>,
        pauses: &[usize],
    ) -> Option<Request> {
        if self.failed || self.busy {
            return None;
        }
        let end = speech_end.unwrap_or(0);
        if end <= self.decoded_end {
            if self.decoded_end == self.received {
                return None;
            }
            // Without a pending join, misalignment means a voiced burst decoded
            // to no words. A short one followed by a pause (a breath, a click)
            // adds none; replaying the recording for it only delays the result.
            let empty_burst = !self.needs_join
                && self.recovery.is_none()
                && self.decoded_end.saturating_sub(self.offset) <= 2 * RATE;
            if !self.aligned && !empty_burst {
                self.require_recovery();
            }
            if self.recovery.is_none() {
                self.aligned = true;
                self.committed.clone_from(&self.hypothesis);
            }
            let retire = self.audio.len().saturating_sub(super::activity::CONTEXT);
            self.audio.drain(..retire);
            self.offset += retire;
            self.decoded_end = self.received;
            self.needs_join = false;
            self.previous.clear();
            // Retained audio starts after the last speech the text covers.
            if self.recovery.is_none() {
                self.checkpoint = (self.committed.clone(), self.offset);
            }
            return None;
        }
        self.request_until(finalizing, end, pauses)
    }

    fn request_until(
        &mut self,
        finalizing: bool,
        speech_end: usize,
        pauses: &[usize],
    ) -> Option<Request> {
        if self.failed() || self.busy || (finalizing && self.recovery.is_some()) {
            return None;
        }
        // At release there is no reason to replay the preview-sized windows.
        // Decode the whole remaining tail in one call when it fits the model's
        // existing context/memory bound, instead of paying overlap twice.
        let limit = if finalizing { WINDOW } else { self.window };
        let available = self
            .audio
            .len()
            .min(limit)
            .min(speech_end.saturating_sub(self.offset));
        // A complete utterance need not be replayed in later windows. Cut
        // inside quiet audio while recording, retaining every sample on one
        // side of the cut. Never splice text across a guessed word boundary.
        let mut detected = None;
        let pause = if self.pause_cuts && (!finalizing || self.audio.len() > limit) {
            let minimum = (3 * RATE).max(self.decoded_end.saturating_sub(self.offset) + 1);
            // Detector pauses still work above a real microphone's noise floor,
            // where the energy test alone never finds a cut. They may lie inside
            // audio a preview already covered: sealing there costs one short
            // decode, while skipping it makes every later window replay it.
            detected = pauses
                .iter()
                .rev()
                .map(|pause| pause.saturating_sub(self.offset))
                .find(|&cut| cut >= 3 * RATE && cut < available);
            quiet_cut(&self.audio[..available], minimum).max(detected)
        } else {
            None
        };
        let end = self.offset + pause.unwrap_or(available);
        if end <= self.decoded_end && (pause.is_none() || pause != detected) {
            return None;
        }
        if !finalizing
            && speech_end == self.received
            && pause.is_none()
            && self.audio.len() < self.window
            && end - self.decoded_end < self.next_step
        {
            return None;
        }
        self.busy = true;
        Some(Request {
            audio: self.audio[..end - self.offset].to_vec(),
            start: self.offset,
            end,
            sealed: pause.is_some() || end - self.offset == limit,
            pause_cut: pause.is_some(),
        })
    }

    pub fn accept(&mut self, request: Request, text: String, elapsed: Duration) {
        self.busy = false;
        if self.failed || request.start != self.offset {
            return;
        }
        // Scale the new-audio budget with measured compute time. Slow models
        // get fewer previews; finalization bypasses this cadence, never audio.
        self.next_step = (elapsed.as_secs_f64() * 2.0 * RATE as f64)
            .clamp(RATE as f64, (8 * RATE) as f64) as usize;
        // Bound expected window compute to about four seconds, using the
        // observed model/device cost rather than a hardware name or model size.
        // Context/overlap bounds take precedence when real-time is impossible.
        let decoded_samples = request.end - self.offset;
        let cost = elapsed.as_secs_f64().max(1e-6) / decoded_samples.max(1) as f64;
        let latency_window = 4.0 / cost;
        // Some batch encoders pay a nearly fixed cost even for tiny inputs.
        // Keep enough new audio per window to amortize that cost; shrinking
        // forever would make a capable large model fall behind unnecessarily.
        let throughput_window = elapsed.as_secs_f64() * 1.5 * RATE as f64 + OVERLAP as f64;
        self.window = latency_window
            .max(throughput_window)
            .clamp((8 * RATE) as f64, WINDOW as f64) as usize;
        self.decoded_end = request.end;
        let text = text.trim().to_string();
        // An empty decode cannot certify a voiced tail merely because an
        // earlier utterance produced text. Only numerical silence can reuse
        // that prefix without the original whole-recording recovery.
        let empty_signal = text.is_empty()
            && self.audio[..decoded_samples]
                .iter()
                .any(|sample| !sample.is_finite() || sample.abs() > f32::EPSILON);
        let merged = if self.recovery.is_some() || empty_signal {
            None
        } else if self.needs_join {
            merge_overlap(&self.committed, &text)
        } else if !self.committed.is_empty() {
            Some(format!("{} {}", self.committed, text).trim().to_string())
        } else {
            Some(text.clone())
        };
        // A short overlap hypothesis may not yet contain its matching suffix.
        // It stays tentative until a longer request or finalization can align it.
        self.aligned = merged.is_some();
        if let Some(merged) = merged {
            self.hypothesis = merged;
        }
        let sealed = request.sealed || decoded_samples >= self.window;
        if sealed && ((self.needs_join && !self.aligned) || text.is_empty()) {
            // A text join is not a microphone failure. Keep decoding later
            // speech, but never present unmatched overlap as a complete result.
            self.require_recovery();
        }
        if self.recovery.is_some() {
            self.stable.clear();
            if !text.is_empty() {
                self.hypothesis = text;
            }
            if sealed {
                let retired = decoded_samples - if request.pause_cut { 0 } else { OVERLAP };
                self.audio.drain(..retired);
                self.offset += retired;
            }
            return;
        }
        let agreed = common_prefix(&self.previous, &self.hypothesis);
        self.previous.clone_from(&self.hypothesis);
        if sealed {
            self.committed.clone_from(&self.hypothesis);
            // Agreement controls styling/commitment, never whether newly
            // recognized words are visible. Keep the boundary word tentative
            // so a later overlapping window can complete a clipped word.
            if agreed.starts_with(&self.stable) && self.hypothesis.starts_with(&agreed) {
                self.stable = agreed;
            }
            let retired = request.end - self.offset - if request.pause_cut { 0 } else { OVERLAP };
            self.audio.drain(..retired);
            self.offset += retired;
            self.needs_join = !request.pause_cut;
            self.previous.clear();
            if request.pause_cut {
                self.checkpoint = (self.committed.clone(), self.offset);
            }
        }
    }

    pub fn preview(&self) -> (&str, &str) {
        // Show the newest hypothesis immediately. Holding back the tentative
        // suffix until another decode confirms it adds an entire decode cycle
        // of visible lag, even though the model already recognized those words.
        (
            &self.stable,
            self.hypothesis
                .strip_prefix(&self.stable)
                .unwrap_or("")
                .trim_start(),
        )
    }

    pub fn text(&self) -> &str {
        self.recovery.as_deref().unwrap_or(&self.hypothesis)
    }

    pub fn result(&self) -> Option<String> {
        if self.failed
            || self.recovery.is_some()
            || self.busy
            || !self.aligned
            || self.decoded_end != self.received
        {
            return None;
        }
        Some(self.hypothesis.clone())
    }
}

/// A quiet interval only places a cut; it never removes audio or declares a
/// recording silent. A relative threshold avoids treating quiet speech as a
/// pause, and the absolute ceiling keeps noisy rooms on the overlap path.
fn quiet_cut(audio: &[f32], minimum: usize) -> Option<usize> {
    const FRAME: usize = RATE / 50;
    const QUIET_FRAMES: usize = 10;
    if audio.len() < minimum + FRAME {
        return None;
    }
    let frames = audio.as_chunks::<FRAME>().0;
    let energy = |frame: &[f32; FRAME]| {
        frame.iter().map(|sample| sample * sample).sum::<f32>() / frame.len() as f32
    };
    let peak = frames.iter().map(energy).fold(0.0_f32, f32::max);
    if !peak.is_finite() || peak <= f32::EPSILON {
        return None;
    }
    let threshold = (0.003_f32 * 0.003).min(peak * 0.02 * 0.02);
    let mut start = None;
    let mut cut = None;
    let mut heard_audio = false;
    for (index, frame) in frames.iter().enumerate() {
        if energy(frame) <= threshold {
            if !heard_audio {
                continue;
            }
            start.get_or_insert(index);
        } else {
            // Keep an open trailing pause with its utterance until release.
            // Early retirement can leave a tiny decay/noise-only tail whose
            // empty decode would require replaying the entire recording.
            if let Some(from) = start {
                let middle = (from + index) * FRAME / 2;
                if index - from >= QUIET_FRAMES && middle >= minimum {
                    cut = Some(middle);
                }
            }
            heard_audio = true;
            start = None;
        }
    }
    cut
}

fn normalized(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

fn common_prefix(previous: &str, current: &str) -> String {
    let count = previous
        .split_whitespace()
        .zip(current.split_whitespace())
        .take_while(|(a, b)| normalized(a) == normalized(b))
        .count();
    // The final word can still be clipped by the audio boundary.
    current
        .split_whitespace()
        .take(count.saturating_sub(1))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Require at least two nonempty matching words. Ambiguous boundaries recover
/// through the original whole-recording method instead of dropping/duplicating text.
fn merge_overlap(prefix: &str, next: &str) -> Option<String> {
    let left: Vec<_> = prefix.split_whitespace().collect();
    let right: Vec<_> = next.split_whitespace().collect();
    let limit = left.len().min(right.len()).min(64);
    let mut matched = None;
    for n in (2..=limit).rev() {
        let mut exact = 0;
        let mut clipped_head = false;
        let mut repaired_tail = false;
        let matches = left[left.len() - n..]
            .iter()
            .zip(&right[..n])
            .enumerate()
            .all(|(index, (a, b))| {
                let old = normalized(a);
                let new = normalized(b);
                if old.is_empty() || new.is_empty() {
                    return false;
                }
                if old == new {
                    exact += 1;
                    return true;
                }
                if index == 0 && new.chars().count() >= 3 && old.ends_with(&new) {
                    clipped_head = true;
                    return true;
                }
                if index + 1 == n && old.chars().count() >= 3 && new.starts_with(&old) {
                    repaired_tail = true;
                    return true;
                }
                false
            });
        // Hard audio cuts can clip a word at either edge. Repair only literal
        // character fragments with at least three other exact word anchors.
        // Never skip unrelated leading words or fuzzy-match an entire phrase.
        if matches && (!(clipped_head || repaired_tail) || exact >= 3) {
            // Repeated phrases can match several lengths; choosing the longest
            // would silently consume genuinely new repetitions. Recover instead.
            if matched.is_some() {
                return None;
            }
            matched = Some((n, repaired_tail));
        }
    }
    matched.map(|(n, repaired_tail)| {
        let prefix = if repaired_tail {
            let prefix = prefix.trim_end();
            let stem = prefix
                .strip_suffix(left[left.len() - 1])
                .unwrap_or(prefix)
                .trim_end();
            format!("{stem} {}", right[n - 1])
        } else {
            prefix.trim_end().to_string()
        };
        let suffix = right[n..].join(" ");
        if suffix.is_empty() {
            prefix
        } else {
            format!("{prefix} {suffix}")
        }
    })
}

use super::chunked::ChunkSetup;
use super::{
    emit_stream_text, LiveOutput, PreviewScript, RunOutcome, TranscriptionManager, WorkerReply,
};
use crate::engine_supervisor::{CancelMark, EngineError};
use crate::latency::LatencySession;
use std::sync::mpsc;
use std::time::Instant;
use transcribe_cpp::Transcript;

type Reply = (Request, Result<Transcript, EngineError>, Duration);

/// The recorder's consumer only accumulates audio and polls. Actual inference
/// runs on a separate thread against the existing warmed, isolated model worker.
pub(super) struct Session<'a> {
    tm: &'a TranscriptionManager,
    state: Incremental,
    setup: ChunkSetup,
    model_id: String,
    mark: CancelMark,
    pending: Option<(mpsc::Receiver<Reply>, Request)>,
    failure: Option<EngineError>,
    language: Option<String>,
    latency: LatencySession,
    last_preview: String,
    preview_script: Option<PreviewScript>,
    activity: super::activity::Activity,
}

impl<'a> Session<'a> {
    pub fn new(
        tm: &'a TranscriptionManager,
        setup: ChunkSetup,
        model_id: &str,
        latency: LatencySession,
        pause_cuts: bool,
    ) -> Self {
        tm.stream_active
            .store(true, std::sync::atomic::Ordering::Release);
        let backend = crate::settings::get_settings(&tm.app_handle).vad_backend;
        Self {
            tm,
            state: Incremental::new(pause_cuts),
            setup,
            model_id: model_id.into(),
            mark: tm.engine.cancel_mark(),
            pending: None,
            failure: None,
            language: None,
            latency,
            last_preview: String::new(),
            preview_script: None,
            activity: super::activity::Activity::new(
                crate::managers::audio::create_detector(backend, &tm.app_handle),
                crate::managers::audio::vad_threshold(backend),
            ),
        }
    }

    pub fn feed(&mut self, pcm: Vec<f32>) {
        let recovering = self.state.recovery.is_some();
        self.activity.push(&pcm);
        self.state.push(&pcm);
        if !recovering && self.state.recovery.is_some() {
            log::warn!("Live preview exceeded its pending audio budget; continuing recent previews and retaining full-audio recovery");
        }
        self.poll();
    }

    pub fn poll(&mut self) {
        if let Some((rx, _)) = &self.pending {
            match rx.try_recv() {
                Ok(reply) => {
                    self.pending = None;
                    self.accept(reply);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    if let Some((_, request)) = self.pending.take() {
                        self.state.reject(request);
                        log::warn!("Live preview worker ended; continuing with new audio and retaining raw recovery");
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        self.launch(false);
    }

    fn launch(&mut self, finalizing: bool) {
        if self.pending.is_some() || self.failure.is_some() || self.activity.has_pending() {
            return;
        }
        let Some(mut request) =
            self.state
                .request_voiced(finalizing, self.activity.end(), self.activity.pauses())
        else {
            return;
        };
        let setup = self.setup.resolve(self.tm, &request.audio);
        if self.preview_script.is_none() {
            let settings = crate::settings::get_settings(&self.tm.app_handle);
            self.preview_script = Some(PreviewScript::new(
                settings.chinese_script,
                &setup.output_language(&settings, None),
            ));
        }
        let options = setup.run_options.clone();
        let tm = self.tm.clone();
        let model_id = self.model_id.clone();
        let mark = self.mark;
        // A capped/closed older window may precede the newest speech after
        // a backlog. Check that window itself before asking ASR to decode it.
        let check_window = request.end < self.activity.end().unwrap_or(0);
        let (tx, rx) = mpsc::sync_channel(1);
        // Only metadata is retained for a vanished worker, never another PCM copy.
        self.pending = Some((
            rx,
            Request {
                audio: Vec::new(),
                start: request.start,
                end: request.end,
                sealed: request.sealed,
                pause_cut: request.pause_cut,
            },
        ));
        std::thread::spawn(move || {
            let started = Instant::now();
            let audio = std::mem::take(&mut request.audio);
            let result = if check_window {
                tm.run_batch(mark, audio, &options, &model_id)
            } else {
                tm.run_voiced_batch(mark, audio, &options, &model_id)
            };
            let _ = tx.send((request, result, started.elapsed()));
        });
    }

    fn accept(&mut self, (request, result, elapsed): Reply) {
        match result {
            Ok(transcript) => {
                self.language = transcript.language;
                let from = request.start;
                let end = request.end;
                let pause_cut = request.pause_cut;
                self.state.accept(request, transcript.text, elapsed);
                log::debug!(
                    "Incremental snapshot: start_sample={from}, end_sample={end}, compute_ms={:.1}, received_samples={}, aligned={}, failed={}, recovery_required={}",
                    elapsed.as_secs_f64() * 1000.0,
                    self.state.samples(), self.state.aligned, self.state.failed(), self.state.recovery.is_some()
                );
                let (committed, tentative) = self.state.preview();
                let preview = format!("{} {}", committed, tentative);
                // A pause seal inside already-previewed audio covers less than
                // the overlay shows; the next window restores the rest, so
                // don't blank those words for one cycle.
                let shrinks = pause_cut
                    && preview.len() < self.last_preview.len()
                    && self.last_preview.starts_with(preview.trim_end());
                if preview != self.last_preview && !shrinks {
                    self.last_preview = preview;
                    if !self.last_preview.trim().is_empty() {
                        self.latency.partial();
                    }
                    if let (Some(script), ChunkSetup::Ready(setup)) =
                        (&mut self.preview_script, &self.setup)
                    {
                        let (committed, tentative) =
                            script.convert(committed, tentative, &setup.languages);
                        emit_stream_text(&self.tm.app_handle, &committed, &tentative);
                    }
                }
            }
            Err(error) => {
                if matches!(error, EngineError::Cancelled) {
                    self.state.failed = true;
                    self.failure = Some(error);
                } else {
                    log::warn!("Live preview failed: {error}; continuing with new audio and retaining raw recovery");
                    self.state.reject(request);
                }
            }
        }
    }

    pub fn finish(mut self, samples: usize) -> WorkerReply {
        self.activity.finish();
        // Wait for only the in-flight job, then decode unprocessed audio once
        // per remaining window. No queued preview backlog is replayed at stop.
        loop {
            if let Some((rx, request)) = self.pending.take() {
                match rx.recv() {
                    Ok(reply) => self.accept(reply),
                    Err(_) => self.state.reject(request),
                }
            }
            self.launch(true);
            if self.pending.is_none() {
                break;
            }
        }
        if matches!(self.failure, Some(EngineError::Cancelled)) {
            return Err(EngineError::Cancelled);
        }
        let result = self
            .state
            .result()
            .filter(|_| samples == self.state.samples());
        let recovered = result.is_none() || result.as_ref().is_some_and(|s| s.trim().is_empty());
        let text = result
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.state.text().to_string());
        if text.trim().is_empty() {
            return Ok(None);
        }
        let ChunkSetup::Ready(setup) = self.setup else {
            return Ok(None);
        };
        // Checkpoint samples share raw coordinates only when nothing was lost.
        let lossless = samples == self.state.samples();
        let resume = Some(self.state.checkpoint).filter(|(_, at)| *at > 0 && lossless);
        let outcome = Box::new(RunOutcome {
            setup: *setup,
            text,
            model_detected_language: self.language,
        });
        Ok(Some(if recovered {
            LiveOutput::NativeRecovery(outcome, resume)
        } else {
            LiveOutput::Native(outcome)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decode(state: &mut Incremental, finalizing: bool, text: &str, ms: u64) {
        let request = state.request(finalizing).unwrap();
        state.accept(request, text.to_string(), Duration::from_millis(ms));
    }
    #[test]
    fn quiet_pause_commits_contiguous_audio_without_an_overlap_join() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 3 * RATE]);
        s.push(&vec![0.0; RATE / 2]);
        s.push(&vec![0.2; 2 * RATE]);
        let first = s.request(false).unwrap();
        assert!(first.pause_cut);
        let end = first.end;
        assert!(end > 3 * RATE && end < 7 * RATE / 2);
        s.accept(
            first,
            "please save the document".into(),
            Duration::from_secs(2),
        );
        assert_eq!(s.offset, end);
        assert_eq!(s.audio.len(), s.received - end);
        assert!(!s.needs_join);
        let tail = s.request(true).unwrap();
        assert_eq!(tail.audio.len() + end, s.samples());
        s.accept(tail, "then close the window".into(), Duration::from_secs(1));
        assert_eq!(
            s.result().as_deref(),
            Some("please save the document then close the window")
        );
    }

    #[test]
    fn detected_pauses_cut_noisy_audio_and_checkpoint_confirmed_text() {
        let mut s = Incremental::new(true);
        // A noise floor the energy test never calls quiet.
        s.push(&vec![0.2; 6 * RATE]);
        let cut = 4 * RATE;
        let first = s.request_until(false, s.received, &[RATE, cut]).unwrap();
        assert!(first.pause_cut && first.sealed);
        assert_eq!(first.end, cut);
        s.accept(
            first,
            "please save the document".into(),
            Duration::from_secs(1),
        );
        assert_eq!(s.checkpoint, ("please save the document".into(), cut));
        assert_eq!(s.offset + s.audio.len(), s.samples());
        let tail = s.request_until(true, s.received, &[RATE, cut]).unwrap();
        assert_eq!(tail.start, cut);
        s.accept(tail, "then close it".into(), Duration::from_millis(300));
        assert_eq!(
            s.result().as_deref(),
            Some("please save the document then close it")
        );
    }

    #[test]
    fn a_detected_pause_inside_previewed_audio_still_seals() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 6 * RATE]);
        let preview = s.request_until(false, s.received, &[]).unwrap();
        assert!(!preview.sealed);
        s.accept(
            preview,
            "first part second".into(),
            Duration::from_millis(300),
        );
        s.push(&vec![0.2; RATE / 2]);
        let seal = s.request_until(false, s.received, &[4 * RATE]).unwrap();
        assert!(seal.pause_cut && seal.end == 4 * RATE);
        s.accept(seal, "first part".into(), Duration::from_millis(200));
        assert_eq!(s.checkpoint, ("first part".into(), 4 * RATE));
        let rest = s.request(true).unwrap();
        assert_eq!(rest.start, 4 * RATE);
        s.accept(rest, "second half".into(), Duration::from_millis(200));
        assert_eq!(s.result().as_deref(), Some("first part second half"));
    }

    #[test]
    fn a_failed_overlap_join_keeps_the_last_clean_checkpoint() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 6 * RATE]);
        let first = s.request_until(false, s.received, &[4 * RATE]).unwrap();
        s.accept(first, "first part".into(), Duration::from_millis(500));
        let checkpoint = s.checkpoint.clone();
        // Continuous speech past the window forces a hard overlap seal.
        s.push(&vec![0.2; WINDOW]);
        let hard = s.request_until(false, s.received, &[]).unwrap();
        assert!(hard.sealed && !hard.pause_cut);
        s.accept(hard, "second part".into(), Duration::from_millis(500));
        s.push(&vec![0.2; 2 * RATE]);
        let next = s.request(true).unwrap();
        s.accept(
            next,
            "unrelated words here".into(),
            Duration::from_millis(500),
        );
        assert!(s.result().is_none());
        assert_eq!(s.checkpoint, checkpoint);
        assert_eq!(s.checkpoint.1, 4 * RATE);
    }

    #[test]
    fn long_form_models_keep_the_original_overlapping_context() {
        let mut s = Incremental::new(false);
        s.push(&vec![0.2; 3 * RATE]);
        s.push(&vec![0.0; RATE / 2]);
        s.push(&vec![0.2; 2 * RATE]);
        let request = s.request(false).unwrap();
        assert!(!request.pause_cut && !request.sealed);
        assert_eq!(request.audio.len(), s.samples());
        s.accept(
            request,
            "first sentence second sentence".into(),
            Duration::from_secs(2),
        );
        assert_eq!(s.offset, 0);
        assert!(s.committed.is_empty());
    }

    #[test]
    fn pauses_never_discard_samples_or_replay_completed_utterances() {
        let mut s = Incremental::new(true);
        for word in ["first sentence", "second sentence", "third sentence"] {
            let old_offset = s.offset;
            s.push(&vec![0.2; 3 * RATE]);
            s.push(&vec![0.0; RATE / 2]);
            s.push(&vec![0.2; RATE / 50]);
            let request = s.request(false).unwrap();
            assert!(request.pause_cut);
            let count = request.audio.len();
            s.accept(request, word.into(), Duration::from_millis(100));
            assert_eq!(s.offset - old_offset, count);
            assert_eq!(s.offset + s.audio.len(), s.samples());
        }
        let request = s.request(true).unwrap();
        s.accept(request, "tail".into(), Duration::from_millis(10));
        assert_eq!(
            s.result().as_deref(),
            Some("first sentence second sentence third sentence tail")
        );
    }

    #[test]
    fn an_empty_voiced_tail_requires_recovery_of_the_whole_recording() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 3 * RATE]);
        s.push(&vec![0.0; RATE / 2]);
        s.push(&vec![0.2; RATE / 50]);
        decode(&mut s, false, "first sentence", 100);
        s.push(&vec![0.001; 2 * RATE]);
        decode(&mut s, true, "", 100);
        assert!(s.result().is_none());
        assert_eq!(s.text(), "first sentence");
    }

    #[test]
    fn a_pause_can_transition_to_hard_overlap_without_losing_the_prefix() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 3 * RATE]);
        s.push(&vec![0.0; RATE / 2]);
        s.push(&vec![0.2; RATE / 50]);
        decode(&mut s, false, "first sentence", 100);
        s.push(&vec![0.2; s.window - s.audio.len()]);
        let hard = s.request(false).unwrap();
        assert!(!hard.pause_cut && hard.sealed);
        s.accept(
            hard,
            "second third fourth".into(),
            Duration::from_millis(100),
        );
        assert!(s.needs_join);
        assert_eq!(s.offset + s.audio.len(), s.samples());
        s.push(&vec![0.2; RATE]);
        decode(&mut s, true, "third fourth fifth", 100);
        assert_eq!(
            s.result().as_deref(),
            Some("first sentence second third fourth fifth")
        );
    }

    #[test]
    fn hard_overlap_can_transition_to_a_pause_with_all_audio_accounted_for() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; INITIAL_WINDOW]);
        decode(&mut s, false, "begin second third fourth", 100);
        assert!(s.needs_join);
        s.push(&vec![0.2; RATE]);
        s.push(&vec![0.0; RATE / 2]);
        s.push(&vec![0.2; RATE / 50]);
        let pause = s.request(false).unwrap();
        assert!(pause.pause_cut);
        s.accept(
            pause,
            "second third fourth ending".into(),
            Duration::from_millis(100),
        );
        assert!(!s.needs_join);
        assert_eq!(s.offset + s.audio.len(), s.samples());
        decode(&mut s, true, "tail", 100);
        assert_eq!(
            s.result().as_deref(),
            Some("begin second third fourth ending tail")
        );
    }

    #[test]
    fn quiet_cut_rejects_leading_silence_short_gaps_and_low_level_speech() {
        let mut audio = vec![0.0; 6 * RATE];
        audio.extend(vec![0.2; RATE]);
        assert!(quiet_cut(&audio, 3 * RATE).is_none());
        let mut audio = vec![0.2; 3 * RATE];
        audio.extend(vec![0.0; RATE / 10]);
        audio.extend(vec![0.2; RATE]);
        assert!(quiet_cut(&audio, 3 * RATE).is_none());
        let mut audio = vec![0.001; 4 * RATE];
        assert!(quiet_cut(&audio, 3 * RATE).is_none());
        audio.extend(vec![0.0; RATE / 2]);
        assert!(quiet_cut(&audio, 3 * RATE).is_none());
        audio.extend(vec![0.001; RATE / 50]);
        assert!(quiet_cut(&audio, 3 * RATE).is_some());
        assert!(quiet_cut(&vec![0.0; 5 * RATE], 3 * RATE).is_none());
    }
    #[test]
    fn an_open_trailing_pause_keeps_the_utterance_context_until_release() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 3 * RATE]);
        s.push(&vec![0.0; RATE / 2]);
        let preview = s.request(false).unwrap();
        assert!(!preview.pause_cut);
        s.accept(preview, "the final sentence".into(), Duration::from_secs(2));
        assert_eq!(s.offset, 0);
        s.push(&vec![0.0; 2 * RATE]);
        let final_request = s.request(true).unwrap();
        assert!(!final_request.pause_cut);
        assert_eq!(final_request.audio.len(), s.samples());
        assert!(final_request.audio[..3 * RATE]
            .iter()
            .all(|sample| *sample == 0.2));
        s.accept(
            final_request,
            "the final sentence".into(),
            Duration::from_secs(2),
        );
        assert_eq!(s.result().as_deref(), Some("the final sentence"));
    }
    #[test]
    fn starts_during_recording_and_reuses_identical_final_snapshot() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; RATE]);
        decode(&mut s, false, "please save", 10);
        assert_eq!(s.text(), "please save");
        assert!(s.request(true).is_none());
        assert_eq!(s.result().as_deref(), Some("please save"));
    }
    #[test]
    fn newest_words_are_visible_without_waiting_for_another_decode() {
        let mut s = Incremental::new(true);
        for text in ["please save the doc", "please save the document"] {
            s.push(&vec![0.2; RATE]);
            decode(&mut s, false, text, 10);
        }
        assert_eq!(s.preview(), ("", "please save the document"));
        s.push(&[0.2]);
        decode(&mut s, true, "Please send the document.", 10);
        assert_eq!(s.result().as_deref(), Some("Please send the document."));
    }
    #[test]
    fn slow_compute_coalesces_new_audio_without_parallel_or_repeated_jobs() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; RATE]);
        let job = s.request(false).unwrap();
        s.push(&vec![0.2; 3 * RATE]);
        assert!(s.request(false).is_none());
        s.accept(job, "a partial".into(), Duration::from_secs(3));
        assert!(s.request(false).is_none());
        assert_eq!(s.request(true).unwrap().audio.len(), 4 * RATE);
    }
    #[test]
    fn windows_overlap_and_do_not_duplicate_words() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; INITIAL_WINDOW]);
        decode(&mut s, false, "one two three four five", 10);
        assert_eq!(s.audio.len(), OVERLAP);
        assert_eq!(s.result().as_deref(), Some("one two three four five"));
        s.push(&vec![0.2; RATE]);
        decode(&mut s, true, "Four five six seven.", 10);
        assert_eq!(
            s.result().as_deref(),
            Some("one two three four five six seven.")
        );
    }
    #[test]
    fn uncertain_alignment_and_incomplete_audio_require_fallback() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; INITIAL_WINDOW]);
        decode(&mut s, false, "one two three", 10);
        s.push(&vec![0.2; RATE]);
        decode(&mut s, true, "unrelated words", 10);
        assert!(s.result().is_none());
        s.push(&vec![0.2; MAX_PENDING]);
        assert!(!s.failed());
        assert!(s.audio.len() <= WINDOW);
        assert!(s.result().is_none());
        assert_eq!(s.text(), "one two three");
    }
    #[test]
    fn punctuation_case_repetitions_and_single_word_ambiguity() {
        assert_eq!(
            merge_overlap("I said go go", "go go now").as_deref(),
            Some("I said go go now")
        );
        assert_eq!(
            merge_overlap("Hello, world!", "hello world again").as_deref(),
            Some("Hello, world! again")
        );
        assert!(merge_overlap("this is yes", "yes please").is_none());
        assert!(merge_overlap("", "").is_none());
        assert!(merge_overlap("go now go now go now", "go now go now again").is_none());
    }

    #[test]
    fn clipped_boundary_words_align_only_with_three_other_exact_anchors() {
        assert_eq!(
            merge_overlap(
                "we used the microphone with clear speech",
                "crophone with clear speech today"
            )
            .as_deref(),
            Some("we used the microphone with clear speech today")
        );
        assert_eq!(
            merge_overlap("we tested on the comput", "tested on the computer today").as_deref(),
            Some("we tested on the computer today")
        );
        assert!(merge_overlap("we like the car", "like the carbon footprint").is_none());
        assert!(merge_overlap(
            "we meet john tomorrow morning",
            "Monday john tomorrow morning please"
        )
        .is_none());
        assert!(merge_overlap(
            "microphone with clear speech microphone with clear speech",
            "crophone with clear speech microphone with clear speech again"
        )
        .is_none());
        assert_eq!(
            merge_overlap(
                "we used the マイクロフォン with clear speech",
                "フォン with clear speech today"
            )
            .as_deref(),
            Some("we used the マイクロフォン with clear speech today")
        );
    }

    #[test]
    fn local_agreement_stays_committed_while_newest_boundary_word_can_be_completed() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; RATE]);
        decode(&mut s, false, "we tested on the comp", 10);
        s.push(&vec![0.2; 23 * RATE]);
        decode(&mut s, false, "we tested on the comput", 10);
        assert_eq!(s.preview(), ("we tested on", "the comput"));
        assert_eq!(s.result().as_deref(), Some("we tested on the comput"));
        s.push(&vec![0.2; RATE]);
        decode(&mut s, true, "tested on the computer today", 10);
        assert_eq!(s.preview(), ("we tested on", "the computer today"));
        assert_eq!(
            s.result().as_deref(),
            Some("we tested on the computer today")
        );
    }

    #[test]
    fn agreement_cannot_hide_newest_text_with_multiple_or_unicode_spaces() {
        for (before, after) in [
            ("we  tested on the comp", "we  tested on the comput"),
            (
                "ہم\u{2003}کمپیوٹر پر بات کر",
                "ہم\u{2003}کمپیوٹر پر بات کرتے",
            ),
        ] {
            let mut s = Incremental::new(true);
            s.push(&vec![0.2; RATE]);
            decode(&mut s, false, before, 10);
            s.push(&vec![0.2; 23 * RATE]);
            decode(&mut s, false, after, 10);
            let (committed, tentative) = s.preview();
            let displayed = if committed.is_empty() {
                tentative.to_string()
            } else {
                format!("{committed} {tentative}")
            };
            assert_eq!(displayed, after);
            assert_eq!(s.result().as_deref(), Some(after));
        }
    }

    #[test]
    fn full_window_bypasses_cadence_to_avoid_rollover_starvation() {
        let mut s = Incremental::new(true);
        s.window = WINDOW;
        s.push(&vec![0.2; 23 * RATE]);
        decode(&mut s, false, "one two three", 3_900);
        s.push(&vec![0.2; RATE]);
        assert!(s.request(false).unwrap().sealed);
    }

    #[test]
    fn failed_alignment_after_a_good_preview_cannot_return_stale_text() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; INITIAL_WINDOW]);
        decode(&mut s, false, "one two three four", 10);
        let committed = s.preview().0.to_string();
        s.push(&vec![0.2; RATE]);
        decode(&mut s, false, "three four five", 10);
        assert_eq!(s.preview().0, committed);
        s.push(&[0.2]);
        decode(&mut s, true, "unrelated ending", 10);
        assert!(s.result().is_none());
        assert_eq!(s.preview().0, committed);
    }

    #[test]
    fn long_sessions_retire_audio_and_keep_all_text_beyond_five_minutes() {
        let mut s = Incremental::new(true);
        for i in 0..20 {
            let count = s.window - s.audio.len();
            s.push(&vec![0.2; count]);
            let text = if i == 0 {
                "begin end 0".into()
            } else {
                format!("end {} middle {} end {}", i - 1, i, i)
            };
            decode(&mut s, false, &text, 10);
            assert_eq!(s.audio.len(), OVERLAP);
            assert!(s.result().is_some());
        }
        assert!(s.samples() > 300 * RATE);
        assert!(s.result().unwrap().ends_with("middle 19 end 19"));
    }

    #[test]
    fn slow_model_reduces_window_and_fast_model_keeps_more_context() {
        let mut slow = Incremental::new(true);
        slow.push(&vec![0.2; 8 * RATE]);
        decode(&mut slow, false, "one two three", 3_200);
        assert_eq!(slow.window, 10 * RATE);
        let mut fast = Incremental::new(true);
        fast.push(&vec![0.2; RATE]);
        decode(&mut fast, false, "one two three", 10);
        assert_eq!(fast.window, WINDOW);
    }

    #[test]
    fn fixed_cost_encoders_get_enough_new_audio_to_amortize_inference() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; RATE]);
        decode(&mut s, false, "one two three", 10_000);
        assert_eq!(s.window, 19 * RATE);
        assert!(s.window - OVERLAP > 10 * RATE);
    }

    #[test]
    fn release_coalesces_remaining_audio_instead_of_replaying_preview_windows() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 5 * RATE]);
        decode(&mut s, false, "please save", 2_500);
        assert_eq!(s.window, 8 * RATE);
        s.push(&vec![0.2; 5 * RATE]);
        let final_request = s.request(true).unwrap();
        assert_eq!(final_request.audio.len(), 10 * RATE);
        s.accept(
            final_request,
            "please save the whole document".into(),
            Duration::from_secs(5),
        );
        assert!(s.request(true).is_none());
        assert_eq!(
            s.result().as_deref(),
            Some("please save the whole document")
        );
    }

    #[test]
    fn release_keeps_requests_bounded_and_consumes_a_tail_larger_than_the_limit() {
        let mut s = Incremental::new(true);
        s.push(&vec![0.2; 40 * RATE]);
        let first = s.request(true).unwrap();
        assert_eq!(first.audio.len(), WINDOW);
        s.accept(
            first,
            "please save the whole document before closing".into(),
            Duration::from_secs(1),
        );
        assert_eq!(s.offset, WINDOW - OVERLAP);
        assert!(s.result().is_none());
        let tail = s.request(true).unwrap();
        assert_eq!(tail.audio.len(), 20 * RATE);
        assert_eq!(tail.end, 40 * RATE);
        s.accept(
            tail,
            "the whole document before closing today".into(),
            Duration::from_secs(1),
        );
        assert!(s.request(true).is_none());
        assert_eq!(s.samples(), 40 * RATE);
        assert_eq!(
            s.result().as_deref(),
            Some("please save the whole document before closing today")
        );
    }
}

#[cfg(test)]
#[path = "incremental_continuity_tests.rs"]
mod continuity_tests;

#[cfg(test)]
#[path = "incremental_silence_tests.rs"]
mod silence_tests;

#[cfg(test)]
#[path = "incremental_retry_tests.rs"]
mod retry_tests;
