# ffmpeg-sys-next-android

FFI bindings to FFmpeg's libraries, for the Android build alone — a copy
of the `ffmpeg-sys-next` fork (upstream lineage: meh's and Zhiming Wang's
[rust-ffmpeg-sys](https://github.com/zmwangx/rust-ffmpeg-sys), version
7.1.3, WTFPL) with its `build` feature, which compiles FFmpeg from source
in build.rs — statically, into the app's one library — driven by
cargo-ndk's environment on Android. The crate is renamed (from
`ffmpeg-sys-next`) only so it may stand beside the crates.io
`ffmpeg-sys-next` the desktop builds use: the desktop finds its FFmpeg
through pkg-config, the phone builds its own.

The FFmpeg it builds is FFmpeg's `release/7.1` branch
(<https://github.com/FFmpeg/FFmpeg>), LGPL-2.1-or-later, built with
`--disable-autodetect`: FFmpeg's own decoders and encoders only, no
external libraries, no GPL components. The recipe was taken from
FilmCraft's (MostafaXS1's artcraft-android) vendored copy of the same
fork.
