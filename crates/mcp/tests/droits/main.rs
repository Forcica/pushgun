#[allow(dead_code)]
#[macro_use]
#[path = "../scene/mod.rs"]
mod scene;

mod actions;
mod canal;
mod journal;
mod niveaux;
mod publier;

fn main() {
    scene::lancer(&[
        niveaux::TESTS,
        publier::TESTS,
        actions::TESTS,
        canal::TESTS,
        journal::TESTS,
    ]);
}
