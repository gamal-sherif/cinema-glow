#!/bin/sh
# Build for the architecture of the target mpv process.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=${CINEMA_GLOW_BUILD_DIR:-"$root/build"}
rust=${RUSTC:-rustc}
command -v "$rust" >/dev/null 2>&1 || { echo 'Install a current stable Rust toolchain (rustc not found).' >&2; exit 1; }
case $(uname -s) in
    Linux)
        if [ -n "${CINEMA_GLOW_ARCH:-}" ] && [ "$CINEMA_GLOW_ARCH" != "$(uname -m)" ]; then
            echo 'Build Linux plugins on the target architecture.' >&2; exit 1
        fi
        set -- ;;
    *) echo 'Build this target on Linux.' >&2; exit 1 ;;
esac
mkdir -p "$out"
"$rust" --edition=2021 --crate-name cinema_glow --crate-type cdylib -C panic=abort -O \
    "$@" "$root/src/lib.rs" -o "$out/cinema_glow.so"
printf '%s\n' "$out/cinema_glow.so"
