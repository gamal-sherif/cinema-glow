# Publish Cinema Glow

1. Extract the source repository; copy its contents into your existing local Git clone (do not overwrite `.git`). Remove the old `.github/workflows/unix.yml`, `scripts/package-release.ps1`, and any obsolete tracked files. Review `git status` and `git diff`.
2. Commit and push to `main`. Confirm all four CI jobs pass (Windows x86/x64, Linux x86-64/ARM64). Do not attach older binaries to this version.
3. Complete the manual tests in `VERIFICATION.md` and record real benchmarks. Replace or supplement the illustrative animation with a real recording.
4. Create the version tag and push it:

```sh
git tag v0.3.0
git push origin v0.3.0
```

5. CI packages fresh binaries and creates a draft release with SHA-256 checksums. Review the artifacts, install on clean systems and publish the draft only after validation. If the tag or draft already exists, resolve that deliberately before rerunning; never overwrite a published release with different binaries.

Recommended repository description: Native ambient lighting for mpv and VLC, built with Rust and C.

Topics: `mpv`, `vlc`, `rust`, `c`, `ambient-lighting`, `video`, `windows`, `linux`.
