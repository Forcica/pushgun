mod commun;
use commun::*;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::simule::{Effet, Operation, Panne, Reglages};
use steam::*;

#[test]
fn s_utilise_en_partage() {
    let b = banc();
    let atelier: Arc<dyn Atelier> = Arc::new(b.lina.pour(LINA));
    assert!(atelier.attendre_connexion(Duration::from_secs(5), &Annulation::nouvelle()));
    let fils: Vec<_> = (0..6)
        .map(|_| {
            let atelier = atelier.clone();
            std::thread::spawn(move || atelier.details(&[ID]).map(|d| d[0].titre.clone()))
        })
        .collect();
    for fil in fils {
        assert_eq!(fil.join().unwrap().unwrap(), "Sons");
    }
}

#[test]
fn etat_au_format_du_contrat() {
    let b = banc();
    let json = serde_json::to_value(b.lina.etat()).unwrap();
    let attendu = serde_json::json!({
        "connecte": true, "nom": "Lina", "steamId": LINA.to_string(), "raison": null
    });
    assert_eq!(json, attendu);
}

#[test]
fn details_dans_l_ordre_demande_et_par_lots() {
    let b = banc();
    for i in 0..120 {
        b.lina
            .ajouter_item(1_000 + i, &format!("Item {i}"), LINA, &[])
            .unwrap();
    }
    let mut ids: Vec<Id> = (0..120).map(|i| 1_119 - i).collect();
    ids.push(42);
    ids.push(1_000);
    let details = b.lina.details(&ids).unwrap();
    assert_eq!(details.iter().map(|d| d.id).collect::<Vec<_>>(), ids);
    assert_eq!(details[0].titre, "Item 119");
    assert!(!details[120].trouve);
    assert_eq!(details[120].nature, Nature::Introuvable);
    assert_eq!(details[121].titre, "Item 0");
    assert!(b.lina.details(&[]).unwrap().is_empty());
}

#[test]
fn details_complets() {
    let b = banc();
    let d = b.lina.detail(ID).unwrap();
    assert_eq!(
        (d.proprietaire, d.proprietaire_nom.as_deref()),
        (LINA, Some("Lina"))
    );
    assert_eq!(
        (d.maj_le, d.taille),
        (b.base, gma("contenu v1").len() as u64)
    );
    assert_eq!(d.metadonnees.unwrap(), de(OMAR, "v1").metadonnees);
    assert_eq!(d.etiquettes, ["Addon"]);
}

fn remplir(b: &Banc, collection: Id, enfants: &[Id]) {
    b.lina
        .modifier_item(collection, |i| i.enfants = enfants.to_vec())
        .unwrap();
}

#[test]
fn une_collection_et_les_siennes() {
    let b = banc();
    b.lina.ajouter_item(1, "À Omar", OMAR, &[]).unwrap();
    b.lina.ajouter_item(2, "Caché", OMAR, &[]).unwrap();
    b.lina
        .modifier_item(2, |i| i.visibilite = Visibilite::Moi)
        .unwrap();
    b.lina.ajouter_item(3, "Plus loin", OMAR, &[]).unwrap();
    for (id, titre) in [(20, "Serveur"), (21, "Cartes"), (22, "Cachée")] {
        b.lina.ajouter_collection(id, titre, OMAR).unwrap();
    }
    b.lina
        .modifier_item(22, |i| i.visibilite = Visibilite::Amis)
        .unwrap();
    remplir(&b, 20, &[ID, 1, 2, 404, 21, 22, 1, 0, 0]);
    remplir(&b, 21, &[3, 20, 21, ID]);
    remplir(&b, 22, &[1]);

    let lue = b.lina.collection(20).unwrap();
    assert_eq!(lue.page.titre, "Serveur");
    let vus: Vec<_> = lue.items.iter().map(|d| (d.id, d.trouve)).collect();
    let attendus = [
        (0, false),
        (ID, true),
        (1, true),
        (2, false),
        (404, false),
        (22, false),
        (3, true),
    ];
    assert_eq!(vus, attendus);
    assert!(b.lina.connexions() == 1);

    let content = b.lina.collection(1).unwrap();
    assert_eq!(content.page.nature, Nature::Content);
    assert!(content.items.is_empty());
    assert!(!b.lina.collection(404).unwrap().page.trouve);
    assert!(b.lina.detail(20).unwrap().enfants.is_empty());

    let beaucoup: Vec<Id> = (1_000..1_180).collect();
    for id in &beaucoup {
        b.lina.ajouter_item(*id, "Item", OMAR, &[]).unwrap();
    }
    remplir(&b, 21, &beaucoup);
    assert_eq!(b.lina.collection(21).unwrap().items.len(), 180);
    remplir(&b, 21, &(10_000..15_001).collect::<Vec<_>>());
    assert_eq!(b.lina.collection(21).unwrap_err().code, Code::Inattendu);
}

