use super::creer::boss;
use crate::commun::*;
use coeur::types::{Creation, Etat, OrigineLien, Phase};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::simule::{Effet, Operation, Panne};

tests! {
    plusieurs_dossiers
    contenu_reconnu
    trois_comptes_inventes
    liens_d_un_compte_bien_rempli
    lien_vers_le_mauvais_content
    lien_douteux_refait
    content_deja_lie_ailleurs
    quitter_le_dossier_commun
    telecharger_dans_le_dossier_commun
    dossier_ignore_puis_remis
}

// ─── Reconnaître ─────────────────────────────────────────────────────────────────────────────────

fn plusieurs_dossiers() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let ailleurs = b.racine_du_banc().join("Ailleurs");
    for (nom, chemin) in [
        ("lampe", "lua/autorun/lampe.lua"),
        ("carte", "maps/gm_a.bsp"),
        ("photos", "ete/plage.jpg"),
    ] {
        let fichier = ailleurs.join(nom).join(chemin);
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(fichier, "x").unwrap();
    }
    let texte = |c: &Path| c.display().to_string();
    let dossiers = |vus: &[String]| -> BTreeSet<String> {
        let liens = m.proposer_liens(vus, None).unwrap();
        let neufs = liens.into_iter().filter(|l| l.id.is_none());
        neufs.filter_map(|l| l.dossier).collect()
    };
    let deux = BTreeSet::from([
        texte(&ailleurs.join("lampe")),
        texte(&ailleurs.join("carte")),
    ]);
    assert_eq!(dossiers(&[texte(&ailleurs)]), deux);
    let vus = [
        texte(&ailleurs),
        texte(&ailleurs.join("lampe")),
        texte(b.racine()),
    ];
    assert_eq!(dossiers(&vus), deux);
    let un = BTreeSet::from([texte(&ailleurs.join("lampe"))]);
    assert_eq!(dossiers(&[texte(&ailleurs.join("lampe"))]), un);

    let liens = m.proposer_liens(&[texte(&ailleurs)], None).unwrap();
    let lies = liens
        .iter()
        .filter(|l| l.id.is_some() && l.dossier.is_some());
    assert_eq!(lies.count(), 23);
    let cinq = liens.iter().find(|l| l.id == Some(b.id(5))).unwrap();
    assert_eq!(cinq.dossier, Some(texte(&b.dossier(5))));

    for (vus, code) in [
        (vec![texte(&ailleurs.join("photos"))], "pas_de_content"),
        (vec![texte(&ailleurs.join("rien"))], "racine_absente"),
        (vec!["lampe".to_owned()], "dossier_absent"),
    ] {
        assert_eq!(
            m.proposer_liens(&vus, None).unwrap_err().code,
            code,
            "{vus:?}"
        );
    }
    assert_eq!(
        dossiers(&[texte(&ailleurs.join("rien")), texte(&ailleurs)]),
        deux
    );

    let mut reglages = m.lire_reglages();
    let voulus = [
        texte(b.racine()),
        format!("{}/", texte(&ailleurs)),
        texte(&ailleurs),
    ];
    reglages.dossiers = voulus.to_vec();
    m.ecrire_reglages(reglages.clone()).unwrap();
    assert_eq!(
        m.lire_reglages().dossiers.len(),
        2,
        "un seul des deux derniers"
    );
    reglages.dossiers = vec!["relatif".into()];
    assert_eq!(
        m.ecrire_reglages(reglages).unwrap_err().code,
        "dossier_absent"
    );
    assert_eq!(m.lire_reglages().dossiers.len(), 2);

    let lampe = coeur::types::LienPropose {
        dossier: Some(texte(&ailleurs.join("lampe"))),
        ..b.lien(25)
    };
    fs::rename(b.dossier(25), b.racine_du_banc().join("parti")).unwrap();
    m.enregistrer_liens(vec![lampe]).unwrap();
    fs::rename(&ailleurs, b.racine_du_banc().join("debranche")).unwrap();
    b.ecrire(1, "lua/neuf.lua", b"--");
    assert_eq!(m.verifier(None).unwrap_err().code, "racine_absente");
    assert_eq!(b.content(&m, 1).etat, Etat::APublier);
    assert_ne!(b.content(&m, 25).etat, Etat::DossierAbsent);
    m.fermer();
}

