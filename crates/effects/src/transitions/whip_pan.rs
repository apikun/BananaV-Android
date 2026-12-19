//! The Whip Pan: the camera whipping between the shots — the two
//! pictures stand side by side as one strip, the frame slides across it
//! quickening through the middle, and the speed smears the strip into
//! streaks that peak as the change passes and settle out by the ends.
//! Which way the strip travels, how long the streaks run, and whether
//! the slide whips, eases or runs straight are all settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const WHIP_PAN: &[Spec] = &[
    Spec::Choice(
        c"direction",
        c"Direction",
        &[c"Travel left", c"Travel right"],
        0,
        c"Which way the strip travels: the next picture comes in from the other side.",
    ),
    Spec::Number(
        c"blur",
        c"Blur",
        0.35,
        0.0,
        1.0,
        c"How long the streaks run at their longest, as a share of the frame's width.",
    ),
    Spec::Choice(
        c"ease",
        c"Ease",
        &[c"Whip", c"Smooth", c"Linear"],
        0,
        c"Whip: the slide dwells at both ends and tears through the middle, the way a camera's whip does; smooth: an even ease; linear: it runs the whole way at one pace.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Whip {
    left: bool,
    blur: f32,
    whip: i32,
}

impl Whip {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Whip {
        let v = Vals::of(WHIP_PAN, get);
        Whip {
            left: v.i(c"direction") == 0,
            blur: v.f(c"blur").clamp(0.0, 1.0) as f32,
            whip: v.i(c"ease"),
        }
    }

    /// How far the frame has slid along the strip at the transition's
    /// progress `p`: 0 over the outgoing picture, 1 over the incoming
    /// one. Whip: dwelling at both ends and tearing through the middle.
    fn eased(&self, p: f32) -> f32 {
        let g = match self.whip {
            1 => 2.0,
            2 => 1.0,
            _ => 3.0,
        };
        let p = p.clamp(0.0, 1.0);
        if p <= 0.5 {
            0.5 * (2.0 * p).powf(g)
        } else {
            1.0 - 0.5 * (2.0 * (1.0 - p)).powf(g)
        }
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at the frame's `x`, `y`, in a frame `f` big, at progress
    /// `p`: the strip's average over the streak the speed smears here.
    /// Near both ends, where the strip stands still and the streak is
    /// gone, the average is the picture itself.
    fn pixel(&self, a: &[[f32; 4]], b: &[[f32; 4]], f: &Frame, x: i32, y: i32, p: f32) -> [f32; 4] {
        let e = self.eased(p);
        let w = f.w as f32;
        let off = e * w;
        // The streak runs as the strip's speed does: short while the
        // whip dwells at the ends, longest halfway across, gone by both.
        let shape = match self.whip {
            1 => 1.25,
            2 => 1.0,
            _ => 1.5,
        };
        let bl = self.blur * w * (4.0 * p * (1.0 - p)).powf(shape);
        let taps = 12;
        let mut sum = [0.0f32; 4];
        for k in 0..taps {
            let t = (k as f32 / (taps - 1) as f32 - 0.5) * 2.0 * bl;
            let sx = if self.left {
                x as f32 + off + t
            } else {
                x as f32 - off + t
            };
            // The strip [from | to] as it travels left, [to | from] as
            // it travels right; its ends smear from the pictures' own
            // borders.
            let (pic, col) = if self.left {
                let sx = sx.clamp(0.0, 2.0 * w - 1.0);
                if sx < w { (a, sx) } else { (b, sx - w) }
            } else {
                let sx = sx.clamp(-w, w - 1.0);
                if sx < 0.0 { (b, sx + w) } else { (a, sx) }
            };
            let i = y as usize * f.w + col.round().clamp(0.0, (f.w - 1) as f32) as usize;
            for n in 0..4 {
                sum[n] += pic[i][n];
            }
        }
        std::array::from_fn(|n| sum[n] / taps as f32)
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::WhipPan
}

/// Renders the Whip Pan on the processor.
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
    let whip = Whip::read(&|spec| spec.read(fx, time));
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
                whip.pixel(&a, &b, &f, fx_, fy, progress as f32)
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

/// The whip's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, direction: f64, blur: f64, ease: f64| Preset {
        name,
        values: vec![
            ("direction", num(direction)),
            ("blur", num(blur)),
            ("ease", num(ease)),
        ],
    };
    vec![
        w("Whip, Travel Left", 0.0, 0.35, 0.0),
        w("Whip, Travel Right", 1.0, 0.35, 0.0),
        w("Hard Whip", 0.0, 0.65, 0.0),
        w("Smooth Slide", 0.0, 0.12, 1.0),
        w("Clean Slide", 0.0, 0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_whip() -> Whip {
        Whip::read(&|spec| spec.default())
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
        let whip = the_whip();
        let f = frame();
        let a = vec![[0.1, 0.2, 0.3, 1.0]; f.w * f.h];
        let b = vec![[0.9, 0.8, 0.7, 1.0]; f.w * f.h];
        let near = |x: [f32; 4], y: [f32; 4]| x.iter().zip(y).all(|(u, v)| (u - v).abs() < 1e-4);
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert!(
                    near(whip.pixel(&a, &b, &f, x, y, 0.0), a[0]),
                    "x {x} y {y} at p 0"
                );
                assert!(
                    near(whip.pixel(&a, &b, &f, x, y, 1.0), b[0]),
                    "x {x} y {y} at p 1"
                );
            }
        }
    }

