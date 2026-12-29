use super::suspens::Suspens;
use super::{maintenant, Prepare};
use crate::erreurs::{arret_de_steam, Arret};
use crate::fiche::{EtatFiche, Fiche};
use crate::file::{Annonce, Cle, Frein};
use crate::Moteur;
use coeur::envoi::Composition;
use coeur::etat::Base;
use coeur::types::Phase;
use coeur::version::{EnLigne, Metadonnees, Publication as Version};
use coeur::Suivi;
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Instant;
use steam::{publier_avec_reprises, Atelier, Code, Droit, Envoi, ErreurSteam, Etape, PhaseSteam};

#[derive(Default)]
pub(crate) struct Mesure {
    pub envoyes: u64,
    total: u64,
    commence: bool,
}

impl Moteur {
    pub(crate) fn envoyer(self: &Arc<Self>, cle: Cle, frein: &Frein) -> Result<(), Arret> {
        let prepare = self.prepares.lock().get(&cle).cloned();
        let prepare = prepare.ok_or(Arret::Annule)?;
        let fiche = &prepare.fiche;
        let nom = fiche.nom();
        let _seul = self.envoi.lock();
        frein.verifier()?;
        self.file.changer(cle, |t| {
            t.phase = Phase::Verification;
            t.prete = false;
        });
        let suspens = match &prepare.suspens {
            Some(suspens) => suspens.clone(),
            None => {
                exiger_la_base(&fiche.etat.lock(), &prepare.base)?;
                self.verifier_retraits(&prepare)?;
                self.engager(&prepare)?
            }
        };
        let envoi = Envoi {
            id: fiche.item,
            dossier: prepare.contenu(),
            note: prepare.demande.note.clone(),
            metadonnees: suspens.metadonnees.clone(),
            maj_le_attendue: Some(suspens.maj_le_avant),
            metadonnees_attendues: suspens.metadonnees_avant.clone(),
        };
        self.file
            .changer(cle, |t| t.version = Some(suspens.version));
        self.journal.note(format!(
            "upload of {nom}, version {}, {} bytes",
            suspens.version, suspens.taille
        ));
        let debut = Instant::now();
        let mesure = Mutex::new(Mesure::default());
        let resultat = publier_avec_reprises(
            &self.atelier,
            &envoi,
            &self.politique,
            &frein.steam,
            &mut |etape| self.suivre_envoi(cle, &etape, &mesure),
        );
        let publication = match resultat {
            Ok(publication) => publication,
            Err(e) => return Err(self.envoi_rate(cle, &prepare, suspens, &e)),
        };
        let suspens = suspens.recu(&publication);
        let duree = debut.elapsed().as_millis() as u64;
        let mesure = mesure.into_inner();
        self.file.changer(cle, |t| {
            t.envoyes = Some(mesure.envoyes);
            t.duree_ms = Some(duree);
        });
        let erreur = self.conclure_envoi(cle, fiche, &suspens, &publication)?;
        let retrait = self.revoir_retraits(&prepare);
        let erreur = match erreur {
            Some(e) if e.code.starts_with("envoi_recouvrant") => Some(e),
            autre => retrait.or(autre),
        };
        let annonce = Annonce {
            id: fiche.id.clone(),
            nom: fiche.nom(),
            version: suspens.version,
            fichiers: suspens.partent.len(),
            note: prepare.demande.note.clone(),
            discord: prepare.demande.discord,
        };
        self.oublier_tache(cle);
        self.noter_ma_version(&fiche.id, suspens.version);
        self.finir(cle, Phase::Fini, erreur, Some(annonce));
        Ok(())
    }

    fn engager(&self, prepare: &Prepare) -> Result<Suspens, Arret> {
        let steam = self.identite();
        let (fiche_en_ligne, metadonnees_avant, hors_outil, titre) = {
            let etat = prepare.fiche.etat.lock();
            exiger_la_base(&etat, &prepare.base)?;
            let en_ligne = etat.garde.en_ligne.as_ref();
            (
                en_ligne.and_then(|l| l.fiche()),
                en_ligne.map(|l| l.metadonnees.clone().unwrap_or_default()),
                etat.hors_outil(),
                etat.content.titre_workshop.clone(),
            )
        };
        let en_ligne = EnLigne {
            metadonnees: fiche_en_ligne.as_ref(),
            maj_le: prepare.base.maj_le,
            hors_outil,
        };
        let comptes = Composition {
            partent: prepare.partent.clone(),
            ..Composition::default()
        }
        .comptes();
        let date = self.heure(prepare.base.maj_le);
        let steam_id = steam.steam_id.unwrap_or_default().to_string();
        let auteur = steam.nom.as_deref().unwrap_or_default();
        let mut metadonnees = Metadonnees::suivantes(
            en_ligne,
            Some(&prepare.base),
            Version {
                steam_id: &steam_id,
                auteur,
                date,
                note: &prepare.demande.note,
                comptes,
                fichiers: &prepare.fichiers,
            },
        );
        let annoncee = prepare.demande.discord && self.webhook_de(&prepare.fiche.id).is_some();
        if let Some(passage) = metadonnees.historique.first_mut() {
            passage.annoncee = annoncee;
        }
        metadonnees.partage =
            self.partager(&prepare.fiche, fiche_en_ligne.as_ref(), (&steam_id, auteur));
        let suspens = Suspens {
            id: Some(prepare.fiche.id.clone()),
            dossier: prepare.fiche.dossier(),
            titre,
            version: metadonnees.version,
            metadonnees: metadonnees.ecrire(),
            maj_le_avant: prepare.base.maj_le,
            metadonnees_avant,
            fichiers: prepare.fichiers.clone(),
            partent: prepare.partent.clone(),
            restent: prepare.restent.clone(),
            taille: prepare.taille,
            en_doute_depuis: maintenant(),
            travail: prepare.travail.clone(),
            recu: false,
            envoye_le: None,
            creation: None,
        };
        suspens.ecrire()?;
        Ok(suspens)
    }

