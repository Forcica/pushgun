use super::PAS_REPRIS;
use crate::stockage::meme_contenu;
use coeur::{Erreur, Resultat};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// ─── Copier et comparer ──────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Maniere {
    Copier,
    Lier,
    Laisser,
}

pub(super) fn maniere(chemin: &Path) -> Maniere {
    let est = |connu: &str| chemin == Path::new(connu);
    let fin = chemin.extension().and_then(OsStr::to_str);
    if PAS_REPRIS.iter().any(|c| est(c)) || fin == Some("partiel") {
        Maniere::Laisser
    } else if chemin.starts_with("envois") || chemin.starts_with("images") || fin == Some("gma") {
        Maniere::Lier
    } else {
        Maniere::Copier
    }
}

type Regle<'a> = &'a dyn Fn(&Path) -> Maniere;

pub(super) fn copier(
    de: &Path,
    vers: &Path,
    regle: Regle,
    chemin: &Path,
    etape: &dyn Fn(),
) -> Resultat<()> {
    let infos = fs::symlink_metadata(de).map_err(|e| lecture(de, &e))?;
    if infos.is_dir() {
        creer(vers)?;
        etape();
        for entree in contenu(de)? {
            let nom = entree.file_name().unwrap_or_default();
            let sien = chemin.join(nom);
            if regle(&sien) != Maniere::Laisser {
                copier(&entree, &vers.join(nom), regle, &sien, etape)?;
            }
        }
    } else if infos.is_file() {
        let lie = regle(chemin) == Maniere::Lier && fs::hard_link(de, vers).is_ok();
        if !lie {
            fs::copy(de, vers).map_err(|e| ecriture(vers, &e))?;
            etape();
            let copie = File::options().write(true).open(vers);
            copie
                .and_then(|copie| copie.sync_all())
                .map_err(|e| ecriture(vers, &e))?;
        }
        etape();
    }
    Ok(())
}

pub(super) fn comparer(de: &Path, vers: &Path, regle: Regle) -> Resultat<usize> {
    let (mut attendus, mut copies) = (Vec::new(), Vec::new());
    lister(de, Path::new(""), regle, &mut attendus)?;
    lister(vers, Path::new(""), regle, &mut copies)?;
    attendus.sort();
    copies.sort();
    if attendus != copies {
        return Err(Erreur::inattendu("the copy is incomplete"));
    }
    for chemin in &attendus {
        let (a, b) = match chemin.as_os_str().is_empty() {
            true => (de.to_path_buf(), vers.to_path_buf()),
            false => (de.join(chemin), vers.join(chemin)),
        };
        if !pareils(&a, &b, regle(chemin) == Maniere::Lier).map_err(|e| lecture(&b, &e))? {
            let abime = Erreur::inattendu("the copy is different");
            return Err(abime.avec_chemin(b.display().to_string()));
        }
    }
    Ok(attendus.len())
}

fn lister(racine: &Path, chemin: &Path, regle: Regle, vus: &mut Vec<PathBuf>) -> Resultat<()> {
    let ici = match chemin.as_os_str().is_empty() {
        true => racine.to_path_buf(),
        false => racine.join(chemin),
    };
    let infos = fs::symlink_metadata(&ici).map_err(|e| lecture(&ici, &e))?;
    if infos.is_file() {
        vus.push(chemin.to_path_buf());
    } else if infos.is_dir() {
        for entree in contenu(&ici)? {
            let sien = chemin.join(entree.file_name().unwrap_or_default());
            if regle(&sien) != Maniere::Laisser {
                lister(racine, &sien, regle, vus)?;
            }
        }
    }
    Ok(())
}

fn pareils(a: &Path, b: &Path, lies: bool) -> io::Result<bool> {
    if lies {
        Ok(fs::metadata(a)?.len() == fs::metadata(b)?.len())
    } else {
        meme_contenu(a, b)
    }
}

pub(super) fn a_copier(racine: &Path, chemin: &Path) -> Resultat<u64> {
    let mut vus = Vec::new();
    lister(racine, chemin, &maniere, &mut vus)?;
    let copies = vus.iter().filter(|c| maniere(c) == Maniere::Copier);
    let tailles = copies.map(|c| fs::metadata(racine.join(c)).map_or(0, |m| m.len()));
    Ok(tailles.sum())
}

// ─── Fichiers et dossiers ────────────────────────────────────────────────────────────────────────

fn lecture(chemin: &Path, e: &io::Error) -> Erreur {
    Erreur::lecture(chemin.display().to_string(), e)
}

fn ecriture(chemin: &Path, e: &io::Error) -> Erreur {
    Erreur::ecriture(chemin.display().to_string(), e)
}

pub(super) fn creer(dossier: &Path) -> Resultat<()> {
    fs::create_dir_all(dossier).map_err(|e| ecriture(dossier, &e))
}

pub(super) fn vider(dossier: &Path) -> Resultat<()> {
    match insister(|| fs::remove_dir_all(dossier)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(ecriture(dossier, &e)),
        _ => Ok(()),
    }
}

pub(super) fn renommer(de: &Path, vers: &Path) -> Resultat<()> {
    insister(|| fs::rename(de, vers)).map_err(|e| ecriture(vers, &e))
}

fn insister(geste: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let fin = Instant::now() + Duration::from_secs(5);
    loop {
        match geste() {
            Err(e)
                if cfg!(windows)
                    && matches!(e.raw_os_error(), Some(5 | 32 | 33))
                    && Instant::now() < fin =>
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            autre => return autre,
        }
    }
}

pub(super) fn contenu(dossier: &Path) -> Resultat<Vec<PathBuf>> {
    let lire = || -> io::Result<Vec<PathBuf>> {
        fs::read_dir(dossier)?
            .map(|e| e.map(|e| e.path()))
            .collect()
    };
    let mut entrees = lire().map_err(|e| lecture(dossier, &e))?;
    entrees.sort();
    Ok(entrees)
}

pub(super) fn relatif<'a>(chemin: &'a Path, racine: &Path) -> &'a Path {
    chemin.strip_prefix(racine).unwrap_or(chemin)
}

pub(super) fn a_cote(dossier: &Path, suffixe: &str) -> PathBuf {
    let mut nom = dossier.as_os_str().to_owned();
    nom.push(suffixe);
    nom.into()
}

pub(super) fn nom_de(dossier: &Path) -> String {
    let nom = dossier.file_name().unwrap_or_default();
    nom.to_string_lossy().into_owned()
}
