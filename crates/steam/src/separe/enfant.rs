use super::comptes::{Demandee, Trace};
use super::laisse;
use super::protocole::*;
use crate::moteur::Service;
use crate::{
    demo, Annulation, AtelierSimule, AtelierSteam, Avancement, Code, Details, ErreurSteam,
    PhaseSteam, Publication, Raison, Resultat,
};
use parking_lot::{Condvar, Mutex};
use std::collections::{BTreeMap, HashSet};
use std::ffi::OsString;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(super) const ARGUMENT: &str = "--steam";
pub(super) const ARGUMENT_DEMO: &str = "--steam-demo";
const PREMIERE_CONNEXION: Duration = Duration::from_secs(20);
const ATTENTE_NOMS: Duration = Duration::from_millis(1_500);
const ATTENTE_LIGNE: Duration = Duration::from_secs(5);
const ADIEU: Duration = Duration::from_secs(5);

// ─── Départ et fin ───────────────────────────────────────────────────────────────────────────────

pub fn servir() {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let demo = match arguments.as_slice() {
        [a] if a == ARGUMENT => None,
        [a, dossier] if a == ARGUMENT_DEMO => Some(PathBuf::from(dossier)),
        _ => return,
    };
    tourner(demo.as_deref());
    terminer()
}

#[cfg(windows)]
fn terminer() -> ! {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn TerminateProcess(processus: isize, code: u32) -> i32;
    }
    unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::exit(0)
}

#[cfg(not(windows))]
fn terminer() -> ! {
    std::process::exit(0)
}

// ─── Enfant ──────────────────────────────────────────────────────────────────────────────────────

struct Enfant {
    atelier: Box<dyn Service>,
    travail: PathBuf,
    lecture: bool,
    actifs: Mutex<BTreeMap<u64, Annulation>>,
    envois: Mutex<usize>,
    envoi_fini: Condvar,
    noms_attendus: Mutex<HashSet<u64>>,
    depart: Mutex<()>,
}

fn dire(message: &VersParent) {
    let Ok(texte) = serde_json::to_string(message) else {
        return;
    };
    let mut sortie = std::io::stdout().lock();
    let _ = sortie
        .write_all(format!("\n{texte}\n").as_bytes())
        .and_then(|()| sortie.flush());
}

fn tourner(demo: Option<&Path>) {
    let mut lignes = std::io::stdin().lock().lines().map_while(Result::ok);
    let Some(Ok(VersEnfant::Bonjour(bonjour))) = lignes.next().map(|l| serde_json::from_str(&l))
    else {
        return dire(&VersParent::Refus {
            texte: "unreadable first message".into(),
        });
    };
    if bonjour.protocole != PROTOCOLE {
        return dire(&VersParent::Refus {
            texte: "the tool was updated: close it, then open it again".into(),
        });
    }
    let Bonjour {
        parent,
        travail,
        delais,
        battement,
        lecture,
        simulation,
        ..
    } = *bonjour;
    let atelier: Box<dyn Service> = match demo {
        None => Box::new(AtelierSteam::avec_delais(&travail, delais)),
        Some(dossier) => {
            let s = simulation.unwrap_or_default();
            let compte = if s.compte == 0 { demo::LINA } else { s.compte };
            match AtelierSimule::ouvrir(dossier, compte, s.reglages, delais) {
                Ok(atelier) => {
                    s.pannes.into_iter().for_each(|p| atelier.programmer(p));
                    Box::new(atelier)
                }
                Err(e) => {
                    return dire(&VersParent::Refus {
                        texte: e.to_string(),
                    })
                }
            }
        }
    };
    if lecture {
        atelier.moteur().passer_en_lecture();
    }
    let enfant = Arc::new(Enfant {
        atelier,
        travail,
        lecture,
        actifs: Mutex::default(),
        envois: Mutex::default(),
        envoi_fini: Condvar::new(),
        noms_attendus: Mutex::default(),
        depart: Mutex::new(()),
    });
    let vivant = enfant.clone();
    std::thread::spawn(move || vivant.battre(battement));
    let orphelin = enfant.clone();
    std::thread::spawn(move || {
        laisse::attendre_la_fin(parent);
        orphelin.finir();
    });

    for ligne in lignes {
        match serde_json::from_str(&ligne) {
            Ok(VersEnfant::Appel { n, question }) => enfant.clone().lancer(n, question),
            Ok(VersEnfant::Annuler { n }) => {
                if let Some(annulation) = enfant.actifs.lock().get(&n) {
                    annulation.annuler();
                }
            }
            Ok(VersEnfant::Bonjour(_)) | Err(_) => {}
        }
    }
    enfant.finir()
}

struct Place {
    enfant: Arc<Enfant>,
    n: u64,
    envoi: bool,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.enfant.actifs.lock().remove(&self.n);
        if self.envoi {
            *self.enfant.envois.lock() -= 1;
            self.enfant.envoi_fini.notify_all();
        }
    }
}

