use super::{meme_chemin, Compte, EnLigne, Local};
use crate::distants::est_un_content;
use crate::erreurs::{self, de_steam};
use crate::lectures::Annonceur;
use crate::noms::nom_du_dossier;
use crate::reconnaitre::{Chemins, Dossier};
use crate::{noms, Moteur};
use coeur::addons::addons_de;
use coeur::gma::Gma;
use coeur::regles::{par_type, Classe};
use coeur::{Erreur, Resultat};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use steam::{Atelier, Code, Details, Nature};

// ─── Le compte ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub(super) fn lire_compte(&self, anciens: &[(u64, PathBuf)]) -> Resultat<Compte> {
        let debut = Instant::now();
        let mut incomplet = false;
        let items = match self.atelier.mes_items() {
            Ok(items) => {
                self.noter_distants(&items);
                items
            }
            Err(e) if e.code == Code::SteamJeuAbsent => return Err(de_steam(&e, "")),
            Err(e) if self.atelier.etat().connecte => {
                self.journal.erreur(format!("account list: {e}"));
                incomplet = true;
                Vec::new()
            }
            Err(e) => return Err(de_steam(&e, "")),
        };
        self.chronometrer(&format!("account list, {} items", items.len()), debut);
        let mut pages: HashMap<u64, Details> = items
            .into_iter()
            .filter(est_un_content)
            .map(|d| (d.id, d))
            .collect();
        let suivis = self.toutes();
        let mut inconnus: Vec<u64> = suivis
            .iter()
            .map(|f| f.item)
            .chain(anciens.iter().map(|(id, _)| *id))
            .filter(|id| !pages.contains_key(id))
            .collect();
        inconnus.sort_unstable();
        inconnus.dedup();
        let mut supprimes = HashSet::new();
        if !inconnus.is_empty() {
            match self.atelier.details(&inconnus) {
                Ok(lus) => {
                    for d in lus {
                        if d.nature == Nature::Content {
                            pages.insert(d.id, d);
                        } else {
                            supprimes.insert(d.id);
                        }
                    }
                }
                Err(e) => {
                    self.journal.erreur(format!("titles of the links: {e}"));
                    incomplet = true;
                }
            }
        }
        let debut = Instant::now();
        let items: HashMap<u64, EnLigne> = pages
            .into_iter()
            .map(|(id, details)| {
                self.noter_images(std::slice::from_ref(&details));
                (id, self.regarder(details))
            })
            .collect();
        let sur_place = items.values().filter(|i| i.chemins.is_some()).count();
        self.chronometrer(&format!("{sur_place} online lists on this PC"), debut);
        Ok(Compte {
            items,
            supprimes,
            incomplet,
        })
    }
}

pub(super) fn compte(classe: Classe) -> bool {
    classe == Classe::Accepte
}

impl Moteur {
    fn chemins_en_ligne(&self, gma: &Path) -> Option<Chemins> {
        match Gma::ouvrir(gma) {
            Ok(gma) => Some(
                gma.fichiers()
                    .iter()
                    .filter(|f| compte(coeur::regles::classer(&f.chemin)))
                    .map(|f| f.chemin.clone())
                    .collect(),
            ),
            Err(e) => {
                self.journal.erreur(format!("{}: {e}", gma.display()));
                None
            }
        }
    }

    // ─── Les dossiers ────────────────────────────────────────────────────────────────────────────

    pub(super) fn lire_dossiers(
        &self,
        dossiers: &[String],
        arret: &AtomicBool,
    ) -> Resultat<Vec<Local>> {
        let mut chemins: Vec<PathBuf> = Vec::new();
        let mut absent = None;
        for dossier in dossiers {
            match addons_de(&noms::chemin_absolu(dossier)?) {
                Ok(addons) => {
                    for addon in addons {
                        if !chemins.iter().any(|c| meme_chemin(c, &addon)) {
                            chemins.push(addon);
                        }
                    }
                }
                Err(_) => absent = absent.or(Some(dossier)),
            }
        }
        if let (true, Some(absent)) = (chemins.is_empty(), absent) {
            return Err(erreurs::racine_absente(absent));
        }
        if chemins.is_empty() && !dossiers.is_empty() {
            return Err(Erreur::simple("pas_de_content"));
        }
        let debut = Instant::now();
        let a_lire = |c: &&PathBuf| !self.lectures.connait(c);
        let neufs = chemins.iter().filter(a_lire).count();
        self.journal
            .note(format!("reading {neufs} folders out of {}", chemins.len()));
        let annonceur = Annonceur::nouveau(&*self.sortie, chemins.len());
        let mut locaux = Vec::with_capacity(chemins.len());
        for chemin in chemins {
            if arret.load(Ordering::SeqCst) {
                break;
            }
            annonceur.commencer(&nom_du_dossier(&chemin));
            locaux.push(self.mesurer(chemin));
            annonceur.finir_un();
        }
        let fichiers: u32 = locaux.iter().map(|l| l.fichiers).sum();
        self.chronometrer(&format!("folders read, {fichiers} files"), debut);
        Ok(locaux)
    }

    fn mesurer(&self, chemin: PathBuf) -> Local {
        let lus = self.lectures.parcourir(&chemin);
        let lus = lus.as_ref().map_or(&[][..], |p| &p.fichiers);
        let suivis = || lus.iter().filter(|f| f.classe.est_suivi());
        Local {
            fichiers: suivis().count() as u32,
            taille: suivis().map(|f| f.taille).sum(),
            types: par_type(suivis().map(|f| (f.chemin.as_str(), f.taille))),
            reconnu: Dossier {
                nom: nom_du_dossier(&chemin),
                fichiers: suivis()
                    .filter(|f| compte(f.classe))
                    .map(|f| (f.chemin.clone(), f.taille))
                    .collect(),
            },
            chemin,
        }
    }

    fn regarder(&self, details: Details) -> EnLigne {
        let presence = self.atelier.presence(&details).ok();
        let gma = presence.as_ref().and_then(|p| p.chemin.as_deref());
        EnLigne {
            chemins: gma.and_then(|gma| self.chemins_en_ligne(gma)),
            presence,
            details,
        }
    }
}
