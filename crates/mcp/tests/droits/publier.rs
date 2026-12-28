use crate::scene::*;
use mcp::{Delais, Niveau};
use serde_json::{json, Value};
use std::fs;
use std::time::{Duration, Instant};
use steam::demo::OMAR;
use steam::simule::Reglages as Simulation;

tests! {
    publier_avec_accord
    refuse_ou_expire_rien_ne_part
    un_clic_vole_ne_compte_pas
    fichier_change_apres_l_accord
    fichier_change_pendant_l_envoi
    version_arrivee_apres_l_accord
    client_parti_pendant_un_envoi
    outil_qui_se_met_a_jour
}

fn publier_avec_accord() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    c.comparer(std::slice::from_ref(&id));
    let avant = s.b.version(5);
    let tache = c.demander(
        "publish",
        json!({"content_id": id, "note": " Compteur refait "}),
    );
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(s.b.version(5), avant, "rien avant le clic");
    let vue = c.bon("wait_for_tasks", json!({"timeout_seconds": 0}));
    assert_eq!(
        (&vue["all_finished"], &vue["all_succeeded"]),
        (&json!(false), &json!(false))
    );

    let boite = s.repondre(true);
    assert_eq!(boite["assistant"], "Essai");
    assert_eq!(
        (&boite["id"], &boite["nom"]),
        (&json!(id), &json!("Compteur"))
    );
    assert_eq!(boite["toujours"], Value::Null);
    let action = &boite["action"];
    assert_eq!(
        (&action["genre"], &action["note"]),
        (&json!("publier"), &json!("Compteur refait"))
    );
    assert_eq!(action["version"], avant + 1);
    assert_eq!(
        boite["expireLe"].as_u64().unwrap() - boite["montreeLe"].as_u64().unwrap(),
        30_000
    );
    let montres = action["fichiers"].as_array().unwrap();
    assert_eq!(
        montres.len() as u64,
        ["ajoutes", "modifies", "supprimes"]
            .map(|n| action[n].as_u64().unwrap())
            .iter()
            .sum::<u64>()
    );

    let fin = c.fin(&tache);
    assert_eq!(
        (&fin["status"], &fin["version"]),
        (&json!("done"), &json!(avant + 1)),
        "{fin}"
    );
    assert!(fin["page_url"].as_str().unwrap().contains(&id));
    assert_eq!(s.b.version(5), avant + 1);
    let gma = s.b.gma_en_ligne(5);
    for fichier in montres {
        let (chemin, attendu) = (
            fichier["chemin"].as_str().unwrap(),
            fichier["empreinte"].as_str().unwrap(),
        );
        let en_ligne = gma
            .trouver(chemin)
            .map_or("-".to_owned(), |f| format!("{:x}.{:08x}", f.taille, f.crc));
        assert_eq!(attendu.split_once('/').unwrap().0, en_ligne, "{chemin}");
    }
    let note = s.m.historique(&id).unwrap()[0].clone();
    assert_eq!(
        (note.note.as_str(), note.auteur.as_str()),
        ("Compteur refait", "Lina")
    );
    assert!(s.demande().is_null());
    assert!(!s.a.repondre(boite["cle"].as_u64().unwrap(), true, None));
    assert_eq!(
        c.refus("publish", json!({"content_id": id, "note": "Encore"})),
        "rien_a_publier"
    );
}

