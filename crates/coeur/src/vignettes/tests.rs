use super::noms::EXAMINEES;
use super::*;
use crate::regles::Classe;
use image::{Rgba, RgbaImage};

fn fichier(chemin: &str, taille: u64) -> FichierLocal {
    FichierLocal {
        chemin: chemin.to_owned(),
        reel: chemin.to_owned(),
        taille,
        date: 7,
        classe: Classe::Accepte,
    }
}

fn ordre(fichiers: &[(&str, u64)]) -> Vec<String> {
    let fichiers: Vec<_> = fichiers.iter().map(|(c, t)| fichier(c, *t)).collect();
    let choix = candidates(fichiers.iter()).into_iter();
    let choix: Vec<String> = choix.map(|t| t.chemin).collect();
    let envers = candidates(fichiers.iter().rev()).into_iter();
    assert_eq!(envers.map(|t| t.chemin).collect::<Vec<_>>(), choix);
    choix
}

#[test]
fn noms_techniques() {
    let jamais = [
        "materials/a/bois_n.vtf",
        "materials/a/bois_normal.vtf",
        "materials/a/bodynormal.vtf",
        "materials/a/bois_nrm_02.vtf",
        "materials/a/bois_spec1.vtf",
        "materials/a/bois-exponent.vtf",
        "materials/a/bois_ao.png",
        "materials/a/lightwarp.vtf",
        "materials/maps/gm_a/c12_40_-9.vtf",
        "materials/a/bois.vmt",
        "sound/a/bois.wav",
        "maps/thumb/gm_a.png",
    ];
    assert!(ordre(&jamais.map(|c| (c, 90_000))).is_empty());
    let oui = [
        "materials/a/bois.vtf",
        "materials/b/bois_d.vtf",
        "materials/c/bois_01.vtf",
        "materials/d/canyon.vtf",
        "materials/e/n.png",
        "materials/f/épée_bleue.vtf",
        "materials/g/hublot_mask.vtf",
        "materials/h/2.vtf",
    ];
    let choix = ordre(&oui.map(|c| (c, 90_000)));
    assert_eq!(choix.len(), oui.len());
    assert_eq!(choix[0], "materials/b/bois_d.vtf", "la couleur d'abord");
    assert_eq!(choix[7], "materials/g/hublot_mask.vtf", "faute de mieux");
}

#[test]
fn familles_puis_dossiers_puis_le_reste() {
    let choix = ordre(&[
        ("materials/models/armes/sabre/lame_d.vtf", 700_000),
        ("materials/models/armes/sabre/garde_d.vtf", 400_000),
        ("materials/models/armes/lance/bois_d.vtf", 200_000),
        ("materials/models/tenues/juge/cape_d.vtf", 90_000),
        ("materials/ville/mur.vtf", 40_000),
        ("materials/ville/sol.vtf", 1_000),
    ]);
    let attendu = [
        "materials/models/armes/sabre/lame_d.vtf",
        "materials/models/tenues/juge/cape_d.vtf",
        "materials/ville/mur.vtf",
        "materials/models/armes/lance/bois_d.vtf",
        "materials/models/armes/sabre/garde_d.vtf",
        "materials/ville/sol.vtf",
    ];
    assert_eq!(choix, attendu);
    let beaucoup: Vec<String> = (0..9_000)
        .map(|n| format!("materials/{}/{n}.vtf", n % 500))
        .collect();
    let beaucoup: Vec<_> = beaucoup.iter().map(|c| (c.as_str(), 9_000)).collect();
    assert_eq!(ordre(&beaucoup).len(), EXAMINEES);
}

fn image(couleur: impl Fn(u32, u32) -> [u8; 4]) -> Vignette {
    Vignette(RgbaImage::from_fn(COTE, COTE, |x, y| Rgba(couleur(x, y))))
}

