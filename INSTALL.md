# Install Cinema Glow

[Back to Cinema Glow](README.md) · [Latest release](../../releases/latest)

## Download and install

Download the package for your player and platform, extract it, and follow the matching steps below. You don’t need build tools. macOS is not currently supported.

| Player | Platform | Download | Supported version |
| --- | --- | --- | --- |
| mpv | Windows x86 and x64 | [cinema-glow-mpv-windows.zip](../../releases/latest/download/cinema-glow-mpv-windows.zip) | Recent mpv with C plugin support |
| VLC | Windows x86 and x64 | [cinema-glow-vlc-windows.zip](../../releases/latest/download/cinema-glow-vlc-windows.zip) | **VLC 3.0.23 exactly** |
| mpv | Linux x86-64 | [cinema-glow-linux-x86_64.tar.gz](../../releases/latest/download/cinema-glow-linux-x86_64.tar.gz) | Recent mpv with C plugin support |
| VLC | Linux x86-64 | [cinema-glow-linux-x86_64.tar.gz](../../releases/latest/download/cinema-glow-linux-x86_64.tar.gz) | Matching VLC 3.0.x |
| mpv / VLC | Linux ARM64 | [cinema-glow-linux-aarch64.tar.gz](../../releases/latest/download/cinema-glow-linux-aarch64.tar.gz) | Built in CI; ARM64 desktop playback not verified |

The Windows packages contain both 32-bit and 64-bit plugins. The installer reads the player executable and copies the matching plugin automatically, including when a 32-bit player runs on 64-bit Windows.

### Windows: mpv

1. Close mpv.
2. Download `cinema-glow-mpv-windows.zip` and extract the whole archive.
3. Double-click `Install Cinema Glow.cmd`.
4. If mpv is portable and is not found automatically, select `mpv.exe` when asked.
5. Open mpv normally.

The installer backs up your existing configuration and enables `vo=gpu-next` and `border-background=color` in the global section of `mpv.conf`. It does not overwrite unrelated options.

### Windows: VLC

For an administrator-free session, run `Run Cinema Glow.cmd` from the extracted package or drop a video onto it. It uses a temporary copy of VLC and checks module discovery before starting playback. The launcher targets VLC 3.0. The steps below install the plugin into VLC itself.

1. Check **Help → About** in VLC. This package supports **VLC 3.0.23** only.
2. Close VLC.
3. Download `cinema-glow-vlc-windows.zip` and extract the whole archive.
4. Double-click `Install Cinema Glow.cmd` and accept the administrator prompt. Windows needs permission to copy the plugin into VLC's installation folder.
5. Open VLC normally.

The installer adds `cinema-glow` to VLC's existing filter list, enables software decoding so the filter can read video frames, and leaves unrelated filters alone. Use the primary display.

### Linux x86-64

Extract the archive:

```sh
tar -xzf cinema-glow-linux-x86_64.tar.gz
cd cinema-glow-linux-x86_64
```

For mpv, install the included plugin into your user configuration:

```sh
sh installer/install-mpv-unix.sh --plugin "$PWD/mpv/cinema_glow.so"
```

Then add these global settings to the `mpv.conf` path printed by the installer:

```ini
vo=gpu-next
border-background=color
```

For VLC, start the player through the included launcher. It loads the plugin only for that run and does not change your VLC preferences:

```sh
sh vlc/run-unix.sh "/path/to/video.mp4"
```

For ARM64, substitute `aarch64` for `x86_64` in the archive and folder names. Other distributions may need a native build; see [BUILDING.md](BUILDING.md).

## Verify your download

Download [SHA256SUMS.txt](../../releases/latest/download/SHA256SUMS.txt) next to the archive, then check it.

On Windows PowerShell:

```powershell
Get-FileHash .\cinema-glow-mpv-windows.zip -Algorithm SHA256
```

Compare the output with the matching line in `SHA256SUMS.txt`. On Linux:

```sh
sha256sum --ignore-missing -c SHA256SUMS.txt
```

## How the glow works

The plugin samples the video frame, smooths a small grid of colors, and draws the result into the unused space around the picture. By default it fills the margins created by the player. To fill black bars encoded into the video, set `detect_black_bars=yes` for mpv or `CINEMA_GLOW_VLC_DETECT_BLACK_BARS=1` for VLC.

- mpv draws into its existing window margins.
- VLC pads a canvas to the primary display on Windows and uses a 16:9 canvas on Linux. Set `CINEMA_GLOW_VLC_ASPECT=16:10` for a 16:10 display.

mpv options are in [mpv/README.md](mpv/README.md). VLC options are in [vlc/README.md](vlc/README.md).

## Troubleshooting

**No glow appears**

Use a video whose aspect ratio differs from the window or display. A 16:9 video on a 16:9 screen has no free space. Also check that the player is not cropping or stretching the video to fill the screen.

For mpv, confirm `vo=gpu-next` and `border-background=color` are set globally and that you are using a recent mpv build with C plugin support. For VLC on Windows, confirm the exact version is 3.0.23 and that software decoding is enabled.

**The Windows installer cannot find the player**

Close the player first, then run the installer again. For portable mpv, choose the `mpv.exe` that sits next to `portable_config`.

**VLC says the version is not supported**

The Windows VLC plugin is built for VLC 3.0.23. Install that version or build the plugin for your VLC version from source.

**VLC on Linux does not show the glow**

Launch VLC with `vlc/run-unix.sh`, not from the normal application menu. The launcher sets `VLC_PLUGIN_PATH` and enables the filter for that run only.

## Updates and uninstall

On Windows, run the new release installer to upgrade; it verifies the staged DLL, backs up the previous binary, and preserves existing script options. To download and verify the latest stable release automatically, run the included updater with the GitHub repository owner/name:

```powershell
powershell -NoProfile -File .\Update.ps1 -Repository gamal-sherif/cinema-glow -Player mpv
```

Change `mpv` to `vlc` for VLC. It downloads and checks the release checksum, then extracts the archive; you explicitly launch the installer. Linux users can run `python3 installer/update-linux.py gamal-sherif/cinema-glow` (Python 3.12+) to download, verify and extract the correct release, then rerun the installer. No background updater is installed.

On Windows, run `Uninstall Cinema Glow.cmd` from the extracted package. On Linux, run `sh installer/install-mpv-unix.sh --uninstall` for mpv, or stop using the VLC launcher. Uninstall intentionally preserves shared player settings and backups to avoid overwriting unrelated changes. Optional manual cleanup:


**Windows mpv:** delete `scripts\cinema_glow.dll` from your mpv configuration folder (`%APPDATA%\mpv` or `portable_config`). Remove the `vo=gpu-next` and `border-background=color` lines from `mpv.conf` if you added them only for Cinema Glow. The optional settings file is `script-opts\cinema-glow.conf`.

**Windows VLC:** delete `plugins\video_filter\libcinema_glow_plugin.dll` from the VLC installation folder. In `%APPDATA%\vlc\vlcrc`, remove `cinema-glow` from `video-filter` and change `avcodec-hw` back if you no longer need software decoding.

**Linux mpv:** delete `scripts/cinema_glow.so` from your mpv configuration folder and remove the two settings from `mpv.conf`. The optional settings file is `script-opts/cinema-glow.conf`.

**Linux VLC:** the launcher does not install anything globally. Stop using it, or remove the extracted folder.

Building a plugin yourself? See [BUILDING.md](BUILDING.md).
