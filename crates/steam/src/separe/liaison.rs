use super::laisse::Laisse;
use super::protocole::*;
use super::{enfant, ReglagesSepares};
use crate::sonde::{self, Sonde};
use crate::{Avancement, Cas, Code, Details, ErreurSteam, EtatSteam, Raison, Resultat};
use crossbeam_channel::{unbounded, Receiver, Sender};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

const PREMIER_COMPTE: u64 = 76_561_197_960_265_728;
pub(super) const FICHIER_COMPTE: &str = "compte.json";
const DEPART: Duration = Duration::from_secs(10);
const ABSENCES_MAX: u32 = 3;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

pub(super) struct Demonstration {
    pub(super) dossier: PathBuf,
    pub(super) simulation: Mutex<Simulation>,
}

pub(super) struct Liaison {
    pub(super) programme: PathBuf,
    pub(super) reglages: ReglagesSepares,
    pub(super) demonstration: Option<Demonstration>,
    pub(super) enfant: Mutex<Option<Arc<Enfant>>>,
    pub(super) instance: String,
    pub(super) numero: AtomicU64,
    pub(super) memoire: Mutex<Memoire>,
}

#[derive(Default)]
pub(super) struct Memoire {
    pub(super) vu: Option<(EtatSteam, Option<ErreurSteam>, Instant)>,
    pub(super) compte: Option<(u64, String)>,
    pub(super) noms: HashMap<u64, String>,
}

pub(super) struct Posee {
    pub(super) enfant: Arc<Enfant>,
    pub(super) n: u64,
    pub(super) retours: Receiver<Retour>,
    pub(super) _libre: Option<EnLiberte>,
}

pub(super) enum Retour {
    Avancement(Avancement),
    Fin(Fin),
}

struct Appel {
    retour: Sender<Retour>,
    absences: u32,
}

#[derive(Default)]
struct Appels {
    en_cours: HashMap<u64, Appel>,
    mort: bool,
    refus: Option<String>,
}

pub(super) struct Enfant {
    processus: Mutex<Child>,
    laisse: Option<Laisse>,
    pub(super) pid: u32,
    ordres: Mutex<Option<Sender<String>>>,
    appels: Mutex<Appels>,
    manques: AtomicU64,
    pub(super) dernier_usage: Mutex<Instant>,
}

impl Enfant {
    fn tuer(&self) {
        let _ = self.processus.lock().kill();
    }

    pub(super) fn vivant(&self) -> bool {
        !self.appels.lock().mort
    }

    pub(super) fn envoyer(&self, message: &VersEnfant) -> Resultat<()> {
        let texte =
            serde_json::to_string(message).map_err(|e| ErreurSteam::inattendue(e.to_string()))?;
        let envoye = self
            .ordres
            .lock()
            .as_ref()
            .is_some_and(|o| o.send(texte).is_ok());
        envoye.then_some(()).ok_or_else(coupee)
    }

    pub(super) fn congedier(&self) {
        *self.ordres.lock() = None;
    }
}

pub(super) struct EnLiberte(Arc<Enfant>);

impl EnLiberte {
    fn nouvelle(enfant: &Arc<Enfant>) -> Self {
        if let Some(laisse) = &enfant.laisse {
            laisse.lacher();
        }
        EnLiberte(enfant.clone())
    }
}

impl Drop for EnLiberte {
    fn drop(&mut self) {
        if let Some(laisse) = &self.0.laisse {
            laisse.reprendre();
        }
    }
}

// ─── Liaison ─────────────────────────────────────────────────────────────────────────────────────

pub(super) fn coupee() -> ErreurSteam {
    ErreurSteam::nouvelle(Code::SteamIndisponible).cas(Cas::Coupe)
}

fn refus_ou_coupure(appels: &Appels) -> ErreurSteam {
    match &appels.refus {
        Some(texte) => ErreurSteam::inattendue(texte.clone()),
        None => coupee(),
    }
}

impl Liaison {
    pub(super) fn sonder(&self) -> Sonde {
        match self.demonstration {
            Some(_) => Sonde::Inconnue,
            None => sonde::regarder(),
        }
    }

    pub(super) fn cle(&self) -> String {
        format!(
            "{}-{:06}",
            self.instance,
            self.numero.fetch_add(1, Ordering::Relaxed)
        )
    }

    pub(super) fn nommer(&self, items: &mut [Details]) {
        let mut memoire = self.memoire.lock();
        for item in items {
            match &item.proprietaire_nom {
                Some(nom) => {
                    memoire.noms.insert(item.proprietaire, nom.clone());
                }
                None => item.proprietaire_nom = memoire.noms.get(&item.proprietaire).cloned(),
            }
        }
    }

