mod commun;
use commun::*;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};
use steam::demo::{self, EtatDemo, VersionDemo};
use steam::simule::{AtelierSimule, Reglages};
use steam::*;

#[test]
fn codes_uniques_et_au_bon_format() {
    let textes: std::collections::HashSet<_> = Code::TOUS.iter().map(|c| c.texte()).collect();
    assert_eq!(textes.len(), Code::TOUS.len());
    for code in Code::TOUS {
        assert_eq!(serde_json::to_value(code).unwrap(), code.texte());
    }
}

#[test]
fn resultats_de_steam_traduits() {
    let attendus = [
        (3, Code::SteamHorsLigne),
        (21, Code::SteamHorsLigne),
        (15, Code::SteamAcces),
        (24, Code::SteamAcces),
        (16, Code::SteamDelai),
        (10, Code::SteamIndisponible),
        (20, Code::SteamIndisponible),
        (37, Code::SteamIndisponible),
        (38, Code::SteamIndisponible),
        (25, Code::SteamLimite),
        (33, Code::SteamVerrou),
        (84, Code::SteamFrequence),
        (9, Code::SteamIntrouvable),
        (17, Code::SteamCompte),
        (26, Code::SteamCompte),
        (54, Code::DisquePlein),
        (2, Code::SteamRefus),
    ];
    for (numero, code) in attendus {
        assert_eq!(Code::depuis_resultat(numero), code, "{numero}");
    }
    for numero in -5..400 {
        let e = ErreurSteam::depuis_resultat(numero);
        assert_eq!(e.numero, Some(numero));
        assert!(!e.to_string().is_empty());
    }
    let e = ErreurSteam::depuis_resultat(777);
    assert_eq!(e.phrase(), "steam_refus");
    assert!(e.to_string().contains("777"));
}

#[test]
fn nouveaux_essais_selon_l_ux() {
    use Seul::*;
    for (code, seul) in [
        (Code::SteamFerme, Attend),
        (Code::SteamHorsLigne, Attend),
        (Code::SteamJeuAbsent, Attend),
        (Code::SteamAcces, Non),
        (Code::SteamDelai, Essais(3)),
        (Code::SteamIndisponible, Essais(3)),
        (Code::SteamLimite, Non),
        (Code::SteamVerrou, Essais(3)),
        (Code::SteamFrequence, Non),
        (Code::SteamIntrouvable, Non),
        (Code::SteamCompte, Non),
        (Code::SteamConditions, Non),
        (Code::SteamLecture, Essais(2)),
        (Code::SteamRefus, Essais(2)),
    ] {
        assert_eq!(code.seul(), seul, "{code}");
    }
}

#[test]
fn attentes_croissantes() {
    let p = Politique::default();
    let secondes = |n, code| p.attente(n, code).as_secs();
    assert!(secondes(1, Code::SteamDelai) < secondes(2, Code::SteamDelai));
    assert_eq!(secondes(9, Code::SteamDelai), secondes(2, Code::SteamDelai));
    assert!(secondes(1, Code::SteamVerrou) >= 30);
    assert_eq!(secondes(1, Code::FichierOuvert), 2);
}

#[test]
fn adresses() {
    let a = Adresses::de(ID);
    assert_eq!(a.page_steam, format!("steam://url/CommunityFilePage/{ID}"));
    for lien in [&a.page_steam, &a.page_web, &a.notes_steam, &a.notes_web] {
        assert_eq!(lire_lien(lien).unwrap(), ID, "{lien}");
    }
}

#[test]
fn vrai_atelier_sans_steam() {
    if std::process::Command::new("pgrep")
        .arg("steam")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let dossier = tempfile::tempdir().unwrap();
    let atelier = AtelierSteam::demarrer(dossier.path());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(atelier.etat().raison, Some(Raison::Ferme));
    assert_eq!(atelier.details(&[ID]).unwrap_err().code, Code::SteamFerme);
    assert_eq!(
        telecharger(&atelier, ID).unwrap_err().code,
        Code::SteamFerme
    );
    for nom in ["SteamAppId", "SteamGameId", "SteamOverlayGameId"] {
        assert!(std::env::var_os(nom).is_none(), "{nom}");
    }
    let debut = Instant::now();
    drop(atelier);
    assert!(debut.elapsed() < Duration::from_secs(2));
}

fn fiche(v: &VersionDemo) -> String {
    assert!(v.gma.is_file());
    assert_eq!(v.precedente.is_none(), v.version == 1);
    format!(
        r#"{{"v":{},"n":"{}","p":"{}"}}"#,
        v.version, v.auteur, v.steam_id
    )
}

