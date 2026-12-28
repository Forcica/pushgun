use crate::commun::*;
use coeur::types::Phase;
use moteur::Moteur;
use std::fs;
use std::sync::Arc;
use std::time::Duration;
use steam::demo::LINA;

tests! {
    creation_ratee_puis_page_remplie_ailleurs
    page_remplie_ailleurs_puis_liee
}

fn page_remplie_ailleurs(b: &Banc, m: &Arc<Moteur>) -> (coeur::types::Creation, u64) {
    m.verifier(None).unwrap();
    let boss = b.racine().join("Boss");
    for n in 0..12 {
        fs::create_dir_all(boss.join("lua")).unwrap();
        fs::write(boss.join(format!("lua/{n}.lua")), format!("-- {n}")).unwrap();
    }
    let creation = coeur::types::Creation {
        dossier: boss.display().to_string(),
        titre: "Boss final".into(),
        visibilite: coeur::types::Visibilite::Moi,
        image: None,
        image_dessinee: None,
        note: "Boss".into(),
    };
    let avant = b.demo.atelier.numeros();
    m.atelier().dormir();
    std::thread::sleep(Duration::from_millis(200));
    for passage in 1..=3 {
        let refus = steam::simule::Effet::Resultat(15);
        m.atelier().programmer(
            steam::simule::Panne::nouvelle(steam::simule::Operation::Publier, 3, refus)
                .au_passage(passage),
        );
    }
    let _ = m.creer_content(creation.clone());
    b.attendre(m);
    let neufs: Vec<u64> = b
        .demo
        .atelier
        .numeros()
        .into_iter()
        .filter(|n| !avant.contains(n))
        .collect();
    assert_eq!(neufs.len(), 1, "une page vide");
    let (gma, _) = ecrire_gma(&Photo::from([(
        "lua/ailleurs.lua".into(),
        b"-- ailleurs".to_vec(),
    )]));
    b.demo
        .atelier
        .publier_comme(&steam::simule::PublicationSimulee {
            par: LINA,
            id: neufs[0],
            gma,
            note: String::new(),
            metadonnees: String::new(),
        })
        .unwrap();
    (creation, neufs[0])
}

fn creation_ratee_puis_page_remplie_ailleurs() {
    for relancer in [false, true] {
        let b = Banc::installe();
        let mut m = b.ouvrir();
        let (creation, page) = page_remplie_ailleurs(&b, &m);
        if relancer {
            m.fermer();
            m = b.ouvrir();
            m.verifier(None).unwrap();
        }
        let id = m.creer_content(creation);
        b.attendre(&m);
        let item = b.demo.atelier.item(page).unwrap();
        assert_eq!(
            item.versions.len(),
            1,
            "le contenu d'un autre outil est recouvert"
        );
        let id = id.unwrap();
        assert_ne!(id, page.to_string());
        let neuf = b.demo.atelier.item(id.parse().unwrap()).unwrap();
        assert_eq!(neuf.versions.len(), 1);
        m.fermer();
    }
}

fn page_remplie_ailleurs_puis_liee() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let (_, page) = page_remplie_ailleurs(&b, &m);
    let mut lien = b.lien(1);
    lien.dossier = Some(b.racine().join("Boss").display().to_string());
    lien.id = Some(page.to_string());
    m.retirer_lien(&page.to_string()).ok();
    m.enregistrer_liens(vec![lien]).unwrap();
    m.comparer(vec![page.to_string()]).unwrap();
    b.attendre_tout(&m);
    let choix = m.changements(&page.to_string()).unwrap().workshop.unwrap();
    let choix = choix.into_iter().map(|c| coeur::types::Choix {
        chemin: c.chemin,
        garder: coeur::types::Garder::Mien,
    });
    m.resoudre(&page.to_string(), choix.collect()).unwrap();
    let demande = coeur::types::DemandeEnvoi {
        id: page.to_string(),
        ..b.demande(1, "Suite")
    };
    m.publier(vec![demande]).unwrap();
    let tache = b.attendre(&m).pop().unwrap();
    m.fermer();
    assert_eq!(tache.phase, Phase::Fini, "{:?}", tache.erreur);
}
