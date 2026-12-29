use super::comparer::titre;
use super::creer::{boss, boss_en_ligne, chemin_du_boss, dossier_du_boss, BOSS};
use crate::commun::*;
use coeur::types::{Choix, Etat, Garder, Phase};
use std::fs;
use std::time::{Duration, Instant};
use steam::demo::OMAR;
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    publier_trois_contents
    un_echec_n_arrete_pas_les_autres
    fichier_decoche
    suppressions_laissees_en_ligne
    fichiers_exclus
    liste_d_exclusion_illisible
    fermer_apres_le_dernier_mot
    steam_se_ferme_pendant_un_envoi
    steam_absent_met_en_pause
    reponse_perdue
    retirer_de_la_file
    un_content_occupe_le_dit
    la_mise_a_jour_attend_son_tour
}

fn publier_trois_contents() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    m.enregistrer_salon(tout_annoncer(discord.adresse()))
        .unwrap();
    assert!(m.lire_reglages().discord_configure);
    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    let titres_avant: Vec<_> = [5, 8, 11].map(|n| b.item(n).titre).to_vec();
    let etiquettes = b.item(5).etiquettes;
    let versions = [5, 8, 11].map(|n| b.version(n));

    m.publier([5, 8, 11].map(|n| b.demande(n, "Nouveau Noé")).to_vec())
        .unwrap();
    let taches = b.attendre(&m);
    assert!(taches.iter().all(|t| t.phase == Phase::Fini), "{taches:#?}");
    for (rang, n) in [5u32, 8, 11].into_iter().enumerate() {
        let content = b.content(&m, n);
        assert_eq!(b.version(n), versions[rang] + 1);
        assert_eq!(content.version_en_ligne, Some(versions[rang] + 1));
        assert_eq!(content.base_version, content.version_en_ligne);
        assert_eq!(content.auteur.as_deref(), Some("Lina"));
        assert_eq!(content.etat, Etat::AJour, "Content {n} : {content:?}");
        assert_eq!(b.item(n).titre, titres_avant[rang]);
        let fiche = b.fiche_en_ligne(n).unwrap();
        assert_eq!(
            fiche.empreinte,
            coeur::version::empreinte(b.gma_en_ligne(n).fichiers())
        );
        assert_eq!(fiche.historique[0].note, "Nouveau Noé");
    }
    assert_eq!(
        b.item(5).etiquettes,
        etiquettes,
        "un envoi ne touche pas à la page"
    );
    let gma = b.gma_en_ligne(11);
    assert!(gma.fichiers().iter().all(|f| !f.chemin.ends_with(".docx")));
    let mien = b.fichiers(5);
    let en_plus: Vec<String> = b.chemins_en_ligne(5).difference(&mien).cloned().collect();
    assert_eq!(
        en_plus,
        ["resource/fonts/05_compteur_03.ttf"],
        "effacé du dossier, laissé en ligne tant que personne ne coche sa suppression"
    );

    let messages = discord.messages();
    assert_eq!(messages.len(), 1, "un seul message par lot");
    let texte = messages[0]["components"][0]["components"][0]["content"]
        .as_str()
        .unwrap();
    assert!(
        texte.starts_with("### 3 Contents en ligne\nNouveau Noé\n[Compteur]"),
        "{texte}"
    );
    assert!(texte.ends_with("-# Publié par Lina."));
    assert_eq!(
        messages[0]["allowed_mentions"]["parse"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(b.sortie.lots(), ["3 Contents sont en ligne."]);
    assert_eq!(b.travaux_en_reste(), 0, "dossiers de travail nettoyés");
    m.fermer();

    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    m.fermer();
}

fn un_echec_n_arrete_pas_les_autres() {
    let b = Banc::installe();
    let discord = b.discord();
    let m = b.ouvrir();
    m.enregistrer_salon(tout_annoncer(discord.adresse()))
        .unwrap();
    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Resultat(15)).au_passage(2));
    m.publier([5, 8, 11].map(|n| b.demande(n, "Note")).to_vec())
        .unwrap();
    let taches = b.attendre(&m);
    let phases: Vec<Phase> = taches.iter().map(|t| t.phase).collect();
    assert_eq!(phases, [Phase::Fini, Phase::Echec, Phase::Fini]);
    let erreur = taches[1].erreur.clone().unwrap();
    assert_eq!(erreur.code, "steam_acces");
    assert_eq!(erreur.valeurs["nom"], "Animations".into());
    let huit = b.content(&m, 8);
    assert!(huit.peut_publier && huit.etat == Etat::APublier);
    let messages = discord.messages();
    assert_eq!(messages.len(), 1);
    assert!(messages[0].to_string().contains("### 2 Contents en ligne"));
    let lots = b.sortie.lots();
    assert!(lots[0].contains("2 Contents sont en ligne."), "{lots:?}");
    assert!(
        lots[0].contains(
            "«\u{a0}Animations\u{a0}»\u{a0}: la nouvelle version n'est pas partie. Steam refuse"
        ),
        "{lots:?}"
    );
    m.fermer();
    let m = b.ouvrir();
    assert!(b.content(&m, 8).peut_publier, "Réessayer reste possible");
    m.fermer();
}

