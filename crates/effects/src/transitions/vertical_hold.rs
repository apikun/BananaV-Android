//! The Vertical Hold: the set losing its sync — the picture rolls up
//! off the screen the way a slip of the vertical does, its own bottom
//! following at its top (or, without the repeat, black following it),
//! the screen goes dark a beat while the signal is gone, and the next
//! picture rolls up into its place from below the bottom edge. How
//! much of the transition the two rolls take, which way the picture
//! slips, and whether the rolling frame repeats itself are settings.

use std::ffi::c_int;

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use super::Kind;
use super::pixel::{Frame, framed};
use crate::kit::{Buf, Spec, Vals};
use crate::ofx::{Fx, Props, for_rows};

pub(super) const VERTICAL_HOLD: &[Spec] = &[
    Spec::Choice(
        c"direction",
        c"Direction",
        &[c"Roll up", c"Roll down"],
        0,
        c"Which way the picture slips: up, as a lost vertical does, or down.",
    ),
    Spec::Number(
        c"rollShare",
        c"Roll share",
        0.8,
        0.5,
        1.0,
        c"How much of the transition the two rolls take, between them: half each, and the screen dark for what is left.",
    ),
    Spec::Toggle(
        c"repeat",
        c"Repeat the frame",
        true,
        c"While it rolls off, the frame repeats itself — its bottom following at its top, as the sync-lost roll shows — instead of black following it.",
    ),
];

/// The transition's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hold {
    down: bool,
    roll_share: f32,
    repeat: bool,
}

impl Hold {
    fn read(get: &dyn Fn(Spec) -> Vec<f64>) -> Hold {
        let v = Vals::of(VERTICAL_HOLD, get);
        Hold {
            down: v.i(c"direction") != 0,
            roll_share: v.f(c"rollShare").clamp(0.5, 1.0) as f32,
            repeat: v.b(c"repeat"),
        }
    }

    /// The roll's place at the transition's progress `p`: `None` while
    /// the signal is gone; else how far through its roll the picture is
    /// (`q`, 0 to 1) and whether it is the one going out (`false`) or
    /// the one coming in (`true`).
    fn phase(&self, p: f32) -> Option<(f32, bool)> {
        let half = self.roll_share * 0.5;
        if p < half {
            Some(((p / half).powf(1.15), false))
        } else if p > 1.0 - half {
            Some((((p - (1.0 - half)) / half).powf(1.15), true))
        } else {
            None
        }
    }

    /// The pixel of the two pictures `a` (going out) and `b` (coming
    /// in) at the frame's `x`, `y`, in a frame `f` big, at progress
    /// `p`.
    fn pixel(&self, a: &[[f32; 4]], b: &[[f32; 4]], f: &Frame, x: i32, y: i32, p: f32) -> [f32; 4] {
        let Some((q, coming)) = self.phase(p) else {
            return [0.0, 0.0, 0.0, 1.0];
        };
        let h = f.h as i32;
        // The going-out picture rolls a whole frame's height (wrapping
        // on itself when it repeats); the coming-in one slides the same
        // height into its place from beyond the edge it enters at —
        // still a frame away when its roll starts, in its place by the
        // end.
        let travel = if coming { 1.0 - q } else { q };
        let off = (travel * h as f32).round() as i32;
        let (pic, shift) = if coming {
            (b, if self.down { off } else { -off })
        } else {
            (a, if self.down { -off } else { off })
        };
        let at = y + shift;
        let inside = if coming {
            // The coming-in frame is still below (or above) the edge:
            // its near part shows first.
            if self.down { at < h } else { at >= 0 }
        } else {
            self.repeat || (0..h).contains(&at)
        };
        if !inside {
            return [0.0, 0.0, 0.0, 1.0];
        }
        let row = if coming && !self.down || !coming && self.down && !self.repeat {
            // Above the edge there is nothing to repeat.
            at.max(0)
        } else {
            at.rem_euclid(h)
        } as usize;
        pic[row * f.w + x as usize]
    }
}

/// The kinds this module draws.
pub(super) fn draws(kind: Kind) -> bool {
    kind == Kind::VerticalHold
}

/// Renders the Vertical Hold on the processor.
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
    let hold = Hold::read(&|spec| spec.read(fx, time));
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
                hold.pixel(&a, &b, &f, fx_, fy, progress as f32)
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

