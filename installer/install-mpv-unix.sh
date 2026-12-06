#!/bin/sh
# Install payloads without replacing user options or touching global settings.
set -eu
case $(uname -s) in Linux) ;; *) echo 'This installer requires Linux.' >&2; exit 1 ;; esac
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
usage() { echo 'Usage: sh installer/install-mpv-unix.sh [--config-dir DIR] [--plugin FILE] [--uninstall]' >&2; exit 2; }
config=${XDG_CONFIG_HOME:-"$HOME/.config"}/mpv
# MPV_HOME, when set, overrides mpv’s normal configuration location.
config=${MPV_HOME:-"$config"}
plugin=
uninstall=no
while [ "$#" -gt 0 ]; do
    case $1 in
        --config-dir) [ "$#" -ge 2 ] && [ -n "$2" ] || usage; config=$2; shift 2 ;;
        --plugin) [ "$#" -ge 2 ] && [ -n "$2" ] || usage; plugin=$2; shift 2 ;;
        --uninstall) uninstall=yes; shift ;;
        *) usage ;;
    esac
done
if [ "$uninstall" = yes ]; then
    rm -f "$config/scripts/cinema_glow.so"
    printf 'Plugin removed. Existing mpv settings and backups were preserved.\n'
    exit 0
fi
[ -n "$plugin" ] || plugin=$(sh "$root/mpv/rust/build-unix.sh")
[ -f "$plugin" ] || { printf 'Plugin not found: %s\n' "$plugin" >&2; exit 1; }
mkdir -p "$config/scripts" "$config/script-opts"
destination=$config/scripts/cinema_glow.so
if [ -f "$destination" ]; then
    backup=$(mktemp "$destination.backup.XXXXXXXX")
    cp "$destination" "$backup"
    printf 'Previous plugin backed up: %s\n' "$backup"
fi
staged=$(mktemp "$config/scripts/.cinema-glow.XXXXXXXX")
trap 'rm -f "$staged"' 0
trap 'exit 1' HUP INT TERM
cp "$plugin" "$staged"
chmod 644 "$staged"
mv -f "$staged" "$destination"
options=$config/script-opts/cinema-glow.conf
if [ ! -e "$options" ] && [ ! -L "$options" ]; then cp "$root/mpv/script-opts/cinema-glow.conf" "$options"; fi
printf 'Installed: %s\n\nIn %s/mpv.conf, set:\n  vo=gpu-next\n  border-background=color\n' "$destination" "$config"
