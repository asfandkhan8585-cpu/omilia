# Streaming engine setup and validation

Startup/Granite continuation (2026-11-16):60ms onset confirms speech before
preview decoding; lower-confidence support only extends confirmed utterances.
A noncancel decoder failure keeps later previews running while requiring raw
release recovery. Actual recorder failures use the existing recording notice;
raw capture and readiness remain distinct from transcription progress. See
GRANITE_CONTINUITY.md and PROGRESS.md for build/verification/manual limits.


Silence guard (2026-11-16): incremental batch previews observe new speech using
selected-backend VAD on the transcription worker, while raw capture remains
unchanged. Quiet coverage retains bounded context without generating text;
speech-free batch input skips ASR. Detector errors preserve audio. Native streams
and Qwen release-only routing remain unchanged. See SILENCE_GUARD.md and the
current PROGRESS.md checkpoint for verification and physical-test limits.


Qwen-only release behavior (2026-11-15): Qwen3-ASR0.6B/1.7B, including custom
quantizations with loaded architecture `qwen3_asr`, records complete raw audio
and starts the existing normal batch transcription only when recording stops
(Alt release in push-to-talk). No incremental windows/closed-pause cuts/live
partials for Qwen. Model preload can still run before release. Batch chunking,
language/decoder defaults and user preferences are preserved. All other models,
including the distinct Canary-Qwen family, retain their existing live paths.
The paragraphs below describing Qwen's incremental experiments are historical.
Qwen uses a complete primary batch recording; the five-minute raw recovery cap
still applies to other models' live paths. No model/dependency downloads needed.

Recording-start update (2026-11-15): unfiltered live capture no longer loads
or borrows the capture VAD detector. The recorder starts before tray snapshot
work; overlay reset is still queued first. On-demand device open can still
wait for hardware. For a warm device, the existing **Always-On Microphone**
setting remains opt-in under **Debug** (Ctrl+Shift+D reveals it on Windows).
No microphone preference is changed by this update. Real key-down-to-audio and
key-release-to-paste measurements remain pending; see PROGRESS.md.


All-model incremental dictation (2026-11-12, Qwen exception above): normal startup uses the selected
model and accelerator. Native-capable runtimes keep their persistent stream;
batch-only runtimes use incremental audio windows. No extra packages or
model downloads are needed. Set **Advanced > Overlay** to **Live** to see partials.
Minimal/None retain their existing display behavior. Release the shortcut to
flush remaining audio and paste through the existing paste path.

Batch runtimes without long-form support (including the selected Qwen) can
retain completed utterances at conservative closed quiet pauses: at least 200ms
quiet with speech on both sides, after at least 3s in the active utterance.
Every sample belongs to an adjacent segment; none is filtered out. Open trailing
pauses stay with the final utterance. Native streams and long-form models such
as Whisper retain their previous paths. An empty voiced-tail decode still
requires recovery; accepting it as complete would lose words.

Batch previews start after about one second of captured audio plus load/compute
time. Preview cadence adapts to measured inference cost; slow hardware can show
fewer partials and take longer after release. Overlapping windows start with a 12s bound and
adapt between 8s and 24s using measured compute cost, with 4s overlap. The scheduler
balances a four-second compute target with enough new audio to amortize fixed
encoder costs (at least 1.5 times observed compute time, plus overlap), within those context bounds;
this is a budget, not a latency guarantee. A boundary without reliable matching words uses the original batch
fallback rather than asserting the stitched text is complete. These bounds are
memory/context safeguards, not per-machine performance settings. No guarantee
of a fixed delay applies to a model slower than real time.
Continuous/noisy speech without a qualifying closed pause keeps the overlapping
path and can still fall back. Final tight-release Qwen CPU fixtures still took
about 5.3–5.6 seconds after release; the 300ms target remains unmet. See the first
PROGRESS.md checkpoint for exact binary/test/install status and measured limits.

Compare installed models with a rebuilt app (serial, synthetic, no microphone
or target-app paste, no settings changes):

```powershell
node tools/evaluate-incremental.mjs --binary target/debug/omilia.exe --model <installed-model-id> --output docs/evidence/incremental-results.json
```

