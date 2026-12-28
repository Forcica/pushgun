use super::outils::*;
use crate::scene::*;
use coeur::types::{Id, ModificationFiche};
use mcp::Niveau;
use serde_json::json;
use std::fs;
use std::time::Instant;
use tokio::io::AsyncWriteExt;

tests! {
    canal_plein_ou_lent
    journal_inonde
    tout_en_mode_lecture
    un_client_en_lecture
}

fn canal_plein_ou_lent() {
    let s = Scene::nouvelle(Niveau::Demander);
    let muets: Vec<Client> = (0..100).map(|_| Client::brut(&s.adresse)).collect();
    let mut c = s.client();
    c.bon("get_status", json!({}));
    let mut lent = s.client();
    let texte = b"{\"id\":7,\"outil\":\"get_status\",\"arguments\":{}}\n";
    for octet in texte {
        lent.rt.block_on(lent.ecrit.write_all(&[*octet])).unwrap();
        lent.rt.block_on(lent.ecrit.flush()).unwrap();
    }
    assert_eq!(lent.recevoir().unwrap().id, 7);
    let mut coupe = s.client();
    let texte = format!(
        "{{\"id\":1,\"outil\":\"publish\",\"arguments\":{{\"content_id\":\"{}\",\"note\":\"x\"",
        s.b.id(5)
    );
    coupe
        .rt
        .block_on(coupe.ecrit.write_all(texte.as_bytes()))
        .unwrap();
    drop(coupe);
    let mut gros = s.client();
    gros.demander("publish", json!({"content_id": s.b.id(5), "note": "x"}));
    let _ = gros.rt.block_on(gros.ecrit.write_all(&vec![b'a'; 2 << 20]));
    assert!(gros.recevoir().is_none());
    jusqu_a("la chute", || s.demande().is_null());
    let tache = c.demander("publish", json!({"content_id": s.b.id(5), "note": "x"}));
    let debut = Instant::now();
    let vue = c.bon(
        "wait_for_tasks",
        json!({"task_ids": vec![tache; 20_000], "timeout_seconds": 0}),
    );
    println!(
        "  20 000 numéros : {:?}, {} octets",
        debut.elapsed(),
        vue.to_string().len()
    );
    assert!(vue.to_string().len() < 10_000);
    drop(muets);
}

fn journal_inonde() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let publier = json!({"content_id": s.b.id(5), "note": "x"});
    for _ in 0..10 {
        c.demander("publish", publier.clone());
    }
    let taille = || fs::metadata(s.m.journal().chemin()).unwrap().len();
    let avant = taille();
    for _ in 0..100 {
        assert_eq!(c.refus("publish", publier.clone()), "too_many_requests");
    }
    let refus = taille() - avant;
    let avant = taille();
    for _ in 0..100 {
        drop(s.client());
    }
    jusqu_a("les départs", || s.a.etat().connectes.len() == 1);
    let visites = taille() - avant;
    println!("  pour 100 refus : {refus} octets ; pour 100 visites : {visites} octets");
    assert!(refus < 2_000, "{refus}");
}

fn tout_en_mode_lecture() {
    let b = Banc::installe();
    b.ouvrir_et(|m| m.verifier(None).unwrap());
    let s = Scene::avec(b, Niveau::Autoriser, COURTS, true);
    let tous: Vec<Id> = s.versions().into_iter().map(|(id, _)| id).collect();
    s.a.regler(Niveau::Autoriser, tous.clone()).unwrap();
    let (versions, dossier) = (s.versions(), s.b.empreinte());
    let pages = |s: &Scene| -> Vec<String> {
        let ids = s.b.demo.atelier.numeros().into_iter();
        ids.map(|id| {
            let item = s.b.demo.atelier.item(id).unwrap();
            format!(
                "{id} {} {:?} {:?}",
                item.titre, item.visibilite, item.etiquettes
            )
        })
        .collect()
    };
    let avant = pages(&s);
    let mut c = s.client();
    c.bon("check_contents", json!({"download_online_version": true}));
    c.bon("list_contents", json!({"include_new_folders": true}));
    for id in &tous {
        for (outil, arguments) in [
            ("publish", json!({"content_id": id, "note": "x"})),
            ("download_latest", json!({"content_id": id})),
            (
                "edit_details",
                json!({"content_id": id, "title": "x", "visibility": "public"}),
            ),
            (
                "select_files",
                json!({"content_id": id, "paths": ["x"], "selected": true}),
            ),
            (
                "resolve_conflicts",
                json!({"content_id": id, "choices": []}),
            ),
        ] {
            assert_eq!(c.refus(outil, arguments), "mode_lecture");
        }
    }
    let id = s.b.id(5);
    let voulue = ModificationFiche {
        titre: Some("x".into()),
        ..Default::default()
    };
    assert!(s.m.modifier_fiche(&id, voulue).is_err());
    assert!(s.m.publier(vec![s.b.demande(5, "x")]).is_err());
    assert!(s
        .m
        .publier_comme_montre(s.b.demande(5, "x"), &[], &[])
        .is_err());
    assert!(s.m.recuperer_comme_montre(&s.b.id(9), &[]).is_err());
    assert!(s.m.resoudre_comme_montre(&s.b.id(6), vec![], &[]).is_err());
    s.b.attendre(&s.m);
    assert_eq!((s.versions(), pages(&s)), (versions, avant));
    assert_eq!(s.b.empreinte(), dossier);
}

fn un_client_en_lecture() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(5);
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let mut c = Client::brut(&s.adresse);
    c.lecture = true;
    c.saluer("Prudent", mcp::PROTOCOLE).unwrap();
    assert_eq!(c.bon("get_status", json!({}))["permission"], "look_only");
    c.comparer(seul(&id));
    let publier = json!({"content_id": id, "note": "x"});
    assert_eq!(c.refus("publish", publier.clone()), "mode_lecture");
    let vue = direct(&mut s.client(), "publish", publier);
    assert_eq!(vue["status"], "done");
}
