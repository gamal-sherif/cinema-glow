#!/bin/sh
# No app bundle changes, privileged install, or VLC preference edits.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
dir=${CINEMA_GLOW_BUILD_DIR:-"$root/build"}
case $(uname -s) in
    Linux) default=vlc; ext=so ;;
    *) echo 'This launcher requires Linux.' >&2; exit 1 ;;
esac
player=${VLC_BIN:-"$default"}
command -v "$player" >/dev/null 2>&1 || { printf 'VLC not found: %s (set VLC_BIN)\n' "$player" >&2; exit 1; }
[ -f "$dir/libcinema_glow_plugin.$ext" ] || { echo 'Build the VLC filter first with sh vlc/build-unix.sh.' >&2; exit 1; }
dir=$(CDPATH= cd -- "$dir" && pwd)
export VLC_PLUGIN_PATH="$dir${VLC_PLUGIN_PATH:+:$VLC_PLUGIN_PATH}"
exec "$player" --no-plugins-cache --avcodec-hw=none --video-filter=cinema-glow "$@"
