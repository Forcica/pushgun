use crate::commun::*;
use coeur::types::{Choix, Etat, Garder, Phase};
use moteur::Moteur;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use steam::demo::{LINA, OMAR};

tests! {
    recuperer_deux_contents
    garder_mon_dossier
    dossier_vide
    dossier_neuf_pour_un_item
    pas_sur_ce_pc
    reprendre_un_fichier
    neuve_pendant_le_telechargement
    neuve_apres_le_telechargement
    neuve_pendant_garder_les_miens
    neuve_apres_garder_les_miens
    beaucoup_de_fichiers
}

fn recuperer_deux_contents() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    b.sortie.vider();
    m.recuperer(vec![b.id(9), b.id(17)]).unwrap();
    let taches = b.attendre(&m);
    assert!(taches.iter().all(|t| t.phase == Phase::Fini), "{taches:#?}");
    for n in [9, 17] {
        assert_eq!(b.fichiers(n), b.chemins_en_ligne(n));
        let content = b.content(&m, n);
        assert_eq!(
            (content.etat, content.a_telecharger),
            (Etat::AJour, Some(0))
        );
        let dits = b.sortie.contents();
        assert!(dits
            .iter()
            .any(|c| c.id == b.id(n) && c.a_recuperer > Some(0)));
    }
    let sauvegardes = m.dossier_des_sauvegardes().unwrap();
    assert!(fs::read_dir(sauvegardes).unwrap().count() > 0);
    assert_eq!(b.sortie.lots(), ["2 Contents sont téléchargés."]);
    m.fermer();
}

fn reprendre_un_fichier() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let id = b.id(5);
    m.comparer(vec![id.clone()]).unwrap();
    b.attendre_tout(&m);
    let content = b.content(&m, 5);
    assert_eq!(
        (content.etat, content.a_telecharger),
        (Etat::APublier, Some(0))
    );
    let modifie = m
        .changements(&id)
        .unwrap()
        .dossier
        .into_iter()
        .find(|c| c.genre == coeur::types::Genre::Modifie)
        .unwrap();
    let choix = Choix {
        chemin: modifie.chemin.clone(),
        garder: Garder::Leur,
    };
    m.resoudre(&id, vec![choix]).unwrap();
    assert_eq!(b.content(&m, 5).a_publier, content.a_publier - 1);
    let octets = fs::read(b.dossier(5).join(&modifie.chemin)).unwrap();
    let en_ligne = b
        .gma_en_ligne(5)
        .lire(&modifie.chemin, u64::MAX)
        .unwrap()
        .unwrap();
    assert_eq!(octets, en_ligne);
    m.fermer();
}

fn garder_mon_dossier() {
    let b = Banc::neuf();
    let m = b.ouvrir();
    b.lier_tout(&m);
    let mut miens = b.fichiers(4).into_iter();
    for chemin in miens.by_ref().take(5) {
        fs::remove_file(b.dossier(4).join(chemin)).unwrap();
    }
    for chemin in miens.take(6) {
        b.ecrire(4, &chemin, b"change ici");
    }
    for n in 0..3 {
        b.ecrire(4, &format!("lua/seulement_ici_{n}.lua"), b"--");
    }
    let id = b.id(4);
    m.comparer(vec![id.clone()]).unwrap();
    b.attendre_tout(&m);
    let content = b.content(&m, 4);
    assert_eq!(
        (content.etat, content.conflits),
        (Etat::ATrancher, Some(14))
    );
    let changements = m.changements(&id).unwrap();
    let mut chemins: BTreeSet<String> = changements.dossier.into_iter().map(|c| c.chemin).collect();
    chemins.extend(changements.workshop.unwrap().into_iter().map(|c| c.chemin));
    let choix = chemins
        .into_iter()
        .map(|chemin| Choix {
            chemin,
            garder: Garder::Mien,
        })
        .collect();
    m.resoudre(&id, choix).unwrap();
    let content = b.content(&m, 4);
    assert_eq!(content.etat, Etat::APublier);
    assert_eq!((content.a_publier, content.decoches), (9, 5));
    m.publier(vec![b.demande(4, "Les 9")]).unwrap();
    assert_eq!(b.attendre(&m)[0].phase, Phase::Fini);
    let fiche = b.fiche_en_ligne(4).unwrap();
    let derniere = &fiche.historique[0];
    assert_eq!(
        (derniere.ajoutes, derniere.modifies, derniere.supprimes),
        (3, 6, 0)
    );
    assert_eq!(
        b.gma_en_ligne(4).fichiers().len(),
        40,
        "37 en ligne, et 3 de plus"
    );
    m.fermer();
}

