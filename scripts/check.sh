#!/usr/bin/env bash
# Everything CI checks, locally. Run before every commit; any failure stops it.
# (docs/commands.md freshness is checked by a test in r3d-commands.)
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== user guide";  ./scripts/guide-hash.sh
echo "== cargo fmt";    cargo fmt --all --check
echo "== cargo clippy"; cargo clippy --workspace --all-targets -- -D warnings
echo "== cargo test";   cargo test --workspace --quiet
if command -v flutter_rust_bridge_codegen >/dev/null; then
  # Stale bindings compile until someone regenerates them: check they are
  # up to date with crates/r3d-ffi/src/api.
  echo "== flutter bindings"
  # macOS has shasum, Git for Windows sha256sum (shasum is not on its PATH).
  if command -v sha256sum >/dev/null; then sha=(sha256sum); else sha=(shasum -a 256); fi
  bindings() { find app/lib/src/rust crates/r3d-ffi/src/frb_generated.rs -type f -exec "${sha[@]}" {} + | sort; }
  before="$(bindings)"
  (cd app && flutter_rust_bridge_codegen generate >/dev/null 2>&1)
  [ "$before" = "$(bindings)" ] \
    || { echo "Flutter bindings were stale (now regenerated): review them and run again"; exit 1; }
fi
# grep reads to the end: -q would stop rustup in the middle.
if command -v node >/dev/null && rustup target list --installed | grep wasm32-unknown-unknown >/dev/null; then
  echo "== web"; ./scripts/web-check.sh
else
  echo "== web: skipped (needs Node.js and: rustup target add wasm32-unknown-unknown)"
fi
if command -v node >/dev/null; then
  echo "== glTF validator"; ./scripts/validate-exports.sh
fi
if [ -n "${GODOT:-}" ] || command -v godot >/dev/null || command -v godot4 >/dev/null; then
  echo "== Godot"; ./scripts/godot-check.sh
fi
if command -v flutter >/dev/null; then
  echo "== flutter analyze"; (cd app && flutter analyze --no-pub)
  echo "== flutter test";    (cd app && flutter test --no-pub)
fi
echo "All checks passed."
