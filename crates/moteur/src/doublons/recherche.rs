use super::listes::{est_un_gma, liste_du_gma};
use super::{membres, verifier_nature, Membre};
use crate::doublons::noter_recherche;
use crate::erreurs::{self, arret_de_steam, Arret};
use crate::fiche::{EnLigneConnu, Fiche, GmaConnu};
use crate::file::{Cle, Frein};
use crate::publier::maintenant;
use crate::Moteur;
use coeur::gma::Gma;
use coeur::types::{CollectionLue, Phase};
use coeur::{Erreur, Resultat};
use std::path::PathBuf;
use std::sync::Arc;
use steam::{telecharger_avec_reprises, Atelier, Collection, ErreurSteam, Etape};

impl Moteur {
    pub(crate) fn chercher_une(self: &Arc<Self>, cle: Cle, frein: &Frein) -> Result<(), Arret> {
        let id = self.file.vue(cle).map(|t| t.id).ok_or(Arret::Annule)?;
        let fiche = self.fiche(&id)?;
        let mut telecharger = false;
        loop {
            self.file.commencer(cle);
            telecharger |= self.recherches.lock().remove(&id).unwrap_or_default();
            let fin = self.chercher_une_fois(cle, frein, &fiche, telecharger);
            if matches!(fin, Err(Arret::SteamAbsent)) {
                *self.recherches.lock().entry(id).or_default() |= telecharger;
                return fin;
            }
            if !self.file.recommencer(cle) {
                fin?;
                break;
            }
        }
        self.ranger_listes();
        self.finir(cle, Phase::Fini, None, None);
        Ok(())
    }

    fn chercher_une_fois(
        &self,
        cle: Cle,
        frein: &Frein,
        fiche: &Fiche,
        telecharger: bool,
    ) -> Result<(), Arret> {
        self.file.phase(cle, Phase::Verification);
        let collection = fiche.recherche.lock().collection.clone();
        let collection = collection.ok_or(Arret::Annule)?;
        let item = collection.item.parse().map_err(|_| erreurs::inconnu())?;
        let mut suivi = |etape: Etape| self.suivre_lecture(cle, &etape);
        let lue = self
            .politique
            .executer(&self.atelier, &frein.steam, &mut suivi, |_| {
                self.atelier.collection(item)
            })
            .map_err(|e| arret_de_steam(&e, &collection.titre))?;
        verifier_nature(&lue)?;
        if !fiche.recherche.lock().vient_de(&collection.item) {
            return Err(Arret::Annule);
        }
        self.retenir_collection(fiche, &lue)?;
        self.file.phase(cle, Phase::Controle);
        self.lire_sur_place(fiche, &collection.item, frein)?;
        if telecharger {
            self.telecharger_le_reste(cle, frein, fiche, &collection.item)?;
        }
        Ok(())
    }

    pub(super) fn retenir_collection(
        &self,
        fiche: &Fiche,
        lue: &Collection,
    ) -> Resultat<CollectionLue> {
        let anciens = fiche.recherche.lock().membres.clone();
        let membres = membres(lue, &anciens);
        if membres.is_empty() {
            return Err(Erreur::simple("collection_vide"));
        }
        let collection = CollectionLue {
            item: lue.page.id.to_string(),
            titre: lue.page.titre.trim().to_owned(),
            contents: membres.len() as u32,
        };
        noter_recherche(fiche, |r| {
            r.collection = Some(collection.clone());
            r.membres = membres;
            r.verifie_le = Some(maintenant());
        })?;
        Ok(collection)
    }

    pub(super) fn lire_sur_place(
        &self,
        fiche: &Fiche,
        collection: &str,
        frein: &Frein,
    ) -> Result<(), Arret> {
        let membres = fiche.recherche.lock().membres.clone();
        for membre in membres.iter().filter(|m| m.item != fiche.id && !m.rate) {
            frein.verifier()?;
            let Some(details) = membre.details().filter(|d| d.trouve && !d.est_vide()) else {
                continue;
            };
            if membre.gma().is_some() && self.liste_de(&membre.item, &membre.page).is_some() {
                continue;
            }
            let titre = membre.titre();
            let steam = |e: ErreurSteam| arret_de_steam(&e, &titre);
            let presence = self.atelier.presence(&details).map_err(steam)?;
            let Some(chemin) = presence.chemin else {
                continue;
            };
            if est_un_gma(&chemin) {
                self.lire_liste(fiche, collection, &membre.item, &membre.page, chemin)?;
            } else {
                self.recevoir_liste(fiche, collection, membre, frein, &mut |_| {})?;
            }
        }
        Ok(())
    }

