use super::monde::{
    a_telecharger, contenir, demande, derniere, des_lampes, illisibles, moi, monde, ouvrir, photo,
    publier, regler, resume, retirer, tout_chercher, CACHE, COLLECTION, EFFACE, LAMPES, MIEN, MUR,
    PARTIE, SOL, TRAIN, TRAINS,
};
use coeur::types::{Cote, Doublons, GenreApercu, Phase, Sens};
use std::time::{Duration, Instant};
use steam::demo::{JADE, OMAR};
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    chercher_sans_gener
    recherche_arretee_puis_reprise
    collection_changee_pendant_une_recherche
    contents_que_steam_refuse
    mode_lecture
    apercu_de_l_autre
}

fn chercher_sans_gener() {
    let b = monde();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = ouvrir(&b);
    regler(&m);
    m.chercher_doublons(&moi(), true).unwrap();
    b.jusqu_a(&m, |t| {
        t.iter()
            .any(|t| t.sens == Sens::Doublons && t.phase == Phase::Telechargement && t.total > 0)
    });
    assert!(!m.travaille(), "chercher n'empêche pas de fermer");
    retirer(&m, &[MUR]).unwrap();
    m.publier(vec![demande()]).unwrap();
    b.jusqu_a(&m, |t| {
        t.iter()
            .any(|t| t.sens == Sens::Publier && t.phase == Phase::Steam)
    });
    let en_cours = |sens| {
        let mut taches = m.lister_taches().into_iter();
        taches.rfind(|t| t.sens == sens).unwrap()
    };
    assert_eq!(en_cours(Sens::Doublons).phase, Phase::Telechargement);
    for refus in [retirer(&m, &[SOL]), m.remettre_doublons(&moi())] {
        assert_eq!(refus.unwrap_err().code, "deja_en_cours");
    }
    assert!(photo(&b).contains_key(SOL));
    b.jusqu_a(&m, |t| {
        t.iter()
            .all(|t| matches!(t.phase, Phase::Fini | Phase::Echec | Phase::Annule))
    });
    assert_eq!(en_cours(Sens::Publier).phase, Phase::Fini);
    assert_eq!(en_cours(Sens::Doublons).phase, Phase::Fini);
    assert_eq!(m.doublons(&moi()).unwrap().compares, 2);
    assert!(b.sortie.lots().len() <= 1, "chercher ne fait pas de lot");
    m.fermer();
}

fn recherche_arretee_puis_reprise() {
    let b = monde();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = ouvrir(&b);
    regler(&m);
    m.chercher_doublons(&moi(), true).unwrap();
    b.jusqu_a(&m, |t| {
        t.iter()
            .any(|t| t.sens == Sens::Doublons && t.phase == Phase::Telechargement)
    });
    let cle = m.lister_taches().last().unwrap().cle;
    m.annuler_tache(cle);
    assert_eq!(derniere(&b, &m, Sens::Doublons).phase, Phase::Annule);
    let vus = m.doublons(&moi()).unwrap();
    assert_eq!((vus.compares, a_telecharger(&vus)), (1, vec!["Trains"]));

    m.chercher_doublons(&moi(), true).unwrap();
    b.jusqu_a(&m, |t| t.last().unwrap().phase == Phase::Telechargement);
    let debut = Instant::now();
    m.fermer();
    assert!(debut.elapsed() < Duration::from_secs(2), "{debut:?}");
    let m = b.ouvrir();
    let relus = m.doublons(&moi()).unwrap();
    assert!(relus.verifie_le >= vus.verifie_le);
    let verifie_le = vus.verifie_le;
    assert_eq!(
        Doublons {
            verifie_le,
            ..relus
        },
        vus
    );

    let retour = Effet::FermerSteam(Some(Duration::from_millis(400)));
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Telecharger, 3, retour));
    let vus = tout_chercher(&b, &m);
    assert_eq!(vus.compares, 2);
    m.fermer();
}

fn collection_changee_pendant_une_recherche() {
    let b = monde();
    let autre = COLLECTION + 1;
    let w = &b.demo.atelier;
    w.ajouter_collection(autre, "Une autre", OMAR).unwrap();
    contenir(&b, autre, &[MIEN, LAMPES]);
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = ouvrir(&b);
    regler(&m);
    m.chercher_doublons(&moi(), true).unwrap();
    b.jusqu_a(&m, |t| {
        t.iter()
            .any(|t| t.sens == Sens::Doublons && t.phase == Phase::Telechargement)
    });
    let vus = m
        .regler_collection(&moi(), Some(autre.to_string()))
        .unwrap();
    derniere(&b, &m, Sens::Doublons);
    assert_eq!(
        m.doublons(&moi()).unwrap(),
        vus,
        "l'ancienne ne revient pas"
    );
    assert_eq!((vus.compares, vus.a_telecharger.len()), (1, 0));
    assert_eq!(vus.collection.unwrap().titre, "Une autre");
    m.fermer();
}

