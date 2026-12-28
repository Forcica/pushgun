#[allow(dead_code)]
#[macro_use]
#[path = "../scene/mod.rs"]
mod scene;

mod compte;
mod modeles;
mod taille;
mod verification;

fn main() {
    scene::lancer(&[taille::TESTS, modeles::TESTS, verification::TESTS]);
}
