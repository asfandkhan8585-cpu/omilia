# Manual verification — PENDING

Long-dictation continuity (2026-11-16), PENDING: hold Alt for60–90 seconds with
continuous speech and several pauses using the selected batch-only live-preview
model. Verify later words remain visible after text-window boundaries; release
and verify first/middle/final words in saved audio and final paste. Repeat after
idle, with immediate speech, quick release, cancel/restart, muted input and device
reconnect. Qwen still must wait for release; native-streaming models retain their
streaming path. A recovery preview may show only the latest window while the
whole captured audio is decoded at release. Do not infer full >5min recovery or
driver/xrun/hotkey success from the synthetic regression tests.

Opening-audio update (2026-11-15), PENDING: use the rebuilt desktop app with
Always-On already enabled. After startup, press Alt and immediately speak a
sentence with a soft opening word; release and check both saved audio and final
text for the first and last words. Repeat with a cold/unloaded model, a warm
model,30s idle, immediate re-press, quick release and cancellation. Cancelled
speech must not appear in the next take. Qwen must wait until release; another
installed model must retain live previews. Test reconnect, muted/denied input
and readiness; keep actual hardware outcomes separate from synthetic unit tests.

Instant Alt configuration(2026-11-15), PENDING: this installation now uses
Always-On Microphone. Reopen Omilia normally and allow startup to finish; hold
Alt and speak a disposable sentence starting immediately. Verify prompt blue
readiness, first-word retention and one final paste. Repeat after30s idle,
cancel a quick take, and reconnect the microphone. Qwen must retain release-only
ASR; another installed model must retain live partials. Recorder-only automated
timing was blocked by microphone access denial in the managed execution session;
no physical performance pass or zero-delay guarantee is inferred.

Qwen release-only change (2026-11-15), PENDING hardware verification:
with Qwen3-ASR selected, hold Alt and speak; confirm that the recording indicator
and microphone-ready cue work but no recognized words appear before release.
Release Alt; confirm a working indicator, then one final paste into the focused
disposable editor. Repeat cold/warm starts, quick release, silence, cancellation
while recording and after release, and a recording longer than five minutes.
Confirm complete saved audio and final words survive. Switch to an installed
non-Qwen model and confirm its previous live partials still appear while held.
Do not change the person's hotkey, microphone, language or accelerator settings.
Synthetic paced fixture evidence is separate from these physical checks.

Recording-start update (2026-11-15), PENDING: compare the first cold recording,
a repeat within 30 seconds, and a recording after more than 30 seconds idle.
Repeat with Always-On Microphone enabled only by the person testing, then
restore their preferred setting. Use a nonprivate sentence beginning with a
soft word immediately after key-down. Record first_audio from the latency
report and verify that the first word, final soft word and single paste survive.
Test a quick tap, cancel before input arrives, muted input and device reconnect.
The new sink unit tests do not establish hardware startup or physical timing.

All-model extension (2026-11-12), still PENDING hardware verification:
repeat the dictation matrix with the selected Qwen model, another batch-only
model if installed, and a native streaming model. Test 5/30/60s speech, pauses,
continuous speech across window boundaries, repeated phrases, cancellation
during inference and cold model loading. Use the Live overlay to observe partials.
Repeat on CPU and a runtime-supported GPU without changing model/quality options.
Compare saved audio against the original file transcription and record WER,
first partial, fallback flag and physical release-to-paste latency. A slower-than-
real-time model may show fewer previews; it must preserve audio or explicitly
recover, keep the UI responsive and never paste a partial during recording.
The headless paced benchmark is a separate automated test, not this matrix.

The product is Omilia. Open the checked `target/debug/omilia.exe` build through
the launcher below; do not test an older old-name.exe accidentally. General setup
and interaction instructions are in [instruction manual.md](../instruction%20manual.md).

No hardware or focused-application checks in this document have been performed.
Synthetic fixtures do not satisfy these checks. For each run record date, commit,
Windows version, CPU/RAM, microphone/device/channel, model files/checksums,
runtime version and the latency reports. Never use private text for testing.

Double-click `Start Omilia.cmd`, or start the verified portable instance from app/ with
`powershell -NoProfile -ExecutionPolicy Bypass -File tools/start-manual-verification.ps1`.
Use `-CheckOnly` for an integrity-only preflight. Exit an already running Omilia or the upstream app
instance first; the launcher will not close it or send it control commands.
The launcher records readiness/launch requests separately and does not update
the application rows below. Normal startup uses the selected model. Select an
installed streaming model for live-overlay checks, wait for it to load, set
Paste Method to Clipboard (Ctrl+V) and Auto Submit to Off, and use a sentence such as:
"Please save the document before closing the window."