fn grain(x: u32, y: u32) -> u8 {
    (x.wrapping_mul(7_919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761) as u8 / 8
}

fn bois(teinte: u8) -> Vignette {
    image(move |x, y| {
        let g = grain(x / 4, y) + (x / 10 % 2) as u8 * 30;
        [90 + g, 60 + g, teinte + g / 2, 255]
    })
}

#[test]
fn avis_sur_une_image() {
    let direction = |x: f32, y: f32| {
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        [x, y, z].map(|v| ((v + 1.0) * 127.5) as u8)
    };
    for (quoi, vignette, avis) in [
        ("du bois", bois(20), Avis::Parlante),
        ("unie", image(|_, _| [200, 30, 30, 255]), Avis::Muette),
        (
            "presque unie",
            image(|x, y| [100 + grain(x, y) / 8, 30, 30, 255]),
            Avis::Muette,
        ),
        (
            "un relief",
            image(|x, y| {
                let onde = |n: u32| (n as f32 / 6.0).sin() * 0.6;
                let [r, v, b] = direction(onde(x), onde(y));
                [r, v, b, 255]
            }),
            Avis::Muette,
        ),
        (
            "un ciel",
            image(|_, y| [90 + y as u8, 140 + y as u8 / 2, 235, 255]),
            Avis::Parlante,
        ),
        (
            "un masque",
            image(|x, _| if x < 30 { [0, 0, 0, 255] } else { [255; 4] }),
            Avis::Muette,
        ),
        (
            "un metal gris",
            image(|x, y| {
                [[60 + grain(x, y) * 3; 3].as_slice(), &[255]]
                    .concat()
                    .try_into()
                    .unwrap()
            }),
            Avis::Grise,
        ),
        (
            "une forme blanche",
            image(|x, y| [255, 255, 255, if x * y < 900 { 255 } else { 0 }]),
            Avis::Muette,
        ),
        (
            "presque invisible",
            image(|x, y| [grain(x, y) * 7, 40, 90, if x + y < 9 { 255 } else { 4 }]),
            Avis::Muette,
        ),
        (
            "une icone de couleur",
            image(|x, y| [x as u8 * 3, 90, y as u8 * 3, if x > 20 { 255 } else { 0 }]),
            Avis::Parlante,
        ),
    ] {
        assert_eq!(vignette.avis(), avis, "{quoi}");
    }
    assert!(bois(20).ressemble(&bois(22)) && !bois(20).ressemble(&bois(110)));
}

#[test]
fn choisir_quatre() {
    let textures = |n: usize| -> Vec<Texture> {
        let noms = (0..n).map(|n| fichier(&format!("materials/{n:02}.vtf"), 9));
        noms.map(|f| Texture::de(&f)).collect()
    };
    let rangs = |liste: &[Texture]| -> Vec<usize> {
        liste
            .iter()
            .map(|t| t.chemin[10..12].parse().unwrap())
            .collect()
    };
    let mut lues = 0;
    let (prises, ecartees) = choisir(textures(12), |t| {
        lues += 1;
        match t.chemin.as_str() {
            "materials/00.vtf" => None,
            "materials/01.vtf" => Some(image(|x, y| {
                let g = 60 + grain(x, y) * 3;
                [g, g, g, 255]
            })),
            "materials/03.vtf" => Some(bois(41)),
            "materials/04.vtf" => Some(image(|_, _| [9, 9, 9, 255])),
            autre => Some(bois(20 * autre[11..12].parse::<u8>().unwrap())),
        }
    });
    assert_eq!(rangs(&prises), [2, 5, 6, 7]);
    assert_eq!(rangs(&ecartees), [0, 3, 4, 1]);
    assert_eq!(lues, 8, "s'arrete des qu'il en a quatre");
    let (prises, _) = choisir(textures(3), |t| {
        let gris = t.chemin == "materials/00.vtf";
        Some(match gris {
            true => image(|x, y| [60 + grain(x, y) * 3; 4].map(|g| g | 1)),
            false => bois(100 * t.chemin[11..12].parse::<u8>().unwrap()),
        })
    });
    assert_eq!(rangs(&prises), [1, 2, 0], "faute de mieux, la grise");
}
