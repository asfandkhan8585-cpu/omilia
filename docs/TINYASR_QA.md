# TinyASR contribution: acceptance and benchmark protocol

This protocol is a release gate, not proof of a Windows release, hardware accuracy or performance. The legacy reference is Omilia v1.0.5, upstream commit `7596cf8607feb8282fec925bcf3a8648450472f0`.

## Reproducible baseline

[Public 1.0.5 release metadata](https://api.github.com/repos/asfandkhan8585-cpu/omilia/releases/tags/v1.0.5) reports the signed-updater-associated `Omilia_1.0.5_x64-setup.exe` at **13,527,717 bytes** (12.90 MiB), SHA-256 `6329ff5500d5b6826936834e1d62491bdc7309aa95ce9599e5bc243e23e00f7c`. This is the exact Windows NSIS x64 baseline, not a claim about the size of installed model files or an Authenticode signature. Cloud verification also SHA-256-checked the official archive and used 7-Zip to list it without launching. It includes the 1,241,056-byte legacy Silero GGUF, `ggml*.dll`, `transcribe.dll`, `vcomp140.dll`, and the retired fixture executable; the new NSIS upgrade removes the exact audited app-owned names (no wildcard/recursive deletion, no user model deletion). The new installer's bytes must be measured after an equivalent release build; do not extrapolate from source size or a Linux debug build. `docs/evidence/cleanup-summary.json` and `m1-batch-baseline.json` contain earlier synthetic measurements from different builds/hardware; label them historical, not the paired baseline. Use the same CPU backend, OS, machine, app settings (except intended model/cleanup), release profile, WAVs and timing methodology both times.

| Metric | Before | After |
|---|---|---|
| Windows NSIS x64 installer bytes | 13,527,717 (published v1.0.5) | Pending actual Windows release bundle |
| MSI bytes (if built) | Pending comparable build | Pending |
| Downloaded speech pack disk usage; selected languages | Pending legacy measurement | Measure compressed download bytes and verified installed bytes separately; deduplicate shared packs |
| Raw speech WER/CER (per language/condition) | Pending identical corpus | Pending identical corpus |
| Clean text exact match, semantic violations | Historical 60 synthetic cases are not comparable to new examples | Run identical extended corpus; label rules-only/LLM independently |
| Cleanup-only latency, p50/p95 cold and warm | Pending | Pending |
| Release-to-paste latency, p50/p95 | Pending | Pending |
| Private bytes/working set (process tree), peak/idle | Pending | Pending |

## Executed validation (2027-01-01 UTC, Linux x86_64 cloud)

Testing used the shared integration checkout, Rust 1.99.1, real native libraries and a model-free resource staging directory. Final locked Cargo dependency graph SHA-256: `c141dbbc037fbe267456c37467a348770a229c06443df86cc0817631d033b856`.

| Gate | Actual result |
|---|---|
| `cargo test --locked` | **322 passed, 0 failed, 16 intentionally ignored** of 338 library tests (0.65 s test execution); main and doc-test targets also exit 0 |
| `cargo check --locked --all-targets` | Exit 0, 4.99 s cached |
| `cargo clippy --locked --all-targets -- -D warnings` | Exit 0, 13.20 s; upstream vendored TinyASR unused-field warning remains unchanged and is not an app lint failure |
| `cargo fmt --check` | Exit 0 |
| Opt-in `real_pinned_assets_install_and_load` | Exit 0, 16.86 s; checksum/decompress/install/reload English and Urdu ASR packs plus Silero and TinyLID, exact 79 LID class labels |
| Opt-in `scores_the_same_in_pieces_and_frame_by_frame` | Exit 0, 6.67 s; actual downloaded Silero VAD score parity and shape validation |
| Node package/scorer check | 19/19 tests, including 4 model-free installer guard regressions; original 5/30/60 s synthetic WAV checksums/framing all passed |
| Source package resource audit | 21 entries; all four required legal notices present; no bundled speech weights or retired ASR runtime |
| Language manifest | 37 speech packs, 94 unique language/dialect/script codes; TinyLID class label uniqueness, catalog hashes/sizes, auxiliary visibility verified |
| Frontend | TypeScript/Vite/lint/translations passed; 7/7 mocked browser pack/onboarding tests passed. UI mocks are not a native Windows WebView or microphone test. |

The two opt-in model checks above passed on the exact final native test binary with already-downloaded pinned files and no new network transfer; **14 other ignored tests remain outside this default/explicit scope**. Independent native worker fault/streaming proof is recorded in `docs/evidence/tinyasr-worker-proof.json`; do not equate it to every ignored integration test. No Windows installer was built, installed or launched and no real Windows microphone, keyboard shortcut, clipboard, release-to-paste or full app RAM measurement was claimed. The adapter's Windows MSVC target type-check is separate from an end-to-end Windows app build.

### Measured, limited comparisons

- `docs/evidence/tinyasr-native-bench.json`: exact pinned TinyASR on a shared Linux CPU, 2 inference threads. English synthetic 3 clips: 1/190 word errors (0.53%) for batch and stream; Urdu 3 FLEURS clips: 17/113 (15.04%). Finalization after accelerated stream feed took 126.6–312.48 ms (English) and 754.99–866.86 ms (Urdu); peak harness RSS 127,724 KiB and 115,564 KiB respectively. These are small, unpaired ASR samples and include neither complete desktop process-tree RAM nor live release-to-paste latency. Historical Whisper English 1/190 on the same synthetic corpus is not a matched-hardware memory/latency comparison.
- `docs/evidence/tinyasr-cleanup/rule-comparison.json`: identical 74 text cases/100 iterations per case, actual old/new release-mode cleanup rules on the cloud; 64/74 to 74/74 exact; p95 0.158173 to 0.168355 ms; candidate zero timed mismatches. This is text-only, not ASR or paste. Three local LLM trials (same held-out 24-case protocol) scored 13/24, 13/24 and 15/24; the last falsely approved 9 unsafe edits. Their measured p95 latency was 0.5932 s, 1.0694 s and 1.2023 s with peak RSS 626.85, 843.8 and 1820.91 MiB. No candidate passed the intended-text safety/quality gate, so do not claim an enabled/shipped optional LLM. Exact per-model results are in `docs/evidence/tinyasr-cleanup/`.

The paired production Windows metrics table remains pending until those specific measurements are performed.

## Automated checks before packaging

- Locked dependency graph excludes the retired speech runtime/download SDK. Verify the pinned source-only TinyASR vendor and its lockfile. Run `cargo fmt --check`, `cargo check --locked --all-targets`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` inside `src-tauri`; frontend `bun run lint`, `bun x tsc --noEmit`, `bun run check:translations`, `bun run check:model-languages`, `bun run test:playwright`.
- `node --test tools/check-package-contents.test.mjs tools/evaluate-fixtures.test.mjs tools/evaluate-incremental.test.mjs` checks packaging rejection and scorer contracts; `node tools/verify-fixtures.mjs` validates the existing synthetic WAVs, SHA-256s and exact framing. These checks do not run speech inference or physical microphone/paste.
- Download test matrix: a local HTTP fixture should cover valid 200/206, range ignored, wrong Content-Range, changed ETag, disconnection mid-file, cancel/retry, checksum corruption, truncated extension, oversized/decompression failure, stale partial, simultaneous requests, concurrent selection changes, delete-while-in-use and shared language pack reuse. No real external transfer is required for these tests. Files become available only after checksum and atomic install checks. Simulate existing legacy selections with no valid TinyASR pack; preserve user-owned old files, settings, and history without loading old ASR.
- Native session matrix: first/last soft words, immediate key-down speech, sustained silence, long 60-to-90-second audio, noise, repeats, 16 kHz mono framing including remainder, invalid language, offline missing/corrupt pack, session cancellation before/after finish, stale jobs, genuine partials only when TinyASR emits one, exactly one final. Auto-detect must choose from installed/allowed languages and stick to it for the session.
- Cleanup tests have three ground-truth labels: verbatim raw transcript, intended final clean text, meaning-critical spans. Include every requested correction, meaningful uses of filler-shaped terms, double negatives, numbers, names, URLs, ordered lists, accent/Unicode/RTL, literal quotations, idiomatic repetition, prompt-like transcript strings, uncertain correction and a stalled/failed optional local model. No changes to raw-mode output. Audit precision/recall of safe repairs and count semantic changes in protected text; any harmful edit is a blocker. Compare candidate local models on an identical held-out corpus, runtime, cold/warm, temperature/seed/context/threads. No public-data leakage or cloud completion. Timeout should return raw input unchanged, not partial LLM output.

## Installer verification

Build both equivalent Windows x64 NSIS and MSI (if supported) in native Windows CI using the intended release profile. Keep updater verification/signing configuration and original installation identity. Inspect installed payload from a fresh isolated portable install (CI) and administrative MSI extraction. `node tools/check-package-contents.mjs <extracted-root>` rejects speech weights (GGUF, ONNX, TZF, LID etc.) and other retired native ASR runtime modules and checks all four required license/notice files. Linux/rpm/AppImage and macOS package workflows also audit payload contents. No pack should be downloaded during build, install or initial native runtime smoke. Verify `omilia --list-devices` prints a CPU entry with no pack loaded. Measure exact executable/package byte sizes and SHA-256 hashes. In a disposable profile, check upgrade from the old release and ensure old app-owned assets are not loaded, old user-owned data stays intact.

## Actual Windows dictation test

Use a disposable Windows 10/11 x64 environment and separate portable profile, never a user's live document. First launch without models; choose English then Urdu/Hindi (shared pack), and check one download per unique pack plus one required VAD. Verify first-launch progress, cancellation/retry, at-rest hashes, language switch, shared-pack deletion only when unreferenced, and optional tinylid. Exit normally, disconnect networking and restart to show offline operation. Confirm no network requirement for ASR or cleanup; runtime requests for an explicit new model download/updater are separate. Repeat with Raw and Clean.

Use the existing `docs/MANUAL_TESTS.md` physical criteria as a reference, substituting the TinyASR language selection paths: disposable Notepad and local browser text field, global hotkey, overlay partials without focus loss, one final paste, clipboard restoration, never auto-send, Escape cancellation, language switch/delete rejected during capture/finalization; retry after finish, device disconnect/reconnect, and clean fallback. Record hotkey release-to-paste wall time separately from model finalization/cleanup timings.

## Paired measurement procedure

1. Freeze both binaries, model identities/checksums, config, device/thread count and a fixed corpus manifest. Retain exact audio spans including silence. Use the repo's 5/30/60s PCM16 synthetic English WAVs for controlled throughput only, and a held-out, consented real speech corpus of at least 20 recordings per language being claimed (English, Urdu, Hindi at minimum), covering varied speakers/noise/short and long takes. Include arithmetic/named entities and natural corrections; do not use ASR hypotheses as ground truth. If a language lacks a fair word tokenizer, report character error rate with a documented normalization in addition to/instead of WER, not an invented word count.
2. Run the old and candidate headless CLI with already verified downloaded assets in separate profiles (`OMILIA_DISABLE_UPDATER=1`). Existing `tools/evaluate-fixtures.mjs` accepts model ID and binary path for the English synthetic fixtures; the candidate model is `tinyasr-en-ru-uk`. Distinguish first load, decode, process wall time and actual paced streaming. Capture raw output before cleanup. Report per-condition aggregate errors/reference units, not averaging arbitrary WER percentages.
3. Run text-only old/new `src-tauri/examples/cleanup-benchmark.rs` against identical extended `tests/fixtures/cleanup.json` with the same release profile. Pin the optional local model/runtime if included. Record exact match, semantic/insertion/translation violations, raw fallback count and cold/warm P50/P95 time. `tools/summarize-cleanup.mjs` can aggregate comparable text reports; preserve old historical report files and use a separate experiment directory/profile.
4. Run real input at real-time pacing, at least 20 cold and 50 warm sessions per tested mode. Record milliseconds from hardware release to final paste and cleanup start/end separately; record partial first/last timing without inserting partials. Sample isolated application/ASR/optional LLM/WebView process-tree private bytes and working set every 100 ms during loading, idle and inference; report peak and resident warm P50/P95 including child processes. Capture hardware, Windows version, CPU/RAM, test variant, runtime, model hashes, power mode and number of trials. Distinguish live physical test from synthetic accelerated fixtures.
5. Compare accuracy, semantic fidelity, latency, peak RAM and identical release installer bytes. Mark unavailable measurements explicitly (including any test requiring native Windows, a model that was not yet downloaded, or real speech speakers). Never claim the change is merged, release-ready or universally faster based only on Linux source checks.
