use crate::erreur::Erreur;
use serde::{Deserialize, Serialize};

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

pub type Id = String;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Fichier {
    pub chemin: String,
    pub taille: u64,
    pub crc: u32,
}

impl Fichier {
    pub fn nouveau(chemin: impl Into<String>, contenu: Contenu) -> Self {
        Self {
            chemin: chemin.into(),
            taille: contenu.taille,
            crc: contenu.crc,
        }
    }

    pub fn contenu(&self) -> Contenu {
        Contenu {
            taille: self.taille,
            crc: self.crc,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Contenu {
    pub taille: u64,
    pub crc: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cote {
    Dossier,
    Workshop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Genre {
    Ajoute,
    Modifie,
    Supprime,
}

// ─── Choix ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Garder {
    Mien,
    Leur,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaisonConseil {
    PlusRecents,
    PlusAnciens,
    SeulementEnLigne,
    Melange,
    DatesDouteuses,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choix {
    pub chemin: String,
    pub garder: Garder,
}

// ─── Steam ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Steam {
    pub connecte: bool,
    pub nom: Option<String>,
    pub steam_id: Option<String>,
    pub raison: Option<RaisonSteam>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RaisonSteam {
    Ferme,
    HorsLigne,
    JeuAbsent,
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Etat {
    #[default]
    Inconnu,
    Verification,
    AJour,
    APublier,
    ARecuperer,
    RecupererPuisPublier,
    Conflit,
    ATrancher,
    DossierVide,
    DossierAbsent,
    Erreur,
    Distant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Content {
    pub id: Id,
    pub nom: String,
    pub titre_workshop: String,
    pub dossier: Option<String>,
    #[serde(default)]
    pub dossier_nom: Option<String>,
    pub image: Option<String>,
    pub etat: Etat,
    pub a_publier: u32,
    pub decoches: u32,
    pub a_recuperer: Option<u32>,
    pub conflits: Option<u32>,
    #[serde(default)]
    pub conseil: Option<Garder>,
    #[serde(default)]
    pub raison_conseil: Option<RaisonConseil>,
    pub a_telecharger: Option<u64>,
    pub base_version: Option<u32>,
    pub version_en_ligne: Option<u32>,
    pub auteur: Option<String>,
    pub date: Option<u64>,
    #[serde(default)]
    pub modifie_ici: Option<u64>,
    #[serde(default)]
    pub vignettes: Vec<String>,
    pub hors_outil: bool,
    pub taille: u64,
    pub fichiers: u32,
    pub peut_publier: bool,
    pub erreur: Option<Erreur>,
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum TypeAsset {
    Texture,
    Materiau,
    Modele,
    Son,
    Map,
    Particules,
    Police,
    #[default]
    Autre,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartDeType {
    #[serde(rename = "type")]
    pub type_asset: TypeAsset,
    pub nombre: u32,
    pub taille: u64,
}

// ─── Changements ─────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changement {
    pub chemin: String,
    #[serde(default, rename = "type")]
    pub type_asset: TypeAsset,
    pub genre: Genre,
    pub taille: u64,
    pub taille_avant: Option<u64>,
    pub coche: bool,
    pub conflit: bool,
    #[serde(default)]
    pub conseil: Option<Garder>,
    #[serde(default)]
    pub exclu: bool,
    pub date: Option<u64>,
    #[serde(default)]
    pub empreinte: String,
    pub groupe: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Changements {
    pub id: Id,
    pub dossier: Vec<Changement>,
    pub workshop: Option<Vec<Changement>>,
    pub note_proposee: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FichierSignale {
    pub chemin: String,
    pub taille: u64,
}

// ─── Doublons ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnDouble {
    pub chemin: String,
    pub autre_id: Id,
    pub autre_nom: String,
    pub identique: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreDoublon {
    Identique,
    Different,
    Copie,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ailleurs {
    pub item: Id,
    pub titre: String,
    pub chemin: String,
    pub taille: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Doublon {
    pub chemin: String,
    #[serde(rename = "type")]
    pub type_asset: TypeAsset,
    pub taille: u64,
    pub groupe: Option<String>,
    pub genre: GenreDoublon,
    pub en_ligne: bool,
    pub ailleurs: Vec<Ailleurs>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionLue {
    pub item: Id,
    pub titre: String,
    pub contents: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ATelecharger {
    pub item: Id,
    pub titre: String,
    pub taille: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Illisible {
    pub item: Id,
    pub titre: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Doublons {
    pub id: Id,
    pub collection: Option<CollectionLue>,
    pub proposee: Option<CollectionLue>,
    pub compares: u32,
    pub a_telecharger: Vec<ATelecharger>,
    pub illisibles: Vec<Illisible>,
    pub verifie_le: Option<u64>,
    pub liste: Vec<Doublon>,
}

// ─── Contrôle et envoi ───────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rapport {
    pub id: Id,
    pub interdits: Vec<FichierSignale>,
    pub inutiles: Vec<FichierSignale>,
    pub doublons: Vec<EnDouble>,
    pub hors_liste: Vec<String>,
    pub taille: u64,
    pub taille_sans_inutiles: u64,
    pub limite: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeEnvoi {
    pub id: Id,
    pub chemins: Option<Vec<String>>,
    pub exclure: Vec<String>,
    pub note: String,
    pub discord: bool,
    #[serde(default)]
    pub retraits_confirmes: bool,
}

// ─── Tâches ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sens {
    Publier,
    Recuperer,
    Comparer,
    Doublons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Attente,
    Controle,
    Verification,
    Gma,
    Steam,
    Telechargement,
    Application,
    Discord,
    Fini,
    Bloque,
    Echec,
    Annule,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tache {
    pub cle: u64,
    pub id: Id,
    pub sens: Sens,
    pub prete: bool,
    pub phase: Phase,
    pub fait: u64,
    pub total: u64,
    pub annulable: bool,
    pub version: Option<u32>,
    pub envoyes: Option<u64>,
    pub duree_ms: Option<u64>,
    pub essai: u32,
    pub erreur: Option<Erreur>,
}

// ─── Historique ──────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Version {
    pub version: u32,
    pub auteur: String,
    pub date: u64,
    pub note: String,
    pub ajoutes: u32,
    pub modifies: u32,
    pub supprimes: u32,
    pub en_ligne: bool,
    pub base: bool,
    pub hors_outil: bool,
}

// ─── Réglages et dossiers ────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reglages {
    pub dossiers: Vec<String>,
    pub discord_actif: bool,
    pub discord_configure: bool,
    pub exclure_inutiles: bool,
    pub jours_sauvegarde: u32,
    #[serde(default)]
    pub langue: Option<String>,
    #[serde(default = "par_defaut")]
    pub cherche_maj: bool,
    #[serde(default)]
    pub salons: Vec<Salon>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Salon {
    pub id: String,
    pub nom: String,
    pub contents: Option<Vec<Id>>,
    pub contributeurs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SalonVoulu {
    pub id: Option<String>,
    pub nom: String,
    pub url: Option<String>,
    pub contents: Option<Vec<Id>>,
    pub contributeurs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Destination {
    pub nom: String,
    pub de: Option<String>,
}

fn par_defaut() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrigineLien {
    Gmpublisher,
    Contenu,
    Titre,
    Aucune,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LienPropose {
    pub dossier: Option<String>,
    pub taille: Option<u64>,
    pub nom: String,
    pub id: Option<Id>,
    pub titre_workshop: Option<String>,
    pub origine: OrigineLien,
    pub vide: bool,
    pub ignore: bool,
    pub maj_le: Option<String>,
    pub fichiers: Option<u32>,
    pub a_telecharger: Option<u64>,
    pub image: Option<String>,
    #[serde(default)]
    pub types: Vec<PartDeType>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AvancementDossiers {
    pub fait: u32,
    pub total: u32,
    pub dossier: Option<String>,
}

// ─── Démarrage ───────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRecue {
    pub id: Id,
    pub image: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepriseFaite {
    pub id: Id,
    pub terminee: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Demarrage {
    pub nom: String,
    pub steam: Steam,
    pub premier_lancement: bool,
    pub reglages: Reglages,
    pub version: String,
    pub limite: u64,
    pub langue_systeme: String,
    pub reprises: Vec<RepriseFaite>,
    pub lecture: bool,
}

// ─── Page du Workshop ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Visibilite {
    Moi,
    Amis,
    NonListe,
    Public,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fiche {
    pub id: Id,
    pub titre: String,
    pub etiquettes: Vec<String>,
    pub visibilite: Visibilite,
    pub image: Option<String>,
    pub abonnes: Option<u64>,
    pub cree_le: u64,
    pub maj_le: u64,
    pub taille: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ModificationFiche {
    pub titre: Option<String>,
    pub etiquettes: Option<Vec<String>>,
    pub visibilite: Option<Visibilite>,
    pub image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Creation {
    pub dossier: String,
    pub titre: String,
    pub visibilite: Visibilite,
    pub image: Option<String>,
    #[serde(default)]
    pub image_dessinee: Option<String>,
    pub note: String,
}

// ─── Aperçus ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenreApercu {
    Image,
    Son,
    Texte,
    Modele,
    Aucun,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Apercu {
    pub genre: GenreApercu,
    pub url: Option<String>,
    pub texte: Option<String>,
    pub largeur: Option<u32>,
    pub hauteur: Option<u32>,
    pub format: Option<String>,
    pub duree: Option<f64>,
    pub frequence: Option<u32>,
    pub onde: Option<Vec<f32>>,
    pub modele: Option<ApercuModele>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApercuModele {
    pub fichiers: Vec<FichierSignale>,
    pub materiaux: Vec<Materiau>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Materiau {
    pub chemin: String,
    pub dans: Option<Id>,
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_conforme_au_contrat() {
        let changement = Changement {
            chemin: "models/a.mdl".into(),
            type_asset: TypeAsset::Modele,
            genre: Genre::Ajoute,
            taille: 3,
            taille_avant: None,
            coche: true,
            conflit: false,
            conseil: None,
            exclu: false,
            date: Some(5),
            empreinte: "3.0000002a/-".into(),
            groupe: Some("models/a".into()),
        };
        assert_eq!(
            serde_json::to_string(&changement).unwrap(),
            r#"{"chemin":"models/a.mdl","type":"modele","genre":"ajoute","taille":3,"tailleAvant":null,"coche":true,"conflit":false,"conseil":null,"exclu":false,"date":5,"empreinte":"3.0000002a/-","groupe":"models/a"}"#
        );
        for (valeur, attendu) in [
            (serde_json::to_value(Cote::Workshop), "workshop"),
            (
                serde_json::to_value(Etat::RecupererPuisPublier),
                "recuperer_puis_publier",
            ),
            (serde_json::to_value(Etat::ATrancher), "a_trancher"),
            (serde_json::to_value(Etat::AJour), "a_jour"),
            (serde_json::to_value(Garder::Mien), "mien"),
            (serde_json::to_value(Visibilite::NonListe), "non_liste"),
            (serde_json::to_value(RaisonSteam::JeuAbsent), "jeu_absent"),
            (serde_json::to_value(Phase::Gma), "gma"),
            (serde_json::to_value(Sens::Comparer), "comparer"),
        ] {
            assert_eq!(valeur.unwrap(), attendu);
        }
    }
}
