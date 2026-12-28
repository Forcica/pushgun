use super::*;
use crate::mises_a_jour::tests::{archive, emballer, version_publiee};
use crate::programmes::{lancer, vrai_programme, vraie_dll};
use std::cell::Cell;
use tempfile::TempDir;

const SUFFIXE: &str = std::env::consts::EXE_SUFFIX;

fn nom() -> String {
    format!("Outil{SUFFIXE}")
}

fn programme(version: &str) -> Vec<u8> {
    let mut octets = fs::read(vrai_programme()).unwrap();
    octets.extend_from_slice(version.as_bytes());
    octets
}

fn version_de(programme: &[u8]) -> String {
    String::from_utf8_lossy(&programme[programme.len() - 5..]).into_owned()
}

struct Scene {
    _bac: TempDir,
    dossier: PathBuf,
    place: Place,
}

impl Scene {
    fn avec(ancien: &[u8]) -> Self {
        let bac = tempfile::tempdir().unwrap();
        let dossier = bac.path().join("mon dossier");
        fs::create_dir_all(dossier.join("Outil 0.6.0 (2)")).unwrap();
        for (nom, octets) in version_publiee("0.5.0", ancien) {
            fs::write(dossier.join(nom), octets).unwrap();
        }
        fs::write(dossier.join("mes notes.txt"), b"a moi").unwrap();
        let place = Place::de(&dossier.join(nom()), "Outil").unwrap();
        Scene {
            _bac: bac,
            dossier,
            place,
        }
    }

    fn preparer(&self, neuf: &[u8]) -> Prete {
        let archive = emballer(&version_publiee("0.6.0", neuf));
        self.place.preparer("0.6.0", &archive, |_| true).unwrap()
    }

    fn lire(&self, nom: &str) -> Vec<u8> {
        fs::read(self.dossier.join(nom)).unwrap()
    }

    fn entier(dossier: &Path) -> Option<String> {
        let version = version_de(&fs::read(dossier.join(nom())).ok()?);
        let dll = fs::read(dossier.join(DLL[0])).ok()?;
        let sienne = dll.ends_with(format!("dll {version}").as_bytes());
        sienne.then_some(version)
    }

    fn tout_est_a(&self, version: &str) {
        assert_eq!(Scene::entier(&self.dossier).as_deref(), Some(version));
        assert_eq!(
            self.lire("LISEZ-MOI.txt"),
            format!("lisez {version}").as_bytes()
        );
        assert_eq!(self.lire("mes notes.txt"), b"a moi");
        let mut noms: Vec<String> = fs::read_dir(&self.dossier)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        noms.sort();
        let mut attendus = vec![
            "LICENSE.txt".to_owned(),
            "LISEZ-MOI.txt".to_owned(),
            "Outil 0.6.0 (2)".to_owned(),
            nom(),
            LISTE.to_owned(),
            "mes notes.txt".to_owned(),
            DLL[0].to_owned(),
        ];
        attendus.sort();
        assert_eq!(noms, attendus);
    }
}

#[test]
fn la_nouvelle_version_prend_la_place_d_un_programme_lance() {
    let scene = Scene::avec(&programme("0.5.0"));
    for dll in DLL {
        fs::write(scene.dossier.join(dll), vraie_dll(dll, "0.5.0")).unwrap();
    }
    let mut ouvert = lancer(&scene.dossier.join(nom()));
    let mut version = version_publiee("0.6.0", &programme("0.6.0"));
    version[1].1 = vraie_dll(DLL[0], "0.6.0");
    version.push((DLL[1].to_owned(), vraie_dll(DLL[1], "0.6.0")));
    let archive = emballer(&version);
    let se_lance = |essaye: &Path| {
        let mut essaye = lancer(essaye);
        let vivant = essaye.try_wait().unwrap().is_none();
        let _ = essaye.kill();
        let _ = essaye.wait();
        vivant
    };
    let prete = scene.place.preparer("0.6.0", &archive, se_lance).unwrap();
    assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some("0.5.0"));
    prete.basculer().unwrap();
    assert!(ouvert.try_wait().unwrap().is_none(), "toujours lancé");
    assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some("0.6.0"));
    scene.place.ranger("0.6.0");
    let mut neuf = lancer(&scene.dossier.join(nom()));
    assert!(neuf.try_wait().unwrap().is_none(), "elle se lance");
    for programme in [&mut ouvert, &mut neuf] {
        programme.kill().unwrap();
        programme.wait().unwrap();
    }
    scene.place.ranger("0.6.0");
    fs::remove_file(scene.dossier.join(DLL[1])).unwrap();
    scene.tout_est_a("0.6.0");
}