| Application                 | Focus remains in editor | Overlay updates while speaking | No partials inserted | Final inserted once | Clipboard restored | Status  |
| --------------------------- | ----------------------- | ------------------------------ | -------------------- | ------------------- | ------------------ | ------- |
| Notepad                     | pending                 | pending                        | pending              | pending             | pending            | PENDING |
| VS Code or RustRover editor | pending                 | pending                        | pending              | pending             | pending            | PENDING |
| Chrome text field           | pending                 | pending                        | pending              | pending             | pending            | PENDING |
| Slack draft composer        | pending                 | pending                        | pending              | pending             | pending            | PENDING |
| Word document               | pending                 | pending                        | pending              | pending             | pending            | PENDING |

Use an unsent draft in chat applications. Do not press Enter or send test text.
Put a known text value on the clipboard before each trial. Place the caret in an
editable field, hold the configured dictation key, and speak a sentence. Confirm
only the overlay changes while the key is held. Release the key, check one final
paste at the original caret, then paste manually elsewhere to verify clipboard
restoration. Repeat with Unicode, punctuation, empty speech and a selection.
Record applications that block paste or synthetic key events and check typing
fallback there when implemented.

## Microphone and shortcut checks

For the separate Sherpa-specific matrix, launch with `-SherpaStreaming` and
the sherpa-streaming feature build. This explicitly overrides the selected live
recognizer, retaining the selected model for recovery. Select Live overlay in
settings and wait for the logged warmed recognizer readiness. Keep automatic
submit disabled when using unsent drafts. These setup steps are not test passes.

- Grant microphone permission and verify the configured device captures actual
  speech. Test permission denied, unplugged device, device switching, silence,
  noise, headset channel selection and an occupied device. Record exact errors.
- Test key down/up, fast tap, repeated press, cancel while listening, cancel while
  finishing, new press while finishing, and shortcut collision with another app.
  Verify each session has a distinct ID and no text leaks into another session.
- Verify the overlay is always on top and never activates or moves the caret.
  The inherited overlay accepts clicks for its cancel button; click-through is
  not implemented or claimed. Test the cancel control without activating the
  overlay, plus multiple monitors and display scaling.

## Delayed paste and clipboard ownership regressions - PENDING

- Configure a visible pre-paste delay using harmless test text. Cancel while
  waiting and while another paste owns the queue. Confirm no later insertion,
  auto-submit or Typed completion appears for the cancelled session.
- Start a new dictation while an earlier paste is delayed. Verify the older job
  cannot inject into the new target or hide its overlay.
- During the delay or post-paste restore wait, copy a different harmless value.
  Confirm it is neither pasted as the old dictation nor overwritten on restore.
  Repeat by copying the same transcript text again: ownership uses sequence,
  not just text equality, on Windows.
- Test both Restore Clipboard and Copy to Clipboard, text and image snapshots,
  legacy paste and the optional reliable Windows path, with auto-submit off.
  Then test auto-submit only in an isolated non-sending editor field.
- Disable paste, then test the external-script setting with a harmless local
  fixture only if desired. An unobserved injection must not report Typed or
  invent an injection timestamp. No external script was run by the agent.

## Source-only verification - not a manual pass

Windows overlay construction sets always_on_top, focusable(false), focused(false)
in src-tauri/src/overlay.rs; native show/reposition uses SWP_NOACTIVATE. The React
stream handler replaces its snapshot; only finalized transcription reaches the
paste path. New mocked guard tests never read the OS clipboard or invoke Enigo.
Clipboard ownership checks around plugin APIs are best effort and are not an
atomic OS transaction guarantee. Every application row above remains PENDING.

## Streaming proof and failure paths

- Speak for 5, 30 and 60 seconds. Confirm chunks reach the actual streaming engine
  while recording, at least one partial precedes the last audio chunk, and normal
  sessions show `stream_mode=true`, `fallback_used=false`. Record first partial
  from speech onset (target roughly 600 ms), release-to-injection median (target
  under 300 ms), and tail spread across durations (target at most roughly 50 ms).
- Compare a 20 second paragraph with a 3 second sentence. Note focus, text loss,
  duplicate segment boundaries and any delay that grows with recording length.
- Hold the key through long silence before speaking and between sentences.
  Confirm audio is fed from key-down and endpoint resets retain prior segments.
- Force the streaming model missing and a stream failure. Verify buffered local
  batch decode and `fallback_used=true`; force batch failure too and verify last
  partial recovery and retained audio according to the implemented policy.
- Run the 200-dictation fixture soak and record process memory before/after and
  after warmup. A full day of actual app use without a crash remains PENDING until
  observed. No mocked test counts as this manual stability check.

## Release evidence

Attach real voice references and WER comparison with the agreed accuracy margin.
Save raw reports and summarize medians, worst cases, tail spread, forced-failure
results and manual matrix status in `docs/PROGRESS.md`. Any missing check remains
PENDING; do not label the v0.1 gate passed until all required evidence exists.