impl Enfant {
    fn lancer(self: Arc<Self>, n: u64, question: Question) {
        let annulation = Annulation::nouvelle();
        let envoi = question.ecrit_en_ligne();
        self.actifs.lock().insert(n, annulation.clone());
        if envoi {
            *self.envois.lock() += 1;
        }
        let place = Place {
            enfant: self,
            n,
            envoi,
        };
        std::thread::spawn(move || {
            let resultat = place.enfant.repondre(n, question, &annulation).into();
            dire(&VersParent::Fin { n, resultat });
            drop(place);
        });
    }

    fn repondre(&self, n: u64, question: Question, annulation: &Annulation) -> Resultat<Valeur> {
        if self.lecture && question.ecrit_en_ligne() {
            return Err(ErreurSteam::nouvelle(Code::ModeLecture));
        }
        let debut = Instant::now();
        while self.atelier.moteur().tours() == 0 && debut.elapsed() < PREMIERE_CONNEXION {
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut suivi = |avancement: Avancement| dire(&VersParent::Avancement { n, avancement });
        let atelier = &*self.atelier;
        Ok(match question {
            Question::Connexion => {
                atelier.attendre_connexion(ATTENTE_LIGNE, annulation);
                Valeur::Etat(atelier.etat())
            }
            Question::Heure => Valeur::Heure(atelier.heure()),
            Question::Details(ids) => Valeur::Details(self.nommer(atelier.details(&ids)?)),
            Question::AvecEnfants(ids) => Valeur::Details(atelier.avec_enfants(&ids)?),
            Question::MesItems => Valeur::Details(self.nommer(atelier.mes_items()?)),
            Question::Presence(details) => Valeur::Presence(atelier.presence(&details)?),
            Question::Telecharger(id) => {
                Valeur::Telechargement(Box::new(atelier.telecharger(id, &mut suivi, annulation)?))
            }
            Question::Modifier(voulue) => Valeur::Details(vec![atelier.modifier(&voulue)?]),
            Question::Publier { cle, envoi } => {
                let demandee = Demandee::Publication((*envoi).clone());
                self.tracer(&cle, demandee, |_| atelier.publier(&envoi, &mut suivi))?
            }
            Question::Creer { cle, creation } => {
                let demandee = Demandee::Creation((*creation).clone());
                self.tracer(&cle, demandee, |trace| {
                    atelier.creer(&creation, &mut |a| {
                        if a.phase == PhaseSteam::Cree {
                            trace.noter_item(a.fait);
                        }
                        suivi(a);
                    })
                })?
            }
        })
    }

    fn nommer(&self, mut items: Vec<Details>) -> Vec<Details> {
        let nouveau = {
            let mut attendus = self.noms_attendus.lock();
            let mut nouveau = false;
            for d in items
                .iter()
                .filter(|d| d.trouve && d.proprietaire_nom.is_none())
            {
                nouveau |= attendus.insert(d.proprietaire);
            }
            nouveau
        };
        let fin = Instant::now() + ATTENTE_NOMS;
        while nouveau
            && Instant::now() < fin
            && items
                .iter()
                .any(|d| d.trouve && d.proprietaire_nom.is_none())
        {
            std::thread::sleep(Duration::from_millis(100));
            items = self.atelier.moteur().nommer(items);
        }
        items
    }

    fn tracer(
        &self,
        cle: &str,
        demandee: Demandee,
        f: impl FnOnce(&mut Trace) -> Resultat<Publication>,
    ) -> Resultat<Valeur> {
        let mut trace = Trace::commencer(&self.travail, cle, demandee)?;
        let resultat = f(&mut trace);
        trace.finir(&resultat);
        Ok(Valeur::Publication(Box::new(resultat?)))
    }

    fn battre(&self, battement: Duration) {
        let pas = battement.min(Duration::from_millis(100));
        let (mut etat, mut tours, mut dernier) = (None, 0, None::<Instant>);
        loop {
            let faits = self.atelier.moteur().tours();
            if faits > 0 {
                let vu = (self.atelier.etat(), self.atelier.derniere_erreur());
                if etat.as_ref() != Some(&vu) {
                    let erreur = vu.1.clone().map(Box::new);
                    dire(&VersParent::Etat {
                        etat: vu.0.clone(),
                        erreur,
                    });
                    etat = Some(vu);
                }
            }
            if faits != tours && dernier.is_none_or(|d| d.elapsed() >= battement) {
                tours = faits;
                dernier = Some(Instant::now());
                etat = None;
                dire(&VersParent::Vie {
                    actifs: self.actifs.lock().keys().copied().collect(),
                });
            }
            std::thread::sleep(pas);
        }
    }

    fn finir(&self) -> ! {
        let _depart = self.depart.lock();
        self.atelier.moteur().interdire_envois();
        self.actifs.lock().values().for_each(Annulation::annuler);
        let mut envois = self.envois.lock();
        while *envois > 0 {
            self.envoi_fini.wait(&mut envois);
        }
        std::thread::spawn(|| {
            std::thread::sleep(ADIEU);
            terminer()
        });
        if self.atelier.etat().raison != Some(Raison::Ferme) {
            self.atelier.moteur().deconnecter();
        }
        terminer()
    }
}
