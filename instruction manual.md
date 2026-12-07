# Omilia instruction manual

This guide explains how to open Omilia, complete setup, dictate into other
applications, change settings and solve common problems. Menu names below use
the English interface.

The startup speech guard now requires sustained speech evidence, which helps
reject brief clicks or noise before dictation. Preview errors can recover while
recording continues. If the recorder detects a real microphone failure, Omilia
shows the existing recording error; release to retain audio captured before the
failure, then check the input device before starting again.

During pauses, live previews now wait for new speech instead of repeatedly
decoding silence. An entirely speech-free recording returns no text. The guard
uses the existing selected local voice detector; raw recording and Qwen's
release-only behavior remain unchanged. If quiet words are missed, verify your
microphone position/input level and include a short spoken example when
reporting it. Physical microphone verification of this fix remains pending.

The current design uses blue accents and a blue **O** on a white background.
If you see the old pink hand icon, close that older build and open this copy
using **Start Omilia.cmd**. The About page has no donation control.

## 1. Download and open Omilia

### If Omilia is already on this computer

Your current Omilia folder is:

`C:\Users\User\PycharmProjects\omilia\app`

1. Open that folder in File Explorer.
2. Double-click **Start Omilia.cmd**.
3. Wait for the startup checks and the Omilia window to open.
4. If a message says Omilia is already running, use its icon in the Windows
   system tray beside the clock. Check the hidden-icons arrow if necessary.
   Choose **Settings** to return to its window.

If **Start Hidden** is enabled, a successful launch can leave the settings
window hidden. Open it from the tray icon in the same way.

Use **Start Omilia.cmd** for this copy. It uses the speech model selected in
**Models**, without silently replacing it with another recognizer. The application
executable is `target\debug\omilia.exe`.

### If you are receiving Omilia for the first time

There is currently no published Omilia installer link for this copy. If you have
not received the application folder, obtain it from the person providing Omilia.
You do not need to download the application again if the folder above is present.

If you receive a portable ZIP:

1. Download the complete ZIP.
2. Extract it before starting the application; do not run it from inside the ZIP.
3. Keep the supplied executable, launcher, resources and data folders together.
4. Open the extracted folder and use the supplied Omilia launcher.
5. Complete the setup steps below.

An application download and a speech-model download are separate. Install or
open Omilia first; choose and download a speech model during setup if needed.

## 2. Complete first setup

### Choose your languages

1. On the welcome screen, choose the language or languages you speak.
2. Use the search field if a language is not immediately visible.
3. Add another language only if you intend to dictate in it.
4. Use the interface-language menu if you want menus in another language.
5. Click **Continue**.

Choose languages supported by the speech model you select. Choosing a different
menu language changes the interface, not the speech model's language coverage.

### Allow microphone access

1. Follow the permission instructions shown by Omilia.
2. If Windows blocks access, open Windows Settings and find **Microphone privacy
   settings**.
3. Allow microphone access and access for desktop applications.
4. Return to Omilia and continue.

If the permission screen is skipped, continue to model selection. A microphone
must also be connected, enabled and unmuted.

### Choose one speech model

A speech model turns recorded audio into text. The model cards are alternatives:
you do **not** need to download every model displayed.

1. Compare the choices shown for your selected language.
2. Start with the app's recommended choice if you are unsure.
3. Click the card for the model you want.
4. Click its **Download** button, or **Continue** if it is already available.
5. Keep the app open while downloading and checking the files.
6. Wait for the ready status before trying dictation.

Use **Show all models** if you want to browse more choices. Compare the displayed
download size, language support, speed and accuracy information. These are
guides; performance on your computer can differ.

An installed model does not need downloading again. This copy includes a small
local recovery model; if it appears as ready, you can select it. Extra models
can be downloaded later from **Models**.

### Practise and finish

1. Follow the on-screen shortcut demonstration.
2. Try the practice area and check whether it hears your sentence.
3. If the wrong microphone is selected, change it in the practice screen.
4. Wait if the model is still downloading or loading.
5. Review the final setup panel, including your shortcut and selected model.
6. Choose whether you want Omilia to start when you log in, then click **Done**.

## 3. Find your way around the window

Open settings from the tray whenever the main window is hidden.

