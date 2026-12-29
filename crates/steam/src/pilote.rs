use crate::{Details, Id, Resultat, Visibilite};
use std::path::PathBuf;

// ─── Demandes et réponses ────────────────────────────────────────────────────────────────────────

pub(crate) type Appel = u64;
pub(crate) type Poignee = u64;

pub(crate) const INSTALLE: u32 = 4;
pub(crate) const A_METTRE_A_JOUR: u32 = 8;
pub(crate) const EN_TELECHARGEMENT: u32 = 16;
pub(crate) const EN_ATTENTE: u32 = 32;

#[derive(Debug, Clone)]
pub(crate) enum Demande {
    Details(Vec<Id>),
    AvecEnfants(Vec<Id>),
    MesItems { page: u32 },
    CreerItem,
}

impl Demande {
    pub fn ecrit(&self) -> bool {
        match self {
            Demande::CreerItem => true,
            Demande::Details(_) | Demande::AvecEnfants(_) | Demande::MesItems { .. } => false,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Page {
    pub items: Vec<Details>,
    pub recus: u32,
    pub total: u32,
    pub en_cache: bool,
}

#[derive(Debug)]
pub(crate) enum Reponse {
    Page(Page),
    Envoye { accord: bool, le: Option<u64> },
    Cree { id: Id, accord: bool },
}

#[derive(Debug)]
pub(crate) struct Installation {
    pub chemin: PathBuf,
    pub horodatage: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AvancementEnvoi {
    pub statut: i32,
    pub fait: u64,
    pub total: u64,
}

#[derive(Debug, Clone)]
pub(crate) struct Fiche {
    pub titre: Option<String>,
    pub etiquettes: Option<Vec<String>>,
    pub visibilite: Option<Visibilite>,
    pub image: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub(crate) struct Contenu {
    pub dossier: PathBuf,
    pub note: String,
    pub metadonnees: String,
}

#[derive(Debug, Clone)]
pub(crate) struct Colis {
    pub id: Id,
    pub contenu: Option<Contenu>,
    pub fiche: Option<Fiche>,
}

#[derive(Debug)]
pub(crate) enum Evenement {
    Reponse(Appel, Resultat<Reponse>),
    Telecharge(Id, Resultat<()>),
    SteamFerme,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Identite {
    pub en_ligne: bool,
    pub nom: Option<String>,
    pub steam_id: u64,
}

// ─── Pilote ──────────────────────────────────────────────────────────────────────────────────────

pub(crate) trait Pilote: Send {
    fn steam_lance(&self) -> bool;
    fn ouvrir(&mut self) -> Resultat<()>;
    fn fermer(&mut self);
    fn relever(&mut self) -> Vec<Evenement>;
    fn identite(&self) -> Identite;
    fn nom(&self, steam_id: u64) -> Option<String>;
    fn heure(&self) -> Option<u64>;
    fn demander(&mut self, demande: &Demande) -> Resultat<Appel>;
    fn etat_item(&self, id: Id) -> u32;
    fn installation(&self, id: Id) -> Option<Installation>;
    fn avancement_telechargement(&self, id: Id) -> Option<(u64, u64)>;
    fn telecharger(&mut self, id: Id) -> bool;
    fn envoyer(&mut self, colis: &Colis) -> Resultat<(Appel, Poignee)>;
    fn avancement_envoi(&self, poignee: Poignee) -> AvancementEnvoi;
    fn raison_du_refus(&self, id: Id) -> Option<String>;
}
