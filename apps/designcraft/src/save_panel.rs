//! Marian DesignCraft: the document Save panel with a Format menu (DesignCraft or IDML). The
//! save dialog the app otherwise shows lists no formats on macOS, so Save As could only write a
//! `.designcraft` file. Picking a format gives the name that format's extension; the save then
//! writes the format the extension names, as everywhere else in DesignCraft.
//!
//! Only safe AppKit calls: the menu has no action target (that needs `unsafe`, which this
//! workspace forbids), so the app polls the panel every frame while it shows instead.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use block2::RcBlock;
use designcraft_ui_egui::{SavePanel, SavePanelRequest};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2::rc::Retained;
use objc2_app_kit::{NSApplication, NSModalResponse, NSModalResponseOK, NSPopUpButton, NSSavePanel, NSTextField, NSView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSURL};

/// The answer the completion handler leaves: `None` until the panel closes.
type Slot = Rc<RefCell<Option<Option<PathBuf>>>>;

struct MacSavePanel {
    panel: Retained<NSSavePanel>,
    menu: Retained<NSPopUpButton>,
    extensions: Vec<String>,
    /// The menu item the name's extension follows.
    shown: isize,
    answer: Slot,
}

impl SavePanel for MacSavePanel {
    fn poll(&mut self) -> Option<Option<(PathBuf, String)>> {
        let picked = self.menu.indexOfSelectedItem();
        if picked != self.shown {
            self.shown = picked;
            if let Some(ext) = self.selected() {
                let name = self.panel.nameFieldStringValue().to_string();
                self.panel.setNameFieldStringValue(&NSString::from_str(&with_extension(&name, &self.extensions, &ext)));
            }
        }
        let answer = self.answer.borrow_mut().take()?;
        Some(answer.map(|path| (path, self.selected().unwrap_or_default())))
    }
}

impl MacSavePanel {
    /// The extension of the format selected in the menu.
    fn selected(&self) -> Option<String> {
        usize::try_from(self.shown).ok().and_then(|i| self.extensions.get(i)).cloned()
    }
}

/// `name` with `ext`: one of the formats' extensions is replaced, anything else gets `ext` added
/// ("Issue 3.1" is a name with a dot in it).
fn with_extension(name: &str, extensions: &[String], ext: &str) -> String {
    let path = Path::new(name);
    let known = path.extension().and_then(|e| e.to_str()).is_some_and(|e| extensions.iter().any(|f| f.eq_ignore_ascii_case(e)));
    match path.file_stem().and_then(|s| s.to_str()) {
        Some(stem) if known => format!("{stem}.{ext}"),
        _ if name.trim().is_empty() => format!("Untitled.{ext}"),
        _ => format!("{name}.{ext}"),
    }
}

/// Shows the Save panel as a sheet on the app's window and returns at once. `None` off the main
/// thread or before the app runs, where AppKit panels can't be shown.
pub fn show(req: SavePanelRequest) -> Option<Box<dyn SavePanel>> {
    let mtm = MainThreadMarker::new()?;
    let app = NSApplication::sharedApplication(mtm);
    if !app.isRunning() {
        return None;
    }
    let panel = NSSavePanel::savePanel(mtm);
    panel.setCanCreateDirectories(true);
    panel.setExtensionHidden(false);
    // The typed extension stays; the menu or the app's save decides it.
    panel.setAllowsOtherFileTypes(true);
    if let Some(dir) = &req.directory {
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&dir.to_string_lossy()), true);
        panel.setDirectoryURL(Some(&url));
    }
    panel.setNameFieldStringValue(&NSString::from_str(&req.name));

    let view = NSView::initWithFrame(NSView::alloc(mtm), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(380.0, 44.0)));
    let label = NSTextField::labelWithString(&NSString::from_str(&req.label), mtm);
    label.setFrame(NSRect::new(NSPoint::new(20.0, 14.0), NSSize::new(70.0, 17.0)));
    let menu = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), NSRect::new(NSPoint::new(94.0, 8.0), NSSize::new(266.0, 26.0)), false);
    for (name, _) in &req.formats {
        menu.addItemWithTitle(&NSString::from_str(name));
    }
    let shown = isize::try_from(req.initial.min(req.formats.len().saturating_sub(1))).unwrap_or(0);
    menu.selectItemAtIndex(shown);
    view.addSubview(&label);
    view.addSubview(&menu);
    panel.setAccessoryView(Some(&view));

    let answer: Slot = Rc::new(RefCell::new(None));
    let slot = answer.clone();
    let answered = panel.clone();
    let handler = RcBlock::new(move |response: NSModalResponse| {
        let path = (response == NSModalResponseOK).then(|| answered.URL()).flatten().and_then(|url| url.path()).map(|p| PathBuf::from(p.to_string()));
        *slot.borrow_mut() = Some(path);
    });
    match app.keyWindow().or_else(|| app.mainWindow()) {
        Some(window) => panel.beginSheetModalForWindow_completionHandler(&window, &handler),
        None => panel.beginWithCompletionHandler(&handler),
    }
    let extensions = req.formats.into_iter().map(|(_, ext)| ext).collect();
    Some(Box::new(MacSavePanel { panel, menu, extensions, shown, answer }))
}

#[cfg(test)]
mod tests {
    use super::with_extension;

    #[test]
    fn a_picked_format_replaces_the_other_formats_extension_or_adds_its_own() {
        let formats = ["designcraft".to_string(), "idml".to_string()];
        assert_eq!(with_extension("Issue.designcraft", &formats, "idml"), "Issue.idml");
        assert_eq!(with_extension("Issue.IDML", &formats, "designcraft"), "Issue.designcraft");
        assert_eq!(with_extension("Issue 3.1", &formats, "idml"), "Issue 3.1.idml");
        assert_eq!(with_extension("", &formats, "idml"), "Untitled.idml");
    }
}
