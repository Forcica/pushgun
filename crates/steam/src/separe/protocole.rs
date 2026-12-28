use crate::simule::{Panne, Reglages};
use crate::{
    Avancement, Creation, Delais, Details, Envoi, ErreurSteam, EtatSteam, Id, Modification,
    Presence, Publication, Resultat, Telechargement,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

pub(crate) const PROTOCOLE: u32 = 6;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(crate) struct Simulation {
    pub compte: u64,
    pub reglages: Reglages,
    pub pannes: Vec<Panne>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Bonjour {
    pub protocole: u32,
    pub parent: u32,
    pub travail: PathBuf,
    pub delais: Delais,
    pub battement: Duration,
    pub lecture: bool,
    pub simulation: Option<Simulation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Question {
    Connexion,
    Heure,
    Details(Vec<Id>),
    AvecEnfants(Vec<Id>),
    MesItems,
    Presence(Box<Details>),
    Telecharger(Id),
    Modifier(Box<Modification>),
    Publier {
        cle: String,
        envoi: Box<Envoi>,
    },
    Creer {
        cle: String,
        creation: Box<Creation>,
    },
}

impl Question {
    pub fn ecrit_en_ligne(&self) -> bool {
        match self {
            Question::Modifier(_) | Question::Publier { .. } | Question::Creer { .. } => true,
            Question::Connexion
            | Question::Heure
            | Question::Details(_)
            | Question::AvecEnfants(_)
            | Question::MesItems
            | Question::Presence(_)
            | Question::Telecharger(_) => false,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VersEnfant {
    Bonjour(Box<Bonjour>),
    Appel { n: u64, question: Question },
    Annuler { n: u64 },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Valeur {
    Etat(EtatSteam),
    Heure(Option<u64>),
    Details(Vec<Details>),
    Presence(Presence),
    Telechargement(Box<Telechargement>),
    Publication(Box<Publication>),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Fin {
    Ok(Valeur),
    Erreur(Box<ErreurSteam>),
}

impl From<Resultat<Valeur>> for Fin {
    fn from(r: Resultat<Valeur>) -> Self {
        match r {
            Ok(v) => Fin::Ok(v),
            Err(e) => Fin::Erreur(Box::new(e)),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VersParent {
    Etat {
        etat: EtatSteam,
        erreur: Option<Box<ErreurSteam>>,
    },
    Vie {
        actifs: Vec<u64>,
    },
    Avancement {
        n: u64,
        avancement: Avancement,
    },
    Fin {
        n: u64,
        resultat: Fin,
    },
    Refus {
        texte: String,
    },
}
