use super::images::{decoder_tout, reconnaitre};
use super::{genre, lire, vtf, Lieu};
use crate::garde;
use crate::gma::Gma;
use crate::types::GenreApercu;
use image::{imageops, RgbaImage};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

const VIGNETTE_PIXELS_MAX: u64 = 8_192 * 4_096;
const VIGNETTE_OCTETS_MAX: u64 = 64 * 1024 * 1024;

// ─── Petite image ────────────────────────────────────────────────────────────────────────────────

pub(crate) fn vignette(chemin: &str, lieu: Lieu, cote: u32) -> Option<RgbaImage> {
    if genre(chemin) != GenreApercu::Image {
        return None;
    }
    let image = if chemin.ends_with(".vtf") {
        let mut morceaux = Morceaux::ouvrir(chemin, lieu)?;
        let entete = morceaux.lire(0, vtf::ENTETE)?;
        let alpha = chemin.contains("materials/vgui/");
        let max = VIGNETTE_OCTETS_MAX as usize;
        garde::essayer(|| {
            vtf::petite(&entete, cote, alpha, max, |position, octets| {
                morceaux.lire(position, octets)
            })
        })?
    } else {
        let octets = lire(chemin, lieu, VIGNETTE_OCTETS_MAX).ok()?;
        garde::essayer(|| {
            let (_, _, (largeur, hauteur)) = reconnaitre(&octets)?;
            if u64::from(largeur) * u64::from(hauteur) > VIGNETTE_PIXELS_MAX {
                return None;
            }
            Some(decoder_tout(&octets)?.into_rgba8())
        })?
    };
    Some(au_carre(&image, cote))
}

fn au_carre(image: &RgbaImage, cote: u32) -> RgbaImage {
    let (l, h) = image.dimensions();
    let petit = l.min(h);
    let milieu = imageops::crop_imm(image, (l - petit) / 2, (h - petit) / 2, petit, petit);
    if petit <= cote {
        return milieu.to_image();
    }
    imageops::thumbnail(&*milieu, cote, cote)
}

// ─── Lecture par morceaux ────────────────────────────────────────────────────────────────────────

enum Morceaux<'a> {
    Disque(File),
    Gma(&'a Gma, &'a str),
}

impl<'a> Morceaux<'a> {
    fn ouvrir(chemin: &'a str, lieu: Lieu<'a>) -> Option<Self> {
        Some(match lieu {
            Lieu::Disque(fichier) => Morceaux::Disque(File::open(fichier).ok()?),
            Lieu::Gma(gma) => Morceaux::Gma(gma, chemin),
        })
    }

    fn lire(&mut self, position: u64, octets: usize) -> Option<Vec<u8>> {
        match self {
            Morceaux::Disque(fichier) => {
                fichier.seek(SeekFrom::Start(position)).ok()?;
                let mut lus = Vec::new();
                fichier.take(octets as u64).read_to_end(&mut lus).ok()?;
                Some(lus)
            }
            Morceaux::Gma(gma, chemin) => gma.lire_morceau(chemin, position, octets as u64).ok(),
        }
    }
}
