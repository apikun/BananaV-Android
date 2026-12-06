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
    /// One file, files, a folder, or a place to save to.
    kind: Kind,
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

    // ---- asks tagged for an answer read later (`take_files`) ----------------

    /// Asks for one file without waiting for the answer: the interface
    /// goes on drawing, and the code that asked reads the answer with
    /// `BananaApp::take_files` (`tag`) on the frame it comes. The desktop:
    /// the system's dialog answers at once, and `take_files` has it the
    /// same frame.
    pub fn pick_file_tagged(self, app: &mut BananaApp, tag: impl Into<String>) {
        ask_tagged(app, Kind::File, self, tag);
    }

    /// Asks for files the same way.
    pub fn pick_files_tagged(self, app: &mut BananaApp, tag: impl Into<String>) {
        ask_tagged(app, Kind::Files, self, tag);
    }

    /// Asks for a folder the same way.
    pub fn pick_folder_tagged(self, app: &mut BananaApp, tag: impl Into<String>) {
        ask_tagged(app, Kind::Folder, self, tag);
    }

    /// Asks where to save the same way.
    pub fn save_file_tagged(self, app: &mut BananaApp, tag: impl Into<String>) {
        ask_tagged(app, Kind::Save, self, tag);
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

    /// Files, at once (`None`: cancelled).
    pub fn pick_files(self) -> Option<Vec<PathBuf>> {
        #[cfg(not(target_os = "android"))]
        {
            system_dialog(self, Kind::Files).pick_files()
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
/// way (Android).
enum Answer {
    Now(Vec<PathBuf>),
    Queued(FilePick),
}

/// Asks tagged (see `FileDialog::pick_file_tagged`): the desktop's answer
/// goes into the answers at once; Android's dialog carries the tag and
/// answers into it when the user is done.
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
        Answer::Queued(FilePick::new(d, kind))
    }
}

// ---- Android: BananaV's own dialog ----------------------------------------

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
    run: Option<Box<dyn FnOnce(&mut BananaApp, Vec<PathBuf>)>>,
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
    fn new(spec: FileDialog, kind: Kind) -> Self {
        let dir = spec
            .directory
            .clone()
            .filter(|p| p.is_dir())
            .or_else(start_dir)
            .unwrap_or_else(|| PathBuf::from("/"));
        Self {
            name: spec.file_name.clone().unwrap_or_default(),
            spec,
            kind,
            tag: None,
            run: None,
            dir,
            entries: Vec::new(),
            dirty: true,
            picked: Vec::new(),
            error: None,
        }
    }

    /// Answers into the tagged slot instead of the given work.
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
        folders.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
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
            Some(ext) => all.iter().any(|e| *e == ext),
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
                                "Take 1 file",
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
}

/// Where a phone's dialog starts: the shared storage, else the app's
/// folder (`HOME`), else the root.
fn start_dir() -> Option<PathBuf> {
    let storage = PathBuf::from("/storage/emulated/0");
    if storage.is_dir() {
        return Some(storage);
    }
    std::env::var_os("HOME").map(PathBuf::from)
}
