mod monde;
mod pilote;

use crate::moteur::Moteur;
use crate::types::Nature;
use crate::{confier_au_moteur, Delais, ErreurSteam, Id, Resultat};
use monde::{ranger_image, Etat, Monde, FICHIER_ETAT, IMAGES, PREMIERE_DATE};
pub use monde::{ItemSimule, VersionSimulee};
use parking_lot::Mutex;
use pilote::PiloteSimule;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

pub const ETAPES_PUBLIER: u32 = 3;

// ─── Pannes ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Operation {
    Lire,
    Telecharger,
    Publier,
    Creer,
    Modifier,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effet {
    Resultat(i32),
    Coupure,
    Fige,
    Abandon,
    ReponsePerdue,
    FermerSteam(Option<Duration>),
    AutrePublie(PublicationSimulee),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicationSimulee {
    pub par: u64,
    pub id: Id,
    pub gma: Vec<u8>,
    pub note: String,
    pub metadonnees: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Panne {
    pub operation: Operation,
    pub passage: u32,
    pub etape: u32,
    pub effet: Effet,
}

impl Panne {
    pub fn nouvelle(operation: Operation, etape: u32, effet: Effet) -> Self {
        Panne {
            operation,
            passage: 1,
            etape,
            effet,
        }
    }
    pub fn au_passage(self, passage: u32) -> Self {
        Panne { passage, ..self }
    }
}

// ─── Réglages ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reglages {
    pub debit: Option<u64>,
    pub delai_lecture: Duration,
    pub morceaux: u32,
    pub pas_horloge: u64,
    pub lectures_en_retard: u32,
    pub livraisons_en_retard: u32,
    pub mise_a_jour_ignoree: bool,
    pub accord_a_accepter: bool,
    pub reponses_en_cache: u32,
    pub jeu_absent: bool,
    pub page_change_la_date: bool,
    pub fermeture_bloquee: bool,
    #[serde(default)]
    pub a_l_heure: bool,
    #[serde(default)]
    pub raison_du_refus: Option<String>,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages {
            debit: None,
            delai_lecture: Duration::ZERO,
            morceaux: 8,
            pas_horloge: 60,
            lectures_en_retard: 0,
            livraisons_en_retard: 0,
            mise_a_jour_ignoree: false,
            accord_a_accepter: false,
            reponses_en_cache: 0,
            jeu_absent: false,
            page_change_la_date: false,
            fermeture_bloquee: false,
            a_l_heure: false,
            raison_du_refus: None,
        }
    }
}

// ─── Atelier ─────────────────────────────────────────────────────────────────────────────────────

pub struct AtelierSimule {
    moteur: Moteur,
    monde: Arc<Mutex<Monde>>,
    moi: u64,
    delais: Delais,
}

confier_au_moteur!(AtelierSimule);

impl AtelierSimule {
    pub fn ouvrir(dossier: &Path, moi: u64, reglages: Reglages, delais: Delais) -> Resultat<Self> {
        fs::create_dir_all(dossier).map_err(|e| ErreurSteam::disque(dossier, &e))?;
        let chemin = dossier.join(FICHIER_ETAT);
        let etat = if chemin.is_file() {
            let texte = fs::read(&chemin).map_err(|e| ErreurSteam::disque(&chemin, &e))?;
            serde_json::from_slice(&texte).map_err(|e| {
                ErreurSteam::inattendue(format!("unreadable fake Workshop: {e}")).sur(&chemin)
            })?
        } else {
            Etat {
                horloge: PREMIERE_DATE,
                ..Etat::default()
            }
        };
        let monde = Arc::new(Mutex::new(Monde {
            dossier: dossier.to_path_buf(),
            etat,
            reglages,
            ouvert: true,
            retour: None,
            en_ligne: true,
            connexions: 0,
            pannes: Vec::new(),
            retards_lecture: HashMap::new(),
            retards_livraison: HashMap::new(),
            vu: None,
        }));
        Ok(Self::brancher(monde, moi, delais))
    }

