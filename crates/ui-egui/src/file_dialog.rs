//! File dialogs: the system's own (through rfd) on Windows, macOS and
//! Linux, BananaV's own on Android, where the system has no file dialog a
//! program may open. Android's dialog shows like BananaV's other dialogs
//! (an embedded window) and its answer arrives on a later frame, so the
//! code that asks gives along what to do with the answer (`then`): it runs
//! once the user picked files or cancelled. The desktop keeps the system's
//! dialog, whose answer comes at once: there `then` runs right away, and
//! the asking code reads the same on every system.

use std::path::{Path, PathBuf};

use crate::app::BananaApp;
use crate::egui::{self, Align, Color32, Layout, RichText, vec2};
use crate::i18n::{os_text, tr};

/// One file dialog, built like rfd's (every call site keeps its builder).
#[derive(Debug, Clone, Default)]
pub struct FileDialog {
    title: Option<String>,
    filters: Vec<(String, Vec<String>)>,
    file_name: Option<String>,
    directory: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Kind {
    /// One file to open.
    #[default]
    File,
    /// Files to open, several at once.
    Files,
    /// A folder.
    Folder,
    /// A place to save a file to.
    Save,
}

impl FileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
        self.filters.push((
            name.into(),
            extensions.iter().map(|e| e.to_string()).collect(),
        ));
        self
    }

    pub fn set_directory<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.directory = Some(path.as_ref().to_path_buf());
        self
    }

    pub fn set_file_name(mut self, file_name: impl Into<String>) -> Self {
        self.file_name = Some(file_name.into());
        self
    }

    // ---- answers that wait for the user (every system) ----------------------

    /// Asks for one file; `then` takes it, or `None` when cancelled.
    pub fn pick_file_then(
        self,
        app: &mut BananaApp,
        then: impl FnOnce(&mut BananaApp, Option<PathBuf>) + 'static,
    ) {
        match ask(app, Kind::File, self) {
            Answer::Now(paths) => then(app, paths.into_iter().next()),
            Answer::Queued(pick) => app.dialogs.file_picks.push(pick.then(move |app, paths| {
                then(app, paths.into_iter().next());
            })),
        }
    }

    /// Asks for files; `then` takes them, or an empty list when cancelled.
    pub fn pick_files_then(
        self,
        app: &mut BananaApp,
        then: impl FnOnce(&mut BananaApp, Vec<PathBuf>) + 'static,
    ) {
        match ask(app, Kind::Files, self) {
            Answer::Now(paths) => then(app, paths),
            Answer::Queued(pick) => app.dialogs.file_picks.push(pick.then(then)),
        }
    }

    /// Asks for a folder; `then` takes it, or `None` when cancelled.
    pub fn pick_folder_then(
        self,
        app: &mut BananaApp,
        then: impl FnOnce(&mut BananaApp, Option<PathBuf>) + 'static,
    ) {
        match ask(app, Kind::Folder, self) {
            Answer::Now(paths) => then(app, paths.into_iter().next()),
            Answer::Queued(pick) => app.dialogs.file_picks.push(pick.then(move |app, paths| {
                then(app, paths.into_iter().next());
            })),
        }
    }

    /// Asks where to save a file; `then` takes the place, or `None` when
    /// cancelled.
    pub fn save_file_then(
        self,
        app: &mut BananaApp,
        then: impl FnOnce(&mut BananaApp, Option<PathBuf>) + 'static,
    ) {
        match ask(app, Kind::Save, self) {
            Answer::Now(paths) => then(app, paths.into_iter().next()),
            Answer::Queued(pick) => app.dialogs.file_picks.push(pick.then(move |app, paths| {
                then(app, paths.into_iter().next());
            })),
        }
    }

    // ---- answers at once (the desktop) --------------------------------------

    /// One file, at once. On Android nothing is asked here: the dialogs
    /// not carried over to `pick_file_then` yet answer `None`.
    pub fn pick_file(self) -> Option<PathBuf> {
        #[cfg(not(target_os = "android"))]
        {
            system_dialog(self, Kind::File).pick_file()
        }
        #[cfg(target_os = "android")]
        {
            let _ = self;
            None
        }
    }

    /// A folder, at once.
    pub fn pick_folder(self) -> Option<PathBuf> {
        #[cfg(not(target_os = "android"))]
        {
            system_dialog(self, Kind::Folder).pick_folder()
        }
        #[cfg(target_os = "android")]
        {
            let _ = self;
            None
        }
    }

    /// Where to save, at once.
    pub fn save_file(self) -> Option<PathBuf> {
        #[cfg(not(target_os = "android"))]
        {
            system_dialog(self, Kind::Save).save_file()
        }
        #[cfg(target_os = "android")]
        {
            let _ = self;
            None
        }
    }
}

