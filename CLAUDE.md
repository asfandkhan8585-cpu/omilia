Read @AGENTS.md

Current task (2026-11-16): `fix-startup-noise-granite-continuity`, base8ed7df73.
User still sees startup "Thank you" and Granite preview stalls. Actual session6
logs show6.14s captured to release but only1preview and erroneous finaltext;
raw recording did not stop. One-frame VAD onset was enough to trust that text.
Separate verified defect: noncancel decoder failures permanently disable live
previews. Plan/current limits: docs/GRANITE_CONTINUITY.md. Require60ms onset,
use confidence hysteresis within confirmed utterances, preserve unscored final
frames; continue bounded previews after failures with sticky raw recovery.
Observe real recorder failure on generation-scoped readiness thread, retaining
capture until release. Full gate PASS477Rust/17Node/3fixtures,fmt/Clippy/lint/TS and explicitSilero test.
Independent review no findings; monitor UI uses atomics/queuedownership checks.
Candidate1a9a0057... built35.96s in isolated.tools/tmp/granite-candidate,
original53eb070f... stillrunning/unchanged. Paired nativeGranite fixtures pending;
actualshortphraseTTS unavailable, physicalmic/Alt/paste unverified. Do not
interrupt user's recording or overwrite active binary/preferences. Next:PROGRESS.md.

Current task (2026-11-16): `fix-silence-hallucinations`, base fc25d37f.
Reproduced all-zero 8s live Parakeet displaying "Thank you." (later empty final).
Raw capture bypasses VAD; incremental sample-count scheduling permits silence
and old-utterance re-decodes. Plan and current implementation details:
docs/SILENCE_GUARD.md. Add selected-backend speech observation on transcription
worker, bounded quiet acknowledgement and speech-free batch suppression.
Preserve raw capture/recovery, warm lead-in, Qwen release-only, native streaming,
user settings and inherited dirty context. Full gate PASS467Rust/17Node/3fixtures; explicit Silero test PASS; independent
review no findings. Embedded build PASS2m07s, primary53eb070f... installed with
verified911458b0... backup. Seven installed synthetic cases PASS including0silent
partials, quiet exact words, pause/resume and Qwen0partials/release-only. Settings
B232A93B... unchanged, launcher preflight PASS, no app/worker remains. Exact
results/next physical check: docs/PROGRESS.md. No physical mic/UI/paste claim.

Current task (2026-11-16): `fix-long-dictation-continuity`, base8aea80c7.
Implementation/evidence commit:7ffd72bf; nothing pushed.
Verified long-take freeze: sealed overlap mismatch sets Incremental.failed and
stops all later live requests while raw capture continues (log527360->796267
samples). Continue bounded independent previews, freeze safe fallback prefix,
force complete-audio release recovery, reject stale in-flight replies after
backlog rebasing. Capture/settings/Qwen/native streams unchanged.30 targeted
tests PASS; independent5 regressions fail baseline/pass fix and6 integration
tests pass.449 Rust/17 Node/full gate, build and install PASS, primary32839660... .
Paired Parakeet60s retains same normalized words/ending,1/121 live errors. Settings
bytes unchanged; launcher preflight passes. Physical checks and existing5min
recovery limit remain explicit. Exact status: PROGRESS.md.
Preserve inherited dirty files and keep changes local; no push.

Current task (2026-11-15): `fix-preserve-keydown-audio`, base695d572f.
Implementation/evidence commit:f7e9d05c; nothing pushed.
User still loses opening speech with Always-On enabled. Warm idle input was
discarded before start; add bounded one-second memory history and atomic replay
from key-down with150ms onset margin. Preserve model routing/settings and native
macOS/headset lifecycle. Review corrections include replay panic containment and
failed-start cleanup. Checks/build/install status: docs/PROGRESS.md;
implementation/limits: docs/OPENING_AUDIO.md.443 Rust/17 Node/full gate PASS;
candidate build/install PASS, primary789009e3...; settings bytes unchanged.
Physical Alt/mic/paste remain pending. Keep inherited dirty files; no push.

