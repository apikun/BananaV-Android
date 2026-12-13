//! The lights and lens set through BananaV's OpenFX host, as any host
//! runs them: Prism, Halation, Light Leaks, Duotone and Camera Shake —
//! each leaving an unmoved picture unmoved, and each doing what its
//! settings say to a picture that gives it something to work on.

use std::sync::{Arc, OnceLock};

use bv_core::ImageRgbaF32;
use bv_ofx::{
    Animation, Binary, ChangeReason, ClipSource, Context, Instance, Plugin, RenderRequest, Setup,
    Value,
};

fn plugin(id: &str) -> &'static Arc<Plugin> {
    static PLUGINS: OnceLock<Vec<Arc<Plugin>>> = OnceLock::new();
    PLUGINS
        .get_or_init(|| {
            let bin = Binary::built_in(
                bv_effects::BINARY,
                bv_effects::number_of_plugins,
                bv_effects::get_plugin,
                None,
            );
            let (plugins, failures) = bin.plugins().expect("BananaV's effects load");
            assert!(failures.is_empty(), "{failures:?}");
            plugins
        })
        .iter()
        .find(|p| p.info.identifier == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

/// A still picture as a clip.
struct Still(Arc<ImageRgbaF32>);

impl ClipSource for Still {
    fn picture(&self, _time: f64) -> Option<Arc<ImageRgbaF32>> {
        Some(Arc::clone(&self.0))
    }

    fn full_size(&self) -> (f64, f64) {
        (self.0.width as f64, self.0.height as f64)
    }
}

/// `id` at `values` (over its defaults) over `w` × `h` pixels the colors
/// `fill` gives, at `time`.
fn render(
    id: &str,
    w: u32,
    h: u32,
    values: &[(&str, Vec<f64>)],
    time: f64,
    fill: impl Fn(u32, u32) -> [f32; 3],
) -> ImageRgbaF32 {
    let setup = Setup {
        frame_rate: 30.0,
        duration: 100.0,
        size: (w as f64, h as f64),
        pixel_aspect: 1.0,
        interactive: true,
    };
    let inst = Instance::new(plugin(id), Context::Filter, &setup).expect("an instance");
    let values: Vec<(String, Animation)> = values
        .iter()
        .map(|(n, v)| (n.to_string(), Animation::constant(Value::Num(v.clone()))))
        .collect();
    inst.set_values(&values);
    let names: Vec<String> = values.iter().map(|(n, _)| n.clone()).collect();
    inst.changed(&names, ChangeReason::User, 0.0);
    let mut img = ImageRgbaF32::transparent(w, h);
    for y in 0..h {
        for x in 0..w {
            let c = fill(x, y);
            *img.pixel_mut(x, y) = [c[0], c[1], c[2], 1.0];
        }
    }
    let source: Arc<dyn ClipSource> = Arc::new(Still(Arc::new(img)));
    let req = RenderRequest {
        time,
        width: w,
        height: h,
        scale: 1.0,
        draft: false,
        interactive: true,
        sequential: false,
        timeline: None,
    };
    inst.render_with(&[("Source", source)], &[], &req)
        .expect("it renders")
}

fn pixel(img: &ImageRgbaF32, x: u32, y: u32) -> [f32; 4] {
    img.pixel(x, y)
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.012
}

/// The gray the light effects work on.
const GRAY: f32 = 0.5;

/// A picture of one color all over.
fn uniform(w: u32, h: u32, c: [f32; 3]) -> ImageRgbaF32 {
    let mut img = ImageRgbaF32::transparent(w, h);
    for y in 0..h {
        for x in 0..w {
            *img.pixel_mut(x, y) = [c[0], c[1], c[2], 1.0];
        }
    }
    img
}

/// A picture the colors `fill` gives (what the tests' clips hold).
fn from_fill(w: u32, h: u32, fill: impl Fn(u32, u32) -> [f32; 3]) -> ImageRgbaF32 {
    let mut img = ImageRgbaF32::transparent(w, h);
    for y in 0..h {
        for x in 0..w {
            let c = fill(x, y);
            *img.pixel_mut(x, y) = [c[0], c[1], c[2], 1.0];
        }
    }
    img
}

fn same(a: &ImageRgbaF32, b: &ImageRgbaF32) -> bool {
    a.width == b.width
        && a.height == b.height
        && a.data
            .iter()
            .zip(b.data.iter())
            .all(|(p, q)| p.iter().zip(q.iter()).all(|(x, y)| close(*x, *y)))
}

#[test]
fn the_five_load_and_describe() {
    for id in [
        "org.bananav.Prism",
        "org.bananav.Halation",
        "org.bananav.LightLeaks",
        "org.bananav.Duotone",
        "org.bananav.CameraShake",
    ] {
        let filter = plugin(id).info.context(Context::Filter).unwrap();
        assert!(!filter.params.is_empty(), "{id}: parameters");
        assert!(
            filter.params.iter().all(|p| !p.label.is_empty()),
            "{id}: every parameter a label"
        );
    }
}

#[test]
fn the_prism_splits_radially_and_blends_back() {
    // A ramp left dark to right light: past the middle the red comes
    // from further out along the center's line (brighter here), the
    // blue from nearer it (darker), the green standing.
    let w = 32;
    let ramp = |x: u32, _| [(x as f32 + 0.5) / w as f32; 3];
    let out = render(
        "org.bananav.Prism",
        w,
        4,
        &[("amount", vec![0.5]), ("blend", vec![1.0])],
        0.0,
        ramp,
    );
    // What the renderer works out at pixel 24, row 2: u = (x+0.5)/w, the
    // sample's shift twice the amount times the distance from the
    // center, bilinear between the two neighbours.
    let x = 24;
    let u = (x as f64 + 0.5) / w as f64;
    let du = 2.0 * 0.5;
    let at = |up: f64| -> f32 {
        let xp = (up * w as f64 - 0.5).clamp(0.0, (w - 1) as f64);
        let x0 = xp.floor();
        let fx = (xp - x0) as f32;
        let c0 = ((x0 as i32).clamp(0, w as i32 - 1) as u32) as f32;
        let c1 = (((x0 + 1.0) as i32).clamp(0, w as i32 - 1) as u32) as f32;
        let v0 = (c0 + 0.5) / w as f32;
        let v1 = (c1 + 0.5) / w as f32;
        v0 + (v1 - v0) * fx
    };
    let got = pixel(&out, x, 2);
    assert!(close(got[0], at(u + du * (u - 0.5))), "red {}", got[0]);
    assert!(close(got[2], at(u - du * (u - 0.5))), "blue {}", got[2]);
    assert!(close(got[1], u as f32), "green stands");
    // Blend 0: the picture as it is.
    let off = render(
        "org.bananav.Prism",
        4,
        4,
        &[("blend", vec![0.0])],
        0.0,
        |_, _| [0.3, 0.6, 0.9],
    );
    assert!(same(&off, &uniform(4, 4, [0.3, 0.6, 0.9])), "blend 0");
}

#[test]
fn the_halation_lights_past_the_threshold() {
    // Gray 0.5 under the default threshold 0.6: nothing glows.
    let none = render("org.bananav.Halation", 4, 4, &[], 0.0, |_, _| [GRAY; 3]);
    assert!(same(&none, &uniform(4, 4, [GRAY; 3])), "under threshold");
    // Threshold 0 over gray: the lightness stands 0.5 past the smooth
    // step, the field blurred stays 0.5 (the same all over), and the
    // tints screen over the gray.
    let lit = render(
        "org.bananav.Halation",
        4,
        4,
        &[("threshold", vec![0.0]), ("strength", vec![1.0])],
        0.0,
        |_, _| [GRAY; 3],
    );
    let p = pixel(&lit, 2, 2);
    let want = |t: f64| GRAY + (1.0 - GRAY) * t as f32 * (1.0 - GRAY);
    assert!(close(p[0], want(1.0)), "red {} vs {}", p[0], want(1.0));
    assert!(close(p[1], want(0.35)), "green {} vs {}", p[1], want(0.35));
    assert!(close(p[2], want(0.2)), "blue {} vs {}", p[2], want(0.2));
    // Blend 0: nothing.
    let off = render(
        "org.bananav.Halation",
        4,
        4,
        &[("blend", vec![0.0])],
        0.0,
        |_, _| [0.9, 0.1, 0.9],
    );
    assert!(same(&off, &uniform(4, 4, [0.9, 0.1, 0.9])), "blend 0");
}

#[test]
fn the_light_leaks_light_and_move() {
    let lit = render(
        "org.bananav.LightLeaks",
        16,
        16,
        &[("intensity", vec![1.0]), ("seed", vec![1.0])],
        0.0,
        |_, _| [0.0; 3],
    );
    let again = render(
        "org.bananav.LightLeaks",
        16,
        16,
        &[("intensity", vec![1.0]), ("seed", vec![1.0])],
        0.0,
        |_, _| [0.0; 3],
    );
    assert!(same(&lit, &again), "the same leaks again");
    // Somewhere the picture is lit, nowhere blown past white.
    assert!(
        lit.data.iter().any(|p| p[0] > 0.01),
        "a leak touches the picture"
    );
    assert!(
        lit.data.iter().all(|p| p.iter().all(|v| *v <= 1.001)),
        "in range"
    );
    // Intensity 0: nothing.
    let off = render(
        "org.bananav.LightLeaks",
        4,
        4,
        &[("intensity", vec![0.0])],
        0.0,
        |_, _| [0.1, 0.2, 0.3],
    );
    assert!(same(&off, &uniform(4, 4, [0.1, 0.2, 0.3])), "intensity 0");
}

#[test]
fn the_duotone_maps_the_lightness() {
    // Gray 0.5 at the default midpoint: the two colors' middle.
    let out = render("org.bananav.Duotone", 4, 4, &[], 0.0, |_, _| [GRAY; 3]);
    let p = pixel(&out, 2, 2);
    let dark = [0.04f32, 0.07, 0.2];
    let light = [1.0f32, 0.85, 0.55];
    for k in 0..3 {
        let want = dark[k] + (light[k] - dark[k]) * 0.5;
        assert!(close(p[k], want), "{} {} vs {}", k, p[k], want);
    }
    // A black pixel takes the dark color, a white one the light.
    let both = render("org.bananav.Duotone", 2, 1, &[], 0.0, |x, _| {
        if x == 0 { [0.0; 3] } else { [1.0; 3] }
    });
    assert!(close(pixel(&both, 0, 0)[0], dark[0]), "dark side");
    assert!(close(pixel(&both, 1, 0)[1], light[1]), "light side");
    // Blend 0: the picture as it is.
    let off = render(
        "org.bananav.Duotone",
        4,
        4,
        &[("blend", vec![0.0])],
        0.0,
        |_, _| [0.2, 0.8, 0.4],
    );
    assert!(same(&off, &uniform(4, 4, [0.2, 0.8, 0.4])), "blend 0");
}

#[test]
fn the_camera_shake_moves_and_returns() {
    // Amplitude 0: the picture as it is (the host's IsIdentity answers
    // for it).
    let fill = |x: u32, _| [(x as f32 + 0.5) / 16.0; 3];
    let still = render(
        "org.bananav.CameraShake",
        16,
        4,
        &[("amplitude", vec![0.0])],
        0.0,
        fill,
    );
    let src = from_fill(16, 4, fill);
    assert!(same(&still, &src), "amplitude 0: as it is");
    // Jitter at a big amplitude: the frame stands elsewhere, the same
    // shake at the same time again, and another time shakes on.
    let shake = |t: f64| {
        render(
            "org.bananav.CameraShake",
            16,
            4,
            &[
                ("amplitude", vec![40.0]),
                ("roughness", vec![2.0]),
                ("seed", vec![7.0]),
            ],
            t,
            fill,
        )
    };
    let a = shake(3.0);
    let b = shake(3.0);
    assert!(same(&a, &b), "the same shake again");
    let c = shake(3.5);
    assert!(
        !same(&a, &src) || !same(&c, &src),
        "the frame moved at one of the times"
    );
    // A uniform picture: however it shakes, the pixels are the same.
    let flat = render(
        "org.bananav.CameraShake",
        8,
        8,
        &[("amplitude", vec![20.0])],
        7.0,
        |_, _| [0.4; 3],
    );
    assert!(same(&flat, &uniform(8, 8, [0.4; 3])), "nothing to see move");
}
