# Contributing

Keep native dependencies minimal. Use matching VLC 3.0.x headers, avoid changing shared player settings unnecessarily, and preserve the GPL-2.0-or-later license. Run the rendering and packaging tests in BUILDING.md. Include player version, OS, architecture, and a reproduction for playback fixes. Do not bundle locally built binaries in pull requests. CI creates fresh release artifacts from tags; a maintainer must validate visible playback before publishing the draft.
