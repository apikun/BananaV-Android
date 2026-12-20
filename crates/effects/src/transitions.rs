//! BananaV's transitions: VEGAS's transition plug-ins as OpenFX ones (the
//! Transition context: the picture going out, `SourceFrom`, the one coming
//! in, `SourceTo`, and how far the transition has gone, its `Transition`
//! parameter), with VEGAS's settings as its Help describes them — Linear
//! Wipe, Clock Wipe, Iris, Barn Door, Venetian Blinds, Star Wipe, Push,
//! Slide, Squeeze, Split, Swap, Zoom, Spiral, Flash, Dissolve, Cross
//! Effect and Portals, the Loop and Peels (Page Loop, Page Peel, Page
//! Roll) and the 3D ones (3D Blinds, 3D Cascade, 3D Fly In/Out, 3D
//! Shuffle) —, each with factory presets, and one of BananaV's own: the
//! News Wipe ([`news`]), a broadcast headline's red panel and white
//! tail, the BBC News headlines' wipe. VEGAS's own panels, presets and
//! math draw the ones worked out pixel by pixel in [`pixel`], the ones
//! that move the pictures (Barn Door, Push, Slide, Swap, Squeeze, Split,
//! Zoom, Spiral) in [`moves`], Venetian Blinds in [`blinds`], Portals in
//! [`portals`], the pages in [`pages`] and the 3D ones in [`cards`]. The
//! GL transitions ([`gl`]) run GLSL code: their own pixel by pixel.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_void};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

use crate::Preset;
use crate::kit::Spec;
use crate::ofx::{Fx, Props, for_rows, is, suites};

mod blinds;
mod cards;
mod channel_flip;
mod crt_power;
mod flare;
pub(crate) mod gl;
mod glitch;
mod ink_bleed;
mod moves;
mod news;
mod pages;
mod pixel;
mod portals;
mod slats;
mod static_dissolve;
mod sting;
mod test_card;
mod vertical_hold;
mod whip_pan;

pub(crate) use pixel::{Frame, framed};

/// One of the transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    LinearWipe,
    ClockWipe,
    Iris,
    BarnDoor,
    VenetianBlinds,
    StarWipe,
    Push,
    Slide,
    Squeeze,
    Split,
    Swap,
    Zoom,
    Spiral,
    Flash,
    Dissolve,
    CrossEffect,
    Portals,
    Blinds3D,
    Cascade3D,
    FlyInOut3D,
    Shuffle3D,
    PageLoop,
    PagePeel,
    PageRoll,
    NewsWipe,
    ChannelFlip,
    Glitch,
    Sting,
    CrtPower,
    StaticDissolve,
    TestCardWipe,
    WhipPan,
    VerticalHold,
    InkBleed,
    Flare,
    Slats,
}

impl Kind {
    pub(crate) const ALL: [Kind; 36] = [
        Kind::LinearWipe,
        Kind::ClockWipe,
        Kind::Iris,
        Kind::BarnDoor,
        Kind::VenetianBlinds,
        Kind::StarWipe,
        Kind::Push,
        Kind::Slide,
        Kind::Squeeze,
        Kind::Split,
        Kind::Swap,
        Kind::Zoom,
        Kind::Spiral,
        Kind::Flash,
        Kind::Dissolve,
        Kind::CrossEffect,
        Kind::Portals,
        Kind::Blinds3D,
        Kind::Cascade3D,
        Kind::FlyInOut3D,
        Kind::Shuffle3D,
        Kind::PageLoop,
        Kind::PagePeel,
        Kind::PageRoll,
        Kind::NewsWipe,
        Kind::ChannelFlip,
        Kind::Glitch,
        Kind::Sting,
        Kind::CrtPower,
        Kind::StaticDissolve,
        Kind::TestCardWipe,
        Kind::WhipPan,
        Kind::VerticalHold,
        Kind::InkBleed,
        Kind::Flare,
        Kind::Slats,
    ];

