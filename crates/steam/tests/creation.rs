mod commun;
use commun::*;
use std::time::{Duration, Instant};
use steam::simule::{Effet, Operation, Reglages};
use steam::*;

#[test]
fn creation_simple() {
    let b = banc();
    let image = b.dossier.path().join("image.jpg");
    std::fs::write(&image, [&[0xFF, 0xD8, 0xFF, 0xE0][..], &[0; 200]].concat()).unwrap();
    let c = Creation {
        image: Some(image),
        ..b.creation("Addon 26")
    };
    let mut annonce = None;
    let p = b
        .lina
        .creer(&c, &mut |a| {
            if a.phase == PhaseSteam::Cree {
                annonce = Some(a.fait);
            }
        })
        .unwrap();
    assert_eq!(annonce, Some(p.id), "numéro connu avant l'envoi");
    assert_eq!(p.confirmation, Confirmation::Confirmee);
    let item = b.lina.item(p.id).unwrap();
    assert_eq!((item.titre.as_str(), item.proprietaire), ("Addon 26", LINA));
    assert_eq!((item.visibilite, item.versions.len()), (Visibilite::Moi, 1));
    assert_eq!(item.etiquettes, ["Addon", "tool"]);
    assert_eq!(
        b.lina.detail(p.id).unwrap().metadonnees.unwrap(),
        c.metadonnees
    );
    let autre = b.lina.pour(INCONNU);
    pret(&autre);
    assert!(autre.detail(p.id).is_err(), "visible par Lina seul");
}

#[test]
fn echec_puis_nouvel_essai_dans_le_meme_item() {
    let b = banc();
    let avant = b.lina.numeros();
    b.panne(Operation::Publier, 5, Effet::Resultat(25));
    let c = b.creation("Addon 26");
    let e = b.creer(&c).unwrap_err();
    assert_eq!(
        (e.code, e.incertain, e.pendant),
        (Code::SteamLimite, false, Pendant::Creation)
    );
    let id = e.item_vide.expect("le numéro de l'item resté vide");
    assert!(b.lina.item(id).unwrap().versions.is_empty());
    assert_eq!(b.lina.numeros().len(), avant.len() + 1);
    assert_eq!(e.phrase(), "steam_limite");

    let mut annonce = None;
    let c = Creation {
        item: Some(id),
        ..c
    };
    let p = b
        .lina
        .creer(&c, &mut |a| {
            if a.phase == PhaseSteam::Cree {
                annonce = Some(a.fait);
            }
        })
        .unwrap();
    assert_eq!((p.id, annonce), (id, Some(id)));
    assert_eq!(p.confirmation, Confirmation::Confirmee);
    let item = b.lina.item(id).unwrap();
    assert_eq!((item.titre.as_str(), item.versions.len()), ("Addon 26", 1));
    assert_eq!(b.lina.numeros().len(), avant.len() + 1, "un seul item");
}

#[test]
fn un_item_garde_avec_un_contenu_n_est_jamais_touche() {
    let b = banc();
    let avant = b.lina.numeros().len();
    let c = Creation {
        item: Some(ID),
        ..b.creation("Boss")
    };
    let p = b.creer(&c).unwrap();
    assert_ne!(p.id, ID);
    assert_eq!((b.versions(), b.lina.numeros().len()), (1, avant + 1));

    let c = Creation {
        item: Some(4_242),
        ..b.creation("Boss 2")
    };
    let p = b.creer(&c).unwrap();
    assert_ne!(p.id, 4_242);

    b.lina.ajouter_item(777, "", OMAR, &[LINA]).unwrap();
    let c = Creation {
        item: Some(777),
        ..b.creation("Boss 3")
    };
    assert_ne!(b.creer(&c).unwrap().id, 777);
    assert!(b.lina.item(777).unwrap().versions.is_empty());

    let c = Creation {
        item: Some(p.id),
        ..b.creation("Boss 2")
    };
    let encore = b.creer(&c).unwrap();
    assert_eq!((encore.id, encore.reponse_perdue), (p.id, true));
    assert_eq!(b.lina.item(p.id).unwrap().versions.len(), 1);
}

#[test]
fn erreur_passagere_reessayee_sans_item_en_trop() {
    let b = banc();
    let avant = b.lina.numeros().len();
    b.panne(Operation::Publier, 5, Effet::Resultat(16));
    let p = b.creer(&b.creation("Addon 26")).unwrap();
    assert_eq!((p.essais, b.lina.numeros().len()), (2, avant + 1));
}

