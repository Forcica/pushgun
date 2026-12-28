use crate::commun::*;
use coeur::types::{
    DemandeEnvoi, Doublons, Etat, GenreDoublon, LienPropose, OrigineLien, Phase, Sens, Tache,
};
use coeur::Resultat;
use moteur::Moteur;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use steam::demo::{HUGO, JADE, LINA, OMAR};
use steam::Visibilite;

pub(super) const MIEN: u64 = 9_000_000_001;
pub(super) const LAMPES: u64 = 9_000_000_002;
pub(super) const TRAINS: u64 = 9_000_000_003;
pub(super) const CACHE: u64 = 9_000_000_004;
pub(super) const EFFACE: u64 = 9_000_000_005;
pub(super) const PARTIE: u64 = 9_000_000_006;
pub(super) const COLLECTION: u64 = 9_000_000_100;
pub(super) const LIEN: &str = "https://steamcommunity.com/sharedfiles/filedetails/?id=9000000100";
pub(super) const MUR: &str = "materials/ville/mur.vtf";
pub(super) const SOL: &str = "materials/ville/sol.vtf";
pub(super) const TOIT: &str = "materials/ville/toit.vtf";
pub(super) const PLUIE: &str = "sound/ville/pluie.wav";
pub(super) const TRAIN: [&str; 3] = [
    "models/ville/train.mdl",
    "models/ville/train.phy",
    "models/ville/train.vvd",
];

pub(super) const BUS: [&str; 2] = ["models/ville/bus.mdl", "models/ville/bus.vvd"];

// ─── Les Contents ────────────────────────────────────────────────────────────────────────────────

pub(super) fn octets(nom: &str, taille: usize) -> Vec<u8> {
    nom.bytes().cycle().take(taille).collect()
}

pub(super) fn lot(fichiers: &[(&'static str, &str, usize)]) -> BTreeMap<&'static str, Vec<u8>> {
    let fichiers = fichiers.iter();
    fichiers
        .map(|(chemin, contenu, taille)| (*chemin, octets(contenu, *taille)))
        .collect()
}

pub(super) fn mes_fichiers() -> BTreeMap<&'static str, Vec<u8>> {
    lot(&[
        (MUR, "mur", 900),
        (SOL, "mon sol", 900),
        (TOIT, "toit", 900),
        (PLUIE, "pluie", 150_000),
        ("sound/ville/clic.wav", "clic", 900),
        (TRAIN[0], "train mdl", 900),
        (TRAIN[1], "train phy", 900),
        (TRAIN[2], "train vvd", 900),
        (BUS[0], "bus mdl", 900),
        (BUS[1], "bus vvd", 900),
    ])
}

pub(super) fn des_lampes() -> BTreeMap<&'static str, Vec<u8>> {
    lot(&[
        (MUR, "mur", 900),
        (SOL, "leur sol", 900),
        ("materials/lampes/a.vmt", "lampe", 900),
    ])
}

pub(super) fn des_trains() -> BTreeMap<&'static str, Vec<u8>> {
    lot(&[
        (TRAIN[0], "train mdl", 900),
        (TRAIN[1], "train phy", 900),
        (TRAIN[2], "train vvd", 900),
        (BUS[0], "bus mdl", 900),
        (BUS[1], "autre bus", 900),
        ("sound/temps/pluie.wav", "pluie", 150_000),
        ("sound/temps/clic.wav", "clic", 900),
    ])
}

pub(super) fn publier(b: &Banc, par: u64, item: u64, fichiers: &BTreeMap<&'static str, Vec<u8>>) {
    let fichiers = fichiers.iter().map(|(c, o)| (*c, o.as_slice()));
    b.mettre_en_ligne(par, item, fichiers);
}

pub(super) fn monde() -> Banc {
    let b = Banc::compte(&[]);
    let w = &b.demo.atelier;
    for (compte, nom) in [(OMAR, "Omar"), (JADE, "Jade"), (HUGO, "Hugo")] {
        w.nommer(compte, nom).unwrap();
    }
    w.ajouter_item(MIEN, "Ville", HUGO, &[LINA, OMAR]).unwrap();
    w.ajouter_item(LAMPES, "Lampes", OMAR, &[LINA]).unwrap();
    w.ajouter_item(TRAINS, "Trains", JADE, &[]).unwrap();
    w.ajouter_item(CACHE, "Secret", HUGO, &[]).unwrap();
    publier(&b, LINA, MIEN, &mes_fichiers());
    publier(&b, OMAR, LAMPES, &des_lampes());
    publier(&b, JADE, TRAINS, &des_trains());
    publier(&b, HUGO, CACHE, &des_trains());
    w.installer(LAMPES).unwrap();
    w.modifier_item(CACHE, |i| i.visibilite = Visibilite::Moi)
        .unwrap();
    w.ajouter_collection(COLLECTION, "Le serveur", HUGO)
        .unwrap();
    contenir(&b, COLLECTION, &[MIEN, LAMPES, TRAINS, CACHE, EFFACE]);
    b
}

pub(super) fn contenir(b: &Banc, collection: u64, enfants: &[u64]) {
    let changer = |i: &mut steam::simule::ItemSimule| i.enfants = enfants.to_vec();
    b.demo.atelier.modifier_item(collection, changer).unwrap();
}

