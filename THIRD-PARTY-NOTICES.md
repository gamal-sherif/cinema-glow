# Third-party notices

Cinema Glow is an independent project. It is not affiliated with or endorsed by VideoLAN or the mpv project.

## Player software

Cinema Glow is a plugin that runs inside **VLC** or **mpv**. It does not include, modify, or redistribute the player source code or the player installers.

- **VLC** is developed by the VideoLAN project and is distributed under the GNU General Public License, version 2 or later. See <https://www.videolan.org/legal.html>.
- **mpv** is an independent free software project. See the mpv project for its licensing details.

The Windows VLC plugin in the release packages is built against VLC 3.0.23 plugin headers. Linux builds require matching VLC 3.0.x headers. The headers are used only at build time and are not included in the release archives.

## Runtime libraries

The plugins use the operating system and player APIs at runtime. The Windows VLC plugin imports a small set of symbols from `libvlccore` and the Windows C runtime. These libraries are supplied by the player or the operating system and are not redistributed here.

## Source code

The complete source for Cinema Glow, including the Rust core and the VLC C adapter, is in this repository. The release archives include the same GPL-2.0-or-later license as the source. See [LICENSE](LICENSE).

## Trademarks

VLC, VideoLAN, mpv, and other names are trademarks or project names of their respective owners. They are used here only to describe compatibility.
