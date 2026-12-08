//! The built-in body's skin images (spec 51): MakeHuman's (CC0,
//! `assets/avatars/skins`, written by `cargo xtask fetch-makehuman`),
//! recoloured to a skin tone, and its eyes' image.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use r3d_core::{Skin, Texture};

const AFRICAN_FEMALE: &[u8] = include_bytes!("../../../assets/avatars/skins/african-female.jpg");
const AFRICAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/african-male.jpg");
const ASIAN_FEMALE: &[u8] = include_bytes!("../../../assets/avatars/skins/asian-female.jpg");
const ASIAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/asian-male.jpg");
const CAUCASIAN_FEMALE: &[u8] =
    include_bytes!("../../../assets/avatars/skins/caucasian-female.jpg");
const CAUCASIAN_MALE: &[u8] = include_bytes!("../../../assets/avatars/skins/caucasian-male.jpg");
const EYE: &[u8] = include_bytes!("../../../assets/avatars/skins/eye.jpg");

/// An image with a key that changes with its pixels.
pub type Keyed = (u64, Arc<Texture>);

/// The recoloured skin images made so far, by tone and sex.
type Made = Mutex<HashMap<(Skin, bool), Arc<Texture>>>;

/// The skin image for a tone (none for the dress form), decoded and
/// recoloured once: the image nearest the tone (a man's for a
/// `masculine` adult), each pixel scaled in linear light by the tone
/// over the image's median colour, so lips, blush and shading keep
/// their contrast.
pub fn skin_image(skin: Skin, masculine: bool) -> Option<Keyed> {
    static CACHE: OnceLock<Made> = OnceLock::new();
    let rgb = skin.rgb()?;
    let key = 0x5c1d_0000_0000_0000 ^ (u64::from(rgb) << 1) ^ u64::from(masculine);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(t) = cache.lock().ok()?.get(&(skin, masculine)) {
        return Some((key, t.clone()));
    }
    let bytes = match (skin, masculine) {
        (Skin::VeryLight | Skin::Light, false) => CAUCASIAN_FEMALE,
        (Skin::VeryLight | Skin::Light, true) => CAUCASIAN_MALE,
        (Skin::Medium | Skin::Tan, false) => ASIAN_FEMALE,
        (Skin::Medium | Skin::Tan, true) => ASIAN_MALE,
        (_, false) => AFRICAN_FEMALE,
        (_, true) => AFRICAN_MALE,
    };
    let mut texture = decode(bytes)?;
    recolour(&mut texture, rgb);
    let texture = Arc::new(texture);
    cache
        .lock()
        .ok()?
        .insert((skin, masculine), texture.clone());
    Some((key, texture))
}

/// The eyes' image (brown irises).
pub fn eye_image() -> Option<Keyed> {
    static IMAGE: OnceLock<Option<Arc<Texture>>> = OnceLock::new();
    IMAGE
        .get_or_init(|| decode(EYE).map(Arc::new))
        .clone()
        .map(|t| (0xe7e0_0000_0000_0001, t))
}

/// One of our own JPEG files, as RGBA.
fn decode(bytes: &[u8]) -> Option<Texture> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(bytes, options);
    let rgba = decoder.decode().ok()?;
    let info = decoder.info()?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    (rgba.len() == width as usize * height as usize * 4).then_some(Texture {
        width,
        height,
        rgba,
    })
}

/// Scales every pixel so the image's median colour becomes `rgb`.
fn recolour(texture: &mut Texture, rgb: u32) {
    let to_linear = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let to_srgb = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    };
    let target = [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    let mut lut = [[0u8; 256]; 3];
    for (c, lut) in lut.iter_mut().enumerate() {
        let mut histogram = [0usize; 256];
        for px in texture.rgba.as_chunks::<4>().0 {
            histogram[px[c] as usize] += 1;
        }
        let half = texture.rgba.len() / 8;
        let mut seen = 0;
        let median = histogram
            .iter()
            .position(|n| {
                seen += n;
                seen > half
            })
            .unwrap_or(128) as u8;
        let scale = to_linear(target[c]) / to_linear(median).max(1e-4);
        for (v, out) in lut.iter_mut().enumerate() {
            *out = to_srgb(to_linear(v as u8) * scale);
        }
    }
    for px in texture.rgba.as_chunks_mut::<4>().0 {
        for c in 0..3 {
            px[c] = lut[c][px[c] as usize];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tone_has_an_image_of_its_colour() {
        assert!(skin_image(Skin::Mannequin, false).is_none());
        for skin in Skin::ALL.into_iter().skip(1) {
            for masculine in [false, true] {
                let (_, t) = skin_image(skin, masculine).unwrap();
                assert_eq!((t.width, t.height), (1024, 1024));
                // The median pixel is the tone, within rounding.
                let rgb = skin.rgb().unwrap();
                let mut reds: Vec<u8> = t.rgba.as_chunks::<4>().0.iter().map(|p| p[0]).collect();
                reds.sort_unstable();
                let red = i32::from(reds[reds.len() / 2]);
                assert!((red - (rgb >> 16) as i32).abs() <= 3, "{skin:?}: red {red}");
            }
        }
        assert!(eye_image().is_some());
    }
}
