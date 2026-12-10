# BananaV on Android

BananaV runs on Android as one program: the same Rust workspace, the same
interface (egui, drawn through Vulkan or OpenGL ES with wgpu), the same
project model, the same keyboard-driven editing — the program's
`android_main` hands the system's NativeActivity to eframe and everything
above the window library runs as it does on the desktop. This document
says how the port works, how the APK is built, and what the phone leaves
out.

## What works

Everything of the editor itself:

- The full interface, with the four color schemes, all twenty-two
  languages, the dockable windows, the dialogs (drawn inside the main
  window on Android, where the system gives a program one window).
- The project model and editing: tracks, events, envelopes, keyframes,
  Pan/Crop, masks, groups, takes, multicam, markers, undo — everything in
  `crates/timeline`.
- BananaV's own effects: the 267 of Banana Split (147 video effects, 38
  generators, 82 transitions, over 700 presets), drawn on the graphics
  card through wgpu (Vulkan, OpenGL ES as the fallback), plus the color
  grading panel, video scopes and ACES 1.3 color management.
- The audio mixer: busses, assignable effect chains, automation, 5.1,
  loudness meters, beat detection — mixed by `crates/mixer` and played
  through AAudio (cpal's Android host).
- BananaV's own file formats: projects, `.veg` projects, EDL, Final Cut
  Pro XML and FCPXML, OpenTimelineIO; media of PNG, JPEG, TIFF, OpenEXR,
  DPX, Photoshop documents, WAV, Wave64, AIFF, FLAC, ProRes, QuickTime's
  Animation and uncompressed video.
- **Rendering to MP4**: H.264, HEVC or AV1 with AAC, through the phone's
  own MediaCodec encoders (see `crates/mf/src/mediacodec.rs`), muxed by
  BananaV's MP4 writer as on every other system; ProRes `.mov`, image
  sequences and audio files from BananaV's own encoders as well.
- **Opening media from the phone**: FFmpeg's own demuxers and decoders,
  compiled from source into the app (`crates/mf/src/ff`) — MP4 and MOV
  with H.264, HEVC or AV1 and AAC sound are probed, decoded and played,
  phone footage included, fragmented MP4 files and every container the
  system's extractor refuses on some devices ("not understood (-10002)")
  included. Files are picked with the system's own picker (the media
  picker among them) through the activity, and the picked documents are
  staged: each is copied once into the app's own storage (the files
  folder, which the system does not empty the way it empties the cache),
  the copy kept in a mapping beside it — a document asked again answers
  from the copy it already has, and a restarted program finds its copies
  still — and the copying runs on a thread of its own, so a video the
  size of a film never holds the editor's frames (the system reads a
  frozen program as a dead one). The staged copies are where the editor
  reads them as ordinary paths; folder picks and saves stay with the
  dialog of BananaV's own (the system hands back no paths to write to).
  Files on the shared storage read through the dialog open directly; a
  file the system's extractor refuses (a build without FFmpeg) opens
  from a copy in the app's folder instead.
