# AGENTS.md

This file provides guidance to AI coding assistants working with code in this repository.

## Current TinyASR migration checkpoint

The recognition runtime is the pinned source-only TinyASR v10; the legacy
engine, model catalog and provider UI have been retired. Use the manifest's
exact installed language codes, one per session, and download the required
shared Silero VAD and optional TinyLID only after installation. Do not bundle
model files, infer pack eligibility from filenames or delete legacy user
caches. Explicit selection uses native live recognition; multiple-language
Auto determines one language from captured speech and then finalizes. Raw
preserves the ASR final, and Clean performs bounded deterministic local edits.
There is no enabled optional LLM until a measured candidate passes the
semantic safety gate. Preserve early mic audio, cancellation and exactly-once
paste. The older model-specific checkpoints below describe historical behavior;
keep their safety requirements, not their retired engine names or APIs.

See `docs/TINYASR_MIGRATION.md`, `docs/TINYASR_CLEANUP.md` and
`docs/TINYASR_QA.md` for current runtime, provenance and verification gates.

## Omilia fork rules

Startup/Granite continuation (2026-11-16): require sustained speech onset;
confirmed-utterance hysteresis may support soft speech, never initial noise.
Unscored partial frames cannot authorize ASR or silent acknowledgement.
Noncancel preview failures must permit later bounded previews with sticky raw
recovery; cancellation stays terminal. Raw mic capture stays independent.
Actual recorder-failure notices must check generation/session ownership when
queued UI work executes, using atomics without a recorder lock on the UI thread.
See docs/GRANITE_CONTINUITY.md and current PROGRESS.md.

Silence guard (2026-11-16): preserve raw capture and native streaming. Observe
new speech with the selected VAD on the transcription worker; quiet coverage
must advance without inventing text, dropping onset context or forcing recovery.
Keep buffers bounded across pauses, retain uncertain-overlap recovery, fail open
on detector errors and score partial final frames before declaring silence.
Speech-free batch skips still honor cancellation. See docs/SILENCE_GUARD.md.

Naming/cleanup request (2026-11-16): owned product/package/library names are
Omilia, `omilia-app` and `omilia_app_lib`. Keyboard adapter is `native_keys`;
launch overrides use `OMILIA_`. Pre-rename read aliases were removed 2026-12-09.
Never write the upstream project's name in docs, UI, comments or test data;
only the real external package names and download addresses keep it (user
request 2026-12-09). Keep the required MIT copyright notices (LICENSE,
THIRD_PARTY_NOTICES.md). Public release (user request 2026-12-07): OS identity is
io.github.asfandkhan8585-cpu.omilia, current version 1.0.2, updates come only from the
user's own GitHub releases (key outside the repo). Never point updates upstream.
Delete only audited unused items; preserve real native keyboard/audio plugins.

Glass overlay request (2026-11-16): transcription UI uses a translucent themed
glass material with restrained blue/cyan/violet reflections. Preserve real audio
readiness, native bounds/focus behavior and recognition routing. Keep accessible
solid/reduced-motion fallbacks and distinguish CSS blur from native desktop blur.

Shutdown request (2026-11-16): closing the main window must quit Omilia instead
of hiding it in the tray, releasing models, microphone and background work.
Keep the existing worker EOF termination; minimize to keep dictation active.
See the current shutdown checkpoint in docs/PROGRESS.md.

Long-dictation fix (2026-11-16): a failed sealed text-window join must not
permanently disable later previews. Continue bounded standalone preview windows,
keep the trusted prefix separate, and force complete captured-audio recovery at
release. Reject stale replies after backlog resync before offset arithmetic.
Keep capture, Qwen release-only, native streams, settings and existing five-minute
recovery bounds unchanged. See docs/DICTATION_CONTINUITY.md and PROGRESS.md.

