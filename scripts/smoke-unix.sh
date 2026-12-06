#!/bin/sh
# Exercise real player processes without modifying a user's player profile.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
mpv=${MPV_BIN:-mpv}
ffmpeg=${FFMPEG_BIN:-ffmpeg}
work=$(mktemp -d "${TMPDIR:-/tmp}/cinema-glow-test.XXXXXXXX")
trap 'rm -rf "$work"' 0
trap 'exit 1' HUP INT TERM
config=$work/mpv-config
export CINEMA_GLOW_BUILD_DIR=${CINEMA_GLOW_BUILD_DIR:-"$work/build"}
mpv_plugin=$(sh "$root/mpv/rust/build-unix.sh")
sh "$root/installer/install-mpv-unix.sh" --config-dir "$config" --plugin "$mpv_plugin"
printf '\nbenchmark=yes\n' >> "$config/script-opts/cinema-glow.conf"
"$ffmpeg" -hide_banner -loglevel error -f lavfi -i 'testsrc2=size=160x68:rate=25' \
    -t 2 -c:v mpeg4 -pix_fmt yuv420p "$work/test.mp4"
"$mpv" --config-dir="$config" --vo=null --no-audio --frames=4 "$work/test.mp4" >"$work/mpv.log" 2>&1 ||
    { cat "$work/mpv.log" >&2; exit 1; }
grep -F 'Cinema Glow mpv plugin initialized' "$work/mpv.log" ||
    { cat "$work/mpv.log" >&2; exit 1; }
# Verify an update does not overwrite the user’s script options or config.
printf '%s\n' 'vo=null' > "$config/mpv.conf"
cp "$config/script-opts/cinema-glow.conf" "$work/opts.before"
sh "$root/installer/install-mpv-unix.sh" --config-dir "$config" --plugin "$mpv_plugin"
cmp "$work/opts.before" "$config/script-opts/cinema-glow.conf"
grep -qxF 'vo=null' "$config/mpv.conf"
find "$config/scripts" -name 'cinema_glow.so.backup.*' | grep -q .
sh "$root/installer/install-mpv-unix.sh" --config-dir "$config" --uninstall
[ ! -e "$config/scripts/cinema_glow.so" ]
cmp "$work/opts.before" "$config/script-opts/cinema-glow.conf"
grep -qxF 'vo=null' "$config/mpv.conf"
sh "$root/vlc/build-unix.sh" "$@"
sh "$root/vlc/run-unix.sh" -I dummy --ignore-config --list >"$work/vlc-list.log" 2>&1 ||
    { cat "$work/vlc-list.log" >&2; exit 1; }
grep -F 'Cinema Glow ambient lighting' "$work/vlc-list.log" ||
    { cat "$work/vlc-list.log" >&2; exit 1; }
sh "$root/vlc/run-unix.sh" -I dummy --ignore-config --vout=dummy --no-audio --play-and-exit \
    -vvv "$work/test.mp4" >"$work/vlc-play.log" 2>&1 ||
    { tail -60 "$work/vlc-play.log" >&2; exit 1; }
grep -F 'Cinema Glow canvas 160x68, padding 0 x 12' "$work/vlc-play.log" ||
    { tail -60 "$work/vlc-play.log" >&2; exit 1; }
echo 'Passed: mpv initialization, mpv update preservation, VLC discovery and padding during playback.'