    pub(crate) fn id(self) -> &'static CStr {
        match self {
            Kind::LinearWipe => c"org.bananav.LinearWipe",
            Kind::ClockWipe => c"org.bananav.ClockWipe",
            Kind::Iris => c"org.bananav.Iris",
            Kind::BarnDoor => c"org.bananav.BarnDoor",
            Kind::VenetianBlinds => c"org.bananav.VenetianBlinds",
            Kind::StarWipe => c"org.bananav.StarWipe",
            Kind::Push => c"org.bananav.Push",
            Kind::Slide => c"org.bananav.Slide",
            Kind::Squeeze => c"org.bananav.Squeeze",
            Kind::Split => c"org.bananav.Split",
            Kind::Swap => c"org.bananav.Swap",
            Kind::Zoom => c"org.bananav.Zoom",
            Kind::Spiral => c"org.bananav.Spiral",
            Kind::Flash => c"org.bananav.Flash",
            Kind::Dissolve => c"org.bananav.Dissolve",
            Kind::CrossEffect => c"org.bananav.CrossEffect",
            Kind::Portals => c"org.bananav.Portals",
            Kind::Blinds3D => c"org.bananav.Blinds3D",
            Kind::Cascade3D => c"org.bananav.Cascade3D",
            Kind::FlyInOut3D => c"org.bananav.FlyInOut3D",
            Kind::Shuffle3D => c"org.bananav.Shuffle3D",
            Kind::PageLoop => c"org.bananav.PageLoop",
            Kind::PagePeel => c"org.bananav.PagePeel",
            Kind::PageRoll => c"org.bananav.PageRoll",
            Kind::NewsWipe => c"org.bananav.NewsWipe",
            Kind::ChannelFlip => c"org.bananav.ChannelFlip",
            Kind::Glitch => c"org.bananav.Glitch",
            Kind::Sting => c"org.bananav.Sting",
            Kind::CrtPower => c"org.bananav.CrtPower",
            Kind::StaticDissolve => c"org.bananav.StaticDissolve",
            Kind::TestCardWipe => c"org.bananav.TestCardWipe",
            Kind::WhipPan => c"org.bananav.WhipPan",
            Kind::VerticalHold => c"org.bananav.VerticalHold",
            Kind::InkBleed => c"org.bananav.InkBleed",
            Kind::Flare => c"org.bananav.Flare",
            Kind::Slats => c"org.bananav.Slats",
        }
    }

    fn label(self) -> &'static CStr {
        match self {
            Kind::LinearWipe => c"Linear Wipe",
            Kind::ClockWipe => c"Clock Wipe",
            Kind::Iris => c"Iris",
            Kind::BarnDoor => c"Barn Door",
            Kind::VenetianBlinds => c"Venetian Blinds",
            Kind::StarWipe => c"Star Wipe",
            Kind::Push => c"Push",
            Kind::Slide => c"Slide",
            Kind::Squeeze => c"Squeeze",
            Kind::Split => c"Split",
            Kind::Swap => c"Swap",
            Kind::Zoom => c"Zoom",
            Kind::Spiral => c"Spiral",
            Kind::Flash => c"Flash",
            Kind::Dissolve => c"Dissolve",
            Kind::CrossEffect => c"Cross Effect",
            Kind::Portals => c"Portals",
            Kind::Blinds3D => c"3D Blinds",
            Kind::Cascade3D => c"3D Cascade",
            Kind::FlyInOut3D => c"3D Fly In/Out",
            Kind::Shuffle3D => c"3D Shuffle",
            Kind::PageLoop => c"Page Loop",
            Kind::PagePeel => c"Page Peel",
            Kind::PageRoll => c"Page Roll",
            Kind::NewsWipe => c"News Wipe",
            Kind::ChannelFlip => c"Channel Flip",
            Kind::Glitch => c"Glitch",
            Kind::Sting => c"Sting",
            Kind::CrtPower => c"CRT Power",
            Kind::StaticDissolve => c"Static Dissolve",
            Kind::TestCardWipe => c"Test Card Wipe",
            Kind::WhipPan => c"Whip Pan",
            Kind::VerticalHold => c"Vertical Hold",
            Kind::InkBleed => c"Ink Bleed",
            Kind::Flare => c"Flare",
            Kind::Slats => c"Slats",
        }
    }

    /// The Transitions window's category (as VEGAS groups them).
    fn grouping(self) -> &'static CStr {
        match self {
            Kind::LinearWipe
            | Kind::ClockWipe
            | Kind::Iris
            | Kind::BarnDoor
            | Kind::VenetianBlinds
            | Kind::StarWipe => c"BananaV/Wipes",
            Kind::Push | Kind::Slide | Kind::Squeeze | Kind::Split | Kind::Portals => {
                c"BananaV/Reveals"
            }
            Kind::Swap
            | Kind::Zoom
            | Kind::Spiral
            | Kind::Blinds3D
            | Kind::Cascade3D
            | Kind::FlyInOut3D
            | Kind::Shuffle3D => c"BananaV/3D Effects",
            Kind::PageLoop | Kind::PagePeel | Kind::PageRoll => c"BananaV/Loop and Peels",
            Kind::NewsWipe => c"BananaV/Wipes",
            Kind::ChannelFlip | Kind::Glitch => c"BananaV/Wipes",
            Kind::Sting => c"BananaV/Fades",
            Kind::Flash | Kind::Dissolve | Kind::CrossEffect => c"BananaV/Fades",
            Kind::CrtPower | Kind::StaticDissolve => c"BananaV/Fades",
            Kind::TestCardWipe => c"BananaV/Wipes",
            Kind::WhipPan => c"BananaV/Reveals",
            Kind::VerticalHold | Kind::InkBleed => c"BananaV/Wipes",
            Kind::Flare | Kind::Slats => c"BananaV/Reveals",
        }
    }

    fn description(self) -> &'static CStr {
        match self {
            Kind::LinearWipe => {
                c"An edge sweeps across the picture at any angle, revealing the next one; feather it for a softer change."
            }
            Kind::ClockWipe => c"A clock hand sweeps around, clockwise or not, revealing the next picture.",
            Kind::Iris => {
                c"A shape grows from a point (or closes on it) onto the next picture, repeated in rows and columns if you like, with a border."
            }
            Kind::BarnDoor => c"Two doors open from the middle, or close from the edges, onto the next picture.",
            Kind::VenetianBlinds => c"The next picture shows as window blinds open, at any angle.",
            Kind::StarWipe => c"A star grows (or shrinks) onto the next picture: its arms, their length, rings of stars.",
            Kind::Push => c"The next picture comes in and pushes the first one out of the frame, or slides over it.",
            Kind::Slide => c"The next picture slides in over the first one, or the first slides away from it.",
            Kind::Squeeze => {
                c"The next picture comes in squeezed and stretches out as the first one is squeezed away."
            }
            Kind::Split => c"One picture splits into four parts that open onto the other or close over it.",
            Kind::Swap => c"The pictures slide aside and change places.",
            Kind::Zoom => c"The next picture grows from a point to fill the frame.",
            Kind::Spiral => c"A picture moves in a circling slide, in or out, growing or shrinking.",
            Kind::Flash => c"A camera-like flash of light between the pictures.",
            Kind::Dissolve => c"One picture fades into the other.",
            Kind::CrossEffect => {
                c"A crossfade with a zoom, pixelation or blur that peaks halfway and resolves into the next picture."
            }
            Kind::Portals => c"Squares of the next picture fly in over the first one.",
            Kind::Blinds3D => c"The next picture shows as blinds spin open, each drawn in depth.",
            Kind::Cascade3D => c"The next picture drapes down over the first one, fold after fold.",
            Kind::FlyInOut3D => c"A picture flies in from a point in space, or out to it, turning on the way.",
            Kind::Shuffle3D => c"The pictures change places as playing cards shuffled.",
            Kind::PageLoop => c"The next picture comes in over the first one as a book page, looping.",
            Kind::PagePeel => c"The first picture peels back as a page, revealing the next one.",
            Kind::PageRoll => c"The first picture rolls up as a page, revealing the next one.",
            Kind::NewsWipe => {
                c"A news headline's change of story: a red panel with a white tail sweeps across, erasing the first picture and revealing the second — the BBC News headlines' wipe, every measure of it a setting."
            }
            Kind::ChannelFlip => {
                c"A change of channel: the set's snow takes the screen, a bright bar rolls up through it, and the next channel snaps in — every measure of the burst a setting."
            }
            Kind::Glitch => {
                c"The signal breaks up: the picture tears into slices that slip sideways, its colors pull apart, patches of noise stand where blocks gave up — and the next picture arrives the same way."
            }
            Kind::Sting => {
                c"A promo's sting: the picture pushes in quickening, a flash of light crosses at the middle, and the next one settles out of the same push."
            }
            Kind::CrtPower => {
                c"The set switching off and on: the picture collapses into a bright line at the middle, cuts to black, and the next one kindles out of a line the same way — the line's way, the cut's share and the burn are settings."
            }
            Kind::StaticDissolve => {
                c"The change of story through the set's own snow: the picture breaks up block by block into the aerial's static, the storm thickest halfway across, and the next picture gathers out of it — the grain, the storm's size and its seed are settings."
            }
            Kind::TestCardWipe => {
                c"A curtain of the test card's bars sweeps across, the change of the two pictures hidden whole under it, and the bars travel on leaving the next picture — SMPTE's seven colours, a plain white or a colour of the channel's own."
            }
            Kind::WhipPan => {
                c"A camera's whip between the shots: the pictures stand as one strip, the frame slides across it quickening through the middle, and the speed smears it into streaks that settle out by the ends."
            }
            Kind::VerticalHold => {
                c"The set losing its vertical sync: the picture rolls off the screen the way a slip of the hold does, the screen goes dark a beat while the signal is gone, and the next one rolls into its place from beyond the edge — the roll's way, its share of the transition and the frame's repeat are settings."
            }
            Kind::InkBleed => {
                c"The change spreading like a wash across the paper: an advancing front whose edge is ragged as the grain decides, the next picture standing behind it — the front's direction, its roughness, the grain's size and seed are settings."
            }
            Kind::Flare => {
                c"A light crossing the lens between the shots: a band of glare sweeps across the frame, brightening what it passes over, and the change of the two pictures happens whole under its brightest part — the light's colour, brightness, width and direction are settings."
            }
            Kind::Slats => {
                c"The picture broken into upright strips that slip away one after another — each strip slides off its column and where it has left, the next picture stands — how many strips, which ways they slip, and how much later each takes its turn are settings."
            }
        }
    }

    fn specs(self) -> &'static [Spec] {
        match self {
            Kind::LinearWipe => pixel::LINEAR_WIPE,
            Kind::ClockWipe => pixel::CLOCK_WIPE,
            Kind::Iris => pixel::IRIS,
            Kind::BarnDoor => moves::BARN_DOOR,
            Kind::VenetianBlinds => blinds::VENETIAN_BLINDS,
            Kind::StarWipe => pixel::STAR_WIPE,
            Kind::Push => moves::PUSH,
            Kind::Slide => moves::SLIDE,
            Kind::Squeeze => moves::SQUEEZE,
            Kind::Split => moves::SPLIT,
            Kind::Swap => moves::SWAP,
            Kind::Zoom => moves::ZOOM,
            Kind::Spiral => moves::SPIRAL,
            Kind::Flash => pixel::FLASH,
            Kind::Dissolve => pixel::DISSOLVE,
            Kind::CrossEffect => pixel::CROSS_EFFECT,
            Kind::Portals => portals::PORTALS,
            Kind::Blinds3D => cards::BLINDS_3D,
            Kind::Cascade3D => cards::CASCADE_3D,
            Kind::FlyInOut3D => cards::FLY_3D,
            Kind::Shuffle3D => cards::SHUFFLE_3D,
            Kind::PageLoop => pages::PAGE_LOOP,
            Kind::PagePeel => pages::PAGE_PEEL,
            Kind::PageRoll => pages::PAGE_ROLL,
            Kind::NewsWipe => news::NEWS_WIPE,
            Kind::ChannelFlip => channel_flip::CHANNEL_FLIP,
            Kind::Glitch => glitch::GLITCH,
            Kind::Sting => sting::STING,
            Kind::CrtPower => crt_power::CRT_POWER,
            Kind::StaticDissolve => static_dissolve::STATIC_DISSOLVE,
            Kind::TestCardWipe => test_card::TEST_CARD_WIPE,
            Kind::WhipPan => whip_pan::WHIP_PAN,
            Kind::VerticalHold => vertical_hold::VERTICAL_HOLD,
            Kind::InkBleed => ink_bleed::INK_BLEED,
            Kind::Flare => flare::FLARE,
            Kind::Slats => slats::SLATS,
        }
    }

    /// The kind whose identifier is `id`.
    pub(crate) fn of(id: &str) -> Option<Kind> {
        Kind::ALL
            .into_iter()
            .find(|k| k.id().to_str().ok() == Some(id))
    }
}