Opening-audio fix (2026-11-15): Always-On remains enabled for this installation.
The open Windows/Linux microphone now keeps a bounded one-second RAM lead-in;
Alt starts with recent audio from key-down plus a150ms onset margin, then joins
live delivery atomically. No idle ASR or audio files. Preserve Qwen release-only,
other live paths, real readiness and existing user settings. macOS/headset-taking
paths retain their prior native start/stop lifecycle. See docs/OPENING_AUDIO.md.
This supersedes the earlier configuration-only/no-source-change checkpoint.

Qwen exception (user request2026-11-15): Qwen3-ASR records raw complete primary
audio and transcribes only after the stop trigger(Alt release for push-to-talk).
All other models keep existing live behavior. Preserve batch defaults and user
settings; do not re-enable Qwen incremental preview without a new user request.

Instant Alt request(2026-11-15): this installation's existing Always-On
Microphone setting is now enabled explicitly to move device opening to startup.
Do not reset it during other work. No application code or color-readiness change;
blue still follows real audio. Physical timing is unverified because the managed
probe was denied microphone access. See docs/INSTANT_ALT.md.

Read `docs/MASTER_PROMPT.md` including its autonomy override, then follow the resume protocol in section 2. Scope is local English streaming dictation v0.1. Current status and exact next action are in `docs/PROGRESS.md`.

Read PROGRESS.md's **Current checkpoint** before its historical session entries. Keep CLAUDE.md, PROGRESS.md, DECISIONS.md, CHANGELOG.md and setup instructions synchronized alongside implementation and verification. Use `scripts/check.ps1 -SherpaStreaming` on Windows x64 to include the M3 feature tests.

User-facing setup and operation guide: `instruction manual.md`. The visible
product and primary binary are Omilia / `omilia.exe`; retain required notices in LICENSE/THIRD_PARTY_NOTICES.md and profile compatibility.

Standing user instruction: "run the software" means launch the full application
with frontend and backend running and connected together. A frontend-only dev
server or mocked preview does not satisfy it. Check backend readiness and actual
desktop window visibility before claiming the software is open and working;
an isolated process, loaded DLLs or a native visibility flag alone is insufficient.

The user's master prompt and autonomy override also have an identical reference copy at `docs/MASTER_PROMPT_REFERENCE.md`. Use that copy if the primary file is missing; keep both copies synchronized when the user changes the instructions. From the outer workspace, the repository and both files are under `app/`. Resume from PROGRESS.md rather than restarting bootstrap.

- S1: One persistent recognizer stream per dictation; feed about 160 ms chunks from key-down.
- S2: Never buffer until key-up or label repeated batch decoding as streaming.
- S3: Partials are overlay-only. Never inject them into the focused application.
- S4: Key-up flushes and commits streamed text. Whole-recording decode is fallback only and sets `fallback_used=true`.
- S5: Keep a maximum five minute in-memory audio copy for fallback.
- Verify code/API claims using commands in this session and cite path:line; otherwise mark UNVERIFIED. Record exact crate/runtime/model versions and checksums. Record UNKNOWN questions and resolve autonomously when the override permits. Never claim checks passed without running them and saving their output tails.
- Make the smallest change for the current milestone. No speculative abstractions, unused code, TODO stubs, unrelated formatting, renames or refactors. Summarize each milestone diff in five lines. Document each dependency's name/version/license/purpose/replacement before adding; no GPL/AGPL.
- No unwrap/expect added outside tests. After Rust changes run `cargo check` first. Hardware callback: no allocations, locks or logging. Use bounded delivery and report drops. Preserve audio through stream, batch and last-partial fallback. Never send audio or transcript over the network.
- No edits under `.idea/` or `reference/`. Never push upstream. One branch per milestone; commit after green checks. Update `docs/PROGRESS.md`, `docs/DECISIONS.md` and `docs/CHANGELOG.md` with evidence.

