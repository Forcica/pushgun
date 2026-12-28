use crate::types::Contenu;
use crate::{Erreur, Resultat};
use std::cell::Cell;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

pub(crate) const BLOC: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Signature {
    pub taille: u64,
    pub date: i64,
}

impl Signature {
    pub fn de(infos: &Metadata) -> Self {
        Self {
            taille: infos.len(),
            date: infos.modified().map_or(i64::MAX, en_nanosecondes),
        }
    }
}

pub(crate) fn en_nanosecondes(date: SystemTime) -> i64 {
    match date.duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_nanos()).unwrap_or(i64::MAX),
        Err(e) => i64::try_from(e.duration().as_nanos()).map_or(i64::MIN, |n| -n),
    }
}

pub(crate) fn maintenant() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ─── Chemins ─────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn absolu(chemin: &Path) -> PathBuf {
    std::path::absolute(chemin).unwrap_or_else(|_| chemin.to_path_buf())
}

pub(crate) fn afficher(chemin: &Path) -> String {
    chemin.display().to_string()
}

pub(crate) fn avec_suffixe(chemin: &Path, suffixe: &str) -> PathBuf {
    let mut nom = chemin.as_os_str().to_owned();
    nom.push(suffixe);
    PathBuf::from(nom)
}

pub(crate) fn creer_dossier(chemin: &Path) -> Resultat<()> {
    coupure::point();
    fs::create_dir_all(chemin).map_err(|e| Erreur::ecriture(afficher(chemin), &e))
}

// ─── Écriture ────────────────────────────────────────────────────────────────────────────────────

pub fn exiger_place(dossier: &Path, octets: u64) -> Resultat<()> {
    match fs4::available_space(dossier) {
        Ok(libre) if libre < octets => Err(Erreur::disque_plein(dossier, Some(octets - libre))),
        _ => Ok(()),
    }
}

pub fn ecrire_atomique(chemin: &Path, octets: &[u8]) -> Resultat<()> {
    let provisoire = avec_suffixe(chemin, ".tmp");
    let ecrire = || -> io::Result<()> {
        if let Some(parent) = chemin.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut fichier = File::create(&provisoire)?;
        let (debut, fin) = octets.split_at(octets.len() / 2);
        fichier.write_all(debut)?;
        coupure::point();
        fichier.write_all(fin)?;
        fichier.sync_all()?;
        drop(fichier);
        coupure::point();
        renommer(&provisoire, chemin)?;
        synchroniser_dossier(chemin);
        Ok(())
    };
    ecrire().map_err(|e| {
        let _ = fs::remove_file(&provisoire);
        Erreur::ecriture(afficher(chemin), &e)
    })
}

fn synchroniser_dossier(chemin: &Path) {
    if cfg!(unix) {
        if let Some(dossier) = chemin.parent().and_then(|p| File::open(p).ok()) {
            let _ = dossier.sync_all();
        }
    }
}

pub(crate) fn copier(
    source: &mut dyn Read,
    vers: &Path,
    lu: &dyn Fn(u64) -> Resultat<()>,
    chemin: &str,
) -> Resultat<Contenu> {
    let ecriture = |e: io::Error| Erreur::ecriture(afficher(vers), &e);
    let mut sortie = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(vers)
        .map_err(ecriture)?;
    let contenu = mesurer(
        source,
        |e| Erreur::lecture(chemin, &e),
        |octets| {
            sortie.write_all(octets).map_err(ecriture)?;
            coupure::point();
            lu(octets.len() as u64)
        },
    )?;
    sortie.sync_all().map_err(ecriture)?;
    drop(sortie);
    coupure::point();
    Ok(contenu)
}

// ─── Lecture ─────────────────────────────────────────────────────────────────────────────────────

fn lire(source: &mut dyn Read, bloc: &mut [u8]) -> io::Result<usize> {
    loop {
        match source.read(bloc) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            resultat => return resultat,
        }
    }
}

pub(crate) fn remplir(source: &mut dyn Read, bloc: &mut [u8]) -> io::Result<usize> {
    let mut lus = 0;
    while lus < bloc.len() {
        match lire(source, &mut bloc[lus..])? {
            0 => break,
            n => lus += n,
        }
    }
    Ok(lus)
}

pub(crate) fn contenu_de(chemin: &Path) -> io::Result<Contenu> {
    let mut fichier = File::open(chemin)?;
    mesurer(&mut fichier, |e| e, |_| Ok(()))
}

pub(crate) fn mesurer<E>(
    source: &mut dyn Read,
    lecture: impl Fn(io::Error) -> E,
    mut voir: impl FnMut(&[u8]) -> Result<(), E>,
) -> Result<Contenu, E> {
    thread_local! {
        static BLOC_DU_FIL: Cell<Vec<u8>> = const { Cell::new(Vec::new()) };
    }
    let mut bloc = BLOC_DU_FIL.take();
    bloc.resize(BLOC, 0);
    let (mut crc, mut taille) = (crc32fast::Hasher::new(), 0);
    let mut tout_lire = || loop {
        let n = lire(source, &mut bloc).map_err(&lecture)?;
        if n == 0 {
            return Ok(());
        }
        crc.update(&bloc[..n]);
        taille += n as u64;
        voir(&bloc[..n])?;
    };
    let lu = tout_lire();
    BLOC_DU_FIL.set(bloc);
    let crc = crc.finalize();
    lu.map(|()| Contenu { taille, crc })
}

