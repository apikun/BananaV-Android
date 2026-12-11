//! Deinterlace: interlaced footage (two fields a frame, half the lines
//! each) made progressive. Weave leaves the frame as it is; Bob keeps one
//! field's lines and repeats them; Linear interpolates the missing lines
//! from the field's own above and below; Blend mixes the two fields' lines
//! pair by pair.
//!
//! BananaV's own four modes (the C++ ports of yadif are FFmpeg's LGPL
//! code, which this workspace does not take): a field is the lines its
//! parity names — `Upper first` the even ones, `Lower first` the odd ones,
//! as the frame is drawn — and
//!
//! - Weave: the frame itself, nothing done;
//! - Bob: the field's nearest line at or above (`y − 1`, else below);
//! - Linear: in the field, the line itself; out of it, the average of the
//!   field's lines above and below (one alone at the frame's edge);
//! - Blend: the pair of lines `y` sits in, averaged — both rows of a pair
//!   come out the same mix, half the height's detail, no combing.
//!
//! The channels are mixed as the image keeps them: premultiplied colors
//! are linear, so a mix of them stays honest, and the alpha goes through
//! the same steps as the colors.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::colors::Channel;
use crate::ofx::{Depth, Fx, Image, Props, is, suites};
use crate::{Preset, PresetValue};

pub(crate) const ID: &CStr = c"org.bananav.Deinterlace";

const MODE: &CStr = c"mode";
const FIELD_ORDER: &CStr = c"fieldOrder";

/// The modes, in their list's order.
const MODES: [&CStr; 4] = [c"Weave", c"Bob", c"Linear", c"Blend"];
/// The field orders, in their list's order.
const ORDERS: [&CStr; 2] = [c"Upper first", c"Lower first"];

/// The settings at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub mode: u32,
    pub parity: i64,
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        Settings {
            mode: fx.param(MODE).int_at(time).max(0) as u32,
            parity: (fx.param(FIELD_ORDER).int_at(time).max(0) % 2) as i64,
        }
    }

    /// Whether it changes nothing.
    pub(crate) fn changes_nothing(&self) -> bool {
        self.mode == 0
    }

    /// The lines the output's row `y` mixes, with their weights, over the
    /// field's rows `field` (the frame's first and one past its last).
    pub(crate) fn blend(&self, y: i64, field: std::ops::Range<i64>) -> Vec<(i64, f64)> {
        let in_field = |r: i64| (r - self.parity) % 2 == 0;
        let clamp = |r: i64| r.clamp(field.start, field.end - 1);
        let rows = |pairs: [(i64, f64); 2]| -> Vec<(i64, f64)> {
            let kept: Vec<(i64, f64)> = pairs
                .iter()
                .filter(|(r, _)| *r >= field.start && *r < field.end)
                .copied()
                .collect();
            if kept.is_empty() {
                vec![(clamp(y), 1.0)]
            } else {
                // One line alone carries the whole weight (the frame's
                // edge has no other side to mix with).
                let sum: f64 = kept.iter().map(|(_, w)| w).sum();
                kept.into_iter().map(|(r, w)| (r, w / sum)).collect()
            }
        };
        match self.mode {
            1 => {
                if in_field(y) {
                    vec![(clamp(y), 1.0)]
                } else {
                    let above = y - 1;
                    let pick = if field.contains(&above) { above } else { y + 1 };
                    vec![(clamp(pick), 1.0)]
                }
            }
            2 => {
                if in_field(y) {
                    vec![(clamp(y), 1.0)]
                } else {
                    rows([(y - 1, 0.5), (y + 1, 0.5)])
                }
            }
            3 => {
                let base = if in_field(y) {
                    y
                } else {
                    let above = y - 1;
                    if field.contains(&above) { above } else { y + 1 }
                };
                let other = if base + 1 < field.end && (base + 1 - self.parity) % 2 != 0 {
                    base + 1
                } else {
                    base - 1
                };
                rows([(base, 0.5), (other, 0.5)])
            }
            _ => vec![(clamp(y), 1.0)],
        }
    }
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
        render(fx, args)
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
    p.set_str(kOfxPropLabel, c"Deinterlace");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Utility");
    p.set_str(
        kOfxPropPluginDescription,
        c"Interlaced footage made progressive: one field kept, the missing lines interpolated, or the fields mixed.",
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
    let mode = fx.define_param(kOfxParamTypeChoice, MODE, c"Mode");
    mode.set_strs(kOfxParamPropChoiceOption, &MODES);
    mode.set_int(kOfxParamPropDefault, 0);
    mode.set_str(
        kOfxParamPropHint,
        c"Weave does nothing; Bob keeps one field's lines; Linear interpolates the missing ones; Blend mixes the fields pair by pair.",
    );
    let order = fx.define_param(kOfxParamTypeChoice, FIELD_ORDER, c"Field order");
    order.set_strs(kOfxParamPropChoiceOption, &ORDERS);
    order.set_int(kOfxParamPropDefault, 0);
    order.set_str(
        kOfxParamPropHint,
        c"Which field the picture keeps in Bob, and the pairs Blend and the rest read by.",
    );
}

