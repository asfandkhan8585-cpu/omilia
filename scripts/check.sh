#!/usr/bin/env bash
set -euo pipefail
trap 'echo "FAIL: Omilia checks" >&2' ERR
cd "$(dirname "$0")/.."
cargo_features=()
if [[ "${1:-}" == "--sherpa-streaming" ]]; then
  cargo_features=(--features sherpa-streaming)
  shift
fi
if (( $# )); then
  echo "Usage: scripts/check.sh [--sherpa-streaming]" >&2
  exit 2
fi
(
  cd src-tauri
  cargo fmt --check
  cargo clippy --all-targets "${cargo_features[@]}" -- -D warnings
  cargo test "${cargo_features[@]}"
)
bun --no-env-file run lint
bun --no-env-file x tsc --noEmit
node --test tools/evaluate-fixtures.test.mjs tools/evaluate-streaming.test.mjs tools/evaluate-incremental.test.mjs
node tools/verify-fixtures.mjs
echo "PASS: Omilia checks"
