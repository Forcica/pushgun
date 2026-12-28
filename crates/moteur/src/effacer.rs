use crate::demenagement::Lieux;
use crate::liens::contient;
use crate::reglages::{Liens, ReglagesGardes};
use crate::{stockage, verrouiller, NOM_DU_VERROU};
use coeur::addons::{addons_de, est_un_addon};
use coeur::{Erreur, Resultat};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

const PATIENCE: Duration = Duration::from_secs(8);

pub fn effacer(lieux: &Lieux) -> Resultat<()> {
    let donnees = &lieux.donnees;
    if donnees.is_dir() {
        let verrou = verrouiller(donnees)?;
        let steam = donnees.join("steam");
        if steam.is_dir() && steam::separe::envoi_en_cours(&steam) {
            return Err(Erreur::simple("envoi_en_cours"));
        }
        let suivis = contents_connus(donnees);
        let entrees = fs::read_dir(donnees).map_err(|e| refus(donnees, &e))?;
        for entree in entrees.flatten() {
            let chemin = entree.path();
            if entree.file_name() != NOM_DU_VERROU && !garde_un_content(&chemin, &suivis) {
                insister(|| retirer(&chemin)).map_err(|e| refus(&chemin, &e))?;
            }
        }
        drop(verrou);
        let _ = fs::remove_file(donnees.join(NOM_DU_VERROU));
        let _ = fs::remove_dir(donnees);
    }
    lieux.coffre.ecrire(None)
}

fn refus(chemin: &Path, erreur: &io::Error) -> Erreur {
    Erreur::ecriture(chemin.display().to_string(), erreur)
}

fn contents_connus(donnees: &Path) -> Vec<PathBuf> {
    let liens = stockage::lire::<Liens>(&donnees.join("liens.json"));
    let reglages = stockage::lire::<ReglagesGardes>(&donnees.join("reglages.json"));
    let liens = liens.ok().and_then(stockage::Lecture::bon);
    let reglages = reglages.ok().and_then(stockage::Lecture::bon);
    let lies = liens.into_iter().flat_map(|l| l.liens);
    let lies = lies.map(|lien| lien.dossier);
    let donnes = reglages.into_iter().flat_map(|r| r.dossiers);
    lies.chain(donnes).map(PathBuf::from).collect()
}

fn garde_un_content(chemin: &Path, suivis: &[PathBuf]) -> bool {
    let est_un_dossier = fs::symlink_metadata(chemin).is_ok_and(|m| m.is_dir());
    est_un_dossier
        && (suivis.iter().any(|suivi| contient(chemin, suivi))
            || est_un_addon(chemin)
            || addons_de(chemin).is_ok_and(|trouves| trouves.iter().any(|a| est_un_addon(a))))
}

fn retirer(chemin: &Path) -> io::Result<()> {
    let retire = match fs::symlink_metadata(chemin) {
        Ok(infos) if infos.is_dir() => fs::remove_dir_all(chemin),
        Ok(infos) if infos.file_type().is_symlink() => {
            fs::remove_file(chemin).or_else(|_| fs::remove_dir(chemin))
        }
        Ok(_) => fs::remove_file(chemin),
        Err(e) => Err(e),
    };
    match retire {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        retire => retire,
    }
}

