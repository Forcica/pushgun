use crate::commun::*;
use coeur::types::{Choix, Etat, Garder, Phase, Sens};
use std::fs;
use steam::demo::{HUGO, LINA, OMAR};
use steam::simule::{Effet, Operation, Panne, PublicationSimulee, Reglages as Simulation};

tests! {
    conflit_puis_choix
    publie_par_un_autre_avant_l_envoi
    publie_par_un_autre_pendant_l_envoi
    deux_envois_au_meme_moment
    version_d_un_autre_outil
    invitation_acceptee_apres_un_refus
}

fn invitation_acceptee_apres_un_refus() {
    let b = Banc::installe();
    let chez_hugo = |contributeurs: &[u64]| {
        let contributeurs = contributeurs.to_vec();
        b.demo
            .atelier
            .modifier_item(b.item_id(8), |i| {
                i.proprietaire = HUGO;
                i.contributeurs = contributeurs;
            })
            .unwrap();
    };
    chez_hugo(&[]);
    let m = b.ouvrir();
    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    m.publier(vec![b.demande(8, "Trop tôt")]).unwrap();
    let refus = b.attendre(&m).pop().unwrap().erreur.unwrap();
    assert_eq!(refus.code, "steam_acces");
    assert!(!b.content(&m, 8).peut_publier);

    chez_hugo(&[LINA]);
    m.verifier(None).unwrap();
    assert!(b.content(&m, 8).peut_publier);
    m.publier(vec![b.demande(8, "Invitation acceptée")])
        .unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    m.fermer();
}

fn conflit_puis_choix() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let id = b.id(6);
    let avant = b.photo(6);
    m.recuperer(vec![id.clone()]).unwrap();
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Bloque);
    assert_eq!(b.photo(6), avant, "rien n'a changé dans le dossier");
    let content = b.content(&m, 6);
    assert_eq!(content.etat, Etat::Conflit);
    let conflits = content.conflits.unwrap();
    assert!(conflits > 0);
    assert!(b.sortie.lots()[0].contains("Tissus\u{a0}»\u{a0}: choisis"));

    let changements = m.changements(&id).unwrap();
    let en_conflit: Vec<String> = changements
        .workshop
        .unwrap()
        .into_iter()
        .filter(|c| c.conflit)
        .map(|c| c.chemin)
        .collect();
    let sans = m.resoudre(&id, Vec::new()).unwrap_err();
    assert_eq!(sans.code, "conflit");
    let choix: Vec<Choix> = en_conflit
        .iter()
        .map(|chemin| Choix {
            chemin: chemin.clone(),
            garder: Garder::Mien,
        })
        .collect();
    m.resoudre(&id, choix).unwrap();
    let content = b.content(&m, 6);
    assert_eq!(content.etat, Etat::APublier, "{content:?}");
    for chemin in &en_conflit {
        assert_eq!(b.photo(6)[chemin], avant[chemin], "le mien est resté");
    }
    let derniere = m.lister_taches().pop().unwrap();
    assert_eq!(
        (derniere.phase, derniere.sens),
        (Phase::Fini, Sens::Recuperer)
    );

    m.publier(vec![b.demande(6, "Après choix")]).unwrap();
    assert_eq!(b.attendre(&m).last().unwrap().phase, Phase::Fini);
    m.fermer();
}

fn publie_par_un_autre_avant_l_envoi() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    b.publier_comme(OMAR, "Omar", 5);
    m.publier(vec![b.demande(5, "Trop tard")]).unwrap();
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Bloque);
    let erreur = taches[0].erreur.clone().unwrap();
    assert_eq!(erreur.code, "plus_recent_auteur");
    assert_eq!(erreur.valeurs["auteur"], "Omar".into());
    assert_eq!(erreur.valeurs["version"], b.version(5).into());
    assert_eq!(
        b.fiche_en_ligne(5).unwrap().auteur,
        "Omar",
        "rien n'est parti"
    );
    let content = b.content(&m, 5);
    assert_eq!(content.etat, Etat::RecupererPuisPublier);
    m.fermer();

    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.publier([5, 11].map(|n| b.demande(n, "Lot")).to_vec())
        .unwrap();
    b.jusqu_a(&m, |t| t.iter().any(|t| t.prete && t.id == b.id(11)));
    b.publier_comme(HUGO, "Hugo", 11);
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Fini, "{taches:#?}");
    assert_eq!(taches[1].phase, Phase::Bloque, "{taches:#?}");
    let erreur = taches[1].erreur.as_ref().unwrap();
    assert_eq!(erreur.code, "plus_recent_auteur");
    assert_eq!(erreur.valeurs["auteur"], "Hugo".into());
    assert_eq!(b.fiche_en_ligne(11).unwrap().auteur, "Hugo");
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

