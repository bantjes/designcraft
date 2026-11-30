//! File and message dialogs that never block the frame (craft-dialogs).
//!
//! A blocking dialog runs the platform's modal loop inside the frame. On macOS an event that
//! arrives meanwhile (a file dragged from Finder and held over the window) re-enters winit's
//! handler and aborts the app. So a command that needs a path asks for it with
//! [`DesignApp::ask_open`] or [`DesignApp::ask_save`] and returns; the host shows the dialog at the
//! end of the frame ([`DesignApp::show_file_dialogs`]), and the continuation runs with the chosen
//! path on a later frame. A command given a path (control channel, scripts, tests) never asks.
//!
//! The browser build has no native dialogs: Open goes through `Services::open_async` and the
//! inbox, and Save hands the suggested name to `Services::download`.

use super::{DesignApp, Value, json};

/// What runs with the chosen path, on the frame the answer arrives.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type Then = Box<dyn FnOnce(&mut DesignApp, String) -> Result<Value, String>>;

/// What runs with the files chosen in a dialog that takes several, in the order chosen.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type ThenMany = Box<dyn FnOnce(&mut DesignApp, Vec<String>) -> Result<Value, String>>;

/// Whether an answer still needs the document that was active when the dialog was asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Bound {
    /// The continuation edits or reads the active document: it runs in that document, and not
    /// at all once it has closed.
    Document,
    /// The continuation doesn't depend on a document (opening one, a library, a book).
    App,
}

/// Which dialog was asked for, by whom and for which document. Asking again with all three the
/// same (File › Open chosen twice) brings the open panel to the front instead of queueing a
/// second one; anything else queues.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, PartialEq)]
pub(crate) struct AskKey {
    request: craft_dialogs::Request,
    /// The document active when the dialog was asked for, when the answer depends on it.
    doc: Option<u64>,
    /// The code that asked (`#[track_caller]` through the asking helpers): Place, Place with
    /// Options and Choose Image share one dialog but not what they do with its answer.
    origin: &'static std::panic::Location<'static>,
}

/// A dialog's continuation: what it was asked for and what its answer does.
#[cfg(not(target_arch = "wasm32"))]
pub struct Asked {
    key: AskKey,
    /// The egui dialog open when it was asked for (Color Settings, Find): its answer may update or
    /// replace that one, but waits while any other is open.
    dialog: Option<String>,
    step: Step,
}

/// An answer waiting for the egui dialog opened since it was asked for to close, so it doesn't
/// replace it (an unsaved-changes question, Preferences with unsaved edits).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Held {
    doc: Option<u64>,
    dialog: Option<String>,
    then: Then,
    path: String,
}

#[cfg(not(target_arch = "wasm32"))]
enum Step {
    /// Open (or a folder): run `then` with the file or folder chosen.
    Open(Then),
    /// Open several: run `then` with the files chosen.
    OpenMany(ThenMany),
    /// Save: `ext` is added to a name typed without it, then `then` runs, after the replace-file
    /// question when the added extension names a file that exists.
    Save { ext: Option<String>, then: Then },
    /// The replace-file question about `path`: Yes runs `then` with it.
    Replace { path: String, then: Then },
}

#[cfg(not(target_arch = "wasm32"))]
pub type Dialogs = craft_dialogs::Dialogs<Asked>;

/// Marian DesignCraft: a document Save panel with a Format menu that is showing, and what its
/// answer does.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct OpenSavePanel {
    panel: Box<dyn crate::services::SavePanel>,
    key: AskKey,
    dialog: Option<String>,
    then: Then,
}

/// Marian DesignCraft: the formats a document saves as, in the Save panel's Format menu.
#[cfg(not(target_arch = "wasm32"))]
const SAVE_FORMATS: [(&str, &str); 2] = [("DesignCraft (.designcraft)", "designcraft"), ("InDesign Markup (.idml)", "idml")];

/// A dialog that can't show (no window, no platform dialog) and the reason.
#[cfg(not(target_arch = "wasm32"))]
const DIALOG_UNAVAILABLE: &str = "The file dialog couldn't be shown";

/// The browser build has no dialog for this purpose.
#[cfg(target_arch = "wasm32")]
const NO_PICKER: &str = "needs a file picker";