fn reponse_perdue() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let avant = b.version(5);
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 1, Effet::ReponsePerdue));
    m.publier(vec![b.demande(5, "Perdue")]).unwrap();
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Fini, "{taches:#?}");
    assert_eq!(b.version(5), avant + 1);
    assert_eq!(
        b.nombre_de_versions(5),
        avant as usize + 1,
        "pas de second envoi"
    );
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    m.fermer();
}

fn retirer_de_la_file() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    m.publier([5, 8, 11].map(|n| b.demande(n, "Lot")).to_vec())
        .unwrap();
    b.jusqu_a(&m, |t| t[0].phase == Phase::Steam && t[2].prete);
    let cles: Vec<u64> = m.lister_taches().iter().map(|t| t.cle).collect();
    assert!(
        !m.lister_taches()[0].annulable,
        "un envoi commencé ne s'arrête pas"
    );
    m.annuler_tache(cles[0]);
    m.annuler_tache(cles[2]);
    let phases: Vec<Phase> = b.attendre(&m).iter().map(|t| t.phase).collect();
    assert_eq!(phases, [Phase::Fini, Phase::Fini, Phase::Annule]);
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

fn steam_se_ferme_pendant_un_envoi() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let avant = b.version(5);
    let retour = Effet::FermerSteam(Some(Duration::from_millis(400)));
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 5, retour));
    m.publier([5, 11].map(|n| b.demande(n, "Coupure")).to_vec())
        .unwrap();
    let taches = b.attendre(&m);
    assert!(taches.iter().all(|t| t.phase == Phase::Fini), "{taches:#?}");
    assert_eq!(b.version(5), avant + 1, "une seule version de plus");
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

fn steam_absent_met_en_pause() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let ferme = Effet::FermerSteam(Some(Duration::from_millis(1_500)));
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Lire, 1, ferme));
    m.publier(vec![b.demande(5, "Pause")]).unwrap();
    b.jusqu_a(&m, |t| t[0].phase == Phase::Attente && t[0].cle > 0);
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Fini, "{taches:#?}");
    let vus = b.sortie.steam();
    assert!(
        vus.iter().any(|connecte| !connecte),
        "la fenêtre a su que Steam manquait"
    );
    m.fermer();
}

fn fermer_apres_le_dernier_mot() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let (arrete, repartir) = b.sortie.arreter_au_lot();
    m.recuperer(vec![b.id(9)]).unwrap();
    arrete.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(m.lister_taches()[0].phase, Phase::Fini);
    assert!(m.travaille());
    repartir.send(()).unwrap();
    b.attendre(&m);
    assert_eq!(b.sortie.lots(), ["1 Content est téléchargé."]);
    m.fermer();
}