fn contents_que_steam_refuse() {
    let b = monde();
    let w = &b.demo.atelier;
    let (banni, vide, ancien, abime) = (PARTIE, PARTIE + 1, PARTIE + 2, PARTIE + 3);
    for (item, titre) in [
        (banni, "Banni"),
        (vide, "Vide"),
        (ancien, "Ancien"),
        (abime, "Abîmé"),
    ] {
        w.ajouter_item(item, titre, JADE, &[]).unwrap();
    }
    publier(&b, JADE, banni, &des_lampes());
    w.modifier_item(banni, |i| i.banni = true).unwrap();
    publier(&b, JADE, ancien, &des_lampes());
    w.modifier_item(ancien, |i| i.ancien_format = true).unwrap();
    w.publier_comme(&steam::simule::PublicationSimulee {
        par: JADE,
        id: abime,
        gma: b"GMAD\x03 rien de bon".to_vec(),
        note: String::new(),
        metadonnees: String::new(),
    })
    .unwrap();
    contenir(&b, COLLECTION, &[banni, vide, ancien, abime, CACHE, TRAINS]);
    let m = ouvrir(&b);
    let vus = regler(&m);
    assert_eq!(vus.compares, 1, "le vide seulement : {vus:#?}");
    let vus = tout_chercher(&b, &m);
    assert_eq!(
        illisibles(&vus),
        [
            (banni, Some("Banni")),
            (abime, Some("Abîmé")),
            (CACHE, None)
        ]
    );
    assert_eq!((vus.compares, vus.a_telecharger.len()), (3, 0));
    assert_eq!(resume(&vus)[0].2, [ancien]);

    w.page_effacee(TRAINS).unwrap();
    m.chercher_doublons(&moi(), false).unwrap();
    derniere(&b, &m, Sens::Doublons);
    let vus = m.doublons(&moi()).unwrap();
    assert!(illisibles(&vus).contains(&(TRAINS, Some("Trains"))));
    assert_eq!(vus.compares, 2);
    m.fermer();
}

fn mode_lecture() {
    let b = monde();
    let m = ouvrir(&b);
    m.fermer();
    let avant = photo(&b);
    let m = b.ouvrir_en_lecture();
    regler(&m);
    let vus = tout_chercher(&b, &m);
    assert_eq!((vus.compares, vus.liste.len()), (2, 8));
    for refus in [retirer(&m, &[MUR]), m.remettre_doublons(&moi())] {
        assert_eq!(refus.unwrap_err().code, "mode_lecture");
    }
    m.fermer();
    assert_eq!(photo(&b), avant);
    assert!(!b.sauvegardes().exists());
}

fn apercu_de_l_autre() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    let voir = |item: u64, chemin: &str, cote| m.apercu(&item.to_string(), chemin, cote);
    let vu = voir(LAMPES, "materials/lampes/a.vmt", Cote::Workshop).unwrap();
    assert!(vu.texte.unwrap().starts_with("lampelampe"));
    let absent = voir(TRAINS, TRAIN[0], Cote::Workshop).unwrap_err();
    assert_eq!(absent.code, "apercu_impossible");
    for item in [CACHE, EFFACE] {
        assert!(voir(item, MUR, Cote::Workshop).is_err());
    }
    assert!(voir(PARTIE, MUR, Cote::Workshop).is_err());
    assert!(voir(LAMPES, MUR, Cote::Dossier).is_err());
    assert!(voir(LAMPES, "../../dehors.vtf", Cote::Workshop).is_err());
    tout_chercher(&b, &m);
    let modele = voir(TRAINS, TRAIN[2], Cote::Workshop).unwrap();
    assert_eq!(modele.genre, GenreApercu::Modele);
    assert_eq!(modele.modele.unwrap().fichiers.len(), 3);
    m.regler_collection(&moi(), None).unwrap();
    assert!(voir(LAMPES, MUR, Cote::Workshop).is_err());
    m.fermer();
}
