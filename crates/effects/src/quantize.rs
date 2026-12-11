//! Quantize: openfx-misc's. Every channel stepped onto a number of levels
//! — 8 levels makes a picture of 8 grays and their mixes — with the steps
//! taken plain, spread over the frame with a 2×2 Bayer pattern, or by
//! random draws the seed and the pixel's place make.
//!
//! The math is openfx-misc's Quantize, its dithers None, Ordered (Bayer
//! 2×2) and Random, exactly as its code has them: with `k` the number of
//! levels and `v` a straight color 0–1,
//!
//! - None: `rounded = v ≤ 0 ? floor(v·k) : ceil(v·k − 1)`, the color
//!   `rounded / (k − 1)`;
//! - Ordered: `v + 1/(2·4)` floored, up when `(v − floor)·4` passes the
//!   Bayer cell's `dith + 1`, the color the level it lands on over `k − 1`;
//! - Random: the same floor with a draw `hash(hash(hash(seed ^ x) ^ y) ^
//!   c) / 2³²` deciding the step.
//!
//! (The C++ has a 25×25 void-and-cluster pattern too; BananaV takes the
//! three dithers above. The colors' range 2–64 and the default of 8 are
//! BananaV's choices; the C++'s panel keeps its own.) The alpha is stepped
//! with the colors; the premultiplied ones have their alpha divided out
//! first and put back after, so the steps land on the colors the picture
//! keeps.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::colors;
use crate::ofx::{Fx, Props, is, suites};
use crate::{Preset, PresetValue};

pub(crate) const ID: &CStr = c"org.bananav.Quantize";

const COLORS: &CStr = c"colors";
const DITHER: &CStr = c"dither";
const SEED: &CStr = c"seed";
const ANIMATE: &CStr = c"animate";

/// The dithers, in their list's order.
const DITHERS: [&CStr; 3] = [c"None", c"Bayer 2×2", c"Random"];

/// The Bayer 2×2 pattern, openfx-misc's.
const BAYER2: [[u32; 2]; 2] = [[1, 2], [3, 0]];

/// The settings at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub colors: f64,
    pub dither: u32,
    pub seed: u32,
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        let mut seed = hash(fx.param(SEED).int_at(time) as u32);
        if fx.param(ANIMATE).int_at(time) != 0 {
            // A new draw in every frame: the frame's time in the seed, as
            // the C++ stirs the time's bits in (a f32's, doubled for the
            // fields' difference).
            let t = time as f32;
            seed = hash(f32::to_bits(t) ^ seed);
        }
        Settings {
            colors: (fx.param(COLORS).int_at(time).max(2) as f64).min(64.0),
            dither: fx.param(DITHER).int_at(time).max(0) as u32,
            seed,
        }
    }

    /// A channel `c`'s sample of the pixel at `x`, `y` (at render scale)
    /// through it.
    pub(crate) fn step(&self, x: u32, y: u32, c: usize, v: f32) -> f32 {
        let k = self.colors;
        if self.dither == 2 {
            // Random: the draw from the seed, the place and the channel.
            let rand =
                (hash(hash(hash(self.seed ^ x) ^ y) ^ c as u32) as f64 / 4294967296.0) as f32;
            let rounded = if v <= 0.0 {
                (v * k as f32).floor()
            } else {
                (v * k as f32 - 1.0).ceil()
            };
            let whole = v * (k - 1.0) as f32;
            let fv = if rounded <= whole {
                rounded
            } else {
                rounded - 1.0
            };
            let level = if whole - fv <= rand { fv } else { fv + 1.0 };
            level / (k - 1.0) as f32
        } else if self.dither == 1 {
            // Ordered: the Bayer cell decides, its threshold a quarter
            // step wide.
            let dith = BAYER2[(x % 2) as usize][(y % 2) as usize];
            let v = v * (k - 1.0) as f32 + 1.0 / (2.0 * 4.0);
            let fv = v.floor();
            let level = if (v - fv) * 4.0 <= (dith + 1) as f32 {
                fv
            } else {
                fv + 1.0
            };
            level / (k - 1.0) as f32
        } else {
            // None: plain, as Nuke's Posterize steps.
            let rounded = if v <= 0.0 {
                (v * k as f32).floor()
            } else {
                (v * k as f32 - 1.0).ceil()
            };
            rounded / (k - 1.0) as f32
        }
    }
}

