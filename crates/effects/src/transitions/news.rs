//! The News Wipe: a broadcast headline's change of story — a red panel
//! with a white tail sweeps across the frame (up from the bottom, as the
//! channel's headlines do), the outgoing picture and its caption erased
//! under it, the incoming one revealed behind the tail. The red panel
//! thins as it travels; the tail is the channel's white, plain and
//! whole; both are softened a little at their edges and the red is a
//! shade see-through, so the outgoing picture keeps a ghost under it.
//! Every measure of it — the colors, the panels' heights, the thinning,
//! the see-through, the softness, the way it speeds off — is a setting,
//! so the wipe matches whatever the channel's package does. The
//! defaults are the BBC News headlines' own, read frame by frame off
//! the broadcast and checked against it at four phases of the sweep.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const NEWS_WIPE: &[Spec] = &[
    Spec::Choice(
        c"direction",
        c"Direction",
        &[
            c"Bottom to top",
            c"Top to bottom",
            c"Left to right",
            c"Right to left",
        ],
        0,
        c"Which way the panels sweep, and where the next picture comes from.",
    ),
    Spec::Rgb(
        c"redColor",
        c"Red",
        [0.63, 0.0, 0.02],
        c"The panel's red, as the channel paints it (the BBC News wipe's, read off the broadcast).",
    ),
    Spec::Number(
        c"redHeight",
        c"Red height",
        0.3,
        0.0,
        1.0,
        c"The red panel's height when it enters, as a share of the frame.",
    ),
    Spec::Number(
        c"squeeze",
        c"Squeeze",
        1.4,
        0.0,
        2.0,
        c"How much the red panel thins as it travels: 0 it keeps its height, 1 it is gone by the end, 1.4 the broadcast's (gone about seven tenths of the way).",
    ),
    Spec::Number(
        c"opacity",
        c"Opacity",
        0.8,
        0.0,
        1.0,
        c"How solid the red panel is: 1 it hides the picture under it wholly, less leaves a ghost of it.",
    ),
    Spec::Rgb(
        c"whiteColor",
        c"White",
        [0.92, 0.9, 0.885],
        c"The white tail at the red panel's back (235, 229, 226 is the channel's).",
    ),
    Spec::Number(
        c"whiteHeight",
        c"White height",
        0.5,
        0.0,
        1.0,
        c"The white tail's height, as a share of the frame (the broadcast's tail rides between three and six tenths as the wipe goes; half is the middle of that).",
    ),
    Spec::Number(
        c"softness",
        c"Softness",
        0.006,
        0.0,
        0.25,
        c"How far the panels' edges are softened over, as a share of the frame.",
    ),
    Spec::Choice(
        c"ease",
        c"Ease",
        &[c"Linear", c"Fast start"],
        1,
        c"Fast start: the panels race off as a broadcast's wipe does, ahead of a straight line.",
    ),
];

/// The wipe's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct News {
    direction: i32,
    red: [f64; 3],
    red_height: f64,
    squeeze: f64,
    opacity: f64,
    white: [f64; 3],
    white_height: f64,
    softness: f64,
    fast: bool,
}

impl News {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> News {
        let v = Vals::of(NEWS_WIPE, get);
        News {
            direction: v.i(c"direction"),
            red: v.get_rgb(c"redColor"),
            red_height: v.f(c"redHeight").clamp(0.0, 1.0),
            squeeze: v.f(c"squeeze").clamp(0.0, 2.0),
            opacity: v.f(c"opacity").clamp(0.0, 1.0),
            white: v.get_rgb(c"whiteColor"),
            white_height: v.f(c"whiteHeight").clamp(0.0, 1.0),
            softness: v.f(c"softness").clamp(0.0, 0.25),
            fast: v.i(c"ease") != 0,
        }
    }

    /// How far the wipe has gone at the transition's progress `p`.
    fn eased(&self, p: f32) -> f32 {
        if self.fast {
            p.max(0.0).powf(0.55)
        } else {
            p.clamp(0.0, 1.0)
        }
    }

