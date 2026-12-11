//! NTSC: ntsc-rs's analog-television simulation, ported as one of
//! BananaV's own plug-ins.
//!
//! The picture goes through the television signal and comes back: the
//! color's composite encoding and its decoding (the demodulation filter's
//! notch, box or comb), the luminance's smear and the ringing around hard
//! edges, the snow and the grain (luma and chroma noise, whose frequency
//! and intensity are set apart), the chroma phase's wobble, the color's
//! bleed along and down the lines, and a VHS tape's wear (its recording
//! speeds' cut of the high frequencies, the chroma's loss, the sharpening
//! that reads a tape back with, the wave at the picture's edges, the head
//! switching's band at the bottom, the tracking noise's bands).
//!
//! The parameters are ntsc-rs's own "easy" panel's (its values, ranges and
//! defaults), the two settings its panel leaves out (the color's bleed,
//! which its standard panel has) added; the processing is its core, the
//! `ntsc-rs` crate, built into BananaV (see `vendor/ntsc-rs/BANANAV.md`).
//! A frame's noise comes from the seed and the frame's number together, so
//! a render of one time always draws the same picture.
//!
//! The whole frame goes through at once (the signal is filtered along and
//! across the lines), so the plug-in takes no tiles: the host draws the
//! frame whole, at whatever scale the preview asks for.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};

use ntsc_rs::{
    NtscEffect,
    settings::easy::{EasyMode, setting_id},
    settings::{EnumValue, GetSetFieldError, Settings as NtscSettings},
    yiq_fielding::Rgbx,
};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::colors::Channel;
use crate::ofx::{Depth, Fx, Image, Props, is, suites};
use crate::{Preset, PresetValue};

pub(crate) const ID: &CStr = c"org.bananav.Ntsc";

const SEED: &CStr = c"seed";
const FIELD: &CStr = c"field";
const FILTER: &CStr = c"filter";
const DEMOD: &CStr = c"demod";
const SATURATION: &CStr = c"saturation";
const SMEAR: &CStr = c"smear";
const RINGING: &CStr = c"ringing";
const SNOW: &CStr = c"snow";
const BLEED_H: &CStr = c"bleed_h";
const BLEED_V: &CStr = c"bleed_v";
const PHASE: &CStr = c"phase";
const LUMA_NOISE: &CStr = c"luma_noise";
const LUMA_NOISE_ON: &CStr = c"luma_noise_on";
const LUMA_NOISE_FREQ: &CStr = c"luma_noise_frequency";
const LUMA_NOISE_INT: &CStr = c"luma_noise_intensity";
const CHROMA_NOISE: &CStr = c"chroma_noise";
const CHROMA_NOISE_ON: &CStr = c"chroma_noise_on";
const CHROMA_NOISE_FREQ: &CStr = c"chroma_noise_frequency";
const CHROMA_NOISE_INT: &CStr = c"chroma_noise_intensity";
const VHS: &CStr = c"vhs";
const VHS_ON: &CStr = c"vhs_on";
const TAPE_SPEED: &CStr = c"tape_speed";
const VHS_CHROMA_LOSS: &CStr = c"vhs_chroma_loss";
const VHS_SHARPEN: &CStr = c"vhs_sharpen";
const VHS_EDGE_WAVE: &CStr = c"vhs_edge_wave";
const VHS_HEAD_SWITCHING: &CStr = c"vhs_head_switching";
const TRACKING: &CStr = c"tracking_noise";
const TRACKING_HEIGHT: &CStr = c"tracking_noise_height";
const TRACKING_INT: &CStr = c"tracking_noise_intensity";

/// The fields a frame may be read as, in the menu's order: their indexes
/// are ntsc-rs's `UseField`'s values.
const FIELDS: [u32; 6] = [
    4, // Interleaved (upper first)
    5, // Interleaved (lower first)
    0, // Alternating
    1, // Upper only
    2, // Lower only
    3, // Both
];
const FIELD_NAMES: [&CStr; 6] = [
    c"Interleaved (upper first)",
    c"Interleaved (lower first)",
    c"Alternating",
    c"Upper only",
    c"Lower only",
    c"Both",
];

/// The low-pass filters: ntsc-rs's `FilterType`'s values in the menu's
/// order.
const FILTERS: [u32; 2] = [1, 0]; // Butterworth (sharper), Constant K (blurry)
const FILTER_NAMES: [&CStr; 2] = [c"Butterworth (sharper)", c"Constant K (blurry)"];

/// The chroma demodulation filters: ntsc-rs's `ChromaDemodulationFilter`'s
/// values in the menu's order.
const DEMODS: [u32; 6] = [1, 0, 2, 3, 4, 5];
const DEMOD_NAMES: [&CStr; 6] = [
    c"Notch",
    c"Box",
    c"One-line comb",
    c"Two-line comb",
    c"2D",
    c"2D adaptive",
];