JSON includes full-recording WER/time, incremental WER, first partial, release
to final delay and fallback flag. `stream_mode` remains false for incremental
batch inference and true only for native streaming. Load time is separate from
the warmed paced feed; actual cold-start dictation can include that load time.
Retained audio for recovery is capped at five minutes; pending incremental audio
at 64s, each inference snapshot at 24s, and ingress at 300s. If inference cannot keep up within these
bounds, whole-recording recovery is attempted only when its audio is complete,
then the last partial is retained. GPU execution still depends on the compiled
backend, driver, runtime and selected model. See PROGRESS.md for actual tests.

For fixture-only visible-text timing, add `--trace` to the evaluator command.
It passes `--partial-trace` only to incremental runs and records at most 256
timed overlay snapshots plus an omitted-event count. It does not record normal
microphone sessions. Latest tentative words display immediately after each
decode; this removes display holdback but cannot remove model compute time.
Release coalesces the remaining tail up to the existing 24s context limit.

M3 currently targets Windows x64 behind `sherpa-streaming`. It dynamically loads
the official sherpa-onnx 2.0.1 C API using the existing Windows dependency. No new
Rust wrapper/sys crate or build-time runtime download is required. Copied API
declarations retain Apache-2.0 attribution and license in the engine directory.
The default app still uses its existing engines; microphone routing is M4/M5.
M4/M5 are now implemented through the opt-in path below. Native synthetic gates
pass; this does not mark the manual microphone/hotkey/paste matrix complete.

M4 opt-in live path (Windows x64 feature build): set OMILIA_SHERPA_ASSETS to
the absolute `.tools/streaming-assets` directory before starting the app. It
warms one recognizer on a persistent thread. The existing selected batch model
remains available for recovery. No .env file is read for this setting.

```powershell
$env:OMILIA_SHERPA_ASSETS = Join-Path (Get-Location) '.tools/streaming-assets'
bun run tauri dev --features sherpa-streaming
```

For a synthetic ten-second paced proof through the production router/worker,
run the fixture executable with its usual runtime/hash/bundle/wav arguments
and add `--paced`. A five-second input is repeated twice. This proves live
feeding and early partial callbacks, while microphone/hotkey/paste remain
manual checks. The fallback copy is capped at five minutes; live recognition
itself continues past that duration.

## Offline code checks

Load this workspace's ignored `.tools/session-env.ps1` if using its local build
tools, then run from `app/`:

```powershell
cargo check --offline --manifest-path src-tauri/Cargo.toml --features sherpa-streaming
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1 -SherpaStreaming
```

The feature checks include independently compiled C layout and lifecycle
contract tests, model bundle integrity tests, and evaluator validation. The
contract DLLs contain test strings and do not establish speech recognition.
Model asset basenames accept only ASCII letters, digits, dots, hyphens and
underscores, with no trailing dot; bundle directory paths may contain Unicode.

## Real recognition gate

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/prepare-streaming.ps1
```

The helper requires Windows x64, Rust/Cargo, MSVC, Node and curl. It downloads
the official sherpa-onnx-core 2.0.1 Windows wheel from files.pythonhosted.org,
checks its pinned SHA256, and extracts native DLLs without installing Python.
Model source is the maintainer's Hugging Face English streaming Zipformer
repository, with the official GitHub archive as fallback. No audio or transcript
is uploaded. Source URLs and the wheel pin are in tools/prepare-streaming.ps1.

Assets stay under ignored `.tools/streaming-assets/`:

- `runtime/`: native DLLs.
- `model/`: encoder, decoder, joiner, tokens and model.json with per-file hashes.
- `preparation.json`: source identity and observed runtime/model hashes.
- `fixture-results.json`: native version, hashes, partials, finish times and WER
  for the three synthetic fixtures, when recognition succeeds.

Model hashes are observed on first trusted-source acquisition and pinned locally
afterward. Unpinned cached files are preserved as GUID-suffixed .unverified
siblings and reacquired. Preparation rechecks saved hashes, runs cargo check
before building the fixture binary, then evaluates accelerated 160 ms chunks.
Success ends with `PASS: actual native streaming fixture partial/WER gate.`
Corpus WER must be within five percentage points of the recorded M1 baseline;
each clip must produce a nonempty partial before its last chunk.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/prepare-streaming.ps1 -CheckOnly
```

