use super::outils::{omar_publie, publier, verifier};
use crate::commun::*;
use coeur::erreur::Action;
use coeur::types::{Etat, Phase};
use std::fs;
use std::time::{Duration, Instant};
use steam::demo::OMAR;
use steam::simule::{
    Effet, Operation, Panne, PublicationSimulee, Reglages as Simulation, VersionSimulee,
};

tests! {
    base_impossible_a_ecrire_apres_l_envoi
    double_clic_sur_publier
    page_en_retard_apres_un_envoi
    page_en_retard_apres_un_croisement
    quitter_a_chaque_phase
}

fn base_impossible_a_ecrire_apres_l_envoi() {
    let b = Banc::installe();
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    let versions = b.nombre_de_versions(5);
    let donnees = b.donnees().join("contents").join(b.id(5));
    fs::create_dir_all(donnees.join("base.json.tmp")).unwrap();
    let tache = publier(&b, &m, 5);
    println!(
        "  phase {:?}, erreur {:?}, notification {:?}",
        tache.phase,
        tache.erreur.as_ref().map(|e| (&e.code, &e.technique)),
        b.sortie.lots()
    );
    assert_eq!(
        b.nombre_de_versions(5),
        versions + 1,
        "la version est partie"
    );
    let menti = b
        .sortie
        .lots()
        .iter()
        .any(|t| t.contains("n'est pas en ligne"));
    let phase = tache.phase;
    fs::remove_dir(donnees.join("base.json.tmp")).unwrap();
    let content = verifier(&b, &m, 5);
    println!(
        "  ensuite : {:?}, base {:?}",
        content.etat, content.base_version
    );
    m.fermer();
    assert!(
        !menti && phase == Phase::Fini,
        "l'outil dit « n'est pas en ligne » alors que la version est en ligne"
    );
}

fn double_clic_sur_publier() {
    for _ in 0..15 {
        let b = Banc::installe();
        let m = b.ouvrir();
        verifier(&b, &m, 5);
        let depart = std::sync::Barrier::new(4);
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    depart.wait();
                    m.publier(vec![b.demande(5, "Double")]).unwrap();
                });
            }
        });
        let taches = b.attendre(&m);
        let phases: Vec<Phase> = taches.iter().map(|t| t.phase).collect();
        m.fermer();
        assert_eq!(phases, [Phase::Fini], "un seul envoi pour un double clic");
    }
}

fn quitter_a_chaque_phase() {
    let b = Banc::installe();
    b.regler(steam::simule::Reglages {
        debit: Some(120_000),
        ..Default::default()
    });
    for tour in 0..24u64 {
        let m = b.ouvrir();
        m.verifier(None).unwrap();
        let mut contenu = b.photo_en_ligne(9);
        contenu.insert(
            "lua/omar.lua".into(),
            format!("-- omar {tour}").into_bytes(),
        );
        omar_publie(&b, 9, &contenu);
        b.ecrire(5, "lua/tour.lua", format!("-- {tour}").as_bytes());
        b.ecrire(11, "lua/tour.lua", format!("-- {tour}").as_bytes());
        let demandes = [5, 11].map(|n| b.demande(n, "Lot")).to_vec();
        m.publier(demandes).unwrap();
        m.recuperer(vec![b.id(9)]).unwrap();
        m.comparer(vec![b.id(13)]).unwrap();
        std::thread::sleep(Duration::from_millis(tour * 45));
        if tour % 2 == 0 {
            m.lister_taches()
                .iter()
                .for_each(|t| m.annuler_tache(t.cle));
        }
        let debut = Instant::now();
        m.fermer();
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "tour {tour} : {:?}",
            debut.elapsed()
        );
    }
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    for numero in [5, 11] {
        let content = b.content(&m, numero);
        assert!(content.erreur.is_none(), "{content:?}");
        if content.etat == Etat::APublier {
            assert_eq!(publier(&b, &m, numero).phase, Phase::Fini);
        }
        assert_eq!(b.photo_en_ligne(numero)["lua/tour.lua"], b"-- 23");
    }
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

// ─── Page en retard ──────────────────────────────────────────────────────────────────────────────

fn page_en_retard_apres_un_envoi() {
    let b = Banc::installe();
    b.regler(Simulation {
        lectures_en_retard: 1_000_000,
        ..Simulation::default()
    });
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    let versions = b.nombre_de_versions(5);
    let tache = publier(&b, &m, 5);
    let erreur = tache.erreur.unwrap();
    assert_eq!(
        (tache.phase, erreur.code.as_str()),
        (Phase::Fini, "pas_encore_visible")
    );
    assert_eq!(b.nombre_de_versions(5), versions + 1);

    let notre = cacher_la_derniere(&b, 5);
    b.ecrire(5, "lua/encore.lua", b"-- encore");
    let tache = publier(&b, &m, 5);
    let erreur = tache.erreur.unwrap();
    assert_eq!(
        (tache.phase, erreur.code.as_str(), erreur.action),
        (Phase::Echec, "envoi_en_suspens", Action::Reessayer)
    );
    assert_eq!(tache.essai, 1, "aucun nouvel essai automatique");
    assert_eq!(b.nombre_de_versions(5), versions);

    montrer(&b, 5, notre);
    let content = verifier(&b, &m, 5);
    assert_eq!((content.etat, content.a_publier), (Etat::APublier, 1));
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
    b.regler(Simulation::default());
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    let tache = publier(&b, &m, 5);
    assert_eq!((tache.phase, tache.erreur), (Phase::Fini, None));
    assert_eq!(b.nombre_de_versions(5), versions + 2);
    m.fermer();
}

fn page_en_retard_apres_un_croisement() {
    let b = Banc::installe();
    b.regler(Simulation {
        lectures_en_retard: 1_000_000,
        ..Simulation::default()
    });
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    let mut contenu = b.photo_en_ligne(5);
    contenu.insert("lua/omar.lua".into(), b"-- omar".to_vec());
    let (gma, fichiers) = ecrire_gma(&contenu);
    let autre = PublicationSimulee {
        par: OMAR,
        id: b.item_id(5),
        gma,
        note: "En même temps".into(),
        metadonnees: b
            .fiche_de(5, "Omar", OMAR, maintenant() - 300, &fichiers)
            .ecrire(),
    };
    m.atelier().programmer(Panne::nouvelle(
        Operation::Publier,
        6,
        Effet::AutrePublie(autre),
    ));
    let tache = publier(&b, &m, 5);
    let erreur = tache.erreur.unwrap();
    assert_eq!(tache.phase, Phase::Fini, "la mienne est bien la dernière");
    assert!(!erreur.code.starts_with("plus_recent"), "{erreur:?}");

    let notre = cacher_la_derniere(&b, 5);
    let content = verifier(&b, &m, 5);
    assert!(
        !matches!(
            content.etat,
            Etat::ARecuperer | Etat::RecupererPuisPublier | Etat::Conflit
        ),
        "{:?}",
        content.etat
    );
    montrer(&b, 5, notre);
    assert_eq!(verifier(&b, &m, 5).etat, Etat::AJour);
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

fn cacher_la_derniere(b: &Banc, numero: u32) -> VersionSimulee {
    let mut derniere = None;
    b.demo
        .atelier
        .modifier_item(b.item_id(numero), |item| derniere = item.versions.pop())
        .unwrap();
    derniere.unwrap()
}

fn montrer(b: &Banc, numero: u32, version: VersionSimulee) {
    b.demo
        .atelier
        .modifier_item(b.item_id(numero), |item| item.versions.push(version))
        .unwrap();
}