pub(super) fn lua(lot: &str, combien: usize) -> Vec<String> {
    (0..combien).map(|n| format!("lua/{lot}/{n}.lua")).collect()
}

fn contenu_reconnu() {
    let b = Banc::compte(&[(1_001, "Lampe"), (1_002, "Train"), (1_003, "Train (essai)")]);
    let essai = [lua("train", 300), lua("essai", 1)].concat();
    b.publier_fichiers(1_001, &lua("lampe", 20), true);
    b.publier_fichiers(1_002, &lua("train", 300), true);
    b.publier_fichiers(1_003, &essai, false);
    b.poser_addon("projet 12", &lua("lampe", 22));
    b.poser_addon("projet 13", &essai);
    b.poser_addon("projet 14", &lua("inconnu", 20));
    let m = b.ouvrir();
    let relier = || -> Vec<(Option<String>, OrigineLien)> {
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        let mut locaux: Vec<_> = liens.into_iter().filter(|l| l.dossier.is_some()).collect();
        locaux.sort_by(|a, b| a.dossier.cmp(&b.dossier));
        locaux.into_iter().map(|l| (l.id, l.origine)).collect()
    };
    let aucun = (None, OrigineLien::Aucune);
    let lampe = (Some("1001".to_owned()), OrigineLien::Contenu);
    assert_eq!(relier(), [lampe.clone(), aucun.clone(), aucun.clone()]);
    b.demo.atelier.installer(1_003).unwrap();
    assert_eq!(relier(), [lampe, aucun.clone(), aucun], "deux jumeaux");
    assert!(m.lister_taches().is_empty());

    m.atelier().dormir();
    let refus = Panne::nouvelle(Operation::Lire, 1, Effet::Resultat(2));
    m.atelier().programmer(refus);
    assert!(relier().iter().all(|(id, _)| id.is_none()));
    m.atelier().dormir();

    let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
    let surs = liens
        .into_iter()
        .filter(|l| l.dossier.is_some() && l.id.is_some());
    assert!(m.lire_reglages().dossiers.is_empty());
    m.enregistrer_liens(surs.collect()).unwrap();
    let garde = b.racine().join("projet 12").display().to_string();
    assert_eq!(
        m.lire_reglages().dossiers,
        [garde],
        "un addon lié est retenu"
    );
    m.comparer(vec!["1001".into()]).unwrap();
    b.attendre_tout(&m);
    let c = lies(&m).remove(0);
    assert_eq!((c.nom.as_str(), c.etat), ("Lampe", Etat::ATrancher));
    m.fermer();
}

