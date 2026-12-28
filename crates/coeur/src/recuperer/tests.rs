use super::*;
use crate::comparer::{comparer, Options};
use crate::disque::coupure::essai;
use crate::essais::{photo, poser, Bac, Hasard};
use crate::gma::{self, EnTete, Entree, Source};
use crate::parcours::{inventorier, Cache};
use crate::regles;
use crate::types::{Choix, Garder};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

type Photo = BTreeMap<String, Vec<u8>>;

fn contenu(photo: &[(&str, &str)]) -> Photo {
    photo
        .iter()
        .map(|(c, o)| ((*c).to_owned(), o.as_bytes().to_vec()))
        .collect()
}

fn vu(photo: Photo) -> Photo {
    let nom = |c: String| {
        if cfg!(windows) {
            regles::normaliser(&c)
        } else {
            c
        }
    };
    photo.into_iter().map(|(c, o)| (nom(c), o)).collect()
}

fn publier(racine: &Path, nom: &str, fichiers: &Photo) -> Gma {
    let source = racine.join(format!("source-{nom}"));
    let entrees: Vec<Entree> = fichiers
        .iter()
        .map(|(chemin, octets)| {
            poser(&source, chemin, octets);
            let crc = crc32fast::hash(octets);
            Entree {
                fichier: Fichier {
                    chemin: chemin.clone(),
                    taille: octets.len() as u64,
                    crc,
                },
                source: Source::Disque(source.join(chemin)),
            }
        })
        .collect();
    let vers = racine.join(format!("{nom}.gma"));
    gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
    fs::remove_dir_all(&source).unwrap();
    Gma::ouvrir(&vers).unwrap()
}

fn avant() -> Photo {
    contenu(&[
        ("Materials/Vieux/a.vmt", "a1"),
        ("lua/change_en_ligne.lua", "c1"),
        ("lua/conflit_leur.lua", "moi"),
        ("lua/conflit_mien.lua", "moi"),
        ("lua/supprime_en_ligne.lua", "s1"),
        ("materials/disparait/seul.vmt", "d1"),
        ("materials/disparait/profond/seul.vmt", "d2"),
        ("materials/reste/x.vmt", "x1"),
        ("materials/reste/x.psd", "travail"),
        ("lua/a_moi.lua", "nouveau"),
        ("notes.txt", "a garder"),
    ])
}

fn apres() -> Photo {
    contenu(&[
        ("Materials/Vieux/a.vmt", "a1"),
        ("Materials/Vieux/neuf.vmt", "n2"),
        ("lua/change_en_ligne.lua", "c2 plus long"),
        ("lua/conflit_leur.lua", "eux"),
        ("lua/conflit_mien.lua", "moi"),
        ("sound/tout/neuf/b.wav", "b2"),
        ("materials/reste/x.psd", "travail"),
        ("lua/a_moi.lua", "nouveau"),
        ("notes.txt", "a garder"),
    ])
}

fn preparer_scene(racine: &Path) {
    let base = contenu(&[
        ("materials/vieux/a.vmt", "a1"),
        ("lua/change_en_ligne.lua", "c1"),
        ("lua/conflit_leur.lua", "l1"),
        ("lua/conflit_mien.lua", "m1"),
        ("lua/supprime_en_ligne.lua", "s1"),
        ("materials/disparait/seul.vmt", "d1"),
        ("materials/disparait/profond/seul.vmt", "d2"),
        ("materials/reste/x.vmt", "x1"),
    ]);
    let v1 = publier(racine, "v1", &base);
    Base::nouvelle(1, 1000, v1.fichiers().to_vec())
        .enregistrer(&racine.join("base"))
        .unwrap();
    for (chemin, octets) in avant() {
        poser(&racine.join("pack"), &chemin, &octets);
    }
    let en_ligne = contenu(&[
        ("materials/vieux/a.vmt", "a1"),
        ("materials/vieux/neuf.vmt", "n2"),
        ("lua/change_en_ligne.lua", "c2 plus long"),
        ("lua/conflit_leur.lua", "eux"),
        ("lua/conflit_mien.lua", "m2"),
        ("sound/tout/neuf/b.wav", "b2"),
    ]);
    publier(racine, "v2", &en_ligne);
}

