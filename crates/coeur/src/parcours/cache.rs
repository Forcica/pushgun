use super::FichierLocal;
use crate::{disque, Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

const FORMAT_CACHE: u32 = 1;

#[derive(Debug, Default)]
pub struct Cache {
    fichier: Option<PathBuf>,
    dossier: String,
    pub(super) entrees: HashMap<String, (u64, i64, u32)>,
    pub(super) modifie: bool,
}

#[derive(Serialize, Deserialize)]
struct CacheEcrit {
    format: u32,
    dossier: String,
    entrees: HashMap<String, (u64, i64, u32)>,
}

impl Cache {
    pub fn ouvrir(fichier: &Path, dossier: &Path) -> Self {
        let fichier = disque::absolu(fichier);
        let dossier = disque::afficher(&disque::absolu(dossier));
        let entrees = fs::read(&fichier)
            .ok()
            .and_then(|octets| serde_json::from_slice::<CacheEcrit>(&octets).ok())
            .filter(|lu| lu.format == FORMAT_CACHE && lu.dossier == dossier)
            .map(|lu| lu.entrees)
            .unwrap_or_default();
        Self {
            fichier: Some(fichier),
            dossier,
            entrees,
            modifie: false,
        }
    }

    pub fn en_memoire() -> Self {
        Self::default()
    }

    pub fn enregistrer(&mut self) -> Resultat<()> {
        let Some(fichier) = self.fichier.as_ref().filter(|_| self.modifie) else {
            return Ok(());
        };
        let ecrit = CacheEcrit {
            format: FORMAT_CACHE,
            dossier: self.dossier.clone(),
            entrees: std::mem::take(&mut self.entrees),
        };
        let octets = serde_json::to_vec(&ecrit);
        self.entrees = ecrit.entrees;
        let octets = octets.map_err(|e| Erreur::ecriture(disque::afficher(fichier), &e.into()))?;
        disque::ecrire_atomique(fichier, &octets)?;
        self.modifie = false;
        Ok(())
    }

    pub fn vider(&mut self) {
        self.modifie = true;
        self.entrees.clear();
    }

    pub(super) fn chercher(&self, fichier: &FichierLocal) -> Option<u32> {
        let (taille, date, crc) = *self.entrees.get(&fichier.chemin)?;
        (taille == fichier.taille && date == fichier.date).then_some(crc)
    }

    pub(super) fn remplacer(&mut self, entrees: HashMap<String, (u64, i64, u32)>) {
        if self.entrees != entrees {
            self.entrees = entrees;
            self.modifie = true;
        }
    }
}
