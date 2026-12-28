use crate::erreurs::Arret;
use crate::sortie::{Avance, Sortie};
use coeur::types::{Id, Phase, Sens, Tache};
use coeur::{Erreur, Suivi};
use parking_lot::{Condvar, Mutex, MutexGuard};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::Annulation;

const ENTRE_DEUX_NOUVELLES: Duration = Duration::from_millis(100);

pub const PREPARES_EN_AVANCE: usize = 2;

pub type Cle = u64;

// ─── Arrêter ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
pub struct Frein {
    pub steam: Annulation,
    pub disque: Arc<AtomicBool>,
}

impl Frein {
    pub fn serrer(&self) {
        self.steam.annuler();
        self.disque.store(true, Ordering::Relaxed);
    }

    pub fn serre(&self) -> bool {
        self.disque.load(Ordering::Relaxed)
    }

    pub fn verifier(&self) -> Result<(), Arret> {
        if self.serre() {
            Err(Arret::Annule)
        } else {
            Ok(())
        }
    }
}

// ─── Données ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct Annonce {
    pub id: Id,
    pub nom: String,
    pub version: u32,
    pub fichiers: usize,
    pub note: String,
    pub discord: bool,
}

#[derive(Default)]
pub struct Lot {
    restantes: usize,
    pub annonces: Vec<Annonce>,
    pub finies: Vec<Tache>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Suite {
    #[default]
    Aucune,
    Demandee,
    Close,
}

struct Ligne {
    vue: Tache,
    frein: Frein,
    lot: Option<u64>,
    dite: Instant,
    suite: Suite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voie {
    Preparation,
    Envoi,
    Recuperation,
    Comparaison,
    Doublons,
}

#[derive(Default)]
struct Etat {
    derniere: Cle,
    dernier_lot: u64,
    lignes: BTreeMap<Cle, Ligne>,
    attentes: [VecDeque<Cle>; 5],
    lots: HashMap<u64, Lot>,
    fermee: bool,
    a_voir: bool,
}

pub struct File {
    etat: Mutex<Etat>,
    signal: Condvar,
    sortie: Arc<dyn Sortie>,
}

// ─── Ajouter et prendre ──────────────────────────────────────────────────────────────────────────

impl File {
    pub fn nouvelle(sortie: Arc<dyn Sortie>) -> Self {
        File {
            etat: Mutex::default(),
            signal: Condvar::new(),
            sortie,
        }
    }

    pub fn ajouter(
        &self,
        demandes: Vec<(Id, Sens, Option<u32>)>,
        voie: Option<Voie>,
        en_lot: bool,
    ) -> Vec<Cle> {
        let mut etat = self.etat.lock();
        let lot = en_lot.then(|| {
            etat.dernier_lot += 1;
            let lot = Lot {
                restantes: demandes.len(),
                ..Lot::default()
            };
            let numero = etat.dernier_lot;
            etat.lots.insert(numero, lot);
            numero
        });
        let mut cles = Vec::with_capacity(demandes.len());
        for (id, sens, version) in demandes {
            etat.derniere += 1;
            let cle = etat.derniere;
            let vue = Tache {
                cle,
                id,
                sens,
                prete: false,
                phase: Phase::Attente,
                fait: 0,
                total: 0,
                annulable: true,
                version,
                envoyes: None,
                duree_ms: None,
                essai: 1,
                erreur: None,
            };
            etat.lignes.insert(
                cle,
                Ligne {
                    vue,
                    frein: Frein::default(),
                    lot,
                    dite: Instant::now(),
                    suite: Suite::Aucune,
                },
            );
            if let Some(voie) = voie {
                etat.attentes[voie as usize].push_back(cle);
            }
            cles.push(cle);
        }
        self.dire_tout(&etat);
        drop(etat);
        self.signal.notify_all();
        cles
    }

