mod commun;
use commun::*;
use std::time::Duration;
use steam::simule::{Effet, Operation, Panne, Reglages};
use steam::*;

#[test]
fn publication_simple() {
    let b = banc();
    let envoi = b.envoi("v2");
    let mut phases = Vec::new();
    let p = b
        .lina
        .publier(&envoi, &mut |a| phases.push(a.phase))
        .unwrap();
    assert_eq!(p.confirmation, Confirmation::Confirmee);
    assert!(p.maj_le.unwrap() > b.base);
    assert!(!p.accord_a_accepter && !p.reponse_perdue && p.recouverte.is_none());
    assert!(p.avertissement().is_none());
    phases.dedup();
    assert_eq!(phases.first(), Some(&PhaseSteam::Preparation));
    assert_eq!(phases.last(), Some(&PhaseSteam::Relecture));
    let item = b.lina.item(ID).unwrap();
    let v = item.versions.last().unwrap();
    assert_eq!((v.auteur, v.note.as_str()), (LINA, "note v2"));
    assert_eq!(
        std::fs::read(b.lina.gma_en_ligne(ID, 1).unwrap()).unwrap(),
        gma("v2")
    );
    assert_eq!(item.titre, "Sons", "une mise à jour ne touche pas au titre");
}

#[test]
fn contributeur_publie_et_inconnu_refuse() {
    let b = banc();
    let omar = b.lina.pour(OMAR);
    pret(&omar);
    assert!(omar.publier(&b.envoi("v2"), &mut |_| {}).is_ok());

    let inconnu = b.lina.pour(INCONNU);
    pret(&inconnu);
    let envoi = Envoi {
        maj_le_attendue: None,
        ..b.envoi("v3")
    };
    let e = inconnu.publier(&envoi, &mut |_| {}).unwrap_err();
    assert_eq!(
        (e.code, e.numero, e.incertain),
        (Code::SteamAcces, Some(15), false)
    );
    assert_eq!(b.versions(), 2);
}

#[test]
fn rien_ne_part_si_la_base_est_depassee() {
    let b = banc();
    b.lina.publier_comme(&de(OMAR, "v2")).unwrap();
    let e = b.publier(&b.envoi("v2-lina")).0.unwrap_err();
    assert_eq!(e.code, Code::PlusRecent);
    let en_ligne = e.en_ligne.unwrap();
    assert_eq!(en_ligne.metadonnees.unwrap(), de(OMAR, "v2").metadonnees);
    assert_eq!(b.versions(), 2);
}

#[test]
fn relecture_en_retard_acceptee() {
    let b = banc_avec(Reglages {
        lectures_en_retard: 0,
        ..Reglages::default()
    });
    b.lina.regler(|r| r.lectures_en_retard = 5);
    let p = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap();
    assert_eq!(p.confirmation, Confirmation::Confirmee);
}

#[test]
fn version_pas_encore_visible() {
    let b = banc();
    b.lina.regler(|r| r.lectures_en_retard = 100_000);
    let p = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap();
    assert_eq!((p.confirmation, p.maj_le), (Confirmation::NonVisible, None));
}

#[test]
fn reponse_perdue_sans_double_envoi() {
    let b = banc();
    b.panne(Operation::Publier, 1, Effet::ReponsePerdue);
    let (p, etapes) = b.publier(&b.envoi("v2"));
    let p = p.unwrap();
    assert!(p.reponse_perdue);
    assert_eq!((p.confirmation, p.essais), (Confirmation::Confirmee, 1));
    assert_eq!(p.maj_le, Some(b.lina.detail(ID).unwrap().maj_le));
    assert_eq!(b.versions(), 2, "un seul envoi");
    assert!(etapes.contains(&Etape::Verification));
}

#[test]
fn reponse_perdue_au_dernier_essai() {
    let b = banc();
    for i in 1..=2 {
        b.lina
            .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Resultat(16)).au_passage(i));
    }
    b.lina
        .programmer(Panne::nouvelle(Operation::Publier, 1, Effet::ReponsePerdue).au_passage(3));
    let p = b.publier(&b.envoi("v2")).0.unwrap();
    assert!(p.reponse_perdue);
    assert_eq!((p.essais, b.versions()), (3, 2));
}

#[test]
fn une_seule_tentative_sans_reponse_est_incertaine() {
    let b = banc();
    b.panne(Operation::Publier, 1, Effet::ReponsePerdue);
    let e = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamDelai, true));
}

