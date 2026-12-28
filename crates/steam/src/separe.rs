mod comptes;
mod enfant;
mod laisse;
mod liaison;
mod protocole;

pub use comptes::{comptes_rendus, envoi_en_cours, CompteRendu, Demandee, Suite};
pub use enfant::servir;

use crate::simule::{Panne, Reglages};
use crate::sonde::Sonde;
use crate::{
    demo, Annulation, Atelier, Avancement, Code, Creation, Delais, Details, Envoi, ErreurSteam,
    EtatSteam, Id, Modification, Pendant, Presence, Publication, Raison, Resultat, Telechargement,
};
use crossbeam_channel::RecvTimeoutError;
use liaison::{coupee, Demonstration, Liaison, Memoire, Posee, Retour, FICHIER_COMPTE};
use parking_lot::Mutex;
use protocole::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PAS: Duration = Duration::from_millis(50);

// ─── Réglages ────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct ReglagesSepares {
    pub travail: PathBuf,
    pub repos: Duration,
    pub fige: Duration,
    pub battement: Duration,
    pub memoire: Duration,
    pub delais: Delais,
    pub lecture: bool,
}

impl ReglagesSepares {
    pub fn nouveaux(travail: impl Into<PathBuf>) -> Self {
        ReglagesSepares {
            travail: travail.into(),
            repos: Duration::from_secs(60),
            fige: Duration::from_secs(60),
            battement: Duration::from_secs(1),
            memoire: Duration::from_secs(30),
            delais: Delais::default(),
            lecture: false,
        }
    }
}

// ─── Processus séparé ────────────────────────────────────────────────────────────────────────────

pub struct AtelierSepare {
    liaison: Arc<Liaison>,
}

impl AtelierSepare {
    pub fn nouveau(travail: impl Into<PathBuf>) -> Resultat<Self> {
        Self::avec(ReglagesSepares::nouveaux(travail))
    }

    pub fn avec(reglages: ReglagesSepares) -> Resultat<Self> {
        Self::construire(reglages, None)
    }

    pub fn demonstration(
        dossier: &Path,
        reglages: ReglagesSepares,
        simulation: Reglages,
    ) -> Resultat<Self> {
        let simulation = Simulation {
            compte: demo::LINA,
            reglages: simulation,
            pannes: Vec::new(),
        };
        let dossier = dossier.to_path_buf();
        Self::construire(
            reglages,
            Some(Demonstration {
                dossier,
                simulation: Mutex::new(simulation),
            }),
        )
    }

    fn construire(
        reglages: ReglagesSepares,
        demonstration: Option<Demonstration>,
    ) -> Resultat<Self> {
        let programme = std::env::current_exe()
            .map_err(|e| ErreurSteam::inattendue(format!("program not found: {e}")))?;
        let maintenant = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let compte = std::fs::read(reglages.travail.join(FICHIER_COMPTE))
            .ok()
            .and_then(|t| serde_json::from_slice(&t).ok());
        Ok(AtelierSepare {
            liaison: Arc::new(Liaison {
                programme,
                reglages,
                demonstration,
                enfant: Mutex::new(None),
                instance: format!("{maintenant:015}-{}", std::process::id()),
                numero: AtomicU64::new(0),
                memoire: Mutex::new(Memoire {
                    compte,
                    ..Memoire::default()
                }),
            }),
        })
    }

    pub fn programmer(&self, panne: Panne) {
        if let Some(d) = &self.liaison.demonstration {
            d.simulation.lock().pannes.push(panne);
        }
    }

    pub fn jouer(&self, steam_id: u64) {
        if let Some(d) = &self.liaison.demonstration {
            d.simulation.lock().compte = steam_id;
        }
    }

    pub fn dormir(&self) {
        self.liaison.endormir(Duration::ZERO);
    }

    pub fn pid_enfant(&self) -> Option<u32> {
        self.liaison
            .enfant
            .lock()
            .as_ref()
            .filter(|e| e.vivant())
            .map(|e| e.pid)
    }

    pub fn comptes_rendus(&self) -> Vec<CompteRendu> {
        let mut rendus = comptes_rendus(&self.liaison.reglages.travail);
        rendus.retain(|c| !c.nom().starts_with(&self.liaison.instance));
        rendus
    }

