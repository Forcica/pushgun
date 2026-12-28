mod demandes;
mod droits;

use crate::canal::{Appel, Bonjour, Reponse};
use crate::discret::{eclaircir, est_trompeur, Dossiers};
use crate::suivis::{Etape, Suivis};
use crate::{actions, lectures, outils};
use coeur::types::Id;
use demandes::Attente;
pub(crate) use demandes::Projet;
pub use demandes::{DemandeVue, Toujours};
pub use droits::Niveau;
use droits::{outil_inconnu, Droits};
use moteur::{stockage, Moteur};
use parking_lot::{Condvar, Mutex, MutexGuard};
use serde::Serialize;
use serde_json::{json, Value};
use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

pub(crate) const CONNEXIONS_MAX: usize = 8;
const NOM_MAX: usize = 60;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct Delais {
    pub reponse: Duration,
    pub garde: Duration,
}

impl Default for Delais {
    fn default() -> Self {
        Delais {
            reponse: Duration::from_secs(5 * 60),
            garde: Duration::from_secs(1),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Etat {
    pub niveau: Niveau,
    pub contents: Vec<Id>,
    pub connectes: Vec<Connecte>,
    pub demande: Option<DemandeVue>,
    pub en_attente: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Connecte {
    pub cle: u64,
    pub nom: String,
    pub version: Option<String>,
    pub depuis: u64,
}

pub trait Ecran: Send + Sync {
    fn assistant(&self, etat: &Etat, nouvelle: bool);
}

struct Connexion {
    vue: Connecte,
    lecture: bool,
    coupure: Arc<Notify>,
}

#[derive(Default)]
struct Interne {
    droits: Droits,
    derniere: u64,
    connexions: BTreeMap<u64, Connexion>,
    attentes: VecDeque<Attente>,
    dossiers: HashMap<String, String>,
    refus: HashMap<&'static str, Instant>,
    pertes: HashMap<(Id, &'static str), BTreeSet<String>>,
}

impl Interne {
    fn a_noter(&mut self, outil: &'static str) -> bool {
        let recent = |d: &Instant| d.elapsed() <= Duration::from_secs(60);
        if self.refus.get(outil).is_some_and(recent) {
            return false;
        }
        self.refus.insert(outil, Instant::now());
        true
    }
}

pub struct Assistant {
    pub(crate) moteur: Arc<Moteur>,
    pub(crate) nom: String,
    pub(crate) version: String,
    pub(crate) suivis: Suivis,
    ecran: Arc<dyn Ecran>,
    fichier: PathBuf,
    delais: Delais,
    interne: Mutex<Interne>,
    signal: Condvar,
    parole: Mutex<()>,
}

// ─── Fenêtre ─────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    pub fn ouvrir(
        moteur: Arc<Moteur>,
        nom: String,
        ecran: Arc<dyn Ecran>,
        delais: Delais,
    ) -> Arc<Self> {
        let fichier = moteur.journal().chemin().with_file_name("assistant.json");
        let droits = stockage::lire(&fichier).ok().and_then(|lu| lu.bon());
        let droits: Droits = droits.unwrap_or_default();
        Arc::new(Assistant {
            suivis: Suivis::depuis(maintenant_ms()),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            interne: Mutex::new(Interne {
                droits,
                ..Interne::default()
            }),
            signal: Condvar::new(),
            parole: Mutex::new(()),
            moteur,
            nom,
            ecran,
            fichier,
            delais,
        })
    }

    pub fn etat(&self) -> Etat {
        self.vue(&self.interne.lock())
    }

    fn vue(&self, interne: &Interne) -> Etat {
        let arrete = interne.droits.niveau == Niveau::Arrete;
        let demande = interne.attentes.front().map(|a| {
            let montree_le = a.montree.map_or(0, |(_, ms)| ms);
            let auteur = interne.connexions.get(&a.connexion);
            DemandeVue {
                cle: a.cle,
                assistant: auteur.map_or_else(String::new, |c| c.vue.nom.clone()),
                montree_le,
                expire_le: montree_le + self.delais.reponse.as_millis() as u64,
                id: a.id.clone(),
                nom: a.nom.clone(),
                image: a.image.clone(),
                toujours: a.toujours,
                action: a.action.clone(),
            }
        });
        Etat {
            niveau: interne.droits.niveau,
            contents: interne.droits.contents.iter().cloned().collect(),
            connectes: interne
                .connexions
                .values()
                .filter(|_| !arrete)
                .map(|c| c.vue.clone())
                .collect(),
            demande,
            en_attente: interne.attentes.len().saturating_sub(1),
        }
    }

    fn dire(&self, mut interne: MutexGuard<Interne>) -> Etat {
        let mut nouvelle = false;
        if let Some(tete) = interne.attentes.front_mut() {
            nouvelle = tete.montree.is_none();
            tete.montree
                .get_or_insert_with(|| (Instant::now(), maintenant_ms()));
        }
        let etat = self.vue(&interne);
        let _parole = self.parole.lock();
        drop(interne);
        self.signal.notify_all();
        self.ecran.assistant(&etat, nouvelle);
        etat
    }

    fn noter(&self, outil: &str, id: Option<&str>, suivi: u64, issue: &str) {
        let id = id.unwrap_or("new content pack");
        self.moteur.journal().note(format!(
            "assistant: {outil}, content {id}, request {suivi}: {issue}"
        ));
    }
}

// ─── Canal ───────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    pub(crate) fn arriver(&self, bonjour: &Bonjour) -> Option<(u64, Arc<Notify>)> {
        let mut interne = self.interne.lock();
        if interne.connexions.len() >= CONNEXIONS_MAX {
            return None;
        }
        interne.derniere += 1;
        let cle = interne.derniere;
        let vue = Connecte {
            cle,
            nom: nettoyer(&bonjour.nom),
            version: bonjour.version.as_deref().map(nettoyer),
            depuis: maintenant_ms() / 1000,
        };
        self.moteur
            .journal()
            .note(format!("assistant: {:?} connected", vue.nom));
        let coupure = Arc::new(Notify::new());
        let connexion = Connexion {
            vue,
            lecture: bonjour.lecture,
            coupure: coupure.clone(),
        };
        interne.connexions.insert(cle, connexion);
        self.dire(interne);
        Some((cle, coupure))
    }

    pub(crate) fn partir(&self, connexion: u64) {
        let mut interne = self.interne.lock();
        self.retirer(&mut interne, |a| a.connexion == connexion, Etape::Annule);
        if let Some(partie) = interne.connexions.remove(&connexion) {
            self.moteur
                .journal()
                .note(format!("assistant: {:?} left", partie.vue.nom));
        }
        self.dire(interne);
    }

    pub(crate) fn est_la(&self, connexion: u64) -> bool {
        self.interne.lock().connexions.contains_key(&connexion)
    }

    pub(crate) fn appeler(self: &Arc<Self>, connexion: u64, appel: Appel) -> Reponse {
        let id = appel.id;
        let permis = self.permettre(&self.interne.lock(), connexion, &appel.outil);
        if permis.is_err() {
            self.noter_un_refus(&appel);
        }
        let mut reponse = permis
            .and_then(|()| match outils::trouver(&appel.outil) {
                Some(outil) if outil.droit == Niveau::Regarder => {
                    lectures::lire(self, connexion, outil.nom, appel.arguments)
                }
                Some(outil) => actions::demander(self, connexion, outil.nom, appel.arguments),
                None => Err(outil_inconnu()),
            })
            .unwrap_or_else(|souci| {
                let vue = souci.vue();
                Reponse {
                    texte: souci.phrase(),
                    donnees: json!({"ok": false, "error": vue}),
                    erreur: true,
                    ..Reponse::default()
                }
            });
        let dossiers = LazyCell::new(|| Dossiers::de(&self.moteur));
        eclaircir(&mut reponse.donnees, &|texte| dossiers.cacher(texte));
        reponse.id = id;
        reponse
    }

    fn noter_un_refus(&self, appel: &Appel) {
        let Some(outil) = outils::trouver(&appel.outil).filter(|o| o.droit > Niveau::Regarder)
        else {
            return;
        };
        if self.interne.lock().a_noter(outil.nom) {
            let id = appel.arguments.get("content_id").and_then(Value::as_str);
            let id = id.filter(|id| id.len() <= 20 && id.bytes().all(|o| o.is_ascii_digit()));
            self.noter(
                outil.nom,
                Some(id.unwrap_or("?")),
                0,
                "not allowed by the settings",
            );
        }
    }

    pub(crate) fn retenir_dossiers(&self, dossiers: HashMap<String, String>) {
        self.interne.lock().dossiers = dossiers;
    }

    pub(crate) fn dossier_propose(&self, cle: &str) -> Option<String> {
        self.interne.lock().dossiers.get(cle).cloned()
    }
}

// ─── Outils ──────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn maintenant_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn nettoyer(nom: &str) -> String {
    let visible =
        |c: &char| !c.is_control() && !est_trompeur(*c) && !matches!(*c, '\u{200c}' | '\u{200d}');
    let propre: String = nom.chars().filter(visible).take(NOM_MAX).collect();
    match propre.trim() {
        "" => "?".to_owned(),
        propre => propre.to_owned(),
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_nom_ne_peut_pas_tromper() {
        assert_eq!(nettoyer("Client MCP"), "Client MCP");
        assert_eq!(nettoyer("a\u{202e}b\nc\u{200b}"), "abc");
        assert_eq!(nettoyer(" \t "), "?");
        assert_eq!(nettoyer(&"é".repeat(500)).chars().count(), NOM_MAX);
    }
}
