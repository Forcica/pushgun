#[macro_use]
#[path = "../commun/lanceur.rs"]
mod lanceur;
#[allow(dead_code)]
#[path = "../commun/mod.rs"]
mod commun;
#[path = "../commun/ensemble.rs"]
mod ensemble;
#[path = "../commun/hasard.rs"]
mod hasard;

mod collection;
mod deux_personnes;
mod monde;
mod retirer;
mod suites;
mod tache;

fn main() {
    steam::servir();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    lanceur::lancer(
        &arguments,
        &[
            collection::TESTS,
            deux_personnes::TESTS,
            retirer::TESTS,
            suites::TESTS,
            tache::TESTS,
        ],
    );
}
