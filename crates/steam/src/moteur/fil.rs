use super::{Ordre, Partage};
use crate::pilote::*;
use crate::{Code, Delais, Details, ErreurSteam, EtatSteam, Id, Raison, Resultat};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

const SILENCES_MAX: u32 = 3;

pub(super) struct Fil {
    pub(super) pilote: Box<dyn Pilote>,
    pub(super) partage: Arc<Partage>,
    pub(super) delais: Delais,
    pub(super) ouvert: bool,
    pub(super) reponses: HashMap<Appel, Sender<Resultat<Reponse>>>,
    pub(super) telechargements: HashMap<Id, Vec<Sender<Resultat<()>>>>,
    pub(super) dernier_envoi: Option<(Appel, Poignee)>,
    pub(super) noms: HashMap<u64, String>,
    pub(super) silences: u32,
    pub(super) prochain_essai: Instant,
    pub(super) prochain_controle: Instant,
}

impl Fil {
    pub(super) fn tourner(mut self, ordres: Receiver<Ordre>) {
        loop {
            let occupe = !self.reponses.is_empty()
                || !self.telechargements.is_empty()
                || self.dernier_envoi.is_some();
            let pause = if self.ouvert && occupe {
                self.delais.pompe
            } else {
                self.delais.repos
            };
            match ordres.recv_timeout(pause) {
                Ok(ordre) => {
                    ordre(&mut self);
                    while let Ok(ordre) = ordres.try_recv() {
                        ordre(&mut self);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            self.maintenir();
            self.partage.tours.fetch_add(1, Ordering::Relaxed);
        }
        self.pilote.fermer();
    }

    fn maintenir(&mut self) {
        let maintenant = Instant::now();
        if !self.ouvert {
            if maintenant >= self.prochain_essai {
                self.connecter();
            }
            return;
        }
        let mut perdu = false;
        for evenement in self.pilote.relever() {
            match evenement {
                Evenement::Reponse(appel, mut resultat) => {
                    self.silences = 0;
                    if self.dernier_envoi.is_some_and(|(a, _)| a == appel) {
                        self.dernier_envoi = None;
                    }
                    if let Ok(Reponse::Page(page)) = &mut resultat {
                        self.nommer(&mut page.items);
                    }
                    if let Some(attend) = self.reponses.remove(&appel) {
                        let _ = attend.send(resultat);
                    }
                }
                Evenement::Telecharge(id, resultat) => {
                    for attend in self.telechargements.remove(&id).unwrap_or_default() {
                        let _ = attend.send(resultat.clone());
                    }
                }
                Evenement::SteamFerme => perdu = true,
            }
        }
        if maintenant >= self.prochain_controle {
            self.prochain_controle = maintenant + self.delais.controle;
            perdu |= !self.pilote.steam_lance();
            if !perdu {
                self.relever_identite();
            }
        }
        if self.silences >= SILENCES_MAX && self.dernier_envoi.is_none() {
            perdu = true;
        }
        if perdu {
            self.perdre();
        }
    }

    fn connecter(&mut self) {
        let essai = if self.pilote.steam_lance() {
            self.pilote.ouvrir()
        } else {
            Err(ErreurSteam::steam_ferme())
        };
        match essai {
            Ok(()) => {
                self.ouvert = true;
                self.silences = 0;
                self.prochain_controle = Instant::now() + self.delais.controle;
                self.relever_identite();
            }
            Err(erreur) => {
                self.partage.absent(erreur);
                self.prochain_essai = Instant::now() + self.delais.reconnexion;
            }
        }
    }

    fn relever_identite(&mut self) {
        let identite = self.pilote.identite();
        let etat = EtatSteam {
            connecte: identite.en_ligne,
            nom: identite.nom,
            steam_id: (identite.steam_id != 0).then_some(identite.steam_id),
            raison: (!identite.en_ligne).then_some(Raison::HorsLigne),
        };
        if *self.partage.etat.read() != etat {
            *self.partage.erreur.lock() =
                (!etat.connecte).then(|| ErreurSteam::nouvelle(Code::SteamHorsLigne));
            *self.partage.etat.write() = etat;
        }
    }

    pub(super) fn perdre(&mut self) {
        self.pilote.fermer();
        self.ouvert = false;
        self.dernier_envoi = None;
        self.partage.absent(ErreurSteam::steam_ferme());
        for (_, attend) in self.reponses.drain() {
            let _ = attend.send(Err(ErreurSteam::steam_ferme()));
        }
        for attend in self.telechargements.drain().flat_map(|(_, a)| a) {
            let _ = attend.send(Err(ErreurSteam::steam_ferme()));
        }
        self.prochain_essai = Instant::now() + self.delais.reconnexion;
    }

    pub(super) fn nommer(&mut self, items: &mut [Details]) {
        for item in items.iter_mut().filter(|i| i.proprietaire != 0) {
            if !self.noms.contains_key(&item.proprietaire) {
                if let Some(nom) = self.pilote.nom(item.proprietaire) {
                    self.noms.insert(item.proprietaire, nom);
                }
            }
            item.proprietaire_nom = self.noms.get(&item.proprietaire).cloned();
        }
    }

    pub(super) fn envoi_en_doute(&mut self) -> bool {
        let en_cours = self
            .dernier_envoi
            .is_some_and(|(_, poignee)| self.pilote.avancement_envoi(poignee).statut != 0);
        if !en_cours {
            self.dernier_envoi = None;
        }
        en_cours
    }
}
