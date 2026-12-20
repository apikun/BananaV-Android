//! The Flare: a light crossing the lens between the shots — a band of
//! glare sweeps across the frame (its colour and width the lens's own),
//! brightening what it passes over, and the change of the two pictures
//! happens whole under its brightest part, the next picture standing
//! where the light has been. The light's colour, how bright it burns,
//! how wide its band runs, its direction and its way of speeding are
//! all settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const FLARE: &[Spec] = &[
    Spec::Rgb(
        c"color",
        c"Colour",
        [1.0, 0.95, 0.85],
        c"The glare's colour, as the lens paints it: warm white as it is, a cool blue for the evening's shot.",
    ),
    Spec::Number(
        c"brightness",
        c"Brightness",
        1.5,
        0.0,
        3.0,
        c"How much light the band adds at its brightest: 1 the picture washes to the glare's colour, more it burns past it.",
    ),
    Spec::Number(
        c"width",
        c"Width",
        0.35,
        0.1,
        0.8,
        c"How wide the band runs, as a share of the frame's travel.",
    ),
    Spec::Choice(
        c"direction",
        c"Direction",
        &[
            c"Left to right",
            c"Right to left",
            c"Top to bottom",
            c"Bottom to top",
        ],
        0,
        c"Which way the light crosses, and where the next picture is revealed from.",
    ),
    Spec::Choice(
        c"ease",
        c"Ease",
        &[c"Linear", c"Fast start"],
        1,
        c"Fast start: the light sweeps off ahead of a straight line, as a broadcast's wipe does.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flare {
    color: [f32; 3],
    brightness: f32,
    width: f32,
    direction: i32,
    fast: bool,
}

impl Flare {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Flare {
        let v = Vals::of(FLARE, get);
        Flare {
            color: v.get_rgb(c"color").map(|c| c as f32),
            brightness: v.f(c"brightness").clamp(0.0, 3.0) as f32,
            width: v.f(c"width").clamp(0.1, 0.8) as f32,
            direction: v.i(c"direction"),
            fast: v.i(c"ease") != 0,
        }
    }

