//! The CRT Power: the set switching off and on between the pictures —
//! the outgoing one collapses into a bright line at the middle (the
//! beam's lines piling up as the picture folds, it burning brighter as
//! it goes), the line flashes and cuts to black, and the incoming one
//! switches on out of the dark the same way, a bright line unfolding
//! into it. The line lies across the frame or runs down it; how much of
//! the transition the switching off takes, how hot the picture burns
//! into its line, and whether the set snaps shut or folds with ease
//! are all settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const CRT_POWER: &[Spec] = &[
    Spec::Choice(
        c"line",
        c"Line",
        &[c"Horizontal", c"Vertical"],
        0,
        c"Which way the line lies: horizontal (the picture folds up and down into it) or vertical (it folds left and right).",
    ),
    Spec::Number(
        c"offShare",
        c"Off share",
        0.5,
        0.2,
        0.8,
        c"How much of the transition the switching off takes (the switching on takes the same at the end; between the two, the set is dark).",
    ),
    Spec::Number(
        c"glow",
        c"Glow",
        2.0,
        0.0,
        4.0,
        c"How much brighter the picture burns as it collapses into its line (the beam's pile-up).",
    ),
    Spec::Choice(
        c"snap",
        c"Snap",
        &[c"Smooth", c"Quick"],
        0,
        c"Quick: the picture keeps its height most of the way and snaps shut at the end, the way a set switched off does.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Crt {
    vertical_line: bool,
    off_share: f32,
    glow: f32,
    quick: bool,
}

impl Crt {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Crt {
        let v = Vals::of(CRT_POWER, get);
        Crt {
            vertical_line: v.i(c"line") != 0,
            off_share: v.f(c"offShare").clamp(0.2, 0.8) as f32,
            glow: v.f(c"glow").clamp(0.0, 4.0) as f32,
            quick: v.i(c"snap") != 0,
        }
    }

    /// The picture's place at the transition's progress `p`: `None` when
    /// the set is dark between the two; else how much of its fold the
    /// picture still has (`scale`, 0 the line, 1 the whole picture) and
    /// how much brighter it burns (`boost`, 1 as it is).
    fn phase(&self, p: f32) -> Option<(f32, f32)> {
        let off = self.off_share;
        let (q, coming) = if p < off {
            (p / off, false)
        } else if p > 1.0 - off {
            ((p - (1.0 - off)) / off, true)
        } else {
            return None;
        };
        // Quick: the height holds most of the way and snaps shut (and
        // the new picture snaps open and settles); smooth: an even fold.
        let q = if self.quick {
            if coming { q.sqrt() } else { q * q }
        } else {
            q
        };
        // The picture burns brighter as its lines pile into the fold.
        let mut boost = 1.0 + self.glow * if coming { 1.0 - q } else { q };
        // The line flashes brightest a moment before the set cuts — and
        // the new one's line kindles out of the dark.
        let flash = 0.12;
        boost *= if coming {
            (q / flash).clamp(0.0, 1.0)
        } else {
            ((1.0 - q) / flash).clamp(0.0, 1.0)
        };
        // The switching off folds the picture away (1 the whole
        // picture, 0 the line); the switching on unfolds it.
        let scale = if coming { q } else { 1.0 - q };
        Some((scale.clamp(0.0, 1.0), boost))
    }

