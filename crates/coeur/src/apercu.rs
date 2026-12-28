mod images;
pub mod modele;
mod petites;
pub mod son;
mod vtf;

pub(crate) use images::en_png;
pub(crate) use petites::vignette;

use crate::garde;
use crate::gma::Gma;
use crate::types::GenreApercu;
use crate::{Erreur, Resultat};
use images::decoder_image;
use std::fs::File;
use std::io::Read;
use std::path::Path;

const COTE_MAX: u32 = 1024;
pub const TEXTE_MAX: u64 = 64 * 1024;
const FICHIER_MAX: u64 = 256 * 1024 * 1024;
pub const SON_MAX: u64 = 100_000_000;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub enum Lieu<'a> {
    Disque(&'a Path),
    Gma(&'a Gma),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub octets: Vec<u8>,
    pub mime: &'static str,
    pub largeur: u32,
    pub hauteur: u32,
    pub format: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Apercu {
    Image(Image),
    Texture {
        largeur: u32,
        hauteur: u32,
        format: String,
    },
    Texte {
        texte: String,
        complet: bool,
    },
    Son(son::Son),
    Modele(Option<modele::Modele>),
    Aucun,
}

impl Apercu {
    pub fn genre(&self) -> GenreApercu {
        match self {
            Apercu::Image(_) | Apercu::Texture { .. } => GenreApercu::Image,
            Apercu::Texte { .. } => GenreApercu::Texte,
            Apercu::Son(_) => GenreApercu::Son,
            Apercu::Modele(_) => GenreApercu::Modele,
            Apercu::Aucun => GenreApercu::Aucun,
        }
    }
}

// ─── Aperçu ──────────────────────────────────────────────────────────────────────────────────────

pub fn genre(chemin: &str) -> GenreApercu {
    let extension = chemin.rsplit_once('.').map_or("", |(_, e)| e);
    match extension {
        "png" | "jpg" | "jpeg" | "vtf" => GenreApercu::Image,
        "wav" | "mp3" | "ogg" => GenreApercu::Son,
        "mdl" => GenreApercu::Modele,
        "vmt" | "txt" | "lua" | "json" | "xml" | "csv" | "properties" | "fgd" => GenreApercu::Texte,
        _ => GenreApercu::Aucun,
    }
}

pub fn apercevoir(chemin: &str, lieu: Lieu) -> Resultat<Apercu> {
    match genre(chemin) {
        GenreApercu::Aucun => Ok(Apercu::Aucun),
        GenreApercu::Son => {
            let extension = chemin.rsplit_once('.').map_or("", |(_, e)| e);
            let octets = lire(chemin, lieu, SON_MAX)?;
            Ok(Apercu::Son(son::lire(octets, extension)))
        }
        GenreApercu::Modele => {
            let octets = lire(chemin, lieu, FICHIER_MAX)?;
            Ok(Apercu::Modele(modele::lire(&octets)))
        }
        GenreApercu::Texte => {
            let octets = lire(chemin, lieu, TEXTE_MAX + 1)?;
            let complet = octets.len() as u64 <= TEXTE_MAX;
            let extrait = &octets[..octets.len().min(TEXTE_MAX as usize)];
            Ok(Apercu::Texte {
                texte: decoder_texte(extrait),
                complet,
            })
        }
        GenreApercu::Image => {
            let octets = lire(chemin, lieu, FICHIER_MAX)?;
            let apercu = garde::essayer(|| {
                if chemin.ends_with(".vtf") {
                    decoder_texture(&octets, chemin.contains("materials/vgui/"))
                } else {
                    decoder_image(octets).map(Apercu::Image)
                }
            });
            apercu.ok_or_else(|| impossible(chemin))
        }
    }
}

// ─── Lecture ─────────────────────────────────────────────────────────────────────────────────────

fn impossible(chemin: &str) -> Erreur {
    Erreur::simple("apercu_impossible").avec_chemin(chemin)
}

fn lire(chemin: &str, lieu: Lieu, max: u64) -> Resultat<Vec<u8>> {
    match lieu {
        Lieu::Gma(gma) => gma.lire_debut(chemin, max),
        Lieu::Disque(fichier) => {
            let mut octets = Vec::new();
            File::open(fichier)
                .and_then(|f| f.take(max).read_to_end(&mut octets))
                .map_err(|e| Erreur::lecture(chemin, &e))?;
            Ok(octets)
        }
    }
}

fn decoder_texte(octets: &[u8]) -> String {
    let octets = octets.strip_prefix(b"\xef\xbb\xbf").unwrap_or(octets);
    match std::str::from_utf8(octets) {
        Ok(texte) => texte.to_owned(),
        Err(e) if e.error_len().is_none() => {
            String::from_utf8_lossy(&octets[..e.valid_up_to()]).into_owned()
        }
        Err(_) => octets.iter().copied().map(char::from).collect(),
    }
}

fn decoder_texture(octets: &[u8], alpha: bool) -> Option<Apercu> {
    let vtf::Texture {
        image,
        largeur,
        hauteur,
        format,
    } = vtf::lire(octets, COTE_MAX, alpha)?;
    Some(match image {
        Some(rgba) => Apercu::Image(Image {
            octets: en_png(&rgba)?,
            mime: "image/png",
            largeur,
            hauteur,
            format,
        }),
        None => Apercu::Texture {
            largeur,
            hauteur,
            format,
        },
    })
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{poser, Bac, Hasard};
    use ::image::RgbaImage;
    use std::fs;

    fn voir(nom: &str, octets: &[u8]) -> Resultat<Apercu> {
        let bac = Bac::nouveau();
        poser(&bac.chemin(""), nom, octets);
        apercevoir(nom, Lieu::Disque(&bac.chemin(nom)))
    }

    fn png(largeur: u32, hauteur: u32) -> Vec<u8> {
        en_png(&RgbaImage::from_pixel(
            largeur,
            hauteur,
            image::Rgba([10, 20, 30, 40]),
        ))
        .unwrap()
    }

    #[test]
    fn textes() {
        let texte = |octets: &[u8]| match voir("materials/a.vmt", octets).unwrap() {
            Apercu::Texte { texte, complet } => (texte, complet),
            autre => panic!("{autre:?}"),
        };
        assert_eq!(
            texte("\u{feff}\"$basetexture\" é".as_bytes()),
            ("\"$basetexture\" é".into(), true)
        );
        assert_eq!(texte(b"\xe9t\xe9"), ("été".into(), true));
        assert_eq!(texte(b""), (String::new(), true));
        let long = format!("a{}", "é".repeat(TEXTE_MAX as usize));
        let (extrait, complet) = texte(long.as_bytes());
        assert!(!complet && long.starts_with(&extrait));
        assert_eq!(extrait.len(), TEXTE_MAX as usize - 1);
    }

    #[test]
    fn genres() {
        let son = voir("sound/a.mp3", b"x").unwrap();
        assert_eq!(son.genre(), GenreApercu::Son);
        assert_eq!(voir("models/a.mdl", b"x").unwrap(), Apercu::Modele(None));
        assert_eq!(voir("models/a.vvd", b"x").unwrap(), Apercu::Aucun);
        assert_eq!(genre("sans_extension"), GenreApercu::Aucun);
        let absent = apercevoir("lua/a.lua", Lieu::Disque(Path::new("/rien/a.lua")));
        assert!(absent.is_err());
    }

    #[test]
    fn images() {
        let petite = png(40, 30);
        let Apercu::Image(image) = voir("materials/a.png", &petite).unwrap() else {
            panic!()
        };
        assert_eq!(
            (image.largeur, image.hauteur, image.format.as_str()),
            (40, 30, "PNG")
        );
        assert_eq!(image.octets, petite);

        let Apercu::Image(image) = voir("materials/a.png", &png(3000, 1500)).unwrap() else {
            panic!()
        };
        assert_eq!((image.largeur, image.hauteur), (3000, 1500));
        let reduite = image::load_from_memory(&image.octets).unwrap();
        assert_eq!((reduite.width(), reduite.height()), (1024, 512));
        assert_eq!(reduite.to_rgba8().get_pixel(500, 250).0, [10, 20, 30, 40]);
    }

    #[test]
    fn images_abimees_sans_panique() {
        let bonne = png(64, 64);
        let mut hasard = Hasard::nouveau(9);
        for coupe in 0..bonne.len().min(200) {
            let _ = voir("materials/a.png", &bonne[..coupe]);
        }
        for tour in 0..300 {
            let mut octets = bonne.clone();
            let rang = hasard.sous(octets.len() as u64) as usize;
            octets[rang] ^= hasard.suivant() as u8;
            let _ = voir(
                if tour % 2 == 0 {
                    "materials/a.png"
                } else {
                    "materials/a.vtf"
                },
                &octets,
            );
        }
        let e = voir("materials/a.jpg", b"pas une image").unwrap_err();
        assert!(e.est("apercu_impossible"));
        let mut immense = bonne;
        immense[16..24].copy_from_slice(&[0x7f, 0xff, 0xff, 0xff, 0x7f, 0xff, 0xff, 0xff]);
        assert!(voir("materials/a.png", &immense).is_err());
    }

    #[test]
    fn depuis_un_gma() {
        use crate::gma::{ecrire, EnTete, Entree, Source};
        use crate::types::Fichier;
        let bac = Bac::nouveau();
        let octets = png(8, 8);
        fs::write(bac.chemin("a.png"), &octets).unwrap();
        let fichier = Fichier {
            chemin: "materials/a.png".into(),
            taille: octets.len() as u64,
            crc: crc32fast::hash(&octets),
        };
        let entrees = [Entree {
            fichier,
            source: Source::Disque(bac.chemin("a.png")),
        }];
        let vers = bac.chemin("x.gma");
        ecrire(&vers, &EnTete::default(), &entrees, crate::Suivi::muet()).unwrap();
        let gma = Gma::ouvrir(&vers).unwrap();
        let apercu = apercevoir("materials/a.png", Lieu::Gma(&gma)).unwrap();
        assert_eq!(apercu.genre(), GenreApercu::Image);
    }
}