#[test]
fn mes_items_sur_plusieurs_pages() {
    let b = banc();
    for i in 0..130 {
        b.lina.ajouter_item(1_000 + i, "Item", LINA, &[]).unwrap();
    }
    let items = b.lina.mes_items().unwrap();
    assert_eq!(items.len(), 131);
    assert!(items.iter().any(|d| d.id == ID && d.metadonnees.is_some()));
}

#[test]
fn contributeur_reconnu_avant_l_envoi() {
    let b = banc();
    let (omar, inconnu) = (b.lina.pour(OMAR), b.lina.pour(INCONNU));
    pret(&omar);
    pret(&inconnu);
    assert_eq!(b.lina.droit(ID).unwrap(), Droit::Proprietaire);
    assert_eq!(omar.droit(ID).unwrap(), Droit::Contributeur);
    assert_eq!(inconnu.droit(ID).unwrap(), Droit::Inconnu);
}

#[test]
fn item_cache_aux_autres() {
    let b = banc();
    b.lina
        .modifier_item(ID, |i| i.visibilite = Visibilite::Moi)
        .unwrap();
    let (omar, inconnu) = (b.lina.pour(OMAR), b.lina.pour(INCONNU));
    pret(&omar);
    pret(&inconnu);
    assert!(omar.detail(ID).is_ok());
    assert_eq!(inconnu.detail(ID).unwrap_err().code, Code::SteamIntrouvable);
}

#[test]
fn reponse_du_cache_refusee() {
    let b = banc();
    b.lina.regler(|r| r.reponses_en_cache = 1);
    assert!(b.lina.detail(ID).is_ok(), "une seconde demande suffit");
    b.lina.regler(|r| r.reponses_en_cache = 10);
    assert_eq!(b.lina.detail(ID).unwrap_err().code, Code::SteamIndisponible);
}

#[test]
fn lecture_sans_reponse_finit_toujours() {
    let b = banc();
    b.panne(Operation::Lire, 1, Effet::ReponsePerdue);
    let debut = Instant::now();
    let e = b.lina.detail(ID).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamDelai, false));
    assert!(debut.elapsed() < Duration::from_secs(3));
    assert!(b.lina.detail(ID).is_ok());
}

