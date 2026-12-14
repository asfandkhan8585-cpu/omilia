# Decisions

- No noise suppressor (2026-12-14): an RNNoise A/B on the user's clips gave
  no consistent WER gain (helped at 5 dB mic hiss, hurt clean speech and
  10 dB babble), so it is not added. See PROGRESS 2026-12-14.
- Cleanup gate (2026-12-14, user request): corrections now also run when the
  language is unknown (ASCII text). The restart rule only deletes a span when
  the two words after the cue repeat two adjacent words within the 12 before
  it, so text is never invented. Unknown-language um/ah/eh are removed only as
  punctuated interjections ("Um,"), protecting Portuguese/German "um". The
  budget is 50 ms (cold regex compile measured 11-15 ms). New-install
  defaults: model unload Never, Always-On microphone on (mic open measured
  627 ms on the user's laptop; open mic keeps the 1 s lead-in). Existing
  stored settings are not changed.
- Upstream name removal (2026-12-09, user request): docs, UI, comments, test
  data and compatibility shims no longer carry the upstream project's name.
  Kept, because renaming breaks builds or downloads: the microphone and
  keyboard crates, the npm model catalog, Hugging Face model repos and the
  model mirror. Kept, because the MIT license requires it: the CJ Pais and
  Oscar Dalton copyright notices (worded without the name). Old evidence JSON
  deleted rather than edited, so no record is silently altered.
- Instant release (2026-12-07): use the existing VAD's closed pauses
  (>= 320 ms) as cut points, even inside already-previewed audio; checkpoint
  confirmed text at clean pause seals and quiet-gap commits; recover from the
  last checkpoint, falling back to the whole recording only without one or
  after dropped samples. A <= 2 s burst that decodes empty before a pause adds
  no words. Paste delays and Qwen release-only routing left unchanged.
- Startup noise/Granite continuation (2026-11-16): a single positive VAD frame
  must not authorize invented startup text. Require existing60ms onset, retain
  500ms context and allow half-threshold continuation only within a confirmed
  utterance. Use selected backend probabilities and thresholds; no phrase
  blacklist. Partial final padding never counts as real onset duration.
  Noncancel decoder failures are recoverable preview gaps, not a reason to stop
  consuming microphone input. Keep trusted prefix separate and require raw
  release recovery; retire failed windows and await new audio before retries.
  Report actual recorder failure through existing notices scoped to the take;
  do not add a second watchdog or restart/discard a user's active recording.


- Silence hallucinations (2026-11-16): preserve raw capture and use the selected
  VAD backend on the transcription worker to distinguish new speech from elapsed
  silence. Retain500ms onset/release context, fail open on unavailable/failing
  detectors, and score short final frames with padding. Quiet coverage must
  advance without adding text or forcing batch recovery, and remain bounded
  across long pauses. Speech-free batch inference returns empty only after a
  cancel-epoch check. Preserve native streaming, Qwen release-only routing,
  existing preferences and the digital-zero microphone diagnostic. No phrase
  blacklist, repeated-word deletion, cloud service or new dependency.


- Naming and unused-code cleanup (2026-11-16): rename owned app packages,
  library, keyboard adapter/IPC, logs, resources and product prose to Omilia.
  Preserve canonical provider/dependency IDs and the OS storage identity;
  changing them would invalidate model resolution or separate the existing
  profile. Read aliases cover older portable, keyboard, appearance/onboarding,
  environment and Nix configuration names; explicit current values win.
  Keep required upstream license/source notices and historical evidence honest.
  Remove only independently audited unused dependencies/source/assets. Keep
  native plugins even when their unused JS wrappers are removed. Configure no
  upstream update feed/signing identity; checks stay locked until an Omilia feed
  is supplied. Windows cache deletion failures are reported, not bypassed.
  Existing missing debug translation keys use the same English fallback already
  shown at runtime; no claim of newly translated strings. Nix rename aliases
  follow the official nixpkgs lib/modules.nix API; actual Nix evaluation is
  unavailable on this Windows installation.

- Translucent overlay (2026-11-16): retain native transparent window geometry
  and render one shared glass material for compact/live/working/notice forms.
  Use a readable78% theme tint with theme-aware reflections and a static masked
  blue/cyan/violet rim. No moving blur, shader, canvas or continuous JS work.
  Dark reflections must stay tinted to avoid washing out text over white.
  Keep decoration pointer-transparent and inside the native bounds. Add
  reduced-motion/transparency, high-contrast and unsupported-mask/filter
  fallbacks; long tokens wrap. CSS blur does not sample arbitrary desktop
  content beyond the WebView, so native compositor blur is not promised.
  Existing recording readiness, focus, routing and user settings stay unchanged.

- Shutdown on close (2026-11-16): user requires closing the app to release RAM
  and CPU resources. Main-window close previously hid the app in the tray,
  keeping Always-On microphone and loaded models alive. Route only main close
  through the existing Quit/app.exit(0) lifecycle. Secondary/overlay window close
  must not quit the application. Preserve the worker's dedicated stdin reader
  and immediate EOF process exit even during hung native calls; no synchronous
  unload that could block closing. Minimize retains background dictation.
  No dependency, recognition or preference changes.

- Long dictation continuity (2026-11-16): logs prove a text-window mismatch,
  rather than microphone stop, at527360 received samples; raw capture continues
  to796267. Replace that terminal live-state transition with sticky recovery:
  later bounded windows are tentative standalone previews, never guessed joins
  or complete final results. Freeze the last reliable prefix for last-partial
  fallback; whole raw recording remains primary recovery on release. Skip extra
  final preview requests once recovery is required. On64s preview backlog overflow,
  keep the newest24s and reject stale request-start offsets before slicing. No
  new dependency, preference or normal-success/native/Qwen behavior changes.
  The existing five-minute recovery cap still limits final recovery after a gap;
  preview continuation beyond five minutes does not prove a complete final tail.

- Opening audio retention (2026-11-15): warm mode alone still discards idle
  samples and resets resampling at each recording start. Keep a recorder sink
  active while an ordinary Windows/Linux mic is open, with at most16000 idle
  mono samples in RAM. Atomically replay frames received since key-down minus
  a150ms device/delivery margin, then pass new frames to the unchanged session
  sink/router. Idle samples never reach ASR or disk. Native stop still drains
  the resampler/tail before detaching the session; rearm bounded idle capture
  afterwards. Preserve per-recording start/stop for macOS permission checks and
  headset-taking behavior. Contain replay callback panics and release/rebuild a
  nonwarm recorder on failed begin. No new dependency or preference changes.
  Bounded history cannot recover an unavailable microphone or arbitrarily long
  coordinator stalls; physical onset retention remains a separate hardware check.

- Instant Alt capture (2026-11-15): logs show the microphone cold-open path
  consumes0.87-1.17s per press, rather than model planning(~2.5-4.2ms). Reuse
  existing Always-On Microphone for this installation, enabled under the user's
  explicit no-start-delay request. Change only its stored boolean while the app
  is closed; verify all other setting bytes/values unchanged. No needless code,
  dependency or executable rebuild, no fake blue-before-audio cue, no Qwen mode
  change. Device stays open while the app is active; hotkey still controls
  recording/transcription. Measure recorder start-to-delivery with a count-only
  ignored probe; distinguish it from physical Alt/UI timing and never promise
  zero hardware latency. Keep the opt-out setting available.

- Qwen release-only dictation (2026-11-15): latest user request overrides
  all-model live inference for Qwen3-ASR alone. Match actual loaded architecture
  `qwen3_asr`, covering both sizes and custom quants without affecting the
  separate `canary_qwen` model. Return no live decoder; reuse existing batch
  finalization after the stop trigger(Alt release in push-to-talk). Preserve
  batch chunking/language/decoder defaults and all user preferences rather than
  globally resetting settings. Preload may still occur during capture; ASR
  inference waits until stop. Review caught that a capped recovery copy alone
  would newly reject every Qwen take over5min; use existing unfiltered full
  batch capture for Qwen's primary audio. Loaded architecture is authoritative;
  cold starts use the existing bounded GGUF probe before capture. Other live
  paths retain their capped recovery and original behavior.
  Existing telemetry marks the no-live-result batch path fallback_used=true.

- Developer Dictation (2026-11-15): user explicitly requires reuse of Murmur
  code with license verification first. Repository-page MIT metadata alone does
  not establish the exact license notice/file scope. Git, direct HTTP, web
  source/API routes, Node fetch and isolated-browser access failed. Preserve
  existing app behavior; do not invent an upstream implementation, claim reuse,
  add a nonfunctional toggle or replace the requested source with a rebuilt
  formatter. Save verified local integration findings and resume once source,
  LICENSE and immutable revision are available. No dependency/code/model changes
  or implementation/latency test claims. See docs/DEVELOPER_DICTATION.md.

- Recording-start continuation (2026-11-15): finish the interrupted
  `fix-instant-recording-start` investigation from base2c52eca1. Raw/disabled
  capture borrows no VAD; determine recorder frame size without loading Silero.
  Keep filtered capture's detector lifecycle and transactional backend reopen.
  Arm capture before tray snapshot work; queue overlay reset before capture
  to preserve the existing show/partial ordering. Do not silently enable the
  opt-in Always-On Microphone setting or change the selected recognition model.
  Device startup and physical latency remain unmeasured; no instant guarantee.
  No new dependency, network inference or actual microphone/clipboard operation.


- Offline cleanup/Backtrack (2026-11-15): reuse verified MIT Mend injector
  groups/span-deletion structure and Omilia's existing multilingual filler
  rules. Cache built-in regexes once. No dependency/model/runtime added.
  Keep the existing setting and final-text seam; English-only comparable-value
  corrections, mechanical casing/punctuation and conservative protected spans.
  Never infer arbitrary phrase scope or substitute grammar words. Preserve
  repeated emphasis in the enhanced path. Use one bounded worker, one queued
  request and a 5ms caller timeout with original text on failure/overload.
  Test deterministic rules separately from scheduling/fail-open behavior.
  Source access for FreeFlow and Voicisst is incomplete despite multiple access
  methods; do not copy unverified code or claim three-repository integration.
  Verify all features/checks locally; keep prior ASR/physical-test limits and
  inherited dirty files. No push. Details and evidence: docs/CLEANUP.md.

- Pause-boundary experiment (2026-11-14): the previous preview fix did not meet
  the user's low-delay goal. Try retiring complete utterances at conservative
  quiet intervals, without filtering samples or requiring exact text overlap
  across those contiguous cuts. No model/accelerator change. A quiet interval
  places a boundary only; leading silence and low-level speech are guarded.
  Keep existing overlapping-window and whole-recording recovery paths, and
  require real paced accuracy/timing evidence before retaining this experiment.
  Stage1 open-pause cuts failed paired30s timing. Seal only after speech resumes
  so trailing voice decay/noise stays in the final utterance's context. Never
  turn an empty voiced-tail decode into apparent success to avoid fallback.
  Closed cuts preserved Qwen fixture words but hurt Whisper short-context
  accuracy, so enable them only when the loaded runtime lacks long-form
  support. Final Whisper30 matches its batch1/61 errors again. Qwen tight inputs
  still wait5.3–5.6s; do not call this the requested near-instant behavior.
  Keep the running old app intact after Windows denies termination; request a
  tray exit before replacing its executable with the verified final candidate.

- Qwen preview continuation (2026-11-14): show the latest hypothesis immediately;
  use local agreement for stable styling rather than hiding recognized words.
  Keep selected Qwen, CPU/GPU routing and the existing cadence. Coalesce final
  tails within the 24s limit. Permit only literal edge fragments with three
  exact anchors and reject ambiguous overlap matches; retain full fallback.
  Fixture traces are opt-in, bounded and validated against audio/partial timing.
  No claim of instant recognition or improved matched-time freshness follows
  from the previous session's synthetic trace comparison alone.
  Fresh paced runs preserve 0/190 normalized word errors but show mixed freshness/tail
  timing and long-recording fallback; retain this explicit limit rather than
  promising <300ms or changing the user's selected model to meet it.

- Standing launch preference: future "run the software" requests mean the full
  connected frontend/backend application, with backend readiness and visible
  desktop window checked. Save this in AGENTS.md/CLAUDE.md and both master copies
  so future project sessions retain it. Do not equate an isolated process or
  mocked UI preview with a fulfilled launch request.

- Selected-model continuation: normal Start Omilia.cmd now removes inherited
  OMILIA_SHERPA_ASSETS and honors the application's model choice. Keep the
  proven Sherpa engine as an explicit -SherpaStreaming developer/manual-test
  option with its existing integrity checks. Normal startup must not require
  that separate runtime bundle. Do not change the user's selected model or
  insertion preferences. Verify actual installed models through the same
  application CLI/transcription manager; fixture decoding is not a live paste
  test. Existing Ctrl+V/default paste and cancellation/ownership safeguards
  remain, with the real target-application matrix pending observation.

- Blue identity (2026-11-10): a vector blue O (#2563eb) centered on white is
  the canonical mark; generate the native ICO/ICNS/PNG family with the existing
  Tauri CLI, and derive distinct tray activity/warning variants with existing
  System.Drawing. No image service or new dependency is needed for this simple
  geometric logo. Replace remaining hand/mascot callers; use blue light/dark
  palette tokens and opaque blue/white selected actions for readable contrast.
- Remove donation controls and personal acknowledgments from About and all
  26 translation sets at the user's request. Retain LICENSE/copyright notices
  and upstream source attribution; earlier donation-retention decisions below
  are superseded. Recognition/model/storage identifiers remain unchanged.
- Desktop startup evidence correction: earlier native process/window checks
  did not establish visibility in the user's desktop. Do not treat an isolated
  process or a headless source-component preview as a successful desktop launch.
  The preview uses mocked IPC/example settings, without reading personal data.
- Initial cargo check hit Windows sharing error 32 while two project Omilia
  processes held native DLLs. Closed only the verified project executables and
  reran the build. Preserve the failure in progress; do not describe it as a
  source/compiler regression. Existing missing latency translation keys are
  unchanged by the removal of About sections and remain a separate limitation.

- Clear launch target/manual continuation (2026-11-10): retain the obsolete
  the upstream app executable bytes in .tools/retired-builds/20261110-old-name.exe.retired,
  outside the launch directory. Its observed hash matches the previous build;
  the move was already complete when this session resumed. Add Start Omilia.cmd
  as the user entry point to the existing checked launcher. Preserve startup
  preferences; a hidden Omilia settings window is opened through the tray.
  Keep the user manual focused on actual tasks and exact English UI labels.
  This changes no recognition code or dependencies; run wrapper/integrity and
  documentation checks plus independent tester/reviewer instead of repeating
  the completed native suite. The external-profile CLI-review deviation remains
  as previously documented. User deferred name-spelling investigation; no
  personal settings are read or changed and no accuracy fix is claimed.

- User branding request (2026-11-10): show Omilia in setup/sidebar, translations,
  main window, tray, CLI and packaged product metadata; build omilia.exe. Keep
  storage identity, portable marker, dependency/crate identifiers and upstream
  URLs compatible. About explicitly attributes the upstream app (MIT), and the upstream
  donation link still describes support for the upstream app. Setup explains that one
  offline model is enough. No cloud speech service is added without a selected
  provider; existing API-key plumbing is for text post-processing.
- Additional verification request: measure native process memory during a
  repeated 200-session synthetic soak. Compare internal ordinary-session
  windows (markers 20..<40 and 160..<180), excluding model load and forced
  failure from that comparison. Preserve raw samples and report memory values
  without inventing a leak-free threshold or a physical-app stability pass.

- Memory sampler recovery: preserve the failed wrapper status (exit 1) and raw
  CSV after PowerShell 5 rejected generic-list array conversion. Fix enumeration
  and recompute summaries from those original samples; do not repeat inference
  merely to erase that failure. Independent mocks and CSV calculations verify
  the repair. The native proof JSON passes its evaluator, but its OS exit code
  is unobserved and remains null in the recovered evidence.
- User instruction manual describes the available local build through operation;
  no public installer link is invented. The model chooser is inherited from
  the upstream app. The custom Sherpa bundle is enabled by the checked launcher, separately
  from that chooser. The current launcher disables inherited upstream updating.

- Manual verification handoff (2026-11-10): add a checked launcher instead of
  repeating completed milestones or starting new feature scope. CheckOnly runs
  integrity/CLI/path preflight without launching the persistent app; default
  launch opens the interactive portable instance for the person's manual tests.
  Readiness and launch records are separate and never mark live tests passed.
- Require an existing, non-reparse portable Data directory before startup:
  native portable initialization could otherwise fall back to outside app-data
  if creation failed. Refuse a known running the upstream app instance rather than close
  it or send single-instance IPC. No settings or actual clipboard inspection.

- Final build: compile with sherpa-streaming and tauri/custom-protocol after a
  frontend build that explicitly disables environment-file loading and output
  deletion. CLI help and embedded asset names are verified; do not launch the
  UI or read the actual clipboard to replace the user's manual matrix. Keep
  portable data and working directory inside app/ when handing off the binary.
- M7 skipped because the shared finalization already calls existing filler
  cleanup; twelve filler-related tests pass. No duplicate formatter is added.

- M6 source-confirmed safety fixes are implemented before manual testing:
  carry session validity into deferred input and Windows auto-submit; avoid
  restoring/re-copying over changed clipboard contents. Test with mocks only,
  never inspect the user's actual clipboard. Checks are best effort around
  plugin APIs, not an atomic ownership guarantee; keep OS/manual matrix pending.
- M6 outcomes: suppressed/cancelled input must not be emitted as Typed. Disabled
  and external-script paths have no observed injection and do not create a
  misleading completion event; expected clipboard injection that did not occur
  reports the existing PasteFailed outcome/notice.
- Nemotron plan follow-through: actual 0.6B/560ms INT8 native test succeeds on
  runtime 2.0.1, but isolated finish is 1661.54 ms and first partial takes 3423.28
  ms wall time. Retain Zipformer for this CPU instead of switching the live path
  to a model that misses the latency objective. Model license metadata is NVIDIA
  Open Model License; no new Rust dependency was introduced.

- M5 timing proof: use three explicitly reported native stop measurements per
  fixture on one warmed recognizer and compare their medians, without concurrent
  Rust builds. Preserve all raw tails and prior paced outliers (including 648 ms).
  Measured medians differ by 1.88 ms; this proves no duration-dependent stop
  growth in these fixtures, not physical key-release-to-paste latency.
- M5 evidence boundaries: native forced-drop plus forced batch-error fixture
  directly invokes the shared recovery helper and checks actual latency flags;
  it does not exercise the Tauri app's paste path. Real microphone/hotkey/paste
  remains pending. The 200-session soak uses the actual native recognizer and
  production worker function on one thread; the separate helper soak is mocked.

- M4 review: S5 caps only the recovery audio copy. Keep live streaming beyond
  five minutes; do not force a stream failure at that boundary. M5 must never
  present a capped batch prefix as a complete recovery. Cancel uses try_send
  even on a full queue. Empty live finals recover through batch, and successful
  Sherpa text uses the existing custom-word/filler/normalization cleanup.

- M3 native gate (2026-11-10): keep the proven small English Zipformer as the
  current v0.1 recognizer while wiring M4. It scores 0/190 synthetic word errors
  and passes the native partial gate on 2.0.1. Nemotron selection remains a
  documented model-plan deviation, not an assertion that it was tested.
- M4 lifetime: retain the recognizer inside one persistent worker thread rather
  than loading every dictation or marking native pointers Send. Real M3 loads
  measured 5.8-8.7 seconds; a bounded ingress queue must not hide that cost.
- Latest user scope: all explicit task file operations stay under app/. New
  temporary artifacts use app/.tools/tmp. Do not inspect personal data or .env;
  do not run external Codex CLI review that could access its external profile.
  Continue with the existing independent reviewer process and document the
  already established CLI-review deviation.

- M3 integrity review fixes (2026-11-10): validate all final and resumable
  filenames before any download, case-insensitively on the Windows-only path;
  restrict asset basenames to ASCII letters/digits/dot/hyphen/underscore,
  reject trailing-dot/space and short-name aliases and reserve model.json.
  Preserve unpinned cached setup assets under a GUID-suffixed sibling and
  reacquire from the official source before recording first-acquisition hashes.
  This prevents one model asset being treated as another's temporary file and
  prevents corrupt/stale cache content becoming the trusted integrity baseline.

- M3 resumed 2026-11-10: compile and test the existing Windows x64 dynamic C API
  implementation offline using the cached dependencies. This replaces the
  earlier wrapper/sys prerequisite approach; no new Rust crate is required.
  Keep the exact 2.0.1 DLL pin and model checksums; actual recognition still
  requires official assets. Add an explicit feature option to check scripts so
  the new engine's tests cannot be accidentally omitted from its milestone gate.
- Context maintenance (user request, 2026-11-10): keep CLAUDE.md and the current
  checkpoint, decisions, changelog and setup instructions synchronized alongside
  implementation; retain historical evidence with its original date.

- M3 unblocker (2026-11-09): persistent download failure is external to the engine code. Provide one reviewed preparation command for an authorized terminal with connectivity, rather than repeat only a blocked status. It caches official assets, records observed hashes and runs an isolated exact-version runtime probe. Its16 offline checker cases pass; actual downloads/runtime execution remain unverified. Application dependency/source changes still wait for working prerequisites.

- M3 prerequisite stop (2026-11-09): official registry download, direct official GitHub native/model releases and isolated offline source/cache build all failed. Missing native/model bytes plus uncached build dependency bzip2 prevent compilation/linking and the real-fixture gate. Keep application manifest/lockfile/source unchanged rather than commit unverified code or hashes. Candidate official wrapper/sys version is 2.0.1, Apache-2.0; loaded runtime and package/model checksums remain UNKNOWN. Evidence and exact next action are in PROGRESS.md.

- M2 wraps both existing whole-recording batch entry points in the new six-method engine interface and an owned-buffer adapter. Preserve the upstream app's preexisting native live path to meet the unchanged-behavior gate; actual streaming engine selection and live audio routing through the new seam belong to M3/M4. This is a narrow adaptation of the original plan, which assumed the upstream app had no native streaming. The controller polls after each supplied chunk, so the test-only mock can prove partial delivery before finish without claiming microphone streaming. No new dependency.

- User-directed continuation (2026-11-08): after the CLI blocker and independent review were explained, the user explicitly said "ok now move to the next part". Proceed with M1 commit and M2 using the green automated gate and completed independent tester/reviewer. Keep CLI review outstanding as a documented process deviation, rather than treating repeated unavailable CLI launches as a coding blocker. This supersedes the earlier hold decision below.

- Hold the M1 commit and M2 until the explicitly required CLI review can complete. Three different launch attempts failed: default discovery (`Could not find home directory`), explicit actual existing Codex profile (`failed to initialize in-process app-server client: Access is denied. (os error 5)`), and a writable isolated profile with existing local configuration/authentication (`workspace routing discovery failed`, review interrupted, exit 1 after WebSocket/HTTPS retries). Removed the temporary copied authentication/configuration files afterwards. Independent tester/reviewer and full checks passed; do not label the blocked CLI review successful or silently waive the gate. This is the autonomy override's three-attempt blocker stop, not a manual-testing wait.

- M1 uses per-session monotonic measurements with ownership moved to the final paste thread; timing never relies on a mutable global current session after stop. Carry input-ingress timestamps through existing coordinator effects separately from the decision clock, including release grace and deferred starts without changing behavior. Count audio on the recorder delivery thread before VAD; native streaming progress only counts as partials. No new dependency.
- M1 injection ends on successful OS input-call completion, not target receipt or clipboard restoration. Paste helpers return an optional timestamp while preserving success/failure behavior; disabled/external-script/failed-reliable-chord paths leave it absent. This prevents disabled paste from becoming a fabricated release-to-text result.
- This session cannot write the D: Cargo junction (`Access is denied`, `.cargo-build-lock`). Copied its readable 4,822,131,426-byte cache into ignored `app/target` and used process-local `CARGO_TARGET_DIR` there. C: had 14,221,008,896 bytes free before the copy. No junction or source location was changed. Set `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc` locally to avoid unnecessary rustup directory discovery warnings/delay. Refined M1 `cargo check --offline` passed in 25.01 seconds.

- Use `app/` as the repository root under the user's autonomy override. The requested fork clone returned `Repository not found`; clone the upstream app instead. Base: `73cc8579cff74e97e08de9d86035a92e4335ff7f`. No origin is configured; attach the user's fork later. Upstream push URL is `DISABLED`.
- Bootstrap branch is `m0-bootstrap`. Do not commit a milestone or describe it as complete before its gate passes.
- Install missing prerequisites as explicitly authorized. Bun 1.4.4 (MIT) is local under ignored `.tools/`; it is build tooling, not a new application dependency. Rustup and CMake use winget. The C++ workload install is being checked separately.
- Follow the current checked-out source rather than the older architectural assumptions in the plan. The upstream app already has live native streaming and batch chunking. Batch chunking must never satisfy Omilia's streaming proof. See `docs/ARCHITECTURE_NOTES.md`.
- Use `bun x tsc --noEmit` for type checking: `package.json:8` uses `tsc` in the build and no `typecheck` script exists. No package script is invented.
- `CLAUDE.md:1` already delegates to AGENTS.md; retain it.
- Do not implement later milestones on top of an unverified baseline. The autonomy override removes manual gates, but failed compiler/build checks remain genuine blockers. Continue independent documentation and fixture work while resolving them.
- Install the minimal C++ tools/SDK to D: after the full C: workload failed disk-space preflight. The third installation succeeded and a Rust probe links. Keep application work in app/.
- Try a CPU-only baseline using the existing transcribe-cpp-sys `TRANSCRIBE_CMAKE_ARGS=-DTRANSCRIBE_VULKAN=OFF` override (verified in its build.rs:238-250 and CMakeLists.txt:125/:279); this addresses the canceled Vulkan installation and matches the CPU target. Disable debug symbols/incremental artifacts in the process environment to limit disk usage. Do not claim this configuration passed until compiled.
- Use the upstream app's existing portable marker next to the debug executable so baseline models/settings stay in the workspace. Use the catalog-pinned Whisper Tiny Q8 model/checksum as the initial batch baseline. No user speech is uploaded.
- Build output is now physically at `D:/OmiliaArtifacts/cargo-target`, accessed through the original `app/src-tauri/target` directory junction. C: fell to about 550 MiB free during compilation. Stopped only the verified project Cargo process tree before moving generated output. The installer-owned D: package cache rejected writes, so a separate task directory was probed before the successful move. Model SHA256 was rechecked after relocation; source files remain in app/. Evidence: `docs/evidence/build-output-location.txt`.
- Current process environment can be loaded with `. ./.tools/session-env.ps1` (local ignored helper). It imports installed MSVC environment variables, adds local Bun/Rust/CMake, uses the CPU native override and suppresses updater requests. It changes only the current process environment. Future machines should use their own installed tool paths rather than copy this local file.
- Unmodified CPU baseline built and ran headlessly before production edits. Fix only its inherited macOS-only Emitter import warning so the requested Windows `clippy -D warnings` gate can run. No functional behavior change. Keep hardware tests pending rather than claim a full microphone/paste baseline from headless inference.
- Initial comparison criterion for M3: corpus-weighted normalized English WER at most five percentage points above the saved batch baseline on identical fixtures, with per-clip results disclosed. Synthetic-only accuracy remains pending real voice validation. The saved batch corpus has 1/190 word errors; do not change this criterion after observing a streaming result without recording a reason.
- The first required Clippy run on the baseline found 16 inherited diagnostics. Repair those exact gate failures mechanically rather than suppress the lints: move unchanged test/Drop blocks, gate platform imports, combine equal permission results, remove redundant formatting borrows/return, use pointer equality and equivalent test iterator/newline helpers. This is a documented deviation from documentation-only bootstrap, required for the user's warning-denied check gate. Review found no behavior changes; cargo check passed after edits.
- CLI review found transcript SHA256 would fail on Unix because original generation used Windows CRLF. Generate canonical UTF-8/LF transcripts, pin `tests/fixtures/*.txt text eol=lf`, treat WAV as binary, and refresh only transcript hashes. Audio and spoken reference content are unchanged, so the recorded batch inference remains valid. Keep raw command/research text as ignored local cache; commit concise progress/review summaries and model/baseline JSON instead of duplicated source and full agent transcripts.

- 2026-11-12: User expands scope to all models, including incremental batch-only
  inference, CPU and supported GPU acceleration; this supersedes native-only S2
  as a product restriction, while keeping native/incremental terminology honest.
  Reuse transcribe-cpp 0.4.0 and the existing warmed EngineSupervisor; no new
  dependency, vLLM server or model download. Use local agreement for draft text
  and conservative suffix/prefix joins; uncertain joins trigger original batch
  recovery. Keep final text authoritative rather than freezing early draft errors.
  Native stream_mode remains true only for persistent native streams.

## Public 1.0.0 release identity and updates (2026-12-07)

User decision for free public distribution. Identifier changed from the upstream app's
`the upstream app ID` to `io.github.asfandkhan8585-cpu.omilia` so installs never share
settings, history, downloads or single-instance identity with the upstream app. Portable
installs (marker next to the exe, as on the development machine) keep their
`Data` folder and are unaffected; non-portable profiles under the old identifier
are not migrated (none existed on this machine). Version 1.0.0. The updater
reads only `releases/latest/download/latest.json` from the user's repository and
verifies a minisign signature; the private key lives outside the repo in
`%USERPROFILE%\.omilia-release` and must be backed up by the user. About →
Source Code opens the user's repository. Usage is measured only by GitHub
download counts; no telemetry was added.
