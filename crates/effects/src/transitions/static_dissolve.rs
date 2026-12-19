//! The Static Dissolve: the change of story through the set's own snow —
//! the outgoing picture breaks up block by block into the aerial's
//! static, the storm thickest halfway across, and the incoming picture
//! gathers out of the same storm block by block. The blocks' size (the
//! grain), how much of the middle the storm takes, the static's
//! contrast against the mid grey, and the storm's seed are settings;
//! the storm is new every frame, as the broadcast's is.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const STATIC_DISSOLVE: &[Spec] = &[
    Spec::Number(
        c"grain",
        c"Grain",
        0.015,
        0.002,
        0.1,
        c"The static's block size, as a share of the frame's shorter side.",
    ),
    Spec::Number(
        c"storm",
        c"Storm",
        0.35,
        0.0,
        1.0,
        c"How much of the frame the static takes at its thickest, halfway across.",
    ),
    Spec::Number(
        c"contrast",
        c"Contrast",
        0.6,
        0.0,
        1.0,
        c"How far the static's specks swing either side of the mid grey.",
    ),
    Spec::Int(
        c"seed",
        c"Seed",
        1234,
        0,
        9999,
        c"The storm's seed: the same seed and the same progress draw the same storm, a different one a different storm.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Static {
    grain: f32,
    storm: f32,
    contrast: f32,
    seed: u32,
}

impl Static {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Static {
        let v = Vals::of(STATIC_DISSOLVE, get);
        Static {
            grain: v.f(c"grain").clamp(0.002, 0.1) as f32,
            storm: v.f(c"storm").clamp(0.0, 1.0) as f32,
            contrast: v.f(c"contrast").clamp(0.0, 1.0) as f32,
            seed: v.i(c"seed").clamp(0, 9999) as u32,
        }
    }

    /// A block's draw of the storm's field, 0 to 1: the same block, the
    /// same seed and the same progress draw the same.
    fn field(&self, salt: u32, bx: u32, by: u32, p: f32) -> f32 {
        let frame = self.seed ^ crate::add_noise::hash((p * 1024.0).round() as u32);
        0.5 + crate::add_noise::noise(frame ^ salt, bx, by, 0, false)
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming in)
    /// at the frame's `x`, `y`, in a frame `f` big, at progress `p`.
    fn pixel(&self, a: [f32; 4], b: [f32; 4], x: i32, y: i32, f: &Frame, p: f32) -> [f32; 4] {
        let g = (self.grain * f.w.min(f.h) as f32).round().max(1.0) as u32;
        let (bx, by) = (x as u32 / g, y as u32 / g);
        let d = p.clamp(0.0, 1.0);
        // The storm thickest halfway across, gone by both ends.
        let s = self.storm * 4.0 * d * (1.0 - d);
        let r = self.field(0, bx, by, d);
        if r < d {
            return b;
        }
        if r < d + s {
            // The set's own snow: a monochrome speck about the mid grey.
            let v = self.field(0x53e3d, bx, by, d);
            let gray = (0.5 + self.contrast * (v - 0.5)).clamp(0.0, 1.0);
            return [gray, gray, gray, 1.0];
        }
        a
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::StaticDissolve
}

/// Renders the Static Dissolve on the processor.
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
    let storm = Static::read(&|spec| spec.read(fx, time));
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
                storm.pixel(a[i], b[i], fx_, fy, &f, progress as f32)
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

/// The storm's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, grain: f64, storm: f64, contrast: f64, seed: f64| Preset {
        name,
        values: vec![
            ("grain", num(grain)),
            ("storm", num(storm)),
            ("contrast", num(contrast)),
            ("seed", num(seed)),
        ],
    };
    vec![
        w("Broadcast Snow", 0.015, 0.35, 0.6, 1234.0),
        w("Heavy Storm", 0.015, 0.6, 0.7, 1234.0),
        w("Fine Grain", 0.006, 0.3, 0.6, 777.0),
        w("Coarse Blocks", 0.05, 0.4, 0.8, 246.0),
        w("Old Aerial", 0.03, 0.5, 0.4, 901.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_storm() -> Static {
        Static::read(&|spec| spec.default())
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
        let storm = the_storm();
        let f = frame();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(storm.pixel(a, b, x, y, &f, 0.0), a, "x {x} y {y} at p 0");
                assert_eq!(storm.pixel(a, b, x, y, &f, 1.0), b, "x {x} y {y} at p 1");
            }
        }
    }

    #[test]
    fn the_middle_is_the_three_of_them() {
        let storm = the_storm();
        let f = frame();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        let (mut froms, mut tos, mut snow) = (0, 0, 0);
        for x in 0..f.w as i32 {
            for y in 0..f.h as i32 {
                let c = storm.pixel(a, b, x, y, &f, 0.5);
                if c == a {
                    froms += 1;
                } else if c == b {
                    tos += 1;
                } else {
                    snow += 1;
                }
            }
        }
        // Halfway: the storm takes about a third of the frame, the rest
        // split between the pictures — all three stand on the frame.
        assert!(snow > 0, "no static at the middle");
        assert!(froms > 0, "no outgoing picture at the middle");
        assert!(tos > 0, "no incoming picture at the middle");
    }

    #[test]
    fn the_static_is_about_the_mid_grey() {
        let storm = the_storm();
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        for x in 0..f.w as i32 {
            for y in 0..f.h as i32 {
                let c = storm.pixel(a, b, x, y, &f, 0.5);
                if c != a && c != b {
                    assert!(
                        (c[0] - c[1]).abs() < 1e-4 && (c[1] - c[2]).abs() < 1e-4,
                        "the static is monochrome: {c:?}"
                    );
                    assert!(
                        c[0] > 0.1 && c[0] < 0.9,
                        "the static is about the grey: {c:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_same_block_drew_the_same_speck() {
        let f = frame();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        // The grain is a share of the shorter side (90 × 0.05 = 4.5 →
        // 5 whole pixels): two points of the one 5-pixel block draw the
        // one speck.
        let coarse = Static {
            grain: 0.05,
            ..the_storm()
        };
        let (x, y) = (1, 1);
        let (x2, y2) = (3, 4);
        let c1 = coarse.pixel(a, b, x, y, &f, 0.5);
        let c2 = coarse.pixel(a, b, x2, y2, &f, 0.5);
        assert_eq!(c1, c2, "one block, one speck ({x},{y}) ({x2},{y2})");
    }

    #[test]
    fn the_storm_is_new_every_step() {
        let storm = the_storm();
        let f = frame();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        // The same block at two steps of the middle draws two specks of
        // its own (the broadcast's storm does not sit still).
        let mut both_snow = false;
        for x in 0..f.w as i32 {
            for y in 0..f.h as i32 {
                let c1 = storm.pixel(a, b, x, y, &f, 0.45);
                let c2 = storm.pixel(a, b, x, y, &f, 0.55);
                let snow1 = c1 != a && c1 != b;
                let snow2 = c2 != a && c2 != b;
                if snow1 && snow2 {
                    both_snow = c1 != c2;
                    if !both_snow {
                        panic!("the storm sat still at ({x},{y}): {c1:?}");
                    }
                    return;
                }
            }
        }
        assert!(both_snow, "no block was static at both steps");
    }
}
