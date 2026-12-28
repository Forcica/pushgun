use super::atelier::{reprise_impossible, Atelier, Journal};
use super::preparation::verifier_cible;
use super::Geste;
use crate::disque::{self, afficher, Signature};
use crate::sauvegardes::{FichierSauve, Motif, Sauvegardes};
use crate::{Erreur, Resultat};
use std::fs::{self, File};
use std::io;
use std::path::Path;

enum Constat {
    Avant,
    Apres,
    Autre,
}

pub(super) struct Etabli<'a> {
    pub(super) atelier: &'a Atelier,
    pub(super) sauvegardes: &'a Sauvegardes,
    pub(super) fichier_base: Option<&'a Path>,
}

impl Etabli<'_> {
    pub(super) fn avancer(
        &self,
        journal: &Journal,
        signatures: Option<&[Option<Signature>]>,
    ) -> Resultat<()> {
        if signatures.is_none() {
            self.ranger(journal)?;
        }
        disque::creer_dossier(&self.atelier.anciens())?;
        for (n, geste) in journal.gestes.iter().enumerate() {
            let cible = self.atelier.dossier.join(&geste.reel);
            let ecriture = |e: io::Error| Erreur::ecriture(geste.reel.as_str(), &e);
            let vue = match signatures {
                Some(vues) => vues.get(n).copied().flatten(),
                None => fs::symlink_metadata(&cible).ok().map(|i| Signature::de(&i)),
            };
            let constat = match signatures {
                Some(_) if verifier_cible(&cible, geste)? == vue => Constat::Avant,
                Some(_) => return Err(Erreur::dossier_change(&geste.reel)),
                None => constater(&cible, geste)?,
            };
            let Some(apres) = geste.apres else {
                if let (Constat::Avant, Some(vue)) = (constat, vue) {
                    self.ecarter(n, geste, &cible, vue)?;
                }
                continue;
            };
            let nouveau = self.atelier.nouveau(n);
            match constat {
                Constat::Apres => continue,
                Constat::Autre if !nouveau.exists() => continue,
                Constat::Autre => self.mettre_de_cote(journal, geste, &cible)?,
                Constat::Avant => {}
            }
            if signatures.is_none() && disque::contenu_de(&nouveau).ok() != Some(apres) {
                return Err(Erreur::telechargement_abime().avec_chemin(geste.chemin.as_str()));
            }
            if let Some(parent) = cible.parent() {
                disque::creer_dossier(parent)?;
            }
            if let Some(vue) = vue {
                self.ecarter(n, geste, &cible, vue)?;
            }
            if !disque::placer(&nouveau, &cible).map_err(ecriture)? {
                return Err(Erreur::dossier_change(&geste.reel));
            }
        }
        for geste in journal.gestes.iter().filter(|g| g.apres.is_none()) {
            let cible = self.atelier.dossier.join(&geste.reel);
            disque::retirer_dossiers_vides(&self.atelier.dossier, cible.parent());
        }
        match (&journal.base, self.fichier_base) {
            (Some(base), Some(fichier)) => base.enregistrer(fichier),
            _ => Ok(()),
        }
    }

    fn ecarter(&self, n: usize, geste: &Geste, cible: &Path, vue: Signature) -> Resultat<()> {
        let ecriture = |e: io::Error| Erreur::ecriture(geste.reel.as_str(), &e);
        let ancien = self.atelier.ancien(n);
        disque::renommer(cible, &ancien).map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => Erreur::dossier_change(&geste.reel),
            _ => ecriture(e),
        })?;
        let infos = fs::symlink_metadata(&ancien).map_err(ecriture)?;
        if Signature::de(&infos) == vue {
            return Ok(());
        }
        disque::placer(&ancien, cible).map_err(ecriture)?;
        Err(Erreur::dossier_change(&geste.reel))
    }

    fn ranger(&self, journal: &Journal) -> Resultat<()> {
        for (n, geste) in journal.gestes.iter().enumerate() {
            let (nouveau, ancien) = (self.atelier.nouveau(n), self.atelier.ancien(n));
            let cible = self.atelier.dossier.join(&geste.reel);
            let ecriture = |e: io::Error| Erreur::ecriture(geste.reel.as_str(), &e);
            if geste.apres.is_none() || !nouveau.exists() {
                continue;
            }
            if fs::symlink_metadata(&cible).is_err() {
                if ancien.exists() {
                    disque::placer(&ancien, &cible).map_err(ecriture)?;
                }
            } else if (geste.avant.is_none() || ancien.exists())
                && matches!(constater(&cible, geste)?, Constat::Apres)
            {
                disque::supprimer(&nouveau).map_err(ecriture)?;
            }
        }
        Ok(())
    }

    pub(super) fn reculer(&self, journal: &Journal, sauvegarde: Option<&Path>) -> Resultat<()> {
        self.ranger(journal)?;
        let peut_etre_faits: Vec<(usize, &Geste)> = journal
            .gestes
            .iter()
            .enumerate()
            .rev()
            .filter(|(n, geste)| match geste.apres {
                Some(_) => !self.atelier.nouveau(*n).exists(),
                None => !self.atelier.dossier.join(&geste.reel).exists(),
            })
            .collect();
        self.atelier.vider();
        let retour = self.atelier.retour();
        disque::creer_dossier(&retour)?;
        let mut perdue = None;
        for (n, geste) in peut_etre_faits {
            let cible = self.atelier.dossier.join(&geste.reel);
            let ecriture = |e: io::Error| Erreur::ecriture(geste.reel.as_str(), &e);
            let Constat::Apres = constater(&cible, geste)? else {
                continue;
            };
            let Some(avant) = geste.avant else {
                disque::supprimer(&cible).map_err(ecriture)?;
                continue;
            };
            let ancien = self.atelier.ancien(n);
            if disque::contenu_de(&ancien).ok() == Some(avant) {
                if let Some(parent) = cible.parent() {
                    disque::creer_dossier(parent)?;
                }
                disque::renommer(&ancien, &cible).map_err(ecriture)?;
                continue;
            }
            let copie = sauvegarde.map(|s| s.join(&geste.reel)).unwrap_or_default();
            let mut flux = match File::open(&copie) {
                Ok(flux) => flux,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    perdue = Some(copie);
                    continue;
                }
                Err(e) => return Err(Erreur::lecture(afficher(&copie), &e)),
            };
            let provisoire = retour.join(n.to_string());
            let lu = disque::copier(&mut flux, &provisoire, &|_| Ok(()), &geste.reel)?;
            if lu != avant {
                perdue = Some(copie);
                continue;
            }
            if let Some(parent) = cible.parent() {
                disque::creer_dossier(parent)?;
            }
            disque::renommer(&provisoire, &cible).map_err(ecriture)?;
        }
        for dossier in journal.dossiers_crees.iter().rev() {
            let _ = fs::remove_dir(self.atelier.dossier.join(dossier));
        }
        perdue.map_or(Ok(()), |copie| Err(reprise_impossible(&afficher(&copie))))
    }

    fn mettre_de_cote(&self, journal: &Journal, geste: &Geste, cible: &Path) -> Resultat<()> {
        if !cible.exists() {
            return Ok(());
        }
        let Journal { id, nom, .. } = journal;
        let mut ebauche = self.sauvegardes.commencer(id, nom, Motif::Reprise, None)?;
        let contenu = ebauche.copier(cible, &geste.reel, &|_| Ok(()))?;
        let (chemin, reel) = (geste.chemin.clone(), geste.reel.clone());
        ebauche.finir(vec![FichierSauve {
            chemin,
            reel,
            contenu,
        }])
    }
}

fn constater(cible: &Path, geste: &Geste) -> Resultat<Constat> {
    let present = match disque::contenu_de(cible) {
        Ok(contenu) => Some(contenu),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(Erreur::lecture(geste.reel.as_str(), &e)),
    };
    Ok(if present == geste.apres {
        Constat::Apres
    } else if present == geste.avant {
        Constat::Avant
    } else {
        Constat::Autre
    })
}
