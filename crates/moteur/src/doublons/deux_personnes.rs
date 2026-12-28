use super::listes::{est_un_gma, liste_du_gma};
use super::{Preuve, Retire};
use crate::doublons::noter_recherche;
use crate::erreurs::{self, arret_de_steam, de_steam, Arret};
use crate::fiche::{EnLigneConnu, Fiche};
use crate::publier::Prepare;
use crate::Moteur;
use coeur::etat::Base;
use coeur::gma::Gma;
use coeur::types::{Contenu, Genre, Id};
use coeur::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use steam::{Atelier, Details, ErreurSteam, Nature};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Doute {
    Inconnu,
    Disparu,
}

type Doutes = BTreeMap<String, (Doute, String)>;

impl Moteur {
    pub(crate) fn verifier_retraits(&self, prepare: &Prepare) -> Result<(), Arret> {
        let retires = retraits_de(prepare);
        if retires.is_empty() {
            return Ok(());
        }
        let fiche = prepare.fiche();
        let doutes = self
            .retraits_douteux(fiche, &retires)
            .map_err(|e| arret_de_steam(&e, &fiche.nom()))?;
        match self.refuser_retraits(prepare, &doutes, false)? {
            Some(refus) => Err(Arret::Echec(refus)),
            None => Ok(()),
        }
    }

    pub(crate) fn revoir_retraits(&self, prepare: &Prepare) -> Option<Erreur> {
        let retires = retraits_de(prepare);
        if retires.is_empty() {
            return None;
        }
        let fiche = prepare.fiche();
        let refus = self
            .retraits_douteux(fiche, &retires)
            .map_err(|e| de_steam(&e, &fiche.nom()))
            .and_then(|doutes| self.refuser_retraits(prepare, &doutes, true));
        let partis: HashSet<&str> = retires.iter().map(|r| r.chemin.as_str()).collect();
        let douteux = matches!(refus, Ok(Some(_)) | Err(_));
        let note = noter_recherche(fiche, |r| {
            let gardes: HashSet<String> = r.refus.iter().cloned().collect();
            let fini = |c: &str| partis.contains(c) && !(douteux && gardes.contains(c));
            r.retires.retain(|r| !fini(&r.chemin));
            r.montres.retain(|c, _| !fini(c));
        });
        if let Some(e) = note.err().as_ref().or(refus.as_ref().err()) {
            self.journal
                .erreur(format!("duplicates after the upload: {e}"));
        }
        let refus = refus.unwrap_or_default();
        if let Some(refus) = &refus {
            let nom = fiche.nom();
            self.journal
                .erreur(format!("{nom}: published without its duplicates. {refus}"));
        }
        refus
    }

    fn refuser_retraits(
        &self,
        prepare: &Prepare,
        doutes: &Doutes,
        parti: bool,
    ) -> Resultat<Option<Erreur>> {
        let confirme = prepare.retraits_confirmes();
        let fiche = prepare.fiche();
        let montres = fiche.recherche.lock().montres.clone();
        let accepte = |chemin: &str, doute: Doute| {
            confirme && montres.get(chemin).is_some_and(|vu| *vu >= doute)
        };
        let mut tous = Vec::new();
        let mut lots: BTreeMap<(Doute, &str), Vec<String>> = BTreeMap::new();
        for (chemin, (doute, nom)) in doutes {
            if !accepte(chemin, *doute) {
                let lot = lots.entry((*doute, nom.as_str())).or_default();
                lot.push(chemin.clone());
                tous.push(chemin.clone());
            }
        }
        let pire = lots
            .into_iter()
            .max_by_key(|((doute, _), chemins)| (*doute, chemins.len()));
        let Some(((doute, nom), chemins)) = pire else {
            noter_recherche(fiche, |r| r.refus.clear())?;
            return Ok(None);
        };
        let nombre = chemins.len();
        noter_recherche(fiche, |r| {
            if !confirme {
                r.montres.clear();
            }
            r.montres.extend(chemins.iter().map(|c| (c.clone(), doute)));
            r.refus = if parti { tous } else { chemins };
        })?;
        let disparu = doute == Doute::Disparu;
        Ok(Some(erreurs::retrait_douteux(disparu, nombre, nom)))
    }

