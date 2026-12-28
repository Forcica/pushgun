use super::liens::va_avec;
use crate::commun::*;
use coeur::types::{
    Content, DemandeEnvoi, Etat, ModificationFiche, OrigineLien, Phase, Visibilite,
};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::demo::{EtatDemo, OMAR};
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    la_fiche_d_un_content
    ce_que_l_interface_attend
    la_demonstration
    la_demonstration_est_a_l_heure
}

fn ce_que_l_interface_attend() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let dits: BTreeSet<String> = b.sortie.contents().into_iter().map(|c| c.id).collect();
    for content in lies(&m) {
        assert!(dits.contains(&content.id));
        assert_ne!(content.etat, Etat::Verification, "{}", content.nom);
    }

    let id = b.id(5);
    b.ecrire(5, "lua/autorun/essai.lua", b"-- un");
    m.verifier(None).unwrap();
    let (avant, liste) = (b.content(&m, 5), m.changements(&id).unwrap().dossier);
    b.sortie.vider();
    std::thread::sleep(Duration::from_millis(20));
    b.ecrire(5, "lua/autorun/essai.lua", b"-- de");
    m.verifier(None).unwrap();
    let nombres = |c: Content| Content {
        modifie_ici: None,
        ..sans_vignettes(c)
    };
    assert_eq!(nombres(b.content(&m, 5)), nombres(avant));
    assert!(b.sortie.contents().iter().any(|c| c.id == id));
    assert_ne!(m.changements(&id).unwrap().dossier, liste, "l'empreinte");

    let finir = |m: &std::sync::Arc<moteur::Moteur>, numero: u32, attendue: Phase| {
        let tache = b.attendre_tout(m).pop().unwrap();
        assert_eq!(tache.phase, attendue);
        assert!(b.sortie.content_avant_la_fin(&tache), "{tache:?}");
        let dernier = b
            .sortie
            .contents()
            .into_iter()
            .rfind(|c| c.id == b.id(numero));
        assert_eq!(
            sans_vignettes(dernier.unwrap()),
            sans_vignettes(b.content(m, numero))
        );
        b.sortie.vider();
    };
    b.sortie.vider();
    m.publier(vec![b.demande(5, "Note")]).unwrap();
    finir(&m, 5, Phase::Fini);
    assert_eq!(b.content(&m, 5).a_publier, 0);
    b.publier_comme(OMAR, "Omar", 5);
    m.verifier(None).unwrap();
    b.sortie.vider();
    m.comparer(vec![id.clone()]).unwrap();
    finir(&m, 5, Phase::Fini);
    m.recuperer(vec![id.clone()]).unwrap();
    finir(&m, 5, Phase::Fini);
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    b.ecrire(8, "models/anims/neuve.mdl", b"IDST neuve");
    m.verifier(None).unwrap();
    b.publier_comme(OMAR, "Omar", 8);
    b.sortie.vider();
    m.publier(vec![b.demande(8, "Trop tard")]).unwrap();
    finir(&m, 8, Phase::Bloque);

    let efface = b.fichiers(1).into_iter().next().unwrap();
    fs::remove_file(b.dossier(1).join(&efface)).unwrap();
    m.verifier(None).unwrap();
    let un = b.id(1);
    for _ in 0..2 {
        m.cocher(&un, std::slice::from_ref(&efface), false).unwrap();
        let vu = m.changements(&un).unwrap().dossier;
        assert!(vu.iter().any(|c| c.chemin == efface && !c.coche));
        assert_eq!(b.content(&m, 1).a_publier, 0);
    }

    let long = ModificationFiche {
        titre: Some("é".repeat(100)),
        ..ModificationFiche::default()
    };
    let titre = m.modifier_fiche(&id, long).unwrap().titre;
    assert!(titre.len() <= 128 && titre.chars().all(|c| c == 'é'));
    m.fermer();
}

