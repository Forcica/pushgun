use super::{Assistant, Interne, Niveau};
use crate::gestes::{Action, Geste};
use crate::soucis::Souci;
use crate::suivis::Etape;
use coeur::types::Id;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

const DEMANDES_MAX: usize = 10;
const ATTENTE_COURTE: Duration = Duration::from_secs(1);

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DemandeVue {
    pub cle: u64,
    pub assistant: String,
    pub montree_le: u64,
    pub expire_le: u64,
    pub id: Option<Id>,
    pub nom: String,
    pub image: Option<String>,
    pub toujours: Option<Toujours>,
    pub action: Action,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Toujours {
    Creation,
    Visibilite,
    Retraits,
    Choix,
    Decoches,
    Effacements,
    Doublons,
}

pub(super) struct Attente {
    pub cle: u64,
    pub connexion: u64,
    pub suivi: u64,
    pub outil: &'static str,
    pub montree: Option<(Instant, u64)>,
    pub id: Option<Id>,
    pub nom: String,
    pub image: Option<String>,
    pub toujours: Option<Toujours>,
    pub action: Action,
    pub geste: Geste,
}

pub(crate) struct Projet {
    pub outil: &'static str,
    pub id: Option<Id>,
    pub nom: String,
    pub image: Option<String>,
    pub toujours: Option<Toujours>,
    pub resume: Value,
    pub pertes: Vec<String>,
    pub action: Action,
    pub geste: Geste,
}

// ─── Accord ──────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    pub(crate) fn proposer(self: &Arc<Self>, connexion: u64, projet: Projet) -> Result<u64, Souci> {
        let mut interne = self.interne.lock();
        self.permettre(&interne, connexion, projet.outil)?;
        let coche = |id: &Id| interne.droits.contents.contains(id);
        let direct = projet.toujours.is_none()
            && self.niveau(&interne) == Niveau::Autoriser
            && projet.id.as_ref().is_some_and(coche);
        if direct {
            self.suivis.exiger_place()?;
            if let Some(id) = projet.id.clone().filter(|_| !projet.pertes.is_empty()) {
                let pertes = interne.pertes.entry((id, projet.outil)).or_default();
                pertes.extend(projet.pertes);
            }
            let suivi = self.suivis.ajouter(
                connexion,
                projet.outil,
                projet.id.clone(),
                projet.resume,
                Etape::EnCours,
            );
            self.noter(
                projet.outil,
                projet.id.as_deref(),
                suivi,
                "allowed by the settings",
            );
            drop(interne);
            self.lancer(suivi, projet.outil, projet.geste);
            return Ok(suivi);
        }
        if interne.attentes.len() >= DEMANDES_MAX {
            if interne.a_noter(projet.outil) {
                self.noter(
                    projet.outil,
                    projet.id.as_deref(),
                    0,
                    "dropped, too many requests",
                );
            }
            return Err(Souci::nouveau(
                "too_many_requests",
                format!("{DEMANDES_MAX} requests already wait for the user."),
                "Call wait_for_tasks, and ask again only when the user has answered.",
            ));
        }
        let suivi = self.suivis.ajouter(
            connexion,
            projet.outil,
            projet.id.clone(),
            projet.resume,
            Etape::Attente,
        );
        self.noter(projet.outil, projet.id.as_deref(), suivi, "asked");
        interne.derniere += 1;
        let cle = interne.derniere;
        interne.attentes.push_back(Attente {
            cle,
            connexion,
            suivi,
            outil: projet.outil,
            montree: None,
            id: projet.id,
            nom: projet.nom,
            image: projet.image,
            toujours: projet.toujours,
            action: projet.action,
            geste: projet.geste,
        });
        self.dire(interne);
        Ok(suivi)
    }

    pub fn repondre(
        self: &Arc<Self>,
        cle: u64,
        accord: bool,
        image_dessinee: Option<String>,
    ) -> bool {
        let mut interne = self.interne.lock();
        let Some(tete) = interne.attentes.front().filter(|a| a.cle == cle) else {
            return false;
        };
        let hors_delai = |(debut, _): (Instant, u64)| {
            !(self.delais.garde..self.delais.reponse).contains(&debut.elapsed())
        };
        if accord && tete.montree.is_none_or(hors_delai) {
            return false;
        }
        if !accord {
            self.retirer(&mut interne, |a| a.cle == cle, Etape::Refuse);
            self.dire(interne);
            return true;
        }
        if self.niveau(&interne) < Niveau::Demander {
            return false;
        }
        let Some(mut attente) = interne.attentes.pop_front() else {
            return false;
        };
        if let Geste::Creer(creation, _) = &mut attente.geste {
            creation.image_dessinee = image_dessinee;
        }
        if let Some(id) = &attente.id {
            interne.pertes.remove(&(id.clone(), attente.outil));
        }
        self.suivis.avancer(attente.suivi, Etape::EnCours);
        self.noter(
            attente.outil,
            attente.id.as_deref(),
            attente.suivi,
            "approved",
        );
        self.dire(interne);
        self.lancer(attente.suivi, attente.outil, attente.geste);
        true
    }

    pub(super) fn retirer(
        &self,
        interne: &mut Interne,
        lesquelles: impl Fn(&Attente) -> bool,
        fin: Etape,
    ) {
        interne.attentes.retain(|a| {
            let retiree = lesquelles(a);
            if retiree {
                self.noter(a.outil, a.id.as_deref(), a.suivi, fin.mot());
                self.suivis.avancer(a.suivi, fin.clone());
            }
            !retiree
        });
    }

    pub(crate) fn expirer(&self) {
        let mut interne = self.interne.lock();
        let passee = |a: &Attente| {
            a.montree
                .is_some_and(|(debut, _)| debut.elapsed() >= self.delais.reponse)
        };
        if interne.attentes.front().is_some_and(passee) {
            self.retirer(&mut interne, passee, Etape::Expire);
            self.dire(interne);
        }
    }

    pub(crate) fn deja_perdus(&self, id: &str, outil: &'static str) -> BTreeSet<String> {
        let interne = self.interne.lock();
        let pertes = interne.pertes.get(&(id.to_owned(), outil));
        pertes.cloned().unwrap_or_default()
    }

    pub fn demandes_en_attente(&self) -> usize {
        self.interne.lock().attentes.len()
    }
}

