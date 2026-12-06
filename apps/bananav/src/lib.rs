//! BananaV's library. On Android the system's NativeActivity loads this
//! library (`libbananav.so`, see the `android` folder) and calls its
//! `android_main`, which points the folders BananaV keeps its files in at
//! the app's own, hands the activity's app to the interface, and runs it.
//! On the desktop the library is empty: the binary in `main.rs` runs.

#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod android {
    use android_activity::AndroidApp;
    use std::path::PathBuf;

    // `android_main` is the entry the system looks for by name in the
    // library's symbols, and `set_var` is unsafe because another thread
    // may read the variables: nothing reads them before this runs, and
    // nothing changes them again afterwards.
    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        set_up_folders(&app);
        bv_ui_egui::set_android_app(app);
        if let Err(e) = bv_ui_egui::run() {
            eprintln!("BananaV: {e}");
        }
    }

    /// The folders BananaV keeps its settings, logs, cache and temporary
    /// files in. Android gives no program a home folder of its own on the
    /// system's disk, so `HOME` and the XDG and temp variables point into
    /// the app's folder (`internalDataPath`) and its cache: bv-platform's
    /// folders, the file dialog's places and the system fonts' hunt all
    /// read them. The shared storage the user's files live on
    /// (`/storage/emulated/0`) stays where it is, and the dialog's places
    /// go there.
    fn set_up_folders(app: &AndroidApp) {
        let files = app
            .internal_data_path()
            .unwrap_or_else(|| PathBuf::from("/data/local/tmp"));
        let cache = app
            .external_data_path()
            .map(|p| p.join("cache"))
            .filter(|p| std::fs::create_dir_all(p).is_ok())
            .unwrap_or_else(|| files.join("cache"));
        let _ = std::fs::create_dir_all(files.join(".config"));
        let _ = std::fs::create_dir_all(files.join(".local/share"));
        let _ = std::fs::create_dir_all(&cache);
        let _ = std::fs::create_dir_all(cache.join("tmp"));
        // SAFETY: see `android_main`: the program's first steps, before
        // anything reads the variables, and they never change again.
        unsafe {
            std::env::set_var("HOME", &files);
            std::env::set_var("XDG_CONFIG_HOME", files.join(".config"));
            std::env::set_var("XDG_DATA_HOME", files.join(".local/share"));
            std::env::set_var("XDG_CACHE_HOME", &cache);
            std::env::set_var("TMPDIR", cache.join("tmp"));
        }
    }
}