- The command line and the MCP server for AI agents, in the same process
  (no window on the side — `bananav`'s arguments arrive the same way).

## What a phone leaves out

Where the desktop uses a system service Android does not have, the
feature answers `Unavailable` or stays desktop-only. Nothing crashes:
the interface says what cannot be done, as it does on a computer without
the hardware.

- **The desktop file dialogs** (`rfd`): the system has no desktop-style
  dialog a program may open; the system's picker and BananaV's own take
  their place (see above).
- **Wider decoding** (WMV, MPEG program streams, MKV, AVI, AC-3, MP3 and
  friends): MediaCodec reads what a phone reads — MP4/MOV with H.264,
  HEVC or AV1 and AAC —; the rest answers Unavailable, as a computer
  without FFmpeg does. The build is made with `--cfg bv_no_ffmpeg`, as a
  Linux build without FFmpeg is. ProRes and the rest of BananaV's own
  formats work throughout.
- **Disc burning** (DVD, Video CD, audio CD): no drive to burn to.
  `bv-platform::disc` answers without burners, as on a computer without
  one.
- **OpenFX plug-ins from the package**: the host looks in the program's
  own package (`lib/<abi>/`, the one place the system's loader opens code
  from — dlopen takes `package!/lib/<abi>/name.so`) and in the libraries'
  folder, and describes binaries in the program itself (a phone cannot
  start the child process a desktop scan describes in; the program cannot
  be started again). The sample plug-in (`Invert (example)`,
  `crates/ofx-example`) ships in the package and shows in the effects
  list like any other OFX plug-in. Plug-in files on the phone's storage
  cannot be loaded: Android blocks loading code the app could have
  written, so a plug-in for the phone is packaged into it. Bare binaries
  (`Name.ofx` without a bundle around it) are scanned on the desktop too.
- **VST 2 and VST 3 from files**: the hosts compile and scan, the
  settings' folder is the libraries' folder (empty, unless the packaging
  extracts its libraries — usually it does not: they stay in the
  package). A user's own audio plug-ins are a desktop matter for now.
  BananaV's own effects are built in and need none of this.
- **Screen capture** of displays, windows and cameras, and **MIDI**:
  no displays or MIDI devices on a phone; the lists come back empty.
- **Desktop file dialogs** (`rfd`): the system has no file dialog a
  program may open. BananaV's own dialog takes their place (see below).
- **CUDA, Direct3D, Media Foundation, ASIO, Core Audio**: Windows, macOS
  and NVIDIA paths, gated out as they already are on the systems that
  lack them.

## The whole screen

The editor's activity (`EditorActivity`, in `android/app`) hides the
system's bars while it works — the battery and the clock at the top, the
navigation buttons at the bottom — and they come back for a moment when
an edge is swiped. The screen is kept awake: a render or a recording is
not cut short by a nap. The navigation bar's back button reaches the
editor as Escape, which closes its dialogs; on the main screen Escape
does nothing, so back never leaves BananaV in the middle of work —
leaving is the system's Home and Recents buttons, as any app's.

## The interface's scale

A phone reports its screen's density, and at it the desktop-sized
interface is far past a small screen's glass: a Galaxy A06 5G's
720×1600 at the screen's own density would leave the editor about four
hundred points wide, too few for the menus, the toolbar and the
timeline. So on Android the interface draws at one point per screen
pixel, whatever the screen's density and whatever "Use High DPI
scaling" says (Options › Preferences › Display): on that phone a point
is then the size a desktop monitor's point is, and the whole interface
fits — landscape, 1600×720 points, is a small desktop window's worth,
and the portrait's 720 points of width still hold every panel. The cap
lives in `apply_look` (`crates/ui-egui/src/app/display.rs`); a denser
phone's points would be smaller than the desktop's, not larger.

## File dialogs

Android gives no program a file dialog, so `crates/ui-egui/src/
file_dialog.rs` holds BananaV's own: it lists one folder's folders and
files (filters applied), with the places a phone's files live at the top
(Home, Storage, Movies, Music, Pictures, DCIM, Download, Documents), a
name field when saving, ticked files when several are asked, and "Use
this folder" for folders. Every file ask goes through one module:

- The desktop keeps the system's dialogs (rfd), which answer at once.
- Android queues the dialog; the asking code either gave what to do with
  the answer (`pick_file_then` and friends: the work runs when the user
  is done) or reads it by a tag (`pick_file_tagged` + `take_files`: the
  code asks on the click and reads the answer on a later frame, when the
  interface comes round again — the desktop answers in the same frame,
  so both read the same).

The media files a phone keeps are read in place on the shared storage
(`/storage/emulated/0`): the app asks for `READ_MEDIA_VIDEO`,
`READ_MEDIA_AUDIO` and `READ_MEDIA_IMAGES` (older systems get
`READ_EXTERNAL_STORAGE`), and the microphone for Transport › Record.
The media read is asked at every opening of the editor until it stands
— a "no" at the first start left the phone's folders dark for good
before — and the explorer of BananaV's own offers its places (Storage,
DCIM, Download and the rest) whatever the read says, with a word of the
ask in the dialog while it waits and the way in (the system's settings)
when it was refused. Projects and renders live in the app's folder
(`HOME` points there), and files put there by the user (from a computer
over USB, say) are always visible.

## The app

`android/` holds the Gradle project: a thin `MainActivity` that asks for
the permissions and starts the system's `NativeActivity`, which loads
`libbananav.so` and calls its `android_main` (`apps/bananav`'s library).
`android_main` points `HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME` and
`TMPDIR` at the app's own folders — every part of BananaV that asks for
its settings, logs, cache and temp files finds them there — and hands
the app to the interface, which eframe needs to open the window.

The screen folds, the keyboard comes and goes, and the editor keeps
running: the activities take every `configChanges`, and a render
continues while the display answers something else. A file tapped in the
system's file manager (`Open with BananaV`) arrives as the activity's
data and opens as a project.

## Building

The APK builds on GitHub Actions on every push to `main` and every `v*`
tag (`.github/workflows/android.yml`): the Rust library cross-compiled
with cargo-ndk for `arm64-v8a` and `x86_64`, stripped, then Gradle's
`assembleDebug` and `assembleRelease`. The release APK is signed with
the debug keys so it installs directly. Locally:

```bash
# The Rust library (the NDK at $ANDROID_NDK_HOME, cargo-ndk installed):
cargo ndk \
  --target arm64-v8a --target x86_64 --platform 26 \
  --output-dir android/app/src/main/jniLibs \
  build --release --package bananav --lib

# The APK (Gradle 8.9, Java 17):
gradle -p android assembleDebug
# → android/app/build/outputs/apk/debug/app-debug.apk
```

A check without the NDK, from a computer without Android's tools:

```bash
RUSTFLAGS="--cfg bv_no_ffmpeg" cargo check \
  --target aarch64-linux-android --package bananav
```

## Notes for the port's own code

- The workspace's `unsafe_code = "deny"` holds: `android_main`'s module
  carries a scoped `allow`, with the reason written there.
- eframe 0.36 takes Android through `NativeOptions.android_app` (eframe
  asks for it when the event loop is built); the app reaches the UI
  crate through `bv_ui_egui::set_android_app`.
- The dialogs on Android are egui's own windows
  (`ctx.set_embed_viewports(true)`), as in the headless test harness —
  BananaV's `floating::Window` already has that path.
- The system's faces (Noto Sans CJK and the rest) come from
  `/system/fonts` — `crates/effects/src/fonts.rs` looks there on
  Android, so every interface language draws its letters.
- cpal 0.18 plays and records through AAudio; nothing of the mixer's
  code is Android-specific.
- ABI filters in `android/app/build.gradle.kts` and the CI's targets
  move together: a library missing for an ABI is an installer refusal,
  not a crash.