fn refuse_ou_expire_rien_ne_part() {
    let delais = Delais {
        reponse: Duration::from_millis(1500),
        garde: Duration::ZERO,
    };
    let s = Scene::avec(Banc::installe(), Niveau::Demander, delais, false);
    let mut c = s.client();
    let versions = s.versions();
    let publier = json!({"content_id": s.b.id(5), "note": "Essai"});
    let refusee = c.demander("publish", publier.clone());
    s.repondre(false);
    let vue = c.bon("wait_for_tasks", json!({"task_ids": [refusee]}));
    assert_eq!(vue["tasks"][0]["status"], "refused");
    assert_eq!(vue["all_succeeded"], false);

    let expiree = c.demander("publish", publier.clone());
    let seconde = c.demander("publish", publier);
    let debut = Instant::now();
    assert_eq!(c.fin(&expiree)["status"], "expired");
    assert!(debut.elapsed() < Duration::from_millis(2500));
    assert_eq!(c.fin(&seconde)["status"], "expired");
    assert!(
        debut.elapsed() > Duration::from_millis(1800),
        "{:?}",
        debut.elapsed()
    );
    assert!(s.demande().is_null());
    assert!(!s.m.travaille());
    assert_eq!(s.versions(), versions);
}

fn un_clic_vole_ne_compte_pas() {
    let delais = Delais {
        garde: Duration::from_millis(800),
        ..COURTS
    };
    let s = Scene::avec(Banc::installe(), Niveau::Demander, delais, false);
    let mut c = s.client();
    let publier = json!({"content_id": s.b.id(5), "note": "Essai"});
    let une = c.demander("publish", publier.clone());
    let deux = c.demander("publish", publier);
    let cle = |s: &Scene| s.demande()["cle"].as_u64().unwrap();
    let premiere = cle(&s);
    jusqu_a("la garde", || s.a.repondre(premiere, true, None));
    let seconde = cle(&s);
    assert!(!s.a.repondre(seconde, true, None) && !s.a.repondre(premiere, true, None));
    assert!(
        s.a.repondre(seconde, false, None),
        "refuser est toujours permis"
    );
    assert_eq!(c.fin(&une)["status"], "done");
    assert_eq!(c.fin(&deux)["status"], "refused");
}

fn fichier_change_apres_l_accord() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let versions = s.versions();
    let id = s.b.id(5);
    let publier = json!({"content_id": id, "note": "Essai"});
    let gestes: [(&str, &dyn Fn()); 3] = [
        ("un fichier de plus", &|| {
            s.b.ecrire(5, "materials/ajoute.vmt", b"neuf")
        }),
        ("un fichier modifié", &|| {
            s.b.ecrire(5, "materials/ajoute.vmt", b"autre contenu")
        }),
        ("un fichier en moins", &|| {
            fs::remove_file(s.b.dossier(5).join("materials/ajoute.vmt")).unwrap()
        }),
    ];
    for (quoi, geste) in gestes {
        let tache = c.demander("publish", publier.clone());
        geste();
        s.repondre(true);
        let fin = c.fin(&tache);
        assert_eq!(fin["error"]["code"], "accord_depasse", "{quoi} : {fin}");
        assert_eq!(fin["status"], "failed");
        assert_eq!(s.versions(), versions, "{quoi}");
    }
    let tache = c.demander("publish", publier);
    let chemin = s.m.changements(&id).unwrap().dossier[0].chemin.clone();
    s.m.cocher(&id, &[chemin], false).unwrap();
    s.repondre(true);
    assert_eq!(c.fin(&tache)["error"]["code"], "accord_depasse");
    assert_eq!(s.versions(), versions);
}

fn fichier_change_pendant_l_envoi() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    let (mut parties, mut arretees) = (0, 0);
    for tour in 0..12u32 {
        s.b.ecrire(
            5,
            "materials/course.vmt",
            format!("montre {tour}").as_bytes(),
        );
        s.m.verifier(Some(vec![id.clone()])).unwrap();
        let avant = s.b.version(5);
        let tache = c.demander("publish", json!({"content_id": id, "note": "Course"}));
        s.repondre(true);
        std::thread::sleep(Duration::from_millis(u64::from(tour) * 4));
        s.b.ecrire(
            5,
            "materials/course.vmt",
            format!("CHANGE {tour}").as_bytes(),
        );
        let fin = c.fin(&tache);
        if fin["status"] == "done" {
            parties += 1;
            let gma = s.b.gma_en_ligne(5);
            let octets = gma.lire("materials/course.vmt", u64::MAX).unwrap().unwrap();
            assert_eq!(octets, format!("montre {tour}").as_bytes());
        } else {
            arretees += 1;
            assert_eq!(s.b.version(5), avant, "{fin}");
        }
    }
    println!("  parties : {parties}, arrêtées : {arretees}");
    assert_eq!(parties + arretees, 12);
}

