# Cinema Glow

**Give the black bars a glow.** Cinema Glow turns empty space around your video into soft ambient light that follows the scene. No LED strips, extra hardware, or separate app. Just a native plugin for **mpv** and **VLC**.

[**Download the latest release**](../../releases/latest) · [Installation guide](INSTALL.md) · [Build from source](BUILDING.md)

![Cinema Glow comparison: the same scene with Glow Off, then Glow On](assets/Cinema-Glow-Comparison.gif)

*Same scene, Glow Off → Glow On. The off view masks only the margins; the on view shows the original native-plugin recording.*

## What you get

- **Color that follows the scene.** The plugin samples the edges of the video and blends those colors into the surrounding margins. Smoothing keeps the glow steady between cuts.
- **A glow you can tune.** Adjust brightness, spread, and smoothing in the [mpv settings](mpv/README.md) or [VLC settings](vlc/README.md).
- **Offline playback.** No account, telemetry, or network requests during playback.

## Download and install

| Platform | Download | Notes |
| --- | --- | --- |
| Windows x86 / x64 | [mpv](../../releases/latest/download/cinema-glow-mpv-windows.zip) · [VLC](../../releases/latest/download/cinema-glow-vlc-windows.zip) | mpv needs C plugin support. VLC requires **3.0.23 exactly**. |
| Linux x86-64 | [mpv + VLC](../../releases/latest/download/cinema-glow-linux-x86_64.tar.gz) | Use mpv with C plugin support or a matching VLC 3.0.x build. |
| Linux ARM64 | [mpv + VLC](../../releases/latest/download/cinema-glow-linux-aarch64.tar.gz) | Built in CI; desktop playback not yet verified. |

On **Windows**, extract the ZIP and run **Install Cinema Glow.cmd**. On **Linux**, see the [player-specific steps](INSTALL.md#linux-x86-64) to install for mpv or use the VLC launcher. There is no macOS package.

**Try it:** Play a widescreen clip on a 16:9 display. If the video fills your window or the black bars are baked into the file, there’s no empty space for the glow to fill. See [troubleshooting](INSTALL.md#troubleshooting) if you don’t see it.

## Support Cinema Glow

Cinema Glow is free and open source. If it makes movie night a little better, you can support development by buying me a coffee. Thanks for trying it!

[![Buy Me a Coffee](https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png)](https://buymeacoffee.com/gamalsherii)

## Project links

[Release testing](VERIFICATION.md) · [Contributing](CONTRIBUTING.md) · [GPL-2.0-or-later license](LICENSE)
