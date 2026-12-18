# Omilia changelog

## Omilia 1.0.5 - 2026-12-18

- Background noise and distant talkers no longer paste as text in another
  language: dictated sentences confidently detected as a language outside
  your Spoken Languages (or the selected language) are dropped.
- "Start hidden" on Windows now starts minimized to the taskbar, so the
  running app shows a taskbar icon as well as the tray icon.
- The Live overlay says "Starting mic, one moment..." until the microphone
  is really recording (some laptop mics take a second to open), then
  "Keep talking, the model is loading..." if the model is still loading.

## Omilia 1.0.4 - 2026-12-14

- "Um", "uh", "ah", "er" are now removed from short dictations too. Before,
  cleanup ran out of its 5 ms budget on first use and short sentences never
  got an English verdict, so fillers stayed in.
- Spoken corrections are applied: "Hamza is good, no, Hamza is bad" pastes
  "Hamza is bad" (also "sorry", "actually", "wait", "I mean", "no wait").
- New installs keep the model loaded and the microphone open, so the first
  words after Alt are no longer cut off.

## New-user defaults - 2026-12-09

- Setup recommends Parakeet V3 (multilingual, 25 languages) whenever it speaks
  the chosen languages; More accurate is shown only if it beats V3.
- The setup demo shows the real Siri-style recording wave, not the old bars.
- New installs start in light mode with the overlay at the top of the screen.

## Omilia 1.0.1 - 2026-12-09

- Double-tapping the hotkey now really keeps recording hands-free. In 1.0.0
  the mic start (300-800 ms) delayed the key events, so a quick double-tap
  looked like a long hold and stopped the recording straight away.
- Includes the fast continuous speech cut and the silent microphone warning.

## Silent microphone warning - 2026-12-09

- If the microphone sends pure digital silence for a second or more mid-take,
  the text is still pasted and a "Microphone Went Silent" warning explains
  that words may be missing.

## Fast continuous speech - 2026-12-08

- Long dictation without pauses now finishes about as fast as paused speech:
  after 8 s without a cut, a short gap between words also ends a window.

## Hands-free double-tap and overlay appearance - 2026-12-07

- Double-tap the dictation hotkey to keep recording hands-free; press once
  more to stop. Holds and single taps behave as before.
- Settings > Overlay Appearance: Glass (default) or Transparent.

## Instant release for live batch models - 2026-12-07

- Cut live preview windows at pauses the speech detector finds, so real
  microphone noise no longer prevents clean phrase boundaries.
- If live text can't be trusted, re-decode only the audio after the last
  confirmed pause instead of the whole recording.
- A breath or click before speaking no longer forces full re-transcription.
- Details and measurements: docs/INSTANT_RELEASE.md.

## Startup noise and Granite preview continuity - 2026-11-16

- Confirm sustained speech before starting preview ASR; retain softer words
  inside confirmed speech and protect short unscored final frames.
- Resume bounded preview requests after noncancel inference failures while
  retaining complete raw-audio recovery on release.
- Report actual microphone failure during a recording with the existing notice;
  keep raw capture, readiness, Qwen routing and stored preferences intact.
- Current validation/install/manual limits: PROGRESS.md and GRANITE_CONTINUITY.md.


## Silence hallucination guard - 2026-11-16

- Observe new speech before scheduling incremental previews; quiet intervals
  preserve text and bounded context without repeatedly decoding old utterances.
- Suppress speech-free batch inference while preserving cancellation and raw
  recording/recovery audio. Reuse the selected local VAD backend; fail open on
  detector errors. Keep Qwen release-only and native streaming routes.
- Verification and physical-check limits: docs/PROGRESS.md, SILENCE_GUARD.md.


## Omilia naming and unused-code cleanup - 2026-11-16

- Rename owned package/library, keyboard adapter/IPC, resource/log/recording
  names and remaining product text; update README, build and instruction guides.
- Keep old-profile, portable and launch compatibility; preserve real third-party
  model/dependency identifiers and license notices. Disable the upstream update
  channel and remove its signing identity from this build's configuration.
- Remove8unused direct JS dependencies and unused Rust rdev,2unreferenced source
  files,4obsolete sponsor assets and upstream funding metadata. Lockfiles/Nix
  fetch metadata are pruned without introducing package versions.
- Repair existing debug translation key parity using unchanged English fallback.
  Exact checks, installation and Windows cache limits are in PROGRESS.md.

## Translucent transcription overlay - 2026-11-16

- Add themed glass surfaces, soft reflections and a restrained blue/cyan/violet
  rim across live and compact transcription states.
- Keep text upright/readable; wrap long tokens. Respect reduced motion,
  reduced transparency and high-contrast settings, with filter/mask fallbacks.