fn version_arrivee_apres_l_accord() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let (id, publie) = (s.b.id(9), s.b.id(5));
    c.comparer(&[id.clone(), publie.clone()]);
    let dossier = s.b.photo(9);
    let tache = c.demander("download_latest", json!({"content_id": id}));
    s.b.publier_comme(OMAR, "Omar", 9);
    let boite = s.repondre(true);
    assert_eq!(boite["action"]["genre"], "telecharger");
    assert_eq!(c.fin(&tache)["error"]["code"], "accord_depasse");
    assert_eq!(s.b.photo(9), dossier, "le dossier n'a pas bougé");
    c.comparer(std::slice::from_ref(&id));
    let tache = c.demander("download_latest", json!({"content_id": id}));
    let boite = s.repondre(true);
    let fin = c.fin(&tache);
    assert_eq!(fin["status"], "done", "{fin}");
    let apres = s.b.photo(9);
    let montres = boite["action"]["fichiers"].as_array().unwrap();
    let changes = apres
        .iter()
        .filter(|(c, o)| dossier.get(*c) != Some(o))
        .count()
        + dossier.keys().filter(|c| !apres.contains_key(*c)).count();
    assert_eq!(montres.len(), changes);
    assert_eq!(
        c.refus("download_latest", json!({"content_id": id})),
        "nothing_to_download"
    );
    let avant = s.b.version(5);
    let tache = c.demander("publish", json!({"content_id": publie, "note": "Essai"}));
    s.b.publier_comme(OMAR, "Omar", 5);
    s.repondre(true);
    let fin = c.fin(&tache);
    assert!(
        fin["error"]["code"]
            .as_str()
            .unwrap()
            .starts_with("plus_recent"),
        "{fin}"
    );
    assert_eq!(s.b.version(5), avant + 1, "celle d'Omar, et rien d'autre");
}

fn client_parti_pendant_un_envoi() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let s = Scene::avec(b, Niveau::Demander, COURTS, false);
    let mut c = s.client();
    let avant = s.b.version(5);
    c.demander(
        "publish",
        json!({"content_id": s.b.id(5), "note": "Sans moi"}),
    );
    s.repondre(true);
    jusqu_a("l'envoi", || s.m.travaille());
    c.envoyer("wait_for_tasks", json!({}));
    drop(c);
    jusqu_a("le départ", || s.a.etat().connectes.is_empty());
    assert!(s.m.travaille(), "l'envoi continue");
    let taches = s.b.attendre(&s.m);
    assert_eq!(taches.last().unwrap().phase, coeur::types::Phase::Fini);
    assert_eq!(s.b.version(5), avant + 1);
}

fn outil_qui_se_met_a_jour() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let publier = json!({"content_id": s.b.id(5), "note": "Essai"});
    assert_eq!(s.a.demandes_en_attente(), 0);
    let tache = c.demander("publish", publier.clone());
    assert_eq!(s.a.demandes_en_attente(), 1);
    let versions = s.versions();
    let debut = Instant::now();
    while s.m.se_retirer().is_err() {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(50));
    }
    s.repondre(true);
    let fin = c.fin(&tache);
    assert_eq!(fin["status"], "failed", "{fin}");
    assert_eq!(c.refus("publish", publier.clone()), "maj_en_cours");
    assert_eq!(s.versions(), versions);
    assert_eq!(s.a.demandes_en_attente(), 0);

    s.m.revenir();
    let tache = c.demander("publish", publier);
    s.repondre(true);
    assert_eq!(c.fin(&tache)["status"], "done");
}
