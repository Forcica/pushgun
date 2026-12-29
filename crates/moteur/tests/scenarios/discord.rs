use crate::commun::*;
use coeur::types::{Destination, Etat, Phase, SalonVoulu};
use moteur::Moteur;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use steam::demo::{HUGO, LINA, OMAR};

tests! {
    discord_en_panne
    webhook_jamais_ecrit
    un_webhook_par_content
    webhook_des_contributeurs
    annonce_d_un_contributeur_gardee_si_discord_tombe
}

fn discord_en_panne() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    assert_eq!(m.tester_salon("1").unwrap_err().code, "discord_refus");
    m.enregistrer_salon(tout_annoncer(format!("{}?wait=true", discord.adresse())))
        .unwrap();
    m.tester_salon("1").unwrap();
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
    assert_eq!(m.tester_salon("1").unwrap_err().code, "discord_refus");
    m.fermer();
}

fn webhook_jamais_ecrit() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    assert_eq!(
        m.enregistrer_salon(tout_annoncer(
            "https://exemple.fr/api/webhooks/1/abc".into()
        ))
        .unwrap_err()
        .code,
        "discord_refus"
    );
    m.enregistrer_salon(tout_annoncer(discord.adresse()))
        .unwrap();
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

fn choisis(b: &Banc, url: Option<String>, numeros: &[u32], contributeurs: bool) -> SalonVoulu {
    SalonVoulu {
        id: None,
        nom: "Tenues".into(),
        url,
        contents: Some(numeros.iter().map(|n| b.id(*n)).collect()),
        contributeurs,
    }
}

fn textes(discord: &FauxDiscord) -> Vec<String> {
    let messages = discord.messages();
    messages.iter().map(ToString::to_string).collect()
}

fn calme(b: &Banc, m: &Arc<Moteur>) {
    b.patienter(m, || !m.travaille());
}

fn un_webhook_par_content() {
    let b = Banc::installe();
    let (discord, m) = (b.discord(), b.ouvrir());
    let adresse = |jeton: &str| Some(discord.adresse().replace(JETON, jeton));
    m.enregistrer_salon(tout_annoncer(adresse("general").unwrap()))
        .unwrap();
    m.enregistrer_salon(choisis(&b, adresse("tenues"), &[5, 8], false))
        .unwrap();
    let salons = m.lire_reglages().salons;
    assert_eq!(salons.len(), 2);
    assert_eq!(salons[0].contents, None);
    assert_eq!(salons[1].contents, Some(vec![b.id(5), b.id(8)]));
    let prevue = |numero| m.annonce_prevue(&b.id(numero)).unwrap().nom;
    assert_eq!([prevue(5), prevue(11)], ["Tenues", ""]);

    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    m.publier([5, 8, 11].map(|n| b.demande(n, "Note")).to_vec())
        .unwrap();
    b.attendre(&m);
    calme(&b, &m);
    let vers = discord.chemins();
    assert_eq!(vers.len(), 2, "{vers:?}");
    let vers = |jeton: &str| vers.iter().filter(|c| c.contains(jeton)).count();
    assert_eq!([vers("general"), vers("tenues")], [1, 1]);

    let repris = choisis(&b, adresse("autre"), &[8], false);
    m.enregistrer_salon(repris).unwrap();
    let salons = m.lire_reglages().salons;
    assert_eq!(salons[1].contents, Some(vec![b.id(5)]));
    m.retirer_salon(&salons[2].id).unwrap();
    m.retirer_salon(&salons[0].id).unwrap();
    assert_eq!(m.annonce_prevue(&b.id(11)), None);
    assert!(m.annonce_prevue(&b.id(5)).is_some());
    let sans_adresse = choisis(&b, None, &[11], false);
    let refus = m.enregistrer_salon(sans_adresse).unwrap_err();
    assert_eq!(refus.code, "discord_refus");
    m.fermer();
}

fn chez_un_contributeur(b: &Banc, discord: &FauxDiscord) -> (Banc, Arc<Moteur>) {
    let id = b.item_id(8);
    b.demo
        .atelier
        .modifier_item(id, |i| {
            i.proprietaire = LINA;
            i.contributeurs = vec![OMAR, HUGO];
        })
        .unwrap();
    let omar = b.pc_de(OMAR);
    omar.poster_vers(discord.prefixe());
    let o = omar.ouvrir();
    let dossier = omar.racine().join("Huit").display().to_string();
    o.telecharger_dans(&b.id(8), &dossier).unwrap();
    assert_eq!(omar.attendre(&o).pop().unwrap().phase, Phase::Fini);
    (omar, o)
}