macro_rules! entry {
    ($($name:ident => $kind:expr;)*) => {
        $(
            /// The plug-in's entry point.
            pub(crate) unsafe extern "C" fn $name(
                action: *const c_char,
                handle: *const c_void,
                in_args: OfxPropertySetHandle,
                out_args: OfxPropertySetHandle,
            ) -> OfxStatus {
                main($kind, action, handle, in_args, out_args)
            }
        )*
    };
}

entry! {
    linear_wipe => Kind::LinearWipe;
    clock_wipe => Kind::ClockWipe;
    iris => Kind::Iris;
    barn_door => Kind::BarnDoor;
    venetian_blinds => Kind::VenetianBlinds;
    star_wipe => Kind::StarWipe;
    push => Kind::Push;
    slide => Kind::Slide;
    squeeze => Kind::Squeeze;
    split => Kind::Split;
    swap => Kind::Swap;
    zoom => Kind::Zoom;
    spiral => Kind::Spiral;
    flash => Kind::Flash;
    dissolve => Kind::Dissolve;
    cross_effect => Kind::CrossEffect;
    portals => Kind::Portals;
    blinds_3d => Kind::Blinds3D;
    cascade_3d => Kind::Cascade3D;
    fly_in_out_3d => Kind::FlyInOut3D;
    shuffle_3d => Kind::Shuffle3D;
    page_loop => Kind::PageLoop;
    page_peel => Kind::PagePeel;
    page_roll => Kind::PageRoll;
    news_wipe => Kind::NewsWipe;
    channel_flip => Kind::ChannelFlip;
    glitch => Kind::Glitch;
    sting => Kind::Sting;
    crt_power => Kind::CrtPower;
    static_dissolve => Kind::StaticDissolve;
    test_card_wipe => Kind::TestCardWipe;
    whip_pan => Kind::WhipPan;
    vertical_hold => Kind::VerticalHold;
    ink_bleed => Kind::InkBleed;
    flare => Kind::Flare;
    slats => Kind::Slats;
}

