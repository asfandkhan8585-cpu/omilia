# Review process

Long dictation continuity (2026-11-16): independent read-only reviewer confirmed
the sealed-overlap terminal transition and reviewed the final recovery design.
No remaining must-fix findings: recovery is sticky, trusted final prefix is
separate from standalone preview text, stale replies are rejected before offset
arithmetic, and release skips redundant preview requests. Independent tester:
same5 extracted-core regressions fail baseline/pass fix; compiled6-regression
run passes in0.22s, including captured-tail/full-recovery routing. Lead30 targeted
and449 full Rust tests pass, with17 Node/3fixtures/fmt/Clippy/lint/TypeScript.
The >5min preview test does not prove final recovery beyond the existing audio
cap; driver/hotkey/physical speech remains pending. CLI review attempted exit1
(codex unavailable). Build/real-model/install evidence: PROGRESS.md.

Opening-audio update (2026-11-15): reviewer/tester identified and lead corrected
macOS permission/headset lifecycle, caller-side replay panic containment and
cleanup when a guarded native start succeeds but replay fails. Final independent
review: no remaining must-fix findings; source/recorder API reviewed, not hardware.
Independent tester directly ran the compiled suite harness's warm-capture filter:
8passed/0failed in0.14s (early-audio-tester.txt). Lead final full feature gate:
443Rust/0failed/18ignored,17Node/3fixtures, fmt/Clippy-Dwarnings/lint/TypeScript.
No fake-recorder stop/resampler/rearm integration or physical Alt/mic/paste pass
is inferred. CLI review attempted exit1 (codex unavailable). Build/install status
and physical limits remain separate in PROGRESS.md.

Instant Alt configuration update,2026-11-15: no application code/binary changes.
Reviewer: No findings; verified one-boolean parity, installed hash and existing
AlwaysOn startup/reuse path with true first-audio readiness. Tester: no must-fix
probe issues; existing recorder0.1.0/checksum matches, count-only sink retains
no audio, require positive counts/zero drops for timings. Probe check/build pass;
run denied microphone access before capture, so no performance numbers or
physical Alt/UI/paste pass claimed. No OS privacy changes. Previous Qwen test
counts remain historical. CLI review attempted exit1(codex unavailable).

Qwen release-only update,2026-11-15: independent reviewer caught that the live
recovery cap would reject every Qwen take over5min. Lead reused full unfiltered
primary batch capture for Qwen and added a cold/loading header-based capture
choice. Follow-up review caught stale loaded metadata during model switches;
lead now reads stable loaded metadata under the loading mutex or probes the
selected file. Final reviewer: no remaining must-fix findings for stable-selected
dictation; arbitrary simultaneous switch/start remains an existing edge case.
Independent tester:7policy+15sink tests PASS, including4,816,005 retained samples.
Full feature suite PASS435Rust/17Node/3fixtures. Real paced Qwen5/30s has0partials,
0/69errors and exactbatch text; Whisper5s retains3partials/0errors. Default-copy
gate was blocked by running-app DLL locks; reviewer accepted local-only
TAURI_CONFIG bundle.resources=[] retry after12DLL/18resource SHA256 parity.
No installer validation claimed. CLI review attempt exit1(codex unavailable).
Optional final evidence-audit follow-up failed on tool usage limit; lead verified
candidate/installed hashes and launcher check. No independent install-audit pass.

Recording-start update,2026-11-15: independent read-only reviewer found that
moving show-overlay after capture could erase a valid early partial. Lead kept
the overlay reset queued before capture and moved only tray snapshot work after
capture. Startup timing log is again recorded before tray work. Re-review:
No findings. Reviewed production diff, overlay frontend/backend ordering,
backend swaps, raw feed/recovery cap and every CaptureSink caller; no hardware
or test pass inferred from that review. `where.exe codex` returned exit1 with
no executable found in this session; external CLI review is unavailable. The
actual CLI attempt also returned exit1 (command not recognized); raw log:
recording-start-cli-review.txt. Tester ran14sink/3latency
tests; full feature gate passed428Rust/17Node/3fixtures.


Offline cleanup/Backtrack,2026-11-15: independent reviewer identified marker
sentence-boundary, compound-value, punctuation, mixed-case and structured-data
risks. Lead/tester fixed each and added negative regressions. Final read-only
re-review: no remaining must-fix code findings. Suggested toggle wording now
explicitly says retaining fillers/spoken corrections when disabled. Tester
ran11 cleanup and23 manager tests; lead's full gate passes425 Rust/17 Node and
fixture checks. Runtime benchmark evidence is separate from rule-test accuracy.
Existing external CLI-review/profile-boundary deviation remains; no outside
profile was read and no external CLI review pass is claimed.

