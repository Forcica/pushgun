use crate::commun::*;
use coeur::types::Content;
use moteur::Moteur;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use steam::demo::OMAR;

pub(super) fn omar_publie(b: &Banc, numero: u32, contenu: &Photo) {
    let (gma, fichiers) = ecrire_gma(contenu);
    let fiche = b.fiche_de(numero, "Omar", OMAR, maintenant() - 300, &fichiers);
    b.publier_octets(OMAR, numero, gma, &fiche.ecrire());
}

pub(super) fn copier_dossier(de: &Path, vers: &Path) {
    for (chemin, octets) in photo_brute(de) {
        let vers = vers.join(chemin);
        fs::create_dir_all(vers.parent().unwrap()).unwrap();
        fs::write(vers, octets).unwrap();
    }
}

pub(super) fn relier(b: &Banc, m: &Arc<Moteur>, numero: u32, dossier: &Path) {
    let mut lien = b.lien(numero);
    lien.dossier = Some(dossier.display().to_string());
    m.enregistrer_liens(vec![lien]).unwrap();
}

pub(super) fn verifier(b: &Banc, m: &Arc<Moteur>, numero: u32) -> Content {
    m.verifier(Some(vec![b.id(numero)])).unwrap();
    b.content(m, numero)
}

pub(super) fn recuperer(b: &Banc, m: &Arc<Moteur>, numero: u32) -> coeur::types::Tache {
    m.recuperer(vec![b.id(numero)]).unwrap();
    b.attendre(m).pop().unwrap()
}

pub(super) fn publier(b: &Banc, m: &Arc<Moteur>, numero: u32) -> coeur::types::Tache {
    m.publier(vec![b.demande(numero, "Essai")]).unwrap();
    b.attendre(m).pop().unwrap()
}
