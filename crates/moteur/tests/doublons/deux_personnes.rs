use super::monde::{
    a_telecharger, chemins_en_ligne, contenir, demande, derniere, des_lampes, dossier, envoyer,
    lien, moi, monde, octets, ouvrir, photo, poser, publier, refus, refuse, regler, retirer,
    tout_chercher, versions, COLLECTION, LAMPES, LIEN, MIEN, MUR, SOL, TOIT, TRAIN, TRAINS,
};
use crate::commun::*;
use coeur::types::{DemandeEnvoi, Etat, LienPropose, Phase, Sens};
use moteur::Moteur;
use std::fs;
use std::sync::Arc;
use std::time::Duration;
use steam::demo::{JADE, OMAR};
use steam::simule::Reglages as Simulation;
use steam::Visibilite;

tests! {
    disparu_avant_l_envoi
    change_sans_disparaitre
    sorti_de_la_collection
    on_ne_peut_pas_savoir
    confirme_seulement_ce_qui_est_montre
    remis_sans_sauvegarde
    deux_personnes_l_une_apres_l_autre
    deux_personnes_au_meme_moment
}

// ─── Une seule envoie ────────────────────────────────────────────────────────────────────────────

fn retire_puis(changer: impl FnOnce(&Banc)) -> (Banc, Arc<Moteur>) {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    retirer(&m, &[MUR]).unwrap();
    changer(&b);
    (b, m)
}

fn lampes_sans(b: &Banc, chemins: &[&str], ici: bool) {
    let mut lampes = des_lampes();
    lampes.retain(|c, _| !chemins.contains(c));
    publier(b, OMAR, LAMPES, &lampes);
    if ici {
        b.demo.atelier.installer(LAMPES).unwrap();
    }
}

fn disparu_avant_l_envoi() {
    let (b, m) = retire_puis(|b| lampes_sans(b, &[MUR], true));
    let tache = envoyer(&b, &m, false);
    let attendu = refuse(Phase::Echec, "retrait_disparu", 1, "Lampes");
    assert_eq!(refus(&tache), attendu);
    let action = tache.erreur.as_ref().unwrap().action;
    assert_eq!(action, coeur::erreur::Action::Aucune);
    assert_eq!(versions(&b, MIEN), 1, "rien n'est parti");

    m.fermer();
    let m = b.ouvrir();
    assert_eq!(refus(&envoyer(&b, &m, false)), attendu);
    m.remettre_doublons(&moi()).unwrap();
    assert_eq!(photo(&b)[MUR], octets("mur", 900));
    assert_eq!(lies(&m)[0].etat, Etat::AJour);
    assert_eq!(versions(&b, MIEN), 1);

    fs::remove_file(dossier(&b).join(MUR)).unwrap();
    m.verifier(None).unwrap();
    m.cocher(&moi(), &[MUR.into()], true).unwrap();
    assert_eq!(envoyer(&b, &m, false).phase, Phase::Fini);
    assert!(!chemins_en_ligne(&b, MIEN).contains(MUR));
    m.fermer();
}

fn change_sans_disparaitre() {
    let (b, m) = retire_puis(|b| {
        let mut lampes = des_lampes();
        lampes.insert(MUR, octets("un mur refait", 900));
        publier(b, OMAR, LAMPES, &lampes);
        b.demo.atelier.installer(LAMPES).unwrap();
    });
    let tache = envoyer(&b, &m, false);
    let attendu = refuse(Phase::Echec, "retrait_disparu", 1, "Lampes");
    assert_eq!(refus(&tache), attendu);
    assert_eq!(versions(&b, MIEN), 1);

    let mut lampes = des_lampes();
    lampes.insert(TOIT, octets("neuf", 900));
    publier(&b, OMAR, LAMPES, &lampes);
    b.demo.atelier.installer(LAMPES).unwrap();
    let tache = envoyer(&b, &m, false);
    assert_eq!((tache.phase, tache.erreur), (Phase::Fini, None));
    m.fermer();
}

fn sorti_de_la_collection() {
    let (b, m) = retire_puis(|b| contenir(b, COLLECTION, &[MIEN, TRAINS]));
    let tache = envoyer(&b, &m, false);
    let attendu = refuse(Phase::Echec, "retrait_disparu", 1, "Lampes");
    assert_eq!(refus(&tache), attendu);
    m.fermer();

    let (b, m) = retire_puis(|b| {
        let cacher = |i: &mut steam::simule::ItemSimule| i.visibilite = Visibilite::Moi;
        b.demo.atelier.modifier_item(COLLECTION, cacher).unwrap();
    });
    assert_eq!(envoyer(&b, &m, false).erreur, None);
    m.fermer();
}