fn choix() -> [Choix; 2] {
    [
        ("lua/conflit_leur.lua", Garder::Leur),
        ("lua/conflit_mien.lua", Garder::Mien),
    ]
    .map(|(chemin, garder)| Choix {
        chemin: chemin.into(),
        garder,
    })
}

fn lancer(racine: &Path, reponse: Reponse, suivi: Suivi) -> Resultat<Bilan> {
    lancer_apres(racine, reponse, suivi, || {})
}

fn lancer_apres(
    racine: &Path,
    reponse: Reponse,
    suivi: Suivi,
    entre_temps: impl FnOnce(),
) -> Resultat<Bilan> {
    let inventaire = inventorier(
        &racine.join("pack"),
        &mut Cache::en_memoire(),
        Suivi::muet(),
    )?;
    let base = Base::lire(&racine.join("base"))?;
    let gma = Gma::ouvrir(&racine.join("v2.gma"))?;
    let anciens = base.as_ref().map(|b| b.fichiers.as_slice());
    let comparaison = comparer(
        anciens,
        &inventaire,
        Some(gma.fichiers()),
        Options::default(),
    )?;
    entre_temps();
    recuperer(
        Recuperation {
            id: "5",
            nom: "Murs, toits",
            inventaire: &inventaire,
            comparaison: &comparaison,
            reponse,
            gma: &gma,
            version: 2,
            maj_le: 2000,
            marque: None,
            version_avant: base.as_ref().map(|b| b.version),
            sauvegardes: &Sauvegardes::dans(&racine.join("sauvegardes")),
            fichier_base: &racine.join("base"),
        },
        suivi,
    )
}

fn reprise(racine: &Path) -> Resultat<Reprise> {
    let sauvegardes = Sauvegardes::dans(&racine.join("sauvegardes"));
    reprendre(&racine.join("pack"), &sauvegardes, &racine.join("base"))
}

fn version_de_base(racine: &Path) -> u32 {
    Base::lire(&racine.join("base")).unwrap().unwrap().version
}

fn sauves(racine: &Path) -> Vec<Vec<u8>> {
    photo(&racine.join("sauvegardes"))
        .into_iter()
        .filter(|(nom, _)| !nom.ends_with(".sauvegarde.json"))
        .map(|(_, octets)| octets)
        .collect()
}

fn verifier_intact(racine: &Path) {
    assert_eq!(photo(&racine.join("pack")), vu(avant()));
    assert!(!racine.join("pack/.recuperation").exists());
    assert!(!racine.join("pack/sound").exists());
    assert_eq!(version_de_base(racine), 1);
}

#[test]
fn recuperation_complete() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let e = lancer(&racine, Reponse::Choix(&[]), Suivi::muet()).unwrap_err();
    assert!(e.est("conflit"));
    verifier_intact(&racine);

    let bilan = lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap();
    assert_eq!((bilan.ajoutes, bilan.modifies, bilan.supprimes), (2, 2, 4));
    assert_eq!(photo(&racine.join("pack")), vu(apres()));
    assert!(!racine.join("pack/materials/disparait").exists());
    assert!(!racine.join("pack/.recuperation").exists());
    assert_eq!(version_de_base(&racine), 2);
    let sauvegarde = bilan.sauvegarde.unwrap();
    assert_eq!(
        fs::read(sauvegarde.join("lua/conflit_leur.lua")).unwrap(),
        b"moi"
    );
    assert_eq!(
        fs::read(sauvegarde.join("materials/disparait/seul.vmt")).unwrap(),
        b"d1"
    );
    assert_eq!(sauves(&racine).len(), 6);
    assert_eq!(reprise(&racine).unwrap(), Reprise::Rien);

    let bilan = lancer(&racine, Reponse::Choix(&[]), Suivi::muet()).unwrap();
    assert_eq!((bilan.ajoutes, bilan.modifies, bilan.supprimes), (0, 0, 0));
    assert!(bilan.sauvegarde.is_none());
}