/// The hold's presets.
pub(super) fn presets() -> Vec<crate::Preset> {
    use crate::{Preset, PresetValue};
    let num = |v: f64| PresetValue::Num(vec![v]);
    let w = |name: &'static str, direction: f64, roll: f64, repeat: f64| Preset {
        name,
        values: vec![
            ("direction", num(direction)),
            ("rollShare", num(roll)),
            ("repeat", num(repeat)),
        ],
    };
    vec![
        w("Television, Lost Sync", 0.0, 0.8, 1.0),
        w("Roll Down", 1.0, 0.8, 1.0),
        w("Clean Roll", 0.0, 0.8, 0.0),
        w("Slow Slip", 0.0, 1.0, 1.0),
        w("Quick Roll", 0.0, 0.6, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn the_hold() -> Hold {
        Hold::read(&|spec| spec.default())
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
        let hold = the_hold();
        let f = frame();
        let a = vec![[0.1, 0.2, 0.3, 1.0]; f.w * f.h];
        let b = vec![[0.9, 0.8, 0.7, 1.0]; f.w * f.h];
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(
                    hold.pixel(&a, &b, &f, x, y, 0.0),
                    a[0],
                    "x {x} y {y} at p 0"
                );
                assert_eq!(
                    hold.pixel(&a, &b, &f, x, y, 1.0),
                    b[0],
                    "x {x} y {y} at p 1"
                );
            }
        }
    }

    #[test]
    fn the_signal_is_gone_between_the_rolls() {
        let hold = the_hold();
        let f = frame();
        let a = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // The rolls take four tenths each: at halfway the screen is
        // dark.
        for x in [0, 80, 159] {
            for y in [0, 45, 89] {
                assert_eq!(
                    hold.pixel(&a, &a, &f, x, y, 0.5),
                    [0.0, 0.0, 0.0, 1.0],
                    "x {x} y {y}"
                );
            }
        }
    }

    #[test]
    fn the_rolling_frame_repeats_itself() {
        let hold = the_hold();
        let f = frame();
        // A tenth of the transition in (a quarter of the roll), the
        // frame's middle row shows the picture's own row from `off`
        // lower down — the frame repeating itself as it rolls.
        let a = vec![[0.1, 0.2, 0.3, 1.0]; f.w * f.h];
        let p = 0.1;
        let q = hold.phase(p).unwrap().0;
        let off = (q * f.h as f32).round() as i32;
        let want = a[((45 + off) as usize % f.h) * f.w + 80];
        assert_eq!(hold.pixel(&a, &a, &f, 80, 45, p), want);
    }

    #[test]
    fn the_rolling_frame_without_repeat_goes_dark_behind() {
        let mut hold = the_hold();
        hold.repeat = false;
        let f = frame();
        let a = vec![[1.0, 1.0, 1.0, 1.0]; f.w * f.h];
        // Rolling up without repeat, black follows the picture: three
        // quarters of the way through the roll, the frame's bottom rows
        // are dark while its top rows still show the picture's own
        // lower part.
        let p = 0.3;
        let q = hold.phase(p).unwrap().0;
        let off = (q * f.h as f32).round() as i32;
        let y = f.h as i32 - 1;
        assert!(y + off >= f.h as i32, "off {off}");
        assert_eq!(hold.pixel(&a, &a, &f, 80, y, p), [0.0, 0.0, 0.0, 1.0]);
        let want = a[(off as usize % f.h) * f.w + 80];
        assert_eq!(hold.pixel(&a, &a, &f, 80, 0, p), want);
    }

    #[test]
    fn the_rolling_down_runs_the_other_way() {
        let mut hold = the_hold();
        hold.down = true;
        hold.repeat = false;
        let f = frame();
        let mut a = vec![[0.0, 0.0, 0.0, 1.0]; f.w * f.h];
        for px in a.iter_mut().take(45 * f.w) {
            *px = [1.0, 1.0, 1.0, 1.0];
        }
        // Rolling down without repeat, black follows the picture down
        // from the top: a fifth of the transition in, the frame's top
        // edge is dark while the rows just past the slip still show the
        // picture — carried down from `off` rows above.
        let p = 0.2;
        let q = hold.phase(p).unwrap().0;
        let off = (q * f.h as f32).round() as i32;
        assert!(off > 0, "off {off}");
        assert_eq!(hold.pixel(&a, &a, &f, 80, 0, p), [0.0, 0.0, 0.0, 1.0]);
        let y = (off + 5).min(f.h as i32 - 1);
        assert_eq!(
            hold.pixel(&a, &a, &f, 80, y, p),
            a[(y - off) as usize * f.w + 80]
        );
    }
}
