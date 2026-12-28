use crate::{
    Annulation, Atelier, Avancement, Code, Creation, Details, Envoi, ErreurSteam, Id, Nature,
    Pendant, PhaseSteam, Publication, Resultat, Seul, Telechargement,
};
use std::time::{Duration, Instant};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Politique {
    pub attentes: Vec<Duration>,
    pub attente_verrou: Duration,
    pub attente_fichier: Duration,
    pub attente_steam: Duration,
    pub essais_steam: u32,
}

impl Default for Politique {
    fn default() -> Self {
        Politique {
            attentes: vec![Duration::from_secs(5), Duration::from_secs(20)],
            attente_verrou: Duration::from_secs(30),
            attente_fichier: Duration::from_secs(2),
            attente_steam: Duration::from_secs(30 * 60),
            essais_steam: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Etape {
    Avancement(Avancement),
    Attente {
        essai: u32,
        duree: Duration,
        erreur: ErreurSteam,
    },
    EnPause(ErreurSteam),
    Verification,
}

pub(crate) fn plus_recent(en_ligne: Details) -> ErreurSteam {
    ErreurSteam {
        en_ligne: Some(Box::new(en_ligne)),
        ..ErreurSteam::nouvelle(Code::PlusRecent)
    }
    .pendant(Pendant::Envoi)
}

impl Politique {
    pub fn courte() -> Self {
        let ms = Duration::from_millis;
        Politique {
            attentes: vec![ms(2), ms(4)],
            attente_verrou: ms(6),
            attente_fichier: ms(2),
            attente_steam: ms(2_000),
            essais_steam: 3,
        }
    }

    pub fn attente(&self, essais_faits: u32, code: Code) -> Duration {
        let rang = (essais_faits.max(1) as usize - 1).min(self.attentes.len().saturating_sub(1));
        let normale = self.attentes.get(rang).copied().unwrap_or_default();
        match code {
            Code::SteamVerrou => normale.max(self.attente_verrou),
            Code::FichierOuvert => self.attente_fichier,
            _ => normale,
        }
    }

    fn encore(&self, erreur: &ErreurSteam, essais_faits: u32) -> bool {
        essais_faits < erreur.essais_permis(self.essais_steam)
    }

    fn patienter(
        &self,
        atelier: &dyn Atelier,
        essais_faits: u32,
        erreur: &ErreurSteam,
        annulation: &Annulation,
        suivi: &mut dyn FnMut(Etape),
    ) -> Resultat<()> {
        let duree = self.attente(essais_faits, erreur.code);
        let absent = erreur.code.seul() == Seul::Attend && !atelier.etat().connecte;
        if !absent {
            suivi(Etape::Attente {
                essai: essais_faits + 1,
                duree,
                erreur: erreur.clone(),
            });
            let fin = Instant::now() + duree;
            while let Some(reste) = fin
                .checked_duration_since(Instant::now())
                .filter(|r| !r.is_zero())
            {
                if annulation.demandee() {
                    return Err(ErreurSteam::annulee());
                }
                std::thread::sleep(reste.min(Duration::from_millis(100)));
            }
        }
        if atelier.etat().connecte {
            return if annulation.demandee() {
                Err(ErreurSteam::annulee())
            } else {
                Ok(())
            };
        }
        let motif = atelier
            .derniere_erreur()
            .unwrap_or_else(ErreurSteam::steam_ferme);
        suivi(Etape::EnPause(motif.clone()));
        if atelier.attendre_connexion(self.attente_steam, annulation) {
            Ok(())
        } else if annulation.demandee() {
            Err(ErreurSteam::annulee())
        } else {
            Err(ErreurSteam {
                pendant: erreur.pendant,
                ..motif
            })
        }
    }

    pub fn executer<T>(
        &self,
        atelier: &dyn Atelier,
        annulation: &Annulation,
        suivi: &mut dyn FnMut(Etape),
        mut f: impl FnMut(&mut dyn FnMut(Etape)) -> Resultat<T>,
    ) -> Resultat<T> {
        let mut essai = 1;
        loop {
            let erreur = match f(suivi) {
                Ok(valeur) => return Ok(valeur),
                Err(e) => ErreurSteam { essais: essai, ..e },
            };
            if !self.encore(&erreur, essai) {
                return Err(erreur);
            }
            self.patienter(atelier, essai, &erreur, annulation, suivi)?;
            essai += 1;
        }
    }
}

// ─── Télécharger ─────────────────────────────────────────────────────────────────────────────────

pub fn telecharger_avec_reprises(
    atelier: &dyn Atelier,
    id: Id,
    politique: &Politique,
    annulation: &Annulation,
    suivi: &mut dyn FnMut(Etape),
) -> Resultat<Telechargement> {
    politique.executer(atelier, annulation, suivi, |suivi| {
        atelier.telecharger(id, &mut |a| suivi(Etape::Avancement(a)), annulation)
    })
}

// ─── Publier ─────────────────────────────────────────────────────────────────────────────────────

pub fn publier_avec_reprises(
    atelier: &dyn Atelier,
    envoi: &Envoi,
    politique: &Politique,
    annulation: &Annulation,
    suivi: &mut dyn FnMut(Etape),
) -> Resultat<Publication> {
    let lire = |suivi: &mut dyn FnMut(Etape)| {
        politique
            .executer(atelier, annulation, suivi, |_| atelier.detail(envoi.id))
            .map_err(|e| e.pendant(Pendant::Envoi))
    };
    let base = match envoi.maj_le_attendue {
        Some(base) => base,
        None => lire(suivi)?.maj_le,
    };
    let envoi = Envoi {
        maj_le_attendue: Some(base),
        ..envoi.clone()
    };
    let mut essai = 1;
    loop {
        if annulation.demandee() {
            return Err(ErreurSteam::annulee());
        }
        let erreur = match atelier.publier(&envoi, &mut |a| suivi(Etape::Avancement(a))) {
            Ok(publication) => {
                return Ok(Publication {
                    essais: essai,
                    ..publication
                })
            }
            Err(e) => ErreurSteam { essais: essai, ..e },
        };
        let encore = politique.encore(&erreur, essai);
        if !encore && !erreur.incertain && erreur.code != Code::PlusRecent {
            return Err(erreur);
        }

        let doute = |e: ErreurSteam| {
            let incertain = e.incertain || erreur.incertain;
            e.incertaine(incertain)
        };
        if erreur.code != Code::PlusRecent {
            politique
                .patienter(atelier, essai, &erreur, annulation, suivi)
                .map_err(doute)?;
        }
        suivi(Etape::Verification);
        let en_ligne = lire(suivi).map_err(doute)?;
        if en_ligne.est_la_notre(&envoi.metadonnees, base) {
            return Ok(Publication::retrouvee(en_ligne, essai));
        }
        if !envoi.part_de(&en_ligne) {
            return Err(plus_recent(en_ligne));
        }
        if !encore {
            return Err(erreur.incertaine(false));
        }
        essai += 1;
    }
}

// ─── Créer ───────────────────────────────────────────────────────────────────────────────────────

pub fn retrouver_creation(
    items: Vec<Details>,
    avant: &[Id],
    moi: Option<u64>,
    metadonnees: &str,
) -> Option<Details> {
    let mut neufs = items;
    neufs.retain(|d| {
        d.trouve
            && Some(d.proprietaire) == moi
            && d.nature == Nature::Content
            && !avant.contains(&d.id)
    });
    if let Some(rang) = neufs
        .iter()
        .position(|d| d.est_la_notre(metadonnees, 0) && !d.est_vide())
    {
        return Some(neufs.swap_remove(rang));
    }
    neufs.retain(Details::est_vide);
    (neufs.len() == 1).then(|| neufs.remove(0))
}

pub fn creer_avec_reprises(
    atelier: &dyn Atelier,
    creation: &Creation,
    avant: &[Id],
    politique: &Politique,
    annulation: &Annulation,
    suivi: &mut dyn FnMut(Etape),
) -> Resultat<Publication> {
    let mut creation = creation.clone();
    let mut essai = 1;
    loop {
        if annulation.demandee() {
            return Err(ErreurSteam {
                item_vide: creation.item,
                ..ErreurSteam::annulee()
            });
        }
        let mut numero = creation.item;
        let resultat = atelier.creer(&creation, &mut |a| {
            if a.phase == PhaseSteam::Cree {
                numero = Some(a.fait);
            }
            suivi(Etape::Avancement(a));
        });
        let erreur = match resultat {
            Ok(publication) => {
                return Ok(Publication {
                    essais: essai,
                    ..publication
                })
            }
            Err(e) => ErreurSteam {
                essais: essai,
                item_vide: e.item_vide.or(numero),
                ..e
            },
        };
        creation.item = erreur.item_vide;
        let encore = politique.encore(&erreur, essai);
        if !encore && !erreur.incertain {
            return Err(erreur);
        }
        let garder = |e: ErreurSteam| ErreurSteam {
            item_vide: erreur.item_vide,
            incertain: e.incertain || erreur.incertain,
            ..e
        };
        politique
            .patienter(atelier, essai, &erreur, annulation, suivi)
            .map_err(garder)?;
        if erreur.incertain {
            suivi(Etape::Verification);
            let lu = politique.executer(atelier, annulation, suivi, |_| match erreur.item_vide {
                Some(id) => Ok(atelier.details(&[id])?.into_iter().find(|d| d.trouve)),
                None => {
                    let moi = atelier.etat().steam_id;
                    let items = atelier.mes_items()?;
                    Ok(retrouver_creation(items, avant, moi, &creation.metadonnees))
                }
            });
            match lu.map_err(|e| garder(e.pendant(Pendant::Creation)))? {
                Some(d) if d.est_vide() => creation.item = Some(d.id),
                Some(d) if d.est_la_notre(&creation.metadonnees, 0) => {
                    return Ok(Publication::retrouvee(d, essai));
                }
                _ => return Err(erreur),
            }
            if !encore {
                let occupe = erreur.code == Code::SteamVerrou;
                return Err(ErreurSteam {
                    item_vide: creation.item,
                    ..erreur.incertaine(occupe)
                });
            }
        }
        essai += 1;
    }
}