#[test]
fn reponse_perdue_puis_quelqu_un_publie() {
    let b = banc();
    b.panne(Operation::Publier, 5, Effet::Abandon);
    let autre = b.lina.pour(OMAR);
    let fil = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        autre.publier_comme(&de(OMAR, "v2-omar")).unwrap();
    });
    let e = b.publier(&b.envoi("v2")).0.unwrap_err();
    fil.join().unwrap();
    assert_eq!(
        e.code,
        Code::PlusRecent,
        "surtout pas de second envoi par-dessus Omar"
    );
    assert_eq!(b.versions(), 2);
}

#[test]
fn erreurs_passageres_reessayees() {
    for (effet, essais) in [
        (Effet::Resultat(16), 2),
        (Effet::Resultat(20), 2),
        (Effet::Resultat(33), 2),
        (Effet::Resultat(3), 2),
        (Effet::Resultat(2), 2),
        (Effet::Abandon, 2),
        (Effet::FermerSteam(Some(Duration::from_millis(40))), 2),
    ] {
        let b = banc();
        b.panne(Operation::Publier, 6, effet.clone());
        let p = b.publier(&b.envoi("v2")).0.unwrap();
        assert_eq!((p.essais, b.versions()), (essais, 2), "{effet:?}");
        assert!(!p.reponse_perdue);
    }
}

#[test]
fn erreurs_definitives_sans_nouvel_essai() {
    for (numero, code) in [
        (15, Code::SteamAcces),
        (24, Code::SteamAcces),
        (25, Code::SteamLimite),
        (84, Code::SteamFrequence),
        (17, Code::SteamCompte),
        (54, Code::DisquePlein),
    ] {
        let b = banc();
        b.panne(Operation::Publier, 3, Effet::Resultat(numero));
        let (r, etapes) = b.publier(&b.envoi("v2"));
        let e = r.unwrap_err();
        assert_eq!((e.code, e.essais, e.numero), (code, 1, Some(numero)));
        assert!(!etapes.iter().any(|e| matches!(e, Etape::Attente { .. })));
        assert_eq!(b.versions(), 1);
    }
}

#[test]
fn la_raison_de_steam_est_dite() {
    for (raison, code, essais) in [
        (
            "Failed to initialize build on server (Access Denied)",
            Code::SteamAcces,
            1,
        ),
        (
            "Failed starting to upload (No Connection)",
            Code::SteamRefus,
            2,
        ),
    ] {
        let b = banc_avec(Reglages {
            raison_du_refus: Some(raison.into()),
            ..Reglages::default()
        });
        for passage in 1..=2 {
            let refus = Panne::nouvelle(Operation::Publier, 3, Effet::Resultat(2));
            b.lina.programmer(refus.au_passage(passage));
        }
        let e = b.publier(&b.envoi("v2")).0.unwrap_err();
        assert_eq!((e.code, e.numero, e.essais), (code, Some(2), essais));
        assert_eq!(e.technique.as_deref(), Some(raison));
        assert_eq!(b.versions(), 1);
    }
}

#[test]
fn trois_essais_puis_abandon() {
    let b = banc();
    for i in 1..=4 {
        b.lina
            .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Resultat(16)).au_passage(i));
    }
    let (r, etapes) = b.publier(&b.envoi("v2"));
    let e = r.unwrap_err();
    assert_eq!(
        (e.code, e.essais, e.incertain),
        (Code::SteamDelai, 3, false)
    );
    assert_eq!(e.phrase(), "steam_delai_envoi");
    let attentes: Vec<u32> = etapes
        .iter()
        .filter_map(|e| {
            if let Etape::Attente { essai, .. } = e {
                Some(*essai)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(attentes, [2, 3]);
}

#[test]
fn quelqu_un_publie_pendant_le_dernier_essai() {
    let b = banc();
    for i in 1..=3 {
        b.lina
            .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Resultat(16)).au_passage(i));
    }
    let autre = Effet::AutrePublie(de(OMAR, "v2-omar"));
    b.lina
        .programmer(Panne::nouvelle(Operation::Publier, 2, autre).au_passage(3));
    let e = b.publier(&b.envoi("v2")).0.unwrap_err();
    assert_eq!(
        e.code,
        Code::SteamDelai,
        "sans doute sur l'envoi, pas de relecture de plus"
    );
    assert_eq!(b.versions(), 2);
}

#[test]
fn envoi_perdu_au_dernier_essai_et_quelqu_un_publie() {
    let b = banc();
    for i in 1..=2 {
        b.lina
            .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Resultat(16)).au_passage(i));
    }
    let autre = Effet::AutrePublie(de(OMAR, "v2-omar"));
    b.lina
        .programmer(Panne::nouvelle(Operation::Publier, 2, autre).au_passage(3));
    b.lina
        .programmer(Panne::nouvelle(Operation::Publier, 4, Effet::Abandon).au_passage(3));
    let e = b.publier(&b.envoi("v2")).0.unwrap_err();
    assert_eq!(e.code, Code::PlusRecent);
    assert_eq!(b.versions(), 2);
}

