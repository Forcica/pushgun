use super::cache::Cache;
use super::{parcourir, FichierLocal, Parcours};
use crate::disque::{self, en_nanosecondes, Signature};
use crate::exclusions::Exclusions;
use crate::suivi::{Compteur, Suivi};
use crate::types::{Contenu, Fichier, FichierSignale};
use crate::{Erreur, Resultat};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const ESSAIS: usize = 3;
const MARGE: i64 = 3_000_000_000;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Default)]
pub struct Inventaire {
    pub dossier: PathBuf,
    pub suivis: Vec<(FichierLocal, Contenu)>,
    pub interdits: Vec<FichierSignale>,
    pub problemes: Vec<Erreur>,
    pub ignores: usize,
    pub exclusions: Exclusions,
    pub relus: usize,
}

impl Inventaire {
    pub(crate) fn exiger_complet(&self) -> Resultat<()> {
        match self.problemes.first() {
            Some(probleme) => Err(probleme.clone()),
            None => Ok(()),
        }
    }

    pub fn fichiers(&self) -> Resultat<Vec<Fichier>> {
        self.exiger_complet()?;
        Ok(self
            .suivis
            .iter()
            .map(|(f, c)| Fichier::nouveau(f.chemin.as_str(), *c))
            .collect())
    }

    pub fn est_vide(&self) -> bool {
        self.suivis.is_empty() && self.interdits.is_empty() && self.problemes.is_empty()
    }

    pub fn trouver(&self, chemin: &str) -> Option<&(FichierLocal, Contenu)> {
        let rang = self
            .suivis
            .binary_search_by(|(f, _)| f.chemin.as_str().cmp(chemin))
            .ok()?;
        self.suivis.get(rang)
    }

    pub(crate) fn lire_exclu(&self, chemin: &str, reel: &str) -> Resultat<Option<Contenu>> {
        let place = self.dossier.join(reel);
        if !self.exclusions.visent(chemin) || !place.is_file() {
            return Ok(None);
        }
        let compteur = Compteur::nouveau(Suivi::muet(), 0);
        let lu = lire_empreinte(&place, reel, &compteur)?;
        Ok(Some(Contenu {
            taille: lu.signature.taille,
            crc: lu.crc,
        }))
    }

    pub(crate) fn sur_disque(&self, fichier: &FichierLocal) -> PathBuf {
        self.dossier.join(&fichier.reel)
    }
}

// ─── Inventaire ──────────────────────────────────────────────────────────────────────────────────

pub fn inventorier(dossier: &Path, cache: &mut Cache, suivi: Suivi) -> Resultat<Inventaire> {
    inventorier_depuis(parcourir(dossier)?, cache, suivi)
}

pub fn inventorier_depuis(
    parcours: Parcours,
    cache: &mut Cache,
    suivi: Suivi,
) -> Resultat<Inventaire> {
    let mut inventaire = Inventaire {
        dossier: parcours.dossier,
        problemes: parcours.problemes,
        ignores: parcours.ignores,
        exclusions: parcours.exclusions,
        ..Inventaire::default()
    };
    let mut suivis = Vec::with_capacity(parcours.fichiers.len());
    for fichier in parcours.fichiers {
        if fichier.classe.est_suivi() {
            let connu = cache.chercher(&fichier);
            suivis.push((fichier, connu));
        } else {
            inventaire.interdits.push(FichierSignale {
                chemin: fichier.chemin,
                taille: fichier.taille,
            });
        }
    }
    let a_lire = suivis.iter().filter(|(_, connu)| connu.is_none());
    inventaire.relus = a_lire.clone().count();
    let compteur = Compteur::nouveau(suivi, a_lire.map(|(f, _)| f.taille).sum());
    let racine = &inventaire.dossier;
    let lus: Vec<_> = suivis
        .into_par_iter()
        .map(|(fichier, connu)| {
            let lecture = match connu {
                Some(crc) => Ok(Lecture {
                    signature: Signature {
                        taille: fichier.taille,
                        date: fichier.date,
                    },
                    crc,
                    sure: true,
                }),
                None => {
                    suivi.verifier()?;
                    lire_empreinte(&racine.join(&fichier.reel), &fichier.reel, &compteur)
                }
            };
            Ok((fichier, lecture))
        })
        .collect::<Resultat<_>>()?;

    let mut entrees = HashMap::with_capacity(lus.len());
    for (mut fichier, lecture) in lus {
        match lecture {
            Ok(lecture) => {
                let Signature { taille, date } = lecture.signature;
                if lecture.sure {
                    entrees.insert(fichier.chemin.clone(), (taille, date, lecture.crc));
                }
                (fichier.taille, fichier.date) = (taille, date);
                inventaire.suivis.push((
                    fichier,
                    Contenu {
                        taille,
                        crc: lecture.crc,
                    },
                ));
            }
            Err(e) if e.est("annule") => return Err(e),
            Err(e) => inventaire.problemes.push(e),
        }
    }
    cache.remplacer(entrees);
    Ok(inventaire)
}

// ─── Empreintes ──────────────────────────────────────────────────────────────────────────────────

struct Lecture {
    signature: Signature,
    crc: u32,
    sure: bool,
}

fn lire_empreinte(chemin: &Path, reel: &str, compteur: &Compteur) -> Resultat<Lecture> {
    let erreur = |e: io::Error| Erreur::lecture(reel, &e);
    for _ in 0..ESSAIS {
        let debut = en_nanosecondes(SystemTime::now());
        let fichier = File::open(chemin).map_err(erreur)?;
        let avant = Signature::de(&fichier.metadata().map_err(erreur)?);
        let lu = disque::mesurer(
            &mut (&fichier).take(avant.taille.saturating_add(1)),
            erreur,
            |octets| compteur.avancer(octets.len() as u64),
        )?;
        let apres = Signature::de(&fichier.metadata().map_err(erreur)?);
        let en_place = Signature::de(&fs::metadata(chemin).map_err(erreur)?);
        if avant == apres && avant == en_place && avant.taille == lu.taille {
            let sure = debut.saturating_sub(avant.date) > MARGE;
            return Ok(Lecture {
                signature: avant,
                crc: lu.crc,
                sure,
            });
        }
    }
    Err(Erreur::dossier_change(reel))
}
