use super::*;
use crate::{verrouiller, CoffreEnMemoire};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};

type Photo = BTreeMap<String, Vec<u8>>;
const ANCIENNE: &str = "https://discord.invalid/ancienne";

fn reprendre(anciens: &[Lieux], neuf: &Lieux) -> Option<String> {
    demenager(anciens, neuf).unwrap().fait
}

fn photo(racine: &Path) -> Photo {
    fn visiter(racine: &Path, dossier: &Path, vus: &mut Photo) {
        for entree in fs::read_dir(dossier).into_iter().flatten() {
            let chemin = entree.unwrap().path();
            if chemin.is_dir() {
                visiter(racine, &chemin, vus);
            } else {
                let nom = relatif(&chemin, racine).to_str().unwrap();
                vus.insert(nom.replace('\\', "/"), fs::read(&chemin).unwrap());
            }
        }
    }
    let mut vus = Photo::new();
    visiter(racine, racine, &mut vus);
    vus
}

fn poser(racine: &Path, chemin: &str, contenu: &str) {
    let fichier = racine.join(chemin);
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    let _ = fs::remove_file(&fichier);
    fs::write(fichier, contenu).unwrap();
}

fn lieux(bac: &Path, nom: &str) -> Lieux {
    Lieux {
        nom: nom.to_owned(),
        donnees: bac.join(format!("fr.{nom}.bureau")),
        sauvegardes: bac.join(crate::dossier_des_sauvegardes(nom)),
        coffre: Box::<CoffreEnMemoire>::default(),
    }
}

const REPRIS: [&str; 17] = [
    "assistant.json",
    "contents/12/base.json",
    "contents/12/cochage.json",
    "contents/12/etat.json",
    "contents/345/etat.json",
    "distants.json",
    "envois/77-12/contenu/a.gma",
    "envois/77-12/suspens.json",
    "fenetre.json",
    "images/12-0.png",
    "journal.txt",
    "liens.json",
    "listes/9.json",
    "pages_vides.json",
    "reglages.json",
    "steam/9-1.gma",
    "steam/comptes-rendus/5.json",
];

fn ancien(bac: &Path, nom: &str) -> Lieux {
    let ancien = lieux(bac, nom);
    for chemin in REPRIS {
        poser(&ancien.donnees, chemin, &format!("{nom} {chemin}"));
    }
    for chemin in [
        "EBWebView/Default/Cookies",
        "apercus/1.png",
        "vignettes/1.png",
        "verrou",
        "steam/envoi.verrou",
        "steam/9-2.partiel",
    ] {
        poser(&ancien.donnees, chemin, "");
    }
    for chemin in [
        "2026-12-20 10h00m00/Armes/.sauvegarde.json",
        "2026-12-20 10h00m00/Armes/lua/a.lua",
        "2026-12-20 10h00m00/Sons/.sauvegarde.json",
        "2026-12-26 18h30m12/Armes/.sauvegarde.json",
        "2026-12-26 18h30m12/Armes/lua/b.lua",
        "à moi.txt",
    ] {
        poser(&ancien.sauvegardes, chemin, &format!("{nom} {chemin}"));
    }
    ancien.coffre.ecrire(Some(ANCIENNE)).unwrap();
    ancien
}

fn attendu(ancien: &Lieux) -> Photo {
    let mut attendu = photo(&ancien.donnees);
    attendu.retain(|chemin, _| REPRIS.contains(&chemin.as_str()));
    attendu
}

fn sans_marque(neuf: &Lieux) -> Photo {
    let mut vu = photo(&neuf.donnees);
    assert!(vu.remove(FICHIER).is_some(), "{vu:?}");
    vu
}

fn rien_d_autre(bac: &Path) {
    for entree in fs::read_dir(bac).unwrap() {
        let nom = entree.unwrap().file_name().into_string().unwrap();
        assert!(
            !nom.ends_with(PROVISOIRE) && !nom.ends_with(ECARTE),
            "{nom}"
        );
    }
}

#[test]
fn tout_est_repris_une_seule_fois() {
    let bac = tempfile::tempdir().unwrap();
    let anciens = [ancien(bac.path(), "vieux")];
    let neuf = lieux(bac.path(), "neuf");
    let avant = (photo(&anciens[0].donnees), photo(&anciens[0].sauvegardes));
    let fait = reprendre(&anciens, &neuf).unwrap();
    assert!(fait.contains("17 files, 4 backups"), "{fait}");
    assert_eq!(sans_marque(&neuf), attendu(&anciens[0]));
    assert_eq!(photo(&neuf.sauvegardes), avant.1);
    assert_eq!(neuf.coffre.lire().as_deref(), Some(ANCIENNE));
    rien_d_autre(bac.path());

    poser(&neuf.donnees, "liens.json", "neuf");
    fs::remove_dir_all(neuf.sauvegardes.join("2026-12-20 10h00m00")).unwrap();
    neuf.coffre.ecrire(None).unwrap();
    poser(&anciens[0].donnees, "reglages.json", "changé");
    let garde = (photo(&neuf.donnees), photo(&neuf.sauvegardes));
    for _ in 0..2 {
        assert_eq!(reprendre(&anciens, &neuf), None);
    }
    assert_eq!((photo(&neuf.donnees), photo(&neuf.sauvegardes)), garde);
    assert_eq!(neuf.coffre.lire(), None);

    poser(&anciens[0].donnees, "reglages.json", "vieux reglages.json");
    let apres = (photo(&anciens[0].donnees), photo(&anciens[0].sauvegardes));
    assert_eq!(apres, avant);
    assert_eq!(anciens[0].coffre.lire().as_deref(), Some(ANCIENNE));
}

