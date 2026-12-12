# Changelog

## 0.4.0

- Fill stable black bars encoded in the picture with a shared detector in mpv and VLC, including debouncing, fade handling, and seek resets.
- Add subtle, balanced, and vivid presets plus edge feathering, blurred video extension, adaptive brightness, saturation, and warmth.
- Add an administrator-free portable VLC launcher and include it in the Windows VLC package.
- Let the installer use a locally built VLC plugin in a source checkout and improve missing-plugin guidance.
- Track the mpv Cargo lockfile for reproducible builds.
- See `VERIFICATION.md` for outstanding runtime validation.

## 0.3.0 — release candidate

- Focus support on Windows x86/x64 and Linux x86-64; Linux ARM64 source build and CI job.
- Add bounded VLC glow settings, rendering tests, CI builds, tag-based release packaging, portable ZIP names and SHA-256 verification.
- Add installer update/uninstall flows, performance measurement tools and project artwork.
- No new binaries are bundled with this source snapshot. See `VERIFICATION.md` for outstanding runtime validation.

## 0.2.0

- Native Rust mpv plugin, Rust/C VLC filter, offline Windows installers and Linux launchers.
