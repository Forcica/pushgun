#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)
)]

mod accord;
mod ancien_outil;
mod annonces;
mod apercus;
mod commandes;
mod comparaison;
mod creer;
pub mod demenagement;
pub mod demo;
mod discord;
mod distants;
mod doublons;
pub mod effacer;
mod erreurs;
mod fiche;
mod file;
mod images;
mod journal;
mod lectures;
mod liens;
mod noms;
mod page;
mod partage;
mod plis;
mod publier;
mod recevoir;
mod reconnaitre;
mod reglages;
mod reprise;
mod secret;
mod sortie;
pub mod stockage;
mod taches;
mod textes;
mod verifier;
mod vignettes;

pub use accord::{EnvoiPrevu, TelechargementPrevu};
pub use apercus::ApercuPret;
use coeur::comparer::Options as Comparer;
use coeur::etat::Base;
use coeur::sauvegardes::Sauvegardes;
use coeur::types::{Creation, Id, RepriseFaite, Sens};
use coeur::{Erreur, Langue, Resultat, Verrou};
use creer::PageVide;
pub use discord::Poste;
use distants::Distants;
pub use doublons::Montres;
pub use erreurs::{reste, Reste};
use fiche::{Contexte, Fiche};
use file::{Annonce, Cle, File, Voie};
pub use images::Galerie;
use images::Images;
pub use journal::Journal;
use lectures::Lectures;
pub use page::image_acceptee;
use parking_lot::{Condvar, Mutex, RwLock, RwLockReadGuard};
use partage::Secrets;
pub use publier::maintenant;
use publier::{Prepare, Suspens};
use rayon::prelude::*;
use reglages::{Lien, Liens, ReglagesGardes};
#[cfg(windows)]
pub use secret::CoffreWindows;
pub use secret::{Coffre, CoffreEnMemoire};
pub use sortie::{Avance, Sortie};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use steam::{Annulation, Atelier, AtelierSepare, ErreurSteam, EtatSteam, Politique};
use vignettes::Vignettes;

pub(crate) const NOM_DU_VERROU: &str = "verrou";

pub fn dossier_des_sauvegardes(outil: &str) -> String {
    format!("{outil} Backups")
}

pub struct Options {
    pub nom: String,
    pub langue_systeme: Langue,
    pub donnees: PathBuf,
    pub sauvegardes: PathBuf,
    pub lecture: bool,
    pub atelier: AtelierSepare,
    pub politique: Politique,
    pub coffre: Box<dyn Coffre>,
    pub poste: Poste,
    pub galerie: Galerie,
    pub adresse: fn(&Path) -> String,
    pub ancien_outil: Option<PathBuf>,
    pub version: String,
    pub pause: Duration,
    pub attente_visible: Duration,
}

#[derive(Default)]
struct Depart {
    reprises: Mutex<Option<Vec<RepriseFaite>>>,
    signal: Condvar,
}

pub struct Moteur {
    nom: String,
    langue_systeme: Langue,
    donnees: PathBuf,
    atelier: AtelierSepare,
    politique: Politique,
    coffre: Box<dyn Coffre>,
    poste: Poste,
    images: Images,
    vignettes: Vignettes,
    lectures: Lectures,
    lectures_en_cours: AtomicUsize,
    distants: Mutex<Distants>,
    adresse: fn(&Path) -> String,
    ancien_outil: Option<PathBuf>,
    version: String,
    pause: Duration,
    attente_visible: Duration,
    journal: Arc<Journal>,
    sortie: Arc<dyn Sortie>,
    file: File,
    reglages: Mutex<ReglagesGardes>,
    liens: Mutex<Liens>,
    fiches: RwLock<BTreeMap<Id, Arc<Fiche>>>,
    sauvegardes: Sauvegardes,
    depart: Depart,
    demandes: Mutex<HashMap<Cle, coeur::types::DemandeEnvoi>>,
    accords: Mutex<HashMap<accord::Sujet, accord::Montre>>,
    demandes_de_page: AtomicU64,
    recherches: Mutex<HashMap<Id, bool>>,
    listes: Mutex<HashMap<Id, Arc<Base>>>,
    horloge: Mutex<Option<(Instant, bool)>>,
    prepares: Mutex<HashMap<Cle, Prepare>>,
    creations_ratees: Mutex<HashMap<Id, Creation>>,
    creations_coupees: Mutex<Vec<Suspens>>,
    pages_vides: Mutex<Vec<PageVide>>,
    envoi: Mutex<()>,
    annonces: AtomicUsize,
    annonces_ratees: Mutex<HashMap<Cle, Vec<Annonce>>>,
    annonces_vues: Mutex<BTreeMap<Id, u32>>,
    secrets: Mutex<()>,
    fils: Mutex<Vec<JoinHandle<()>>>,
    fermeture: Annulation,
    lecture: bool,
    retire: RwLock<bool>,
    verrou: Mutex<Option<Verrou>>,
}

