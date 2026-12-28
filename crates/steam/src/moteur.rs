mod envoi;
mod fil;
mod page;
mod telechargement;

use crate::fichiers::fichier_installe;
use crate::pilote::*;
use crate::types::PAR_PAGE;
use crate::{
    Annulation, Atelier, Avancement, Cas, Code, Creation, Delais, Details, Envoi, ErreurSteam,
    EtatSteam, Id, Modification, Nature, Pendant, Presence, Publication, Raison, Resultat,
    Telechargement,
};
use crossbeam_channel::{bounded, unbounded, Receiver, Sender};
use fil::Fil;
use parking_lot::{Mutex, RwLock};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PAGES_MAX: u32 = 400;

const ARRET: Duration = Duration::from_secs(3);

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

type Ordre = Box<dyn FnOnce(&mut Fil) + Send>;
type Attente<T> = Receiver<Resultat<T>>;

struct Partage {
    etat: RwLock<EtatSteam>,
    erreur: Mutex<Option<ErreurSteam>>,
    tours: AtomicU64,
    envois_interdits: AtomicBool,
    lecture: AtomicBool,
}

impl Partage {
    fn motif(&self) -> ErreurSteam {
        self.erreur
            .lock()
            .clone()
            .unwrap_or_else(ErreurSteam::steam_ferme)
    }

    fn verifier_permis(&self) -> Resultat<()> {
        if self.lecture.load(Ordering::SeqCst) {
            return Err(ErreurSteam::nouvelle(Code::ModeLecture));
        }
        if self.envois_interdits.load(Ordering::SeqCst) {
            return Err(ErreurSteam::annulee());
        }
        Ok(())
    }

    fn absent(&self, erreur: ErreurSteam) {
        let raison = Raison::de(erreur.code).unwrap_or(Raison::HorsLigne);
        *self.etat.write() = EtatSteam::absent(raison);
        *self.erreur.lock() = Some(erreur);
    }
}

pub(crate) trait Service: Atelier {
    fn moteur(&self) -> &Moteur;
}

pub(crate) struct Moteur {
    ordres: Option<Sender<Ordre>>,
    fini: Receiver<()>,
    partage: Arc<Partage>,
    delais: Delais,
    envoi: Mutex<()>,
    travail: PathBuf,
}

// ─── Moteur ──────────────────────────────────────────────────────────────────────────────────────

fn silence() -> ErreurSteam {
    ErreurSteam::nouvelle(Code::SteamDelai)
}

impl Moteur {
    pub fn demarrer(pilote: Box<dyn Pilote>, delais: Delais, travail: PathBuf) -> Self {
        let (ordres, recus) = unbounded::<Ordre>();
        let (fin, fini) = bounded(1);
        let partage = Arc::new(Partage {
            etat: RwLock::new(EtatSteam::absent(Raison::Ferme)),
            erreur: Mutex::new(Some(ErreurSteam::steam_ferme())),
            tours: AtomicU64::new(0),
            envois_interdits: AtomicBool::new(false),
            lecture: AtomicBool::new(false),
        });
        let maintenant = Instant::now();
        let fil = Fil {
            pilote,
            partage: partage.clone(),
            delais: delais.clone(),
            ouvert: false,
            reponses: HashMap::new(),
            telechargements: HashMap::new(),
            dernier_envoi: None,
            noms: HashMap::new(),
            silences: 0,
            prochain_essai: maintenant,
            prochain_controle: maintenant,
        };
        let lance = std::thread::Builder::new()
            .name("steam".into())
            .spawn(move || {
                fil.tourner(recus);
                let _ = fin.send(());
            });
        if let Err(e) = lance {
            *partage.erreur.lock() = Some(ErreurSteam::inattendue(format!(
                "the Steam thread did not start: {e}"
            )));
        }
        Moteur {
            ordres: Some(ordres),
            fini,
            partage,
            delais,
            envoi: Mutex::new(()),
            travail,
        }
    }

    pub fn tours(&self) -> u64 {
        self.partage.tours.load(Ordering::Relaxed)
    }

    pub fn interdire_envois(&self) {
        self.partage.envois_interdits.store(true, Ordering::SeqCst);
    }

    pub fn passer_en_lecture(&self) {
        self.partage.lecture.store(true, Ordering::SeqCst);
    }

