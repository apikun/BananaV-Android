//! BananaV's sample OpenFX plug-in: an invert filter, as a real OFX
//! binary — the same file ships inside the Android package (where a phone
//! has no plug-in folders, and the system's loader opens the package's
//! own libraries by `package!/lib/<abi>/name.so`) and rides the host's
//! tests on the desktop. A plug-in author reads it as the small whole of
//! what a plug-in is: the entry point, the describe, the parameters, the
//! render — no graphics card, no overlay, nothing but the specification.
//!
//! It uses the host as C plug-ins do: raw suite tables, images fetched
//! and released.
#![allow(unsafe_code)]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::null_mut;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

use bv_ofx_sys::names::*;
use bv_ofx_sys::*;

static HOST: AtomicPtr<OfxHost> = AtomicPtr::new(null_mut());

struct Suites {
    props: &'static OfxPropertySuiteV1,
    effect: &'static OfxImageEffectSuiteV1,
    params: &'static OfxParameterSuiteV1,
}

/// The host's suites (after `setHost`).
fn s() -> &'static Suites {
    static SUITES: OnceLock<Suites> = OnceLock::new();
    SUITES.get_or_init(|| {
        let host = HOST.load(Ordering::Acquire);
        assert!(!host.is_null(), "setHost first");
        // SAFETY: the host the host gave, and suites it hands out.
        unsafe {
            let fetch = |name: &CStr, v: c_int| {
                let p = ((*host).fetch_suite)((*host).host, name.as_ptr(), v);
                assert!(!p.is_null(), "{name:?} v{v}");
                p
            };
            Suites {
                props: &*(fetch(kOfxPropertySuite, 1) as *const OfxPropertySuiteV1),
                effect: &*(fetch(kOfxImageEffectSuite, 1) as *const OfxImageEffectSuiteV1),
                params: &*(fetch(kOfxParameterSuite, 1) as *const OfxParameterSuiteV1),
            }
        }
    })
}

unsafe extern "C" fn set_host(host: *mut OfxHost) {
    HOST.store(host, Ordering::Release);
}

#[repr(transparent)]
struct Shared(OfxPlugin);

// SAFETY: the structures are constant; the host only reads them.
unsafe impl Sync for Shared {}

const fn plugin(id: &'static CStr, entry: OfxPluginEntryPoint) -> Shared {
    Shared(OfxPlugin {
        plugin_api: kOfxImageEffectPluginApi.as_ptr(),
        api_version: 1,
        plugin_identifier: id.as_ptr(),
        plugin_version_major: 1,
        plugin_version_minor: 0,
        set_host: Some(set_host),
        main_entry: Some(entry),
    })
}

static PLUGINS: [Shared; 1] = [plugin(c"org.bananav.example.Invert", example_main)];

/// # Safety
/// Called by hosts, as the specification says.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn OfxGetNumberOfPlugins() -> c_int {
    PLUGINS.len() as c_int
}

/// # Safety
/// Called by hosts, as the specification says.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub unsafe extern "C" fn OfxGetPlugin(nth: c_int) -> *mut OfxPlugin {
    usize::try_from(nth)
        .ok()
        .and_then(|i| PLUGINS.get(i))
        .map_or(null_mut(), |p| &p.0 as *const OfxPlugin as *mut OfxPlugin)
}

unsafe fn set_str(h: OfxPropertySetHandle, name: &CStr, i: c_int, v: &CStr) {
    // SAFETY: the host's handle.
    unsafe { (s().props.prop_set_string)(h, name.as_ptr(), i, v.as_ptr()) };
}

unsafe fn set_strs(h: OfxPropertySetHandle, name: &CStr, values: &[&CStr]) {
    for (i, v) in values.iter().enumerate() {
        // SAFETY: as above.
        unsafe { set_str(h, name, i as c_int, v) };
    }
}