/// The system's dialog, as the builder asked for (the desktop).
#[cfg(not(target_os = "android"))]
fn system_dialog(d: FileDialog, kind: Kind) -> rfd::FileDialog {
    let mut rfd = rfd::FileDialog::new();
    if let Some(t) = &d.title {
        rfd = rfd.set_title(t.clone());
    }
    for (name, exts) in &d.filters {
        rfd = rfd.add_filter(name.clone(), exts);
    }
    if let Some(dir) = &d.directory {
        rfd = rfd.set_directory(dir);
    }
    if let Some(name) = &d.file_name {
        rfd = rfd.set_file_name(name.clone());
    }
    let _ = kind;
    rfd
}

/// What asking produced: the answer now (the desktop), or a dialog on its
/// way (Android). Each system builds only one of the two — the desktop's
/// answer is here at once, Android's dialog always queues — but the match
/// arms keep one shape everywhere, so half stays unconstructed on each.
#[allow(dead_code)]
enum Answer {
    Now(Vec<PathBuf>),
    Queued(Box<FilePick>),
}

/// Asks tagged (see `BananaApp::ask_file` and its siblings): the desktop's
/// answer goes into the answers at once; Android's dialog carries the tag
/// and answers into it when the user is done.
fn ask_tagged(app: &mut BananaApp, kind: Kind, d: FileDialog, tag: impl Into<String>) {
    #[cfg(not(target_os = "android"))]
    {
        let paths = match kind {
            Kind::File => system_dialog(d, kind).pick_file().into_iter().collect(),
            Kind::Files => system_dialog(d, kind).pick_files().unwrap_or_default(),
            Kind::Folder => system_dialog(d, kind).pick_folder().into_iter().collect(),
            Kind::Save => system_dialog(d, kind).save_file().into_iter().collect(),
        };
        if !paths.is_empty() {
            app.dialogs.file_answers.push((tag.into(), paths));
        }
    }
    #[cfg(target_os = "android")]
    {
        // The system's picker covers the editor, and a covered program
        // can be stopped: the copy of the unsaved work is made before
        // the asking (the answer comes back to a program that may have
        // been restarted, and the copy is what it opens).
        app.autosave_flush();
        app.dialogs
            .file_picks
            .push(FilePick::new(d, kind).with_tag(tag));
    }
}

impl BananaApp {
    /// The answer to a tagged ask: the files picked, or none yet (the
    /// dialog is still open, or the ask was cancelled). An answer is taken
    /// away once read.
    pub(crate) fn take_files(&mut self, tag: impl AsRef<str>) -> Option<Vec<PathBuf>> {
        let answers = &mut self.dialogs.file_answers;
        let tag = tag.as_ref();
        let i = answers.iter().position(|(t, _)| t == tag)?;
        Some(answers.remove(i).1)
    }

    /// Asks for one file, read back with [`BananaApp::take_files`].
    pub(crate) fn ask_file(&mut self, spec: FileDialog, tag: impl Into<String>) {
        ask_tagged(self, Kind::File, spec, tag);
    }

    /// Asks for files, read back with [`BananaApp::take_files`].
    pub(crate) fn ask_files(&mut self, spec: FileDialog, tag: impl Into<String>) {
        ask_tagged(self, Kind::Files, spec, tag);
    }

    /// Asks for a folder, read back with [`BananaApp::take_files`].
    pub(crate) fn ask_folder(&mut self, spec: FileDialog, tag: impl Into<String>) {
        ask_tagged(self, Kind::Folder, spec, tag);
    }

    /// Asks where to save, read back with [`BananaApp::take_files`].
    pub(crate) fn ask_save(&mut self, spec: FileDialog, tag: impl Into<String>) {
        ask_tagged(self, Kind::Save, spec, tag);
    }
}

/// Asks, one way or the other: the system's dialog on the desktop (its
/// answer is here already), BananaV's own on Android (queued: the
/// interface shows it, and its answer runs what was given along).
fn ask(_app: &mut BananaApp, kind: Kind, d: FileDialog) -> Answer {
    #[cfg(not(target_os = "android"))]
    {
        let paths = match kind {
            Kind::File => system_dialog(d, kind).pick_file().into_iter().collect(),
            Kind::Files => system_dialog(d, kind).pick_files().unwrap_or_default(),
            Kind::Folder => system_dialog(d, kind).pick_folder().into_iter().collect(),
            Kind::Save => system_dialog(d, kind).save_file().into_iter().collect(),
        };
        Answer::Now(paths)
    }
    #[cfg(target_os = "android")]
    {
        // The system's picker covers the editor, and a covered program
        // can be stopped: the copy of the unsaved work is made before
        // the asking (the answer comes back to a program that may have
        // been restarted, and the copy is what it opens).
        _app.autosave_flush();
        Answer::Queued(Box::new(FilePick::new(d, kind)))
    }
}