    pub(super) fn demander(self: &Arc<Self>, question: Question) -> Resultat<Posee> {
        let n = self.numero.fetch_add(1, Ordering::Relaxed);
        let (retour, retours) = unbounded();
        let mut place = self.enfant.lock();
        let enfant = match place.as_ref().filter(|e| e.vivant()) {
            Some(enfant) => enfant.clone(),
            None => place.insert(self.lancer()?).clone(),
        };
        *enfant.dernier_usage.lock() = Instant::now();
        let mut appels = enfant.appels.lock();
        if appels.mort {
            return Err(refus_ou_coupure(&appels));
        }
        appels.en_cours.insert(
            n,
            Appel {
                retour,
                absences: 0,
            },
        );
        drop(appels);
        let libre = question
            .ecrit_en_ligne()
            .then(|| EnLiberte::nouvelle(&enfant));
        if let Err(e) = enfant.envoyer(&VersEnfant::Appel { n, question }) {
            enfant.appels.lock().en_cours.remove(&n);
            return Err(e);
        }
        Ok(Posee {
            enfant,
            n,
            retours,
            _libre: libre,
        })
    }

    fn lancer(self: &Arc<Self>) -> Resultat<Arc<Enfant>> {
        self.memoire.lock().vu = None;
        let mut commande = Command::new(&self.programme);
        let simulation = match &self.demonstration {
            None => {
                commande.arg(enfant::ARGUMENT);
                None
            }
            Some(d) => {
                commande.arg(enfant::ARGUMENT_DEMO).arg(&d.dossier);
                let mut simulation = d.simulation.lock();
                let pannes = std::mem::take(&mut simulation.pannes);
                Some(Simulation {
                    pannes,
                    ..simulation.clone()
                })
            }
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const SANS_FENETRE: u32 = 0x0800_0000;
            commande.creation_flags(SANS_FENETRE);
        }
        let mut processus = commande
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                ErreurSteam::inattendue(format!("could not start the Steam process: {e}"))
            })?;
        let (Some(entree), Some(sortie)) = (processus.stdin.take(), processus.stdout.take()) else {
            let _ = processus.kill();
            return Err(coupee());
        };
        let (ordres, a_ecrire) = unbounded();
        let enfant = Arc::new(Enfant {
            pid: processus.id(),
            laisse: Laisse::tenir(&processus),
            processus: Mutex::new(processus),
            ordres: Mutex::new(Some(ordres)),
            appels: Mutex::default(),
            manques: AtomicU64::new(0),
            dernier_usage: Mutex::new(Instant::now()),
        });
        let bonjour = Bonjour {
            protocole: PROTOCOLE,
            parent: std::process::id(),
            travail: self.reglages.travail.clone(),
            delais: self.reglages.delais.clone(),
            battement: self.reglages.battement,
            lecture: self.reglages.lecture,
            simulation,
        };
        enfant.envoyer(&VersEnfant::Bonjour(Box::new(bonjour)))?;
        std::thread::spawn(move || ecrire(entree, a_ecrire));
        let (liaison, lu) = (Arc::downgrade(self), enfant.clone());
        std::thread::spawn(move || ecouter(sortie, &lu, &liaison));
        let (liaison, veille) = (Arc::downgrade(self), enfant.clone());
        std::thread::spawn(move || veiller(&veille, &liaison));
        Ok(enfant)
    }

    pub(super) fn endormir(&self, repos: Duration) {
        let mut place = self.enfant.lock();
        let inactif = place.as_ref().is_some_and(|e| {
            e.appels.lock().en_cours.is_empty() && e.dernier_usage.lock().elapsed() >= repos
        });
        if inactif {
            if let Some(enfant) = place.take() {
                enfant.congedier();
            }
        }
    }

    pub(super) fn noter_etat(&self, etat: EtatSteam, erreur: Option<ErreurSteam>) {
        let compte = etat
            .steam_id
            .zip(etat.nom.clone())
            .filter(|_| etat.connecte);
        let mut memoire = self.memoire.lock();
        memoire.vu = Some((etat, erreur, Instant::now()));
        if compte.is_some() && memoire.compte != compte {
            if let Ok(texte) = serde_json::to_vec(&compte) {
                let _ = std::fs::create_dir_all(&self.reglages.travail);
                let _ = std::fs::write(self.reglages.travail.join(FICHIER_COMPTE), texte);
            }
            memoire.compte = compte;
        }
    }

    pub(super) fn etat(&self) -> (EtatSteam, Option<ErreurSteam>) {
        let eveille = self
            .enfant
            .try_lock()
            .is_none_or(|p| p.as_ref().is_some_and(|e| e.vivant()));
        let memoire = self.memoire.lock();
        let connu = |steam_id: Option<u64>| EtatSteam {
            connecte: true,
            nom: memoire
                .compte
                .clone()
                .filter(|(id, _)| Some(*id) == steam_id)
                .map(|(_, nom)| nom),
            steam_id,
            raison: None,
        };
        let sonde = self.sonder();
        if let Some((etat, erreur, quand)) = &memoire.vu {
            let meme_compte = match (sonde, etat.steam_id) {
                (Sonde::Compte(c), Some(id)) => PREMIER_COMPTE + u64::from(c) == id,
                _ => true,
            };
            let absent_recent =
                !etat.connecte && meme_compte && quand.elapsed() < self.reglages.memoire;
            let utilisable = match sonde {
                Sonde::Ferme => false,
                Sonde::SansCompte => eveille,
                Sonde::Compte(_) => {
                    eveille || (absent_recent && etat.raison != Some(Raison::Ferme))
                }
                Sonde::Inconnue => eveille || absent_recent,
            };
            if utilisable {
                return (etat.clone(), erreur.clone());
            }
        }
        match sonde {
            Sonde::Ferme => (
                EtatSteam::absent(Raison::Ferme),
                Some(ErreurSteam::steam_ferme()),
            ),
            Sonde::SansCompte => {
                let erreur = ErreurSteam::nouvelle(Code::SteamHorsLigne);
                (EtatSteam::absent(Raison::HorsLigne), Some(erreur))
            }
            Sonde::Compte(compte) => (connu(Some(PREMIER_COMPTE + u64::from(compte))), None),
            Sonde::Inconnue => (connu(memoire.compte.as_ref().map(|c| c.0)), None),
        }
    }
}