/// The dialogs, with a wake-up that repaints once the first frame has given it the context.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn new_dialogs(ctx: std::sync::Arc<std::sync::OnceLock<egui::Context>>) -> Dialogs {
    craft_dialogs::Dialogs::new(std::sync::Arc::new(move || {
        if let Some(ctx) = ctx.get() {
            ctx.request_repaint();
        }
    }))
}

impl DesignApp {
    /// Ask for a file to open for `purpose` (`open`, `place`, `relink`…: it sets the file types).
    /// `then` runs with its path on a later frame; Cancel runs nothing.
    #[track_caller]
    pub(crate) fn ask_open(
        &mut self,
        purpose: &str,
        bound: Bound,
        then: impl FnOnce(&mut DesignApp, String) -> Result<Value, String> + 'static,
    ) -> Result<Value, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dialog = craft_dialogs::FileDialog::open();
            for filter in open_filters(purpose) {
                dialog = dialog.filter(filter.name, filter.extensions);
            }
            self.ask_file(dialog, bound, Step::Open(Box::new(then)));
            Ok(Value::Null)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (purpose, bound, then);
            Err(NO_PICKER.into())
        }
    }

    /// [`Self::ask_open`] for a dialog that takes several files: `then` runs with their paths,
    /// in the order chosen.
    #[track_caller]
    pub(crate) fn ask_open_many(
        &mut self,
        purpose: &str,
        bound: Bound,
        then: impl FnOnce(&mut DesignApp, Vec<String>) -> Result<Value, String> + 'static,
    ) -> Result<Value, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dialog = craft_dialogs::FileDialog::open_many();
            for filter in open_filters(purpose) {
                dialog = dialog.filter(filter.name, filter.extensions);
            }
            self.ask_file(dialog, bound, Step::OpenMany(Box::new(then)));
            Ok(Value::Null)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (purpose, bound, then);
            Err(NO_PICKER.into())
        }
    }

    /// Ask for a folder, the dialog titled `title` (File › Export Layouts and Versions). `then`
    /// runs with its path on a later frame; Cancel runs nothing.
    #[track_caller]
    pub(crate) fn ask_folder(
        &mut self,
        title: &str,
        bound: Bound,
        then: impl FnOnce(&mut DesignApp, String) -> Result<Value, String> + 'static,
    ) -> Result<Value, String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut dialog = craft_dialogs::FileDialog::folder().title(title);
            if let Some(folder) = self.session.active().and_then(|d| d.path.as_deref()).and_then(folder_of) {
                dialog = dialog.directory(folder);
            }
            self.ask_file(dialog, bound, Step::Open(Box::new(then)));
            Ok(Value::Null)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (title, bound, then);
            Err(NO_PICKER.into())
        }
    }

    /// Ask where to save `name`: beside the active document once it has been saved, else in the
    /// folder of the last file saved or exported (#1653). `then` runs with the path on a later
    /// frame; Cancel runs nothing. In a browser the name is the download's and `then` runs now.
    #[track_caller]
    pub(crate) fn ask_save(
        &mut self,
        name: &str,
        bound: Bound,
        then: impl FnOnce(&mut DesignApp, String) -> Result<Value, String> + 'static,
    ) -> Result<Value, String> {
        if self.services.download.is_some() {
            return then(self, name.to_string());
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let suggested = self.suggested_save_path(name);
            let (folder, name) = save_dialog_start(&suggested);
            let ext = suggested_extension(&name).map(str::to_string);
            let mut dialog = craft_dialogs::FileDialog::save().file_name(name.as_str());
            if let Some(folder) = folder {
                dialog = dialog.directory(folder);
            }
            if let Some(ext) = &ext {
                dialog = dialog.filter(ext.to_ascii_uppercase(), &[ext.as_str()]);
            }
            let then: Then = Box::new(then);
            // Marian DesignCraft: a document's save offers its formats in a Format menu.
            let initial = ext.as_deref().and_then(|e| SAVE_FORMATS.iter().position(|(_, f)| f.eq_ignore_ascii_case(e)));
            let then = match (initial, self.save_panel_open.is_none(), self.services.save_panel.take()) {
                (Some(initial), true, Some(mut show)) => {
                    let lang = &self.ui.language;
                    let request = crate::services::SavePanelRequest {
                        directory: dialog.directory.clone(),
                        name: name.clone(),
                        label: crate::i18n::tr(lang, "Format:").to_string(),
                        formats: SAVE_FORMATS.iter().map(|(label, ext)| (crate::i18n::tr(lang, label).to_string(), (*ext).to_string())).collect(),
                        initial,
                    };
                    let shown = show(request);
                    self.services.save_panel = Some(show);
                    match shown {
                        Some(panel) => {
                            let key = AskKey {
                                request: craft_dialogs::Request::File(dialog),
                                doc: self.bound_doc(bound),
                                origin: std::panic::Location::caller(),
                            };
                            let dialog = self.ui.dialog.as_ref().map(|d| d.id.clone());
                            self.save_panel_open = Some(OpenSavePanel { panel, key, dialog, then });
                            return Ok(Value::Null);
                        }
                        None => then,
                    }
                }
                (_, _, show) => {
                    self.services.save_panel = show;
                    then
                }
            };
            self.ask_file(dialog, bound, Step::Save { ext, then });
            Ok(Value::Null)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bound, then);
            Err(NO_PICKER.into())
        }
    }

    /// `name` after the folder a save dialog starts in. Only the last part of a name goes after
    /// the folder: a title may hold a slash, and an empty name would make the folder itself the
    /// suggested file.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn suggested_save_path(&self, name: &str) -> String {
        use std::path::{Path, PathBuf};
        let folder = self
            .session
            .active()
            .and_then(|d| d.path.as_deref())
            .and_then(folder_of)
            .or_else(|| self.ui.last_save_folder.as_ref().map(PathBuf::from));
        match (folder, Path::new(name).file_name()) {
            (Some(f), Some(file)) => f.join(file).to_string_lossy().to_string(),
            _ => name.to_string(),
        }
    }

    /// Queues `dialog` unless the same code already asked for the same one for the same document
    /// and it is still showing or waiting: choosing File › Open again while its panel is up brings
    /// that panel to the front instead of showing a second one.
    #[cfg(not(target_arch = "wasm32"))]
    #[track_caller]
    fn ask_file(&mut self, dialog: craft_dialogs::FileDialog, bound: Bound, step: Step) {
        let key =
            AskKey { request: craft_dialogs::Request::File(dialog.clone()), doc: self.bound_doc(bound), origin: std::panic::Location::caller() };
        if self.asked.contains(&key) {
            self.file_dialogs.raise();
            return;
        }
        self.asked.push(key.clone());
        let dialog_open = self.ui.dialog.as_ref().map(|d| d.id.clone());
        self.file_dialogs.ask(dialog, Asked { key, dialog: dialog_open, step });
    }

    /// A dialog is showing or waiting to show, or its answer hasn't run yet.
    pub(crate) fn file_dialogs_pending(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return !self.asked.is_empty() || !self.held_answers.is_empty() || self.save_panel_open.is_some();
        #[cfg(target_arch = "wasm32")]
        false
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn bound_doc(&self, bound: Bound) -> Option<u64> {
        match bound {
            Bound::Document => self.session.active().map(|d| d.uid),
            Bound::App => None,
        }
    }

    /// Shows the next dialog asked for. The host calls it at the end of every frame with its
    /// window: on macOS Save and message boxes are sheets on it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_file_dialogs<W: raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle>(&mut self, parent: Option<&W>) {
        self.file_dialogs.show_pending(parent);
    }

    /// Runs the continuations of the dialogs that have answered, and of answers held until the
    /// egui dialog in their way has closed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn handle_file_dialog_answers(&mut self) {
        use craft_dialogs::{Answer, MessageResult};
        for held in std::mem::take(&mut self.held_answers) {
            self.continue_in(held);
        }
        self.poll_save_panel();
        for (asked, answer) in self.file_dialogs.take_answers() {
            let Asked { key, dialog, step } = asked;
            if let Some(i) = self.asked.iter().position(|k| *k == key) {
                self.asked.remove(i);
            }
            let doc = key.doc;
            match (step, answer) {
                (_, Answer::Unavailable(why)) => self.status_error(DIALOG_UNAVAILABLE, why),
                (Step::Open(then), Answer::Paths(paths)) => {
                    if let Some(path) = paths.into_iter().next() {
                        self.continue_in(Held { doc, dialog, then, path: path.to_string_lossy().to_string() });
                    }
                }
                (Step::OpenMany(then), Answer::Paths(paths)) => {
                    let paths: Vec<String> = paths.into_iter().map(|p| p.to_string_lossy().to_string()).collect();
                    if let Some(first) = paths.first().cloned() {
                        // Held as one answer: it waits for a dialog in its way and returns to its
                        // document as a single file's does.
                        let then: Then = Box::new(move |app, _| then(app, paths));
                        self.continue_in(Held { doc, dialog, then, path: first });
                    }
                }
                (Step::Save { ext, then }, Answer::Paths(paths)) => {
                    let Some(picked) = paths.into_iter().next() else { continue };
                    self.answer_save(key, dialog, picked, ext.as_deref(), then);
                }
                (Step::Replace { path, then }, Answer::Message(MessageResult::Yes)) => self.saved_to(Held { doc, dialog, then, path }),
                // Cancel, or No to replacing the file: nothing happens.
                _ => {}
            }
        }
    }

    /// A save dialog chose `picked`: save there, with `ext` added to a name typed without it, after
    /// the replace-file question when the added extension names a file that exists.
    #[cfg(not(target_arch = "wasm32"))]
    fn answer_save(&mut self, key: AskKey, dialog: Option<String>, picked: std::path::PathBuf, ext: Option<&str>, then: Then) {
        let path = picked_save_path(picked.clone(), ext);
        if path != picked && path.exists() {
            self.ask_replace(key, dialog, path, then);
        } else {
            let doc = key.doc;
            self.saved_to(Held { doc, dialog, then, path: path.to_string_lossy().to_string() });
        }
    }

    /// Marian DesignCraft: polls the Save panel with a Format menu while it shows (it renames the
    /// file when a format is picked), and runs its answer once it closes.
    #[cfg(not(target_arch = "wasm32"))]
    fn poll_save_panel(&mut self) {
        let Some(open) = self.save_panel_open.as_mut() else { return };
        let Some(answer) = open.panel.poll() else {
            if let Some(ctx) = self.dialog_wake.get() {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
            return;
        };
        let Some(OpenSavePanel { key, dialog, then, .. }) = self.save_panel_open.take() else { return };
        if let Some((picked, ext)) = answer {
            self.answer_save(key, dialog, picked, Some(&ext), then);
        }
    }

    /// The extension added to the name typed names another file than the one the dialog checked,
    /// so replacing an existing one asks again.
    #[cfg(not(target_arch = "wasm32"))]
    fn ask_replace(&mut self, key: AskKey, dialog: Option<String>, path: std::path::PathBuf, then: Then) {
        let lang = &self.ui.language;
        let file = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let message = craft_dialogs::Message {
            level: craft_dialogs::MessageLevel::Warning,
            title: crate::i18n::tr(lang, "Replace File?").to_string(),
            description: crate::i18n::tr(lang, "“{file}” already exists. Do you want to replace it?").replace("{file}", &file),
            buttons: craft_dialogs::MessageButtons::YesNo,
        };
        let key = AskKey { request: craft_dialogs::Request::Message(message.clone()), ..key };
        self.asked.push(key.clone());
        let path = path.to_string_lossy().to_string();
        self.file_dialogs.ask_message(message, Asked { key, dialog, step: Step::Replace { path, then } });
    }

    /// A save path chosen: its folder is where the next save dialog starts.
    #[cfg(not(target_arch = "wasm32"))]
    fn saved_to(&mut self, answer: Held) {
        if let Some(folder) = folder_of(&answer.path) {
            self.ui.last_save_folder = Some(folder.to_string_lossy().to_string());
        }
        self.continue_in(answer);
    }

    /// Runs the answer's continuation in the document the dialog was asked for, made active again
    /// if the user moved to another meanwhile; nothing runs once it has closed. While an egui
    /// dialog opened since the asking is up, the answer waits for it to close.
    #[cfg(not(target_arch = "wasm32"))]
    fn continue_in(&mut self, answer: Held) {
        if self.ui.dialog.as_ref().is_some_and(|d| Some(&d.id) != answer.dialog.as_ref()) {
            self.held_answers.push(answer);
            return;
        }
        let Held { doc, then, path, .. } = answer;
        if let Some(uid) = doc {
            let Some(index) = self.session.documents().iter().position(|d| d.uid == uid) else {
                self.status(crate::i18n::tr(&self.ui.language, "Cancelled: the document the dialog was for has closed"));
                return;
            };
            if self.session.active().map(|d| d.uid) != Some(uid)
                && let Err(e) = self.run("file.activate", json!({"index": index}))
            {
                self.status(e);
                return;
            }
        }
        // As for a UI command: a dialog that replaces Find releases its scope.
        let was_find = self.ui.dialog.as_ref().is_some_and(|d| d.id == "findChange");
        if let Err(e) = then(self, path) {
            self.status(e);
        }
        if was_find && self.ui.dialog.as_ref().is_none_or(|d| d.id != "findChange") {
            self.session.reset_find_scope();
        }
    }
}

