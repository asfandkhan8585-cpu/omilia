# Qwen transcription after release (2026-11-15)

Qwen3-ASR records while the shortcut is held and starts normal batch ASR only
after recording stops. With the user's Alt push-to-talk binding, that is Alt
release. Qwen has no live partial words. Models may still preload while held;
there is no before-release Qwen inference. Toggle mode uses its normal stop
trigger. Other models retain their current native streams or incremental
windows, including the separate Canary-Qwen family.

The policy matches loaded `qwen3_asr`, covering Qwen0.6B/1.7B and renamed/custom
quantizations. Qwen uses the existing unfiltered complete batch capture, so its
primary recording is not truncated at the five-minute live-recovery limit.
For a cold/loading model, the existing bounded local GGUF header probe identifies
the capture policy without waiting for model initialization. A stable loaded
snapshot is used when loading is not in progress. Arbitrary simultaneous model
switching and recording start remain an existing nontransactional edge case.

The normal batch decoder, batch chunking setting, language, accelerator, custom
words, cleanup, hotkey, cancellation, history and paste behavior are preserved.
No preference reset, dependency or model download. Existing batch-finalization
telemetry reports `stream_mode=false`, `fallback_used=true`; that flag alone
does not mean Qwen attempted inference before release.

Implementation:

- `src-tauri/src/managers/transcription/policy.rs`: exact architecture-based
  capture/live routing; unchanged batch policy.
- `src-tauri/src/managers/transcription/live.rs`: AfterRelease returns without
  creating a live decoder or resolving ASR setup.
- `src-tauri/src/managers/transcription.rs`: loaded/cold capture policy lookup;
  existing release-time finalization and batch inference are reused.
- `src-tauri/src/actions.rs`: recording uses the model-specific capture policy.

Independent tester: 7 policy tests and 15 sink tests pass, including every known
non-Qwen architecture and 4,816,005 retained raw samples beyond five minutes.
An initial test-only fixture schema error was corrected using actual local
worker metadata; no production failure was hidden. Final focused output is in
`docs/evidence/qwen-release-tester.txt`.
Independent read-only reviewer: no remaining must-fix findings after fixing
primary-audio retention and excluding stale loaded metadata during model loading.
CLI review was attempted but `codex` is unavailable(exit1); no CLI pass claimed.

The first full-gate attempt failed on Windows file-sharing error32: the user's
running Omilia locks DLLs that Tauri's build step tries to recopy. Local
validation/candidate build retries use the temporary process-only override
`TAURI_CONFIG={"bundle":{"resources":[]}}`. All12 existing runtime DLLs and all18
resource files match their build inputs by SHA256, recorded in
`docs/evidence/qwen-release-runtime-integrity.json`. This bypasses redundant
resource copying only; no source configuration or runtime security setting is
changed. The candidate remains beside those verified runtime/resources and
embeds the unchanged frontend with `tauri/custom-protocol`. No default-config
packaging/installer validation is claimed. The running primary is not replaced.

Full checks pass: 435 Rust tests(18 ignored),17 Node tests,3 fixture-integrity
checks, rustfmt, Clippy with warnings denied, frontend lint and TypeScript.
Candidate build passes(2m28s) with `sherpa-streaming,tauri/custom-protocol`;
temporary manifest alias removed and manifest/lock unchanged. No frontend
source change; embedded frontend distribution is retained.

Paced synthetic production-path checks on the candidate, CPU/transcribe-cpp0.4.0:

| Model / fixture | Word errors | Live partials | First partial | Release to final | Same text as normal batch |
| --- | --- | --- | --- | --- | --- |
| Qwen3-ASR1.7B Q8_0 /5s | 0/8 | 0 | none | 3648.69ms | yes |
| Qwen3-ASR1.7B Q8_0 /30s | 0/61 | 0 | none | 17890.36ms | yes |
| Whisper Tiny Q8_0 /5s | 0/8 | 3 | 1672.75ms, before release | 517.69ms | yes |

All Qwen partial traces are empty. These are synthetic, loaded-model CPU runs;
Qwen now does all ASR work after release, so this is not a speedup claim. No
actual Qwen0.6B inference, GPU, physical Alt/microphone or focused-app paste test
was performed. Architecture tests cover Qwen0.6B routing and other known models.
Raw evidence: qwen-release-{suite,build,fixtures,tester}.txt; structured evidence:
qwen-release-{qwen,whisper,verification}.json under docs/evidence/.

Candidate: `target/debug/omilia-qwen-release.exe`,61,786,624bytes, Omilia product
metadata, SHA256 `49d7a991b3ec83f1aaa23bc47f33cc236c17799a396754d7147fe6185cff2e45`.
Installation DONE after the user continued with Omilia exited. Verified old
primary backup `omilia-before-qwen-release-e2c7bc0b.exe`; installed primary hash
matches the tested candidate. Launcher -CheckOnly PASS; Omilia product metadata
and byte count match. Installation/readiness evidence is in
`docs/evidence/qwen-release-{installation,readiness}.json`. No UI was launched.
Independent tester completed focused tests; the optional later evidence-audit
follow-up failed on tool usage limits, so final installation evidence was checked
by the lead. No independent final installation audit pass is claimed.
Physical checks remain pending in MANUAL_TESTS.md. Nothing pushed.
