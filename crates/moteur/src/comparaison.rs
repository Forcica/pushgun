use super::Moteur;
use crate::fiche::{Comparee, Etabli, Fiche, Lu};
use coeur::comparer::Options as Comparer;
use coeur::controle::{controler, AutreContent};
use coeur::envoi::{composer, Selection};
use coeur::etat::{Base, Cochage};
use coeur::parcours::Inventaire;
use coeur::types::{Changements, Content, Id, Rapport};
use coeur::{Erreur, Resultat, Suivi};
use parking_lot::MutexGuard;
use std::sync::Arc;

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn changements(&self, id: &str) -> Resultat<Changements> {
        let fiche = self.fiche(id)?;
        let (_, comparaison) = self.comparaison(&fiche)?;
        let cochage = fiche.etat.lock().cochage.clone();
        Ok(comparaison.changements(id, &cochage, self.langue()))
    }

    pub fn cocher(&self, id: &str, chemins: &[String], coche: bool) -> Resultat<()> {
        self.changer_cochage(id, |c| c.cocher(chemins, coche))
    }

    pub fn cocher_pour_lui(&self, id: &str, chemins: &[String], coche: bool) -> Resultat<()> {
        let _geste = self.exiger_ecriture()?;
        self.changer_cochage(id, |c| c.cocher_pour_lui(chemins, coche))
    }

    fn changer_cochage(&self, id: &str, changer: impl FnOnce(&mut Cochage)) -> Resultat<()> {
        let fiche = self.fiche(id)?;
        changer(&mut fiche.etat.lock().cochage);
        fiche.enregistrer_cochage()?;
        if fiche.recompter(&self.contexte(id)) {
            self.montrer(&fiche);
        }
        Ok(())
    }

    pub fn controler(&self, id: &str, chemins: Option<Vec<String>>) -> Resultat<Rapport> {
        let fiche = self.fiche(id)?;
        let (inventaire, _) = self.comparaison(&fiche)?;
        let (base, cochage) = {
            let etat = fiche.etat.lock();
            (etat.base.clone(), etat.cochage.clone())
        };
        let base = base.ok_or_else(Erreur::jamais_compare)?;
        let selection = Selection {
            chemins: chemins.as_deref(),
            cochage: &cochage,
            exclure: &[],
        };
        let composition = composer(&base.fichiers, &inventaire, selection, Comparer::default())?;
        let autres: Vec<(Id, String, Arc<Base>)> = self
            .toutes()
            .iter()
            .filter(|f| f.id != id)
            .filter_map(|f| {
                let etat = f.etat.lock();
                Some((f.id.clone(), etat.content.nom.clone(), etat.base.clone()?))
            })
            .collect();
        let autres: Vec<AutreContent> = autres
            .iter()
            .map(|(id, nom, base)| AutreContent {
                id,
                nom,
                fichiers: &base.fichiers,
            })
            .collect();
        Ok(controler(
            id,
            &base.fichiers,
            &inventaire,
            &composition,
            &autres,
        ))
    }

    // ─── Comparer ────────────────────────────────────────────────────────────────────────────────

    pub(super) fn comparaison(&self, fiche: &Fiche) -> Resultat<(Arc<Inventaire>, Arc<Comparee>)> {
        self.attendre_depart();
        if fiche.est_frais() {
            if let Some(connue) = fiche.derniere_comparaison() {
                return Ok(connue);
            }
        }
        let etabli = match fiche.travail.try_lock() {
            Some(etabli) => etabli,
            None => match fiche.derniere_comparaison() {
                Some(connue) => return Ok(connue),
                None => fiche.travail.lock(),
            },
        };
        self.comparer_maintenant(fiche, etabli)
    }

    pub(super) fn comparer_maintenant(
        &self,
        fiche: &Fiche,
        mut etabli: MutexGuard<Etabli>,
    ) -> Resultat<(Arc<Inventaire>, Arc<Comparee>)> {
        let content = self.actualiser(fiche, &mut etabli, Suivi::muet());
        if let Some(erreur) = content.erreur {
            return Err(erreur);
        }
        fiche
            .derniere_comparaison()
            .ok_or_else(Erreur::jamais_compare)
    }

    pub(super) fn actualiser(&self, fiche: &Fiche, etabli: &mut Etabli, suivi: Suivi) -> Content {
        let lu = fiche.lire(etabli, self.pour_reprendre(), &self.lectures, suivi);
        self.conclure(fiche, lu)
    }

    pub(super) fn conclure(&self, fiche: &Fiche, lu: Resultat<Lu>) -> Content {
        let content = fiche.evaluer(lu, &self.contexte(&fiche.id));
        self.montrer(fiche);
        if fiche.etat.lock().a_regarder.is_some() {
            self.vignettes.demander_un_choix(&fiche.id);
        }
        content
    }
}
