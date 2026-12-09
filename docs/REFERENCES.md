# Reference inventory

The original streaming references below remain read-only. New cleanup adaptation
from Mend is documented separately in [CLEANUP.md](CLEANUP.md) and
[THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md); no new runtime dependencies
were added. FreeFlow/Voicisst implementation inspection remains access-limited.

Raw command output and docs.rs text snapshots under `docs/evidence/*.txt` are
local ignored research cache. Versions, URLs, licenses and findings are recorded
here and in ARCHITECTURE_NOTES.md; check results and output tails are recorded in
PROGRESS.md. Re-fetch the versioned docs.rs URLs if a fresh checkout lacks those
snapshots. Model and measured baseline JSON evidence is tracked separately.

| Source                                                                       | Exact revision/version                     | License evidence                                                |
| ---------------------------------------------------------------------------- | ------------------------------------------ | --------------------------------------------------------------- |
| The upstream app upstream, app root                                                     | `73cc8579cff74e97e08de9d86035a92e4335ff7f` | MIT, `LICENSE:1`                                                |
| `reference/sherpa-onnx`                                                      | `347ec768a01ca53e766780f7759b14e145b643e6` | Apache-2.0, `reference/sherpa-onnx/LICENSE:2`                   |
| `reference/openwhispr`                                                       | `cb08c411dd008c57e4f0a8193756d6b5812479fd` | MIT, `reference/openwhispr/LICENSE:1`                           |
| [sherpa-transducers](https://docs.rs/crate/sherpa-transducers/0.5.5/source/) | 0.5.5; read on docs.rs, not cloned         | Apache-2.0, `docs/evidence/sherpa-transducers-manifest.txt:379` |
| [wavekat-asr](https://docs.rs/crate/wavekat-asr/0.0.8/source/)               | 0.0.8; read on docs.rs, not cloned         | Apache-2.0, `docs/evidence/wavekat-asr-manifest.txt:383`        |

Commands: `git rev-parse HEAD` in each clone; `Get-Content LICENSE` for each repository; `Invoke-WebRequest` to the versioned docs.rs manifests and source pages; license `rg -n` over saved text. Reference clones used `git clone --depth 1`. `reference/` is ignored and no edits were made inside it after cloning.

Published sherpa-onnx query: `Invoke-WebRequest https://crates.io/api/v1/crates/sherpa-onnx`; result in `docs/evidence/sherpa-published.txt`. Checked-out official Rust crate/sys/native release selection is documented in `docs/ARCHITECTURE_NOTES.md` with line citations.

Current M3 approach (2026-11-10): the feature dynamically loads the 2.0.1 C API;
wrapper/sys crates are not application dependencies. ABI declarations and the
test C oracle derive from the official source commit above and retain the
Apache-2.0 license in src-tauri/src/managers/transcription/sherpa/.
The official PyPI sherpa-onnx-core 2.0.1 Windows x64 wheel is the runtime source;
its source URL and SHA256 pin are recorded in tools/prepare-streaming.ps1.
Actual runtime/model hashes are now in docs/evidence/m3-runtime-assets.json and
m3-model-assets.json. Native fixture evidence records loaded Sherpa 2.0.1,
ONNX Runtime 1.28.2 and native revision af2d8d81.

Tooling: Bun 1.4.4, MIT (`npm view bun version license`), installed into ignored `.tools/bun`. Existing application dependencies use the upstream Bun/Cargo lockfiles; no new application dependency replaces them. Rustup 1.29.3 and CMake 4.4.4 installed using winget; winget verified installer hashes. MSVC/Vulkan installs are tracked in PROGRESS.md and must not be treated as successful without verification.

Baseline model: `whisper-tiny-Q8_0.gguf`, from the existing the upstream app catalog's pinned `handy-computer/whisper-tiny-gguf` revision `6687f30c99641ee265df421e582354adbc8848fc`; catalog license Apache-2.0. Actual SHA256 matches catalog: `325b9c7997cd1eff81ef709d55766565e71be696130cc3a3d444713798706834`. Source URL, byte count and hashes are recorded in `docs/evidence/baseline-model.json`. Synthetic batch WER/decode measurements are saved in `docs/evidence/m0-batch-baseline.json`; real voice accuracy remains UNVERIFIED. Zipformer streaming assets and native synthetic results are recorded in the M3 JSON evidence above. Synthetic fixture checksums are separate from model checksums.

M3 prerequisite probe (2026-11-09): official reference crate sources were copied only to ignored `.tools/sherpa-probe/vendor` for an offline compilation attempt; original reference files were not edited. Resolution failed on uncached bzip2 before any successful compile/link. Wrapper/sys candidate 2.0.1 license Apache-2.0 was reread from their manifests. No M3 runtime/model package was downloaded, and no checksum or loaded-runtime version is claimed. Structured failed-download evidence: `docs/evidence/m3-prerequisites.json`.

## All-model incremental research - 2026-11-12

Official online sources inspected this session (design reuse, no source copied):

- Qwen3-ASR: Apache-2.0. README Streaming Inference and
  qwen_asr/inference/qwen3_asr.py (ASRStreamingState, streaming_transcribe).
  https://github.com/QwenLM/Qwen3-ASR
  Upstream vLLM streaming uses accumulated audio and rollback/prefix state;
  availability in that backend does not mean the installed GGUF runtime
  advertises a native stream. Follow loaded runtime capabilities.
- WhisperStreaming: MIT. whisper_online.py HypothesisBuffer.insert/flush uses
  consecutive hypothesis agreement, duplicate-overlap checks and bounded buffer
  trimming. https://github.com/ufal/whisper_streaming/blob/main/whisper_online.py
- SimulStreaming: MIT. README documents AlignAtt, holding back incomplete words,
  minimum chunks, maximum buffers and computation-aware arrival simulation.
  https://github.com/ufal/SimulStreaming/blob/main/README.md
  Its attention hooks require decoder internals absent from our batch API;
  reuse the scheduling/stabilization ideas without adding Torch dependencies.
- Sherpa-onnx: Apache-2.0. OnlineStream/InputFinished and OnlineRecognizer
  CreateStream/IsReady/Decode/GetResult/Reset retain per-session state.
  https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/c-api/cxx-api.h
  Existing local ABI/runtime pins remain unchanged (2.0.1 / ORT 1.28.2).

These are live documentation snapshots, not newly pinned/cloned dependencies.
No new source clone, runtime dependency, license requirement or GPU framework
was introduced. All local audio/transcripts remain local.
