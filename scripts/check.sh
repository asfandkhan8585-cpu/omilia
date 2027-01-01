#!/usr/bin/env bash
set -euo pipefail
trap 'echo "FAIL: Omilia checks" >&2' ERR
cd "$(dirname "$0")/.."
if (( $# )); then
  echo "Usage: scripts/check.sh" >&2
  exit 2
fi
(
  cd src-tauri
  cargo fmt --check
  cargo clippy --all-targets --locked -- -D warnings
  cargo test --locked
)
bun --no-env-file run lint
bun --no-env-file x tsc --noEmit
node --test tools/check-package-contents.test.mjs tools/evaluate-fixtures.test.mjs tools/evaluate-incremental.test.mjs
node tools/verify-fixtures.mjs
echo "PASS: Omilia checks"
