mod changements;
mod dates;
mod plan;
#[cfg(test)]
mod tests;

pub(crate) use changements::empreinte;
pub use dates::{Dates, AVANCE_PERMISE};
pub use plan::{Operation, Reponse};

use crate::etat::Cochage;
use crate::exclusions::Exclusions;
use crate::parcours::Inventaire;
use crate::regles::{self, Classe};
use crate::types::{Contenu, Etat, Fichier, Garder};
use crate::{Erreur, Resultat};
use dates::secondes;
use std::collections::{HashMap, HashSet};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    pub exclure_inutiles: bool,
}

impl Options {
    pub(crate) fn suit(&self, chemin: &str) -> bool {
        self.garde(regles::classer(chemin))
    }

    pub(crate) fn garde(&self, classe: Classe) -> bool {
        match classe {
            Classe::Accepte => true,
            Classe::Inutile => !self.exclure_inutiles,
            Classe::Ignore | Classe::Interdit => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Decision {
    Publier,
    Recuperer,
    Conflit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ecart {
    pub chemin: String,
    pub base: Option<Contenu>,
    pub dossier: Option<Contenu>,
    pub en_ligne: Option<Contenu>,
    pub decision: Decision,
    pub exclu: bool,
    pub conseil: Option<Garder>,
    pub date: Option<u64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Comptes {
    pub a_publier: usize,
    pub decoches: usize,
    pub a_recuperer: usize,
    pub conflits: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Comparaison {
    pub ecarts: Vec<Ecart>,
    pub sans_base: bool,
    pub en_ligne_connue: bool,
    pub dossier_vide: bool,
    pub dates_fiables: Option<bool>,
}

// ─── Comparaison ─────────────────────────────────────────────────────────────────────────────────

pub fn comparer(
    base: Option<&[Fichier]>,
    inventaire: &Inventaire,
    en_ligne: Option<&[Fichier]>,
    options: Options,
) -> Resultat<Comparaison> {
    if base.is_none() && en_ligne.is_none() {
        return Err(Erreur::jamais_compare());
    }
    inventaire.exiger_complet()?;
    let suivis = inventaire.suivis.iter();
    let dossier = suivis.map(|(f, contenu)| (f.chemin.as_str(), f.classe, *contenu));
    let exclusions = &inventaire.exclusions;
    let mut comparaison = aligner(base, dossier, en_ligne, exclusions, options);
    for ecart in &mut comparaison.ecarts {
        ecart.date = inventaire
            .trouver(&ecart.chemin)
            .and_then(|(fichier, _)| secondes(fichier.date));
    }
    Ok(comparaison)
}

#[derive(Clone, Copy, Default)]
struct Cotes {
    base: Option<Contenu>,
    dossier: Option<Contenu>,
    en_ligne: Option<Contenu>,
}

fn aligner<'a>(
    base: Option<&'a [Fichier]>,
    dossier: impl Iterator<Item = (&'a str, Classe, Contenu)>,
    en_ligne: Option<&'a [Fichier]>,
    exclusions: &Exclusions,
    options: Options,
) -> Comparaison {
    let reference = en_ligne.or(base).unwrap_or_default();
    let mut suivis: HashMap<&str, Option<Cotes>> = dossier
        .map(|(chemin, classe, contenu)| {
            let dossier = Some(contenu);
            let cotes = options.garde(classe).then(|| Cotes {
                dossier,
                ..Cotes::default()
            });
            (chemin, cotes)
        })
        .collect();
    let mut noter = |fichier: &'a Fichier, poser: fn(&mut Cotes, Contenu)| {
        let cotes = suivis
            .entry(&fichier.chemin)
            .or_insert_with_key(|chemin| options.suit(chemin).then(Cotes::default));
        if let Some(cotes) = cotes {
            poser(cotes, fichier.contenu());
        }
    };
    for fichier in base.unwrap_or_default() {
        noter(fichier, |cotes, contenu| cotes.base = Some(contenu));
    }
    for fichier in reference {
        noter(fichier, |cotes, contenu| cotes.en_ligne = Some(contenu));
    }
    let mut lignes: Vec<(&str, Cotes)> = suivis
        .into_iter()
        .filter_map(|(chemin, cotes)| Some((chemin, cotes?)))
        .collect();
    lignes.sort_unstable_by_key(|(chemin, _)| *chemin);
    let dossier_vide = lignes.iter().all(|(_, cotes)| cotes.dossier.is_none());
    let mut ecarts: Vec<Ecart> = lignes
        .into_iter()
        .filter_map(|(chemin, cotes)| {
            let Cotes {
                dossier, en_ligne, ..
            } = cotes;
            let exclu = exclusions.visent(chemin);
            let (base, decision) = if exclu {
                (
                    en_ligne,
                    (dossier != en_ligne).then_some(Decision::Publier)?,
                )
            } else {
                let connue = base.map(|_| cotes.base);
                (cotes.base, decider(connue, dossier, en_ligne)?)
            };
            Some(Ecart {
                chemin: chemin.to_owned(),
                base,
                dossier,
                en_ligne,
                decision,
                exclu,
                conseil: None,
                date: None,
            })
        })
        .collect();
    unir_les_modeles(&mut ecarts);
    Comparaison {
        ecarts,
        sans_base: base.is_none(),
        en_ligne_connue: en_ligne.is_some(),
        dossier_vide,
        dates_fiables: None,
    }
}

fn decider(
    base: Option<Option<Contenu>>,
    dossier: Option<Contenu>,
    en_ligne: Option<Contenu>,
) -> Option<Decision> {
    if dossier == en_ligne {
        return None;
    }
    Some(match base {
        Some(base) if base == dossier => Decision::Recuperer,
        Some(base) if base == en_ligne => Decision::Publier,
        _ => Decision::Conflit,
    })
}

fn unir_les_modeles(ecarts: &mut [Ecart]) {
    let mut decisions: HashMap<String, Decision> = HashMap::new();
    for ecart in ecarts.iter().filter(|e| !e.exclu) {
        let Some(groupe) = regles::groupe(&ecart.chemin) else {
            continue;
        };
        decisions
            .entry(groupe.to_owned())
            .and_modify(|d| {
                if *d != ecart.decision {
                    *d = Decision::Conflit;
                }
            })
            .or_insert(ecart.decision);
    }
    for ecart in ecarts.iter_mut().filter(|e| !e.exclu) {
        if let Some(d) = regles::groupe(&ecart.chemin).and_then(|g| decisions.get(g)) {
            ecart.decision = *d;
        }
    }
}

impl Comparaison {
    fn nombre(&self, decision: Decision) -> usize {
        self.ecarts
            .iter()
            .filter(|e| e.decision == decision)
            .count()
    }

    pub fn comptes(&self, cochage: &Cochage) -> Comptes {
        let decoches = self
            .ecarts
            .iter()
            .filter(|e| e.decision == Decision::Publier && cochage.choix(&e.chemin) == Some(false))
            .count();
        let conflits: HashSet<&str> = self
            .ecarts
            .iter()
            .filter(|e| e.decision == Decision::Conflit)
            .map(|e| regles::cle(&e.chemin))
            .collect();
        Comptes {
            a_publier: self.nombre(Decision::Publier) - decoches,
            decoches,
            a_recuperer: self.nombre(Decision::Recuperer),
            conflits: conflits.len(),
        }
    }

    pub fn etat(&self, cochage: &Cochage) -> Etat {
        let comptes = self.comptes(cochage);
        if self.dossier_vide {
            Etat::DossierVide
        } else if comptes.conflits > 0 {
            if self.sans_base {
                Etat::ATrancher
            } else {
                Etat::Conflit
            }
        } else {
            match (comptes.a_recuperer > 0, comptes.a_publier > 0) {
                (true, true) => Etat::RecupererPuisPublier,
                (true, false) => Etat::ARecuperer,
                (false, true) => Etat::APublier,
                (false, false) => Etat::AJour,
            }
        }
    }

    pub fn base_evidente(&self) -> bool {
        self.en_ligne_connue
            && self.nombre(Decision::Recuperer) == 0
            && self.nombre(Decision::Conflit) == 0
            && !self.dossier_vide
    }
}
