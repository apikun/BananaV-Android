//! The Ink Bleed: the change of picture spreading like a wash across
//! the paper — an advancing front whose edge is ragged the way ink's
//! is, the grain of the paper deciding where it runs ahead and where it
//! lags, the next picture standing behind it as it passes. The front's
//! direction (across the frame or out from its middle), how ragged its
//! edge runs, the grain's size, the feather of the wet edge and the
//! grain's seed are all settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const INK_BLEED: &[Spec] = &[
    Spec::Choice(
        c"direction",
        c"Direction",
        &[
            c"Left to right",
            c"Right to left",
            c"Top to bottom",
            c"Bottom to top",
            c"Out from the middle",
        ],
        0,
        c"Which way the ink spreads, and where the next picture is revealed from.",
    ),
    Spec::Number(
        c"roughness",
        c"Roughness",
        0.25,
        0.0,
        0.5,
        c"How far the front's edge swings ahead and behind a straight line, as a share of the frame's travel.",
    ),
    Spec::Number(
        c"grain",
        c"Grain",
        0.02,
        0.004,
        0.1,
        c"The paper's grain, as a share of the frame's shorter side: the size of the clumps the edge breaks into.",
    ),
    Spec::Number(
        c"softness",
        c"Softness",
        0.02,
        0.0,
        0.1,
        c"How far the wet edge feathers over, as a share of the frame's travel.",
    ),
    Spec::Int(
        c"seed",
        c"Seed",
        7,
        0,
        9999,
        c"The grain's seed: the same seed draws the same edge, a different one a different edge.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ink {
    direction: i32,
    rough: f32,
    grain: f32,
    softness: f32,
    seed: u32,
}

impl Ink {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Ink {
        let v = Vals::of(INK_BLEED, get);
        Ink {
            direction: v.i(c"direction"),
            rough: v.f(c"roughness").clamp(0.0, 0.5) as f32,
            grain: v.f(c"grain").clamp(0.004, 0.1) as f32,
            softness: v.f(c"softness").clamp(0.0, 0.1) as f32,
            seed: v.i(c"seed").clamp(0, 9999) as u32,
        }
    }
}

/// A draw of the grain's field, 0 to 1: value noise, the field's
/// corners hashed and the pixel's value bilinear between them, in two
/// octaves — the coarse one for the clumps, the fine one for the specks.
fn field(seed: u32, x: i32, y: i32, g: f32) -> f32 {
    let octave = |g: f32, seed: u32| {
        let gx = x as f32 / g;
        let gy = y as f32 / g;
        let (x0, y0) = (gx.floor() as u32, gy.floor() as u32);
        let (fx, fy) = (gx - x0 as f32, gy - y0 as f32);
        let draw =
            |dx: u32, dy: u32| 0.5 + crate::add_noise::noise(seed, x0 + dx, y0 + dy, 0, false);
        let (c00, c10, c01, c11) = (draw(0, 0), draw(1, 0), draw(0, 1), draw(1, 1));
        let top = c00 + (c10 - c00) * fx;
        let bottom = c01 + (c11 - c01) * fx;
        top + (bottom - top) * fy
    };
    let fine = g.max(1.0);
    let coarse = (fine * 3.0).max(fine);
    0.7 * octave(fine, seed) + 0.3 * octave(coarse, seed ^ 0x9e37_79b9)
}

/// Two pixels' share `k` of the second, channel by channel.
fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
}

