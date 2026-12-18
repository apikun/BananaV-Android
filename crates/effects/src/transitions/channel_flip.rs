//! The Channel Flip: the analog channel change — a burst of white noise
//! takes the screen (the set's own snow, the picture gone under it), a
//! bright bar rolls up through the noise, and the next channel snaps in
//! as the noise dies. Every measure of it is a setting: how solid the
//! noise stands at its peak, how big its specks are, how bright the
//! bar is and how tall. The picture swaps in the middle of the noise,
//! where nobody can see it happen, and both ends come back whole.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::add_noise::hash;
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const CHANNEL_FLIP: &[Spec] = &[
    Spec::Number(
        c"amount",
        c"Amount",
        0.85,
        0.0,
        1.0,
        c"How solid the noise stands at its peak: 1 the picture is gone under it, less lets it show through.",
    ),
    Spec::Number(
        c"grain",
        c"Grain",
        2.0,
        1.0,
        8.0,
        c"The noise's specks, in pixels across: 1 the set's own fine snow, more a chunkier break-up.",
    ),
    Spec::Number(
        c"bar",
        c"Bar",
        0.6,
        0.0,
        1.0,
        c"How bright the bar rolling up the screen is: 0 no bar.",
    ),
    Spec::Number(
        c"barHeight",
        c"Bar height",
        0.08,
        0.02,
        0.3,
        c"The bar's height, as a share of the frame.",
    ),
];

/// The flip's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flip {
    amount: f64,
    grain: f64,
    bar: f64,
    bar_height: f64,
}

impl Flip {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Flip {
        let v = Vals::of(CHANNEL_FLIP, get);
        Flip {
            amount: v.f(c"amount").clamp(0.0, 1.0),
            grain: v.f(c"grain").clamp(1.0, 8.0),
            bar: v.f(c"bar").clamp(0.0, 1.0),
            bar_height: v.f(c"barHeight").clamp(0.02, 0.3),
        }
    }

    /// How solid the noise stands at the progress `p`: up over the first
    /// third, down over the last, whole between — the burst of a change
    /// of channel, quick in and quick out.
    fn noise_at(&self, p: f32) -> f32 {
        let a = (p / 0.32).min((1.0 - p) / 0.32).clamp(0.0, 1.0);
        a.powf(0.8) * self.amount as f32
    }

    /// The noise of the block the pixel `x`, `y` sits in, at the burst's
    /// progress `p`: gray, from 0 to 1. The seed rides the progress, so
    /// the snow is new in every frame of it.
    fn snow(&self, seed: u32, x: u32, y: u32) -> f32 {
        let g = self.grain as u32;
        let n = crate::add_noise::noise(hash(seed ^ 0x5eed_1234), x / g, y / g, 0, false);
        (n + 0.5).clamp(0.0, 1.0)
    }

    /// The pixel of the flip: the picture `pic` (the one going out
    /// before the halfway, the one coming in after, as the render picks
    /// it), the snow over it by the burst's hold at `p`, the bar rolled
    /// up over the snow. `h` is the frame's height.
    fn pixel(&self, pic: [f32; 4], seed: u32, x: u32, y: u32, h: u32, p: f32) -> [f32; 4] {
        let hold = self.noise_at(p);
        let mut out = pic;
        if hold > 0.0 {
            let v = self.snow(seed, x, y);
            let snow = [v, v, v, 1.0];
            out = mix(out, snow, hold);
            // The bar, rolling up the screen while the snow stands: a
            // band of white a share of the frame tall, its edges
            // softened, whose place runs through the burst and wraps.
            if self.bar > 0.0 {
                let bh = self.bar_height as f32 * h as f32;
                let run = p * 1.6 + 0.15;
                let yc = (run - run.floor()) * (h as f32 + bh) - bh;
                let e = (bh * 0.3).max(1.5);
                let d = (y as f32 - yc).abs();
                if d < bh + e {
                    let t = (1.0 - ((d - bh).max(0.0)) / e).clamp(0.0, 1.0);
                    let t = t * t;
                    out = mix(out, [1.0, 1.0, 1.0, 1.0], t * self.bar as f32 * hold);
                }
            }
        }
        out
    }
}