/// `p` with `key` set to the chosen path: a command re-run with the answer to its dialog.
pub(crate) fn with_path(p: &Value, key: &str, path: String) -> Value {
    let mut q = if p.is_object() { p.clone() } else { json!({}) };
    q[key] = json!(path);
    q
}

#[cfg(not(target_arch = "wasm32"))]
fn folder_of(path: &str) -> Option<std::path::PathBuf> {
    std::path::Path::new(path).parent().filter(|f| !f.as_os_str().is_empty()).map(std::path::Path::to_path_buf)
}

/// One file-type row in an open dialog.
#[cfg(not(target_arch = "wasm32"))]
struct OpenFilter {
    name: &'static str,
    extensions: &'static [&'static str],
}

#[cfg(not(target_arch = "wasm32"))]
const GRAPHICS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "tif", "tiff", "bmp", "psd", "svg", "pdf", "ai", "eps"];

#[cfg(not(target_arch = "wasm32"))]
fn open_filters(purpose: &str) -> &'static [OpenFilter] {
    match purpose {
        "swatches" => &[OpenFilter { name: "Swatch Exchange (ASE)", extensions: &["ase"] }],
        "script" => &[OpenFilter { name: "Script", extensions: &["dcscript", "txt", "json"] }],
        "shortcuts" => &[OpenFilter { name: "Shortcut set (JSON, InDesign text)", extensions: &["json", "txt"] }],
        "icc" => &[OpenFilter { name: "ICC profile", extensions: &["icc", "icm"] }],
        "coverImage" => &[OpenFilter { name: "Cover image (PNG, JPEG)", extensions: &["png", "jpg", "jpeg"] }],
        "book" => &[OpenFilter { name: "Book", extensions: &["dcbook"] }],
        "xml" => &[OpenFilter { name: "XML", extensions: &["xml"] }],
        "dtd" => &[OpenFilter { name: "DTD", extensions: &["dtd"] }],
        "library" => &[OpenFilter { name: "Object Library", extensions: &["dclib"] }],
        "relink" => &[OpenFilter { name: "Graphics", extensions: GRAPHICS }],
        "dataMerge" => &[OpenFilter { name: "Data source (CSV, TSV, text, Excel)", extensions: &["csv", "tsv", "tab", "txt", "xlsx"] }],
        "place" => &[
            OpenFilter {
                name: "Graphics and text",
                extensions: &[
                    "png",
                    "jpg",
                    "jpeg",
                    "gif",
                    "webp",
                    "tif",
                    "tiff",
                    "bmp",
                    "psd",
                    "svg",
                    "pdf",
                    "ai",
                    "eps",
                    "txt",
                    "docx",
                    "rtf",
                    "md",
                    "xlsx",
                    "idml",
                    "designcraft",
                    "mp4",
                    "m4v",
                    "mov",
                    "webm",
                    "mp3",
                    "m4a",
                    "wav",
                    "ogg",
                ],
            },
            OpenFilter { name: "Graphics", extensions: GRAPHICS },
            OpenFilter { name: "Text (Word, RTF, plain, Excel)", extensions: &["docx", "rtf", "txt", "md", "xlsx"] },
            OpenFilter { name: "Video and sound", extensions: &["mp4", "m4v", "mov", "webm", "mp3", "m4a", "wav", "ogg"] },
        ],
        _ => &[
            OpenFilter { name: "DesignCraft, IDML or InDesign", extensions: &["designcraft", "idml", "indd", "indt"] },
            OpenFilter { name: "DesignCraft", extensions: &["designcraft"] },
            OpenFilter { name: "InDesign Markup (IDML)", extensions: &["idml"] },
            OpenFilter { name: "InDesign document or template (INDD, INDT)", extensions: &["indd", "indt"] },
            // Files saved without an extension; `file.open` tells the formats apart by content.
            OpenFilter { name: "All files", extensions: &[ALL_FILES] },
        ],
    }
}

