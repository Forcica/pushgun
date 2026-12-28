#[path = "../commun/ensemble.rs"]
mod ensemble;
#[path = "../commun/fabrique.rs"]
mod fabrique;
#[path = "../commun/hasard.rs"]
mod hasard;

mod disque;
mod gestes;
mod monde;
mod naif;
mod pannes;
mod suite;

use monde::jouer_seul;
use std::collections::BTreeMap;
use std::time::Instant;
use suite::une_suite;

fn main() {
    steam::servir();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_some_and(|a| a == "--joueur") {
        return jouer_seul(&arguments[1..]);
    }
    ensemble::partir_ensemble();
    let graines = std::env::var("HASARD_GRAINES").unwrap_or("1..9".into());
    let (de, a) = graines.split_once("..").unwrap();
    let pas = std::env::var("HASARD_PAS").map_or(25, |p| p.parse().unwrap());
    let (de, a): (u64, u64) = (de.parse().unwrap(), a.parse().unwrap());
    let debut = Instant::now();
    let mut ratees = Vec::new();
    let mut faits = BTreeMap::new();
    for graine in de..a {
        let resultat = std::panic::catch_unwind(|| une_suite(graine, pas));
        match resultat {
            Ok(comptes) => {
                for (geste, n) in comptes {
                    *faits.entry(geste).or_insert(0) += n;
                }
            }
            Err(_) => {
                println!("GRAINE {graine} RATÉE");
                ratees.push(graine);
            }
        }
    }
    println!("gestes : {faits:?}");
    println!(
        "test result: {} suites de {pas} pas, {:?}, ratées : {ratees:?}",
        a - de,
        debut.elapsed()
    );
    std::process::exit(i32::from(!ratees.is_empty()));
}
