# Changelog

What changed in each public build of BananaV. The
[Releases page](https://github.com/apikun/BananaV-Android/releases) has
the downloads, and each release's notes say how to install it.

## 0.4.35 — 2026-12-19

For Android (arm64-v8a and x86_64): four transitions more of the
channel's own — the hold's slip, the ink's wash, the lens's light, and
the strips' turns.

### Added

- **The Vertical Hold** — the set losing its sync: the picture rolls
  off the screen the way a slip of the vertical does (its own bottom
  following at its top, or black following it), the screen goes dark a
  beat while the signal is gone, and the next picture rolls into its
  place from beyond the edge (the roll's way, its share of the
  transition and the frame's repeat are settings; "Roll Down", "Clean
  Roll" and "Slow Slip" among the presets).
- **The Ink Bleed** — the change of picture spreading like a wash
  across the paper: an advancing front whose edge is ragged as the
  grain decides, the next picture standing behind it as it passes (the
  front's direction — across the frame or out from its middle — its
  roughness, the grain's size and seed, and the wet edge's feather are
  settings; "Ink, Out from the Middle", "Rough Ink" and "Blotting
  Paper" among the presets).
- **The Flare** — a light crossing the lens between the shots: a band
  of glare sweeps across the frame, brightening what it passes over,
  and the change of the two pictures happens whole under its brightest
  part, the next picture standing where the light has been (the light's
  colour, brightness, width, direction and way of speeding are
  settings; "Cool Light, Right to Left", "Soft Gleam" and "Hard Flash"
  among the presets).
- **The Slats** — the picture broken into upright strips that slip away
  one after another: each strip of the outgoing picture slides off its
  column and where it has left, the next picture stands (how many
  strips, which ways they slip, how much later each takes its turn, and
  whether they ease or run straight are settings; "Eight Slats, All
  Up", "Slow Blinds" and "Clean Split" among the presets).

## 0.4.34 — 2026-12-19

For Android (arm64-v8a and x86_64): four transitions more of the
channel's own — the set's switch, the aerial's storm, the test card's
bars, and the camera's whip.

### Added

- **The CRT Power**: the set switching off and on between the pictures —
  the outgoing one collapses into a bright line at the middle, burning
  brighter as its lines pile into the fold, cuts to black, and the next
  one kindles out of a line the same way (the line across the frame or
  down it, how much of the transition the switching off takes, how hot
  the picture burns, and whether the set snaps shut or folds with ease
  are settings; "Quick Snap" and "Monitor, Slow Burn" among the
  presets).
- **The Static Dissolve**: the change of story through the set's own
  snow — the picture breaks up block by block into the aerial's static,
  the storm thickest halfway across, and the next picture gathers out
  of it (the blocks' grain, the storm's size, the specks' contrast and
  the storm's seed are settings; "Heavy Storm", "Fine Grain" and "Old
  Aerial" among the presets).
- **The Test Card Wipe**: a curtain of the test card's bars sweeps
  across — the SMPTE seven at 75%, a plain white, or a colour of the
  channel's own — the change of the two pictures hidden whole under it,
  and the bars travel on past the frame leaving the next picture (the
  curtain's height, its edges' softness, its direction and its way of
  speeding are settings; "White Curtain, Down" and "Fast Bars, Left to
  Right" among the presets).
- **The Whip Pan**: the camera's whip between the shots — the pictures
  stand side by side as one strip, the frame slides across it
  quickening through the middle, and the speed smears it into streaks
  that settle out by the ends (which way the strip travels, how long
  the streaks run, and whether the slide whips, eases or runs straight
  are settings; "Hard Whip", "Smooth Slide" and "Clean Slide" among the
  presets).

## 0.4.33 — 2026-12-19

For Android (arm64-v8a and x86_64): the phone's renders on its own
chip from the start, and a render that finishes when the chip says no.

### Changed

- **The phone's renders go out on the chip's own encoder by default**:
  the render window opens with MediaCodec picked, where the versions
  before opened with the processor's — whose room a phone's memory
  barely has, and whose hour of work a phone's battery barely bears,
  where the chip's finishes in a fraction of both. The default the
  older versions saved for you (the processor's, picked for everyone)
  moves to the chip's once; a processor's encoder you pick yourself
  from there on stays yours. The desktop keeps the processor's, as
  VEGAS's does.
- **A render the chip's encoder refuses finishes anyway**: when the
  phone's MediaCodec will not take the render at its start — another
  app holding the encoder, a size it will not take, a chip that says
  no — the render is tried once more on the processor's and finishes,
  where before it ended in the error. The progress window reads the
  encoder the render really had.

## 0.4.32 — 2026-12-18

For Android (arm64-v8a and x86_64): the channel's own changes of
picture, and the encoder let go of the way the chip asks.

### Added

- **Three transitions of the channel**: the **Channel Flip**, the analog
  change of channel — a burst of the set's own snow takes the screen, a
  bright bar rolls up through it, and the next channel snaps in as the
  noise dies, the picture swapping where nobody can see it happen (the
  snow's solidity and its specks' size, the bar's brightness and its
  height are settings; "Weak signal" and "Break-up" among the
  presets). The **Glitch**, the digital break-up — the picture tears
  into slices that slip sideways, its colors pull apart, patches of
  the signal's own noise stand in where blocks gave up, and the next
  picture arrives broken the same way ("Tracking error" and "Datamosh"
  among the presets). And the **Sting**, the promo's change — the
  picture pushes in quickening, a flash of light crosses at the middle
  in the color chosen, and the next one settles back out of the same
  push ("Flash cut", "Warm flash" and "Push in" among the presets).
- **Crosstalk, an effect**: the analog broadcast's faults on any
  picture — a dim echo of it lagging behind it sideways (the aerial's
  echo), the channels' convergence drifting (the red and the blue echo
  at their own lags, apart from the green's), and the lines wobbling
  out of place as the sync slips, new in every frame or standing still
  ("Analog ghost", "Double vision" and "Bad aerial" among the
  presets).

### Fixed

- **Hardware rendering worked once and never again**: the phone's
  MediaCodec encoder was deleted while still running, the chip's
  session lingered, and the next render found no encoder of the
  phone's left to give until the app was killed (a running codec's
  delete can error besides). Both of the phone's encoders are stopped
  before they are let go of now, and every render after the first
  finds the hardware free.

## 0.4.31 — 2026-12-18

For Android (arm64-v8a and x86_64): the chip's own encoder, and the
wipe's edges where the tests told them to blend.

### Fixed

- **Renders ran on the software encoder, whatever the phone's chip
  could do** — MediaCodec took the first encoder of the phone's own
  list, which on some phones is the software one, and the interface
  listed the phone's encoders as the processor's ("CPU"). The phone's
  media services are asked now, through its MediaCodecList: the chip's
  own encoder is found, made by its name, and shown as the phone's own
  ("MediaCodec"), first in the MP4 templates' list — and the render's
  progress carries its real name (`c2.mtk.avc.encoder` and friends).
  HEVC and AV1 in 10 bits keep to the software encoder until a phone's
  own is known to take them.
- **The News Wipe ran at the wrong edge**: bottom to top revealed the
  next picture at the frame's top, left to right came from the right.
  The four directions run their own ways now, the panels' boundaries
  (red into white, the tail into the next picture) soften into each
  other as the broadcast's do, and the wipe's first frame no longer
  shades the entry edge. The tests watch the sides and both ends.

## 0.4.30 — 2026-12-18

For Android (arm64-v8a and x86_64): the news-headlines kit — the wipe
the BBC News headlines change stories with, the editable lower third
that goes beside it, and the wall of clips a story runs on — everything
a recap needs to be rebuilt 1:1 in the editor, on the phone.

### New

- **The News Wipe** (Transitions › BananaV/Wipes): a red panel with a
  white tail sweeps across the frame — up from the bottom, as the
  channel's headlines do — erasing the outgoing picture and its caption
  and revealing the incoming one behind the tail. Every measure of it is
  a setting: the two colors, the panels' heights, how much the red panel
  thins as it travels, how see-through it is, the softness of the edges,
  and whether it races off the way a broadcast's wipe does. The factory
  presets carry the BBC News look, its colors read frame by frame off
  the broadcast itself (red 160, 0, 5 at four fifths solid; white 235,
  229, 226; the red panel gone by the wipe's end; the whole change about
  a second long). It draws on the processor, so it renders on the phone.
- **The news captions**, as factory presets of Titles & Text:
  **News lower third** — the headline in white serif at the frame's
  bottom left, where the channel puts it; **News logo, white** and
  **News logo, red box** — the channel's mark at the top left, plain or
  in its red box. The text stays text: every headline is edited by
  typing over it.
- **The caption's red bar and the wall of clips**, as factory presets of
  Picture In Picture and Solid Color: **News caption bar, red** sets a
  Solid Color clip to the thin red stick beside the headline;
  **News wall cell 1–16** set sixteen clips to the cells of a 4 by 4
  grid, the montage a story's background runs on. Solid Color's new
  **News caption bar red** preset is the bar's color.
- **docs/NEWSCAST.md**: the recipe — the seven stories' timing, the
  wipes between them, the captions' measures — read frame by frame off
  the reference recording, so the recap is rebuilt 1:1 on the phone.

### Fixed

- The workspace and the app's version lines had stood at 0.4.4 through
  every build since; they follow the releases now (0.4.30, version
  code 30).

## 0.4.5 → 0.4.29 — the Android months in brief

Each release's own notes, with the downloads, are on the Releases page.

- **0.4.29** — the row the store gave survives to be opened.
- **0.4.28** — the render lands where the dialog pointed.
- **0.4.27** — dev mode's version line keeps a word, and the word sings back.
- **0.4.26** — the phone's hidden folders give the work up: saves and renders land where the user looks for them.
- **0.4.25** — the OpenFX misc set ported, and renders that fit a phone's memory and decode everywhere.
- **0.4.24** — the lights and lens set: Prism, Halation, Light Leaks, Duotone, Camera Shake.
- **0.4.23** — add-on packages: drop a file in a folder, Minecraft's way.
- **0.4.22** — the Preferences buttons that did nothing on the phone.
- **0.4.21** — the phone's folders take the save, and four of openfx-misc's effects.
- **0.4.20** — the NTSC effect (ntsc-rs, ported).
- **0.4.19** — plug-ins on the phone, the size in your hands, and the phone that starts at last.
- **0.4.18** — the Text box shows the text in every font.
- **0.4.17** — the text's FX opens the text.
- **0.4.16** — the app opens again.
- **0.4.15** — the phone's folders open.
- **0.4.14** — the picker no longer costs the session.
- **0.4.13** — the phone's own keyboard and picker.
- **0.4.12** — the keyboard stayed a keyboard.
- **0.4.11** — the program's keyboard on the phone; Pan/Crop's pinch; an edge a finger can catch.
- **0.4.10** — projects and renders save where the user looks for them, and the preview listens to the fingers.
- **0.4.9** — the finger's drop lands, and the text edit's keys on the bar.
- **0.4.8** — the phone's footage opens with FFmpeg, everything goes to the timeline.
- **0.4.7** — the files open, and the readers remember the copy.
- **0.4.6** — the files the dialog lists open now, and go to the timeline.
- **0.4.5** — the system's picker is retired: picking a file no longer kills the app.

## 0.4.4 — 2026-12-07

For Android (arm64-v8a and x86_64), on top of 0.4.3: the photo picker,
drag and drop from other apps, and a crash the user can actually read.

### New

- **The photo picker**: asks of pictures and videos alone (the media
  generator's images, a video-only import) open Android 13's own grid
  of the phone's media, the way the user suggested — no storage asked
  of anyone. Asks that also take sound or project files (Import Media)
  keep the picker of documents, which the photo picker does not serve.
- **Shared from other apps**: a video or a picture "shared" from a
  files' app or a gallery (Android's way of handing a file from one
  app to another) lands in the project's media — BananaV appears in
  the share sheet, and the document is copied into its own storage and
  imported. (A drag between windows is a View mechanism a native
  window has no views for; the share sheet is what Android gives
  instead, and it works from every app.)

### Fixes

- An exception a document's copy could leave behind (its name asked of
  the media store in vain) is cleared now; it would have refused every
  later call the editor makes to the system.
- **Crashes come with their story**: a run that ends on a fault leaves
  the panic's line and trace behind, and the editor shows it at its
  next start with a "Copy the report" button — the phone's own storage
  keeps the log files from a file manager's reach, so the report now
  reaches the person who can read it.

## 0.4.3 — 2026-12-07

For Android (arm64-v8a and x86_64), on top of 0.4.2: the system's
picker actually opens now, and the files a phone's storage keeps are
read through their descriptors.

### Fixes

- **The system's picker opens**: 0.4.2 asked the *Application* for the
  picker (a call that finds no method there), so BananaV's own dialog
  answered every ask instead. The ask now goes to the activity itself —
  the instance the window library keeps — and an exception a failed
  call leaves is cleared, where before it could refuse every later
  JNI call on the editor's thread.
- **Files from the phone's storage open**: the extractor takes the
  file by descriptor first (the program opens it, as every reader
  does) instead of by path, which some devices' libraries answer
  "not understood" (-10002) to; the path remains as the second way.
- Android 10's storage rules ask for the legacy flag
  (`android:requestLegacyExternalStorage`), granted in the manifest,
  for the paths BananaV's own dialog hands over.

## 0.4.2 — 2026-12-06

For Android (arm64-v8a and x86_64), on top of 0.4.1.

### Highlights

- **Phone footage opens**: the phone's own MediaCodec decoders — fed by
  the system's MediaExtractor — read MP4 and MOV with H.264, HEVC or AV1
  video and AAC sound, the recordings a phone makes. They are probed,
  decoded and played like any media the desktop's system codecs read,
  seeking through the keyframes as the timeline asks. Wider containers
  and codecs (WMV, MKV, AVI, AC-3, MP3 and friends) are still to come.
- **The system's picker**: asks for files open the system's own picker
  (the media picker among them) through the activity, instead of the
  dialog of BananaV's own; the picked documents are copied into the
  app's storage and handed to the editor as ordinary paths, so every
  reader works as it does. Folder picks and saves stay with BananaV's
  dialog — the system's picker hands back no paths to write to — and it
  takes over when the system picker cannot be asked.

### Everything that changed

- The decoders (`crates/mf/src/android.rs`): MediaExtractor demuxes the
  file, MediaCodec decodes its pictures and sound, and the output goes
  through the same `probe`, `VideoDecoder`, `AudioDecoder` and
  `PacketReader` surface the desktop's Media Foundation and FFmpeg
  implement — imports, thumbnails, playback and smart rendering all
  reach them without changes.
- The picker (`crates/ui-egui/src/file_dialog.rs`, `EditorActivity`):
  the activity launches `ACTION_OPEN_DOCUMENT` with the ask's kinds of
  files (one document or several), and its answers are copied into the
  app's storage under the documents' own names.

## 0.4.1 — 2026-12-06

For Android (arm64-v8a and x86_64), on top of the port of 0.4.0.

### Highlights

- **Rendering to MP4 on the phone**: the render's MP4 formats — H.264,
  HEVC, AV1, with AAC sound — are encoded by the phone's own MediaCodec,
  the chip's hardware encoders, and muxed by BananaV's MP4 writer, as on
  the desktop. The render dialog lists what the phone has, and the
  render's progress names the encoder it uses.
- **The whole screen**: the editor hides the system's bars while it
  works — the battery and the clock at the top, the navigation buttons
  at the bottom — and an edge swipe brings them back for a moment. The
  screen is kept awake through a render or a recording. The navigation
  bar's back button closes the editor's dialogs, as Escape does,
  instead of leaving BananaV in the middle of work.

### Everything that changed

- Android's encoders (`crates/mf/src/mediacodec.rs`): MediaCodec through
  the NDK, fed like Media Foundation's encoders are (4:2:0 frames, NV12
  or P010 for ten bits; interleaved floats), their packets into
  BananaV's own MP4 writer. H.264 and HEVC in hardware, AV1 and AAC
  where the phone has them; one keyframe every so many frames as the
  render asks, constant or variable bit rate, ten-bit HEVC in Main 10.
  The phone's decoders are still to come: footage of H.264 and AAC does
  not open yet (docs/ANDROID.md tells the whole story).
- The editor's activity (`EditorActivity`, in `android/app`): the
  system's bars hidden while the editor works, the screen kept awake,
  and the back button handed over as Escape.
- The pt-BR catalog completes the file dialogs' texts the port added
  (pt-BR is the one complete catalog, so its test holds it to every
  text): no files of this kind, the folder that cannot be read, "Usar
  esta pasta", and the button that takes the ticked files.
- Desktop CI is green again: the clippy 1.100 the port landed with
  (the file dialogs' dead code, twelve nested if let pairs, the sorts,
  the search, a type for the dialogs' answer work) — and, with the tests
  running at last, they pass.

## 0.4.0 — 2026-11-26

For Windows and Linux (x64 and ARM64) and, experimental, macOS (one app
for Apple's chips and Intel), and, experimental, Android (an APK for
arm64-v8a and x86_64).

### Highlights

- **267 new professional effects: Banana Split** — 147 video effects
  (light, color, distortions, blurs, stylized looks, time effects), 38
  generators and 82 transitions, with over 700 presets, drawn on the
  graphics card.
- **The preview's speed** from 0.25x to 4x, changed with K and L as it
  plays, voices keeping their pitch; sped-up events and fast playback stay
  smooth in 4K.
- **AI agents and a command line**: `bananav-cli` renders and edits
  projects from scripts, and `bananav mcp` lets AI agents such as Claude
  open, edit, render and save projects — the one open in the window too,
  with your Allow.
- **Faster, steadier renders**: no more crawl at the end of recordings
  whose sound outlasts the picture, no render left waiting for ever on a
  graphics card's encoder, and the computer kept awake while rendering.
- **SVG drawings, more MOV files** and phones' portrait videos standing
  up.
- **BananaV Mods** (Options › BananaV Mods…): BananaV's own extras, each
  switched on by you — the Track Select tools, envelope points selected
  with events, the Transform window, AI agents.

Everything else — the render's steadier ends, the interface's
smaller manners, the file types' new readers — is in the 0.4.0
release's own notes, on the Releases page.

## 0.3.0 — 2026-11-10

For Windows and Linux (x64 and ARM64) and, experimental, macOS (one app
for Apple's chips and Intel).

### Highlights

- **macOS, experimental.** One app for Apple's chips (M1 and later) and
  Intel Macs, macOS 11 and later, with video on the Mac's media engine,
  the interface on Metal and plug-ins from the Mac's folders. It is built
  and started on GitHub's Macs but not yet tried by us on our own: please
  tell us what works and what does not.
- **Smooth playback, 4K included.** A 4K 59.94 project at Best (Full)
  plays every frame, the interface taking a third of the time it took;
  heavy 4K parts no longer stall when they start, and picture and sound
  start together after a jump.
- **VST 2 and VST 3 plug-ins**, their editors inside the FX window,
  32-bit ones in a bridge of their own, each tried in a process of its own
  so that one that crashes never takes BananaV with it.
- **Starts that used to end early** (a graphics driver failing on
  DirectX 12) now switch to Vulkan or OpenGL by themselves.
- **Transform on the preview**: drag the picture to move, resize and turn
  it, with a Transform window beside the Explorer holding every control
  of the event.
- **Windows dock where you drop them**, as in other editors, or float in
  windows of their own on another monitor.
- **Updates from within BananaV**, and **18 more interface languages**,
  partly translated.

The macOS port's details, the playback work, the VST bridge,
the docked windows and the rest are in the 0.3.0 release's own
notes, on the Releases page.

## 0.2.0 — 2026-11-04

For Windows and Linux (x64 and ARM64), and the first with an installer for
Windows.

### Highlights

- **51 audio effects.** Equalizers (Modern Equalizer, Track EQ, Graphic, Parametric and Paragraphic EQ), dynamics (Compressor, Gate, Limiter, DeEsser, Multi-Band and Graphic Dynamics, Wave Hammer Surround), reverbs and delays, modulation (Chorus, Flanger, Phaser, Vibrato, Tremolo Pan, Amplitude Modulation), Distortion and Tube Stage, Vocal Strip, Pitch Shift, Time Stretch, Audio Restoration and the Express set, each with its panel and factory presets.
- **Compatible with `.veg` projects.** File › Open, File › Import and File › Export: tracks, events and takes, fades, transitions, audio effects, volumes, Pan/Crop with its masks, keyframes, Track Motion and busses. Import stays marked Experimental while real projects test it.
- **Color correction with LUTs.** Color Grading rebuilt: color wheels, curves, HSL curves, white balance, levels, tone and saturation, with Camera and Look LUTs from `.cube` files and Export LUT.
- **An installer for Windows.** Open it and follow the steps: BananaV goes to the Start menu, no administrator password needed. The zip stays for those who prefer not to install.
- **Pan/Crop rebuilt**, and compared frame by frame with reference renders.
- **Smooth playback.** The graphics card draws from the first frame, and a 1080p60 event with two effects plays at 60 frames a second, evenly, on about one processor core.

### Audio

- Each effect has its own panel, with sliders that reset on a double-click, and those drawn as curves (Graphic EQ, Graphic Dynamics, Distortion, Amplitude Modulation, Vibrato) have a graph editor.
- Pitch Shift, Time Stretch, Gapper/Snipper and Vibrato play on events, their sound made through the whole chain; in a track's or a bus's chain they let the sound through, and the FX window says so.
- Modern Equalizer: eight bands, with minimum and linear phase, oversampling, mid/side and per-channel routing.

### `.veg` projects

- Transitions come in with their settings and their progress envelopes; effect keyframes of every kind (numbers, points, colors, choices, with Bézier handles); effects switched off or placed before the Pan/Crop.
- Volume: each event's gain, Normalize, channels and phase; the tracks' volume, pan, envelopes and sends; the busses' faders, mute, solo, effects and envelopes.
- Video: velocity, Resample mode, Reduce Interlace, Undersample rate, Track Motion with its shadow, glow and 3D box, Parent Motion and compositing children.
- Export writes all of this except audio effect chains. Not imported yet: events of generated media, a transition at an event's end, and pan up and down.

### Color

- Older projects' Color Grading settings go back to their defaults.
- Lift and Gain eyedroppers, a neutral tone picker and a color selector; curve handles with Lock axis and Lock to grid.

### Pan/Crop

- An event's Pan/Crop is a box in its media's pixels; older projects come in as they were.
- Keyframes move along smooth paths with Smoothness; masks follow their keyframes, each with its own path settings.
- The rotation center can be dragged, the presets include the 1:1, 4:3, 16:9 and 1.85:1 shapes, and the menu resizes adjustment events to the project.

### Timeline and performance

- The Sharp curve is now 4p³ − 6p² + 3p in fades, envelopes and keyframes; snapping reaches 7 pixels; Esc stops playback; W and E go to the Trimmer's start and end.
- Peak files beside media (`.sfk`) give their waveforms without reading the sound.
- Effect shaders compile in the background in 6.5 s instead of 63 s, the window paints only when a frame is due, and the Explorer's tree no longer touches the disks every frame.


## 0.1.0 Ultra Alpha 2 — 2026-11-02

The second test build, for Windows and Linux (x64 and ARM64), and the first
with BananaV's source code public.

### Highlights

- **The source code is public.** BananaV is free software under the GPL, version 3 or later, and from this build on its source code is in this repository: the tag `v0.1.0-ultra-alpha.2` holds exactly the code these packages were built from. Read [AGENTS.md](https://github.com/acasoq-web/BananaV/blob/main/AGENTS.md) and [CONTRIBUTING.md](https://github.com/acasoq-web/BananaV/blob/main/CONTRIBUTING.md) to take part.
- **Third-party plug-ins, steady and fast.** Large packs of professional OFX plug-ins, with hundreds of effects in one file, now work. On Windows a plug-in that crashes is switched off instead of taking BananaV down, and one that needs a missing or mismatched library is skipped quietly instead of Windows showing an "Entry Point Not Found" box at every start.
- **Plug-ins on the graphics card.** Plug-ins that render with CUDA draw straight on NVIDIA cards: a 4K frame with a blur went from 180 to 80 ms. The on-screen controls plug-ins draw with OpenGL show over the preview.
- **Smooth playback through transitions.** No more stalls at a transition's start and end, and when effects are heavy the preview draws two frames at once.
- **Final Cut Pro 7 XML both ways.** BananaV opens other editors' XML files, including those that keep their media in bins, with transitions, stereo sound and each of a recording's audio streams, and writes them the way those editors read them. File › Open takes `.xml` and `.fcpxml` files.
- **DVD, Video CD and audio CD.** BananaV's own MPEG-2 and MPEG-1 encoders, DVD-Video authoring and burning, Video CDs and audio CD burning.
- **Tracking and stabilization.** Motion tracking, video and 360° stabilization, and slow motion and motion blur by optical flow.

The rest of the alpha's fixes are in its release's notes, on the
Releases page.

## 0.1.0 Ultra Alpha 1 — 2026-10-23

The first public test build: BananaV for Windows 10 and 11 (x64 and ARM64)
and Linux (x64 and ARM64, as AppImages), the packages only.