fn render(fx: Fx, args: Props) -> OfxStatus {
    let time = args.dbl(kOfxPropTime, 0);
    let [x1, y1, x2, y2]: [c_int; 4] = args.ints(kOfxImageEffectPropRenderWindow);
    let Some(out) = fx.clip(kOfxImageEffectOutputClipName).image(time) else {
        return kOfxStatFailed;
    };
    let src = fx.clip(kOfxImageEffectSimpleSourceClipName).image(time);
    if let Some(s) = &src
        && (s.depth != out.depth || s.channels != out.channels)
    {
        return kOfxStatErrImageFormat;
    }
    let channels = out.channels;
    let s = Settings::at(fx, time);
    let field = match &src {
        Some(src) => src.bounds[1] as i64..src.bounds[3] as i64,
        None => 0..0,
    };
    let columns = x1.max(out.bounds[0])..x2.min(out.bounds[2]);
    let fill = |y: c_int| {
        let Some(o) = out.row(y) else { return };
        let mix = s.blend(y as i64, field.clone());
        let (cols, n) = (columns.clone(), channels);
        // SAFETY: the output's row, the columns inside its bounds; the
        // source's rows are read only where its bounds hold them.
        unsafe {
            match out.depth {
                Depth::Float => fill_row::<f32>(o, out.bounds[0], src.as_ref(), &mix, cols, n),
                Depth::Short => fill_row::<u16>(o, out.bounds[0], src.as_ref(), &mix, cols, n),
                Depth::Byte => fill_row::<u8>(o, out.bounds[0], src.as_ref(), &mix, cols, n),
            }
        }
    };
    crate::ofx::for_rows(y1.max(out.bounds[1])..y2.min(out.bounds[3]), &fill);
    drop(src);
    drop(out);
    kOfxStatOK
}

/// The output's row from the source's mixed lines: each pixel the sum of
/// the lines' samples by their weights (a sample the source has not is no
/// part of the mix).
///
/// # Safety
/// `out` is the output's row at `out_x1`; every row in `mix` is one `src`
/// has, when `src` is there.
unsafe fn fill_row<T: Channel>(
    out: *mut u8,
    out_x1: c_int,
    src: Option<&Image>,
    mix: &[(i64, f64)],
    columns: std::ops::Range<c_int>,
    channels: usize,
) {
    let out = out as *mut T;
    // Each mixed line's row pointer, read once.
    let lines: Vec<Option<(*const u8, c_int)>> = mix
        .iter()
        .map(|(r, _)| {
            src.and_then(|s| {
                let row = s.row(*r as c_int)?;
                Some((row as *const u8, s.bounds[0]))
            })
        })
        .collect();
    for x in columns {
        let o = unsafe { out.add((x - out_x1) as usize * channels) };
        for c in 0..channels {
            let mut sum = 0.0f32;
            let mut any = false;
            for ((_, w), line) in mix.iter().zip(lines.iter()) {
                if let Some((row, first)) = line {
                    let (row, first) = (*row, *first);
                    if x >= first {
                        let i = (x - first) as usize * channels + c;
                        // SAFETY: a channel of a pixel the line's row has.
                        sum += unsafe { *(row as *const T).add(i) }.get() * *w as f32;
                        any = true;
                    }
                }
            }
            // SAFETY: a channel of a pixel the output's row has.
            unsafe { *o.add(c) = T::put(if any { sum } else { T::ZERO.get() }) };
        }
    }
}

/// The factory presets: the modes, in their list's order.
pub(crate) fn presets() -> Vec<Preset> {
    [
        ("Bob", 1.0, 0.0),
        ("Linear", 2.0, 0.0),
        ("Blend", 3.0, 0.0),
        ("Blend, lower first", 3.0, 1.0),
    ]
    .into_iter()
    .map(|(name, mode, order)| Preset {
        name,
        values: vec![
            ("mode", PresetValue::Num(vec![mode])),
            ("fieldOrder", PresetValue::Num(vec![order])),
        ],
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where each mode's mixes come from, over a field.
    #[test]
    fn the_modes_lines() {
        let field = 0..6;
        let s = Settings { mode: 1, parity: 0 };
        // Bob: the odd row repeats the even one above; the first row's odd
        // neighbor is below.
        assert_eq!(s.blend(0, field.clone()), vec![(0, 1.0)]);
        assert_eq!(s.blend(1, field.clone()), vec![(0, 1.0)]);
        assert_eq!(s.blend(5, field.clone()), vec![(4, 1.0)]);
        let s = Settings { mode: 2, parity: 0 };
        // Linear: the missing line from its two sides, halves.
        assert_eq!(s.blend(1, field.clone()), vec![(0, 0.5), (2, 0.5)]);
        // At the frame's last line one side is gone: the other carries it.
        assert_eq!(s.blend(5, field.clone()), vec![(4, 1.0)]);
        let s = Settings { mode: 3, parity: 0 };
        // Blend: the pair's two lines, halves — both rows the same mix.
        assert_eq!(s.blend(0, field.clone()), vec![(0, 0.5), (1, 0.5)]);
        assert_eq!(s.blend(1, field.clone()), vec![(0, 0.5), (1, 0.5)]);
        let s = Settings { mode: 3, parity: 1 };
        // Lower first: the pairs start at the odd rows.
        assert_eq!(s.blend(1, field.clone()), vec![(1, 0.5), (2, 0.5)]);
        assert_eq!(s.blend(2, field.clone()), vec![(1, 0.5), (2, 0.5)]);
        // Weave: the row itself, whatever the parity.
        let s = Settings { mode: 0, parity: 1 };
        assert_eq!(s.blend(3, field), vec![(3, 1.0)]);
        assert!(s.changes_nothing());
    }
}
