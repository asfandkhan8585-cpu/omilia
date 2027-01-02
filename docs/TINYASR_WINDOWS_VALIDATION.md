# Windows native release validation

Validated on 2027-01-02, source commit `82d65927b8f7e5702891cae47bc36f11ee99de2f`. TinyASR vendored source: `82df8aaa266baacd80f54f80459028dd24e55b31`. Windows 11 Pro x64, CPU backend. A disposable detached worktree and extracted portable profile were used; there was no installation into an existing app/profile and no interactive GUI or physical microphone was launched.

## Build

- Rust/Cargo 1.100.0, MSVC VC143 redist 14.44.35112, Windows SDK 10.0.26100.0, Bun 1.4.5, Node 24.14.1, Tauri CLI 2.11.4.
- Frozen Bun dependency install and TypeScript/Vite production build passed.
- Two Cargo jobs. Release profile: `lto = true`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`. The release compilation completed in 22m35s and NSIS bundling exited successfully. Eight x64 VS C++ runtime DLLs staged app-local.
- Local-only Tauri configuration override: `{"bundle":{"createUpdaterArtifacts":false}}`. This disables the signed updater-artifact generation, not system protection or application security. The result is **unsigned**, not an official release artifact.

Commands (repository-relative paths; the runtime DLL directory is the local MSVC redistributable directory):

```powershell
bun install --frozen-lockfile
bun run build
$env:CARGO_BUILD_JOBS = '2'
$env:OMILIA_VC_REDIST_DIRS = '<MSVC x64 Microsoft.VC143.CRT directory>'
bun run tauri build --bundles nsis --config qa-logs/unsigned-local-config.json --ci --no-sign -- --locked
```

## Installer evidence

| Metric | Published v1.0.5 baseline | Candidate locally built unsigned |
|---|---:|---:|
| NSIS x64 bytes | 13,527,717 | 9,043,322 |
| MiB | 12.90 | 8.62 |

The compressed installer is **4,484,395 bytes smaller (33.15% reduction)**. This is an actual compressed artifact comparison; signing or toolchain differences may affect the exact number. It excludes any models downloaded after installation. The [official baseline metadata](https://api.github.com/repos/asfandkhan8585-cpu/omilia/releases/tags/v1.0.5) and independently SHA-256-verified archive were recorded earlier in `docs/TINYASR_QA.md`.

- Candidate `Omilia_1.0.5_x64-setup.exe` SHA-256: `73c71278475a3f8cea5408d0f6e9c30b8c445a5dd1cc7be6855c9c3bc2e1bd82`.
- Published baseline SHA-256: `6329ff5500d5b6826936834e1d62491bdc7309aa95ce9599e5bc243e23e00f7c`.
- Extracted candidate `omilia.exe`: 31,055,872 bytes, SHA-256 `d08e1d32a05f964b44081bdbea8e8663c09ac9d81a429fdcc5db02b12ccd29b3`.
- 7-Zip archive integrity test and extraction passed. Package-content checker passed: 36 archive entries; **no bundled speech weights or legacy ASR runtime**. Omilia license, third-party notices, Silero MIT and TinyASR Apache license all present.
- The NSIS artifact was **not executed**; no installer installation, upgrade or uninstall claim.

## Actual packaged Windows CPU inference

The executable was extracted from the NSIS archive and run with a disposable `portable` marker and separate `Data` directory. Updater checks were disabled for these subprocesses only. Initial CPU device listing and empty model catalog checks passed. English/Russian/Ukrainian pack (`en-ru-uk.tzf.gz`), Silero VAD (`silero_vad.onnx.gz`) and TinyLID (`tinylid.bin.gz`) were downloaded separately after extraction, verified against pinned digests and decompressed into QA data. The candidate recognized the seeded pack as installed. This explicitly is **not** a first-run downloader UI verification.

Test source: repository `tests/fixtures/synthetic-05s.wav`, 5.000 seconds, SHA-256 `cc4ad96d4d90abc169311b9f4aad5483ced41f315348127c2b96265d3f774f85`. Explicit English session, local CPU inference. Reference and both final transcriptions:

> Please save the document before closing the window.

All eight reference words matched after normalization (zero word errors on this single fixture). This does not establish general ASR accuracy.

| Measurement | Batch (3 repeats) | Real-time paced incremental |
|---|---:|---:|
| Native model startup | 269 ms | 261 ms |
| Decode/latest result | 229/221/223 ms | 5207.49 ms from key-down |
| Best batch throughput | 22.62 audio sec/sec | Real-time paced replay |
| First partial | n/a | 680.94 ms |
| Incremental partial count | n/a | 10 |
| Key-up to final transcript | n/a | 206.94 ms |
| Full process wall time | 1090.18 ms | 5621.36 ms |
| Peak sampled process-tree working set | 101.54 MiB | 105.57 MiB |
| Peak sampled process-tree private bytes | 81.23 MiB | 84.89 MiB |

Incremental stream mode was true, fallback false and the test produced 10 genuine partial events. At most two test processes (application and managed worker) were present. Process-tree working set/private bytes were sampled approximately every 100 ms, excluding unrelated programs. These values measure headless native execution, **not full GUI/WebView2 RAM**. No clipboard insertion latency: the test injected neither text nor keystrokes.

Reproduce using the packaged executable and the same verified portable asset profile:

```powershell
.\omilia.exe --list-devices
.\omilia.exe --list-models --json
.\omilia.exe --transcribe-file <fixture-path> --model tinyasr-en-ru-uk --language en --json --repeat 3
.\omilia.exe --transcribe-file <fixture-path> --model tinyasr-en-ru-uk --language en --json --incremental --partial-trace
```

## Separate PR CI checks

Exact head's remote CI also completed successfully: Windows native unit tests **318 passed / 16 ignored**; Linux **322 passed / 16 ignored**. Code-quality and Playwright gates passed. These are independently verified PR CI results and are not the local packaged executable measurements.

## Remaining acceptance scope

- General multilingual WER and paired baseline-vs-candidate WER, latency and RAM have not been measured on matched Windows desktop inputs and hardware. A separate [paired Linux native benchmark](TINYASR_PAIRED_BENCH.md) covers six fixtures. The above one-fixture Windows result is intentionally scoped.
- Actual first-run model download progress/resume/retry/delete, air-gapped desktop recording, physical mic and global shortcut, Raw/Clean insertion, clipboard preservation and installer upgrade/uninstall remain distinct desktop acceptance tasks. No real dictation or paste occurred on the Windows desktop during this validation. Explicit English was selected for the native replay; TinyLID auto-routing was not exercised here.
- Windows end-to-end cleanup delay and optional cleanup-model choice were not measured by this native replay. Refer to separate cleanup test evidence for that component, rather than using ASR timings as cleanup timings.
- The portable candidate can be interactively tested by a willing user after checking for another running instance and checking that a live installed app's startup registration cannot be affected; the program's GUI applies its autostart preference on startup. Keep local Windows protections unchanged and use a disposable blank editor. No application is launched by this report.

Machine-readable measurements: [windows-native-validation.json](evidence/windows-native-validation.json).