| Section | What you use it for |
| --- | --- |
| **General** | Recording and cancel shortcuts, activation mode, spoken languages, selected-model settings and microphone/sound controls. |
| **Models** | Find, download, select or remove speech models. |
| **History** | Read and copy earlier transcripts, save entries, retry recognition or transcribe an existing media file. |
| **Advanced** | Overlay, insertion and clipboard behavior, startup options, text cleanup and history retention. |
| **About** | Version information, interface language, appearance and data/log locations. |
| **Post Process** | Optional text processing, visible when that feature is enabled. |
| **Debug** | Diagnostic tools, visible when debug mode is enabled. |

Most settings save when you change them. Wait for an updating indicator to finish
before testing a change. Where a reset-arrow button is shown, it restores that
individual setting to its default.

## 4. Set up your microphone

1. Open **General**.
2. Find the **Sound** group and open **Microphone**.
3. Choose the actual microphone you want to use, such as your headset.
4. If you choose the default device, Omilia follows the system's default input.
5. Check the physical mute switch and the Windows input level.
6. Make a short dictation to confirm you selected the correct device.

For an audio interface with multiple inputs, use **Input Channel** to choose the
channel carrying your microphone. **Average all channels** combines the inputs.

**Audio Feedback** controls the start/stop sounds. **Output Device** and **Volume**
control where and how loudly those sounds play; they do not choose the recording
microphone.

After plugging in a different microphone, reopen the Microphone list to refresh
it and select the new device.

If the first recording waits for your device to start, press **Ctrl+Shift+D**
in the Omilia window to reveal **Debug**, then enable **Always-On Microphone**.
This keeps the microphone active between recordings for a faster response.
This installation now has it enabled at your request (2026-11-15): the device
opens when Omilia starts, removing the repeated device-open wait on Alt press.
The operating system can show microphone use while Omilia is idle because the
device stays open. The shortcut still controls dictation. Qwen3-ASR continues
to record while held and transcribe after release; other models keep live text.
Leave it off if you prefer opening the device on demand. Recording readiness
still waits for actual input samples; device and model speed can vary.

The opening-audio update also keeps up to one second of recent microphone audio
in memory while the Windows microphone is open. Starting dictation includes a
short150ms lead-in around the keypress so setup/model startup does not clip the
first sounds. Idle audio is overwritten; it is not transcribed or saved. Stop
and cancel clear the active take. This needs a working, already-open microphone;
it cannot recover speech from before the device itself became available.

During longer dictation, an uncertain text-window boundary no longer disables
later live previews. Omilia can show the latest speech window while keeping
the captured recording for a recovery transcription when you release the key.
That recovery can take longer to finish. The existing five-minute recovery-audio
limit for live models still applies; Qwen keeps its separate full batch capture.

## 5. Choose your recording shortcut and activation mode

### Change the shortcut

1. Open **General**.
2. Find **Transcribe Shortcut**.
3. Click the displayed key combination.
4. When it asks for keys, press your preferred combination and release the keys.
5. Check that the new combination is displayed.
6. Try it in a disposable document.

The Windows default is **Ctrl+Space**, but your saved shortcut may differ.
Choose another combination if another application already uses it.

To abandon shortcut editing, click elsewhere. **Escape** is a possible shortcut
key and can be recorded as a binding, so do not assume it cancels this editor.

You can also change **Cancel Shortcut** in General. Its default is **Escape**.

### Choose when recording starts and stops

In **General > Shortcut Behavior**, choose one of these options:

| Activation mode | How to use it |
| --- | --- |
| **Hold** | Push-to-talk: hold the shortcut while speaking. Release it to stop and insert the result. |
| **Toggle** | Press the shortcut once to start. Press it again when you finish. |
| **Auto** | Hold it for push-to-talk, or tap it to start a hands-free recording and tap it again to stop. |

Check the selected mode before dictating. Releasing the keys does not stop a
recording that you started by toggling.

## 6. Make your first dictation

For a simple first trial, choose **General > Shortcut Behavior > Hold**.