    pub fn prendre(&self, voie: Voie) -> Option<(Cle, Frein)> {
        let mut etat = self.etat.lock();
        loop {
            if etat.fermee {
                return None;
            }
            let pleine = voie == Voie::Preparation
                && etat.lignes.values().filter(|l| en_reserve(&l.vue)).count()
                    >= PREPARES_EN_AVANCE;
            if !pleine {
                while let Some(cle) = etat.attentes[voie as usize].pop_front() {
                    if let Some(ligne) = etat.lignes.get(&cle).filter(|l| est_active(&l.vue)) {
                        return Some((cle, ligne.frein.clone()));
                    }
                }
            }
            self.signal.wait(&mut etat);
        }
    }

    pub fn placer(&self, voie: Voie, cle: Cle) {
        self.etat.lock().attentes[voie as usize].push_back(cle);
        self.signal.notify_all();
    }

    pub fn devancer(&self, voie: Voie, id: &str) -> bool {
        let mut etat = self.etat.lock();
        let place = etat.attentes[voie as usize]
            .iter()
            .position(|cle| etat.lignes.get(cle).is_some_and(|l| l.vue.id == id));
        let file = &mut etat.attentes[voie as usize];
        match place.and_then(|rang| file.remove(rang)) {
            Some(cle) => {
                file.push_front(cle);
                true
            }
            None => false,
        }
    }

    pub fn mettre_en_pause(&self, voie: Voie, cle: Cle) {
        self.changer(cle, |t| {
            t.phase = Phase::Attente;
            t.fait = 0;
            t.total = 0;
        });
        self.etat.lock().attentes[voie as usize].push_front(cle);
        self.signal.notify_all();
    }

    pub fn redemander(&self, id: &str, sens: Sens) -> bool {
        let mut etat = self.etat.lock();
        let mut lignes = etat.lignes.values_mut();
        let ligne = lignes.find(|l| {
            let sienne = l.vue.id == id && l.vue.sens == sens && est_active(&l.vue);
            sienne && l.suite != Suite::Close && !l.frein.serre()
        });
        match ligne {
            Some(ligne) => {
                ligne.suite = Suite::Demandee;
                true
            }
            None => false,
        }
    }

    pub fn recommencer(&self, cle: Cle) -> bool {
        let mut etat = self.etat.lock();
        let Some(ligne) = etat.lignes.get_mut(&cle) else {
            return false;
        };
        let encore = ligne.suite == Suite::Demandee && !ligne.frein.serre();
        ligne.suite = if encore { Suite::Aucune } else { Suite::Close };
        encore
    }

    pub fn commencer(&self, cle: Cle) {
        if let Some(ligne) = self.etat.lock().lignes.get_mut(&cle) {
            if ligne.suite == Suite::Demandee {
                ligne.suite = Suite::Aucune;
            }
        }
    }

    // ─── Regarder ────────────────────────────────────────────────────────────────────────────────

    pub fn occupe(&self, id: &str, sens: Sens) -> bool {
        self.etat
            .lock()
            .lignes
            .values()
            .any(|l| l.vue.id == id && l.vue.sens == sens && est_active(&l.vue))
    }

    pub fn travaille(&self) -> bool {
        en_route(&self.etat.lock()).next().is_some()
    }

    pub fn est_calme(&self) -> bool {
        !self.etat.lock().lignes.values().any(|l| est_active(&l.vue))
    }

    pub fn liste(&self) -> Vec<Tache> {
        let etat = self.etat.lock();
        etat.lignes.values().map(|l| l.vue.clone()).collect()
    }

    pub fn vue(&self, cle: Cle) -> Option<Tache> {
        self.etat.lock().lignes.get(&cle).map(|l| l.vue.clone())
    }

    pub fn derniere_du_lot(&self, cle: Cle) -> bool {
        let etat = self.etat.lock();
        let lot = etat.lignes.get(&cle).and_then(|l| l.lot);
        lot.and_then(|n| etat.lots.get(&n))
            .is_none_or(|l| l.restantes == 1)
    }

