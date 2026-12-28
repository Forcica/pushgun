use crate::erreurs::{self, arret_de_steam, Arret};
use crate::fiche::{EnLigneConnu, Etabli, Fiche, GmaConnu, Lu, ATTENTE_DU_DOSSIER};
use crate::file::{Cle, Frein};
use crate::liens::contient;
use crate::publier::maintenant;
use crate::Moteur;
use coeur::comparer::AVANCE_PERMISE;
use coeur::etat::Base;
use coeur::gma::Gma;
use coeur::types::{Id, Phase, Sens};
use coeur::{Resultat, Suivi};
use parking_lot::{Mutex, MutexGuard};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::{Atelier, Details, Droit, ErreurSteam, Etape, Nature};

const EN_MEME_TEMPS: usize = 3;

const ENTRE_DEUX_RELEVES: Duration = Duration::from_mins(10);

// ─── Vérifier ────────────────────────────────────────────────────────────────────────────────────

struct Lecture {
    fiche: Arc<Fiche>,
    lu: Resultat<Lu>,
    tour: u64,
}

impl Moteur {
    pub fn verifier(self: &Arc<Self>, ids: Option<Vec<Id>>) -> Resultat<()> {
        self.attendre_depart();
        let _en_cours = self.vignettes.laisser_verifier();
        let tout = ids.is_none();
        let fiches = match ids {
            Some(ids) => ids
                .iter()
                .map(|id| self.fiche(id))
                .collect::<Resultat<Vec<_>>>()?,
            None => self.toutes(),
        };
        let (absent, fiches) = self.sans_les_absents(fiches);
        let suivante = AtomicUsize::new(0);
        let en_attente: Mutex<Option<Vec<Lecture>>> = Mutex::new(Some(Vec::new()));
        let resultat = std::thread::scope(|s| {
            for _ in 0..EN_MEME_TEMPS.min(fiches.len()) {
                s.spawn(|| {
                    while let Some(fiche) = fiches.get(suivante.fetch_add(1, Ordering::Relaxed)) {
                        let Some(lecture) = self.lire_si_libre(fiche) else {
                            continue;
                        };
                        let mut place = en_attente.lock();
                        if let Some(liste) = place.as_mut() {
                            liste.push(lecture);
                        } else {
                            drop(place);
                            self.conclure_lecture(lecture);
                        }
                    }
                });
            }
            let resultat = self.demander_a_steam(&fiches);
            let lues = en_attente.lock().take().unwrap_or_default();
            for lecture in lues {
                self.conclure_lecture(lecture);
            }
            resultat
        });
        if tout {
            if self.atelier.etat().connecte && resultat.is_ok() {
                let _ = self.retrouver_creations();
                self.relire_distants();
            }
            self.laisser_dormir();
        }
        self.chercher_images(&fiches.iter().map(|f| f.item).collect::<Vec<_>>());
        if let Some(absent) = absent {
            return Err(erreurs::racine_absente(&absent));
        }
        resultat.map_err(|e| {
            self.journal.erreur(format!("check: {e}"));
            erreurs::de_steam(&e, "")
        })
    }

    fn sans_les_absents(&self, fiches: Vec<Arc<Fiche>>) -> (Option<String>, Vec<Arc<Fiche>>) {
        let mut absents = self.reglages.lock().dossiers.clone();
        absents.retain(|d| !Path::new(d).is_dir());
        let mut absent = None;
        let mut la = Vec::with_capacity(fiches.len());
        for fiche in fiches {
            let dossier = fiche.dossier();
            let parent = dossier.parent();
            match absents
                .iter()
                .find(|a| parent.is_some_and(|p| contient(Path::new(a), p)))
            {
                Some(a) => {
                    absent = absent.or_else(|| Some(a.clone()));
                    self.redire(&fiche);
                }
                None => la.push(fiche),
            }
        }
        (absent, la)
    }

