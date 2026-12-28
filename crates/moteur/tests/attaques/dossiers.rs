use super::outils::{copier_dossier, omar_publie, publier, recuperer, relier, verifier};
use crate::commun::*;
use coeur::erreur::Action;
use coeur::types::{Etat, Phase};
use std::fs;
use std::time::Duration;
use steam::demo::OMAR;

tests! {
    vieille_copie_choisie_comme_dossier
    dossier_d_un_autre_content
    empreinte_perimee_bloque_la_recuperation
    fichier_hors_liste_en_ligne
    dossier_au_nom_cache_garde
    dossier_a_la_place_d_un_fichier
    changer_de_dossier_pendant_un_envoi
    racine_changee_pour_une_vieille_copie
}

// ─── Liens ───────────────────────────────────────────────────────────────────────────────────────

fn vieille_copie_choisie_comme_dossier() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let vieille = b.racine().join("_copie_de_novembre");
    copier_dossier(&b.dossier(1), &vieille);
    let mut contenu = b.photo_en_ligne(1);
    let change = contenu.keys().next().unwrap().clone();
    contenu.insert(change.clone(), b"le travail d'Omar".to_vec());
    omar_publie(&b, 1, &contenu);
    verifier(&b, &m, 1);
    assert_eq!(recuperer(&b, &m, 1).phase, Phase::Fini);
    assert_eq!(b.content(&m, 1).etat, Etat::AJour);
    fs::remove_dir_all(b.dossier(1)).unwrap();
    assert_eq!(verifier(&b, &m, 1).etat, Etat::DossierAbsent);
    relier(&b, &m, 1, &vieille);
    let content = verifier(&b, &m, 1);
    println!(
        "  état : {:?}, à publier {}",
        content.etat, content.a_publier
    );
    let tache = publier(&b, &m, 1);
    assert_eq!(
        b.photo_en_ligne(1)[&change],
        b"le travail d'Omar",
        "la version d'Omar est écrasée sans question, tâche {:?}",
        tache.phase
    );
    m.fermer();
}

fn dossier_d_un_autre_content() {
    let b = Banc::installe();
    let m = b.ouvrir();
    verifier(&b, &m, 1);
    let faux = b.racine().join("_autre_pack");
    for n in 0..40 {
        let chemin = faux.join(format!("sound/autre/{n}.wav"));
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, format!("RIFF {n}")).unwrap();
    }
    fs::remove_dir_all(b.dossier(1)).unwrap();
    verifier(&b, &m, 1);
    relier(&b, &m, 1, &faux);
    let content = verifier(&b, &m, 1);
    println!(
        "  état : {:?}, à publier {}, erreur {:?}",
        content.etat,
        content.a_publier,
        content.erreur.as_ref().map(|e| &e.code)
    );
    let versions = b.nombre_de_versions(1);
    let tache = publier(&b, &m, 1);
    assert_eq!(
        b.nombre_de_versions(1),
        versions,
        "un autre pack est parti dans cet item, tâche {:?}",
        tache.phase
    );
    m.fermer();
}

fn changer_de_dossier_pendant_un_envoi() {
    let b = Banc::installe();
    b.regler(steam::simule::Reglages {
        debit: Some(60_000),
        ..Default::default()
    });
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    m.publier(vec![b.demande(5, "Avant")]).unwrap();
    b.jusqu_a(&m, |t| t.iter().any(|t| t.phase == Phase::Steam));
    let autre = b.racine().join("_autre");
    fs::rename(b.dossier(5), &autre).unwrap();
    let mut lien = b.lien(5);
    lien.dossier = Some(autre.display().to_string());
    let refus = m.enregistrer_liens(vec![lien]);
    b.attendre(&m);
    m.fermer();
    assert_eq!(
        refus.err().map(|e| e.code).as_deref(),
        Some("deja_en_cours"),
        "un Content en route ne change pas de dossier"
    );
}

fn racine_changee_pour_une_vieille_copie() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let vieille = b.racine_du_banc().join("Vieux disque");
    copier_dossier(b.racine(), &vieille);
    let mut contenu = b.photo_en_ligne(1);
    let change = contenu.keys().next().unwrap().clone();
    contenu.insert(change.clone(), b"le travail d'Omar".to_vec());
    omar_publie(&b, 1, &contenu);
    verifier(&b, &m, 1);
    assert_eq!(recuperer(&b, &m, 1).phase, Phase::Fini);
    let mut reglages = m.lire_reglages();
    reglages.dossiers = vec![vieille.display().to_string()];
    m.ecrire_reglages(reglages).unwrap();
    m.enregistrer_liens([1, 2, 5].map(|n| b.lien(n)).to_vec())
        .unwrap();
    m.verifier(None).unwrap();
    let etats = [1, 2, 5].map(|n| b.content(&m, n).etat);
    println!("  états : {etats:?}");
    m.fermer();
    assert_ne!(
        etats[0],
        Etat::APublier,
        "la vieille copie passe pour un travail neuf"
    );
    assert_eq!((etats[1], etats[2]), (Etat::AJour, Etat::APublier));
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

