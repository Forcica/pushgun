use super::outils::verifier;
use crate::commun::*;
use coeur::types::Phase;
use std::time::{Duration, Instant};

tests! {
    discord_muet
    note_piegee_sur_discord
}

fn discord_muet() {
    let b = Banc::installe();
    let ecoute = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let prefixe = format!("http://{}/", ecoute.local_addr().unwrap());
    b.poster_vers(&prefixe);
    std::thread::spawn(move || {
        let clients: Vec<_> = ecoute.incoming().collect();
        drop(clients);
    });
    let m = b.ouvrir();
    m.enregistrer_salon(tout_annoncer(format!("{prefixe}api/webhooks/1/{JETON}")))
        .unwrap();
    verifier(&b, &m, 5);
    m.publier(vec![b.demande(5, "Muet")]).unwrap();
    let debut = Instant::now();
    while m.travaille() {
        assert!(
            debut.elapsed() < Duration::from_secs(90),
            "bloqué par Discord"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let tache = b.attendre(&m).pop().unwrap();
    println!(
        "  {:?} {:?} en {:?}",
        tache.phase,
        tache.erreur.as_ref().map(|e| &e.code),
        debut.elapsed()
    );
    assert_eq!(tache.phase, Phase::Fini);
    assert_eq!(tache.erreur.unwrap().code, "discord_echec");
    m.fermer();
    for (chemin, octets) in photo_brute(&b.donnees()) {
        let trouve = octets.windows(JETON.len()).any(|f| f == JETON.as_bytes());
        assert!(!trouve, "le secret est dans {chemin}");
    }
}

fn note_piegee_sur_discord() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    m.enregistrer_salon(tout_annoncer(discord.adresse()))
        .unwrap();
    m.verifier(None).unwrap();
    let longue = format!(
        "@everyone <@&123> [clic](https://pirate.fr) \u{202e}{}",
        "é".repeat(9_000)
    );
    discord.repondre(&[400]);
    m.publier(vec![b.demande(5, &longue)]).unwrap();
    let tache = b.attendre(&m).pop().unwrap();
    assert_eq!((tache.phase, &tache.erreur), (Phase::Fini, &None));
    let messages = discord.messages();
    assert_eq!(messages.len(), 2);
    for message in &messages {
        assert_eq!(
            message["allowed_mentions"],
            serde_json::json!({ "parse": [] })
        );
    }
    let blocs = messages[0]["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();
    let simple = messages[1]["content"].as_str().unwrap();
    println!(
        "  {} et {} caractères",
        blocs.chars().count(),
        simple.chars().count()
    );
    assert!(blocs.chars().count() <= 4_000 && simple.chars().count() <= 2_000);
    m.fermer();
}
