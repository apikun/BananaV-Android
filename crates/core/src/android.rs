//! Where Android lets a program load code from, which the plug-in hosts
//! look at: the folder of the program's own libraries (`lib*.so`
//! extracted from the package, when the packaging extracts them) and the
//! package itself, whose `lib/<abi>/` entries hold them uncompressed — a
//! phone has no plug-in folders, so plug-ins ship inside the package and
//! the system's loader opens them by `package!/lib/<abi>/name.so`. The
//! activity hands these over at its opening (see
//! `EditorActivity.nativePluginPaths`); they are empty elsewhere.

use std::path::PathBuf;
use std::sync::Mutex;

/// The places the phone keeps the program's code.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodePaths {
    pub library_dir: Option<PathBuf>,
    pub package: Option<PathBuf>,
    /// The device's ABI (`arm64-v8a`, `x86_64`), which names the
    /// package's libraries' folder.
    pub abi: Option<String>,
}

impl CodePaths {
    pub const NONE: Self = Self {
        library_dir: None,
        package: None,
        abi: None,
    };
}

static ANDROID_CODE_PATHS: Mutex<CodePaths> = Mutex::new(CodePaths::NONE);

/// Where the phone keeps the program's code ([`CodePaths`], set by the
/// activity; empty until it has).
pub fn android_code_paths() -> CodePaths {
    match ANDROID_CODE_PATHS.lock() {
        Ok(p) => p.clone(),
        Err(e) => e.into_inner().clone(),
    }
}

/// Sets [`android_code_paths`] (the activity's JNI call).
pub fn set_android_code_paths(paths: CodePaths) {
    match ANDROID_CODE_PATHS.lock() {
        Ok(mut p) => *p = paths,
        Err(e) => *e.into_inner() = paths,
    }
}