#[test]
fn reponse_perdue_apres_reussite_garde_l_item() {
    let b = banc();
    b.panne(Operation::Publier, 1, Effet::ReponsePerdue);
    let p = b.creer(&b.creation("Addon 26")).unwrap();
    assert!(p.reponse_perdue);
    assert_eq!(b.lina.item(p.id).unwrap().versions.len(), 1);
}

#[test]
fn envoi_disparu_puis_refait_dans_le_meme_item() {
    let b = banc();
    let avant = b.lina.numeros().len();
    b.panne(Operation::Publier, 4, Effet::Abandon);
    let p = b.creer(&b.creation("Addon 26")).unwrap();
    assert_eq!((p.essais, b.lina.numeros().len()), (2, avant + 1));
    assert_eq!(b.lina.item(p.id).unwrap().versions.len(), 1);
}

#[test]
fn envoi_encore_en_cours_le_doute_reste() {
    let b = banc();
    let avant = b.lina.numeros().len();
    b.panne(Operation::Publier, 4, Effet::Fige);
    let e = b.creer(&b.creation("Addon 26")).unwrap_err();
    assert!(e.incertain, "Steam peut encore finir : garder le dossier");
    assert!(b.lina.item(e.item_vide.unwrap()).is_some());
    assert_eq!(b.lina.numeros().len(), avant + 1);
}

#[test]
fn steam_ferme_pendant_la_creation() {
    let b = banc();
    b.panne(Operation::Publier, 4, Effet::FermerSteam(None));
    let e = b.creer(&b.creation("Addon 26")).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamFerme, true));
    assert!(e.item_vide.is_some());

    let b = banc();
    let avant = b.lina.numeros().len();
    b.panne(
        Operation::Publier,
        4,
        Effet::FermerSteam(Some(Duration::from_millis(40))),
    );
    let p = b.creer(&b.creation("Addon 26")).unwrap();
    assert_eq!((p.essais, b.lina.numeros().len()), (2, avant + 1));
}

#[test]
fn creation_sans_reponse() {
    let b = banc();
    let avant = b.lina.numeros().len();
    b.panne(Operation::Creer, 1, Effet::ReponsePerdue);
    let p = b.creer(&b.creation("Addon 26")).unwrap();
    assert_eq!((p.essais, b.lina.numeros().len()), (2, avant + 1));
    assert_eq!(b.lina.item(p.id).unwrap().versions.len(), 1);

    b.panne(Operation::Creer, 1, Effet::ReponsePerdue);
    let e = b
        .lina
        .creer(&b.creation("Addon 26"), &mut |_| {})
        .unwrap_err();
    assert!(e.incertain && e.item_vide.is_none());
    assert_eq!(e.phrase(), "steam_delai_incertain");
}

#[test]
fn deux_pages_vides_possibles_aucune_n_est_prise() {
    let b = banc();
    let avant = b.lina.numeros();
    let liste = |b: &Banc| {
        let items = b.lina.mes_items().unwrap();
        retrouver_creation(items, &avant, Some(LINA), "{}").map(|d| d.id)
    };
    assert_eq!(liste(&b), None);
    b.lina.ajouter_item(5_001, "", LINA, &[]).unwrap();
    assert_eq!(liste(&b), Some(5_001));
    b.lina.ajouter_item(5_002, "", OMAR, &[LINA]).unwrap();
    b.lina.ajouter_collection(5_003, "", LINA).unwrap();
    assert_eq!(liste(&b), Some(5_001), "ni celle d'Omar, ni une collection");
    b.lina.ajouter_item(5_004, "", LINA, &[]).unwrap();
    assert_eq!(liste(&b), None);
}

#[test]
fn rien_ne_supprime_en_ligne() {
    for source in [
        include_str!("../src/reel.rs"),
        include_str!("../src/pilote.rs"),
    ] {
        assert!(!source.to_lowercase().contains("deleteitem"));
    }
}

#[test]
fn verifie_avant_de_creer() {
    let b = banc();
    let avant = b.lina.numeros();
    let mut c = b.creation("Addon 26");
    std::fs::write(c.dossier.join("contenu.gma"), b"PK").unwrap();
    assert_eq!(b.creer(&c).unwrap_err().code, Code::SteamLecture);
    c = Creation {
        image: Some(b.dossier.path().join("absente.png")),
        ..b.creation("Boss")
    };
    assert_eq!(b.creer(&c).unwrap_err().code, Code::ImageRefusee);
    b.lina.fermer_steam();
    std::thread::sleep(Duration::from_millis(40));
    let e = b.lina.creer(&b.creation("Boss"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamFerme, false));
    assert_eq!(b.lina.numeros(), avant);
}

