use super::{Image, COTE_MAX};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageFormat, ImageReader, RgbaImage};
use std::io::Cursor;

const PIXELS_MAX: u64 = 16_384 * 16_384;
const MEMOIRE_MAX: u64 = 1024 * 1024 * 1024;

type Reconnue = (&'static str, &'static str, (u32, u32));

pub(super) fn reconnaitre(octets: &[u8]) -> Option<Reconnue> {
    let (mime, nom) = match lecteur(octets)?.format()? {
        ImageFormat::Png => ("image/png", "PNG"),
        ImageFormat::Jpeg => ("image/jpeg", "JPEG"),
        _ => return None,
    };
    Some((mime, nom, lecteur(octets)?.into_dimensions().ok()?))
}

fn lecteur(octets: &[u8]) -> Option<ImageReader<Cursor<&[u8]>>> {
    ImageReader::new(Cursor::new(octets))
        .with_guessed_format()
        .ok()
}

pub(super) fn decoder_tout(octets: &[u8]) -> Option<DynamicImage> {
    let mut complet = lecteur(octets)?;
    let mut limites = image::Limits::default();
    limites.max_alloc = Some(MEMOIRE_MAX);
    complet.limits(limites);
    complet.decode().ok()
}

pub(super) fn decoder_image(octets: Vec<u8>) -> Option<Image> {
    let (mime, format, (largeur, hauteur)) = reconnaitre(&octets)?;
    if u64::from(largeur) * u64::from(hauteur) > PIXELS_MAX {
        return None;
    }
    let image = decoder_tout(&octets)?;
    if largeur.max(hauteur) <= COTE_MAX {
        return Some(Image {
            octets,
            mime,
            largeur,
            hauteur,
            format: format.to_owned(),
        });
    }
    let reduite = image.thumbnail(COTE_MAX, COTE_MAX).into_rgba8();
    Some(Image {
        octets: en_png(&reduite)?,
        mime: "image/png",
        largeur,
        hauteur,
        format: format.to_owned(),
    })
}

pub(crate) fn en_png(image: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            image.as_raw(),
            image.width(),
            image.height(),
            ExtendedColorType::Rgba8,
        )
        .ok()?;
    Some(png)
}
