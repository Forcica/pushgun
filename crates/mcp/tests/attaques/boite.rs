use super::outils::*;
use crate::scene::*;
use mcp::{Delais, Niveau};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;
use steam::demo::OMAR;
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};
use steam::Atelier;

tests! {
    doublons_d_un_autre_ecran
    doublons_changes_apres_la_boite
    mien_sur_une_version_jamais_montree
    deux_accords_pour_un_dossier
    accord_donne_trop_tard
    droits_retires_en_pleine_action
    steam_revient_plus_tard
    fermee_juste_apres_l_accord
    baisser_le_niveau_sans_pouvoir_l_ecrire
    dossier_relie_ailleurs_pendant_la_boite
    meme_taille_meme_date
}

fn doublons_d_un_autre_ecran() {
    let s = Scene::nouvelle(Niveau::Regarder);
    let id = s.b.id(11);
    let (_, autre) = s.donner_collection();
    s.m.doublons(&id).unwrap();
    s.b.ecrire(11, &autre, b"mon travail, jamais montre");
    s.m.verifier(Some(vec![id.clone()])).unwrap();
    let mut c = s.client();
    c.bon("find_duplicates", json!({"content_id": id}));
    let refus = s.m.retirer_doublons(&id, std::slice::from_ref(&autre));
    assert!(refus.is_err_and(|e| e.est("doublon_change")));
    let garde = fs::read(s.b.dossier(11).join(&autre)).unwrap();
    assert_eq!(garde, b"mon travail, jamais montre");
}

fn doublons_changes_apres_la_boite() {
    let s = Scene::nouvelle(Niveau::Demander);
    let id = s.b.id(11);
    let (modele, autre) = s.donner_collection();
    let mut c = s.client();
    let retirer = |chemins: Value| json!({"content_id": id, "paths": chemins});
    for chemin in ["../secret.txt", "/etc/passwd", "lua/rien.lua", ""] {
        let refus = c.refus("remove_duplicates", retirer(json!([modele[0], chemin])));
        assert_eq!(refus, "unknown_path", "{chemin:?}");
    }
    assert!(s.demande().is_null());
    let tache = c.demander("remove_duplicates", retirer(json!([autre, modele[0]])));
    s.b.ecrire(11, &autre, b"mon travail");
    let dossier = s.b.empreinte();
    s.repondre(true);
    let fin = c.fin(&tache);
    assert_eq!(fin["error"]["code"], "doublon_change", "{fin}");
    assert_eq!(s.b.empreinte(), dossier, "tout ou rien");
    let deux: Vec<String> = (0..2)
        .map(|_| c.demander("remove_duplicates", retirer(json!([modele[0]]))))
        .collect();
    s.repondre(true);
    assert_eq!(c.fin(&deux[0])["status"], "done");
    s.repondre(true);
    assert_eq!(c.fin(&deux[1])["error"]["code"], "doublon_change");
    assert!(s.b.fichiers(11).contains(&autre));
}

fn mien_sur_une_version_jamais_montree() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(6);
    c.comparer(seul(&id));
    let changements = s.m.changements(&id).unwrap();
    let conflits: BTreeSet<String> = changements
        .dossier
        .iter()
        .filter(|c| c.conflit)
        .map(|c| c.chemin.clone())
        .collect();
    let choix: Vec<Value> = conflits
        .iter()
        .map(|p| json!({"path": p, "keep": "mine"}))
        .collect();
    let tache = c.demander(
        "resolve_conflicts",
        json!({"content_id": id, "choices": choix}),
    );
    let vise = conflits.first().unwrap().clone();
    s.b.publier_avec(
        OMAR,
        "Omar",
        6,
        &[(vise, b"encore change par omar".to_vec())],
    );
    c.comparer(seul(&id));
    let boite = s.repondre(true);
    let fin = c.fin(&tache);
    println!("  montrée : {}, {fin}", boite["action"]["version"]);
    assert_eq!(fin["error"]["code"], "accord_depasse", "{fin}");
    let encore = s.m.changements(&id).unwrap().dossier;
    assert!(encore.iter().any(|c| c.conflit), "le conflit reste entier");
}

