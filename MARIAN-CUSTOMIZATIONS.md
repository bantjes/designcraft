# Marian DesignCraft: customizations

What this fork (`bantjes/designcraft`, branch `emma-custom`) changes from community DesignCraft
(`storytold/designcraft`), so it can be rebuilt on a fresh upstream if ever needed.

- **Forked from:** upstream `main` of 28 Oct 2026 (`32119f34e`). Community updates brought in
  since: v0.21.0 (14 Nov 2026) and v0.22.0 (29 Nov 2026, up to `336b66837`).
- **Rust:** pinned in `rust-toolchain.toml` (1.100.0).
- **Build:** `cargo xtask bundle` makes `dist/Marian DesignCraft.app`.
- **Install:** quit the app, then copy the build over `/Applications/Marian DesignCraft.app` with
  `ditto`.
- **Bundle ID:** `ai.storyteller.designcraft.marian`.
- **Settings:** `~/Library/Application Support/Marian DesignCraft/`.

Defaults that differ from upstream are set by one-time set-ups on saved preferences (`marian_setup`
in `crates/ui-egui/src/prefs.rs`, `Prefs::marian_upgrade` in `crates/engine/src/lib.rs`, called from
`apps/designcraft/src/main.rs`), and the Closet's starting sort is only on in the app
(`closet::sorted()`), so the libraries' own tests keep upstream's defaults. Read those first when
porting.

## Removed (the first changes, 28 Oct 2026)
- No network: the AI assistant connector (MCP server), the `--control` remote-control port, the
  command-line/Terminal app, the update checker (and the `craft-update` library), and the
  Help/About/start-screen links.

## Identity and look
- Its own name, settings folder and recovery folder; the first start copies DesignCraft's settings
  (not its logs or recovery files).
- App icon: a cream pilcrow on dark red (`packaging/marian/icon.py`).
- Marian Red theme by default: main red 125,22,22 (frame, document tabs, toolbar), darker red
  106,20,20 (strips above the panels), rose-grey panels and menus (191,181,181) with dark lettering,
  selected rows 156,52,52 with white text, green current tool.
- Frame edges hidden by default.
- Opens in the Typography workspace, with the Character and Paragraph controls in one Control bar.

## Tools, Closet and panels
- Window › Closet…: tools, panels, menu items and submenus put away in the Closet or the Basement
  and restored with one click; starts with Emma's sort. Panelled-door icons (brown Closet, black
  Basement) and a Closet door on the Tools panel.
- Tools panel: Selection (black) and Direct Selection (white) share one button.
- Eyedropper: a drawn pointer; with nothing selected it loads from the first click and applies to
  each click after.
- Fill/Stroke proxy: a double-click on the Fill box opens the fill's picker, not the stroke's.
- Up/down arrows on every number field, stepping to round numbers.
- Pages panel in its own narrow column on the left (drags down to 24 pt). Shift-click chooses a
  range of pages, Command-click adds or removes one; Delete and dragging act on all the chosen
  pages (one undo step). `layout.pages.move` takes `{pages: [...], to}`.
- The icon strip is the outer column at the right window edge, so a panel opened from it covers
  the Layers column, not the page. The type panels (Character, Paragraph, Optical Margin, Glyphs,
  Typography, the styles) start in the strip.
- Story panel renamed Optical Margin; new Optical Margin, Glyphs and Pathfinder icons.
- Layers: documents open with layers closed; the footer count hides in a narrow column so Create
  New Layer and Delete Layer stay visible.

## Type and fonts
- New text starts in Surveyor Text Book, 11 pt on 14 pt leading.
- Font styles list each roman, then its italic.
- Font menu: the system's Noto families fold into one "Noto" row; searching still finds them.
- Font lists follow fonts switched on and off live (Marian Fonts, Font Book): a background watch of
  CoreText, then `font.reload`.
- Glyphs panel follows the font at the cursor.
- Cmd-Shift-K toggles All Caps. Cmd-\ inserts Indent to Here.
- Selected text with mixed size, leading, tracking, kerning, baseline shift or scale shows that
  field blank.
- Fix: another face's legacy "Regular" no longer stands in for a family's missing Regular.