    pub fn nommer(&self, items: Vec<Details>) -> Vec<Details> {
        let secours = items.clone();
        self.executer(move |fil| {
            let mut items = items;
            fil.nommer(&mut items);
            Ok(items)
        })
        .unwrap_or(secours)
    }

    pub fn deconnecter(&self) {
        let _ = self.executer(|fil| {
            fil.perdre();
            Ok(())
        });
    }

    fn executer<R, F>(&self, f: F) -> Resultat<R>
    where
        R: Send + 'static,
        F: FnOnce(&mut Fil) -> Resultat<R> + Send + 'static,
    {
        const LIBRE: u8 = 0;
        const PRIS: u8 = 1;
        const ABANDONNE: u8 = 2;
        let jeton = Arc::new(AtomicU8::new(LIBRE));
        let (reponse, attend) = bounded(1);
        let pris = jeton.clone();
        let ordre: Ordre = Box::new(move |fil| {
            if pris
                .compare_exchange(LIBRE, PRIS, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }
            let resultat = if fil.ouvert {
                f(fil)
            } else {
                Err(fil.partage.motif())
            };
            let _ = reponse.send(resultat);
        });
        let envoye = self.ordres.as_ref().is_some_and(|o| o.send(ordre).is_ok());
        if !envoye {
            return Err(self.partage.motif());
        }
        attend.recv_timeout(self.delais.ordre).unwrap_or_else(|_| {
            let jamais = jeton
                .compare_exchange(LIBRE, ABANDONNE, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok();
            Err(silence().incertaine(!jamais))
        })
    }

    fn verifier_en_ligne(&self) -> Resultat<()> {
        if self.partage.etat.read().connecte {
            Ok(())
        } else {
            Err(self.partage.motif())
        }
    }

    fn lancer(&self, demande: Demande) -> Resultat<(Appel, Attente<Reponse>)> {
        let (envoi, attend) = bounded(1);
        let appel = self.executer(move |fil| {
            if demande.ecrit() {
                fil.partage.verifier_permis()?;
            }
            let appel = fil.pilote.demander(&demande)?;
            fil.reponses.insert(appel, envoi);
            Ok(appel)
        })?;
        Ok((appel, attend))
    }

    fn demander(&self, demande: Demande) -> Resultat<Reponse> {
        self.verifier_en_ligne()?;
        let (appel, attend) = self.lancer(demande)?;
        match attend.recv_timeout(self.delais.requete) {
            Ok(Err(e)) if e.code == Code::SteamFerme => Err(e.incertaine(true)),
            Ok(reponse) => reponse,
            Err(_) => {
                let _ = self.executer(move |fil| {
                    fil.reponses.remove(&appel);
                    fil.silences += 1;
                    Ok(())
                });
                Err(silence().incertaine(true))
            }
        }
    }

    fn page(&self, demande: Demande) -> Resultat<Page> {
        for _ in 0..2 {
            match self
                .demander(demande.clone())
                .map_err(|e| e.incertaine(false))?
            {
                Reponse::Page(page) if !page.en_cache => return Ok(page),
                Reponse::Page(_) => {}
                autre => {
                    return Err(ErreurSteam::inattendue(format!(
                        "unexpected Steam answer: {autre:?}"
                    )))
                }
            }
        }
        Err(ErreurSteam::nouvelle(Code::SteamIndisponible)
            .avec_technique("Steam answered with cached data instead of reading the page again"))
    }

    fn par_lots(&self, ids: &[Id], demande: fn(Vec<Id>) -> Demande) -> Resultat<Vec<Details>> {
        let mut vus = HashSet::new();
        let uniques: Vec<Id> = ids.iter().copied().filter(|id| vus.insert(*id)).collect();
        let mut trouves: HashMap<Id, Details> = HashMap::new();
        for lot in uniques.chunks(PAR_PAGE) {
            let page = self.page(demande(lot.to_vec()))?;
            trouves.extend(page.items.into_iter().map(|d| (d.id, d)));
        }
        Ok(ids
            .iter()
            .map(|id| {
                trouves
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| Details::introuvable(*id))
            })
            .collect())
    }

    fn verifier_item(item: &Details) -> Resultat<()> {
        if item.nature != Nature::Content {
            return Err(ErreurSteam::nouvelle(Code::LienInvalide));
        }
        if item.banni {
            return Err(ErreurSteam::nouvelle(Code::SteamAcces).cas(Cas::Bannie));
        }
        Ok(())
    }
}

