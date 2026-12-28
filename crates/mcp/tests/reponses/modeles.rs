use crate::scene::*;
use coeur::regles;
use mcp::Niveau;
use serde_json::{json, Value};
use std::fs;
use steam::demo::OMAR;

tests! {
    un_modele_par_ligne
    un_modele_en_conflit
    un_modele_en_double
}

pub(super) fn en_texte(liste: &Value, champ: &str) -> Vec<String> {
    let valeurs = liste.as_array().unwrap().iter();
    valeurs
        .map(|v| v[champ].as_str().unwrap().to_owned())
        .collect()
}

fn modele(s: &Scene, numero: u32) -> (String, Vec<String>) {
    let suivis = s.b.fichiers(numero);
    let phy = suivis.iter().find(|c| c.ends_with(".phy")).unwrap();
    let commun = regles::groupe(phy).unwrap();
    let siens = suivis.iter().filter(|c| regles::groupe(c) == Some(commun));
    (commun.to_owned(), siens.cloned().collect())
}

fn un_modele_par_ligne() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(2);
    c.comparer(std::slice::from_ref(&id));
    let (commun, fichiers) = modele(&s, 2);
    let garde = |c: &&String| !c.ends_with(".phy");
    let changes: Vec<&String> = fichiers.iter().filter(garde).take(2).collect();
    for chemin in &changes {
        s.b.ecrire(2, chemin, b"refait");
    }
    fs::remove_file(s.b.dossier(2).join(format!("{commun}.phy"))).unwrap();
    laisser_voir();
    s.m.verifier(None).unwrap();
    let liste = c.bon("list_changes", json!({"content_id": id}));
    let lignes = liste["files"].as_array().unwrap();
    assert_eq!((&liste["total"], lignes.len()), (&json!(3), 2), "{liste}");
    let groupee = lignes.iter().find(|l| l["path"] == json!(commun)).unwrap();
    let fins: Vec<&str> = changes.iter().map(|c| &c[commun.len()..]).collect();
    assert_eq!(
        (&groupee["extensions"], &groupee["kind"]),
        (&json!(fins), &json!("modified"))
    );
    assert_eq!(groupee["size_bytes"], 2 * b"refait".len());
    let seule = lignes.iter().find(|l| l["kind"] == "removed").unwrap();
    assert_eq!(seule["path"], json!(format!("{commun}.phy")));
    let detail = c.bon(
        "list_changes",
        json!({"content_id": id, "every_file": true}),
    );
    assert_eq!(detail["files"].as_array().unwrap().len(), 3);

    let voir = json!({"content_id": id, "path": commun});
    let vu = c.bon("preview_file", voir);
    assert_eq!(vu["path"], json!(format!("{commun}.mdl")));
    assert!(vu["in_folder"]["model_files"].is_array(), "{vu}");
    let choisir = json!({"content_id": id, "paths": [commun], "selected": false});
    let tache = c.demander("select_files", choisir);
    let boite = s.repondre(true);
    let montres = en_texte(&boite["action"]["fichiers"], "chemin");
    assert_eq!(montres.len(), 3);
    assert!(montres.iter().all(|c| fichiers.contains(c)));
    assert_eq!(c.fin(&tache)["status"], "done");
    let coches = s.m.changements(&id).unwrap().dossier;
    assert!(coches.iter().all(|c| !c.coche));
    let dossier = commun.rsplit_once('/').unwrap().0;
    for faux in [dossier, &commun[..commun.len() - 1], "models/../models"] {
        let choisir = json!({"content_id": id, "paths": [faux], "selected": true});
        assert_eq!(c.refus("select_files", choisir), "unknown_path", "{faux}");
    }
}

fn un_modele_en_conflit() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(2);
    c.comparer(std::slice::from_ref(&id));
    let (commun, fichiers) = modele(&s, 2);
    let neufs: Vec<_> = fichiers
        .iter()
        .map(|c| (c.clone(), b"en ligne".to_vec()))
        .collect();
    s.b.publier_avec(OMAR, "Omar", 2, &neufs);
    for chemin in &fichiers {
        s.b.ecrire(2, chemin, b"ici");
    }
    laisser_voir();
    c.comparer(std::slice::from_ref(&id));
    for cote in ["to_publish", "to_download"] {
        let liste = c.bon("list_changes", json!({"content_id": id, "side": cote}));
        let lignes = liste["files"].as_array().unwrap();
        assert_eq!(lignes.len(), 1, "{cote} : {liste}");
        assert_eq!(
            (&lignes[0]["path"], &lignes[0]["conflict"]),
            (&json!(commun), &json!(true))
        );
    }
    let choix = json!([{"path": commun, "keep": "theirs"}]);
    let resoudre = json!({"content_id": id, "choices": choix});
    let tache = c.demander("resolve_conflicts", resoudre);
    let boite = s.repondre(true);
    assert_eq!(en_texte(&boite["action"]["pris"], "chemin"), fichiers);
    assert_eq!(c.fin(&tache)["status"], "done");
    let photo = s.b.photo(2);
    assert!(fichiers.iter().all(|c| photo[c] == b"en ligne"));
}

fn un_modele_en_double() {
    let s = Scene::nouvelle(Niveau::Demander);
    let mut c = s.client();
    let id = s.b.id(11);
    let (siens, autre) = s.donner_collection();
    let commun = regles::groupe(&siens[0]).unwrap();
    let vus = c.bon("find_duplicates", json!({"content_id": id}));
    let lignes = vus["duplicates"].as_array().unwrap();
    assert_eq!(
        (&vus["total"], lignes.len()),
        (&json!(siens.len() + 1), 2),
        "{vus}"
    );
    let ligne = lignes.iter().find(|l| l["path"] == json!(commun)).unwrap();
    assert_eq!(ligne["extensions"].as_array().unwrap().len(), siens.len());
    assert_eq!(ligne["also_in"][0]["content_id"], json!(s.b.id(12)));
    assert!(lignes.iter().any(|l| l["path"] == json!(autre)));
    let detail = json!({"content_id": id, "every_file": true});
    let detail = c.bon("find_duplicates", detail);
    assert_eq!(
        detail["duplicates"].as_array().unwrap().len(),
        siens.len() + 1
    );
    let retirer = json!({"content_id": id, "paths": [commun]});
    c.demander("remove_duplicates", retirer);
    let boite = s.repondre(false);
    assert_eq!(en_texte(&boite["action"]["fichiers"], "chemin"), siens);
}