/// Android, at startup: the answer the system hands back when it
/// restarted the program while the picker was open has no dialog
/// waiting for it (the restart emptied the queue). The documents are
/// taken the way a share is: copied into the app's storage and handed
/// to the library on the next frames.
#[cfg(target_os = "android")]
pub(crate) fn drain_stray_pick() {
    let Some(uris) = picker::take_picked() else {
        return;
    };
    if let Ok(mut d) = picker::DROPPED.lock() {
        d.extend(uris);
    }
}

// ---- Android: the system's picker ------------------------------------------

/// The system's picker, asked through the activity and answered through
/// JNI. Everything here runs on the interface's own thread.
#[cfg(target_os = "android")]
#[allow(unsafe_code)]
mod picker {
    use std::os::fd::FromRawFd;
    use std::path::PathBuf;

    use super::FileDialog;
    use jni::{jni_sig, jni_str};

    /// The kinds of files the ask's filters name, as the picker's mime
    /// types take them ("video/*" and friends; anything the map misses
    /// shows everything).
    pub(super) fn mimes_of(spec: &FileDialog) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (_, exts) in &spec.filters {
            for e in exts {
                let m = match e.to_ascii_lowercase().as_str() {
                    "mp4" | "m4v" | "3gp" | "3gpp" | "3g2" | "mkv" | "webm" | "avi" | "wmv"
                    | "flv" | "ts" | "m2ts" | "kmv" | "amv" => "video/*",
                    "mov" => "video/quicktime",
                    "wav" | "w64" | "aif" | "aiff" | "flac" | "mp3" | "m4a" | "aac" | "ogg"
                    | "opus" | "ac3" | "amr" => "audio/*",
                    "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" | "webp" | "gif" | "heic"
                    | "avif" | "dpx" | "exr" => "image/*",
                    _ => "*/*",
                };
                if !out.iter().any(|known| known == m) {
                    out.push(m.into());
                }
            }
        }
        if out.is_empty() {
            out.push("*/*".into());
        }
        out
    }

    /// The `content://` address of a pick, as the system's Uri object.
    fn uri_of<'local>(
        env: &mut jni::Env<'local>,
        uri: &str,
    ) -> jni::errors::Result<jni::objects::JObject<'local>> {
        let uri_j = env.new_string(uri)?;
        let uri_obj = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[jni::JValue::from(&uri_j)],
            )?
            .l()?;
        Ok(uri_obj)
    }

    /// Asks the activity to open the system's picker of documents (the
    /// media picker among them): `mimes` are the kinds of files to show,
    /// `several` whether more than one may come back. `false` when it
    /// could not be asked, and BananaV's own dialog takes over.
    pub(super) fn launch(mimes: &[String], several: bool) -> bool {
        let Some(app) = crate::android_app() else {
            return false;
        };
        let vm_raw = app.vm_as_ptr();
        // The activity: the instance the window library keeps (its
        // ANativeActivity's "clazz", the misnomer the NDK gives the
        // instance reference) — the EditorActivity itself, whose `pick`
        // this calls. ndk_context's context is the *Application*, and a
        // pick asked of it finds no method.
        let activity_raw = app.activity_as_ptr();
        if vm_raw.is_null() || activity_raw.is_null() {
            return false;
        }
        // SAFETY: the virtual machine and the activity are the system's
        // own, alive for as long as the program is.
        let vm = unsafe { jni::JavaVM::from_raw(vm_raw.cast()) };
        vm.attach_current_thread(|env| -> Result<(), jni::errors::Error> {
            // A leftover exception would refuse this call.
            env.exception_clear();
            // SAFETY: the activity instance the window library keeps.
            let activity = unsafe { jni::objects::JObject::from_raw(env, activity_raw.cast()) };
            let mimes_j = env.new_string(mimes.join(","))?;
            let args = [jni::JValue::from(&mimes_j), jni::JValue::Bool(several)];
            let asked = env.call_method(
                &activity,
                jni_str!("pick"),
                jni_sig!("(Ljava/lang/String;Z)V"),
                &args,
            );
            if asked.is_err() {
                // The exception the call left would poison every later
                // JNI call on this thread.
                env.exception_clear();
            }
            asked?;
            Ok(())
        })
        .is_ok()
    }

    /// The picker's answer, read once: the content addresses of the
    /// documents picked (an empty list when it was cancelled), or `None`
    /// while the picker is still open.
    pub(super) fn take_picked() -> Option<Vec<String>> {
        ANSWER.lock().ok()?.take()
    }

    static ANSWER: std::sync::Mutex<Option<Vec<String>>> = std::sync::Mutex::new(None);

    /// The content addresses another app dropped on the window, waiting
    /// for the editor's frame to take them.
    pub(crate) static DROPPED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

    /// The activity's answer to the picker, arriving through JNI from the
    /// system (`EditorActivity.onActivityResult`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_acasoq_bananav_EditorActivity_nativePicked<'caller>(
        mut unowned_env: jni::EnvUnowned<'caller>,
        _class: jni::objects::JClass<'caller>,
        uris: jni::objects::JObjectArray<'caller>,
    ) {
        let _ = unowned_env.with_env(|env| {
            // A leftover exception would refuse these calls.
            env.exception_clear();
            let out = collect_uris(env, &uris);
            if let Ok(mut a) = ANSWER.lock() {
                *a = Some(out);
            }
            bv_platform::wake();
            env.exception_clear();
            Ok::<(), jni::errors::Error>(())
        });
    }

    /// The documents another app dropped on the window, arriving through
    /// JNI from the system (`EditorActivity.onDragEvent`).
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_acasoq_bananav_EditorActivity_nativeDropped<'caller>(
        mut unowned_env: jni::EnvUnowned<'caller>,
        _class: jni::objects::JClass<'caller>,
        uris: jni::objects::JObjectArray<'caller>,
    ) {
        let _ = unowned_env.with_env(|env| {
            // A leftover exception would refuse these calls.
            env.exception_clear();
            let out = collect_uris(env, &uris);
            if let Ok(mut d) = DROPPED.lock() {
                d.extend(out);
            }
            bv_platform::wake();
            env.exception_clear();
            Ok::<(), jni::errors::Error>(())
        });
    }

    /// The strings of a JNI array of them, one per entry.
    fn collect_uris<'local>(
        env: &mut jni::Env<'local>,
        uris: &jni::objects::JObjectArray<'local>,
    ) -> Vec<String> {
        let mut out = Vec::new();
        let len = uris.len(env).unwrap_or(0);
        for i in 0..len {
            let Ok(o) = uris.get_element(env, i) else {
                continue;
            };
            let Ok(string) = env.cast_local::<jni::objects::JString<'_>>(o) else {
                continue;
            };
            out.push(string.to_string());
        }
        out
    }

    /// Copies a picked document into the app's own storage, keeping its
    /// name: the editor's readers take paths, and a `content://` address
    /// has none. The copy goes to the app's cache's "picked" folder.
    pub(crate) fn copy_uri(uri: &str, index: usize) -> Option<PathBuf> {
        let app = crate::android_app()?;
        let vm_raw = app.vm_as_ptr();
        let activity_raw = app.activity_as_ptr();
        if vm_raw.is_null() || activity_raw.is_null() {
            return None;
        }
        // SAFETY: the virtual machine and the activity are the system's
        // own, alive for as long as the program is.
        let vm = unsafe { jni::JavaVM::from_raw(vm_raw.cast()) };
        let copied = vm.attach_current_thread(|env| {
            let outcome = copy_one(env, activity_raw, uri, index);
            // An exception a failed call left would refuse every later
            // JNI call on this thread — the editor runs on it.
            if outcome.is_err() {
                env.exception_clear();
            }
            outcome
        });
        copied.ok().flatten()
    }

    /// One document's copy, the body of [`copy_uri`] (every failing call
    /// here leaves the exception for the caller to clear).
    fn copy_one<'local>(
        env: &mut jni::Env<'local>,
        activity_raw: *mut std::ffi::c_void,
        uri: &str,
        index: usize,
    ) -> Result<Option<PathBuf>, jni::errors::Error> {
        // A leftover exception would refuse these calls.
        env.exception_clear();
        // SAFETY: the activity instance the window library keeps.
        let activity = unsafe { jni::objects::JObject::from_raw(env, activity_raw.cast()) };
        let uri_obj = uri_of(env, uri)?;
        let resolver = env
            .call_method(
                &activity,
                jni_str!("getContentResolver"),
                jni_sig!("()Landroid/content/ContentResolver;"),
                &[],
            )?
            .l()?;
        let r_j = env.new_string("r")?;
        let pfd = env
            .call_method(
                &resolver,
                jni_str!("openFileDescriptor"),
                jni_sig!("(Landroid/net/Uri;Ljava/lang/String;)Landroid/os/ParcelFileDescriptor;"),
                &[jni::JValue::from(&uri_obj), jni::JValue::from(&r_j)],
            )?
            .l()?;
        let fd = env
            .call_method(&pfd, jni_str!("getFd"), jni_sig!("()I"), &[])?
            .i()?;
        // The descriptor is the parcel's; ours is a copy of it, closed
        // when the reading is done (the file's own drop).
        // SAFETY: a descriptor number the system just handed out.
        let mut source = unsafe { std::fs::File::from_raw_fd(libc::dup(fd)) };
        // The document's name, if the media store tells one. A failure
        // of the asking leaves the exception in place; it is cleared
        // here, or it would refuse every later JNI call on this thread.
        let name = match display_name(env, &resolver, &uri_obj) {
            Ok(n) => n,
            Err(_) => {
                env.exception_clear();
                format!("picked-{index}")
            }
        };
        let Some(dir) = bv_platform::cache_dir().map(|d| d.join("picked")) else {
            return Ok(None);
        };
        if std::fs::create_dir_all(&dir).is_err() {
            return Ok(None);
        }
        let clean: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let mut target = dir.join(&clean);
        let mut n = 2;
        while target.exists() {
            let stem = target
                .file_stem()
                .map_or(String::new(), |s| s.to_string_lossy().into_owned());
            let ext = target
                .extension()
                .map_or(String::new(), |s| s.to_string_lossy().into_owned());
            let renamed = if ext.is_empty() {
                format!("{stem}-{n}")
            } else {
                format!("{stem}-{n}.{ext}")
            };
            target = dir.join(renamed);
            n += 1;
        }
        let Ok(mut out) = std::fs::File::create(&target) else {
            return Ok(None);
        };
        if std::io::copy(&mut source, &mut out).is_err() {
            return Ok(None);
        }
        Ok(Some(target))
    }

    /// The document's name, as the system's media store knows it.
    fn display_name<'local>(
        env: &mut jni::Env<'local>,
        resolver: &jni::objects::JObject<'local>,
        uri_obj: &jni::objects::JObject<'local>,
    ) -> Result<String, jni::errors::Error> {
        let col = env.new_string("_display_name")?;
        let columns = env.new_object_array(1, jni_str!("java/lang/String"), &col)?;
        let null = jni::objects::JObject::null();
        let cursor = env
            .call_method(
                resolver,
                jni_str!("query"),
                jni_sig!("(Landroid/net/Uri;[Ljava/lang/String;Ljava/lang/String;[Ljava/lang/String;Ljava/lang/String;)Landroid/database/Cursor;"),
                &[
                    jni::JValue::from(uri_obj),
                    jni::JValue::from(&columns),
                    jni::JValue::from(&null),
                    jni::JValue::from(&null),
                    jni::JValue::from(&null),
                ],
            )?
            .l()?;
        if !env
            .call_method(&cursor, jni_str!("moveToFirst"), jni_sig!("()Z"), &[])?
            .z()?
        {
            return Err(jni::errors::Error::JniCall(jni::errors::JniError::Unknown));
        }
        let name = env
            .call_method(
                &cursor,
                jni_str!("getString"),
                jni_sig!("(I)Ljava/lang/String;"),
                &[jni::JValue::Int(0)],
            )?
            .l()?;
        let _ = env.call_method(&cursor, jni_str!("close"), jni_sig!("()V"), &[]);
        let named = env.cast_local::<jni::objects::JString<'_>>(name)?;
        Ok(named.to_string())
    }
}

