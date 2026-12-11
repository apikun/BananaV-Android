//! ColorMatrix: openfx-misc's. The color through a 4×4 matrix: each
//! output channel a mix of the input's red, green, blue and alpha, the
//! rows the panel names — a red tint, a channel swap, a negative, anything
//! a matrix does. Clamp Black brings the result's negatives to 0 and
//! Clamp White its colors past 1 down.
//!
//! The math is openfx-misc's: each output channel `Σ m[row][col] × in`,
//! the matrix at its identity at first (nothing changes). The colors go
//! through straight — the premultiplied ones have their alpha divided out
//! first and put back after, so a matrix that keeps alpha keeps the
//! see-through pixels' color. The C++ refuses a matrix too close to
//! singular (it needs the inverse for its premultiplied path); BananaV's
//! colors go through straight, so no inverse is needed and none is asked.
//! The parameters' range (±4) is BananaV's choice; the C++'s panel keeps
//! its own.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::colors;
use crate::ofx::{Fx, Props, is, suites};

pub(crate) const ID: &CStr = c"org.bananav.ColorMatrix";

/// The rows of the matrix (the output channels), their group and param
/// names; the columns (the input channels) share `IN`.
const ROWS: [(&CStr, &CStr); 4] = [
    (c"out_r", c"Red"),
    (c"out_g", c"Green"),
    (c"out_b", c"Blue"),
    (c"out_a", c"Alpha"),
];
const IN: [&str; 4] = ["r", "g", "b", "a"];
const CLAMP_BLACK: &CStr = c"clamp_black";
const CLAMP_WHITE: &CStr = c"clamp_white";

/// The settings at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub m: [[f64; 4]; 4],
    pub clamp_black: bool,
    pub clamp_white: bool,
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        Settings {
            m: std::array::from_fn(|r| {
                std::array::from_fn(|c| fx.param(&pname(r, c)).f64_at(time))
            }),
            clamp_black: fx.param(CLAMP_BLACK).int_at(time) != 0,
            clamp_white: fx.param(CLAMP_WHITE).int_at(time) != 0,
        }
    }

    /// Whether it changes nothing: the identity, no clamps.
    pub(crate) fn changes_nothing(&self) -> bool {
        self.m
            == [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ]
            && !self.clamp_black
            && !self.clamp_white
    }

    /// A straight color through it.
    pub(crate) fn apply(&self, c: [f32; 4]) -> [f32; 4] {
        let mut out = std::array::from_fn(|r| {
            self.m[r]
                .iter()
                .enumerate()
                .map(|(k, m)| *m as f32 * c[k])
                .sum::<f32>()
        });
        if self.clamp_black {
            for v in out[..3].iter_mut() {
                *v = v.max(0.0);
            }
        }
        if self.clamp_white {
            for v in out[..3].iter_mut() {
                *v = v.min(1.0);
            }
        }
        // The alpha a matrix may send anywhere: a color's see-through-ness
        // stays one the picture can hold.
        out[3] = out[3].clamp(0.0, 1.0);
        out
    }
}

