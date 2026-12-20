//! The Slats: the picture broken into upright strips that slip away one
//! after another — each strip of the outgoing picture slides off its
//! column (up, or down, the frame's neighbours taking their turns in
//! order), and where a strip has left, the next picture stands. How
//! many strips, which ways they slip, how much later each takes its
//! turn, and whether they ease or run straight are all settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const SLATS: &[Spec] = &[
    Spec::Int(
        c"strips",
        c"Strips",
        6,
        2,
        12,
        c"How many strips the picture breaks into.",
    ),
    Spec::Choice(
        c"way",
        c"Way",
        &[c"Alternating", c"All up", c"All down"],
        0,
        c"Which ways the strips slip: the neighbours taking opposite ways, or all of them the one way.",
    ),
    Spec::Number(
        c"stagger",
        c"Stagger",
        0.6,
        0.0,
        1.0,
        c"How much later each strip takes its turn than the one before it: 0 they all go at once, 1 the last waits most of the transition.",
    ),
    Spec::Choice(
        c"ease",
        c"Ease",
        &[c"Smooth", c"Linear"],
        0,
        c"Smooth: each strip starts and settles with an ease; linear: it runs its whole slide at one pace.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Slats {
    strips: i32,
    alternating: bool,
    down: bool,
    stagger: f32,
    smooth: bool,
}

impl Slats {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Slats {
        let v = Vals::of(SLATS, get);
        let way = v.i(c"way");
        Slats {
            strips: v.i(c"strips").clamp(2, 12),
            alternating: way == 0,
            down: way == 2,
            stagger: v.f(c"stagger").clamp(0.0, 1.0) as f32,
            smooth: v.i(c"ease") == 0,
        }
    }

    /// How far strip `k` of `n` has slipped at the transition's
    /// progress `p`, 0 to 1: each takes its turn a stagger's share
    /// later than the one before it — the strip waits until its turn
    /// comes and slides its whole column before the transition's end.
    fn strip_progress(&self, k: i32, n: i32, p: f32) -> f32 {
        let order = k as f32 / n as f32;
        let start = self.stagger * order;
        let q = ((p.clamp(0.0, 1.0) - start) / (1.0 - start)).clamp(0.0, 1.0);
        if self.smooth {
            q * q * (3.0 - 2.0 * q)
        } else {
            q
        }
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at the frame's `x`, `y`, in a frame `f` big, at progress
    /// `p`: the strip over this column, slipped as far as its turn has
    /// taken it, with the next picture standing behind it.
    fn pixel(&self, a: &[[f32; 4]], b: &[[f32; 4]], f: &Frame, x: i32, y: i32, p: f32) -> [f32; 4] {
        let n = self.strips;
        let ws = f.w as f32 / n as f32;
        let k = ((x as f32 / ws).floor() as i32).clamp(0, n - 1);
        let q = self.strip_progress(k, n, p);
        let off = (q * f.h as f32).round() as i32;
        // The strip's own way: the neighbours take opposite ways when
        // they alternate. A strip slipping up carries its content up
        // with it — the row shows what stood below it, and the strip's
        // bottom edge rises to leave the next picture behind it.
        let up = if self.alternating {
            k % 2 == 0
        } else {
            !self.down
        };
        let (at, inside) = if up {
            (y + off, y + off < f.h as i32)
        } else {
            (y - off, y - off >= 0)
        };
        if inside {
            a[at as usize * f.w + x as usize]
        } else {
            b[y as usize * f.w + x as usize]
        }
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::Slats
}

/// Renders the Slats on the processor.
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
    let slats = Slats::read(&|spec| spec.read(fx, time));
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
                slats.pixel(&a, &b, &f, fx_, fy, progress as f32)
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

/// The slats' presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, strips: f64, way: f64, stagger: f64, ease: f64| Preset {
        name,
        values: vec![
            ("strips", num(strips)),
            ("way", num(way)),
            ("stagger", num(stagger)),
            ("ease", num(ease)),
        ],
    };
    vec![
        w("Six Slats, Alternating", 6.0, 0.0, 0.6, 0.0),
        w("Eight Slats, All Up", 8.0, 1.0, 0.5, 0.0),
        w("Four Slats, Alternating", 4.0, 0.0, 0.3, 0.0),
        w("Slow Blinds", 6.0, 0.0, 1.0, 0.0),
        w("Clean Split", 2.0, 0.0, 0.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_slats() -> Slats {
        Slats::read(&|spec| spec.default())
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
        let slats = the_slats();
        let f = frame();
        let a = vec![[0.1, 0.2, 0.3, 1.0]; f.w * f.h];
        let b = vec![[0.9, 0.8, 0.7, 1.0]; f.w * f.h];
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(
                    slats.pixel(&a, &b, &f, x, y, 0.0),
                    a[0],
                    "x {x} y {y} at p 0"
                );
                assert_eq!(
                    slats.pixel(&a, &b, &f, x, y, 1.0),
                    b[0],
                    "x {x} y {y} at p 1"
                );
            }
        }
    }