#[test]
fn garder_mon_dossier_n_ecrit_que_la_base() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    fs::remove_file(racine.join("base")).unwrap();
    lancer(&racine, Reponse::GarderDossier, Suivi::muet()).unwrap();
    assert_eq!(photo(&racine.join("pack")), vu(avant()));
    assert_eq!(version_de_base(&racine), 2);
}

#[test]
fn prendre_en_ligne_sans_base_ne_supprime_rien() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    fs::remove_file(racine.join("base")).unwrap();
    let bilan = lancer(&racine, Reponse::PrendreEnLigne, Suivi::muet()).unwrap();
    assert_eq!((bilan.ajoutes, bilan.modifies, bilan.supprimes), (2, 3, 0));
    let pack = photo(&racine.join("pack"));
    assert_eq!(pack["lua/a_moi.lua"], b"nouveau");
    assert_eq!(pack["lua/supprime_en_ligne.lua"], b"s1");
    assert_eq!(pack["lua/conflit_mien.lua"], b"m2");
}

#[test]
fn dossier_vide_se_remplit() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    fs::remove_dir_all(racine.join("pack")).unwrap();
    assert!(lancer(&racine, Reponse::Choix(&[]), Suivi::muet())
        .unwrap_err()
        .est("dossier_absent"));
    fs::create_dir(racine.join("pack")).unwrap();
    let bilan = lancer(&racine, Reponse::Choix(&[]), Suivi::muet()).unwrap();
    assert_eq!(bilan.ajoutes, 6);
    assert_eq!(photo(&racine.join("pack")).len(), 6);
}

#[test]
fn change_entre_temps() {
    type Changer = fn(&Path);
    let cas: [(&str, &str, Changer); 5] = [
        ("dossier_change", "lua/change_en_ligne.lua", |p| {
            poser(p, "lua/change_en_ligne.lua", b"XX")
        }),
        ("dossier_change", "lua/change_en_ligne.lua", |p| {
            poser(p, "lua/change_en_ligne.lua", b"plus long")
        }),
        ("dossier_change", "lua/supprime_en_ligne.lua", |p| {
            fs::remove_file(p.join("lua/supprime_en_ligne.lua")).unwrap();
        }),
        ("dossier_change", "sound/tout/neuf/b.wav", |p| {
            poser(p, "sound/tout/neuf/b.wav", b"apparu")
        }),
        ("place_prise_dossier", "sound/tout/neuf/b.wav", |p| {
            fs::create_dir_all(p.join("sound/tout/neuf/b.wav")).unwrap();
        }),
    ];
    for (code, chemin, changer) in cas {
        let bac = Bac::nouveau();
        let racine = bac.chemin("");
        preparer_scene(&racine);
        let pack = racine.join("pack");
        let changer = || changer(&pack);
        let e =
            lancer_apres(&racine, Reponse::Choix(&choix()), Suivi::muet(), changer).unwrap_err();
        assert!(e.est(code), "{chemin} : {e}");
        assert_eq!(e.chemin.as_deref(), Some(chemin));
        assert!(!pack.join(".recuperation").exists());
        assert_eq!(fs::read(pack.join("lua/conflit_leur.lua")).unwrap(), b"moi");
        assert_eq!(version_de_base(&racine), 1);
        assert!(sauves(&racine).is_empty());
    }
}

#[test]
fn annulation_pendant_la_preparation() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let annule = AtomicBool::new(false);
    let arreter = |fait, _| annule.store(fait > 5, Ordering::Relaxed);
    let suivi = Suivi::nouveau(&arreter, &annule);
    assert!(lancer(&racine, Reponse::Choix(&choix()), suivi)
        .unwrap_err()
        .est("annule"));
    verifier_intact(&racine);
    assert!(sauves(&racine).is_empty());
}

#[test]
fn version_recue_abimee() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let mut octets = fs::read(racine.join("v2.gma")).unwrap();
    let rang = octets.len() - 5;
    octets[rang] ^= 1;
    fs::write(racine.join("v2.gma"), octets).unwrap();
    let e = lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap_err();
    assert!(e.est("telechargement_abime"));
    verifier_intact(&racine);
}

