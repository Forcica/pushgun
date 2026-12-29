use crate::{Code, ErreurSteam};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

// ─── Limites de Steam ────────────────────────────────────────────────────────────────────────────

pub type Id = u64;

pub const APP_GMOD: u32 = 4000;
pub const METADONNEES_MAX: usize = 5000;
pub const NOTE_MAX: usize = 7999;
pub const TAILLE_MAX: u64 = 4 * 1024 * 1024 * 1024;
pub const PAR_PAGE: usize = 50;
pub const TITRE_MAX: usize = 128;
pub const IMAGE_MAX: u64 = 1024 * 1024 - 1;
pub const ETIQUETTE: &str = "Addon";

// ─── Numéros en texte ────────────────────────────────────────────────────────────────────────────

pub(crate) mod texte {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

pub(crate) mod textes {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u64], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(u64::to_string))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u64>, D::Error> {
        let lus = Vec::<String>::deserialize(d)?;
        lus.iter()
            .map(|t| t.parse().map_err(serde::de::Error::custom))
            .collect()
    }
}

pub(crate) mod texte_ou_rien {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.collect_str(v),
            None => s.serialize_none(),
        }
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|t| t.parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}

// ─── État ────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Raison {
    Ferme,
    HorsLigne,
    JeuAbsent,
}