// ─── Fils de travail ─────────────────────────────────────────────────────────────────────────────

fn ecrire(mut entree: ChildStdin, a_ecrire: Receiver<String>) {
    for ligne in a_ecrire {
        if entree
            .write_all(format!("{ligne}\n").as_bytes())
            .and_then(|()| entree.flush())
            .is_err()
        {
            return;
        }
    }
}

fn ecouter(sortie: ChildStdout, enfant: &Enfant, liaison: &Weak<Liaison>) {
    let mut lecteur = BufReader::new(sortie);
    let mut ligne = Vec::new();
    loop {
        ligne.clear();
        match lecteur.read_until(b'\n', &mut ligne) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(message) = serde_json::from_slice::<VersParent>(&ligne) else {
            continue;
        };
        match message {
            VersParent::Etat { etat, erreur } => {
                if let Some(liaison) = liaison.upgrade() {
                    if enfant.ordres.lock().is_some() {
                        liaison.noter_etat(etat, erreur.map(|e| *e));
                    }
                }
            }
            VersParent::Vie { actifs } => {
                enfant.manques.store(0, Ordering::Relaxed);
                let mut appels = enfant.appels.lock();
                appels.en_cours.retain(|n, appel| {
                    appel.absences = if actifs.contains(n) {
                        0
                    } else {
                        appel.absences + 1
                    };
                    appel.absences < ABSENCES_MAX
                });
            }
            VersParent::Avancement { n, avancement } => {
                if let Some(appel) = enfant.appels.lock().en_cours.get(&n) {
                    let _ = appel.retour.send(Retour::Avancement(avancement));
                }
            }
            VersParent::Fin { n, resultat } => {
                if let Some(appel) = enfant.appels.lock().en_cours.remove(&n) {
                    let _ = appel.retour.send(Retour::Fin(resultat));
                }
            }
            VersParent::Refus { texte } => {
                let mut appels = enfant.appels.lock();
                for (_, appel) in appels.en_cours.drain() {
                    let erreur = Box::new(ErreurSteam::inattendue(texte.clone()));
                    let _ = appel.retour.send(Retour::Fin(Fin::Erreur(erreur)));
                }
                appels.refus = Some(texte);
            }
        }
    }
    let mut appels = enfant.appels.lock();
    appels.mort = true;
    appels.en_cours.clear();
    drop(appels);
    enfant.congedier();
    enfant.tuer();
    let _ = enfant.processus.lock().wait();
}

fn veiller(enfant: &Arc<Enfant>, liaison: &Weak<Liaison>) {
    let mut conge: Option<Instant> = None;
    while enfant.vivant() {
        let Some(liaison) = liaison.upgrade() else {
            break;
        };
        let battement = liaison.reglages.battement;
        let actuel = liaison
            .enfant
            .lock()
            .as_ref()
            .is_some_and(|e| Arc::ptr_eq(e, enfant));
        if actuel {
            let ferme = liaison
                .memoire
                .lock()
                .vu
                .as_ref()
                .is_some_and(|v| v.0.raison == Some(Raison::Ferme));
            let repos = if ferme {
                battement * 2
            } else {
                liaison.reglages.repos
            };
            liaison.endormir(repos);
            let manques = enfant.manques.fetch_add(1, Ordering::Relaxed);
            let permis = liaison.reglages.fige.as_millis() / battement.as_millis().max(1);
            if u128::from(manques) > permis.max(2) {
                enfant.tuer();
            }
        } else if conge.get_or_insert_with(Instant::now).elapsed() > DEPART {
            enfant.tuer();
        }
        drop(liaison);
        std::thread::sleep(battement);
    }
}