fn main(
    kind: Kind,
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
        describe(kind, fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionDescribeInContext) {
        describe_in_context(kind, fx);
        kOfxStatOK
    } else if is(action, kOfxImageEffectActionRender) {
        render(kind, fx, args)
    } else if is(action, kOfxImageEffectActionGetRegionsOfInterest) {
        // Pictures move and are sampled anywhere: all of both.
        let (origin, frame) = fx.frame();
        let all = [
            origin[0],
            origin[1],
            origin[0] + frame[0],
            origin[1] + frame[1],
        ];
        out.set_dbls(c"OfxImageClipPropRoI_SourceFrom", &all);
        out.set_dbls(c"OfxImageClipPropRoI_SourceTo", &all);
        kOfxStatOK
    } else if is(action, kOfxActionInstanceChanged) {
        pixel::show(kind, fx, args.dbl(kOfxPropTime, 0));
        kOfxStatOK
    } else if is(action, kOfxActionCreateInstance) || is(action, kOfxActionBeginInstanceEdit) {
        pixel::show(kind, fx, 0.0);
        kOfxStatOK
    } else if is(action, kOfxActionLoad)
        || is(action, kOfxActionUnload)
        || is(action, kOfxActionDestroyInstance)
    {
        kOfxStatOK
    } else {
        kOfxStatReplyDefault
    }
}