fn un_content_occupe_le_dit() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.recuperer(vec![b.id(9)]).unwrap();
    b.jusqu_a(&m, |t| t[0].phase == Phase::Telechargement);
    let refus = m.publier(vec![b.demande(9, "Trop tôt")]).unwrap_err();
    assert_eq!(refus.code, "deja_en_cours");
    m.recuperer(vec![b.id(9)]).unwrap();
    assert_eq!(b.attendre_tout(&m).len(), 1);

    m.publier(vec![b.demande(5, "Longue")]).unwrap();
    b.jusqu_a(&m, |t| t.iter().any(|t| t.phase == Phase::Steam));
    let refus = m.recuperer(vec![b.id(5)]).unwrap_err();
    assert_eq!(refus.code, "deja_en_cours");
    m.publier(vec![b.demande(5, "Longue")]).unwrap();
    let taches = b.attendre_tout(&m);
    assert_eq!(taches.len(), 2, "{taches:#?}");
    assert!(taches.iter().all(|t| t.phase == Phase::Fini), "{taches:#?}");
    m.fermer();
}

fn la_mise_a_jour_attend_son_tour() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        delai_lecture: Duration::from_millis(400),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let refus = |quand: &str| {
        let rendu = m.se_retirer().map_err(|e| e.code);
        assert_eq!(rendu, Err("maj_travail".to_owned()), "{quand}");
    };
    m.recuperer(vec![b.id(9)]).unwrap();
    refus("téléchargement qui attend");
    b.jusqu_a(&m, |t| t[0].phase == Phase::Telechargement);
    refus("téléchargement en route");
    b.attendre_tout(&m);

    m.publier(vec![b.demande(5, "Longue")]).unwrap();
    refus("publication qui attend");
    b.jusqu_a(&m, |t| t.iter().any(|t| t.phase == Phase::Steam));
    refus("publication en route");
    b.attendre_tout(&m);

    let fiche = {
        let (m, id) = (m.clone(), b.id(5));
        std::thread::spawn(move || m.modifier_fiche(&id, titre("Autre nom")))
    };
    std::thread::sleep(Duration::from_millis(200));
    refus("fiche en route");
    fiche.join().unwrap().unwrap();

    b.ecrire(5, "lua/neuf.lua", b"-- neuf");
    m.verifier(Some(vec![b.id(5)])).unwrap();
    let debut = Instant::now();
    while m.se_retirer().is_err() {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(50));
    }
    let (versions, avant) = (b.nombre_de_versions(5), b.photo(9));
    let codes = [
        m.publier(vec![b.demande(5, "Trop tard")]).unwrap_err().code,
        m.recuperer(vec![b.id(9)]).unwrap_err().code,
        m.modifier_fiche(&b.id(5), titre("Trop tard"))
            .unwrap_err()
            .code,
        m.remettre_doublons(&b.id(5)).unwrap_err().code,
    ];
    assert!(codes.iter().all(|c| c == "maj_en_cours"), "{codes:?}");
    assert_eq!((b.nombre_de_versions(5), b.photo(9)), (versions, avant));
    m.revenir();
    m.publier(vec![b.demande(5, "Enfin")]).unwrap();
    b.attendre_tout(&m);
    assert_eq!(b.nombre_de_versions(5), versions + 1);
    m.fermer();
}

// ─── Fichiers laissés de côté ────────────────────────────────────────────────────────────────────

