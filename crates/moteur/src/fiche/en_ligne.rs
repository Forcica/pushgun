use super::EtatFiche;
use crate::erreurs;
use coeur::etat::Base;
use coeur::version::{self, EnLigne, Marque, Metadonnees};
use coeur::Erreur;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use steam::Details;

// ─── Ce que Steam a dit ──────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnLigneConnu {
    pub maj_le: u64,
    pub taille: u64,
    pub titre: String,
    pub metadonnees: Option<String>,
    pub introuvable: bool,
    #[serde(default)]
    pub proprietaire: Option<u64>,
}

impl EnLigneConnu {
    pub fn de(details: &Details) -> Self {
        EnLigneConnu {
            maj_le: details.maj_le,
            taille: details.taille,
            titre: details.titre.clone(),
            metadonnees: details.metadonnees.clone(),
            introuvable: !details.trouve,
            proprietaire: Some(details.proprietaire).filter(|p| *p != 0),
        }
    }

    pub fn fiche(&self) -> Option<Metadonnees> {
        Metadonnees::lire(self.metadonnees.as_deref()?)
    }

    pub fn marque(&self) -> Marque {
        Marque::de(self.fiche().as_ref())
    }

    pub fn est_la_version(&self, autre: &Self) -> bool {
        self.maj_le == autre.maj_le && self.marque() == autre.marque()
    }
}

// ─── Le fichier dans le cache de Steam ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GmaConnu {
    pub chemin: PathBuf,
    pub maj_le: u64,
    #[serde(default)]
    pub marque: Option<Marque>,
    taille: u64,
    date: u64,
}

fn signature(chemin: &Path) -> Option<(u64, u64)> {
    let infos = fs::metadata(chemin).ok().filter(|i| i.is_file())?;
    let date = infos.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((infos.len(), date.as_millis() as u64))
}

impl GmaConnu {
    pub fn nouveau(chemin: PathBuf, maj_le: u64, marque: Marque) -> Option<Self> {
        let (taille, date) = signature(&chemin)?;
        Some(GmaConnu {
            chemin,
            maj_le,
            marque: Some(marque),
            taille,
            date,
        })
    }

    pub fn est_intact(&self) -> bool {
        signature(&self.chemin) == Some((self.taille, self.date))
    }
}

// ─── La dernière version en ligne ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct VersionEnLigne {
    pub numero: u32,
    pub marque: Option<Marque>,
    pub liste: Arc<Base>,
}

impl VersionEnLigne {
    pub fn base(&self) -> Base {
        Base::nouvelle(self.numero, self.liste.maj_le, self.liste.fichiers.clone())
            .avec_marque(self.marque.clone())
    }
}

impl EtatFiche {
    pub fn version_en_ligne(&self) -> Option<VersionEnLigne> {
        Some(VersionEnLigne {
            numero: self.numero_en_ligne()?,
            marque: self.marque_en_ligne(),
            liste: self.liste_en_ligne()?.clone(),
        })
    }

    pub fn est_toujours_en_ligne(&self, version: &VersionEnLigne) -> bool {
        self.maj_en_ligne() == Some(version.liste.maj_le)
            && self.marque_en_ligne() == version.marque
    }

    pub fn maj_en_ligne(&self) -> Option<u64> {
        self.garde.en_ligne.as_ref().map(|l| l.maj_le)
    }

    pub fn marque_en_ligne(&self) -> Option<Marque> {
        self.garde.en_ligne.as_ref().map(EnLigneConnu::marque)
    }

    pub fn base_a_jour(&self) -> bool {
        self.base
            .as_ref()
            .is_some_and(|base| self.garde.en_ligne.is_none() || self.est_en_ligne(base))
    }

    pub fn est_en_ligne(&self, version: &Base) -> bool {
        self.maj_en_ligne()
            .is_some_and(|maj_le| version.est_la_version(maj_le, self.marque_en_ligne().as_ref()))
    }

    pub fn liste_en_ligne(&self) -> Option<&Arc<Base>> {
        if self.base_a_jour() {
            return self.base.as_ref();
        }
        self.vue.as_ref().filter(|vue| self.est_en_ligne(vue))
    }

    pub fn gma(&self) -> Option<&GmaConnu> {
        let marque = self.marque_en_ligne();
        self.garde
            .gma
            .as_ref()
            .filter(|g| Some(g.maj_le) == self.maj_en_ligne())
            .filter(|g| g.marque.is_none() || g.marque == marque)
            .filter(|g| g.est_intact())
    }

    pub fn hors_outil(&self) -> bool {
        let Some(en_ligne) = &self.garde.en_ligne else {
            return false;
        };
        let k = self.liste_en_ligne().map(|l| l.k.as_str());
        version::hors_outil(en_ligne.fiche().as_ref(), en_ligne.maj_le, k)
    }

    pub(super) fn base_recouverte(&self) -> bool {
        let fiche = self.garde.en_ligne.as_ref().and_then(|l| l.fiche());
        !self.hors_outil()
            && self
                .base
                .as_ref()
                .zip(fiche)
                .is_some_and(|(base, fiche)| base.est_recouverte_par(&fiche))
    }

    pub fn numero_en_ligne(&self) -> Option<u32> {
        let en_ligne = self.garde.en_ligne.as_ref()?;
        let fiche = en_ligne.fiche();
        let hors_outil = self.hors_outil();
        let connue = EnLigne {
            metadonnees: fiche.as_ref(),
            maj_le: en_ligne.maj_le,
            hors_outil,
        };
        let numero = version::numero_en_ligne(connue, self.base.as_deref());
        match (&self.base, numero) {
            (Some(base), Some(n)) if hors_outil && !self.base_a_jour() => {
                Some(n.max(base.version.saturating_add(1)))
            }
            (_, Some(n)) => Some(n),
            (_, None) => self.liste_en_ligne().map(|_| 1),
        }
    }

    pub fn auteur_en_ligne(&self) -> Option<String> {
        let fiche = self.garde.en_ligne.as_ref()?.fiche()?;
        (!self.hors_outil() && !fiche.auteur.is_empty()).then_some(fiche.auteur)
    }

    pub fn plus_recent(&self) -> Erreur {
        erreurs::plus_recent(self.auteur_en_ligne().as_deref(), self.numero_en_ligne())
    }

    pub fn historique(&self) -> Vec<coeur::types::Version> {
        let fiche = self.garde.en_ligne.as_ref().and_then(|l| l.fiche());
        let en_ligne = EnLigne {
            metadonnees: fiche.as_ref(),
            maj_le: self.maj_en_ligne().unwrap_or_default(),
            hors_outil: self.hors_outil(),
        };
        version::historique(en_ligne, self.base.as_deref())
    }
}