#[must_use]
struct Geste<'a> {
    _retire: RwLockReadGuard<'a, bool>,
}

// ─── Ouvrir et fermer ────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn ouvrir(options: Options, sortie: Arc<dyn Sortie>) -> Resultat<Arc<Self>> {
        let donnees = options.donnees;
        fs::create_dir_all(&donnees)
            .map_err(|e| Erreur::ecriture(donnees.display().to_string(), &e))?;
        let verrou = verrouiller(&donnees)?;
        let journal = Arc::new(Journal::dans(&donnees));
        let mode = if options.lecture {
            ", read-only mode"
        } else {
            ""
        };
        journal.note(format!("start, version {}{mode}", options.version));
        let mut reglages: ReglagesGardes = stockage::lire(&donnees.join("reglages.json"))?
            .bon()
            .unwrap_or_default();
        let liens: Liens = stockage::lire(&donnees.join("liens.json"))?
            .bon()
            .unwrap_or_default();
        let secrets = options.coffre.lire().map(|t| Secrets::lire(&t));
        reglages.reprendre_les_webhooks(secrets.unwrap_or_default().webhooks.into_keys());
        let fiches = ouvrir_les_fiches(&donnees, &liens, &journal)?;
        let moteur = Arc::new(Moteur {
            nom: options.nom,
            langue_systeme: options.langue_systeme,
            sauvegardes: Sauvegardes::dans(&options.sauvegardes),
            atelier: options.atelier,
            politique: options.politique,
            coffre: options.coffre,
            poste: options.poste,
            images: Images::dans(donnees.join("images"), options.galerie),
            vignettes: Vignettes::default(),
            lectures: Lectures::default(),
            lectures_en_cours: AtomicUsize::new(0),
            adresse: options.adresse,
            distants: Mutex::new(distants::lire(&donnees)?),
            ancien_outil: options.ancien_outil,
            version: options.version,
            pause: options.pause,
            attente_visible: options.attente_visible,
            journal,
            file: File::nouvelle(sortie.clone()),
            sortie,
            reglages: Mutex::new(reglages),
            liens: Mutex::new(liens),
            fiches: RwLock::new(fiches),
            depart: Depart::default(),
            demandes: Mutex::default(),
            accords: Mutex::default(),
            demandes_de_page: AtomicU64::new(0),
            recherches: Mutex::default(),
            listes: Mutex::default(),
            horloge: Mutex::default(),
            prepares: Mutex::default(),
            creations_ratees: Mutex::default(),
            creations_coupees: Mutex::default(),
            pages_vides: Mutex::new(creer::lire_pages_vides(&donnees)?),
            envoi: Mutex::new(()),
            annonces: AtomicUsize::new(0),
            annonces_ratees: Mutex::default(),
            annonces_vues: Mutex::new(annonces::lire_les_vues(&donnees)?),
            secrets: Mutex::new(()),
            fils: Mutex::default(),
            fermeture: Annulation::nouvelle(),
            lecture: options.lecture,
            retire: RwLock::new(false),
            verrou: Mutex::new(Some(verrou)),
            donnees,
        });
        moteur.lancer("depart", |m| m.partir());
        moteur.lancer("steam", |m| m.surveiller_steam());
        moteur.lancer("preparation", |m| {
            m.servir(Voie::Preparation, Self::preparer)
        });
        moteur.lancer("envoi", |m| m.servir(Voie::Envoi, Self::envoyer));
        moteur.lancer("recuperation", |m| {
            m.servir(Voie::Recuperation, Self::recuperer_une)
        });
        moteur.lancer("comparaison", |m| {
            m.servir(Voie::Comparaison, Self::comparer_une)
        });
        moteur.lancer("doublons", |m| m.servir(Voie::Doublons, Self::chercher_une));
        for _ in 0..vignettes::LECTEURS {
            moteur.lancer("vignettes", |m| m.lire_les_vignettes());
        }
        moteur.lancer("choix-des-vignettes", |m| m.choisir_les_vignettes());
        Ok(moteur)
    }

    fn lancer(self: &Arc<Self>, nom: &str, travail: impl FnOnce(&Arc<Self>) + Send + 'static) {
        let moteur = self.clone();
        let fil = std::thread::Builder::new()
            .name(nom.to_owned())
            .spawn(move || travail(&moteur));
        match fil {
            Ok(fil) => {
                let mut fils = self.fils.lock();
                fils.retain(|f| !f.is_finished());
                fils.push(fil);
            }
            Err(e) => self
                .journal
                .erreur(format!("the thread {nom} did not start: {e}")),
        }
    }

    pub fn fermer(&self) {
        self.fermeture.annuler();
        self.file.fermer();
        self.depart.signal.notify_all();
        self.vignettes.reveiller();
        let fils = std::mem::take(&mut *self.fils.lock());
        for fil in fils {
            if fil.thread().id() != std::thread::current().id() {
                let _ = fil.join();
            }
        }
        self.atelier.dormir();
        self.journal.note("end");
        *self.verrou.lock() = None;
    }

    pub fn journal(&self) -> &Arc<Journal> {
        &self.journal
    }

    pub fn atelier(&self) -> &AtelierSepare {
        &self.atelier
    }

    fn surveiller_steam(&self) {
        let mut vu: Option<EtatSteam> = None;
        while !self.file.est_fermee() {
            let etat = self.atelier.etat();
            if vu.as_ref() != Some(&etat) {
                self.journal.note(format!(
                    "Steam: connected {}, reason {:?}",
                    etat.connecte, etat.raison
                ));
                self.sortie.steam(&etat);
                vu = Some(etat);
            }
            self.lectures.lacher_les_vieilles();
            std::thread::sleep(Duration::from_millis(500));
        }
    }

    fn chronometrer(&self, etape: &str, debut: Instant) {
        let duree = debut.elapsed().as_millis();
        self.journal.note(format!("{etape}: {duree} ms"));
    }

    fn attendre_depart(&self) -> Vec<RepriseFaite> {
        let mut reprises = self.depart.reprises.lock();
        while reprises.is_none() && !self.file.est_fermee() {
            self.depart
                .signal
                .wait_for(&mut reprises, Duration::from_millis(500));
        }
        reprises.clone().unwrap_or_default()
    }

    // ─── Ce qui est permis ───────────────────────────────────────────────────────────────────────

    fn exiger_ecriture(&self) -> Resultat<Geste<'_>> {
        if self.lecture {
            return Err(erreurs::mode_lecture());
        }
        let retire = self.retire.read_recursive();
        if *retire {
            return Err(Erreur::simple("maj_en_cours"));
        }
        Ok(Geste { _retire: retire })
    }

    fn exiger_steam(&self) -> Resultat<()> {
        if self.atelier.etat().connecte {
            return Ok(());
        }
        let motif = self
            .atelier
            .derniere_erreur()
            .unwrap_or_else(|| ErreurSteam::nouvelle(steam::Code::SteamFerme));
        Err(erreurs::de_steam(&motif, ""))
    }

    pub fn se_retirer(&self) -> Resultat<()> {
        let occupe = || Erreur::simple("maj_travail");
        let mut retire = self.retire.try_write().ok_or_else(occupe)?;
        let commence = self.depart.reprises.lock().is_some();
        let calme = self.file.est_calme() && self.annonces.load(Ordering::SeqCst) == 0;
        let envoi = self.envoi.try_lock().is_none();
        let steam = self.donnees.join("steam");
        let ailleurs = steam.is_dir() && steam::separe::envoi_en_cours(&steam);
        if !commence || !calme || envoi || ailleurs {
            return Err(occupe());
        }
        *retire = true;
        Ok(())
    }

    pub fn revenir(&self) {
        *self.retire.write() = false;
    }

    fn pour_reprendre(&self) -> Option<&Sauvegardes> {
        (!self.lecture).then_some(&self.sauvegardes)
    }

    // ─── Contents et compte ──────────────────────────────────────────────────────────────────────

    fn fiche(&self, id: &str) -> Resultat<Arc<Fiche>> {
        self.fiches
            .read()
            .get(id)
            .cloned()
            .ok_or_else(erreurs::inconnu)
    }

    fn toutes(&self) -> Vec<Arc<Fiche>> {
        self.fiches.read().values().cloned().collect()
    }

    fn occupe(&self, id: &str) -> bool {
        self.file.occupe(id, Sens::Publier) || self.file.occupe(id, Sens::Recuperer)
    }

    fn contexte(&self, id: &str) -> Contexte {
        let steam_id = self.atelier.etat().steam_id;
        let image = id.parse().ok().and_then(|id| self.image(id));
        let reglages = self.reglages.lock();
        Contexte {
            options: Comparer {
                exclure_inutiles: reglages.exclure_inutiles,
            },
            image,
            steam_id,
            horloge_sure: self.horloge.lock().is_some_and(|(_, sure)| sure),
        }
    }

    fn identite(&self) -> EtatSteam {
        let etat = self.atelier.etat();
        if etat.nom.is_some() && etat.steam_id.is_some() {
            return etat;
        }
        self.atelier
            .attendre_connexion(Duration::from_secs(10), &self.fermeture);
        self.atelier.etat()
    }

    fn heure(&self, maj_le: u64) -> u64 {
        self.atelier
            .heure()
            .unwrap_or_else(|| publier::maintenant().max(maj_le))
    }

    fn montrer(&self, fiche: &Fiche) {
        if let Err(e) = fiche.enregistrer() {
            self.journal.erreur(format!("{}: {e}", fiche.id));
        }
        self.redire(fiche);
    }

    fn redire(&self, fiche: &Fiche) {
        let _chacun_son_tour = fiche.annonce.lock();
        self.sortie.content(&fiche.content());
    }
}

