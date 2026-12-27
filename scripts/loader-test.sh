#!/usr/bin/env bash
# Builds HellForge's real mod loader at the revision hellforge-sys vendors, loads an example mod with it under Wine, and
# plays a short mission to the mod (tests/loader/events.c). The mod's log must then read as in tests/loader/expected.
#
# Needs git, Wine, MinGW (x86_64-w64-mingw32-gcc), Clang, LLD, the x86_64-pc-windows-gnu Rust target, and
# Zig 0.17.0, HellForge's compiler: on the PATH, or named by ZIG.
#
#   scripts/loader-test.sh [example]
set -euo pipefail
cd "$(dirname "$0")/.."

example=${1:-hello-world}
. scripts/loader.sh

cargo hellforge build --package "$example"
built=${CARGO_TARGET_DIR:-target}/hellforge/$example
cargo build --quiet --target "$target" --package loader-test
session=$(mktemp -d "$work/session-XXXXXX")
id=$(sed -n 's/.*"id": *"\([^"]*\)".*/\1/p' "$built/hellforge-mod.json")
status=0
load "$built" "$session" || status=$?
for log in "$session"/*.log; do
    printf -- '--- %s\n' "${log##*/}"
    cat "$log"
done
[ "$status" = 0 ] || exit "$status"
# Without the log's dated first line, each line's time and HellForge's SDK version.
tail -n +2 "$session/mod-$id.log" | sed -E 's/^[0-9:.]+ //; s/mod SDK [0-9]+/mod SDK N/' | diff "tests/loader/expected/$example.log" -
echo "$example: its log is as expected"