fn on_ne_peut_pas_savoir() {
    let inconnu = refuse(Phase::Echec, "retrait_inconnu", 1, "Lampes");
    let (b, m) = retire_puis(|b| lampes_sans(b, &[SOL], false));
    assert_eq!(refus(&envoyer(&b, &m, false)), inconnu);
    assert_eq!(
        a_telecharger(&m.doublons(&moi()).unwrap()),
        ["Lampes", "Trains"]
    );
    tout_chercher(&b, &m);
    let tache = envoyer(&b, &m, false);
    assert_eq!((tache.phase, tache.erreur), (Phase::Fini, None));
    m.fermer();

    let cacher = |i: &mut steam::simule::ItemSimule| i.visibilite = Visibilite::Moi;
    let (b, m) = retire_puis(|b| {
        let w = &b.demo.atelier;
        w.modifier_item(LAMPES, |i| i.contributeurs.clear())
            .unwrap();
        w.modifier_item(LAMPES, cacher).unwrap();
    });
    assert_eq!(refus(&envoyer(&b, &m, false)), inconnu);
    assert_eq!(versions(&b, MIEN), 1);
    m.fermer();
}

fn confirme_seulement_ce_qui_est_montre() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    tout_chercher(&b, &m);
    retirer(&m, &[MUR, SOL, TRAIN[0]]).unwrap();

    lampes_sans(&b, &[MUR], true);
    let mur = refuse(Phase::Echec, "retrait_disparu", 1, "Lampes");
    assert_eq!(refus(&envoyer(&b, &m, true)), mur);
    lampes_sans(&b, &[MUR, SOL], true);
    assert_eq!(refus(&envoyer(&b, &m, true)), mur, "le sol, pas le mur");
    publier(&b, JADE, TRAINS, &des_lampes());
    let trains = refuse(Phase::Echec, "retrait_inconnu", 3, "Trains");
    assert_eq!(refus(&envoyer(&b, &m, true)), trains);
    b.demo.atelier.installer(TRAINS).unwrap();
    let trains = refuse(Phase::Echec, "retrait_disparu", 3, "Trains");
    assert_eq!(refus(&envoyer(&b, &m, true)), trains);
    assert_eq!(versions(&b, MIEN), 1);
    assert_eq!(refus(&envoyer(&b, &m, false)), trains);
    assert_eq!(
        refus(&envoyer(&b, &m, true)),
        refuse(Phase::Echec, "retrait_disparu", 2, "Lampes")
    );
    let tache = envoyer(&b, &m, true);
    assert_eq!((tache.phase, tache.erreur), (Phase::Fini, None));
    assert_eq!(versions(&b, MIEN), 2);
    assert!(!chemins_en_ligne(&b, MIEN).contains(MUR));
    m.fermer();
}

fn remis_sans_sauvegarde() {
    let (b, m) = retire_puis(|b| lampes_sans(b, &[MUR], true));
    envoyer(&b, &m, false);
    fs::remove_dir_all(b.sauvegardes()).unwrap();
    m.remettre_doublons(&moi()).unwrap();
    assert_eq!(photo(&b)[MUR], octets("mur", 900));
    assert_eq!(versions(&b, MIEN), 1);
    m.verifier(None).unwrap();
    assert_eq!(lies(&m)[0].etat, Etat::AJour);
    m.fermer();

    let (b, m) = retire_puis(|b| lampes_sans(b, &[MUR], true));
    envoyer(&b, &m, false);
    poser(&b, MUR, b"mon nouveau mur");
    m.remettre_doublons(&moi()).unwrap();
    assert_eq!(photo(&b)[MUR], b"mon nouveau mur");
    m.fermer();
}

// ─── Les deux envoient ───────────────────────────────────────────────────────────────────────────

pub(super) struct Omar {
    b: Banc,
    m: Arc<Moteur>,
}