#[test]
fn une_coupure_a_chaque_instant() {
    let (ancien, neuf) = (b"MZ 0.5.0", b"MZ 0.6.0");
    for coupure in 0_u32.. {
        let scene = Scene::avec(ancien);
        let mut prete = scene.preparer(neuf);
        let travail = prete.travail.clone();
        prete.marque.commencee = true;
        prete.marque.ecrire(&travail).unwrap();
        let reste = Cell::new(coupure);
        let coupee = prete.finir(&|| match reste.replace(reste.get().wrapping_sub(1)) {
            0 => Err(io::Error::other("coupure")),
            _ => Ok(()),
        });
        drop(prete);
        match Scene::entier(&scene.dossier) {
            Some(version) => {
                scene.place.ranger(&version);
                scene.tout_est_a(&version);
            }
            None => {
                assert!(!scene.dossier.join(nom()).exists(), "rien qui s'ouvre mal");
                assert_eq!(Scene::entier(&travail).as_deref(), Some("0.6.0"));
                let copie = Place::de(&travail.join(nom()), "Outil").unwrap();
                assert_eq!(copie.secourir(), Some(scene.dossier.join(nom())));
                scene.place.ranger("0.6.0");
                scene.tout_est_a("0.6.0");
            }
        }
        if coupee.is_ok() {
            assert!(coupure > 8, "{coupure}");
            return;
        }
    }
}

#[test]
fn un_echec_remet_l_ancienne() {
    for echec in 0..12_u32 {
        let scene = Scene::avec(b"MZ 0.5.0");
        let prete = scene.preparer(b"MZ 0.6.0");
        let reste = Cell::new(echec);
        let rate = prete.finir(&|| match reste.replace(reste.get().wrapping_sub(1)) {
            0 => Err(io::Error::other("refus")),
            _ => Ok(()),
        });
        if rate.is_err() {
            assert!(prete.remettre());
            oublier(&prete.travail);
            scene.tout_est_a("0.5.0");
        }
    }
}

#[test]
fn les_fichiers_de_l_utilisateur_restent() {
    let scene = Scene::avec(b"MZ 0.5.0");
    fs::write(scene.dossier.join("LISEZ-MOI.txt"), b"mes propres lignes").unwrap();
    fs::write(scene.dossier.join("nouveau.txt"), b"a moi aussi").unwrap();
    fs::remove_file(scene.dossier.join("LICENSE.txt")).unwrap();
    let mut version = version_publiee("0.6.0", b"MZ 0.6.0");
    version.push(("nouveau.txt".to_owned(), b"celui de l'outil".to_vec()));
    version.push(("autre.txt".to_owned(), b"en plus".to_vec()));
    let archive = emballer(&version);
    let prete = scene.place.preparer("0.6.0", &archive, |_| true).unwrap();
    prete.basculer().unwrap();
    scene.place.ranger("0.6.0");
    assert_eq!(scene.lire("LISEZ-MOI.txt"), b"mes propres lignes");
    assert_eq!(scene.lire("nouveau.txt"), b"a moi aussi");
    assert_eq!(scene.lire("mes notes.txt"), b"a moi");
    assert_eq!(scene.lire("autre.txt"), b"en plus");
    assert_eq!(scene.lire("LICENSE.txt"), b"GPL");
    assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some("0.6.0"));
    assert!(scene.dossier.join("Outil 0.6.0 (2)").is_dir());
}

#[test]
fn la_copie_ouverte_sans_coupure_montre_l_autre() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let prete = scene.preparer(b"MZ 0.6.0");
    let copie = Place::de(&prete.travail.join(nom()), "Outil").unwrap();
    assert_eq!(copie.secourir(), Some(scene.dossier.join(nom())));
    assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some("0.5.0"));
    assert_eq!(scene.place.secourir(), None);
    drop(prete);
    scene.place.ranger("0.5.0");
    scene.tout_est_a("0.5.0");
}

