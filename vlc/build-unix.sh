#!/bin/sh
set -eu
if [ "$#" -gt 1 ]; then
    echo 'Usage: sh vlc/build-unix.sh [/path/to/matching/vlc/include]' >&2
    exit 1
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
out=${CINEMA_GLOW_BUILD_DIR:-"$root/build"}
rust=${RUSTC:-rustc}
compiler=${CC:-cc}
for tool in "$rust" "$compiler"; do
    command -v "$tool" >/dev/null 2>&1 || { printf 'Required tool not found: %s\n' "$tool" >&2; exit 1; }
done
headers=${1:-${VLC_HEADERS:-}}
if [ -z "$headers" ] && command -v pkg-config >/dev/null 2>&1; then
    headers=$(pkg-config --variable=includedir vlc-plugin 2>/dev/null || :)
fi
if [ -n "$headers" ] && [ ! -f "$headers/vlc_plugin.h" ] && [ -f "$headers/vlc/plugins/vlc_plugin.h" ]; then
    headers=$headers/vlc/plugins
fi
if [ -z "$headers" ] || [ ! -f "$headers/vlc_plugin.h" ] || [ ! -f "$headers/vlc_filter.h" ]; then
    echo 'Matching VLC 3.0 plugin headers required. Pass the include directory or set VLC_HEADERS.' >&2
    exit 1
fi
case $(uname -s) in
    Linux)
        if [ -n "${CINEMA_GLOW_ARCH:-}" ] && [ "$CINEMA_GLOW_ARCH" != "$(uname -m)" ]; then
            echo 'Build Linux plugins on the target architecture.' >&2; exit 1
        fi
        plugin=libcinema_glow_plugin.so
        ;;
    *) echo 'Build this target on Linux.' >&2; exit 1 ;;
esac
mkdir -p "$out"
work=$(mktemp -d "${TMPDIR:-/tmp}/cinema-glow.XXXXXXXX")
trap 'rm -f "$work/glow.a" "$work/filter.o"; rmdir "$work"' 0
trap 'exit 1' HUP INT TERM
set --
"$rust" --edition=2021 --crate-type staticlib -C panic=abort -C relocation-model=pic -O \
    "$@" "$root/src/glow.rs" -o "$work/glow.a"
"$compiler" -D__PLUGIN__ -I "$headers" -O2 -fPIC -c "$root/src/filter.c" -o "$work/filter.o"
"$compiler" -shared -o "$out/$plugin" "$work/filter.o" "$work/glow.a" -ldl -lpthread -lm
printf '%s\n' "$out/$plugin"
