# Building Cinema Glow

The build and install scripts do not download dependencies. Install the tools and headers listed below first. GitHub Actions installs its own build dependencies when the workflow runs.

## Requirements

- A current stable Rust toolchain (`rustc`).
- A native C compiler and linker.
  - Windows: a Rust toolchain and linker that match the target architecture. The VLC build also needs LLVM/Clang, LLD, and MinGW-w64 headers.
  - Linux: `cc`, plus VLC 3.0 plugin headers for the VLC plugin.
- VLC 3.0.x plugin headers that match the VLC version you are targeting. Do not use VLC 4 headers.
- Build for the same architecture as the player process.

## Windows

### mpv

Build the native DLL with Cargo:

```powershell
cd mpv\rust
cargo build --release
```

For 32-bit Windows with MSVC tools:

```powershell
cargo build --release --target i686-pc-windows-msvc
```

For GNU toolchains, use the matching target such as `i686-pc-windows-gnu` or `x86_64-pc-windows-gnu`. The Windows release packages rename or place the resulting DLL as `cinema_glow.dll` for the installer.

### VLC

`vlc\Build.ps1` links the Rust core with the C adapter. It expects VLC 3.0.23 headers, MinGW-w64 headers, and LLVM tools already on disk:

```powershell
.\vlc\Build.ps1 -Architecture x64 `
  -VlcHeaders C:\src\vlc\include `
  -MingwHeaders C:\mingw\include `
  -LlvmBin C:\llvm\bin
```

Use `-Architecture x86` for the 32-bit plugin.

## Linux

From the repository root:

```sh
# mpv plugin: outputs mpv/rust/build/cinema_glow.so
sh mpv/rust/build-unix.sh

# VLC plugin: pass matching VLC 3.0.x headers
sh vlc/build-unix.sh /path/to/vlc/include
```

On Linux, `vlc/build-unix.sh` can find headers through the `vlc-plugin` pkg-config record.

The build uses the architecture of the current shell. Do not mix plugin and player architectures.

## Install a local build

mpv, user-local:

```sh
sh installer/install-mpv-unix.sh
```

The installer uses `MPV_HOME` if set, otherwise `${XDG_CONFIG_HOME:-$HOME/.config}/mpv`. Pass `--config-dir` to choose another location, or `--plugin` to install an existing binary. It backs up an old plugin, preserves existing options and script options, and never edits `mpv.conf`.

VLC, temporary run without changing preferences:

```sh
sh vlc/run-unix.sh "/path/to/video.mp4"
```


## Tests and verification

Linux native smoke test, with mpv, VLC, and FFmpeg installed:

```sh
sh scripts/smoke-unix.sh /usr/include/vlc/plugins
```

This checks mpv plugin initialization, safe upgrade behavior, VLC plugin discovery, and VLC padding during playback. It does not check the visible desktop glow.

The GitHub Actions workflow builds and tests Windows and Linux.

## Package a release

Build into these directories (relative to a staging root):

```
binaries/
  windows-x86/    cinema_glow.dll, libcinema_glow_plugin.dll
  windows-x64/    cinema_glow.dll, libcinema_glow_plugin.dll
  linux-x86_64/   cinema_glow.so, libcinema_glow_plugin.so
  linux-aarch64/  cinema_glow.so, libcinema_glow_plugin.so
```

Then run:

```sh
python3 scripts/package.py --binaries binaries --output dist
(cd dist && sha256sum -c SHA256SUMS.txt)
```

The packager checks PE/ELF architecture and creates ZIPs with portable forward-slash paths. CI builds these artifacts from the tagged source, not from old binaries. Linux ARM64 is included when built. No release archives are committed to the source tree.

Run pure rendering tests with `sh scripts/test-rendering.sh` (or use the two `rustc --test` commands in CI on Windows) and package tests with `python3 -m unittest discover -s tests -p 'test_*.py'`. See [PUBLISH.md](PUBLISH.md).
