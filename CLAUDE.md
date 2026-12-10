Read @AGENTS.md

## Current state (2026-12-09)

Omilia 1.0.2 is public at github.com/asfandkhan8585-cpu/omilia, Windows x64
only (Mac/Linux deferred by the user). Setup recommends Parakeet V3; new
installs start in light mode with the overlay at the top. The user wants
Wispr-Flow-like instant text: never reintroduce whole-recording re-decoding on
the normal release path (see docs/INSTANT_RELEASE.md).

Exact status, evidence and the next action are in the **Current checkpoint**
at the top of docs/PROGRESS.md. Earlier session history lives further down in
PROGRESS.md and in git history; DECISIONS.md and CHANGELOG.md record why and
what changed.

## Naming

Never write the upstream project's name in docs, UI, comments or test data.
Only the real external package names and download addresses keep it (the
microphone/keyboard crates, the npm model catalog package, Hugging Face model
repos and the model mirror). Keep the MIT copyright notices in LICENSE and
THIRD_PARTY_NOTICES.md.

## Releasing

Bump the version in tauri.conf.json, package.json, src-tauri/Cargo.toml and
Cargo.lock; build the NSIS installer locally; sign it with the updater key kept
outside the repo; push a history-free snapshot commit (branch `public-main`) to
origin/main; tag and publish installer, .sig and latest.json as a GitHub
release, plus a copy of the installer named `Omilia-setup.exe` (the website's
Download buttons link to releases/latest/download/Omilia-setup.exe); then delete the previous release and tag. Never push the full history
and never push upstream.

## Working rules

- "Run the software" means the full desktop app with frontend and backend
  connected; check backend readiness and real window visibility before
  claiming it is open. A frontend-only dev server does not count.
- The user's installed app (%LOCALAPPDATA%\Omilia) and its settings are in
  daily use: do not reset preferences, models or Always-On microphone, and ask
  before closing it.
- The app/ index may hold the user's own staged or unstaged changes (e.g.
  LICENSE, THIRD_PARTY_NOTICES.md). Commit only named paths
  (`git commit -- <paths>`) and check `git show --stat HEAD`.
- Run `scripts/check.ps1 -SherpaStreaming` (or its steps) after changes and
  record exact results in PROGRESS.md before claiming success.
- Do not edit `.idea/` or the read-only reference clones.

Keep this file, PROGRESS.md, DECISIONS.md and CHANGELOG.md consistent as work
lands.
