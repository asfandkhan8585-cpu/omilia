# Startup noise and Granite preview continuity (2026-11-16)

Investigation precedes implementation. Current installed binary53eb070f... and
branch8ed7df73 match the previous checkpoint. User's app is running; do not stop
an active recording, overwrite its executable or change its preferences.

Confirmed: Granite session6 in the local app log has one snapshot at~1.2s,
then commits "Thank you" on release while6.14s of raw audio was retained.
`activity.rs` accepts one positive VAD frame; quiet acknowledgement then trusts
that hypothesis. This is a false-onset vulnerability, not evidence of text cache.
The original audio has already been removed by existing history retention, so
its acoustic onset duration is UNKNOWN. Do not claim the actual false positive
was exactly one frame. Other retained recordings continue receiving samples
through release, including digital silence. No microphone hardware stop has
been established. Recorder cumulative warm durations include idle time.

Separate verified defect: incremental reply errors/disconnection permanently
set `failed`, stopping previews until release despite independent raw capture.

Plan:
1. Require the existing60ms VAD onset before initial speech confirmation.
   Use the same selected-backend onset thresholds and weaker support only
   within an already confirmed utterance, preserving quiet trailing speech.
   Keep500ms onset context, short final framing and error fail-open behavior.
   Never blacklist the legitimate phrase "thank you".
2. Recover from non-cancellation inference failures with bounded new-audio
   retries, trusted-prefix isolation and whole-raw-audio recovery at release.
   Cancellation remains terminal. Do not retry the same failed window forever.
3. Keep raw microphone capture independent; monitor the recorder's actual
   failure flag for the current recording and report existing RecordingFailed
   rather than leave a stale ready cue. Do not duplicate the device watchdog
   or invent missing samples. Preserve audio captured before a device failure.
4. Verify startup transients, legitimate short/quiet words, simulated preview
   failures and long raw capture; run Granite synthetic long/pause recordings,
   existing full gates, independent review and build. Stage a candidate while
   the user's app remains open; install only after its active recording ends.

No new dependency, network ASR, microphone/model setting changes or native
stream routing changes. Qwen remains release-only.

Verification: full automated gate477Rust/17Node/3fixtures/format/Clippy/lint/TS
and explicit realSilero detector pass. Seven retry/phrase tests and a60s capture
continuity regression pass; all960000samples/1875levels retained across speech,
pause and a simulated failedrecognizer. These are not hardwareuptime tests.
Independentreview: no remaining functional findings after main-thread atomic
ownership guard fixed stale failures without blocking on native recorder locks.

Ten native candidate cases pass across Granite, Parakeet and Qwen. Paired
Granite60s has0/121word errors on baseline and candidate,34candidatepartial
updates and a late update at53.862s. Startup zero/16ms/32ms transients produce
no nonempty partials; quietspeech and pause/resume preserve expected words.
Qwen remains releaseonly. Isolatedportable profiles reuse downloaded models via
explicit legacyHFcache; no newdownloads or userprofilewrites. The live app's
theme changed during one check; originalfailedharness metadata is retained and
confirmedrerun passes. TTS failures prevent genuineThankyou/No/Hello ASR checks;
voiced modeloutputThankyou is retained by a purestate test, not a blacklist.

Candidate1a9a0057... is ready. Installation requires closing the user's active
app because Windows locks its executable. Physicalmicrophone/Alt/paste and
actualdevice-disconnection notice remain manual. Do not claim perfect acoustic
recognition or hardwareuptime from synthetic/fixture tests.

Source citations verified this session: activity onset/final-frame scoring at
src-tauri/src/managers/transcription/activity.rs:35 and:70; confidence hysteresis
at:109. Retry state at src-tauri/src/managers/transcription/incremental.rs:110;
channel loss and error handling in Session.poll/accept. Failure flag query in
src-tauri/src/managers/audio.rs:1305; the failure monitor in actions.rs uses
background recorder checks and main-thread atomic session/generation ownership.