#[test]
fn fichier_en_lecture_seule() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let cible = racine.join("pack/lua/change_en_ligne.lua");
    let mut droits = fs::metadata(&cible).unwrap().permissions();
    droits.set_readonly(true);
    fs::set_permissions(&cible, droits.clone()).unwrap();
    let e = lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap_err();
    assert!(e.est("fichier_protege"));
    assert_eq!(e.chemin.as_deref(), Some("lua/change_en_ligne.lua"));
    verifier_intact(&racine);
    #[allow(clippy::permissions_set_readonly_false)]
    droits.set_readonly(false);
    fs::set_permissions(&cible, droits).unwrap();
}

#[cfg(windows)]
#[test]
fn fichier_ouvert_ailleurs() {
    use std::os::windows::fs::OpenOptionsExt;
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let cible = racine.join("pack/lua/change_en_ligne.lua");
    let ouvert = || {
        fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&cible)
            .unwrap()
    };
    let tenu = ouvert();
    let e = lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap_err();
    assert!(e.est("fichier_ouvert"), "{e:?}");
    assert_eq!(e.chemin.as_deref(), Some("lua/change_en_ligne.lua"));
    verifier_intact(&racine);
    drop(tenu);

    let tenu = std::sync::Mutex::new(None);
    let jamais = AtomicBool::new(false);
    let au_dernier_moment = |fait, total| {
        if fait == total {
            *tenu.lock().unwrap() = Some(ouvert());
        }
    };
    let suivi = Suivi::nouveau(&au_dernier_moment, &jamais);
    let e = lancer(&racine, Reponse::Choix(&choix()), suivi).unwrap_err();
    assert!(e.est("fichier_ouvert"), "{e:?}");
    verifier_intact(&racine);
    *tenu.lock().unwrap() = None;
    lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap();
}

#[test]
fn deux_outils_en_meme_temps() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let dedans = AtomicBool::new(false);
    let jamais = AtomicBool::new(false);
    let seconde = |_: u64, _: u64| {
        if !dedans.swap(true, Ordering::SeqCst) {
            assert!(reprise(&racine).unwrap_err().est("deja_en_cours"));
        }
    };
    lancer(
        &racine,
        Reponse::Choix(&choix()),
        Suivi::nouveau(&seconde, &jamais),
    )
    .unwrap();
    assert!(dedans.load(Ordering::SeqCst));
    assert_eq!(version_de_base(&racine), 2);
}

#[test]
fn processus_a_couper() {
    let Ok(racine) = std::env::var("COEUR_COUPURE") else {
        return;
    };
    let racine = PathBuf::from(racine);
    let apres = std::env::var("COEUR_APRES").unwrap().parse().unwrap();
    let geste = std::env::var("COEUR_GESTE").unwrap();
    essai::armer(apres);
    match geste.as_str() {
        "recuperer" => drop(lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap()),
        _ => drop(reprise(&racine).unwrap()),
    }
}

fn couper(racine: &Path, geste: &str, apres: u64) -> bool {
    let sortie = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "recuperer::tests::processus_a_couper",
            "--test-threads=1",
        ])
        .env("COEUR_COUPURE", racine)
        .env("COEUR_APRES", apres.to_string())
        .env("COEUR_GESTE", geste)
        .output()
        .unwrap();
    match sortie.status.code() {
        Some(0) => true,
        Some(essai::CODE) => false,
        _ => panic!(
            "{geste} {apres} : {}",
            String::from_utf8_lossy(&sortie.stdout)
        ),
    }
}

fn verifier_entier(racine: &Path, note: &str) -> bool {
    let pack = photo(&racine.join("pack"));
    assert!(!racine.join("pack/.recuperation").exists(), "{note}");
    let nouvelle = match version_de_base(racine) {
        1 => false,
        2 => true,
        v => panic!("{note} : version {v}"),
    };
    if nouvelle {
        assert_eq!(pack, vu(apres()), "{note}");
        assert!(!racine.join("pack/materials/disparait").exists(), "{note}");
        let sauves = sauves(racine);
        for perdu in ["moi", "c1", "s1", "d1", "d2", "x1"] {
            assert!(
                sauves.contains(&perdu.as_bytes().to_vec()),
                "{note} : {perdu}"
            );
        }
    } else {
        assert_eq!(pack, vu(avant()), "{note}");
        assert!(!racine.join("pack/sound").exists(), "{note}");
    }
    nouvelle
}

