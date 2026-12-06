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


To uninstall, remove `scripts/cinema_glow.so` from the selected configuration directory. Remove the optional script options only if you no longer want them. Also remove `vo=gpu-next` and `border-background=color` from `mpv.conf` if you added them only for Cinema Glow.

Cinema Glow is licensed under GPL-2.0-or-later. See [LICENSE](../LICENSE).