Current task (2026-11-15): `fix-instant-recording-start`, base `2c52eca1`.
Resume interrupted startup-delay investigation. Raw capture now skips loading/
borrowing VAD and arms the recorder before tray snapshot work. Overlay reset
stays queued before capture to preserve event ordering. Preserve microphone
mode/model preferences, readiness cues, all audio and capped recovery.
428Rust/17Node/full gate PASS; candidate built and installed SHA256e2c7bc0b... .
Launcher CheckOnly passes; exact evidence/next action: docs/PROGRESS.md.
No physical timing/visible launch claim. Keep inherited dirty hunks and work local.

Current task (2026-11-15): branch `feat-offline-cleanup-backtrack`, base b9d0612e.
Bounded offline final-text cleanup/Backtrack is implemented and installed;
live partials stay unchanged. MIT Mend lexicons adapted; fillers cached.
425Rust/17Node checks pass. Text corpus28→60/60; median40.564→0.0392ms.
Cold first call falls back raw (6.257ms); paired Qwen/Whisper retain0/8 errors,
with no ASR speedup claim. Source access for FreeFlow/Voicisst remains incomplete;
see docs/CLEANUP.md. Exact evidence/remaining gates are in docs/PROGRESS.md.
Keep inherited dirty hunks and all work local; no push or physical UI claim.

Latest task (2026-11-14): branch `fix-live-pause-finalization`, base 0a57ebe8.
User rejects the still-long final wait. Test retaining contiguous utterances
cut inside conservative CLOSED quiet intervals, keeping selected Qwen, all samples and
existing fallback. Final source gate passes413Rust/17Node/3fixtures. Final Qwen
tight-release clips preserve0/182 words but still wait5.3–5.6s: the original
near-instant goal remains UNMET. Whisper's initial segmentation regression is
corrected by excluding long-form runtimes. Installation is now DONE after the
user resumed with Omilia exited. Primary omilia.exe matches the verified final
candidate SHA256e65ca2f9...; launcher CheckOnly and product metadata pass.
The old52d6e49c... build is backed up under .tools/retired-builds. No UI launch
or new physical speech/paste result is claimed from the installation check.
Exact commands/status belong in the first docs/PROGRESS.md checkpoint.
The open-pause prototype failed its paired30s timing gate; do not install it.
Keep trailing pauses with their utterance until release. Physical microphone,
hotkey, focus and paste checks remain pending; no visible launch of this build
has been verified.

Previous task (resumed 2026-11-14): branch `fix-qwen-live-preview-lag`, based on de47e386.
Latest-hypothesis overlay display, conservative boundary repair and bounded
final-tail coalescing are implemented and rebuilt. Checks pass (405 Rust/17 Node);
Qwen synthetic accuracy remains 0/190 errors, but long CPU fallback is still slow
and timing improvements are mixed. Exact results and pending manual checks are
in the first checkpoint in docs/PROGRESS.md; keep selected Qwen and work local.

Previous task (2026-11-12): branch `feat-incremental-all-models`, based on e6cc5ce1.
All selected models now receive live audio: native streaming when supported,
otherwise explicitly incremental batch windows. This user-authorized extension
supersedes the previous native-only restriction. Current test/benchmark status
and next commands are at the first checkpoint in docs/PROGRESS.md; older
branding and native fixture measurements below remain historical.

## Resume and context maintenance

Work from `docs/PROGRESS.md`'s **Current checkpoint** first, then follow the resume
protocol in `docs/MASTER_PROMPT.md`. Historical sections describe earlier states.
Keep this file, PROGRESS.md, DECISIONS.md, CHANGELOG.md and STREAMING_SETUP.md
consistent as implementation or verification changes. Save exact test output
tails and the next executable action before ending a session.

