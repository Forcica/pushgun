use crate::relais::{nom_de_cote, DLL};
use coeur::{renommer, Erreur, Resultat};
use parking_lot::{ArcMutexGuard, Mutex, RawMutex};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use zip::ZipArchive;

pub const LISTE: &str = "fichiers.json";
const MARQUE: &str = "bascule.json";
const SUITE: &str = "suite";
const AVANT: &str = "avant";
const TAILLE_MAX: u64 = 400 << 20;

type Empreinte = (u64, u32);
type Contenus = BTreeMap<String, Empreinte>;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Liste {
    fichiers: Contenus,
}

#[derive(Debug, Clone)]
pub struct Place {
    dossier: PathBuf,
    programme: String,
    nom: String,
    echange: Arc<Mutex<()>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Marque {
    version: String,
    programme: String,
    fichiers: Vec<String>,
    #[serde(default)]
    vus: Contenus,
    commencee: bool,
}

struct Lieux {
    ici: PathBuf,
    suite: PathBuf,
    avant: PathBuf,
}

pub struct Prete {
    dossier: PathBuf,
    travail: PathBuf,
    marque: Marque,
    _seul: Option<ArcMutexGuard<RawMutex, ()>>,
}

// ─── Préparer et échanger ────────────────────────────────────────────────────────────────────────

impl Place {
    pub fn de(programme: &Path, outil: &str) -> Option<Self> {
        let nom = programme.file_name()?.to_str()?;
        Some(Place {
            dossier: programme.parent()?.to_owned(),
            programme: nom.to_owned(),
            nom: format!("{outil}{}", std::env::consts::EXE_SUFFIX),
            echange: Arc::default(),
        })
    }

    pub fn exiger_le_droit(&self) -> Resultat<()> {
        let essai = nom_de_cote(&self.dossier.join(&self.programme), "neuf");
        let ecrit = File::create_new(&essai).and_then(|_| fs::remove_file(&essai));
        ecrit.map_err(|e| refus(&self.dossier, &e))
    }

    pub fn preparer(
        &self,
        version: &str,
        archive: &[u8],
        se_lance: impl FnOnce(&Path) -> bool,
    ) -> Resultat<Prete> {
        let seul = self.echange.lock_arc();
        let travail = self.travail_libre(version);
        let prete = self.poser_a_cote(version, archive, &travail);
        let prete = prete.and_then(|marque| {
            if se_lance(&travail.join(&self.nom)) {
                return Ok(marque);
            }
            let raison = "the new version does not start on this PC";
            Err(super::ratee(version).avec_technique(raison))
        });
        match prete {
            Ok(marque) => Ok(Prete {
                dossier: self.dossier.clone(),
                travail,
                marque,
                _seul: Some(seul),
            }),
            Err(e) => {
                let _ = fs::remove_dir_all(&travail);
                Err(e)
            }
        }
    }

    fn travail_libre(&self, version: &str) -> PathBuf {
        let outil = self.nom.trim_end_matches(std::env::consts::EXE_SUFFIX);
        let base = format!("{outil} {version}");
        let noms = (2..).map(|n| format!("{base} ({n})"));
        std::iter::once(base.clone())
            .chain(noms)
            .map(|nom| self.dossier.join(nom))
            .find(|chemin| !occupe(chemin))
            .unwrap_or_else(|| self.dossier.join(base))
    }

    fn poser_a_cote(&self, version: &str, archive: &[u8], travail: &Path) -> Resultat<Marque> {
        let neufs = ouvrir_l_archive(archive).map_err(|e| {
            Erreur::simple("maj_refusee").avec_technique(format!("unreadable archive: {e}"))
        })?;
        let manque = |quoi: &str| {
            let raison = format!("the archive has no {quoi}");
            Erreur::simple("maj_refusee").avec_technique(raison)
        };
        for attendu in [self.nom.as_str(), LISTE] {
            if !neufs.contains_key(attendu) {
                return Err(manque(attendu));
            }
        }
        let suite = travail.join(SUITE);
        fs::create_dir_all(&suite).map_err(|e| refus(&self.dossier, &e))?;
        fs::create_dir(travail.join(AVANT)).map_err(|e| refus(travail, &e))?;
        let connus = lire_la_liste(&self.dossier.join(LISTE));
        let mut fichiers = Vec::new();
        let mut vus = Contenus::new();
        for (nom, octets) in &neufs {
            poser(&travail.join(nom), octets)?;
            let ici = self.nom_ici(nom);
            let present = empreinte(&self.dossier.join(&ici));
            if self.prend_la_place(nom, octets, present, &connus) {
                poser(&suite.join(&ici), octets)?;
                vus.extend(present.map(|vu| (ici.clone(), vu)));
                fichiers.push(ici);
            }
        }
        fichiers.sort_by_key(|nom| match nom.as_str() {
            nom if DLL.contains(&nom) => 0,
            nom if nom == self.programme => 1,
            LISTE => 3,
            _ => 2,
        });
        let marque = Marque {
            version: version.to_owned(),
            programme: self.programme.clone(),
            fichiers,
            vus,
            commencee: false,
        };
        marque.ecrire(travail).map_err(|e| refus(travail, &e))?;
        Ok(marque)
    }

