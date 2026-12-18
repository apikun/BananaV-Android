//! The Glitch: the digital break-up — the picture tears into slices
//! that slip sideways, its colors pull apart, and patches of the
//! signal's own noise stand in where blocks of it gave up; at the
//! middle the picture is the next one, breaking up as it arrives, and
//! both ends come back whole. Every measure is a setting: how hard it
//! breaks, how many slices it tears into, how much of it stands as
//! blocks, how far the colors pull apart.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::add_noise::hash;
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const GLITCH: &[Spec] = &[
    Spec::Number(
        c"amount",
        c"Amount",
        0.6,
        0.0,
        1.0,
        c"How hard the picture breaks up at the middle of the change.",
    ),
    Spec::Number(
        c"slices",
        c"Slices",
        12.0,
        2.0,
        64.0,
        c"How many slices the picture tears into, each slipping on its own.",
    ),
    Spec::Number(
        c"blocks",
        c"Blocks",
        0.3,
        0.0,
        1.0,
        c"How much of the picture stands as patches of the signal's own noise.",
    ),
    Spec::Number(
        c"split",
        c"Split",
        0.3,
        0.0,
        1.0,
        c"How far the red and blue pull apart from the green, in pixels at the worst.",
    ),
];

/// The glitch's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glitch {
    amount: f64,
    slices: f64,
    blocks: f64,
    split: f64,
}

/// How wide the slices slip, as a share of the frame's width.
const SLIP: f32 = 0.08;

impl Glitch {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Glitch {
        let v = Vals::of(GLITCH, get);
        Glitch {
            amount: v.f(c"amount").clamp(0.0, 1.0),
            slices: v.f(c"slices").clamp(2.0, 64.0),
            blocks: v.f(c"blocks").clamp(0.0, 1.0),
            split: v.f(c"split").clamp(0.0, 1.0),
        }
    }

    /// How hard the break-up runs at the progress `p`: nothing at either
    /// end, hardest at the middle — the picture goes to pieces and comes
    /// back.
    fn force(&self, p: f32) -> f32 {
        force_of(p) * self.amount as f32
    }

    /// The pixel of the broken picture at `x`, `y` in a frame `f` big,
    /// of the source `pic` (a whole frame, rows from the bottom), at the
    /// progress `p`. The seed rides the progress, so the tearing is new
    /// in every frame.
    fn pixel(&self, pic: &[[f32; 4]], f: &Frame, seed: u32, x: u32, y: u32, p: f32) -> [f32; 4] {
        let i = self.force(p).clamp(0.0, 1.0);
        if i <= 0.0 {
            return pic[y as usize * f.w + x as usize];
        }
        // The row's slice slips sideways, its slip its own.
        let slices = self.slices.round().max(2.0) as u32;
        let slice = y * slices / f.h.max(1) as u32;
        let slip = (crate::add_noise::noise(hash(seed ^ 0x51ce_1234), slice, 7, 0, false) * 2.0)
            * SLIP
            * i
            * f.w as f32;
        // The colors pull apart: the red a hair further along the slip,
        // the blue against it, the green where the pixel stands.
        let split = self.split as f32 * i * f.w as f32 * 0.01;
        let px = |dx: f32| zoomed_at(pic, f, x as f32 + slip + dx, y as f32);
        let mut out = [
            px(split)[0],
            px(0.0)[1],
            px(-split)[2],
            pic[y as usize * f.w + x as usize][3],
        ];
        // Patches of the signal's own noise where blocks gave up: a
        // grid of cells, some of them flat noise by the block's share.
        if self.blocks > 0.0 {
            let cell = 24u32;
            let h = hash(hash(seed ^ 0xb10c_1234) ^ (x / cell));
            let h = hash(h ^ (y / cell).wrapping_mul(0x9e37_79b9));
            let pick = (h >> 8) as f32 / 16_777_216.0;
            if pick < self.blocks as f32 * i {
                let v = ((h >> 16) & 0xff) as f32 / 255.0;
                let patch = [v, v, v, out[3]];
                out = mix(out, patch, 0.85);
            }
        }
        out
    }
}

/// How hard the change runs of itself at the progress `p`: nothing at
/// either end, hardest at the middle.
fn force_of(p: f32) -> f32 {
    (4.0 * p * (1.0 - p)).clamp(0.0, 1.0).powf(0.75)
}

/// Pixel `x`, `y` of a frame picture (rows from the bottom), the last
/// column and row held.
fn zoomed_at(pic: &[[f32; 4]], f: &Frame, x: f32, y: f32) -> [f32; 4] {
    let (w, h) = (f.w as f32, f.h as f32);
    let x = x.clamp(0.0, w - 1.0);
    let y = y.clamp(0.0, h - 1.0);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (xi, yi) = (x0 as usize, y0 as usize);
    let (x1, y1) = ((xi + 1).min(f.w - 1), (yi + 1).min(f.h - 1));
    let at = |x: usize, y: usize| pic[y * f.w + x];
    let (a, b) = (at(xi, yi), at(x1, yi));
    let (c, d) = (at(xi, y1), at(x1, y1));
    std::array::from_fn(|k| {
        let top = a[k] + (b[k] - a[k]) * fx;
        let bottom = c[k] + (d[k] - c[k]) * fx;
        top + (bottom - top) * fy
    })
}

