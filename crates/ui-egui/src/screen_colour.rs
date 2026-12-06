//! Marian DesignCraft: pages are drawn in the RGB working space (Adobe RGB (1998) for print
//! files), so exports get their colour values unconverted. The screen shows sRGB: a page's pixels
//! are converted as they become a texture, and only there. The canvas keeps its own copy of the
//! drawn pixels in the working space, for the eyedropper.

use std::borrow::Cow;

/// Premultiplied RGBA8 pixels in the working space, as the screen shows them (sRGB). Unchanged
/// while the working space is sRGB.
pub fn to_screen(px: &[u8]) -> Cow<'_, [u8]> {
    let Some(lut) = designcraft_color::cms::active().screen_lut() else { return Cow::Borrowed(px) };
    let mut out = px.to_vec();
    convert(&mut out, &lut);
    Cow::Owned(out)
}

/// [`to_screen`] in place.
pub fn to_screen_in_place(px: &mut [u8]) {
    if let Some(lut) = designcraft_color::cms::active().screen_lut() {
        convert(px, &lut);
    }
}

fn convert(px: &mut [u8], lut: &designcraft_color::cms::ProofLut) {
    lut.apply_premul_rgba8(px);
}

#[cfg(test)]
mod tests {
    use designcraft_color::cms::{ADOBE_RGB, Cms, ColorSettings};

    /// Adobe RGB's pure green is outside sRGB: shown, it is sRGB's own green; a grey stays grey,
    /// and an sRGB working space needs no table.
    #[test]
    fn the_screen_shows_working_rgb_as_srgb() {
        assert!(Cms::new(&ColorSettings::default()).unwrap().screen_lut().is_none());
        let lut = Cms::new(&ColorSettings { rgb: ADOBE_RGB.into(), ..Default::default() }).unwrap().screen_lut().unwrap();
        let mut px = [0u8, 255, 0, 255, 128, 128, 128, 255, 0, 128, 0, 128];
        super::convert(&mut px, &lut);
        assert!(px[0] < 10 && px[1] > 245 && px[2] < 70, "Adobe green on screen: {px:?}");
        assert!(px[4].abs_diff(128) < 12 && px[4] == px[5] && px[5] == px[6], "grey stays grey: {px:?}");
        assert!(px[9] <= 128 && px[11] == 128, "premultiplied stays premultiplied: {px:?}");
    }
}