/// The "All files" pattern. The macOS panel merges every filter into one list of allowed types,
/// which takes type identifiers as well as extensions: `public.data` admits any file.
#[cfg(not(target_arch = "wasm32"))]
const ALL_FILES: &str = if cfg!(target_os = "macos") { "public.data" } else { "*" };

/// The extension of the file name a save dialog suggests (`Brochure.designcraft`), if it has one.
/// The dialog filters on it, so the macOS and Windows dialogs add it to a name typed without it.
#[cfg(not(target_arch = "wasm32"))]
fn suggested_extension(name: &str) -> Option<&str> {
    std::path::Path::new(name).extension().and_then(std::ffi::OsStr::to_str).filter(|e| !e.is_empty() && !e.contains(char::is_whitespace))
}

/// The file a save dialog's answer writes: `picked` with the suggested extension added when it has
/// none (Linux dialogs don't add it). A document keeps a typed `.idml` or `.designcraft` (its
/// extension decides the format `file.save` writes) and otherwise gets the suggested one, so
/// "Issue 3.1" saves as "Issue 3.1.idml" with IDML chosen (Preferences › Save documents as).
#[cfg(not(target_arch = "wasm32"))]
fn picked_save_path(picked: std::path::PathBuf, ext: Option<&str>) -> std::path::PathBuf {
    let Some(ext) = ext else { return picked };
    if ext.eq_ignore_ascii_case("designcraft") || ext.eq_ignore_ascii_case("idml") {
        if picked.file_name().is_none() {
            return picked;
        }
        return crate::menus::run::with_save_extension(&picked.to_string_lossy(), ext).into();
    }
    if picked.extension().is_some() || picked.file_name().is_none() {
        return picked;
    }
    let mut s = picked.into_os_string();
    s.push(".");
    s.push(ext);
    s.into()
}

