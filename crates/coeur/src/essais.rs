use crate::regles;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

pub struct Bac(PathBuf);

impl Bac {
    pub fn nouveau() -> Self {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let nom = format!(
            "coeur-{}-{}",
            std::process::id(),
            NUMERO.fetch_add(1, Ordering::Relaxed)
        );
        let memoire = PathBuf::from("/dev/shm");
        let parent = if memoire.is_dir() {
            memoire
        } else {
            std::env::temp_dir()
        };
        let dossier = parent.join(nom);
        let _ = fs::remove_dir_all(&dossier);
        fs::create_dir_all(&dossier).unwrap();
        Self(dossier)
    }

    pub fn chemin(&self, nom: &str) -> PathBuf {
        self.0.join(nom)
    }
}

impl Drop for Bac {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn poser(dossier: &Path, chemin: &str, octets: &[u8]) {
    let vers = dossier.join(chemin);
    fs::create_dir_all(vers.parent().unwrap()).unwrap();
    fs::write(vers, octets).unwrap();
}

pub fn vieillir(chemin: &Path, secondes: u64) {
    let fichier = fs::OpenOptions::new().write(true).open(chemin).unwrap();
    fichier
        .set_modified(SystemTime::now() - Duration::from_secs(secondes))
        .unwrap();
}

pub fn photo(dossier: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visiter(racine: &Path, dossier: &Path, sortie: &mut BTreeMap<String, Vec<u8>>) {
        for entree in fs::read_dir(dossier).unwrap() {
            let chemin = entree.unwrap().path();
            if chemin.is_dir() {
                visiter(racine, &chemin, sortie);
            } else {
                let nom = chemin
                    .strip_prefix(racine)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .to_owned();
                let nom = if cfg!(windows) {
                    regles::normaliser(&nom)
                } else {
                    nom
                };
                sortie.insert(nom, fs::read(&chemin).unwrap());
            }
        }
    }
    let mut sortie = BTreeMap::new();
    if dossier.exists() {
        visiter(dossier, dossier, &mut sortie);
    }
    sortie
}

pub struct Hasard(u64);

impl Hasard {
    pub fn nouveau(graine: u64) -> Self {
        Self(graine.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    pub fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    pub fn sous(&mut self, limite: u64) -> u64 {
        self.suivant() % limite
    }

    pub fn octets(&mut self, longueur: usize) -> Vec<u8> {
        (0..longueur).map(|_| self.suivant() as u8).collect()
    }
}

pub fn wav(frequence: u32, canaux: u16, echantillons: impl Iterator<Item = i16>) -> Vec<u8> {
    let donnees: Vec<u8> = echantillons.flat_map(i16::to_le_bytes).collect();
    let taille = donnees.len() as u32;
    let mut o = b"RIFF".to_vec();
    o.extend((36 + taille).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.extend(canaux.to_le_bytes());
    o.extend(frequence.to_le_bytes());
    o.extend((frequence * u32::from(canaux) * 2).to_le_bytes());
    o.extend((canaux * 2).to_le_bytes());
    o.extend(16u16.to_le_bytes());
    o.extend(b"data");
    o.extend(taille.to_le_bytes());
    o.extend(donnees);
    o
}

pub fn modele(version: u32, noms: &[&str], dossiers: &[&str]) -> Vec<u8> {
    const ENTETE: usize = 408;
    let mut o = b"IDST".to_vec();
    o.extend(version.to_le_bytes());
    o.resize(ENTETE, 0);
    let ecrire = |o: &mut Vec<u8>, position: usize, valeur: usize| {
        o[position..position + 4].copy_from_slice(&(valeur as u32).to_le_bytes());
    };
    let table = ENTETE;
    let table_des_dossiers = table + noms.len() * 64;
    for (position, valeur) in [
        (204, noms.len()),
        (208, table),
        (212, dossiers.len()),
        (216, table_des_dossiers),
    ] {
        ecrire(&mut o, position, valeur);
    }
    o.resize(table_des_dossiers + dossiers.len() * 4, 0);
    for (rang, nom) in noms.iter().enumerate() {
        let structure = table + rang * 64;
        let ici = o.len();
        ecrire(&mut o, structure, ici - structure);
        o.extend(nom.as_bytes());
        o.push(0);
    }
    for (rang, dossier) in dossiers.iter().enumerate() {
        let ici = o.len();
        ecrire(&mut o, table_des_dossiers + rang * 4, ici);
        o.extend(dossier.as_bytes());
        o.push(0);
    }
    let taille = o.len();
    ecrire(&mut o, 76, taille);
    o
}
