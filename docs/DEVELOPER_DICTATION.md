# Developer Dictation investigation (2026-11-15)

Status: BLOCKED BEFORE IMPLEMENTATION. No Developer Mode setting, formatter,
model change, dependency, executable build or installation was added.

The user requests compatible code reuse from
https://github.com/EricSekyere/murmur with license verification before reuse.
The accessible repository landing page identifies an MIT license and describes
technical-term correction, spoken symbols, casing commands and spoken paths.
That metadata does not establish the exact copyright notice or license scope
of individual source files. Neither the LICENSE contents nor source files nor
an immutable revision could be retrieved. No upstream code was copied and no
Murmur license verification or integration is claimed.

## Access evidence

- `git ls-remote https://github.com/EricSekyere/murmur.git HEAD`: exit 128,
  `Failed to connect to github.com port 443`.
- PowerShell `Invoke-WebRequest` for the raw main LICENSE:
  `Unable to connect to the remote server`.
- Web reader: repository root accessible; linked LICENSE and crates directory,
  raw main/HEAD/refs/heads/main LICENSE URLs, GitHub contents/tree API,
  raw/HTML source routes and jsDelivr alternatives failed with cache-miss or
  inaccessible-URL errors. Targeted search yielded no usable source.
- Node fetch of GitHub recursive tree API: `fetch failed`.
- Isolated browser creation for GitHub LICENSE: browser access host unavailable.
  No personal browser/app state was accessed.

## Verified local integration points

Inspected with `rg` and `Get-Content` in this session:

- `src-tauri/src/managers/transcription.rs`,
  `post_process_transcription_text`: shared final-text transform, existing
  custom words, script conversion, cleanup and panic recovery. Batch and live
  finalization use this seam. Preserve overlay-only raw partials and all audio
  recovery paths. Developer formatting must avoid prose cleanup destroying
  indentation, newlines, identifiers or symbols.
- `src-tauri/src/settings.rs`: serde-defaulted persisted `AppSettings` and
  backward-compatibility tests. A future optional toggle should default off.
- `src-tauri/src/shortcut/mod.rs`, `src-tauri/src/lib.rs`, `src/bindings.ts`,
  `src/stores/settingsStore.ts`: existing command-registration, binding and
  settings-persistence pattern, illustrated by filler-word removal.
- `src/components/settings/advanced/AdvancedSettings.tsx` and
  `src/components/settings/FillerWordRemoval.tsx`: existing transcription group
  and translated toggle pattern. Use translation keys, including locale parity.
- `src-tauri/src/actions.rs`: existing final output/post-processing/history and
  paste flow. Check it preserves leading/trailing whitespace and command-only
  newlines before routing formatted code through it.

## Resume requirements

1. Obtain a source archive or checkout under `app/.tools/` (reference/ is
   protected by project instructions), including LICENSE and exact commit ID.
   Alternatively retry official GitHub access when connectivity is restored.
2. Inspect LICENSE and applicable file headers before copying. Record the
   upstream revision, retained copyright/license notice and adapted file list.
3. Reuse the compatible deterministic text-processing portions; do not import
   a new ASR engine, codebase indexer, local LLM or network service. Add no
   dependencies unless needed and documented under existing project rules.
4. Integrate an off-by-default persisted Developer Mode toggle and final-only
   processing. Preserve selected models, offline operation, normal-mode output,
   language behavior, fillers/custom words, cancellation and audio fallback.
5. Test technical terms, symbols, paths, camelCase/snake_case/PascalCase,
   indentation/newlines, already-formatted code, punctuation from ASR, malformed
   commands, Unicode, long input, settings round trips and disabled-mode parity.
   Measure cold/warm text-only latency against disabled mode; do not infer
   physical speech accuracy or key-release latency from formatter benchmarks.
6. Run cargo check first after Rust edits, then
   `scripts/check.ps1 -SherpaStreaming`, independent tester/reviewer roles and
   CLI review per project instructions. Save raw output tails and update context
   before committing. No GitHub push is authorized.

No tests were run: there is no application-code change to verify. Prior checks
in PROGRESS.md are historical, not Developer Dictation validation.