#[test]
fn un_programme_renomme_garde_son_nom() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let sien = scene.dossier.join(format!("Mon outil{SUFFIXE}"));
    fs::rename(scene.dossier.join(nom()), &sien).unwrap();
    let place = Place::de(&sien, "Outil").unwrap();
    let archive = emballer(&version_publiee("0.6.0", b"MZ 0.6.0"));
    let prete = place.preparer("0.6.0", &archive, |_| true).unwrap();
    prete.basculer().unwrap();
    assert_eq!(fs::read(sien).unwrap(), b"MZ 0.6.0");
    assert!(!scene.dossier.join(nom()).exists());
}

#[test]
fn ce_qui_ne_va_pas_ne_change_rien() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let bonne = version_publiee("0.6.0", b"MZ 0.6.0");
    let sans = |absent: &str| {
        let reste = bonne.iter().filter(|(nom, _)| nom != absent);
        emballer(&reste.cloned().collect::<Vec<_>>())
    };
    let liste = (LISTE, b"{\"fichiers\":{}}" as &[u8]);
    let nom = nom();
    let programme = (nom.as_str(), b"MZ 0.6.0" as &[u8]);
    let mauvaises = [
        b"pas une archive".to_vec(),
        sans(&nom),
        sans(LISTE),
        archive("", &[programme, liste, ("../dehors.txt", b"x")]),
        archive("", &[programme, liste, ("a/b.txt", b"x")]),
        archive("outil/", &[programme, liste, ("a/b.txt", b"x")]),
        archive("", &[programme, liste, ("C:dehors.txt", b"x")]),
        archive("", &[programme, liste, (MARQUE, b"x")]),
        archive("", &[programme, liste, ("..\\dehors.txt", b"x")]),
    ];
    for mauvaise in mauvaises {
        let refus = scene.place.preparer("0.6.0", &mauvaise, |_| true);
        assert_eq!(refus.err().unwrap().code, "maj_refusee");
        scene.tout_est_a("0.5.0");
    }
    let refus = scene.place.preparer("0.6.0", &emballer(&bonne), |essaye| {
        assert_eq!(
            Scene::entier(essaye.parent().unwrap()).as_deref(),
            Some("0.6.0")
        );
        false
    });
    assert_eq!(refus.err().unwrap().code, "maj_ratee");
    scene.tout_est_a("0.5.0");
    scene.place.exiger_le_droit().unwrap();
    scene.tout_est_a("0.5.0");
}

#[test]
fn un_dossier_disparu_ou_protege_le_dit() {
    let bac = tempfile::tempdir().unwrap();
    let place = Place::de(&bac.path().join("absent").join(nom()), "Outil").unwrap();
    assert!(place.exiger_le_droit().is_err());
    let interdit = io::Error::from(io::ErrorKind::PermissionDenied);
    let refus = refus(Path::new("dossier"), &interdit);
    assert_eq!(refus.code, "maj_dossier_protege");
    assert_eq!(refus.chemin.as_deref(), Some("dossier"));
}

// ─── Ranger pendant un échange ───────────────────────────────────────────────────────────────────

fn commencer(scene: &Scene) -> Prete {
    let mut prete = scene.preparer(b"MZ 0.6.0");
    prete.marque.commencee = true;
    prete.marque.ecrire(&prete.travail).unwrap();
    prete
}

#[test]
fn ranger_avant_l_echange_attend_son_tour() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let prete = scene.preparer(b"MZ 0.6.0");
    scene.place.clone().ranger("0.5.0");
    prete.basculer().unwrap();
    scene.place.ranger("0.6.0");
    scene.tout_est_a("0.6.0");
}

#[test]
fn ranger_pendant_l_echange_ne_touche_a_rien() {
    for moment in 0..14_u32 {
        let scene = Scene::avec(b"MZ 0.5.0");
        let prete = commencer(&scene);
        let reste = Cell::new(moment);
        let fait = prete.finir(&|| {
            if reste.replace(reste.get().wrapping_sub(1)) == 0 {
                scene.place.ranger("0.5.0");
            }
            Ok(())
        });
        fait.unwrap_or_else(|e| panic!("moment {moment}: {e}"));
        drop(prete);
        scene.place.ranger("0.6.0");
        scene.tout_est_a("0.6.0");
    }
}

// ─── Un retour en arrière incomplet ──────────────────────────────────────────────────────────────

fn rater_en_bloquant(scene: &Scene, bloque: &str) -> PathBuf {
    let prete = commencer(scene);
    let place = scene.dossier.join(bloque);
    let fait = prete.finir(&|| {
        if place.exists() {
            return Ok(());
        }
        fs::create_dir_all(place.join("tenu par un autre programme"))?;
        Err(io::Error::other("refus"))
    });
    assert!(fait.is_err());
    assert!(!prete.remettre(), "tout n'est pas revenu");
    prete.travail.clone()
}