/// The VHS tape speeds: ntsc-rs's `VHSTapeSpeed`'s values in the menu's
/// order.
const SPEEDS: [u32; 4] = [1, 2, 3, 0]; // SP, LP, EP, None
const SPEED_NAMES: [&CStr; 4] = [c"SP", c"LP", c"EP", c"None"];

/// A frame larger than this is refused (with an error, not a crash): at
/// sixty megapixels the YIQ work takes minutes and more memory than a
/// phone has.
const MAX_PIXELS: usize = 64_000_000;

/// The settings at a time.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Settings {
    pub seed: i32,
    pub field: usize,
    pub filter: usize,
    pub demod: usize,
    pub saturation: f64,
    pub smear: f64,
    pub ringing: f64,
    pub snow: f64,
    pub bleed_h: f64,
    pub bleed_v: i32,
    pub phase: f64,
    pub luma_noise: bool,
    pub luma_noise_frequency: f64,
    pub luma_noise_intensity: f64,
    pub chroma_noise: bool,
    pub chroma_noise_frequency: f64,
    pub chroma_noise_intensity: f64,
    pub vhs: bool,
    pub tape_speed: usize,
    pub chroma_loss: f64,
    pub sharpen: f64,
    pub edge_wave: f64,
    pub head_switching: f64,
    pub tracking: bool,
    pub tracking_height: i32,
    pub tracking_intensity: f64,
}

impl Settings {
    fn at(fx: Fx, time: f64) -> Settings {
        Settings {
            seed: fx.param(SEED).int_at(time),
            field: fx.param(FIELD).int_at(time).max(0) as usize,
            filter: fx.param(FILTER).int_at(time).max(0) as usize,
            demod: fx.param(DEMOD).int_at(time).max(0) as usize,
            saturation: fx.param(SATURATION).f64_at(time),
            smear: fx.param(SMEAR).f64_at(time),
            ringing: fx.param(RINGING).f64_at(time),
            snow: fx.param(SNOW).f64_at(time),
            bleed_h: fx.param(BLEED_H).f64_at(time),
            bleed_v: fx.param(BLEED_V).int_at(time),
            phase: fx.param(PHASE).f64_at(time),
            luma_noise: fx.param(LUMA_NOISE_ON).int_at(time) != 0,
            luma_noise_frequency: fx.param(LUMA_NOISE_FREQ).f64_at(time),
            luma_noise_intensity: fx.param(LUMA_NOISE_INT).f64_at(time),
            chroma_noise: fx.param(CHROMA_NOISE_ON).int_at(time) != 0,
            chroma_noise_frequency: fx.param(CHROMA_NOISE_FREQ).f64_at(time),
            chroma_noise_intensity: fx.param(CHROMA_NOISE_INT).f64_at(time),
            vhs: fx.param(VHS_ON).int_at(time) != 0,
            tape_speed: fx.param(TAPE_SPEED).int_at(time).max(0) as usize,
            chroma_loss: fx.param(VHS_CHROMA_LOSS).f64_at(time),
            sharpen: fx.param(VHS_SHARPEN).f64_at(time),
            edge_wave: fx.param(VHS_EDGE_WAVE).f64_at(time),
            head_switching: fx.param(VHS_HEAD_SWITCHING).f64_at(time),
            tracking: fx.param(TRACKING).int_at(time) != 0,
            tracking_height: fx.param(TRACKING_HEIGHT).int_at(time),
            tracking_intensity: fx.param(TRACKING_INT).f64_at(time),
        }
    }

