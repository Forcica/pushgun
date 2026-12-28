use crate::{
    Adresses, Annulation, Avancement, Code, Collection, Creation, Details, Droit, Envoi,
    ErreurSteam, EtatSteam, Id, Modification, Nature, Presence, Publication, Resultat,
    Telechargement,
};
use std::collections::HashSet;
use std::time::{Duration, Instant};

const ITEMS_PAR_COLLECTION: usize = 5_000;

pub trait Atelier: Send + Sync {
    fn etat(&self) -> EtatSteam;

    fn derniere_erreur(&self) -> Option<ErreurSteam>;

    fn heure(&self) -> Option<u64>;

    fn details(&self, ids: &[Id]) -> Resultat<Vec<Details>>;

    fn avec_enfants(&self, ids: &[Id]) -> Resultat<Vec<Details>>;

    fn mes_items(&self) -> Resultat<Vec<Details>>;

    fn presence(&self, en_ligne: &Details) -> Resultat<Presence>;

    fn telecharger(
        &self,
        id: Id,
        suivi: &mut dyn FnMut(Avancement),
        annulation: &Annulation,
    ) -> Resultat<Telechargement>;

    fn publier(&self, envoi: &Envoi, suivi: &mut dyn FnMut(Avancement)) -> Resultat<Publication>;

    fn creer(
        &self,
        creation: &Creation,
        suivi: &mut dyn FnMut(Avancement),
    ) -> Resultat<Publication>;

    fn modifier(&self, modification: &Modification) -> Resultat<Details>;

    fn detail(&self, id: Id) -> Resultat<Details> {
        match self.details(&[id])?.into_iter().next() {
            Some(d) if d.trouve => Ok(d),
            _ => Err(ErreurSteam::nouvelle(Code::SteamIntrouvable)),
        }
    }

    fn collection(&self, id: Id) -> Resultat<Collection> {
        let page = self.avec_enfants(&[id])?.into_iter().next();
        let page = page.unwrap_or_else(|| Details::introuvable(id));
        let mut items = Vec::new();
        let mut vus = HashSet::from([id]);
        let mut suite = match page.nature {
            Nature::Collection => page.enfants.clone(),
            _ => Vec::new(),
        };
        while !suite.is_empty() {
            suite.retain(|id| vus.insert(*id));
            if vus.len() > ITEMS_PAR_COLLECTION {
                return Err(ErreurSteam::inattendue(
                    "this collection has too many items",
                ));
            }
            if let Some(rang) = suite.iter().position(|id| *id == 0) {
                items.push(Details::introuvable(suite.remove(rang)));
            }
            let mut plus_loin = Vec::new();
            if !suite.is_empty() {
                for item in self.avec_enfants(&suite)? {
                    match item.nature {
                        Nature::Collection => plus_loin.extend(&item.enfants),
                        _ => items.push(item),
                    }
                }
            }
            suite = plus_loin;
        }
        Ok(Collection { page, items })
    }

    fn nature(&self, id: Id) -> Resultat<Nature> {
        Ok(self
            .details(&[id])?
            .first()
            .map_or(Nature::Introuvable, |d| d.nature))
    }

    fn telecharge_deja(&self, id: Id) -> Resultat<Presence> {
        self.presence(&self.detail(id)?)
    }

    fn droit(&self, id: Id) -> Resultat<Droit> {
        let item = self.detail(id)?;
        if Some(item.proprietaire) == self.etat().steam_id {
            return Ok(Droit::Proprietaire);
        }
        let liste = self.mes_items()?.iter().any(|d| d.id == id);
        Ok(if liste {
            Droit::Contributeur
        } else {
            Droit::Inconnu
        })
    }

    fn attendre_connexion(&self, delai: Duration, annulation: &Annulation) -> bool {
        let fin = Instant::now() + delai;
        loop {
            if self.etat().connecte {
                return true;
            }
            if annulation.demandee() || Instant::now() >= fin {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn adresses(&self, id: Id) -> Adresses {
        Adresses::de(id)
    }
}