fn dossier_vide() {
    let b = Banc::installe();
    fs::remove_dir_all(b.dossier(14)).unwrap();
    fs::create_dir_all(b.dossier(14)).unwrap();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let content = b.content(&m, 14);
    assert_eq!(content.etat, Etat::DossierVide);
    assert_eq!(content.a_publier, 0, "jamais « tout supprimer »");
    let versions = b.nombre_de_versions(14);
    m.publier(vec![b.demande(14, "Vide")]).unwrap();
    assert_eq!(
        b.attendre(&m)[0].erreur.as_ref().unwrap().code,
        "dossier_vide"
    );
    assert_eq!(b.nombre_de_versions(14), versions);
    m.recuperer(vec![b.id(14)]).unwrap();
    assert_eq!(b.attendre(&m).last().unwrap().phase, Phase::Fini);
    assert_eq!(b.fichiers(14), b.chemins_en_ligne(14));
    assert_eq!(b.content(&m, 14).etat, Etat::AJour);
    m.fermer();
}

fn dossier_neuf_pour_un_item() {
    let b = Banc::neuf();
    let racine = b.racine_du_banc().join("Vide");
    fs::create_dir_all(&racine).unwrap();
    let m = b.ouvrir();
    let page = |id: u64| {
        let lien = format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}");
        m.proposer_liens(&[], Some(lien))
    };
    let mut liens = Vec::new();
    for numero in [2, 7, 16] {
        let mut lien = page(b.item_id(numero)).unwrap();
        assert_eq!(lien.len(), 1);
        assert_eq!(lien[0].nom, b.item(numero).titre);
        assert!(lien[0].dossier.is_none() && !lien[0].ignore);
        liens.append(&mut lien);
    }
    let mut reglages = m.lire_reglages();
    reglages.dossiers = Vec::new();
    m.ecrire_reglages(reglages.clone()).unwrap();
    let e = m.enregistrer_liens(liens.clone()).unwrap_err();
    assert_eq!(e.code, "aucun_dossier", "où le créer ?");
    reglages.dossiers = [b.dossier(1), racine.clone()]
        .map(|d| d.display().to_string())
        .into();
    m.ecrire_reglages(reglages).unwrap();
    m.enregistrer_liens(liens).unwrap();
    let contents = lies(&m);
    assert!(
        contents.iter().all(|c| c.etat == Etat::DossierVide),
        "{contents:#?}"
    );
    m.recuperer(contents.iter().map(|c| c.id.clone()).collect())
        .unwrap();
    b.attendre(&m);
    for c in lies(&m) {
        assert_eq!(c.etat, Etat::AJour, "{c:?}");
        assert_eq!(
            Path::new(c.dossier.as_ref().unwrap()),
            racine.join(&c.nom),
            "le titre en ligne"
        );
        assert!(Path::new(c.dossier.as_ref().unwrap()).is_dir());
    }
    b.demo.atelier.ajouter_collection(77, "Tous", LINA).unwrap();
    for refuse in ["pas un lien", "77"] {
        let e = m.proposer_liens(&[], Some(refuse.into())).unwrap_err();
        assert_eq!(e.code, "lien_invalide", "{refuse}");
    }
    m.fermer();
}