    /// The simulation's own settings: ntsc-rs's "easy" panel filled from
    /// these, its bleed (which the easy panel leaves out) set after.
    pub(crate) fn ntsc_effect(&self) -> Result<NtscEffect, GetSetFieldError> {
        let mut e = EasyMode::default();
        e.set_field(&setting_id::RANDOM_SEED, self.seed)?;
        e.set_field(&setting_id::USE_FIELD, EnumValue(pick(&FIELDS, self.field)))?;
        e.set_field(
            &setting_id::FILTER_TYPE,
            EnumValue(pick(&FILTERS, self.filter)),
        )?;
        e.set_field(
            &setting_id::CHROMA_DEMODULATION_FILTER,
            EnumValue(pick(&DEMODS, self.demod)),
        )?;
        e.set_field(&setting_id::SATURATION, self.saturation as f32)?;
        e.set_field(&setting_id::LUMA_SMEAR, self.smear as f32)?;
        e.set_field(&setting_id::RINGING, self.ringing as f32)?;
        e.set_field(&setting_id::SNOW, self.snow as f32)?;
        e.set_field(&setting_id::CHROMA_PHASE_NOISE, self.phase as f32)?;
        e.set_field(&setting_id::LUMA_NOISE_ENABLED, self.luma_noise)?;
        e.set_field(
            &setting_id::LUMA_NOISE_FREQUENCY,
            self.luma_noise_frequency as f32,
        )?;
        e.set_field(
            &setting_id::LUMA_NOISE_INTENSITY,
            self.luma_noise_intensity as f32,
        )?;
        e.set_field(&setting_id::CHROMA_NOISE_ENABLED, self.chroma_noise)?;
        e.set_field(
            &setting_id::CHROMA_NOISE_FREQUENCY,
            self.chroma_noise_frequency as f32,
        )?;
        e.set_field(
            &setting_id::CHROMA_NOISE_INTENSITY,
            self.chroma_noise_intensity as f32,
        )?;
        e.set_field(&setting_id::VHS_SETTINGS, self.vhs)?;
        e.set_field(
            &setting_id::VHS_TAPE_SPEED,
            EnumValue(pick(&SPEEDS, self.tape_speed)),
        )?;
        e.set_field(&setting_id::VHS_CHROMA_LOSS, self.chroma_loss as f32)?;
        e.set_field(&setting_id::VHS_SHARPEN, self.sharpen as f32)?;
        e.set_field(&setting_id::VHS_EDGE_WAVE, self.edge_wave as f32)?;
        e.set_field(&setting_id::VHS_HEAD_SWITCHING, self.head_switching as f32)?;
        e.set_field(&setting_id::TRACKING_NOISE_ENABLED, self.tracking)?;
        e.set_field(&setting_id::TRACKING_NOISE_HEIGHT, self.tracking_height)?;
        e.set_field(
            &setting_id::TRACKING_NOISE_INTENSITY,
            self.tracking_intensity as f32,
        )?;
        let mut effect = NtscEffect::from(&e);
        effect.chroma_delay_horizontal = self.bleed_h as f32;
        effect.chroma_delay_vertical = self.bleed_v;
        Ok(effect)
    }
}

