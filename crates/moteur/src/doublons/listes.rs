use super::Recherche;
use crate::fiche::{EnLigneConnu, Fiche, GmaConnu};
use crate::Moteur;
use coeur::doublons::{chercher, Trouve};
use coeur::etat::Base;
use coeur::gma::Gma;
use coeur::types::{
    ATelecharger, Ailleurs, Contenu, Doublon, Fichier, GenreDoublon, Id, Illisible,
};
use coeur::{regles, Erreur, Resultat};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

// ─── Les autres Contents ─────────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub(super) struct Voisinage {
    pub(super) voisins: Vec<Voisin>,
    pub(super) listes: Vec<Arc<Base>>,
    pub(super) a_telecharger: Vec<ATelecharger>,
    pub(super) illisibles: Vec<Illisible>,
}

pub(super) struct Voisin {
    pub(super) item: Id,
    pub(super) titre: String,
    pub(super) page: EnLigneConnu,
    pub(super) gma: Option<GmaConnu>,
}

impl Voisinage {
    pub(super) fn chercher<'a>(&'a self, miens: &'a [Fichier]) -> Vec<Trouve<'a>> {
        let listes: Vec<&[Fichier]> = self.listes.iter().map(|l| l.fichiers.as_slice()).collect();
        chercher(miens, &listes)
    }

    pub(super) fn retenir<'a>(&self, trouves: impl IntoIterator<Item = &'a Trouve<'a>>) -> Montres {
        let retenir = |trouve: &Trouve| {
            let ailleurs = trouve.ailleurs.iter().map(|(rang, autre)| {
                let item = self.voisins[*rang].item.clone();
                (item, autre.chemin.clone(), autre.contenu())
            });
            let montre = Montre {
                genre: trouve.genre,
                contenu: trouve.fichier.contenu(),
                ailleurs: ailleurs.collect(),
            };
            (trouve.fichier.chemin.clone(), montre)
        };
        trouves.into_iter().map(retenir).collect()
    }

    pub(super) fn montrer(&self, trouve: &Trouve, en_ligne: &HashSet<String>) -> Doublon {
        let chemin = &trouve.fichier.chemin;
        let ailleurs = trouve.ailleurs.iter().map(|(rang, autre)| Ailleurs {
            item: self.voisins[*rang].item.clone(),
            titre: self.voisins[*rang].titre.clone(),
            chemin: autre.chemin.clone(),
            taille: autre.taille,
        });
        Doublon {
            type_asset: regles::type_d_asset(chemin),
            taille: trouve.fichier.taille,
            groupe: regles::groupe(chemin).map(str::to_owned),
            genre: trouve.genre,
            en_ligne: en_ligne.contains(chemin),
            ailleurs: ailleurs.collect(),
            chemin: chemin.clone(),
        }
    }
}

// ─── Ce que l'écran a montré ─────────────────────────────────────────────────────────────────────

pub type Montres = HashMap<String, Montre>;

#[derive(Debug, PartialEq)]
pub struct Montre {
    genre: GenreDoublon,
    contenu: Contenu,
    ailleurs: Vec<(Id, String, Contenu)>,
}

impl Montre {
    pub(super) fn tient(&self, trouve: &Self) -> bool {
        self.genre == trouve.genre
            && self.contenu == trouve.contenu
            && self.ailleurs.iter().all(|a| trouve.ailleurs.contains(a))
    }
}

// ─── Les listes ──────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub(super) fn fichier_de_liste(&self, item: &str) -> PathBuf {
        self.donnees.join("listes").join(format!("{item}.json"))
    }

    pub(super) fn liste_de(&self, item: &str, page: &EnLigneConnu) -> Option<Arc<Base>> {
        let marque = page.marque();
        let bonne = |liste: &Arc<Base>| liste.est_la_version(page.maj_le, Some(&marque));
        if let Some(connue) = self.listes.lock().get(item).filter(|l| bonne(l)) {
            return Some(connue.clone());
        }
        if let Ok(fiche) = self.fiche(item) {
            if let Some(liste) = fiche.etat.lock().liste_en_ligne().filter(|l| bonne(l)) {
                return Some(liste.clone());
            }
        }
        let lue = Base::lire(&self.fichier_de_liste(item)).ok().flatten();
        let lue = lue.map(Arc::new).filter(bonne)?;
        self.listes.lock().insert(item.to_owned(), lue.clone());
        Some(lue)
    }

    pub(super) fn ranger_listes(&self) {
        let mut citees: HashSet<Id> = HashSet::new();
        for fiche in self.toutes() {
            let recherche = fiche.recherche.lock();
            citees.extend(recherche.membres.iter().map(|m| m.item.clone()));
        }
        self.listes.lock().retain(|item, _| citees.contains(item));
        let Ok(entrees) = fs::read_dir(self.donnees.join("listes")) else {
            return;
        };
        for chemin in entrees.flatten().map(|e| e.path()) {
            let item = chemin.file_stem().and_then(|n| n.to_str());
            if !item.is_some_and(|i| citees.contains(i)) {
                let _ = fs::remove_file(chemin);
            }
        }
    }

    pub(super) fn voisinage(&self, fiche: &Fiche, recherche: &Recherche) -> Voisinage {
        let mut voisinage = Voisinage::default();
        for membre in recherche.membres.iter().filter(|m| m.item != fiche.id) {
            let page = &membre.page;
            let (item, titre) = (membre.item.clone(), membre.titre());
            if page.introuvable || membre.rate {
                let connu = !page.titre.trim().is_empty();
                let titre = connu.then_some(titre);
                voisinage.illisibles.push(Illisible { item, titre });
                continue;
            }
            let liste = match page.taille {
                0 => Some(Arc::new(Base::nouvelle(0, page.maj_le, Vec::new()))),
                _ => self.liste_de(&item, page),
            };
            let Some(liste) = liste else {
                voisinage.a_telecharger.push(ATelecharger {
                    item,
                    titre,
                    taille: page.taille,
                });
                continue;
            };
            voisinage.voisins.push(Voisin {
                item,
                titre,
                page: page.clone(),
                gma: membre.gma().cloned(),
            });
            voisinage.listes.push(liste);
        }
        voisinage
    }

    pub(crate) fn gma_d_une_collection(&self, item: &str) -> Resultat<Option<Gma>> {
        let mut cite = false;
        for fiche in self.toutes() {
            let connu = fiche.recherche.lock().membre(item).map(|m| m.gma.clone());
            cite |= connu.is_some();
            if let Some(gma) = connu.flatten().filter(GmaConnu::est_intact) {
                return Gma::ouvrir(&gma.chemin).map(Some);
            }
        }
        match cite {
            true => Err(Erreur::simple("apercu_impossible")),
            false => Ok(None),
        }
    }
}

pub(super) fn mes_fichiers_en_ligne(fiche: &Fiche) -> HashSet<String> {
    let etat = fiche.etat.lock();
    let liste = etat.liste_en_ligne().or(etat.base.as_ref());
    let fichiers = liste.into_iter().flat_map(|l| &l.fichiers);
    fichiers.map(|f| f.chemin.clone()).collect()
}

pub(super) fn liste_du_gma(gma: &Gma, page: &EnLigneConnu) -> Base {
    Base::nouvelle(0, page.maj_le, gma.fichiers().to_vec()).avec_marque(Some(page.marque()))
}

pub(super) fn est_un_gma(chemin: &Path) -> bool {
    chemin
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gma"))
}