/// The C++'s hash, bit for bit.
fn hash(a: u32) -> u32 {
    let mut a = (a ^ 61) ^ (a >> 16);
    a = a.wrapping_add(a << 3);
    a ^= a >> 4;
    a = a.wrapping_mul(0x27d4eb2d);
    a ^ (a >> 15)
}

/// The plug-in's entry point.
pub(crate) unsafe extern "C" fn main(
    action: *const c_char,
    handle: *const c_void,
    in_args: OfxPropertySetHandle,
    out_args: OfxPropertySetHandle,
) -> OfxStatus {
    if suites().is_none() {
        return kOfxStatErrMissingHostFeature;
    }
    let fx = Fx(handle as OfxImageEffectHandle);
    let args = Props(in_args);
    let _ = out_args;
    if is(action, kOfxActionDescribe) {
        describe(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionDescribeInContext) {
        describe_in_context(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionRender) {
        let s = Settings::at(fx, args.dbl(kOfxPropTime, 0));
        colors::render_rgba_at(fx, args, &|at, p| {
            [
                s.step(at[0], at[1], 0, p[0]),
                s.step(at[0], at[1], 1, p[1]),
                s.step(at[0], at[1], 2, p[2]),
                s.step(at[0], at[1], 3, p[3]),
            ]
        })
    } else if is(action, kOfxImageEffectActionIsIdentity) {
        kOfxStatReplyDefault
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
    p.set_str(kOfxPropLabel, c"Quantize");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Color");
    p.set_str(
        kOfxPropPluginDescription,
        c"Every channel stepped onto a number of levels, plain, with a Bayer pattern or by random draws (openfx-misc's Quantize).",
    );
    p.set_strs(
        kOfxImageEffectPropSupportedContexts,
        &[kOfxImageEffectContextFilter, kOfxImageEffectContextGeneral],
    );
    p.set_strs(
        kOfxImageEffectPropSupportedPixelDepths,
        &[kOfxBitDepthFloat, kOfxBitDepthShort, kOfxBitDepthByte],
    );
    p.set_int(kOfxImageEffectPropSupportsTiles, 1);
    p.set_int(kOfxImageEffectPropSupportsMultiResolution, 1);
    p.set_int(kOfxImageEffectPluginPropHostFrameThreading, 0);
    p.set_str(
        kOfxImageEffectPluginRenderThreadSafety,
        kOfxImageEffectRenderFullySafe,
    );
}

fn describe_in_context(fx: Fx) {
    let comps = [
        kOfxImageComponentRGBA,
        kOfxImageComponentRGB,
        kOfxImageComponentAlpha,
    ];
    fx.define_clip(kOfxImageEffectSimpleSourceClipName, &comps);
    fx.define_clip(kOfxImageEffectOutputClipName, &comps);
    let colors = fx.define_param(kOfxParamTypeInteger, COLORS, c"Colors");
    colors.set_int(kOfxParamPropDefault, 8);
    colors.set_int(kOfxParamPropMin, 2);
    colors.set_int(kOfxParamPropMax, 64);
    colors.set_int(kOfxParamPropDisplayMax, 32);
    colors.set_str(
        kOfxParamPropHint,
        c"How many levels of each channel the picture keeps.",
    );
    let dither = fx.define_param(kOfxParamTypeChoice, DITHER, c"Dither");
    dither.set_strs(kOfxParamPropChoiceOption, &DITHERS);
    dither.set_int(kOfxParamPropDefault, 0);
    dither.set_str(
        kOfxParamPropHint,
        c"How the steps spread: plainly, over the frame's pixels, or by random draws.",
    );
    let seed = fx.define_param(kOfxParamTypeInteger, SEED, c"Seed");
    seed.set_int(kOfxParamPropDefault, 0);
    seed.set_int(kOfxParamPropMin, 0);
    seed.set_int(kOfxParamPropMax, i32::MAX);
    seed.set_str(
        kOfxParamPropHint,
        c"The random draws' number: the same seed draws the same picture.",
    );
    let animate = fx.define_param(kOfxParamTypeBoolean, ANIMATE, c"Animate noise");
    animate.set_int(kOfxParamPropDefault, 0);
    animate.set_str(
        kOfxParamPropHint,
        c"A new draw in every frame, as the noise of a picture that moves.",
    );
}

/// The factory presets.
pub(crate) fn presets() -> Vec<Preset> {
    let p = |name: &'static str, colors: f64, dither: f64| Preset {
        name,
        values: vec![
            ("colors", PresetValue::Num(vec![colors])),
            ("dither", PresetValue::Num(vec![dither])),
        ],
    };
    vec![
        p("Two colors", 2.0, 0.0),
        p("Eight colors", 8.0, 0.0),
        p("Dithered, sixteen", 16.0, 2.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// None: the ends stay, the middle steps onto the levels below.
    #[test]
    fn none_steps_below() {
        let s = Settings {
            colors: 2.0,
            dither: 0,
            seed: 0,
        };
        // 0.4 → ceil(0.8 − 1) = 0; 0.6 → ceil(1.2 − 1) = 1; the ends keep.
        assert_eq!(s.step(0, 0, 0, 0.4), 0.0);
        assert_eq!(s.step(0, 0, 0, 0.6), 1.0);
        assert_eq!(s.step(0, 0, 0, 0.0), 0.0);
        assert_eq!(s.step(0, 0, 0, 1.0), 1.0);
        // Eight levels: 0.5 → ceil(4 − 1) = 3, over 7.
        let s = Settings {
            colors: 8.0,
            dither: 0,
            seed: 0,
        };
        assert_eq!(s.step(0, 0, 0, 0.5), 3.0 / 7.0);
    }

    /// Ordered: the Bayer cell's own threshold, pixel by pixel.
    #[test]
    fn ordered_bayer() {
        let s = Settings {
            colors: 2.0,
            dither: 1,
            seed: 0,
        };
        // v = 0.4 + 1/8 = 0.525, floored at 0: (0.525)·4 = 2.1 against the
        // cells' dith + 1 = 2, 3, 4, 1 — up, down, down, up.
        let cases = [(0u32, 0u32, 1.0f32), (1, 0, 0.0), (0, 1, 0.0), (1, 1, 1.0)];
        for (x, y, out) in cases {
            assert_eq!(s.step(x, y, 0, 0.4), out, "({x},{y})");
        }
    }

    /// Random: the same seed draws the same picture, of the levels only.
    #[test]
    fn random_draws_deterministic() {
        let s = Settings {
            colors: 2.0,
            dither: 2,
            seed: hash(0),
        };
        let a = s.step(17, 3, 1, 0.4);
        let b = s.step(17, 3, 1, 0.4);
        assert_eq!(a, b);
        assert!((a - 0.0).abs() < 1e-6 || (a - 1.0).abs() < 1e-6);
        // Another place draws its own (the hash's spread, not the same
        // draw everywhere).
        let draws: Vec<f32> = (0..16).map(|x| s.step(x, 0, 0, 0.4)).collect();
        assert!(draws.iter().any(|d| *d > 0.5) && draws.iter().any(|d| *d < 0.5));
        // The hash is the C++'s, checked against its steps worked out by
        // hand.
        assert_eq!(hash(0), 3232319850);
        assert_eq!(hash(1), 663891101);
    }

    /// Fewer than 2 levels means 2 (the C++'s own floor).
    #[test]
    fn two_levels_at_least() {
        let s = Settings {
            colors: 64.0,
            dither: 0,
            seed: 0,
        };
        assert_eq!(s.step(0, 0, 0, 0.5), (0.5f32 * 63.0).floor() / 63.0);
    }
}
