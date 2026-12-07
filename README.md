# Omilia

Omilia is a local desktop dictation application built with Tauri, Rust and React.
Press your recording shortcut, speak, and release to insert the final text into
the focused application. Speech recognition runs locally with an installed model.

## Start this Windows copy

Double-click **Start Omilia.cmd**. It checks and opens the complete desktop app at
`target/debug/omilia.exe`, using your saved model and preferences. A public Omilia
installer/update channel has not been published in this workspace. Downloading
an upstream product does not install this Omilia build.

See the [instruction manual](instruction%20manual.md) for installation, model
selection, microphone setup, shortcuts and everyday operation. Existing portable
settings, history, recordings and model caches stay under `target/debug/Data`.

## Dictation behavior

- The saved shortcut controls recording. This installation uses Alt and keeps
  its existing Always-On Microphone preference enabled for a warm start.
- Qwen3-ASR records while the shortcut is held and starts normal batch
  transcription after release. It intentionally has no live partial text.
- Other models retain their existing live path. Native streaming models keep a
  persistent stream; other supported models use overlapping preview windows.
  Release finalizes and pastes once. Previews are never pasted into your app.
- Complete captured audio supports recovery after a preview failure. Live
  recovery retains the existing five-minute cap; it is not unlimited recovery.
- Optional offline final-text cleanup removes fillers and clear spoken
  corrections. Uncertain or slow cleanup keeps the original text.

The overlay uses a themed translucent glass material with accessible solid and
reduced-motion fallbacks. Minimize the main window to keep dictating. **Close**
and tray **Quit** exit the app, including its microphone and model worker.

## Models and data

Choose an installed model under **Models**; you do not need every available
model. Canonical provider/repository IDs are preserved so existing downloads,
checksums and selections keep working. Model catalogs and third-party package
names are external identifiers, not Omilia product branding.

This rename preserves the existing OS application identity and reads older
portable markers, keyboard preferences, appearance/onboarding keys and launch
overrides. It does not reset your profile or redownload models. New application
logs use `omilia.log`; historical log files remain available.

API keys are for optional text post-processing, not a configured cloud speech
provider. Local dictation does not require an API key.

## Build and check

See [BUILD.md](BUILD.md) for prerequisites and platform notes. With Rust, Bun,
CMake, a C++ toolchain and the platform libraries installed:

```sh
bun install --frozen-lockfile
bun run tauri dev
```

Build an installer with `bun run tauri build` after configuring your own signing
and release settings. The current local launcher uses an embedded-UI development
executable. Frontend-only `bun run dev` is a preview, not the complete app.

Run the existing full checks:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/check.ps1 -SherpaStreaming
```

On Unix use `bash scripts/check.sh`. Include the Sherpa feature on supported
Windows x64 builds. Checks cover formatting, Clippy, Rust tests, lint,
TypeScript, evaluator tests and fixture integrity. Catalog/translation checks:

```sh
bun run check:translations
bun run check:catalog
bun run check:model-languages
```

The [current checkpoint](docs/PROGRESS.md) contains actual test/build evidence
and remaining manual checks. Synthetic fixtures and browser previews do not
prove real microphone accuracy, physical shortcut timing, native desktop blur
or successful paste into a focused external application.

## Command line and troubleshooting

```sh
omilia --help
omilia --toggle-transcription
omilia --cancel
omilia --start-hidden
omilia --no-tray
```

Use **Settings > Debug** for diagnostic options and **About** to locate app data
and logs. `OMILIA_DISABLE_UPDATER=1` disables update checks without changing your
saved preference; this build also disables checks when no Omilia feed exists.
Legacy launch-variable names remain accepted, with explicit Omilia values taking
precedence. See the manual and [build guide](BUILD.md) for platform limitations.

## Attribution and license

Omilia derives from [Handy](https://github.com/cjpais/Handy), copyright CJ Pais,
under the MIT license. Required upstream and dependency notices are retained in
[LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). External
dependency/model names, compatibility identifiers and historical evidence retain
their real spelling; they are not silently relabeled as original Omilia work.