fn deux_accords_pour_un_dossier() {
    let s = simulee(Simulation {
        delai_lecture: Duration::from_millis(300),
        ..Simulation::default()
    });
    let mut c = s.client();
    let chemins: Vec<String> = (0..1500).map(|n| format!("lua/neuf/{n}.lua")).collect();
    let dossier = s.b.poser_addon("neuf", &chemins);
    let liste = c.bon("list_contents", json!({"include_new_folders": true}));
    let neufs = liste["new_folders"].as_array().unwrap();
    let neuf = neufs.iter().find(|d| d["folder_name"] == "neuf").unwrap();
    let creer = |titre: &str| json!({"folder_id": neuf["folder_id"], "title": titre, "note": "Un"});
    let une = c.demander("create_content", creer("Un"));
    let deux = c.demander("create_content", creer("Deux"));
    let nombre = s.b.demo.atelier.numeros().len();
    s.m.atelier()
        .programmer(Panne::nouvelle(Operation::Creer, 1, Effet::Resultat(15)));
    s.repondre(true);
    std::thread::sleep(Duration::from_millis(150));
    s.repondre(true);
    fs::write(dossier.join("lua/neuf/secret.lua"), b"jamais montre").unwrap();
    let (une, deux) = (c.fin(&une), c.fin(&deux));
    println!("  {une}\n  {deux}");
    assert_eq!(une["status"], "failed");
    for item in s.b.demo.atelier.numeros() {
        let Some(gma) = s.b.demo.atelier.gma_en_ligne(item, 0) else {
            continue;
        };
        let gma = coeur::gma::Gma::ouvrir(&gma).unwrap();
        assert!(
            gma.trouver("lua/neuf/secret.lua").is_none(),
            "jamais montré"
        );
    }
    assert_ne!(deux["status"], "done", "{deux}");
    assert_eq!(s.b.demo.atelier.numeros().len(), nombre);
}

fn accord_donne_trop_tard() {
    let delais = Delais {
        reponse: Duration::from_millis(400),
        garde: Duration::ZERO,
    };
    let mut s = Scene::avec(Banc::installe(), Niveau::Demander, delais, false);
    let mut c = s.client();
    c.demander("publish", json!({"content_id": s.b.id(5), "note": "Tard"}));
    let cle = s.demande()["cle"].as_u64().unwrap();
    drop(s.serveur.take());
    std::thread::sleep(Duration::from_millis(600));
    assert!(!s.a.repondre(cle, true, None));
    assert!(!s.m.travaille());
}

fn droits_retires_en_pleine_action() {
    for (couper, attente) in [(true, 20), (false, 150), (true, 400)] {
        let s = Scene::nouvelle(Niveau::Autoriser);
        let id = s.b.id(5);
        s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
        let mut clients = [s.client(), s.client()];
        clients[0].comparer(seul(&id));
        for tour in 0..12 {
            for c in &mut clients {
                c.envoyer(
                    "publish",
                    json!({"content_id": id, "note": tour.to_string()}),
                );
                c.envoyer(
                    "edit_details",
                    json!({"content_id": id, "title": tour.to_string()}),
                );
            }
        }
        std::thread::sleep(Duration::from_millis(attente));
        if couper {
            s.a.couper().unwrap();
        } else {
            s.a.regler(Niveau::Regarder, vec![id.clone()]).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1_500));
        s.b.attendre(&s.m);
        let etat = || (s.b.version(5), s.b.item(5).titre, s.m.lister_taches().len());
        let apres = etat();
        println!("  coupé {couper}, après {attente} ms : {apres:?}");
        s.b.ecrire(5, "materials/apres.vmt", b"apres");
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(etat(), apres);
        assert!(s.demande().is_null());
    }
}

fn steam_revient_plus_tard() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let (id, versions) = (s.b.id(5), s.versions());
    c.comparer(seul(&id));
    let tache = c.demander("publish", json!({"content_id": id, "note": "Pause"}));
    let ferme = Effet::FermerSteam(Some(Duration::from_millis(1_500)));
    s.m.atelier()
        .programmer(Panne::nouvelle(Operation::Lire, 1, ferme));
    s.repondre(true);
    jusqu_a("la fermeture", || !s.m.atelier().etat().connecte);
    s.b.ecrire(5, "materials/pendant_la_pause.vmt", b"jamais montre");
    let fin = c.fin(&tache);
    println!("  {} {}", fin["status"], fin["error"]["code"]);
    if fin["status"] == "done" {
        let en_ligne = s.b.chemins_en_ligne(5);
        assert!(!en_ligne.contains("materials/pendant_la_pause.vmt"));
    } else {
        assert_eq!(fin["error"]["code"], "accord_depasse", "{fin}");
        assert_eq!(s.versions(), versions);
    }
}

