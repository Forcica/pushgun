use super::{Prepare, ESSAIS};
use crate::accord::{recoches, retenir_envoi, Sujet};
use crate::erreurs::{self, Arret};
use crate::fiche::{Fiche, Lu};
use crate::file::{Cle, Frein, Voie};
use crate::Moteur;
use coeur::envoi::{composer, Composition, Selection};
use coeur::gma::{self, EnTete, Gma};
use coeur::types::{Cote, DemandeEnvoi, Phase};
use coeur::{Erreur, Resultat, Suivi};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

const PLACE_LAISSEE_LIBRE: u64 = 300_000_000;
const FICHIER: &str = "contenu.gma";

impl Moteur {
    pub(crate) fn preparer(self: &Arc<Self>, cle: Cle, frein: &Frein) -> Result<(), Arret> {
        let demande = self.demandes.lock().get(&cle).cloned();
        let demande = demande.ok_or(Arret::Annule)?;
        let fiche = self.fiche(&demande.id)?;
        let mut essai = 1;
        let prepare = loop {
            self.attendre_place(cle, frein, &fiche)?;
            match self.preparer_une(cle, frein, &fiche, &demande) {
                Err(Arret::Echec(e)) if e.est_passagere() && essai < ESSAIS => {
                    essai += 1;
                    self.souffler(frein)?;
                    if e.est("dossier_change") && essai == ESSAIS {
                        fiche.oublier_empreintes(&mut fiche.travail.lock());
                    }
                }
                Err(Arret::Echec(e)) if e.est("disque_plein") && self.file.reserve_occupee(cle) => {
                    self.file.phase(cle, Phase::Attente);
                    self.file.patienter(Duration::from_secs(1));
                }
                resultat => break resultat?,
            }
        };
        let Some(prepare) = prepare else {
            return Ok(());
        };
        self.prepares.lock().insert(cle, prepare);
        self.file.changer(cle, |t| {
            t.phase = Phase::Attente;
            t.prete = true;
            t.fait = 0;
            t.total = 0;
        });
        self.file.placer(Voie::Envoi, cle);
        if frein.serre() {
            return Err(Arret::Annule);
        }
        Ok(())
    }

    fn souffler(&self, frein: &Frein) -> Result<(), Arret> {
        let fin = Instant::now() + self.pause;
        while Instant::now() < fin {
            frein.verifier()?;
            std::thread::sleep(self.pause.min(Duration::from_millis(100)));
        }
        frein.verifier()
    }

    fn attendre_place(&self, cle: Cle, frein: &Frein, fiche: &Fiche) -> Result<(), Arret> {
        let taille = fiche.content().taille;
        let dossier = self.dossier_des_envois();
        fs::create_dir_all(&dossier)
            .map_err(|e| Erreur::ecriture(dossier.display().to_string(), &e))?;
        while let Err(e) = coeur::exiger_place(&dossier, taille + PLACE_LAISSEE_LIBRE) {
            frein.verifier()?;
            if !self.file.reserve_occupee(cle) {
                return Err(e.into());
            }
            self.file.patienter(Duration::from_secs(1));
        }
        Ok(())
    }