// ─── Atelier ─────────────────────────────────────────────────────────────────────────────────────

impl Atelier for Moteur {
    fn etat(&self) -> EtatSteam {
        self.partage.etat.read().clone()
    }

    fn derniere_erreur(&self) -> Option<ErreurSteam> {
        if self.partage.etat.read().connecte {
            return None;
        }
        self.partage.erreur.lock().clone()
    }

    fn heure(&self) -> Option<u64> {
        self.executer(|fil| Ok(fil.pilote.heure())).ok().flatten()
    }

    fn details(&self, ids: &[Id]) -> Resultat<Vec<Details>> {
        self.par_lots(ids, Demande::Details)
    }

    fn avec_enfants(&self, ids: &[Id]) -> Resultat<Vec<Details>> {
        self.par_lots(ids, Demande::AvecEnfants)
    }

    fn mes_items(&self) -> Resultat<Vec<Details>> {
        let mut vus = HashSet::new();
        let mut items = Vec::new();
        let mut recus = 0;
        for numero in 1..=PAGES_MAX {
            let page = self.page(Demande::MesItems { page: numero })?;
            recus += page.recus;
            items.extend(page.items.into_iter().filter(|d| vus.insert(d.id)));
            if page.recus == 0 || recus >= page.total {
                break;
            }
        }
        Ok(items)
    }

    fn presence(&self, en_ligne: &Details) -> Resultat<Presence> {
        let installe = self.installe(en_ligne.id, en_ligne.maj_le)?;
        let chemin = installe.and_then(|(chemin, _)| fichier_installe(&chemin));
        let present = chemin.is_some();
        let a_telecharger = if present { 0 } else { en_ligne.taille };
        Ok(Presence {
            id: en_ligne.id,
            present,
            chemin,
            a_telecharger,
        })
    }

    fn telecharger(
        &self,
        id: Id,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<Telechargement> {
        self.telecharger_item(id, suivi, annulation)
            .map_err(|e| e.pendant(Pendant::Telechargement))
    }

    fn publier(&self, envoi: &Envoi, suivi: &mut dyn FnMut(Avancement)) -> Resultat<Publication> {
        self.publier_item(envoi, suivi)
            .map_err(|e| e.pendant(Pendant::Envoi))
    }

    fn modifier(&self, modification: &Modification) -> Resultat<Details> {
        self.modifier_page(modification)
            .map_err(|e| e.pendant(Pendant::Fiche))
    }

    fn creer(
        &self,
        creation: &Creation,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication> {
        self.creer_item(creation, suivi)
            .map_err(|e| e.pendant(Pendant::Creation))
    }
}

impl Drop for Moteur {
    fn drop(&mut self) {
        self.ordres = None;
        let _ = self.fini.recv_timeout(ARRET);
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simule::Reglages;
    use crate::{AtelierSimule, Visibilite};

    #[test]
    fn en_lecture_le_fil_de_steam_refuse_aussi() {
        let d = tempfile::tempdir().unwrap();
        let monde = d.path().join("w");
        let a = AtelierSimule::ouvrir(&monde, 7, Reglages::default(), Delais::courts()).unwrap();
        a.ajouter_item(5, "Lampes", 7, &[]).unwrap();
        assert!(a.attendre_connexion(Duration::from_secs(5), &Annulation::nouvelle()));
        let m = a.moteur();
        m.passer_en_lecture();
        let refus = |e: ErreurSteam| assert_eq!((e.code, e.incertain), (Code::ModeLecture, false));
        refus(m.demander(Demande::CreerItem).unwrap_err());
        refus(m.creer_page().unwrap_err());
        let titre = Modification {
            id: 5,
            titre: Some("x".into()),
            ..Modification::default()
        };
        refus(m.modifier(&titre).unwrap_err());
        let colis = Colis {
            id: 5,
            contenu: None,
            fiche: Some(Fiche {
                titre: Some("x".into()),
                etiquettes: None,
                visibilite: Some(Visibilite::Public),
                image: None,
            }),
        };
        let vide = Details::introuvable(5);
        refus(m.envoyer(colis, &vide, &mut |_| {}).err().unwrap());
        assert_eq!(a.numeros(), [5]);
        assert!(a.item(5).unwrap().versions.is_empty());
        assert!(a.detail(5).is_ok(), "lire reste permis");
    }
}
