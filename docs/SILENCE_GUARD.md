# Silence hallucination investigation (2026-11-16)

Root cause verified before implementation: `audio_toolkit/audio/sink.rs`
forwards raw audio for both `StreamingRaw` and `Disabled`. This intentionally
preserves speech and timing, but `managers/transcription/incremental.rs::request`
schedules inference from sample count alone, including silence and old speech
followed by growing silence. `accept` trusts nonempty model text. Batch runs
also have no speech-presence check (`transcription.rs::run_batch`). The worker
calls `session.run` on each supplied audio vector; no application text cache
was found (`engine_supervisor/worker.rs`). Runtime microphone silence cannot be
inferred from historical text logs alone.

Plan:
1. Keep raw capture, readiness, warm lead-in and recovery buffers unchanged.
2. On the transcription worker, observe speech with the existing selected VAD
   backend. Retain context around speech and fail open on detector errors.
3. Schedule incremental work only for new speech plus a bounded trailing tail.
   Acknowledge quiet coverage separately, retaining text and bounded pre-roll;
   prevent long pauses from exhausting preview memory or triggering recovery.
4. Skip speech-free batch decoding, retaining cancellation semantics. Do not
   change Qwen release-only routing or native streaming feeds.
5. Add silence/pause/resume/in-flight/error regressions; compare synthetic speech
   before/after, run the full feature gate, review, build and install locally.
   Keep physical microphone/Alt/paste verification explicitly pending.

No new dependencies, settings changes, transcript blacklist or network ASR.

Reproduction: baseline installed executable SHA256911458b0... on all-zero8s
Parakeet incremental fixture emitted "Thank you." at2687.1004ms, process exit0.
Final text was empty through fallback; the invented overlay text alone is a
reproduced failure. Evidence: silence-baseline-parakeet-silence-confirmed.json
and matching -process.json. Baseline Qwen silence/noise batches return empty;
ordinary Qwen speech and2.5%-amplitude Parakeet speech preserve the expected
synthetic sentence. A synthetic two-sentence recording with8s pause retains both.

Implementation: `activity.rs` owns one selected-backend detector per live
session, accounts for frame boundaries, retains500ms trailing context and fails
open. `request_voiced` acknowledges classified quiet samples and retains500ms
onset audio without changing trusted text; it never retires an in-flight origin
or certifies uncertain overlap. `run_batch` rejects speech-free inputs after a
cancel-epoch check. Incremental inference uses `run_voiced_batch` to avoid
loading/scoring a redundant Silero model per snapshot. Native streams remain
untouched; Qwen is still release-only. No raw recovery samples are removed.

Physical checks pending: press Alt and remain silent; speak softly, pause for
at least15s, resume immediately, release; repeat after a long take. Verify no
invented preview or pasted words, retained opening/final words, cancellation,
Qwen's absence of live partials, and no process after closing the main window.
Synthetic fixtures cannot establish the user's microphone/noise conditions.

Source citations verified in this session: raw bypass
`src-tauri/src/audio_toolkit/audio/sink.rs:200` and`:208`; per-input worker run
`src-tauri/src/engine_supervisor/worker.rs:118`; quiet coverage and bounded
request input `src-tauri/src/managers/transcription/incremental.rs:117`;
per-session activity initialization`:482`, older-window guard`:537`;
batch silence check `src-tauri/src/managers/transcription.rs:1413` and
reused current-window inference`:1429`; cancellation epoch check
`src-tauri/src/engine_supervisor/supervisor.rs:419`.

Validation complete: full feature gate467Rust/17Node/3fixtures, frontend lint and
TypeScript, fmt/Clippy pass. The explicit Silero test and regular Earshot test
prove soft/short detection and silence rejection. Seven installed real-ASR
synthetic cases also pass: silent live recording has zero nonempty text events;
settled pauses have zero updates; ordinary and2.5%-amplitude speech retain exact
expected words; both utterances survive8s pause; Qwen silence/noise return empty
and Qwen speech still has no live partials. Settings bytes remain unchanged.
Build/install and launcher preflight pass; primary hash53eb070f... with verified
prior911458b0... backup. Evidence: silence-candidate-summary.json and
silence-installation.json. No physical microphone/hotkey/paste or native UI
verification is claimed. Recognition can still make errors on speech or noise
that a detector mistakes for speech; this is a silence-scheduling fix, not a
claim of perfect recognition under every acoustic condition.
