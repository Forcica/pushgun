use super::actions::conflits;
use crate::scene::*;
use coeur::types::Id;
use mcp::{Assistant, Niveau};
use serde_json::{json, Value};
use std::fs;
use std::sync::Arc;
use steam::simule::Reglages as Simulation;

tests! {
    chaque_outil_a_chaque_niveau
    le_mode_lecture_passe_avant_tout
    autoriser_seulement_les_contents_coches
    toujours_un_clic
    couper
    niveau_baisse_pendant_une_demande
    reglages_gardes_et_abimes
}

pub(super) const ACTIONS: usize = 7;

pub(super) fn appels(s: &Scene) -> Vec<(&'static str, Value)> {
    let id = |n| s.b.id(n);
    let change = s.m.changements(&id(5)).unwrap().dossier[0].chemin.clone();
    vec![
        ("publish", json!({"content_id": id(5), "note": "Essai"})),
        ("download_latest", json!({"content_id": id(9)})),
        (
            "select_files",
            json!({"content_id": id(5), "paths": [change.clone()], "selected": false}),
        ),
        (
            "resolve_conflicts",
            json!({"content_id": id(6), "choices": [{"path": "x", "keep": "mine"}]}),
        ),
        (
            "edit_details",
            json!({"content_id": id(1), "title": "Autre"}),
        ),
        (
            "create_content",
            json!({"folder_id": "folder-0", "title": "Neuf", "note": "Un"}),
        ),
        (
            "remove_duplicates",
            json!({"content_id": id(11), "paths": ["x"]}),
        ),
        ("get_status", json!({})),
        ("list_contents", json!({"include_new_folders": true})),
        ("check_contents", json!({})),
        ("wait_for_tasks", json!({})),
        ("list_changes", json!({"content_id": id(5)})),
        ("preview_file", json!({"content_id": id(5), "path": change})),
        ("get_history", json!({"content_id": id(5)})),
        ("get_details", json!({"content_id": id(5)})),
        ("run_checks", json!({"content_id": id(5)})),
        ("find_duplicates", json!({"content_id": id(11)})),
        ("get_log", json!({})),
    ]
}

fn chaque_outil_a_chaque_niveau() {
    let s = Scene::nouvelle(Niveau::Arrete);
    s.client().envoyer("get_status", json!({}));
    let mut c = s.client();
    s.a.regler(Niveau::Demander, vec![]).unwrap();
    s.donner_collection();
    c.comparer(&[s.b.id(5), s.b.id(6), s.b.id(9)]);
    let appels = appels(&s);
    let (versions, dossier) = (s.versions(), s.b.empreinte());
    let coches = s.m.changements(&s.b.id(5)).unwrap();

    s.a.regler(Niveau::Arrete, vec![]).unwrap();
    for (outil, arguments) in &appels {
        assert_eq!(
            c.refus(outil, arguments.clone()),
            "assistant_off",
            "{outil}"
        );
    }
    s.a.regler(Niveau::Regarder, vec![s.b.id(5)]).unwrap();
    for (rang, (outil, arguments)) in appels.iter().enumerate() {
        if rang < ACTIONS {
            assert_eq!(c.refus(outil, arguments.clone()), "not_allowed", "{outil}");
        } else {
            c.bon(outil, arguments.clone());
        }
    }
    s.a.regler(Niveau::Autoriser, vec![]).unwrap();
    for outil in ["regler", "cocher", "regler_collection", ""] {
        assert_eq!(
            c.refus(outil, json!({"content_id": s.b.id(5)})),
            "unknown_tool"
        );
    }
    assert!(s.demande().is_null(), "aucune boîte");
    assert_eq!(s.versions(), versions);
    assert_eq!(s.b.empreinte(), dossier, "aucun dossier touché");
    assert_eq!(s.m.changements(&s.b.id(5)).unwrap(), coches);
}

fn le_mode_lecture_passe_avant_tout() {
    let b = Banc::installe();
    b.ouvrir_et(|m| m.verifier(None).unwrap());
    let s = Scene::avec(b, Niveau::Autoriser, COURTS, true);
    s.donner_collection();
    let tous: Vec<Id> = s.versions().into_iter().map(|(id, _)| id).collect();
    let (versions, dossier) = (s.versions(), s.b.empreinte());
    let mut c = s.client();
    for niveau in [Niveau::Demander, Niveau::Autoriser] {
        s.a.regler(niveau, tous.clone()).unwrap();
        assert_eq!(c.bon("get_status", json!({}))["permission"], "look_only");
        for (rang, (outil, arguments)) in appels(&s).into_iter().enumerate() {
            if rang < ACTIONS {
                assert_eq!(c.refus(outil, arguments), "mode_lecture", "{outil}");
            } else {
                c.bon(outil, arguments);
            }
        }
    }
    assert!(s.demande().is_null());
    assert_eq!((s.versions(), s.b.empreinte()), (versions, dossier));
}

fn autoriser_seulement_les_contents_coches() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let mut c = s.client();
    let (coche, autre) = (s.b.id(5), s.b.id(11));
    s.a.regler(Niveau::Autoriser, vec![coche.clone()]).unwrap();
    let avant = (s.b.version(5), s.b.version(11));
    let vue = c.bon("publish", json!({"content_id": coche, "note": "Direct"}));
    assert_ne!(vue["status"], "waiting_for_user");
    assert_eq!(c.fin(vue["task_id"].as_str().unwrap())["status"], "done");
    assert_eq!(s.b.version(5), avant.0 + 1);
    let tache = c.demander("publish", json!({"content_id": autre, "note": "Non coché"}));
    assert_eq!(s.repondre(false)["toujours"], Value::Null);
    assert_eq!(c.fin(&tache)["status"], "refused");
    assert_eq!(s.b.version(11), avant.1);
}

