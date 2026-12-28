use super::compte::*;
use crate::scene::*;
use mcp::{Niveau, Reponse};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use steam::demo::LINA;

tests! {
    un_gros_compte
}

const LIMITE: usize = 8 * 1024;

#[derive(Default)]
struct Mesures(Vec<(String, usize, Duration)>);

impl Mesures {
    fn noter(&mut self, quoi: &str, reponse: &Reponse, duree: Duration) {
        let poids = reponse.texte.len() + reponse.donnees.to_string().len();
        match self.0.iter_mut().find(|(dit, ..)| dit == quoi) {
            Some((_, pire, longue)) => (*pire, *longue) = (poids.max(*pire), duree.max(*longue)),
            None => self.0.push((quoi.to_owned(), poids, duree)),
        }
    }

    fn appeler(&mut self, c: &mut Client, quoi: &str, arguments: Value) -> Value {
        let outil = quoi.split(',').next().unwrap();
        let debut = Instant::now();
        let reponse = c.appeler(outil, arguments);
        assert!(!reponse.erreur, "{quoi} : {}", reponse.texte);
        self.noter(quoi, &reponse, debut.elapsed());
        reponse.donnees
    }
}

fn un_gros_compte() {
    let debut = Instant::now();
    let s = Scene::avec(compte(), Niveau::Demander, COURTS, false);
    println!("  préparé en {:?}", debut.elapsed());
    let mut c = s.client();
    let mut m = Mesures::default();
    let dossier = |n: u64| s.b.racine().join(format!("Pack-{n}-Port_V1_Lanterne"));
    let un = |n: u64| json!({"content_id": id(n)});

    let vue = m.appeler(&mut c, "check_contents", json!({}));
    loop {
        m.appeler(&mut c, "get_status, pendant", json!({}));
        let coup_d_oeil = json!({"timeout_seconds": 0});
        let etat = m.appeler(&mut c, "wait_for_tasks, pendant", coup_d_oeil);
        if etat["all_finished"] == true {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let ids = json!({"task_ids": [vue["task_id"]]});
    let fin = m.appeler(&mut c, "wait_for_tasks, comparaison finie", ids);
    let fin = &fin["tasks"][0];
    assert_eq!((&fin["compared"], &fin["failed"]), (&json!(22), &json!(0)));
    let loin = &fin["not_compared"]["online_version_not_on_this_pc"];
    assert_eq!(loin["content_ids"], json!(LOIN.map(id)), "{fin}");

    for m in 0..32 {
        for fin in [".dx90.vtx", ".mdl", ".phy", ".vvd"] {
            let chemin = format!("models/lanterne/commun_1/objet_{m:04}{fin}");
            poser(&dossier(1).join(chemin), b"refait");
        }
    }
    for m in 0..1200 {
        let chemin = format!("materials/lanterne/neufs/texture_{m:04}.vmt");
        poser(&dossier(6).join(chemin), b"neuf");
    }
    let long = (0..1400).map(|n| format!("// ligne {n} du texte\n"));
    let texte = "lua/autorun/long.lua";
    poser(&dossier(7).join(texte), long.collect::<String>().as_bytes());
    for n in 0..300 {
        let chemin = format!("materials/lanterne/refuses/plan_{n:03}.docx");
        poser(&dossier(8).join(chemin), b"PK");
    }
    for n in 0..60 {
        let ligne = format!("line {n}: {}", "long ".repeat(60));
        s.m.journal().erreur(ligne);
    }
    laisser_voir();
    s.m.verifier(None).unwrap();

    let liste = m.appeler(&mut c, "list_contents", json!({}));
    assert_eq!(liste["content_packs"].as_array().unwrap().len(), 24);
    assert_eq!(
        (&liste["pages"], &liste["without_folder_total"]),
        (&json!(1), &json!(84))
    );
    let tous = json!({"include_without_folder": true});
    let tous = toutes_les_pages(&mut c, "list_contents", tous, "content_packs");
    let ids: BTreeSet<&str> = tous
        .iter()
        .map(|c| c["content_id"].as_str().unwrap())
        .collect();
    assert_eq!((tous.len(), ids.len()), (108, 108));

    let liste = m.appeler(&mut c, "list_changes, 32 modèles", un(1));
    assert_eq!((&liste["total"], &liste["pages"]), (&json!(128), &json!(1)));
    let lignes = liste["files"].as_array().unwrap();
    assert_eq!(lignes.len(), 32);
    assert!(lignes
        .iter()
        .all(|l| l["extensions"].as_array().unwrap().len() == 4));
    let detail = c.bon(
        "list_changes",
        json!({"content_id": id(1), "every_file": true}),
    );
    assert_eq!(detail["files"].as_array().unwrap().len(), 128);
    m.appeler(&mut c, "list_changes, 1 200 fichiers", un(6));
    let neufs = toutes_les_pages(&mut c, "list_changes", un(6), "files");
    let neufs: BTreeSet<&str> = neufs.iter().map(|f| f["path"].as_str().unwrap()).collect();
    assert_eq!(neufs.len(), 1200, "aucun ne se perd entre deux pages");

    let vue = m.appeler(&mut c, "run_checks, 32 modèles", un(1));
    let doubles = &vue["also_in_another_content_pack"];
    let autre = json!([{"content_id": id(2), "title": titre(2), "identical": 3750 - 160, "different": 160}]);
    assert_eq!(doubles["by_content_pack"], autre);
    assert_eq!(
        (
            &doubles["changed_files_total"],
            &doubles["unchanged_files_total"]
        ),
        (&json!(128), &json!(3750 - 128))
    );
    let montres = doubles["changed_files"].as_array().unwrap();
    assert!(!montres.is_empty() && montres.iter().all(|f| f["same_content"] == false));
    assert_eq!(doubles["changed_files_shown"], montres.len() * 4);
    let directx8 = &vue["directx8_only_files"];
    assert_eq!(
        (&directx8["total"], &directx8["size_bytes"]),
        (&json!(750), &json!(750 * 40))
    );
    assert_eq!(directx8["examples"].as_array().unwrap().len(), 10);
    let sens = directx8["meaning"].as_str().unwrap();
    assert!(sens.starts_with("Only read by players who force DirectX 8"));
    let vue = m.appeler(&mut c, "run_checks, sans changement", un(3));
    let doubles = &vue["also_in_another_content_pack"];
    assert_eq!(
        (
            &doubles["changed_files_total"],
            &doubles["unchanged_files_total"]
        ),
        (&json!(0), &json!(524 * 5))
    );
    let vue = m.appeler(&mut c, "run_checks, 300 interdits", un(8));
    assert_eq!(vue["forbidden_files"]["total"], 300);

    let voir = |n: u64, chemin: &str| json!({"content_id": id(n), "path": chemin});
    m.appeler(&mut c, "preview_file, long texte", voir(7, texte));
    let lignes = toutes_les_pages(&mut c, "preview_file", voir(7, texte), "changed_lines");
    assert_eq!(lignes.len(), 1400);
    m.appeler(
        &mut c,
        "preview_file, modèle",
        voir(1, "models/lanterne/commun_1/objet_0000"),
    );
    m.appeler(&mut c, "get_history", un(5));
    m.appeler(&mut c, "get_details", un(5));
    let journal = m.appeler(&mut c, "get_log", json!({}));
    let derniere = journal["lines"].as_array().unwrap().last().unwrap().clone();
    assert!(derniere.as_str().unwrap().contains("line 59"), "{derniere}");
    let lignes = c.bon("get_log", json!({"lines": 60}))["lines"].clone();
    assert_eq!(
        lignes.as_array().unwrap().len(),
        60,
        "demandées, donc données"
    );

    let atelier = &s.b.demo.atelier;
    let nom = "Le serveur";
    atelier.ajouter_collection(COLLECTION, nom, LINA).unwrap();
    let enfants = (1..=CONTENTS).map(|n| id(n).parse().unwrap()).collect();
    let changer = atelier.modifier_item(COLLECTION, |i| i.enfants = enfants);
    changer.unwrap();
    let lien = Some(COLLECTION.to_string());
    s.m.regler_collection(&id(1), lien).unwrap();
    let vue = m.appeler(&mut c, "find_duplicates", un(1));
    assert_eq!(
        (&vue["identical"], &vue["different"]),
        (&json!(3750 - 160), &json!(160))
    );
    assert_eq!(vue["not_on_this_pc_total"], 86);

    for _ in 0..10 {
        let publier = json!({"content_id": id(6), "note": "Essai"});
        m.appeler(&mut c, "publish", publier);
    }
    let attente = json!({"timeout_seconds": 0});
    m.appeler(&mut c, "wait_for_tasks, dix boîtes", attente);

    for (quoi, poids, duree) in &m.0 {
        println!("  {poids:>6} octets {:>6} ms  {quoi}", duree.as_millis());
    }
    m.0.retain(|(_, poids, _)| *poids > LIMITE);
    assert!(m.0.is_empty(), "{:?}", m.0);
}

fn toutes_les_pages(c: &mut Client, outil: &str, mut demande: Value, champ: &str) -> Vec<Value> {
    let mut lignes = Vec::new();
    for page in 1.. {
        demande["page"] = json!(page);
        let vue = c.bon(outil, demande.clone());
        lignes.extend(vue[champ].as_array().unwrap().iter().cloned());
        if vue["pages"] == page {
            break;
        }
    }
    lignes
}
