#[macro_use]
#[path = "../commun/lanceur.rs"]
mod lanceur;
#[path = "../commun/mod.rs"]
mod commun;
#[path = "../commun/ensemble.rs"]
mod ensemble;

mod a_plusieurs;
mod comparer;
mod coupures;
mod creer;
mod discord;
mod images;
mod interface;
mod liens;
mod mode_lecture;
mod ouvrir;
mod publier;
mod recuperer;

use std::path::Path;

fn main() {
    steam::servir();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_some_and(|a| a == "--application") {
        return coupures::application(Path::new(&arguments[1]), &arguments[2]);
    }
    lanceur::lancer(
        &arguments,
        &[
            a_plusieurs::TESTS,
            comparer::TESTS,
            coupures::TESTS,
            creer::TESTS,
            discord::TESTS,
            images::TESTS,
            interface::TESTS,
            liens::TESTS,
            mode_lecture::TESTS,
            ouvrir::TESTS,
            publier::TESTS,
            recuperer::TESTS,
        ],
    );
}
