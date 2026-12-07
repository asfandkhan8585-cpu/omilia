# Retain opening audio around Alt press

The user still lost initial speech after enabling Always-On Microphone. The
device was warm, but handy-recorder discarded idle audio and reset its resampler
at each session start. Local logs show58.6385ms of cold-model capture planning
before arming, followed by a recorder message that capture starts with the next
audio. Warm mode alone did not close this gap.

The ordinary Windows/Linux microphone now starts a `WarmCapture` sink as soon
as the device opens (`src-tauri/src/managers/audio.rs:419`). While idle it keeps
at most16000 mono16kHz samples in memory (`audio_toolkit/audio/warm.rs:12`),
overwriting old frames. It performs no idle ASR, overlay callback or file write.
Alt's accepted ingress timestamp is passed from `actions.rs:553`. Beginning a
take atomically replays frames received since key-down minus150ms of device/
delivery margin and attaches the normal capture sink (`warm.rs:36`). Buffered
and subsequent live samples cannot overtake one another or appear twice.
The recorder resampler stays active across the idle-to-recording handoff.

Model startup still runs separately, using the existing bounded stream queue
and primary recording buffer; no model policy/decoder/default changed. Qwen
retains complete primary audio and starts ASR after release. Other models keep
their live paths and capped recovery copy. No user preference was changed.

Native recorder stop still drains the device/resampler tail before detaching
the active sink, then rearms bounded idle capture (`managers/audio.rs:981`).
Recorded/cancelled samples never enter idle history. Replay callback panics are
contained without poisoning the warm mutex or killing the shortcut coordinator.
Failed native starts release the recorder and force a rebuild next time
(`managers/audio.rs:1158`). macOS and headset-taking modes keep per-dictation
native start/stop for permission rechecks and headset release; they do not gain
idle prebuffering. Closing an on-demand microphone clears its history.

Tests cover delayed start/order, padding, bounded/stale idle history, genuine
readiness, duplicate starts, replay panic recovery, concurrent handoff,
200stop/cancel cycles and full Qwen audio versus the five-minute live cap.
Independent reviewer/tester caught and verified fixes to headset/permission
lifecycle, replay panic containment and native failed-start cleanup. Exact
check/build/install outcomes and output tails are in PROGRESS.md. Recorder API
source was inspected from locally generated handy-recorder0.1.0 documentation
under ignored `target/doc`/`.tools`; no dependency change.

Limits: at most one second of idle audio is retained. An unavailable/cold device
or an arbitrarily long coordinator stall cannot be recovered from this buffer.
The150ms margin intentionally includes a short pre-key lead-in; it is selected
by frame receipt time, not hardware capture timestamps. `first_audio` is session
acceptance time; it does not prove physical zero latency. Fake-recorder tail/
rearm integration, macOS/headset execution, and physical microphone/Alt/readiness/
paste remain unverified. See MANUAL_TESTS.md. No audio or text was sent online.

Final validation:443 Rust tests passed (18 ignored),17 Node checks and3 fixture
integrity checks; fmt, Clippy with denied warnings, frontend lint/TypeScript.
Independent warm-capture rerun:8 passed. Embedded-UI build passed; installed
primary SHA256789009e3e809ef52047eeac1ece7c151c90493ec0c605f87a0281d2e2ce82b04.
Omilia metadata/help and launcher preflight passed. Settings bytes unchanged;
old executable backed up. No app was launched. See early-audio-installation.json.