/// The matrix's cell `r` (the row) `c` (the column): `m_r_c`? `mrr` —
/// `m` with both letters after it (`mrr`, `mga`).
fn pname(r: usize, c: usize) -> std::ffi::CString {
    std::ffi::CString::new(format!("m{}{}", IN[r].to_uppercase(), IN[c].to_uppercase()))
        .unwrap_or_default()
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
    let (args, out) = (Props(in_args), Props(out_args));
    if is(action, kOfxActionDescribe) {
        describe(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionDescribeInContext) {
        describe_in_context(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionRender) {
        let s = Settings::at(fx, args.dbl(kOfxPropTime, 0));
        colors::render_rgba(fx, args, &|p| s.apply(p))
    } else if is(action, kOfxImageEffectActionIsIdentity) {
        if Settings::at(fx, args.dbl(kOfxPropTime, 0)).changes_nothing() {
            out.set_str(kOfxPropName, kOfxImageEffectSimpleSourceClipName);
            kOfxStatOK
        } else {
            kOfxStatReplyDefault
        }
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
    p.set_str(kOfxPropLabel, c"ColorMatrix");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Color");
    p.set_str(
        kOfxPropPluginDescription,
        c"The color through a 4×4 matrix: each output channel a mix of red, green, blue and alpha (openfx-misc's ColorMatrix).",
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
    let hint = c"How much of each input channel the output channel is.";
    for (r, (group, label)) in ROWS.iter().enumerate() {
        let g = fx.define_param(kOfxParamTypeGroup, group, label);
        g.set_str(kOfxParamPropHint, hint);
        for (c, letter) in IN.iter().enumerate() {
            let p = fx.define_param(
                kOfxParamTypeDouble,
                &pname(r, c),
                &std::ffi::CString::new(format!("From {}", letter.to_uppercase()))
                    .unwrap_or_default(),
            );
            p.set_dbl(kOfxParamPropDefault, if r == c { 1.0 } else { 0.0 });
            p.set_dbl(kOfxParamPropMin, -4.0);
            p.set_dbl(kOfxParamPropMax, 4.0);
            p.set_dbl(kOfxParamPropDisplayMin, -1.0);
            p.set_dbl(kOfxParamPropDisplayMax, 1.0);
            p.set_dbl(kOfxParamPropIncrement, 0.001);
            p.set_int(kOfxParamPropDigits, 3);
            p.set_str(kOfxParamPropParent, group);
            p.set_str(kOfxParamPropHint, hint);
        }
    }
    let black = fx.define_param(kOfxParamTypeBoolean, CLAMP_BLACK, c"Clamp Black");
    black.set_int(kOfxParamPropDefault, 0);
    black.set_str(
        kOfxParamPropHint,
        c"All colors below 0 on output are set to 0.",
    );
    let white = fx.define_param(kOfxParamTypeBoolean, CLAMP_WHITE, c"Clamp White");
    white.set_int(kOfxParamPropDefault, 0);
    white.set_str(
        kOfxParamPropHint,
        c"All colors above 1 on output are set to 1.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte(s: &Settings, c: [f32; 4]) -> [f32; 4] {
        s.apply(c)
    }

    /// The identity changes nothing.
    #[test]
    fn the_identity_changes_nothing() {
        let s = Settings {
            m: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            clamp_black: false,
            clamp_white: false,
        };
        assert!(s.changes_nothing());
        assert_eq!(byte(&s, [0.2, 0.5, 0.9, 0.7]), [0.2, 0.5, 0.9, 0.7]);
    }

    /// A swap of red and blue; the alpha's row pulls its color down.
    #[test]
    fn a_swap_and_an_alpha_pull() {
        let s = Settings {
            m: [
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 0.0, 0.5],
            ],
            clamp_black: false,
            clamp_white: false,
        };
        assert_eq!(byte(&s, [1.0, 0.5, 0.25, 1.0]), [0.25, 0.5, 1.0, 0.5]);
    }

    /// The clamps do what their hints say, on the colors only.
    #[test]
    fn the_clamps() {
        let m = [
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, -0.5],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let s = Settings {
            m,
            clamp_black: true,
            clamp_white: true,
        };
        assert_eq!(byte(&s, [1.0, 1.0, 0.5, 1.0])[0], 1.0);
        assert_eq!(byte(&s, [1.0, 1.0, 0.5, 1.0])[1], 0.5);
        let plain = Settings {
            m,
            clamp_black: false,
            clamp_white: false,
        };
        assert_eq!(byte(&plain, [1.0, 1.0, 0.5, 1.0])[0], 2.0);
        assert_eq!(byte(&plain, [1.0, 1.0, 0.5, 1.0])[1], 0.5);
    }
}
