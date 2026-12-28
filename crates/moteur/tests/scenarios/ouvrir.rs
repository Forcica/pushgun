use super::coupures::tuer_quand;
use super::creer::{boss_en_ligne, chemin_du_boss, dossier_du_boss};
use super::liens::va_avec;
use crate::commun::*;
use coeur::types::{Choix, Content, Etat, Garder, OrigineLien, Phase, Sens};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};
use steam::simule::Reglages as Simulation;

tests! {
    vingt_trois_addons
    premier_lancement
    changer_de_nom
    changer_de_nom_apres_une_panne
    avancement_des_dossiers
    refus_de_steam_au_premier_lancement
    la_langue_des_phrases
    sauvegardes_hors_des_donnees
}

fn vingt_trois_addons() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let debut = Instant::now();
    let liste = lies(&m);
    assert!(debut.elapsed() < Duration::from_millis(200));
    assert_eq!(liste.len(), 23);
    let inconnus = liste.iter().filter(|c| c.etat == Etat::Inconnu).count();
    let a_verifier = liste.iter().filter(|c| c.etat == Etat::Verification);
    assert_eq!((inconnus, a_verifier.count()), (2, 21));

    m.verifier(None).unwrap();
    assert_eq!(b.sortie.contents().len(), 23, "une nouvelle par ligne");
    let etat = |n| b.content(&m, n).etat;
    for (numero, attendu) in [
        (1, Etat::AJour),
        (5, Etat::APublier),
        (11, Etat::APublier),
        (9, Etat::ARecuperer),
        (17, Etat::ARecuperer),
        (13, Etat::Inconnu),
        (23, Etat::Inconnu),
        (25, Etat::AJour),
    ] {
        assert_eq!(etat(numero), attendu, "Content {numero}");
    }
    let six = b.content(&m, 6);
    assert_eq!(six.etat, Etat::RecupererPuisPublier);
    assert_eq!(six.conflits, None);
    let neuf = b.content(&m, 9);
    assert!(neuf.a_recuperer > Some(0) && neuf.a_telecharger > Some(0));
    assert_eq!(
        neuf.auteur.as_deref(),
        b.fiche_en_ligne(9).map(|f| f.auteur).as_deref()
    );
    assert_eq!(neuf.nom, "Outils de jardin");
    assert_eq!(Path::new(neuf.dossier.as_ref().unwrap()), b.dossier(9));
    let noms: Vec<String> = lies(&m).into_iter().map(|c| c.nom).collect();
    assert_eq!(noms[..3], ["Animations", "Bruitages", "Chapeaux de paille"]);
    assert_eq!(
        m.atelier().pid_enfant(),
        None,
        "Steam est rendu après la vérification"
    );
    m.fermer();

    let m = b.ouvrir();
    let garde = b.content(&m, 9);
    assert_eq!(
        (garde.etat, garde.a_recuperer),
        (Etat::Verification, neuf.a_recuperer)
    );
    assert!(m.historique(&b.id(9)).unwrap().len() >= 4);
    m.fermer();
}

fn avancement_des_dossiers() {
    let b = Banc::neuf();
    let m = b.ouvrir();
    let dossiers = m.demarrage().reglages.dossiers;
    let raconte = |lus: Vec<coeur::types::AvancementDossiers>, attendu: u32| {
        let (dernier, debut) = lus.split_last().expect("au moins un");
        assert_eq!((dernier.fait, dernier.total), (attendu, attendu));
        assert_eq!(dernier.dossier, None);
        let comptes: Vec<_> = debut.iter().filter(|a| a.total > 0).collect();
        let faits: Vec<u32> = comptes.iter().map(|a| a.fait).collect();
        assert_eq!(faits, (0..attendu).collect::<Vec<_>>());
        let noms: BTreeSet<_> = comptes.iter().map(|a| a.dossier.clone().unwrap()).collect();
        assert_eq!(noms.len(), attendu as usize, "un nom par dossier");
        assert!(noms.iter().all(|nom| !nom.contains(['/', '\\'])));
    };
    let liens = m.proposer_liens(&dossiers, None).unwrap();
    let lus = b.sortie.lectures();
    assert_eq!((lus[0].fait, lus[0].total), (0, 0), "avant même de compter");
    assert!(lus[0].dossier.is_some());
    raconte(lus, 23);

    let choisis: Vec<_> = liens
        .into_iter()
        .filter(|l| l.id.is_some() && l.dossier.is_some())
        .collect();
    m.enregistrer_liens(choisis).unwrap();
    let lus = b.sortie.lectures();
    if cfg!(windows) {
        assert!(lus.is_empty(), "déjà lus, rien n'a changé : {lus:?}");
        b.ecrire(1, "lua/neuf.lua", b"-- neuf");
        std::thread::sleep(Duration::from_millis(200));
        m.enregistrer_liens(vec![b.lien(1), b.lien(2)]).unwrap();
        raconte(b.sortie.lectures(), 1);
    } else {
        raconte(lus, 23);
    }
    m.fermer();
    let journal = fs::read_to_string(m.journal().chemin()).unwrap();
    for etape in [
        "folders read, ",
        "account list, ",
        "matching ",
        " links saved",
    ] {
        let ligne = journal.lines().find(|l| l.contains(etape));
        assert!(
            ligne.is_some_and(|l| l.ends_with(" ms")),
            "{etape} : {journal}"
        );
    }
    for prive in ["Mes Contents", "Animations", "animations"] {
        assert!(!journal.contains(prive), "{prive} : {journal}");
    }
}