1. Open **Advanced** and set **Overlay** to **Live**.
2. Set **Paste Method** to **Clipboard (Ctrl+V)**.
3. Set **Auto Submit** to **Off** so you can review the result.
4. Open a blank Notepad document.
5. Click in the document so its text cursor is visible.
6. Hold your transcribe shortcut.
7. Say: "Please save the document before closing the window."
8. Release the shortcut.
9. Wait for the final text to appear at the cursor.
10. Read it and make any corrections in Notepad.

The Live overlay is a preview of what Omilia is recognizing. Its wording can
change as more speech arrives. The final result is inserted when you stop; you
do not need to copy words from the preview.

**Qwen3-ASR** records while you hold the shortcut (Alt if that is your binding).
Transcription starts after you release it. Qwen uses the normal batch decoder
with your existing settings and shows no live words while recording. It can
still load the model ahead of release. In Toggle-only mode, transcription starts
when you stop recording with the next press.

All other selected models keep processing during recording. Models with native
streaming use that support; other models use incremental audio windows. A large
model or slower computer may take longer to show a preview and finish. The app
adjusts processing to measured speed and uses the original full-recording method
if a reliable incremental result is unavailable. CPU and GPU choices still depend
on what your selected model and installed runtime support.

Seeing words in **Live** does not guarantee immediate insertion after release.
Qwen can need several seconds on CPU to transcribe the recording after release.
Models with native streaming support follow a different
processing path. Keep the target editor focused until insertion completes.

Keep the intended editor focused while dictating. Avoid clicking a different
window before the result is inserted, because that can change the destination.

### Continue writing

Place the cursor where you want the next sentence and repeat the same recording
steps. You can insert text into a document, email draft, browser text field or
chat composer that accepts text input.

For messaging, keep **Auto Submit: Off** while learning the app. Review the
inserted text and use the messaging application's Send button yourself.

### Cancel an unwanted recording

While recording or finishing, press your configured **Cancel Shortcut**, or use
the overlay's cancel control. Cancellation is intended to stop that attempt
without inserting a final result.

Cancellation does not undo text that has already been inserted. Use the target
editor's Undo command if the result is already in the document.

## 7. Adjust the overlay

Open **Advanced** and find **Overlay**.

- **Live** shows recognized words while you speak when live recognition is available.
- **Minimal** shows a compact recording indicator.
- **None** hides the recording overlay.

When the overlay is enabled, choose **Overlay Position: Top** or **Bottom** to
keep it clear of the area you are editing.

Start using **Start Omilia.cmd**, select the model in **Models**, and allow it
time to load. The selected model performs your dictation. A model with live
support, such as Parakeet Unified English, can preview words while you speak.
A model without live support can still produce the final transcript when you stop.

If you use a different spoken language or a model without live support, do not
assume words will be previewed before you stop recording.

## 8. Change or manage your speech model

### Select an installed model

1. Finish any active recording or History transcription.
2. Open **Models**.
3. Find **On this computer**.
4. Click the model you want to use.
5. Wait while it loads, then check that it is the active selection.
6. Test a short sentence before returning to your main document.

The selected model is used for dictation, not just shown on this screen. Your
installed model files are reused; selecting one does not download it again.

### Download a different model

1. Open **Models**.
2. Browse **For your languages**, or use the search/filter controls.
3. Check the model's language coverage and download size.
4. Choose **Download and use** for that model.
5. Wait for downloading, checking and loading to finish.
6. Confirm it is selected before dictating.

Internet access is needed to download missing model files. Once a local model is
installed, normal local recognition uses those files without an API key.

If a download stops, use the offered retry/download action. Do not assume a
partially downloaded file is ready. Use the row's stop control if you want to
cancel an active download.

### Remove a model you no longer use

1. Finish any active recording or transcription.
2. Open **Models** and find the installed model.
3. Use its delete control.
4. Read the confirmation, then confirm only if it is the model you want removed.
5. Select another ready model if you removed the active one.

Removing a model frees its disk space; using it again may require another
download. Model switching can be temporarily locked while History is transcribing.

## 9. Control text insertion and clipboard behavior

Open **Advanced** and find the output controls.

### Paste Method