impl Omar {
    fn installe(monde: &Banc) -> Self {
        let b = monde.pc_de(OMAR);
        let w = &b.demo.atelier;
        w.installer(MIEN).unwrap();
        let place = b.racine().join("lampes");
        for (chemin, contenu) in des_lampes() {
            let fichier = place.join(chemin);
            fs::create_dir_all(fichier.parent().unwrap()).unwrap();
            fs::write(fichier, contenu).unwrap();
        }
        let m = b.ouvrir();
        b.poser_racine(&m);
        let sien = LienPropose {
            dossier: Some(place.display().to_string()),
            id: Some(LAMPES.to_string()),
            nom: "Lampes".into(),
            ..lien(&b)
        };
        m.enregistrer_liens(vec![sien]).unwrap();
        m.comparer(vec![LAMPES.to_string()]).unwrap();
        b.attendre_tout(&m);
        let vus = m
            .regler_collection(&LAMPES.to_string(), Some(LIEN.into()))
            .unwrap();
        assert!(vus.liste.iter().any(|d| d.chemin == MUR), "{vus:#?}");
        m.retirer_doublons(&LAMPES.to_string(), &[MUR.into()])
            .unwrap();
        Omar { b, m }
    }

    fn demande(&self) -> DemandeEnvoi {
        DemandeEnvoi {
            id: LAMPES.to_string(),
            ..demande()
        }
    }
}

fn deux_personnes_l_une_apres_l_autre() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    retirer(&m, &[MUR]).unwrap();
    let omar = Omar::installe(&b);

    omar.m.publier(vec![omar.demande()]).unwrap();
    let sienne = derniere(&omar.b, &omar.m, Sens::Publier);
    assert_eq!((sienne.phase, &sienne.erreur), (Phase::Fini, &None));
    assert!(!chemins_en_ligne(&b, LAMPES).contains(MUR));

    let inconnu = refuse(Phase::Echec, "retrait_inconnu", 1, "Lampes");
    assert_eq!(refus(&envoyer(&b, &m, false)), inconnu);
    b.demo.atelier.installer(LAMPES).unwrap();
    let disparu = refuse(Phase::Echec, "retrait_disparu", 1, "Lampes");
    assert_eq!(refus(&envoyer(&b, &m, true)), disparu);
    assert!(
        chemins_en_ligne(&b, MIEN).contains(MUR),
        "le serveur a le mur"
    );
    m.remettre_doublons(&moi()).unwrap();
    assert!(photo(&b).contains_key(MUR));
    omar.m.fermer();
    m.fermer();
}

fn deux_personnes_au_meme_moment() {
    let (mut perdus, mut arretes) = (0, 0);
    for tour in 0..6 {
        let b = monde();
        b.regler(Simulation {
            debit: Some(400_000),
            ..Simulation::default()
        });
        let m = ouvrir(&b);
        regler(&m);
        retirer(&m, &[MUR]).unwrap();
        let omar = Omar::installe(&b);
        omar.m.publier(vec![omar.demande()]).unwrap();
        std::thread::sleep(Duration::from_millis(tour * 25));
        m.publier(vec![demande()]).unwrap();
        let mienne = derniere(&b, &m, Sens::Publier);
        let sienne = derniere(&omar.b, &omar.m, Sens::Publier);

        let a_le_mur = |item| chemins_en_ligne(&b, item).contains(MUR);
        let perdu = !a_le_mur(MIEN) && !a_le_mur(LAMPES);
        perdus += usize::from(perdu);
        for tache in [&mienne, &sienne] {
            arretes += usize::from(tache.phase == Phase::Echec);
            if let Some(erreur) = &tache.erreur {
                assert!(erreur.code.starts_with("retrait_"), "{tache:#?}");
            }
        }
        if perdu {
            let averti = mienne.erreur.is_some() || sienne.erreur.is_some();
            assert!(averti, "personne ne le sait : {mienne:#?} {sienne:#?}");
            let (qui, moteur, id) = match &mienne.erreur {
                Some(_) => (&b, &m, moi()),
                None => (&omar.b, &omar.m, LAMPES.to_string()),
            };
            moteur.remettre_doublons(&id).unwrap();
            let encore = DemandeEnvoi { id, ..demande() };
            moteur.publier(vec![encore]).unwrap();
            let tache = derniere(qui, moteur, Sens::Publier);
            assert_eq!((tache.phase, &tache.erreur), (Phase::Fini, &None));
            assert!(a_le_mur(MIEN) || a_le_mur(LAMPES));
        }
        omar.m.fermer();
        m.fermer();
    }
    println!("le mur a disparu {perdus} fois, et {arretes} envois ont été arrêtés avant");
}
