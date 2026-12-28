use crate::erreurs::{de_steam, envoi_coupe, suivi_en_retard};
use crate::fiche::Fiche;
use crate::publier::{maintenant, Suspens};
use crate::reglages::Lien;
use crate::{dossier_de, Moteur};
use coeur::recuperer::Reprise;
use coeur::types::{Phase, RepriseFaite, Sens};
use coeur::Resultat;
use std::fs;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Duration;
use steam::separe::{CompteRendu, Demandee, Suite};
use steam::{Atelier, Confirmation, ErreurSteam, Publication};

const ENVOI_LE_PLUS_LONG: Duration = Duration::from_mins(90);

impl Moteur {
    pub(crate) fn partir(self: &Arc<Self>) {
        let mut reprises = Vec::new();
        for fiche in self.toutes() {
            let _etabli = fiche.travail.lock();
            match fiche.reprendre(self.pour_reprendre()) {
                Ok(Reprise::Rien) => {}
                Ok(reprise) => {
                    self.journal
                        .note(format!("{}: download resumed, {reprise:?}", fiche.nom()));
                    reprises.push(RepriseFaite {
                        id: fiche.id.clone(),
                        terminee: reprise == Reprise::Terminee,
                    });
                }
                Err(e) if e.est("dossier_absent") => {}
                Err(e) => self.journal.erreur(format!("{}: {e}", fiche.nom())),
            }
        }
        self.reprendre_envois();
        *self.depart.reprises.lock() = Some(reprises);
        self.depart.signal.notify_all();

        self.vider_apercus();
        if self.lecture {
            return;
        }
        let jours = self.reglages.lock().jours_sauvegarde;
        match self.sauvegardes.purger(jours) {
            Ok(0) => {}
            Ok(n) => self.journal.note(format!("{n} old backups deleted")),
            Err(e) => self.journal.erreur(format!("backups: {e}")),
        }
    }

    fn reprendre_envois(self: &Arc<Self>) {
        let mut rendus = self.atelier.comptes_rendus();
        let Ok(dossiers) = fs::read_dir(self.dossier_des_envois()) else {
            return;
        };
        for travail in dossiers.filter_map(|d| Some(d.ok()?.path())) {
            let Some(suspens) = Suspens::lire(&travail) else {
                self.effacer_travail(&travail);
                continue;
            };
            let suspens = Suspens {
                travail: travail.clone(),
                ..suspens
            };
            let rang = rendus.iter().position(|r| concerne(r, &travail));
            match rang.map(|rang| rendus.swap_remove(rang)) {
                Some(rendu) => self.suivre_rendu(suspens, rendu),
                None => self.mettre_en_suspens(suspens),
            }
        }
        for rendu in rendus {
            self.journal.erreur("upload report without a folder");
            if rendu.suite != Suite::EnCours {
                rendu.effacer();
            }
        }
    }

    fn suivre_rendu(self: &Arc<Self>, suspens: Suspens, rendu: CompteRendu) {
        let suspens = suspens.avec_page(rendu.item);
        self.journal.note(format!(
            "upload found again, content pack {:?}, version {}",
            suspens.id, suspens.version
        ));
        if rendu.suite != Suite::EnCours {
            let suite = rendu.suite.clone();
            rendu.effacer();
            return self.finir_rendu(None, suspens, suite);
        }
        let suivie = suspens.id.clone().filter(|_| suspens.creation.is_none());
        let cle = suivie.and_then(|id| {
            let demande = (id, Sens::Publier, Some(suspens.version));
            self.file.ajouter(vec![demande], None, true).pop()
        });
        if let Some(cle) = cle {
            self.file.changer(cle, |t| {
                t.phase = Phase::Steam;
                t.annulable = false;
            });
        }
        let (pris, attend) = mpsc::channel();
        self.lancer("envoi-retrouve", move |m| {
            let _seul = m.envoi.lock();
            let _ = pris.send(());
            let debut = std::time::Instant::now();
            let suite = loop {
                std::thread::sleep(Duration::from_millis(500));
                let vu = m
                    .atelier
                    .comptes_rendus()
                    .into_iter()
                    .find(|r| concerne(r, &suspens.travail));
                match vu {
                    Some(r)
                        if r.suite == Suite::EnCours && debut.elapsed() < ENVOI_LE_PLUS_LONG => {}
                    Some(r) => {
                        let suite = r.suite.clone();
                        r.effacer();
                        break suite;
                    }
                    None => break Suite::Perdu,
                }
                if m.file.est_fermee() {
                    return;
                }
            };
            m.finir_rendu(cle, suspens, suite);
        });
        let _ = attend.recv_timeout(Duration::from_secs(1));
    }