fn trois_comptes_inventes() {
    let b = Banc::compte(&[(1, "Lampe tempête")]);
    b.publier_fichiers(1, &lua("lampe", 3), false);
    b.poser_addon("lampe-tempête", &lua("lampe", 3));
    b.ouvrir_et(|m| {
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        assert_eq!(liens.len(), 1);
        assert_eq!(
            (liens[0].id.as_deref(), liens[0].origine),
            (Some("1"), OrigineLien::Titre)
        );
        m.enregistrer_liens(liens).unwrap();
        m.comparer(vec!["1".into()]).unwrap();
        b.attendre_tout(m);
        assert_eq!(lies(m)[0].nom, "Lampe tempête");
    });

    let b = Banc::compte(&[]);
    b.poser_addon("ma carte", &["maps/gm_a.bsp".to_owned()]);
    b.ouvrir_et(|m| {
        let depart = m.demarrage();
        assert!(depart.premier_lancement && depart.reglages.dossiers.is_empty());
        assert!(m.proposer_liens(&[], None).unwrap().is_empty());
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        assert_eq!(liens.len(), 1);
        assert_eq!((liens[0].nom.as_str(), &liens[0].id), ("ma carte", &None));
        m.verifier(None).unwrap();
        let creation = Creation {
            titre: "Ma carte".into(),
            ..boss(&liens[0].dossier.clone().unwrap())
        };
        let id = m.creer_content(creation).unwrap();
        b.attendre(m);
        let item = b.demo.atelier.item(id.parse().unwrap()).unwrap();
        assert_eq!(item.etiquettes, ["Addon", "ServerContent"]);
    });

    let titres = [
        "Карта",
        "🔥 Огонь",
        "Старый порт",
        "Pack",
        "pack",
        "モデル",
        "Lampe 1",
        "",
    ];
    let items: Vec<(u64, &str)> = (1..=300u64)
        .map(|id| match id {
            7 => (id, "Каменный мост"),
            8 => (id, "🎈 Ballons"),
            _ => (id, titres[id as usize % titres.len()]),
        })
        .collect();
    let b = Banc::compte(&items);
    for id in 1..=300 {
        let fichiers = lua(&format!("item{id}"), 6 + id as usize % 5);
        b.publier_fichiers(id, &fichiers, id % 3 == 0);
    }
    let attendus = [
        ("каменный_мост", Some(7), "titre"),
        ("🎈ballons", Some(8), "titre"),
        ("pack", None, "titre répété"),
        ("Карта", None, "titre répété"),
        ("Lampe 2", None, "une ressemblance ne suffit pas"),
        ("sans rapport", None, "rien"),
    ];
    for (nom, ..) in attendus {
        b.poser_addon(nom, &lua(nom, 4));
    }
    b.ouvrir_et(|m| {
        let debut = Instant::now();
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "{:?}",
            debut.elapsed()
        );
        for (nom, id, pourquoi) in attendus {
            let dossier = b.racine().join(nom).display().to_string();
            let lien = liens.iter().find(|l| l.dossier.as_ref() == Some(&dossier));
            let lu = lien
                .unwrap()
                .id
                .as_deref()
                .map(|i| i.parse::<u64>().unwrap());
            assert_eq!(lu, id, "{nom} : {pourquoi}");
        }
        let items = liens.iter().filter(|l| l.id.is_some()).count();
        assert_eq!(items, 300, "toutes les pages du compte");
        assert!(liens.iter().all(|l| !l.nom.trim().is_empty()));
    });
}

fn liens_d_un_compte_bien_rempli() {
    let pages = pages_du_compte();
    assert_eq!(pages.len(), 82);
    let items: Vec<(u64, &str)> = pages.iter().map(|(id, t)| (*id, t.as_str())).collect();
    let b = Banc::compte(&items);
    let mut anciens = Vec::new();
    for (nom, id) in DOSSIERS_DU_COMPTE {
        let fichiers = lua(&nom.to_lowercase(), 12);
        anciens.push((id, b.poser_addon(nom, &fichiers)));
        b.publier_fichiers(id, &fichiers, id % 2 == 0);
    }
    for (id, _) in &items {
        if DOSSIERS_DU_COMPTE.iter().all(|(_, connu)| connu != id) {
            b.publier_fichiers(*id, &lua(&format!("autre{id}"), 400), false);
        }
    }
    let m = b.ouvrir();
    let relier = || {
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        let sans_dossier = liens.iter().filter(|l| l.dossier.is_none()).count();
        let mut origines = Vec::new();
        for (nom, id) in DOSSIERS_DU_COMPTE {
            let dossier = b.racine().join(nom).display().to_string();
            let lien = liens.iter().find(|l| l.dossier.as_ref() == Some(&dossier));
            let lien = lien.unwrap();
            if let Some(trouve) = &lien.id {
                assert_eq!(*trouve, id.to_string(), "{nom} : un lien faux");
                let titre = items.iter().find(|(i, _)| *i == id).unwrap().1;
                assert_eq!(lien.nom, titre);
                assert!(lien.maj_le.is_some() && lien.a_telecharger.is_some());
                origines.push(lien.origine);
            }
        }
        assert_eq!(
            origines.len() + sans_dossier,
            pages.len(),
            "les autres restent à choisir"
        );
        origines
    };
    assert!(relier().is_empty());
    for (_, id) in DOSSIERS_DU_COMPTE {
        b.demo.atelier.installer(id).unwrap();
    }
    assert_eq!(relier(), vec![OrigineLien::Contenu; 18]);
    b.ecrire_ancien_outil(&anciens[..15]);
    let origines = relier();
    assert_eq!(origines.len(), 18);
    let exacts = origines.iter().filter(|o| **o == OrigineLien::Gmpublisher);
    assert_eq!(exacts.count(), 15);
    let faux = [(anciens[0].0, anciens[1].1.clone())];
    b.ecrire_ancien_outil(&faux);
    assert_eq!(relier(), vec![OrigineLien::Contenu; 18]);
    m.fermer();
}