/// The `i`th of `values` (the last one when `i` runs past them, so an
/// old project's out-of-menu value never breaks a render).
fn pick(values: &[u32], i: usize) -> u32 {
    values[i.min(values.len() - 1)]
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
    let (args, _out) = (Props(in_args), Props(out_args));
    if is(action, kOfxActionDescribe) {
        describe(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionDescribeInContext) {
        describe_in_context(fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionRender) {
        render(fx, args)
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
    p.set_str(kOfxPropLabel, c"NTSC");
    p.set_str(kOfxImageEffectPluginPropGrouping, c"BananaV/Creative");
    p.set_str(
        kOfxPropPluginDescription,
        c"The picture through the television's analog signal and back: composite color, the luminance's smear and ringing, snow and grain, the color's bleed, a VHS tape's wear. ntsc-rs's simulation (MIT, ISC or Apache-2.0), ported to BananaV's own plug-ins.",
    );
    p.set_strs(
        kOfxImageEffectPropSupportedContexts,
        &[kOfxImageEffectContextFilter, kOfxImageEffectContextGeneral],
    );
    p.set_strs(
        kOfxImageEffectPropSupportedPixelDepths,
        &[kOfxBitDepthFloat, kOfxBitDepthShort, kOfxBitDepthByte],
    );
    // The signal is filtered along and across the lines: the whole frame
    // goes through at once, and a frame is a frame's worth of picture.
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
    let number =
        |name: &CStr, label: &CStr, default: f64, range: [f64; 2], shown: [f64; 2], hint: &CStr| {
            let p = fx.define_param(kOfxParamTypeDouble, name, label);
            p.set_dbl(kOfxParamPropDefault, default);
            p.set_dbl(kOfxParamPropMin, range[0]);
            p.set_dbl(kOfxParamPropMax, range[1]);
            p.set_dbl(kOfxParamPropDisplayMin, shown[0]);
            p.set_dbl(kOfxParamPropDisplayMax, shown[1]);
            p.set_str(kOfxParamPropHint, hint);
        };
    let toggle = |name: &CStr, label: &CStr, default: bool, hint: &CStr| {
        let p = fx.define_param(kOfxParamTypeBoolean, name, label);
        p.set_int(kOfxParamPropDefault, default as c_int);
        // They animate, as VEGAS's do (each with its clock).
        p.set_int(kOfxParamPropAnimates, 1);
        p.set_str(kOfxParamPropHint, hint);
    };
    let menu = |name: &CStr, label: &CStr, options: &[&CStr], default: c_int, hint: &CStr| {
        let p = fx.define_param(kOfxParamTypeChoice, name, label);
        p.set_strs(kOfxParamPropChoiceOption, options);
        p.set_int(kOfxParamPropDefault, default);
        p.set_str(kOfxParamPropHint, hint);
    };
    let seed = fx.define_param(kOfxParamTypeInteger, SEED, c"Random seed");
    seed.set_int(kOfxParamPropDefault, 0);
    seed.set_int(kOfxParamPropMin, 0);
    seed.set_int(kOfxParamPropMax, 2_000_000_000);
    seed.set_str(
        kOfxParamPropHint,
        c"The noise's starting point: each value draws its own grain.",
    );
    menu(
        FIELD,
        c"Use field",
        &FIELD_NAMES,
        0,
        c"Which rows of the source are used: a full picture (Both), every other one, or the two fields of an interlaced tape.",
    );
    menu(
        FILTER,
        c"Lowpass filter type",
        &FILTER_NAMES,
        0,
        c"How the signal's frequencies are cut: Butterworth keeps it sharper, Constant K blurs longer.",
    );
    menu(
        DEMOD,
        c"Chroma demodulation",
        &DEMOD_NAMES,
        0,
        c"How the color comes back out of the signal: the more of the picture a filter reads, the less the colors bleed.",
    );
    number(
        SATURATION,
        c"Saturation",
        0.25,
        [-1.0, 2.0],
        [-1.0, 2.0],
        c"The high frequencies boosted: brighter, sharper colors (and more to decode).",
    );
    number(
        SMEAR,
        c"Luma smear",
        0.2,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How much the brightness runs into the lines after it.",
    );
    number(
        RINGING,
        c"Ringing",
        0.5,
        [0.0, 1.0],
        [0.0, 1.0],
        c"The echoes a hard edge leaves in the signal.",
    );
    number(
        SNOW,
        c"Snow",
        0.0005,
        [0.0, 100.0],
        [0.0, 1.0],
        c"The random speckles of a weak signal (their frequency: type the whole range, the slider shows the small values).",
    );
    number(
        BLEED_H,
        c"Color bleed (horizontal)",
        0.0,
        [-40.0, 40.0],
        [-10.0, 10.0],
        c"The color's shift along the lines, in samples.",
    );
    let v = fx.define_param(kOfxParamTypeInteger, BLEED_V, c"Color bleed (vertical)");
    v.set_int(kOfxParamPropDefault, 0);
    v.set_int(kOfxParamPropMin, -20);
    v.set_int(kOfxParamPropMax, 20);
    v.set_str(
        kOfxParamPropHint,
        c"The color's shift down the lines, in rows.",
    );
    number(
        PHASE,
        c"Chroma phase noise",
        0.01,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How much the colors' phase wanders in the lines.",
    );
    let g = fx.define_param(kOfxParamTypeGroup, LUMA_NOISE, c"Luma noise");
    g.set_str(kOfxParamPropHint, c"The grain in the brightness.");
    toggle(
        LUMA_NOISE_ON,
        c"Enable",
        true,
        c"Whether the brightness carries grain.",
    );
    number(
        LUMA_NOISE_FREQ,
        c"Frequency",
        0.1,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How large the grain's specks are.",
    );
    number(
        LUMA_NOISE_INT,
        c"Intensity",
        0.01,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How strong the grain is.",
    );
    let g = fx.define_param(kOfxParamTypeGroup, CHROMA_NOISE, c"Chroma noise");
    g.set_str(kOfxParamPropHint, c"The grain in the color.");
    toggle(
        CHROMA_NOISE_ON,
        c"Enable",
        true,
        c"Whether the color carries grain.",
    );
    number(
        CHROMA_NOISE_FREQ,
        c"Frequency",
        0.05,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How large the grain's specks are.",
    );
    number(
        CHROMA_NOISE_INT,
        c"Intensity",
        0.1,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How strong the grain is.",
    );
    let g = fx.define_param(kOfxParamTypeGroup, VHS, c"VHS emulation");
    g.set_str(
        kOfxParamPropHint,
        c"The wear of a tape: its speeds, its head, its tracking.",
    );
    toggle(
        VHS_ON,
        c"Enable",
        false,
        c"Whether the tape's wear is drawn.",
    );
    menu(
        TAPE_SPEED,
        c"Tape speed",
        &SPEED_NAMES,
        0,
        c"The recording speed: the slower it is, the less of the high frequencies survives.",
    );
    number(
        VHS_CHROMA_LOSS,
        c"Chroma loss",
        0.0,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How much of the color a tape (and its generations) loses.",
    );
    number(
        VHS_SHARPEN,
        c"Sharpen",
        0.0,
        [0.0, 1.0],
        [0.0, 1.0],
        c"The sharpening a player reads a tape back with.",
    );
    number(
        VHS_EDGE_WAVE,
        c"Edge wave",
        0.5,
        [0.0, 20.0],
        [0.0, 2.0],
        c"The picture's edges waving, as a tape's tension pulls them.",
    );
    number(
        VHS_HEAD_SWITCHING,
        c"Head switching",
        6.0,
        [0.0, 24.0],
        [0.0, 24.0],
        c"The band of noise and shift at the bottom, where the heads change.",
    );
    toggle(
        TRACKING,
        c"Tracking noise",
        true,
        c"The bands of a tape out of track.",
    );
    let t = fx.define_param(kOfxParamTypeInteger, TRACKING_HEIGHT, c"Tracking height");
    t.set_int(kOfxParamPropDefault, 12);
    t.set_int(kOfxParamPropMin, 0);
    t.set_int(kOfxParamPropMax, 120);
    t.set_str(
        kOfxParamPropHint,
        c"How tall the tracking's bands are, in rows.",
    );
    number(
        TRACKING_INT,
        c"Tracking intensity",
        0.5,
        [0.0, 1.0],
        [0.0, 1.0],
        c"How strong the tracking's bands are.",
    );
}

/// A preset's parameter names, kept apart from the settings' constants (a
/// preset names a parameter for the project's files, its names never
/// change).
const SEED_NAME: &str = "seed";
const FIELD_NAME: &str = "field";
const FILTER_NAME: &str = "filter";
const DEMOD_NAME: &str = "demod";
const SATURATION_NAME: &str = "saturation";
const SMEAR_NAME: &str = "smear";
const RINGING_NAME: &str = "ringing";
const SNOW_NAME: &str = "snow";
const BLEED_H_NAME: &str = "bleed_h";
const BLEED_V_NAME: &str = "bleed_v";
const PHASE_NAME: &str = "phase";
const LUMA_ON_NAME: &str = "luma_noise_on";
const LUMA_FREQ_NAME: &str = "luma_noise_frequency";
const LUMA_INT_NAME: &str = "luma_noise_intensity";
const CHROMA_ON_NAME: &str = "chroma_noise_on";
const CHROMA_FREQ_NAME: &str = "chroma_noise_frequency";
const CHROMA_INT_NAME: &str = "chroma_noise_intensity";
const VHS_ON_NAME: &str = "vhs_on";
const SPEED_NAME: &str = "tape_speed";
const VLOSS_NAME: &str = "vhs_chroma_loss";
const VSHARPEN_NAME: &str = "vhs_sharpen";
const VWAVE_NAME: &str = "vhs_edge_wave";
const VHEAD_NAME: &str = "vhs_head_switching";
const TRACK_ON_NAME: &str = "tracking_noise";
const TRACK_H_NAME: &str = "tracking_noise_height";
const TRACK_I_NAME: &str = "tracking_noise_intensity";

/// The factory presets: ntsc-rs's looks, every parameter named (as VEGAS's
/// do).
pub(crate) fn presets() -> Vec<Preset> {
    let mut v = Vec::new();
    let mut preset = |name: &'static str, values: &[(&'static str, f64)]| {
        v.push(Preset {
            name,
            values: values
                .iter()
                .map(|(n, x)| (*n, PresetValue::Num(vec![*x])))
                .collect(),
        });
    };
    preset(
        "Composite Video",
        &[
            (SEED_NAME, 0.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 0.0),
            (SATURATION_NAME, 0.25),
            (SMEAR_NAME, 0.2),
            (RINGING_NAME, 0.5),
            (SNOW_NAME, 0.0005),
            (BLEED_H_NAME, 0.0),
            (BLEED_V_NAME, 0.0),
            (PHASE_NAME, 0.01),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.1),
            (LUMA_INT_NAME, 0.01),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.05),
            (CHROMA_INT_NAME, 0.1),
            (VHS_ON_NAME, 0.0),
            (SPEED_NAME, 0.0),
            (VLOSS_NAME, 0.0),
            (VSHARPEN_NAME, 0.0),
            (VWAVE_NAME, 0.5),
            (VHEAD_NAME, 6.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 12.0),
            (TRACK_I_NAME, 0.5),
        ],
    );
    preset(
        "Bad Reception",
        &[
            (SEED_NAME, 1.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 0.0),
            (SATURATION_NAME, 0.5),
            (SMEAR_NAME, 0.4),
            (RINGING_NAME, 0.8),
            (SNOW_NAME, 0.5),
            (BLEED_H_NAME, 1.0),
            (BLEED_V_NAME, 0.0),
            (PHASE_NAME, 0.1),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.4),
            (LUMA_INT_NAME, 0.08),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.4),
            (CHROMA_INT_NAME, 0.3),
            (VHS_ON_NAME, 0.0),
            (SPEED_NAME, 0.0),
            (VLOSS_NAME, 0.0),
            (VSHARPEN_NAME, 0.0),
            (VWAVE_NAME, 0.5),
            (VHEAD_NAME, 6.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 12.0),
            (TRACK_I_NAME, 0.5),
        ],
    );
    preset(
        "Clean Signal",
        &[
            (SEED_NAME, 0.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 5.0),
            (SATURATION_NAME, 0.1),
            (SMEAR_NAME, 0.05),
            (RINGING_NAME, 0.15),
            (SNOW_NAME, 0.0),
            (BLEED_H_NAME, 0.0),
            (BLEED_V_NAME, 0.0),
            (PHASE_NAME, 0.001),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.1),
            (LUMA_INT_NAME, 0.002),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.05),
            (CHROMA_INT_NAME, 0.01),
            (VHS_ON_NAME, 0.0),
            (SPEED_NAME, 0.0),
            (VLOSS_NAME, 0.0),
            (VSHARPEN_NAME, 0.0),
            (VWAVE_NAME, 0.5),
            (VHEAD_NAME, 6.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 12.0),
            (TRACK_I_NAME, 0.5),
        ],
    );
    preset(
        "Ghosting",
        &[
            (SEED_NAME, 0.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 0.0),
            (SATURATION_NAME, 0.25),
            (SMEAR_NAME, 0.2),
            (RINGING_NAME, 0.5),
            (SNOW_NAME, 0.0005),
            (BLEED_H_NAME, 3.0),
            (BLEED_V_NAME, 2.0),
            (PHASE_NAME, 0.01),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.1),
            (LUMA_INT_NAME, 0.01),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.05),
            (CHROMA_INT_NAME, 0.1),
            (VHS_ON_NAME, 0.0),
            (SPEED_NAME, 0.0),
            (VLOSS_NAME, 0.0),
            (VSHARPEN_NAME, 0.0),
            (VWAVE_NAME, 0.5),
            (VHEAD_NAME, 6.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 12.0),
            (TRACK_I_NAME, 0.5),
        ],
    );
    preset(
        "VHS",
        &[
            (SEED_NAME, 0.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 0.0),
            (SATURATION_NAME, 0.25),
            (SMEAR_NAME, 0.2),
            (RINGING_NAME, 0.5),
            (SNOW_NAME, 0.0005),
            (BLEED_H_NAME, 0.0),
            (BLEED_V_NAME, 0.0),
            (PHASE_NAME, 0.01),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.1),
            (LUMA_INT_NAME, 0.01),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.05),
            (CHROMA_INT_NAME, 0.1),
            (VHS_ON_NAME, 1.0),
            (SPEED_NAME, 0.0),
            (VLOSS_NAME, 0.2),
            (VSHARPEN_NAME, 0.35),
            (VWAVE_NAME, 0.5),
            (VHEAD_NAME, 6.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 12.0),
            (TRACK_I_NAME, 0.5),
        ],
    );
    preset(
        "Worn Tape",
        &[
            (SEED_NAME, 2.0),
            (FIELD_NAME, 0.0),
            (FILTER_NAME, 0.0),
            (DEMOD_NAME, 0.0),
            (SATURATION_NAME, 0.25),
            (SMEAR_NAME, 0.35),
            (RINGING_NAME, 0.5),
            (SNOW_NAME, 0.01),
            (BLEED_H_NAME, 1.5),
            (BLEED_V_NAME, 1.0),
            (PHASE_NAME, 0.03),
            (LUMA_ON_NAME, 1.0),
            (LUMA_FREQ_NAME, 0.1),
            (LUMA_INT_NAME, 0.01),
            (CHROMA_ON_NAME, 1.0),
            (CHROMA_FREQ_NAME, 0.05),
            (CHROMA_INT_NAME, 0.1),
            (VHS_ON_NAME, 1.0),
            (SPEED_NAME, 2.0),
            (VLOSS_NAME, 0.5),
            (VSHARPEN_NAME, 0.6),
            (VWAVE_NAME, 1.0),
            (VHEAD_NAME, 10.0),
            (TRACK_ON_NAME, 1.0),
            (TRACK_H_NAME, 20.0),
            (TRACK_I_NAME, 0.8),
        ],
    );
    v
}

