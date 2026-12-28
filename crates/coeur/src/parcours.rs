mod cache;
mod inventaire;
#[cfg(test)]
mod tests;

pub use cache::Cache;
pub use inventaire::{inventorier, inventorier_depuis, Inventaire};

use crate::disque::{self, Signature};
use crate::exclusions::Exclusions;
use crate::langue::valeurs;
use crate::regles::{self, Classe, Refus};
use crate::{Erreur, Resultat};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

const PROFONDEUR_MAX: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FichierLocal {
    pub chemin: String,
    pub reel: String,
    pub taille: u64,
    pub date: i64,
    pub classe: Classe,
}

#[derive(Debug, Clone, Default)]
pub struct Parcours {
    pub dossier: PathBuf,
    pub fichiers: Vec<FichierLocal>,
    pub problemes: Vec<Erreur>,
    pub ignores: usize,
    pub exclusions: Exclusions,
}

// ─── Parcours ────────────────────────────────────────────────────────────────────────────────────

pub fn parcourir(dossier: &Path) -> Resultat<Parcours> {
    let racine = disque::absolu(dossier);
    if !fs::metadata(&racine).is_ok_and(|m| m.is_dir()) {
        return Err(Erreur::dossier_absent(dossier));
    }
    let (exclusions, illisible) = match Exclusions::lire(&racine) {
        Ok(exclusions) => (exclusions, None),
        Err(e) => (Exclusions::default(), Some(e)),
    };
    let mut trouve = visiter(&racine, "", "", 0, &exclusions);
    trouve.problemes.splice(..0, illisible);
    trouve
        .fichiers
        .par_sort_unstable_by(|a, b| (&a.chemin, &a.reel).cmp(&(&b.chemin, &b.reel)));
    for paire in trouve.fichiers.windows(2) {
        if paire[0].chemin == paire[1].chemin {
            trouve
                .problemes
                .push(collision(&paire[0].reel, &paire[1].reel));
        }
    }
    trouve.fichiers.dedup_by(|b, a| a.chemin == b.chemin);
    trouve.dossier = racine;
    trouve.exclusions = exclusions;
    Ok(trouve)
}

fn visiter(
    dossier: &Path,
    reel: &str,
    chemin: &str,
    profondeur: usize,
    exclusions: &Exclusions,
) -> Parcours {
    let mut trouve = Parcours::default();
    let montrer = |nom: &str| {
        if nom.is_empty() {
            disque::afficher(dossier)
        } else {
            nom.to_owned()
        }
    };
    if profondeur > PROFONDEUR_MAX {
        trouve
            .problemes
            .push(Erreur::nom_refuse(reel, Refus::TropLong));
        return trouve;
    }
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(e) => {
            trouve.problemes.push(Erreur::lecture(montrer(reel), &e));
            return trouve;
        }
    };
    let mut sous_dossiers = Vec::new();
    for entree in entrees {
        let entree = match entree {
            Ok(entree) => entree,
            Err(e) => {
                trouve.problemes.push(Erreur::lecture(montrer(reel), &e));
                continue;
            }
        };
        let nom_brut = entree.file_name();
        let nom = nom_brut.to_string_lossy();
        if (profondeur == 0 && regles::est_cache(&nom)) || regles::est_a_un_logiciel(&nom) {
            trouve.ignores += 1;
            continue;
        }
        let reel = joindre(reel, &nom);
        if nom_brut.to_str().is_none() || nom.contains('\\') {
            trouve
                .problemes
                .push(Erreur::nom_refuse(&reel, Refus::Caractere));
            continue;
        }
        let chemin = joindre(chemin, &regles::normaliser(&nom));
        let genre = match entree.file_type() {
            Ok(genre) => genre,
            Err(e) => {
                trouve.problemes.push(Erreur::lecture(reel, &e));
                continue;
            }
        };
        if genre.is_dir() {
            sous_dossiers.push((entree.path(), reel, chemin));
            continue;
        }
        let classe = regles::classer(&chemin);
        if exclusions.visent(&chemin) || (genre.is_file() && classe == Classe::Ignore) {
            trouve.ignores += 1;
        } else if !genre.is_file() {
            trouve.problemes.push(lien(&reel));
        } else if let Err(raison) = regles::verifier_chemin(&chemin) {
            trouve.problemes.push(Erreur::nom_refuse(&reel, raison));
        } else {
            match entree.metadata() {
                Ok(infos) => {
                    let Signature { taille, date } = Signature::de(&infos);
                    trouve.fichiers.push(FichierLocal {
                        chemin,
                        reel,
                        taille,
                        date,
                        classe,
                    });
                }
                Err(e) => trouve.problemes.push(Erreur::lecture(reel, &e)),
            }
        }
    }
    let morceaux: Vec<Parcours> = sous_dossiers
        .par_iter()
        .map(|(dossier, reel, chemin)| visiter(dossier, reel, chemin, profondeur + 1, exclusions))
        .collect();
    for morceau in morceaux {
        trouve.fichiers.extend(morceau.fichiers);
        trouve.problemes.extend(morceau.problemes);
        trouve.ignores += morceau.ignores;
    }
    trouve
}

fn joindre(parent: &str, nom: &str) -> String {
    if parent.is_empty() {
        nom.to_owned()
    } else {
        format!("{parent}/{nom}")
    }
}

fn collision(a: &str, b: &str) -> Erreur {
    Erreur::nouvelle(
        "collision_casse",
        valeurs([("a", a.into()), ("b", b.into())]),
    )
    .avec_chemin(b)
}

fn lien(chemin: &str) -> Erreur {
    Erreur::simple("lien").avec_chemin(chemin)
}