#[test]
fn envoi_fige_ne_bloque_pas_et_n_est_pas_double() {
    let b = banc();
    b.panne(Operation::Publier, 6, Effet::Fige);
    let e = b.publier(&b.envoi("v2")).0.unwrap_err();
    assert_eq!(
        e.code,
        Code::SteamVerrou,
        "Steam travaille encore : pas de second envoi"
    );
    assert_eq!(b.versions(), 1);
}

#[test]
fn envoi_lent_qui_avance_va_au_bout() {
    let b = banc_avec(Reglages {
        debit: Some(10),
        ..Reglages::default()
    });
    let debut = std::time::Instant::now();
    let p = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap();
    assert!(debut.elapsed() > Delais::courts().envoi_immobile);
    assert_eq!(p.confirmation, Confirmation::Confirmee);
}

#[test]
fn envoi_plus_long_que_le_plafond() {
    let dossier = tempfile::tempdir().unwrap();
    let delais = Delais {
        envoi_total: Duration::from_millis(250),
        ..Delais::courts()
    };
    let reglages = Reglages {
        debit: Some(10),
        ..Reglages::default()
    };
    let lina = AtelierSimule::ouvrir(&dossier.path().join("w"), LINA, reglages, delais).unwrap();
    lina.ajouter_item(ID, "Sons", LINA, &[]).unwrap();
    let base = lina.publier_comme(&de(LINA, "v1")).unwrap();
    pret(&lina);
    let b = Banc {
        dossier,
        lina,
        base,
    };
    let e = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamDelai, true));
}

#[test]
fn un_envoi_ne_touche_que_le_contenu() {
    let b = banc();
    b.lina
        .modifier_item(ID, |i| {
            i.visibilite = Visibilite::NonListe;
            i.etiquettes = ["Water", "Addon", "tool"].map(String::from).to_vec();
        })
        .unwrap();
    b.publier(&b.envoi("v2")).0.unwrap();
    let item = b.lina.item(ID).unwrap();
    assert_eq!(item.titre, "Sons");
    assert_eq!(item.visibilite, Visibilite::NonListe);
    assert_eq!(item.etiquettes, ["Water", "Addon", "tool"]);
}

#[test]
fn un_seul_envoi_a_la_fois() {
    let b = banc();
    b.lina.regler(|r| r.debit = Some(20));
    let premier = b.envoi("v2");
    let second = b.envoi("v2-bis");
    std::thread::scope(|s| {
        let fil = s.spawn(|| b.lina.publier(&premier, &mut |_| {}));
        std::thread::sleep(Duration::from_millis(60));
        let e = b.lina.publier(&second, &mut |_| {}).unwrap_err();
        assert_eq!(e.code, Code::SteamVerrou);
        assert!(fil.join().unwrap().is_ok());
    });
    assert_eq!(b.versions(), 2);
}

#[test]
fn quelqu_un_publie_pendant_l_envoi() {
    let b = banc();
    b.lina.regler(|r| r.debit = Some(40));
    b.panne(
        Operation::Publier,
        3,
        Effet::AutrePublie(de(OMAR, "v2-omar")),
    );
    let p = b.publier(&b.envoi("v2-lina")).0.unwrap();
    assert_eq!(
        p.confirmation,
        Confirmation::Confirmee,
        "la nôtre est passée en dernier"
    );
    let recouverte = p.recouverte.unwrap();
    assert_eq!(
        recouverte.metadonnees.unwrap(),
        de(OMAR, "v2-omar").metadonnees
    );
    assert_eq!(b.versions(), 3);
}

#[test]
fn quelqu_un_publie_juste_apres() {
    let b = banc();
    b.lina.regler(|r| r.lectures_en_retard = 3);
    let autre = b.lina.pour(OMAR);
    let envoi = b.envoi("v2-lina");
    let mut fait = false;
    let p = b
        .lina
        .publier(&envoi, &mut |a| {
            if a.phase == PhaseSteam::Relecture && !fait {
                fait = true;
                autre.regler(|r| r.lectures_en_retard = 0);
                autre.publier_comme(&de(OMAR, "v3-omar")).unwrap();
            }
        })
        .unwrap();
    assert_eq!((p.confirmation, p.maj_le), (Confirmation::Remplacee, None));
    let e = p.avertissement().unwrap();
    assert_eq!(e.code, Code::EnvoiCroise);
    assert_eq!(
        e.en_ligne.unwrap().metadonnees.unwrap(),
        de(OMAR, "v3-omar").metadonnees
    );
}

