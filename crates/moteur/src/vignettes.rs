use crate::apercus::{borner, deposer, fichier_reel_dans};
use crate::fiche::Fiche;
use crate::Moteur;
use coeur::gma::Gma;
use coeur::parcours::Inventaire;
use coeur::types::{Cote, Id};
use coeur::vignettes::{choisir, Lieu, Texture, Vignette};
use coeur::{regles, Resultat};
use parking_lot::{Condvar, Mutex};
use std::collections::VecDeque;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub(crate) const LECTEURS: usize = 3;

const VERSION_DU_DESSIN: u32 = 1;

const PLACE_MAX: u64 = 60_000_000;

const IMAGES_ENTRE_DEUX_MENAGES: usize = 500;

const SOMMEIL: Duration = Duration::from_millis(500);

// ─── Les demandes ────────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
pub(crate) struct Vignettes {
    lots: Mutex<Vec<Arc<Lot>>>,
    arrivee: Condvar,
    choix: Mutex<VecDeque<Id>>,
    a_choisir: Condvar,
    verifications: AtomicUsize,
    ecrites: AtomicUsize,
}

pub(crate) struct Verification<'a>(&'a Vignettes);

impl Drop for Verification<'_> {
    fn drop(&mut self) {
        self.0.verifications.fetch_sub(1, Ordering::SeqCst);
        self.0.a_choisir.notify_one();
    }
}

struct Lot {
    id: Id,
    source: Source,
    chemins: Vec<String>,
    suivant: AtomicUsize,
    images: Mutex<Images>,
    fini: Condvar,
}

struct Images {
    faites: Vec<Option<PathBuf>>,
    restent: usize,
}

enum Source {
    Dossier {
        racine: PathBuf,
        inventaire: Option<Arc<Inventaire>>,
        choisies: Vec<Texture>,
    },
    EnLigne(Gma),
}

impl Vignettes {
    fn prendre(&self, fermee: impl Fn() -> bool) -> Option<(Arc<Lot>, usize)> {
        let mut lots = self.lots.lock();
        while !fermee() {
            while let Some(lot) = lots.last() {
                let rang = lot.suivant.fetch_add(1, Ordering::Relaxed);
                if rang < lot.chemins.len() {
                    return Some((lot.clone(), rang));
                }
                lots.pop();
            }
            self.arrivee.wait_for(&mut lots, SOMMEIL);
        }
        None
    }

    fn a_faire(&self, fermee: impl Fn() -> bool, calme: impl Fn() -> bool) -> Option<Id> {
        let mut choix = self.choix.lock();
        while !fermee() {
            if calme() {
                if let Some(id) = choix.pop_front() {
                    return Some(id);
                }
            }
            self.a_choisir.wait_for(&mut choix, SOMMEIL);
        }
        None
    }

    pub(crate) fn laisser_verifier(&self) -> Verification<'_> {
        self.verifications.fetch_add(1, Ordering::SeqCst);
        Verification(self)
    }

    pub(crate) fn reveiller(&self) {
        let _lots = self.lots.lock();
        self.arrivee.notify_all();
        let _choix = self.choix.lock();
        self.a_choisir.notify_all();
    }

    pub(crate) fn demander_un_choix(&self, id: &str) {
        let mut choix = self.choix.lock();
        if !choix.iter().any(|i| i == id) {
            choix.push_back(id.to_owned());
        }
        drop(choix);
        self.a_choisir.notify_one();
    }
}

impl Lot {
    fn poser(&self, rang: usize, image: Option<PathBuf>) {
        let mut images = self.images.lock();
        images.faites[rang] = image;
        images.restent -= 1;
        if images.restent == 0 {
            self.fini.notify_all();
        }
    }
}

