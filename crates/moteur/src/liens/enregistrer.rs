use super::{contient_des_contents, meme_chemin};
use crate::distants::dossier_libre;
use crate::erreurs::{self};
use crate::fiche::Fiche;
use crate::lectures::Annonceur;
use crate::noms::nom_du_dossier;
use crate::reglages::Lien;
use crate::{dossier_de, noms, stockage, Moteur};
use coeur::addons::est_un_addon;
use coeur::types::{Etat, Id, LienPropose};
use coeur::{Erreur, Resultat, Suivi};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use steam::Atelier;

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn enregistrer_liens(self: &Arc<Self>, demandes: Vec<LienPropose>) -> Resultat<()> {
        let a_creer = |d: &LienPropose| d.id.is_some() && d.dossier.is_none();
        let ecrit = demandes.iter().any(a_creer);
        let _geste = ecrit.then(|| self.exiger_ecriture()).transpose()?;
        self.attendre_depart();
        let mut ignores: Vec<PathBuf> = Vec::new();
        let mut remis: Vec<PathBuf> = Vec::new();
        let mut cites: Vec<PathBuf> = Vec::new();
        let mut voulus: Vec<(Id, PathBuf, String)> = Vec::new();
        for demande in demandes {
            let dossier = demande
                .dossier
                .as_deref()
                .map(noms::chemin_absolu)
                .transpose()?;
            cites.extend(dossier.clone());
            let Some(id) = demande.id else {
                if demande.ignore {
                    ignores.extend(dossier);
                } else {
                    remis.extend(dossier);
                }
                continue;
            };
            let titre = demande.titre_workshop.unwrap_or(demande.nom);
            let dossier = match dossier {
                Some(dossier) => dossier,
                None => self.creer_dossier(&id, &titre)?,
            };
            voulus.push((id, dossier, titre));
        }
        self.refuser_doublons(&voulus)?;
        self.refuser_de_deplacer(&voulus, &cites)?;
        self.refuser_un_dossier_commun(&voulus)?;
        for (id, dossier, _) in &voulus {
            let change = self
                .fiche(id)
                .is_ok_and(|f| !meme_chemin(&f.dossier(), dossier));
            if change && self.occupe(id) {
                return Err(erreurs::content_occupe());
            }
        }

        let mut fiches = Vec::new();
        for (id, dossier, titre) in voulus {
            fiches.push(self.lier(&id, &dossier, &titre)?);
        }
        self.garder_liens()?;
        self.changer_reglages(|r| {
            let lies: Vec<PathBuf> = fiches.iter().map(|f| f.dossier()).collect();
            r.garder_dossiers(&lies);
            r.ne_plus_ignorer(&remis);
            r.ignorer(&ignores);
        })?;
        let debut = Instant::now();
        let a_lire = |f: &&Arc<Fiche>| !self.lectures.connait(&f.dossier());
        let annonceur = Annonceur::nouveau(&*self.sortie, fiches.iter().filter(a_lire).count());
        let nombre = fiches.len();
        let mut a_verifier = Vec::new();
        for fiche in fiches {
            let a_lire = a_lire(&&fiche);
            if a_lire {
                annonceur.commencer(&nom_du_dossier(&fiche.dossier()));
            }
            let content = self.actualiser(&fiche, &mut fiche.travail.lock(), Suivi::muet());
            if a_lire {
                annonceur.finir_un();
            }
            if content.etat == Etat::Inconnu {
                a_verifier.push(content.id);
            }
        }
        self.chronometrer(&format!("{nombre} links saved"), debut);
        self.verifier_apres_lien(a_verifier);
        Ok(())
    }

    pub fn retirer_lien(&self, id: &str) -> Resultat<()> {
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        if self.occupe(id) {
            return Err(erreurs::content_occupe());
        }
        let _etabli = fiche.travail.lock();
        let douteux = {
            let etat = fiche.etat.lock();
            let doute = etat
                .content
                .erreur
                .as_ref()
                .is_some_and(|e| e.est("lien_douteux"));
            doute.then(|| (fiche.id.clone(), etat.lien.dossier.clone()))
        };
        self.fiches.write().remove(id);
        if let Some(couple) = douteux {
            let mut liens = self.liens.lock();
            if !liens.douteux.contains(&couple) {
                liens.douteux.push(couple);
            }
        }
        self.garder_liens()?;
        fiche.effacer();
        self.journal
            .note(format!("content pack {id} is no longer tracked"));
        Ok(())
    }

    // ─── Refuser ─────────────────────────────────────────────────────────────────────────────────

    fn refuser_doublons(&self, voulus: &[(Id, PathBuf, String)]) -> Resultat<()> {
        for (rang, (id, dossier, _)) in voulus.iter().enumerate() {
            id.parse::<u64>().map_err(|_| erreurs::lien_invalide())?;
            for (autre_id, autre, _) in &voulus[..rang] {
                if autre_id == id || meme_chemin(autre, dossier) {
                    return Err(erreurs::lien_deja_pris(&nom_du_dossier(autre)));
                }
            }
            let occupant = self.toutes().into_iter().find(|f| {
                f.id != *id
                    && meme_chemin(&f.dossier(), dossier)
                    && !voulus.iter().any(|(autre, ..)| *autre == f.id)
            });
            if occupant.is_some() {
                return Err(erreurs::dossier_deja_pris(&nom_du_dossier(dossier)));
            }
        }
        Ok(())
    }

    fn refuser_de_deplacer(
        &self,
        voulus: &[(Id, PathBuf, String)],
        cites: &[PathBuf],
    ) -> Resultat<()> {
        for (id, dossier, _) in voulus {
            let Ok(fiche) = self.fiche(id) else {
                continue;
            };
            let ancien = fiche.dossier();
            let reste = !meme_chemin(&ancien, dossier)
                && !cites.iter().any(|c| meme_chemin(c, &ancien))
                && self.est_en_place(&ancien)
                && est_un_addon(&ancien);
            if reste {
                return Err(erreurs::lien_deja_pris(&nom_du_dossier(&ancien)));
            }
        }
        Ok(())
    }

    fn refuser_un_dossier_commun(&self, voulus: &[(Id, PathBuf, String)]) -> Resultat<()> {
        for (id, dossier, _) in voulus {
            let deja = self
                .fiche(id)
                .is_ok_and(|f| meme_chemin(&f.dossier(), dossier));
            if !deja && contient_des_contents(dossier) {
                return Err(Erreur::simple("dossier_commun"));
            }
        }
        Ok(())
    }

    // ─── Lier ────────────────────────────────────────────────────────────────────────────────────

    fn lier(&self, id: &str, dossier: &Path, titre: &str) -> Resultat<Arc<Fiche>> {
        if let Ok(fiche) = self.fiche(id) {
            if !meme_chemin(&fiche.dossier(), dossier) {
                let texte = dossier.display().to_string();
                let confirme = self.liens.lock().est_douteux(id, &texte);
                fiche.changer_dossier(dossier, Some(titre), confirme);
            }
            return Ok(fiche);
        }
        let lien = Lien {
            id: id.to_owned(),
            dossier: dossier.display().to_string(),
            titre: titre.to_owned(),
        };
        let item = id.parse().map_err(|_| erreurs::lien_invalide())?;
        let confirme = self.liens.lock().est_douteux(id, &lien.dossier);
        let fiche = Arc::new(Fiche::ouvrir(
            dossier_de(&self.donnees, id),
            item,
            lien,
            confirme,
        )?);
        self.fiches.write().insert(id.to_owned(), fiche.clone());
        Ok(fiche)
    }

    fn creer_dossier(&self, id: &str, titre: &str) -> Resultat<PathBuf> {
        if let Ok(fiche) = self.fiche(id) {
            return Ok(fiche.dossier());
        }
        let _geste = self.exiger_ecriture()?;
        let parent = self.premier_dossier();
        let parent = parent.ok_or_else(|| Erreur::simple("aucun_dossier"))?;
        let dossier = dossier_libre(&parent, titre, id)
            .ok_or_else(|| Erreur::inattendu("no free folder name"))?;
        fs::create_dir_all(&dossier)
            .map_err(|e| Erreur::ecriture(dossier.display().to_string(), &e))?;
        Ok(dossier)
    }

    pub(crate) fn enregistrer_lien(&self, lien: Lien) -> Resultat<()> {
        let dossier = Path::new(&lien.dossier);
        self.lier(&lien.id, dossier, &lien.titre)?;
        self.garder_liens()?;
        self.changer_reglages(|r| r.garder_dossiers(&[dossier.to_path_buf()]))
    }

    fn garder_liens(&self) -> Resultat<()> {
        let en_creation: Vec<Id> = self
            .toutes()
            .iter()
            .filter(|f| f.etat.lock().en_creation)
            .map(|f| f.id.clone())
            .collect();
        let liste = self
            .toutes()
            .iter()
            .filter(|f| !en_creation.contains(&f.id))
            .map(|f| f.etat.lock().lien.clone())
            .collect();
        let mut liens = self.liens.lock();
        liens.liens = liste;
        stockage::ecrire(&self.donnees.join("liens.json"), &*liens)
    }

    fn verifier_apres_lien(self: &Arc<Self>, ids: Vec<Id>) {
        if ids.is_empty() || !self.atelier.etat().connecte {
            return;
        }
        self.en_arriere_plan(move |m| {
            if m.verifier(Some(ids.clone())).is_err() {
                return;
            }
            let sur_place = |id: &Id| {
                m.fiche(id).is_ok_and(|f| {
                    let content = f.content();
                    content.etat == Etat::Inconnu && content.a_telecharger == Some(0)
                })
            };
            let sur_place: Vec<Id> = ids.into_iter().filter(sur_place).collect();
            if !sur_place.is_empty() && !m.fermeture.demandee() {
                if let Err(e) = m.comparer(sur_place) {
                    m.journal.erreur(format!("check after a link: {e}"));
                }
            }
        });
    }
}
