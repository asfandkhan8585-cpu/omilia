# Architecture notes

## All-model incremental extension (2026-11-12)

These current notes supersede historical native-only routing descriptions below.

- Hotkey start always opens the live route before microphone capture and feeds
  raw audio: `src-tauri/src/actions.rs:548`. Live overlay is selected for any
  model when the user chose Live: `src-tauri/src/actions.rs:555`.
- Loaded runtime capabilities choose native streaming or incremental batch
  windows: `src-tauri/src/managers/transcription/policy.rs:48`. Whole-file batch
  selection remains separate and unchanged: `policy.rs:58`.
- Audio ingress uses a five-minute sample budget and RAII release, independent
  of frame size: `src-tauri/src/managers/transcription.rs:124`. Model loading
  still occurs on the existing background/engine workers (`transcription.rs:902`).
- The incremental scheduler permits one outstanding snapshot, coalesces new
  audio, adapts cadence/window bounds to compute and fixed encoder overhead,
  and reuses a final unchanged snapshot: `transcription/incremental.rs:77`,
  `incremental.rs:94`, `incremental.rs:112`. Four-second overlap and conservative
  unambiguous suffix/prefix matching prevent assumed joins (`incremental.rs:198`).
- Only finalized windows are committed in the overlay; active hypotheses use
  local agreement and stay tentative: `incremental.rs:148`. Cancellation and
  draining finalization use the existing supervisor and one remaining window at
  a time: `incremental.rs:358`. Total fed audio is distinct from capped recovery
  length; uncertain/incomplete results follow batch then last-partial recovery:
  `src-tauri/src/managers/transcription.rs:1090`, `transcription.rs:1110`.
- Headless `--incremental` feeds the same router at cumulative audio time and
  reports release-to-final without fabricating paste timing: `src-tauri/src/cli.rs:41`,
  `src-tauri/src/lib.rs:603`. Benchmark/reference results and limitations are in
  the first checkpoint of PROGRESS.md and evidence/incremental-*.json.


## Historical upstream analysis

Inspected upstream base `73cc8579cff74e97e08de9d86035a92e4335ff7f`. Findings are from Get-Content/numbered reads and rg commands in this session. No application feature is implemented by these notes.

## The upstream app