| Choice | Behavior |
| --- | --- |
| **Clipboard (Ctrl+V)** | Copies the result temporarily and sends the usual paste shortcut. Start here for ordinary Windows editors. |
| **Clipboard (Ctrl+Shift+V)** or **Clipboard (Shift+Insert)** | Uses an alternative paste shortcut for applications that support it. |
| **Direct** | Enters text through simulated keyboard input. Try it if the destination does not accept clipboard paste. |
| **None** | Skips automatic insertion. Retrieve the result from History or from the clipboard if copying is enabled. |

If insertion fails in one application, test the same settings in Notepad first.
Then try a paste method supported by the original application.

### Clipboard Handling

- **Don't Modify Clipboard** is intended to restore the content you had copied
  before dictation after the paste completes.
- **Copy to Clipboard** leaves the recognized text copied so you can paste it
  again yourself.

To check your preference, copy a harmless word, dictate a sentence, and then
paste manually into a disposable document. Avoid copying something else while
dictation is inserting text or restoring the clipboard.

### Auto Submit

Leave **Auto Submit: Off** if you want to review text after insertion.

The other choices send a key combination such as **Enter** or **Ctrl+Enter**
after insertion. In a chat application, that combination may send the message;
in another application it may do something different. Only enable it when you
want that action in your destination application.

## 10. Use History

1. Open **History** from the sidebar.
2. Find the entry you want.
3. Expand a long entry using **Show more** when available.
4. Use the copy icon to copy its recognized text.
5. Return to your editor and paste the copied text.

The save control marks an entry as saved. Use it again to remove that saved mark.
Use the delete control to remove an entry you no longer want.

If an entry failed or needs recognition again, use **Re-transcribe** when
available. It uses the available recording; changing models first lets you try
recognition with a different selected model. Wait for the job to finish before
switching models again.

The tray's **Copy Last Transcript** command is a quick way to copy the most
recent result without browsing History.

### Transcribe an existing audio or video file

1. Open **History**.
2. Click **Transcribe File**.
3. Choose a supported audio or video file in the file picker.
4. Wait for reading and recognition to finish.
5. Open the resulting History entry and copy the text you need.

You can also drop a supported file onto the app when its file-drop prompt
appears. An unreadable file produces an error; choose another supported file
or check that the file opens correctly in a media player.

### Manage stored recordings

Under **Advanced**, use **History Limit** and **Recording Retention** to control
how much history and recording audio is kept. Read the options before changing
them. An older entry whose recording was removed may no longer be available for
re-transcription.

## 11. Improve names and text cleanup

### Add a custom word

1. Open **Advanced** and find **Custom Words**.
2. Enter a name or specialized term in **Add a word**.
3. Click **Add**, or press Enter in that field.
4. Check that it appears in the list.
5. Test it in a sentence.

Use the remove control beside an entry to remove it. Custom words help supported
recognition/correction paths; they do not guarantee every spelling. Very long
entries are not accepted.

### Intelligent Cleanup and Backtrack

Use **Advanced > Intelligent Cleanup & Backtrack** (formerly **Remove Filler
Words**) to remove hesitation words and fix punctuation spacing/casing offline.
Clear English corrections such as “Monday, no actually Tuesday” become “Tuesday.”
Live overlay previews stay unchanged; cleanup applies to the final transcript.
Turn it off to retain fillers and spoken corrections. No extra model or API key
is needed. Uncertain corrections, protected text, or slow/failed cleanup keep the
original words. Existing language-aware fillers work across models; new repair
and casing rules require English output evidence. Other languages pass through
those rules. General grammar rewriting and arbitrary phrase corrections are not
performed. See [cleanup limits and benchmarks](docs/CLEANUP.md).

**Append Trailing Space** can add a space after an inserted result, which may
help when you continue typing or dictate another sentence.

## 12. Startup, appearance and closing the app

This build now uses Omilia names for its application packages, keyboard backend,
recording filenames and new logs (`omilia.log`). Existing settings, history,
downloaded models and portable data remain compatible. You do not need to set
up the app again or download your models again after this update.

Automatic updates are unavailable until an Omilia release channel is configured.
This prevents the app from offering a different upstream application's build.
External model/provider names and required notices keep their original names;
see `THIRD_PARTY_NOTICES.md` for attribution.

The transcription overlay uses a translucent glass surface with subtle blue,
cyan and violet highlights. It follows your light/dark theme. Text stays clear
while recording and finalizing, and long words wrap within the live panel.
Supported reduced-motion, reduced-transparency and high-contrast preferences
use quieter or solid styling. Blur varies by platform; translucency does not
require native desktop blur.