/// The documents another app dropped on the window (Android's drag and
/// drop, `EditorActivity.onDragEvent`): each content address copied into
/// the app's storage — real paths, ready to import — and the queue
/// drained. Called once a frame, on the editor's thread.
#[cfg(target_os = "android")]
pub fn take_dropped() -> Vec<PathBuf> {
    let uris = std::mem::take(&mut *picker::DROPPED.lock().unwrap_or_else(|e| e.into_inner()));
    uris.into_iter()
        .enumerate()
        .filter_map(|(i, uri)| picker::copy_uri(&uri, i))
        .collect()
}

/// The work a dialog's answer carries: the app, and the files picked (an
/// empty list when cancelled).
type FileWork = Box<dyn FnOnce(&mut BananaApp, Vec<PathBuf>)>;

/// A file dialog of BananaV's own on its way to an answer. It lists one
/// folder's folders and files at a time, with the places a phone's files
/// live at the top (the app's folder, the shared storage and its Music,
/// Movies, Pictures, DCIM and Download folders). One file opens with a
/// tap; several files are ticked; saving asks for the name; a folder is
/// taken with "Use this folder".
pub struct FilePick {
    spec: FileDialog,
    kind: Kind,
    /// The tag whose answer slot receives the answer (asked tagged), or
    /// none: the answer goes to `run`.
    tag: Option<String>,
    /// Where the answer goes.
    run: Option<FileWork>,
    /// Android: the system's picker is on its way (the media picker,
    /// over the editor); nothing is drawn here until it answers.
    #[cfg(target_os = "android")]
    system: bool,
    /// Android: the copying of what the picker answered (a video is
    /// big), its thread filling the slot; nothing is drawn until the
    /// paths are ready to hand over.
    #[cfg(target_os = "android")]
    staging: Option<std::sync::Arc<std::sync::Mutex<Option<Vec<PathBuf>>>>>,
    /// The folder whose entries are listed.
    dir: PathBuf,
    /// The folder's entries (folders first), read again when `dirty`.
    entries: Vec<Entry>,
    dirty: bool,
    /// The files ticked (several at once).
    picked: Vec<PathBuf>,
    /// The name typed to save to.
    name: String,
    /// A folder that could not be read: what to tell the user.
    error: Option<String>,
}

