use crate::application::{appliquer, Demande, Geste};
pub use crate::application::{reprendre, reprise_en_attente, Reprise};
use crate::comparer::{Comparaison, Reponse};
use crate::etat::Base;
use crate::gma::Gma;
use crate::parcours::Inventaire;
use crate::sauvegardes::{Motif, Sauvegardes};
use crate::types::Fichier;
use crate::version::Marque;
use crate::{Erreur, Resultat, Suivi};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub struct Recuperation<'a> {
    pub id: &'a str,
    pub nom: &'a str,
    pub inventaire: &'a Inventaire,
    pub comparaison: &'a Comparaison,
    pub reponse: Reponse<'a>,
    pub gma: &'a Gma,
    pub version: u32,
    pub maj_le: u64,
    pub marque: Option<Marque>,
    pub version_avant: Option<u32>,
    pub sauvegardes: &'a Sauvegardes,
    pub fichier_base: &'a Path,
}

#[derive(Debug, Clone)]
pub struct Bilan {
    pub ajoutes: usize,
    pub modifies: usize,
    pub supprimes: usize,
    pub sauvegarde: Option<PathBuf>,
    pub base: Base,
}

pub fn recuperer(demande: Recuperation, suivi: Suivi) -> Resultat<Bilan> {
    let Recuperation {
        inventaire, gma, ..
    } = demande;
    let operations = demande.comparaison.planifier(demande.reponse)?;
    let casse = Casse::de(inventaire);
    let mut gestes = Vec::with_capacity(operations.len());
    for operation in operations {
        let chemin = operation.chemin;
        if operation.apres != gma.trouver(&chemin).map(Fichier::contenu) {
            return Err(
                Erreur::inattendu("the comparison is about another version").avec_chemin(chemin)
            );
        }
        let reel = match inventaire.trouver(&chemin) {
            Some((local, _)) => local.reel.clone(),
            None => casse.retrouver(&chemin),
        };
        gestes.push(Geste {
            chemin,
            reel,
            avant: operation.avant,
            apres: operation.apres,
        });
    }
    let nombre = |avant: bool, apres: bool| {
        gestes
            .iter()
            .filter(|g| (g.avant.is_some(), g.apres.is_some()) == (avant, apres))
            .count()
    };
    let (ajoutes, modifies, supprimes) =
        (nombre(false, true), nombre(true, true), nombre(true, false));
    let base = Base::nouvelle(demande.version, demande.maj_le, gma.fichiers().to_vec())
        .avec_marque(demande.marque);
    let deposer = |geste: &Geste, vers: &Path, compte: &dyn Fn(u64) -> Resultat<()>| {
        gma.extraire_en_comptant(&geste.chemin, vers, compte)
    };
    let sauvegarde = appliquer(
        Demande {
            dossier: &inventaire.dossier,
            id: demande.id,
            nom: demande.nom,
            gestes,
            deposer: &deposer,
            sauvegardes: demande.sauvegardes,
            motif: Motif::Recuperation,
            version: demande.version_avant,
            base: Some((demande.fichier_base, base.clone())),
        },
        suivi,
    )?;
    Ok(Bilan {
        ajoutes,
        modifies,
        supprimes,
        sauvegarde,
        base,
    })
}

struct Casse<'a>(HashMap<&'a str, &'a str>);

impl<'a> Casse<'a> {
    fn de(inventaire: &'a Inventaire) -> Self {
        let mut dossiers = HashMap::new();
        for (fichier, _) in &inventaire.suivis {
            let mut paire = (fichier.chemin.as_str(), fichier.reel.as_str());
            while let (Some((chemin, _)), Some((reel, _))) =
                (paire.0.rsplit_once('/'), paire.1.rsplit_once('/'))
            {
                if dossiers.insert(chemin, reel).is_some() {
                    break;
                }
                paire = (chemin, reel);
            }
        }
        Self(dossiers)
    }

    fn retrouver(&self, chemin: &str) -> String {
        let mut parent = chemin;
        while let Some((dossier, _)) = parent.rsplit_once('/') {
            if let Some(reel) = self.0.get(dossier) {
                return format!("{reel}{}", &chemin[dossier.len()..]);
            }
            parent = dossier;
        }
        chemin.to_owned()
    }
}

#[cfg(test)]
mod tests;
