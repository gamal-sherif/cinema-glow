# Release candidate verification — 0.3.0

## Completed locally

- Inspected source and removed active unsupported platform build paths, workflows and documentation.
- All shell scripts pass `sh -n`.
- Python packaging test passes: forward-slash ZIP members, required uninstall script, TAR contents, matching SHA-256 manifests, and rejection of mislabeled PE architecture. Test fixtures are synthetic header-only files, not runnable plugins.
- Linux mpv installer: install, update, backup, settings preservation and uninstall checked with the original supplied DLL-equivalent `.so` as a test fixture (no playback).
- YAML workflow parses; source package contains no prebuilt release archives or private Git metadata.
- Original SVG artwork and illustrative GIF generated. The GIF is not a real player recording.

## Not verified in this environment

Rust compiler, VLC development headers, mpv/VLC and Windows PowerShell are not installed here. Native Rust tests, C/Rust linking, Windows installer/updater execution, GitHub Actions execution, actual playback, and CPU/RAM/GPU benchmarks have not been run. The CI workflow is a proposed executable pipeline, not a certified green build. Do not advertise the release as tested until these gates pass. VLC 3.0.23 remains the exact supported Windows build, and software decoding remains required. No new release binaries are supplied.

## Required release gates

| Gate | Acceptance criteria |
|---|---|
| CI matrix | Windows x86/x64 and Linux x64/ARM64 all build; rendering tests and packaging tests pass; expected native exports and architecture verified. |
| mpv playback | A 2.35:1 video on 16:9 shows only margin glow; no glow with matching aspect ratio; resize, pause, seek, fullscreen, playlist, and close do not leave stale overlays or crash. |
| VLC playback | Plugin discovers and loads; no crash on supported 8-bit formats; center pixels unchanged; horizontal/vertical bands, scene changes, custom settings and aspect override work. |
| Install/update | Clean and portable Windows players; reject wrong architectures and unsupported VLC version; upgrades preserve unrelated preferences and backup existing plugin. Verify both Linux architectures. |
| Uninstall | Remove plugin and its VLC filter entry only; preserve unrelated filters, shared settings and backups. |
| Performance | Measure baseline vs glow at 1080p/4K, same hardware and playback configuration; publish CPU, RAM, dropped frames and GPU utilization, plus capture timing for mpv. No invented data. |
| Visual assets | Record real before/after on at least Windows and Linux. Keep concept GIF labeled if retained. |
| Packaging | Verify manifest on downloaded files; test extraction and offline installation on clean machines. |

See `benchmarks/README.md` for the measurement procedure. Publish the GitHub draft only after the above gates are met.