#[test]
fn coupure_a_chaque_etape() {
    let (mut annulees, mut terminees) = (0, 0);
    for apres in 0.. {
        let bac = Bac::nouveau();
        let racine = bac.chemin("");
        preparer_scene(&racine);
        let fini = couper(&racine, "recuperer", apres);
        if fini {
            assert!(verifier_entier(&racine, "sans coupure"));
            break;
        }
        couper(&racine, "reprendre", apres % 7);
        couper(&racine, "reprendre", apres % 11);
        reprise(&racine).unwrap();
        if verifier_entier(&racine, &format!("coupure {apres}")) {
            terminees += 1;
        } else {
            annulees += 1;
        }
        assert_eq!(reprise(&racine).unwrap(), Reprise::Rien);
    }
    println!("{annulees} coupures annulées, {terminees} terminées");
    assert!(
        annulees > 20 && terminees > 15,
        "{annulees} annulees, {terminees} terminees"
    );
}

fn couper_apres_journal(racine: &Path, faits: usize) {
    for apres in 0.. {
        let _ = fs::remove_dir_all(racine);
        fs::create_dir_all(racine).unwrap();
        preparer_scene(racine);
        assert!(!couper(racine, "recuperer", apres), "journal jamais vu");
        let attente = racine.join("pack/.recuperation/nouveaux");
        let restants = fs::read_dir(&attente).map_or(0, |d| d.count());
        if racine.join("pack/.recuperation/journal.json").exists() && restants == 4 - faits {
            return;
        }
    }
}

#[test]
fn reprise_avec_un_nouveau_fichier_perdu_ou_abime() {
    for faits in 0..4 {
        for abimer in [true, false] {
            let bac = Bac::nouveau();
            let racine = bac.chemin("scene");
            couper_apres_journal(&racine, faits);
            let attente = racine.join("pack/.recuperation/nouveaux");
            for entree in fs::read_dir(&attente).unwrap() {
                let chemin = entree.unwrap().path();
                if abimer {
                    fs::write(&chemin, b"zero").unwrap();
                } else {
                    fs::remove_file(&chemin).unwrap();
                }
            }
            assert_eq!(reprise(&racine).unwrap(), Reprise::Annulee);
            assert!(!verifier_entier(&racine, &format!("{faits} faits")));
        }
    }
}

#[test]
fn reprise_apres_un_travail_de_l_utilisateur() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("scene");
    couper_apres_journal(&racine, 0);
    poser(
        &racine.join("pack"),
        "lua/conflit_leur.lua",
        b"travail du soir",
    );
    poser(&racine.join("pack"), "lua/supprime_en_ligne.lua", b"refait");
    assert_eq!(reprise(&racine).unwrap(), Reprise::Terminee);
    let pack = photo(&racine.join("pack"));
    assert_eq!(pack["lua/conflit_leur.lua"], b"eux");
    assert_eq!(pack["lua/supprime_en_ligne.lua"], b"refait");
    assert!(sauves(&racine).contains(&b"travail du soir".to_vec()));

    let bac = Bac::nouveau();
    let racine = bac.chemin("scene");
    couper_apres_journal(&racine, 4);
    poser(
        &racine.join("pack"),
        "lua/conflit_leur.lua",
        b"travail du soir",
    );
    assert_eq!(reprise(&racine).unwrap(), Reprise::Terminee);
    assert_eq!(
        photo(&racine.join("pack"))["lua/conflit_leur.lua"],
        b"travail du soir"
    );
    assert_eq!(version_de_base(&racine), 2);
}

#[test]
fn reprise_sans_les_sauvegardes() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("scene");
    couper_apres_journal(&racine, 2);
    fs::remove_dir_all(racine.join("pack/.recuperation/nouveaux")).unwrap();
    fs::remove_dir_all(racine.join("sauvegardes")).unwrap();
    fs::remove_dir_all(racine.join("pack/.recuperation/anciens")).unwrap();
    assert!(reprise(&racine).unwrap_err().est("reprise_impossible"));
    assert!(!racine.join("pack/.recuperation").exists());
    assert_eq!(reprise(&racine).unwrap(), Reprise::Rien);
    lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap();
    assert_eq!(photo(&racine.join("pack")), vu(apres()));
    assert_eq!(version_de_base(&racine), 2);
}