    fn telecharger_le_reste(
        &self,
        cle: Cle,
        frein: &Frein,
        fiche: &Fiche,
        collection: &str,
    ) -> Result<(), Arret> {
        let recherche = fiche.recherche.lock().clone();
        let manquent = self.voisinage(fiche, &recherche).a_telecharger;
        let total: u64 = manquent.iter().map(|m| m.taille).sum();
        let mut avant = 0;
        for manque in &manquent {
            frein.verifier()?;
            let membre = recherche.membres.iter().find(|m| m.item == manque.item);
            let Some(membre) = membre else {
                continue;
            };
            let avancer = |fait: u64| {
                self.file.changer(cle, |t| {
                    t.phase = Phase::Telechargement;
                    t.fait = avant + fait.min(manque.taille);
                    t.total = total;
                });
            };
            avancer(0);
            let mut suivi = |etape: Etape| match etape {
                Etape::Avancement(a) => avancer(a.fait),
                Etape::Attente { essai, .. } => self.file.changer(cle, |t| t.essai = essai),
                Etape::EnPause(_) => self.file.changer(cle, |t| t.phase = Phase::Attente),
                Etape::Verification => {}
            };
            self.recevoir_liste(fiche, collection, membre, frein, &mut suivi)?;
            avant += manque.taille;
        }
        Ok(())
    }

    fn recevoir_liste(
        &self,
        fiche: &Fiche,
        collection: &str,
        membre: &Membre,
        frein: &Frein,
        suivi: &mut dyn FnMut(Etape),
    ) -> Result<(), Arret> {
        let item = membre.item.parse().map_err(|_| erreurs::inconnu())?;
        let recu =
            telecharger_avec_reprises(&self.atelier, item, &self.politique, &frein.steam, suivi);
        match recu {
            Ok(recu) if recu.maj_le == recu.en_ligne.maj_le => {
                let page = EnLigneConnu::de(&recu.en_ligne);
                self.lire_liste(fiche, collection, &membre.item, &page, recu.gma)
            }
            Ok(_) => self.rater(fiche, collection, membre, "another version was delivered"),
            Err(e) => match arret_de_steam(&e, &membre.titre()) {
                Arret::Echec(erreur) if !erreur.code.starts_with("disque_plein") => {
                    self.rater(fiche, collection, membre, &erreur.code)
                }
                arret => Err(arret),
            },
        }
    }

    fn lire_liste(
        &self,
        fiche: &Fiche,
        collection: &str,
        item: &str,
        page: &EnLigneConnu,
        chemin: PathBuf,
    ) -> Result<(), Arret> {
        let connu = GmaConnu::nouveau(chemin.clone(), page.maj_le, page.marque());
        let lue = Gma::ouvrir(&chemin).and_then(|gma| {
            let liste = liste_du_gma(&gma, page);
            liste.enregistrer(&self.fichier_de_liste(item))?;
            Ok(Arc::new(liste))
        });
        let rate = match lue {
            Ok(liste) => {
                self.listes.lock().insert(item.to_owned(), liste);
                false
            }
            Err(e) if e.code.starts_with("disque_plein") => return Err(e.into()),
            Err(e) => {
                self.journal.erreur(format!("list of {item}: {}", e.code));
                true
            }
        };
        self.changer_membre(fiche, collection, item, |membre| {
            membre.page = page.clone();
            membre.gma = connu;
            membre.rate = rate;
        })
    }

    fn rater(
        &self,
        fiche: &Fiche,
        collection: &str,
        membre: &Membre,
        cause: &str,
    ) -> Result<(), Arret> {
        self.journal
            .erreur(format!("list of {}: {cause}", membre.item));
        self.changer_membre(fiche, collection, &membre.item, |m| m.rate = true)
    }

    fn changer_membre(
        &self,
        fiche: &Fiche,
        collection: &str,
        item: &str,
        changement: impl FnOnce(&mut Membre),
    ) -> Result<(), Arret> {
        let mut change = false;
        noter_recherche(fiche, |r| {
            if r.vient_de(collection) {
                if let Some(membre) = r.membre(item) {
                    changement(membre);
                    change = true;
                }
            }
        })?;
        change.then_some(()).ok_or(Arret::Annule)
    }
}
