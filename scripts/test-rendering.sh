#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' 0
rustc --edition=2021 --test "$root/tests/mpv_glow.rs" -o "$work/mpv-tests"
"$work/mpv-tests"
rustc --edition=2021 --test "$root/vlc/src/glow.rs" -o "$work/vlc-tests"
"$work/vlc-tests"
