use super::coupures::tuer_quand;
use super::creer::{boss, chemin_du_boss, dossier_du_boss};
use crate::commun::*;
use coeur::types::{Choix, Etat, Garder, ModificationFiche, Phase};

tests! {
    lecture_ne_change_rien
    lecture_attend_pour_reprendre
}

fn lecture_ne_change_rien() {
    let b = Banc::neuf();
    dossier_du_boss(&b);
    let monde = |b: &Banc| -> Vec<(u64, usize, String)> {
        let atelier = &b.demo.atelier;
        let numeros = atelier.numeros().into_iter();
        numeros
            .map(|n| {
                let item = atelier.item(n).unwrap();
                (n, item.versions.len(), item.titre)
            })
            .collect()
    };
    let (dossiers, en_ligne) = (b.empreinte(), monde(&b));
    let refuse = |quoi: &str, resultat: coeur::Resultat<()>| {
        let code = resultat.unwrap_err().code;
        assert_eq!(code, "mode_lecture", "{quoi}");
    };

    let m = b.ouvrir_en_lecture();
    let depart = m.demarrage();
    assert!(depart.lecture && depart.premier_lancement);
    b.poser_racine(&m);
    let mut proposes = m.proposer_liens(&b.dossiers(), None).unwrap();
    assert!(proposes.iter().filter(|p| p.id.is_some()).count() > 5);
    let sans_dossier = coeur::types::LienPropose {
        dossier: None,
        ..b.lien(1)
    };
    refuse("créer un dossier", m.enregistrer_liens(vec![sans_dossier]));
    proposes.retain(|p| p.dossier.is_some());
    m.enregistrer_liens(proposes).unwrap();
    b.lier_tout(&m);
    m.verifier(None).unwrap();
    let ids: Vec<String> = lies(&m).into_iter().map(|c| c.id).collect();
    m.comparer(ids.clone()).unwrap();
    let taches = b.attendre_tout(&m);
    assert!(taches.iter().any(|t| t.phase == Phase::Fini));
    m.verifier(None).unwrap();
    for id in &ids {
        if let Ok(vus) = m.changements(id) {
            let _ = m.controler(id, None);
            if let Some(un) = vus.dossier.first() {
                let _ = m.apercu(id, &un.chemin, coeur::types::Cote::Dossier);
                m.cocher(id, std::slice::from_ref(&un.chemin), false)
                    .unwrap();
            }
        }
        m.historique(id).unwrap();
    }
    m.ecrire_reglages(m.lire_reglages()).unwrap();

    refuse("publier", m.publier(vec![b.demande(5, "Non")]));
    refuse("récupérer", m.recuperer(ids.clone()));
    let choix = vec![Choix {
        chemin: "x".into(),
        garder: Garder::Leur,
    }];
    refuse("résoudre", m.resoudre(&b.id(6), choix));
    refuse(
        "créer",
        m.creer_content(boss(&chemin_du_boss(&b))).map(|_| ()),
    );
    refuse(
        "changer la fiche",
        m.modifier_fiche(&b.id(5), ModificationFiche::default())
            .map(|_| ()),
    );
    assert_eq!(m.lire_fiche(&b.id(5)).unwrap().id, b.id(5));
    m.fermer();

    assert!(b.empreinte() == dossiers, "un dossier de Content a changé");
    assert_eq!(monde(&b), en_ligne);
    assert!(!b.sauvegardes().exists());

    let m = b.ouvrir();
    assert!(!m.demarrage().lecture);
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 9).etat, Etat::ATrancher, "déjà comparé");
    let choix = m
        .changements(&b.id(9))
        .unwrap()
        .workshop
        .unwrap()
        .into_iter();
    let choix = choix.map(|c| Choix {
        chemin: c.chemin,
        garder: Garder::Leur,
    });
    m.resoudre(&b.id(9), choix.collect()).unwrap();
    assert_eq!(b.fichiers(9), b.chemins_en_ligne(9));
    m.fermer();
}

fn lecture_attend_pour_reprendre() {
    let coupee = (0..20).find_map(|_| {
        let b = Banc::installe();
        b.grossir(9, 1_500);
        let journal = b.dossier(9).join(".recuperation").join("journal.json");
        tuer_quand(&b, &format!("recuperer:{}", b.id(9)), |ligne| {
            journal.exists() || ligne.starts_with("Application 9")
        });
        journal.exists().then_some(b)
    });
    let b = coupee.expect("une récupération coupée");
    let avant = b.empreinte();

    let m = b.ouvrir_en_lecture();
    let depart = m.demarrage();
    assert!(depart.reprises.is_empty());
    m.verifier(None).unwrap();
    let neuf = b.content(&m, 9);
    assert_eq!(neuf.erreur.unwrap().code, "reprise_en_attente");
    assert_eq!(b.content(&m, 1).etat, Etat::AJour, "les autres se lisent");
    m.comparer(vec![b.id(9)]).unwrap();
    assert_eq!(b.attendre_tout(&m)[0].phase, Phase::Echec);
    assert!(m.changements(&b.id(9)).is_err());
    m.fermer();
    assert!(b.empreinte() == avant, "la reprise attend");

    let m = b.ouvrir();
    let depart = m.demarrage();
    assert_eq!(depart.reprises.len(), 1);
    assert!(!b.dossier(9).join(".recuperation").exists());
    m.verifier(None).unwrap();
    assert!(b.content(&m, 9).erreur.is_none());
    m.fermer();
}