Checks: from src-tauri run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`; from root run `bun run lint` and `bun x tsc --noEmit` (no typecheck package script exists). `scripts/check.ps1` / `bash scripts/check.sh` runs these and fails fast. JetBrains: use a Shell Script run configuration for this script.

Roles: `docs/agents/tester.md`, `docs/agents/reviewer.md`; review process: `docs/code_review.md`. In separate terminals use `codex exec --sandbox read-only` with the role file as its instruction, then `codex review --uncommitted` before every commit. A tester in read-only mode can run existing tests but must report required additions to the lead. Run both roles after each milestone and record results. Hardware microphone, hotkey and paste checks use `docs/MANUAL_TESTS.md` and remain pending until performed.

## Development Commands

**Prerequisites:**

- [Rust](https://rustup.rs/) (latest stable)
- [Bun](https://bun.sh/) package manager

**Core Development:**

```bash
# Install dependencies
bun install

# Run in development mode
bun run tauri dev
# If cmake error on macOS:
CMAKE_POLICY_VERSION_MINIMUM=3.5 bun run tauri dev

# Build for production
bun run tauri build

# Frontend only development
bun run dev        # Start Vite dev server
bun run build      # Build frontend (TypeScript + Vite)
bun run preview    # Preview built frontend
```

**Linting and Formatting (run before committing):**

```bash
bun run lint              # ESLint for frontend
bun run lint:fix          # ESLint with auto-fix
bun run format            # Prettier + cargo fmt
bun run format:check      # Check formatting without changes
bun run format:frontend   # Prettier only
bun run format:backend    # cargo fmt only
```

**Model Setup (Required for Development):**

```bash
mkdir -p src-tauri/resources/models
curl -L -o src-tauri/resources/models/silero-vad-v6.2-F32.gguf https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/main/silero-vad-v6.2-F32.gguf
```

For detailed platform-specific build setup, see [BUILD.md](BUILD.md).

## Architecture Overview

Omilia is a cross-platform desktop speech-to-text application built with Tauri 2.x (Rust backend + React/TypeScript frontend).

### Backend Structure (src-tauri/src/)

- `lib.rs` - Main entry point, Tauri setup, manager initialization
- `managers/` - Core business logic:
  - `audio.rs` - Audio recording and device management
  - `model.rs` - Model downloading and management
  - `transcription.rs` - Speech-to-text processing pipeline
  - `history.rs` - Transcription history storage
- `audio_toolkit/` - Low-level audio processing:
  - `audio/` - Recording sink (VAD, levels, live streaming feed), output devices, WAV I/O
  - `vad/` - Voice Activity Detection (Silero VAD)
- `commands/` - Tauri command handlers for frontend communication
- `cli.rs` - CLI argument definitions (clap derive)
- `shortcut.rs` - Global keyboard shortcut handling
- `settings.rs` - Application settings management
- `notices.rs` - Reports background errors to the user (see [Error notices](#error-notices))
- `overlay.rs` - Recording overlay window (platform-specific)
- `signal_handle.rs` - `send_transcription_input()` reusable function
- `utils.rs` - Platform detection helpers

### Frontend Structure (src/)

- `App.tsx` - Main component with onboarding flow
- `components/` - React UI components:
  - `settings/` - Settings UI
  - `model-selector/` - Model management interface
  - `onboarding/` - First-run experience
  - `overlay/` - Recording overlay UI
  - `update-checker/` - App update notifications
  - `shared/`, `ui/`, `icons/`, `footer/` - Shared components
- `hooks/useSettings.ts` - Settings state management hook
- `stores/settingsStore.ts` - Zustand store for settings
- `bindings.ts` - Auto-generated Tauri type bindings (via tauri-specta)
- `overlay/` - Recording overlay window entry point
- `lib/notices.ts` - Maps each notice code to its text
- `stores/noticeStore.ts` - The one place notices are handled: what's active and what's on screen
- `components/notices/NoticePanel.tsx` - The one place notices are drawn, as a toast or the full list
- `lib/types.ts` - Shared TypeScript type definitions

### Key Architecture Patterns

**Manager Pattern:** Core functionality organized into managers (Audio, Model, Transcription) initialized at startup and managed via Tauri state.

**Command-Event Architecture:** Frontend → Backend via Tauri commands; Backend → Frontend via events.

**Pipeline Processing:** Audio → TinyASR / Silero VAD → Raw or Clean final → Clipboard/Paste

**State Flow:** Zustand → Tauri Command → Rust State → Persistence (tauri-plugin-store)

### Technology Stack

**Core Libraries:**

- `tinyasr` - pinned native CPU-only recognition, isolated worker
- `handy-recorder` - Microphone capture: device selection, resampling to 16 kHz, failure detection
- TinyASR Silero VAD - speech detection from a shared downloaded model
- `handy-keys` - Native keyboard shortcuts, alongside the Tauri shortcut backend
- `rodio` - Audio playback for feedback sounds

### Application Flow

1. **Initialization:** App starts minimized to tray, loads settings, initializes managers
2. **Model Setup:** First-run installs selected language packs with shared VAD
3. **Recording:** Global shortcut triggers raw audio capture with native VAD
4. **Processing:** Audio sent to TinyASR for the configured language
5. **Output:** Text pasted to active application via system clipboard

### Settings System

Settings are stored using Tauri's store plugin with reactive updates:

- Keyboard shortcuts (configurable, supports push-to-talk)
- Audio devices (microphone/output selection)
- Language preferences, downloaded shared packs and optional TinyLID
- Audio feedback and Raw/Clean options

### Single Instance Architecture

The app enforces single instance behavior — launching when already running brings the settings window to front rather than creating a new process. Remote control flags (`--toggle-transcription`, etc.) work by launching a second instance that sends args to the running instance via `tauri_plugin_single_instance`, then exits.

## Error notices

`notices::raise` is the one way to report a failure that happens while the user isn't looking at the settings window. Don't add a new event, toast or overlay state for one. A new error should take a few lines and need no new UI.

**Adding a new error:**

1. Add a `NoticeCode` in `src-tauri/src/notices.rs`, with its level in `NoticeCode::level` and its title in `NoticeCode::tray_title`. **Error** means nothing came out, or Omilia can't do its job. **Warning** means the user got a result, but not the one they set up.
2. Add the title as `errors.<name>Title` in `src/i18n/locales/en/translation.json`, in Title Case and using the app's terms, then add the key to the other locales (`bun run check:translations` fails otherwise). The `Title` suffix is what makes `build.rs` give the tray `strings.<name>_title`. A dictation title has to fit the overlay pill, at most 215px of 12px text.
3. Map the code to its title and optional explanation in `NOTICE_DISPLAY` in `src/lib/notices.ts`. TypeScript won't compile until you do.
4. Call `notices::raise` where the failure happens, and regenerate `bindings.ts` by running the app in debug:

```rust
notices::raise(
    app,
    Notice::new(NoticeCode::PasteFailed, NoticeSource::Dictation),
);
```

**Rules:**

- Rust sends codes, never display strings. Use `with_detail` for what only Rust knows, such as a model name or a raw error.
- Omilia keeps one notice per `NoticeSource`, and a newer one replaces it. A notice ends when its source next succeeds or when the user dismisses it in the footer. When a source next succeeds, call `notices::clear` before raising anything about that session, or the clear wipes the session's own notice.
- A message from the frontend goes through `notify` in `stores/noticeStore.ts`, the app's only toast. Without a `key` it's a click's result and ends with its pop-up, such as a failed copy. With one it stays in the footer until dismissed or cleared, such as a file Omilia can't read. It's text the frontend already translated, so it needs no `NoticeCode`, and it doesn't show in the tray.
- A dictation notice replaces the overlay, so call `raise` instead of hiding the overlay. If a newer session owns the overlay by then, call `raise_without_overlay`.
- A raised notice pops up in the window as a toast. Its X dismisses the notice; otherwise the toast times out and the notice stays in the tray and footer, where the user can bring it back up. During onboarding it pops up below the top bar, and the footer lists it once onboarding ends. Only dictation notices show on the overlay.

## Internationalization (i18n)

All user-facing strings must use i18next translations. ESLint enforces this (no hardcoded strings in JSX).

**Adding new text:**

1. Add key to `src/i18n/locales/en/translation.json`
2. Use in component: `const { t } = useTranslation(); t('key.path')`

**File structure:**

```
src/i18n/
├── index.ts           # i18n setup
├── languages.ts       # Language metadata
└── locales/
    ├── en/translation.json  # English (source)
    ├── de/, es/, fr/, ja/, ru/, zh/, ...
    └── ...