fn refus_de_steam_au_premier_lancement() {
    let b = Banc::neuf();
    b.regler(Simulation {
        jeu_absent: true,
        ..Simulation::default()
    });
    let m = b.ouvrir();
    let dossiers = b.dossiers();
    let refus = m.proposer_liens(&dossiers, None).unwrap_err();
    assert_eq!(refus.code, "steam_jeu_absent");
    m.fermer();
}

pub(super) fn premier_lancement() {
    let b = Banc::neuf();
    let m = b.ouvrir();
    let depart = m.demarrage();
    assert!(depart.premier_lancement);
    assert_eq!(depart.nom, OUTIL);
    let trouves = depart.reglages.dossiers.clone();
    assert_eq!(trouves, b.dossiers(), "d'après l'ancien outil");
    let liens = m.proposer_liens(&trouves, None).unwrap();
    let dossiers: Vec<_> = liens.iter().filter(|l| l.dossier.is_some()).collect();
    assert_eq!(
        dossiers.len(),
        23,
        "ni les dossiers mis de côté, ni le vide"
    );
    let relies = dossiers.iter().filter(|l| l.id.is_some()).count();
    assert_eq!(relies, 23);
    let origine = |n| {
        let lien = dossiers.iter().find(|l| va_avec(l, &b.dossier(n)));
        lien.unwrap().origine
    };
    assert_eq!(origine(1), OrigineLien::Gmpublisher);
    assert_eq!(origine(21), OrigineLien::Titre, "absent de l'ancien outil");
    let vide = b.dossier(15).display().to_string();
    let quinze = m.proposer_liens(&[vide], None).unwrap().remove(0);
    assert!(quinze.vide && quinze.id.is_none());
    assert_eq!(quinze.nom, "15 brouillon");

    assert_eq!(
        m.lire_reglages().dossiers,
        trouves,
        "gardé sans que l'interface le renvoie"
    );
    let choisis: Vec<_> = liens
        .into_iter()
        .filter(|l| l.id.is_some() && l.dossier.is_some())
        .collect();
    m.enregistrer_liens(choisis).unwrap();
    assert!(!m.demarrage().premier_lancement);
    let photos: Vec<_> = (1..=25)
        .filter(|n| b.a_un_item(*n))
        .map(|n| b.photo(n))
        .collect();
    let contents = lies(&m);
    assert!(
        contents.iter().all(|c| c.etat == Etat::Inconnu),
        "{contents:#?}"
    );
    m.publier(vec![b.demande(5, "Trop tôt")]).unwrap();
    let refus = b.attendre(&m)[0].erreur.clone().unwrap();
    assert_eq!(refus.code, "jamais_compare");

    m.comparer(contents.iter().map(|c| c.id.clone()).collect())
        .unwrap();
    let ordre: Vec<u64> = m
        .lister_taches()
        .iter()
        .filter(|t| t.sens == Sens::Comparer)
        .map(|t| b.item(b.numero(&t.id)).versions.last().unwrap().taille)
        .collect();
    assert!(
        ordre.windows(2).all(|p| p[0] <= p[1]),
        "du plus petit au plus gros"
    );
    b.attendre_tout(&m);
    let etats: Vec<_> = lies(&m);
    let compte = |etat| etats.iter().filter(|c| c.etat == etat).count();
    assert_eq!(compte(Etat::ATrancher), 5, "{etats:#?}");
    assert_eq!(compte(Etat::AJour), 18);
    let apres: Vec<_> = (1..=25)
        .filter(|n| b.a_un_item(*n))
        .map(|n| b.photo(n))
        .collect();
    assert_eq!(apres, photos, "aucun fichier ne change sans réponse");

    let garder = |n: u32, garder: Garder| {
        let id = b.id(n);
        let c = m.changements(&id).unwrap();
        let mut chemins: BTreeSet<String> = c.dossier.iter().map(|c| c.chemin.clone()).collect();
        chemins.extend(c.workshop.unwrap().iter().map(|c| c.chemin.clone()));
        let miens = b.fichiers(n);
        let en_ligne = b.chemins_en_ligne(n);
        let choix = chemins
            .into_iter()
            .map(|chemin| Choix {
                garder: if miens.contains(&chemin) && !en_ligne.contains(&chemin) {
                    Garder::Mien
                } else {
                    garder
                },
                chemin,
            })
            .collect();
        m.resoudre(&id, choix).unwrap();
        b.content(&m, n)
    };
    let avant = b.photo(5);
    let cinq = garder(5, Garder::Mien);
    assert_eq!((cinq.etat, b.photo(5)), (Etat::APublier, avant));
    assert_eq!(cinq.decoches, 1, "le fichier seulement en ligne y reste");
    assert_eq!(garder(9, Garder::Leur).etat, Etat::AJour);
    m.fermer();
}