    pub fn annonces_du_lot(&self, cle: Cle) -> Vec<Annonce> {
        let etat = self.etat.lock();
        let lot = etat.lignes.get(&cle).and_then(|l| l.lot);
        lot.and_then(|n| etat.lots.get(&n))
            .map(|l| l.annonces.clone())
            .unwrap_or_default()
    }

    pub fn reserve_occupee(&self, sauf: Cle) -> bool {
        let etat = self.etat.lock();
        etat.lignes.iter().any(|(cle, l)| {
            *cle != sauf
                && (en_reserve(&l.vue)
                    || l.vue.sens == Sens::Publier
                        && matches!(l.vue.phase, Phase::Steam | Phase::Verification))
        })
    }

    pub fn est_fermee(&self) -> bool {
        self.etat.lock().fermee
    }

    // ─── Avancer et finir ────────────────────────────────────────────────────────────────────────

    pub fn changer(&self, cle: Cle, changement: impl FnOnce(&mut Tache)) {
        let mut etat = self.etat.lock();
        let Some(ligne) = etat.lignes.get_mut(&cle) else {
            return;
        };
        let avant = ligne.vue.clone();
        changement(&mut ligne.vue);
        if ligne.vue == avant {
            return;
        }
        let avancement = Tache {
            fait: avant.fait,
            total: avant.total,
            ..ligne.vue.clone()
        } == avant;
        let complet = ligne.vue.fait == ligne.vue.total && avant.total == ligne.vue.total;
        if avancement && !complet && ligne.dite.elapsed() < ENTRE_DEUX_NOUVELLES {
            return;
        }
        ligne.dite = Instant::now();
        self.sortie.tache(&ligne.vue);
        self.dire_avance(&etat);
        drop(etat);
        self.signal.notify_all();
    }

    pub fn phase(&self, cle: Cle, phase: Phase) {
        self.changer(cle, |t| {
            t.phase = phase;
            t.fait = 0;
            t.total = 0;
        });
    }

    pub fn suivre<T>(&self, cle: Cle, frein: &Frein, travail: impl FnOnce(Suivi) -> T) -> T {
        let dite = Mutex::new(None::<Instant>);
        let progression = |fait: u64, total: u64| {
            let mut dite = dite.lock();
            if fait < total && dite.is_some_and(|d| d.elapsed() < ENTRE_DEUX_NOUVELLES) {
                return;
            }
            *dite = Some(Instant::now());
            self.changer(cle, |t| {
                t.fait = fait;
                t.total = total;
            });
        };
        travail(Suivi::nouveau(&progression, &frein.disque))
    }

    pub fn annuler(&self, cle: Cle) -> bool {
        let mut etat = self.etat.lock();
        let Some(ligne) = etat.lignes.get(&cle) else {
            return false;
        };
        if !ligne.vue.annulable || !est_active(&ligne.vue) {
            return false;
        }
        ligne.frein.serrer();
        let mut trouvee = false;
        for file in &mut etat.attentes {
            let avant = file.len();
            file.retain(|c| *c != cle);
            trouvee |= file.len() < avant;
        }
        drop(etat);
        self.signal.notify_all();
        trouvee
    }

    pub fn clore(
        &self,
        cle: Cle,
        phase: Phase,
        erreur: Option<Erreur>,
        annonce: Option<Annonce>,
    ) -> Option<Lot> {
        let mut etat = self.etat.lock();
        let ligne = etat.lignes.get_mut(&cle)?;
        if !est_active(&ligne.vue) {
            return None;
        }
        ligne.vue.phase = phase;
        ligne.vue.erreur = erreur;
        ligne.vue.annulable = false;
        ligne.vue.prete = false;
        let vue = ligne.vue.clone();
        let numero = ligne.lot;
        if change_un_cote(vue.sens) && matches!(phase, Phase::Echec | Phase::Bloque) {
            etat.a_voir = true;
        }
        let mut fini = None;
        if let Some(lot) = numero.and_then(|n| etat.lots.get_mut(&n)) {
            lot.restantes = lot.restantes.saturating_sub(1);
            lot.annonces.extend(annonce);
            lot.finies.push(vue.clone());
            if lot.restantes == 0 {
                fini = numero.and_then(|n| etat.lots.remove(&n));
            }
        }
        self.sortie.tache(&vue);
        self.dire_avance(&etat);
        drop(etat);
        self.signal.notify_all();
        fini
    }