fn couper(anciens: &[Lieux], neuf: &Lieux, n: usize) -> bool {
    let reste = Cell::new(n);
    let etape = || {
        if reste.get() == 0 {
            std::panic::resume_unwind(Box::new("coupure"));
        }
        reste.set(reste.get() - 1);
    };
    catch_unwind(AssertUnwindSafe(|| {
        faire(anciens, neuf, &etape).map(drop).unwrap();
    }))
    .is_ok()
}

#[test]
fn coupure_a_chaque_etape() {
    let mut coupures = 0;
    for deja in [false, true] {
        for n in 0.. {
            let bac = tempfile::tempdir().unwrap();
            let anciens = [ancien(bac.path(), "vieux")];
            let neuf = lieux(bac.path(), "neuf");
            if deja {
                poser(&neuf.donnees, "EBWebView/x", "");
                poser(&neuf.donnees, "journal.txt", "vide");
            }
            let avant = (photo(&anciens[0].donnees), photo(&anciens[0].sauvegardes));
            let fini = couper(&anciens, &neuf, n);
            let ancien = &anciens[0];
            let apres = (photo(&ancien.donnees), photo(&ancien.sauvegardes));
            assert_eq!(apres, avant, "l'ancien a changé, étape {n}");
            let complet = !est_neuf(&neuf.donnees);
            if complet {
                assert_eq!(sans_marque(&neuf), attendu(ancien), "étape {n}");
            } else {
                drop(verrouiller(&ancien.donnees).unwrap());
                poser(&ancien.donnees, "liens.json", "un lien de plus");
                poser(&ancien.sauvegardes, "2026-12-27 09h00m00/Armes/x", "x");
                ancien
                    .coffre
                    .ecrire(Some("https://discord.invalid/2"))
                    .unwrap();
            }
            couper(&anciens, &neuf, n % 7);
            couper(&anciens, &neuf, n % 23);
            reprendre(&anciens, &neuf);
            assert_eq!(sans_marque(&neuf), attendu(ancien), "étape {n}");
            assert_eq!(photo(&neuf.sauvegardes), photo(&ancien.sauvegardes));
            assert_eq!(neuf.coffre.lire(), ancien.coffre.lire(), "étape {n}");
            rien_d_autre(bac.path());
            assert_eq!(reprendre(&anciens, &neuf), None);
            if fini {
                break;
            }
            coupures += 1;
        }
    }
    assert!(coupures > 100, "{coupures}");
}

#[test]
fn ancien_encore_ouvert() {
    let bac = tempfile::tempdir().unwrap();
    let anciens = [ancien(bac.path(), "vieux")];
    let neuf = lieux(bac.path(), "neuf");
    let refus = || demenager(&anciens, &neuf).map(drop).unwrap_err();

    let ouvert = verrouiller(&anciens[0].donnees).unwrap();
    let erreur = refus();
    assert_eq!(erreur.code, "ancien_outil_ouvert");
    let phrase = erreur.detail(coeur::Langue::nommee("fr").unwrap());
    assert_eq!(phrase, "neuf le remplace. Ferme vieux, puis rouvre neuf.");
    drop(ouvert);

    let envoi = File::options()
        .write(true)
        .open(anciens[0].donnees.join("steam/envoi.verrou"))
        .unwrap();
    envoi.try_lock().unwrap();
    assert_eq!(refus().code, "ancien_outil_envoie");
    drop(envoi);
    assert!(!neuf.donnees.exists() && !neuf.sauvegardes.exists());

    let tenu = demenager(&anciens, &neuf).unwrap();
    assert!(tenu.fait.is_some());
    let refuse = verrouiller(&anciens[0].donnees).unwrap_err();
    assert_eq!(refuse.code, "deja_ouvert");
    drop(tenu);
    let ouvert = verrouiller(&anciens[0].donnees).unwrap();
    assert_eq!(refus().code, "ancien_outil_ouvert", "même une fois repris");
    drop(ouvert);
    assert_eq!(reprendre(&anciens, &neuf), None);
}