unsafe fn set_int(h: OfxPropertySetHandle, name: &CStr, i: c_int, v: c_int) {
    // SAFETY: the host's handle.
    unsafe { (s().props.prop_set_int)(h, name.as_ptr(), i, v) };
}

unsafe fn set_dbl(h: OfxPropertySetHandle, name: &CStr, values: &[f64]) {
    for (i, v) in values.iter().enumerate() {
        // SAFETY: the host's handle.
        unsafe { (s().props.prop_set_double)(h, name.as_ptr(), i as c_int, *v) };
    }
}

unsafe fn get_int(h: OfxPropertySetHandle, name: &CStr, i: c_int) -> c_int {
    let mut v = 0;
    // SAFETY: the host's handle.
    unsafe { (s().props.prop_get_int)(h, name.as_ptr(), i, &mut v) };
    v
}

unsafe fn get_dbl(h: OfxPropertySetHandle, name: &CStr, i: c_int) -> f64 {
    let mut v = 0.0;
    // SAFETY: the host's handle.
    unsafe { (s().props.prop_get_double)(h, name.as_ptr(), i, &mut v) };
    v
}

unsafe fn get_ptr(h: OfxPropertySetHandle, name: &CStr) -> *mut c_void {
    let mut v = null_mut();
    // SAFETY: the host's handle.
    unsafe { (s().props.prop_get_pointer)(h, name.as_ptr(), 0, &mut v) };
    v
}

unsafe fn get_str<'a>(h: OfxPropertySetHandle, name: &CStr) -> &'a CStr {
    let mut v: *mut c_char = null_mut();
    // SAFETY: the host's handle; its strings stay while unchanged.
    unsafe {
        (s().props.prop_get_string)(h, name.as_ptr(), 0, &mut v);
        if v.is_null() { c"" } else { CStr::from_ptr(v) }
    }
}

unsafe fn effect_props(effect: OfxImageEffectHandle) -> OfxPropertySetHandle {
    let mut p = null_mut();
    // SAFETY: the host's handle.
    unsafe { (s().effect.get_property_set)(effect, &mut p) };
    p
}

unsafe fn param_set(effect: OfxImageEffectHandle) -> OfxParamSetHandle {
    let mut p = null_mut();
    // SAFETY: the host's handle.
    unsafe { (s().effect.get_param_set)(effect, &mut p) };
    p
}

/// Defines a parameter; returns its properties.
unsafe fn define(
    effect: OfxImageEffectHandle,
    ty: &CStr,
    name: &CStr,
    label: &CStr,
) -> OfxPropertySetHandle {
    let mut props = null_mut();
    // SAFETY: the host's handles.
    unsafe {
        (s().params.param_define)(param_set(effect), ty.as_ptr(), name.as_ptr(), &mut props);
        set_str(props, kOfxPropLabel, 0, label);
    }
    props
}

unsafe fn param(
    effect: OfxImageEffectHandle,
    name: &CStr,
) -> (OfxParamHandle, OfxPropertySetHandle) {
    let (mut h, mut p) = (null_mut(), null_mut());
    // SAFETY: the host's handles.
    unsafe { (s().params.param_get_handle)(param_set(effect), name.as_ptr(), &mut h, &mut p) };
    (h, p)
}

unsafe fn define_clip(
    effect: OfxImageEffectHandle,
    name: &CStr,
    components: &[&CStr],
) -> OfxPropertySetHandle {
    let mut props = null_mut();
    // SAFETY: the host's handle.
    unsafe {
        (s().effect.clip_define)(effect, name.as_ptr(), &mut props);
        set_strs(props, kOfxImageEffectPropSupportedComponents, components);
    }
    props
}

/// An image the host gave: where its pixels are.
struct Image {
    handle: OfxPropertySetHandle,
    data: *mut u8,
    row_bytes: isize,
    bounds: [c_int; 4],
    float: bool,
    channels: usize,
}