- **Important baseline correction:** current the upstream app already has both persistent native streaming and live batch chunking. `LiveSession::begin` selects `StreamSession` or `ChunkedDecode`; `feed` and `finish` dispatch accordingly (`src-tauri/src/managers/transcription/live.rs:39`, `:54`, `:61`, `:80`, `:89`). The batch chunk path must not satisfy Omilia's streaming proof (`src-tauri/src/managers/transcription/policy.rs:51`, `src-tauri/src/managers/transcription/chunked.rs:144`).
- Hotkey down/up: `handle_shortcut_event(..., is_pressed)` forwards transcribe bindings to `TranscriptionCoordinator::send_input` (`src-tauri/src/shortcut/handler.rs:29`, `:40`). The coordinator owns a pure `CoordinatorState` plus an mpsc command receiver/thread (`src-tauri/src/transcription_coordinator.rs:248`, `:576`, `:577`, `:579`), with event sequence tests (`:922`, `:958`). Do not add a second controller blindly.
- Start: action checks model streaming capability and selects a VAD policy, starts the stream, then starts capture (`src-tauri/src/actions.rs:531`, `:535`, `:549`, `:576`).
- Capture: `Recorder<CaptureSink>` is from `handy-recorder`; `RecorderConfig` chooses mix-to-mono or a selected channel and uses speech defaults (`src-tauri/src/managers/audio.rs:14`, `:296`, `:403`, `:406`, `:409`). `open_microphone` opens it with a failure handler (`:413`, `:415`). `on_audio` forwards to the stream router (`:536`). `rubato` and `handy-recorder` are declared in `src-tauri/Cargo.toml:63`, `:64`. The downloaded MIT `handy-recorder-0.1.0` source is under `C:/Users/User/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/handy-recorder-0.1.0/`: `src/capture/engine.rs:672` allocates its bounded ring before capture, `:691` dispatches callback formats to the ring writer; `src/capture/transport.rs:54` converts and mixes input while counting overruns. Inspected data callback has no allocation, locking or logging, but an inherited expect exists at `src/capture/transport.rs:83`. Delivery-side `src/capture/delivery.rs:298` resamples, `:505` delivers sink chunks. Resampling uses rubato FFT (`src/capture/resampler.rs:2`, `:76`). Actual device behavior remains pending manual checks.
- `CaptureSink` consumes already normalized 16 kHz mono chunks on the recorder's **delivery** thread, not the hardware callback (`src-tauri/src/audio_toolkit/audio/sink.rs:81`). `process_chunk` handles readiness, digital silence and visualization (`:173`, `:174`, `:177`, `:183`). `VadPolicy::Disabled` emits all valid samples (`:187`). Other policies call the detector and emit only speech; noise is dropped (`:194`, `:200`, `:201`). This violates the new requirement that VAD never gate feeding.
- **Accumulation and exact stop-to-batch path:** `CaptureSink::emit` extends `samples: Vec<f32>` and then calls `on_audio` (`src-tauri/src/audio_toolkit/audio/sink.rs:93`, `:166`, `:167`, `:168`). `finish` returns it (`:141`, `:159`). Key release reaches `stop_recording` at `src-tauri/src/actions.rs:705`, then `tm.transcribe_recording(samples)` at `:747`. `transcribe_recording` finishes live work first and only decodes the whole recording if there is no live result (`src-tauri/src/managers/transcription.rs:971`, `:973`, `:1003`, `:1005`). It is inaccurate to say all current dictation waits for key-up.
- Stream routing: `StreamRouter::open` creates an unbounded mpsc channel (`src-tauri/src/managers/transcription.rs:155`, `:156`); `feed` locks and copies each frame (`:182`, `:186`, `:187`). Finalization uses blocking receive (`:917`, `:929`). Required future changes are bounded transport, drop reporting, 160 ms grouping and a finalization deadline. Inherited stream errors propagate before the batch branch (`src-tauri/src/managers/transcription/live.rs:252`, `src-tauri/src/managers/transcription.rs:973`); preserve cancellation semantics when adding fallback.
- Engine/model lifecycle: `TranscriptionManager::load_model` and `load_model_with_device` load models (`src-tauri/src/managers/transcription.rs:519`, `:528`); `EngineSupervisor` owns the existing native engine (`:246`). Models are under the app data location (`src-tauri/src/managers/model.rs:881`, `:883`), downloaded by `download_model` (`:2264`). Direct HTTP downloads already support SHA256 verification (`src-tauri/src/managers/model/download.rs:104`, `:108`, `:140`). Reuse the manager and verification rather than introduce a second downloader.
- Partial UI text is emitted by `emit_stream_text` (`src-tauri/src/managers/transcription.rs:1410`). Final paste happens downstream (`src-tauri/src/actions.rs:881`); no partial injection was found in these inspected paths. Clipboard implementation entry is `paste` (`src-tauri/src/clipboard.rs:822`), with reliable paste then legacy fallback (`:870`, `:883`, `:887`). Clipboard restore on key injection failure already has a test (`:1043`).
- Overlay is constructed with `WebviewWindowBuilder`, borderless, always on top, not focused and not focusable (`src-tauri/src/overlay.rs:426`, `:439`, `:440`, `:443`, `:444`). Source settings do not prove real OS focus behavior; manual checks remain pending. Click-through behavior is UNVERIFIED.
- Settings are stored through Tauri's store plugin in `settings_store.json` (`src-tauri/src/settings.rs:9`, `:948`, `:1121`, `:1123`). Commands are collected with tauri-specta (`src-tauri/src/lib.rs:669`); debug builds export TypeScript bindings (`:814`, `:816`, `:818`). Use this mechanism for the new contract.
- Checks: frontend scripts define lint and build, with `tsc` in build, and no separate typecheck script (`package.json:6`, `:8`, `:11`). Bun is the required package manager (`AGENTS.md:11` in the upstream revision; see its Development Commands section after the Omilia rule insertion). Existing Playwright test root and Vite server are configured (`playwright.config.ts:4`, `:23`); `tests/app.spec.ts:1` is an existing suite. Repository contribution and attribution rules remain in `CONTRIBUTING.md:1`, `LICENSE:1` and the original AGENTS.md sections.
- Filler removal already exists (`src-tauri/src/audio_toolkit/text.rs:429`), so M7 should be skipped rather than duplicate it after earlier gates pass.