- In **Advanced**, enable **Launch on Startup** if you want the app to start at
  login. Ordinary startup uses your saved model selection.
- **Start Hidden** controls whether the app opens with its settings window hidden.
- **Show Tray Icon** controls whether its system-tray icon is shown.
- In **About**, change the interface language or choose the appearance/theme.

Closing the main window exits Omilia completely, releasing the microphone,
loaded models and background work. **Quit** from the tray menu does the same.
The dictation shortcut stops working until you start Omilia again.
Minimize the window if you want to keep dictating with Omilia running.

Keep the portable data and model folders with this copy when moving it. Moving
only the executable can separate the application from its settings and models.

## 13. API keys and optional text processing

You do not need an API key for ordinary local dictation.

An API key in **Post Process** applies to optional processing of text after
speech recognition. It does **not** replace the local speech model or enable
cloud speech recognition in this version.

If you choose to use that optional feature, enable its setting under the
experimental options in **Advanced** to reveal the **Post Process** page, then
configure your provider and text-processing settings there. Remote processing
sends recognized text to the provider you choose. Leave it disabled for an
ordinary local dictation workflow.

## 14. Troubleshooting

### The app does not open

1. Start it using **Start Omilia.cmd**.
2. Read any message left in the startup window.
3. If it is already running, open settings from its tray icon.
4. If a file or integrity check fails, keep the message and contact the person
   maintaining your copy. Do not remove model folders to bypass the check.

### The shortcut does nothing

1. Confirm Omilia is running.
2. Check **General > Transcribe Shortcut** and the selected activation mode.
3. Try it in a blank Notepad document.
4. Change the combination if another application uses it.
5. Check that your keyboard actually sends all keys in the combination.

### The app records but does not hear me

1. Check the microphone's physical mute switch.
2. Open **General > Sound > Microphone** and choose the correct input.
3. Check Windows microphone permissions and the system's input level.
4. For an audio interface, check **Input Channel**.
5. Try a short sentence with the microphone closer to you.

### There is no text preview

1. Open **Advanced > Overlay** and select **Live**.
2. Use **Start Omilia.cmd** and select an installed model that supports live preview.
3. Allow the recognizer time to load.
4. Check that your chosen recognition setup supports live preview.
5. Read any notice shown in the app.

### The result is in History but not in my document

1. Click the intended editing field before starting the recording.
2. Check that **Paste Method** is not **None**.
3. Try **Clipboard (Ctrl+V)** in Notepad.
4. If Notepad works, try another paste method supported by the original app.
5. Copy the result from History if automatic insertion still fails.

### The text goes to the wrong place

1. Stop or cancel the recording.
2. Undo the inserted text in the unintended editor if necessary.
3. Click the intended field and confirm its cursor is visible.
4. Start a new dictation without changing windows before insertion finishes.

### Recognition is slow or inaccurate

1. Check that the model has finished loading.
2. Confirm the spoken language and microphone.
3. Reduce nearby noise and avoid speaking across the microphone.
4. Try another appropriate model using the information shown in Models.
5. Add difficult names to Custom Words when supported.
6. Correct the final text in your editor before using or sending it.

### The model download stops

1. Check the internet connection and available disk space.
2. Use the retry/download action shown for that model.
3. Wait for checking to finish after the download reaches its end.
4. Choose an already installed model if you need to dictate immediately.

### The clipboard is not what I expected

1. Check **Advanced > Clipboard Handling**.
2. Choose **Don't Modify Clipboard** to preserve earlier copied content, or
   **Copy to Clipboard** to keep the transcript copied.
3. Test the behavior with harmless text.
4. Avoid another copy action while insertion is finishing.

## 15. Everyday quick reference

1. Start **Omilia** and wait until recognition is ready.
2. Select the microphone and recording mode you intend to use.
3. Put the cursor in the destination field.
4. Use your recording shortcut and speak.
5. Stop according to the selected mode.
6. Review and correct the inserted result.
7. Use **History** if you need to retrieve it again.
8. Use **Quit** from the tray when you want to stop Omilia completely.
