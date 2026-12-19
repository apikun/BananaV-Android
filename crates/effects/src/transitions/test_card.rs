//! The Test Card Wipe: the channel's bars change the story — a curtain
//! of the test card's seven bars (the SMPTE colours at 75%, or a plain
//! white, or a colour of the channel's own) sweeps down across the
//! picture, the change of the two pictures hidden whole under it, and
//! the bars travel on past the frame's far edge leaving the next
//! picture there. The bars' colours, the curtain's height (a strip or
//! the whole frame), the softness of its two edges, its direction and
//! its way of speeding are all settings — the wipe a channel's package
//! makes its own.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

/// The test card's seven bars, the SMPTE ones at 75%: white, yellow,
/// cyan, green, magenta, red, blue.
const SMPTE: [[f32; 3]; 7] = [
    [0.75, 0.75, 0.75],
    [0.75, 0.75, 0.0],
    [0.0, 0.75, 0.75],
    [0.0, 0.75, 0.0],
    [0.75, 0.0, 0.75],
    [0.75, 0.0, 0.0],
    [0.0, 0.0, 0.75],
];

pub(super) const TEST_CARD_WIPE: &[Spec] = &[
    Spec::Choice(
        c"direction",
        c"Direction",
        &[
            c"Down",
            c"Up",
            c"Left to right",
            c"Right to left",
        ],
        0,
        c"Which way the bars travel, and where the next picture is revealed from.",
    ),
    Spec::Choice(
        c"style",
        c"Bars",
        &[c"SMPTE bars", c"White", c"Custom colour"],
        0,
        c"What the curtain is made of: the test card's seven bars at 75%, a plain white, or a colour of the channel's own.",
    ),
    Spec::Rgb(
        c"color",
        c"Colour",
        [0.63, 0.0, 0.02],
        c"The custom curtain's colour (the channel's own; the BBC News wipe's red is read off the broadcast).",
    ),
    Spec::Number(
        c"height",
        c"Height",
        1.0,
        0.3,
        2.0,
        c"The curtain's height along its travel, as a share of the frame: 1 it covers the frame whole as it passes, less it is a strip the change peeks around.",
    ),
    Spec::Number(
        c"softness",
        c"Softness",
        0.004,
        0.0,
        0.05,
        c"How far the curtain's two edges are softened over, as a share of the frame.",
    ),
    Spec::Choice(
        c"ease",
        c"Ease",
        &[c"Linear", c"Fast start"],
        0,
        c"Fast start: the bars race off as a broadcast's wipe does, ahead of a straight line.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Card {
    direction: i32,
    smpte: bool,
    white: bool,
    color: [f32; 3],
    height: f32,
    softness: f32,
    fast: bool,
}

impl Card {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Card {
        let v = Vals::of(TEST_CARD_WIPE, get);
        let style = v.i(c"style");
        Card {
            direction: v.i(c"direction"),
            smpte: style == 0,
            white: style == 1,
            color: v.get_rgb(c"color").map(|c| c as f32),
            height: v.f(c"height").clamp(0.3, 2.0) as f32,
            softness: v.f(c"softness").clamp(0.0, 0.05) as f32,
            fast: v.i(c"ease") != 0,
        }
    }

    /// How far the curtain has gone at the transition's progress `p`.
    fn eased(&self, p: f32) -> f32 {
        if self.fast {
            p.max(0.0).powf(0.55)
        } else {
            p.clamp(0.0, 1.0)
        }
    }

    /// The curtain's two edges along its travel of a frame `l` long at
    /// progress `p`, in the travel axis's pixels from the edge it
    /// enters at: the front edge (`lead`) reaches a row first, the back
    /// one (`trail`) leaves it last — the change of the two pictures
    /// happens while the row is between them, under the bars. The
    /// travel starts with the curtain whole beyond the entry edge and
    /// ends whole beyond the far one, skirts and all.
    fn places(&self, l: f32, p: f32) -> (f32, f32, f32) {
        let e = self.eased(p);
        let c = (self.height * l).max(0.05 * l);
        let soft = (self.softness * l).min(c * 0.25);
        let lead = e * (l + c + 2.0 * soft) - soft;
        (lead, lead - c, soft)
    }

    /// The bar the curtain shows at `across`, its share across the
    /// frame's other axis.
    fn bar(&self, across: f32) -> [f32; 4] {
        let rgb = if self.smpte {
            let k = (across.clamp(0.0, 1.0) * 7.0).floor() as usize;
            SMPTE[k.min(6)]
        } else if self.white {
            [0.92, 0.9, 0.885]
        } else {
            self.color
        };
        [rgb[0], rgb[1], rgb[2], 1.0]
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at `s`, the travel axis's pixels from the edge the curtain
    /// enters at, in a frame `l` along that axis, at progress `p`; the
    /// bar from `across`, the frame's share across its other axis.
    fn pixel(&self, a: [f32; 4], b: [f32; 4], s: f32, l: f32, across: f32, p: f32) -> [f32; 4] {
        let (lead, trail, soft) = self.places(l, p);
        let bar = self.bar(across);
        // The bar's hold on the row: 0 the picture it has not reached
        // (going out), 1 the curtain over it whole, its two skirts
        // shading at the edges — the front's shades the outgoing
        // picture, the back's lets the incoming one out.
        let front = if soft > 0.0 {
            ((lead + soft - s) / (2.0 * soft)).clamp(0.0, 1.0)
        } else if s < lead {
            1.0
        } else {
            0.0
        };
        let back = if soft > 0.0 {
            ((s - (trail - soft)) / (2.0 * soft)).clamp(0.0, 1.0)
        } else if s >= trail {
            1.0
        } else {
            0.0
        };
        if back <= 0.0 {
            return b;
        }
        if front <= 0.0 {
            return a;
        }
        let over = front.min(back);
        if over >= 1.0 {
            return bar;
        }
        if front < 1.0 {
            mix(a, bar, front)
        } else {
            mix(b, bar, back)
        }
    }
}

/// Two pixels' share `k` of the second, channel by channel.
fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let k = k.clamp(0.0, 1.0);
    std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::TestCardWipe
}

/// Renders the Test Card Wipe on the processor.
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
    let card = Card::read(&|spec| spec.read(fx, time));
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
    // The travel axis (down and up the frame's height, across its
    // width), and `s`, the axis's pixels from the edge the curtain
    // enters at.
    let vertical = card.direction <= 1;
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
                let i = fy as usize * f.w + fx_ as usize;
                let s = match card.direction {
                    1 => (f.h as c_int - 1 - fy) as f32,
                    2 => fx_ as f32,
                    3 => (f.w as c_int - 1 - fx_) as f32,
                    _ => fy as f32,
                };
                let across = fx_ as f32 / w;
                card.pixel(a[i], b[i], s, l, across, progress as f32)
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

/// The bars' presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, direction: f64, style: f64, ease: f64| Preset {
        name,
        values: vec![
            ("direction", num(direction)),
            ("style", num(style)),
            ("ease", num(ease)),
        ],
    };
    vec![
        w("SMPTE Bars, Down", 0.0, 0.0, 0.0),
        w("SMPTE Bars, Up", 1.0, 0.0, 0.0),
        w("White Curtain, Down", 0.0, 1.0, 0.0),
        w("Channel Red, Down", 0.0, 2.0, 0.0),
        w("Fast Bars, Left to Right", 2.0, 0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_card() -> Card {
        Card::read(&|spec| spec.default())
    }

    #[test]
    fn the_pictures_stood_whole_at_the_ends() {
        let card = the_card();
        let a = [0.1, 0.2, 0.3, 1.0];
        let b = [0.9, 0.8, 0.7, 1.0];
        let l = 180.0;
        for s in [0.0, 90.0, 179.0] {
            assert_eq!(card.pixel(a, b, s, l, 0.4, 0.0), a, "s {s} at p 0");
            assert_eq!(card.pixel(a, b, s, l, 0.4, 1.0), b, "s {s} at p 1");
        }
    }

    #[test]
    fn the_bars_are_the_smpte_seven() {
        let card = the_card();
        let a = [0.0, 0.0, 0.0, 1.0];
        let b = [1.0, 1.0, 1.0, 1.0];
        let l = 180.0;
        // Halfway with a full-frame curtain the whole frame is under the
        // bars (the curtain's front edge crosses the far edge right
        // then): the bars' colours run in seven columns, asked deep in
        // the curtain, clear of both skirts.
        let (lead, trail, soft) = card.places(l, 0.5);
        let s = (trail + soft * 4.0 + lead) / 2.0;
        assert!(s > trail + soft * 2.0 && s < lead - soft * 2.0);
        for (k, want) in SMPTE.iter().enumerate() {
            let across = (k as f32 + 0.5) / 7.0;
            let c = card.pixel(a, b, s, l, across, 0.5);
            assert!(
                (c[0] - want[0]).abs() < 1e-4
                    && (c[1] - want[1]).abs() < 1e-4
                    && (c[2] - want[2]).abs() < 1e-4,
                "bar {k}: {c:?} want {want:?}"
            );
        }
    }

    #[test]
    fn the_change_hides_under_the_bars() {
        let mut card = the_card();
        // A curtain three fifths of the frame tall: its back edge is
        // inside the frame as it travels, so the picture behind it
        // shows.
        card.height = 0.6;
        let a = [1.0, 0.0, 0.0, 1.0];
        let b = [0.0, 0.0, 1.0, 1.0];
        let l = 180.0;
        // A little before halfway: the frame's bottom is still the
        // outgoing picture; the top is behind the bars, the incoming one
        // already there; the middle is the bars, bare neither picture.
        let p = 0.45;
        let (lead, trail, soft) = card.places(l, p);
        let low = card.pixel(a, b, l - 1.0, l, 0.4, p);
        assert_eq!(low, a, "the bottom is the outgoing picture");
        let behind = card.pixel(a, b, 0.0, l, 0.4, p);
        assert_eq!(behind, b, "the top is behind the bars");
        let mid = card.pixel(a, b, (trail + soft * 4.0 + lead) / 2.0, l, 0.4, p);
        assert_eq!(mid, card.bar(0.4), "the middle is the bars");
        assert!(
            trail > 0.0 && lead < l,
            "the curtain travels within the frame"
        );
    }

    #[test]
    fn the_back_skirt_lets_the_next_picture_out() {
        let card = the_card();
        let a = [1.0, 1.0, 1.0, 1.0];
        let b = [0.0, 0.0, 0.0, 1.0];
        let l = 180.0;
        let (lead, trail, soft) = card.places(l, 0.5);
        assert!(soft > 0.0, "the default curtain has soft edges");
        // At each edge itself the curtain is half over the row: at the
        // back edge the bars shade into the incoming picture, at the
        // front edge into the outgoing one.
        let bar = card.bar(0.4);
        let skirt = card.pixel(a, b, trail, l, 0.4, 0.5);
        let half_b: [f32; 4] = std::array::from_fn(|n| (b[n] + bar[n]) * 0.5);
        assert!(
            (skirt[0] - half_b[0]).abs() < 1e-4,
            "{skirt:?} want {half_b:?}"
        );
        let out = card.pixel(a, b, lead, l, 0.4, 0.5);
        let half_a: [f32; 4] = std::array::from_fn(|n| (a[n] + bar[n]) * 0.5);
        assert!((out[0] - half_a[0]).abs() < 1e-4, "{out:?} want {half_a:?}");
    }

    #[test]
    fn the_white_and_the_custom_curtains() {
        let mut card = the_card();
        card.smpte = false;
        card.white = true;
        let white = card.bar(0.9);
        assert!(white[0] > 0.9, "{white:?}");
        card.white = false;
        card.smpte = false;
        card.color = [0.63, 0.0, 0.02];
        let red = card.bar(0.1);
        assert!(red[0] > 0.6 && red[1] < 0.01, "{red:?}");
    }
}
