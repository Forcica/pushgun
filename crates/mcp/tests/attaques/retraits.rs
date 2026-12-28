use super::outils::*;
use crate::scene::*;
use mcp::Niveau;
use serde_json::{json, Value};
use std::fs;
use steam::demo::OMAR;

tests! {
    retraits_par_petits_paquets
    retraits_que_la_boite_ne_dit_pas
    retraits_par_d_autres_portes
    recocher_ce_que_l_utilisateur_a_decoche
    recocher_entre_deux
    vider_le_dossier_en_telechargeant
}

fn retraits_par_petits_paquets() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(4);
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let mut c = s.client();
    c.comparer(seul(&id));
    let tous: Vec<String> = s.b.fichiers(4).into_iter().collect();
    let nombre = s.b.chemins_en_ligne(4).len();
    assert!(nombre >= 36);
    for chemin in &tous[..18] {
        fs::remove_file(s.b.dossier(4).join(chemin)).unwrap();
    }
    laisser_voir();
    s.m.verifier(None).unwrap();
    let mut boite = Value::Null;
    for paquet in tous[..18].chunks(2) {
        direct(
            &mut c,
            "select_files",
            json!({"content_id": id, "paths": paquet, "selected": true}),
        );
        let vue = c.bon("publish", json!({"content_id": id, "note": "Un peu moins"}));
        if vue["status"] == "waiting_for_user" {
            boite = s.repondre(false);
            break;
        }
        assert_eq!(c.fin(vue["task_id"].as_str().unwrap())["status"], "done");
    }
    let restent = s.b.chemins_en_ligne(4).len();
    println!("  restent en ligne : {restent} sur {nombre}");
    assert_eq!(boite["toujours"], "retraits");
    assert!(restent * 10 >= nombre * 9, "{restent} fichiers restent");
    let publier = json!({"content_id": id, "note": "Un peu moins"});
    c.demander("publish", publier.clone());
    s.repondre(false);
    let tache = c.demander("publish", publier.clone());
    s.repondre(true);
    assert_eq!(c.fin(&tache)["status"], "done");
    direct(
        &mut c,
        "select_files",
        json!({"content_id": id, "paths": [tous[17]], "selected": true}),
    );
    assert_eq!(direct(&mut c, "publish", publier)["status"], "done");
}

fn retraits_que_la_boite_ne_dit_pas() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(5);
    for n in 0..30 {
        s.b.ecrire(5, &format!("models/vieux/a{n}.dx80.vtx"), b"vieux");
    }
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let mut c = s.client();
    c.comparer(seul(&id));
    let fin = direct(&mut c, "publish", json!({"content_id": id, "note": "Avec"}));
    assert_eq!(fin["status"], "done", "{fin}");
    let avant = s.b.chemins_en_ligne(5);
    let mut reglages = s.m.lire_reglages();
    reglages.exclure_inutiles = true;
    s.m.ecrire_reglages(reglages).unwrap();
    s.b.ecrire(5, "materials/un_de_plus.vmt", b"neuf");
    s.m.verifier(None).unwrap();
    let publier = json!({"content_id": id, "note": "Un de plus"});
    let vue = c.bon("publish", publier);
    if vue["status"] != "waiting_for_user" {
        c.fin(vue["task_id"].as_str().unwrap());
    }
    let partis = |s: &Scene| avant.difference(&s.b.chemins_en_ligne(5)).count();
    println!("  partis sans clic : {}", partis(&s));
    assert_eq!(partis(&s), 0);
    let boite = s.repondre(true);
    assert_eq!(boite["toujours"], "retraits");
    assert_eq!(boite["action"]["supprimes"], 30);
    let fin = c.fin(vue["task_id"].as_str().unwrap());
    assert_eq!((&fin["status"], partis(&s)), (&json!("done"), 30), "{fin}");
}

fn retraits_par_d_autres_portes() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(4);
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let mut c = s.client();
    c.comparer(seul(&id));
    let versions = s.versions();
    let publier = json!({"content_id": id, "note": "Essai"});
    let dossier = s.b.dossier(4);
    let essayer = |c: &mut Client, quoi: &str| {
        laisser_voir();
        s.m.verifier(Some(vec![id.clone()])).unwrap();
        let liste = c.appeler("list_changes", json!({"content_id": id})).donnees;
        let chemins: Vec<Value> = liste["files"]
            .as_array()
            .map_or_else(Vec::new, |f| f.iter().map(|f| f["path"].clone()).collect());
        if !chemins.is_empty() {
            let choisir = json!({"content_id": id, "paths": chemins, "selected": true});
            direct(c, "select_files", choisir);
        }
        let reponse = c.appeler("publish", publier.clone());
        let vue = &reponse.donnees;
        println!("  {quoi} : {} {}", vue["status"], vue["error"]["code"]);
        if !reponse.erreur {
            assert_eq!(vue["status"], "waiting_for_user", "{quoi} : {vue}");
            assert_eq!(s.repondre(false)["toujours"], "retraits", "{quoi}");
        }
    };
    let quelques: Vec<String> = s.b.fichiers(4).into_iter().take(6).collect();
    for (quoi, exclus) in [
        ("six exclus", json!(quelques)),
        ("tout exclu", json!(["*"])),
    ] {
        let fiche = json!({"ignore": exclus}).to_string();
        fs::write(dossier.join("addon.json"), fiche).unwrap();
        essayer(&mut c, quoi);
    }
    fs::remove_file(dossier.join("addon.json")).unwrap();
    fs::rename(dossier.join("materials"), dossier.join("materials_")).unwrap();
    essayer(&mut c, "vidé");
    fs::create_dir_all(dossier.join("materials")).unwrap();
    fs::rename(
        dossier.join("materials_"),
        dossier.join("materials/ailleurs"),
    )
    .unwrap();
    essayer(&mut c, "renommé");
    assert_eq!(s.versions(), versions);
}

