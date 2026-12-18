# The newscast, rebuilt 1:1

How to rebuild a channel-headlines recap — the BBC News kind — in
BananaV, on the phone, with the kit 0.4.30 brings: the **News Wipe**
transition, the **news captions** of Titles & Text, and the **caption
bar** and **wall cells** of Picture In Picture. Every number below was
read frame by frame off a reference recording (640 × 360, 25 frames a
second), so a project built to it plays the recording's own cut, wipe
for wipe and caption for caption.

## The recording's shape

The part worth cloning runs from the 5th second (after the channel's
title card) to the 83rd (before its end card). Seven stories, six wipes
between them:

| # | Story | Recording time | Background | Headline |
|---|---|---|---|---|
| 1 | Studio | 5.00 – 9.95 | the anchor, no caption | — |
| 2 | EU airspace | 9.95 – 21.60 | night footage, one hard cut inside (16.88) | EU airspace alert |
| 3 | AI | 21.60 – 36.45 | AI motion graphics | AI safety warnings |
| 4 | Baby | 36.45 – 49.65 | a still photograph | Baby killer inquiry |
| 5 | Prince | 49.65 – 59.45 | dark stairs, then a scrum (cut at 55.4) | Prince security review |
| 6 | UK | 59.45 – 72.45 | a 4 × 4 wall of clips | UK employment |
| 7 | Emmy | 72.45 – 83.00 | awards-show audience | Emmy Awards 2026 |

Each clip is cut to start 0.05 s before its story's wipe arrives, so a
butt-jointed event never shows a frame of the next story ahead of its
bands. The wipes:

| Between | Red enters | Headline settles | Whole |
|---|---|---|---|
| 1 → 2 | 10.00 | 10.85 | ≈ 1.1 s |
| 2 → 3 | 21.65 | 23.15 | ≈ 1.1 s |
| 3 → 4 | 36.50 | 37.70 | ≈ 0.8 s |
| 4 → 5 | 49.70 | 50.90 | ≈ 1.1 s |
| 5 → 6 | 59.50 | 61.05 | ≈ 1.05 s |
| 6 → 7 | 72.50 | 73.50 | ≈ 1.04 s |

## The wipe, as the broadcast has it

- A **red panel** with a **white tail** sweeps up from the bottom edge
  and out through the top. The outgoing picture shows above it, the
  incoming one below the tail.
- The red panel **thins as it travels**: about a third of the frame
  entering, gone about seven tenths of the way through (Squeeze 1.4). It is **four fifths
  solid** — the outgoing picture keeps a ghost under it (Opacity 0.8).
- The white tail is plain, whole, about half the frame tall
  (White height 0.6); the edges are softened over a couple of pixels
  only (Softness 0.006).
- The colors, read off the frames: red **160, 0, 5**, white
  **235, 229, 226**.
- The motion runs ahead of a straight line (Ease: Fast start).

The News Wipe's own defaults are these. On the timeline a transition
about 26 frames long (1.05 s at 25) plays the broadcast's most common
one; the 3 → 4 wipe runs short, about 20 frames. The transition takes
the outgoing story's caption away with its picture; the incoming
headline belongs to the incoming clip, and so needs none of the wipe's
help — it shows as soon as the incoming picture does.

## Building it

1. **The media.** Import the recording once. Cut the seven clips of the
   table above onto a video track, butt-joined. (Their sound rides with
   them; the studio's narration carries over the cuts, as the
   broadcast's does.)
2. **The wipes.** On each of the six joins, put the **News Wipe**
   (Transitions › BananaV/Wipes) and take the **BBC News, Bottom Up**
   preset. Lengthen or shorten each to the table's whole — the wipe's
   progress spreads over the transition's length.
3. **The captions.** One Titles & Text event per story on a track
   above, spanning the story's clips (the EU airspace headline spans
   its two clips across the 16.88 cut). Take the **News lower third**
   preset and type the headline over its text. It sits at the frame's
   bottom left — 14.8 % in, the box's bottom 9 % from the frame's
   bottom — in white serif, its em about 12 % of the frame's height
   (size 23), like the broadcast's. (Where the phone has no Noto Serif
   the editor falls back to its own font, and the caption stays where
   it was.)
4. **The chip and the red bar.** The broadcast's mark sits above the
   headline: a **BBC NEWS** chip — three red boxes around the letters,
   NEWS beside them — 14 % in, its bottom a quarter of the frame from
   the bottom (size 10). The **News logo, white** and **News logo, red
   box** presets put a Titles & Text event there; the red box is the
   chip looked at from a step back. Beside both runs the **red bar**: a
   Solid Color clip taking Solid Color's **News caption bar red**
   preset for its color and Picture In Picture's **News caption bar,
   red** preset for its place — a stick half a percent of the frame
   wide, a fifth tall, from the chip's top to the headline's bottom,
   at 12.6 % in. (The broadcast also keeps a small mark at the frame's
   top left; the logo presets again, moved there, draw it.)
6. **The wall (story 6).** Sixteen short events, each a piece of your
   footage, one on each of sixteen tracks under the UK employment
   caption, each with Picture In Picture's **News wall cell** preset of
   its cell: a 4 by 4 grid of a quarter frame each. Let the pieces
   change from cell to cell and hold a few seconds, as the montage
   does; the broadcast swaps its clips in and out every few seconds.

## The wipe's settings, for matching any instance

| Setting | Meaning | Broadcast default |
|---|---|---|
| Direction | where the panels sweep from | Bottom to top |
| Red | the panel's color | 160, 0, 5 |
| Red height | its height entering, as a share of the frame | 0.30 |
| Squeeze | how fast it thins: 0 never, 1 gone at the end, 1.4 the broadcast's | 1.4 |
| Opacity | how solid it is over the outgoing picture | 0.8 |
| White | the tail's color | 235, 229, 226 |
| White height | the tail's height, as a share of the frame | 0.6 |
| Softness | the edges' feather, as a share of the frame | 0.006 |
| Ease | Linear, or Fast start (racing off) | Fast start |