fn pas_sur_ce_pc() {
    let b = Banc::neuf();
    let m = b.ouvrir();
    assert!(
        m.lister_contents().is_empty(),
        "rien de connu avant la première vérification"
    );
    b.poser_racine(&m);
    m.enregistrer_liens(vec![b.lien(1), b.lien(2)]).unwrap();
    b.demo.atelier.ajouter_item(50, "", LINA, &[]).unwrap();
    m.verifier(None).unwrap();
    let distants = |m: &moteur::Moteur| {
        let mut contents = m.lister_contents();
        contents.retain(|c| c.etat == Etat::Distant);
        contents
    };
    assert_eq!(
        (lies(&m).len(), distants(&m).len()),
        (2, 21),
        "sans la page vide"
    );
    let sept = distants(&m).into_iter().find(|c| c.id == b.id(7)).unwrap();
    assert_eq!(
        (sept.nom.as_str(), &sept.dossier, sept.fichiers),
        ("Musiques", &None, 0)
    );
    assert_eq!(sept.taille, b.item(7).versions.last().unwrap().taille);
    assert_eq!(sept.version_en_ligne, Some(b.version(7)));
    m.fermer();

    let m = b.ouvrir();
    assert_eq!(distants(&m).len(), 21);
    assert_eq!(m.demarrage().limite, 4_000_000_000);

    let place = |numero, parent: Option<&Path>| {
        let parent = parent.map(|p| p.display().to_string());
        m.proposer_dossier(&b.id(numero), parent).unwrap().unwrap()
    };
    assert_eq!(Path::new(&place(7, None)), b.racine().join("Musiques"));
    let ailleurs = b.racine_du_banc().join("Autre disque");
    fs::create_dir_all(ailleurs.join("Musiques/sound")).unwrap();
    assert_eq!(
        Path::new(&place(7, Some(&ailleurs))),
        ailleurs.join("Musiques (2)")
    );

    let versions = b.nombre_de_versions(7);
    let photo = b.empreinte();
    for occupe in [
        b.dossier(7),
        b.racine().to_path_buf(),
        ailleurs.join("Musiques"),
    ] {
        let refus = m.telecharger_dans(&b.id(7), &occupe.display().to_string());
        assert_eq!(refus.unwrap_err().code, "dossier_occupe");
    }
    let neuf = ailleurs.join("neuf/sept");
    let texte = neuf.display().to_string();
    for (id, code) in [
        ("50", "lien_invalide"),
        ("x", "lien_invalide"),
        ("999", "steam_introuvable"),
    ] {
        assert_eq!(m.telecharger_dans(id, &texte).unwrap_err().code, code);
        assert!(!neuf.exists(), "rien n'est créé pour rien");
    }
    let deja = m.telecharger_dans(&b.id(2), &texte).unwrap_err();
    assert_eq!(deja.code, "lien_deja_pris");
    assert!(!neuf.exists());
    assert_eq!(b.empreinte(), photo);

    m.telecharger_dans(&b.id(7), &texte).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    let sept = b.content(&m, 7);
    assert_eq!(
        (sept.etat, sept.dossier.as_ref()),
        (Etat::AJour, Some(&texte))
    );
    let recus: BTreeSet<String> = photo_brute(&neuf).into_keys().collect();
    assert_eq!(recus, b.chemins_en_ligne(7));
    assert_eq!(b.nombre_de_versions(7), versions);
    assert!(m.lire_reglages().dossiers.contains(&texte));
    assert_eq!(distants(&m).len(), 20);
    m.retirer_lien(&b.id(7)).unwrap();
    assert_eq!(distants(&m).len(), 21);
    assert!(neuf.join("sound").is_dir());
    m.fermer();

    let m = b.ouvrir_en_lecture();
    let refus = m.telecharger_dans(&b.id(8), &ailleurs.join("huit").display().to_string());
    assert_eq!(refus.unwrap_err().code, "mode_lecture");
    assert!(!ailleurs.join("huit").exists());
    m.fermer();
}

// ─── Une version neuve au mauvais moment ─────────────────────────────────────────────────────────

const TRAVAIL_D_OMAR: &str = "lua/travail_d_omar.lua";

fn verifier_a_cote(b: &Banc, m: &Arc<Moteur>, n: u32) -> thread::JoinHandle<()> {
    let (autre, id) = (m.clone(), b.id(n));
    let fil = thread::spawn(move || {
        let _ = autre.verifier(Some(vec![id]));
    });
    thread::sleep(Duration::from_secs(2));
    fil
}