fn changer_huit(b: &Banc, m: &Arc<Moteur>, nom: &str, note: &str) {
    let id = b.id(8);
    m.verifier(None).unwrap();
    calme(b, m);
    let content = lies(m).into_iter().find(|c| c.id == id).unwrap();
    if content.etat == Etat::ARecuperer {
        m.recuperer(vec![id.clone()]).unwrap();
        assert_eq!(b.attendre(m).pop().unwrap().phase, Phase::Fini);
    }
    let fichier = format!("models/anims/{nom}.mdl");
    let dossier = m.dossier(&id).unwrap();
    fs::create_dir_all(dossier.join("models/anims")).unwrap();
    fs::write(dossier.join(Path::new(&fichier)), nom).unwrap();
    m.verifier(None).unwrap();
    m.publier(vec![b.demande(8, note)]).unwrap();
    let tache = b.attendre(m).pop().unwrap();
    assert_eq!((tache.phase, tache.erreur), (Phase::Fini, None), "{note}");
    calme(b, m);
}

fn webhook_des_contributeurs() {
    let b = Banc::installe();
    let discord = b.discord();
    let (_omar, o) = chez_un_contributeur(&b, &discord);
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.enregistrer_salon(choisis(&b, Some(discord.adresse()), &[8], true))
        .unwrap();

    changer_huit(&b, &o, "omar_1", "Omar, un");
    assert_eq!(textes(&discord).len(), 0, "il n'a pas encore le webhook");
    assert_eq!(o.annonce_prevue(&b.id(8)), None);

    for _ in 0..2 {
        m.verifier(None).unwrap();
        calme(&b, &m);
    }
    let recus = textes(&discord);
    assert_eq!(recus.len(), 1, "annoncé une fois, chez la propriétaire");
    assert!(recus[0].contains("Omar, un") && recus[0].contains("Publié par Omar"));

    changer_huit(&b, &m, "lina_1", "Lina, un");
    assert_eq!(textes(&discord).len(), 2);
    let en_ligne = b.fiche_en_ligne(8).unwrap();
    let texte = en_ligne.ecrire();
    assert!(!texte.contains(JETON) && !texte.contains("webhooks"));
    assert!(texte.len() < 5_000);
    assert_eq!(en_ligne.partage.unwrap().personnes.len(), 1);

    o.verifier(None).unwrap();
    assert_eq!(
        o.annonce_prevue(&b.id(8)),
        Some(Destination {
            nom: String::new(),
            de: Some("Lina".into())
        })
    );
    changer_huit(&b, &o, "omar_2", "Omar, deux");
    let recus = textes(&discord);
    assert_eq!(recus.len(), 3, "il annonce tout seul");
    assert!(recus[2].contains("Omar, deux") && recus[2].contains("Publié par Omar"));
    m.verifier(None).unwrap();
    calme(&b, &m);
    assert_eq!(textes(&discord).len(), 3, "pas deux fois");

    let salon = m.lire_reglages().salons.pop().unwrap();
    let neuve = discord.adresse().replace(JETON, "autre-jeton");
    m.enregistrer_salon(SalonVoulu {
        id: Some(salon.id.clone()),
        ..choisis(&b, Some(neuve), &[8], true)
    })
    .unwrap();
    changer_huit(&b, &m, "lina_2", "Lina, deux");
    o.verifier(None).unwrap();
    assert_eq!(o.annonce_prevue(&b.id(8)), None, "nouvelle adresse");
    changer_huit(&b, &o, "omar_3", "Omar, trois");
    changer_huit(&b, &m, "lina_3", "Lina, trois");
    o.verifier(None).unwrap();
    assert!(o.annonce_prevue(&b.id(8)).is_some(), "reconnu de nouveau");

    m.enregistrer_salon(SalonVoulu {
        id: Some(salon.id),
        ..choisis(&b, None, &[8], false)
    })
    .unwrap();
    changer_huit(&b, &m, "lina_4", "Lina, quatre");
    o.verifier(None).unwrap();
    assert_eq!(o.annonce_prevue(&b.id(8)), None, "le partage est arrêté");
    m.fermer();
    o.fermer();
}

fn annonce_d_un_contributeur_gardee_si_discord_tombe() {
    let b = Banc::installe();
    let discord = b.discord();
    let (_omar, o) = chez_un_contributeur(&b, &discord);
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.enregistrer_salon(choisis(&b, Some(discord.adresse()), &[8], true))
        .unwrap();
    changer_huit(&b, &o, "omar_1", "Omar, un");
    discord.repondre(&[500, 500, 500]);
    m.verifier(None).unwrap();
    calme(&b, &m);
    let avant = textes(&discord).len();
    m.verifier(None).unwrap();
    calme(&b, &m);
    assert_eq!(textes(&discord).len(), avant + 1, "elle repart une fois");
    m.fermer();
    o.fermer();
}
