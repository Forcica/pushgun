mod avis;
mod noms;
#[cfg(test)]
mod tests;

pub use crate::apercu::Lieu;
pub use avis::{Avis, Vignette};
pub use noms::candidates;

use crate::parcours::FichierLocal;
use serde::{Deserialize, Serialize};

pub const COTE: u32 = 80;
pub const NOMBRE: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texture {
    pub chemin: String,
    pub reel: String,
    pub taille: u64,
    pub date: i64,
}

impl Texture {
    pub fn de(fichier: &FichierLocal) -> Self {
        Self {
            chemin: fichier.chemin.clone(),
            reel: fichier.reel.clone(),
            taille: fichier.taille,
            date: fichier.date,
        }
    }

    pub fn est(&self, fichier: &FichierLocal) -> bool {
        (self.chemin.as_str(), self.taille, self.date)
            == (fichier.chemin.as_str(), fichier.taille, fichier.date)
    }
}

pub fn choisir(
    textures: Vec<Texture>,
    mut lire: impl FnMut(&Texture) -> Option<Vignette>,
) -> (Vec<Texture>, Vec<Texture>) {
    let mut prises: Vec<(Texture, Vignette)> = Vec::new();
    let mut grises = Vec::new();
    let mut ecartees = Vec::new();
    for texture in textures {
        if prises.len() == NOMBRE {
            break;
        }
        let Some(vignette) = lire(&texture) else {
            ecartees.push(texture);
            continue;
        };
        match vignette.avis() {
            Avis::Parlante if !prises.iter().any(|(_, v)| v.ressemble(&vignette)) => {
                prises.push((texture, vignette));
            }
            Avis::Grise => grises.push((texture, vignette)),
            _ => ecartees.push(texture),
        }
    }
    for (texture, vignette) in grises {
        if prises.len() < NOMBRE && !prises.iter().any(|(_, v)| v.ressemble(&vignette)) {
            prises.push((texture, vignette));
        } else {
            ecartees.push(texture);
        }
    }
    (prises.into_iter().map(|(t, _)| t).collect(), ecartees)
}