    fn nom_ici(&self, nom: &str) -> String {
        if nom == self.nom {
            self.programme.clone()
        } else {
            nom.to_owned()
        }
    }

    fn prend_la_place(
        &self,
        nom: &str,
        octets: &[u8],
        present: Option<Empreinte>,
        connus: &Contenus,
    ) -> bool {
        let Some(present) = present else {
            return !occupe(&self.dossier.join(self.nom_ici(nom)));
        };
        if present == (octets.len() as u64, crc32fast::hash(octets)) {
            return false;
        }
        nom == self.nom || DLL.contains(&nom) || nom == LISTE || connus.get(nom) == Some(&present)
    }

    pub fn ranger(&self, version: &str) {
        let Some(_seul) = self.echange.try_lock() else {
            return;
        };
        for entree in fs::read_dir(&self.dossier).into_iter().flatten().flatten() {
            let travail = entree.path();
            let Some(marque) = Marque::lire(&travail) else {
                continue;
            };
            let prete = Prete {
                dossier: self.dossier.clone(),
                travail,
                marque,
                _seul: None,
            };
            if prete.regler(version) {
                oublier(&prete.travail);
            }
        }
    }

    pub fn secourir(&self) -> Option<PathBuf> {
        let marque = Marque::lire(&self.dossier)?;
        let dossier = self.dossier.parent()?;
        let programme = dossier.join(&marque.programme);
        if !programme.exists() && marque.commencee {
            let prete = Prete {
                dossier: dossier.to_owned(),
                travail: self.dossier.clone(),
                marque,
                _seul: None,
            };
            prete.finir(&|| Ok(())).ok()?;
        }
        programme.is_file().then_some(programme)
    }
}

impl Prete {
    pub fn basculer(mut self) -> io::Result<()> {
        self.marque.commencee = true;
        self.marque.ecrire(&self.travail)?;
        self.finir(&|| Ok(())).inspect_err(|_| {
            if self.remettre() {
                oublier(&self.travail);
            }
        })
    }

    pub fn abandonner(self) {
        oublier(&self.travail);
    }

    fn regler(&self, version: &str) -> bool {
        if !self.marque.commencee {
            return true;
        }
        if self.marque.version == version {
            return self.finir(&|| Ok(())).is_ok();
        }
        let programme = &self.marque.programme;
        let en_place = empreinte(&self.dossier.join(programme));
        let remplace = en_place.is_some() && en_place.as_ref() != self.marque.vus.get(programme);
        remplace || self.remettre()
    }

    fn lieux(&self, nom: &str) -> Lieux {
        Lieux {
            ici: self.dossier.join(nom),
            suite: self.travail.join(SUITE).join(nom),
            avant: self.travail.join(AVANT).join(nom),
        }
    }

    fn est_a_l_outil(&self, nom: &str) -> bool {
        nom == self.marque.programme || nom == LISTE || DLL.contains(&nom)
    }

    fn finir(&self, etape: &dyn Fn() -> io::Result<()>) -> io::Result<()> {
        etape()?;
        self.ecarter(&self.marque.programme)?;
        for nom in &self.marque.fichiers {
            etape()?;
            let libre = self.ecarter(nom)?;
            etape()?;
            if libre {
                let Lieux { ici, suite, .. } = self.lieux(nom);
                renommer(&suite, &ici)?;
            }
        }
        etape()
    }

    fn ecarter(&self, nom: &str) -> io::Result<bool> {
        let Lieux { ici, suite, avant } = self.lieux(nom);
        if !suite.exists() {
            return Ok(false);
        }
        if !occupe(&ici) {
            return Ok(true);
        }
        if !self.est_a_l_outil(nom) {
            let present = empreinte(&ici);
            let inchange = present.is_some() && present.as_ref() == self.marque.vus.get(nom);
            if !inchange || occupe(&avant) {
                return Ok(false);
            }
        }
        deplacer(&ici, &avant)?;
        Ok(true)
    }

    fn remettre(&self) -> bool {
        let programme = &self.marque.programme;
        let (mut tout, mut dll) = (true, true);
        for nom in self.marque.fichiers.iter().rev() {
            if nom != programme && self.remettre_un(nom).is_err() {
                tout = false;
                dll &= !DLL.contains(&nom.as_str());
            }
        }
        dll && self.remettre_un(programme).is_ok() && tout
    }