fn describe(kind: Kind, fx: Fx) {
    let p = fx.props();
    p.set_str(kOfxPropLabel, kind.label());
    p.set_str(kOfxImageEffectPluginPropGrouping, kind.grouping());
    p.set_str(kOfxPropPluginDescription, kind.description());
    p.set_strs(
        kOfxImageEffectPropSupportedContexts,
        &[kOfxImageEffectContextTransition],
    );
    p.set_strs(
        kOfxImageEffectPropSupportedPixelDepths,
        &[kOfxBitDepthFloat, kOfxBitDepthShort, kOfxBitDepthByte],
    );
    p.set_int(kOfxImageEffectPropSupportsTiles, 0);
    p.set_int(kOfxImageEffectPropSupportsMultiResolution, 1);
    p.set_int(kOfxImageEffectPluginPropHostFrameThreading, 0);
    p.set_str(
        kOfxImageEffectPluginRenderThreadSafety,
        kOfxImageEffectRenderFullySafe,
    );
}

fn describe_in_context(kind: Kind, fx: Fx) {
    let rgba = [kOfxImageComponentRGBA];
    fx.define_clip(kOfxImageEffectTransitionSourceFromClipName, &rgba);
    fx.define_clip(kOfxImageEffectTransitionSourceToClipName, &rgba);
    fx.define_clip(kOfxImageEffectOutputClipName, &rgba);
    let p = fx.define_param(
        kOfxParamTypeDouble,
        kOfxImageEffectTransitionParamName,
        c"Progress",
    );
    p.set_dbl(kOfxParamPropDefault, 0.0);
    p.set_dbl(kOfxParamPropMin, 0.0);
    p.set_dbl(kOfxParamPropMax, 1.0);
    crate::kit::define_all(fx, kind.specs());
}