fn la_fiche_d_un_content() {
    for page_change_la_date in [false, true] {
        let b = Banc::installe();
        b.regler(Simulation {
            page_change_la_date,
            ..Simulation::default()
        });
        let m = b.ouvrir();
        m.verifier(None).unwrap();
        assert_eq!(b.content(&m, 1).etat, Etat::AJour);
        let (id, versions) = (b.id(1), b.nombre_de_versions(1));
        let avant = m.lire_fiche(&id).unwrap();
        let en_ligne = b.item(1);
        assert_eq!(avant.titre, en_ligne.titre);
        assert_eq!(avant.taille, en_ligne.versions.last().unwrap().taille);
        let photo = b.empreinte();
        let voulue = ModificationFiche {
            titre: Some("Neuf".into()),
            etiquettes: Some(vec!["map".into()]),
            visibilite: Some(Visibilite::Amis),
            image: None,
        };
        let apres = m.modifier_fiche(&id, voulue).unwrap();
        assert_eq!(
            (apres.titre.as_str(), apres.visibilite),
            ("Neuf", Visibilite::Amis)
        );
        assert!(apres.etiquettes.iter().any(|e| e == "map"));
        assert_eq!(apres.maj_le != avant.maj_le, page_change_la_date);
        for _ in 0..2 {
            let vu = b.content(&m, 1);
            assert_eq!((vu.etat, vu.nom.as_str()), (Etat::AJour, "Neuf"));
            assert!(!vu.hors_outil && vu.erreur.is_none());
            m.verifier(None).unwrap();
        }
        assert_eq!(b.nombre_de_versions(1), versions, "aucune version de plus");
        assert_eq!(b.empreinte(), photo, "le dossier ne change pas");

        let titre = ModificationFiche {
            titre: Some("Encore".into()),
            ..ModificationFiche::default()
        };
        let apres = m.modifier_fiche(&id, titre).unwrap();
        assert_eq!(apres.visibilite, Visibilite::Amis);
        assert!(apres.etiquettes.iter().any(|e| e == "map"));

        m.fermer();
        let m = b.ouvrir();
        b.ecrire(1, "lua/neuf.lua", b"-- neuf");
        m.verifier(None).unwrap();
        assert_eq!(b.content(&m, 1).etat, Etat::APublier);
        m.publier(vec![b.demande(1, "Après la fiche")]).unwrap();
        assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
        assert_eq!(b.nombre_de_versions(1), versions + 1);
        assert_eq!(b.item(1).titre, "Encore", "publier ne touche pas au titre");

        b.publier_comme(OMAR, "Omar", 1);
        let titre = ModificationFiche {
            titre: Some("Toujours".into()),
            ..ModificationFiche::default()
        };
        m.modifier_fiche(&id, titre).unwrap();
        let vu = b.content(&m, 1);
        assert_eq!(vu.etat, Etat::ARecuperer, "{vu:?}");
        m.fermer();
    }

    let b = Banc::installe();
    let m = b.ouvrir();
    m.retirer_lien(&b.id(7)).unwrap();
    m.verifier(None).unwrap();
    let nom = |m: &moteur::Moteur| {
        let contents = m.lister_contents();
        let sept = contents.into_iter().find(|c| c.id == b.id(7)).unwrap();
        (sept.etat, sept.nom)
    };
    let neuf = |titre: &str| ModificationFiche {
        titre: Some(titre.into()),
        ..ModificationFiche::default()
    };
    m.modifier_fiche(&b.id(7), neuf("Ambiances")).unwrap();
    assert_eq!(nom(&m), (Etat::Distant, "Ambiances".to_owned()));

    let refus = |id: &str, voulue| m.modifier_fiche(id, voulue).unwrap_err();
    let image = ModificationFiche {
        image: Some(b.racine().join("absente.png").display().to_string()),
        ..ModificationFiche::default()
    };
    assert_eq!(refus(&b.id(5), image).code, "image_refusee");
    assert_eq!(refus("x", neuf("X")).code, "lien_invalide");
    let absente = refus("999", neuf("X"));
    assert_eq!(absente.code, "steam_introuvable");
    assert_eq!(absente.valeurs["nom"], "999".into());
    assert_eq!(refus(&b.id(5), neuf("  ")).code, "inattendu");
    assert_eq!(
        m.atelier().pid_enfant(),
        None,
        "GMod n'est plus « en cours »"
    );
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Modifier, 3, Effet::Resultat(15)));
    let interdit = refus(&b.id(5), neuf("X"));
    assert_eq!(interdit.code, "steam_acces_fiche");
    assert_eq!(interdit.technique.as_deref(), Some("Steam result 15"));
    assert!(b.content(&m, 5).peut_publier, "publier n'a pas été refusé");
    m.fermer();

    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.publier(vec![b.demande(5, "En cours")]).unwrap();
    b.jusqu_a(&m, |t| t.iter().any(|t| t.phase == Phase::Steam));
    for (numero, code) in [(5, "deja_en_cours"), (8, "envoi_en_cours")] {
        let refus = m.modifier_fiche(&b.id(numero), neuf("X"));
        assert_eq!(refus.unwrap_err().code, code);
    }
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert_ne!(b.item(5).titre, "X");
    m.fermer();
}

