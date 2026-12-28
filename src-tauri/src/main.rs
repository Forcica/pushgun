#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anciens_noms;
mod assistant;
mod choisies;
mod commandes;
mod fenetre;
mod lancement;
mod mises_a_jour;
mod place;
mod relais;
mod sans_fenetre;
#[cfg(windows)]
mod windows;

fn main() {
    coeur::garde::arreter_sur_panique();
    steam::servir();
    lancement::lancer();
}

#[cfg(test)]
mod programmes;
