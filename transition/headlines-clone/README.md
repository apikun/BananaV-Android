# headlines-clone

A BananaV project generator that rebuilds a television-news headlines
recap **1:1** — its band-wipe transitions, its background media and its
lower-third headlines as **editable Titles & Text** — from a frame-by-frame
study of the contributor's own recording. The generator is Rust: it emits
the JSON run script BananaV's command line takes (`bananav-cli run`,
see `docs/agents.md`), plus one `patch_project` step that carries the
transitions' Track Motion keyframes. Nothing of BananaV is linked; the
script drives the program through its own agent tools.

The transition being cloned is the two-band curtain the recording uses
between stories: a red band sweeps up from the bottom edge, a white band
chases it, the next story is revealed underneath as both leave through the
top, and the incoming headline rides the white band down into the lower
third. Every keyframe time here was measured from the recording's frames.

## The project it builds

| Track (top to bottom) | Carries |
|---|---|
| `Wipe titles` | The headline + NEWS chip riding in with each wipe (Track Motion keys slide them down) |
| `Wipe red` | A full-frame Solid Color event per wipe, sliding from below the screen to above it |
| `Wipe white` | The white band chasing the red one |
| `Lower thirds` | The static chip + headline per story — **edit these** |
| `Video 1` | The seven story clips, butt-jointed in the recording's own timing |
| `Audio 1` | The clips' sound |

Timings (recording seconds; the clone drops the recording's first 5 s and
everything from 83 s on):

| Story | Clip (s) | Wipe red enters | Headline settles |
|---|---|---|---|
| studio | 5.00 – 9.95 | — | — |
| EU airspace alert | 9.95 – 21.60 | 10.00 | 10.85 |
| AI safety warnings | 21.60 – 36.45 | 21.65 | 23.15 |
| Baby killer inquiry | 36.45 – 49.65 | 36.50 | 37.70 |
| Prince security review | 49.65 – 59.45 | 49.70 | 50.90 |
| UK employment | 59.45 – 72.45 | 59.50 | 61.05 |
| Emmy Awards 2026 | 72.45 – 83.00 | 72.50 | 73.50 |

Each wipe's band choreography is scaled to its own length: the red band
covers the screen 45 % into the wipe and is gone by 90 %; the white band
enters a third of the way in at the screen's bottom edge, rides there until
70 %, then accelerates away upward.

## Running it

You need: Rust (the generator), ffmpeg + Python with `opencv-python-headless`
and `numpy` (the clip cutter), and BananaV 0.4 or newer.

1. **Cut the clips.** The recording itself is not in the repository — the
   repository's rules allow open-licensed or original assets only, and the
   recording is broadcast footage the contributor supplied for their own
   study. Keep your copy of it local and run:

   ```bash
   python3 media-tools/extract_clips.py /path/to/recording.mp4 media/
   ```

   This writes `media/{studio,eu,ai,baby,prince,uk,emmy}.mp4` (640x360, 25 fps,
   with sound) and inpaints the baked lower thirds out of them, so the
   project's own editable titles replace them.

2. **Build the generator and emit the script.**

   ```bash
   cargo run --release -- --out headlines-clone.bvrun.json --media-dir media
   ```

3. **Build the project in BananaV.** From the same folder:

   ```bash
   bananav-cli run headlines-clone.bvrun.json --save headlines-clone.bvproj
   ```

   (On Windows `bananav-cli.exe`; elsewhere the BananaV program itself takes
   the commands.) Or let the generator drive it, with the media ids read
   from the program's output instead of assumed, and a render on top:

   ```bash
   cargo run --release -- --media-dir media \
       --exec /path/to/bananav-cli --project-out headlines-clone.bvproj \
       --render headlines-clone.mp4
   ```

4. **Open `headlines-clone.bvproj` in BananaV.** The seven stories are
   marked on the ruler. Play it: the wipes, the riding headlines and the
   lower thirds come from the project's own events.

## Editing the text

Every headline is a Titles & Text event — click one on the `Lower thirds`
track, edit its `text` parameter, done. The riding headline on
`Wipe titles` carries the same words for the wipe; edit it to match if you
change a story's headline. The NEWS chip is a Titles & Text event too, with
its `background` set and `Crop background to text` on.

Things worth knowing when you retune it:

- The project is 1920x1080 at 25 fps; the clips are 640x360 and fill the
  frame. Swap in better copies of the clips and everything else holds, as
  long as the cuts stay on the same times.
- Band colors (`RED`, `WHITE` in `src/edit.rs`) are video-range hex strings.
- The band motion is Track Motion with `Transform::y` keyframes in frame
  fractions, positive up (`/tracks/1/motion/keys/…` in the model).
- The headline's size is in points (a point is a 200th of the frame's
  height) and its `location` is normalized, 0,0 the lower-left corner.

## Layout of this folder

```
Cargo.toml              a standalone crate (an empty [workspace] keeps it
                        out of BananaV's own workspace and its CI)
src/edit.rs             the measured plan: segments, wipes, keyframes, tests
src/script.rs           the run-script emitter, with schema tests
src/main.rs             the CLI: --out/--media-dir/--exec/--project-out/--render
media-tools/            the clip cutter (ffmpeg + OpenCV), not committed media
```

## Attribution and clean-room notes

- The clips are cut from the contributor's own recording of BBC News
  output; broadcast footage is not an open asset, so the media stays out of
  the repository and `media-tools/extract_clips.py` rebuilds it from your
  local copy. Keep the result private or replace the clips with media you
  have the rights to publish.
- The wipe's design follows the broadcaster's on-air look; every number in
  `src/edit.rs` was measured from the recording the contributor supplied
  (the band trajectories at 10 fps, the settle times, the lower third's
  geometry), the way a viewer with a pause button would.
- The generator calls BananaV's published agent tools only
  (`docs/agents.md`); tool names, argument names, the tick rate
  (254,016,000,000 a second) and the Track Motion model follow
  `crates/ui-egui/src/agents` and `crates/timeline` of the repository this
  folder lives in.