fn sauvegardes_hors_des_donnees() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.recuperer(vec![b.id(9), b.id(17)]).unwrap();
    b.attendre(&m);
    let dossier = m.dossier_des_sauvegardes().unwrap();
    assert!(dossier.ends_with("Essai Backups"));
    assert!(!dossier.starts_with(b.donnees()));
    assert!(!b.donnees().join("sauvegardes").exists());
    m.fermer();
    drop(m);
    fs::remove_dir_all(b.donnees()).unwrap();
    assert!(fs::read_dir(dossier).unwrap().count() > 0);
}

fn la_langue_des_phrases() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    b.ecrire(5, "materials/neuve.png", b"png");
    let note = |m: &moteur::Moteur| m.changements(&b.id(5)).unwrap().note_proposee;
    let choisir = |m: &moteur::Moteur, code: Option<&str>| {
        let mut reglages = m.lire_reglages();
        reglages.langue = code.map(str::to_owned);
        m.ecrire_reglages(reglages)
    };
    assert_eq!(m.demarrage().langue_systeme, "fr");
    assert_eq!(m.lire_reglages().langue, None);
    m.verifier(None).unwrap();
    assert!(note(&m).starts_with("Ajoute "), "{}", note(&m));
    choisir(&m, Some("en")).unwrap();
    assert!(note(&m).starts_with("Add "), "{}", note(&m));
    let refus = choisir(&m, Some("xx")).unwrap_err();
    assert_eq!(refus.code, "inattendu");
    assert_eq!(m.lire_reglages().langue.as_deref(), Some("en"));
    m.fermer();
    assert_eq!(
        moteur::stockage::langue_gardee(&b.donnees()),
        coeur::Langue::nommee("en")
    );
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert!(note(&m).starts_with("Add "));
    m.publier(vec![b.demande(5, "Note")]).unwrap();
    b.attendre(&m);
    assert!(b.sortie.lots()[0].contains("1 content pack is online."));
    choisir(&m, None).unwrap();
    assert_eq!(m.langue().code(), "fr");
    m.fermer();
}

// ─── Changer de nom ──────────────────────────────────────────────────────────────────────────────

