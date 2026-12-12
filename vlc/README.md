# Cinema Glow for VLC

Download the [latest release](../../../releases/latest). Use the VLC ZIP on Windows or the shared Cinema Glow archive on Linux.

## Windows

For a separate session, extract the package and run **Run Cinema Glow.cmd**. You can also drop a video onto the launcher. It selects an x86 or x64 plugin based on the VLC executable, checks module discovery against a temporary VLC copy, and stores that session's preferences in the temporary folder. The portable launcher targets the VLC 3.0 plugin interface. Playback compatibility across additional VLC 3.0 releases still needs verification.

To select a portable VLC executable explicitly, run `.\Install.ps1 -Player vlc -Portable -Executable 'C:\Apps\VLC\vlc.exe'` from the extracted package.

For a system installation on 32-bit or 64-bit **VLC 3.0.23**, close VLC, extract the ZIP, and run `Install Cinema Glow.cmd`. Accept the administrator prompt to copy the filter into VLC's plugin directory. The installer then enables Cinema Glow in your VLC settings. Open VLC normally.

Check **Help → About** first. The installer rejects other VLC versions because the plugin is built for the 3.0.23 plugin interface.

The filter uses CPU-accessible 8-bit 4:2:0 frames. The installer selects software decoding and preserves unrelated filters. Open VLC on the primary display to match the canvas aspect ratio. Use optional bar detection if the video fills the canvas and contains encoded black bars.

To rebuild on Windows, use Rust's Windows GNU target for the architecture, LLVM with Clang and LLD, the VLC 3.0.23 source headers, and MinGW-w64 headers already on disk:

```powershell
.\Build.ps1 -Architecture x64 -VlcHeaders C:\src\vlc\include -MingwHeaders C:\mingw\include -LlvmBin C:\llvm\bin
```

Use `-Architecture x86` for the 32-bit plugin.

## Linux

Use a native VLC **3.0.x** installation and development headers matching the installed player. Do not use VLC 4 headers. On Linux, use your distribution's VLC plugin development package (for example `libvlccore-dev` on Debian/Ubuntu). Run from the repository root:

```sh
sh vlc/build-unix.sh /path/to/matching/vlc/include
sh vlc/run-unix.sh "/path/to/video.mp4"
```

On Linux you can omit the path if the installed `vlc-plugin` pkg-config record finds it.

Close any existing VLC instance before testing. The launcher enables software decoding and Cinema Glow only for this invocation and does not edit preferences. Supply `CINEMA_GLOW_VLC_ASPECT=16:10` for a 16:10 canvas; the default is 16:9. Play a video with a different aspect ratio to see padding. App sandbox distributions (such as Flatpak or Snap) are not covered by the host-side launcher. No root installation is required.

The previous Linux archive was smoke-tested with VLC 3.0.24. Other VLC 3.0.x versions and distributions are not verified for the prebuilt binary; build from source if unsure.

## Customize the glow

Set environment variables before launching a **new** VLC process. Use whole numbers within each setting's range. Invalid settings fall back to defaults.

| Variable | Default | Effect |
|---|---:|---|
| `CINEMA_GLOW_VLC_BRIGHTNESS` | 60 | 0 is neutral; 100 is maximum edge intensity |
| `CINEMA_GLOW_VLC_PRESET` | balanced | Choose subtle, balanced, or vivid. Explicit brightness, spread, and feather settings override the preset. |
| `CINEMA_GLOW_VLC_MODE` | glow | Set to blurred to mix an extension of the picture with the glow. |
| `CINEMA_GLOW_VLC_ADAPTIVE_BRIGHTNESS` | 0 | Set to 1 to adjust glow brightness gradually with the scene. |
| `CINEMA_GLOW_VLC_SATURATION` | 100 | Color intensity from 0 to 200, with 100 neutral. |
| `CINEMA_GLOW_VLC_WARMTH` | 100 | Color temperature from 0 to 200, with 100 neutral and higher values warmer. |
| `CINEMA_GLOW_VLC_CUT_TRANSITION` | 0 | Scene-cut transition duration in milliseconds from 0 to 2000. Zero updates immediately. |
| `CINEMA_GLOW_VLC_SPREAD` | 22 | 0 fades to neutral; 100 keeps constant brightness across each band |
| `CINEMA_GLOW_VLC_EDGE_FEATHER` | 2 | Blends across the video edge. Use 0–4% of the picture dimension across the bar, capped by the bar size. Use 0 for the original glow. |
| `CINEMA_GLOW_VLC_DETECT_BLACK_BARS` | 0 | Set to 1 to fill paired black bars encoded in the video. |
| `CINEMA_GLOW_VLC_SMOOTHING` | 82 | 0 holds the palette until a large change; 100 updates immediately |
| `CINEMA_GLOW_VLC_ASPECT` | Display (Windows), 16:9 (Linux) | Override canvas ratio, e.g. 16:10 |

Linux example: `CINEMA_GLOW_VLC_BRIGHTNESS=75 CINEMA_GLOW_VLC_SPREAD=35 sh vlc/run-unix.sh video.mp4`

Windows PowerShell example (close existing VLC instances first):

```powershell
$env:CINEMA_GLOW_VLC_BRIGHTNESS = '75'
$env:CINEMA_GLOW_VLC_SPREAD = '35'
& 'C:\Program Files\VideoLAN\VLC\vlc.exe' 'C:\Videos\movie.mp4'
```

The Windows system installer checks for VLC 3.0.23. The portable launcher checks module discovery on VLC 3.0. Both modes use software decoding for access to 8-bit frames. Set the environment variables before opening VLC.

To uninstall on Windows, delete `plugins\video_filter\libcinema_glow_plugin.dll` from the VLC installation folder. In `%APPDATA%\vlc\vlcrc`, remove `cinema-glow` from `video-filter` and change `avcodec-hw` back if you no longer need software decoding.

Cinema Glow is licensed under GPL-2.0-or-later. See [LICENSE](../LICENSE).