- Preserve native overlay placement/focus, actual recording readiness and
  recognition behavior. Verification/install status: PROGRESS.md.

## Release resources when closing - 2026-11-16

- Closing the main window now quits Omilia through the existing Quit lifecycle,
  releasing its microphone, models and background work. Previously it hid in
  the tray. Minimize to keep dictation available.
- Preserve existing worker EOF termination, including hung native inference.
  No model, recognition, dependency or stored preference changes. Verification
  and desktop-runtime limits are recorded in PROGRESS.md.

## Keep long dictation previews running - 2026-11-16

- Continue processing later speech after a failed text-window join or empty
  sealed decode; retain the captured audio for complete recovery on release.
- Keep unaligned preview text separate from trusted final text and handle
  stale replies safely after bounded preview backlog resync.
- Preserve hotkeys, capture lead-in, native streaming, Qwen release-only and
  existing user settings.449 Rust/17 Node/full gate passes; paired Parakeet60s
  keeps normalized words/ending and1/121 live errors. Installed32839660... with
  unchanged settings; physical checks/5min recovery limit remain in PROGRESS.md.

## Preserve opening dictation audio - 2026-11-15

- Keep a bounded audio lead-in in memory while the open microphone is idle,
  retaining the onset around Alt press before model/setup work finishes.
- Join buffered and live samples in order; retain existing tail drain, cancel,
  Qwen release-only and other live paths. No idle ASR or audio files.
- Preserve macOS/headset lifecycle and recover cleanly from replay errors.
- Verify443 Rust/17 Node/full feature gate; install checked primary789009e3... .
- Settings bytes unchanged; physical Alt/mic/paste remain pending. PROGRESS.md.

## Immediate Alt capture configuration - 2026-11-15

- Enable existing warm microphone mode for this portable installation to move
  device opening from Alt press to app startup; preserve all other settings.
- Keep true first-audio readiness, Qwen release-only ASR and other live paths.
- No application source/binary change or rebuild; verification: PROGRESS.md.

## Qwen transcription after release - 2026-11-15

- Qwen3-ASR records while the hotkey is held and uses normal batch decoding
  after release; keep all other models' live behavior.
- Match loaded architecture, including both Qwen sizes/custom quantizations;
  preserve Canary-Qwen, decoder defaults and user settings.
- Keep complete Qwen primary batch audio; retain capped recovery for live models.
- Automated verification/build and physical-test status: PROGRESS.md.
- Installed checked build49d7a991...;435Rust/17Node checks pass. Commit9186e121;
  physical Alt/mic/paste validation remains pending. Nothing pushed.

## Developer Dictation investigation - 2026-11-15

Source/license access blocked before implementation. Saved integration findings
and resume requirements in DEVELOPER_DICTATION.md. No application behavior or
installed executable changed; Developer Dictation is not implemented.

## Reduce recording-start work - 2026-11-15

- Skip detector loading/borrowing for unfiltered live capture.
- Arm capture before tray snapshot work; retain overlay/readiness ordering.
- Preserve microphone mode, selected model, live feed and capped recovery.
- Verify428Rust/17Node/full gate; install checked desktop build e2c7bc0b... .
- Add detector-free capture regressions; physical startup latency remains pending.


## Offline cleanup and Backtrack - 2026-11-15

- Extend the existing final-text switch with safe casing/punctuation and explicit
  same-category English self-correction; leave live hypotheses/audio unchanged.
- Cache built-in filler regexes; use bounded worker/timeout fallback to raw text.
- Preserve quotations, code, structured data, uncertain repairs and emphasis.
- Adapt MIT Mend lexicons with attribution; document other upstream access limits.
- Synthetic corpus, timing results and check evidence: docs/CLEANUP.md/PROGRESS.md.

## Retain completed short-context utterances - 2026-11-14

- Retain complete utterances at closed quiet pauses to reduce repeated Qwen work.
- Preserve long-form model context, native streams, device selection and all audio.
- Recover empty voiced-tail decodes; keep the final utterance through open pauses.
- Verify 413 Rust/17 Node tests, fixture accuracy and tight-release CPU measurements.
- Keep seconds of Qwen delay and pending physical checks explicit in PROGRESS.md.

## Qwen live preview and finalization - 2026-11-14

- Display the latest tentative hypothesis without a second-decode holdback.
- Repair literal clipped boundary words only with three exact word anchors;
  retain fallback for unmatched or ambiguous overlaps.
- Coalesce remaining audio on release within the existing 24s snapshot limit.
- Add opt-in bounded fixture partial traces and chronology validation; normal
  microphone sessions do not collect these traces. No dependencies added.
- Measured results and remaining manual checks: current PROGRESS.md checkpoint.
- Fresh Qwen fixtures retain 0/190 word errors; latency remains mixed and long
  CPU fallback is still slow. No fixed-latency or physical paste result claimed.