```

For translation contribution guidelines, see [CONTRIBUTING_TRANSLATIONS.md](CONTRIBUTING_TRANSLATIONS.md).

## Code Style

**Rust:**

- Run `cargo fmt` and `cargo clippy` before committing
- Handle errors explicitly (avoid unwrap in production)
- Use descriptive names, add doc comments for public APIs

**TypeScript/React:**

- Strict TypeScript, avoid `any` types
- Functional components with hooks
- Tailwind CSS for styling
- Path aliases: `@/` → `./src/`

## CLI Parameters

Omilia supports command-line parameters on all platforms for integration with scripts, window managers, and autostart configurations.

**Implementation:** `cli.rs` (definitions), `main.rs` (parsing), `lib.rs` (applying), `signal_handle.rs` (shared logic)

| Flag                     | Description                                                |
| ------------------------ | ---------------------------------------------------------- |
| `--toggle-transcription` | Toggle recording on/off on a running instance              |
| `--toggle-post-process`  | Toggle recording with post-processing on/off               |
| `--cancel`               | Cancel the current operation on a running instance         |
| `--start-hidden`         | Launch without showing the main window (tray icon visible) |
| `--no-tray`              | Launch without system tray (closing window quits the app)  |
| `--debug`                | Enable debug mode with verbose (Trace) logging             |

**Key design decisions:**

- CLI flags are runtime-only overrides — they do NOT modify persisted settings
- Remote control flags work via `tauri_plugin_single_instance`: second instance sends args, then exits
- `send_transcription_input()` in `signal_handle.rs` is shared between signal handlers and CLI

## Debug Mode

Access debug features: `Cmd+Shift+D` (macOS) or `Ctrl+Shift+D` (Windows/Linux)

## Platform Notes

- **macOS**: Metal acceleration, accessibility permissions required for keyboard shortcuts
- **Windows**: Vulkan acceleration, code signing. Implicit Vulkan layers (overlays, capture hooks) are disabled for the Omilia process via `VK_LOADER_LAYERS_DISABLE=~implicit~` set in `main.rs`; opt out with `OMILIA_KEEP_VULKAN_IMPLICIT_LAYERS=1` or by setting `VK_LOADER_LAYERS_DISABLE` yourself
- **Linux**: OpenBLAS + Vulkan, limited Wayland support, overlay uses GTK layer shell (disable with `OMILIA_NO_GTK_LAYER_SHELL=1`)
- **Nix/NixOS**: the Nix package sets `OMILIA_DISABLE_UPDATER=1` to force-disable the self-updater at runtime without touching the persisted setting (self-update can't work against an immutable `/nix/store`)

## Troubleshooting

See the [Troubleshooting](README.md#troubleshooting) section in README.md.

## GitHub workflow for AI coding assistants

**MANDATORY. Before opening any PR, issue, or discussion in this repo: you MUST read the relevant template file and follow it strictly.** That includes sections that look "ceremonial" — checklists, AI Assistance disclosures, "Human Written Description". A generic Summary/Test-plan layout is not acceptable.

- **Opening a PR:** Read [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md). Every section listed there is mandatory. If a section requires a human-written paragraph (e.g. "Human Written Description"), leave a clear TODO placeholder and ask the human contributor to fill it in — do not invent their voice.
- **Opening an issue:** Read [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/). Use `bug_report.md` for bugs; feature ideas are plain issues in this repository.
- **Proposing a feature:** Open an issue first and link it from the PR — see the PR template's "Community Feedback" section.
- **Translations:** Follow [CONTRIBUTING_TRANSLATIONS.md](CONTRIBUTING_TRANSLATIONS.md).
- **Full contributor workflow:** [CONTRIBUTING.md](CONTRIBUTING.md).

**Commits:** Use conventional commit prefixes (`feat:`, `fix:`, `docs:`, `refactor:`, `chore:`). Focus the message on _why_, not _what_.