// ─── Refuser ─────────────────────────────────────────────────────────────────────────────────────

pub(super) fn va_avec(lien: &coeur::types::LienPropose, dossier: &Path) -> bool {
    lien.dossier.as_deref().map(Path::new) == Some(dossier)
}

fn lien_vers_le_mauvais_content() {
    let b = Banc::neuf();
    let m = b.ouvrir();
    b.poser_racine(&m);
    let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
    let un = b.dossier(1);
    let mut faux = liens.into_iter().find(|l| va_avec(l, &un)).unwrap();
    faux.id = Some(b.id(4));
    m.enregistrer_liens(vec![faux.clone()]).unwrap();
    m.comparer(vec![b.id(4)]).unwrap();
    let tache = b.attendre_tout(&m).pop().unwrap();
    let erreur = tache.erreur.unwrap();
    assert_eq!(
        (tache.phase, erreur.code.as_str()),
        (Phase::Echec, "lien_douteux")
    );
    assert_eq!(b.content(&m, 4).etat, Etat::Erreur);
    m.verifier(None).unwrap();
    assert_eq!(
        b.content(&m, 4).erreur.unwrap().code,
        "lien_douteux",
        "l'avertissement reste"
    );
    let versions = b.nombre_de_versions(4);
    m.publier(vec![b.demande(4, "Écraser")]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Echec);
    assert_eq!(b.nombre_de_versions(4), versions, "rien n'est écrasé");

    m.retirer_lien(&b.id(4)).unwrap();
    m.enregistrer_liens(vec![faux]).unwrap();
    m.comparer(vec![b.id(4)]).unwrap();
    b.attendre_tout(&m);
    assert_eq!(b.content(&m, 4).etat, Etat::ATrancher);
    m.fermer();
}

fn lien_douteux_refait() {
    let douteux = || {
        let b = Banc::neuf();
        let m = b.ouvrir();
        b.poser_racine(&m);
        m.enregistrer_liens(vec![b.lien(2)]).unwrap();
        let faux = coeur::types::LienPropose {
            id: Some(b.id(4)),
            ..b.lien(1)
        };
        m.enregistrer_liens(vec![faux.clone()]).unwrap();
        m.comparer(vec![b.id(4)]).unwrap();
        b.attendre_tout(&m);
        assert_eq!(b.content(&m, 4).erreur.unwrap().code, "lien_douteux");
        (b, m, faux)
    };
    let ligne = |b: &Banc, m: &Arc<moteur::Moteur>| {
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        let ligne = liens.into_iter().find(|l| va_avec(l, &b.dossier(1)));
        ligne.expect("le dossier est toujours proposé")
    };
    let suivis = |m: &moteur::Moteur| lies(m).len();

    let (b, m, faux) = douteux();
    m.retirer_lien(&b.id(4)).unwrap();
    m.enregistrer_liens(vec![faux]).unwrap();
    m.comparer(vec![b.id(4)]).unwrap();
    assert_eq!(b.attendre_tout(&m).pop().unwrap().phase, Phase::Fini);
    assert_eq!(b.content(&m, 4).etat, Etat::ATrancher);
    m.fermer();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 4).etat, Etat::ATrancher);
    m.fermer();

    let (b, m, _) = douteux();
    m.retirer_lien(&b.id(4)).unwrap();
    m.enregistrer_liens(vec![b.lien(1)]).unwrap();
    m.comparer(vec![b.id(1)]).unwrap();
    assert_eq!(b.attendre_tout(&m).pop().unwrap().phase, Phase::Fini);
    let un = b.content(&m, 1);
    assert_eq!((un.etat, un.erreur.is_none()), (Etat::AJour, true));
    assert_eq!(suivis(&m), 2);
    m.enregistrer_liens(vec![b.lien(4)]).unwrap();
    m.comparer(vec![b.id(4)]).unwrap();
    b.attendre_tout(&m);
    assert!(b.content(&m, 4).erreur.is_none());
    m.fermer();

    let (b, m, faux) = douteux();
    m.retirer_lien(&b.id(4)).unwrap();
    let pris = coeur::types::LienPropose {
        id: Some(b.id(2)),
        ..b.lien(1)
    };
    for refuse in [
        vec![pris],
        vec![faux.clone(), b.lien(4)],
        vec![coeur::types::LienPropose {
            id: Some("pas un numéro".into()),
            ..faux.clone()
        }],
    ] {
        m.enregistrer_liens(refuse).unwrap_err();
        assert_eq!(suivis(&m), 1, "rien n'est lié à moitié");
        let ligne = ligne(&b, &m);
        assert!(!ligne.ignore && !ligne.vide);
        assert_ne!(ligne.id, faux.id, "le lien douteux n'est plus proposé");
    }
    m.fermer();
    let m = b.ouvrir();
    assert!(!ligne(&b, &m).ignore);
    m.enregistrer_liens(vec![b.lien(1)]).unwrap();
    assert_eq!(suivis(&m), 2);
    m.fermer();
}