#[test]
fn silences_repetes_relancent_la_connexion() {
    let b = banc();
    for i in 1..=3 {
        b.lina
            .programmer(Panne::nouvelle(Operation::Lire, 1, Effet::Abandon).au_passage(i));
    }
    for _ in 0..3 {
        assert_eq!(b.lina.detail(ID).unwrap_err().code, Code::SteamDelai);
    }
    let fin = Instant::now() + Duration::from_secs(5);
    while b.lina.connexions() < 2 && Instant::now() < fin {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(b.lina.connexions(), 2);
    pret(&b.lina);
    assert!(b.lina.detail(ID).is_ok());
}

#[test]
fn nature_et_image() {
    let b = banc();
    b.lina.ajouter_collection(20, "Mes Contents", LINA).unwrap();
    assert_eq!(b.lina.nature(20).unwrap(), Nature::Collection);
    assert_eq!(b.lina.nature(ID).unwrap(), Nature::Content);
    assert_eq!(b.lina.nature(999).unwrap(), Nature::Introuvable);

    assert_eq!(b.lina.detail(ID).unwrap().image, None);
    let une = b.lina.donner_image(ID, b"\x89PNG une").unwrap();
    assert_eq!(b.lina.detail(ID).unwrap().image.as_ref(), Some(&une));
    let deux = b.lina.donner_image(ID, b"\x89PNG deux").unwrap();
    assert!(deux.starts_with("https://") && deux != une);
    let fichier = b
        .lina
        .dossier_des_images()
        .join(deux.rsplit('/').next().unwrap());
    assert_eq!(std::fs::read(fichier).unwrap(), b"\x89PNG deux");
}

#[test]
fn telecharge_puis_deja_present() {
    let b = banc();
    let avant = b.lina.telecharge_deja(ID).unwrap();
    assert_eq!(
        (avant.present, avant.a_telecharger),
        (false, gma("contenu v1").len() as u64)
    );
    let mut vus = Vec::new();
    let t = b
        .lina
        .telecharger(ID, &mut |a| vus.push(a), &Annulation::nouvelle())
        .unwrap();
    assert_eq!(std::fs::read(&t.gma).unwrap(), gma("contenu v1"));
    assert!(!t.deja_present);
    assert_eq!(t.maj_le, b.base);
    assert!(vus
        .iter()
        .all(|a| a.phase == PhaseSteam::Telechargement && a.fait <= a.total));
    assert!(telecharger(&b.lina, ID).unwrap().deja_present);
    let apres = b.lina.telecharge_deja(ID).unwrap();
    assert_eq!(
        (apres.present, apres.a_telecharger, apres.chemin),
        (true, 0, Some(t.gma))
    );
}

#[test]
fn nouvelle_version_retelechargee() {
    let b = banc();
    telecharger(&b.lina, ID).unwrap();
    let maj_le = b.lina.publier_comme(&de(OMAR, "v2")).unwrap();
    assert!(!b.lina.telecharge_deja(ID).unwrap().present);
    let t = telecharger(&b.lina, ID).unwrap();
    assert_eq!((t.maj_le, t.deja_present), (maj_le, false));
    assert_eq!(std::fs::read(&t.gma).unwrap(), gma("contenu v2"));
}

#[test]
fn ancienne_version_jamais_acceptee() {
    let b = banc();
    b.lina.regler(|r| r.livraisons_en_retard = 2);
    b.lina.publier_comme(&de(OMAR, "v2")).unwrap();
    let t = telecharger(&b.lina, ID).unwrap();
    assert_eq!(
        std::fs::read(&t.gma).unwrap(),
        gma("contenu v2"),
        "Steam a fini par livrer la bonne"
    );

    b.lina.regler(|r| r.livraisons_en_retard = 50);
    b.lina.publier_comme(&de(OMAR, "v3")).unwrap();
    assert_eq!(
        telecharger(&b.lina, ID).unwrap_err().code,
        Code::SteamIndisponible
    );
}

#[test]
fn ancienne_version_que_steam_croit_a_jour() {
    let b = banc();
    telecharger(&b.lina, ID).unwrap();
    b.lina.regler(|r| {
        r.mise_a_jour_ignoree = true;
        r.livraisons_en_retard = 50;
    });
    b.lina.publier_comme(&de(OMAR, "v2")).unwrap();
    assert!(!b.lina.telecharge_deja(ID).unwrap().present);
    assert_eq!(
        telecharger(&b.lina, ID).unwrap_err().code,
        Code::SteamIndisponible
    );
}

#[test]
fn ancien_format_decompresse() {
    let b = banc();
    b.lina
        .modifier_item(ID, |i| i.ancien_format = true)
        .unwrap();
    let t = telecharger(&b.lina, ID).unwrap();
    assert_eq!(std::fs::read(&t.gma).unwrap(), gma("contenu v1"));
    assert_eq!(t.gma.extension().unwrap(), "gma");
}

#[test]
fn telechargement_annule() {
    let b = banc();
    b.lina.regler(|r| r.debit = Some(1));
    let annulation = Annulation::nouvelle();
    let copie = annulation.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        copie.annuler();
    });
    let e = b
        .lina
        .telecharger(ID, &mut |_| {}, &annulation)
        .unwrap_err();
    assert_eq!(e.code, Code::Annule);
}

