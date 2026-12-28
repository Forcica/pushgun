use crate::scene::*;
use coeur::types::{ModificationFiche, Visibilite};
use mcp::Niveau;
use serde_json::{json, Value};
use std::fs;

tests! {
    choisir_des_fichiers
    chercher_puis_retirer_des_doublons
    resoudre_un_conflit
    modifier_la_page
    creer_un_content
}

fn choisir_des_fichiers() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(5);
    let liste = c.bon("list_changes", json!({"content_id": id}));
    let chemins: Vec<&str> = liste["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["selected"] == true)
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    let tache = c.demander(
        "select_files",
        json!({"content_id": id, "paths": [chemins[0]], "selected": false}),
    );
    let coches = |s: &Scene| {
        s.m.changements(&id)
            .unwrap()
            .dossier
            .iter()
            .filter(|c| c.coche)
            .count()
    };
    assert_eq!(coches(&s), chemins.len());
    let boite = s.repondre(true);
    assert_eq!(
        (&boite["action"]["genre"], &boite["action"]["coche"]),
        (&json!("choisir"), &json!(false))
    );
    assert_eq!(c.fin(&tache)["status"], "done");
    assert_eq!(coches(&s), chemins.len() - 1);
}

fn chercher_puis_retirer_des_doublons() {
    let s = Scene::nouvelle(Niveau::Regarder);
    let mut c = s.client();
    let id = s.b.id(11);
    let chercher = json!({"content_id": id});
    assert_eq!(
        c.refus("find_duplicates", chercher.clone()),
        "no_collection"
    );
    let (modele, autre) = s.donner_collection();
    let dossier = s.b.empreinte();
    let reponse = c.appeler("find_duplicates", chercher.clone());
    let vus = reponse.donnees;
    assert_eq!(
        (&vus["identical"], &vus["different"], &vus["copy"]),
        (&json!(modele.len()), &json!(1), &json!(0)),
        "{vus}"
    );
    assert_eq!(vus["collection"]["title"], "Le serveur");
    let premier = &vus["duplicates"][0];
    assert_eq!(premier["also_in"][0]["content_id"], json!(s.b.id(12)));
    let seulement = json!({"content_id": id, "kind": "different"});
    let vus = c.bon("find_duplicates", seulement);
    assert_eq!(vus["duplicates"][0]["path"], json!(autre));
    let enfants = [11, 12, 1].map(|n| s.b.item_id(n)).to_vec();
    s.b.demo
        .atelier
        .modifier_item(COLLECTION, |i| i.enfants = enfants)
        .unwrap();
    let encore = json!({"content_id": id, "search_again": true});
    let vue = c.bon("find_duplicates", encore);
    assert_eq!(c.fin(vue["task_id"].as_str().unwrap())["status"], "done");
    let reponse = c.appeler("find_duplicates", chercher.clone());
    let absents = reponse.donnees["not_on_this_pc"].as_array().unwrap().len();
    assert_eq!(reponse.texte.contains("NOT be compared"), absents > 0);
    assert_eq!(s.b.empreinte(), dossier, "chercher ne touche à rien");

    let retirer = json!({"content_id": id, "paths": [modele[0]]});
    assert_eq!(c.refus("remove_duplicates", retirer.clone()), "not_allowed");
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let tache = c.demander("remove_duplicates", retirer.clone());
    let boite = s.repondre(false);
    assert_eq!(boite["toujours"], "doublons");
    assert_eq!(boite["action"]["genre"], "retirer_doublons");
    let montres = boite["action"]["fichiers"].as_array().unwrap();
    let montres: Vec<&str> = montres
        .iter()
        .map(|f| f["chemin"].as_str().unwrap())
        .collect();
    assert_eq!(montres, modele, "tout le modèle");
    assert_eq!(c.fin(&tache)["status"], "refused");
    assert_eq!(s.b.empreinte(), dossier);
    let versions = s.versions();
    let tache = c.demander("remove_duplicates", retirer);
    s.repondre(true);
    let fin = c.fin(&tache);
    assert_eq!(
        fin["result"]["files_removed_from_folder"],
        modele.len(),
        "{fin}"
    );
    let restent = s.b.fichiers(11);
    assert!(modele.iter().all(|c| !restent.contains(c)) && restent.contains(&autre));
    assert_eq!(s.versions(), versions, "rien ne part en ligne");
    assert_eq!(c.bon("find_duplicates", chercher)["identical"], 0);
}

pub(super) fn conflits(s: &Scene, numero: u32) -> Vec<String> {
    let changements = s.m.changements(&s.b.id(numero)).unwrap();
    let tous = changements
        .dossier
        .into_iter()
        .chain(changements.workshop.unwrap());
    let mut chemins: Vec<String> = tous.filter(|c| c.conflit).map(|c| c.chemin).collect();
    chemins.sort();
    chemins.dedup();
    assert!(!chemins.is_empty());
    chemins
}