fn fermee_juste_apres_l_accord() {
    let mut s = simulee(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let mut c = s.client();
    let ids = [s.b.id(5), s.b.id(11)];
    c.comparer(&ids);
    let avant = s.b.version(11);
    for id in &ids {
        c.demander("publish", json!({"content_id": id, "note": "Fermée"}));
    }
    c.demander(
        "publish",
        json!({"content_id": ids[1], "note": "Sans réponse"}),
    );
    s.repondre(true);
    s.repondre(true);
    drop(s.serveur.take());
    s.m.fermer();
    let m = s.b.ouvrir();
    m.verifier(None).unwrap();
    s.b.attendre(&m);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(s.b.version(11), avant, "rien ne repart tout seul");
    let coche = m.changements(&ids[1]).unwrap().dossier;
    assert!(!coche.is_empty(), "elle reste à publier");
    m.fermer();
}

fn baisser_le_niveau_sans_pouvoir_l_ecrire() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(5);
    s.a.regler(Niveau::Autoriser, vec![id.clone(), s.b.id(11)])
        .unwrap();
    let mut c = s.client();
    let fichier = s.b.donnees().join("assistant.json");
    fs::remove_file(&fichier).unwrap();
    fs::create_dir_all(fichier.join("pris")).unwrap();
    assert!(s.a.regler(Niveau::Autoriser, vec![s.b.id(11)]).is_err());
    c.demander("publish", json!({"content_id": id, "note": "Décoché"}));
    assert!(s.a.regler(Niveau::Regarder, vec![]).is_err());
    assert!(s.demande().is_null());
    let publier = json!({"content_id": id, "note": "Interdit"});
    assert_eq!(c.refus("publish", publier.clone()), "not_allowed");
    assert!(s.a.regler(Niveau::Autoriser, vec![id]).is_err());
    assert_eq!(c.refus("publish", publier), "not_allowed");
}

fn dossier_relie_ailleurs_pendant_la_boite() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let (id, versions) = (s.b.id(5), s.versions());
    c.comparer(seul(&id));
    let tache = c.demander("publish", json!({"content_id": id, "note": "Essai"}));
    let autre = s.b.poser_addon("autre", &["lua/autre.lua".into()]);
    for chemin in s.b.fichiers(5).iter().skip(4) {
        let vers = autre.join(chemin);
        fs::create_dir_all(vers.parent().unwrap()).unwrap();
        fs::copy(s.b.dossier(5).join(chemin), vers).unwrap();
    }
    let mut lien = s.b.lien(5);
    lien.dossier = Some(autre.display().to_string());
    s.m.retirer_lien(&id).unwrap();
    s.m.enregistrer_liens(vec![lien]).unwrap();
    s.repondre(true);
    let fin = c.fin(&tache);
    println!("  {fin}");
    assert_eq!(fin["status"], "failed", "{fin}");
    assert_eq!(s.versions(), versions);
}

fn meme_taille_meme_date() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let (id, versions) = (s.b.id(5), s.versions());
    let fichier = s.b.dossier(5).join("materials/ruse.vmt");
    s.b.poser_date(&fichier, b"montre", maintenant() - 9_000);
    c.comparer(seul(&id));
    let tache = c.demander("publish", json!({"content_id": id, "note": "Ruse"}));
    s.b.poser_date(&fichier, b"cachee", maintenant() - 9_000);
    s.repondre(true);
    let fin = c.fin(&tache);
    println!("  {fin}");
    if fin["status"] == "done" {
        let gma = s.b.gma_en_ligne(5);
        assert_eq!(
            gma.lire("materials/ruse.vmt", 99).unwrap().unwrap(),
            b"montre"
        );
    } else {
        assert_eq!(s.versions(), versions);
    }
}
