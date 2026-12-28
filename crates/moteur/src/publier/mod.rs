mod conclure;
mod envoyer;
mod preparer;
mod suspens;

pub(crate) use envoyer::Mesure;
pub use suspens::Suspens;

use crate::erreurs::{self};
use crate::fiche::Fiche;
use crate::file::{Cle, Voie};
use crate::Moteur;
use coeur::etat::Base;
use coeur::types::{Changement, Creation, DemandeEnvoi, Fichier, Sens};
use coeur::Resultat;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const ESSAIS: u32 = 3;

pub fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[derive(Clone)]
pub struct Prepare {
    travail: PathBuf,
    fiche: Arc<Fiche>,
    fichiers: Vec<Fichier>,
    partent: Vec<Changement>,
    restent: Vec<Changement>,
    taille: u64,
    base: Arc<Base>,
    demande: DemandeEnvoi,
    suspens: Option<Suspens>,
}

impl Prepare {
    fn contenu(&self) -> PathBuf {
        self.travail.join("contenu")
    }

    pub(crate) fn fiche(&self) -> &Arc<Fiche> {
        &self.fiche
    }

    pub(crate) fn partent(&self) -> &[Changement] {
        &self.partent
    }

    pub(crate) fn retraits_confirmes(&self) -> bool {
        self.demande.retraits_confirmes
    }
}

impl Moteur {
    pub fn publier(self: &Arc<Self>, demandes: Vec<DemandeEnvoi>) -> Resultat<()> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let mut contents = Vec::new();
        let mut creations = Vec::new();
        let mut table = self.demandes.lock();
        let mut en_travaux = false;
        for demande in demandes {
            if self.occupe(&demande.id) {
                en_travaux |= self.file.occupe(&demande.id, Sens::Recuperer);
                continue;
            }
            let ratee = self
                .creations_ratees
                .lock()
                .get(&demande.id)
                .filter(|_| self.fiche(&demande.id).is_err())
                .cloned();
            match ratee {
                Some(creation) => creations.push((demande, creation)),
                None => contents.push(demande),
            }
        }
        let des_creations = !creations.is_empty();
        for (demande, creation) in creations {
            let creation = Creation {
                note: demande.note,
                ..creation
            };
            let cle = self
                .file
                .ajouter(vec![(demande.id, Sens::Publier, Some(1))], None, true);
            for cle in cle {
                self.file.changer(cle, |t| t.annulable = false);
                let creation = creation.clone();
                self.lancer("creation", move |m| {
                    m.creer(&creation, Some(cle), &mpsc::channel().0);
                });
            }
        }
        if contents.is_empty() {
            return match en_travaux && !des_creations {
                true => Err(erreurs::content_occupe()),
                false => Ok(()),
            };
        }
        let nouvelles = contents
            .iter()
            .map(|d| {
                let version = self.fiche(&d.id).ok().and_then(|f| {
                    let etat = f.etat.lock();
                    etat.numero_en_ligne().map(|n| n.saturating_add(1))
                });
                (d.id.clone(), Sens::Publier, version)
            })
            .collect();
        let cles = self.file.ajouter(nouvelles, Some(Voie::Preparation), true);
        table.extend(cles.into_iter().zip(contents));
        Ok(())
    }

    pub(crate) fn oublier_tache(&self, cle: Cle) {
        self.demandes.lock().remove(&cle);
        if let Some(prepare) = self.prepares.lock().remove(&cle) {
            let en_suspens = prepare
                .fiche
                .etat
                .lock()
                .suspens
                .as_ref()
                .is_some_and(|s| s.travail == prepare.travail);
            if !en_suspens {
                self.effacer_travail(&prepare.travail);
            }
        }
    }

    // ─── Dossiers de travail ─────────────────────────────────────────────────────────────────────

    pub(crate) fn dossier_des_envois(&self) -> PathBuf {
        self.donnees.join("envois")
    }

    pub(crate) fn nouveau_travail(&self, nom: &str) -> PathBuf {
        let instant = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        self.dossier_des_envois().join(format!("{instant}-{nom}"))
    }

    pub(crate) fn effacer_travail(&self, travail: &Path) {
        if let Err(e) = fs::remove_dir_all(travail) {
            if travail.exists() {
                self.journal
                    .erreur(format!("{} is still on the disk: {e}", travail.display()));
            }
        }
    }
}