## Incremental inference for all models - 2026-11-12

- Feed every selected model while the dictation shortcut is held; show partials
  in the existing Live overlay and paste only the final result.
- Preserve native streams and add adaptive incremental batch windows for other
  runtimes, without changing accelerator selection or loading a second model.
- Bound queued/pending audio, coalesce preview work, verify overlap alignment
  and retain whole-recording and last-partial fallback paths.
- Add paced headless `--transcribe-file ... --incremental --json` measurement
  and `tools/evaluate-incremental.mjs` comparisons. No dependencies added.
- Verification and measured limits: current docs/PROGRESS.md checkpoint.

## Blue Omilia identity - 2026-11-10

- Replace the remaining the upstream app hand/mascot with a centered blue O on white.
- Regenerate the native app icon family and all 12 tray assets.
- Use blue accents and cool surfaces in light/dark settings, onboarding and overlay.
- Remove donation controls and visible personal acknowledgments in all locales.
- Preserve required license notices, upstream attribution and existing model/settings storage.
- Normal startup honors the selected recognition model; Sherpa override requires
  the explicit -SherpaStreaming option. Keep actual app-paste checks separate from model inference.

## Clear launch target and detailed user instructions - 2026-11-10

- Add Start Omilia.cmd as the checked entry point to omilia.exe.
- Preserve the obsolete the upstream app build in the ignored retired-builds directory.
- Expand the manual into step-by-step setup, dictation, settings, models,
  History, clipboard, API limitations and troubleshooting instructions.
- Correct shortcut options to Hold/Toggle/Auto; document tray access for hidden startup.
- Wrapper integrity/parser/link checks and independent review pass; normal startup
  confirms the owned process and Omilia settings window. Live checks remain pending.

## Omilia branding and additional verification - 2026-11-10

- Replace the the upstream app wordmark and visible product labels with Omilia; build omilia.exe.
- Retain the upstream app/MIT attribution and existing storage compatibility.
- Explain that setup requires one local speech model rather than every model.
- Add the instruction manual covering obtaining the current build, setup, operation and troubleshooting.
- Full checks pass: 386 Rust tests, 7 evaluator tests, frontend checks and three fixtures; standalone keyboard/portable-installer assertions pass.
- Native repeat passes 200 sessions and 0/190 synthetic word errors; 416 memory samples show 0.256 MiB more private memory in the later warmed window. No leak-free claim.
- Rebuilt and launched Omilia; Windows product/file metadata, window title and CLI help match. Full microphone/paste release gate remains pending.

## Manual verification handoff - 2026-11-10

- Added checked portable startup with an integrity-only mode and separate readiness/launch records.
- Verify local asset/binary hashes and existing portable Data; refuse linked paths and a running instance.
- No app behavior change or new dependency; real speech and application matrix remain pending.
- Readiness and reviewed default launch passed; own app process/main window is running and responding. Live test results remain pending.

## Final automated v0.1 audit - 2026-11-10

- M3-M6 committed; M7 skipped because existing cleanup covers it.
- 386 Rust tests, 7 Node tests, three fixtures and the 200-session native soak pass.
- Embedded-UI app and frontend build pass; final audit saved in docs/evidence/v01-gate.json.
- Full release gate remains pending real microphone/hotkey/focus/paste/voice/physical latency verification.

## M6 - automated gate passed; manual matrix pending

- Carry cancellation/session ownership into delayed clipboard/direct/reliable Windows input and auto-submit.
- Check clipboard ownership before injection/restoration; preserve a newer copy and avoid stale final re-copy.
- Suppressed/unobserved paste no longer reports Typed; mock guards and outcome tests added.
- Nemotron INT8 native smoke passes but finishes around 1.66 s; retain Zipformer on this CPU.
- Actual focus, microphone, paste and clipboard matrix remains pending.
- Final gate: 386 Rust tests /18 ignored, 7 Node tests, frontend/format/Clippy/fixture checks passed. Default Rust/app/frontend builds passed; final reviewer: No findings.

## M7 - skipped

- Existing filler cleanup is reused; 12 filler-related tests pass. No duplicate implementation.

## M5 - automated gate passed; manual app verification pending

- Preserve last partial on stream failure, then recover through complete batch audio and finally partial text.
- Preserve typed cancellation; reject incomplete capped audio as full batch recovery.
- Actual native soak: 200 sessions, identical text; forced queue drop and batch failure recover partial with fallback flag.
- WER 0/190; median stop 92.22/94.10/93.11 ms, 1.88 ms spread; manual injection latency remains pending.
- Full feature gate: 377 Rust tests /18 ignored, 7 Node tests, frontend/format/Clippy/fixture checks passed; independent reviewer found no issues and tester validated evidence limits.

## M4 - automated gate passed, hardware checks pending

