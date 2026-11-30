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
