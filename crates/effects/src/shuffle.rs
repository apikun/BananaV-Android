//! Shuffle: openfx-misc's. Each output channel taken from the input's
//! channel it names — red, green, blue or alpha — or from black or white:
//! a channel swap, an alpha from a channel, a channel wiped to 0 or 1.
//!
//! The math is openfx-misc's Shuffle's meaning: each output channel is the
//! input channel its parameter chose (the colors go through straight, so
//! the premultiplied ones have their alpha divided out first and put back
//! after, and an alpha picked from an image without one is 1, as the
//! host's own alpha-less picture is). The choices are Red, Green, Blue,
//! Alpha, Black (0) and White (1) — the C++ names more (the negatives,
//! 0.5); BananaV takes the six every shuffle needs.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::colors;
use crate::ofx::{Fx, Props, is, suites};

pub(crate) const ID: &CStr = c"org.bananav.Shuffle";

/// The choices, in their list's order: the input's channels and the two
/// constants.
const OPTIONS: [&CStr; 6] = [c"Red", c"Green", c"Blue", c"Alpha", c"Black", c"White"];
/// The output channels' parameter names.
const OUT: [&CStr; 4] = [c"out_r", c"out_g", c"out_b", c"out_a"];

/// The settings at a time: for each output channel, where it comes from
/// (an input channel 0–3, black 4, white 5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub pick: [usize; 4],
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        Settings {
            pick: std::array::from_fn(|c| pick_of(fx.param(OUT[c]).int_at(time))),
        }
    }

    /// Whether it changes nothing: every channel from itself.
    pub(crate) fn changes_nothing(&self) -> bool {
        self.pick == [0, 1, 2, 3]
    }

    /// The output's pixel from the input's.
    pub(crate) fn apply(&self, p: [f32; 4]) -> [f32; 4] {
        std::array::from_fn(|out| match self.pick[out] {
            0..=3 => p[self.pick[out]],
            4 => 0.0,
            _ => 1.0,
        })
    }
}

/// A choice's number on the list: a negative or an old project's bigger
/// one stays on it (the first, the last).
fn pick_of(i: i32) -> usize {
    (i.max(0) as usize).min(OPTIONS.len() - 1)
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
    p.set_str(kOfxPropLabel, c"Shuffle");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Color");
    p.set_str(
        kOfxPropPluginDescription,
        c"Each output channel taken from the input's channel it names, or from black or white (openfx-misc's Shuffle).",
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
    let labels = [c"Red", c"Green", c"Blue", c"Alpha"];
    let hint = c"Where this output channel comes from.";
    for (c, label) in labels.iter().enumerate() {
        let p = fx.define_param(kOfxParamTypeChoice, OUT[c], label);
        p.set_strs(kOfxParamPropChoiceOption, &OPTIONS);
        p.set_int(kOfxParamPropDefault, c as c_int);
        p.set_str(kOfxParamPropHint, hint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The identity keeps the pixel; a swap of red and blue; the constants.
    #[test]
    fn picks() {
        let p = [1.0f32, 0.5, 0.25, 0.8];
        let plain = Settings { pick: [0, 1, 2, 3] };
        assert!(plain.changes_nothing());
        assert_eq!(plain.apply(p), p);
        let swap = Settings { pick: [2, 1, 0, 3] };
        assert_eq!(swap.apply(p), [0.25, 0.5, 1.0, 0.8]);
        let from_white = Settings { pick: [5, 4, 3, 0] };
        assert_eq!(from_white.apply(p), [1.0, 0.0, 0.8, 1.0]);
        // A choice off the list stays on it (an old project's number).
        assert_eq!(pick_of(9), 5);
        assert_eq!(pick_of(-1), 0);
    }
}