// ─── Données ─────────────────────────────────────────────────────────────────────────────────────

fn ouvrir_les_fiches(
    donnees: &Path,
    liens: &Liens,
    journal: &Journal,
) -> Resultat<BTreeMap<Id, Arc<Fiche>>> {
    let lisibles: Vec<(steam::Id, &Lien)> = liens
        .liens
        .iter()
        .filter_map(|lien| match lien.id.parse() {
            Ok(item) => Some((item, lien)),
            Err(_) => {
                journal.erreur(format!("link ignored, unreadable number: {}", lien.id));
                None
            }
        })
        .collect();
    let ouvrir = |(item, lien): &(steam::Id, &Lien)| {
        let confirme = liens.est_douteux(&lien.id, &lien.dossier);
        let dossier = dossier_de(donnees, &lien.id);
        Fiche::ouvrir(dossier, *item, (*lien).clone(), confirme)
    };
    let ouvertes: Vec<Resultat<Fiche>> = lisibles.par_iter().map(ouvrir).collect();
    let mut fiches = BTreeMap::new();
    for fiche in ouvertes {
        let fiche = Arc::new(fiche?);
        fiches.insert(fiche.id.clone(), fiche);
    }
    Ok(fiches)
}

fn dossier_de(donnees: &Path, id: &str) -> PathBuf {
    donnees.join("contents").join(id)
}

fn verrouiller(donnees: &Path) -> Resultat<Verrou> {
    let chemin = donnees.join(NOM_DU_VERROU);
    let verrou =
        Verrou::ouvrir(&chemin).map_err(|e| Erreur::ecriture(chemin.display().to_string(), &e))?;
    verrou
        .essayer()
        .map_err(|_| Erreur::simple("deja_ouvert"))?;
    Ok(verrou)
}
