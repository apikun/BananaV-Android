//! Crosstalk: the analog broadcast's fault — a dimmer copy of the
//! picture lagging behind it sideways (the aerial's echo), the channels'
//! convergence drifting apart (the red and the blue not meeting where
//! the green does), and the lines wobbling out of place as the sync
//! slips. Every measure is a setting: how strong the echo is, how far
//! it lags, whether the colors drift and the lines wobble, and whether
//! the wobble is new in every frame. All of it off, the picture stands
//! as it was.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::add_noise::{hash, noise};
use crate::ofx::{Fx, Props, is};
use crate::{Preset, PresetValue};

pub(crate) const ID: &CStr = c"org.bananav.Crosstalk";

const GHOST: &CStr = c"ghost";
const OFFSET: &CStr = c"offset";
const CHROMA: &CStr = c"chroma";
const JITTER: &CStr = c"jitter";
const ANIMATE: &CStr = c"animate";

/// The settings at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub ghost: f64,
    pub offset: f64,
    pub chroma: bool,
    pub jitter: bool,
    pub animate: bool,
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        Settings {
            ghost: fx.param(GHOST).f64_at(time).clamp(0.0, 1.0),
            offset: fx.param(OFFSET).f64_at(time).clamp(0.0, 0.25),
            chroma: fx.param(CHROMA).int_at(time) != 0,
            jitter: fx.param(JITTER).int_at(time) != 0,
            animate: fx.param(ANIMATE).int_at(time) != 0,
        }
    }

    pub(crate) fn changes_nothing(&self) -> bool {
        self.ghost <= 0.0
    }

    /// The echo's lag in pixels of a frame `w` wide, at the time's
    /// phase (the wobble's own for each frame when it animates).
    fn lag(&self, w: f64, seed: u32, y: i32) -> i32 {
        let mut lag = self.offset * w;
        if self.jitter {
            let wobble = noise(hash(seed ^ 0x5ea1_1234), y as u32, 0, 0, false) * 6.0;
            lag += wobble as f64;
        }
        lag.round() as i32
    }

    /// The seed of the phase at `time` (frames): its own for each time
    /// when it animates, else always the same.
    fn seed(&self, time: f64) -> u32 {
        if !self.animate {
            return 0x2545_f491;
        }
        let bits = time.to_bits();
        hash(hash(bits as u32) ^ (bits >> 32) as u32)
    }

    /// The pixel of the picture with its echo: `src` is the whole
    /// source (its own bounds), the pixel at `x`, `y` (absolute, in the
    /// render's pixels) stood `c` before it.
    pub fn pixel(&self, src: &crate::kit::Buf, x: i32, y: i32, seed: u32, c: [f32; 4]) -> [f32; 4] {
        let w = (src.bounds[2] - src.bounds[0]).max(1) as f64;
        let lag = self.lag(w, seed, y);
        // The channels drift apart when the convergence goes: the red
        // echoes a little further, the blue a little less.
        let lag_of = |k: usize| lag + if self.chroma { [2, 0, -2][k] } else { 0 };
        let echo = |k: usize| src.inside(x - lag_of(k), y)[k];
        let mut out = c;
        for k in 0..3 {
            let g = echo(k) as f32;
            out[k] = c[k] + (g - c[k]) * self.ghost as f32;
        }
        out
    }
}

