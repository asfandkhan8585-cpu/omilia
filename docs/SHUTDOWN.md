# Shutdown and resource release

User request, 2026-11-16: verify that closing Omilia leaves no models or
background sessions consuming RAM/CPU; change only if necessary.

The previous main-window CloseRequested handler prevented close and hid the
window. The application stayed alive in the tray, including the enabled warm
microphone and any loaded recognition model. A change was necessary for the
requested close behavior.

The main window now calls the same `app.exit(0)` path as tray Quit
(`src-tauri/src/lib.rs:1194`, tray Quit at line338). Secondary window events
do not quit Omilia. Minimize the main window to keep dictation available.
No preferences, inference routing, dependencies or model files changed.

The existing worker cleanup needs no change. A dedicated reader calls
`libc::_exit` when its parent stdin closes, even during hung native inference
(`src-tauri/src/engine_supervisor/worker.rs:167`). Ending the processes releases
their models, microphone handles, threads and allocated memory through the OS.
Waiting synchronously for model unload during exit could block behind a hung
native call and is deliberately avoided.

Verification in this session:

- `cargo check --offline --features sherpa-streaming`: passed, 24.58s.
- `scripts/check.ps1 -SherpaStreaming`, offline: passed 449 Rust tests,
  18 ignored; 17 Node evaluator tests; 3 fixture integrity checks; fmt,
  Clippy with denied warnings, lint and TypeScript.
- Existing ignored `hung_worker_exits_when_stdin_closes`: passed against the
  baseline worker, exit code 0 in 21.0413ms after stdin closed. No Omilia/the upstream app
  process remained. This establishes the existing worker mechanism.
- Independent read-only reviewer: No findings in the source/manual change.
- Embedded-UI primary executable rebuilt and installed successfully in 1m00s;
  verified backup of the previous executable retained. Launcher preflight,
  metadata and CLI help passed. Settings hash stayed identical.
- Repeated the hung-worker test against the installed executable: passed,
  exit code 0 in 21.1313ms. Final Omilia/the upstream app process count: zero.
- Desktop automation could not expose a targetable Omilia main window. An
  explicit managed launch exposed only its single-instance message window.
  That test process was stopped after verifying its exact executable path.
  Actual clicking Close in the user's desktop remains unverified.

Build/install status and final executable/setting hashes are recorded in
`docs/evidence/shutdown-verification.json` and the current PROGRESS checkpoint.
Raw local logs: shutdown-cargo-check.txt, shutdown-suite.txt,
shutdown-worker-eof.txt and shutdown-build.txt under docs/evidence/.
