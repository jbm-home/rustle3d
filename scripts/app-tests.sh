#!/usr/bin/env bash
# Run the app's integration tests on macOS without showing their window or
# taking the keyboard, so that work on this Mac goes on meanwhile.
#   scripts/app-tests.sh [name ...]   # binding strap …; none: all of them
set -uo pipefail
cd "$(dirname "$0")/../app"
export R3D_UNSEEN=1

names=("$@")
if [ ${#names[@]} -eq 0 ]; then
  for f in integration_test/*_test.dart; do
    names+=("$(basename "$f" _test.dart)")
  done
fi
failed=()
for name in "${names[@]}"; do
  echo "== $name"
  # A test that stalls is stopped.
  perl -e 'alarm 300; exec @ARGV' \
    flutter test "integration_test/${name}_test.dart" -d macos || failed+=("$name")
done
if [ ${#failed[@]} -gt 0 ]; then
  echo "Failed: ${failed[*]}"
  exit 1
fi
echo "All passed."