fn telecharger_quand_omar_publie(pendant: bool) {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let id = b.id(9);
    let omar_publie = || {
        let sien = (TRAVAIL_D_OMAR.to_owned(), b"-- travail d'Omar".to_vec());
        b.publier_avec(OMAR, "Omar", 9, &[sien]);
    };
    if pendant {
        let sien = id.clone();
        let (arrive, repartir) = b.sortie.arreter_au_content(move |c| {
            c.id == sien && c.etat == Etat::ARecuperer && c.a_telecharger == Some(0)
        });
        m.recuperer(vec![id]).unwrap();
        arrive.recv_timeout(Duration::from_secs(20)).unwrap();
        omar_publie();
        let fil = verifier_a_cote(&b, &m, 9);
        repartir.send(()).unwrap();
        fil.join().unwrap();
        b.attendre(&m);
    } else {
        m.recuperer(vec![id]).unwrap();
        b.attendre(&m);
        omar_publie();
    }
    m.verifier(None).unwrap();
    let content = b.content(&m, 9);
    let sien_ici = b.dossier(9).join(TRAVAIL_D_OMAR).exists();
    assert_eq!(content.version_en_ligne, Some(b.version(9)));
    assert_eq!(content.base_version == content.version_en_ligne, sien_ici);
    b.ecrire(9, "lua/a_moi.lua", b"-- a moi");
    m.verifier(None).unwrap();
    m.publier(vec![b.demande(9, "La mienne")]).unwrap();
    b.attendre(&m);
    assert!(b.photo_en_ligne(9).contains_key(TRAVAIL_D_OMAR));
    m.recuperer(vec![b.id(9)]).unwrap();
    b.attendre(&m);
    assert!(b.dossier(9).join(TRAVAIL_D_OMAR).exists());
    assert!(b.dossier(9).join("lua/a_moi.lua").exists());
    m.fermer();
}

fn neuve_pendant_le_telechargement() {
    telecharger_quand_omar_publie(true);
}

fn neuve_apres_le_telechargement() {
    telecharger_quand_omar_publie(false);
}

fn garder_les_miens_quand_omar_publie(pendant: bool) {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let id = b.id(9);
    m.comparer(vec![id.clone()]).unwrap();
    b.attendre_tout(&m);
    let workshop = m.changements(&id).unwrap().workshop.unwrap();
    let vus: BTreeSet<String> = workshop.into_iter().map(|c| c.chemin).collect();
    let mut choix = Vec::new();
    for chemin in &vus {
        b.ecrire(9, chemin, b"ma version a moi");
        choix.push(Choix {
            chemin: chemin.clone(),
            garder: Garder::Mien,
        });
    }
    m.verifier(None).unwrap();
    let en_ligne = b.chemins_en_ligne(9);
    let mut les_autres = b.fichiers(9).into_iter();
    let change_par_omar = les_autres
        .find(|c| !vus.contains(c) && en_ligne.contains(c))
        .unwrap();
    let omar_publie = || {
        let sien = (change_par_omar.clone(), b"le travail d'Omar".to_vec());
        b.publier_avec(OMAR, "Omar", 9, &[sien]);
        b.demo.atelier.installer(b.item_id(9)).unwrap();
    };
    if pendant {
        let sien = id.clone();
        let (arrive, repartir) = b.sortie.arreter_au_content(move |c| c.id == sien);
        let moi = m.clone();
        let resout = thread::spawn(move || moi.resoudre(&id, choix));
        arrive.recv_timeout(Duration::from_secs(20)).unwrap();
        omar_publie();
        let fil = verifier_a_cote(&b, &m, 9);
        repartir.send(()).unwrap();
        let refus = resout.join().unwrap().unwrap_err();
        assert!(refus.code.starts_with("choix_depasses"), "{refus:?}");
        fil.join().unwrap();
    } else {
        m.resoudre(&id, choix).unwrap();
        omar_publie();
    }
    m.verifier(None).unwrap();
    let content = b.content(&m, 9);
    assert_ne!(content.base_version, content.version_en_ligne);
    m.publier(vec![b.demande(9, "Les miens")]).unwrap();
    b.attendre(&m);
    assert_eq!(b.photo_en_ligne(9)[&change_par_omar], b"le travail d'Omar");
    m.fermer();
}

fn neuve_pendant_garder_les_miens() {
    garder_les_miens_quand_omar_publie(true);
}

fn neuve_apres_garder_les_miens() {
    garder_les_miens_quand_omar_publie(false);
}

fn beaucoup_de_fichiers() {
    let b = Banc::installe();
    b.grossir(9, 15_000);
    let m = b.ouvrir();
    for tour in 0..3 {
        m.verifier(None).unwrap();
        m.recuperer(vec![b.id(9)]).unwrap();
        let tache = b.attendre(&m).pop().unwrap();
        assert_eq!(tache.phase, Phase::Fini, "{tache:#?}");
        assert_eq!(b.fichiers(9), b.chemins_en_ligne(9));
        let sien = (format!("lua/tour_{tour}.lua"), b"-- x".to_vec());
        b.publier_avec(OMAR, "Omar", 9, &[sien]);
    }
    m.fermer();
}
