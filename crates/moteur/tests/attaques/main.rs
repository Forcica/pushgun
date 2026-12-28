#[macro_use]
#[path = "../commun/lanceur.rs"]
mod lanceur;
#[allow(dead_code)]
#[path = "../commun/mod.rs"]
mod commun;
#[path = "../commun/ensemble.rs"]
mod ensemble;

mod creation;
mod discord;
mod disque_plein;
mod dossiers;
mod envoi;
mod fiche;
mod outils;

fn main() {
    steam::servir();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    lanceur::lancer(
        &arguments,
        &[
            creation::TESTS,
            discord::TESTS,
            disque_plein::TESTS,
            dossiers::TESTS,
            envoi::TESTS,
            fiche::TESTS,
        ],
    );
}
