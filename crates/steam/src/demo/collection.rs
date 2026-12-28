use super::fichiers::{chemins, contenu, gma, wav, Alea, Fichiers};
use super::{ecrire, Decor, Demo, Genre, COLLECTION, JOUR, OMAR, PERSONNES};
use crate::simule::PublicationSimulee;
use crate::{ErreurSteam, Id, Resultat, Visibilite};
use std::fs;

const DECORS: Id = COLLECTION + 1;
const VITRINES: Id = COLLECTION + 2;
const CACHE: Id = COLLECTION + 3;
const RETIRE: Id = COLLECTION + 4;

pub(super) fn creer_collection(demo: &Demo, decor: &Decor, maintenant: u64) -> Resultat<()> {
    let mut alea = Alea::nouveau(COLLECTION, decor);
    let armes = demo.racine.join("armes");
    let orage = wav(90, &mut alea);
    let chemin = armes.join("sound/weapons/armes/orage.wav");
    ecrire(&chemin, &orage, maintenant.saturating_sub(JOUR))?;
    let des_armes = |modele: &str| -> Resultat<Fichiers> {
        let fins = ["mdl", "vvd", "phy", "dx90.vtx", "dx80.vtx"];
        let modele = fins
            .iter()
            .map(|fin| format!("models/armes/{modele}.{fin}"));
        modele
            .map(|chemin| {
                let source = armes.join(&chemin);
                let octets = fs::read(&source).map_err(|e| ErreurSteam::disque(&source, &e))?;
                Ok((chemin, octets))
            })
            .collect()
    };

    let mut decors = des_armes("objet_01")?;
    decors.insert("sound/ambient/ville/orage.wav".into(), orage);
    let mut neufs = chemins(Genre::Materiaux, "ville", 12);
    neufs.push("sound/weapons/armes/coup_00.wav".into());
    decors.extend(neufs.into_iter().map(|c| {
        let octets = contenu(&c, &mut alea);
        (c, octets)
    }));
    let mut vitrines = des_armes("objet_00")?;
    let voisins = chemins(Genre::Modeles, "vitrines", 16).into_iter();
    vitrines.extend(voisins.map(|c| {
        let octets = contenu(&c, &mut alea);
        (c, octets)
    }));
    let cache = Fichiers::from([("lua/autorun/essais.lua".into(), b"-- essais".to_vec())]);

    let w = &demo.atelier;
    for (id, titre, (par, auteur), fichiers) in [
        (DECORS, "Décors de la ville", PERSONNES[2], decors),
        (VITRINES, "Vitrines", PERSONNES[3], vitrines),
        (CACHE, "Essais", PERSONNES[4], cache),
    ] {
        w.ajouter_item(id, titre, par, &[])?;
        w.publier_comme(&PublicationSimulee {
            par,
            id,
            gma: gma(titre, auteur, maintenant, &fichiers),
            note: String::new(),
            metadonnees: String::new(),
        })?;
    }
    w.installer(DECORS)?;
    w.modifier_item(CACHE, |i| i.visibilite = Visibilite::Moi)?;
    w.ajouter_collection(COLLECTION, "Serveur du port", OMAR)?;
    let siens = demo.addons.iter().filter_map(|a| a.id);
    let enfants = siens.chain([DECORS, VITRINES, CACHE, RETIRE]).collect();
    w.modifier_item(COLLECTION, |i| i.enfants = enfants)
}
