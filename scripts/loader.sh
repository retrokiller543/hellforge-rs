# Builds HellForge's real mod loader with tests/loader's driver, for the scripts that source this from the repository's root.
# Sets `loader` to the DLL, `hellforge` to HellForge's source, and `work`, `target` and `zig`.
#
# The loader is GPL-3.0, so it is fetched into target/ and never committed.

zig=${ZIG:-zig}
target=x86_64-pc-windows-gnu
revision=$(cat crates/hellforge-sys/vendor/hellforge/REVISION)
work=$PWD/target/loader-test
hellforge=$work/$revision/hellforge
loader=$work/$revision/$(cat tests/loader/*.c | sha256sum | cut -c1-16).dll

fetch() { # directory, repository, revision
    [ -e "$1/.fetched" ] && return
    rm -rf "$1"
    git init --quiet "$1"
    git -C "$1" fetch --quiet --depth=1 "$2" "$3"
    git -C "$1" checkout --quiet FETCH_HEAD
    touch "$1/.fetched"
}

mkdir -p "$work/$revision"
fetch "$hellforge" https://github.com/SkyeShade/HellForge "$revision"
if [ ! -e "$loader" ]; then
    minhook=$work/minhook-1.3.4
    fetch "$minhook" https://github.com/TsudaKageyu/minhook c3fcafdc10146beb5919319d0683e44e3c30d537
    # The flags of HellForge's scripts/Build-Engine.ps1.
    "$zig" cc -target x86_64-windows-gnu -shared -O2 -std=c11 -Wall -Werror -Wno-unused-parameter -s \
        -I "$hellforge/native/mod-sdk" -I "$minhook/include" -I "$minhook/src" \
        -I "$hellforge/native/mod-loader" "$PWD/tests/loader/events.c" "$minhook"/src/{buffer,hook,trampoline}.c \
        "$minhook/src/hde/hde64.c" -o "$work/$revision/building.dll"
    mv "$work/$revision/building.dll" "$loader"
fi

# Loads the mod in a folder, with its logs in a session's folder: load <mod folder>[;<another>...] <session folder> [<content file>]
load() {
    # Ubuntu's Wine 9.0 aborts at start ("free(): invalid pointer") when TMPDIR is set.
    env -u TMPDIR WINEDEBUG="${WINEDEBUG:--all}" wine "${CARGO_TARGET_DIR:-target}/$target/debug/loader-test.exe" \
        "$loader" "$@"
}