    /// Where the band's centre stands at progress `p`, along the
    /// travel of a frame `l` long, in the travel axis's pixels from
    /// the edge the light enters at: far enough beyond either end that
    /// its skirt shows at neither.
    fn centre(&self, l: f32, p: f32) -> f32 {
        let e = if self.fast {
            p.clamp(0.0, 1.0).powf(0.7)
        } else {
            p.clamp(0.0, 1.0)
        };
        let bw = self.width * l;
        e * (l + 3.0 * bw) - 1.5 * bw
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at `s`, the travel axis's pixels from the edge the light
    /// enters at, in a frame `l` along that axis, at progress `p`: the
    /// picture the light has not yet passed, with the glare added over
    /// it — and where the glare's centre stands, the picture under it
    /// is already the next one.
    fn pixel(&self, a: [f32; 4], b: [f32; 4], s: f32, l: f32, p: f32) -> [f32; 4] {
        let p = p.clamp(0.0, 1.0);
        if p <= 0.0 {
            return a;
        }
        if p >= 1.0 {
            return b;
        }
        let c = self.centre(l, p);
        let bw = self.width * l;
        let d = (s - c) / (bw * 0.35);
        let glare = (-d * d).exp() * self.brightness;
        let pic = if s < c { b } else { a };
        let mut out = pic;
        for (n, col) in self.color.iter().enumerate() {
            out[n] = (out[n] + glare * col).min(1.0);
        }
        out
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::Flare
}

/// Renders the Flare on the processor.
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
    let flare = Flare::read(&|spec| spec.read(fx, time));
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
    let vertical = flare.direction >= 2;
    let l = if vertical { f.h as f32 } else { f.w as f32 };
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
                let s = match flare.direction {
                    1 => (f.w as c_int - 1 - fx_) as f32,
                    2 => fy as f32,
                    3 => (f.h as c_int - 1 - fy) as f32,
                    _ => fx_ as f32,
                };
                flare.pixel(a[i], b[i], s, l, progress as f32)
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

/// The light's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let rgb = |r: f64, g: f64, b: f64| PresetValue::Num(vec![r, g, b]);
    let w = |name: &'static str,
             color: PresetValue,
             brightness: f64,
             width: f64,
             direction: f64,
             ease: f64| Preset {
        name,
        values: vec![
            ("color", color),
            ("brightness", num(brightness)),
            ("width", num(width)),
            ("direction", num(direction)),
            ("ease", num(ease)),
        ],
    };
    vec![
        w(
            "Warm Light, Left to Right",
            rgb(1.0, 0.95, 0.85),
            1.5,
            0.35,
            0.0,
            1.0,
        ),
        w(
            "Cool Light, Right to Left",
            rgb(0.85, 0.92, 1.0),
            1.5,
            0.35,
            1.0,
            1.0,
        ),
        w("Soft Gleam", rgb(1.0, 0.95, 0.85), 0.8, 0.5, 0.0, 0.0),
        w("Hard Flash", rgb(1.0, 1.0, 1.0), 2.5, 0.2, 0.0, 1.0),
        w("Downward Light", rgb(1.0, 0.95, 0.85), 1.5, 0.35, 2.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_flare() -> Flare {
        Flare::read(&|spec| spec.default())
    }

    #[test]
    fn the_pictures_stood_whole_at_the_ends() {
        let flare = the_flare();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        let l = 180.0;
        for s in [0.0, 90.0, 179.0] {
            assert_eq!(flare.pixel(a, b, s, l, 0.0), a, "s {s} at p 0");
            assert_eq!(flare.pixel(a, b, s, l, 1.0), b, "s {s} at p 1");
        }
    }

    #[test]
    fn the_light_passes_and_leaves_the_next_picture() {
        let flare = the_flare();
        let a = [0.1, 0.1, 0.1, 1.0];
        let b = [0.9, 0.9, 0.9, 1.0];
        let l = 180.0;
        // Halfway across (the fast start), the band's centre stands
        // past the frame's middle: behind it the next picture shows
        // under the glare, ahead of it the outgoing one does; far from
        // the band, either side, the pictures stand as they are.
        let c = flare.centre(l, 0.5);
        let past = flare.pixel(a, b, c - 5.0, l, 0.5);
        let before = flare.pixel(a, b, c + 30.0, l, 0.5);
        let clear = flare.pixel(a, b, 0.0, l, 0.5);
        assert!(
            past[0] > b[0],
            "the glare adds over the next picture: {past:?}"
        );
        assert!(
            before[0] < 0.5,
            "the outgoing picture stands before it: {before:?}"
        );
        // Far behind the band the light has left the next picture
        // standing as it is.
        assert!((clear[0] - b[0]).abs() < 0.01, "{clear:?}");
    }

    #[test]
    fn the_change_hides_under_the_brightest_part() {
        let flare = the_flare();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 0.0, 1.0];
        let l = 180.0;
        // At the centre itself the glare burns past both pictures to
        // the light's own colour: whatever stands under it, the change
        // is not seen.
        let p = 0.5;
        let c = flare.centre(l, p);
        let under = flare.pixel(a, b, c, l, p);
        let want = (0.0 + 1.5 * flare.color[0]).min(1.0);
        assert!((under[0] - want).abs() < 1e-4, "{under:?}");
    }

    #[test]
    fn the_fast_start_sweeps_ahead() {
        let flare = the_flare();
        let l = 180.0;
        // A tenth of the way with the fast start, the light is well
        // into the frame; the linear one has barely entered it.
        let fast = flare.centre(l, 0.1);
        let mut linear = flare;
        linear.fast = false;
        let slow = linear.centre(l, 0.1);
        assert!(fast > slow, "{fast} {slow}");
    }

    #[test]
    fn the_right_to_left_travels_the_other_way() {
        let mut flare = the_flare();
        flare.direction = 1;
        let a = [0.1, 0.1, 0.1, 1.0];
        let b = [0.9, 0.9, 0.9, 1.0];
        // Travelling right to left, half the transition in: the frame's
        // right side has been passed (the next picture stands there),
        // its left side has not.
        let w = 160.0;
        let right = flare.pixel(a, b, 0.0, w, 0.5);
        let left = flare.pixel(a, b, 159.0, w, 0.5);
        assert!((right[0] - 0.9).abs() < 0.01, "{right:?}");
        assert!(left[0] < 0.5, "{left:?}");
    }
}