## sherpa-onnx

- Verified online example: `reference/sherpa-onnx/rust-api-examples/examples/streaming_zipformer.rs:54` configures the recognizer; `:65` calls `OnlineRecognizer::create`, `:67` calls `create_stream`. Each chunk calls `accept_waveform` (`:82`), then `is_ready` / `decode` (`:84`, `:85`), `get_result` (`:87`), `is_endpoint` / `reset` (`:93`, `:94`). Append completed endpoint text before resetting in Omilia.
- Stop example adds 0.3 seconds of zeros, then calls `input_finished`, then decodes while ready (`reference/sherpa-onnx/rust-api-examples/examples/streaming_zipformer.rs:100`, `:103`, `:105`, `:107`). The example uses 3200-sample chunks (`:71`); Omilia's 160 ms transport target is 2560 at 16 kHz. This source inspection is not compilation or a latency measurement.
- Rust API implementation confirms the functions (`reference/sherpa-onnx/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs:361`, `:376`, `:389`, `:405`, `:410`, `:415`, `:420`, `:465`, `:477`). It is not yet linked into Omilia.
- Checked-out crate version is 2.0.1 (`reference/sherpa-onnx/sherpa-onnx/rust/sherpa-onnx/Cargo.toml:3`); its sys dependency pins 2.0.1 (`:28`). The native downloader uses `CARGO_PKG_VERSION` in the release URL (`reference/sherpa-onnx/sherpa-onnx/rust/sherpa-onnx-sys/build.rs:136`, `:137`) and supports `SHERPA_ONNX_LIB_DIR` (`:115`). Published version query is saved at `docs/evidence/sherpa-published.txt:4`. No new crate is added, so there is no new cargo tree to report yet.
- **Minimum-version correction:** upstream changelog records initial English Nemotron 0.6B support under 1.12.22 (`reference/sherpa-onnx/CHANGELOG.md:586`, `:591`). Version 1.13.4 specifically adds QNN runtime/export (`:181`, `:184`, `:185`); multilingual Nemotron 3.5 is listed under 1.13.3 (`:202`, `:205`). Thus the plan's universal 1.13.4 support claim is not established by these notes. Keep its conservative floor, pin the chosen runtime and validate the exact downloaded model with WER before enabling it.

## OpenWhispr (design only)

- Worklet uses a reusable 800-sample PCM16 buffer, sends filled chunks, and sends leftovers before its flushed acknowledgement (`reference/openwhispr/src/helpers/audioManager.js:842`, `:846`, `:850`, `:857`, `:869`). In Rust, adapt the ordering to a bounded feeder, not JavaScript source or IPC code.
- Online stream results accumulate independently from audio; the stop idle timer is rearmed while results arrive and marks truncation on expiry (`reference/openwhispr/src/helpers/parakeetWsServer.js:498`, `:519`, `:530`, `:532`, `:536`). Map this to a progress-aware Rust finishing deadline, then batch fallback on truncation.
- Stop waits for the worklet acknowledgement before finalizing the provider; failed flush produces a failed finalization rather than accepting incomplete text (`reference/openwhispr/src/helpers/audioManager.js:5916`, `:5918`, `:5930`, `:5942`). Retained fallback recording segments are stopped and merged (`:5958`, `:5961`, `:5964`). Rust should retain its audio copy before any bounded send and use it after stream failure.
- Reference runtime pin is 1.13.8 (`reference/openwhispr/scripts/download-sherpa-onnx.js:20`). No code is copied, no cloud provider behavior is adopted, and its runtime pin is not proof of Omilia model accuracy.

