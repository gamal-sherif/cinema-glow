# mpv Rust implementation

This plugin uses the native mpv C plugin interface. It reads the frame data from the host reply and keeps at most one request in flight.

On Windows, run cargo build --release using a Rust toolchain and linker that match the target architecture. For 32-bit Windows with MSVC tools, use cargo build --release --target i686-pc-windows-msvc. For GNU toolchains use the corresponding i686-pc-windows-gnu or x86_64-pc-windows-gnu target.

On Linux, run sh build-unix.sh with the local Rust compiler and linker to build for the current architecture.

Temporarily add benchmark=yes to cinema-glow.conf to log capture request-to-reply timings at the end of playback.