    fn retraits_douteux(&self, fiche: &Fiche, retires: &[Retire]) -> Result<Doutes, ErreurSteam> {
        let collection = fiche.recherche.lock().collection.clone();
        let mut pages: HashMap<Id, Details> = HashMap::new();
        let mut dedans: Option<(Id, HashSet<Id>)> = None;
        if let Some(collection) = collection {
            let lue = self
                .atelier
                .collection(collection.item.parse().unwrap_or_default())?;
            if lue.page.nature == Nature::Collection {
                let items = lue.items.iter().map(|d| d.id.to_string()).collect();
                dedans = Some((collection.item, items));
                pages.extend(lue.items.into_iter().map(|d| (d.id.to_string(), d)));
            }
        }
        let cites: BTreeSet<&Id> = retires
            .iter()
            .flat_map(|r| r.preuves.iter().map(|p| &p.item))
            .collect();
        let manquent: Vec<steam::Id> = cites
            .iter()
            .filter(|item| !pages.contains_key(**item))
            .filter_map(|item| item.parse().ok())
            .collect();
        if !manquent.is_empty() {
            let lues = self.atelier.details(&manquent)?;
            pages.extend(lues.into_iter().map(|d| (d.id.to_string(), d)));
        }
        let mut listes: HashMap<&Id, HashMap<String, Contenu>> = HashMap::new();
        for item in cites {
            let Some(page) = pages.get(item).filter(|d| d.trouve) else {
                continue;
            };
            if let Some(liste) = self.liste_actuelle(fiche, page)? {
                let fichiers = liste.fichiers.iter();
                let par_chemin = fichiers.map(|f| (f.chemin.clone(), f.contenu()));
                listes.insert(item, par_chemin.collect());
            }
        }
        let doute = |retire: &Retire, preuve: &Preuve| {
            let connue = dedans.as_ref().filter(|(c, _)| *c == retire.collection);
            if connue.is_some_and(|(_, items)| !items.contains(&preuve.item)) {
                return Some(Doute::Disparu);
            }
            let Some(liste) = listes.get(&preuve.item) else {
                return Some(Doute::Inconnu);
            };
            let encore = liste.get(&preuve.chemin) == Some(&preuve.contenu);
            (!encore).then_some(Doute::Disparu)
        };
        let mut doutes = Doutes::new();
        for retire in retires {
            let vus: Vec<(Option<Doute>, &Preuve)> = retire
                .preuves
                .iter()
                .map(|preuve| (doute(retire, preuve), preuve))
                .collect();
            if vus.iter().all(|(doute, _)| doute.is_some()) {
                if let Some((Some(doute), preuve)) = vus.into_iter().min_by_key(|(d, _)| *d) {
                    doutes.insert(retire.chemin.clone(), (doute, preuve.titre.clone()));
                }
            }
        }
        Ok(doutes)
    }

    fn liste_actuelle(
        &self,
        fiche: &Fiche,
        details: &Details,
    ) -> Result<Option<Arc<Base>>, ErreurSteam> {
        let item = details.id.to_string();
        let page = EnLigneConnu::de(details);
        if details.est_vide() {
            return Ok(Some(Arc::new(Base::nouvelle(0, page.maj_le, Vec::new()))));
        }
        let note = noter_recherche(fiche, |r| {
            if let Some(membre) = r.membre(&item) {
                membre.rate &= membre.page.est_la_version(&page);
                membre.page = page.clone();
            }
        });
        if let Err(e) = note {
            self.journal.erreur(format!("duplicates record: {e}"));
        }
        if let Some(liste) = self.liste_de(&item, &page) {
            return Ok(Some(liste));
        }
        let gma = self.atelier.presence(details)?.chemin;
        let gma = gma.filter(|c| est_un_gma(c));
        let lu = gma.and_then(|chemin| Gma::ouvrir(&chemin).ok());
        Ok(lu.map(|gma| Arc::new(liste_du_gma(&gma, &page))))
    }
}

fn retraits_de(prepare: &Prepare) -> Vec<Retire> {
    let supprimes: HashSet<&str> = prepare
        .partent()
        .iter()
        .filter(|c| c.genre == Genre::Supprime)
        .map(|c| c.chemin.as_str())
        .collect();
    let recherche = prepare.fiche().recherche.lock();
    let retires = recherche.retires.iter();
    retires
        .filter(|r| supprimes.contains(r.chemin.as_str()))
        .cloned()
        .collect()
}
