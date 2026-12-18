//! The Sting: the promo's change — the outgoing picture pushes in,
//! growing as it goes, a flash of light crosses the screen at the
//! middle, and the incoming one settles back out of the same push to
//! where it stands. Every measure is a setting: how far the push goes,
//! how bright the flash is, what color it burns. Both ends come back
//! whole: the push starts from nothing and settles to nothing, and the
//! flash lives only around the middle.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const STING: &[Spec] = &[
    Spec::Number(
        c"zoom",
        c"Zoom",
        0.12,
        0.0,
        0.4,
        c"How far the picture pushes in, as a share of itself at the middle.",
    ),
    Spec::Number(
        c"flash",
        c"Flash",
        0.85,
        0.0,
        1.0,
        c"How bright the flash of light at the middle is: 0 none.",
    ),
    Spec::Rgb(
        c"flashColor",
        c"Flash color",
        [1.0, 1.0, 1.0],
        c"The color the flash burns.",
    ),
];

/// The sting's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sting {
    zoom: f64,
    flash: f64,
    color: [f64; 3],
}

impl Sting {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Sting {
        let v = Vals::of(STING, get);
        Sting {
            zoom: v.f(c"zoom").clamp(0.0, 0.4),
            flash: v.f(c"flash").clamp(0.0, 1.0),
            color: v.get_rgb(c"flashColor"),
        }
    }

    /// How far the picture has pushed in at the progress `p`: out from
    /// nothing over the first half (quickening), back to nothing over
    /// the second (settling). A share of itself, 1 at the middle at
    /// most.
    fn push(&self, p: f32) -> f32 {
        let t = if p < 0.5 { p / 0.5 } else { (1.0 - p) / 0.5 };
        let t = t.clamp(0.0, 1.0);
        let t = t * t;
        self.zoom as f32 * t
    }

    /// The picture pushed: pixel `x`, `y` of the source `pic` in a
    /// frame `f`, sampled about the center so the middle stands still.
    fn pushed(&self, pic: &[[f32; 4]], f: &Frame, x: u32, y: u32, p: f32) -> [f32; 4] {
        let scale = 1.0 + self.push(p);
        let (cx, cy) = (f.w as f32 / 2.0, f.h as f32 / 2.0);
        let sx = cx + (x as f32 - cx) / scale;
        let sy = cy + (y as f32 - cy) / scale;
        zoomed(pic, f, sx, sy)
    }

    /// The flash of light at the progress `p`: a bell about the middle,
    /// gone well before either end.
    fn light(&self, p: f32) -> f32 {
        let w = 0.09f32;
        (-(p - 0.5).powi(2) / (w * w)).exp() * self.flash as f32
    }

    /// The pixel of the sting at `x`, `y` in a frame `f`, of the
    /// picture `pic` (the one going out before the middle, the one
    /// coming in after), at the progress `p`.
    fn pixel(&self, pic: &[[f32; 4]], f: &Frame, x: u32, y: u32, p: f32) -> [f32; 4] {
        let out = self.pushed(pic, f, x, y, p);
        let l = self.light(p);
        if l <= 0.0 {
            return out;
        }
        mix(
            out,
            [
                self.color[0] as f32,
                self.color[1] as f32,
                self.color[2] as f32,
                1.0,
            ],
            l,
        )
    }
}