    #[test]
    fn the_strips_take_their_turns() {
        let slats = the_slats();
        let f = frame();
        let a = vec![[0.0, 0.0, 0.0, 1.0]; f.w * f.h];
        let b = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // A quarter of the way with the stagger: the first strip has
        // slipped some of its slide, the last has not started — the
        // first column shows the next picture at its bottom and the
        // last column still shows the outgoing picture whole.
        let p = 0.25;
        let first = slats.strip_progress(0, 6, p);
        let last = slats.strip_progress(5, 6, p);
        assert!(first > 0.0, "{first}");
        assert!(last == 0.0, "{last}");
        let x_first = 13; // the first strip's column (160/6 ≈ 26 wide)
        let x_last = 150; // the last strip's column
        let bottom = slats.pixel(&a, &b, &f, x_first, f.h as i32 - 1, p);
        assert_eq!(bottom, b[0], "the first strip has left its bottom");
        let whole = slats.pixel(&a, &b, &f, x_last, f.h as i32 - 1, p);
        assert_eq!(whole, a[0], "the last strip has not started");
    }

    #[test]
    fn the_neighbours_take_opposite_ways() {
        let slats = the_slats();
        let f = frame();
        let a = vec![[0.0, 0.0, 0.0, 1.0]; f.w * f.h];
        let b = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // With no stagger and the smooth ease a quarter in, the even
        // strip (slipping up) has revealed the next picture at its
        // bottom; the odd one (slipping down) at its top.
        let mut slats = slats;
        slats.stagger = 0.0;
        let p = 0.25;
        let q = slats.strip_progress(0, 6, p);
        let off = (q * f.h as f32).round() as i32;
        assert!(off > 0, "{off}");
        let x_even = 13;
        let x_odd = 40;
        assert_eq!(
            slats.pixel(&a, &b, &f, x_even, f.h as i32 - 1, p),
            b[0],
            "the even strip slipped up"
        );
        assert_eq!(
            slats.pixel(&a, &b, &f, x_odd, 0, p),
            b[0],
            "the odd strip slipped down"
        );
    }

    #[test]
    fn the_way_follows_the_choice() {
        let mut slats = the_slats();
        slats.alternating = false;
        slats.down = true;
        let f = frame();
        let a = vec![[0.0, 0.0, 0.0, 1.0]; f.w * f.h];
        let b = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // All down with no stagger: a quarter in, every strip has
        // revealed the next picture at its top.
        slats.stagger = 0.0;
        let p = 0.25;
        for x in [13, 40, 80, 150] {
            assert_eq!(slats.pixel(&a, &b, &f, x, 0, p), b[0], "x {x}");
        }
    }

    #[test]
    fn the_stagger_holds_the_later_strips() {
        let slats = the_slats();
        // With the stagger at its full, the last strip waits almost the
        // whole transition before it starts.
        let mut slats = slats;
        slats.stagger = 1.0;
        assert_eq!(slats.strip_progress(5, 6, 0.8), 0.0);
        assert!(slats.strip_progress(5, 6, 1.0) == 1.0);
        assert!(slats.strip_progress(0, 6, 0.6) > 0.5);
    }
}