    fn finir_rendu(self: &Arc<Self>, cle: Option<u64>, suspens: Suspens, suite: Suite) {
        let resultat = match suite {
            Suite::Fini(resultat) => *resultat,
            Suite::Perdu | Suite::EnCours => {
                return self.finir_perdu(cle, suspens);
            }
        };
        let publication = match resultat {
            Ok(publication) => publication,
            Err(e) if e.incertain => {
                return self.finir_perdu(cle, suspens.avec_page(e.item_vide));
            }
            Err(e) => return self.finir_rate(cle, &suspens, &e),
        };
        let fini = self.adopter_rendu(&suspens, &publication);
        match (fini, cle) {
            (Ok(()), Some(cle)) => self.finir(cle, Phase::Fini, None, None),
            (Ok(()), None) => {}
            (Err(e), Some(cle)) => {
                let nom = suspens.nom();
                self.finir(cle, Phase::Fini, Some(suivi_en_retard(&nom, &e)), None);
            }
            (Err(e), None) => self.journal.erreur(format!("upload found again: {e}")),
        }
    }

    fn adopter_rendu(&self, suspens: &Suspens, publication: &Publication) -> Resultat<()> {
        let fiche = self.fiche_du_suspens(suspens, publication.id)?;
        match (publication.confirmation, publication.maj_le) {
            (Confirmation::Confirmee, Some(maj_le)) => self.retenir(&fiche, suspens, maj_le),
            (Confirmation::NonVisible, _) => {
                fiche.etat.lock().suspens = Some(suspens.clone().recu(publication));
                Ok(())
            }
            _ => {
                self.effacer_travail(&suspens.travail);
                Ok(())
            }
        }
    }

    pub(crate) fn fiche_du_suspens(
        &self,
        suspens: &Suspens,
        item: steam::Id,
    ) -> Resultat<Arc<Fiche>> {
        let id = item.to_string();
        if let Ok(fiche) = self.fiche(&id) {
            return Ok(fiche);
        }
        let lien = Lien {
            id: id.clone(),
            dossier: suspens.dossier.display().to_string(),
            titre: suspens.titre.clone(),
        };
        let dossier = dossier_de(&self.donnees, &id);
        let fiche = Arc::new(Fiche::ouvrir(dossier, item, lien.clone(), true)?);
        self.fiches.write().insert(id, fiche.clone());
        self.enregistrer_lien(lien)?;
        self.oublier_page(item);
        Ok(fiche)
    }

    fn finir_perdu(self: &Arc<Self>, cle: Option<u64>, suspens: Suspens) {
        if let Some(cle) = cle {
            let nom = suspens.nom();
            self.finir(cle, Phase::Echec, Some(envoi_coupe(&nom)), None);
        }
        self.mettre_en_suspens(suspens);
    }

    fn finir_rate(self: &Arc<Self>, cle: Option<u64>, suspens: &Suspens, e: &ErreurSteam) {
        self.effacer_travail(&suspens.travail);
        let nom = suspens.nom();
        let erreur = de_steam(e, &nom);
        if suspens.creation.is_some() {
            if let Some(page) = e.item_vide {
                self.garder_page(page, &suspens.dossier);
            }
            return self
                .journal
                .erreur(format!("interrupted creation: {erreur}"));
        }
        let cle = cle.or_else(|| {
            let demande = (suspens.id.clone()?, Sens::Publier, Some(suspens.version));
            self.file.ajouter(vec![demande], None, false).pop()
        });
        if let Some(cle) = cle {
            self.finir(cle, Phase::Echec, Some(erreur), None);
        }
    }

    fn mettre_en_suspens(self: &Arc<Self>, suspens: Suspens) {
        let suspens = Suspens {
            en_doute_depuis: maintenant(),
            ..suspens
        };
        if suspens.creation.is_some() {
            self.creations_coupees.lock().push(suspens);
            self.lancer("creation-coupee", |m| {
                if m.atelier.etat().connecte {
                    let _ = m.retrouver_creations();
                }
            });
            return;
        }
        match suspens.id.as_deref().and_then(|id| self.fiche(id).ok()) {
            Some(fiche) => fiche.etat.lock().suspens = Some(suspens),
            None => self.effacer_travail(&suspens.travail),
        }
    }
}

fn concerne(rendu: &CompteRendu, travail: &Path) -> bool {
    let dossier = match &rendu.demandee {
        Demandee::Publication(envoi) => &envoi.dossier,
        Demandee::Creation(creation) => &creation.dossier,
    };
    let sien = dossier.parent().and_then(Path::file_name);
    sien.is_some() && sien == travail.file_name()
}
