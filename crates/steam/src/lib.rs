mod atelier;
pub mod demo;
mod erreur;
mod fichiers;
mod journal;
mod lien;
mod masque;
mod moteur;
mod pilote;
mod reel;
mod reprises;
pub mod separe;
pub mod simule;
mod sonde;
mod types;

pub use atelier::Atelier;
pub use erreur::{Cas, Code, ErreurSteam, Pendant, Resultat, Seul};
pub use fichiers::preparer_image;
pub use lien::lire_lien;
pub use masque::Masque;
pub use reprises::{
    creer_avec_reprises, publier_avec_reprises, retrouver_creation, telecharger_avec_reprises,
    Etape, Politique,
};
pub use separe::{servir, AtelierSepare};
pub use simule::AtelierSimule;
pub use types::*;

use moteur::Moteur;
use std::path::PathBuf;

// ─── Délégation ──────────────────────────────────────────────────────────────────────────────────

macro_rules! confier_au_moteur {
    ($type:ty) => {
        impl crate::moteur::Service for $type {
            fn moteur(&self) -> &crate::moteur::Moteur {
                &self.moteur
            }
        }

        impl crate::Atelier for $type {
            fn etat(&self) -> crate::EtatSteam {
                self.moteur.etat()
            }
            fn derniere_erreur(&self) -> Option<crate::ErreurSteam> {
                self.moteur.derniere_erreur()
            }
            fn heure(&self) -> Option<u64> {
                self.moteur.heure()
            }
            fn details(&self, ids: &[crate::Id]) -> crate::Resultat<Vec<crate::Details>> {
                self.moteur.details(ids)
            }
            fn avec_enfants(&self, ids: &[crate::Id]) -> crate::Resultat<Vec<crate::Details>> {
                self.moteur.avec_enfants(ids)
            }
            fn mes_items(&self) -> crate::Resultat<Vec<crate::Details>> {
                self.moteur.mes_items()
            }
            fn presence(&self, en_ligne: &crate::Details) -> crate::Resultat<crate::Presence> {
                self.moteur.presence(en_ligne)
            }
            fn telecharger(
                &self,
                id: crate::Id,
                suivi: &mut dyn FnMut(crate::Avancement),
                annulation: &crate::Annulation,
            ) -> crate::Resultat<crate::Telechargement> {
                self.moteur.telecharger(id, suivi, annulation)
            }
            fn publier(
                &self,
                envoi: &crate::Envoi,
                suivi: &mut dyn FnMut(crate::Avancement),
            ) -> crate::Resultat<crate::Publication> {
                self.moteur.publier(envoi, suivi)
            }
            fn modifier(
                &self,
                modification: &crate::Modification,
            ) -> crate::Resultat<crate::Details> {
                self.moteur.modifier(modification)
            }
            fn creer(
                &self,
                creation: &crate::Creation,
                suivi: &mut dyn FnMut(crate::Avancement),
            ) -> crate::Resultat<crate::Publication> {
                self.moteur.creer(creation, suivi)
            }
        }
    };
}
pub(crate) use confier_au_moteur;

// ─── Vrai Steam ──────────────────────────────────────────────────────────────────────────────────

pub struct AtelierSteam {
    moteur: Moteur,
}

impl AtelierSteam {
    pub fn demarrer(travail: impl Into<PathBuf>) -> Self {
        Self::avec_delais(travail, Delais::default())
    }

    pub fn avec_delais(travail: impl Into<PathBuf>, delais: Delais) -> Self {
        let pilote = Box::new(reel::PiloteReel::default());
        AtelierSteam {
            moteur: Moteur::demarrer(pilote, delais, travail.into()),
        }
    }
}

confier_au_moteur!(AtelierSteam);
