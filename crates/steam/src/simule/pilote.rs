use super::monde::{echec, Monde, PARAMETRE_INVALIDE, PAS_DE_CONNEXION};
use super::{Effet, Operation, Panne, PublicationSimulee, ETAPES_PUBLIER};
use crate::pilote::*;
use crate::{ErreurSteam, Id, Resultat};
use parking_lot::Mutex;
use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

// ─── Travaux ─────────────────────────────────────────────────────────────────────────────────────

struct Travail {
    etape: u32,
    taille: u64,
    debut: Instant,
    pannes: Vec<Panne>,
    muet: bool,
    fige: bool,
}

enum Suite {
    Continuer,
    Echouer(i32),
    Disparaitre,
}

impl Travail {
    fn nouveau(taille: u64, pannes: Vec<Panne>) -> Self {
        Travail {
            etape: 0,
            taille,
            debut: Instant::now(),
            pannes,
            muet: false,
            fige: false,
        }
    }

    fn octets_arrives(&self, octets: u64, debit: Option<u64>) -> bool {
        debit.is_none_or(|d| self.debut.elapsed().as_secs_f64() >= octets as f64 / d.max(1) as f64)
    }

    fn avancer(&mut self, monde: &mut Monde, etape: u32) -> Suite {
        self.etape = etape;
        let mut suite = Suite::Continuer;
        let (maintenant, reste): (Vec<_>, Vec<_>) =
            self.pannes.drain(..).partition(|p| p.etape <= etape);
        self.pannes = reste;
        for panne in maintenant {
            match panne.effet {
                Effet::Resultat(numero) => suite = Suite::Echouer(numero),
                Effet::Coupure => monde.en_ligne = false,
                Effet::Fige => self.fige = true,
                Effet::Abandon => suite = Suite::Disparaitre,
                Effet::ReponsePerdue => self.muet = true,
                Effet::FermerSteam(retour) => {
                    monde.ouvert = false;
                    monde.retour = retour.map(|d| Instant::now() + d);
                    suite = Suite::Disparaitre;
                }
                Effet::AutrePublie(p) => {
                    let _ = monde.valider(&p, None);
                }
            }
        }
        match suite {
            Suite::Continuer if !monde.en_ligne => Suite::Echouer(PAS_DE_CONNEXION),
            suite => suite,
        }
    }
}

// ─── Pilote ──────────────────────────────────────────────────────────────────────────────────────

struct EnvoiSimule {
    appel: Appel,
    id: Id,
    publication: Option<PublicationSimulee>,
    fiche: Option<Fiche>,
    travail: Travail,
}

pub(super) struct PiloteSimule {
    monde: Arc<Mutex<Monde>>,
    moi: u64,
    numero: u64,
    reponses: VecDeque<(Instant, Evenement)>,
    envois: BTreeMap<Poignee, EnvoiSimule>,
    receptions: BTreeMap<Id, Travail>,
}

impl PiloteSimule {
    pub(super) fn nouveau(monde: Arc<Mutex<Monde>>, moi: u64) -> Self {
        PiloteSimule {
            monde,
            moi,
            numero: 0,
            reponses: VecDeque::new(),
            envois: BTreeMap::new(),
            receptions: BTreeMap::new(),
        }
    }

    fn numero(&mut self) -> u64 {
        self.numero += 1;
        self.numero
    }

    fn avancer_envois(&mut self, evenements: &mut Vec<Evenement>) {
        let mut monde = self.monde.lock();
        let morceaux = monde.reglages.morceaux.max(1);
        let debit = monde.reglages.debit;
        let moi = self.moi;
        self.envois.retain(|_, envoi| {
            let travail = &mut envoi.travail;
            if travail.fige {
                return true;
            }
            let etape = travail.etape + 1;
            if etape > 2 && etape <= 2 + morceaux {
                let octets = travail.taille * u64::from(etape - 2) / u64::from(morceaux);
                if !travail.octets_arrives(octets, debit) {
                    return true;
                }
            }
            let resultat = match travail.avancer(&mut monde, etape) {
                Suite::Disparaitre => return false,
                _ if travail.fige => return true,
                Suite::Echouer(numero) => Err(echec(numero)),
                Suite::Continuer if etape < morceaux + ETAPES_PUBLIER => return true,
                Suite::Continuer => {
                    let accord = monde.reglages.accord_a_accepter;
                    let fait = match (&envoi.publication, &envoi.fiche) {
                        (Some(publication), fiche) => monde.valider(publication, fiche.as_ref()),
                        (None, Some(fiche)) => monde.modifier(moi, envoi.id, fiche),
                        (None, None) => Err(echec(PARAMETRE_INVALIDE)),
                    };
                    fait.map(|maj_le| Reponse::Envoye {
                        accord,
                        le: Some(maj_le),
                    })
                }
            };
            if !travail.muet {
                evenements.push(Evenement::Reponse(envoi.appel, resultat));
            }
            false
        });
    }