fn fichier_decoche() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let id = b.id(5);
    let changements = m.changements(&id).unwrap();
    let modifie = changements
        .dossier
        .iter()
        .find(|c| c.genre == coeur::types::Genre::Modifie)
        .unwrap()
        .chemin
        .clone();
    let avant = b.gma_en_ligne(5).trouver(&modifie).cloned().unwrap();
    m.cocher(&id, std::slice::from_ref(&modifie), false)
        .unwrap();
    assert_eq!(b.content(&m, 5).decoches, 1);
    m.publier(vec![b.demande(5, "Sans lui")]).unwrap();
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Fini, "{taches:?}");
    assert!(
        b.sortie
            .phases(taches[0].cle)
            .contains(&Phase::Telechargement),
        "la version en ligne est téléchargée d'abord"
    );
    let apres = b.gma_en_ligne(5);
    assert_eq!(
        apres.trouver(&modifie),
        Some(&avant),
        "l'ancien contenu reste en ligne"
    );
    let content = b.content(&m, 5);
    assert_eq!((content.etat, content.decoches), (Etat::AJour, 2));

    b.ecrire(5, "materials/05_compteur/encore.png", b"png");
    m.publier(vec![b.demande(5, "Encore sans lui")]).unwrap();
    let tache = b.attendre(&m).pop().unwrap();
    assert_eq!(tache.phase, Phase::Fini, "{tache:?}");
    assert!(!b.sortie.phases(tache.cle).contains(&Phase::Telechargement));
    assert_eq!(b.gma_en_ligne(5).trouver(&modifie), Some(&avant));
    m.fermer();
}

fn suppressions_laissees_en_ligne() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let chemin = b.fichiers(1).first().cloned().unwrap();
    fs::remove_file(b.dossier(1).join(&chemin)).unwrap();
    b.ecrire(1, "particles/neuf.pcf", b"neuf");
    m.verifier(Some(vec![b.id(1)])).unwrap();
    assert_eq!(b.content(&m, 1).a_publier, 2);
    m.publier(vec![b.demande(1, "")]).unwrap();
    assert_eq!(b.attendre(&m)[0].phase, Phase::Fini);
    let gma = b.gma_en_ligne(1);
    assert!(gma.trouver(&chemin).is_some() && gma.trouver("particles/neuf.pcf").is_some());
    let content = b.content(&m, 1);
    assert_eq!((content.etat, content.a_publier), (Etat::AJour, 0));
    m.fermer();
}

