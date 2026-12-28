use super::outils::*;
use crate::scene::*;
use mcp::{Assistant, Niveau, Serveur};
use serde_json::json;
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    un_refus_n_est_pas_un_succes
    numeros_apres_un_redemarrage
    envoi_dont_on_ne_sait_rien
    reponse_perdue
    la_suivante_decouvre_la_precedente
    page_changee_sans_reponse
}

fn un_refus_n_est_pas_un_succes() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    c.demander("publish", json!({"content_id": s.b.id(5), "note": "Non"}));
    s.repondre(false);
    let vue = c.appeler("wait_for_tasks", json!({}));
    println!("  {} {}", vue.texte, vue.donnees);
    assert_ne!(vue.donnees["all_succeeded"], true);
    let vue = c.appeler("wait_for_tasks", json!({"task_ids": []}));
    assert_ne!(vue.donnees["all_succeeded"], true);
}

fn numeros_apres_un_redemarrage() {
    let mut s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    let ancienne = c.demander(
        "publish",
        json!({"content_id": id, "note": "Jamais partie"}),
    );
    drop(s.serveur.take());
    let a = Assistant::ouvrir(s.m.clone(), OUTIL.into(), s.ecran.clone(), COURTS);
    s.serveur = Some(Serveur::ouvrir(a, s.adresse.clone()).unwrap());
    let mut c = s.client();
    c.comparer(seul(&id));
    let reponse = c.appeler("wait_for_tasks", json!({"task_ids": [ancienne]}));
    println!("  {}", reponse.donnees);
    assert!(reponse.erreur);
    assert_eq!(reponse.donnees["error"]["code"], "unknown_task");
}

fn envoi_dont_on_ne_sait_rien() {
    let s = simulee(Simulation {
        lectures_en_retard: 100_000,
        ..Simulation::default()
    });
    let mut c = s.client();
    let id = s.b.id(5);
    c.comparer(seul(&id));
    let tache = c.demander("publish", json!({"content_id": id, "note": "Invisible"}));
    s.repondre(true);
    let reponse = c.appeler("wait_for_tasks", json!({"task_ids": [tache]}));
    println!("  {} {}", reponse.texte, reponse.donnees);
    let vue = &reponse.donnees["tasks"][0];
    assert_eq!(vue["warning"]["code"], "pas_encore_visible");
    assert_ne!(reponse.texte, "Everything is done.");
}

fn reponse_perdue() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    c.comparer(seul(&id));
    let avant = s.b.version(5);
    s.m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 1, Effet::ReponsePerdue));
    for passage in 1..=60 {
        s.m.atelier().programmer(
            Panne::nouvelle(Operation::Lire, 1, Effet::Resultat(2)).au_passage(passage + 3),
        );
    }
    let une = c.demander("publish", json!({"content_id": id, "note": "Une"}));
    s.repondre(true);
    let fin = c.fin(&une);
    println!("  une : {fin}");
    assert_eq!(s.b.version(5), avant + 1, "elle est pourtant en ligne");
    assert_ne!(fin["status"], "done");
    assert_eq!(fin["error"]["outcome"], "unknown");
    assert!(fin["error"]["next"].as_str().unwrap().contains("Do not"));
}

fn la_suivante_decouvre_la_precedente() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    c.comparer(seul(&id));
    s.m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 1, Effet::ReponsePerdue));
    for passage in 1..=60 {
        s.m.atelier().programmer(
            Panne::nouvelle(Operation::Lire, 1, Effet::Resultat(2)).au_passage(passage + 3),
        );
    }
    let une = c.demander("publish", json!({"content_id": id, "note": "Une"}));
    s.repondre(true);
    let fin = c.fin(&une);
    assert_eq!(fin["error"]["outcome"], "unknown", "{fin}");
    jusqu_a("la page se lit", || {
        (0..4).all(|_| s.m.lire_fiche(&id).is_ok())
    });
    s.b.ecrire(5, "materials/seconde.vmt", b"seconde");
    let deux = c.demander("publish", json!({"content_id": id, "note": "Deux"}));
    s.repondre(true);
    let fin = c.fin(&deux);
    println!("  deux : {fin}");
    let partie = s.b.chemins_en_ligne(5).contains("materials/seconde.vmt");
    assert_eq!(fin["status"] == "done", partie, "{fin}");
    let trois = c.demander("publish", json!({"content_id": id, "note": "Deux"}));
    s.repondre(true);
    assert_eq!(c.fin(&trois)["status"], "done");
    assert!(s.b.chemins_en_ligne(5).contains("materials/seconde.vmt"));
}

fn page_changee_sans_reponse() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(1);
    s.m.atelier().programmer(Panne::nouvelle(
        Operation::Modifier,
        1,
        Effet::ReponsePerdue,
    ));
    let tache = c.demander("edit_details", json!({"content_id": id, "title": "Neuf"}));
    s.repondre(true);
    let fin = c.fin(&tache);
    println!("  {fin}, titre : {}", s.b.item(1).titre);
    assert_eq!(s.b.item(1).titre, "Neuf");
    assert!(
        fin["status"] == "done" || fin["error"]["outcome"] == "unknown",
        "{fin}"
    );
}
