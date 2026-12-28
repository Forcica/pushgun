mod chemins;
mod listes;
#[cfg(test)]
mod tests;

pub(crate) use chemins::normaliser;
pub use chemins::{verifier_chemin, Refus};

use crate::types::{PartDeType, TypeAsset};
use listes::{
    A_UN_LOGICIEL, DOSSIERS_DE_GMOD, EXTENSIONS_DE_TRAVAIL, LISTE_OFFICIELLE, NOTES_A_LA_RACINE,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

// ─── Classement ──────────────────────────────────────────────────────────────────────────────────

pub const LIMITE: u64 = 4_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Classe {
    Accepte,
    Inutile,
    Ignore,
    Interdit,
}

impl Classe {
    pub fn est_suivi(self) -> bool {
        matches!(self, Classe::Accepte | Classe::Inutile)
    }
}

pub fn classer(chemin: &str) -> Classe {
    if est_ignore(chemin) {
        Classe::Ignore
    } else if !accepte_par_gmod(chemin) {
        if chemin.split('/').any(est_cache) {
            Classe::Ignore
        } else {
            Classe::Interdit
        }
    } else if chemin.ends_with(".dx80.vtx") {
        Classe::Inutile
    } else {
        Classe::Accepte
    }
}

fn accepte_par_gmod(chemin: &str) -> bool {
    let motifs = extension(chemin).and_then(|fin| motifs_par_extension().get(fin));
    let mut valide = false;
    for motif in motifs.into_iter().flatten() {
        match motif.strip_prefix('!') {
            Some(exclu) => valide &= !correspond(exclu.as_bytes(), chemin.as_bytes()),
            None => valide = valide || correspond(motif.as_bytes(), chemin.as_bytes()),
        }
    }
    valide
}

fn motifs_par_extension() -> &'static HashMap<&'static str, Vec<&'static str>> {
    static MOTIFS: OnceLock<HashMap<&str, Vec<&str>>> = OnceLock::new();
    MOTIFS.get_or_init(|| {
        let mut motifs: HashMap<_, Vec<_>> = HashMap::new();
        for motif in LISTE_OFFICIELLE {
            let fin = extension(motif).unwrap_or_default();
            motifs.entry(fin).or_default().push(*motif);
        }
        motifs
    })
}

fn extension(chemin: &str) -> Option<&str> {
    chemin.rsplit_once('.').map(|(_, fin)| fin)
}

// ─── Types de fichiers ───────────────────────────────────────────────────────────────────────────

pub fn type_d_asset(chemin: &str) -> TypeAsset {
    let (dossier, nom) = chemin.rsplit_once('/').unwrap_or(("", chemin));
    let d_une_map = dossier.split('/').any(|d| d == "maps") && !dossier.contains("materials/");
    match nom.rsplit_once('.').map_or("", |(_, fin)| fin) {
        _ if d_une_map => TypeAsset::Map,
        "vtf" | "png" | "jpg" | "jpeg" => TypeAsset::Texture,
        "vmt" => TypeAsset::Materiau,
        "mdl" | "vvd" | "phy" | "ani" | "vtx" => TypeAsset::Modele,
        "wav" | "mp3" | "ogg" => TypeAsset::Son,
        "pcf" => TypeAsset::Particules,
        "ttf" => TypeAsset::Police,
        _ => TypeAsset::Autre,
    }
}

pub fn par_type<'a>(fichiers: impl Iterator<Item = (&'a str, u64)>) -> Vec<PartDeType> {
    let mut parts: BTreeMap<TypeAsset, (BTreeSet<&str>, u64)> = BTreeMap::new();
    for (chemin, taille) in fichiers {
        let (cles, total) = parts.entry(type_d_asset(chemin)).or_default();
        cles.insert(cle(chemin));
        *total += taille;
    }
    let mut parts: Vec<PartDeType> = parts
        .into_iter()
        .map(|(type_asset, (cles, taille))| PartDeType {
            type_asset,
            nombre: cles.len() as u32,
            taille,
        })
        .collect();
    parts.sort_by_key(|p| std::cmp::Reverse(p.taille));
    parts
}

// ─── Modèles ─────────────────────────────────────────────────────────────────────────────────────

pub fn groupe(chemin: &str) -> Option<&str> {
    const FINS: &[&str] = &[
        ".mdl",
        ".vvd",
        ".phy",
        ".ani",
        ".dx90.vtx",
        ".dx80.vtx",
        ".sw.vtx",
    ];
    let commun = FINS.iter().find_map(|fin| chemin.strip_suffix(fin))?;
    (!commun.is_empty() && !commun.ends_with('/')).then_some(commun)
}

pub fn cle(chemin: &str) -> &str {
    groupe(chemin).unwrap_or(chemin)
}

// ─── Noms ────────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn est_cache(nom: &str) -> bool {
    nom.starts_with('.')
}

pub(crate) fn est_a_un_logiciel(nom: &str) -> bool {
    est_cache(nom)
        && (nom.starts_with("._") || A_UN_LOGICIEL.iter().any(|n| n.eq_ignore_ascii_case(nom)))
}

pub(crate) fn dossier_proposable(nom: &str) -> bool {
    !nom.is_empty() && !nom.starts_with('_') && !est_cache(nom)
}

pub(crate) fn est_dossier_de_gmod(nom: &str) -> bool {
    DOSSIERS_DE_GMOD.contains(&normaliser(nom).as_str())
}

pub(crate) fn est_publiable(chemin: &str) -> bool {
    matches!(classer(chemin), Classe::Accepte | Classe::Inutile)
}

fn est_ignore(chemin: &str) -> bool {
    if est_cache(chemin) || chemin.split('/').any(est_a_un_logiciel) {
        return true;
    }
    let (racine, nom) = match chemin.rsplit_once('/') {
        Some((_, nom)) => (false, nom),
        None => (true, chemin),
    };
    if matches!(nom, "thumbs.db" | "desktop.ini") || (racine && nom == "addon.json") {
        return true;
    }
    let Some((_, extension)) = nom.rsplit_once('.') else {
        return racine;
    };
    EXTENSIONS_DE_TRAVAIL.contains(&extension)
        || (racine && NOTES_A_LA_RACINE.contains(&extension))
        || sauvegarde_blender(extension)
}

fn sauvegarde_blender(extension: &str) -> bool {
    extension
        .strip_prefix("blend")
        .is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
}

// ─── Motifs ──────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn correspond<T: Copy + PartialEq + From<u8>>(motif: &[T], texte: &[T]) -> bool {
    let (etoile, un) = (T::from(b'*'), T::from(b'?'));
    let (mut m, mut t) = (0, 0);
    let mut reprise: Option<(usize, usize)> = None;
    while t < texte.len() {
        match motif.get(m) {
            Some(&c) if c == etoile => {
                reprise = Some((m + 1, t));
                m += 1;
            }
            Some(&c) if c == un || c == texte[t] => {
                m += 1;
                t += 1;
            }
            _ => match reprise {
                Some((apres, depuis)) => {
                    m = apres;
                    t = depuis + 1;
                    reprise = Some((apres, t));
                }
                None => return false,
            },
        }
    }
    motif[m..].iter().all(|&c| c == etoile)
}