fn fichiers_exclus() {
    const SECRET: &[u8] = b"brouillon a ne pas montrer";
    let b = Banc::installe();
    let m = b.ouvrir();
    let id = b.id(1);
    let mut miens = b.fichiers(1).into_iter().filter(|c| c.ends_with(".vmt"));
    let [exclu, autre, leur] = [(); 3].map(|()| miens.next().unwrap());
    let en_ligne = |chemin: &str| b.gma_en_ligne(1).lire(chemin, 9_999).unwrap();
    let publie = en_ligne(&exclu).unwrap();

    let fiche =
        serde_json::json!({ "title": "x", "ignore": [exclu.to_uppercase(), "*brouillon*"] });
    b.ecrire(1, "addon.json", fiche.to_string().as_bytes());
    b.ecrire(1, &exclu, SECRET);
    b.ecrire(1, "materials/brouillons/a.vmt", SECRET);
    m.verifier(None).unwrap();
    let changements = m.changements(&id).unwrap();
    let vus: Vec<_> = changements
        .dossier
        .iter()
        .map(|c| (c.chemin.as_str(), c.genre, c.coche, c.exclu))
        .collect();
    assert_eq!(
        vus,
        [(exclu.as_str(), coeur::types::Genre::Supprime, false, true)],
        "en ligne et exclu : une suppression décochée"
    );
    m.verifier(Some(vec![b.id(5)])).unwrap();
    let cinq = m.changements(&b.id(5)).unwrap().dossier;
    let effaces = cinq
        .iter()
        .filter(|c| c.genre == coeur::types::Genre::Supprime);
    assert_eq!(effaces.map(|c| c.exclu).collect::<Vec<_>>(), [false]);
    m.publier(vec![b.demande(1, "Rien de coché")]).unwrap();
    let refus = b.attendre(&m)[0].erreur.clone().unwrap();
    assert_eq!(refus.code, "rien_a_publier");

    b.ecrire(1, &autre, b"change");
    m.publier(vec![b.demande(1, "Un autre fichier")]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert_eq!(en_ligne(&autre).unwrap(), b"change");
    assert_eq!(en_ligne(&exclu).unwrap(), publie, "la version d'avant");
    let gma = fs::read(b.chemin_gma_en_ligne(1)).unwrap();
    assert!(!gma.windows(SECRET.len()).any(|o| o == SECRET));
    assert!(!b.chemins_en_ligne(1).contains("addon.json"));
    assert_eq!(b.content(&m, 1).etat, Etat::AJour);

    let neufs = [&exclu, &leur].map(|c| (c.clone(), b"du collegue".to_vec()));
    b.publier_avec(OMAR, "Omar", 1, &neufs);
    m.verifier(None).unwrap();
    m.comparer(vec![id.clone()]).unwrap();
    b.attendre_tout(&m);
    let content = b.content(&m, 1);
    assert_eq!(
        (content.etat, content.a_recuperer, content.conflits),
        (Etat::ARecuperer, Some(1), Some(0))
    );
    m.recuperer(vec![id.clone()]).unwrap();
    assert_eq!(b.attendre_tout(&m).pop().unwrap().phase, Phase::Fini);
    let lire = |chemin: &str| fs::read(b.dossier(1).join(chemin)).unwrap();
    assert_eq!(lire(&leur), b"du collegue");
    assert_eq!(lire(&exclu), SECRET, "jamais remplacé");
    assert_eq!(b.content(&m, 1).etat, Etat::AJour);
    let reprendre = vec![Choix {
        chemin: exclu.clone(),
        garder: Garder::Leur,
    }];
    let refus = m.resoudre(&id, reprendre).unwrap_err();
    assert_eq!(refus.code, "fichier_exclu");

    m.cocher(&id, std::slice::from_ref(&exclu), true).unwrap();
    m.publier(vec![b.demande(1, "Retiré")]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert!(!b.chemins_en_ligne(1).contains(&exclu));
    assert_eq!(lire(&exclu), SECRET);
    assert_eq!(b.content(&m, 1).etat, Etat::AJour);

    dossier_du_boss(&b);
    let boss_exclu = b.racine().join(BOSS).join("addon.json");
    fs::write(
        boss_exclu,
        r#"{"ignore":["*_1?.mdl","models/boss/boss_3.mdl"]}"#,
    )
    .unwrap();
    let avant = b.demo.atelier.numeros();
    m.creer_content(boss(&chemin_du_boss(&b))).unwrap();
    b.attendre(&m);
    let neuf: u64 = boss_en_ligne(&b, &m, &avant).parse().unwrap();
    let gma = coeur::gma::Gma::ouvrir(&b.demo.atelier.gma_en_ligne(neuf, 0).unwrap()).unwrap();
    assert_eq!(gma.fichiers().len(), 9);
    assert!(gma.trouver("models/boss/boss_3.mdl").is_none());
    m.fermer();
}

fn liste_d_exclusion_illisible() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 5).etat, Etat::APublier);
    let versions = b.nombre_de_versions(5);
    b.ecrire(5, "addon.json", br#"{"ignore":["*.vmt",]}"#);
    m.publier(vec![b.demande(5, "Note")]).unwrap();
    let tache = b.attendre(&m).remove(0);
    assert_eq!(tache.phase, Phase::Echec);
    assert_eq!(tache.erreur.unwrap().code, "addon_json_illisible");
    let content = b.content(&m, 5);
    assert_eq!(content.etat, Etat::Erreur);
    assert_eq!(content.erreur.unwrap().code, "addon_json_illisible");
    assert_eq!(b.nombre_de_versions(5), versions, "rien n'est parti");

    b.ecrire(5, "addon.json", br#"{"ignore":["*.aucun"]}"#);
    m.publier(vec![b.demande(5, "Note")]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    m.fermer();
}