impl Raison {
    pub(crate) fn de(code: Code) -> Option<Self> {
        match code {
            Code::SteamFerme => Some(Raison::Ferme),
            Code::SteamHorsLigne => Some(Raison::HorsLigne),
            Code::SteamJeuAbsent => Some(Raison::JeuAbsent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EtatSteam {
    pub connecte: bool,
    pub nom: Option<String>,
    #[serde(with = "texte_ou_rien")]
    pub steam_id: Option<u64>,
    pub raison: Option<Raison>,
}

impl EtatSteam {
    pub(crate) fn absent(raison: Raison) -> Self {
        EtatSteam {
            connecte: false,
            nom: None,
            steam_id: None,
            raison: Some(raison),
        }
    }
}

// ─── Pages ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibilite {
    Public,
    Amis,
    Moi,
    NonListe,
    #[default]
    Inconnue,
}

impl Visibilite {
    pub(crate) fn depuis(numero: i32) -> Self {
        match numero {
            0 => Visibilite::Public,
            1 => Visibilite::Amis,
            2 => Visibilite::Moi,
            3 => Visibilite::NonListe,
            _ => Visibilite::Inconnue,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Content,
    Collection,
    Autre,
    Introuvable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    #[serde(with = "texte")]
    pub id: Id,
    pub trouve: bool,
    pub titre: String,
    #[serde(with = "texte")]
    pub proprietaire: u64,
    pub proprietaire_nom: Option<String>,
    pub maj_le: u64,
    pub cree_le: u64,
    pub taille: u64,
    pub visibilite: Visibilite,
    pub metadonnees: Option<String>,
    pub banni: bool,
    pub nature: Nature,
    pub etiquettes: Vec<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub abonnes: Option<u64>,
    #[serde(default, with = "textes", skip_serializing_if = "Vec::is_empty")]
    pub enfants: Vec<Id>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Collection {
    pub page: Details,
    pub items: Vec<Details>,
}

impl Details {
    pub fn introuvable(id: Id) -> Self {
        Details {
            id,
            trouve: false,
            titre: String::new(),
            proprietaire: 0,
            proprietaire_nom: None,
            maj_le: 0,
            cree_le: 0,
            taille: 0,
            visibilite: Visibilite::Inconnue,
            metadonnees: None,
            banni: false,
            nature: Nature::Introuvable,
            etiquettes: Vec::new(),
            image: None,
            abonnes: None,
            enfants: Vec::new(),
        }
    }

    pub fn est_vide(&self) -> bool {
        self.trouve && self.taille == 0
    }

    pub fn est_la_notre(&self, metadonnees: &str, avant: u64) -> bool {
        self.trouve
            && self.maj_le != avant
            && !metadonnees.trim().is_empty()
            && self.metadonnees.as_deref().map(str::trim) == Some(metadonnees.trim())
    }
}

// ─── Avancement ──────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseSteam {
    Preparation,
    Lecture,
    Envoi,
    Apercu,
    Validation,
    Relecture,
    Telechargement,
    Cree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Avancement {
    pub phase: PhaseSteam,
    pub fait: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Annulation(Arc<AtomicBool>);

impl Annulation {
    pub fn nouvelle() -> Self {
        Self::default()
    }
    pub fn annuler(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
    pub fn demandee(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

// ─── Demandes ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envoi {
    #[serde(with = "texte")]
    pub id: Id,
    pub dossier: PathBuf,
    pub note: String,
    pub metadonnees: String,
    pub maj_le_attendue: Option<u64>,
    pub metadonnees_attendues: Option<String>,
}

impl Envoi {
    pub(crate) fn part_de(&self, en_ligne: &Details) -> bool {
        let fiche = en_ligne.metadonnees.as_deref().unwrap_or_default().trim();
        self.maj_le_attendue
            .is_none_or(|base| base == en_ligne.maj_le)
            && self
                .metadonnees_attendues
                .as_ref()
                .is_none_or(|attendue| attendue.trim() == fiche)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modification {
    #[serde(with = "texte")]
    pub id: Id,
    pub titre: Option<String>,
    pub etiquettes: Option<Vec<String>>,
    pub visibilite: Option<Visibilite>,
    pub image: Option<PathBuf>,
}

impl Modification {
    pub fn est_vide(&self) -> bool {
        self.titre.is_none()
            && self.etiquettes.is_none()
            && self.visibilite.is_none()
            && self.image.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Creation {
    pub titre: String,
    pub genre: String,
    pub visibilite: Visibilite,
    pub image: Option<PathBuf>,
    pub dossier: PathBuf,
    pub note: String,
    pub metadonnees: String,
    pub item: Option<Id>,
}

// ─── Résultats ───────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confirmation {
    Confirmee,
    Remplacee,
    NonVisible,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    #[serde(with = "texte")]
    pub id: Id,
    pub confirmation: Confirmation,
    pub maj_le: Option<u64>,
    pub envoye_le: Option<u64>,
    pub accord_a_accepter: bool,
    pub recouverte: Option<Details>,
    pub en_ligne: Option<Details>,
    pub reponse_perdue: bool,
    pub essais: u32,
}

impl Publication {
    pub(crate) fn retrouvee(en_ligne: Details, essais: u32) -> Self {
        Publication {
            id: en_ligne.id,
            confirmation: Confirmation::Confirmee,
            maj_le: Some(en_ligne.maj_le),
            envoye_le: None,
            accord_a_accepter: false,
            recouverte: None,
            en_ligne: Some(en_ligne),
            reponse_perdue: true,
            essais,
        }
    }

    pub fn avertissement(&self) -> Option<ErreurSteam> {
        if self.confirmation == Confirmation::Remplacee {
            let en_ligne = self.en_ligne.clone().map(Box::new);
            return Some(ErreurSteam {
                en_ligne,
                ..ErreurSteam::nouvelle(Code::EnvoiCroise)
            });
        }
        self.accord_a_accepter
            .then(|| ErreurSteam::nouvelle(Code::SteamConditions))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    #[serde(with = "texte")]
    pub id: Id,
    pub present: bool,
    pub chemin: Option<PathBuf>,
    pub a_telecharger: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Telechargement {
    pub gma: PathBuf,
    pub maj_le: u64,
    pub deja_present: bool,
    pub en_ligne: Details,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Droit {
    Proprietaire,
    Contributeur,
    Inconnu,
}

impl Droit {
    pub fn permet_de_publier(self) -> bool {
        matches!(self, Droit::Proprietaire | Droit::Contributeur)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adresses {
    pub page_steam: String,
    pub page_web: String,
    pub notes_steam: String,
    pub notes_web: String,
}

impl Adresses {
    pub fn de(id: Id) -> Self {
        let notes = format!("https://steamcommunity.com/sharedfiles/filedetails/changelog/{id}");
        Adresses {
            page_steam: format!("steam://url/CommunityFilePage/{id}"),
            page_web: format!("https://steamcommunity.com/sharedfiles/filedetails/?id={id}"),
            notes_steam: format!("steam://openurl/{notes}"),
            notes_web: notes,
        }
    }
}

// ─── Délais ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Delais {
    pub pompe: Duration,
    pub repos: Duration,
    pub reconnexion: Duration,
    pub controle: Duration,
    pub ordre: Duration,
    pub requete: Duration,
    pub pas_suivi: Duration,
    pub envoi_immobile: Duration,
    pub envoi_total: Duration,
    pub telechargement_immobile: Duration,
    pub reponse: Duration,
    pub surveillance: Duration,
    pub relecture: Duration,
    pub pas_relecture: Duration,
    pub entre_telechargements: Duration,
}

impl Default for Delais {
    fn default() -> Self {
        Delais {
            pompe: Duration::from_millis(15),
            repos: Duration::from_millis(60),
            reconnexion: Duration::from_secs(2),
            controle: Duration::from_millis(500),
            ordre: Duration::from_secs(15),
            requete: Duration::from_secs(30),
            pas_suivi: Duration::from_millis(150),
            envoi_immobile: Duration::from_secs(600),
            envoi_total: Duration::from_secs(90 * 60),
            telechargement_immobile: Duration::from_secs(180),
            reponse: Duration::from_secs(30),
            surveillance: Duration::from_secs(5),
            relecture: Duration::from_secs(20),
            pas_relecture: Duration::from_secs(1),
            entre_telechargements: Duration::from_secs(2),
        }
    }
}

impl Delais {
    pub fn courts() -> Self {
        let ms = Duration::from_millis;
        Delais {
            pompe: ms(1),
            repos: ms(2),
            reconnexion: ms(10),
            controle: ms(5),
            ordre: ms(5_000),
            requete: ms(400),
            pas_suivi: ms(1),
            envoi_immobile: ms(400),
            envoi_total: ms(20_000),
            telechargement_immobile: ms(400),
            reponse: ms(120),
            surveillance: ms(2),
            relecture: ms(400),
            pas_relecture: ms(4),
            entre_telechargements: ms(2),
        }
    }
}