pub(crate) fn lire_si_present(chemin: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(chemin) {
        Ok(octets) => Ok(Some(octets)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

// ─── Déplacement et suppression ──────────────────────────────────────────────────────────────────

pub fn renommer(de: &Path, vers: &Path) -> io::Result<()> {
    insister(|| fs::rename(de, vers))?;
    coupure::point();
    Ok(())
}

pub(crate) fn placer(de: &Path, vers: &Path) -> io::Result<bool> {
    match insister(|| fs::hard_link(de, vers)) {
        Ok(()) => {
            coupure::point();
            supprimer(de)?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(_) if fs::symlink_metadata(vers).is_ok() => Ok(false),
        Err(_) => renommer(de, vers).map(|()| true),
    }
}

pub(crate) fn supprimer(chemin: &Path) -> io::Result<()> {
    insister(|| fs::remove_file(chemin))?;
    coupure::point();
    Ok(())
}

pub(crate) fn supprimer_si_present(chemin: &Path) -> io::Result<()> {
    match supprimer(chemin) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        autre => autre,
    }
}

fn insister(geste: impl Fn() -> io::Result<()>) -> io::Result<()> {
    if cfg!(windows) {
        for attente in [10, 40, 100, 250] {
            match geste() {
                Err(e) if passager(&e) => std::thread::sleep(Duration::from_millis(attente)),
                autre => return autre,
            }
        }
    }
    geste()
}

fn passager(erreur: &io::Error) -> bool {
    matches!(erreur.raw_os_error(), Some(5 | 32 | 33))
}

pub(crate) fn verifier_remplacable(chemin: &Path, infos: &Metadata) -> io::Result<()> {
    if infos.permissions().readonly() {
        return Err(io::ErrorKind::ReadOnlyFilesystem.into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const DELETE: u32 = 0x0001_0000;
        insister(|| {
            OpenOptions::new()
                .access_mode(DELETE)
                .open(chemin)
                .map(drop)
        })?;
    }
    #[cfg(not(windows))]
    let _ = chemin;
    Ok(())
}

pub(crate) fn retirer_dossiers_vides(racine: &Path, depart: Option<&Path>) {
    let mut courant = depart;
    while let Some(dossier) = courant {
        if dossier == racine || !dossier.starts_with(racine) || fs::remove_dir(dossier).is_err() {
            return;
        }
        coupure::point();
        courant = dossier.parent();
    }
}

// ─── Coupures simulées ───────────────────────────────────────────────────────────────────────────

pub(crate) mod coupure {
    #[cfg(not(test))]
    #[inline(always)]
    pub(crate) fn point() {}

    #[cfg(test)]
    pub(crate) use essai::point;

    #[cfg(test)]
    pub(crate) mod essai {
        use std::sync::atomic::{AtomicU64, Ordering};

        static RESTANT: AtomicU64 = AtomicU64::new(u64::MAX);
        pub(crate) const CODE: i32 = 77;

        pub(crate) fn armer(apres: u64) {
            RESTANT.store(apres, Ordering::SeqCst);
        }

        pub(crate) fn point() {
            if RESTANT.load(Ordering::SeqCst) != u64::MAX
                && RESTANT.fetch_sub(1, Ordering::SeqCst) == 0
            {
                std::process::exit(CODE);
            }
        }
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::Bac;

    #[test]
    fn ecriture_atomique() {
        let bac = Bac::nouveau();
        let cible = bac.chemin("a/b/etat.json");
        ecrire_atomique(&cible, b"un").unwrap();
        ecrire_atomique(&cible, b"deux").unwrap();
        assert_eq!(fs::read(&cible).unwrap(), b"deux");
        assert_eq!(fs::read_dir(cible.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn dates_avant_1970() {
        assert_eq!(
            en_nanosecondes(UNIX_EPOCH - Duration::from_nanos(500)),
            -500
        );
        assert_eq!(en_nanosecondes(UNIX_EPOCH + Duration::from_nanos(700)), 700);
    }

    #[test]
    fn dossiers_vides_seulement() {
        let bac = Bac::nouveau();
        let profond = bac.chemin("p/a/b/c");
        fs::create_dir_all(&profond).unwrap();
        fs::write(bac.chemin("p/a/reste.psd"), b"x").unwrap();
        retirer_dossiers_vides(&bac.chemin("p"), Some(&profond));
        assert!(!bac.chemin("p/a/b").exists());
        assert!(bac.chemin("p/a/reste.psd").exists());
        fs::remove_file(bac.chemin("p/a/reste.psd")).unwrap();
        retirer_dossiers_vides(&bac.chemin("p"), Some(&bac.chemin("p/a")));
        assert!(bac.chemin("p").exists() && !bac.chemin("p/a").exists());
    }

    #[test]
    fn place_libre() {
        let bac = Bac::nouveau();
        exiger_place(&bac.chemin(""), 1).unwrap();
        let e = exiger_place(&bac.chemin(""), u64::MAX).unwrap_err();
        assert!(e.est("disque_plein_manque"));
    }

    #[test]
    fn copie_sans_ecraser() {
        let bac = Bac::nouveau();
        let vers = bac.chemin("copie");
        let contenu = copier(&mut &b"abc"[..], &vers, &|_| Ok(()), "a").unwrap();
        assert_eq!(contenu, contenu_de(&vers).unwrap());
        assert!(copier(&mut &b"abc"[..], &vers, &|_| Ok(()), "a").is_err());
    }
}