CheckOnly verifies prepared hashes without loading the runtime or recognizing
audio. No SHERPA_ONNX_ARCHIVE_DIR, isolated Rust probe, downloads.json or
cargo-tree.txt is used by this implementation. Older progress entries referring
to those describe the superseded wrapper approach. See PROGRESS.md's Current
checkpoint for current results and the next action.

## Controller proof and model choice

To repeat the native proof while sampling its process memory once per second,
run `powershell -NoProfile -ExecutionPolicy Bypass -File tools/measure-native-memory.ps1`.
It uses prepared assets and the existing fixture executable, downloads nothing,
and records a raw proof, memory CSV and summary in docs/evidence/. Compare the
early/late warmed windows; measurements do not prove leak freedom or full-day
application stability. It never uses the microphone or clipboard.

The fixture binary's `--soak 200` mode uses one warmed native recognizer for
three stop measurements per 5/30/60 second clip, then 200 independent dictations,
then a forced queue overflow and deliberately failed batch closure. Redirect its
UTF-8 JSON using cmd.exe rather than Windows PowerShell 5's UTF-16 `>` operator,
then validate with `node tools/evaluate-controller.mjs <report.json>`.
Recorded results: docs/evidence/m5-native-proof.json, WER 0/190 and a 1.88 ms
spread between median native stop times. Actual application fallback and paste
still need manual testing; the harness invokes the shared worker/helper directly.

The plan's Nemotron 0.6B INT8 model was also downloaded and tested on the actual
runtime. Its isolated five-second transcript is correct, but first partial takes
3.42 s wall time and finish takes 1.66 s on this CPU. Keep Zipformer for the live
opt-in here. Native version, file hashes, model license metadata and results are
in docs/evidence/nemotron-model-assets.json and nemotron-05s-isolated.json.

## Run the compiled local app

The blue-identity build replaces the old hand icon with a blue O on white and
uses blue accents in both light and dark themes. Regenerate native artwork with
`powershell -NoProfile -ExecutionPolicy Bypass -File tools/generate-brand-icons.ps1`
after making changes to `src/assets/omilia-logo.svg` (requires the existing Bun/
Tauri build tools on PATH). Rebuild the embedded app after frontend/icon changes.

Double-click `Start Omilia.cmd` in app/ for the checked launcher, or run from app/:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/start-manual-verification.ps1
```

Normal startup honors the speech model selected in Models and clears an inherited
OMILIA_SHERPA_ASSETS override. Add `-CheckOnly` to check binary/CLI and portable
paths without opening the UI. It does not infer the selected model's readiness.
Readiness writes
docs/evidence/manual-readiness.json; an actual launch request is recorded
separately in manual-launch.json. The launcher refuses directory links and a
missing portable Data directory, and refuses to start another Omilia or Omilia instance.
It does not read app settings or private browser/credential/environment files.
Select a locally installed model in the app, wait for it to load, then follow
MANUAL_TESTS.md. Readiness or launching never marks a live test passed.

Run `powershell -NoProfile -ExecutionPolicy Bypass -File tools/test-startup-routing.ps1`
for five isolated startup-routing regressions. These use a copied launcher,
CLI-only stub and mocked process start; they never prove live dictation/paste.

The completed debug build includes the frontend via tauri/custom-protocol; no
Vite server is needed.

The current product is Omilia (`target/debug/omilia.exe`). Omilia names retained
inside dependency identifiers, the portable marker and storage identity preserve
compatibility. They are not the displayed product name. Choose one offline
speech model in setup; the list contains alternatives. The current development
assets include Zipformer streaming and Whisper Tiny recovery. An API key in
text post-processing does not replace the local speech recognizer.

For the separate Sherpa developer/manual-test path, explicitly opt in from app/:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/start-manual-verification.ps1 -SherpaStreaming
```

The existing target/debug/portable marker keeps app data under target/debug/Data.
The src-tauri working directory also keeps debug binding regeneration inside
the repository. With `-SherpaStreaming`, the launcher additionally verifies the
prepared runtime/model hashes and available recovery-model bytes. In that
explicit mode, select Live overlay and wait for Sherpa warm readiness; the
selected model serves as the recovery engine. Without that flag, the selected
model performs recognition itself. The executable is named Omilia and retains Omilia's
upstream attribution. Compilation/CLI smoke do not establish microphone or paste
behavior; all application rows in MANUAL_TESTS.md remain pending.
