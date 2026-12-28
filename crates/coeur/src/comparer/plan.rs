use super::changements::changement;
use super::{Comparaison, Decision, Ecart};
use crate::types::{Changement, Choix, Contenu, Garder};
use crate::{regles, Erreur, Resultat};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy)]
pub enum Reponse<'a> {
    Choix(&'a [Choix]),
    GarderDossier,
    PrendreEnLigne,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    pub chemin: String,
    pub avant: Option<Contenu>,
    pub apres: Option<Contenu>,
}

impl Comparaison {
    pub fn planifier(&self, reponse: Reponse) -> Resultat<Vec<Operation>> {
        if !self.en_ligne_connue {
            return Err(Erreur::inattendu(
                "the online version is not downloaded yet",
            ));
        }
        let reponse = match reponse {
            Reponse::Choix(_) if self.dossier_vide => Reponse::PrendreEnLigne,
            autre => autre,
        };
        let mut choisis: HashMap<&str, Garder> = HashMap::new();
        if let Reponse::Choix(choix) = reponse {
            for Choix { chemin, garder } in choix {
                if choisis
                    .insert(regles::cle(chemin), *garder)
                    .is_some_and(|g| g != *garder)
                {
                    return Err(Erreur::inattendu("two opposite choices for the same model")
                        .avec_chemin(chemin.as_str()));
                }
            }
        }
        self.refuser_un_exclu(&choisis)?;
        let mut sans_choix = HashSet::new();
        let mut operations = Vec::new();
        for ecart in self.ecarts.iter().filter(|e| !e.exclu) {
            let cle = regles::cle(&ecart.chemin);
            let prendre = match reponse {
                Reponse::GarderDossier => false,
                Reponse::PrendreEnLigne => {
                    ecart.en_ligne.is_some() || ecart.decision == Decision::Recuperer
                }
                Reponse::Choix(_) => match (choisis.get(cle), ecart.decision) {
                    (Some(garder), _) => *garder == Garder::Leur,
                    (None, Decision::Recuperer) => true,
                    (None, Decision::Publier) => false,
                    (None, Decision::Conflit) => {
                        sans_choix.insert(cle);
                        false
                    }
                },
            };
            if prendre {
                operations.push(Operation {
                    chemin: ecart.chemin.clone(),
                    avant: ecart.dossier,
                    apres: ecart.en_ligne,
                });
            }
        }
        if sans_choix.is_empty() {
            Ok(operations)
        } else {
            Err(Erreur::conflit(sans_choix.len()))
        }
    }

    fn refuser_un_exclu(&self, choisis: &HashMap<&str, Garder>) -> Resultat<()> {
        let cles = |exclu: bool| {
            let ecarts = self.ecarts.iter().filter(move |e| e.exclu == exclu);
            ecarts.map(|e| regles::cle(&e.chemin))
        };
        let autres: HashSet<&str> = cles(false).collect();
        let voulu = |cle: &&str| choisis.get(cle) == Some(&Garder::Leur) && !autres.contains(cle);
        match cles(true).find(voulu) {
            Some(cle) => Err(Erreur::simple("fichier_exclu").avec_chemin(cle)),
            None => Ok(()),
        }
    }

    pub fn effets(&self, reponse: Reponse) -> Resultat<Vec<Changement>> {
        let operations = self.planifier(reponse)?;
        let vises: HashSet<&str> = operations.iter().map(|o| o.chemin.as_str()).collect();
        Ok(self
            .ecarts
            .iter()
            .filter(|e| !e.exclu && vises.contains(e.chemin.as_str()))
            .filter_map(|e| changement(e, e.dossier, e.en_ligne, true))
            .collect())
    }

    pub fn perdus<'a>(&'a self, vises: &'a HashSet<&str>) -> impl Iterator<Item = &'a str> {
        let ecarts = self.ecarts.iter();
        let perdu = |e: &&Ecart| {
            let change = self.sans_base || e.dossier != e.base;
            e.dossier.is_some() && (e.en_ligne.is_none() || change)
        };
        let vises = ecarts.filter(|e| vises.contains(e.chemin.as_str()));
        vises.filter(perdu).map(|e| e.chemin.as_str())
    }
}
