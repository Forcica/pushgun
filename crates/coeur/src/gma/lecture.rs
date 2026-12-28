use super::ecriture::Source;
use super::index::{Defaut, Lecteur};
use crate::disque::{self, afficher};
use crate::suivi::{Compteur, Suivi};
use crate::types::{Contenu, Fichier};
use crate::{Erreur, Resultat};
use rayon::prelude::*;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Gma {
    pub chemin: PathBuf,
    pub titre: String,
    pub auteur: String,
    pub date: u64,
    pub taille: u64,
    pub(super) fichiers: Vec<Fichier>,
    pub(super) positions: Vec<u64>,
    pub(super) rangs: HashMap<String, usize>,
    pub(super) fin: u64,
}

impl Gma {
    pub fn ouvrir(chemin: &Path) -> Resultat<Gma> {
        let chemin = disque::absolu(chemin);
        let lecture = |e: io::Error| Erreur::lecture(afficher(&chemin), &e);
        let fichier = File::open(&chemin).map_err(lecture)?;
        let taille = fichier.metadata().map_err(lecture)?.len();
        let mut lecteur = Lecteur::nouveau(BufReader::with_capacity(disque::BLOC, fichier));
        let mut gma = lecteur.lire(taille).map_err(|defaut| match defaut {
            Defaut::Disque(e) if e.kind() != io::ErrorKind::UnexpectedEof => lecture(e),
            Defaut::Disque(_) | Defaut::Abime => Erreur::telechargement_abime(),
            Defaut::Chemin(chemin, raison) => chemin_refuse(&chemin, raison),
        })?;
        gma.chemin = chemin;
        Ok(gma)
    }

    pub fn fichiers(&self) -> &[Fichier] {
        &self.fichiers
    }

    pub fn trouver(&self, chemin: &str) -> Option<&Fichier> {
        self.fichiers.get(*self.rangs.get(chemin)?)
    }

    pub fn source(&self, chemin: &str) -> Option<Source> {
        let position = *self.positions.get(*self.rangs.get(chemin)?)?;
        Some(Source::Gma {
            archive: self.chemin.clone(),
            position,
        })
    }

    // ─── Contenus ────────────────────────────────────────────────────────────────────────────────

    pub fn lire(&self, chemin: &str, max: u64) -> Resultat<Option<Vec<u8>>> {
        let mut flux = self.flux(chemin)?;
        if flux.fichier.taille > max {
            return Ok(None);
        }
        let mut octets = Vec::with_capacity(flux.fichier.taille as usize);
        flux.lecture
            .read_to_end(&mut octets)
            .map_err(|e| Erreur::lecture(chemin, &e))?;
        let lu = Contenu {
            taille: octets.len() as u64,
            crc: crc32fast::hash(&octets),
        };
        flux.verifier(lu)?;
        Ok(Some(octets))
    }

    pub(crate) fn lire_debut(&self, chemin: &str, max: u64) -> Resultat<Vec<u8>> {
        let mut octets = Vec::new();
        self.flux(chemin)?
            .lecture
            .take(max)
            .read_to_end(&mut octets)
            .map_err(|e| Erreur::lecture(chemin, &e))?;
        Ok(octets)
    }

    pub(crate) fn lire_morceau(&self, chemin: &str, debut: u64, octets: u64) -> Resultat<Vec<u8>> {
        let mut lecture = self.flux(chemin)?.lecture;
        let reste = lecture.limit().saturating_sub(debut).min(octets);
        let mut lire = || {
            let archive = lecture.get_mut();
            archive.seek_relative(i64::try_from(debut).map_err(io::Error::other)?)?;
            let mut lus = Vec::new();
            archive.take(reste).read_to_end(&mut lus).map(|_| lus)
        };
        lire().map_err(|e| Erreur::lecture(chemin, &e))
    }

    pub fn extraire(&self, chemin: &str, vers: &Path) -> Resultat<Contenu> {
        self.extraire_en_comptant(chemin, vers, &|_| Ok(()))
    }