fn resoudre_un_conflit() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(6);
    c.comparer(std::slice::from_ref(&id));
    let conflits = conflits(&s, 6);
    assert_eq!(
        c.refus("download_latest", json!({"content_id": id})),
        "conflit"
    );
    let choix = |garde: &str| -> Vec<Value> {
        conflits
            .iter()
            .map(|p| json!({"path": p, "keep": garde}))
            .collect()
    };
    let avant = s.b.photo(6);
    let tache = c.demander(
        "resolve_conflicts",
        json!({"content_id": id, "choices": choix("theirs")}),
    );
    s.b.ecrire(6, &conflits[0], b"modifie encore");
    s.repondre(true);
    assert_eq!(c.fin(&tache)["error"]["code"], "accord_depasse");
    assert_eq!(
        fs::read(s.b.dossier(6).join(&conflits[0])).unwrap(),
        b"modifie encore"
    );
    s.b.ecrire(6, &conflits[0], &avant[&conflits[0]]);
    let tache = c.demander(
        "resolve_conflicts",
        json!({"content_id": id, "choices": choix("mine")}),
    );
    let boite = s.demande();
    assert_eq!(boite["action"]["pris"], json!([]));
    assert!(!boite["action"]["gardes"].as_array().unwrap().is_empty());
    s.repondre(false);
    assert_eq!(c.fin(&tache)["status"], "refused");
    assert_eq!(s.b.photo(6), avant);
    let tache = c.demander(
        "resolve_conflicts",
        json!({"content_id": id, "choices": choix("theirs")}),
    );
    let action = s.repondre(true)["action"].clone();
    let fin = c.fin(&tache);
    assert_eq!(fin["status"], "done", "{fin}");
    let apres = s.b.photo(6);
    let montres: Vec<&str> = ["pris", "autres"]
        .iter()
        .flat_map(|l| action[l].as_array().unwrap())
        .map(|f| f["chemin"].as_str().unwrap())
        .collect();
    for (chemin, octets) in &avant {
        let intact = apres.get(chemin) == Some(octets);
        assert_eq!(intact, !montres.contains(&chemin.as_str()), "{chemin}");
    }
}

fn modifier_la_page() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(1);
    let page = c.bon("get_details", json!({"content_id": id}));
    let (avant, apres) = if page["visibility"] == "public" {
        ("public", "unlisted")
    } else {
        ("private", "public")
    };
    let modifier = json!({"content_id": id, "title": "Effets 2", "visibility": apres});
    let tache = c.demander("edit_details", modifier.clone());
    let voulue = ModificationFiche {
        titre: Some("Autre main".into()),
        ..Default::default()
    };
    s.m.modifier_fiche(&id, voulue).unwrap();
    s.repondre(true);
    assert_eq!(c.fin(&tache)["error"]["code"], "accord_depasse");
    assert_eq!(s.m.lire_fiche(&id).unwrap().titre, "Autre main");
    let tache = c.demander("edit_details", modifier);
    let boite = s.repondre(true);
    assert_eq!(boite["toujours"], "visibilite");
    assert_eq!(boite["action"]["avant"]["titre"], "Autre main");
    assert_eq!(boite["action"]["modification"]["titre"], "Effets 2");
    let fin = c.fin(&tache);
    assert_eq!(
        (&fin["result"]["title"], &fin["result"]["visibility"]),
        (&json!("Effets 2"), &json!(apres)),
        "{fin}, avant {avant}"
    );
    let image = json!({"content_id": id, "image": "/etc/passwd"});
    assert_eq!(c.refus("edit_details", image), "invalid_arguments");
}

fn creer_un_content() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let mut c = s.client();
    let dossier = s.b.poser_addon(
        "neuf",
        &["materials/neuf/a.vmt".into(), "lua/neuf.lua".into()],
    );
    let liste = c.bon("list_contents", json!({"include_new_folders": true}));
    let trouve = |l: &Value| {
        l["new_folders"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["folder_name"] == "neuf")
            .cloned()
    };
    let cle = trouve(&liste).unwrap()["folder_id"].clone();
    assert!(
        !liste
            .to_string()
            .contains(&s.b.racine().display().to_string()),
        "aucun chemin entier"
    );
    let creer = json!({"folder_id": cle, "title": "Neuf", "note": "Première version"});
    let nombre = s.m.lister_contents().len();
    let tache = c.demander("create_content", creer.clone());
    fs::write(dossier.join("materials/neuf/secret.vmt"), b"pas montre").unwrap();
    s.repondre(true);
    let fin = c.fin(&tache);
    assert_eq!(fin["error"]["code"], "accord_depasse", "{fin}");
    s.m.verifier(None).unwrap();
    assert_eq!(s.m.lister_contents().len(), nombre);
    let tache = c.demander("create_content", creer.clone());
    s.accepter_avec("data:,".into());
    let fin = c.fin(&tache);
    assert_eq!(fin["error"]["code"], "image_refusee", "{fin}");
    let tache = c.demander("create_content", creer.clone());
    let boite = s.demande();
    let dessin = png(512, 512);
    s.accepter_avec(adresse_png(&dessin));
    assert_eq!(
        (&boite["id"], &boite["toujours"]),
        (&Value::Null, &json!("creation"))
    );
    assert_eq!(
        (&boite["action"]["visibilite"], &boite["action"]["fichiers"]),
        (&json!("moi"), &json!(3))
    );
    let fin = c.fin(&tache);
    assert_eq!(
        (&fin["status"], &fin["version"]),
        (&json!("done"), &json!(1)),
        "{fin}"
    );
    let id = fin["content_id"].as_str().unwrap();
    assert_eq!(s.m.lire_fiche(id).unwrap().visibilite, Visibilite::Moi);
    assert_eq!(s.b.image_en_ligne(id), Some(dessin));
    let avant = s.b.image_en_ligne(&s.b.id(5));
    let titre = json!({"content_id": s.b.id(5), "title": "Un autre titre"});
    let tache = c.demander("edit_details", titre);
    s.accepter_avec(adresse_png(&png(256, 256)));
    assert_eq!(c.fin(&tache)["status"], "done");
    assert_eq!(s.b.image_en_ligne(&s.b.id(5)), avant);
    assert_eq!(c.refus("create_content", creer), "dossier_deja_pris");
    for cle in ["/tmp", "..", "folder-0000000000000000", ""] {
        let creer = json!({"folder_id": cle, "title": "Neuf", "note": "Un"});
        assert_eq!(c.refus("create_content", creer), "unknown_folder");
    }
}