fn publie_par_un_autre_pendant_l_envoi() {
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let autre = PublicationSimulee {
        par: OMAR,
        id: b.item_id(5),
        gma: fs::read(b.chemin_gma_en_ligne(5)).unwrap(),
        note: "En même temps".into(),
        metadonnees: b.fiche_suivante(5, "Omar", OMAR),
    };
    m.atelier().programmer(Panne::nouvelle(
        Operation::Publier,
        6,
        Effet::AutrePublie(autre),
    ));
    m.publier(vec![b.demande(5, "La mienne")]).unwrap();
    let taches = b.attendre(&m);
    assert_eq!(taches[0].phase, Phase::Fini, "{taches:#?}");
    let erreur = taches[0].erreur.clone().expect("l'utilisateur est prévenu");
    assert_eq!(erreur.code, "envoi_recouvrant_auteur");
    assert_eq!(erreur.valeurs["auteur"], "Omar".into());
    m.fermer();
}

fn deux_envois_au_meme_moment() {
    for encore in [false, true] {
        let b = Banc::installe();
        let m = b.ouvrir();
        m.verifier(None).unwrap();
        let id = b.id(1);
        let commun = b.fichiers(1).into_iter().next().unwrap();
        b.ecrire(1, "lua/autorun/de_lina.lua", b"-- lina");
        b.ecrire(1, &commun, b"change par lina");
        let sienne = b.preparer_comme(OMAR, "Omar", 1);
        m.publier(vec![b.demande(1, "La mienne")]).unwrap();
        assert_eq!(b.attendre(&m)[0].phase, Phase::Fini);
        assert_eq!(b.content(&m, 1).etat, Etat::AJour);
        let (mien, version) = (b.photo(1), b.version(1));
        b.publier_octets(OMAR, 1, sienne.0, &sienne.1);
        if encore {
            b.publier_avec(OMAR, "Omar", 1, &[("lua/b.lua".into(), b"b".to_vec())]);
        }
        assert_eq!(b.version(1), version + u32::from(encore), "le même numéro");

        m.verifier(None).unwrap();
        m.recuperer(vec![id.clone()]).unwrap();
        let tache = b.attendre_tout(&m).pop().unwrap();
        assert_eq!(tache.phase, Phase::Bloque, "{tache:#?}");
        assert_eq!(b.photo(1), mien, "rien ne part du dossier sans choix");
        assert_eq!(b.content(&m, 1).etat, Etat::ATrancher);
        let historique = m.historique(&id).unwrap();
        assert!(historique.iter().all(|v| !v.base), "{historique:#?}");

        let changements = m.changements(&id).unwrap();
        let choix = |c: &coeur::types::Changement| Choix {
            garder: if mien.contains_key(&c.chemin) {
                Garder::Mien
            } else {
                Garder::Leur
            },
            chemin: c.chemin.clone(),
        };
        m.resoudre(&id, changements.dossier.iter().map(choix).collect())
            .unwrap();
        m.publier(vec![b.demande(1, "Les deux")]).unwrap();
        assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
        let en_ligne = b.gma_en_ligne(1);
        let lire = |chemin: &str| en_ligne.lire(chemin, 99).unwrap();
        assert_eq!(lire("lua/autorun/de_lina.lua").unwrap(), b"-- lina");
        assert_eq!(lire(&commun).unwrap(), b"change par lina");
        assert_eq!(lire("lua/autorun/de_omar.lua").unwrap(), b"-- neuf");
        assert_eq!(en_ligne.trouver("lua/b.lua").is_some(), encore);
        assert_eq!(b.content(&m, 1).etat, Etat::AJour);
        m.fermer();
    }
}

fn version_d_un_autre_outil() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let fiche = b.item(8).versions.last().unwrap().metadonnees.clone();
    b.publier_brut(
        OMAR,
        8,
        &[("models/anims/autre.mdl", b"IDST autre")],
        &fiche,
        50 * 3_600,
    );
    m.verifier(None).unwrap();
    let content = b.content(&m, 8);
    assert_eq!(content.etat, Etat::ARecuperer);
    assert!(content.hors_outil && content.auteur.is_none());
    m.comparer(vec![b.id(8)]).unwrap();
    b.attendre_tout(&m);
    let content = b.content(&m, 8);
    assert_eq!(content.etat, Etat::ATrancher);
    assert_eq!(
        content.version_en_ligne,
        Some(b.version(8) + 1),
        "numérotée à la suite"
    );
    let fiche = b.item(2).versions.last().unwrap().metadonnees.clone();
    let mêmes = fs::read(b.chemin_gma_en_ligne(2)).unwrap();
    b.publier_octets(OMAR, 2, mêmes, &fiche);
    m.comparer(vec![b.id(2)]).unwrap();
    b.attendre_tout(&m);
    assert_eq!(b.content(&m, 2).etat, Etat::AJour);
    m.fermer();
}