// ─── Sur le PC ───────────────────────────────────────────────────────────────────────────────────

pub(super) fn dossier(b: &Banc) -> PathBuf {
    b.racine().join("ville")
}

pub(super) fn poser(b: &Banc, chemin: &str, contenu: &[u8]) {
    let fichier = dossier(b).join(chemin);
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    fs::write(fichier, contenu).unwrap();
}

pub(super) fn ouvrir(b: &Banc) -> Arc<Moteur> {
    for (chemin, contenu) in mes_fichiers() {
        poser(b, chemin, &contenu);
    }
    let m = b.ouvrir();
    b.poser_racine(&m);
    m.enregistrer_liens(vec![lien(b)]).unwrap();
    m.comparer(vec![moi()]).unwrap();
    b.attendre_tout(&m);
    assert_eq!(lies(&m)[0].etat, Etat::AJour);
    m
}

pub(super) fn lien(b: &Banc) -> LienPropose {
    LienPropose {
        dossier: Some(dossier(b).display().to_string()),
        taille: None,
        nom: "Ville".into(),
        id: Some(moi()),
        titre_workshop: Some("Ville".into()),
        origine: OrigineLien::Aucune,
        vide: false,
        ignore: false,
        maj_le: None,
        fichiers: None,
        a_telecharger: None,
        image: None,
        types: Vec::new(),
    }
}

pub(super) fn moi() -> String {
    MIEN.to_string()
}

pub(super) fn regler(m: &Moteur) -> Doublons {
    m.regler_collection(&moi(), Some(LIEN.into())).unwrap()
}

pub(super) fn photo(b: &Banc) -> BTreeMap<String, Vec<u8>> {
    photo_brute(&dossier(b))
}

// ─── Gestes et résultats ─────────────────────────────────────────────────────────────────────────

pub(super) fn tout_chercher(b: &Banc, m: &Moteur) -> Doublons {
    m.chercher_doublons(&moi(), true).unwrap();
    let tache = derniere(b, m, Sens::Doublons);
    assert_eq!(tache.phase, Phase::Fini, "{tache:#?}");
    m.doublons(&moi()).unwrap()
}

pub(super) fn derniere(b: &Banc, m: &Moteur, sens: Sens) -> Tache {
    let mut taches = b.attendre_tout(m).into_iter();
    taches.rfind(|t| t.sens == sens).unwrap()
}

pub(super) fn demande() -> DemandeEnvoi {
    DemandeEnvoi {
        id: moi(),
        chemins: None,
        exclure: Vec::new(),
        note: String::new(),
        discord: false,
        retraits_confirmes: false,
    }
}

pub(super) fn envoyer(b: &Banc, m: &Arc<Moteur>, retraits_confirmes: bool) -> Tache {
    let demande = DemandeEnvoi {
        retraits_confirmes,
        ..demande()
    };
    m.publier(vec![demande]).unwrap();
    derniere(b, m, Sens::Publier)
}

pub(super) fn retirer(m: &Moteur, chemins: &[&str]) -> Resultat<Doublons> {
    let chemins: Vec<String> = chemins.iter().map(|c| (*c).to_owned()).collect();
    m.retirer_doublons(&moi(), &chemins)
}

pub(super) fn refus(tache: &Tache) -> (Phase, String, Option<serde_json::Value>, String) {
    let erreur = tache
        .erreur
        .as_ref()
        .unwrap_or_else(|| panic!("{tache:#?}"));
    let valeurs = serde_json::to_value(&erreur.valeurs).unwrap();
    let nom = valeurs["nom"].as_str().unwrap_or_default().to_owned();
    (
        tache.phase,
        erreur.code.clone(),
        valeurs.get("n").cloned(),
        nom,
    )
}

pub(super) fn refuse(
    phase: Phase,
    code: &str,
    n: usize,
    nom: &str,
) -> (Phase, String, Option<serde_json::Value>, String) {
    (phase, code.to_owned(), Some(n.into()), nom.to_owned())
}

pub(super) fn chemins_en_ligne(b: &Banc, item: u64) -> BTreeSet<String> {
    let rang = b.demo.atelier.item(item).unwrap().versions.len() - 1;
    let gma = b.demo.atelier.gma_en_ligne(item, rang).unwrap();
    let gma = coeur::gma::Gma::ouvrir(&gma).unwrap();
    gma.fichiers().iter().map(|f| f.chemin.clone()).collect()
}

pub(super) fn versions(b: &Banc, item: u64) -> usize {
    b.demo.atelier.item(item).unwrap().versions.len()
}

pub(super) fn resume(vus: &Doublons) -> Vec<(&str, GenreDoublon, Vec<u64>)> {
    let liste = vus.liste.iter();
    liste
        .map(|d| {
            let ailleurs = d.ailleurs.iter().map(|a| a.item.parse().unwrap());
            (d.chemin.as_str(), d.genre, ailleurs.collect())
        })
        .collect()
}

pub(super) fn a_telecharger(vus: &Doublons) -> Vec<&str> {
    vus.a_telecharger.iter().map(|m| m.titre.as_str()).collect()
}

pub(super) fn illisibles(vus: &Doublons) -> Vec<(u64, Option<&str>)> {
    let illisibles = vus.illisibles.iter();
    illisibles
        .map(|i| (i.item.parse().unwrap(), i.titre.as_deref()))
        .collect()
}
