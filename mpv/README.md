# Cinema Glow for mpv

Download the [latest release](../../../releases/latest). The Windows ZIP contains x86 and x64 plugins and an offline installer. The Linux x86-64 archive contains the native plugin and a user-local installer.

## Windows

Extract the mpv release ZIP, close mpv, and run `Install Cinema Glow.cmd`. The installer detects x86 or x64 from `mpv.exe`, installs the matching native DLL, and enables the required rendering options. For portable installs, select the executable beside `portable_config` if it is not discovered automatically.

The installer backs up `mpv.conf`, preserves unrelated options, and enables:

```ini
vo=gpu-next
border-background=color
```

Use a recent mpv build with C plugin support. Restart mpv and play a video whose aspect ratio leaves space around the picture.

## Linux

With a current Rust toolchain and native linker, run from the repository root:

```sh
sh installer/install-mpv-unix.sh
```

The installer uses `MPV_HOME` if set, otherwise `${XDG_CONFIG_HOME:-$HOME/.config}/mpv`. Pass `--config-dir "/path/to/config"` to use a separate or nonstandard configuration. It backs up an old plugin, leaves existing settings and script options alone, and never edits `mpv.conf`.

Add or update these global settings in that directory's `mpv.conf`:

```ini
vo=gpu-next
border-background=color
```

Build only with `sh mpv/rust/build-unix.sh`. It produces `mpv/rust/build/cinema_glow.so`. To install an existing binary, pass `--plugin /path/to/cinema_glow.so` to the installer. Do not mix plugin and player architectures.

## Customize the glow

Edit `script-opts/cinema-glow.conf` in the mpv configuration directory and restart mpv. Adjust `brightness` for color intensity and `spread` for how much glow reaches the outside of the fullscreen bars.

Set `preset=subtle`, `preset=balanced`, or `preset=vivid` to select a starting appearance. Explicit brightness, spread, and edge feather values override the preset regardless of their position in the file.

Set `mode=blurred` to mix a blurred extension of the video into the glow. Set `adaptive_brightness=yes` to make the glow respond gradually to scene brightness. Both default to off. Use `saturation=1.0` for the original color intensity or a value from 0 to 2. Set `warmth` from -1 to 1, with 0 neutral, negative values cooler, and positive values warmer. The existing `transition` and `cut_transition` options control transition times in seconds.

`edge_feather=2` softens the join on both sides of the video edge. It sets the inward width as a percentage of the picture dimension across the bar, capped by the size of the bar. Use a whole number from `0` to `4`. Set it to `0` for the original glow.

Set `detect_black_bars=yes` to fill stable black bars encoded in the picture, including when mpv has no outer margins. Detection supports a pair of bars on opposite edges at a time. Leave the setting at `no` to use only the margins mpv provides.

## Uninstall

To uninstall, remove `scripts/cinema_glow.so` from the selected configuration directory. Remove the optional script options only if you no longer want them. Also remove `vo=gpu-next` and `border-background=color` from `mpv.conf` if you added them only for Cinema Glow.

Cinema Glow is licensed under GPL-2.0-or-later. See [LICENSE](../LICENSE).
