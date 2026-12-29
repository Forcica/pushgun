use super::{silence, Attente, Moteur};
use crate::fichiers::{encore_lisible, preparer, preparer_fiche};
use crate::pilote::*;
use crate::{
    Annulation, Atelier, Avancement, Cas, Code, Confirmation, Creation, Details, Envoi,
    ErreurSteam, Id, PhaseSteam, Publication, Resultat,
};
use crossbeam_channel::{bounded, RecvTimeoutError};
use std::path::Path;
use std::time::Instant;

pub(super) struct Envoye {
    accord: bool,
    le: Option<u64>,
    recouverte: Option<Details>,
}

impl Moteur {
    // ─── Demandes ────────────────────────────────────────────────────────────────────────────────

    pub(super) fn publier_item(
        &self,
        envoi: &Envoi,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication> {
        self.partage.verifier_permis()?;
        let prepare = preparer(&envoi.dossier, &envoi.note, &envoi.metadonnees)?;
        let _un_seul = self.un_seul_envoi()?;
        suivi(Avancement {
            phase: PhaseSteam::Preparation,
            fait: 0,
            total: prepare.taille,
        });
        let avant = self.detail(envoi.id)?;
        Self::verifier_item(&avant)?;
        if !envoi.part_de(&avant) {
            return Err(crate::reprises::plus_recent(avant));
        }
        let colis = Colis {
            id: envoi.id,
            contenu: Some(Contenu {
                dossier: prepare.dossier.clone(),
                note: prepare.note,
                metadonnees: envoi.metadonnees.clone(),
            }),
            fiche: None,
        };
        let resultat = self
            .envoyer(colis, &avant, suivi)
            .map_err(|e| self.preciser(e, envoi.id, &prepare.dossier))?;
        Ok(self.conclure(envoi.id, &envoi.metadonnees, &avant, resultat, suivi))
    }

    pub(super) fn creer_item(
        &self,
        creation: &Creation,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication> {
        self.partage.verifier_permis()?;
        let prepare = preparer(&creation.dossier, &creation.note, &creation.metadonnees)?;
        let fiche = preparer_fiche(creation)?;
        let _un_seul = self.un_seul_envoi()?;
        suivi(Avancement {
            phase: PhaseSteam::Preparation,
            fait: 0,
            total: prepare.taille,
        });
        let garde = self.item_garde(creation.item)?;
        let (id, accord_creation) = match garde {
            Some(d) if d.est_vide() => (d.id, false),
            Some(d) if d.est_la_notre(&creation.metadonnees, 0) => {
                return Ok(Publication::retrouvee(d, 1));
            }
            _ => self.creer_page()?,
        };
        suivi(Avancement {
            phase: PhaseSteam::Cree,
            fait: id,
            total: 0,
        });
        let colis = Colis {
            id,
            contenu: Some(Contenu {
                dossier: prepare.dossier.clone(),
                note: prepare.note,
                metadonnees: creation.metadonnees.clone(),
            }),
            fiche: Some(fiche),
        };
        let vide = Details::introuvable(id);
        match self.envoyer(colis, &vide, suivi) {
            Ok(envoye) => {
                let envoye = Envoye {
                    accord: envoye.accord || accord_creation,
                    recouverte: None,
                    ..envoye
                };
                Ok(self.conclure(id, &creation.metadonnees, &vide, envoye, suivi))
            }
            Err(e) => {
                let erreur = self.preciser(e, id, &prepare.dossier);
                self.garder_vide(id, &creation.metadonnees, erreur)
            }
        }
    }

    pub(super) fn creer_page(&self) -> Resultat<(Id, bool)> {
        match self.demander(Demande::CreerItem) {
            Ok(Reponse::Cree { id, accord }) if id != 0 => Ok((id, accord)),
            Ok(autre) => Err(ErreurSteam::inattendue(format!(
                "unexpected Steam answer: {autre:?}"
            ))),
            Err(e) => Err(e),
        }
    }

    fn item_garde(&self, id: Option<Id>) -> Resultat<Option<Details>> {
        let Some(id) = id else {
            return Ok(None);
        };
        self.verifier_en_ligne()?;
        let moi = self.partage.etat.read().steam_id;
        let page = self.page(Demande::Details(vec![id]))?;
        let trouve = page.items.into_iter().find(|d| d.id == id && d.trouve);
        Ok(trouve.filter(|d| Some(d.proprietaire) == moi && Self::verifier_item(d).is_ok()))
    }

    pub(super) fn un_seul_envoi(&self) -> Resultat<parking_lot::MutexGuard<'_, ()>> {
        self.envoi
            .try_lock()
            .ok_or_else(|| ErreurSteam::nouvelle(Code::SteamVerrou).cas(Cas::EnvoiEnCours))
    }

    // ─── Envoi ───────────────────────────────────────────────────────────────────────────────────

    pub(super) fn envoyer(
        &self,
        colis: Colis,
        avant: &Details,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Envoye> {
        let id = colis.id;
        let surveiller = colis.fiche.is_none();
        let metadonnees = colis.contenu.as_ref().map(|c| c.metadonnees.clone());
        let metadonnees = metadonnees.unwrap_or_default();
        let (reponse, attend) = bounded(1);
        let poignee = self.executer(move |fil| {
            fil.partage.verifier_permis()?;
            if fil.envoi_en_doute() {
                return Err(ErreurSteam::nouvelle(Code::SteamVerrou)
                    .avec_technique("Steam is still working on the previous upload"));
            }
            let (appel, poignee) = fil.pilote.envoyer(&colis)?;
            fil.reponses.insert(appel, reponse);
            fil.dernier_envoi = Some((appel, poignee));
            Ok(poignee)
        })?;

        let mut autre: Option<Details> = None;
        let noter = |reponse: Resultat<Reponse>, autre: &mut Option<Details>| {
            let Ok(Reponse::Page(page)) = reponse else {
                return;
            };
            for item in page.items {
                let change = item.trouve
                    && item.id == id
                    && (item.maj_le, &item.metadonnees) != (avant.maj_le, &avant.metadonnees);
                if change && !item.est_la_notre(&metadonnees, avant.maj_le) {
                    *autre = Some(item);
                }
            }
        };
        let mut lecture: Option<(Instant, Attente<Reponse>)> = None;
        let mut prochaine_lecture = Instant::now() + self.delais.surveillance;
        let mut dernier = None;
        let debut = Instant::now();
        let mut mouvement = debut;
        let mut inactif_depuis: Option<Instant> = None;
        loop {
            match attend.recv_timeout(self.delais.pas_suivi) {
                Ok(Ok(Reponse::Envoye { accord, le })) => {
                    if let Some(page) =
                        lecture.and_then(|(_, l)| l.recv_timeout(self.delais.pas_relecture).ok())
                    {
                        noter(page, &mut autre);
                    }
                    return Ok(Envoye {
                        accord,
                        le,
                        recouverte: autre,
                    });
                }
                Ok(Ok(_)) => return Err(silence().incertaine(true)),
                Ok(Err(e)) => {
                    let doute = e.incertain || e.code == Code::SteamFerme;
                    return Err(self.avec_la_raison(e, id).incertaine(doute));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(ErreurSteam::steam_ferme().incertaine(true))
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if let Ok(vu) = self.executer(move |fil| Ok(fil.pilote.avancement_envoi(poignee))) {
                if dernier != Some(vu) {
                    dernier = Some(vu);
                    mouvement = Instant::now();
                    if let Some(phase) = phase(vu.statut) {
                        suivi(Avancement {
                            phase,
                            fait: vu.fait,
                            total: vu.total,
                        });
                    }
                }
                inactif_depuis =
                    (vu.statut == 0).then(|| inactif_depuis.unwrap_or_else(Instant::now));
            }
            if inactif_depuis.is_some_and(|d| d.elapsed() >= self.delais.reponse)
                || mouvement.elapsed() >= self.delais.envoi_immobile
                || debut.elapsed() >= self.delais.envoi_total
            {
                return Err(silence().incertaine(true));
            }
            if let Some(page) = lecture.as_ref().and_then(|(_, l)| l.try_recv().ok()) {
                noter(page, &mut autre);
                lecture = None;
            }
            let libre = lecture
                .as_ref()
                .is_none_or(|(debut, _)| debut.elapsed() >= self.delais.requete);
            if libre && surveiller && Instant::now() >= prochaine_lecture {
                prochaine_lecture = Instant::now() + self.delais.surveillance;
                lecture = self
                    .lancer(Demande::Details(vec![id]))
                    .ok()
                    .map(|(_, attend)| (Instant::now(), attend));
            }
        }
    }

    fn avec_la_raison(&self, erreur: ErreurSteam, id: Id) -> ErreurSteam {
        if erreur.numero.is_none() || erreur.technique.is_some() {
            return erreur;
        }
        for essai in 0..3 {
            if essai > 0 {
                std::thread::sleep(self.delais.pas_suivi);
            }
            match self.executer(move |fil| Ok(fil.pilote.raison_du_refus(id))) {
                Ok(Some(raison)) => return erreur.selon_la_raison(raison),
                Ok(None) => {}
                Err(_) => break,
            }
        }
        erreur
    }

    // ─── Relecture ───────────────────────────────────────────────────────────────────────────────

    fn relire(
        &self,
        id: Id,
        metadonnees: &str,
        avant: &Details,
        envoye_le: Option<u64>,
    ) -> (Confirmation, Option<Details>) {
        let fin = Instant::now() + self.delais.relecture;
        let mut vu = None;
        loop {
            if let Ok(item) = self.detail(id) {
                if item.est_la_notre(metadonnees, avant.maj_le) {
                    return (Confirmation::Confirmee, Some(item));
                }
                vu = Some(item);
            }
            if Instant::now() >= fin {
                let remplacee = vu
                    .as_ref()
                    .is_some_and(|v| !v.est_vide() && envoye_le.is_some_and(|le| v.maj_le > le));
                return (
                    if remplacee {
                        Confirmation::Remplacee
                    } else {
                        Confirmation::NonVisible
                    },
                    vu,
                );
            }
            std::thread::sleep(self.delais.pas_relecture);
        }
    }

    fn conclure(
        &self,
        id: Id,
        metadonnees: &str,
        avant: &Details,
        envoye: Envoye,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Publication {
        suivi(Avancement {
            phase: PhaseSteam::Relecture,
            fait: 0,
            total: 0,
        });
        let (confirmation, en_ligne) = self.relire(id, metadonnees, avant, envoye.le);
        let confirmee = confirmation == Confirmation::Confirmee;
        Publication {
            id,
            confirmation,
            maj_le: en_ligne.as_ref().filter(|_| confirmee).map(|d| d.maj_le),
            envoye_le: envoye.le,
            accord_a_accepter: envoye.accord,
            recouverte: envoye.recouverte,
            en_ligne,
            reponse_perdue: false,
            essais: 1,
        }
    }

    fn garder_vide(&self, id: Id, metadonnees: &str, erreur: ErreurSteam) -> Resultat<Publication> {
        let mut certain = !erreur.incertain && erreur.code != Code::SteamVerrou;
        if !certain && self.attendre_connexion(self.delais.relecture, &Annulation::nouvelle()) {
            let avant = Details::introuvable(id);
            let (_, en_ligne) = self.relire(id, metadonnees, &avant, None);
            if let Some(d) = en_ligne {
                if d.est_la_notre(metadonnees, 0) && !d.est_vide() {
                    return Ok(Publication::retrouvee(d, 1));
                }
                certain = d.est_vide()
                    && self
                        .executer(|fil| Ok(!fil.envoi_en_doute()))
                        .unwrap_or(false);
            }
        }
        Err(ErreurSteam {
            item_vide: Some(id),
            ..erreur.incertaine(!certain)
        })
    }

    fn preciser(&self, erreur: ErreurSteam, id: Id, dossier: &Path) -> ErreurSteam {
        if erreur.code != Code::SteamIntrouvable || erreur.numero.is_none() {
            return erreur;
        }
        if !encore_lisible(dossier) || self.detail(id).is_ok() {
            return ErreurSteam {
                code: Code::SteamLecture,
                ..erreur
            }
            .sur(dossier);
        }
        erreur
    }
}

fn phase(statut: i32) -> Option<PhaseSteam> {
    match statut {
        1 => Some(PhaseSteam::Preparation),
        2 => Some(PhaseSteam::Lecture),
        3 => Some(PhaseSteam::Envoi),
        4 => Some(PhaseSteam::Apercu),
        5 => Some(PhaseSteam::Validation),
        _ => None,
    }
}