## Units and new documents
- Preferences › Units & Increments: Page (ruler) units and a separate Text unit for paragraph
  indents and spacing (`textUnits`). Marian defaults: inches for the page, points for text.
- New documents start with single pages, not facing pages.

## Files, export and clipboard
- File › Export Page as TIFF or JPEG… (`file.exportImage`): TIFF first and by default, 72/300/400
  ppi presets, JPEG compression, sRGB or Adobe RGB (1998) with the profile embedded, rich black,
  bleed.
- Cmd-E opens the Export window.
- File › Export IDML is out of the Closet.
- Save, Save As and Save a Copy show a Save panel with a Format menu (DesignCraft or IDML) on macOS
  (`apps/designcraft/src/save_panel.rs`, `Services::save_panel`).
- Paste goes onto the current layer and refuses a locked or hidden layer (objects, text, SVG and
  pictures).
- Clipboard (macOS): SVG another app puts on the pasteboard (`public.svg-image`) pastes as editable
  paths, even beside a picture or plain text; copied objects go out as PDF for other apps, while
  Paste here still pastes the objects themselves. VectorCraft's layer wrapper
  (`data-vc-kind="layer"`) is unwrapped, its groups and outlined type stay whole.
- Direct Selection reaches objects and points inside groups; the Type tool turns a click inside an
  unfilled closed shape (also inside a group) into a text frame.
- Paste (copied objects, text from other apps, pictures, SVG) lands in the centre of the view.

## Colour: print files stay in Adobe RGB (1998) (set-up 6, 6 Dec 2026)
- The RGB working space is Adobe RGB (1998) (`MARIAN_SETUP` 6 sets it, keeping the CMYK space);
  Export Page as TIFF/JPEG defaults to Adobe RGB.
- Pages are drawn in the working space, not display sRGB: an Adobe RGB picture keeps its values
  exactly, and an export to Adobe RGB writes them unconverted (no sRGB step, no clipping). The
  screen alone converts, as pixels become textures (`ui-egui/src/screen_colour.rs`,
  `Cms::screen_lut`).
- Nothing is converted silently: placing or pasting a file whose colour isn't the working space
  says what happens (`designcraft_images::colour::incoming_note`, the `warnings` of `file.place`,
  `place.load`, `edit.pasteImage`, `edit.pasteSvg`): an untagged picture keeps its values as Adobe
  RGB; another profile, CMYK, PDF pages (drawn in sRGB) and SVG files are converted, and named.
- A placed PDF keeps its colours exactly in PDF export (it goes in as it is); on screen and in
  TIFF/JPEG exports it is drawn through sRGB (the shared PDF renderer), and the warning says so.
- Pasted art from VectorCraft keeps its Adobe RGB numbers: VectorCraft's clipboard SVG names its
  profile (`data-vc-rgb`) and carries each colour's own numbers (`data-vc-fill`, `data-vc-stroke`,
  `data-vc-stop-color`) beside the sRGB ones other apps read. Other SVG is sRGB and is converted,
  with a warning.
- Test: `cargo test -p designcraft-engine --test adobe_rgb_round_trip` (place, save, reopen, export
  TIFF; every colour square unchanged). `MARIAN_SQUARES_TIF=<file>` runs it on a real file.
- Exports embed the Mac's own "Adobe RGB (1998)" profile (/System/Library/ColorSync/Profiles),
  so print shops see the name they expect; elsewhere the built-in compatible one.
- PDF export: pictures carry the Adobe RGB (1998) profile (ICCBased), in every PDF, not only PDF/X.
  Not yet: vector fills and strokes are still written as untagged DeviceRGB (their values are
  unchanged, but no profile says they are Adobe RGB), and there is no RGB output intent.

## Layers and styles
- New Layer goes above the layer being worked on. Duplicate Layer has its own button beside New
  Layer (the copy goes above).
- Scale fields in the Control bar are linked (constrain proportions) by default.
- Direct Selection: pressing on an edge of a frame or path selects both its end points, so a drag
  moves the whole edge.
- Paragraph Styles: drag a style to reorder it (or right-click › Move Up / Move Down,
  `style.reorder`); right-click › Redefine "X" from Selection gives any style the selected text's
  formatting; the bin deletes the style the text is in, or one dropped on it.
