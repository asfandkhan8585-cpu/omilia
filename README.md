# Omilia

Omilia is free, private voice dictation for Windows. Hold a shortcut, speak, let
go, and your words are typed into whatever app you're using. Speech recognition
runs entirely on your computer: no account, no cloud, no audio leaves your PC.

## Download

Get the latest installer from the
[Releases page](https://github.com/asfandkhan8585-cpu/omilia/releases/latest)
(`Omilia_x.y.z_x64-setup.exe`) and run it. Omilia updates itself when a new
version is released.

The installer isn't signed with a paid certificate yet, so Windows may show
"Windows protected your PC". Click **More info → Run anyway** to continue.

Omilia currently supports **Windows 10/11 (64-bit)** only. Mac and Linux are
planned.

## Using Omilia

- **Hold to talk:** hold the shortcut (Ctrl + Space by default), speak, and
  release. The text is pasted where your cursor is.
- **Hands-free:** tap the shortcut once, or double-tap it, to keep recording
  without holding the key; press it again to finish.
- **Live preview:** while you speak, a small overlay at the top of the screen
  shows your words as they're recognized. Only the final text is pasted.
- **Cancel:** press Escape to stop without pasting anything.
- If your microphone goes silent partway through a recording, Omilia still
  pastes what it heard and warns you that words may be missing.

Change the shortcut, microphone, overlay position, theme and more in
**Settings**. Minimizing the window keeps dictation running; **Close** or the
tray's **Quit** exits Omilia completely.

## Speech models

On first launch, setup helps you download a speech model. The recommended
model is **Parakeet V3**, which is fast and understands 25 European languages.
More models (Whisper, Qwen3-ASR, Canary and others) are available under
**Models**, each rated for accuracy and speed in your languages. You only need
one.

Optional AI text clean-up can use an API key from a provider you choose; plain
dictation never needs one.

## Build from source

See [BUILD.md](BUILD.md) for prerequisites. With Rust, Bun, CMake and a C++
toolchain installed:

```sh
bun install --frozen-lockfile
bun run tauri dev
```

Run the full checks before sending a change:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1 -SherpaStreaming
```

Contributions are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Command line

```sh
omilia --toggle-transcription
omilia --cancel
omilia --start-hidden
omilia --no-tray
omilia --help
```

Set `OMILIA_DISABLE_UPDATER=1` to turn off update checks without changing your
saved settings.

## Troubleshooting

- **Nothing happens when I press the shortcut:** another app may already use
  that key combination. Pick a different shortcut in **Settings**.
- **Text doesn't appear in the app:** click into the text field first, then
  dictate. Some apps block pasting; try **Settings → Advanced → Paste Method**.
- **Words go missing in long recordings:** if Omilia warns that the microphone
  went silent, turn off Windows audio enhancements for your microphone
  (**Sound settings → your microphone → Audio enhancements: Off**).
- **Something else:** [open an issue](https://github.com/asfandkhan8585-cpu/omilia/issues)
  and attach `omilia.log` from
  `%LOCALAPPDATA%\io.github.asfandkhan8585-cpu.omilia\logs`.

## License

Omilia is open source under the [MIT license](LICENSE). It is built on an
MIT-licensed open-source dictation app by [CJ Pais](https://github.com/cjpais);
the required copyright notices are kept in [LICENSE](LICENSE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