    #[test]
    fn the_middle_smears_the_two_together() {
        let whip = the_whip();
        let f = frame();
        let a = vec![[0.0, 0.0, 0.0, 1.0]; f.w * f.h];
        let b = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // Halfway, the middle of the frame is streaks of both: darker
        // than the incoming picture, lighter than the outgoing one.
        let mid = whip.pixel(&a, &b, &f, 80, 45, 0.5);
        assert!(mid[0] > 0.05 && mid[0] < 0.95, "{mid:?}");
    }

    #[test]
    fn the_whip_dwells_at_the_ends() {
        let whip = the_whip();
        // A tenth of the way, the whip has barely moved off the outgoing
        // picture; a linear slide the same distance has moved its tenth
        // of the strip already.
        let e = whip.eased(0.1);
        assert!(e < 0.01, "{e}");
        assert_eq!(whip.eased(0.5), 0.5);
        let mut linear = whip;
        linear.whip = 2;
        assert!((linear.eased(0.1) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn travelling_right_comes_in_from_the_left() {
        let mut whip = the_whip();
        whip.left = false;
        whip.blur = 0.0;
        let f = frame();
        let a = vec![[0.2, 0.2, 0.2, 1.0]; f.w * f.h];
        let b = vec![[0.8, 0.8, 0.8, 1.0]; f.w * f.h];
        // Halfway with no blur: the frame's left half shows the
        // incoming picture (the strip travelled right), its right half
        // the outgoing one.
        let left = whip.pixel(&a, &b, &f, 40, 45, 0.5);
        let right = whip.pixel(&a, &b, &f, 120, 45, 0.5);
        assert!((left[0] - 0.8).abs() < 1e-4, "{left:?}");
        assert!((right[0] - 0.2).abs() < 1e-4, "{right:?}");
    }

    #[test]
    fn the_streaks_settle_by_the_ends() {
        let whip = the_whip();
        let f = frame();
        let a = vec![[0.3, 0.3, 0.3, 1.0]; f.w * f.h];
        let b = vec![[0.7, 0.7, 0.7, 1.0]; f.w * f.h];
        // A twentieth of the way the whip has barely left the outgoing
        // picture: its middle stands as it is, the streak still too
        // short to have swept the change across it (the frame's very
        // edge is where the strip's own border first peeks in).
        let near = whip.pixel(&a, &b, &f, 120, 45, 0.05);
        assert!((near[0] - 0.3).abs() < 0.05, "{near:?}");
    }
}