// ─── Lire et garder ──────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn dossier_des_vignettes(&self) -> PathBuf {
        self.donnees.join("vignettes")
    }

    pub fn vignettes(
        &self,
        id: &str,
        cote: Cote,
        chemins: Vec<String>,
    ) -> Resultat<Vec<Option<PathBuf>>> {
        let source = match cote {
            Cote::Dossier => {
                let fiche = self.fiche(id)?;
                let etat = fiche.etat.lock();
                Source::Dossier {
                    racine: PathBuf::from(&etat.lien.dossier),
                    inventaire: etat.inventaire.as_ref().map(|(_, i)| i.clone()),
                    choisies: etat.garde.vignettes.choisies.clone(),
                }
            }
            Cote::Workshop => Source::EnLigne(self.ouvrir_en_ligne(id, "")?),
        };
        let nombre = chemins.len();
        let lot = Arc::new(Lot {
            id: id.to_owned(),
            source,
            chemins,
            suivant: AtomicUsize::new(0),
            images: Mutex::new(Images {
                faites: vec![None; nombre],
                restent: nombre,
            }),
            fini: Condvar::new(),
        });
        if nombre > 0 {
            self.vignettes.lots.lock().push(lot.clone());
            self.vignettes.arrivee.notify_all();
        }
        let mut images = lot.images.lock();
        while images.restent > 0 && !self.file.est_fermee() {
            lot.fini.wait_for(&mut images, SOMMEIL);
        }
        Ok(std::mem::take(&mut images.faites))
    }

    pub(crate) fn lire_les_vignettes(&self) {
        while let Some((lot, rang)) = self.vignettes.prendre(|| self.file.est_fermee()) {
            let image = self.une_vignette(&lot, &lot.chemins[rang]);
            lot.poser(rang, image);
        }
    }

    fn une_vignette(&self, lot: &Lot, chemin: &str) -> Option<PathBuf> {
        regles::verifier_chemin(chemin).ok()?;
        match &lot.source {
            Source::Dossier {
                racine,
                inventaire,
                choisies,
            } => {
                let connue = choisies.iter().find(|t| t.chemin == chemin);
                let reel = match inventaire.as_ref().and_then(|i| i.trouver(chemin)) {
                    Some((fichier, _)) => &fichier.reel,
                    None => connue.map_or(chemin, |t| t.reel.as_str()),
                };
                let (image, fichier) = self.du_dossier(&lot.id, racine, chemin, reel)?;
                match image {
                    Some(image) => self.ranger(&image, fichier),
                    None => Some(fichier),
                }
            }
            Source::EnLigne(gma) => {
                let contenu = gma.trouver(chemin)?.contenu();
                let fichier = self.place(&(&lot.id, chemin, contenu));
                if fichier.is_file() {
                    return Some(fichier);
                }
                self.ranger(&Vignette::lire(chemin, Lieu::Gma(gma))?, fichier)
            }
        }
    }

    fn du_dossier(
        &self,
        id: &str,
        racine: &Path,
        chemin: &str,
        reel: &str,
    ) -> Option<(Option<Vignette>, PathBuf)> {
        let source = racine.join(reel);
        let infos = fs::metadata(&source).ok().filter(|i| i.is_file())?;
        let place = self.place(&(id, chemin, infos.len(), infos.modified().ok()));
        if place.is_file() {
            return Some((None, place));
        }
        let source = fichier_reel_dans(racine, reel, chemin).ok()?;
        let image = Vignette::lire(chemin, Lieu::Disque(&source))?;
        Some((Some(image), place))
    }

    fn place(&self, marque: &impl Hash) -> PathBuf {
        let mut empreinte = DefaultHasher::new();
        (VERSION_DU_DESSIN, marque).hash(&mut empreinte);
        let nom = format!("{:016x}.png", empreinte.finish());
        self.dossier_des_vignettes().join(nom)
    }

    fn ranger(&self, image: &Vignette, place: PathBuf) -> Option<PathBuf> {
        let png = image.png()?;
        deposer(&place, |vers| fs::write(vers, png)).ok()?;
        let ecrites = self.vignettes.ecrites.fetch_add(1, Ordering::Relaxed);
        if ecrites.is_multiple_of(IMAGES_ENTRE_DEUX_MENAGES) {
            borner(&self.dossier_des_vignettes(), PLACE_MAX);
        }
        Some(place)
    }

    // ─── Les quatre d'un Content ─────────────────────────────────────────────────────────────────

    pub(crate) fn choisir_les_vignettes(&self) {
        passer_en_dernier();
        let calme = || {
            let lectures = [&self.vignettes.verifications, &self.lectures_en_cours];
            lectures.iter().all(|n| n.load(Ordering::SeqCst) == 0)
        };
        while let Some(id) = self.vignettes.a_faire(|| self.file.est_fermee(), calme) {
            let Ok(fiche) = self.fiche(&id) else {
                continue;
            };
            if self.occupe(&id) {
                std::thread::sleep(SOMMEIL);
                self.vignettes.demander_un_choix(&id);
                continue;
            }
            self.choisir_pour(&fiche);
        }
    }

    fn choisir_pour(&self, fiche: &Fiche) {
        let (racine, textures) = {
            let mut etat = fiche.etat.lock();
            let Some(textures) = etat.a_regarder.take() else {
                return;
            };
            (PathBuf::from(&etat.lien.dossier), textures)
        };
        let mut coupee = false;
        let (choisies, ecartees) = choisir(textures, |texture| {
            coupee |= self.file.est_fermee();
            if coupee {
                return None;
            }
            let source = fichier_reel_dans(&racine, &texture.reel, &texture.chemin).ok()?;
            Vignette::lire(&texture.chemin, Lieu::Disque(&source))
        });
        if coupee {
            return;
        }
        let change = {
            let mut etat = fiche.etat.lock();
            if etat.a_regarder.is_some() || Path::new(&etat.lien.dossier) != racine {
                return;
            }
            etat.garde.vignettes.choisies = choisies;
            etat.garde.vignettes.ecartees = ecartees;
            let chemins = etat.garde.vignettes.chemins();
            let change = etat.content.vignettes != chemins;
            etat.content.vignettes = chemins;
            change
        };
        if change {
            self.montrer(fiche);
        } else if let Err(e) = fiche.enregistrer() {
            self.journal.erreur(format!("{}: {e}", fiche.id));
        }
    }
}