Historical checkpoint: blue Omilia identity; branch `fix-blue-omilia-branding`,
based on `8357f5bd`. User requests blue O/white logo, blue light/dark palette,
native app/tray icon replacement and removal of donations/personal credits.
Required license notices remain. Full checks pass (386 Rust, 7 Node, 3 fixture
integrity checks) and the embedded executable is rebuilt with the blue icon/UI.
Normal startup honors the selected model; explicit -SherpaStreaming enables the
separate developer path. Actual selected Qwen CPU fixture decoding has 0/190
synthetic word errors; it is not a live app-paste test. User confirmed deleting
Parakeet: do not restore/download it. Earlier desktop launch claims were
not established: isolated window visibility does not prove user-desktop launch.
Do not use personal desktop controls for this task. Start Omilia.cmd delegates to
the checked launcher. The old target/debug/handy.exe is preserved under
.tools/retired-builds/20261110-handy.exe.retired with its recorded hash.
The manual covers user tasks from obtaining/opening the app through operation,
using exact English UI labels. Wrapper CheckOnly/parser/integrity checks pass;
independent tester and reviewer completed. Prior startup records are historical;
project app processes were closed to release build files for this rebuild.
No microphone/paste/voice/physical latency results are inferred from startup.
Native memory and full source/build results below are earlier verified results,
not reruns of speech accuracy in this branding session. Cloud transcription is not
implemented; no provider/key has been supplied. User deferred the Asfand spelling
question; no recognition change is part of this task.
Last implementation commit: M6 `348f71ad` (M5 `9baba84d`).
The committed Windows x64 `sherpa-streaming` feature uses a dynamic C API
loader, model bundle checksums and a fixture runner; see STREAMING_SETUP.md.
Offline compilation and the final full feature suite passed on 2026-11-10:
M5: 377 Rust tests, 7 Node tests, frontend checks and fixtures; reviewer: No findings.
Real native M3 fixtures pass on Sherpa 2.0.1 / ONNX Runtime 1.28.2: 0/190
word errors and partials before input end. M4 is committed: preserve a warmed native
recognizer on its own worker (measured loading takes 5.8-8.7 seconds). The top
PROGRESS.md checkpoint supersedes older network-blocked entries. User scope is
strictly app/; no outside task files or personal data reads. Do not edit outer
workspace context files under the new scope.

M6 committed changes guard delayed paste/cancellation and clipboard ownership;
mock tests do not access the actual clipboard. Final check passes 386 Rust tests,
7 Node tests, frontend checks and fixtures; reviewer: No findings. App and
frontend builds pass; embedded-UI app build and CLI help pass. Nemotron INT8 is tested
but finishes around 1.66 s on this CPU;
retain the Zipformer opt-in path. Native 200-session soak passed; median stop
times 92-94 ms, spread 1.88 ms; physical key-release-to-injection and the manual
application matrix remain pending.
M7 is skipped: existing filler cleanup and 12 passing filler tests already cover
it. Final release audit must retain manual statuses and physical timing as
pending/null; do not infer them from native fixture results. The final audit is
docs/evidence/v01-gate.json: automated_gate_passed=true, release_gate_passed=false.
NEXT ACTION: use the rebuilt blue app and docs/MANUAL_TESTS.md to verify actual
microphone/focus/paste into a disposable target editor. Do not infer success from
automated tests or reopen a previous Handy binary instead of the new build.

Use tools/start-manual-verification.ps1 for checked startup; -CheckOnly checks
integrity/CLI/portable paths without a persistent UI. It requires existing Data,
refuses links/outside paths and an existing Omilia or Handy instance, and records
readiness separately from launch. The earlier Handy startup passed but that
process has since exited. The launcher now targets target/debug/omilia.exe;
earlier startup/process records in docs/evidence/manual-startup.json are
historical. Current build/selection/rendering evidence is blue-branding.json;
no current visible desktop launch is claimed.
No microphone, clipboard, target-app or voice/latency pass is implied; the release
gate remains false. Latest source gate: 386 Rust/7 Node/3 fixtures pass, plus
standalone keyboard and portable-installer assertions. No dependencies added.