/// What the card draws for transition `id` (`accel::transition_plan`) in
/// a frame `frame` canonical units and `size` pixels big.
pub(crate) fn plan(
    id: &str,
    values: crate::accel::Values<'_>,
    frame: [f64; 2],
    size: [f64; 2],
    progress: f64,
) -> Option<crate::accel::TransitionPlan> {
    if Some(id) == crate::gradient_wipe::ID.to_str().ok() {
        return Some(crate::gradient_wipe::plan(values, frame, size, progress));
    }
    let kind = Kind::of(id)?;
    if pixel::draws(kind) {
        return Some(pixel::plan(kind, values, frame, size, progress));
    }
    if moves::draws(kind) {
        return Some(moves::plan(kind, values, size, progress));
    }
    if blinds::draws(kind) {
        return Some(blinds::plan(values, frame, size, progress));
    }
    if portals::draws(kind) {
        return Some(portals::plan(values, frame, size, progress));
    }
    if pages::draws(kind) {
        return Some(pages::plan(kind, values, frame, size, progress));
    }
    cards::draws(kind).then(|| cards::plan(kind, values, frame, size, progress))
}

fn render(kind: Kind, fx: Fx, args: Props) -> OfxStatus {
    if news::draws(kind) {
        return news::render(fx, args);
    }
    if channel_flip::draws(kind) {
        return channel_flip::render(fx, args);
    }
    if glitch::draws(kind) {
        return glitch::render(fx, args);
    }
    if sting::draws(kind) {
        return sting::render(fx, args);
    }
    if crt_power::draws(kind) {
        return crt_power::render(fx, args);
    }
    if static_dissolve::draws(kind) {
        return static_dissolve::render(fx, args);
    }
    if test_card::draws(kind) {
        return test_card::render(fx, args);
    }
    if whip_pan::draws(kind) {
        return whip_pan::render(fx, args);
    }
    if vertical_hold::draws(kind) {
        return vertical_hold::render(fx, args);
    }
    if ink_bleed::draws(kind) {
        return ink_bleed::render(fx, args);
    }
    if flare::draws(kind) {
        return flare::render(fx, args);
    }
    if slats::draws(kind) {
        return slats::render(fx, args);
    }
    if pixel::draws(kind) {
        return pixel::render(kind, fx, args);
    }
    if moves::draws(kind) {
        return moves::render(kind, fx, args);
    }
    if blinds::draws(kind) {
        return blinds::render(fx, args);
    }
    if portals::draws(kind) {
        return portals::render(fx, args);
    }
    if pages::draws(kind) {
        return pages::render(kind, fx, args);
    }
    if cards::draws(kind) {
        return cards::render(kind, fx, args);
    }
    kOfxStatErrUnsupported
}

