use super::modeles::en_texte;
use crate::scene::*;
use coeur::types::Id;
use mcp::Niveau;
use serde_json::{json, Value};
use std::fs;

tests! {
    rien_en_cours_n_est_pas_un_succes
    verifier_sans_rien_comparer
}

fn rien_en_cours_n_est_pas_un_succes() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let vue = c.bon("wait_for_tasks", json!({}));
    assert_eq!(
        (&vue["all_succeeded"], &vue["last_finished"]),
        (&Value::Null, &json!([]))
    );
    let id = s.b.id(5);
    c.comparer(std::slice::from_ref(&id));
    let publier = json!({"content_id": id, "note": "Non"});
    let refusee = c.demander("publish", publier);
    s.repondre(false);
    for demande in [json!({}), json!({"task_ids": []})] {
        let reponse = c.appeler("wait_for_tasks", demande);
        let vue = reponse.donnees;
        assert_eq!(
            (&vue["all_finished"], &vue["all_succeeded"]),
            (&json!(true), &Value::Null)
        );
        assert!(vue.as_object().unwrap().contains_key("all_succeeded"));
        assert!(reponse.texte.contains("NOT a success"));
        let dernieres = &vue["last_finished"];
        assert_eq!(en_texte(dernieres, "status"), ["refused", "done"]);
        assert_eq!(dernieres[0]["task_id"], json!(refusee));
    }
    let vue = s.client().bon("wait_for_tasks", json!({}));
    assert_eq!(vue["last_finished"], json!([]));
}

fn verifier_sans_rien_comparer() {
    let s = Scene::nouvelle(Niveau::Regarder);
    let mut c = s.client();
    let (ici, loin) = (&s.b.id(5), &s.b.id(4));
    c.comparer(std::slice::from_ref(ici));
    let mut verifier = |ids: &[&Id], telecharger: bool| {
        let demande = json!({"content_ids": ids, "download_online_version": telecharger});
        let vue = c.bon("check_contents", demande);
        let ids = json!({"task_ids": [vue["task_id"]]});
        let reponse = c.appeler("wait_for_tasks", ids);
        let tache = reponse.donnees["tasks"][0].clone();
        println!("  {} : {}", tache["status"], reponse.texte);
        (reponse, tache)
    };
    let (reponse, tache) = verifier(&[loin], false);
    assert_eq!(
        (&tache["status"], &tache["compared"]),
        (&json!("nothing_compared"), &json!(0))
    );
    assert_eq!(reponse.donnees["all_succeeded"], false);
    assert!(reponse.texte.contains("WITHOUT comparing"));
    let absents = &tache["not_compared"]["online_version_not_on_this_pc"];
    assert_eq!(absents["content_ids"], json!([loin]));
    assert!(absents["download_bytes"].as_u64().unwrap() > 0);
    assert!(absents["next"]
        .as_str()
        .unwrap()
        .contains("download_online_version"));

    let (reponse, tache) = verifier(&[loin, ici], false);
    assert_eq!(
        (&tache["status"], &tache["compared"]),
        (&json!("partly_compared"), &json!(1))
    );
    assert_eq!(reponse.donnees["all_succeeded"], false);

    let perdu = s.b.id(7);
    fs::remove_dir_all(s.b.dossier(7)).unwrap();
    laisser_voir();
    let (_, tache) = verifier(&[&perdu], true);
    assert_eq!(tache["status"], "nothing_compared", "{tache}");
    let perdus = &tache["not_compared"]["folder_missing_or_unreadable"];
    assert_eq!(perdus["content_ids"], json!([perdu]));

    let (reponse, tache) = verifier(&[loin, ici], true);
    assert_eq!(
        (&tache["status"], &tache["compared"]),
        (&json!("done"), &json!(2)),
        "{tache}"
    );
    assert!(tache["not_compared"].is_null());
    assert_eq!(reponse.donnees["all_succeeded"], true);
}