unsafe fn image(effect: OfxImageEffectHandle, clip: &CStr, time: f64) -> Option<Image> {
    let (mut c, mut h) = (null_mut(), null_mut());
    // SAFETY: the host's handles.
    unsafe {
        (s().effect.clip_get_handle)(effect, clip.as_ptr(), &mut c, null_mut());
        if (s().effect.clip_get_image)(c, time, std::ptr::null(), &mut h) != kOfxStatOK {
            return None;
        }
        let depth = get_str(h, kOfxImageEffectPropPixelDepth);
        let comps = get_str(h, kOfxImageEffectPropComponents);
        Some(Image {
            handle: h,
            data: get_ptr(h, kOfxImagePropData) as *mut u8,
            row_bytes: get_int(h, kOfxImagePropRowBytes, 0) as isize,
            bounds: [0, 1, 2, 3].map(|i| get_int(h, kOfxImagePropBounds, i)),
            float: depth == kOfxBitDepthFloat,
            channels: if comps == kOfxImageComponentRGB { 3 } else { 4 },
        })
    }
}

impl Image {
    /// The pixel at (x, y) in the image's bounds, as floats (alpha 1 for RGB).
    unsafe fn get(&self, x: c_int, y: c_int) -> [f32; 4] {
        // SAFETY: (x, y) is inside the bounds the host gave.
        unsafe {
            let row = self
                .data
                .offset((y - self.bounds[1]) as isize * self.row_bytes);
            let i = (x - self.bounds[0]) as usize * self.channels;
            let mut px = [0.0, 0.0, 0.0, 1.0];
            for (c, v) in px.iter_mut().enumerate().take(self.channels) {
                *v = if self.float {
                    *(row as *const f32).add(i + c)
                } else {
                    *row.add(i + c) as f32 / 255.0
                };
            }
            px
        }
    }

