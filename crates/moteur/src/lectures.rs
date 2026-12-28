use crate::sortie::Sortie;
use coeur::parcours::{parcourir, Parcours};
use coeur::types::AvancementDossiers;
use coeur::Resultat;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const GARDEE_PENDANT: Duration = Duration::from_mins(3);

struct Gardee {
    parcours: Arc<Parcours>,
    temoin: Temoin,
    quand: Instant,
}

impl Gardee {
    fn est_bonne(&self) -> bool {
        self.quand.elapsed() < GARDEE_PENDANT && !self.temoin.a_bouge()
    }
}

#[derive(Default)]
pub struct Lectures(Mutex<HashMap<PathBuf, Gardee>>);

impl Lectures {
    pub fn parcourir(&self, dossier: &Path) -> Resultat<Arc<Parcours>> {
        if let Some(connue) = self.gardee(dossier) {
            return Ok(connue);
        }
        let temoin = Temoin::poser(dossier);
        let quand = Instant::now();
        let parcours = Arc::new(parcourir(dossier)?);
        if let Some(temoin) = temoin {
            let gardee = Gardee {
                parcours: parcours.clone(),
                temoin,
                quand,
            };
            self.0.lock().insert(dossier.to_path_buf(), gardee);
        }
        Ok(parcours)
    }

    pub fn connait(&self, dossier: &Path) -> bool {
        self.gardee(dossier).is_some()
    }

    fn gardee(&self, dossier: &Path) -> Option<Arc<Parcours>> {
        let mut gardees = self.0.lock();
        let gardee = gardees.get(dossier)?;
        if gardee.est_bonne() {
            return Some(gardee.parcours.clone());
        }
        gardees.remove(dossier);
        None
    }

    pub fn lacher_les_vieilles(&self) {
        self.0.lock().retain(|_, gardee| gardee.est_bonne());
    }
}

pub struct Annonceur<'a> {
    sortie: &'a dyn Sortie,
    total: u32,
    fait: AtomicU32,
}

impl<'a> Annonceur<'a> {
    pub fn nouveau(sortie: &'a dyn Sortie, total: usize) -> Self {
        Annonceur {
            sortie,
            total: total as u32,
            fait: AtomicU32::new(0),
        }
    }

    pub fn commencer(&self, dossier: &str) {
        self.dire(Some(dossier));
    }

    pub fn finir_un(&self) {
        if self.fait.fetch_add(1, Ordering::SeqCst) + 1 == self.total {
            self.dire(None);
        }
    }

    fn dire(&self, dossier: Option<&str>) {
        self.sortie.avancement_dossiers(&AvancementDossiers {
            fait: self.fait.load(Ordering::SeqCst),
            total: self.total,
            dossier: dossier.map(str::to_owned),
        });
    }
}

#[cfg(windows)]
use windows::Temoin;

#[cfg(windows)]
mod windows {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Component, Path, Prefix};
    use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT};
    use windows_sys::Win32::Storage::FileSystem::{
        FindCloseChangeNotification, FindFirstChangeNotificationW, GetDriveTypeW,
        FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION, FILE_NOTIFY_CHANGE_DIR_NAME,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    };
    use windows_sys::Win32::System::Threading::WaitForSingleObject;

    const DISQUE_INTERNE: u32 = 3;
    const TOUT: u32 = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_ATTRIBUTES
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_CREATION;

    pub struct Temoin(HANDLE);

    unsafe impl Send for Temoin {}
    unsafe impl Sync for Temoin {}

    fn large(texte: &std::ffi::OsStr) -> Vec<u16> {
        texte.encode_wide().chain([0]).collect()
    }

    fn est_interne(dossier: &Path) -> bool {
        let Some(Component::Prefix(prefixe)) = dossier.components().next() else {
            return false;
        };
        let (Prefix::Disk(lettre) | Prefix::VerbatimDisk(lettre)) = prefixe.kind() else {
            return false;
        };
        let racine = [u16::from(lettre), u16::from(b':'), u16::from(b'\\'), 0];
        unsafe { GetDriveTypeW(racine.as_ptr()) == DISQUE_INTERNE }
    }

    impl Temoin {
        pub fn poser(dossier: &Path) -> Option<Self> {
            if !est_interne(dossier) {
                return None;
            }
            let chemin = large(dossier.as_os_str());
            let temoin = unsafe { FindFirstChangeNotificationW(chemin.as_ptr(), 1, TOUT) };
            (temoin != INVALID_HANDLE_VALUE && !temoin.is_null()).then_some(Temoin(temoin))
        }

        pub fn a_bouge(&self) -> bool {
            unsafe { WaitForSingleObject(self.0, 0) != WAIT_TIMEOUT }
        }
    }

    impl Drop for Temoin {
        fn drop(&mut self) {
            unsafe { FindCloseChangeNotification(self.0) };
        }
    }
}

#[cfg(not(windows))]
enum Temoin {}

#[cfg(not(windows))]
impl Temoin {
    fn poser(_: &Path) -> Option<Self> {
        None
    }

    fn a_bouge(&self) -> bool {
        match *self {}
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn une_lecture_sert_tant_que_rien_ne_bouge() {
        let bac = tempfile::tempdir().unwrap();
        let fond = bac.path().join("lua/a/b/c");
        fs::create_dir_all(&fond).unwrap();
        fs::write(fond.join("x.lua"), "x").unwrap();
        let lectures = Lectures::default();
        type Geste<'a> = (&'a str, Box<dyn Fn() + 'a>);
        let gestes: [Geste; 5] = [
            (
                "modifier",
                Box::new(|| fs::write(fond.join("x.lua"), "xx").unwrap()),
            ),
            (
                "ajouter",
                Box::new(|| fs::write(fond.join("y.lua"), "y").unwrap()),
            ),
            (
                "renommer",
                Box::new(|| fs::rename(fond.join("y.lua"), fond.join("z.lua")).unwrap()),
            ),
            (
                "supprimer",
                Box::new(|| fs::remove_file(fond.join("z.lua")).unwrap()),
            ),
            (
                "dossier",
                Box::new(|| fs::create_dir(fond.join("d")).unwrap()),
            ),
        ];
        let attendre = |vrai: &dyn Fn() -> bool, quoi: &str| {
            let calme = (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(100));
                vrai()
            });
            assert!(calme, "{quoi}");
        };
        let lire = || lectures.parcourir(bac.path()).unwrap();
        for (quoi, geste) in gestes {
            let garde = || {
                let avant = lire();
                std::thread::sleep(Duration::from_millis(100));
                Arc::ptr_eq(&avant, &lire())
            };
            attendre(&garde, &format!("avant de {quoi}"));
            let avant = lire();
            geste();
            attendre(&|| !Arc::ptr_eq(&avant, &lire()), quoi);
        }
        let connu = || {
            lire();
            lectures.connait(bac.path())
        };
        attendre(&connu, "à la fin");
        fs::remove_dir_all(bac.path().join("lua")).unwrap();
    }
}
