use super::atelier::Atelier;
use super::{Demande, Geste};
use crate::disque::{self, Signature};
use crate::sauvegardes::{Ebauche, FichierSauve};
use crate::suivi::{Compteur, Suivi};
use crate::{regles, Erreur, Resultat};
use rayon::prelude::*;
use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::Path;

pub(super) struct Prepare<'a> {
    pub(super) ebauche: Option<Ebauche<'a>>,
    pub(super) signatures: Vec<Option<Signature>>,
    pub(super) dossiers_crees: Vec<String>,
}

pub(super) fn preparer<'a>(
    atelier: &Atelier,
    demande: &Demande<'a>,
    suivi: Suivi,
) -> Resultat<Prepare<'a>> {
    let mut signatures = Vec::with_capacity(demande.gestes.len());
    let mut dossiers = Dossiers::default();
    for geste in &demande.gestes {
        dossiers.verifier(&atelier.dossier, geste)?;
        signatures.push(verifier_cible(&atelier.dossier.join(&geste.reel), geste)?);
    }
    let nouveaux: u64 = demande
        .gestes
        .iter()
        .filter_map(|g| g.apres)
        .map(|c| c.taille)
        .sum();
    let anciens: u64 = demande
        .gestes
        .iter()
        .filter_map(|g| g.avant)
        .map(|c| c.taille)
        .sum();
    disque::creer_dossier(demande.sauvegardes.racine())?;
    verifier_place(
        &atelier.dossier,
        nouveaux,
        demande.sauvegardes.racine(),
        anciens,
    )?;

    let compteur = Compteur::nouveau(suivi, nouveaux + anciens);
    let compte = |octets| compteur.avancer(octets);
    disque::creer_dossier(&atelier.nouveaux())?;
    demande
        .gestes
        .par_iter()
        .enumerate()
        .try_for_each(|(n, geste)| {
            let Some(attendu) = geste.apres else {
                return Ok(());
            };
            suivi.verifier()?;
            let depose = (demande.deposer)(geste, &atelier.nouveau(n), &compte)?;
            if depose == attendu {
                Ok(())
            } else {
                Err(Erreur::telechargement_abime().avec_chemin(geste.chemin.as_str()))
            }
        })?;
    let dossiers_crees = dossiers.a_creer.into_iter().collect();
    if demande.gestes.iter().all(|g| g.avant.is_none()) {
        return Ok(Prepare {
            ebauche: None,
            signatures,
            dossiers_crees,
        });
    }

    let Demande {
        sauvegardes,
        id,
        nom,
        motif,
        version,
        ..
    } = *demande;
    let mut ebauche = sauvegardes.commencer(id, nom, motif, version)?;
    let copies = demande
        .gestes
        .par_iter()
        .zip(&signatures)
        .filter_map(|(geste, signature)| Some((geste, geste.avant?, (*signature)?)))
        .map(|(geste, avant, signature)| {
            suivi.verifier()?;
            let cible = atelier.dossier.join(&geste.reel);
            let copie = ebauche.copier(&cible, &geste.reel, &compte)?;
            let infos =
                fs::metadata(&cible).map_err(|e| Erreur::lecture(geste.reel.as_str(), &e))?;
            if copie != avant || Signature::de(&infos) != signature {
                return Err(Erreur::dossier_change(&geste.reel));
            }
            Ok(FichierSauve {
                chemin: geste.chemin.clone(),
                reel: geste.reel.clone(),
                contenu: copie,
            })
        })
        .collect::<Resultat<Vec<_>>>();
    if let Err(e) = copies.and_then(|copies| ebauche.finir(copies)) {
        ebauche.abandonner();
        return Err(e);
    }
    Ok(Prepare {
        ebauche: Some(ebauche),
        signatures,
        dossiers_crees,
    })
}

pub(super) fn verifier_cible(cible: &Path, geste: &Geste) -> Resultat<Option<Signature>> {
    match (fs::symlink_metadata(cible), geste.avant) {
        (Err(e), avant) if e.kind() == io::ErrorKind::NotFound => match avant {
            None => Ok(None),
            Some(_) => Err(Erreur::dossier_change(&geste.reel)),
        },
        (Err(e), _) => Err(Erreur::lecture(geste.reel.as_str(), &e)),
        (Ok(infos), _) if infos.is_dir() => Err(Erreur::place_prise(&geste.reel)),
        (Ok(infos), Some(avant)) if infos.is_file() && infos.len() == avant.taille => {
            disque::verifier_remplacable(cible, &infos)
                .map_err(|e| Erreur::ecriture(geste.reel.as_str(), &e))?;
            Ok(Some(Signature::de(&infos)))
        }
        (Ok(_), _) => Err(Erreur::dossier_change(&geste.reel)),
    }
}

#[derive(Default)]
struct Dossiers {
    vus: HashSet<String>,
    a_creer: BTreeSet<String>,
}

impl Dossiers {
    fn verifier(&mut self, racine: &Path, geste: &Geste) -> Resultat<()> {
        if let Err(raison) = regles::verifier_chemin(&geste.reel) {
            return Err(Erreur::nom_refuse(&geste.reel, raison));
        }
        let mut parent = geste.reel.as_str();
        while let Some((dossier, _)) = parent.rsplit_once('/') {
            if !self.vus.insert(dossier.to_owned()) {
                break;
            }
            match fs::symlink_metadata(racine.join(dossier)) {
                Ok(infos) if infos.is_dir() => {}
                Ok(_) => return Err(Erreur::dossier_pris(dossier)),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    self.a_creer.insert(dossier.to_owned());
                }
                Err(e) => return Err(Erreur::lecture(dossier, &e)),
            }
            parent = dossier;
        }
        Ok(())
    }
}

fn verifier_place(dossier: &Path, nouveaux: u64, copies: &Path, anciens: u64) -> Resultat<()> {
    let meme_disque = match (fs4::available_space(dossier), fs4::available_space(copies)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if meme_disque {
        disque::exiger_place(dossier, nouveaux + anciens)
    } else {
        disque::exiger_place(dossier, nouveaux)?;
        disque::exiger_place(copies, anciens)
    }
}