    pub(crate) fn extraire_en_comptant(
        &self,
        chemin: &str,
        vers: &Path,
        compte: &dyn Fn(u64) -> Resultat<()>,
    ) -> Resultat<Contenu> {
        let mut flux = self.flux(chemin)?;
        let copie = disque::copier(&mut flux.lecture, vers, compte, chemin);
        copie
            .and_then(|contenu| flux.verifier(contenu))
            .inspect_err(|_| {
                let _ = fs::remove_file(vers);
            })
    }

    // ─── Vérifications ───────────────────────────────────────────────────────────────────────────

    pub fn est_identique(&self, chemin: &str, sur_disque: &Path) -> Resultat<bool> {
        let mut flux = self.flux(chemin)?;
        let lecture = |e: io::Error| Erreur::lecture(afficher(sur_disque), &e);
        let mut autre = File::open(sur_disque).map_err(lecture)?;
        if autre.metadata().map_err(lecture)?.len() != flux.fichier.taille {
            return Ok(false);
        }
        let (mut a, mut b) = (vec![0; disque::BLOC], vec![0; disque::BLOC]);
        loop {
            let n = disque::remplir(&mut flux.lecture, &mut a)
                .map_err(|e| Erreur::lecture(chemin, &e))?;
            let m = disque::remplir(&mut autre, &mut b).map_err(lecture)?;
            if a[..n] != b[..m] {
                return Ok(false);
            }
            if n == 0 {
                return Ok(true);
            }
        }
    }

    pub fn verifier(&self, suivi: Suivi) -> Resultat<Vec<String>> {
        let compteur = Compteur::nouveau(suivi, self.fichiers.iter().map(|f| f.taille).sum());
        let abimes = self
            .fichiers
            .par_iter()
            .map(|fichier| {
                let mut flux = self.flux(&fichier.chemin)?;
                let lu = disque::mesurer(
                    &mut flux.lecture,
                    |e| Erreur::lecture(fichier.chemin.as_str(), &e),
                    |octets| compteur.avancer(octets.len() as u64),
                )?;
                Ok((lu != fichier.contenu()).then(|| fichier.chemin.clone()))
            })
            .collect::<Resultat<Vec<_>>>()?;
        Ok(abimes.into_iter().flatten().collect())
    }

    pub fn crc_final_juste(&self) -> Resultat<bool> {
        let lecture = |e: io::Error| Erreur::lecture(afficher(&self.chemin), &e);
        let mut fichier = File::open(&self.chemin).map_err(lecture)?;
        let mut corps = (&mut fichier).take(self.fin);
        let lu = disque::mesurer(&mut corps, lecture, |_| Ok(()))?;
        let mut fin = [0; 4];
        match fichier.read_exact(&mut fin) {
            Ok(()) => Ok(u32::from_le_bytes(fin) == lu.crc),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
            Err(e) => Err(lecture(e)),
        }
    }

    fn flux(&self, chemin: &str) -> Resultat<Flux<'_>> {
        let rang = self.rangs.get(chemin).copied();
        let trouve = rang.and_then(|r| Some((self.fichiers.get(r)?, *self.positions.get(r)?)));
        let Some((fichier, position)) = trouve else {
            return Err(
                Erreur::inattendu("file missing from the online version").avec_chemin(chemin)
            );
        };
        let ouvrir = || {
            let mut archive = File::open(&self.chemin)?;
            archive.seek(SeekFrom::Start(position))?;
            Ok(archive.take(fichier.taille))
        };
        let lecture = ouvrir().map_err(|e| Erreur::lecture(afficher(&self.chemin), &e))?;
        Ok(Flux { fichier, lecture })
    }
}

// ─── Flux ────────────────────────────────────────────────────────────────────────────────────────

struct Flux<'a> {
    fichier: &'a Fichier,
    lecture: io::Take<File>,
}

impl Flux<'_> {
    fn verifier(&self, lu: Contenu) -> Resultat<Contenu> {
        if lu == self.fichier.contenu() {
            Ok(lu)
        } else {
            Err(Erreur::telechargement_abime().avec_chemin(self.fichier.chemin.as_str()))
        }
    }
}

fn chemin_refuse(chemin: &str, raison: &str) -> Erreur {
    Erreur::simple("chemin_dangereux")
        .avec_technique(raison)
        .avec_chemin(chemin.escape_debug().to_string())
}