    fn appeler(
        &self,
        question: Question,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<Valeur> {
        let ecrit = question.ecrit_en_ligne();
        if self.liaison.sonder() == Sonde::Ferme {
            return Err(ErreurSteam::steam_ferme());
        }
        let Posee {
            enfant,
            n,
            retours,
            _libre,
        } = self.liaison.demander(question)?;
        let mut annule = false;
        let resultat = loop {
            match retours.recv_timeout(PAS) {
                Ok(Retour::Avancement(a)) => suivi(a),
                Ok(Retour::Fin(Fin::Ok(valeur))) => break Ok(valeur),
                Ok(Retour::Fin(Fin::Erreur(e))) => break Err(*e),
                Err(RecvTimeoutError::Disconnected) => break Err(coupee().incertaine(ecrit)),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if annulation.demandee() && !annule {
                annule = true;
                let _ = enfant.envoyer(&VersEnfant::Annuler { n });
            }
        };
        *enfant.dernier_usage.lock() = Instant::now();
        match &resultat {
            Ok(Valeur::Etat(etat)) if etat.connecte => self.liaison.noter_etat(etat.clone(), None),
            Err(e) => {
                if let Some(raison) = Raison::de(e.code).filter(|_| e.numero.is_none()) {
                    self.liaison
                        .noter_etat(EtatSteam::absent(raison), Some(e.clone().incertaine(false)));
                }
            }
            _ => {}
        }
        resultat
    }

    fn lire(&self, question: Question) -> Resultat<Valeur> {
        self.appeler(question, &mut |_| {}, &Annulation::nouvelle())
    }

    fn lire_items(&self, question: Question) -> Resultat<Vec<Details>> {
        match self.lire(question)? {
            Valeur::Details(mut items) => {
                self.liaison.nommer(&mut items);
                Ok(items)
            }
            autre => Err(imprevue(&autre)),
        }
    }

    fn publication(
        &self,
        question: impl FnOnce(String) -> Question,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication> {
        let cle = self.liaison.cle();
        let resultat = self.appeler(question(cle.clone()), suivi, &Annulation::nouvelle());
        comptes::effacer(&self.liaison.reglages.travail, &cle);
        match resultat? {
            Valeur::Publication(p) => Ok(*p),
            autre => Err(imprevue(&autre).incertaine(true)),
        }
    }
}

fn imprevue(valeur: &Valeur) -> ErreurSteam {
    ErreurSteam::inattendue(format!(
        "unexpected answer from the Steam process: {valeur:?}"
    ))
}

// ─── Atelier ─────────────────────────────────────────────────────────────────────────────────────

impl Atelier for AtelierSepare {
    fn etat(&self) -> EtatSteam {
        self.liaison.etat().0
    }

    fn derniere_erreur(&self) -> Option<ErreurSteam> {
        self.liaison.etat().1
    }

    fn heure(&self) -> Option<u64> {
        match self.lire(Question::Heure) {
            Ok(Valeur::Heure(heure)) => heure,
            _ => None,
        }
    }

    fn details(&self, ids: &[Id]) -> Resultat<Vec<Details>> {
        self.lire_items(Question::Details(ids.to_vec()))
    }

    fn avec_enfants(&self, ids: &[Id]) -> Resultat<Vec<Details>> {
        self.lire_items(Question::AvecEnfants(ids.to_vec()))
    }

    fn mes_items(&self) -> Resultat<Vec<Details>> {
        self.lire_items(Question::MesItems)
    }

    fn presence(&self, en_ligne: &Details) -> Resultat<Presence> {
        match self.lire(Question::Presence(Box::new(en_ligne.clone())))? {
            Valeur::Presence(p) => Ok(p),
            autre => Err(imprevue(&autre)),
        }
    }

    fn telecharger(
        &self,
        id: Id,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<Telechargement> {
        match self
            .appeler(Question::Telecharger(id), suivi, annulation)
            .map_err(|e| e.pendant(Pendant::Telechargement))?
        {
            Valeur::Telechargement(t) => Ok(*t),
            autre => Err(imprevue(&autre)),
        }
    }

    fn publier(&self, envoi: &Envoi, suivi: &mut dyn FnMut(Avancement)) -> Resultat<Publication> {
        let envoi = Box::new(envoi.clone());
        self.publication(|cle| Question::Publier { cle, envoi }, suivi)
            .map_err(|e| e.pendant(Pendant::Envoi))
    }

    fn modifier(&self, modification: &Modification) -> Resultat<Details> {
        let page = self
            .lire_items(Question::Modifier(Box::new(modification.clone())))
            .map_err(|e| e.pendant(Pendant::Fiche))?;
        page.into_iter()
            .next()
            .ok_or_else(|| ErreurSteam::nouvelle(Code::SteamIntrouvable))
    }

    fn creer(
        &self,
        creation: &Creation,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication> {
        let creation = Box::new(creation.clone());
        self.publication(|cle| Question::Creer { cle, creation }, suivi)
            .map_err(|e| e.pendant(Pendant::Creation))
    }

    fn attendre_connexion(&self, delai: Duration, annulation: &Annulation) -> bool {
        const PAUSE: Duration = Duration::from_secs(2);
        let fin = Instant::now() + delai;
        loop {
            if annulation.demandee() || Instant::now() >= fin {
                return false;
            }
            if self.liaison.sonder() != Sonde::Ferme {
                let vu = self.appeler(Question::Connexion, &mut |_| {}, annulation);
                if matches!(vu, Ok(Valeur::Etat(e)) if e.connecte) {
                    return true;
                }
            }
            let reprise =
                (Instant::now() + PAUSE.min(self.liaison.reglages.battement * 2)).min(fin);
            while Instant::now() < reprise && !annulation.demandee() {
                std::thread::sleep(PAS.min(reprise.saturating_duration_since(Instant::now())));
            }
        }
    }
}

impl Drop for AtelierSepare {
    fn drop(&mut self) {
        if let Some(enfant) = self.liaison.enfant.lock().take() {
            enfant.congedier();
        }
    }
}