    fn lire_si_libre(&self, fiche: &Arc<Fiche>) -> Option<Lecture> {
        let Some(mut etabli) = self.prendre(fiche) else {
            self.redire(fiche);
            return None;
        };
        let lu = fiche.lire(
            &mut etabli,
            self.pour_reprendre(),
            &self.lectures,
            Suivi::muet(),
        );
        Some(Lecture {
            fiche: fiche.clone(),
            lu,
            tour: etabli.tour,
        })
    }

    fn prendre<'a>(&self, fiche: &'a Fiche) -> Option<MutexGuard<'a, Etabli>> {
        if let Some(etabli) = fiche.travail.try_lock() {
            return Some(etabli);
        }
        if self.occupe(&fiche.id) || self.file.redemander(&fiche.id, Sens::Comparer) {
            return None;
        }
        fiche.travail.try_lock_for(ATTENTE_DU_DOSSIER)
    }

    fn conclure_lecture(&self, lecture: Lecture) {
        let Lecture { fiche, lu, tour } = lecture;
        let Some(mut etabli) = self.prendre(&fiche) else {
            self.redire(&fiche);
            return;
        };
        let survole = matches!(lu, Ok(Lu::Survole(_)));
        let connue = || fiche.etat.lock().liste_en_ligne().is_some();
        if etabli.tour != tour || (survole && connue()) {
            self.actualiser(&fiche, &mut etabli, Suivi::muet());
            return;
        }
        self.conclure(&fiche, lu);
    }

    // ─── La page en ligne ────────────────────────────────────────────────────────────────────────

    pub(crate) fn demander_a_steam(&self, fiches: &[Arc<Fiche>]) -> Result<(), ErreurSteam> {
        if fiches.is_empty() {
            return Ok(());
        }
        if !self.atelier.etat().connecte {
            let motif = self.atelier.derniere_erreur();
            return Err(motif.unwrap_or_else(|| ErreurSteam::nouvelle(steam::Code::SteamFerme)));
        }
        self.identite();
        let demande = self.nouvelle_demande();
        let ids: Vec<steam::Id> = fiches.iter().map(|f| f.item).collect();
        let pages = self
            .atelier
            .details(&ids)
            .or_else(|_| self.atelier.details(&ids))?;
        self.relever_horloge();
        let utiles = || {
            let pages = fiches.iter().zip(&pages);
            pages.filter(|(fiche, _)| fiche.retenir_page(demande))
        };
        for (fiche, details) in utiles() {
            self.noter_en_ligne(fiche, details);
        }
        for (fiche, details) in utiles() {
            self.noter_presence(fiche, details)?;
            self.revoir_refus(fiche);
        }
        Ok(())
    }

    fn relever_horloge(&self) {
        let mut relevee = self.horloge.lock();
        if relevee.is_some_and(|(quand, _)| quand.elapsed() < ENTRE_DEUX_RELEVES) {
            return;
        }
        if let Some(steam) = self.atelier.heure() {
            let sure = maintenant().abs_diff(steam) <= AVANCE_PERMISE;
            if !sure {
                self.journal.note("the clock of this PC and Steam disagree");
            }
            *relevee = Some((Instant::now(), sure));
        }
    }

    pub(crate) fn nouvelle_demande(&self) -> u64 {
        self.demandes_de_page.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn revoir_refus(&self, fiche: &Fiche) {
        let Some(compte) = self.atelier.etat().steam_id.map(|id| id.to_string()) else {
            return;
        };
        let Some(avant) = fiche.etat.lock().garde.refus.get(&compte).cloned() else {
            return;
        };
        let droit = self.atelier.droit(fiche.item).ok();
        let permis = matches!(droit, Some(Droit::Proprietaire | Droit::Contributeur));
        if permis && droit != avant {
            fiche.etat.lock().garde.refus.remove(&compte);
        }
    }

    pub(crate) fn noter_en_ligne(&self, fiche: &Fiche, details: &Details) -> bool {
        self.images.noter(details);
        {
            let mut etat = fiche.etat.lock();
            if etat.suspens.as_ref().is_some_and(|s| s.en_retard(details)) {
                return false;
            }
            if details.trouve && details.nature != Nature::Introuvable {
                etat.garde.en_ligne = Some(EnLigneConnu::de(details));
            } else if let Some(connu) = etat.garde.en_ligne.as_mut() {
                connu.introuvable = true;
            } else {
                etat.garde.en_ligne = Some(EnLigneConnu::de(details));
            }
        }
        self.regler_suspens(fiche, details)
    }

    pub(crate) fn noter_presence(
        &self,
        fiche: &Fiche,
        details: &Details,
    ) -> Result<(), ErreurSteam> {
        if !details.trouve {
            return Ok(());
        }
        let presence = self.atelier.presence(details)?;
        let trouve = presence
            .chemin
            .filter(|c| c.extension().is_some_and(|e| e.eq_ignore_ascii_case("gma")))
            .and_then(|c| GmaConnu::nouveau(c, details.maj_le, EnLigneConnu::de(details).marque()));
        let a_lire = {
            let mut etat = fiche.etat.lock();
            if trouve.is_some() {
                etat.garde.gma = trouve;
            } else if etat.gma().is_none() {
                let ancien = etat.garde.gma.take().filter(GmaConnu::est_intact);
                etat.garde.ancien_gma = ancien.or(etat.garde.ancien_gma.take());
            }
            let utile = etat.base.is_some() && etat.liste_en_ligne().is_none();
            etat.garde.gma.clone().filter(|_| utile)
        };
        if let Some(gma) = a_lire {
            match Gma::ouvrir(&gma.chemin) {
                Ok(lu) if gma.est_intact() => noter_liste(fiche, &lu, &gma),
                Ok(_) => fiche.etat.lock().garde.gma = None,
                Err(e) => {
                    self.journal
                        .erreur(format!("{}: {e}", gma.chemin.display()));
                    fiche.etat.lock().garde.gma = None;
                }
            }
        }
        Ok(())
    }

    pub(crate) fn relire_page(
        &self,
        cle: Cle,
        frein: &Frein,
        fiche: &Fiche,
    ) -> Result<bool, Arret> {
        let nom = fiche.nom();
        let demande = self.nouvelle_demande();
        let mut suivi = |etape: Etape| self.suivre_lecture(cle, &etape);
        let details = self
            .politique
            .executer(&self.atelier, &frein.steam, &mut suivi, |_| {
                self.atelier.details(&[fiche.item])
            })
            .map_err(|e| arret_de_steam(&e, &nom))?;
        self.relever_horloge();
        let Some(details) = details.into_iter().next() else {
            return Err(erreurs::inconnu().into());
        };
        if !fiche.retenir_page(demande) {
            return Ok(false);
        }
        let arrive = self.noter_en_ligne(fiche, &details);
        if !details.trouve {
            let absente = ErreurSteam::nouvelle(steam::Code::SteamIntrouvable);
            return Err(arret_de_steam(&absente, &nom));
        }
        self.noter_presence(fiche, &details)
            .map_err(|e| arret_de_steam(&e, &nom))?;
        Ok(arrive)
    }

    pub(crate) fn suivre_lecture(&self, cle: Cle, etape: &Etape) {
        self.file.changer(cle, |t| match etape {
            Etape::Avancement(a) => {
                t.phase = Phase::Telechargement;
                t.fait = a.fait;
                t.total = a.total;
            }
            Etape::Attente { essai, .. } => {
                t.essai = *essai;
                t.fait = 0;
                t.total = 0;
            }
            Etape::EnPause(_) => {
                t.phase = Phase::Attente;
                t.fait = 0;
                t.total = 0;
            }
            Etape::Verification => t.phase = Phase::Verification,
        });
    }
}

pub(crate) fn noter_liste(fiche: &Fiche, gma: &Gma, connu: &GmaConnu) {
    let mut etat = fiche.etat.lock();
    let est_la_base = |b: &Arc<Base>| b.est_la_version(connu.maj_le, connu.marque.as_ref());
    if etat.base.as_ref().is_some_and(est_la_base) {
        return;
    }
    let vue = Base::nouvelle(0, connu.maj_le, gma.fichiers().to_vec()).avec_date(gma.date);
    etat.vue = Some(Arc::new(vue.avec_marque(connu.marque.clone())));
}