    fn avancer_receptions(&mut self, evenements: &mut Vec<Evenement>) {
        let mut monde = self.monde.lock();
        let morceaux = monde.reglages.morceaux.max(1);
        let debit = monde.reglages.debit;
        let moi = self.moi;
        self.receptions.retain(|id, travail| {
            let etape = travail.etape + 1;
            let octets = travail.taille * u64::from(etape) / u64::from(morceaux);
            if travail.fige || !travail.octets_arrives(octets, debit) {
                return true;
            }
            let resultat = match travail.avancer(&mut monde, etape) {
                Suite::Disparaitre => return false,
                _ if travail.fige => return true,
                Suite::Echouer(numero) => Err(echec(numero)),
                Suite::Continuer if etape < morceaux => return true,
                Suite::Continuer => monde.installer(moi, *id),
            };
            if !travail.muet {
                evenements.push(Evenement::Telecharge(*id, resultat));
            }
            false
        });
    }
}

impl Pilote for PiloteSimule {
    fn steam_lance(&self) -> bool {
        let mut monde = self.monde.lock();
        if monde.retour.is_some_and(|r| Instant::now() >= r) {
            monde.retour = None;
            monde.ouvert = true;
        }
        monde.ouvert
    }

    fn ouvrir(&mut self) -> Resultat<()> {
        let mut monde = self.monde.lock();
        if monde.reglages.jeu_absent {
            return Err(ErreurSteam::nouvelle(crate::Code::SteamJeuAbsent));
        }
        monde.connexions += 1;
        Ok(())
    }

    fn fermer(&mut self) {
        while self.monde.lock().reglages.fermeture_bloquee {
            std::thread::sleep(Duration::from_secs(1));
        }
        self.reponses.clear();
        self.envois.clear();
        self.receptions.clear();
    }

    fn relever(&mut self) -> Vec<Evenement> {
        let mut evenements = Vec::new();
        if self.steam_lance() {
            self.avancer_envois(&mut evenements);
            self.avancer_receptions(&mut evenements);
            while self
                .reponses
                .front()
                .is_some_and(|(quand, _)| Instant::now() >= *quand)
            {
                evenements.extend(self.reponses.pop_front().map(|(_, e)| e));
            }
        } else {
            evenements.push(Evenement::SteamFerme);
        }
        evenements
    }

    fn identite(&self) -> Identite {
        let monde = self.monde.lock();
        Identite {
            en_ligne: monde.en_ligne,
            nom: monde.etat.noms.get(&self.moi).cloned(),
            steam_id: self.moi,
        }
    }

    fn nom(&self, steam_id: u64) -> Option<String> {
        self.monde.lock().etat.noms.get(&steam_id).cloned()
    }

    fn heure(&self) -> Option<u64> {
        let mut monde = self.monde.lock();
        monde.suivre();
        monde.en_ligne.then_some(monde.etat.horloge)
    }

    fn demander(&mut self, demande: &Demande) -> Resultat<Appel> {
        let appel = self.numero();
        let moi = self.moi;
        let monde = self.monde.clone();
        let mut monde = monde.lock();
        let operation = match demande {
            Demande::CreerItem => Operation::Creer,
            _ => Operation::Lire,
        };
        let pannes = monde.commencer(operation);
        let mut travail = Travail::nouveau(0, pannes);
        let suite = travail.avancer(&mut monde, u32::MAX);
        if travail.fige || matches!(suite, Suite::Disparaitre) {
            return Ok(appel);
        }
        let resultat = match (suite, demande) {
            (Suite::Echouer(numero), _) => Err(echec(numero)),
            (_, Demande::CreerItem) => {
                let accord = monde.reglages.accord_a_accepter;
                monde.creer(moi).map(|id| Reponse::Cree { id, accord })
            }
            _ => Ok(Reponse::Page(monde.page(demande, moi))),
        };
        if !travail.muet {
            let quand = Instant::now() + monde.reglages.delai_lecture;
            self.reponses
                .push_back((quand, Evenement::Reponse(appel, resultat)));
        }
        Ok(appel)
    }