    unsafe fn put(&self, x: c_int, y: c_int, px: [f32; 4]) {
        // SAFETY: as in `get`.
        unsafe {
            let row = self
                .data
                .offset((y - self.bounds[1]) as isize * self.row_bytes);
            let i = (x - self.bounds[0]) as usize * self.channels;
            for (c, v) in px.iter().enumerate().take(self.channels) {
                if self.float {
                    *(row as *mut f32).add(i + c) = *v;
                } else {
                    *row.add(i + c) = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    }

    unsafe fn release(self) {
        // SAFETY: an image the host gave, released once.
        unsafe { (s().effect.clip_release_image)(self.handle) };
    }
}

fn action_is(action: *const c_char, name: &CStr) -> bool {
    // SAFETY: hosts pass actions as C strings.
    !action.is_null() && unsafe { CStr::from_ptr(action) } == name
}

// Invert.

unsafe extern "C" fn example_main(
    action: *const c_char,
    handle: *const c_void,
    in_args: OfxPropertySetHandle,
    out_args: OfxPropertySetHandle,
) -> OfxStatus {
    let effect = handle as OfxImageEffectHandle;
    // SAFETY: the host's handles, for the actions they come with.
    unsafe {
        if action_is(action, kOfxActionLoad) || action_is(action, kOfxActionUnload) {
            kOfxStatOK
        } else if action_is(action, kOfxActionDescribe) {
            let p = effect_props(effect);
            set_str(p, kOfxPropLabel, 0, c"Invert (example)");
            set_str(p, kOfxImageEffectPluginPropGrouping, 0, c"BananaV Examples");
            set_str(
                p,
                kOfxPropPluginDescription,
                0,
                c"Inverts the colors. BananaV's sample plug-in: a real OpenFX binary, shipped in the app on Android and in the host's tests everywhere.",
            );
            set_strs(
                p,
                kOfxImageEffectPropSupportedContexts,
                &[kOfxImageEffectContextFilter, kOfxImageEffectContextGeneral],
            );
            set_strs(
                p,
                kOfxImageEffectPropSupportedPixelDepths,
                &[kOfxBitDepthFloat, kOfxBitDepthByte],
            );
            set_int(p, kOfxImageEffectPropSupportsTiles, 0, 0);
            set_str(
                p,
                kOfxImageEffectPluginRenderThreadSafety,
                0,
                kOfxImageEffectRenderInstanceSafe,
            );
            kOfxStatOK
        } else if action_is(action, kOfxImageEffectActionDescribeInContext) {
            let rgba = [kOfxImageComponentRGBA, kOfxImageComponentRGB];
            define_clip(effect, kOfxImageEffectSimpleSourceClipName, &rgba);
            define_clip(effect, kOfxImageEffectOutputClipName, &rgba);

            let p = define(effect, kOfxParamTypeDouble, c"amount", c"Amount");
            set_dbl(p, kOfxParamPropDefault, &[1.0]);
            set_dbl(p, kOfxParamPropMin, &[0.0]);
            set_dbl(p, kOfxParamPropMax, &[1.0]);
            set_dbl(p, kOfxParamPropDisplayMin, &[0.0]);
            set_dbl(p, kOfxParamPropDisplayMax, &[1.0]);
            set_str(p, kOfxParamPropHint, 0, c"How far toward the inverse.");
            kOfxStatOK
        } else if action_is(action, kOfxImageEffectActionIsIdentity) {
            let time = get_dbl(in_args, kOfxPropTime, 0);
            let mut amount = 0.0f64;
            (s().params.param_get_value_at_time)(
                param(effect, c"amount").0,
                time,
                &mut amount as *mut f64,
            );
            if amount == 0.0 {
                set_str(
                    out_args,
                    kOfxPropName,
                    0,
                    kOfxImageEffectSimpleSourceClipName,
                );
                kOfxStatOK
            } else {
                kOfxStatReplyDefault
            }
        } else if action_is(action, kOfxImageEffectActionRender) {
            render_example(effect, in_args)
        } else if action_is(action, kOfxActionCreateInstance)
            || action_is(action, kOfxActionDestroyInstance)
        {
            kOfxStatOK
        } else {
            kOfxStatReplyDefault
        }
    }
}

/// `in_args`'s frame inverted into the output: the colors toward their
/// inverse (premultiplied, as the images come: alpha less each), by
/// `amount`.
unsafe fn render_example(effect: OfxImageEffectHandle, args: OfxPropertySetHandle) -> OfxStatus {
    // SAFETY: the host's handles, while rendering.
    unsafe {
        let time = get_dbl(args, kOfxPropTime, 0);
        let mut amount = 0.0f64;
        (s().params.param_get_value_at_time)(
            param(effect, c"amount").0,
            time,
            &mut amount as *mut f64,
        );
        let amount = amount as f32;
        let Some(src) = image(effect, kOfxImageEffectSimpleSourceClipName, time) else {
            return kOfxStatFailed;
        };
        let Some(out) = image(effect, kOfxImageEffectOutputClipName, time) else {
            src.release();
            return kOfxStatFailed;
        };
        let [x1, y1, x2, y2] = out.bounds;
        for y in y1..y2 {
            for x in x1..x2 {
                let px = src.get(x, y);
                let a = px[3];
                let mut inv = px;
                for (c, v) in inv.iter_mut().enumerate().take(3) {
                    *v = px[c] + ((a - px[c]) - px[c]) * amount;
                }
                out.put(x, y, inv);
            }
        }
        src.release();
        out.release();
        kOfxStatOK
    }
}

/// The build's own check: the constants' names the plug-in uses are the
/// specification's (a wrong name is a compile error here, not at a user's).
#[cfg(test)]
mod tests {
    #[test]
    fn one_plugin() {
        assert_eq!(unsafe { super::OfxGetNumberOfPlugins() }, 1);
        // SAFETY: the host's call, as the specification says.
        let first = unsafe { super::OfxGetPlugin(0) };
        assert!(!first.is_null());
        // SAFETY: as above.
        assert!(unsafe { super::OfxGetPlugin(1) }.is_null());
    }
}
