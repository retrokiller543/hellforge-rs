#!/usr/bin/env bash
# Compares an example with the mod of HellForge's own that it is a port of, which has the same name: loads each with
# HellForge's real mod loader under Wine, without the game. What the loader then has of the two must be the same
# (tests/loader/content.c), but for the differences in tests/loader/expected/<example>.diff, which says why they are fine.
# What they write to their logs in two short missions must be the same too.
#
# It cannot tell how either plays in the game. Needs what scripts/loader-test.sh does.
#
#   scripts/ab-test.sh [example]
set -euo pipefail
cd "$(dirname "$0")/.."

example=${1:-stratagem-compendium}
. scripts/loader.sh

original=$hellforge/examples/mods/$example
folder=$work/$revision/$example
dll=$(sed -n 's/.*"dll": *"\([^"]*\)".*/\1/p' "$original/hellforge-mod.json")
mkdir -p "$folder"
cp "$original/hellforge-mod.json" "$folder"
# The flags of HellForge's scripts/Build-Mod.ps1.
"$zig" cc -std=c11 -target x86_64-windows-gnu -shared -O2 -Wall -Werror -Wno-unused-parameter -s \
    -I "$hellforge/native/mod-sdk" "$original"/src/*.c -o "$folder/$dll"

cargo hellforge build --package "$example"
cargo build --quiet --target "$target" --package loader-test
session=$(mktemp -d "$work/ab-XXXXXX")
for side in c rust; do
    [ "$side" = c ] && from=$folder || from=${CARGO_TARGET_DIR:-target}/hellforge/$example
    mkdir "$session/$side"
    load "$from" "$session/$side" "$session/$side.content" || { cat "$session/$side"/*.log; exit 1; }
    # From the first mission on, without the time, and the level and module of Rust's lines. What a mod writes before that
    # is its own affair.
    sed -E 's/^[0-9:.]+ //; s/^ *(TRACE|DEBUG|INFO|WARN|ERROR) [a-z_:]+: //' "$session/$side"/mod-*.log |
        sed '1,/^the missions start$/d' > "$session/$side.played"
done
# A line that only the original has starts with a minus, and one that only the port has with a plus.
{ diff -U0 "$session/c.content" "$session/rust.content" || true; } | sed -n '/^[-+] /p' > "$session/differences"
expected=tests/loader/expected/$example.diff
{ grep -v '^#' "$expected" || true; } | diff - "$session/differences"
diff "$session/c.played" "$session/rust.played"
echo "$example: as expected, with $(wc -l < "$session/differences") known differences in $(wc -l < "$session/c.content") lines"
