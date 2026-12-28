use super::maintenant;
use crate::creer::AvantCreation;
use crate::fiche::Fiche;
use crate::{noms, stockage, Moteur};
use coeur::types::{Changement, Fichier, Id};
use coeur::Resultat;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use steam::{Details, Publication};

const SECONDES_DE_DOUTE: u64 = 15 * 60;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suspens {
    pub id: Option<Id>,
    pub dossier: PathBuf,
    pub titre: String,
    pub version: u32,
    pub metadonnees: String,
    pub maj_le_avant: u64,
    #[serde(default)]
    pub metadonnees_avant: Option<String>,
    pub fichiers: Vec<Fichier>,
    pub partent: Vec<Changement>,
    pub restent: Vec<Changement>,
    pub taille: u64,
    #[serde(alias = "commenceLe")]
    pub en_doute_depuis: u64,
    pub travail: PathBuf,
    pub recu: bool,
    #[serde(default)]
    pub envoye_le: Option<u64>,
    #[serde(default)]
    pub creation: Option<AvantCreation>,
}

impl Suspens {
    pub fn nom(&self) -> String {
        noms::nom(&self.titre, &self.dossier)
    }

    pub fn lire(travail: &Path) -> Option<Self> {
        stockage::lire(&travail.join("suspens.json")).ok()?.bon()
    }

    pub fn ecrire(&self) -> Resultat<()> {
        stockage::ecrire(&self.travail.join("suspens.json"), self)
    }

    pub fn recu(self, publication: &Publication) -> Self {
        Suspens {
            recu: true,
            envoye_le: publication.envoye_le,
            en_doute_depuis: maintenant(),
            ..self
        }
    }

    fn est_vieux(&self) -> bool {
        maintenant().saturating_sub(self.en_doute_depuis) > SECONDES_DE_DOUTE
    }

    pub fn en_retard(&self, page: &Details) -> bool {
        page.trouve
            && self.envoye_le.is_some_and(|le| page.maj_le <= le)
            && !page.est_la_notre(&self.metadonnees, self.maj_le_avant)
            && !self.est_vieux()
    }
}

impl Moteur {
    pub(crate) fn regler_suspens(&self, fiche: &Fiche, details: &Details) -> bool {
        let Some(suspens) = fiche.etat.lock().suspens.clone() else {
            return false;
        };
        if details.est_la_notre(&suspens.metadonnees, suspens.maj_le_avant) {
            self.journal.note(format!(
                "{}: the upload without an answer is online",
                fiche.id
            ));
            if let Err(e) = self.adopter(fiche, &suspens, details.maj_le) {
                self.journal.erreur(format!("{}: {e}", fiche.id));
                return false;
            }
            return true;
        }
        let change = details.trouve && details.maj_le != suspens.maj_le_avant;
        if (change && !suspens.en_retard(details)) || suspens.est_vieux() {
            fiche.etat.lock().suspens = None;
            self.effacer_travail(&suspens.travail);
        }
        false
    }
}