## Thin wrapper design references (not dependencies)

- sherpa-transducers 0.5.5 couples per-stream waveform acceptance and readiness-driven decoding (`docs/evidence/sherpa-transducers-source.txt:1509`, `:1521`, `:1526`). Its input-finished safety discussion reinforces avoiding audio submission after finalization (`:1482`, `:1496`). Prefer the official sherpa API and a small local wrapper.
- wavekat-asr 0.0.8 provides a small streaming session trait with audio push, finish and reset (`docs/evidence/wavekat-asr-source.txt:429`, `:434`, `:439`, `:446`). Omilia needs only its own single-dictation interface; do not import multi-channel or future feature scope.

## Additional streaming design review (not implemented)

- Official English Zipformer asset URL is in `reference/sherpa-onnx/rust-api-examples/run-streaming-zipformer-en.sh:7`. Its encoder/decoder/joiner/token filenames are at `:16` through `:19`; int8 encoder/joiner are paired with the unquantized decoder. Use these verified names, not invented alternatives. Asset/model checksums are UNKNOWN until downloaded.
- English Nemotron 0.6B 560 ms INT8 asset and configuration appear in `reference/sherpa-onnx/cxx-api-examples/streaming-nemotron-cxx-api.cc:10`, `:27`, `:43`. A 160 ms English asset name exists at `reference/sherpa-onnx/scripts/apk/generate-asr-apk-script.py:533`; its exact download URL is UNVERIFIED. Keep English Nemotron distinct from multilingual Nemotron 3.5. No model variant has been chosen/downloaded for Omilia yet.
- CPU examples do not set `model_type`; CPU recognizer selection inspects decoder outputs (`reference/sherpa-onnx/sherpa-onnx/csrc/online-recognizer-impl.cc:110`). The QNN branch sets `nemo_transducer` (`:87`, `:176`), which must not be imported as a CPU requirement without evidence. Native NeMo implementation retains encoder state across calls (`reference/sherpa-onnx/sherpa-onnx/csrc/online-recognizer-transducer-nemo-impl.h:278`). Omilia should retain the stream rather than manipulate native caches.
- Both Rust recognizer/stream types declare Send/Sync, but concurrent access guarantees are not established here (`reference/sherpa-onnx/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs:356`, `:460`). Use a single owning worker and destroy the stream before its recognizer. `create_stream` provides no Rust lifetime tie or null check (`:376`); waveform/decode/finished calls return unit (`:465`, `:389`, `:477`). No Rust last-error API was found. Full recovery from native faults must account for these limits; do not promise that a Result wrapper can catch a native process crash.
- Runtime introspection is available through `version`, `git_sha1`, `git_date`, `onnxruntime_version` (`reference/sherpa-onnx/sherpa-onnx/rust/sherpa-onnx/src/utils.rs:22`, `:28`, `:34`, `:40`); usage is verified at `reference/sherpa-onnx/rust-api-examples/examples/version.rs:4`. Record loaded runtime versions in addition to Cargo package versions.

## Remaining verification

Native CPU baseline now builds and runs headlessly; synthetic batch WER/decode measurements and green checks are recorded in PROGRESS.md and `docs/evidence/m0-batch-baseline.json`. Earlier linker failures in local logs are resolved. Streaming flags/accuracy, partial/tail/release latency, soak memory growth and hardware behavior remain UNVERIFIED. Do not mark a streaming feature milestone complete from these source notes or batch timings.
