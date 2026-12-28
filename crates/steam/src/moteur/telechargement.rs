use super::{silence, Moteur};
use crate::fichiers::gma_installe;
use crate::pilote::*;
use crate::{
    Annulation, Atelier, Avancement, Cas, Code, Details, ErreurSteam, Id, PhaseSteam, Resultat,
    Telechargement,
};
use crossbeam_channel::{bounded, RecvTimeoutError};
use std::path::PathBuf;
use std::time::Instant;

const TELECHARGEMENTS_MAX: u32 = 3;

impl Moteur {
    pub(super) fn installe(&self, id: Id, attendu: u64) -> Resultat<Option<(PathBuf, u64)>> {
        let (etat, installation) =
            self.executer(move |fil| Ok((fil.pilote.etat_item(id), fil.pilote.installation(id))))?;
        Ok(installation
            .filter(|i| pret(etat) && i.horodatage >= attendu)
            .map(|i| (i.chemin, i.horodatage)))
    }

    fn attendre_telechargement(
        &self,
        item: &Details,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<()> {
        let id = item.id;
        let (envoi, attend) = bounded(1);
        self.executer(move |fil| {
            if !fil.pilote.telecharger(id) {
                return Err(ErreurSteam::nouvelle(Code::SteamHorsLigne));
            }
            fil.telechargements.entry(id).or_default().push(envoi);
            Ok(())
        })?;
        let mut dernier = None;
        let mut mouvement = Instant::now();
        loop {
            match attend.recv_timeout(self.delais.pas_suivi) {
                Ok(resultat) => return resultat,
                Err(RecvTimeoutError::Disconnected) => return Err(ErreurSteam::steam_ferme()),
                Err(RecvTimeoutError::Timeout) => {}
            }
            if annulation.demandee() {
                return Err(ErreurSteam::annulee());
            }
            let vu = self.executer(move |fil| {
                Ok((
                    fil.pilote.etat_item(id),
                    fil.pilote.avancement_telechargement(id),
                ))
            });
            if let Ok((etat, avancement)) = vu {
                if dernier != Some((etat, avancement)) {
                    dernier = Some((etat, avancement));
                    mouvement = Instant::now();
                    if let Some((fait, total)) = avancement {
                        let total = if total > 0 { total } else { item.taille };
                        suivi(Avancement {
                            phase: PhaseSteam::Telechargement,
                            fait,
                            total,
                        });
                    }
                }
                if pret(etat) && mouvement.elapsed() >= self.delais.reponse {
                    return Ok(());
                }
            }
            if mouvement.elapsed() >= self.delais.telechargement_immobile {
                return Err(silence());
            }
        }
    }

    pub(super) fn telecharger_item(
        &self,
        id: Id,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<Telechargement> {
        let en_ligne = self.detail(id)?;
        Self::verifier_item(&en_ligne)?;
        let mut probleme = ErreurSteam::nouvelle(Code::SteamIndisponible).cas(Cas::PasAJour);
        for essai in 0..=TELECHARGEMENTS_MAX {
            if annulation.demandee() {
                return Err(ErreurSteam::annulee());
            }
            if let Some((chemin, horodatage)) = self.installe(id, en_ligne.maj_le)? {
                match gma_installe(id, horodatage, &chemin, &self.travail) {
                    Ok(gma) => {
                        let deja_present = essai == 0;
                        return Ok(Telechargement {
                            gma,
                            maj_le: horodatage,
                            deja_present,
                            en_ligne,
                        });
                    }
                    Err(e) => probleme = e,
                }
            }
            if essai == TELECHARGEMENTS_MAX {
                break;
            }
            if essai > 0 {
                std::thread::sleep(self.delais.entre_telechargements);
            }
            self.attendre_telechargement(&en_ligne, suivi, annulation)?;
        }
        Err(probleme)
    }
}

fn pret(etat: u32) -> bool {
    etat & INSTALLE != 0 && etat & (A_METTRE_A_JOUR | EN_TELECHARGEMENT | EN_ATTENTE) == 0
}
