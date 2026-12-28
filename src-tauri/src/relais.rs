use moteur::stockage::{self, meme_contenu};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DOSSIER: &str = "assistant";

const FICHE: &str = "application.json";

pub const DLL: [&str; 2] = ["steam_api64.dll", "WebView2Loader.dll"];

const ECARTE: &str = "ancien";

pub struct Relais {
    dossier: PathBuf,
    programme: PathBuf,
    seul: Mutex<()>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Fiche {
    programme: PathBuf,
}

impl Relais {
    pub fn dans(donnees: &Path, nom: &str) -> Self {
        let dossier = donnees.join(DOSSIER);
        Relais {
            programme: dossier.join(format!("{nom}{}", std::env::consts::EXE_SUFFIX)),
            dossier,
            seul: Mutex::default(),
        }
    }

    pub fn programme(&self) -> &Path {
        &self.programme
    }

    pub fn dossier(&self) -> &Path {
        &self.dossier
    }

    pub fn est(&self, programme: &Path) -> bool {
        let entier = |chemin: &Path| chemin.canonicalize().ok();
        entier(programme).is_some_and(|p| Some(p) == entier(&self.programme))
    }

    pub fn tenir_a_jour(&self, application: &Path) -> io::Result<()> {
        if self.est(application) {
            return Ok(());
        }
        let _seul = self.seul.lock();
        fs::create_dir_all(&self.dossier)?;
        effacer_les_ecartes(&self.dossier, &self.noms());
        let source = application.parent().unwrap_or(application);
        let dll = DLL.map(|nom| (source.join(nom), self.dossier.join(nom)));
        let dll = dll.into_iter().filter(|(source, _)| source.is_file());
        for (source, cible) in dll.chain([(application.to_owned(), self.programme.clone())]) {
            if !meme_contenu(&source, &cible).unwrap_or(false) {
                copier(&source, &cible)?;
            }
        }
        let fiche = Fiche {
            programme: application.to_owned(),
        };
        if self.lire_la_fiche().as_ref() != Some(&fiche) {
            stockage::ecrire(&self.dossier.join(FICHE), &fiche)
                .map_err(|e| io::Error::other(e.to_string()))?;
        }
        Ok(())
    }

    pub fn effacer_les_ecartes_de(&self, application: &Path) {
        if let (Some(dossier), Some(nom)) = (application.parent(), application.file_name()) {
            let mut noms = self.noms();
            noms.push(nom.to_string_lossy().into_owned());
            effacer_les_ecartes(dossier, &noms);
        }
    }

    fn noms(&self) -> Vec<String> {
        let programme = self.programme.file_name().unwrap_or_default();
        let programme = programme.to_string_lossy().into_owned();
        DLL.iter()
            .map(|nom| (*nom).to_owned())
            .chain([programme])
            .collect()
    }

    fn lire_la_fiche(&self) -> Option<Fiche> {
        stockage::lire(&self.dossier.join(FICHE)).ok()?.bon()
    }

    pub fn application(&self, ici: &Path) -> io::Result<PathBuf> {
        if !self.est(ici) {
            return Ok(ici.to_owned());
        }
        let notee = self.lire_la_fiche().map(|fiche| fiche.programme);
        notee.filter(|p| p.is_file()).ok_or_else(|| {
            let raison = "it was moved or deleted: it has to be opened by hand once";
            io::Error::new(io::ErrorKind::NotFound, raison)
        })
    }