// ─── Travail ─────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    fn lancer(self: &Arc<Self>, suivi: u64, outil: &'static str, geste: Geste) {
        self.en_arriere_plan(suivi, outil, move |a| geste.faire(&a.moteur));
    }

    pub(crate) fn en_arriere_plan(
        self: &Arc<Self>,
        suivi: u64,
        outil: &'static str,
        travail: impl FnOnce(&Arc<Self>) -> Result<Etape, Souci> + Send + 'static,
    ) {
        let assistant = self.clone();
        let fil = std::thread::Builder::new()
            .name("assistant".to_owned())
            .spawn(move || {
                let fin = travail(&assistant).unwrap_or_else(|souci| {
                    assistant.moteur.journal().erreur(format!(
                        "assistant: {outil}, request {suivi}: failed, {}",
                        souci.code
                    ));
                    Etape::Echec(souci.vue())
                });
                if let Etape::Taches(cles) = &fin {
                    let journal = assistant.moteur.journal();
                    journal.note(format!(
                        "assistant: {outil}, request {suivi}: tasks {cles:?}"
                    ));
                }
                assistant.suivis.avancer(suivi, fin);
            });
        if let Err(e) = fil {
            let souci = Souci::from(coeur::Erreur::inattendu(e.to_string()));
            self.suivis.avancer(suivi, Etape::Echec(souci.vue()));
        }
    }

    pub(crate) fn attendre_un_peu(&self, connexion: u64, suivi: u64) -> Value {
        let duree = match self.suivis.attend_l_utilisateur(suivi) {
            true => Duration::ZERO,
            false => ATTENTE_COURTE,
        };
        let vues = self.attendre(connexion, &[suivi], duree);
        vues.into_iter().next().unwrap_or_default()
    }

    pub(crate) fn attendre(&self, connexion: u64, suivis: &[u64], duree: Duration) -> Vec<Value> {
        let fin = Instant::now() + duree;
        loop {
            let vues: Vec<(bool, Value)> = suivis
                .iter()
                .filter_map(|s| self.suivis.vue(*s, &self.moteur))
                .collect();
            let finies = vues.iter().all(|(finie, _)| *finie);
            if finies || Instant::now() >= fin || !self.est_la(connexion) {
                return vues.into_iter().map(|(_, vue)| vue).collect();
            }
            let mut interne = self.interne.lock();
            let pas = Duration::from_millis(100).min(fin.saturating_duration_since(Instant::now()));
            self.signal.wait_for(&mut interne, pas);
        }
    }
}