fn empreinte_perimee_bloque_la_recuperation() {
    let b = Banc::installe();
    let chemin = b.photo_en_ligne(1).keys().next().unwrap().clone();
    let reel = b.dossier(1).join(&chemin);
    let vieux = std::time::SystemTime::now() - Duration::from_secs(3_600);
    let dater = || {
        fs::File::options()
            .write(true)
            .open(&reel)
            .unwrap()
            .set_modified(vieux)
            .unwrap();
    };
    dater();
    let m = b.ouvrir();
    assert_eq!(verifier(&b, &m, 1).etat, Etat::AJour);
    let mut octets = fs::read(&reel).unwrap();
    octets.iter_mut().for_each(|o| *o ^= 0x55);
    fs::write(&reel, &octets).unwrap();
    dater();
    let mut contenu = b.photo_en_ligne(1);
    contenu.insert(chemin.clone(), b"le travail d'Omar".to_vec());
    omar_publie(&b, 1, &contenu);
    for essai in 0..3 {
        verifier(&b, &m, 1);
        let tache = recuperer(&b, &m, 1);
        println!(
            "  essai {essai} : {:?} {:?}",
            tache.phase,
            tache.erreur.map(|e| e.code)
        );
        if tache.phase == Phase::Fini || tache.phase == Phase::Bloque {
            m.fermer();
            return;
        }
    }
    panic!("Récupérer échoue toujours : l'outil ne relit jamais ce fichier");
}

fn dossier_a_la_place_d_un_fichier() {
    let b = Banc::installe();
    let m = b.ouvrir();
    verifier(&b, &m, 1);
    fs::create_dir_all(b.dossier(1).join("lua/autorun/neuf.lua/dedans")).unwrap();
    let mut contenu = b.photo_en_ligne(1);
    contenu.insert("lua/autorun/neuf.lua".into(), b"-- neuf".to_vec());
    omar_publie(&b, 1, &contenu);
    verifier(&b, &m, 1);
    let tache = recuperer(&b, &m, 1);
    let erreur = tache.erreur.unwrap();
    assert_eq!(erreur.code, "place_prise_dossier");
    assert_eq!(erreur.chemin.as_deref(), Some("lua/autorun/neuf.lua"));
    assert_eq!(erreur.action, Action::OuvrirDossier);
    assert_eq!(tache.essai, 1, "attendre ne sert à rien");
    fs::remove_dir_all(b.dossier(1).join("lua/autorun/neuf.lua")).unwrap();
    contenu.insert("lua/pris/dedans.lua".into(), b"-- dedans".to_vec());
    omar_publie(&b, 1, &contenu);
    b.ecrire(1, "lua/pris", b"un fichier");
    verifier(&b, &m, 1);
    let avant = b.photo(1);
    let erreur = recuperer(&b, &m, 1).erreur.unwrap();
    assert_eq!(erreur.code, "place_prise_fichier");
    assert_eq!(erreur.chemin.as_deref(), Some("lua/pris"));
    assert_eq!(b.photo(1), avant, "tout ou rien");
    fs::remove_file(b.dossier(1).join("lua/pris")).unwrap();
    assert_eq!(recuperer(&b, &m, 1).phase, Phase::Fini);
    m.fermer();
}

fn fichier_hors_liste_en_ligne() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let fiche = b.item(1).versions.last().unwrap().metadonnees.clone();
    b.publier_brut(
        OMAR,
        1,
        &[("data_static/reglages.yaml", b"utile")],
        &fiche,
        50 * 3_600,
    );
    m.comparer(vec![b.id(1)]).unwrap();
    b.attendre_tout(&m);
    let content = b.content(&m, 1);
    println!("  état : {:?}", content.etat);
    b.ecrire(1, "lua/moi.lua", b"-- moi");
    verifier(&b, &m, 1);
    let rapport = m.controler(&b.id(1), None).unwrap();
    assert_eq!(rapport.hors_liste, ["data_static/reglages.yaml"]);
    assert_eq!(publier(&b, &m, 1).phase, Phase::Fini);
    assert!(!b.chemins_en_ligne(1).contains("data_static/reglages.yaml"));
    let rapport = m.controler(&b.id(1), None).unwrap();
    assert!(rapport.hors_liste.is_empty());
    m.fermer();
}

fn dossier_au_nom_cache_garde() {
    const EAU: &str = "materials/.atelier/lac/eau.vtf";
    let b = Banc::installe();
    let m = b.ouvrir();
    b.ecrire(1, EAU, b"eau");
    verifier(&b, &m, 1);
    assert_eq!(publier(&b, &m, 1).phase, Phase::Fini);
    assert!(b.chemins_en_ligne(1).contains(EAU));
    b.ecrire(1, "lua/moi.lua", b"-- moi");
    verifier(&b, &m, 1);
    let rapport = m.controler(&b.id(1), None).unwrap();
    assert!(rapport.hors_liste.is_empty(), "{:?}", rapport.hors_liste);
    assert_eq!(publier(&b, &m, 1).phase, Phase::Fini);
    assert!(b.chemins_en_ligne(1).contains(EAU));
    m.fermer();
}