M2 production review, 2026-11-08: independent read-only reviewer found no functional findings in the six-method interface, first-buffer ownership, batch entry-point routing, partial-before-finish ordering or cancellation on Result errors. Test source also covers these properties. Reviewer did not build/run tests. Lead corrected the stale PROGRESS.md checkpoint to reflect M1 commit `bb88474f` and current M2 branch. Validation results follow in PROGRESS.md once commands complete. CLI review remains outstanding under the recorded user-directed continuation.

M1, 2026-11-08: independent tester added three regressions and ran cargo check plus the five targeted latency tests (all pass). Lead ran final complete checks: 337 Rust tests pass, 18 ignored; frontend lint/typecheck, five evaluator tests and all fixture checks pass. Independent read-only reviewer initially found disabled/failed reliable paste falsely counted as injection and an out-of-order UI refresh; lead fixed both. Re-review found no remaining functional issue. Generator-introduced trailing whitespace was removed by changing a generator-visible comment and regenerating bindings; final `git diff --check` exits 0. No hardware validation is claimed. Mandatory CLI review remains blocked after default home discovery, explicit existing home and isolated writable profile attempts; final error is `workspace routing discovery failed` / `Review was interrupted`, exit 1. At that historical checkpoint M1 was uncommitted; the later user-directed continuation committed it as `bb88474f`. Logs/tails and resume action are in PROGRESS.md.

Before committing a green milestone, run the tester and read-only reviewer roles in separate Codex sessions, then `codex review --uncommitted`. The lead fixes confirmed findings and reruns affected checks. Record outputs and outstanding manual checks in PROGRESS.md.

Initial read-only reviewer ran during bootstrap. These are inherited findings, not new regressions:

| Severity | Finding                                                                       | Source                                                                                                     |
| -------- | ----------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| High     | VAD filters live input and retained fallback samples                          | `src-tauri/src/actions.rs:535`, `src-tauri/src/audio_toolkit/audio/sink.rs:194`                            |
| High     | Finalization waits with blocking recv and no timeout                          | `src-tauri/src/managers/transcription.rs:917`                                                              |
| High     | A stream error can propagate before batch fallback                            | `src-tauri/src/managers/transcription.rs:973`, `src-tauri/src/managers/transcription/live.rs:252`          |
| Medium   | Stream transport is unbounded, locks and clones frames on the delivery thread | `src-tauri/src/managers/transcription.rs:155`, `src-tauri/src/managers/transcription.rs:182`               |
| Medium   | Fallback Vec has no local five minute cap                                     | `src-tauri/src/audio_toolkit/audio/sink.rs:166`                                                            |
| Medium   | Live batch chunking must not count as true streaming                          | `src-tauri/src/managers/transcription/policy.rs:51`, `src-tauri/src/managers/transcription/chunked.rs:144` |

Reviewer commands: Get-Content AGENTS.md and docs/MASTER_PROMPT.md; git diff --stat; targeted rg -n; numbered source reads of the cited modules. No edits, tests or network requests.

Bootstrap diff review also found three documentation issues: a missing empty-success typecheck log, incorrect Cargo dependency line citations, and a blank published-version evidence line. Lead saved explicit lint/typecheck/fmt exit statuses and corrected the citations; reviewer rechecked those exact fixes and found them sufficient. `git diff --name-only -- src src-tauri` was empty. Reviewer syntax checks passed for PowerShell scripts (Parser), `bash -n scripts/check.sh`, and `node --check tools/verify-fixtures.mjs`. These do not establish native build success.

After baseline build/inference succeeded, the lead repaired exact inherited Clippy gate failures. A separate read-only review found no behavioral findings in the mechanical Rust edits and no findings in the fixture evaluator/test. It found shifted lib.rs citations after moving a test module; those citations were corrected. Reviewer used targeted git diff/status/stat/numstat, Get-Content and rg; it did not run tests, make edits or use the network.

Pre-commit CLI command verified against the installed `codex review --help` and [official CLI reference](https://learn.chatgpt.com/docs/developer-commands?surface=cli#codex-review): `codex review --uncommitted`. Installed CLI: 0.166.0-alpha.6, authenticated using ChatGPT. CLI review outcome is recorded in PROGRESS.md only after it runs.

First CLI review completed (exit 0) and found P2: transcript hashes used CRLF and would fail on Unix checkout. Lead changed generator output to UTF-8/LF, pinned fixture text/binary attributes, normalized the existing reference files and refreshed their SHA256 values. All three fixtures then passed byte/hash verification. Raw review log: local `docs/evidence/m0-codex-review.txt`. Follow-up review and final check status are recorded in PROGRESS.md.

Final CLI review completed with exit 0: no actionable regressions found in Rust cleanup, check scripts or fixture tooling. It ran the five evaluator tests and all three fixture integrity checks successfully; native/hardware checks were not rerun by that reviewer. Tester separately reran the complete script after the LF fix: exit 0, Rust 332 passed / 18 ignored, Node 5 passed, frontend checks and fixtures passed. Raw final review: local `docs/evidence/m0-codex-review-final.txt`; persistent evidence summary/tails: PROGRESS.md.