#[test]
fn rien_a_reprendre() {
    let bac = tempfile::tempdir().unwrap();
    let anciens = [lieux(bac.path(), "vieux")];
    let neuf = lieux(bac.path(), "neuf");
    assert_eq!(reprendre(&anciens, &neuf), None);
    assert_eq!(
        fs::read_dir(bac.path()).unwrap().count(),
        0,
        "rien ne se crée"
    );

    let anciens = [ancien(bac.path(), "vieux")];
    fs::remove_dir_all(&anciens[0].donnees).unwrap();
    reprendre(&anciens, &neuf);
    assert_eq!(photo(&neuf.sauvegardes), photo(&anciens[0].sauvegardes));
    assert!(!neuf.donnees.exists() && neuf.coffre.lire().is_none());
}

#[test]
fn un_outil_deja_utilise_ne_change_pas() {
    let bac = tempfile::tempdir().unwrap();
    let anciens = [ancien(bac.path(), "vieux")];
    let neuf = lieux(bac.path(), "neuf");
    poser(&neuf.donnees, "liens.json", "à moi");
    neuf.coffre
        .ecrire(Some("https://discord.invalid/mienne"))
        .unwrap();
    let avant = photo(&neuf.donnees);
    assert_eq!(reprendre(&anciens, &neuf), None);
    assert_eq!(photo(&neuf.donnees), avant);
    assert!(!neuf.sauvegardes.exists());
    assert_ne!(neuf.coffre.lire().as_deref(), Some(ANCIENNE));
}

#[test]
fn copie_abimee() {
    for abimer in ["liens.json", "contents/12/etat.json"] {
        let bac = tempfile::tempdir().unwrap();
        let anciens = [ancien(bac.path(), "vieux")];
        let neuf = lieux(bac.path(), "neuf");
        let copie = a_cote(&neuf.donnees, PROVISOIRE).join(abimer);
        let etape = || {
            if copie.exists() {
                let taille = fs::metadata(&copie).unwrap().len() as usize;
                fs::write(&copie, "x".repeat(taille)).unwrap();
            }
        };
        let erreur = faire(&anciens, &neuf, &etape).map(drop).unwrap_err();
        assert_eq!(erreur.code, "demenagement_rate");
        assert!(erreur.technique.unwrap().contains("different"));
        assert!(!neuf.donnees.exists());
        reprendre(&anciens, &neuf);
        assert_eq!(sans_marque(&neuf), attendu(&anciens[0]));
    }
}

#[cfg(windows)]
#[test]
fn adresse_discord_de_windows() {
    let bac = tempfile::tempdir().unwrap();
    let coffre = |nom: &str| {
        let coffre = crate::CoffreWindows::nouveau(&format!("essai-automatique/{nom}"));
        coffre.ecrire(None).unwrap();
        Box::new(coffre)
    };
    let anciens = [Lieux {
        coffre: coffre("vieux"),
        ..ancien(bac.path(), "vieux")
    }];
    anciens[0].coffre.ecrire(Some(ANCIENNE)).unwrap();
    let neuf = Lieux {
        coffre: coffre("neuf"),
        ..lieux(bac.path(), "neuf")
    };
    reprendre(&anciens, &neuf);
    let lues = [neuf.coffre.lire(), anciens[0].coffre.lire()];
    for coffre in [&neuf.coffre, &anciens[0].coffre] {
        coffre.ecrire(None).unwrap();
    }
    assert_eq!(lues.map(Option::unwrap), [ANCIENNE, ANCIENNE]);
}

#[test]
fn plusieurs_anciens_noms() {
    let bac = tempfile::tempdir().unwrap();
    let anciens = [ancien(bac.path(), "recent"), ancien(bac.path(), "vieux")];
    anciens[0].coffre.ecrire(None).unwrap();
    poser(&anciens[1].sauvegardes, "2025-01-01 00h00m00/Vieux/x", "x");
    let neuf = lieux(bac.path(), "neuf");
    reprendre(&anciens, &neuf);
    assert_eq!(sans_marque(&neuf), attendu(&anciens[0]));
    assert_eq!(
        neuf.coffre.lire(),
        None,
        "celle du plus vieux ne revient pas"
    );
    let mut sauvegardes = photo(&anciens[1].sauvegardes);
    sauvegardes.extend(photo(&anciens[0].sauvegardes));
    assert_eq!(photo(&neuf.sauvegardes), sauvegardes);

    let bac = tempfile::tempdir().unwrap();
    let anciens = [lieux(bac.path(), "recent"), ancien(bac.path(), "vieux")];
    let neuf = lieux(bac.path(), "neuf");
    reprendre(&anciens, &neuf);
    assert_eq!(sans_marque(&neuf), attendu(&anciens[1]));
    assert_eq!(neuf.coffre.lire().as_deref(), Some(ANCIENNE));
}
