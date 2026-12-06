//! Marian DesignCraft: print files stay in Adobe RGB (1998). A 16-bit Adobe RGB TIFF of colour
//! squares, placed, saved, opened again and exported as a TIFF, keeps every square's values
//! exactly, the ones outside sRGB (48/255/0) included.
//!
//! Its own test binary (not `tests/it`): it sets the process-wide colour settings, which the
//! other tests draw with.
//!
//! `MARIAN_SQUARES_TIF=/path/to/file.tif` runs the same check on a real file instead.

use std::collections::HashMap;
use std::io::Cursor;

use designcraft_engine::Session;
use serde_json::json;

const COLS: u32 = 6;
const ROWS: u32 = 12;
const SIDE: u32 = 200;
const PPI: f64 = 400.0;

/// 72 colours: Adobe RGB's corners (outside sRGB) and a spread between.
fn colours() -> Vec<[u8; 3]> {
    let mut v = vec![[48, 255, 0], [0, 255, 0], [255, 0, 0], [0, 0, 255], [0, 255, 255], [255, 0, 255], [255, 255, 0], [0, 0, 0], [255, 255, 255]];
    let steps = [0u8, 60, 140, 220];
    'outer: for r in steps {
        for g in steps {
            for b in steps {
                if v.len() == (COLS * ROWS) as usize {
                    break 'outer;
                }
                let c = [r.wrapping_add(7), g.wrapping_add(3), b.wrapping_add(11)];
                if !v.contains(&c) {
                    v.push(c);
                }
            }
        }
    }
    v
}

/// The squares as a 16-bit Adobe RGB (1998) TIFF with its profile, 400 ppi.
fn squares_tiff() -> Vec<u8> {
    use tiff::encoder::{TiffEncoder, colortype::RGB16};
    let (w, h) = (COLS * SIDE, ROWS * SIDE);
    let cs = colours();
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let c = cs[((y / SIDE) * COLS + x / SIDE) as usize];
            px.extend(c.map(|v| u16::from(v) * 257));
        }
    }
    let icc = designcraft_images::export::adobe_rgb_icc();
    let mut out = Cursor::new(Vec::new());
    {
        let mut enc = TiffEncoder::new(&mut out).unwrap();
        let mut img = enc.new_image::<RGB16>(w, h).unwrap();
        img.resolution(tiff::tags::ResolutionUnit::Inch, tiff::encoder::Rational { n: PPI as u32, d: 1 });
        img.encoder().write_tag(tiff::tags::Tag::IccProfile, icc.as_slice()).unwrap();
        img.write_data(&px).unwrap();
    }
    out.into_inner()
}

/// 8-bit RGB of each colour that covers at least a hundredth of the image, with its pixel count.
fn flat_colours(tiff: &[u8]) -> (u32, u32, HashMap<[u8; 3], u32>) {
    let img = image::load_from_memory_with_format(tiff, image::ImageFormat::Tiff).unwrap();
    let (w, h) = (img.width(), img.height());
    // 16-bit samples to 8: v / 257, as a press workflow reads them.
    let rgb: Vec<[u8; 3]> = match img {
        image::DynamicImage::ImageRgb16(i) => i.pixels().map(|p| p.0.map(|v| ((u32::from(v) + 128) / 257) as u8)).collect(),
        other => other.to_rgb8().pixels().map(|p| p.0).collect(),
    };
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    for p in rgb {
        *counts.entry(p).or_default() += 1;
    }
    let floor = w * h / 400;
    counts.retain(|_, n| *n >= floor);
    (w, h, counts)
}