#[test]
fn course_entre_deux_personnes() {
    let b = banc();
    b.lina.regler(|r| r.debit = Some(200));
    let omar = b.lina.pour(OMAR);
    pret(&omar);
    let envoi_lina = b.envoi("v2-lina");
    let envoi_omar = Envoi {
        metadonnees: de(OMAR, "v2-omar").metadonnees,
        ..b.envoi("v2-omar, un peu plus long")
    };
    let politique = Politique::courte();
    let lancer = |atelier: &dyn Atelier, envoi: &Envoi| {
        publier_avec_reprises(
            atelier,
            envoi,
            &politique,
            &Annulation::nouvelle(),
            &mut |_| {},
        )
    };
    let (r_lina, r_omar) = std::thread::scope(|s| {
        let fil = s.spawn(|| lancer(&omar, &envoi_omar));
        (lancer(&b.lina, &envoi_lina), fil.join().unwrap())
    });
    let finale = b.lina.detail(ID).unwrap().metadonnees.unwrap();
    let averti = |r: &Resultat<Publication>| match r {
        Ok(p) => p.recouverte.is_some() || p.confirmation == Confirmation::Remplacee,
        Err(e) => e.code == Code::PlusRecent,
    };
    assert!(averti(&r_lina) || averti(&r_omar), "{r_lina:?} {r_omar:?}");
    for (r, envoi) in [(&r_lina, &envoi_lina), (&r_omar, &envoi_omar)] {
        if finale == envoi.metadonnees {
            assert_eq!(r.as_ref().unwrap().confirmation, Confirmation::Confirmee);
        }
    }
}

#[test]
fn steam_ferme_en_plein_envoi_reste_incertain() {
    let b = banc();
    b.panne(Operation::Publier, 5, Effet::FermerSteam(None));
    let envoi = b.envoi("v2");
    let politique = Politique {
        attente_steam: Duration::from_millis(50),
        ..Politique::courte()
    };
    let e = publier_avec_reprises(
        &b.lina,
        &envoi,
        &politique,
        &Annulation::nouvelle(),
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamFerme, true));
    b.lina.rouvrir_steam();
    pret(&b.lina);
    assert_eq!(
        b.publier(&envoi).0.unwrap().confirmation,
        Confirmation::Confirmee
    );
}

#[test]
fn envoi_retrouve_apres_redemarrage_de_l_outil() {
    let b = banc();
    let envoi = b.envoi("v2");
    b.lina.publier(&envoi, &mut |_| {}).unwrap();
    let p = b.publier(&envoi).0.unwrap();
    assert!(p.reponse_perdue);
    assert_eq!(b.versions(), 2);
}

#[test]
fn annulation_entre_deux_essais() {
    let b = banc();
    b.panne(Operation::Publier, 3, Effet::Resultat(16));
    let annulation = Annulation::nouvelle();
    let copie = annulation.clone();
    let e = publier_avec_reprises(
        &b.lina,
        &b.envoi("v2"),
        &Politique::courte(),
        &annulation,
        &mut |e| {
            if matches!(e, Etape::Attente { .. }) {
                copie.annuler();
            }
        },
    )
    .unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::Annule, false));
    assert_eq!(b.versions(), 1);
}

#[test]
fn dossier_illisible_distinct_d_une_page_supprimee() {
    let b = banc();
    b.panne(Operation::Publier, 2, Effet::Resultat(9));
    let e = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.numero), (Code::SteamLecture, Some(9)));

    let envoi = b.envoi("v3");
    b.lina.page_effacee(ID).unwrap();
    assert_eq!(
        b.lina.publier(&envoi, &mut |_| {}).unwrap_err().code,
        Code::SteamIntrouvable
    );
}

#[test]
fn conditions_a_accepter() {
    let b = banc();
    b.lina.regler(|r| r.accord_a_accepter = true);
    let p = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap();
    assert_eq!(p.confirmation, Confirmation::Confirmee);
    assert_eq!(p.avertissement().unwrap().code, Code::SteamConditions);
}

#[test]
fn metadonnees_trop_longues_refusees_avant_l_envoi() {
    let b = banc();
    let mut envoi = b.envoi("v2");
    envoi.metadonnees = format!("{{{}}}", "x".repeat(4_998));
    assert!(b.lina.publier(&envoi, &mut |_| {}).is_ok());
    envoi.metadonnees.push(' ');
    envoi.maj_le_attendue = None;
    assert_eq!(
        b.lina.publier(&envoi, &mut |_| {}).unwrap_err().code,
        Code::Inattendu
    );
    let trop = simule::PublicationSimulee {
        metadonnees: "x".repeat(5_001),
        ..de(OMAR, "v3")
    };
    assert_eq!(b.lina.publier_comme(&trop).unwrap_err().numero, Some(8));
}
