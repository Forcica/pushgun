use super::monde::{
    chemins_en_ligne, des_lampes, des_trains, envoyer, moi, monde, octets, ouvrir, photo, poser,
    publier, regler, retirer, tout_chercher, versions, LAMPES, MIEN, MUR, PLUIE, SOL, TOIT, TRAIN,
    TRAINS,
};
use crate::commun::*;
use coeur::types::{Etat, Genre, GenreDoublon, Phase};
use std::fs;
use std::path::PathBuf;
use steam::demo::{JADE, LINA, OMAR};

tests! {
    retirer_un_modele_en_entier
    retirer_puis_publier
    un_des_deux_a_change
}

fn retirer_un_modele_en_entier() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    tout_chercher(&b, &m);
    let avant = photo(&b);

    let vus = retirer(&m, &TRAIN[1..2]).unwrap();
    assert!(vus
        .liste
        .iter()
        .all(|d| !TRAIN.contains(&d.chemin.as_str())));
    let mut voulu = avant.clone();
    voulu.retain(|c, _| !TRAIN.contains(&c.as_str()));
    assert_eq!(photo(&b), voulu);
    assert_eq!(versions(&b, MIEN), 1, "rien ne part sans Publier");

    let changements = m.changements(&moi()).unwrap().dossier;
    let partent: Vec<&str> = changements
        .iter()
        .filter(|c| c.genre == Genre::Supprime && c.coche)
        .map(|c| c.chemin.as_str())
        .collect();
    assert_eq!(partent, TRAIN);

    let gardes: Vec<PathBuf> = TRAIN
        .iter()
        .flat_map(|c| chercher(&b.sauvegardes(), c))
        .collect();
    assert_eq!(gardes.len(), 3);
    for (chemin, garde) in TRAIN.iter().zip(gardes) {
        assert_eq!(fs::read(garde).unwrap(), avant[*chemin], "{chemin}");
    }

    let vus = retirer(&m, &[SOL, PLUIE]).unwrap();
    assert_eq!(vus.liste.len(), 3);
    assert_eq!(photo(&b).len(), 5);
    m.fermer();
}

pub(super) fn chercher(dossier: &std::path::Path, fin: &str) -> Vec<PathBuf> {
    let mut trouves = Vec::new();
    let Ok(entrees) = fs::read_dir(dossier) else {
        return trouves;
    };
    for chemin in entrees.map(|e| e.unwrap().path()) {
        if chemin.is_dir() {
            trouves.extend(chercher(&chemin, fin));
        } else if chemin.ends_with(fin) {
            trouves.push(chemin);
        }
    }
    trouves
}

fn retirer_puis_publier() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    tout_chercher(&b, &m);
    retirer(&m, &[MUR, TRAIN[0]]).unwrap();
    let tache = envoyer(&b, &m, false);
    assert_eq!((tache.phase, &tache.erreur), (Phase::Fini, &None));
    let en_ligne = chemins_en_ligne(&b, MIEN);
    assert!(!en_ligne.contains(MUR) && TRAIN.iter().all(|c| !en_ligne.contains(*c)));
    assert!(en_ligne.contains(SOL));
    assert_eq!(lies(&m)[0].etat, Etat::AJour);

    let mut lampes = des_lampes();
    lampes.remove(MUR);
    publier(&b, OMAR, LAMPES, &lampes);
    poser(&b, TOIT, b"refait");
    m.verifier(None).unwrap();
    let tache = envoyer(&b, &m, false);
    assert_eq!((tache.phase, &tache.erreur), (Phase::Fini, &None));
    let avant = photo(&b);
    m.remettre_doublons(&moi()).unwrap();
    assert_eq!(photo(&b), avant);
    m.fermer();
}

fn un_des_deux_a_change() {
    let b = monde();
    let m = ouvrir(&b);
    regler(&m);
    tout_chercher(&b, &m);
    let refuse = |chemins: &[&str], quoi: &str| {
        let avant = photo(&b);
        let erreur = retirer(&m, chemins).unwrap_err();
        assert_eq!(erreur.code, "doublon_change", "{quoi}");
        assert_eq!(photo(&b), avant, "{quoi} : rien ne bouge");
        assert!(!b.sauvegardes().exists(), "{quoi}");
    };

    refuse(&[TOIT], "jamais un doublon");
    refuse(&["../../dehors.vtf"], "un chemin inventé");
    let mien = octets("mur", 900);
    let mut autre = mien.clone();
    autre[500] ^= 1;
    poser(&b, MUR, &autre);
    refuse(&[MUR, TRAIN[0]], "le mien a changé");
    let vus = m.doublons(&moi()).unwrap();
    let mur = vus.liste.iter().find(|d| d.chemin == MUR).unwrap();
    assert_eq!(mur.genre, GenreDoublon::Different, "l'écran le dit ensuite");
    poser(&b, MUR, &mien);
    refuse(&[MUR], "différent, puis identique : pas ce qui est montré");
    m.doublons(&moi()).unwrap();

    let gma = b
        .demo
        .dossier_atelier
        .join(format!("installes/{LINA}/{LAMPES}/content.gma"));
    let sain = fs::read(&gma).unwrap();
    let mut abime = sain.clone();
    let ou = sain.windows(900).position(|f| f == mien).unwrap();
    abime[ou + 500] ^= 1;
    let date = fs::metadata(&gma).unwrap().modified().unwrap();
    fs::write(&gma, &abime).unwrap();
    fs::File::options()
        .write(true)
        .open(&gma)
        .unwrap()
        .set_modified(date)
        .unwrap();
    refuse(&[MUR], "le sien a changé");
    fs::write(&gma, &sain).unwrap();

    let trains = b
        .demo
        .dossier_atelier
        .join(format!("installes/{LINA}/{TRAINS}"));
    fs::remove_dir_all(&trains).unwrap();
    let mut neufs = des_trains();
    neufs.insert(TRAIN[2], octets("un autre train", 900));
    let (bon, vieux) = (des_trains(), versions(&b, TRAINS));
    publier(&b, JADE, TRAINS, &neufs);
    refuse(&[TRAIN[0]], "sa page a changé");
    assert_eq!(versions(&b, TRAINS), vieux + 1);
    publier(&b, JADE, TRAINS, &bon);
    tout_chercher(&b, &m);
    fs::remove_dir_all(&trains).unwrap();
    retirer(&m, &[TRAIN[0]]).unwrap();
    assert!(TRAIN.iter().all(|c| !photo(&b).contains_key(*c)));
    m.fermer();
}