fn demonstration(dossier: &std::path::Path) -> demo::Demo {
    let d = demo::creer(
        dossier,
        1_798_300_000,
        Reglages::default(),
        Delais::courts(),
        &fiche,
    )
    .unwrap();
    pret(&d.atelier);
    d
}

fn empreintes(racine: &std::path::Path) -> BTreeMap<String, Vec<u8>> {
    let mut fichiers = BTreeMap::new();
    let mut a_lire = vec![racine.to_path_buf()];
    while let Some(dossier) = a_lire.pop() {
        for e in std::fs::read_dir(dossier).unwrap() {
            let chemin = e.unwrap().path();
            if chemin.is_dir() {
                a_lire.push(chemin);
            } else {
                let nom = chemin.strip_prefix(racine).unwrap().display().to_string();
                fichiers.insert(nom, std::fs::read(&chemin).unwrap());
            }
        }
    }
    fichiers
}

#[test]
fn demonstration_complete() {
    let d = tempfile::tempdir().unwrap();
    let demo = demonstration(d.path());
    let en_ligne = demo.addons.iter().filter_map(|a| Some((a, a.id?)));
    let ids: Vec<Id> = en_ligne.clone().map(|(_, id)| id).collect();
    let lus = demo.atelier.details(&ids).unwrap();
    for ((a, _), d) in en_ligne.zip(&lus) {
        assert_eq!(d.titre, a.titre);
        assert!(d.trouve && d.maj_le <= 1_798_300_000 && d.taille > 0);
        let base = a.base.as_ref();
        match a.etat {
            EtatDemo::AJour | EtatDemo::APublier => assert_eq!(base.unwrap().maj_le, d.maj_le),
            EtatDemo::ARecuperer | EtatDemo::Conflit => assert!(base.unwrap().maj_le < d.maj_le),
            EtatDemo::HorsOutil => assert!(base.is_none() && d.metadonnees.is_none()),
            EtatDemo::SansDossier => assert!(a.dossier.is_none()),
            EtatDemo::PasEnLigne => unreachable!(),
        }
        if let Some(base) = base {
            assert!(base.gma.is_file());
        }
    }
    let sans_image = lus.iter().filter(|d| d.image.is_none()).count();
    let autrui = lus.iter().filter(|d| d.proprietaire != demo::LINA).count();
    assert_eq!((sans_image, autrui), (1, 1));
    for etat in [
        EtatDemo::AJour,
        EtatDemo::APublier,
        EtatDemo::ARecuperer,
        EtatDemo::Conflit,
        EtatDemo::HorsOutil,
        EtatDemo::PasEnLigne,
        EtatDemo::SansDossier,
    ] {
        assert!(demo.addons.iter().any(|a| a.etat == etat), "{etat:?}");
    }
    assert_eq!(demo.dossiers.len(), 2);
    let taille: usize = empreintes(d.path()).values().map(Vec::len).sum();
    assert!(taille < 20_000_000, "{taille} octets");
    assert!(demo.reglages_ancien_outil.is_file());
}

#[test]
fn demonstration_toujours_identique_et_prudente() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    demonstration(a.path());
    demonstration(b.path());
    let premier = empreintes(&a.path().join("Mes Contents"));
    assert_eq!(premier, empreintes(&b.path().join("Mes Contents")));
    demonstration(a.path());
    assert_eq!(
        premier,
        empreintes(&a.path().join("Mes Contents")),
        "refaite à neuf"
    );

    let occupe = tempfile::tempdir().unwrap();
    std::fs::write(occupe.path().join("travail.psd"), b"important").unwrap();
    let r = demo::creer(
        occupe.path(),
        0,
        Reglages::default(),
        Delais::courts(),
        &fiche,
    );
    assert!(r.is_err());
    assert!(occupe.path().join("travail.psd").is_file());
}

#[test]
fn faux_workshop_garde_sur_disque() {
    let b = banc();
    let dossier = b.dossier.path().join("w");
    b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap();
    drop(b.lina);
    let relu =
        AtelierSimule::ouvrir(&dossier, OMAR, Reglages::default(), Delais::courts()).unwrap();
    pret(&relu);
    assert_eq!(relu.item(ID).unwrap().versions.len(), 2);
    assert_eq!(
        std::fs::read(telecharger(&relu, ID).unwrap().gma).unwrap(),
        gma("v2")
    );
}

#[test]
fn debit_et_delai_respectes() {
    let b = banc();
    let taille = gma("contenu v1").len() as u64;
    b.lina.regler(|r| {
        r.debit = Some(taille * 10);
        r.delai_lecture = Duration::from_millis(30);
    });
    let debut = Instant::now();
    telecharger(&b.lina, ID).unwrap();
    let duree = debut.elapsed();
    assert!(
        duree >= Duration::from_millis(120) && duree < Duration::from_secs(2),
        "{duree:?}"
    );
}
