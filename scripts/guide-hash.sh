#!/usr/bin/env bash
# The French user guide (docs/user-guide.fr.md) records, as source-sha256,
# the hash of the English guide it translates (docs/user-guide.md): the
# first 16 hex digits of its SHA-256, line ends as LF. The website computes
# the same hash (rustle3dweb, site/src/lib/guide.ts).
#
#   ./scripts/guide-hash.sh           # fails if the translation is behind
#   ./scripts/guide-hash.sh --write   # records the hash, once translated
set -euo pipefail
cd "$(dirname "$0")/.."
en=docs/user-guide.md
fr=docs/user-guide.fr.md

if command -v sha256sum >/dev/null; then sha() { sha256sum; }; else sha() { shasum -a 256; }; fi
hash="$(tr -d '\r' <"$en" | sha | cut -c1-16)"

if [ "${1:-}" = --write ]; then
  sed -i.bak "s/source-sha256: *[0-9a-f]*/source-sha256: $hash/" "$fr" && rm -f "$fr.bak"
  echo "$fr now translates $hash"
elif grep -q "source-sha256: $hash\$" "$fr"; then
  echo "$fr is up to date"
else
  echo "$en changed since its French translation: update $fr, then run ./scripts/guide-hash.sh --write" >&2
  exit 1
fi
