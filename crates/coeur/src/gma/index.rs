use super::lecture::Gma;
use super::VERSION;
use crate::regles;
use crate::types::Fichier;
use std::collections::HashMap;
use std::io::{self, BufRead, Read};
use std::path::PathBuf;

const FICHIERS_MAX: usize = 500_000;
const TEXTE_MAX: usize = 1024 * 1024;
const CHEMIN_MAX: usize = 4096;

pub(super) enum Defaut {
    Disque(io::Error),
    Abime,
    Chemin(String, &'static str),
}

impl From<io::Error> for Defaut {
    fn from(e: io::Error) -> Self {
        Defaut::Disque(e)
    }
}

pub(super) struct Lecteur<R> {
    flux: R,
    position: u64,
}

impl<R: BufRead> Lecteur<R> {
    pub(super) fn nouveau(flux: R) -> Self {
        Self { flux, position: 0 }
    }

    fn octets<const N: usize>(&mut self) -> Result<[u8; N], Defaut> {
        let mut octets = [0; N];
        self.flux.read_exact(&mut octets)?;
        self.position += N as u64;
        Ok(octets)
    }

    fn texte(&mut self, max: usize) -> Result<String, Defaut> {
        let mut octets = Vec::new();
        (&mut self.flux)
            .take(max as u64 + 1)
            .read_until(0, &mut octets)?;
        self.position += octets.len() as u64;
        if octets.pop() != Some(0) {
            return Err(Defaut::Abime);
        }
        Ok(String::from_utf8(octets)
            .unwrap_or_else(|e| e.into_bytes().into_iter().map(char::from).collect()))
    }

    pub(super) fn lire(&mut self, taille: u64) -> Result<Gma, Defaut> {
        if &self.octets::<4>()? != b"GMAD" {
            return Err(Defaut::Abime);
        }
        let [version] = self.octets()?;
        if !(1..=VERSION).contains(&version) {
            return Err(Defaut::Abime);
        }
        self.octets::<8>()?;
        let date = u64::from_le_bytes(self.octets()?);
        if version > 1 {
            let mut requis = 0;
            while !self.texte(TEXTE_MAX)?.is_empty() {
                requis += 1;
                if requis > 1000 {
                    return Err(Defaut::Abime);
                }
            }
        }
        let titre = self.texte(TEXTE_MAX)?;
        self.texte(TEXTE_MAX)?;
        let auteur = self.texte(TEXTE_MAX)?;
        self.octets::<4>()?;

        let mut fichiers: Vec<Fichier> = Vec::new();
        let mut rangs = HashMap::new();
        while u32::from_le_bytes(self.octets()?) != 0 {
            if fichiers.len() >= FICHIERS_MAX {
                return Err(Defaut::Abime);
            }
            let chemin = regles::normaliser(&self.texte(CHEMIN_MAX)?);
            if let Err(raison) = regles::verifier_chemin(&chemin) {
                return Err(Defaut::Chemin(chemin, raison.raison()));
            }
            let taille = i64::from_le_bytes(self.octets()?);
            let taille = u64::try_from(taille).map_err(|_| Defaut::Abime)?;
            let crc = u32::from_le_bytes(self.octets()?);
            if rangs.insert(chemin.clone(), fichiers.len()).is_some() {
                return Err(Defaut::Chemin(chemin, "two files have this name"));
            }
            fichiers.push(Fichier {
                chemin,
                taille,
                crc,
            });
        }
        for fichier in &fichiers {
            let mut parent = fichier.chemin.as_str();
            while let Some((dossier, _)) = parent.rsplit_once('/') {
                if rangs.contains_key(dossier) {
                    let raison = "a file and a folder have this name";
                    return Err(Defaut::Chemin(dossier.to_owned(), raison));
                }
                parent = dossier;
            }
        }
        let mut fin = self.position;
        let mut positions = Vec::with_capacity(fichiers.len());
        for fichier in &fichiers {
            positions.push(fin);
            fin = fin.checked_add(fichier.taille).ok_or(Defaut::Abime)?;
        }
        if fin > taille {
            return Err(Defaut::Abime);
        }
        let chemin = PathBuf::new();
        Ok(Gma {
            chemin,
            titre,
            auteur,
            date,
            taille,
            fichiers,
            positions,
            rangs,
            fin,
        })
    }
}