#[test]
fn journal_hostile_ou_abime() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("scene");
    couper_apres_journal(&racine, 0);
    let journal = racine.join("pack/.recuperation/journal.json");
    let bon = fs::read_to_string(&journal).unwrap();
    fs::write(racine.join("dehors.txt"), b"important").unwrap();
    for mauvais in [
        bon.replace("lua/conflit_leur.lua", "../dehors.txt"),
        bon.replace("lua/conflit_leur.lua", ".recuperation/verrou"),
        bon[..bon.len() / 2].to_owned(),
        String::new(),
    ] {
        fs::create_dir_all(journal.parent().unwrap()).unwrap();
        fs::write(&journal, mauvais).unwrap();
        assert!(reprise(&racine).unwrap_err().est("reprise_impossible"));
        assert_eq!(fs::read(racine.join("dehors.txt")).unwrap(), b"important");
        assert_eq!(reprise(&racine).unwrap(), Reprise::Rien);
    }
    lancer(&racine, Reponse::Choix(&choix()), Suivi::muet()).unwrap();
    assert_eq!(version_de_base(&racine), 2);
}

#[cfg(unix)]
#[test]
fn jamais_a_travers_un_lien() {
    let bac = Bac::nouveau();
    let racine = bac.chemin("");
    preparer_scene(&racine);
    let dehors = bac.chemin("dehors");
    fs::create_dir(&dehors).unwrap();
    let poser_lien = || std::os::unix::fs::symlink(&dehors, racine.join("pack/sound")).unwrap();
    let e = lancer_apres(&racine, Reponse::Choix(&choix()), Suivi::muet(), poser_lien);
    assert!(e.unwrap_err().est("place_prise_fichier"));
    assert_eq!(fs::read_dir(&dehors).unwrap().count(), 0);
}

#[test]
fn recuperer_au_hasard() {
    const CHEMINS: [&str; 7] = [
        "lua/a.lua",
        "lua/b/c.lua",
        "materials/d.vtf",
        "models/m.mdl",
        "models/m.vvd",
        "models/x/n.mdl",
        "sound/s.wav",
    ];
    for graine in 0..60 {
        let mut hasard = Hasard::nouveau(graine);
        let bac = Bac::nouveau();
        let racine = bac.chemin("");
        let mut tirer = || -> Photo {
            let mut photo = contenu(&[("lua/toujours.lua", "fixe")]);
            for chemin in CHEMINS {
                if hasard.sous(4) > 0 {
                    let n = 1 + hasard.sous(3) as usize;
                    photo.insert(chemin.into(), vec![b'0' + n as u8; n]);
                }
            }
            photo
        };
        let (base, dossier, en_ligne) = (tirer(), tirer(), tirer());
        let base = publier(&racine, "v1", &base);
        Base::nouvelle(1, 1, base.fichiers().to_vec())
            .enregistrer(&racine.join("base"))
            .unwrap();
        for (chemin, octets) in &dossier {
            poser(&racine.join("pack"), chemin, octets);
        }
        poser(&racine.join("pack"), "sound/projet.psd", b"projet");
        publier(&racine, "v2", &en_ligne);
        let choix = CHEMINS.map(|chemin| Choix {
            chemin: chemin.into(),
            garder: Garder::Leur,
        });
        let bilan = lancer(&racine, Reponse::Choix(&choix), Suivi::muet()).unwrap();
        let mut attendu = en_ligne;
        attendu.insert("sound/projet.psd".into(), b"projet".to_vec());
        assert_eq!(photo(&racine.join("pack")), attendu, "{graine}");
        let sauves = bilan.sauvegarde.map(|s| photo(&s)).unwrap_or_default();
        for (chemin, octets) in &dossier {
            let garde = attendu.get(chemin) == Some(octets);
            assert!(
                garde || sauves.get(chemin) == Some(octets),
                "{graine} {chemin}"
            );
        }
    }
}
