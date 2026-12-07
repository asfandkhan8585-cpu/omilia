# Omilia naming and cleanup

User request, 2026-11-16: replace remaining owned product naming with Omilia,
delete unused files/dependencies/code without breaking the app, and update the
README, instruction manual, Claude context and associated documentation.

## Product names

- Application/package/library: Omilia, `omilia-app`, `omilia`, `omilia_app_lib`.
- Keyboard integration: `native_keys`, `NativeKeys`,
  `start_native_keys_recording`, `stop_native_keys_recording`,
  `omilia-keys-event`; the UI label is **Omilia Keys**.
- New logs and recordings use Omilia filenames. Existing history entries keep
  their stored recording paths, so earlier recordings still resolve.
- Tray resource files are `omilia.png` and `omilia_warning.png`; native lookup
  and the regeneration script use the matching names.
- Remaining product prose, release notes, UI/debug text, CJK font-family label,
  Linux package/build names and active guides use Omilia.

README now describes the actual local build instead of duplicating the upstream
product's download/install/sponsor instructions. BUILD, contribution guides,
instruction manual and current agent/context documents are updated.

## Removed items

Independent read-only source/AST/config/platform audits established these as
unused. Native plugins stay where Rust still uses them.

- JavaScript dependencies: `@tauri-apps/plugin-autostart`,
  `@tauri-apps/plugin-clipboard-manager`, `@tauri-apps/plugin-global-shortcut`,
  `@tauri-apps/plugin-sql`, `@tauri-apps/plugin-store`, `zod`.
- Development dependencies: `@types/react-select` (stub; React Select supplies
  types), `@typescript-eslint/eslint-plugin` (not used by the ESLint config).
- Rust dependency: `rdev`, with no runtime/build/platform source consumer.
- Source files: `src/components/ui/Badge.tsx` and
  `src/components/settings/models/index.ts` (unreferenced barrel).
- Four sponsor images after removing their only README references, plus the
  upstream personal funding configuration `.github/FUNDING.yml`.

Bun's package graph shrinks from 431 to 420 entries. Cargo's graph shrinks from
852 to 825 entries, including the root package rename. No external dependency
version is added. The corresponding Nix fetch entries are pruned verbatim and
the lock hash is synchronized. No model, profile, recording/history database,
third-party license, active logo wrapper or required runtime library is deleted.

Windows denied deletion of eight stale package-cache directories under
node_modules, including unused Tauri wrappers and type-tool caches. They are
absent from the active manifest/lock graph. No ACL/permission changes or privilege
escalation were attempted; exact failures are recorded in
`evidence/naming-package-directory-cleanup.json`.

Seventeen stale generated frontend files are removed from `dist/`; a fresh
13-file output replaces them. The executable embeds that complete clean output
so obsolete bundles cannot retain old product code/branding in the application.
The deletion manifest was recorded before removal; no deletion was blocked.

## Compatibility and necessary original identifiers

This is a product rename, not a rewrite of third-party identities or history:

- `com.pais.handy` remained the OS identity until the public 1.0.0 release, when
  the user chose `io.github.asfandkhan8585-cpu.omilia` so Omilia no longer shares
  data or single-instance identity with an installed Handy (see DECISIONS.md).
- Older `handy_keys` preferences deserialize to `NativeKeys`; new values
  serialize as `native_keys`. Existing user settings are not rewritten by this
  task. Both portable markers are accepted.
- Appearance/onboarding read their previous browser-storage keys when new keys
  are absent. Completing onboarding clears both keys to prevent resurrection.
- Existing `HANDY_` launch overrides import before startup; explicit `OMILIA_`
  values win, including false values. Build-machine overrides also remain read
  compatible. Existing legacy executable detection is retained.
- Nix's old package and option names have compatibility aliases. The rename
  helper follows [the official nixpkgs module API](https://raw.githubusercontent.com/NixOS/nixpkgs/master/lib/modules.nix).
  Actual Nix evaluation/build is unavailable in this Windows session.
- Real `handy-recorder`, `handy-keys`, `@handy-computer/models`, provider
  repositories, model download URLs, upstream source links and the external
  Cachix cache keep their real identifiers. The compiled model catalog remains
  byte-identical. Required upstream attribution remains in LICENSE and
  THIRD_PARTY_NOTICES.md. Historical evidence/build backups retain truthful names.

The upstream update endpoint, public key and signing identity are removed from
the app's release configuration. Checks are locked when no Omilia feed exists,
without changing the saved preference. This prevents replacing Omilia with an
unrelated upstream release. No Omilia signing/release service is invented.

## Verification

- Cargo checks, formatting, Clippy with warnings denied, 453 Rust tests,
  17 evaluator tests, 3 fixture integrity checks, lint and TypeScript pass.
- Catalog and model-language coverage checks pass. Translation key parity
  passes for all 25 non-English locales. Existing missing debug-latency keys
  were filled using the unchanged English fallback already shown at runtime;
  these are not claimed as newly translated strings.
- The actual React overlay passes 21 browser/layout cases and five legacy
  theme/onboarding storage checks using official Tauri mocks. Cancel/hide pass.
- Five isolated launcher-routing checks pass; actual launching is mocked there.
- The selected Parakeet model transcribes the same synthetic five-second fixture
  identically before/after (51 characters). Both exit successfully, settings
  stay identical, and no app/model process remains. No microphone/paste claim.
- Existing hung-worker EOF test passes against the renamed worker: successful
  exit in 21.0386 ms after its parent input closes.
- Independent reviewer has no remaining functional findings after correcting
  a renamed synthetic cache folder, preserving external service names and
  restoring compatibility aliases. Initial test failure evidence is retained.
- Clean frontend/native builds pass (13.66s / 55.86s). The installed executable
  is 59,905,024 bytes, 1,912,832 bytes smaller than the previous build. Hash starts
  `911458b0`; a verified prior executable backup is retained. Launcher preflight,
  native initialization and installed synthetic recognition pass. The portable
  marker now uses Omilia; both old/new marker readers remain compatible.

Installation hashes, launcher preflight, final checks and remaining native/manual
limits are in `evidence/naming-installation.json` and the current PROGRESS
checkpoint. Browser previews and synthetic input do not establish physical
microphone, hotkey, native desktop appearance, paste or non-Windows behavior.
