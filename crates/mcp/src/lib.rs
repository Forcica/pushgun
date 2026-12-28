#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod actions;
mod assistant;
mod canal;
mod discret;
mod gestes;
mod lectures;
mod lignes;
mod outils;
mod ouverture;
mod serveur;
mod soucis;
mod suivis;
mod traducteur;
mod vues;

pub use assistant::{Assistant, Delais, Ecran, Etat, Niveau};
pub use canal::{ecrire, lire, Adresse, Appel, Bonjour, Flux, Reponse, PROTOCOLE, REPONSE_MAX};
pub use ouverture::lancer;
pub use serveur::Serveur;
pub use traducteur::{configuration, traduire, Traduction};