#[test]
fn pannes_de_telechargement() {
    for (effet, attendu) in [
        (Effet::Fige, Code::SteamDelai),
        (Effet::Resultat(15), Code::SteamAcces),
        (Effet::Resultat(53), Code::TelechargementAbime),
        (Effet::FermerSteam(None), Code::SteamFerme),
        (Effet::Resultat(9_999), Code::SteamRefus),
    ] {
        let b = banc();
        b.panne(Operation::Telecharger, 3, effet.clone());
        assert_eq!(
            telecharger(&b.lina, ID).unwrap_err().code,
            attendu,
            "{effet:?}"
        );
    }
}

#[test]
fn le_jeu_ouvert_garde_son_fichier() {
    let b = banc();
    b.panne(Operation::Telecharger, 3, Effet::Resultat(33));
    let e = telecharger(&b.lina, ID).unwrap_err();
    assert_eq!(
        (e.code, e.phrase()),
        (Code::SteamVerrou, "steam_verrou_jeu")
    );

    let b = banc();
    b.panne(Operation::Publier, 3, Effet::Resultat(33));
    let e = b.lina.publier(&b.envoi("v2"), &mut |_| {}).unwrap_err();
    assert_eq!(e.phrase(), "steam_verrou");
}

#[test]
fn telechargement_fini_sans_reponse() {
    let b = banc();
    b.panne(Operation::Telecharger, 1, Effet::ReponsePerdue);
    let t = telecharger(&b.lina, ID).unwrap();
    assert_eq!(std::fs::read(&t.gma).unwrap(), gma("contenu v1"));
}

#[test]
fn telechargement_repris_apres_coupure() {
    let b = banc();
    b.panne(
        Operation::Telecharger,
        4,
        Effet::FermerSteam(Some(Duration::from_millis(50))),
    );
    let mut etapes = Vec::new();
    let t = telecharger_avec_reprises(
        &b.lina,
        ID,
        &Politique::courte(),
        &Annulation::nouvelle(),
        &mut |e| etapes.push(e),
    )
    .unwrap();
    assert_eq!(t.maj_le, b.base);
    assert!(etapes
        .iter()
        .any(|e| matches!(e, Etape::EnPause(_) | Etape::Attente { .. })));
}

#[test]
fn autre_chose_qu_un_addon_refuse() {
    let b = banc();
    b.lina.ajouter_collection(20, "Mes Contents", LINA).unwrap();
    assert_eq!(
        telecharger(&b.lina, 20).unwrap_err().code,
        Code::LienInvalide
    );
    b.lina.modifier_item(ID, |i| i.banni = true).unwrap();
    assert_eq!(telecharger(&b.lina, ID).unwrap_err().code, Code::SteamAcces);
}

#[test]
fn raisons_de_l_absence() {
    let b = banc();
    b.lina.fermer_steam();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(b.lina.etat().raison, Some(Raison::Ferme));
    assert_eq!(b.lina.detail(ID).unwrap_err().code, Code::SteamFerme);

    b.lina.regler(|r| r.jeu_absent = true);
    b.lina.rouvrir_steam();
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(b.lina.etat().raison, Some(Raison::JeuAbsent));
    assert_eq!(b.lina.detail(ID).unwrap_err().code, Code::SteamJeuAbsent);

    b.lina.regler(|r| r.jeu_absent = false);
    pret(&b.lina);
    assert_eq!(b.lina.etat().raison, None);
    assert!(b.lina.derniere_erreur().is_none());
    assert!(b.lina.detail(ID).is_ok(), "reconnexion sans rien faire");

    b.lina.couper_reseau();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(b.lina.etat().raison, Some(Raison::HorsLigne));
    assert_eq!(b.lina.detail(ID).unwrap_err().code, Code::SteamHorsLigne);
    b.lina.retablir_reseau();
    pret(&b.lina);
}

#[test]
fn steam_ouvert_apres_l_outil() {
    let dossier = tempfile::tempdir().unwrap();
    let premier = steam::AtelierSimule::ouvrir(
        dossier.path(),
        LINA,
        Reglages::default(),
        Delais {
            reconnexion: Duration::from_millis(30),
            ..Delais::courts()
        },
    )
    .unwrap();
    premier.fermer_steam();
    let tardif = premier.pour(OMAR);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(tardif.etat().raison, Some(Raison::Ferme));
    premier.rouvrir_steam();
    pret(&tardif);
    assert_eq!(tardif.etat().steam_id, Some(OMAR));
}