/// The folder a save dialog starts in and the name it suggests. A suggestion with a folder in
/// front (the document's, or the last one used) starts there while that folder still exists;
/// otherwise the system picks.
#[cfg(not(target_arch = "wasm32"))]
fn save_dialog_start(suggested: &str) -> (Option<std::path::PathBuf>, String) {
    let path = std::path::Path::new(suggested);
    let name = path.file_name().map_or_else(|| suggested.to_string(), |n| n.to_string_lossy().to_string());
    let folder = path.parent().filter(|f| !f.as_os_str().is_empty() && f.is_dir()).map(std::path::Path::to_path_buf);
    (folder, name)
}

#[cfg(test)]
pub(crate) mod testing {
    use craft_dialogs::{Answer, MessageResult, Request};

    use super::DesignApp;

    /// No window: dialogs answered by an override need none.
    pub(crate) struct NoWindow;

    impl raw_window_handle::HasWindowHandle for NoWindow {
        fn window_handle(&self) -> Result<raw_window_handle::WindowHandle<'_>, raw_window_handle::HandleError> {
            Err(raw_window_handle::HandleError::Unavailable)
        }
    }

    impl raw_window_handle::HasDisplayHandle for NoWindow {
        fn display_handle(&self) -> Result<raw_window_handle::DisplayHandle<'_>, raw_window_handle::HandleError> {
            Err(raw_window_handle::HandleError::Unavailable)
        }
    }

    /// Every file dialog answers `path` (`None`: Cancel); every message box answers Yes.
    pub(crate) fn answer_with(path: Option<String>) -> impl FnMut(&Request) -> Answer + 'static {
        move |request| match (request, &path) {
            (Request::Message(_), _) => Answer::Message(MessageResult::Yes),
            (Request::File(_), Some(path)) => Answer::Paths(vec![path.into()]),
            (Request::File(_), None) => Answer::Cancelled,
        }
    }

    impl DesignApp {
        /// From now on, `answer` answers every dialog instead of a native one.
        pub(crate) fn answer_dialogs(&mut self, answer: impl FnMut(&Request) -> Answer + 'static) {
            self.file_dialogs.set_override(Some(Box::new(answer)));
        }

        /// Shows the dialogs asked for (the override answers them) and runs their answers, until
        /// none is left: what the frames after the asking one do.
        pub(crate) fn settle_dialogs(&mut self) {
            for _ in 0..8 {
                self.show_file_dialogs(None::<&NoWindow>);
                self.handle_file_dialog_answers();
                if !self.file_dialogs.is_open() && self.file_dialogs.queued() == 0 {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::testing::answer_with;
    use super::{ALL_FILES, open_filters, picked_save_path, save_dialog_start, suggested_extension};

    #[test]
    fn relink_open_dialog_lists_graphics() {
        let exts: Vec<&str> = open_filters("relink").iter().flat_map(|filter| filter.extensions.iter().copied()).collect();
        for ext in ["png", "jpg", "tif", "psd", "svg", "pdf", "ai", "eps"] {
            assert!(exts.contains(&ext), "{ext} is missing from the relink dialog: {exts:?}");
        }
        assert!(!exts.contains(&"designcraft") && !exts.contains(&"idml"));
    }

    #[test]
    fn data_merge_open_dialog_lists_table_extensions() {
        let exts: Vec<&str> = open_filters("dataMerge").iter().flat_map(|filter| filter.extensions.iter().copied()).collect();
        for ext in ["csv", "tsv", "tab", "txt", "xlsx"] {
            assert!(exts.contains(&ext), "{ext} is missing from the dataMerge dialog: {exts:?}");
        }
        assert!(!exts.iter().any(|ext| *ext == "designcraft" || *ext == "idml"), "dataMerge must not fall through to the document filters: {exts:?}");
        let place = open_filters("place");
        assert!(place.len() > 1, "the place dialog keeps a filter for each kind of file");
        assert!(place.iter().any(|filter| filter.extensions.contains(&"png")));
        let documents = open_filters("");
        for ext in ["designcraft", "idml", "indd", "indt"] {
            assert!(documents.first().is_some_and(|filter| filter.extensions.contains(&ext)), "{ext} is missing from the first Open filter");
        }
        assert!(documents.last().is_some_and(|filter| filter.extensions == [ALL_FILES]), "files without an extension can be picked");
    }

    #[test]
    fn save_dialog_answers_get_the_suggested_extension() {
        let save = |picked: &str, name: &str| picked_save_path(PathBuf::from(picked), suggested_extension(name));
        assert_eq!(save("/d/Brochure", "Untitled.designcraft"), PathBuf::from("/d/Brochure.designcraft"));
        assert_eq!(save("/d/Brochure.idml", "Untitled.designcraft"), PathBuf::from("/d/Brochure.idml"), "a typed .idml is written as IDML");
        assert_eq!(save("/d/Brochure.designcraft", "Untitled.designcraft"), PathBuf::from("/d/Brochure.designcraft"));
        assert_eq!(save("/d/Brochure", "Untitled.pdf"), PathBuf::from("/d/Brochure.pdf"));
        assert_eq!(save("/d/Brochure.txt", "Untitled.rtf"), PathBuf::from("/d/Brochure.txt"), "another export format is kept");
        assert_eq!(save("/d/Package", "Untitled 1.2 Folder"), PathBuf::from("/d/Package"), "a folder has no extension");
    }

    /// #1653: the save dialog opens in the folder the suggestion names, unless it is gone.
    #[test]
    fn save_dialog_starts_in_the_suggested_folder_while_it_exists() {
        let folder = std::env::temp_dir();
        let suggested = folder.join("Brochure.pdf");
        assert_eq!(save_dialog_start(&suggested.to_string_lossy()), (Some(folder.clone()), "Brochure.pdf".to_string()));
        let gone = folder.join(format!("designcraft-gone-{}", std::process::id())).join("Brochure.pdf");
        assert_eq!(save_dialog_start(&gone.to_string_lossy()), (None, "Brochure.pdf".to_string()), "a folder deleted since: the system's own");
        assert_eq!(save_dialog_start("Untitled 1.2 Folder"), (None, "Untitled 1.2 Folder".to_string()), "a bare name: the system's own");
    }

    /// Place, Graphic Cell and Choose Image share the Place dialog, but each keeps its own
    /// request, as does Place asked for another document; Place asked again for the same one
    /// doesn't queue a second dialog.
    #[test]
    fn different_askers_and_documents_queue_their_own_dialogs() {
        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.answer_dialogs(answer_with(None));
        app.run("file.new", serde_json::json!({})).unwrap();
        app.run("app.placeDialog", serde_json::json!({})).unwrap();
        app.run("app.graphicCell", serde_json::json!({})).unwrap();
        assert_eq!(app.file_dialogs.queued(), 2);
        app.run("file.new", serde_json::json!({})).unwrap();
        app.run("app.placeDialog", serde_json::json!({})).unwrap();
        assert_eq!(app.file_dialogs.queued(), 3);
        app.run("app.placeDialog", serde_json::json!({})).unwrap();
        assert_eq!(app.file_dialogs.queued(), 3);
    }

    /// An answer that arrives while an egui dialog opened since is up (Preferences, an
    /// unsaved-changes question) waits for it to close instead of replacing it.
    #[test]
    fn an_answer_waits_for_a_dialog_opened_after_the_asking() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Held.designcraft");
        let mut source = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        source.run("file.new", serde_json::json!({})).unwrap();
        source.run("file.saveAs", serde_json::json!({"path": path.to_string_lossy()})).unwrap();

        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.answer_dialogs(answer_with(Some(path.to_string_lossy().to_string())));
        app.run("app.openDialog", serde_json::json!({})).unwrap();
        app.ui.dialog = Some(crate::dialogs::Dialog::new("preferences", serde_json::json!({})));
        app.settle_dialogs();
        assert!(app.session.documents().is_empty(), "the answer waits");
        assert_eq!(app.ui.dialog.as_ref().map(|d| d.id.as_str()), Some("preferences"));
        assert!(app.file_dialogs_pending(), "Quit still sees the answer coming");
        app.ui.dialog = None;
        app.handle_file_dialog_answers();
        assert_eq!(app.session.documents().len(), 1);
        assert!(!app.file_dialogs_pending());
    }

    /// File › Open without a path asks and returns at once; the document opens on a later frame,
    /// when the dialog's answer arrives. The frame never waits for the dialog.
    #[test]
    fn file_open_without_a_path_opens_the_chosen_document_when_the_dialog_answers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Chosen.designcraft");
        let mut source = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        source.run("file.new", serde_json::json!({})).unwrap();
        source.run("file.saveAs", serde_json::json!({"path": path.to_string_lossy()})).unwrap();

        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), crate::Services::default());
        app.answer_dialogs(answer_with(Some(path.to_string_lossy().to_string())));
        app.run("app.openDialog", serde_json::json!({})).unwrap();
        assert!(app.session.documents().is_empty(), "nothing opens before the dialog has answered");
        // Asking again while the dialog is up doesn't queue a second one.
        app.run("app.openDialog", serde_json::json!({})).unwrap();
        assert_eq!(app.file_dialogs.queued(), 1);
        app.settle_dialogs();
        assert_eq!(app.session.documents().len(), 1, "the chosen document opened once");
        assert_eq!(app.session.active().and_then(|d| d.path.clone()).map(PathBuf::from), Some(path));
    }

    /// Marian DesignCraft: a Save panel that answers with a name typed without an extension and
    /// IDML picked in its Format menu.
    struct PickedIdml(PathBuf);

    impl crate::services::SavePanel for PickedIdml {
        fn poll(&mut self) -> Option<Option<(PathBuf, String)>> {
            Some(Some((self.0.clone(), "idml".to_string())))
        }
    }

    /// Marian DesignCraft: Save As offers both document formats, starting with the one the
    /// preferences save as, and the format picked decides the file written.
    #[test]
    fn save_as_writes_the_format_picked_in_the_save_panel() {
        let dir = tempfile::tempdir().unwrap();
        let typed = dir.path().join("Brochure");
        let offered = std::rc::Rc::new(std::cell::Cell::new(usize::MAX));
        let (answer, seen) = (typed.clone(), offered.clone());
        let services = crate::Services {
            save_panel: Some(Box::new(move |req: crate::services::SavePanelRequest| {
                assert!(req.formats.iter().any(|(_, e)| e == "designcraft") && req.formats.iter().any(|(_, e)| e == "idml"));
                assert_eq!(req.formats.get(req.initial).map(|(_, e)| e.as_str()), Some("designcraft"));
                seen.set(req.formats.len());
                Some(Box::new(PickedIdml(answer.clone())) as Box<dyn crate::services::SavePanel>)
            })),
            ..Default::default()
        };
        let mut app = crate::DesignApp::new(designcraft_engine::Session::new(), services);
        app.run("file.new", serde_json::json!({})).unwrap();
        app.run("app.saveDialog", serde_json::json!({})).unwrap();
        assert!(offered.get() >= 2, "the Save panel with the formats showed");
        assert!(app.file_dialogs_pending());
        app.handle_file_dialog_answers();
        let written = dir.path().join("Brochure.idml");
        assert!(written.exists(), "the name took the picked format's extension");
        assert!(designcraft_engine::SaveFormat::of_path(&written.to_string_lossy()) == designcraft_engine::SaveFormat::Idml);
        assert!(std::fs::read(&written).unwrap().starts_with(b"PK"), "an IDML package, not a DesignCraft file");
        assert!(!app.file_dialogs_pending());
    }
}
