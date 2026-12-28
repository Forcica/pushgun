use coeur::gma::{self, EnTete, Entree, Source};
use coeur::types::Fichier;
use coeur::Suivi;
use std::collections::BTreeMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

pub type Photo = BTreeMap<String, Vec<u8>>;

pub fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub fn ecrire_gma(contenu: &Photo) -> (Vec<u8>, Vec<Fichier>) {
    let bac = tempfile::tempdir().unwrap();
    let entrees: Vec<Entree> = contenu
        .iter()
        .enumerate()
        .map(|(rang, (chemin, octets))| {
            let source = bac.path().join(rang.to_string());
            fs::write(&source, octets).unwrap();
            Entree {
                fichier: Fichier {
                    chemin: chemin.clone(),
                    taille: octets.len() as u64,
                    crc: crc32fast::hash(octets),
                },
                source: Source::Disque(source),
            }
        })
        .collect();
    let vers = bac.path().join("x.gma");
    let ecrit = gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
    (fs::read(vers).unwrap(), ecrit.fichiers)
}