    fn etat_item(&self, id: Id) -> u32 {
        let mut monde = self.monde.lock();
        monde.suivre();
        let en_cours = if self.receptions.contains_key(&id) {
            EN_TELECHARGEMENT | EN_ATTENTE
        } else {
            0
        };
        let Some(rang) = monde.etat.installes.get(&self.moi).and_then(|i| i.get(&id)) else {
            return en_cours;
        };
        let recent = monde.reglages.mise_a_jour_ignoree
            || monde
                .etat
                .items
                .get(&id)
                .is_some_and(|i| rang + 1 >= i.versions.len());
        en_cours | INSTALLE | if recent { 0 } else { A_METTRE_A_JOUR }
    }

    fn installation(&self, id: Id) -> Option<Installation> {
        let monde = self.monde.lock();
        let rang = *monde.etat.installes.get(&self.moi)?.get(&id)?;
        let item = monde.etat.items.get(&id)?;
        let dossier = monde.cache(self.moi, id);
        let chemin = if item.ancien_format {
            dossier.join(format!("{id}_legacy.bin"))
        } else {
            dossier
        };
        Some(Installation {
            chemin,
            horodatage: item.versions.get(rang)?.maj_le,
        })
    }

    fn avancement_telechargement(&self, id: Id) -> Option<(u64, u64)> {
        let morceaux = u64::from(self.monde.lock().reglages.morceaux.max(1));
        self.receptions
            .get(&id)
            .map(|t| (t.taille * u64::from(t.etape) / morceaux, t.taille))
    }

    fn telecharger(&mut self, id: Id) -> bool {
        let mut monde = self.monde.lock();
        let visible = monde
            .etat
            .items
            .get(&id)
            .filter(|i| i.visible_par(self.moi));
        let Some(taille) = visible.and_then(|i| i.versions.last()).map(|v| v.taille) else {
            return false;
        };
        if monde.en_ligne && !self.receptions.contains_key(&id) {
            let pannes = monde.commencer(Operation::Telecharger);
            self.receptions.insert(id, Travail::nouveau(taille, pannes));
        }
        monde.en_ligne
    }

    fn envoyer(&mut self, colis: &Colis) -> Resultat<(Appel, Poignee)> {
        let publication = match &colis.contenu {
            Some(contenu) => Some(PublicationSimulee {
                par: self.moi,
                id: colis.id,
                gma: fs::read_dir(&contenu.dossier)
                    .and_then(|mut d| d.next().transpose())
                    .and_then(|e| e.map_or(Ok(Vec::new()), |e| fs::read(e.path())))
                    .map_err(|e| ErreurSteam::disque(&contenu.dossier, &e))?,
                note: contenu.note.clone(),
                metadonnees: contenu.metadonnees.clone(),
            }),
            None => None,
        };
        let operation = match publication {
            Some(_) => Operation::Publier,
            None => Operation::Modifier,
        };
        let (appel, poignee) = (self.numero(), self.numero());
        let pannes = self.monde.lock().commencer(operation);
        let taille = publication.as_ref().map_or(0, |p| p.gma.len() as u64);
        let travail = Travail::nouveau(taille, pannes);
        self.envois.insert(
            poignee,
            EnvoiSimule {
                appel,
                id: colis.id,
                publication,
                fiche: colis.fiche.clone(),
                travail,
            },
        );
        Ok((appel, poignee))
    }

    fn raison_du_refus(&self, _: Id) -> Option<String> {
        self.monde.lock().reglages.raison_du_refus.clone()
    }

    fn avancement_envoi(&self, poignee: Poignee) -> AvancementEnvoi {
        let Some(EnvoiSimule { travail, .. }) = self.envois.get(&poignee) else {
            return AvancementEnvoi {
                statut: 0,
                fait: 0,
                total: 0,
            };
        };
        let morceaux = self.monde.lock().reglages.morceaux.max(1);
        let taille = travail.taille;
        match travail.etape {
            0 | 1 => AvancementEnvoi {
                statut: 1,
                fait: 0,
                total: 0,
            },
            2 => AvancementEnvoi {
                statut: 2,
                fait: taille,
                total: taille,
            },
            e if e < 2 + morceaux => AvancementEnvoi {
                statut: 3,
                fait: taille * u64::from(e - 2) / u64::from(morceaux),
                total: taille,
            },
            _ => AvancementEnvoi {
                statut: 5,
                fait: 0,
                total: 0,
            },
        }
    }
}