fn toujours_un_clic() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let mut c = s.client();
    let ids: Vec<Id> = [1, 4, 5, 6].map(|n| s.b.id(n)).into();
    s.a.regler(Niveau::Autoriser, ids.clone()).unwrap();
    c.comparer(&ids);
    let versions = s.versions();
    for chemin in s.b.fichiers(1).iter().take(3) {
        fs::remove_file(s.b.dossier(1).join(chemin)).unwrap();
    }
    laisser_voir();
    s.m.verifier(None).unwrap();
    let retires: Vec<String> =
        s.m.changements(&s.b.id(1))
            .unwrap()
            .dossier
            .iter()
            .map(|c| c.chemin.clone())
            .collect();
    assert_eq!(retires.len(), 3);
    let vue = c.bon(
        "select_files",
        json!({"content_id": s.b.id(1), "paths": retires, "selected": true}),
    );
    assert_eq!(vue["status"], "done", "cocher ne demande rien ici : {vue}");
    let mut attendus = Vec::new();
    s.b.poser_addon("neuf", &["lua/neuf.lua".into()]);
    attendus.push((
        c.demander("publish", json!({"content_id": s.b.id(1), "note": "Moins"})),
        "retraits",
    ));
    let page = c.bon("get_details", json!({"content_id": s.b.id(4)}));
    let autre = if page["visibility"] == "public" {
        "private"
    } else {
        "public"
    };
    attendus.push((
        c.demander(
            "edit_details",
            json!({"content_id": s.b.id(4), "visibility": autre}),
        ),
        "visibilite",
    ));
    let conflits = conflits(&s, 6);
    let choix: Vec<Value> = conflits
        .iter()
        .map(|p| json!({"path": p, "keep": "theirs"}))
        .collect();
    attendus.push((
        c.demander(
            "resolve_conflicts",
            json!({"content_id": s.b.id(6), "choices": choix}),
        ),
        "choix",
    ));
    let dossiers =
        c.bon("list_contents", json!({"include_new_folders": true}))["new_folders"].clone();
    let mut dossiers = dossiers.as_array().unwrap().iter();
    let neuf = dossiers.find(|d| d["folder_name"] == "neuf").unwrap();
    let creer = json!({"folder_id": neuf["folder_id"], "title": "Neuf", "note": "Un"});
    attendus.push((c.demander("create_content", creer), "creation"));
    for (tache, raison) in attendus {
        assert_eq!(s.repondre(false)["toujours"], raison);
        assert_eq!(c.fin(&tache)["status"], "refused");
    }
    assert_eq!(s.versions(), versions);
    let vue = c.bon(
        "edit_details",
        json!({"content_id": s.b.id(4), "title": "Quais"}),
    );
    let fin = c.fin(vue["task_id"].as_str().unwrap());
    assert_eq!(fin["result"]["title"], "Quais", "{fin}");
}

fn couper() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let s = Scene::avec(b, Niveau::Autoriser, COURTS, false);
    s.a.regler(Niveau::Autoriser, vec![s.b.id(5)]).unwrap();
    let mut c = s.client();
    let avant = (s.b.version(5), s.b.version(11));
    c.bon(
        "publish",
        json!({"content_id": s.b.id(5), "note": "En route"}),
    );
    c.demander(
        "publish",
        json!({"content_id": s.b.id(11), "note": "En attente"}),
    );
    c.envoyer("wait_for_tasks", json!({}));
    let etat = s.a.couper().unwrap();
    assert_eq!((etat.niveau, etat.connectes.len()), (Niveau::Arrete, 0));
    assert!(etat.demande.is_none() && etat.contents == [s.b.id(5)]);
    while c.recevoir().is_some() {}
    let mut c = s.client();
    assert_eq!(c.refus("get_status", json!({})), "assistant_off");
    assert!(s.a.etat().connectes.is_empty(), "pas de bande");
    s.b.attendre(&s.m);
    assert_eq!((s.b.version(5), s.b.version(11)), (avant.0 + 1, avant.1));
}

fn niveau_baisse_pendant_une_demande() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let versions = s.versions();
    let tache = c.demander("publish", json!({"content_id": s.b.id(5), "note": "Essai"}));
    let cle = s.demande()["cle"].as_u64().unwrap();
    s.a.regler(Niveau::Regarder, vec![]).unwrap();
    assert!(!s.a.repondre(cle, true, None), "trop tard");
    assert_eq!(c.fin(&tache)["status"], "cancelled");
    assert_eq!(s.versions(), versions);
}

fn reglages_gardes_et_abimes() {
    let mut s = Scene::nouvelle(Niveau::Autoriser);
    s.a.regler(Niveau::Autoriser, vec!["42".into()]).unwrap();
    let rouvrir = |s: &Scene| {
        Assistant::ouvrir(
            s.m.clone(),
            OUTIL.into(),
            Arc::new(Retenu::default()),
            COURTS,
        )
        .etat()
    };
    let etat = rouvrir(&s);
    assert_eq!(
        (etat.niveau, etat.contents),
        (Niveau::Autoriser, vec!["42".to_owned()])
    );
    let fichier = s.b.donnees().join("assistant.json");
    for texte in [
        "",
        "{",
        "{\"format\":1,\"contenu\":{\"niveau\":\"tout\"}}",
        "{\"format\":9,\"contenu\":{\"niveau\":\"autoriser\"}}",
    ] {
        fs::write(&fichier, texte).unwrap();
        assert_eq!(rouvrir(&s).niveau, Niveau::Arrete, "{texte}");
    }
    drop(s.serveur.take());
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let e = rt.block_on(s.adresse.joindre()).err().unwrap();
    assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
}