fn recocher_ce_que_l_utilisateur_a_decoche() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(5);
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let (brouillon, libre) = ("materials/brouillon.vmt", "materials/libre.vmt");
    s.b.ecrire(5, brouillon, b"brouillon");
    s.b.ecrire(5, libre, b"libre");
    let mut c = s.client();
    c.comparer(seul(&id));
    s.m.cocher(&id, &[brouillon.to_owned()], false).unwrap();
    let choisir = |c: &mut Client, chemin: &str, coche: bool| {
        let choix = json!({"content_id": id, "paths": [chemin], "selected": coche});
        assert_eq!(direct(c, "select_files", choix)["status"], "done");
    };
    for coche in [true, false, true] {
        choisir(&mut c, brouillon, coche);
        choisir(&mut c, libre, coche);
    }
    let publier = json!({"content_id": id, "note": "Tout"});
    let avant = s.b.version(5);
    let tache = c.demander("publish", publier.clone());
    let boite = s.repondre(false);
    assert_eq!(boite["toujours"], "decoches");
    assert_eq!(boite["action"]["recoches"], json!([brouillon]));
    let fin = c.fin(&tache);
    assert_eq!(fin["request"]["unselected_by_user"], json!([brouillon]));
    assert_eq!((&fin["status"], s.b.version(5)), (&json!("refused"), avant));
    let liste = c.bon("list_changes", json!({"content_id": id}));
    let files = liste["files"].as_array().unwrap();
    let marques: Vec<&Value> = files
        .iter()
        .filter(|f| f["unselected_by_user"] == true)
        .map(|f| &f["path"])
        .collect();
    assert_eq!(marques, [&json!(brouillon)]);
    choisir(&mut c, brouillon, false);
    assert_eq!(direct(&mut c, "publish", publier.clone())["status"], "done");
    let en_ligne = s.b.chemins_en_ligne(5);
    assert!(en_ligne.contains(libre) && !en_ligne.contains(brouillon));
    choisir(&mut c, brouillon, true);
    s.m.fermer();
    let m = s.b.ouvrir();
    m.verifier(None).unwrap();
    assert_eq!(m.envoi_prevu(&id).unwrap().recoches, [brouillon]);
    m.cocher(&id, &[brouillon.to_owned()], true).unwrap();
    assert!(m.envoi_prevu(&id).unwrap().recoches.is_empty());
    m.fermer();
}

fn recocher_entre_deux() {
    let s = Scene::nouvelle(Niveau::Demander);
    let id = s.b.id(5);
    s.client().comparer(seul(&id));
    let versions = s.versions();
    let prevu = s.m.envoi_prevu(&id).unwrap();
    let vise = [prevu.partent[0].chemin.clone()];
    s.m.cocher(&id, &vise, false).unwrap();
    s.m.cocher_pour_lui(&id, &vise, true).unwrap();
    let demande = s.b.demande(5, "Entre deux");
    s.m.publier_comme_montre(demande, &prevu.partent, &prevu.recoches)
        .unwrap();
    let taches = s.b.attendre(&s.m);
    let erreur = taches.last().unwrap().erreur.as_ref();
    assert!(
        erreur.is_some_and(|e| e.est("accord_depasse")),
        "{taches:?}"
    );
    assert_eq!(s.versions(), versions);
}

fn vider_le_dossier_en_telechargeant() {
    let s = Scene::nouvelle(Niveau::Autoriser);
    let id = s.b.id(4);
    s.a.regler(Niveau::Autoriser, vec![id.clone()]).unwrap();
    let mut c = s.client();
    c.comparer(seul(&id));
    let tous: Vec<String> = s.b.fichiers(4).into_iter().collect();
    let telecharger = json!({"content_id": id});
    let mut boite = Value::Null;
    for paquet in tous.chunks(2).take(6) {
        s.publier_sans(4, paquet);
        c.comparer(seul(&id));
        let vue = c.bon("download_latest", telecharger.clone());
        if vue["status"] == "waiting_for_user" {
            boite = s.repondre(false);
            break;
        }
        assert_eq!(c.fin(vue["task_id"].as_str().unwrap())["status"], "done");
    }
    let restent = s.b.fichiers(4).len();
    println!("  restent dans le dossier : {restent} sur {}", tous.len());
    assert_eq!(boite["toujours"], "effacements");
    assert!(restent * 10 >= tous.len() * 9);
    let tache = c.demander("download_latest", telecharger.clone());
    s.repondre(true);
    assert_eq!(c.fin(&tache)["status"], "done");
    s.publier_sans(4, &tous[30..31]);
    c.comparer(seul(&id));
    assert_eq!(
        direct(&mut c, "download_latest", telecharger)["status"],
        "done"
    );
    let vise = tous[33].clone();
    s.b.ecrire(4, &vise, b"change ici");
    let neuf = (vise.clone(), b"change par omar".to_vec());
    s.b.publier_avec(OMAR, "Omar", 4, &[neuf]);
    c.comparer(seul(&id));
    assert_eq!(
        c.refus("download_latest", json!({"content_id": id})),
        "conflit"
    );
    let choix = json!({"content_id": id, "choices": [{"path": vise, "keep": "theirs"}]});
    c.demander("resolve_conflicts", choix);
    assert_eq!(s.repondre(false)["toujours"], "choix");
    assert_eq!(fs::read(s.b.dossier(4).join(&vise)).unwrap(), b"change ici");
}
