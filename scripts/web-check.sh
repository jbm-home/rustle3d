#!/usr/bin/env bash
# The core for the web (docs/specs/91): the crates a page uses compile for
# it, and run in Node what a page asks.
set -euo pipefail
cd "$(dirname "$0")/.."
target=wasm32-unknown-unknown
cargo check -q --target $target -p r3d-geom -p r3d-core -p r3d-sim -p r3d-io \
  -p r3d-avatar -p r3d-render -p r3d-sim-gpu -p r3d-commands -p r3d-listing
cargo build -q --target $target -p r3d-web-check
node scripts/web-check.mjs target/$target/debug/r3d-web-check.wasm
