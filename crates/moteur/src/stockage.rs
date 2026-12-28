use coeur::{Erreur, Langue, Resultat};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

const FORMAT: u32 = 1;

#[derive(Serialize, Deserialize)]
struct Enveloppe<T> {
    format: u32,
    contenu: T,
}

#[derive(Deserialize)]
struct Format {
    format: u32,
}

#[derive(Debug)]
pub enum Lecture<T> {
    Absent,
    Abime,
    Bon(T),
}

impl<T> Lecture<T> {
    pub fn bon(self) -> Option<T> {
        match self {
            Lecture::Bon(valeur) => Some(valeur),
            _ => None,
        }
    }
}

pub fn lire<T: DeserializeOwned>(chemin: &Path) -> Resultat<Lecture<T>> {
    let octets = match fs::read(chemin) {
        Ok(octets) => octets,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Lecture::Absent),
        Err(e) => return Err(Erreur::lecture(chemin.display().to_string(), &e)),
    };
    if serde_json::from_slice::<Format>(&octets).is_ok_and(|f| f.format > FORMAT) {
        return Err(Erreur::simple("outil_ancien_reglages"));
    }
    match serde_json::from_slice::<Enveloppe<T>>(&octets) {
        Ok(lu) => Ok(Lecture::Bon(lu.contenu)),
        Err(_) => {
            let _ = fs::rename(chemin, chemin.with_extension("abime"));
            Ok(Lecture::Abime)
        }
    }
}

pub fn langue_gardee(donnees: &Path) -> Option<Langue> {
    let octets = fs::read(donnees.join("reglages.json")).ok()?;
    let lus: serde_json::Value = serde_json::from_slice(&octets).ok()?;
    Langue::nommee(lus["contenu"]["langue"].as_str()?)
}

pub fn ecrire<T: Serialize>(chemin: &Path, contenu: &T) -> Resultat<()> {
    let enveloppe = Enveloppe {
        format: FORMAT,
        contenu,
    };
    let octets =
        serde_json::to_vec_pretty(&enveloppe).map_err(|e| Erreur::inattendu(e.to_string()))?;
    coeur::ecrire_atomique(chemin, &octets)
}

pub fn meme_contenu(a: &Path, b: &Path) -> io::Result<bool> {
    let (mut a, mut b) = (File::open(a)?, File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut de_a, mut de_b) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let lus = a.read(&mut de_a)?;
        if lus == 0 {
            return Ok(true);
        }
        if b.read_exact(&mut de_b[..lus]).is_err() || de_a[..lus] != de_b[..lus] {
            return Ok(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lecture_prudente() {
        let bac = tempfile::tempdir().unwrap();
        let chemin = bac.path().join("a/b.json");
        assert!(matches!(lire::<Vec<u8>>(&chemin), Ok(Lecture::Absent)));
        ecrire(&chemin, &vec![1u8, 2]).unwrap();
        assert_eq!(lire::<Vec<u8>>(&chemin).unwrap().bon(), Some(vec![1, 2]));
        fs::write(&chemin, "{\"format\":1,\"conte").unwrap();
        assert!(matches!(lire::<Vec<u8>>(&chemin), Ok(Lecture::Abime)));
        assert!(!chemin.exists() && chemin.with_extension("abime").exists());
        fs::write(&chemin, "{\"format\":9}").unwrap();
        assert!(lire::<Vec<u8>>(&chemin)
            .unwrap_err()
            .est("outil_ancien_reglages"));
        assert!(chemin.exists(), "un fichier plus récent reste intact");
    }
}