#[test]
fn un_programme_qui_ne_revient_pas_reste_a_cote() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let travail = rater_en_bloquant(&scene, &nom());
    let garde = travail.join(AVANT).join(nom());
    assert_eq!(fs::read(&garde).unwrap(), b"MZ 0.5.0");
    scene.place.ranger("0.5.0");
    assert_eq!(fs::read(&garde).unwrap(), b"MZ 0.5.0");
    fs::remove_dir_all(scene.dossier.join(nom())).unwrap();
    scene.place.ranger("0.5.0");
    scene.tout_est_a("0.5.0");
}

#[test]
fn sans_ses_dll_l_ancien_programme_ne_revient_pas() {
    let scene = Scene::avec(b"MZ 0.5.0");
    let travail = rater_en_bloquant(&scene, DLL[0]);
    assert!(!scene.dossier.join(nom()).exists());
    fs::remove_dir_all(scene.dossier.join(DLL[0])).unwrap();
    let copie = Place::de(&travail.join(nom()), "Outil").unwrap();
    assert_eq!(copie.secourir(), Some(scene.dossier.join(nom())));
    scene.place.ranger("0.6.0");
    scene.tout_est_a("0.6.0");
}

#[cfg(windows)]
#[test]
fn un_fichier_tenu_un_instant_n_arrete_pas_l_echange() {
    use std::os::windows::fs::OpenOptionsExt;
    let scene = Scene::avec(b"MZ 0.5.0");
    let prete = scene.preparer(b"MZ 0.6.0");
    let mut en_lecture_seule = fs::OpenOptions::new();
    en_lecture_seule.read(true).share_mode(1);
    let tenu = en_lecture_seule.open(scene.dossier.join(DLL[0])).unwrap();
    let relache = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(80));
        drop(tenu);
    });
    prete.basculer().unwrap();
    relache.join().unwrap();
    scene.place.ranger("0.6.0");
    scene.tout_est_a("0.6.0");
}

#[test]
fn une_version_posee_a_la_main_n_est_pas_remplacee() {
    let scene = Scene::avec(b"MZ 0.5.0");
    scene.preparer(b"MZ 0.6.0").basculer().unwrap();
    for (nom, octets) in version_publiee("0.7.0", b"MZ 0.7.0") {
        fs::write(scene.dossier.join(nom), octets).unwrap();
    }
    scene.place.ranger("0.7.0");
    scene.tout_est_a("0.7.0");
}

// ─── Un fichier changé entre la préparation et l'échange ─────────────────────────────────────────

#[test]
fn un_texte_change_apres_la_preparation_reste() {
    let scene = Scene::avec(b"MZ 0.5.0");
    fs::remove_file(scene.dossier.join("LICENSE.txt")).unwrap();
    let prete = scene.preparer(b"MZ 0.6.0");
    fs::write(scene.dossier.join("LISEZ-MOI.txt"), b"mes propres lignes").unwrap();
    fs::write(scene.dossier.join("LICENSE.txt"), b"a moi aussi").unwrap();
    prete.basculer().unwrap();
    scene.place.ranger("0.6.0");
    assert_eq!(scene.lire("LISEZ-MOI.txt"), b"mes propres lignes");
    assert_eq!(scene.lire("LICENSE.txt"), b"a moi aussi");
    assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some("0.6.0"));
}

#[test]
fn un_texte_change_reste_aussi_quand_l_echange_echoue() {
    for echec in 0..12_u32 {
        let scene = Scene::avec(b"MZ 0.5.0");
        let prete = scene.preparer(b"MZ 0.6.0");
        fs::write(scene.dossier.join("LISEZ-MOI.txt"), b"mes propres lignes").unwrap();
        let reste = Cell::new(echec);
        let rate = prete.finir(&|| match reste.replace(reste.get().wrapping_sub(1)) {
            0 => Err(io::Error::other("refus")),
            _ => Ok(()),
        });
        let version = if rate.is_err() { "0.5.0" } else { "0.6.0" };
        assert!(rate.is_ok() || prete.remettre());
        oublier(&prete.travail);
        assert_eq!(scene.lire("LISEZ-MOI.txt"), b"mes propres lignes");
        assert_eq!(Scene::entier(&scene.dossier).as_deref(), Some(version));
    }
}
