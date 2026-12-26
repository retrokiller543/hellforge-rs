#!/usr/bin/env bash
# Builds HellForge's real mod loader at the revision hellforge-sys vendors, and loads an example mod with it under Wine.
# The loader is GPL-3.0, so it is fetched into target/ and never committed.
#
# Needs git, Wine, MinGW (x86_64-w64-mingw32-gcc), the x86_64-pc-windows-gnu Rust target, and Zig 0.17.0, HellForge's
# compiler: on the PATH, or named by ZIG.
#
#   scripts/loader-test.sh [example]
set -euo pipefail
cd "$(dirname "$0")/.."

example=${1:-hello-world}
zig=${ZIG:-zig}
target=x86_64-pc-windows-gnu
revision=$(cat crates/hellforge-sys/vendor/hellforge/REVISION)
work=$PWD/target/loader-test
loader=$work/$revision/hellforge_modloader.dll

fetch() { # directory, repository, revision
    [ -e "$1/.fetched" ] && return
    rm -rf "$1"
    git init --quiet "$1"
    git -C "$1" fetch --quiet --depth=1 "$2" "$3"
    git -C "$1" checkout --quiet FETCH_HEAD
    touch "$1/.fetched"
}

if [ ! -e "$loader" ]; then
    hellforge=$work/$revision/hellforge
    minhook=$work/minhook-1.3.4
    mkdir -p "$work/$revision"
    fetch "$hellforge" https://github.com/SkyeShade/HellForge "$revision"
    fetch "$minhook" https://github.com/TsudaKageyu/minhook c3fcafdc10146beb5919319d0683e44e3c30d537
    # The flags of HellForge's scripts/Build-Engine.ps1.
    "$zig" cc -target x86_64-windows-gnu -shared -O2 -std=c11 -Wall -Werror -Wno-unused-parameter -s \
        -I "$hellforge/native/mod-sdk" -I "$minhook/include" -I "$minhook/src" \
        "$hellforge/native/mod-loader/hellforge_modloader.c" "$minhook"/src/{buffer,hook,trampoline}.c \
        "$minhook/src/hde/hde64.c" -o "$work/$revision/building.dll"
    mv "$work/$revision/building.dll" "$loader"
fi

cargo xtask dist "$example"
cargo build --quiet --target "$target" --package loader-test
# Ubuntu's Wine 9.0 aborts at start ("free(): invalid pointer") when TMPDIR is set.
env -u TMPDIR WINEDEBUG="${WINEDEBUG:--all}" wine "${CARGO_TARGET_DIR:-target}/$target/debug/loader-test.exe" "$loader" "dist/$example"