#[test]
fn adobe_rgb_squares_keep_their_values_through_save_and_tiff_export() {
    let (source, name) = match std::env::var_os("MARIAN_SQUARES_TIF") {
        Some(p) => (std::fs::read(&p).unwrap(), std::path::Path::new(&p).file_name().unwrap().to_string_lossy().into_owned()),
        None => (squares_tiff(), "squares.tif".to_string()),
    };
    let (w, h, want) = flat_colours(&source);
    assert!(want.len() >= 2, "the source has flat colours to compare");

    let mut s = Session::new();
    s.execute("color.settings", &json!({"rgb": designcraft_color::cms::ADOBE_RGB})).unwrap();
    let (pw, ph) = (f64::from(w) * 72.0 / PPI, f64::from(h) * 72.0 / PPI);
    s.execute("file.new", &json!({"width": pw, "height": ph, "pages": 1, "margins": 0, "facingPages": false})).unwrap();
    let placed = s
        .execute("file.place", &json!({"base64": designcraft_engine::cmd::base64_encode(&source), "name": name, "x": 0, "y": 0, "width": pw}))
        .unwrap();
    let warnings = placed["warnings"].as_array().map(Vec::len).unwrap_or(0);
    assert_eq!(warnings, 0, "an Adobe RGB picture in an Adobe RGB document brings no warning: {placed}");

    let dir = std::env::temp_dir().join(format!("designcraft-adobe-rgb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let saved = dir.join("squares.designcraft");
    s.execute("file.saveAs", &json!({"path": saved.to_string_lossy()})).unwrap();
    s.execute("file.close", &json!({"force": true})).unwrap();
    s.execute("file.open", &json!({"path": saved.to_string_lossy()})).unwrap();

    let r = s.execute("file.exportImage", &json!({"format": "tiff", "compression": "none", "ppi": PPI, "profile": "adobeRGB"})).unwrap();
    assert_eq!(r["warnings"].as_array().map_or(0, Vec::len), 0, "nothing converted: {r}");
    let exported = designcraft_engine::cmd::base64_decode(r["base64"].as_str().unwrap());
    let _ = std::fs::remove_dir_all(&dir);
    assert!(exported.windows(16).any(|win| win == b"Adobe RGB (1998)"), "tagged Adobe RGB (1998)");
    let (ew, eh, got) = flat_colours(&exported);
    assert_eq!((ew, eh), (w, h), "same pixel size at the same resolution");
    let missing: Vec<_> = want.keys().filter(|c| !got.contains_key(*c)).collect();
    assert!(missing.is_empty(), "{} of {} square colours changed, e.g. {:?}; exported colours: {:?}", missing.len(), want.len(), missing.first(), got.keys().take(8).collect::<Vec<_>>());
    for (c, n) in &want {
        let m = got[c];
        assert!(m.abs_diff(*n) * 50 <= *n, "{c:?}: {n} pixels in the source, {m} exported");
    }

    // A PDF of the page gives the picture the Adobe RGB profile, not sRGB's.
    let pdf = s.execute("file.exportPdf", &json!({})).unwrap();
    let pdf = designcraft_engine::cmd::base64_decode(pdf["base64"].as_str().unwrap());
    let parsed = hayro_syntax::Pdf::new(pdf).expect("a valid PDF");
    let adobe = parsed.objects().into_iter().any(|o| match o {
        hayro_syntax::object::Object::Stream(st) => st.decoded().is_ok_and(|d| d.windows(16).any(|win| win == b"Adobe RGB (1998)")),
        _ => false,
    });
    assert!(adobe, "the PDF's picture is tagged Adobe RGB (1998)");
}

/// The fills of the paths `edit.pasteSvg` made from `svg`, as 8-bit RGB, and its warnings.
fn pasted_fills(svg: &str) -> (Vec<[u8; 3]>, Vec<String>) {
    let mut s = Session::new();
    s.execute("color.settings", &json!({"rgb": designcraft_color::cms::ADOBE_RGB})).unwrap();
    s.execute("file.new", &json!({})).unwrap();
    let r = s.execute("edit.pasteSvg", &json!({"svg": svg})).unwrap();
    let d = &s.doc().unwrap().doc;
    let fills = r["ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| {
            let it = d.item(designcraft_doc::ItemId(id.as_u64().unwrap())).unwrap();
            let c = d.swatch(&it.fill.swatch).unwrap();
            // The numbers stored, not as shown on screen.
            let designcraft_color::swatch::SwatchValue::Color { color: designcraft_color::Color::Rgb { r, g, b }, .. } = &c.value else { panic!("an RGB colour") };
            [*r, *g, *b].map(|v| (v * 255.0).round() as u8)
        })
        .collect();
    let warnings = r["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap().to_string()).collect();
    (fills, warnings)
}

/// VectorCraft's clipboard SVG: sRGB for other apps, the Adobe RGB numbers beside them.
/// DesignCraft pastes those numbers unchanged; SVG without them is sRGB, converted and said so.
#[test]
fn pasted_vectorcraft_art_keeps_its_adobe_rgb_numbers() {
    let vc = r##"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="36" data-vc-rgb="Adobe RGB (1998)"><g data-vc-kind="layer">
        <path d="M0 0 H36 V36 H0 Z" fill="#00ff00" data-vc-fill="#30ff00"/>
        <path d="M36 0 H72 V36 H36 Z" fill="#e512ae" data-vc-fill="#c419a9"/></g></svg>"##;
    let (fills, warnings) = pasted_fills(vc);
    assert_eq!(fills, [[48, 255, 0], [196, 25, 169]]);
    assert!(warnings.iter().all(|w| !w.contains("sRGB")), "{warnings:?}");

    let other = r##"<svg xmlns="http://www.w3.org/2000/svg" width="36" height="36"><path d="M0 0 H36 V36 H0 Z" fill="#00ff00"/></svg>"##;
    let (fills, warnings) = pasted_fills(other);
    assert!(fills[0][0] > 100 && fills[0][1] > 200, "sRGB green is inside Adobe RGB's: {fills:?}");
    assert!(warnings.iter().any(|w| w.contains("sRGB")), "{warnings:?}");
}
