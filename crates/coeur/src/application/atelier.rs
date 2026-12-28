use super::Geste;
use crate::disque::{self, afficher, coupure};
use crate::etat::Base;
use crate::{regles, Erreur, Resultat, Verrou};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) const ATELIER: &str = ".recuperation";
pub(super) const JOURNAL: &str = "journal.json";
pub(super) const FORMAT: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Direction {
    Avancer,
    Reculer,
    Finie,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Journal {
    pub(super) format: u32,
    pub(super) direction: Direction,
    pub(super) id: String,
    pub(super) nom: String,
    pub(super) sauvegarde: Option<String>,
    pub(super) gestes: Vec<Geste>,
    pub(super) dossiers_crees: Vec<String>,
    pub(super) base: Option<Base>,
}

pub(super) struct Atelier {
    pub(super) dossier: PathBuf,
    pub(super) chemin: PathBuf,
    verrou: Verrou,
}

impl Atelier {
    pub(super) fn ouvrir(dossier: &Path) -> Resultat<Self> {
        let dossier = disque::absolu(dossier);
        if !dossier.is_dir() {
            return Err(Erreur::dossier_absent(&dossier));
        }
        let chemin = dossier.join(ATELIER);
        disque::creer_dossier(&chemin)?;
        let verrou = chemin.join("verrou");
        let verrou =
            Verrou::ouvrir(&verrou).map_err(|e| Erreur::ecriture(afficher(&verrou), &e))?;
        for attente in [0, 20, 50, 100, 200] {
            std::thread::sleep(Duration::from_millis(attente));
            if verrou.essayer().is_ok() {
                return Ok(Self {
                    dossier,
                    chemin,
                    verrou,
                });
            }
        }
        Err(Erreur::simple("deja_en_cours"))
    }

    pub(super) fn journal(&self) -> PathBuf {
        self.chemin.join(JOURNAL)
    }

    pub(super) fn nouveaux(&self) -> PathBuf {
        self.chemin.join("nouveaux")
    }

    pub(super) fn nouveau(&self, n: usize) -> PathBuf {
        self.nouveaux().join(n.to_string())
    }

    pub(super) fn anciens(&self) -> PathBuf {
        self.chemin.join("anciens")
    }

    pub(super) fn ancien(&self, n: usize) -> PathBuf {
        self.anciens().join(n.to_string())
    }

    pub(super) fn retour(&self) -> PathBuf {
        self.chemin.join("retour")
    }

    pub(super) fn ecrire_journal(&self, journal: &Journal) -> Resultat<()> {
        let octets = serde_json::to_vec(journal).map_err(|e| Erreur::inattendu(e.to_string()))?;
        disque::ecrire_atomique(&self.journal(), &octets)
    }

    pub(super) fn lire_journal(&self) -> Resultat<Option<Journal>> {
        let chemin = self.journal();
        let lu = disque::lire_si_present(&chemin);
        let Some(octets) = lu.map_err(|e| Erreur::lecture(afficher(&chemin), &e))? else {
            return Ok(None);
        };
        let journal = serde_json::from_slice::<Journal>(&octets).ok().filter(|j| {
            j.format == FORMAT
                && j.gestes
                    .iter()
                    .map(|g| &g.reel)
                    .chain(&j.dossiers_crees)
                    .all(|chemin| {
                        regles::verifier_chemin(chemin).is_ok() && !chemin.starts_with(ATELIER)
                    })
        });
        journal
            .map(Some)
            .ok_or_else(|| reprise_impossible(&afficher(&chemin)))
    }

    pub(super) fn renoncer(self, cause: Erreur) -> Erreur {
        let _ = disque::supprimer_si_present(&self.journal());
        self.fermer();
        cause
    }

    pub(super) fn vider(&self) {
        let _ = fs::remove_dir_all(self.nouveaux());
        let _ = fs::remove_dir_all(self.retour());
        coupure::point();
    }

    pub(super) fn terminer(self, mut journal: Journal) {
        if disque::supprimer_si_present(&self.journal()).is_err() {
            journal.direction = Direction::Finie;
            let _ = self.ecrire_journal(&journal);
            return;
        }
        self.fermer();
    }

    pub(super) fn fermer(self) {
        self.vider();
        let _ = fs::remove_dir_all(self.anciens());
        let _ = fs::remove_file(disque::avec_suffixe(&self.journal(), ".tmp"));
        let Self { chemin, verrou, .. } = self;
        drop(verrou);
        let _ = fs::remove_file(chemin.join("verrou"));
        let _ = fs::remove_dir(chemin);
    }
}

pub(super) const IMPOSSIBLE: &str = "reprise_impossible";

pub(super) fn reprise_impossible(chemin: &str) -> Erreur {
    Erreur::simple(IMPOSSIBLE).avec_chemin(chemin)
}