fn insister(mut geste: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let fin = Instant::now() + PATIENCE;
    loop {
        match geste() {
            Err(_) if Instant::now() < fin => thread::sleep(Duration::from_millis(200)),
            fait => return fait,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reglages::Lien;
    use crate::{Coffre, CoffreEnMemoire};
    use std::sync::Arc;
    use tempfile::TempDir;

    struct Partage(Arc<CoffreEnMemoire>);

    impl Coffre for Partage {
        fn lire(&self) -> Option<String> {
            self.0.lire()
        }
        fn ecrire(&self, secret: Option<&str>) -> Resultat<()> {
            self.0.ecrire(secret)
        }
    }

    struct Scene {
        bac: TempDir,
        lieux: Lieux,
        coffre: Arc<CoffreEnMemoire>,
    }

    impl Scene {
        fn nouvelle() -> Self {
            let bac = TempDir::new().unwrap();
            let coffre = Arc::new(CoffreEnMemoire::default());
            coffre.ecrire(Some("https://exemple/secret")).unwrap();
            let lieux = Lieux {
                nom: "Outil".to_owned(),
                donnees: bac.path().join("donnees"),
                sauvegardes: bac.path().join("Outil Backups"),
                coffre: Box::new(Partage(coffre.clone())),
            };
            let scene = Scene { bac, lieux, coffre };
            for chemin in [
                "donnees/verrou",
                "donnees/journal.txt",
                "donnees/fenetre.json",
                "donnees/contents/12/base.json",
                "donnees/steam/reponse.json",
                "donnees/EBWebView/Default/Cache/data_0",
                "Outil Backups/2026/materials/a.vmt",
                "Mes Contents/lampes/materials/a.vmt",
            ] {
                scene.poser(chemin);
            }
            scene
        }

        fn poser(&self, chemin: &str) {
            let chemin = self.bac.path().join(chemin);
            fs::create_dir_all(chemin.parent().unwrap()).unwrap();
            fs::write(chemin, b"x").unwrap();
        }

        fn lier(&self, dossier: &Path) {
            let lien = Lien {
                id: "12".to_owned(),
                dossier: dossier.display().to_string(),
                titre: "Lampes".to_owned(),
            };
            let liens = Liens {
                liens: vec![lien],
                ..Liens::default()
            };
            stockage::ecrire(&self.lieux.donnees.join("liens.json"), &liens).unwrap();
        }

        fn est_la(&self, chemin: &str) -> bool {
            self.bac.path().join(chemin).exists()
        }
    }

    #[test]
    fn tout_part_sauf_les_contents_et_les_sauvegardes() {
        let scene = Scene::nouvelle();
        scene.lier(&scene.bac.path().join("Mes Contents/lampes"));
        effacer(&scene.lieux).unwrap();
        assert!(!scene.est_la("donnees"));
        assert_eq!(scene.coffre.lire(), None);
        assert!(scene.est_la("Outil Backups/2026/materials/a.vmt"));
        assert!(scene.est_la("Mes Contents/lampes/materials/a.vmt"));
        effacer(&scene.lieux).unwrap();
    }

    #[test]
    fn un_content_range_dans_les_donnees_reste() {
        let scene = Scene::nouvelle();
        scene.poser("donnees/a moi/lampes/materials/a.vmt");
        scene.poser("donnees/seul/addon.json");
        scene.poser("donnees/profond/un/deux/notes.txt");
        scene.lier(&scene.lieux.donnees.join("profond/un/deux"));
        effacer(&scene.lieux).unwrap();
        assert!(scene.est_la("donnees/a moi/lampes/materials/a.vmt"));
        assert!(scene.est_la("donnees/seul/addon.json"));
        assert!(scene.est_la("donnees/profond/un/deux/notes.txt"));
        let restes = fs::read_dir(&scene.lieux.donnees).unwrap().count();
        assert_eq!(restes, 3, "le reste est parti");
    }

    #[test]
    fn rien_ne_part_si_l_outil_est_ouvert_ou_envoie() {
        let scene = Scene::nouvelle();
        let ouvert = verrouiller(&scene.lieux.donnees).unwrap();
        let refuse = effacer(&scene.lieux).unwrap_err();
        assert_eq!(refuse.code, "deja_ouvert");
        drop(ouvert);
        let envoi = scene.lieux.donnees.join("steam/envoi.verrou");
        let envoi = fs::File::create(envoi).unwrap();
        envoi.try_lock().unwrap();
        let refuse = effacer(&scene.lieux).unwrap_err();
        assert_eq!(refuse.code, "envoi_en_cours");
        assert!(scene.est_la("donnees/contents/12/base.json"));
        assert!(scene.coffre.lire().is_some());
    }

    #[cfg(unix)]
    #[test]
    fn un_raccourci_part_seul() {
        let scene = Scene::nouvelle();
        let ailleurs = scene.bac.path().join("Mes Contents");
        std::os::unix::fs::symlink(&ailleurs, scene.lieux.donnees.join("raccourci")).unwrap();
        effacer(&scene.lieux).unwrap();
        assert!(!scene.est_la("donnees"));
        assert!(scene.est_la("Mes Contents/lampes/materials/a.vmt"));
    }
}