    fn remettre_un(&self, nom: &str) -> io::Result<()> {
        let Lieux { ici, suite, avant } = self.lieux(nom);
        let ancien_a_part = occupe(&avant);
        let neuf_en_place = !suite.exists()
            && occupe(&ici)
            && (ancien_a_part || !self.marque.vus.contains_key(nom));
        if neuf_en_place {
            let livre = empreinte(&self.travail.join(nom));
            if !self.est_a_l_outil(nom) && empreinte(&ici) != livre {
                return Ok(());
            }
            renommer(&ici, &suite)?;
        }
        if ancien_a_part {
            deplacer(&avant, &ici)?;
        }
        Ok(())
    }
}

impl Marque {
    fn lire(travail: &Path) -> Option<Self> {
        let lue = fs::read(travail.join(MARQUE)).ok()?;
        let marque: Marque = serde_json::from_slice(&lue).ok()?;
        let bons = est_un_nom(&marque.programme) && marque.fichiers.iter().all(|n| est_un_nom(n));
        bons.then_some(marque)
    }

    fn ecrire(&self, travail: &Path) -> io::Result<()> {
        coeur::ecrire_atomique(&travail.join(MARQUE), &serde_json::to_vec_pretty(self)?)
            .map_err(|e| io::Error::other(e.to_string()))
    }
}

fn oublier(travail: &Path) {
    let entrees = fs::read_dir(travail).into_iter().flatten().flatten();
    let mut reste = false;
    for chemin in entrees.map(|e| e.path()).filter(|c| !c.ends_with(MARQUE)) {
        let efface = match chemin.is_dir() {
            true => fs::remove_dir_all(&chemin),
            false => fs::remove_file(&chemin),
        };
        reste |= efface.is_err();
    }
    if !reste {
        let _ = fs::remove_dir_all(travail);
    }
}

// ─── L'archive ───────────────────────────────────────────────────────────────────────────────────

fn est_un_nom(nom: &str) -> bool {
    !nom.is_empty()
        && nom != "."
        && nom != ".."
        && !nom.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
        && !nom.contains(|c: char| c.is_control())
        && ![MARQUE, SUITE, AVANT].contains(&nom)
}

fn ouvrir_l_archive(octets: &[u8]) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut archive = ZipArchive::new(io::Cursor::new(octets)).map_err(io::Error::other)?;
    let mut trouves = BTreeMap::new();
    let mut dossier: Option<String> = None;
    let mut place = TAILLE_MAX;
    for rang in 0..archive.len() {
        let fichier = archive.by_index(rang).map_err(io::Error::other)?;
        if fichier.is_dir() {
            continue;
        }
        let chemin = fichier.name().map_err(io::Error::other)?.into_owned();
        let (autour, nom) = chemin.rsplit_once('/').unwrap_or(("", &chemin));
        let premier = dossier.get_or_insert_with(|| autour.to_owned());
        if *premier != autour || autour.contains('/') || !est_un_nom(nom) {
            return Err(io::Error::other(format!("unexpected path: {chemin}")));
        }
        let mut contenu = Vec::new();
        fichier.take(place + 1).read_to_end(&mut contenu)?;
        place = place
            .checked_sub(contenu.len() as u64)
            .ok_or_else(|| io::Error::other("too large"))?;
        trouves.insert(nom.to_owned(), contenu);
    }
    Ok(trouves)
}

fn lire_la_liste(chemin: &Path) -> Contenus {
    let lue = fs::read(chemin).unwrap_or_default();
    let liste: Liste = serde_json::from_slice(&lue).unwrap_or_default();
    liste.fichiers
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

fn deplacer(de: &Path, vers: &Path) -> io::Result<()> {
    if occupe(vers) {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    renommer(de, vers)
}

fn occupe(chemin: &Path) -> bool {
    fs::symlink_metadata(chemin).is_ok()
}

fn empreinte(chemin: &Path) -> Option<Empreinte> {
    let mut fichier = File::open(chemin).ok()?;
    let (mut taille, mut crc) = (0, crc32fast::Hasher::new());
    let mut tampon = vec![0; 1 << 16];
    loop {
        match fichier.read(&mut tampon).ok()? {
            0 => return Some((taille, crc.finalize())),
            lus => {
                taille += lus as u64;
                crc.update(&tampon[..lus]);
            }
        }
    }
}

fn poser(chemin: &Path, octets: &[u8]) -> Resultat<()> {
    let ecrit = File::create_new(chemin).and_then(|mut fichier| {
        fichier.write_all(octets)?;
        fichier.sync_all()
    });
    ecrit.map_err(|e| refus(chemin, &e))
}

fn refus(chemin: &Path, erreur: &io::Error) -> Erreur {
    let interdit = matches!(
        erreur.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    );
    let refus = Erreur::ecriture(chemin.display().to_string(), erreur);
    if interdit {
        let raison = refus.technique.unwrap_or_default();
        return Erreur::simple("maj_dossier_protege")
            .avec_chemin(chemin.display().to_string())
            .avec_technique(raison);
    }
    refus
}

#[cfg(test)]
mod tests;