    /// Whether the picture on show at progress `p` is the one coming in.
    fn coming(&self, p: f32) -> bool {
        p > 1.0 - self.off_share
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming in)
    /// at the frame's `x`, `y`, in a frame `f` big, at progress `p`.
    fn pixel(&self, a: &[[f32; 4]], b: &[[f32; 4]], f: &Frame, x: i32, y: i32, p: f32) -> [f32; 4] {
        let Some((scale, boost)) = self.phase(p) else {
            return [0.0, 0.0, 0.0, 1.0];
        };
        let pic = if self.coming(p) { b } else { a };
        // The axis the picture folds along: the line lies across the
        // frame (horizontal) and the height folds, or it runs down the
        // frame and the width folds.
        let (l, at) = if self.vertical_line {
            (f.w, x)
        } else {
            (f.h, y)
        };
        let l = l as f32;
        let half = l * 0.5;
        let signed = at as f32 - half;
        if signed.abs() > scale * half {
            return [0.0, 0.0, 0.0, 1.0];
        }
        // Where the folded line comes from along its axis: the picture
        // squeezed towards the middle, its two halves keeping their
        // sides.
        let src = (half + signed / scale.max(1e-6))
            .round()
            .clamp(0.0, l - 1.0) as i32;
        let i = if self.vertical_line {
            y as usize * f.w + src as usize
        } else {
            src as usize * f.w + x as usize
        };
        let mut c = pic[i];
        for v in &mut c[..3] {
            *v = (*v * boost).min(1.0);
        }
        c
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::CrtPower
}

/// Renders the CRT Power on the processor.
pub(super) fn render(fx: Fx, args: Props) -> OfxStatus {
    let time = args.dbl(kOfxPropTime, 0);
    let [x1, y1, x2, y2]: [c_int; 4] = args.ints(kOfxImageEffectPropRenderWindow);
    let scale: [f64; 2] = args.dbls(kOfxImageEffectPropRenderScale);
    let scale = scale.map(|v| if v > 0.0 { v } else { 1.0 });
    let Some(out) = fx.clip(kOfxImageEffectOutputClipName).image(time) else {
        return kOfxStatFailed;
    };
    let from = fx
        .clip(kOfxImageEffectTransitionSourceFromClipName)
        .image(time);
    let to = fx
        .clip(kOfxImageEffectTransitionSourceToClipName)
        .image(time);
    for img in [&from, &to].into_iter().flatten() {
        if img.depth != out.depth || img.channels != out.channels {
            return kOfxStatErrImageFormat;
        }
    }
    let progress = fx.param(kOfxImageEffectTransitionParamName).f64_at(time);
    let crt = Crt::read(&|spec| spec.read(fx, time));
    let (origin, frame) = fx.frame();
    let par = if out.par > 0.0 { out.par } else { 1.0 };
    let f = Frame {
        w: (frame[0] * scale[0] / par).round().max(1.0) as usize,
        h: (frame[1] * scale[1]).round().max(1.0) as usize,
        par,
    };
    let at = (
        (origin[0] * scale[0] / par).round() as c_int,
        (origin[1] * scale[1]).round() as c_int,
    );
    let (a, b) = (Buf::read(from.as_ref()), Buf::read(to.as_ref()));
    let (a, b) = (framed(&a, at, &f), framed(&b, at, &f));
    drop(from);
    drop(to);
    let out_straight = out.channels == 4 && out.unpremultiplied;
    let columns = x1.max(out.bounds[0])..x2.min(out.bounds[2]);
    let fill = |y: c_int| {
        let Some(row) = out.row(y) else { return };
        let fy = y - at.1;
        for x in columns.clone() {
            let fx_ = x - at.0;
            let mut c = if fx_ < 0 || fy < 0 || fx_ >= f.w as c_int || fy >= f.h as c_int {
                [0.0; 4]
            } else {
                crt.pixel(&a, &b, &f, fx_, fy, progress as f32)
            };
            if out_straight && c[3] > 0.0 {
                c = [c[0] / c[3], c[1] / c[3], c[2] / c[3], c[3]];
            }
            // SAFETY: a row the output has, a column inside its bounds.
            unsafe { crate::colors::put_pixel(&out, row, x, c) };
        }
    };
    for_rows(y1.max(out.bounds[1])..y2.min(out.bounds[3]), &fill);
    drop(out);
    kOfxStatOK
}

/// The set's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, line: f64, off: f64, glow: f64, snap: f64| Preset {
        name,
        values: vec![
            ("line", num(line)),
            ("offShare", num(off)),
            ("glow", num(glow)),
            ("snap", num(snap)),
        ],
    };
    vec![
        w("Television, Switch Off", 0.0, 0.5, 2.0, 0.0),
        w("Quick Snap", 0.0, 0.5, 2.5, 1.0),
        w("Monitor, Slow Burn", 0.0, 0.62, 3.0, 0.0),
        w("Vertical Line", 1.0, 0.5, 2.0, 0.0),
        w("Small Screen", 0.0, 0.4, 0.8, 0.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_crt() -> Crt {
        Crt::read(&|spec| spec.default())
    }

    fn frame() -> Frame {
        Frame {
            w: 160,
            h: 90,
            par: 1.0,
        }
    }

    #[test]
    fn the_pictures_stood_whole_at_the_ends() {
        let crt = the_crt();
        let f = frame();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        let (pa, pb) = (vec![a; f.w * f.h], vec![b; f.w * f.h]);
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(crt.pixel(&pa, &pb, &f, x, y, 0.0), a, "x {x} y {y} at p 0");
                assert_eq!(crt.pixel(&pa, &pb, &f, x, y, 1.0), b, "x {x} y {y} at p 1");
            }
        }
    }

    #[test]
    fn the_set_is_dark_between_the_two() {
        let mut crt = the_crt();
        crt.off_share = 0.4;
        let f = frame();
        let white = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // The switching off takes two fifths and the switching on the
        // same: between them, the set is dark.
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(
                    crt.pixel(&white, &white, &f, x, y, 0.5),
                    [0.0, 0.0, 0.0, 1.0],
                    "x {x} y {y}"
                );
            }
        }
    }

    #[test]
    fn the_collapsing_picture_burns_brighter_and_the_edges_go_dark() {
        let crt = the_crt();
        let f = frame();
        let a = vec![[0.5, 0.5, 0.5, 1.0]; f.w * f.h];
        // A quarter of the way off: the middle row of the picture is
        // brighter than it was; the frame's top edge is dark (the
        // picture has folded in past it).
        let mid = crt.pixel(&a, &a, &f, 80, 45, 0.25);
        assert!(mid[0] > 0.5, "{mid:?}");
        let top = crt.pixel(&a, &a, &f, 80, 0, 0.25);
        assert_eq!(top, [0.0, 0.0, 0.0, 1.0], "{top:?}");
    }

    #[test]
    fn the_folded_line_still_is_the_picture() {
        let crt = the_crt();
        let f = frame();
        // A quarter of the way in (a quarter of the off phase — its
        // halfway), the fold's middle shows the picture's own middle
        // row, brighter by the glow (1 + 2 × ½, capped at the white).
        let a = vec![[0.2, 0.4, 0.6, 1.0]; f.w * f.h];
        let mid = crt.pixel(&a, &a, &f, 80, 45, 0.25);
        let boost = crt.phase(0.25).unwrap().1;
        assert!((mid[2] - (0.6 * boost).min(1.0)).abs() < 1e-4, "{mid:?}");
        assert!(boost > 1.5, "{boost}");
    }

    #[test]
    fn the_vertical_line_folds_the_width() {
        let mut crt = the_crt();
        crt.vertical_line = true;
        let f = frame();
        let a = vec![[0.5, 0.5, 0.5, 1.0]; f.w * f.h];
        // The frame's left edge is dark a quarter of the way off; the
        // middle column stands, brighter.
        let left = crt.pixel(&a, &a, &f, 0, 45, 0.25);
        assert_eq!(left, [0.0, 0.0, 0.0, 1.0], "{left:?}");
        let mid = crt.pixel(&a, &a, &f, 80, 45, 0.25);
        assert!(mid[0] > 0.5, "{mid:?}");
    }
}
