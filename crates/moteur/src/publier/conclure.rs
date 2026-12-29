use super::suspens::Suspens;
use crate::erreurs::{self, de_steam, Arret};
use crate::fiche::{EnLigneConnu, Fiche};
use crate::file::Cle;
use crate::Moteur;
use coeur::envoi::Composition;
use coeur::etat::Base;
use coeur::version::{Marque, Metadonnees};
use coeur::{Erreur, Resultat, Suivi};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::{Atelier, Confirmation, Details, Publication};

impl Moteur {
    pub(crate) fn conclure_envoi(
        &self,
        cle: Cle,
        fiche: &Arc<Fiche>,
        suspens: &Suspens,
        publication: &Publication,
    ) -> Result<Option<Erreur>, Arret> {
        let nom = fiche.nom();
        let (confirmation, en_ligne) = match publication.confirmation {
            Confirmation::NonVisible => self.attendre_visible(fiche, suspens),
            vue => (vue, publication.en_ligne.clone()),
        };
        let recouverte = publication.recouverte.as_ref().map(|autre| {
            let auteur = EnLigneConnu::de(autre)
                .fiche()
                .map(|f| f.auteur)
                .filter(|a| !a.is_empty());
            self.journal.erreur(format!(
                "{nom}: a version of {auteur:?} published during the upload was replaced"
            ));
            erreurs::envoi_recouvrant(auteur.as_deref())
        });
        let maj_le = match (confirmation, en_ligne) {
            (Confirmation::Confirmee, Some(details)) => details.maj_le,
            (Confirmation::Remplacee, Some(details)) => {
                fiche.retenir_page(self.nouvelle_demande());
                self.noter_en_ligne(fiche, &details);
                let _ = self.noter_presence(fiche, &details);
                self.actualiser(fiche, &mut fiche.travail.lock(), Suivi::muet());
                let etat = fiche.etat.lock();
                let vue = etat.garde.en_ligne.as_ref().and_then(|l| l.fiche());
                let notre = Marque::de(Metadonnees::lire(&suspens.metadonnees).as_ref());
                let suivante =
                    |f: Metadonnees| f.depart >= suspens.version && !notre.est_recouverte_par(&f);
                if !etat.hors_outil() && vue.is_some_and(suivante) {
                    return Ok(None);
                }
                let auteur = etat.auteur_en_ligne();
                return Err(Arret::Echec(erreurs::envoi_croise(auteur.as_deref())));
            }
            _ => {
                let _ = suspens.ecrire();
                fiche.etat.lock().suspens = Some(suspens.clone());
                self.journal.erreur(format!(
                    "{nom}: Steam has the version, but does not show it yet"
                ));
                return Ok(Some(
                    recouverte.unwrap_or_else(|| erreurs::pas_encore_visible(&nom)),
                ));
            }
        };
        if let Err(e) = self.retenir(fiche, suspens, maj_le) {
            self.journal.erreur(format!(
                "{nom}: online, but the record was not written. {e}"
            ));
            fiche.etat.lock().suspens = Some(suspens.clone());
            return Ok(Some(erreurs::suivi_en_retard(&nom, &e)));
        }
        self.file
            .changer(cle, |t| t.version = Some(suspens.version));
        if recouverte.is_some() {
            return Ok(recouverte);
        }
        Ok(publication.avertissement().map(|e| de_steam(&e, &nom)))
    }

    fn attendre_visible(
        &self,
        fiche: &Fiche,
        suspens: &Suspens,
    ) -> (Confirmation, Option<Details>) {
        let fin = Instant::now() + self.attente_visible;
        let pas = (self.attente_visible / 20).max(Duration::from_millis(20));
        while Instant::now() < fin && !self.file.est_fermee() {
            std::thread::sleep(pas);
            let Ok(details) = self.atelier.detail(fiche.item) else {
                continue;
            };
            if details.est_la_notre(&suspens.metadonnees, suspens.maj_le_avant) {
                return (Confirmation::Confirmee, Some(details));
            }
            if suspens.envoye_le.is_some_and(|le| details.maj_le > le) {
                return (Confirmation::Remplacee, Some(details));
            }
        }
        (Confirmation::NonVisible, None)
    }

    pub(crate) fn retenir(&self, fiche: &Fiche, suspens: &Suspens, maj_le: u64) -> Resultat<()> {
        let mut etabli = fiche.travail.lock();
        fiche.retenir_page(self.nouvelle_demande());
        self.adopter(fiche, suspens, maj_le)?;
        etabli.tour += 1;
        self.actualiser(fiche, &mut etabli, Suivi::muet());
        Ok(())
    }

    pub(super) fn adopter(&self, fiche: &Fiche, suspens: &Suspens, maj_le: u64) -> Resultat<()> {
        let marque = Marque::de(Metadonnees::lire(&suspens.metadonnees).as_ref());
        let base = Base::nouvelle(suspens.version, maj_le, suspens.fichiers.clone())
            .avec_marque(Some(marque));
        base.enregistrer(&fiche.fichier_base())?;
        {
            let mut etat = fiche.etat.lock();
            etat.base = Some(Arc::new(base));
            etat.vue = None;
            let ancien = etat.suspens.take().map(|s| s.travail);
            if let Some(ancien) = ancien.filter(|t| *t != suspens.travail) {
                self.effacer_travail(&ancien);
            }
            let proprietaire = etat.proprietaire();
            etat.garde.en_ligne = Some(EnLigneConnu {
                maj_le,
                taille: suspens.taille,
                titre: suspens.titre.clone(),
                metadonnees: Some(suspens.metadonnees.clone()),
                introuvable: false,
                proprietaire,
            });
            let composition = Composition {
                partent: suspens.partent.clone(),
                restent: suspens.restent.clone(),
                ..Composition::default()
            };
            composition.retenir(&mut etat.cochage);
        }
        fiche.enregistrer_cochage()?;
        self.effacer_travail(&suspens.travail);
        Ok(())
    }
}