    fn brancher(monde: Arc<Mutex<Monde>>, moi: u64, delais: Delais) -> Self {
        let travail = monde.lock().dossier.join("decompresses");
        let pilote = PiloteSimule::nouveau(monde.clone(), moi);
        AtelierSimule {
            moteur: Moteur::demarrer(Box::new(pilote), delais.clone(), travail),
            monde,
            moi,
            delais,
        }
    }

    pub fn pour(&self, steam_id: u64) -> Self {
        Self::brancher(self.monde.clone(), steam_id, self.delais.clone())
    }

    pub fn moi(&self) -> u64 {
        self.moi
    }

    pub fn nommer(&self, steam_id: u64, nom: &str) -> Resultat<()> {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        monde.etat.noms.insert(steam_id, nom.to_string());
        monde.enregistrer()
    }

    pub fn ajouter_item(
        &self,
        id: Id,
        titre: &str,
        proprietaire: u64,
        contributeurs: &[u64],
    ) -> Resultat<()> {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        let mut item = ItemSimule::nouveau(titre, proprietaire, monde.etat.horloge);
        item.contributeurs = contributeurs.to_vec();
        monde.etat.items.insert(id, item);
        monde.enregistrer()
    }

    pub fn ajouter_collection(&self, id: Id, titre: &str, proprietaire: u64) -> Resultat<()> {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        let mut item = ItemSimule::nouveau(titre, proprietaire, monde.etat.horloge);
        item.nature = Nature::Collection;
        item.etiquettes.clear();
        monde.etat.items.insert(id, item);
        monde.enregistrer()
    }

    pub fn modifier_item(&self, id: Id, f: impl FnOnce(&mut ItemSimule)) -> Resultat<()> {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        if let Some(item) = monde.etat.items.get_mut(&id) {
            f(item);
        }
        monde.enregistrer()
    }

    pub fn dossier_des_images(&self) -> PathBuf {
        self.monde.lock().dossier.join(IMAGES)
    }

    pub fn donner_image(&self, id: Id, octets: &[u8]) -> Resultat<String> {
        let adresse = ranger_image(&self.monde.lock().dossier, id, octets)?;
        self.modifier_item(id, |i| i.image = Some(adresse.clone()))?;
        Ok(adresse)
    }

    pub fn installer(&self, id: Id) -> Resultat<()> {
        self.monde.lock().installer(self.moi, id)
    }

    pub fn page_effacee(&self, id: Id) -> Resultat<()> {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        monde.etat.items.remove(&id);
        monde.enregistrer()
    }

    pub fn item(&self, id: Id) -> Option<ItemSimule> {
        let mut monde = self.monde.lock();
        monde.suivre();
        monde.etat.items.get(&id).cloned()
    }

    pub fn numeros(&self) -> Vec<Id> {
        let mut monde = self.monde.lock();
        monde.suivre();
        monde.etat.items.keys().copied().collect()
    }

    pub fn publier_comme(&self, publication: &PublicationSimulee) -> Resultat<u64> {
        self.monde.lock().valider(publication, None)
    }

    pub fn avancer_horloge(&self, jusque: u64) {
        let mut monde = self.monde.lock();
        let _verrou = monde.exclusif();
        monde.etat.horloge = monde.etat.horloge.max(jusque);
        let _ = monde.enregistrer();
    }

    pub fn gma_en_ligne(&self, id: Id, rang: usize) -> Option<PathBuf> {
        let monde = self.monde.lock();
        let version = monde.etat.items.get(&id)?.versions.get(rang)?;
        Some(monde.dossier.join(&version.fichier))
    }

    pub fn regler(&self, f: impl FnOnce(&mut Reglages)) {
        f(&mut self.monde.lock().reglages);
    }

    pub fn programmer(&self, panne: Panne) {
        self.monde.lock().pannes.push(panne);
    }

    pub fn connexions(&self) -> u32 {
        self.monde.lock().connexions
    }

    pub fn fermer_steam(&self) {
        let mut monde = self.monde.lock();
        monde.ouvert = false;
        monde.retour = None;
    }

    pub fn rouvrir_steam(&self) {
        self.monde.lock().ouvert = true;
    }

    pub fn couper_reseau(&self) {
        self.monde.lock().en_ligne = false;
    }

    pub fn retablir_reseau(&self) {
        self.monde.lock().en_ligne = true;
    }
}
