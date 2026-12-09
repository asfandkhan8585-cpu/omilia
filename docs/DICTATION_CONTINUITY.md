# Long dictation continuity

The local log reproduces the reported symptom during a roughly50-second take.
At old-name.log:1527, an incremental snapshot has received527360 samples, then sets
`aligned=false, failed=true` after a sealed window cannot match the previous
text overlap. No later live decode is requested. The microphone nevertheless
continues until Alt release, returning796267 samples at line1536. Counters are
saved in `evidence/continuity-log-evidence.json`; no private transcript is copied.

The state machine treated a failed text join as a terminal failure. The change
in `src-tauri/src/managers/transcription/incremental.rs:97` separates uncertain
text continuity from terminal engine errors. It freezes the last trusted prefix,
then keeps producing standalone, tentative previews from subsequent bounded
windows. It never guesses a join or treats these later previews as a complete
final result (`incremental.rs:246`). The existing complete raw-audio batch
recovery remains responsible for final text at release. Once recovery is required,
release skips additional preview requests rather than decoding that backlog twice
(`incremental.rs:110`). A recovery may therefore show only the latest speech
window before the complete final text is ready.

If preview inference accumulates more than64 seconds of pending audio, it now
retains the newest24-second window and enters the same recovery mode. This
resynchronization concerns the preview buffer; the recorder's separate recovery
samples are unchanged. Requests carry their starting audio offset, so an old
in-flight reply is rejected before subtraction or slicing against rebased audio
(`incremental.rs:153`). Diagnostics now include `recovery_required` without any
recognized text.

No capture, hotkey, readiness, opening-audio buffer, native streaming, Qwen
release-only policy, batch defaults, cleanup, user settings or dependencies were
changed. Normal successful window joins keep their existing behavior. Explicit
cancellation still cancels instead of becoming a recovered transcript.

Independent extracted-core regression results: the same five tests fail against
the prior HEAD and pass against the fix. The tester independently reran all six
compiled regressions, including CaptureSink retention of the post-failure tail
and complete release-time recovery:6 passed/0 failed. Lead targeted incremental
tests:30 passed. The full feature gate passes449 Rust tests (18 ignored),17 Node
tests,3 fixture integrity checks, Rust formatting, Clippy with warnings denied,
frontend lint and TypeScript. Exact build/fixture/install outcomes and output
tails belong in PROGRESS.md and `evidence/continuity-*`.

Limits: preserving later previews is not a guarantee of real-time inference on
every machine. An unsealed uncertain join can still wait for a larger window
before it can be resolved. Terminal model/driver failures still use the existing
recovery ladder. A successful recovery uses complete audio up to the existing
five-minute live recovery cap; beyond it, the full final tail is not guaranteed
after continuity fails. The >5-minute unit test proves bounded preview progress,
not unlimited complete final recovery. Qwen's separate full primary batch buffer
is unaffected. Physical microphone/Alt/xrun/readiness/paste verification remains
pending. No driver failure, absent audio or hardware timing guarantee is inferred
from synthetic state/PCM fixtures.

Final real-model nonregression check: a serial synthetic60s Parakeet v3 batch/
incremental pair on each build has0/121 batch errors and1/121 live errors. Both
live runs have38 partials, same normalized words and final8 words, no fallback,
and stream_mode=false. Live punctuation differs. First partial before/after:
1324.49/1345.22ms; tail2773.38/1485.26ms. One pair is not a general speed claim;
this normal fixture does not exercise the forced join failure. The unit tests
cover that failure explicitly. See continuity-fixture-summary.json.

Embedded-UI candidate build/install verified: primary SHA256
328396608f9f0d877386448a296f894256c4b3e2b2e8472be6d54c5c3bc49961.
Old primary backed up; settings byte hash unchanged; Omilia metadata/help and
launcher preflight passed. No app UI or physical microphone/paste test. Exact
installation evidence: continuity-installation.json.