    fn preparer_une(
        self: &Arc<Self>,
        cle: Cle,
        frein: &Frein,
        fiche: &Arc<Fiche>,
        demande: &DemandeEnvoi,
    ) -> Result<Option<Prepare>, Arret> {
        frein.verifier()?;
        self.file.phase(cle, Phase::Controle);
        let mut etabli = fiche.travail.lock();
        fiche.reprendre(self.pour_reprendre())?;
        let dossier = fiche.dossier();
        let inventaire = self.file.suivre(cle, frein, |suivi| {
            fiche.inventorier(&mut etabli, &dossier, suivi)
        })?;

        self.file.phase(cle, Phase::Verification);
        if self.relire_page(cle, frein, fiche)? {
            drop(etabli);
            let version = fiche.etat.lock().base.as_ref().map(|b| b.version);
            self.file.changer(cle, |t| t.version = version);
            self.demandes.lock().remove(&cle);
            self.finir(cle, Phase::Fini, None, None);
            return Ok(None);
        }
        let contexte = self.contexte(&fiche.id);
        let content = fiche.evaluer(Ok(Lu::Complet(inventaire.clone())), &contexte);
        self.montrer(fiche);
        if fiche.etat.lock().suspens.as_ref().is_some_and(|s| s.recu) {
            return Err(erreurs::envoi_en_suspens().into());
        }
        if let Some(erreur) = content.erreur {
            return Err(erreur.into());
        }
        let (base, cochage, titre) = {
            let etat = fiche.etat.lock();
            if etat.base.is_none() {
                return Err(Erreur::jamais_compare().into());
            }
            if !etat.base_a_jour() {
                return Err(Arret::Bloque(etat.plus_recent()));
            }
            (
                etat.base.clone(),
                etat.cochage.clone(),
                content.titre_workshop.clone(),
            )
        };
        let base = base.ok_or_else(erreurs::inconnu)?;
        let selection = Selection {
            chemins: demande.chemins.as_deref(),
            cochage: &cochage,
            exclure: &demande.exclure,
        };
        let composition = composer(&base.fichiers, &inventaire, selection, contexte.options)?;
        if composition.est_vide() {
            return Err(Erreur::rien_a_publier().into());
        }
        composition.verifier_taille(&content.nom)?;
        self.exiger_accord(&Sujet::Tache(cle), || {
            let recoches = recoches(&composition.partent, &cochage);
            Ok(retenir_envoi(&composition.effets(), &recoches))
        })?;

        let en_ligne = if !composition.gma_en_ligne_requis() {
            None
        } else if let Some(gma) = gma_suffisant(fiche, &composition) {
            Some(gma)
        } else {
            let gma = self.assurer_gma(cle, frein, fiche)?;
            if !fiche.etat.lock().base_a_jour() {
                return Err(Arret::Bloque(erreurs::plus_recent(None, None)));
            }
            Some(gma)
        };
        self.file.phase(cle, Phase::Gma);
        let travail = self.nouveau_travail(&fiche.id);
        let ecrit = self.file.suivre(cle, frein, |suivi| {
            self.ecrire_gma(
                &travail,
                &titre,
                &composition,
                &inventaire,
                en_ligne.as_ref(),
                suivi,
            )
        });
        let ecrit = ecrit.inspect_err(|_| self.effacer_travail(&travail))?;
        Ok(Some(Prepare {
            travail,
            fiche: fiche.clone(),
            fichiers: ecrit.fichiers,
            taille: ecrit.taille,
            partent: composition.partent,
            restent: composition.restent,
            base,
            demande: demande.clone(),
            suspens: None,
        }))
    }

    pub(crate) fn ecrire_gma(
        &self,
        travail: &Path,
        titre: &str,
        composition: &Composition,
        inventaire: &coeur::parcours::Inventaire,
        en_ligne: Option<&Gma>,
        suivi: Suivi,
    ) -> Resultat<gma::GmaEcrit> {
        let entrees = composition.entrees(inventaire, en_ligne)?;
        let en_tete = EnTete {
            titre: titre.to_owned(),
            auteur: self.identite().nom.unwrap_or_default(),
            date: self.heure(0),
            genre: coeur::addons::genre(&inventaire.dossier).to_owned(),
        };
        gma::ecrire(
            &travail.join("contenu").join(FICHIER),
            &en_tete,
            &entrees,
            suivi,
        )
    }
}

fn gma_suffisant(fiche: &Fiche, composition: &Composition) -> Option<Gma> {
    let candidats = {
        let etat = fiche.etat.lock();
        [etat.garde.gma.clone(), etat.garde.ancien_gma.clone()]
    };
    let gardes = || {
        composition
            .pieces
            .iter()
            .filter(|p| p.cote == Cote::Workshop)
    };
    candidats
        .into_iter()
        .flatten()
        .filter(|connu| connu.est_intact())
        .filter_map(|connu| Gma::ouvrir(&connu.chemin).ok())
        .find(|gma| gardes().all(|p| gma.trouver(&p.fichier.chemin) == Some(&p.fichier)))
}