#[derive(Debug)]
struct Entry {
    path: PathBuf,
    dir: bool,
}

impl std::fmt::Debug for FilePick {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FilePick")
            .field("spec", &self.spec)
            .field("kind", &self.kind)
            .field("dir", &self.dir)
            .field("picked", &self.picked)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl FilePick {
    // Android: built when a dialog is asked; the desktop answers at once.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn new(spec: FileDialog, kind: Kind) -> Self {
        let dir = spec
            .directory
            .clone()
            .filter(|p| p.is_dir())
            .or_else(|| match kind {
                // A save starts in the phone's Documents folder: the
                // folder the user looks in for what the program made.
                Kind::Save => bv_platform::shared_documents().or_else(start_dir),
                _ => start_dir(),
            })
            .unwrap_or_else(|| PathBuf::from("/"));
        // The system's picker is asked for the picks of files (the
        // media import among them: FilmCraft's way — the phone's own
        // grid, no folders to walk). 0.4.x once lost the app coming
        // back from it on some phones; the answer is a queue now: the
        // activity's callback only enqueues the documents' addresses,
        // and the interface's frame thread takes them and copies them
        // in (nothing of the editor's state is touched from the
        // system's thread). A save or a folder keeps BananaV's own
        // dialog: the picker of documents opens for reading, not for
        // naming a new file.
        #[cfg(target_os = "android")]
        let system = matches!(kind, Kind::File | Kind::Files)
            && picker::launch(&picker::mimes_of(&spec), kind == Kind::Files);
        Self {
            name: spec.file_name.clone().unwrap_or_default(),
            spec,
            kind,
            tag: None,
            run: None,
            #[cfg(target_os = "android")]
            system,
            #[cfg(target_os = "android")]
            staging: None,
            dir,
            entries: Vec::new(),
            dirty: true,
            picked: Vec::new(),
            error: None,
        }
    }