    pub(crate) fn suivre_envoi(&self, cle: Cle, etape: &Etape, mesure: &Mutex<Mesure>) {
        let mut mesure = mesure.lock();
        self.file.changer(cle, |t| match etape {
            Etape::Avancement(a) => {
                t.phase = Phase::Steam;
                t.annulable = false;
                match a.phase {
                    PhaseSteam::Envoi => {
                        mesure.commence = true;
                        mesure.envoyes = mesure.envoyes.max(a.fait);
                        mesure.total = a.total;
                        t.fait = a.fait;
                        t.total = a.total;
                    }
                    PhaseSteam::Apercu | PhaseSteam::Validation | PhaseSteam::Relecture => {
                        mesure.envoyes = mesure.envoyes.max(mesure.total);
                        t.fait = mesure.total;
                        t.total = mesure.total;
                    }
                    _ => {
                        t.fait = 0;
                        t.total = 0;
                    }
                }
            }
            Etape::Attente { essai, erreur, .. } => {
                t.essai = *essai;
                t.fait = 0;
                t.total = 0;
                t.annulable = !erreur.incertain;
                mesure.commence = erreur.incertain;
            }
            Etape::EnPause(_) => {
                t.phase = Phase::Attente;
                t.fait = 0;
                t.total = 0;
                t.annulable = !mesure.commence;
            }
            Etape::Verification => {
                t.phase = Phase::Verification;
                t.annulable = false;
            }
        });
    }

    fn envoi_rate(&self, cle: Cle, prepare: &Prepare, suspens: Suspens, e: &ErreurSteam) -> Arret {
        let fiche = &prepare.fiche;
        let nom = fiche.nom();
        self.journal.erreur(format!(
            "upload of {nom}: {}, Steam result {:?}, uncertain {}, {}",
            e.code,
            e.numero,
            e.incertain,
            e.technique.as_deref().unwrap_or_default()
        ));
        if e.incertain {
            let suspens = Suspens {
                en_doute_depuis: maintenant(),
                ..suspens
            };
            fiche.etat.lock().suspens = Some(suspens.clone());
            if let Some(p) = self.prepares.lock().get_mut(&cle) {
                p.suspens = Some(suspens);
            }
        } else {
            self.file.changer(cle, |t| t.annulable = true);
        }
        if e.code == Code::PlusRecent {
            if let Some(details) = &e.en_ligne {
                fiche.retenir_page(self.nouvelle_demande());
                self.noter_en_ligne(fiche, details);
            }
            self.actualiser(fiche, &mut fiche.travail.lock(), Suivi::muet());
            let etat = fiche.etat.lock();
            return Arret::Bloque(etat.plus_recent());
        }
        if e.code == Code::SteamAcces {
            self.noter_refus(fiche);
        }
        let arret = arret_de_steam(e, &nom);
        if matches!(arret, Arret::SteamAbsent) {
            self.file.changer(cle, |t| t.prete = true);
        }
        arret
    }

    fn noter_refus(&self, fiche: &Fiche) {
        let Some(compte) = self.identite().steam_id else {
            return;
        };
        let droit = self.atelier.droit(fiche.item).ok();
        if droit.is_some_and(Droit::permet_de_publier) {
            return;
        }
        fiche
            .etat
            .lock()
            .garde
            .refus
            .insert(compte.to_string(), droit);
        self.actualiser(fiche, &mut fiche.travail.lock(), Suivi::muet());
    }
}

fn exiger_la_base(etat: &EtatFiche, base: &Base) -> Result<(), Arret> {
    if etat.est_en_ligne(base) {
        Ok(())
    } else {
        Err(Arret::Bloque(etat.plus_recent()))
    }
}