/// Two pixels' share `k` of the second, channel by channel.
fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::ChannelFlip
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
    let flip = Flip::read(&|spec| spec.read(fx, time));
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
    // The seed rides the progress: a new snow in every frame of the
    // burst, the same one wherever the frame is drawn again.
    let seed = hash((progress * 4096.0).round() as u32);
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
                // The picture swaps at the halfway, under the snow:
                // the one going out before it, the one coming in after.
                let pic = if progress < 0.5 { a[i] } else { b[i] };
                flip.pixel(
                    pic,
                    seed,
                    fx_ as u32,
                    fy as u32,
                    f.h as u32,
                    progress as f32,
                )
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
    let w = |name: &'static str, amount: f64, grain: f64, bar: f64, bar_height: f64| Preset {
        name,
        values: vec![
            ("amount", num(amount)),
            ("grain", num(grain)),
            ("bar", num(bar)),
            ("barHeight", num(bar_height)),
        ],
    };
    vec![
        w("Channel change", 0.85, 2.0, 0.6, 0.08),
        w("Weak signal", 0.5, 1.0, 0.0, 0.08),
        w("Break-up", 1.0, 4.0, 0.3, 0.12),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_flip() -> Flip {
        Flip::read(&|spec| spec.default())
    }

    #[test]
    fn both_ends_come_back_whole() {
        let f = the_flip();
        let a = [0.2, 0.4, 0.6, 1.0];
        let b = [0.7, 0.3, 0.1, 1.0];
        // At the very start and the very end the noise is gone and the
        // pictures stand as they were, whatever the pixel.
        for (x, y) in [(0u32, 0u32), (100, 50), (7, 199)] {
            // The render hands over the old picture before the halfway
            // and the new one after; at either end the flip touches
            // nothing.
            assert_eq!(f.pixel(a, 9, x, y, 200, 0.0), a, "{x} {y}");
            assert_eq!(f.pixel(b, 9, x, y, 200, 1.0), b, "{x} {y}");
        }
        assert_eq!(f.noise_at(0.0), 0.0);
        assert_eq!(f.noise_at(1.0), 0.0);
    }

    #[test]
    fn the_noise_stands_whole_at_the_peak() {
        let f = the_flip();
        assert!((f.noise_at(0.5) - 0.85).abs() < 0.01, "{}", f.noise_at(0.5));
        // A quarter in, the burst is all the way up already.
        assert!(
            (f.noise_at(0.32) - 0.85).abs() < 0.01,
            "{}",
            f.noise_at(0.32)
        );
        // And it climbs and falls, nothing between nothing and the peak.
        assert!(f.noise_at(0.1) > 0.0 && f.noise_at(0.1) < 0.85);
        assert!(f.noise_at(0.9) > 0.0 && f.noise_at(0.9) < 0.85);
    }

    #[test]
    fn the_snow_is_gray_and_new_in_every_frame() {
        let f = the_flip();
        let s0 = f.snow(11, 40, 40);
        assert!((0.0..=1.0).contains(&s0), "{s0}");
        // The same block of pixels, one snow.
        assert_eq!(f.snow(11, 40, 40), f.snow(11, 41, 41));
        // A new progress, a new snow.
        assert_ne!(f.snow(hash(0), 40, 40), f.snow(hash(1), 40, 40));
    }

    #[test]
    fn the_bar_brightens_what_it_rolls_over() {
        let f = the_flip();
        let a = [0.1, 0.1, 0.1, 1.0];
        // Halfway, the bar runs near the frame's top (the run of 0.95 of
        // the way): the pixel under it comes out brighter than the one
        // at the bottom, both under the same snow.
        let under = f.pixel(a, 7, 30, 330, 360, 0.5);
        let clear = f.pixel(a, 7, 30, 20, 360, 0.5);
        let brightness = |c: [f32; 4]| c[0] + c[1] + c[2];
        assert!(brightness(under) > brightness(clear), "{under:?} {clear:?}");
    }

    #[test]
    fn the_picture_swaps_under_the_noise() {
        let a = [1.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 1.0, 1.0];
        // With no noise at all the picture stands as the render handed
        // it: the old one before the halfway, the new one after.
        let quiet = the_flip_with(0.0, 0.0);
        assert_eq!(quiet.pixel(a, 5, 10, 10, 200, 0.49), a);
        assert_eq!(quiet.pixel(b, 5, 10, 10, 200, 0.51), b);
    }

    fn the_flip_with(amount: f64, bar: f64) -> Flip {
        Flip {
            amount,
            grain: 2.0,
            bar,
            bar_height: 0.08,
        }
    }
}