- Added persistent warmed Sherpa worker, opt-in via OMILIA_SHERPA_ASSETS.
- Bounded ingress with drop accounting and nonblocking cancellation; 160 ms chunks.
- Raw audio bypasses VAD, with capped recovery copy and continued live streaming.
- Production worker paced proof: 10 s, 20 early partials, 0 drops, 95.59 ms finish.
- Added feeder, cap, and router regressions; 367 Rust tests passed, 18 ignored; frontend/Node/fixture/format/Clippy checks green. Final reviewer: No findings.

## M3 - small-English native gate passed (2026-11-10)

- Acquired pinned official runtime/model assets; Sherpa 2.0.1 / ONNX Runtime 1.28.2.
- Native fixture WER 0/190 versus baseline 1/190; early partials for all three clips.
- Accelerated finish times 99.48/79.35/93.05 ms; no microphone/paste latency claim.
- Full feature checks green: 354 Rust tests, 7 Node tests, frontend and fixtures.
- Retain Zipformer for M4; Nemotron selection remains explicitly deferred.

## M3 - streaming implementation in progress; native fixture gate pending

- M2 committed as `24f7a95c`; M3 branch created.
- Verified official wrapper/sys 2.0.1 sources and attempted registry, direct native/model release, and offline source/cache paths.
- Windows x64 implementation uses a dynamic C API loader, per-file model bundle checksums, C ABI/lifecycle contract tests and a native fixture evaluator. No new Rust crate is required; offline feature compilation passed on 2026-11-10.
- Preparation uses the pinned official PyPI core wheel and maintainer model assets. Actual recognition awaits asset acquisition. Historical archive/probe results apply only to the older helper.
- Fixed asset/temporary filename collisions and acquisition of unverified cached model bytes. Added feature-enabled checks and synchronized context documents. See docs/PROGRESS.md and docs/STREAMING_SETUP.md.
- Final source gate on 2026-11-10: 354 Rust tests passed / 18 ignored; 7 Node tests, frontend checks, fixture integrity, formatting and Clippy passed. Independent helper tests 9/9; final reviewer: No findings. Official native fixture gate remains pending; M4 source handoff saved.

## M2 - engine interface (DONE; CLI review outstanding)

- Added start/push_audio/poll_partial/finish/cancel/is_streaming interface and owned-buffer adapter for current batch engines.
- Routed CLI/history batch transcription and dictation batch fallback through the controller; preserved existing native the upstream app live decoding.
- Added a test-only streaming mock plus six regressions for early partials, cancellation, buffering, reset, ownership and nonstreaming preview suppression.
- No dependencies, model changes, new audio buffering copies or hardware callback edits. Actual streaming selection/live wiring remains for M3/M4.
- Automated gate passed: 343 Rust tests / 18 ignored, frontend lint/typecheck, five evaluator tests and three fixture integrity checks. Same fixture hypotheses and 1/190 word errors as M1; independent review has no functional findings.

## M1 - latency instrumentation (DONE-PENDING-MANUAL; CLI review outstanding)

- Added local monotonic timestamps, `latency_report`, capped `get_latency_history(n)`, and last-50 display in Debug settings.
- Carried observed input times through the existing coordinator without changing its decision clock; measured valid pre-VAD audio and native stream partials only.
- Returned optional successful OS injection timestamps from existing paste helpers, preserving behavior and leaving disabled/unknown/failed injection measurements empty.
- Added five timing/history/capture/coordinator regression tests; full checks pass (337 Rust, 5 evaluator tests, frontend lint/typecheck, fixture integrity). Synthetic WER remains 1/190 words.
- CLI review failed after three launch approaches; user subsequently directed continuation to the next part. Committing under that documented deviation after a fresh full green check and completed independent read-only review. Real microphone/hotkey/paste and streaming performance remain pending.

## M0 — bootstrap (DONE-PENDING-MANUAL)

Commit: `1cdb8e3abfd1578757dd424cdb1dc6e7b2be9d6e`.

- Cloned the upstream app into `app/` after the requested fork returned not found; protected upstream pushes.
- Added master prompt, contract, source map, reference inventory, agent roles and fail-fast check scripts.
- Recorded build prerequisite recovery and inherited streaming gaps; hardware microphone/hotkey/paste checks remain pending.
- Built and ran the unmodified CPU baseline headlessly; saved synthetic batch WER/decode measurements and a dependency-free evaluator with five passing tests.
- Applied mechanical fixes for inherited Windows Clippy failures after establishing that baseline: platform imports, equivalent condition/format/pointer operations, test helpers and item ordering. Full automated checks and final CLI review passed.
- Fixed cross-platform fixture transcript hashes with canonical UTF-8/LF text and Git attributes. Streaming instrumentation is the next milestone.
