use std::fs::{File, TryLockError};
use std::io;
use std::path::Path;

#[derive(Debug)]
pub struct Verrou(File);

impl Verrou {
    pub fn ouvrir(chemin: &Path) -> io::Result<Self> {
        File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(chemin)
            .map(Self)
    }

    pub fn essayer(&self) -> Result<(), TryLockError> {
        self.0.try_lock()
    }
}

impl Drop for Verrou {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::Bac;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    #[test]
    fn un_seul_a_la_fois() {
        let bac = Bac::nouveau();
        let chemin = bac.chemin("verrou");
        let (un, deux) = (
            Verrou::ouvrir(&chemin).unwrap(),
            Verrou::ouvrir(&chemin).unwrap(),
        );
        un.essayer().unwrap();
        assert!(matches!(deux.essayer(), Err(TryLockError::WouldBlock)));
        drop(un);
        deux.essayer().unwrap();
    }

    #[test]
    fn rendu_tout_de_suite_meme_si_un_programme_demarre() {
        let bac = Bac::nouveau();
        let chemin = bac.chemin("verrou");
        let ici = std::env::current_exe().unwrap();
        let fini = AtomicBool::new(false);
        let refus = std::thread::scope(|fils| {
            fils.spawn(|| {
                while !fini.load(Ordering::Relaxed) {
                    let mut programme = Command::new(&ici);
                    programme.args(["--exact", "aucun"]).stdout(Stdio::null());
                    programme.status().unwrap();
                }
            });
            let refuse = |_: &u32| {
                let verrou = Verrou::ouvrir(&chemin).unwrap();
                let refuse = verrou.essayer().is_err();
                std::thread::sleep(Duration::from_micros(300));
                refuse
            };
            let refus = (0..2_000).filter(refuse).count();
            fini.store(true, Ordering::Relaxed);
            refus
        });
        assert_eq!(refus, 0);
    }
}