fn sept_sur_le_dossier_commun(b: &Banc) -> (Arc<moteur::Moteur>, std::path::PathBuf) {
    let commun = b.racine_du_banc().join("Commun");
    fs::create_dir_all(&commun).unwrap();
    let m = b.ouvrir();
    let mut reglages = m.lire_reglages();
    reglages.dossiers = vec![commun.display().to_string()];
    m.ecrire_reglages(reglages).unwrap();
    let sept = coeur::types::LienPropose {
        dossier: Some(commun.display().to_string()),
        ..b.lien(7)
    };
    m.enregistrer_liens(vec![sept]).unwrap();
    assert_eq!(b.content(&m, 7).etat, Etat::DossierVide);
    let deux = commun.join("Deux").display().to_string();
    m.telecharger_dans(&b.id(2), &deux).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    m.verifier(None).unwrap();
    b.attendre_tout(&m);
    assert_eq!(b.content(&m, 7).etat, Etat::DossierVide);
    assert_eq!(m.dossier(&b.id(7)).unwrap(), commun);
    (m, commun)
}

fn quitter_le_dossier_commun() {
    let b = Banc::neuf();
    let (m, commun) = sept_sur_le_dossier_commun(&b);
    let choisi = commun.join("Sept, fait à la main");
    fs::create_dir_all(&choisi).unwrap();
    let vers = |dossier: &Path| coeur::types::LienPropose {
        dossier: Some(dossier.display().to_string()),
        ..b.lien(7)
    };
    let huit = coeur::types::LienPropose {
        dossier: Some(commun.display().to_string()),
        ..b.lien(8)
    };
    m.enregistrer_liens(vec![vers(&choisi)]).unwrap();
    assert_eq!(m.dossier(&b.id(7)).unwrap(), choisi);
    for lien in [vers(&commun), huit] {
        let refus = m.enregistrer_liens(vec![lien]).unwrap_err();
        assert_eq!(refus.code, "dossier_commun");
    }
    assert_eq!(m.dossier(&b.id(7)).unwrap(), choisi);
    m.recuperer(vec![b.id(7)]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    let recus: BTreeSet<String> = photo_brute(&choisi).into_keys().collect();
    assert_eq!(recus, b.chemins_en_ligne(7));
    m.fermer();
}

fn telecharger_dans_le_dossier_commun() {
    let b = Banc::neuf();
    let (m, commun) = sept_sur_le_dossier_commun(&b);
    m.recuperer(vec![b.id(7)]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    let sept = b.content(&m, 7);
    let neuf = commun.join(&b.item(7).titre);
    assert_eq!(
        (sept.etat, sept.dossier.as_deref().map(Path::new)),
        (Etat::AJour, Some(neuf.as_path()))
    );
    let recus: BTreeSet<String> = photo_brute(&neuf).into_keys().collect();
    assert_eq!(recus, b.chemins_en_ligne(7));
    let range: BTreeSet<String> = fs::read_dir(&commun)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(range, BTreeSet::from(["Deux".into(), b.item(7).titre]));
    m.fermer();
}

fn dossier_ignore_puis_remis() {
    let b = Banc::compte(&[(1, "Lampe")]);
    b.publier_fichiers(1, &lua("lampe", 6), false);
    let noms = ["Lampe", "chantier", "vieux tests"];
    for nom in noms {
        b.poser_addon(nom, &lua(nom, 4));
    }
    let en_ligne = || b.demo.atelier.item(1).unwrap().versions.len();
    let (avant, versions) = (b.empreinte(), en_ligne());
    let ligne = |m: &Arc<moteur::Moteur>, nom: &str| {
        let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
        let ligne = liens
            .into_iter()
            .find(|l| va_avec(l, &b.racine().join(nom)));
        ligne.expect("un dossier ignoré est toujours rendu")
    };
    let ignores = |m: &Arc<moteur::Moteur>| noms.map(|nom| ligne(m, nom).ignore);
    let renvoyer = |m: &Arc<moteur::Moteur>, nom: &str, ignore: bool| {
        let ligne = coeur::types::LienPropose {
            id: None,
            ignore,
            ..ligne(m, nom)
        };
        m.enregistrer_liens(vec![ligne]).unwrap();
    };

    b.ouvrir_et(|m| {
        assert_eq!(ignores(m), [false; 3]);
        for nom in noms {
            renvoyer(m, nom, true);
            renvoyer(m, nom, true);
        }
    });
    b.ouvrir_et(|m| {
        assert_eq!(ignores(m), [true; 3], "gardé d'un lancement à l'autre");
        renvoyer(m, "chantier", false);
        assert_eq!(ignores(m), [true, false, true], "les autres restent");
        renvoyer(m, "Lampe", false);
        renvoyer(m, "Lampe", false);
    });
    b.ouvrir_et(|m| {
        assert_eq!(ignores(m), [false, false, true]);
        let remis = ligne(m, "chantier");
        assert_eq!((remis.id, remis.fichiers), (None, Some(4)));
        assert!(lies(m).is_empty(), "rien n'est lié");
        m.verifier(None).unwrap();
        assert!(b.attendre_tout(m).is_empty(), "aucune tâche");
        let lien = coeur::types::LienPropose {
            id: Some("1".into()),
            ..ligne(m, "vieux tests")
        };
        assert!(lien.ignore);
        m.enregistrer_liens(vec![lien]).unwrap();
        m.retirer_lien("1").unwrap();
        assert!(!ligne(m, "vieux tests").ignore);
    });
    assert!(b.empreinte() == avant, "aucun fichier touché");
    assert_eq!(en_ligne(), versions, "rien n'est parti");
}

fn content_deja_lie_ailleurs() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let vers = |numero: u32, dossier: &Path| coeur::types::LienPropose {
        dossier: Some(dossier.display().to_string()),
        ..b.lien(numero)
    };
    let dossier = |m: &moteur::Moteur, numero| m.dossier(&b.id(numero)).unwrap();
    let ailleurs = b.racine().join("Autre");
    fs::create_dir_all(ailleurs.join("lua")).unwrap();
    fs::write(ailleurs.join("lua/a.lua"), "x").unwrap();
    let refus = m.enregistrer_liens(vec![vers(2, &ailleurs)]).unwrap_err();
    assert_eq!(refus.code, "lien_deja_pris");
    assert_eq!(dossier(&m, 2), b.dossier(2));

    let echange = vec![vers(2, &b.dossier(3)), vers(3, &b.dossier(2))];
    m.enregistrer_liens(echange).unwrap();
    assert_eq!(dossier(&m, 2), b.dossier(3));

    let deplace = b.racine().join("Compteur, ailleurs");
    fs::rename(b.dossier(5), &deplace).unwrap();
    m.enregistrer_liens(vec![vers(5, &deplace)]).unwrap();
    assert_eq!(dossier(&m, 5), deplace);

    let copie = b.racine_du_banc().join("Autre disque");
    let sept = copie.join("07 musiques");
    fs::create_dir_all(sept.join("sound")).unwrap();
    let mut reglages = m.lire_reglages();
    reglages.dossiers.push(copie.display().to_string());
    m.ecrire_reglages(reglages.clone()).unwrap();
    let e = m.enregistrer_liens(vec![vers(7, &sept)]).unwrap_err();
    assert_eq!(e.code, "lien_deja_pris", "les deux sont dans les réglages");
    reglages.dossiers = vec![copie.display().to_string()];
    m.ecrire_reglages(reglages).unwrap();
    m.enregistrer_liens(vec![vers(7, &sept)]).unwrap();
    assert_eq!(dossier(&m, 7), sept);
    m.fermer();
}