    pub fn avertir(&self, cle: Cle, erreur: Erreur) {
        self.changer(cle, |t| {
            t.erreur.get_or_insert(erreur);
        });
    }

    pub fn apres(&self) {
        let mut etat = self.etat.lock();
        if en_route(&etat).next().is_some() {
            return;
        }
        let a_voir = std::mem::take(&mut etat.a_voir);
        self.sortie
            .avance(if a_voir { Avance::Echec } else { Avance::Rien });
        drop(etat);
        self.sortie.repos(a_voir);
    }

    pub fn patienter(&self, duree: Duration) {
        let mut etat = self.etat.lock();
        if !etat.fermee {
            self.signal.wait_for(&mut etat, duree);
        }
    }

    pub fn fermer(&self) {
        let mut etat = self.etat.lock();
        etat.fermee = true;
        for ligne in etat.lignes.values().filter(|l| l.vue.annulable) {
            ligne.frein.serrer();
        }
        drop(etat);
        self.signal.notify_all();
    }

    fn dire_tout(&self, etat: &MutexGuard<Etat>) {
        let liste: Vec<Tache> = etat.lignes.values().map(|l| l.vue.clone()).collect();
        self.sortie.taches(&liste);
        self.dire_avance(etat);
    }

    fn dire_avance(&self, etat: &MutexGuard<Etat>) {
        let mut nombre = 0.0;
        let mut fait = 0.0;
        for tache in en_route(etat) {
            nombre += 1.0;
            fait += part(tache);
        }
        if nombre == 0.0 {
            return;
        }
        for lot in etat.lots.values() {
            let finies = lot.finies.len() as f64;
            nombre += finies;
            fait += finies;
        }
        self.sortie.avance(Avance::EnCours {
            part: fait / nombre,
            echec: etat.a_voir,
        });
    }
}

// ─── Compter ─────────────────────────────────────────────────────────────────────────────────────

pub fn est_active(tache: &Tache) -> bool {
    !matches!(
        tache.phase,
        Phase::Fini | Phase::Bloque | Phase::Echec | Phase::Annule
    )
}

fn change_un_cote(sens: Sens) -> bool {
    matches!(sens, Sens::Publier | Sens::Recuperer)
}

fn en_reserve(tache: &Tache) -> bool {
    tache.sens == Sens::Publier && tache.prete && tache.phase == Phase::Attente
}

fn en_route(etat: &Etat) -> impl Iterator<Item = &Tache> {
    etat.lignes
        .values()
        .map(|l| &l.vue)
        .filter(|t| change_un_cote(t.sens) && est_active(t))
}

fn part(tache: &Tache) -> f64 {
    let phase = if tache.total == 0 {
        0.0
    } else {
        (tache.fait as f64 / tache.total as f64).min(1.0)
    };
    match (tache.sens, tache.phase) {
        (Sens::Publier, Phase::Gma) => 0.2 * phase,
        (Sens::Publier, Phase::Attente | Phase::Verification) if tache.prete => 0.2,
        (Sens::Publier, Phase::Steam) => 0.2 + 0.75 * phase,
        (_, Phase::Telechargement) => 0.8 * phase,
        (_, Phase::Application) => 0.8 + 0.2 * phase,
        (_, Phase::Discord) => 0.97,
        _ => 0.0,
    }
}
