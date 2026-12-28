#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

pub mod addons;
pub mod apercu;
mod application;
pub mod comparer;
pub mod controle;
mod disque;
pub mod doublons;
pub mod envoi;
pub mod erreur;
#[cfg(test)]
mod essais;
pub mod etat;
pub mod exclusions;
pub mod garde;
pub mod gma;
pub mod langue;
pub mod note;
pub mod parcours;
pub mod recuperer;
pub mod regles;
pub mod sauvegardes;
mod suivi;
pub mod types;
mod verrou;
pub mod version;
pub mod vignettes;

pub use disque::{ecrire_atomique, exiger_place, renommer};
pub use erreur::Erreur;
pub use langue::Langue;
pub use suivi::Suivi;
pub use types::Fichier;
pub use verrou::Verrou;

pub type Resultat<T> = Result<T, Erreur>;

#[cfg(doctest)]
#[doc = include_str!("../../../docs/API-COEUR.md")]
struct ExemplesDeLaDocumentation;