fn render(fx: Fx, args: Props) -> OfxStatus {
    let time = args.dbl(kOfxPropTime, 0);
    let Some(out) = fx.clip(kOfxImageEffectOutputClipName).image(time) else {
        return kOfxStatFailed;
    };
    let Some(src) = fx.clip(kOfxImageEffectSimpleSourceClipName).image(time) else {
        return kOfxStatFailed;
    };
    let [x1, y1, x2, y2] = src.bounds;
    let w = (x2 - x1).max(0) as usize;
    let h = (y2 - y1).max(0) as usize;
    if w == 0 || h == 0 {
        return kOfxStatOK;
    }
    if w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS) {
        fx.persistent_message(Some(
            c"This frame is too big for the NTSC simulation (sixty-four megapixels at most).",
        ));
        return kOfxStatErrMemory;
    }
    let settings = Settings::at(fx, time);
    let effect = match settings.ntsc_effect() {
        Ok(e) => e,
        Err(_) => return kOfxStatFailed,
    };
    // The picture as the simulation takes it: straight RGBA, a byte each
    // channel, the rows from the top down (its buffers start at the top).
    let mut buf = match picture(&src, w, h) {
        Ok(b) => b,
        Err(()) => return kOfxStatErrMemory,
    };
    let frame = time.max(0.0) as usize;
    effect.apply_effect_to_buffer::<Rgbx, u8>(
        ntsc_rs::ctx::global(),
        (w, h),
        &mut buf,
        frame,
        [1.0, 1.0],
    );
    put(&out, &src, &buf, w)
}