    /// Answers into the tagged slot instead of the given work.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Gives the dialog its answer's work: `then(app, files)` runs once
    /// the user picked files, or cancelled with none.
    fn then(mut self, then: impl FnOnce(&mut BananaApp, Vec<PathBuf>) + 'static) -> Self {
        self.run = Some(Box::new(then));
        self
    }

    /// The folder's entries: folders first, then files, both by name,
    /// hidden ones skipped, the filters applied to the files.
    fn read_entries(&mut self) {
        self.entries.clear();
        self.dirty = false;
        let mut folders = Vec::new();
        let mut files = Vec::new();
        if let Ok(list) = std::fs::read_dir(&self.dir) {
            for e in list.flatten() {
                let path = e.path();
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if name.starts_with('.') {
                    continue;
                }
                if e.file_type().ok().is_some_and(|t| t.is_dir()) {
                    folders.push((name, path));
                } else if self.wanted(&name) {
                    files.push((name, path));
                }
            }
        } else {
            self.error = Some(
                tr(
                    "This folder cannot be read. Give BananaV access to your files (Settings › Apps › BananaV › Permissions), or copy them into the app's folder.",
                )
                .to_string(),
            );
        }
        folders.sort_by_key(|(n, _)| n.to_lowercase());
        files.sort_by_key(|(n, _)| n.to_lowercase());
        self.entries = folders
            .into_iter()
            .map(|(_, p)| Entry { path: p, dir: true })
            .chain(files.into_iter().map(|(_, p)| Entry {
                path: p,
                dir: false,
            }))
            .collect();
    }