// Presets.

/// The factory presets of transition `kind`.
pub(crate) fn presets(kind: Kind) -> Vec<Preset> {
    let own = match kind {
        Kind::LinearWipe
        | Kind::ClockWipe
        | Kind::Iris
        | Kind::StarWipe
        | Kind::Flash
        | Kind::Dissolve
        | Kind::CrossEffect => pixel::presets(kind),
        Kind::BarnDoor
        | Kind::Push
        | Kind::Slide
        | Kind::Squeeze
        | Kind::Split
        | Kind::Swap
        | Kind::Zoom
        | Kind::Spiral => moves::presets(kind),
        Kind::VenetianBlinds => blinds::presets(),
        Kind::Portals => portals::presets(),
        Kind::PageLoop | Kind::PagePeel | Kind::PageRoll => pages::presets(kind),
        Kind::NewsWipe => news::presets(),
        Kind::ChannelFlip => channel_flip::presets(),
        Kind::Glitch => glitch::presets(),
        Kind::Sting => sting::presets(),
        Kind::CrtPower => crt_power::presets(),
        Kind::StaticDissolve => static_dissolve::presets(),
        Kind::TestCardWipe => test_card::presets(),
        Kind::WhipPan => whip_pan::presets(),
        Kind::VerticalHold => vertical_hold::presets(),
        Kind::InkBleed => ink_bleed::presets(),
        Kind::Flare => flare::presets(),
        Kind::Slats => slats::presets(),
        Kind::Blinds3D | Kind::Cascade3D | Kind::FlyInOut3D | Kind::Shuffle3D => {
            cards::presets(kind)
        }
    };
    // The transition at its defaults first, as VEGAS lists a transition
    // none of whose presets is its default: "Default" for the ones it
    // names so (the 3D ones, Venetian Blinds, Portals), "(Default)" for
    // the others.
    let name = match kind {
        Kind::Blinds3D
        | Kind::Cascade3D
        | Kind::FlyInOut3D
        | Kind::Shuffle3D
        | Kind::VenetianBlinds
        | Kind::Portals => "Default",
        _ => "(Default)",
    };
    std::iter::once(Preset {
        name,
        values: Vec::new(),
    })
    .chain(own)
    .collect()
}
