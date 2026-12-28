mod application;
mod client;

use application::{lieu, programme, seul, Application};
use client::{moderne, Client};
use rmcp::model::{CallToolRequestParams, ProtocolVersion};
use rmcp::service::ClientLifecycleMode;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn tous_les_outils_avec_le_client_officiel() {
    let _seul = seul();
    let bac = tempfile::tempdir().unwrap();
    let mut app = Application::ouvrir(bac.path(), &[]);
    let c = Client::ouvrir(bac.path(), &[], moderne());

    let outils = c.rt.block_on(c.service().list_all_tools()).unwrap();
    let noms: Vec<&str> = outils.iter().map(|o| o.name.as_ref()).collect();
    assert_eq!(noms.len(), 18);
    for outil in &outils {
        let a = outil.annotations.as_ref().unwrap();
        let agit = [
            "select_files",
            "download_latest",
            "resolve_conflicts",
            "publish",
            "edit_details",
            "create_content",
            "remove_duplicates",
        ]
        .contains(&outil.name.as_ref());
        assert_eq!(a.read_only_hint, Some(!agit), "{}", outil.name);
        assert!(agit || a.destructive_hint == Some(false));
        assert_eq!(outil.input_schema["type"], "object");
    }
    let inconnu = CallToolRequestParams::new("change_settings");
    assert!(c.rt.block_on(c.service().call_tool(inconnu)).is_err());

    assert_eq!(c.refus("get_status", json!({})), "assistant_off");
    app.regler("regarder", &[]);
    assert_eq!(c.bon("get_status", json!({}))["permission"], "look_only");
    c.comparer();
    let publiable = c.dans_l_etat("changes_to_publish");
    assert_eq!(
        c.refus("publish", json!({"content_id": publiable, "note": "x"})),
        "not_allowed"
    );

    app.regler("demander", &[]);
    assert_eq!(app.assistant["connectes"][0]["nom"], "Client d'essai");
    let liste = c.bon("list_changes", json!({"content_id": publiable}));
    let mut images = 0;
    for fichier in liste["files"].as_array().unwrap() {
        let voir = json!({"content_id": publiable, "path": fichier["path"]});
        let (erreur, _, blocs) = c.appeler("preview_file", voir);
        assert!(!erreur);
        images += blocs.iter().filter(|b| b.as_image().is_some()).count();
    }
    assert!(images > 0, "une image au moins");
    for outil in ["run_checks", "get_history", "get_details"] {
        c.bon(outil, json!({"content_id": publiable}));
    }

    let coche = liste["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["selected"] == true)
        .unwrap();
    let tache = c.bon(
        "select_files",
        json!({"content_id": publiable, "paths": [coche["path"]], "selected": false}),
    );
    assert_eq!(app.cliquer(true)["action"]["genre"], "choisir");
    assert_eq!(c.fin(&tache)["status"], "done");
    let avant = c.content(&publiable)["online_version"].as_u64().unwrap();
    let refusee = c.bon("publish", json!({"content_id": publiable, "note": "Non"}));
    assert_eq!(refusee["status"], "waiting_for_user");
    app.cliquer(false);
    assert_eq!(c.fin(&refusee)["status"], "refused");
    assert_eq!(c.content(&publiable)["online_version"], avant);
    let tache = c.bon(
        "publish",
        json!({"content_id": publiable, "note": "Depuis le client"}),
    );
    let boite = app.cliquer(true);
    assert_eq!(
        (&boite["action"]["note"], &boite["id"]),
        (&json!("Depuis le client"), &json!(publiable))
    );
    let fin = c.fin(&tache);
    assert_eq!(
        (&fin["status"], &fin["version"]),
        (&json!("done"), &json!(avant + 1)),
        "{fin}"
    );
    let histoire = c.bon("get_history", json!({"content_id": publiable}));
    assert_eq!(histoire["versions"][0]["note"], "Depuis le client");

    let recent = c.dans_l_etat("changes_to_download");
    let tache = c.bon("download_latest", json!({"content_id": recent}));
    app.cliquer(true);
    let fin = c.fin(&tache);
    assert_eq!(fin["status"], "done", "{fin}");
    assert_eq!(c.content(&recent)["state"], "up_to_date");
    let conflit = c.dans_l_etat("conflict");
    let vus = c.bon(
        "list_changes",
        json!({"content_id": conflit, "side": "to_download"}),
    );
    let choix: Vec<Value> = vus["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["conflict"] == true)
        .map(|f| json!({"path": f["path"], "keep": "mine"}))
        .collect();
    let tache = c.bon(
        "resolve_conflicts",
        json!({"content_id": conflit, "choices": choix}),
    );
    assert_eq!(app.cliquer(true)["toujours"], "choix");
    let fin = c.fin(&tache);
    assert_eq!(fin["status"], "done", "{fin}");
    assert!(!c
        .content(&conflit)
        .as_object()
        .unwrap()
        .contains_key("conflicts"));

    let tache = c.bon(
        "edit_details",
        json!({"content_id": recent, "title": "Titre d'essai"}),
    );
    app.cliquer(true);
    assert_eq!(c.fin(&tache)["result"]["title"], "Titre d'essai");
    let neufs = c.bon("list_contents", json!({"include_new_folders": true}))["new_folders"].clone();
    let neuf = neufs
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["empty"] == false)
        .expect("un dossier à créer");
    let creer = json!({"folder_id": neuf["folder_id"], "title": "Tout neuf", "note": "Première"});
    let tache = c.bon("create_content", creer);
    assert_eq!(app.cliquer(true)["toujours"], "creation");
    let fin = c.fin(&tache);
    assert_eq!(
        (&fin["status"], &fin["version"]),
        (&json!("done"), &json!(1)),
        "{fin}"
    );

    let journal = c.bon("get_log", json!({"lines": 200}))["lines"].to_string();
    for issue in ["asked", "approved", "refused"] {
        assert!(journal.contains(issue), "{issue}");
    }
    let autre = c.dans_l_etat("up_to_date");
    app.regler("autoriser", &[&autre]);
    let tache = c.bon(
        "edit_details",
        json!({"content_id": autre, "title": "Sans clic"}),
    );
    assert_eq!(c.fin(&tache)["result"]["title"], "Sans clic");

    app.geste(json!({"geste": "couper"}), "etat");
    let mut refus = c.refus("list_contents", json!({}));
    if refus == "connection_lost" {
        refus = c.refus("list_contents", json!({}));
    }
    assert_eq!(refus, "assistant_off");
    c.fermer();
    app.quitter();
}

#[test]
fn les_anciens_clients_aussi() {
    let _seul = seul();
    let bac = tempfile::tempdir().unwrap();
    let mut app = Application::ouvrir(bac.path(), &["--lecture"]);
    app.regler("autoriser", &[]);
    let auto = ClientLifecycleMode::Auto {
        preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        legacy_version: Some(ProtocolVersion::V_2025_11_25),
    };
    for mode in [ClientLifecycleMode::Initialize, auto] {
        let c = Client::ouvrir(bac.path(), &[], mode);
        assert_eq!(
            c.rt.block_on(c.service().list_all_tools()).unwrap().len(),
            18
        );
        let statut = c.bon("get_status", json!({}));
        assert_eq!(
            (&statut["read_only_mode"], &statut["permission"]),
            (&json!(true), &json!("look_only"))
        );
        let id = c.contents()[0]["content_id"].clone();
        assert_eq!(
            c.refus("publish", json!({"content_id": id, "note": "x"})),
            "mode_lecture"
        );
        c.fermer();
    }
    app.quitter();
}

#[test]
fn ouvre_l_application_et_la_laisse_vivre() {
    let _seul = seul();
    let bac = tempfile::tempdir().unwrap();
    let suite = ["--sans-fenetre"];
    let programme = programme();
    let mut enfant = Command::new(&programme[0])
        .args(&programme[1..])
        .args(["--mcp", "--demo", &lieu(bac.path())])
        .args(suite)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut entree = enfant.stdin.take().unwrap();
    let mut sortie = BufReader::new(enfant.stdout.take().unwrap());
    let mut n = 0;
    let mut parler = |methode: &str, version: &str, mut parametres: Value| {
        n += 1;
        parametres["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": {"name": "brut", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let demande = json!({"jsonrpc": "2.0", "id": n, "method": methode, "params": parametres});
        writeln!(entree, "{demande}").unwrap();
        let mut ligne = String::new();
        sortie.read_line(&mut ligne).unwrap();
        let reponse: Value = serde_json::from_str(&ligne).unwrap();
        assert_eq!(reponse["id"], n);
        reponse
    };
    let decouverte = parler("server/discover", "2026-07-28", json!({}))["result"].clone();
    assert!(decouverte["supportedVersions"]
        .as_array()
        .unwrap()
        .contains(&json!("2026-07-28")));
    assert_eq!(decouverte["resultType"], "complete");
    let refus = parler("tools/list", "1900-01-01", json!({}))["error"].clone();
    assert_eq!(refus["code"], -32022);
    assert!(refus["data"]["supported"].is_array());
    let liste = parler("tools/list", "2026-07-28", json!({}))["result"].clone();
    assert_eq!(
        (
            &liste["resultType"],
            liste["tools"].as_array().unwrap().len()
        ),
        (&json!("complete"), 18)
    );
    assert!(!bac.path().join("demo").exists(), "lister n'ouvre rien");
    let appel = json!({"name": "get_status", "arguments": {}});
    let resultat = parler("tools/call", "2026-07-28", appel.clone())["result"].clone();
    assert_eq!(
        (&resultat["isError"], &resultat["resultType"]),
        (&json!(true), &json!("complete"))
    );
    assert_eq!(
        resultat["structuredContent"]["error"]["code"],
        "assistant_off"
    );
    assert!(bac.path().join("demo/donnees").exists());

    drop(entree);
    let debut = Instant::now();
    let mut reste = String::new();
    sortie.read_to_string(&mut reste).unwrap();
    assert!(enfant.wait().unwrap().success());
    assert!(
        debut.elapsed() < Duration::from_secs(10),
        "{:?}",
        debut.elapsed()
    );
    assert_eq!(reste, "", "rien d'autre que des messages");
    let journal = bac.path().join("demo/donnees/journal.txt");
    let c = Client::ouvrir(bac.path(), &suite, moderne());
    assert_eq!(c.refus("get_status", json!({})), "assistant_off");
    let journal = std::fs::read_to_string(journal).unwrap();
    assert_eq!(journal.matches("start, version").count(), 1);
    c.fermer();
}

#[test]
fn lecture_demandee_par_le_client() {
    let _seul = seul();
    let bac = tempfile::tempdir().unwrap();
    let mut app = Application::ouvrir(bac.path(), &[]);
    let c = Client::ouvrir(bac.path(), &["--lecture"], moderne());
    app.regler("regarder", &[]);
    c.comparer();
    let id = c.dans_l_etat("changes_to_publish");
    app.regler("autoriser", &[&id]);
    let publier = json!({"content_id": id, "note": "Lecture"});
    assert_eq!(c.refus("publish", publier), "mode_lecture");
    c.fermer();
}

#[test]
fn client_tue_puis_application_fermee() {
    let _seul = seul();
    let bac = tempfile::tempdir().unwrap();
    let mut app = Application::ouvrir(bac.path(), &[]);
    app.regler("demander", &[]);
    let c = Client::ouvrir(bac.path(), &[], moderne());
    c.comparer();
    let id = c.dans_l_etat("changes_to_publish");
    let avant = c.content(&id)["online_version"].as_u64().unwrap();
    let publier = json!({"content_id": id, "note": "Client tué"});
    c.bon("publish", publier.clone());
    app.cliquer(true);
    while app.attendre("tache")["phase"] != "steam" {}
    let Client { rt, service } = c;
    drop(service);
    rt.shutdown_background();
    while !app.assistant["connectes"]
        .as_array()
        .is_some_and(Vec::is_empty)
    {
        app.attendre("assistant");
    }
    while app.attendre("tache")["phase"] != "fini" {}

    let c = Client::ouvrir(bac.path(), &["--sans-fenetre"], moderne());
    assert_eq!(
        c.content(&id)["online_version"],
        avant + 1,
        "l'envoi a fini sans lui"
    );
    let autre = c.bon("edit_details", json!({"content_id": id, "title": "Jamais"}));
    std::thread::scope(|s| {
        let attente =
            s.spawn(|| c.refus("wait_for_tasks", json!({"task_ids": [autre["task_id"]]})));
        std::thread::sleep(Duration::from_millis(500));
        app.quitter();
        assert_eq!(attente.join().unwrap(), "connection_lost");
    });
    assert_eq!(c.refus("get_status", json!({})), "assistant_off");
    c.fermer();
}