/// The source's pixels, straight and 8-bit, rows from the top down: `Err`
/// when the picture's memory is too much for this machine.
fn picture(src: &Image, w: usize, h: usize) -> Result<Vec<u8>, ()> {
    let n = w.checked_mul(h).and_then(|n| n.checked_mul(4)).ok_or(())?;
    let mut buf = Vec::new();
    if buf.try_reserve_exact(n).is_err() {
        return Err(());
    }
    buf.resize(n, 0);
    let [x1, y1, x2, y2] = src.bounds;
    let straight = src.unpremultiplied;
    let wide = (x2 - x1).max(0) as usize;
    for y in y1..y2 {
        let Some(row) = src.row(y) else { continue };
        let top = (y2 - 1 - y) as usize * w * 4;
        for i in 0..wide {
            let k = i * src.channels;
            let mut c = [0.0f32; 4];
            for (v, j) in c.iter_mut().zip(0..src.channels.min(4)) {
                // SAFETY: a channel of a pixel of a row the image has, in
                // its depth.
                *v = unsafe {
                    match src.depth {
                        Depth::Float => (*(row as *const f32).add(k + j)).get(),
                        Depth::Short => (*(row as *const u16).add(k + j)).get(),
                        Depth::Byte => (*row.add(k + j)).get(),
                    }
                };
            }
            if src.channels < 4 {
                c[3] = 1.0;
            }
            // Straight colors: a premultiplied picture's colors divided by
            // their alpha (nothing where it is 0).
            if !straight && c[3] > 0.0 {
                let a = c[3];
                for v in c.iter_mut().take(3) {
                    *v = (*v / a).min(1.0);
                }
            }
            let p = top + i * 4;
            for (v, ch) in buf[p..p + 4].iter_mut().zip(c) {
                *v = (ch * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    Ok(buf)
}

/// The simulation's picture written back: the alpha (which the simulation
/// does not touch) put back from the source, the colors multiplied by it
/// again where the output keeps premultiplied ones, every depth given
/// back. A row or a column the source has not (no host asks, and the
/// picture would be whole) comes out black and clear.
fn put(out: &Image, src: &Image, buf: &[u8], w: usize) -> OfxStatus {
    let [ox1, oy1, ox2, oy2] = out.bounds;
    let [sx1, sy1, sx2, sy2] = src.bounds;
    let straight = out.unpremultiplied;
    for y in oy1..oy2 {
        let Some(row) = out.row(y) else { continue };
        let inside = y >= sy1 && y < sy2;
        let top = if inside {
            (sy2 - 1 - y) as usize * w * 4
        } else {
            0
        };
        for x in ox1..ox2 {
            let k = (x - ox1) as usize * out.channels;
            let has = inside && x >= sx1 && x < sx2;
            let i = top + (x - sx1) as usize * 4;
            for j in 0..out.channels.min(4) {
                let v = if has {
                    // The simulation gives the alpha back as a full one:
                    // the source's own goes back in its place.
                    let a = f64::from(buf[i + 3]) / 255.0;
                    let mut v = f64::from(buf[i + j.min(3)]) / 255.0;
                    if !straight && j < 3 {
                        v *= a;
                    }
                    v as f32
                } else {
                    0.0
                };
                // SAFETY: a channel of a pixel of a row the output has, in
                // its depth.
                unsafe {
                    match out.depth {
                        Depth::Float => *(row as *mut f32).add(k + j) = v,
                        Depth::Short => *(row as *mut u16).add(k + j) = u16::put(v),
                        Depth::Byte => *row.add(k + j) = u8::put(v),
                    }
                }
            }
        }
    }
    kOfxStatOK
}

#[cfg(test)]
mod tests {
    use super::*;

    use ntsc_rs::settings::{UseField, VHSTapeSpeed};

    /// The settings the panel opens with (its defaults, as the OFX params
    /// carry them).
    fn defaults() -> Settings {
        Settings {
            seed: 0,
            field: 0,
            filter: 0,
            demod: 0,
            saturation: 0.25,
            smear: 0.2,
            ringing: 0.5,
            snow: 0.0005,
            bleed_h: 0.0,
            bleed_v: 0,
            phase: 0.01,
            luma_noise: true,
            luma_noise_frequency: 0.1,
            luma_noise_intensity: 0.01,
            chroma_noise: true,
            chroma_noise_frequency: 0.05,
            chroma_noise_intensity: 0.1,
            vhs: false,
            tape_speed: 0,
            chroma_loss: 0.0,
            sharpen: 0.0,
            edge_wave: 0.5,
            head_switching: 6.0,
            tracking: true,
            tracking_height: 12,
            tracking_intensity: 0.5,
        }
    }

    /// A frame run through the simulation: a checker of colors, as bytes.
    fn run(s: &Settings, w: usize, h: usize, frame: usize) -> Vec<u8> {
        let mut buf = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 4;
                buf[p] = if x % 8 < 4 { 230 } else { 20 };
                buf[p + 1] = if y % 8 < 4 { 180 } else { 40 };
                buf[p + 2] = if (x + y) % 16 < 8 { 60 } else { 200 };
                buf[p + 3] = 255;
            }
        }
        let effect = s.ntsc_effect().expect("the settings map");
        effect.apply_effect_to_buffer::<Rgbx, u8>(
            ntsc_rs::ctx::global(),
            (w, h),
            &mut buf,
            frame,
            [1.0, 1.0],
        );
        buf
    }

    /// The settings reach the simulation: the panel's knobs land where
    /// ntsc-rs reads them.
    #[test]
    fn settings_map_to_the_simulation() {
        let e = defaults().ntsc_effect().expect("the defaults map");
        assert_eq!(e.composite_sharpening, 0.25); // Saturation
        assert_eq!(e.luma_smear, 0.2);
        assert_eq!(e.chroma_delay_horizontal, 0.0);
        assert_eq!(e.chroma_delay_vertical, 0);
        assert_eq!(e.ringing.as_option().map(|r| r.intensity), Some(0.5));
        assert!(!e.vhs_settings.enabled);
        assert!(!e.composite_noise.enabled);

        let s = Settings {
            bleed_h: 2.5,
            bleed_v: -3,
            vhs: true,
            tape_speed: 2, // EP
            field: 5,      // Both (the menu's last item)
            ..defaults()
        };
        let e = s.ntsc_effect().expect("the settings map");
        assert_eq!(e.chroma_delay_horizontal, 2.5);
        assert_eq!(e.chroma_delay_vertical, -3);
        assert!(e.vhs_settings.enabled);
        assert_eq!(e.vhs_settings.settings.tape_speed, VHSTapeSpeed::EP);
        assert_eq!(e.use_field, UseField::Both);
    }

    /// The simulation draws something, and draws the same thing again at
    /// the same frame: one time, one picture.
    #[test]
    fn a_frame_draws_the_same_twice_and_differs_from_its_source() {
        let s = defaults();
        let (w, h) = (48, 32);
        let first = run(&s, w, h, 7);
        let again = run(&s, w, h, 7);
        assert_eq!(first, again, "the same frame must draw the same");
        let clean = Settings {
            snow: 0.0,
            luma_noise_intensity: 0.0,
            chroma_noise_intensity: 0.0,
            phase: 0.0,
            ..defaults()
        };
        let source = run(&clean, w, h, 7);
        // With every noise off the picture still goes through the signal:
        // the colors change (the composite encoding and its decoding).
        let mut differs = 0;
        for (a, b) in first.iter().zip(source.iter()) {
            if a != b {
                differs += 1;
            }
        }
        assert!(
            differs > w * h / 8,
            "the signal changes the picture ({differs} pixels)"
        );
    }

    /// The noise follows the seed: another seed, another grain.
    #[test]
    fn another_seed_draws_another_grain() {
        let (w, h) = (48, 32);
        let a = run(
            &Settings {
                seed: 1,
                ..defaults()
            },
            w,
            h,
            0,
        );
        let b = run(
            &Settings {
                seed: 2,
                ..defaults()
            },
            w,
            h,
            0,
        );
        assert_ne!(a, b, "the seed's grain must differ");
    }

    /// The presets name every parameter and their names do not repeat.
    #[test]
    fn presets_are_whole() {
        let presets = presets();
        assert_eq!(presets.len(), 6);
        let mut names: Vec<_> = presets.iter().map(|p| p.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), presets.len());
        for p in &presets {
            assert_eq!(p.values.len(), 26, "{} names every parameter", p.name);
        }
    }
}
