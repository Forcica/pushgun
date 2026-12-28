use crate::commun::*;
use coeur::types::{Etat, Phase};

tests! {
    discord_en_panne
    webhook_jamais_ecrit
}

fn discord_en_panne() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    assert_eq!(m.tester_discord().unwrap_err().code, "discord_refus");
    m.regler_discord(Some(format!("{}?wait=true", discord.adresse())))
        .unwrap();
    m.tester_discord().unwrap();
    assert!(discord
        .messages()
        .pop()
        .unwrap()
        .to_string()
        .contains("### Essai"));

    m.verifier(None).unwrap();
    discord.repondre(&[400, 204]);
    m.publier(vec![b.demande(5, "Texte simple")]).unwrap();
    let tache = b.attendre(&m).pop().unwrap();
    assert_eq!((tache.phase, &tache.erreur), (Phase::Fini, &None));
    let messages = discord.messages();
    let dernier = messages.last().unwrap();
    assert!(dernier["content"]
        .as_str()
        .unwrap()
        .contains("Texte simple"));
    assert!(dernier.get("components").is_none());

    let avant = discord.messages().len();
    discord.repondre(&[500, 429, 503]);
    m.publier(vec![b.demande(11, "Panne")]).unwrap();
    let tache = b.attendre(&m).pop().unwrap();
    assert_eq!(tache.phase, Phase::Fini);
    assert_eq!(tache.erreur.as_ref().unwrap().code, "discord_echec");
    assert_eq!(discord.messages().len(), avant + 3);
    assert_eq!(b.content(&m, 11).etat, Etat::AJour);

    discord.repondre(&[500, 500, 500]);
    assert_eq!(
        m.renvoyer_annonce(tache.cle).unwrap_err().code,
        "discord_echec"
    );
    m.renvoyer_annonce(tache.cle).unwrap();
    assert!(discord
        .messages()
        .last()
        .unwrap()
        .to_string()
        .contains("Panne"));
    let taches = m.lister_taches();
    assert_eq!(taches.last().unwrap().erreur, None);
    let envoyes = discord.messages().len();
    m.renvoyer_annonce(tache.cle).unwrap();
    assert_eq!(
        discord.messages().len(),
        envoyes,
        "une annonce partie ne repart pas"
    );

    discord.repondre(&[404]);
    assert_eq!(m.tester_discord().unwrap_err().code, "discord_refus");
    m.fermer();
}

fn webhook_jamais_ecrit() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    assert_eq!(
        m.regler_discord(Some("https://exemple.fr/api/webhooks/1/abc".into()))
            .unwrap_err()
            .code,
        "discord_refus"
    );
    m.regler_discord(Some(discord.adresse())).unwrap();
    m.verifier(None).unwrap();
    discord.repondre(&[500, 500, 500]);
    m.publier(vec![b.demande(5, "Secret")]).unwrap();
    b.attendre(&m);
    let reglages = serde_json::to_string(&m.lire_reglages()).unwrap();
    assert!(!reglages.contains(JETON));
    m.fermer();
    for (chemin, octets) in photo_brute(&b.donnees()) {
        let trouve = octets.windows(JETON.len()).any(|f| f == JETON.as_bytes());
        assert!(!trouve, "le secret est dans {chemin}");
    }
}