    /// The panels' places along the wipe's axis of a frame `l` long at
    /// progress `p`, in the axis's pixels from the edge they enter at:
    /// the tail's near edge (`d`), the red panel's (`d + white + red`).
    /// The whole assembly starts beyond the entry edge and leaves past
    /// the far one; the red panel thins on the way (`squeeze`).
    fn places(&self, l: f32, p: f32) -> (f32, f32, f32) {
        let e = self.eased(p);
        let wh = self.white_height as f32 * l;
        let rh0 = self.red_height as f32 * l;
        let rh = rh0 * (1.0 - self.squeeze as f32 * e).max(0.0);
        // The softness rides with the assembly: it starts wholly past
        // the entry edge and leaves past the far one, feather and all.
        let soft = self.softness as f32 * l;
        let d = e * (l + soft + wh + rh0) - (wh + rh0);
        (d, d + wh, d + wh + rh)
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming in)
    /// at `s`, the axis's pixels from the edge the panels enter at, in a
    /// frame `l` along that axis, at progress `p`.
    fn pixel(&self, a: [f32; 4], b: [f32; 4], s: f32, l: f32, p: f32) -> [f32; 4] {
        let (d, d_white, d_red) = self.places(l, p);
        let white = [
            self.white[0] as f32,
            self.white[1] as f32,
            self.white[2] as f32,
            1.0,
        ];
        // The red panel over the picture going out; a shade
        // see-through, so the picture keeps a ghost under it.
        let panel = mix(
            a,
            [
                self.red[0] as f32,
                self.red[1] as f32,
                self.red[2] as f32,
                1.0,
            ],
            self.opacity as f32,
        );
        // Each boundary blends its two sides over `soft`, never wider
        // than half the narrower panel's height. The boundaries are
        // asked highest first, so a degenerate places() still answers
        // with the zone that truly holds `s`.
        let soft = (self.softness as f32 * l)
            .min((d_white - d).max(0.0) * 0.5)
            .min((d_red - d_white).max(0.0) * 0.5);
        let (mut color, mut above) = (a, a);
        for (at, below) in [(d_red, panel), (d_white, white), (d, b)] {
            if s >= at {
                // Just past a boundary that has crossed the entry edge,
                // its lower side softens into what stands above it.
                if soft > 0.0 && at > 0.0 && s < at + soft {
                    color = mix(below, above, (s - at) / soft);
                }
                break;
            }
            color = if soft > 0.0 && s > at - soft {
                mix(below, above, (s - (at - soft)) / soft)
            } else {
                below
            };
            above = below;
        }
        color
    }
}

/// Two pixels' share `k` of the second, channel by channel.
fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::NewsWipe
}

/// Renders the News Wipe on the processor.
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
    let news = News::read(&|spec| spec.read(fx, time));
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
    let (w, h) = (f.w as f32, f.h as f32);
    // `along` counts from the edge the panels leave by (the top for the
    // vertical wipes, the right for the horizontal ones); `sign` says
    // whether they enter along it or against it.
    let (vertical, sign) = match news.direction {
        1 => (true, 1.0),   // top to bottom: the entry edge is where `along` starts
        2 => (false, -1.0), // left to right: entered against `along`
        3 => (false, 1.0),  // right to left: the entry edge is where `along` starts
        _ => (true, -1.0),  // bottom to top: entered against `along`
    };
    let l = if vertical { h } else { w };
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
                // Rows from the top, as the frame counts them; `s` the
                // axis's pixels from the edge the panels enter at.
                let along = if vertical {
                    h - 1.0 - fy as f32
                } else {
                    w - 1.0 - fx_ as f32
                };
                let (a_px, b_px) = {
                    let i = fy as usize * f.w + fx_ as usize;
                    (a[i], b[i])
                };
                let s = if sign > 0.0 { along } else { l - 1.0 - along };
                news.pixel(a_px, b_px, s, l, progress as f32)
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