    pub fn retirer(&self) -> io::Result<()> {
        match fs::remove_dir_all(&self.dossier) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

fn copier(source: &Path, cible: &Path) -> io::Result<()> {
    let neuf = nom_de_cote(cible, "neuf");
    let copie = fs::copy(source, &neuf).and_then(|_| {
        File::options().write(true).open(&neuf)?.sync_all()?;
        ecarter(cible)?;
        fs::rename(&neuf, cible)
    });
    if copie.is_err() {
        let _ = fs::remove_file(&neuf);
    }
    copie
}

fn ecarter(chemin: &Path) -> io::Result<()> {
    if !chemin.exists() {
        return Ok(());
    }
    let ecarte = nom_de_cote(chemin, ECARTE);
    fs::rename(chemin, &ecarte)?;
    let _ = fs::remove_file(ecarte);
    Ok(())
}

pub fn nom_de_cote(chemin: &Path, fin: &str) -> PathBuf {
    let depuis = SystemTime::now().duration_since(UNIX_EPOCH);
    let nombre = depuis.map_or(0, |d| d.as_nanos());
    let nom = chemin.file_name().unwrap_or_default().to_string_lossy();
    chemin.with_file_name(format!("{nom}.{nombre}.{fin}"))
}

fn effacer_les_ecartes(dossier: &Path, noms: &[String]) {
    let est_un_ecarte = |fichier: &str| {
        noms.iter().any(|nom| {
            let suite = fichier.strip_prefix(nom.as_str());
            let suite = suite.and_then(|s| s.strip_prefix('.'));
            let nombre = suite.and_then(|s| {
                let ancien = s.strip_suffix(ECARTE);
                ancien.or(s.strip_suffix("neuf"))?.strip_suffix('.')
            });
            nombre.is_some_and(|n| !n.is_empty() && n.bytes().all(|o| o.is_ascii_digit()))
        })
    };
    for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
        if est_un_ecarte(&entree.file_name().to_string_lossy()) {
            let _ = fs::remove_file(entree.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programmes::{lancer, vrai_programme, vraie_dll};
    use tempfile::TempDir;

    struct Scene {
        bac: TempDir,
        application: PathBuf,
        relais: Relais,
    }

    impl Scene {
        fn nouvelle() -> Self {
            let bac = tempfile::tempdir().unwrap();
            let chez_lui = bac.path().join("chez lui");
            fs::create_dir(&chez_lui).unwrap();
            let relais = Relais::dans(&bac.path().join("données"), "Outil");
            let application = chez_lui.join(relais.programme.file_name().unwrap());
            fs::copy(vrai_programme(), &application).unwrap();
            for nom in DLL {
                fs::write(chez_lui.join(nom), vraie_dll(nom, "0.5.0")).unwrap();
            }
            Scene {
                bac,
                application,
                relais,
            }
        }

        fn tenir(&self) {
            self.relais.tenir_a_jour(&self.application).unwrap();
        }

        fn fichiers(&self) -> Vec<String> {
            let entrees = fs::read_dir(&self.relais.dossier).unwrap().flatten();
            let mut noms: Vec<String> = entrees
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            noms.sort();
            noms
        }
    }

    #[test]
    fn le_dossier_de_l_utilisateur_reste_libre() {
        let scene = Scene::nouvelle();
        scene.tenir();
        let mut client = lancer(scene.relais.programme());
        fs::remove_dir_all(scene.application.parent().unwrap()).unwrap();
        assert!(client.try_wait().unwrap().is_none(), "toujours lancé");
        let absente = scene.relais.application(scene.relais.programme());
        assert_eq!(absente.unwrap_err().kind(), io::ErrorKind::NotFound);
        client.kill().unwrap();
        client.wait().unwrap();
        scene.relais.retirer().unwrap();
        scene.relais.retirer().unwrap();
        assert!(!scene.relais.dossier.exists());
    }

    #[test]
    fn une_autre_version_se_pose_meme_si_le_client_est_ouvert() {
        let scene = Scene::nouvelle();
        scene.tenir();
        let mut client = lancer(scene.relais.programme());
        let mut neuve = fs::read(&scene.application).unwrap();
        neuve.extend_from_slice(b"une autre version");
        fs::write(&scene.application, &neuve).unwrap();
        let dll = scene.application.with_file_name(DLL[0]);
        fs::write(dll, vraie_dll(DLL[0], "0.6.0")).unwrap();
        scene.tenir();
        assert!(client.try_wait().unwrap().is_none(), "toujours lancé");
        assert_eq!(fs::read(scene.relais.programme()).unwrap(), neuve);
        let posee = fs::read(scene.relais.dossier.join(DLL[0])).unwrap();
        assert_eq!(posee, vraie_dll(DLL[0], "0.6.0"));
        let mut autre = lancer(scene.relais.programme());
        assert!(autre.try_wait().unwrap().is_none(), "elle se lance");
        for client in [&mut client, &mut autre] {
            client.kill().unwrap();
            client.wait().unwrap();
        }
        scene.tenir();
        let nom = scene.relais.programme.file_name().unwrap();
        let mut attendus = [FICHE, DLL[0], DLL[1], nom.to_str().unwrap()];
        attendus.sort_unstable();
        assert_eq!(scene.fichiers(), attendus, "l'ancienne est effacée");
    }

    #[test]
    fn une_copie_abimee_ou_absente_se_repare() {
        let scene = Scene::nouvelle();
        scene.tenir();
        let bonne = fs::read(&scene.application).unwrap();
        let mut abimee = bonne.clone();
        abimee[1_000] ^= 1;
        for mauvaise in [Some(abimee.as_slice()), Some(b""), None] {
            match mauvaise {
                Some(octets) => fs::write(scene.relais.programme(), octets).unwrap(),
                None => fs::remove_dir_all(&scene.relais.dossier).unwrap(),
            }
            scene.tenir();
            assert_eq!(fs::read(scene.relais.programme()).unwrap(), bonne);
        }
        let avant = fs::metadata(scene.relais.programme()).unwrap();
        scene.tenir();
        let apres = fs::metadata(scene.relais.programme()).unwrap();
        assert_eq!(avant.modified().unwrap(), apres.modified().unwrap());
    }

    #[test]
    fn elle_sait_ou_est_l_application() {
        let scene = Scene::nouvelle();
        scene.tenir();
        let copie = scene.relais.programme();
        assert!(scene.relais.est(copie) && !scene.relais.est(&scene.application));
        let trouvee = scene.relais.application(copie).unwrap();
        assert_eq!(trouvee, scene.application);
        let directe = scene.relais.application(&scene.application).unwrap();
        assert_eq!(directe, scene.application);
        let ailleurs = scene.bac.path().join("ailleurs");
        fs::rename(scene.application.parent().unwrap(), &ailleurs).unwrap();
        let deplacee = ailleurs.join(scene.application.file_name().unwrap());
        scene.relais.tenir_a_jour(&deplacee).unwrap();
        assert_eq!(scene.relais.application(copie).unwrap(), deplacee);
        scene.relais.tenir_a_jour(copie).unwrap();
        assert_eq!(scene.relais.application(copie).unwrap(), deplacee);
    }

    #[test]
    fn seuls_nos_ecartes_partent() {
        let bac = tempfile::tempdir().unwrap();
        let noms = ["Outil.exe".to_owned()];
        let gardes = [
            "Outil.exe",
            "Outil.exe.a1.ancien",
            "Outil.exe.ancien",
            "notes.12.ancien",
        ];
        for nom in gardes
            .iter()
            .chain(&["Outil.exe.12.ancien", "Outil.exe.7.neuf"])
        {
            fs::write(bac.path().join(nom), b"x").unwrap();
        }
        effacer_les_ecartes(bac.path(), &noms);
        let mut restes: Vec<_> = fs::read_dir(bac.path()).unwrap().flatten().collect();
        restes.sort_by_key(|e| e.file_name());
        let restes: Vec<_> = restes.iter().map(|e| e.file_name()).collect();
        assert_eq!(restes, gardes);
    }
}
