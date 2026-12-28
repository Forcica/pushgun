#[allow(dead_code)]
#[macro_use]
#[path = "../scene/mod.rs"]
mod scene;

mod boite;
mod canal;
mod issues;
mod noms;
mod outils;
mod retraits;

fn main() {
    scene::lancer(&[
        retraits::TESTS,
        boite::TESTS,
        issues::TESTS,
        noms::TESTS,
        canal::TESTS,
    ]);
}