fn changer_de_nom() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let ancien = b.photo(9);
    m.recuperer(vec![b.id(9)]).unwrap();
    m.publier(vec![b.demande(5, "Avant")]).unwrap();
    m.comparer(vec![b.id(13)]).unwrap();
    b.attendre_tout(&m);
    let decoche = m.changements(&b.id(11)).unwrap().dossier[0].chemin.clone();
    m.cocher(&b.id(11), std::slice::from_ref(&decoche), false)
        .unwrap();
    let mut reglages = m.lire_reglages();
    reglages.jours_sauvegarde = 77;
    m.ecrire_reglages(reglages).unwrap();
    let vue = |m: &moteur::Moteur| {
        let historiques: Vec<_> = lies(m)
            .iter()
            .map(|c| m.historique(&c.id).unwrap())
            .collect();
        let doutes = m.changements(&b.id(11)).unwrap();
        let contents = m.lister_contents().into_iter().map(sans_vignettes);
        let contents: Vec<Content> = contents.collect();
        (contents, historiques, doutes, m.lire_reglages())
    };
    m.verifier(None).unwrap();
    let avant = vue(&m);
    let ouvert = b.renommer("Neuf").map(drop).unwrap_err();
    assert_eq!(ouvert.code, "ancien_outil_ouvert");
    m.fermer();
    let vieilles = b.sauvegardes();

    let tenu = b.renommer("Neuf").unwrap();
    assert!(tenu.fait.is_some());
    let m = b.ouvrir();
    let depart = m.demarrage();
    assert_eq!(
        (depart.nom.as_str(), depart.premier_lancement),
        ("Neuf", false)
    );
    m.verifier(None).unwrap();
    assert_eq!(vue(&m), avant);

    let vues = m.dossier_des_sauvegardes().unwrap();
    assert_eq!(vues, b.sauvegardes());
    assert_ne!(vues, vieilles);
    let gardees = photo_brute(&vues);
    assert!(!gardees.is_empty() && gardees == photo_brute(&vieilles));
    let remplaces = ancien
        .iter()
        .filter(|(chemin, octets)| b.photo(9).get(*chemin) != Some(octets));
    for (chemin, octets) in remplaces {
        let garde = |(c, o): (&String, &Vec<u8>)| c.ends_with(chemin) && o == octets;
        assert!(gardees.iter().any(garde), "{chemin}");
    }

    let version = b.version(11);
    m.publier(vec![b.demande(11, "Après")]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert_eq!(b.version(11), version + 1);
    let fiche = b.fiche_en_ligne(11).unwrap();
    assert_eq!(
        fiche.historique.len() as u32,
        version + 1,
        "l'historique continue"
    );
    m.fermer();
    assert_eq!(
        photo_brute(&vieilles),
        gardees,
        "l'ancien dossier n'a pas bougé"
    );
}

fn changer_de_nom_apres_une_panne() {
    let attendre_l_enfant = |b: &Banc| {
        let debut = Instant::now();
        let mut refus = 0;
        loop {
            match b.renommer("Neuf") {
                Ok(tenu) => return (tenu, refus),
                Err(e) => assert_eq!(e.code, "ancien_outil_envoie"),
            }
            refus += 1;
            assert!(debut.elapsed() < Duration::from_secs(60));
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let lent = |debit| Simulation {
        debit: Some(debit),
        ..Simulation::default()
    };
    let b = Banc::installe();
    let avant = b.version(5);
    b.regler(lent(60_000));
    tuer_quand(&b, &format!("publier:{}", b.id(5)), |ligne| {
        ligne.starts_with("Steam ") && ligne != "Steam 0"
    });
    let (_tenu, refus) = attendre_l_enfant(&b);
    assert!(refus > 0, "l'enfant travaillait encore");
    let m = b.ouvrir();
    m.demarrage();
    let journal = fs::read_to_string(m.journal().chemin()).unwrap();
    assert!(!journal.contains("without a folder"), "{journal}");
    assert_eq!(b.content(&m, 5).base_version, Some(avant + 1));
    m.verifier(None).unwrap();
    assert_eq!(b.version(5), avant + 1, "une seule fois");
    assert_eq!(b.content(&m, 5).etat, Etat::AJour);
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();

    let b = Banc::installe();
    dossier_du_boss(&b);
    let numeros = b.demo.atelier.numeros();
    b.regler(lent(2_000));
    tuer_quand(&b, &format!("creer:{}", chemin_du_boss(&b)), |ligne| {
        ligne.starts_with("Steam ") && ligne != "Steam 0"
    });
    let (_tenu, _) = attendre_l_enfant(&b);
    let m = b.ouvrir();
    m.demarrage();
    m.verifier(None).unwrap();
    boss_en_ligne(&b, &m, &numeros);
    m.fermer();
}
