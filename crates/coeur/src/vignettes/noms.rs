use super::Texture;
use crate::parcours::FichierLocal;
use crate::regles::type_d_asset;
use crate::types::TypeAsset;
use std::cmp::Reverse;
use std::collections::HashSet;

pub(super) const EXAMINEES: usize = 24;

const TECHNIQUES: &[&str] = &[
    "alpha",
    "ao",
    "blank",
    "bump",
    "bumpmap",
    "cubemap",
    "disp",
    "displacement",
    "dudv",
    "dummy",
    "em",
    "emissive",
    "empty",
    "env",
    "envmap",
    "envmask",
    "exp",
    "exponent",
    "flow",
    "flowmap",
    "gloss",
    "glossiness",
    "gradient",
    "heightmap",
    "illum",
    "invisible",
    "lightwarp",
    "lut",
    "metalness",
    "mrao",
    "n",
    "nm",
    "nodraw",
    "norm",
    "normal",
    "normalmap",
    "normals",
    "nrm",
    "null",
    "occlusion",
    "opacity",
    "orm",
    "phong",
    "phongexp",
    "placeholder",
    "refract",
    "rough",
    "roughness",
    "s",
    "selfillum",
    "spec",
    "specular",
    "ssbump",
    "trans",
    "transparency",
    "transparent",
    "warp",
];

const COLLEES: &[&str] = &[
    "normal",
    "bump",
    "bumpmap",
    "envmap",
    "exponent",
    "specular",
    "lightwarp",
    "nrm",
];

const DOUTEUSES: &[&str] = &[
    "black", "default", "detail", "flat", "glow", "height", "mask", "masks", "metal", "metallic",
    "noise", "ramp", "solid", "white",
];

const COULEUR: &[&str] = &[
    "albedo",
    "basecolor",
    "bc",
    "c",
    "col",
    "color",
    "d",
    "diff",
    "diffuse",
];

pub fn candidates<'a>(fichiers: impl Iterator<Item = &'a FichierLocal>) -> Vec<Texture> {
    let mut notees: Vec<(Reverse<u32>, &FichierLocal)> = fichiers
        .filter_map(|f| Some((Reverse(note(&f.chemin, f.taille)?), f)))
        .collect();
    notees.sort_unstable_by(|(a, f), (b, g)| (a, &f.chemin).cmp(&(b, &g.chemin)));
    let dossier = |f: &FichierLocal| -> Box<str> { parent(&f.chemin).into() };
    let (mut objets, mut dossiers) = (HashSet::new(), HashSet::new());
    let mut choisies: Vec<&FichierLocal> = Vec::new();
    for tour in 0..3 {
        notees.retain(|(_, f)| {
            if choisies.len() == EXAMINEES {
                return false;
            }
            let sien = dossier(f);
            let neuve = match tour {
                0 => !dossiers.contains(&sien) && !objets.contains(parent(&sien)),
                1 => !dossiers.contains(&sien),
                _ => true,
            };
            if neuve {
                objets.insert(Box::<str>::from(parent(&sien)));
                dossiers.insert(sien);
                choisies.push(f);
            }
            !neuve
        });
    }
    choisies.into_iter().map(Texture::de).collect()
}

fn parent(chemin: &str) -> &str {
    chemin.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn note(chemin: &str, taille: u64) -> Option<u32> {
    if type_d_asset(chemin) != TypeAsset::Texture {
        return None;
    }
    if chemin.starts_with("materials/maps/") {
        return None;
    }
    let nom = chemin.rsplit_once('/').map_or(chemin, |(_, nom)| nom);
    let nom = nom.rsplit_once('.').map_or(nom, |(nom, _)| nom);
    let mut mots = nom
        .rsplit(|c: char| !c.is_alphanumeric())
        .filter(|m| !m.is_empty());
    let mut dernier = mots.next().unwrap_or_default();
    if dernier.bytes().all(|o| o.is_ascii_digit()) {
        dernier = mots.next().unwrap_or_default();
    }
    let dernier = dernier.trim_end_matches(|c: char| c.is_ascii_digit());
    let seul = nom.len() == dernier.len();
    let technique = TECHNIQUES.contains(&dernier) && !(seul && dernier.len() == 1);
    if technique || COLLEES.iter().any(|fin| dernier.ends_with(fin)) {
        return None;
    }
    let mut note = taille.clamp(1, 1 << 20).ilog2() * 2;
    if COULEUR.contains(&dernier) && !seul {
        note += 4;
    }
    if DOUTEUSES.contains(&dernier) {
        note = note.saturating_sub(24);
    }
    let decor = [
        "/effects/",
        "/particle/",
        "/particles/",
        "/sprites/",
        "/decals/",
        "/skybox/",
    ];
    if decor.iter().any(|d| chemin.contains(d)) {
        note = note.saturating_sub(12);
    }
    Some(note)
}
