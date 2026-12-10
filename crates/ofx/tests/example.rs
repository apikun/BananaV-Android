//! The sample plug-in (`bv-ofx-example`), built as a real binary and
//! loaded the way a phone loads it: a bare file, no bundle around it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bv_core::ImageRgbaF32;
use bv_ofx::{
    Animation, Binary, ChangeReason, ClipSource, Context, Instance, RenderRequest, Setup, Value,
};

struct Still(Arc<ImageRgbaF32>);

impl ClipSource for Still {
    fn picture(&self, _time: f64) -> Option<Arc<ImageRgbaF32>> {
        Some(Arc::clone(&self.0))
    }

    fn full_size(&self) -> (f64, f64) {
        (self.0.width as f64, self.0.height as f64)
    }
}

fn filled(w: u32, h: u32, px: [f32; 4]) -> Arc<dyn ClipSource> {
    Arc::new(Still(Arc::new(ImageRgbaF32::filled(w, h, px))))
}

fn setup(w: f64, h: f64) -> Setup {
    Setup {
        frame_rate: 30.0,
        duration: 100.0,
        size: (w, h),
        pixel_aspect: 1.0,
        interactive: true,
    }
}

fn request(time: f64, w: u32, h: u32) -> RenderRequest {
    RenderRequest {
        time,
        width: w,
        height: h,
        scale: 1.0,
        draft: false,
        interactive: true,
        sequential: false,
        timeline: None,
    }
}

/// The sample built as a library, as a vendor ships it (a bare binary:
/// a phone's loader opens the package's libraries by their own path).
fn built_example() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let target = root.join("target").join("ofx-example");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let status = std::process::Command::new(cargo)
        .current_dir(&root)
        .args(["build", "-q", "-p", "bv-ofx-example", "--target-dir"])
        .arg(&target)
        .status()
        .expect("cargo runs");
    assert!(status.success());
    use std::env::consts::{DLL_PREFIX, DLL_SUFFIX};
    target
        .join("debug")
        .join(format!("{DLL_PREFIX}bv_ofx_example{DLL_SUFFIX}"))
}

#[test]
fn the_sample_loads_bare_and_renders() {
    let bin = Binary::load(&built_example()).expect("the sample loads");
    let (plugins, failures) = bin.plugins().expect("the sample describes itself");
    assert!(failures.is_empty(), "{failures:?}");
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].info.identifier, "org.bananav.example.Invert");

    let inst = Instance::new(&plugins[0], Context::Filter, &setup(4.0, 4.0)).unwrap();
    inst.connect("Source", filled(4, 4, [0.25, 0.5, 0.75, 1.0]));
    let out = inst.render(&request(0.0, 4, 4)).unwrap();
    assert_eq!(out.pixel(1, 1), [0.75, 0.5, 0.25, 1.0]);

    // Halfway: the average of the color and its inverse.
    inst.set_values(&[("amount".into(), Animation::constant(Value::Num(vec![0.5])))]);
    let _ = inst.changed(&["amount".to_string()], ChangeReason::User, 0.0);
    let out = inst.render(&request(0.0, 4, 4)).unwrap();
    assert_eq!(out.pixel(1, 1), [0.5, 0.5, 0.5, 1.0]);
}

/// A folder with the sample as a bare binary: what the scan looks at in
/// it, and what the cache says after.
#[test]
fn the_scan_finds_a_bare_binary() {
    let lib = built_example();
    let dir = std::env::temp_dir().join(format!("bananav-ofx-example-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(&lib, dir.join("Sample.ofx")).unwrap();

    let binaries = bv_ofx::plugin::binaries_in(&dir);
    assert_eq!(binaries.len(), 1, "{binaries:?}");

    let mut cache = bv_ofx::scan::Cache::default();
    let changed = cache.refresh(std::slice::from_ref(&dir), &[], bv_ofx::scan::scan_here);
    assert!(changed);
    let plugins = cache.plugins();
    assert_eq!(plugins.len(), 1);
    assert_eq!(plugins[0].identifier, "org.bananav.example.Invert");
    // And again: nothing changed, nothing described anew.
    let mut cache2 = cache.clone();
    assert!(!cache2.refresh(std::slice::from_ref(&dir), &[], bv_ofx::scan::scan_here));

    let _ = std::fs::remove_dir_all(&dir);
}