/// The channel's presets: the BBC News headlines' wipe and its kin.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, direction: f64, softness: f64, opacity: f64| Preset {
        name,
        values: vec![
            ("direction", num(direction)),
            ("softness", num(softness)),
            ("opacity", num(opacity)),
        ],
    };
    vec![
        w("BBC News, Bottom Up", 0.0, 0.006, 0.8),
        w("BBC News, Top Down", 1.0, 0.006, 0.8),
        w("BBC News, Hard Edge", 0.0, 0.0, 1.0),
        w("News Wipe, Left to Right", 2.0, 0.006, 0.8),
        w("News Wipe, Right to Left", 3.0, 0.006, 0.8),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_news() -> News {
        News::read(&|spec| spec.default())
    }

    #[test]
    fn nothing_shows_at_the_ends() {
        let n = the_news();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        // The outgoing picture whole at the start, the incoming one at
        // the end, whatever the row — an edge's soft skirt excepted
        // where it just reaches: at the first progress the front sits a
        // fraction of a pixel inside the entry edge, and its skirt
        // shades the border pixels a hint.
        let close = |x: [f32; 4], y: [f32; 4]| {
            x.iter()
                .zip(y)
                .all(|(u, v)| (u - v).abs() < 1e-3)
        };
        for s in [0.0, 90.0, 179.0] {
            assert!(close(n.pixel(a, b, s, 180.0, 0.0), a), "s {s} at p 0");
            assert!(close(n.pixel(a, b, s, 180.0, 1.0), b), "s {s} at p 1");
        }
    }

    #[test]
    fn the_red_panel_thins_as_it_travels() {
        let n = the_news();
        let (_, white_at_0, red_at_0) = n.places(360.0, 0.0);
        let (_, white_at_half, red_at_half) = n.places(360.0, 0.5);
        // Entered about a third of the frame tall, nearly gone halfway.
        let at_0 = red_at_0 - white_at_0;
        let at_half = red_at_half - white_at_half;
        assert!(at_0 > 72.0, "{at_0}");
        assert!(at_half < 18.0, "{at_half}");
        assert!(at_0 > at_half, "{at_0} {at_half}");
    }

    #[test]
    fn the_tail_is_plain_white_all_through() {
        let n = the_news();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 1.0, 1.0];
        let l = 360.0;
        let (d, d_white, _) = n.places(l, 0.5);
        let mid = n.pixel(a, b, (d + d_white) / 2.0, l, 0.5);
        let near_tail = n.pixel(a, b, d + 0.01 * l, l, 0.5);
        assert_eq!(mid, near_tail, "{mid:?} {near_tail:?}");
        assert!(mid[0] > 0.8, "{mid:?}");
    }

    #[test]
    fn the_red_panel_leaves_a_ghost_of_the_picture() {
        let n = the_news();
        let a = [1.0, 1.0, 1.0, 1.0];
        let b = [0.0, 0.0, 0.0, 1.0];
        let (_, d_white, d_red) = n.places(360.0, 0.5);
        let in_red = n.pixel(a, b, (d_white + d_red) / 2.0, 360.0, 0.5);
        // Four fifths of the red over a white picture: the ghost keeps
        // the panel from being pure red.
        assert!(in_red[0] > 0.504, "{in_red:?}");
        assert!(in_red[0] < 1.0, "{in_red:?}");
    }

    #[test]
    fn top_down_runs_the_other_way() {
        let mut n = the_news();
        n.direction = 1;
        let a = [1.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 1.0, 1.0];
        // Top to bottom at a fifth of the way: `s` counts from the top
        // now, so the frame's top edge is inside the tail and its
        // bottom still the outgoing picture.
        let top = n.pixel(a, b, 0.0, 360.0, 0.2);
        let bottom = n.pixel(a, b, 359.0, 360.0, 0.2);
        assert!(top[2] > 0.8 && top[0] > 0.8, "{top:?}");
        assert!(bottom[0] > 0.7 && bottom[2] < 0.1, "{bottom:?}");
    }

    #[test]
    fn bottom_up_reveals_the_next_picture_at_the_bottom() {
        let n = the_news();
        let a = [1.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 1.0, 1.0];
        // Two fifths in, bottom to top: the frame's bottom edge shows
        // the picture coming in, its top still the one going out, and
        // just under the top the red panel runs.
        let bottom = n.pixel(a, b, 0.0, 360.0, 0.4);
        let top = n.pixel(a, b, 359.0, 360.0, 0.4);
        let mid = n.pixel(a, b, 288.0, 360.0, 0.4);
        assert_eq!(bottom, b, "{bottom:?}");
        assert_eq!(top, a, "{top:?}");
        assert!(mid[0] > 0.5 && mid[2] < 0.1, "{mid:?}");
    }
}
