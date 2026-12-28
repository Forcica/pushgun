use super::monde::{
    a_telecharger, contenir, derniere, des_trains, dossier, illisibles, moi, monde, octets, ouvrir,
    poser, publier, regler, resume, tout_chercher, BUS, CACHE, COLLECTION, EFFACE, LAMPES, LIEN,
    MUR, PLUIE, SOL, TRAIN, TRAINS,
};
use crate::commun::*;
use coeur::types::{GenreDoublon, Phase, Sens};
use std::collections::BTreeSet;
use std::fs;
use steam::demo::{HUGO, JADE};
use steam::{Nature, Visibilite};

tests! {
    liens_refuses
    une_collection
    collection_dans_une_collection
}

fn liens_refuses() {
    let b = monde();
    let w = &b.demo.atelier;
    let (vide, privee, sauvegarde) = (COLLECTION + 1, COLLECTION + 2, COLLECTION + 3);
    w.ajouter_collection(vide, "Vide", HUGO).unwrap();
    w.ajouter_collection(privee, "Privée", HUGO).unwrap();
    contenir(&b, privee, &[LAMPES]);
    w.modifier_item(privee, |i| i.visibilite = Visibilite::Moi)
        .unwrap();
    w.ajouter_item(sauvegarde, "Une partie", JADE, &[]).unwrap();
    w.modifier_item(sauvegarde, |i| i.nature = Nature::Autre)
        .unwrap();
    let m = ouvrir(&b);

    let rien = m.doublons(&moi()).unwrap();
    assert_eq!((&rien.collection, &rien.proposee), (&None, &None));
    assert!(rien.liste.is_empty() && rien.verifie_le.is_none());
    let sans = m.chercher_doublons(&moi(), false).unwrap_err();
    assert_eq!(sans.code, "collection_introuvable");
    for avant in [false, true] {
        if avant {
            regler(&m);
        }
        let connu = m.doublons(&moi()).unwrap();
        for (lien, code) in [
            ("bonjour".to_owned(), "lien_invalide"),
            (String::new(), "lien_invalide"),
            (
                "https://exemple.invalid/?id=9000000100".into(),
                "lien_invalide",
            ),
            ("9000099999".into(), "collection_introuvable"),
            (privee.to_string(), "collection_introuvable"),
            (LAMPES.to_string(), "pas_une_collection"),
            (sauvegarde.to_string(), "lien_invalide"),
            (vide.to_string(), "collection_vide"),
        ] {
            let refus = m.regler_collection(&moi(), Some(lien.clone()));
            assert_eq!(refus.unwrap_err().code, code, "{lien}");
            assert_eq!(m.doublons(&moi()).unwrap(), connu, "{lien}");
        }
    }
    assert!(m.regler_collection("404", Some(LIEN.into())).is_err());
    m.fermer();
}

fn une_collection() {
    use GenreDoublon::{Copie, Different, Identique};
    let b = monde();
    let m = ouvrir(&b);

    let debut = maintenant();
    let vus = regler(&m);
    let collection = vus.collection.clone().unwrap();
    assert_eq!(
        (collection.item, collection.titre, collection.contents),
        (COLLECTION.to_string(), "Le serveur".to_owned(), 5)
    );
    assert!(vus.verifie_le.unwrap() >= debut);
    assert_eq!(vus.compares, 1);
    assert_eq!(a_telecharger(&vus), ["Trains"]);
    assert!(vus.a_telecharger[0].taille > 150_000);
    assert_eq!(illisibles(&vus), [(CACHE, None), (EFFACE, None)]);
    let lampes = vec![LAMPES];
    let peu = [
        (MUR, Identique, lampes.clone()),
        (SOL, Different, lampes.clone()),
    ];
    assert_eq!(resume(&vus), peu);
    assert!(vus.liste.iter().all(|d| d.en_ligne));
    assert_eq!(vus.liste[0].ailleurs[0].titre, "Lampes");
    assert_eq!(m.doublons(&moi()).unwrap(), vus);

    m.chercher_doublons(&moi(), false).unwrap();
    assert_eq!(derniere(&b, &m, Sens::Doublons).phase, Phase::Fini);
    assert_eq!(a_telecharger(&m.doublons(&moi()).unwrap()), ["Trains"]);

    let vus = tout_chercher(&b, &m);
    assert_eq!((vus.compares, vus.a_telecharger.len()), (2, 0));
    let trains = vec![TRAINS];
    let tout = BTreeSet::from([
        (MUR, Identique, lampes.clone()),
        (SOL, Different, lampes),
        (TRAIN[0], Identique, trains.clone()),
        (TRAIN[1], Identique, trains.clone()),
        (TRAIN[2], Identique, trains.clone()),
        (BUS[0], Different, trains.clone()),
        (BUS[1], Different, trains.clone()),
        (PLUIE, Copie, trains),
    ]);
    assert_eq!(BTreeSet::from_iter(resume(&vus)), tout);
    let pluie = vus.liste.iter().find(|d| d.chemin == PLUIE).unwrap();
    assert_eq!(pluie.ailleurs[0].chemin, "sound/temps/pluie.wav");
    let groupes: BTreeSet<_> = vus.liste.iter().filter_map(|d| d.groupe.clone()).collect();
    assert_eq!(groupes.len(), 2);

    poser(&b, "materials/lampes/a.vmt", &octets("lampe", 900));
    m.verifier(None).unwrap();
    let neuf = m.doublons(&moi()).unwrap();
    let neuf = neuf.liste.iter().find(|d| d.chemin.contains("lampes/a"));
    assert!(!neuf.unwrap().en_ligne);
    fs::remove_file(dossier(&b).join("materials/lampes/a.vmt")).unwrap();
    m.verifier(None).unwrap();

    assert!(m.controler(&moi(), None).unwrap().doublons.is_empty());
    m.fermer();

    b.demo.atelier.fermer_steam();
    let m = b.ouvrir();
    let apres = m.doublons(&moi()).unwrap();
    assert_eq!(apres, vus);

    let mut trains = des_trains();
    trains.remove(TRAIN[0]);
    publier(&b, JADE, TRAINS, &trains);
    m.chercher_doublons(&moi(), false).unwrap();
    derniere(&b, &m, Sens::Doublons);
    let vus = m.doublons(&moi()).unwrap();
    assert_eq!(resume(&vus), peu);
    assert_eq!(a_telecharger(&vus), ["Trains"]);

    let listes = b.donnees().join("listes");
    assert!(fs::read_dir(&listes).unwrap().count() > 0);
    let vus = m.regler_collection(&moi(), None).unwrap();
    assert_eq!(vus.collection, None);
    assert_eq!(vus.proposee.unwrap().titre, "Le serveur");
    assert!(vus.liste.is_empty() && vus.illisibles.is_empty());
    regler(&m);
    m.regler_collection(&moi(), None).unwrap();
    m.fermer();
}

fn collection_dans_une_collection() {
    let b = monde();
    let w = &b.demo.atelier;
    let dedans = COLLECTION + 1;
    w.ajouter_collection(dedans, "Les trains", JADE).unwrap();
    contenir(&b, COLLECTION, &[LAMPES, dedans, LAMPES]);
    contenir(&b, dedans, &[TRAINS, LAMPES, COLLECTION]);
    let m = ouvrir(&b);
    let vus = regler(&m);
    assert_eq!(vus.collection.unwrap().contents, 2);
    assert_eq!((vus.compares, vus.liste.len()), (1, 2));
    assert_eq!(a_telecharger(&m.doublons(&moi()).unwrap()), ["Trains"]);
    m.fermer();
}
