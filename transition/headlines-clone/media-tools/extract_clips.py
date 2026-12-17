#!/usr/bin/env python3
"""Cuts the seven background clips out of the source recording.

The clone's clips are 1:1 with the recording: every cut runs from 0.05 s
before the previous wipe settles (or from the recording's own start) to
0.05 s before the next wipe's red band enters, so the events placed
butt-jointed on one track play exactly the recording's content timing.
The band wipe baked into each clip's first second is meant to be there:
the project's own band events sweep over it. What is removed here is the
baked lower-third (the NEWS chip and the headline), because the project
replaces it with editable Titles & Text events — OpenCV inpaints the
region from the surrounding pixels, and the generated lower third covers
that region anyway.

Usage:
    python3 extract_clips.py <source-video> [out-dir]

Needs ffmpeg on the PATH and Python with OpenCV (cv2) and numpy:
    pip install opencv-python-headless numpy
"""

import os
import subprocess
import sys

import cv2
import numpy as np

# id, source start (s), source end (s), inpaint box (x1, y1, x2, y2) in the
# 640x360 frame, or None for the studio shot (it carries no lower third).
SEGMENTS = [
    ("studio", 5.00, 9.95, None),
    ("eu", 9.95, 21.60, (75, 250, 470, 332)),
    ("ai", 21.60, 36.45, (75, 250, 510, 332)),
    ("baby", 36.45, 49.65, (75, 250, 505, 332)),
    ("prince", 49.65, 59.45, (75, 250, 550, 332)),
    ("uk", 59.45, 72.45, (75, 250, 460, 332)),
    ("emmy", 72.45, 83.00, (75, 250, 550, 332)),
]


def run(cmd):
    print("+", " ".join(cmd), flush=True)
    subprocess.run(cmd, check=True)


def extract(src, out_dir, name, start, end, box):
    out_path = os.path.join(out_dir, f"{name}.mp4")
    tmp = os.path.join(out_dir, f".{name}-frames")
    os.makedirs(tmp, exist_ok=True)

    run([
        "ffmpeg", "-v", "error", "-y", "-ss", f"{start:.2f}", "-to", f"{end:.2f}",
        "-i", src, "-vf", "fps=25", os.path.join(tmp, "f_%05d.png"),
    ])

    frames = sorted(f for f in os.listdir(tmp) if f.endswith(".png"))
    if box is not None:
        x1, y1, x2, y2 = box
        mask = np.zeros((360, 640), np.uint8)
        mask[y1:y2, x1:x2] = 255
        for f in frames:
            img = cv2.imread(os.path.join(tmp, f))
            cv2.imwrite(os.path.join(tmp, f), cv2.inpaint(img, mask, 4, cv2.INPAINT_TELEA))
        print(f"  inpainted {len(frames)} frames ({name})")

    run([
        "ffmpeg", "-v", "error", "-y", "-framerate", "25", "-i",
        os.path.join(tmp, "f_%05d.png"), "-ss", f"{start:.2f}", "-to", f"{end:.2f}",
        "-i", src, "-map", "0:v:0", "-map", "1:a:0", "-c:v", "libx264",
        "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p",
        "-c:a", "aac", "-b:a", "96k", "-shortest", out_path,
    ])
    print(f"  wrote {out_path}")
    for f in os.listdir(tmp):
        os.remove(os.path.join(tmp, f))
    os.rmdir(tmp)


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    src = sys.argv[1]
    out_dir = sys.argv[2] if len(sys.argv) > 2 else "media"
    os.makedirs(out_dir, exist_ok=True)
    for name, start, end, box in SEGMENTS:
        print(f"== {name} {start:.2f} -> {end:.2f} s", flush=True)
        extract(src, out_dir, name, start, end, box)
    print("done: the clips are in", out_dir)


if __name__ == "__main__":
    main()
