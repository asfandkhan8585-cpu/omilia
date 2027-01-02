# Omilia instruction manual

Omilia is local, private dictation for Windows 10/11 x64. The app uses TinyASR
and downloads only the languages you choose. The installer does not contain
speech models.

## Setup

1. Install the application from its trusted official release or build from
   source using [BUILD.md](BUILD.md). Verify the source of an unsigned build
   before running it; do not disable Windows security protections.
2. Open Omilia. Grant microphone access if Windows asks.
3. Select the languages you actually dictate in. Press Download for the
   selected packs. Some languages share a pack: Urdu, Hindi and Marathi use
   one file, so there is only one such download. Silero VAD is shared by all.
4. Wait for verification, then continue. If a transfer stops, select Retry;
   the app can resume a partial transfer. A partial or damaged file is not
   ready to use.
5. Review your shortcut and try a simple sentence in a blank document.

Once the packs are installed, internet access is not needed for recognition
or cleanup. Use Settings to install more languages. An app update may be
checked separately if updates are enabled.

## Dictate

The default Windows shortcut is Ctrl+Space. In General, choose Hold (speak
while holding, release to finish), Toggle (press once to start/again to stop)
or Hold-or-Toggle if you want both. Escape cancels without inserting text.

In General, select the dictation language. TinyASR uses one language per
recording; it does not promise mixed-language or Roman Urdu recognition.
For manual language selection, Live overlay can preview changing text while
you speak. Auto detection is optional: select at least two distinct supported
spoken languages and download TinyLID in settings. Auto picks one language and
may wait until release. If confident detection is not possible, it uses an
installed configured fallback rather than downloading another model silently.
Only final text is pasted, never provisional overlay text.

Choose Raw to insert the original recognition result, or Clean for local,
conservative disfluency removal, explicit corrections and list formatting.
Clean is not a translation or a writing assistant and preserves the original
on failure. The optional local LLM is not enabled in this candidate: see
[cleanup evaluation](docs/TINYASR_CLEANUP.md).

## Manage packs and Settings

Open Models, select or deselect languages, download missing packs and Apply
Languages. To remove a shared pack, first deselect all languages that depend
on it and apply a different active selection. Then delete the now-unused pack.
Choose a manual language before removing optional TinyLID. Finish the current
recording or history job before changing languages or deleting packs.

Old model files from previous builds are left untouched in shared or custom
storage. Current supported languages and known coverage losses are documented
in [migration notes](docs/TINYASR_MIGRATION.md).

General also lets you select your microphone, input channel, recording
activation and feedback sounds. Advanced controls the overlay, paste method,
clipboard and history retention. Use About for version, interface language,
appearance and app data/log locations.

## Text insertion and clipboard

For ordinary Windows editors, choose Clipboard (Ctrl+V). Alternatives include
Ctrl+Shift+V, Shift+Insert, Direct typing, and None (use history or copy the
result yourself). Leave Auto Submit off when you want to review what gets
inserted; enabling Enter or Ctrl+Enter can send a message in the active app.
Clipboard Handling can restore prior clipboard content or leave the transcript
available to paste manually. Test in a disposable Notepad document before
using a new setting in important work.

## History and troubleshooting

History retains previous transcripts and their recordings subject to your
retention settings. Copy, save, delete, or re-transcribe an entry. History can
also transcribe an existing supported audio/video file. The tray's Copy Last
Transcript retrieves the last result. Minimize to keep dictation active;
closing the main window or tray Quit releases the app and background workers.

If nothing happens, check microphone permissions, mute state, device selection
and conflicting global shortcuts. If the audio stops unexpectedly, inspect the
recording warning and input device before starting again. If the text does not
appear, try Notepad and the default paste method. For model failure, use Settings
to verify/retry the relevant pack; do not rely on a partially installed file.
Use About to locate app logs and include a minimal non-private reproduction when
reporting an issue. See [QA protocol](docs/TINYASR_QA.md) for actual verification
status; source and browser fixture tests do not prove physical Windows audio
capture or paste behavior.
