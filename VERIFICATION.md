# Release verification

## v0.4.0

The [v0.4.0 release workflow](https://github.com/gamal-sherif/cinema-glow/actions/runs/48971461067) passed on Windows x86/x64 and Linux x86-64/ARM64, with rendering tests, packaging tests and native export checks. The [published release](../../releases/tag/v0.4.0) includes the Windows and Linux packages and a SHA-256 manifest; the downloaded assets matched the manifest. Build success does not establish desktop playback compatibility, so the manual gates below still need to be documented for this release.

## v0.3.0

The [v0.3.0 release workflow](https://github.com/gamal-sherif/cinema-glow/actions/runs/47697319975) passed on Windows x86/x64 and Linux x86-64/ARM64. The [published release](../../releases/tag/v0.3.0) includes the Windows and Linux packages and a SHA-256 manifest. Build success does not establish desktop playback compatibility.

### Local release-candidate checks

- Inspected source and removed active unsupported platform build paths, workflows and documentation.
- All shell scripts pass `sh -n`.
- Python packaging test passes: forward-slash ZIP members, required uninstall script, TAR contents, matching SHA-256 manifests, and rejection of mislabeled PE architecture. Test fixtures are synthetic header-only files, not runnable plugins.
- Linux mpv installer: install, update, backup, settings preservation and uninstall checked with the original supplied DLL-equivalent `.so` as a test fixture (no playback).
- YAML workflow parses; source package contains no prebuilt release archives or private Git metadata.
- The [README demo](README.md) is a recording of native plugin playback, not a substitute for the wider checks below.

### Manual verification still to document for v0.3.0

The release does not yet document clean-system install, update and uninstall results, desktop playback across the advertised platforms, or CPU/RAM/GPU benchmarks. Windows VLC requires version 3.0.23 with software decoding.

## Release checklist

| Gate | Acceptance criteria |
|---|---|
| CI matrix | Windows x86/x64 and Linux x64/ARM64 all build; rendering tests and packaging tests pass; expected native exports and architecture verified. |
| mpv playback | A 2.35:1 video on 16:9 shows glow with a soft video edge. Check subtitles spanning the seam with `gpu-next`. Confirm a matching aspect ratio has no glow and resize, pause, seek, fullscreen, playlist, and close leave no stale overlays. |
| VLC playback | Plugin discovers and loads; no crash on supported 8-bit formats; center pixels unchanged; horizontal/vertical bands, scene changes, custom settings and aspect override work. |
| Install/update | Clean and portable Windows players; reject wrong architectures and unsupported VLC version; upgrades preserve unrelated preferences and backup existing plugin. Verify both Linux architectures. |
| Uninstall | Remove plugin and its VLC filter entry only; preserve unrelated filters, shared settings and backups. |
| Performance | Measure baseline vs glow at 1080p/4K, same hardware and playback configuration; publish CPU, RAM, dropped frames and GPU utilization, plus capture timing for mpv. No invented data. |
| Visual assets | Capture real before/after playback on Windows and Linux; label the player, platform and version. |
| Packaging | Verify manifest on downloaded files; test extraction and offline installation on clean machines. |

See `benchmarks/README.md` for the measurement procedure. For future releases, complete the manual checks before publishing the draft.