impl Ink {
    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at the frame's `x`, `y`, in a frame `f` big, at progress
    /// `p`.
    fn pixel(&self, a: [f32; 4], b: [f32; 4], x: i32, y: i32, f: &Frame, p: f32) -> [f32; 4] {
        let p = p.clamp(0.0, 1.0);
        if p <= 0.0 {
            return a;
        }
        if p >= 1.0 {
            return b;
        }
        // How far along its travel the front has got at this pixel: a
        // share of the way across (or out from the middle), swinging
        // with the grain.
        let along = match self.direction {
            1 => 1.0 - (x as f32 / (f.w - 1).max(1) as f32),
            2 => y as f32 / (f.h - 1).max(1) as f32,
            3 => 1.0 - (y as f32 / (f.h - 1).max(1) as f32),
            4 => {
                let (cx, cy) = (f.w as f32 / 2.0, f.h as f32 / 2.0);
                let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
                d / (cx * cx + cy * cy).sqrt().max(1e-6)
            }
            _ => x as f32 / (f.w - 1).max(1) as f32,
        };
        let g = (self.grain * f.w.min(f.h) as f32).round().max(1.0);
        let n = field(self.seed, x, y, g);
        let v = along + self.rough * (n - 0.5);
        let t = p * (1.0 + self.rough) - self.rough / 2.0;
        if self.softness > 0.0 {
            let k = (t - v) / self.softness;
            mix(a, b, k)
        } else if v < t {
            b
        } else {
            a
        }
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::InkBleed
}

/// Renders the Ink Bleed on the processor.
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
    let ink = Ink::read(&|spec| spec.read(fx, time));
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
                let i = fy as usize * f.w + fx_ as usize;
                ink.pixel(a[i], b[i], fx_, fy, &f, progress as f32)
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

/// The ink's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w =
        |name: &'static str, direction: f64, rough: f64, grain: f64, soft: f64, seed: f64| Preset {
            name,
            values: vec![
                ("direction", num(direction)),
                ("roughness", num(rough)),
                ("grain", num(grain)),
                ("softness", num(soft)),
                ("seed", num(seed)),
            ],
        };
    vec![
        w("Ink, Left to Right", 0.0, 0.25, 0.02, 0.02, 7.0),
        w("Ink, Out from the Middle", 4.0, 0.3, 0.03, 0.02, 7.0),
        w("Rough Ink", 0.0, 0.4, 0.02, 0.01, 42.0),
        w("Fine Bleed", 0.0, 0.2, 0.006, 0.015, 13.0),
        w("Blotting Paper", 4.0, 0.35, 0.05, 0.06, 99.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_ink() -> Ink {
        Ink::read(&|spec| spec.default())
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
        let ink = the_ink();
        let f = frame();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(ink.pixel(a, b, x, y, &f, 0.0), a, "x {x} y {y} at p 0");
                assert_eq!(ink.pixel(a, b, x, y, &f, 1.0), b, "x {x} y {y} at p 1");
            }
        }
    }

    #[test]
    fn the_front_runs_across() {
        let ink = the_ink();
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        // A third of the way with a small roughness, the frame's left
        // edge has been passed (the ink came in from the left) and the
        // right edge has not.
        let mut ink = ink;
        ink.rough = 0.05;
        let p = 1.0 / 3.0;
        let left = ink.pixel(a, b, 0, 45, &f, p);
        let right = ink.pixel(a, b, 159, 45, &f, p);
        assert!(left[0] > 0.99, "{left:?}");
        assert!(right[0] < 0.01, "{right:?}");
    }

    #[test]
    fn the_edge_is_ragged() {
        let ink = the_ink();
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        // With the front's line standing at the frame's middle, the
        // ragged edge has the ink past it in some columns and not in
        // others: near the middle, both pictures and the feather
        // between them stand on the row.
        let p = 0.5;
        let mut darks = 0;
        let mut lights = 0;
        for x in (60..100).step_by(2) {
            let c = ink.pixel(a, b, x, 45, &f, p);
            if c[0] < 0.4 {
                darks += 1;
            } else if c[0] > 0.6 {
                lights += 1;
            }
        }
        assert!(darks > 0 && lights > 0, "the edge is a straight line");
    }

    #[test]
    fn the_spread_out_of_the_middle() {
        let mut ink = the_ink();
        ink.direction = 4;
        ink.rough = 0.05;
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        // A third of the way out from the middle: the frame's middle
        // has been passed, its corner has not.
        let p = 1.0 / 3.0;
        let mid = ink.pixel(a, b, 80, 45, &f, p);
        let corner = ink.pixel(a, b, 0, 0, &f, p);
        assert!(mid[0] > 0.99, "{mid:?}");
        assert!(corner[0] < 0.01, "{corner:?}");
    }

    #[test]
    fn the_same_seed_drew_the_same_edge() {
        let ink = the_ink();
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        let c1 = ink.pixel(a, b, 73, 41, &f, 0.5);
        let c2 = ink.pixel(a, b, 73, 41, &f, 0.5);
        assert_eq!(c1, c2);
        let mut other = ink;
        other.seed = 8;
        let c3 = other.pixel(a, b, 73, 41, &f, 0.5);
        // Two seeds' edges differ somewhere on the row; this pixel may
        // or may not be one of them, but across the row they must.
        let mut differ = false;
        for x in 0..f.w as i32 {
            if ink.pixel(a, b, x, 45, &f, 0.5) != other.pixel(a, b, x, 45, &f, 0.5) {
                differ = true;
                break;
            }
        }
        assert!(differ || c1 != c3, "the seed changed nothing");
    }
}