fn la_demonstration() {
    let bac = tempfile::tempdir().unwrap();
    let ouvrir = |premier: bool| {
        let modes = moteur::demo::Modes {
            premier,
            lecture: false,
        };
        let texte = |c: &Path| c.display().to_string();
        let demo = moteur::demo::preparer(bac.path(), modes, Simulation::default(), "Essai", texte);
        let demo = demo.unwrap();
        let sortie = Arc::new(Ecoute::default());
        let m = moteur::Moteur::ouvrir(demo.options, sortie.clone()).unwrap();
        (m, demo.demo, sortie)
    };

    let (m, demo, _) = ouvrir(true);
    let depart = m.demarrage();
    let voulus: Vec<String> = demo
        .dossiers
        .iter()
        .map(|d| d.display().to_string())
        .collect();
    assert_eq!(depart.reglages.dossiers, voulus);
    let liens = m.proposer_liens(&voulus, None).unwrap();
    assert_eq!(liens.len(), demo.addons.len());
    let mut origines = Vec::new();
    for addon in &demo.addons {
        let id = addon.id.map(|id| id.to_string());
        let lien = liens.iter().find(|l| {
            l.id == id
                && match &addon.dossier {
                    Some(dossier) => va_avec(l, dossier),
                    None => l.dossier.is_none(),
                }
        });
        let lien = lien.unwrap_or_else(|| panic!("{} : {liens:#?}", addon.titre));
        if id.is_some() {
            assert_eq!(lien.nom, addon.titre);
        }
        origines.push(lien.origine);
    }
    for origine in [OrigineLien::Contenu, OrigineLien::Titre] {
        assert_eq!(origines.iter().filter(|o| **o == origine).count(), 1);
    }
    m.fermer();
    drop(m);

    let (m, demo, sortie) = ouvrir(false);
    m.verifier(None).unwrap();
    for addon in &demo.addons {
        let (Some(id), Some(_)) = (addon.id, &addon.dossier) else {
            continue;
        };
        let liste = lies(&m);
        let c = liste.iter().find(|c| c.id == id.to_string()).unwrap();
        let attendu = match addon.etat {
            EtatDemo::AJour => Etat::AJour,
            EtatDemo::APublier => Etat::APublier,
            EtatDemo::ARecuperer => Etat::ARecuperer,
            EtatDemo::Conflit => Etat::RecupererPuisPublier,
            _ => Etat::Inconnu,
        };
        assert_eq!((c.etat, &c.erreur), (attendu, &None), "{}", addon.titre);
    }
    let mut vus: BTreeSet<String> = BTreeSet::new();
    for addon in &demo.addons {
        let (Some(id), Some(dossier)) = (addon.id, &addon.dossier) else {
            continue;
        };
        for chemin in photo_brute(dossier).into_keys() {
            let apercu = m.apercu(&id.to_string(), &chemin, coeur::types::Cote::Dossier);
            let Ok(apercu) = apercu else {
                panic!("{chemin} : {apercu:?}");
            };
            if chemin.ends_with(".mdl") {
                assert!(!apercu.modele.unwrap().materiaux.is_empty(), "{chemin}");
            }
            assert_eq!(apercu.onde.is_some(), chemin.ends_with(".wav"));
            vus.extend(apercu.format);
        }
    }
    assert_eq!(Vec::from_iter(vus), ["DXT5", "MDL 48", "PNG", "WAV"]);
    let debut = Instant::now();
    while sortie.images().len() < 10 {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "{:?}",
            sortie.images()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let sans: Vec<String> = lies(&m)
        .into_iter()
        .filter(|c| c.image.is_none())
        .map(|c| c.nom)
        .collect();
    assert_eq!(sans, ["Végétation"]);

    let armes = demo.addons[0].id.unwrap().to_string();
    let proposee = m.doublons(&armes).unwrap().proposee.unwrap();
    assert_eq!(proposee.item, steam::demo::COLLECTION.to_string());
    let vus = m.regler_collection(&armes, Some(proposee.item)).unwrap();
    assert_eq!(vus.collection.as_ref().unwrap().contents, proposee.contents);
    let genres = |liste: &[coeur::types::Doublon]| -> Vec<String> {
        let genres = liste.iter().map(|d| format!("{:?}", d.genre));
        Vec::from_iter(BTreeSet::from_iter(genres))
    };
    assert_eq!(genres(&vus.liste), ["Copie", "Different", "Identique"]);
    assert_eq!((vus.illisibles.len(), vus.liste.len()), (2, 7), "{vus:#?}");
    assert!(vus.a_telecharger.iter().any(|m| m.titre == "Vitrines"));
    m.chercher_doublons(&armes, true).unwrap();
    while m.lister_taches().iter().any(|t| t.phase != Phase::Fini) {
        std::thread::sleep(Duration::from_millis(5));
    }
    let apres = m.doublons(&armes).unwrap();
    assert!(apres.a_telecharger.is_empty() && apres.liste.len() > vus.liste.len());
    m.fermer();
}

fn la_demonstration_est_a_l_heure() {
    let bac = tempfile::tempdir().unwrap();
    let modes = moteur::demo::Modes::default();
    let texte = |c: &Path| c.display().to_string();
    let rythme = moteur::demo::rythme_humain();
    let demo = moteur::demo::preparer(bac.path(), modes, rythme, "Essai", texte).unwrap();
    let m = moteur::Moteur::ouvrir(demo.options, Arc::new(Ecoute::default())).unwrap();
    m.verifier(None).unwrap();
    let pret = lies(&m).into_iter().find(|c| c.etat == Etat::APublier);
    let id = pret.unwrap().id;
    let demande = DemandeEnvoi {
        id: id.clone(),
        chemins: None,
        exclure: Vec::new(),
        note: "Essai".to_owned(),
        discord: false,
        retraits_confirmes: false,
    };
    m.publier(vec![demande]).unwrap();
    let debut = Instant::now();
    while m.travaille() {
        assert!(debut.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(50));
    }
    let version = m.historique(&id).unwrap()[0].clone();
    assert_eq!(version.note, "Essai");
    let ecart = maintenant().abs_diff(version.date);
    assert!(ecart <= 60, "{ecart} s");
    m.fermer();
}