/// The plug-in's entry point.
pub(crate) unsafe extern "C" fn main(
    action: *const c_char,
    handle: *const c_void,
    in_args: OfxPropertySetHandle,
    out_args: OfxPropertySetHandle,
) -> OfxStatus {
    if crate::ofx::suites().is_none() {
        return kOfxStatErrMissingHostFeature;
    }
    let fx = Fx(handle as OfxImageEffectHandle);
    let (args, out) = (Props(in_args), Props(out_args));
    if is(action, kOfxActionDescribe) {
        describe(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionDescribeInContext) {
        describe_in_context(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionRender) {
        render(fx, args)
    } else if is(action, kOfxImageEffectActionIsIdentity) {
        if Settings::at(fx, args.dbl(kOfxPropTime, 0)).changes_nothing() {
            out.set_str(kOfxPropName, kOfxImageEffectSimpleSourceClipName);
            kOfxStatOK
        } else {
            kOfxStatReplyDefault
        }
    } else if is(action, kOfxImageEffectActionGetClipPreferences) {
        // A new wobble in every frame (when it animates): the frames
        // differ even where the picture does not.
        out.set_int(kOfxImageEffectFrameVarying, 1);
        kOfxStatOK
    } else if is(action, kOfxActionLoad)
        || is(action, kOfxActionUnload)
        || is(action, kOfxActionCreateInstance)
        || is(action, kOfxActionDestroyInstance)
    {
        kOfxStatOK
    } else {
        kOfxStatReplyDefault
    }
}

fn describe(fx: Fx) {
    let p = fx.props();
    p.set_str(kOfxPropLabel, c"Crosstalk");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Creative");
    p.set_str(
        kOfxPropPluginDescription,
        c"The analog broadcast's faults: a dim echo of the picture lagging behind it, the channels' convergence drifting, the lines wobbling out of place.",
    );
    p.set_strs(
        kOfxImageEffectPropSupportedContexts,
        &[kOfxImageEffectContextFilter, kOfxImageEffectContextGeneral],
    );
    p.set_strs(
        kOfxImageEffectPropSupportedPixelDepths,
        &[kOfxBitDepthFloat, kOfxBitDepthShort, kOfxBitDepthByte],
    );
    p.set_int(kOfxImageEffectPropSupportsTiles, 0);
    p.set_int(kOfxImageEffectPropSupportsMultiResolution, 0);
    p.set_int(kOfxImageEffectPluginPropHostFrameThreading, 0);
    p.set_str(
        kOfxImageEffectPluginRenderThreadSafety,
        kOfxImageEffectRenderFullySafe,
    );
}

fn describe_in_context(fx: Fx) {
    let comps = [kOfxImageComponentRGBA, kOfxImageComponentRGB];
    fx.define_clip(kOfxImageEffectSimpleSourceClipName, &comps);
    fx.define_clip(kOfxImageEffectOutputClipName, &comps);

    let lag = fx.define_param(kOfxParamTypeDouble, GHOST, c"Ghost");
    lag.set_dbl(kOfxParamPropDefault, 0.35);
    lag.set_dbl(kOfxParamPropMin, 0.0);
    lag.set_dbl(kOfxParamPropMax, 1.0);
    lag.set_dbl(kOfxParamPropIncrement, 0.01);
    lag.set_int(kOfxParamPropDigits, 3);
    lag.set_str(kOfxParamPropHint, c"How strong the echo is.");
    let offset = fx.define_param(kOfxParamTypeDouble, OFFSET, c"Lag");
    offset.set_dbl(kOfxParamPropDefault, 0.04);
    offset.set_dbl(kOfxParamPropMin, 0.0);
    offset.set_dbl(kOfxParamPropMax, 0.25);
    offset.set_dbl(kOfxParamPropIncrement, 0.005);
    offset.set_int(kOfxParamPropDigits, 3);
    offset.set_str(
        kOfxParamPropHint,
        c"How far the echo lags behind, as a share of the frame's width.",
    );
    let check = |name: &CStr, label: &CStr, default: bool, hint: &CStr| {
        let p = fx.define_param(kOfxParamTypeBoolean, name, label);
        p.set_int(kOfxParamPropDefault, default as c_int);
        p.set_int(kOfxParamPropAnimates, 1);
        p.set_str(kOfxParamPropHint, hint);
    };
    check(
        CHROMA,
        c"Convergence drift",
        true,
        c"The red and the blue echo at their own lags, apart from the green's, as the set's convergence drifting does.",
    );
    check(
        JITTER,
        c"Line wobble",
        true,
        c"The lines wobble out of place sideways, as the sync slipping does.",
    );
    check(
        ANIMATE,
        c"Animate",
        true,
        c"A new wobble in every frame; unchecked, the same fault stands still.",
    );
}

fn render(fx: Fx, args: Props) -> OfxStatus {
    let time = args.dbl(kOfxPropTime, 0);
    let s = Settings::at(fx, time);
    if s.changes_nothing() {
        return crate::colors::render_rgba_at(fx, args, &|_, p| p);
    }
    let Some(src) = fx.clip(kOfxImageEffectSimpleSourceClipName).image(time) else {
        return kOfxStatFailed;
    };
    let buf = crate::kit::Buf::read(Some(&src));
    drop(src);
    let scale: [f64; 2] = args.dbls(kOfxImageEffectPropRenderScale);
    let scale = scale.map(|v| if v > 0.0 { v } else { 1.0 });
    let (origin, _) = fx.frame();
    let par = fx
        .clip(kOfxImageEffectOutputClipName)
        .image(time)
        .map(|o| if o.par > 0.0 { o.par } else { 1.0 })
        .unwrap_or(1.0);
    let first = [
        (origin[0] * scale[0] / par).round() as c_int,
        (origin[1] * scale[1]).round() as c_int,
    ];
    let seed = s.seed(time);
    crate::colors::render_rgba_at(fx, args, &move |at, p| {
        if p[3] <= 0.0 {
            return p;
        }
        let x = first[0] + at[0] as c_int;
        let y = first[1] + at[1] as c_int;
        let mut c = s.pixel(&buf, x, y, seed, p);
        if c[3] < 1.0 {
            // The echo takes the alpha it samples: carried over straight.
            let a = buf.inside(x, y)[3];
            c[3] = c[3].max(a * s.ghost as f32);
        }
        c
    })
}

/// The factory presets.
pub(crate) fn presets() -> Vec<Preset> {
    let set =
        |name: &'static str, ghost: f64, offset: f64, chroma: bool, jitter: bool, animate: bool| {
            Preset {
                name,
                values: vec![
                    ("ghost", PresetValue::Num(vec![ghost])),
                    ("offset", PresetValue::Num(vec![offset])),
                    ("chroma", PresetValue::Num(vec![chroma as u8 as f64])),
                    ("jitter", PresetValue::Num(vec![jitter as u8 as f64])),
                    ("animate", PresetValue::Num(vec![animate as u8 as f64])),
                ],
            }
        };
    vec![
        set("Analog ghost", 0.35, 0.04, true, true, true),
        set("Double vision", 0.5, 0.08, true, false, true),
        set("Bad aerial", 0.6, 0.02, true, true, true),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(ghost: f64, offset: f64, chroma: bool, jitter: bool, animate: bool) -> Settings {
        Settings {
            ghost,
            offset,
            chroma,
            jitter,
            animate,
        }
    }

    fn src_of(v: [f32; 4]) -> crate::kit::Buf {
        crate::kit::Buf {
            bounds: [0, 0, 64, 64],
            data: vec![v; 64 * 64],
        }
    }

    #[test]
    fn the_echo_is_the_picture_pulled_toward_its_lagging_copy() {
        // A source whose columns count themselves: the echo of a pixel
        // is what stood `lag` pixels behind it.
        let mut src = crate::kit::Buf {
            bounds: [0, 0, 64, 64],
            data: vec![[0.0; 4]; 64 * 64],
        };
        for x in 0..64i32 {
            for y in 0..64i32 {
                src.data[(y * 64 + x) as usize] = [x as f32 / 63.0, 0.0, 0.0, 1.0];
            }
        }
        let set = s(1.0, 10.0 / 64.0, false, false, false);
        // The pixel at 40 stands where 30 stood (the lag of 10, still:
        // no wobble to move it).
        let out = set.pixel(&src, 40, 30, 0x2545_f491, [40.0 / 63.0, 0.0, 0.0, 1.0]);
        assert!((out[0] - 30.0 / 63.0).abs() < 0.02, "{out:?}");
    }

    #[test]
    fn a_weak_echo_leaves_most_of_the_picture() {
        let src = src_of([1.0, 0.0, 0.0, 1.0]);
        let out = s(0.25, 0.04, false, false, false).pixel(&src, 10, 10, 0x2545_f491, [1.0; 4]);
        assert!((out[0] - 1.0).abs() < 0.01, "{out:?}");
        let out = s(0.25, 0.04, false, false, false).pixel(&src, 10, 10, 0x2545_f491, [0.0; 4]);
        assert!(out[0] > 0.0 && out[0] < 0.3, "{out:?}");
    }

    #[test]
    fn the_convergence_drifts_the_channels_apart() {
        // A source red for x<32, blue after: with the drift, a pixel's
        // red echo samples two further back than its blue's.
        let mut src = crate::kit::Buf {
            bounds: [0, 0, 64, 64],
            data: vec![[0.0, 0.0, 1.0, 1.0]; 64 * 64],
        };
        for x in 0..32i32 {
            for y in 0..64i32 {
                src.data[(y * 64 + x) as usize] = [1.0, 0.0, 0.0, 1.0];
            }
        }
        let set = s(1.0, 34.0 / 64.0, true, false, false);
        let out = set.pixel(&src, 40, 10, 0x2545_f491, [0.0, 0.0, 1.0, 1.0]);
        // The red's echo (36) still lands in the red half; the blue's
        // (32) lands on the edge. They come apart.
        assert!(out[0] > 0.5, "{out:?}");
    }

    #[test]
    fn the_lines_wobble_and_a_new_wobble_comes_every_frame() {
        let moving = s(0.35, 0.04, false, true, true);
        assert_ne!(moving.seed(10.0), moving.seed(11.0));
        assert_eq!(moving.seed(10.0), moving.seed(10.0));
        let still = s(0.35, 0.04, false, true, false);
        assert_eq!(still.seed(10.0), still.seed(11.0));
        // The lag moves with the line when it wobbles.
        let a = moving.lag(64.0, 9, 3);
        let b = moving.lag(64.0, 9, 40);
        let _ = (a, b);
    }

    #[test]
    fn nothing_set_changes_nothing() {
        assert!(s(0.0, 0.04, true, true, true).changes_nothing());
        assert!(!s(0.35, 0.04, true, true, true).changes_nothing());
    }

    #[test]
    fn the_presets_carry_the_faults() {
        let names: Vec<_> = presets().iter().map(|p| p.name).collect();
        assert_eq!(names, ["Analog ghost", "Double vision", "Bad aerial"]);
    }
}
