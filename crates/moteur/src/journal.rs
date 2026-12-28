use parking_lot::Mutex;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

const TAILLE_MAX: u64 = 2_500_000;

pub struct Journal {
    chemin: PathBuf,
    sortie: Mutex<Option<(File, u64)>>,
}

impl Journal {
    pub fn dans(dossier: &Path) -> Self {
        Journal {
            chemin: dossier.join("journal.txt"),
            sortie: Mutex::new(None),
        }
    }

    pub fn chemin(&self) -> &Path {
        &self.chemin
    }

    pub fn note(&self, texte: impl Display) {
        self.ecrire(' ', &texte.to_string());
    }

    pub fn erreur(&self, texte: impl Display) {
        self.ecrire('!', &texte.to_string());
    }

    fn ecrire(&self, marque: char, texte: &str) {
        let date = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let ligne = format!("{date} {marque} {}\r\n", texte.replace(['\r', '\n'], " "));
        let mut sortie = self.sortie.lock();
        if sortie.as_ref().is_some_and(|(_, t)| *t > TAILLE_MAX) {
            *sortie = None;
            let _ = fs::rename(&self.chemin, self.chemin.with_extension("ancien.txt"));
        }
        if sortie.is_none() {
            *sortie = self.ouvrir();
        }
        if let Some((fichier, taille)) = sortie.as_mut() {
            if fichier.write_all(ligne.as_bytes()).is_ok() {
                *taille += ligne.len() as u64;
            }
        }
    }

    fn ouvrir(&self) -> Option<(File, u64)> {
        if let Some(dossier) = self.chemin.parent() {
            fs::create_dir_all(dossier).ok()?;
        }
        let fichier = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.chemin)
            .ok()?;
        let taille = fichier.metadata().map_or(0, |m| m.len());
        Some((fichier, taille))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deux_fichiers_au_plus() {
        let bac = tempfile::tempdir().unwrap();
        let journal = Journal::dans(bac.path());
        let long = "x".repeat(200_000);
        for n in 0..60 {
            journal.note(format!("ligne {n}\nsuite {long}"));
        }
        let fichiers: Vec<u64> = fs::read_dir(bac.path())
            .unwrap()
            .map(|e| e.unwrap().metadata().unwrap().len())
            .collect();
        assert_eq!(fichiers.len(), 2);
        assert!(fichiers.iter().sum::<u64>() < 5_500_000);
        let texte = fs::read_to_string(journal.chemin()).unwrap();
        assert!(texte.contains("ligne 59 suite"));
    }
}
