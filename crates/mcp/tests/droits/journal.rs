use super::niveaux::{appels, ACTIONS};
use crate::scene::*;
use mcp::{Delais, Niveau};
use serde_json::json;
use std::fs;
use std::time::Duration;
use steam::demo::LINA;

tests! {
    rien_de_prive_dans_le_journal
    le_journal_dit_qui_a_fait_quoi
}

fn rien_de_prive_dans_le_journal() {
    let s = Scene::nouvelle(Niveau::Regarder);
    s.donner_collection();
    let discord = s.b.discord();
    let _ = s.m.enregistrer_salon(tout_annoncer(discord.adresse()));
    s.m.journal()
        .erreur(r"C:\Users\Lina Dupont\AppData\Local\x.json: denied");
    s.m.journal()
        .note(format!("account {LINA}, item 9012345678"));
    let mut c = s.client();
    let lignes = c.bon("get_log", json!({"lines": 200}))["lines"].to_string();
    for prive in ["Lina Dupont", &LINA.to_string(), JETON, "webhooks"] {
        assert!(!lignes.contains(prive), "{prive}");
    }
    assert!(lignes.contains("9012345678") && lignes.contains("~\\\\AppData"));
    let dernieres = c.bon("get_log", json!({"lines": 2}));
    assert_eq!(dernieres["lines"].as_array().unwrap().len(), 2);
    for (outil, arguments) in appels(&s).into_iter().skip(ACTIONS) {
        let texte = c.bon(outil, arguments).to_string();
        assert!(!texte.contains(JETON), "{outil}");
        assert!(
            !texte.contains(&s.b.racine().display().to_string()),
            "{outil} : {texte}"
        );
    }
}

fn le_journal_dit_qui_a_fait_quoi() {
    let delais = Delais {
        reponse: Duration::from_millis(700),
        garde: Duration::ZERO,
    };
    let s = Scene::avec(Banc::installe(), Niveau::Regarder, delais, false);
    let mut c = Client::nouveau(&s.adresse, "Curieux");
    let id = s.b.id(5);
    let publier = json!({"content_id": id, "note": "Essai"});
    for _ in 0..50 {
        c.refus("publish", publier.clone());
    }
    s.a.regler(Niveau::Demander, vec![]).unwrap();
    let refusee = c.demander("publish", publier.clone());
    s.repondre(false);
    let expiree = c.demander("publish", publier.clone());
    c.fin(&expiree);
    let accordee = c.demander("publish", publier.clone());
    s.repondre(true);
    c.fin(&accordee);
    s.a.regler(Niveau::Autoriser, vec![s.b.id(11)]).unwrap();
    let directe = c.bon(
        "publish",
        json!({"content_id": s.b.id(11), "note": "Essai"}),
    );
    drop(c);
    jusqu_a("le départ", || s.a.etat().connectes.is_empty());
    let journal = fs::read_to_string(s.m.journal().chemin()).unwrap();
    let numero = |t: &str| t.trim_start_matches("task-").to_owned();
    let ligne = |suite: String| journal.matches(&suite).count();
    let action = |t: &str, issue: &str| {
        ligne(format!(
            "assistant: publish, content {id}, request {}: {issue}",
            numero(t)
        ))
    };
    assert_eq!(
        action("0", "not allowed by the settings"),
        1,
        "une seule fois par minute"
    );
    assert_eq!(
        (action(&refusee, "asked"), action(&refusee, "refused")),
        (1, 1)
    );
    assert_eq!(action(&expiree, "expired"), 1);
    assert_eq!(action(&accordee, "approved"), 1);
    assert_eq!(
        ligne(format!(
            "content {}, request {}: allowed by the settings",
            s.b.id(11),
            numero(directe["task_id"].as_str().unwrap())
        )),
        1
    );
    assert_eq!(
        (
            ligne("\"Curieux\" connected".into()),
            ligne("\"Curieux\" left".into())
        ),
        (1, 1)
    );
}
