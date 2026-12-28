use super::Moteur;
use crate::reglages::ReglagesGardes;
use crate::{ancien_outil, erreurs, stockage};
use coeur::types::{Content, Demarrage, Etat, Reglages, Steam, Version};
use coeur::{Erreur, Langue, Resultat};
use std::fs;
use std::path::PathBuf;
use steam::{Atelier, EtatSteam};

impl Moteur {
    pub fn demarrage(&self) -> Demarrage {
        let reprises = self.attendre_depart();
        let premier = !self.donnees.join("liens.json").exists();
        if premier && self.reglages.lock().dossiers.is_empty() {
            let trouves = ancien_outil::dossiers(&self.liens_de_l_ancien_outil());
            let dossiers = trouves.iter().map(|d| d.display().to_string()).collect();
            if let Err(e) = self.changer_reglages(|r| r.dossiers = dossiers) {
                self.journal.erreur(format!("settings: {e}"));
            }
        }
        let reglages = self.lire_reglages();
        Demarrage {
            nom: self.nom.clone(),
            steam: steam_du_contrat(&self.atelier.etat()),
            premier_lancement: premier,
            reglages,
            version: self.version.clone(),
            limite: coeur::regles::LIMITE,
            langue_systeme: self.langue_systeme.code().to_owned(),
            reprises,
            lecture: self.lecture,
        }
    }

    pub(super) fn liens_de_l_ancien_outil(&self) -> Vec<(u64, PathBuf)> {
        self.ancien_outil
            .as_deref()
            .map(ancien_outil::lire)
            .unwrap_or_default()
    }

    pub fn lister_contents(&self) -> Vec<Content> {
        let mut contents: Vec<Content> = self
            .toutes()
            .iter()
            .map(|fiche| {
                let etat = fiche.etat.lock();
                let mut content = etat.content.clone();
                if !etat.verifie && content.etat != Etat::Inconnu {
                    content.etat = Etat::Verification;
                }
                content.image = self.image(fiche.item);
                content
            })
            .collect();
        contents.extend(self.contents_distants());
        contents.sort_by_cached_key(|c| (c.nom.to_lowercase(), c.id.clone()));
        contents
    }

    pub fn historique(&self, id: &str) -> Resultat<Vec<Version>> {
        Ok(self.fiche(id)?.etat.lock().historique())
    }

    pub fn dossier(&self, id: &str) -> Resultat<PathBuf> {
        let dossier = self.fiche(id)?.dossier();
        if dossier.is_dir() {
            Ok(dossier)
        } else {
            Err(Erreur::dossier_absent(&dossier))
        }
    }

    pub fn dossier_des_sauvegardes(&self) -> Resultat<PathBuf> {
        let dossier = self.sauvegardes.racine().to_path_buf();
        fs::create_dir_all(&dossier)
            .map_err(|e| Erreur::ecriture(dossier.display().to_string(), &e))?;
        Ok(dossier)
    }

    pub fn adresses(&self, id: &str) -> Resultat<steam::Adresses> {
        let item = id.parse().map_err(|_| erreurs::inconnu())?;
        Ok(self.atelier.adresses(item))
    }

    // ─── Réglages ────────────────────────────────────────────────────────────────────────────────

    pub fn langue(&self) -> Langue {
        let voulue = self.reglages.lock().langue.clone();
        voulue
            .and_then(|code| Langue::nommee(&code))
            .unwrap_or(self.langue_systeme)
    }

    pub fn lire_reglages(&self) -> Reglages {
        let configure = self.coffre.lire().is_some();
        self.reglages.lock().vus(configure)
    }

    pub fn ecrire_reglages(&self, voulus: Reglages) -> Resultat<()> {
        let mut refus = Ok(());
        self.changer_reglages(|r| refus = r.appliquer(voulus))?;
        refus
    }

    pub(super) fn changer_reglages(
        &self,
        changement: impl FnOnce(&mut ReglagesGardes),
    ) -> Resultat<()> {
        let mut reglages = self.reglages.lock();
        let mut neufs = reglages.clone();
        changement(&mut neufs);
        if neufs != *reglages {
            stockage::ecrire(&self.donnees.join("reglages.json"), &neufs)?;
            *reglages = neufs;
        }
        Ok(())
    }
}

fn steam_du_contrat(etat: &EtatSteam) -> Steam {
    serde_json::to_value(etat)
        .and_then(serde_json::from_value)
        .unwrap_or_default()
}
