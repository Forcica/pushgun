use crate::fichiers::remplacer;
use crate::{Cas, Code, Creation, Envoi, ErreurSteam, Id, Publication, Resultat};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DOSSIER: &str = "comptes-rendus";
const VERROU: &str = "envoi.verrou";
const PATIENCE: Duration = Duration::from_millis(300);

// ─── Comptes rendus ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Demandee {
    Publication(Envoi),
    Creation(Creation),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Suite {
    EnCours,
    Fini(Box<Resultat<Publication>>),
    Perdu,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompteRendu {
    pub commence_le: u64,
    pub demandee: Demandee,
    pub item: Option<Id>,
    pub suite: Suite,
    chemin: PathBuf,
}

impl CompteRendu {
    pub(super) fn nom(&self) -> &str {
        self.chemin
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }

    pub fn effacer(self) {
        let _ = fs::remove_file(&self.chemin);
    }
}

#[derive(Serialize, Deserialize)]
struct Fichier {
    commence_le: u64,
    demandee: Demandee,
    #[serde(default)]
    item: Option<Id>,
    reussite: Option<Publication>,
    erreur: Option<ErreurSteam>,
}

fn chemin(travail: &Path, cle: &str) -> PathBuf {
    travail.join(DOSSIER).join(format!("{cle}.json"))
}

pub(super) fn effacer(travail: &Path, cle: &str) {
    let _ = fs::remove_file(chemin(travail, cle));
}

pub fn comptes_rendus(travail: &Path) -> Vec<CompteRendu> {
    let occupe = matches!(VerrouEnvoi::essayer(travail), Err(TryLockError::WouldBlock));
    let Ok(entrees) = fs::read_dir(travail.join(DOSSIER)) else {
        return Vec::new();
    };
    let mut chemins: Vec<PathBuf> = entrees
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|c| c.extension().is_some_and(|e| e == "json"))
        .collect();
    chemins.sort();
    let lire = |chemin: PathBuf| {
        let fichier: Fichier = serde_json::from_slice(&fs::read(&chemin).ok()?).ok()?;
        let suite = match (fichier.reussite, fichier.erreur) {
            (Some(p), _) => Suite::Fini(Box::new(Ok(p))),
            (None, Some(e)) => Suite::Fini(Box::new(Err(e))),
            (None, None) if occupe => Suite::EnCours,
            (None, None) => Suite::Perdu,
        };
        Some(CompteRendu {
            commence_le: fichier.commence_le,
            demandee: fichier.demandee,
            item: fichier.item,
            suite,
            chemin,
        })
    };
    chemins.into_iter().filter_map(lire).collect()
}

pub fn envoi_en_cours(travail: &Path) -> bool {
    matches!(VerrouEnvoi::prendre(travail), Err(TryLockError::WouldBlock))
}

// ─── Verrou et trace ─────────────────────────────────────────────────────────────────────────────

struct VerrouEnvoi {
    fichier: File,
}

impl VerrouEnvoi {
    fn essayer(travail: &Path) -> Result<Self, TryLockError> {
        fs::create_dir_all(travail).map_err(TryLockError::Error)?;
        let fichier = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(travail.join(VERROU))
            .map_err(TryLockError::Error)?;
        fichier.try_lock()?;
        Ok(VerrouEnvoi { fichier })
    }

    fn prendre(travail: &Path) -> Result<Self, TryLockError> {
        let fin = Instant::now() + PATIENCE;
        loop {
            match Self::essayer(travail) {
                Err(TryLockError::WouldBlock) if Instant::now() < fin => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                autre => return autre,
            }
        }
    }
}

impl Drop for VerrouEnvoi {
    fn drop(&mut self) {
        let _ = self.fichier.unlock();
    }
}

pub(super) struct Trace {
    chemin: PathBuf,
    fichier: Fichier,
    _verrou: VerrouEnvoi,
}

impl Trace {
    pub fn commencer(travail: &Path, cle: &str, demandee: Demandee) -> Resultat<Self> {
        let verrou = VerrouEnvoi::prendre(travail).map_err(|e| match e {
            TryLockError::WouldBlock => {
                ErreurSteam::nouvelle(Code::SteamVerrou).cas(Cas::EnvoiEnCours)
            }
            TryLockError::Error(e) => ErreurSteam::disque(travail, &e),
        })?;
        let commence_le = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let trace = Trace {
            chemin: chemin(travail, cle),
            fichier: Fichier {
                commence_le,
                demandee,
                item: None,
                reussite: None,
                erreur: None,
            },
            _verrou: verrou,
        };
        trace.ecrire()?;
        Ok(trace)
    }

    fn ecrire(&self) -> Resultat<()> {
        let texte = serde_json::to_vec(&self.fichier)
            .map_err(|e| ErreurSteam::inattendue(e.to_string()))?;
        let provisoire = self.chemin.with_extension("partiel");
        let dossier = self.chemin.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dossier)
            .and_then(|()| fs::write(&provisoire, texte))
            .and_then(|()| remplacer(&provisoire, &self.chemin))
            .map_err(|e| ErreurSteam::disque(&self.chemin, &e))
    }

    pub fn noter_item(&mut self, id: Id) {
        self.fichier.item = Some(id);
        let _ = self.ecrire();
    }

    pub fn finir(mut self, resultat: &Resultat<Publication>) {
        match resultat {
            Ok(p) => self.fichier.reussite = Some(p.clone()),
            Err(e) if e.code == Code::Annule && !e.incertain && e.item_vide.is_none() => {
                let _ = fs::remove_file(&self.chemin);
                return;
            }
            Err(e) => self.fichier.erreur = Some(e.clone()),
        }
        let _ = self.ecrire();
    }
}