/// Two pixels' share `k` of the second, channel by channel.
fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::Glitch
}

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
    let glitch = Glitch::read(&|spec| spec.read(fx, time));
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
    // The picture goes out breaking up and comes in the same way: the
    // one before the halfway, the other after, each torn on its own.
    let seed = hash((progress * 4096.0).round() as u32);
    let pic = if progress < 0.5 { &a } else { &b };
    let p = if progress < 0.5 {
        progress as f32 * 2.0
    } else {
        (1.0 - progress) as f32 * 2.0
    };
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
                glitch.pixel(pic, &f, seed, fx_ as u32, fy as u32, p)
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

/// The channel's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, amount: f64, slices: f64, blocks: f64, split: f64| Preset {
        name,
        values: vec![
            ("amount", num(amount)),
            ("slices", num(slices)),
            ("blocks", num(blocks)),
            ("split", num(split)),
        ],
    };
    vec![
        w("Digital break", 0.6, 12.0, 0.3, 0.3),
        w("Tracking error", 0.5, 6.0, 0.0, 0.15),
        w("Datamosh", 1.0, 24.0, 0.6, 0.5),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_glitch() -> Glitch {
        Glitch {
            amount: 0.6,
            slices: 12.0,
            blocks: 0.3,
            split: 0.3,
        }
    }

    fn frame_of(v: [f32; 4]) -> (Vec<[f32; 4]>, Frame) {
        (
            vec![v; 64 * 64],
            Frame {
                w: 64,
                h: 64,
                par: 1.0,
            },
        )
    }

    #[test]
    fn both_ends_come_back_whole() {
        let g = the_glitch();
        let v = [0.3, 0.5, 0.7, 1.0];
        let (pic, f) = frame_of(v);
        for (x, y) in [(0u32, 0u32), (63, 63), (20, 40)] {
            assert_eq!(g.pixel(&pic, &f, 9, x, y, 0.0), v, "{x} {y}");
            assert_eq!(g.pixel(&pic, &f, 9, x, y, 1.0), v, "{x} {y}");
        }
        assert_eq!(g.force(0.0), 0.0);
        assert_eq!(g.force(1.0), 0.0);
    }

    #[test]
    fn the_middle_breaks() {
        let g = the_glitch();
        let v = [0.3, 0.5, 0.7, 1.0];
        let (pic, f) = frame_of(v);
        // At the middle the force is all of the amount.
        assert!((g.force(0.5) - 0.6).abs() < 0.01, "{}", g.force(0.5));
        // A flat picture torn: somewhere the slip or the split or the
        // blocks have left the pixel not quite what it was.
        let torn: Vec<_> = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .map(|(x, y)| g.pixel(&pic, &f, 7, x, y, 0.5))
            .collect();
        assert!(
            torn.iter().any(|c| (c[0] - v[0]).abs() > 0.01),
            "nothing tore: {torn:?}"
        );
    }

    #[test]
    fn the_slices_slip_in_rows() {
        let g = Glitch {
            amount: 1.0,
            slices: 4.0,
            blocks: 0.0,
            split: 0.0,
        };
        // A picture whose columns count themselves: a slip shows.
        let mut pic = vec![[0.0, 0.0, 0.0, 1.0]; 64 * 64];
        for y in 0..64usize {
            for x in 0..64usize {
                pic[y * 64 + x] = [x as f32 / 64.0, 0.0, 0.0, 1.0];
            }
        }
        let f = Frame {
            w: 64,
            h: 64,
            par: 1.0,
        };
        // Rows in the same slice slip the same way; rows in other
        // slices mostly do not.
        let top: Vec<[f32; 4]> = (0..64u32)
            .map(|x| g.pixel(&pic, &f, 3, x, 8, 0.5))
            .collect();
        let bottom: Vec<[f32; 4]> = (0..64u32)
            .map(|x| g.pixel(&pic, &f, 3, x, 56, 0.5))
            .collect();
        assert_ne!(top[32], bottom[32], "every row slipped alike");
    }

    #[test]
    fn the_blocks_stand_flat() {
        let g = Glitch {
            amount: 1.0,
            slices: 12.0,
            blocks: 1.0,
            split: 0.0,
        };
        let v = [0.5, 0.5, 0.5, 1.0];
        let (pic, f) = frame_of(v);
        let seed = 7;
        // Two pixels of one cell, where a block stands, come out the
        // same flat shade.
        let c0 = g.pixel(&pic, &f, seed, 4, 4, 0.5);
        let c1 = g.pixel(&pic, &f, seed, 12, 9, 0.5);
        if (c0[0] - v[0]).abs() > 0.01 {
            assert_eq!(c0, c1, "{c0:?} {c1:?}");
        }
    }

    #[test]
    fn the_colors_pull_apart() {
        let g = Glitch {
            amount: 1.0,
            slices: 64.0,
            blocks: 0.0,
            split: 1.0,
        };
        // A picture of pure red and pure blue in diagonal stripes: a
        // split leaves red where green's sample took the blue's place.
        let mut pic = vec![[0.0, 0.0, 0.0, 1.0]; 64 * 64];
        for y in 0..64usize {
            for x in 0..64usize {
                pic[y * 64 + x] = if (x + y) % 2 == 0 {
                    [1.0, 0.0, 0.0, 1.0]
                } else {
                    [0.0, 0.0, 1.0, 1.0]
                };
            }
        }
        let f = Frame {
            w: 64,
            h: 64,
            par: 1.0,
        };
        let torn: Vec<_> = (0..64u32)
            .map(|y| g.pixel(&pic, &f, 5, 32, y, 0.5))
            .collect();
        assert!(
            torn.iter().any(|c| c[0] > 0.2 && c[2] > 0.2),
            "red and blue never mixed: {torn:?}"
        );
    }
}
