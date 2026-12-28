mod copier;

use crate::secret::Coffre;
use crate::{erreurs, stockage, NOM_DU_VERROU};
use coeur::{exiger_place, Resultat, Verrou};
use copier::{
    a_copier, a_cote, comparer, contenu, copier, creer, maniere, nom_de, relatif, renommer, vider,
    Maniere,
};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::{self, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

const FICHIER: &str = "demenagement.json";
const PROVISOIRE: &str = ".reprise";
const ECARTE: &str = ".vide";
const PAS_REPRIS: [&str; 5] = [
    "EBWebView",
    "apercus",
    "vignettes",
    NOM_DU_VERROU,
    "steam/envoi.verrou",
];

const SANS_VALEUR: [&str; 8] = [
    "EBWebView",
    "apercus",
    "vignettes",
    "images",
    NOM_DU_VERROU,
    "journal.txt",
    "journal.ancien.txt",
    "fenetre.json",
];

pub struct Lieux {
    pub nom: String,
    pub donnees: PathBuf,
    pub sauvegardes: PathBuf,
    pub coffre: Box<dyn Coffre>,
}

#[must_use]
pub struct Demenagement {
    _verrous: Vec<Verrou>,
    pub fait: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Marque {
    de: String,
    discord: bool,
}

pub fn demenager(anciens: &[Lieux], neuf: &Lieux) -> Resultat<Demenagement> {
    faire(anciens, neuf, &|| {})
}

fn faire(anciens: &[Lieux], neuf: &Lieux, etape: &dyn Fn()) -> Resultat<Demenagement> {
    let verrous = tenir(anciens, neuf)?;
    let mut fait = None;
    let mut marque = stockage::lire::<Marque>(&neuf.donnees.join(FICHIER))?.bon();
    if marque.is_none() && est_neuf(&neuf.donnees) {
        let debut = Instant::now();
        let mut reprises = 0;
        for ancien in anciens {
            reprises += reprendre_sauvegardes(ancien, neuf, etape)
                .map_err(|e| erreurs::demenagement_rate(e, &ancien.nom, &neuf.nom))?;
        }
        let source = anciens.iter().find(|a| !est_neuf(&a.donnees));
        let mut fichiers = 0;
        if let Some(ancien) = source {
            let (nouvelle, copies) = reprendre_donnees(ancien, neuf, etape)
                .map_err(|e| erreurs::demenagement_rate(e, &ancien.nom, &neuf.nom))?;
            marque = Some(nouvelle);
            fichiers = copies;
        }
        if fichiers + reprises > 0 {
            let duree = debut.elapsed().as_millis();
            fait = Some(format!(
                "data taken over from the previous name: {fichiers} files, {reprises} backups, {duree} ms"
            ));
        }
    }
    if let Some(marque) = marque {
        let _ = fs::remove_dir_all(a_cote(&neuf.donnees, ECARTE));
        if !marque.discord {
            reprendre_secret(anciens, neuf, marque);
        }
    }
    Ok(Demenagement {
        _verrous: verrous,
        fait,
    })
}

// ─── Un seul outil à la fois ─────────────────────────────────────────────────────────────────────

fn tenir(anciens: &[Lieux], neuf: &Lieux) -> Resultat<Vec<Verrou>> {
    let mut tenus = Vec::new();
    for ancien in anciens.iter().filter(|a| a.donnees.is_dir()) {
        let verrou = Verrou::ouvrir(&ancien.donnees.join(NOM_DU_VERROU));
        let Ok(verrou) = verrou else {
            continue;
        };
        let ouvert = matches!(verrou.essayer(), Err(TryLockError::WouldBlock));
        let steam = ancien.donnees.join("steam");
        if steam.is_dir() && steam::separe::envoi_en_cours(&steam) {
            return Err(erreurs::ancien_outil_envoie(&ancien.nom, &neuf.nom));
        }
        if ouvert {
            return Err(erreurs::ancien_outil_ouvert(&ancien.nom, &neuf.nom));
        }
        tenus.push(verrou);
    }
    Ok(tenus)
}

fn est_neuf(donnees: &Path) -> bool {
    let sans_valeur = |e: fs::DirEntry| {
        let nom = e.file_name();
        SANS_VALEUR.iter().any(|connu| nom == OsStr::new(connu))
    };
    match fs::read_dir(donnees) {
        Ok(mut entrees) => entrees.all(|e| e.is_ok_and(sans_valeur)),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

// ─── Les sauvegardes ─────────────────────────────────────────────────────────────────────────────

fn reprendre_sauvegardes(ancien: &Lieux, neuf: &Lieux, etape: &dyn Fn()) -> Resultat<usize> {
    let racine = &ancien.sauvegardes;
    if !racine.is_dir() || *racine == neuf.sauvegardes {
        return Ok(0);
    }
    let provisoire = a_cote(&neuf.sauvegardes, PROVISOIRE);
    vider(&provisoire)?;
    let mut faites = 0;
    for date in contenu(racine)? {
        let entrees = if date.is_dir() {
            contenu(&date)?
        } else {
            vec![date]
        };
        for entree in entrees {
            let cible = neuf.sauvegardes.join(relatif(&entree, racine));
            if fs::symlink_metadata(&cible).is_ok() {
                continue;
            }
            let ici = provisoire.join(faites.to_string());
            creer(&provisoire)?;
            etape();
            copier(&entree, &ici, &|_| Maniere::Lier, Path::new(""), etape)?;
            comparer(&entree, &ici, &|_| Maniere::Lier)?;
            if let Some(parent) = cible.parent() {
                creer(parent)?;
            }
            etape();
            renommer(&ici, &cible)?;
            etape();
            faites += 1;
        }
    }
    vider(&provisoire)?;
    Ok(faites)
}

// ─── Les données ─────────────────────────────────────────────────────────────────────────────────

fn reprendre_donnees(ancien: &Lieux, neuf: &Lieux, etape: &dyn Fn()) -> Resultat<(Marque, usize)> {
    let provisoire = a_cote(&neuf.donnees, PROVISOIRE);
    let ecarte = a_cote(&neuf.donnees, ECARTE);
    vider(&provisoire)?;
    vider(&ecarte)?;
    etape();
    if let Some(parent) = neuf.donnees.parent() {
        creer(parent)?;
        exiger_place(parent, a_copier(&ancien.donnees, Path::new(""))?)?;
    }
    copier(&ancien.donnees, &provisoire, &maniere, Path::new(""), etape)?;
    let fichiers = comparer(&ancien.donnees, &provisoire, &maniere)?;
    let marque = Marque {
        de: nom_de(&ancien.donnees),
        discord: false,
    };
    stockage::ecrire(&provisoire.join(FICHIER), &marque)?;
    etape();
    if neuf.donnees.exists() {
        renommer(&neuf.donnees, &ecarte)?;
        etape();
    }
    renommer(&provisoire, &neuf.donnees)?;
    etape();
    Ok((marque, fichiers))
}

fn reprendre_secret(anciens: &[Lieux], neuf: &Lieux, marque: Marque) {
    let ancien = anciens.iter().find(|a| nom_de(&a.donnees) == marque.de);
    let secret = ancien.and_then(|a| a.coffre.lire());
    let repris = match secret.filter(|_| neuf.coffre.lire().is_none()) {
        Some(secret) => neuf.coffre.ecrire(Some(&secret)).is_ok(),
        None => true,
    };
    if repris {
        let marque = Marque {
            discord: true,
            ..marque
        };
        let _ = stockage::ecrire(&neuf.donnees.join(FICHIER), &marque);
    }
}

#[cfg(test)]
mod tests;