    /// Whether `name` passes the dialog's filters (`*` passes everything).
    fn wanted(&self, name: &str) -> bool {
        if self.kind == Kind::Folder {
            return false;
        }
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
        let all = self
            .spec
            .filters
            .iter()
            .flat_map(|(_, e)| e.iter())
            .map(|e| e.to_lowercase())
            .collect::<Vec<_>>();
        if all.iter().any(|e| e == "*") {
            return true;
        }
        match ext {
            Some(ext) => all.contains(&ext),
            None => false,
        }
    }

    /// The folders a phone keeps its files in, as buttons.
    fn places() -> Vec<(&'static str, PathBuf)> {
        let mut out = Vec::new();
        if let Some(home) = std::env::var_os("HOME").filter(|h| Path::new(h).is_dir()) {
            out.push(("Home", PathBuf::from(home)));
        }
        let storage = PathBuf::from("/storage/emulated/0");
        if storage.is_dir() {
            out.push(("Storage", storage.clone()));
            for name in [
                "Movies",
                "Music",
                "Pictures",
                "DCIM",
                "Download",
                "Documents",
            ] {
                let dir = storage.join(name);
                if dir.is_dir() {
                    out.push((name, dir));
                }
            }
        }
        out
    }

    /// Shows the dialog; false once it closed (its answer ran).
    pub fn show(&mut self, ctx: &egui::Context, app: &mut BananaApp) -> bool {
        // The system's picker is over the editor: it draws itself, and
        // the answer is copied in and delivered when it comes.
        #[cfg(target_os = "android")]
        if self.system {
            let waiting = self.show_system(app);
            // While the answer is copied in (a video is big) a word of
            // it, so the quiet frames are not read as a frozen program.
            if self.staging.is_some() {
                egui::Area::new(egui::Id::new("bananav-pick-copy"))
                    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(tr("Copying the picked files…"));
                            });
                        });
                    });
            }
            return waiting;
        }
        if self.dirty {
            self.read_entries();
        }
        let mut answer: Option<Vec<PathBuf>> = None;
        let mut cancel = false;
        let mut open = true;
        let many = self.kind == Kind::Files;
        let title = os_text(self.spec.title.clone().unwrap_or_else(|| match self.kind {
            Kind::Save => tr("Save").to_string(),
            Kind::Folder => tr("Folder").to_string(),
            _ => tr("Open").to_string(),
        }));
        crate::floating::Window::new(title)
            .id(egui::Id::new("bananav-file-pick"))
            .collapsible(false)
            .resizable(true)
            .default_size(vec2(520.0, 420.0))
            .open(&mut open)
            .show(ctx, |ui| {
                // The places a phone's files live, and the way up.
                ui.horizontal_wrapped(|ui| {
                    for (name, dir) in Self::places() {
                        if ui.small_button(name).clicked() {
                            self.dir = dir;
                            self.picked.clear();
                            self.dirty = true;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    let up = self.dir.parent().map(|p| p.to_path_buf());
                    if ui
                        .add(egui::Button::new("↑").min_size(vec2(28.0, 24.0)))
                        .clicked()
                        && let Some(p) = up
                    {
                        self.dir = p;
                        self.picked.clear();
                        self.dirty = true;
                    }
                    if ui
                        .add(
                            egui::Button::new(RichText::new("⟳").size(14.0))
                                .min_size(vec2(28.0, 24.0)),
                        )
                        .clicked()
                    {
                        self.dirty = true;
                    }
                    ui.label(
                        RichText::new(self.dir.display().to_string())
                            .color(crate::theme::text_dim()),
                    );
                });
                ui.add_space(4.0);
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(Color32::YELLOW));
                    ui.add_space(4.0);
                }
                // The folders and files.
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for entry in &self.entries {
                            let name = entry
                                .path
                                .file_name()
                                .map_or(String::new(), |n| n.to_string_lossy().to_string());
                            if entry.dir {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(format!("▤ {name}")).size(13.0),
                                        )
                                        .min_size(vec2(0.0, 26.0))
                                        .wrap_mode(egui::TextWrapMode::Truncate),
                                    )
                                    .clicked()
                                {
                                    self.dir = entry.path.clone();
                                    self.picked.clear();
                                    self.dirty = true;
                                }
                            } else {
                                let picked = self.picked.contains(&entry.path);
                                let text = RichText::new(format!("▢ {name}")).size(13.0);
                                let hit = ui.selectable_label(picked, text).clicked();
                                if hit {
                                    if many {
                                        if picked {
                                            self.picked.retain(|p| p != &entry.path);
                                        } else if self.picked.len() < 64 {
                                            self.picked.push(entry.path.clone());
                                        }
                                    } else {
                                        answer = Some(vec![entry.path.clone()]);
                                    }
                                }
                            }
                        }
                        if self.entries.is_empty() && self.error.is_none() {
                            ui.label(
                                RichText::new(tr("No files of this kind here."))
                                    .color(crate::theme::text_dim()),
                            );
                        }
                    });
                ui.add_space(6.0);
                // Saving asks for the name.
                if self.kind == Kind::Save {
                    ui.horizontal(|ui| {
                        ui.label(tr("Name:"));
                        ui.add(
                            egui::TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(4.0);
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(tr("Cancel")).min_size(vec2(80.0, 24.0)))
                            .clicked()
                        {
                            cancel = true;
                        }
                        // The action's button, when there is one to do.
                        let go: Option<String> = match self.kind {
                            Kind::Folder => Some(tr("Use this folder").to_string()),
                            Kind::Files if !self.picked.is_empty() => Some(trn!(
                                self.picked.len(),
                                "Take {0} file",
                                "Take {} files",
                                self.picked.len()
                            )),
                            Kind::Save if !self.name.trim().is_empty() => {
                                Some(tr("Save").to_string())
                            }
                            _ => None,
                        };
                        if let Some(label) = go
                            && ui
                                .add(egui::Button::new(label).min_size(vec2(80.0, 24.0)))
                                .clicked()
                        {
                            answer = Some(match self.kind {
                                Kind::Folder => vec![self.dir.clone()],
                                _ => self.picked.clone(),
                            });
                            if self.kind == Kind::Save
                                && let Some(paths) = answer.as_mut()
                                && let Some(p) = paths.first_mut()
                                && !self.name.trim().is_empty()
                            {
                                *p = self.dir.join(self.name.trim());
                            }
                        }
                    });
                });
            });
        if let Some(paths) = answer {
            if let Some(tag) = self.tag.clone() {
                app.dialogs.file_answers.push((tag, paths));
            } else if let Some(run) = self.run.take() {
                run(app, paths);
            }
            return false;
        }
        if cancel || !open {
            if let Some(tag) = self.tag.clone() {
                // Cancelled: an empty answer, so `take_files` reads the
                // ask as done and asks again only when the code asks.
                app.dialogs.file_answers.push((tag, Vec::new()));
            } else if let Some(run) = self.run.take() {
                run(app, Vec::new());
            }
            return false;
        }
        true
    }

    /// The system's picker's wait and answer: nothing is drawn while the
    /// user is in it (it covers the editor), and the documents it hands
    /// back are copied into the app's storage, to be delivered as the
    /// paths the editor reads everywhere.
    #[cfg(target_os = "android")]
    fn show_system(&mut self, app: &mut BananaApp) -> bool {
        // The copying of an answer already taken: still on its way.
        if let Some(slot) = &self.staging {
            let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
            let Some(paths) = guard.take() else {
                return true;
            };
            drop(guard);
            self.staging = None;
            self.system = false;
            self.answer(app, paths);
            return false;
        }
        let Some(picked) = picker::take_picked() else {
            // Still in the system's picker.
            return true;
        };
        // Copied off the interface's thread: a video is big, and a copy
        // on the spot froze the program for the whole of it (the system
        // reads a frozen program as a dead one). The copying thread
        // fills the slot, and the frame after the last path takes it.
        let slot = std::sync::Arc::new(std::sync::Mutex::new(None));
        let fill = slot.clone();
        std::thread::spawn(move || {
            let paths: Vec<PathBuf> = picked
                .iter()
                .enumerate()
                .filter_map(|(i, uri)| picker::copy_uri(uri, i))
                .collect();
            if let Ok(mut g) = fill.lock() {
                *g = Some(paths);
            }
            bv_platform::wake();
        });
        self.staging = Some(slot);
        true
    }

    /// Hands the paths over: the tagged slot's answer, or the work the
    /// ask came with.
    #[cfg(target_os = "android")]
    fn answer(&mut self, app: &mut BananaApp, paths: Vec<PathBuf>) {
        if let Some(tag) = self.tag.clone() {
            app.dialogs.file_answers.push((tag, paths));
        } else if let Some(run) = self.run.take() {
            run(app, paths);
        }
    }
}

/// Where a phone's dialog starts: the shared storage, else the app's
/// folder (`HOME`), else the root.
/// The folder a dialog starts in: the phone's shared storage, else the
/// app's folder (`HOME`).
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
fn start_dir() -> Option<PathBuf> {
    let storage = PathBuf::from("/storage/emulated/0");
    if storage.is_dir() {
        return Some(storage);
    }
    std::env::var_os("HOME").map(PathBuf::from)
}