fn passer_en_dernier() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
        };
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(id: &str, nombre: usize) -> Arc<Lot> {
        Arc::new(Lot {
            id: id.to_owned(),
            source: Source::Dossier {
                racine: PathBuf::new(),
                inventaire: None,
                choisies: Vec::new(),
            },
            chemins: vec![String::new(); nombre],
            suivant: AtomicUsize::new(0),
            images: Mutex::new(Images {
                faites: vec![None; nombre],
                restent: nombre,
            }),
            fini: Condvar::new(),
        })
    }

    #[test]
    fn la_derniere_demande_d_abord() {
        let vignettes = Vignettes::default();
        let suivante = || {
            let (lot, rang) = vignettes.prendre(|| false).unwrap();
            format!("{}{rang}", lot.id)
        };
        vignettes.lots.lock().push(lot("a", 3));
        assert_eq!(suivante(), "a0");
        vignettes.lots.lock().push(lot("b", 2));
        let ordre: Vec<String> = (0..4).map(|_| suivante()).collect();
        assert_eq!(ordre, ["b0", "b1", "a1", "a2"]);
        assert!(vignettes.prendre(|| true).is_none());
    }

    #[test]
    fn le_choix_attend_le_calme() {
        let vignettes = Vignettes::default();
        for id in ["1", "2", "1"] {
            vignettes.demander_un_choix(id);
        }
        let essais = AtomicUsize::new(0);
        let calme = || essais.fetch_add(1, Ordering::SeqCst) > 0;
        assert_eq!(vignettes.a_faire(|| false, calme).as_deref(), Some("1"));
        assert_eq!(essais.load(Ordering::SeqCst), 2);
        assert_eq!(vignettes.a_faire(|| false, || true).as_deref(), Some("2"));
        assert!(vignettes.choix.lock().is_empty(), "une seule fois chacun");
    }
}