/// Pixel `x`, `y` of a frame picture (rows from the bottom), the last
/// column and row held.
fn zoomed(pic: &[[f32; 4]], f: &Frame, x: f32, y: f32) -> [f32; 4] {
    let x = x.clamp(0.0, f.w as f32 - 1.0);
    let y = y.clamp(0.0, f.h as f32 - 1.0);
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
    kind == Kind::Sting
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
    let sting = Sting::read(&|spec| spec.read(fx, time));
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
    let pic = if progress < 0.5 { &a } else { &b };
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
                sting.pixel(pic, &f, fx_ as u32, fy as u32, progress as f32)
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
    let rgb = |v: [f64; 3]| PresetValue::Num(v.to_vec());
    let w = |name: &'static str, zoom: f64, flash: f64, color: [f64; 3]| Preset {
        name,
        values: vec![
            ("zoom", num(zoom)),
            ("flash", num(flash)),
            ("flashColor", rgb(color)),
        ],
    };
    vec![
        w("Flash punch", 0.12, 0.85, [1.0, 1.0, 1.0]),
        w("Flash cut", 0.0, 1.0, [1.0, 1.0, 1.0]),
        w("Warm flash", 0.12, 0.85, [1.0, 0.85, 0.6]),
        w("Push in", 0.18, 0.0, [1.0, 1.0, 1.0]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_sting() -> Sting {
        Sting {
            zoom: 0.12,
            flash: 0.85,
            color: [1.0, 1.0, 1.0],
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
        let s = the_sting();
        let v = [0.3, 0.5, 0.7, 1.0];
        let (pic, f) = frame_of(v);
        for (x, y) in [(0u32, 0u32), (63, 63), (32, 32)] {
            assert_eq!(s.pixel(&pic, &f, x, y, 0.0), v, "{x} {y}");
            assert_eq!(s.pixel(&pic, &f, x, y, 1.0), v, "{x} {y}");
        }
        assert!((s.push(0.0).abs()) < 1e-6);
        assert!((s.push(1.0).abs()) < 1e-6);
        assert!(s.light(0.0) < 0.01, "{}", s.light(0.0));
        assert!(s.light(1.0) < 0.01, "{}", s.light(1.0));
    }

    #[test]
    fn the_middle_pushes_and_burns() {
        let s = the_sting();
        assert!((s.push(0.5) - 0.12).abs() < 1e-4, "{}", s.push(0.5));
        assert!((s.light(0.5) - 0.85).abs() < 0.01, "{}", s.light(0.5));
        // A white frame pushed and flashed is still white; a gray one
        // is carried toward white at the middle.
        let (pic, f) = frame_of([0.5, 0.5, 0.5, 1.0]);
        let mid = s.pixel(&pic, &f, 32, 32, 0.5);
        assert!(mid[0] > 0.9, "{mid:?}");
        let near = s.pixel(&pic, &f, 32, 32, 0.38);
        assert!(near[0] > 0.5 && near[0] < mid[0], "{near:?} {mid:?}");
    }

    #[test]
    fn the_push_keeps_the_center_and_moves_the_edge() {
        let s = Sting {
            zoom: 0.2,
            flash: 0.0,
            color: [1.0, 1.0, 1.0],
        };
        // A picture whose columns count themselves.
        let mut pic = vec![[0.0, 0.0, 0.0, 1.0]; 64 * 64];
        for y in 0..64usize {
            for x in 0..64usize {
                pic[y * 64 + x] = [x as f32 / 63.0, 0.0, 0.0, 1.0];
            }
        }
        let f = Frame {
            w: 64,
            h: 64,
            par: 1.0,
        };
        // The center stands (its sample is its own place pushed out).
        let center = s.pixel(&pic, &f, 32, 32, 0.5);
        assert!((center[0] - 32.0 / 63.0).abs() < 0.02, "{center:?}");
        // The edge is pulled inward: the pixel at 63 now shows what
        // stood nearer the middle.
        let edge = s.pixel(&pic, &f, 63, 32, 0.5);
        assert!(edge[0] < 63.0 / 63.0 - 0.05, "{edge:?}");
    }

    #[test]
    fn the_push_grows_quicker_than_it_starts() {
        let s = the_sting();
        // Out of the ends the push eases: a tenth of the way is less
        // than a fifth of the push, the curve quickening.
        let tenth = s.push(0.05) / s.push(0.5);
        assert!(tenth < 0.2, "{tenth}");
    }
}