// ─── Changer la page seule ───────────────────────────────────────────────────────────────────────

fn page(titre: &str) -> Modification {
    Modification {
        id: ID,
        titre: Some(titre.into()),
        ..Modification::default()
    }
}

#[test]
fn changer_la_page_sans_toucher_au_contenu() {
    for change_la_date in [false, true] {
        let b = banc_avec(Reglages {
            page_change_la_date: change_la_date,
            ..Reglages::default()
        });
        b.lina.modifier_item(ID, |i| i.abonnes = 37).unwrap();
        let avant = b.lina.detail(ID).unwrap();
        assert_eq!(avant.abonnes, Some(37));
        let image = b.dossier.path().join("neuve.gif");
        std::fs::write(&image, [b"GIF89a".as_slice(), &[1; 200]].concat()).unwrap();
        let apres = b
            .lina
            .modifier(&Modification {
                etiquettes: Some(vec!["map".into(), "Fun".into()]),
                visibilite: Some(Visibilite::NonListe),
                image: Some(image),
                ..page("  Sons du port ")
            })
            .unwrap();
        assert_eq!(apres.titre, "Sons du port");
        assert_eq!(apres.etiquettes, ["Addon", "map", "Fun"]);
        assert_eq!(apres.visibilite, Visibilite::NonListe);
        assert!(apres.image.is_some() && apres.image != avant.image);
        assert_eq!(apres.maj_le != avant.maj_le, change_la_date);
        assert_eq!(
            (apres.metadonnees, apres.taille),
            (avant.metadonnees, avant.taille)
        );
        assert_eq!(b.versions(), 1);
        let apres = b.lina.modifier(&page("Sons")).unwrap();
        assert_eq!((apres.titre.as_str(), apres.etiquettes.len()), ("Sons", 3));
    }
}

#[test]
fn page_refusee_ou_sans_reponse() {
    let b = banc();
    let essayer = |effet: Effet| {
        b.panne(Operation::Modifier, 3, effet);
        b.lina.modifier(&page("Neuf")).unwrap_err()
    };
    let e = essayer(Effet::Resultat(15));
    assert_eq!((e.code, e.incertain), (Code::SteamAcces, false));
    assert_eq!(e.phrase(), "steam_acces_fiche");
    let e = essayer(Effet::Resultat(25));
    assert_eq!(e.phrase(), "image_refusee_steam");
    assert_eq!(b.lina.detail(ID).unwrap().titre, "Sons");
    let e = essayer(Effet::ReponsePerdue);
    assert!(e.incertain, "{e}");
    assert_eq!(e.phrase(), "fiche_incertaine");
    assert_eq!(b.lina.detail(ID).unwrap().titre, "Neuf");
    let fin = Instant::now() + Duration::from_secs(5);
    let refaite = loop {
        match b.lina.modifier(&page("Neuf")) {
            Err(e) if e.code == Code::SteamVerrou && Instant::now() < fin => {
                std::thread::sleep(Duration::from_millis(10));
            }
            resultat => break resultat,
        }
    };
    assert_eq!(refaite.unwrap().titre, "Neuf");

    let inconnu = b.lina.pour(INCONNU);
    pret(&inconnu);
    assert_eq!(
        inconnu.modifier(&page("À moi")).unwrap_err().code,
        Code::SteamAcces
    );
    let absente = Modification {
        id: 999,
        ..page("x")
    };
    assert_eq!(
        b.lina.modifier(&absente).unwrap_err().code,
        Code::SteamIntrouvable
    );
    b.lina.ajouter_collection(20, "Mes packs", LINA).unwrap();
    let collection = Modification {
        id: 20,
        ..page("x")
    };
    assert_eq!(
        b.lina.modifier(&collection).unwrap_err().code,
        Code::LienInvalide
    );
    let lourde = b.dossier.path().join("lourde.png");
    std::fs::write(
        &lourde,
        [b"\x89PNG".as_slice(), &vec![0; 1024 * 1024]].concat(),
    )
    .unwrap();
    let image = Modification {
        titre: None,
        image: Some(lourde),
        ..page("")
    };
    assert_eq!(
        b.lina.modifier(&image).unwrap_err().code,
        Code::ImageRefusee
    );
    assert_eq!(b.versions(), 1);
}
