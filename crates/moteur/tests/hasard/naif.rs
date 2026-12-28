use super::monde::{groupe, suivis, Monde};
use crate::fabrique::Photo;

use coeur::types::{Etat, Garder};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Cote {
    Moi,
    Eux,
    DesDeux,
}

pub(super) struct Naif {
    pub(super) ecarts: BTreeMap<String, Cote>,
    pub(super) dossier: Photo,
    pub(super) en_ligne: Photo,
    pub(super) base: Option<Photo>,
}

impl Naif {
    pub(super) fn nouveau(base: Option<&Photo>, dossier: &Photo, en_ligne: &Photo) -> Self {
        let tous: BTreeSet<&String> = base
            .into_iter()
            .flat_map(|b| b.keys())
            .chain(dossier.keys())
            .chain(en_ligne.keys())
            .collect();
        let mut ecarts = BTreeMap::new();
        for chemin in tous {
            let (d, e) = (dossier.get(chemin), en_ligne.get(chemin));
            if d == e {
                continue;
            }
            let cote = match base {
                None => Cote::DesDeux,
                Some(b) if b.get(chemin) == e => Cote::Moi,
                Some(b) if b.get(chemin) == d => Cote::Eux,
                Some(_) => Cote::DesDeux,
            };
            ecarts.insert(chemin.clone(), cote);
        }
        let copie = ecarts.clone();
        for (chemin, cote) in &mut ecarts {
            let g = groupe(chemin);
            if copie
                .iter()
                .any(|(c, autre)| groupe(c) == g && autre != cote)
            {
                *cote = Cote::DesDeux;
            }
        }
        Naif {
            ecarts,
            dossier: dossier.clone(),
            en_ligne: en_ligne.clone(),
            base: base.cloned(),
        }
    }

    pub(super) fn vide(&self) -> bool {
        self.dossier.is_empty()
    }

    pub(super) fn evident(&self) -> bool {
        !self.vide() && self.ecarts.values().all(|c| *c == Cote::Moi)
    }

    pub(super) fn conflits(&self) -> BTreeSet<String> {
        let en_conflit = self.ecarts.iter().filter(|(_, c)| **c == Cote::DesDeux);
        en_conflit.map(|(chemin, _)| groupe(chemin)).collect()
    }

    fn change_ici(&self, chemin: &str) -> bool {
        self.base
            .as_ref()
            .is_none_or(|b| b.get(chemin) != self.dossier.get(chemin))
    }

    pub(super) fn coche(&self, chemin: &str, cases: &BTreeMap<String, bool>) -> bool {
        let g = groupe(chemin);
        cases.get(&g).copied().unwrap_or_else(|| {
            self.ecarts
                .keys()
                .any(|c| groupe(c) == g && self.change_ici(c) && self.dossier.contains_key(c))
        })
    }

    pub(super) fn etat(&self, cases: &BTreeMap<String, bool>) -> (Etat, u32, u32, u32) {
        if self.vide() {
            return (Etat::DossierVide, 0, 0, 0);
        }
        let laisse = |c: &str| cases.get(&groupe(c)) == Some(&false);
        let mut a_publier = 0;
        let mut decoches = 0;
        for chemin in self.ecarts.keys().filter(|c| self.change_ici(c)) {
            if laisse(chemin) {
                decoches += 1;
            } else {
                a_publier += 1;
            }
        }
        let conflits = self.conflits().len() as u32;
        let miens = self
            .ecarts
            .iter()
            .any(|(chemin, cote)| *cote == Cote::Moi && !laisse(chemin));
        let leurs = self.ecarts.values().any(|c| *c == Cote::Eux);
        let etat = match (conflits > 0, leurs, miens) {
            (true, ..) if self.base.is_none() => Etat::ATrancher,
            (true, ..) => Etat::Conflit,
            (_, true, true) => Etat::RecupererPuisPublier,
            (_, true, false) => Etat::ARecuperer,
            (_, false, true) => Etat::APublier,
            (_, false, false) => Etat::AJour,
        };
        (etat, a_publier, decoches, conflits)
    }

    pub(super) fn recuperer(&self, choix: &BTreeMap<String, Garder>) -> Result<Photo, ()> {
        let mut apres = self.dossier.clone();
        for (chemin, cote) in &self.ecarts {
            let prendre = match (choix.get(&groupe(chemin)), cote) {
                _ if self.vide() => true,
                (Some(garder), _) => *garder == Garder::Leur,
                (None, Cote::Eux) => true,
                (None, Cote::Moi) => false,
                (None, Cote::DesDeux) => return Err(()),
            };
            if prendre {
                match self.en_ligne.get(chemin) {
                    Some(octets) => apres.insert(chemin.clone(), octets.clone()),
                    None => apres.remove(chemin),
                };
            }
        }
        Ok(apres)
    }

    pub(super) fn publier(&self, coche: impl Fn(&str) -> bool) -> Option<Photo> {
        let mut apres = self.en_ligne.clone();
        let mut change = false;
        for chemin in self.ecarts.keys().filter(|c| coche(c)) {
            change = true;
            match self.dossier.get(chemin) {
                Some(octets) => apres.insert(chemin.clone(), octets.clone()),
                None => apres.remove(chemin),
            };
        }
        (change && !self.vide()).then_some(apres)
    }
}

impl Monde {
    pub(super) fn naif(&self, qui: usize) -> Naif {
        let en_ligne = self.en_ligne();
        let dossier = suivis(&self.photo(qui));
        let j = &self.joueurs[qui];
        let base = match &j.base {
            Some(_) if j.rang != self.versions() - 1 && self.hors_outil() => None,
            autre => autre.as_ref(),
        };
        Naif::nouveau(base, &dossier, &en_ligne)
    }

    pub(super) fn naif_sur(&self, qui: usize, en_ligne: &Photo) -> Naif {
        let dossier = suivis(&self.photo(qui));
        Naif::nouveau(self.joueurs[qui].base.as_ref(), &dossier, en_ligne)
    }
}
