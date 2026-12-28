use crate::fiche::Fiche;
use crate::Moteur;
use coeur::apercu::{apercevoir, Apercu, Lieu, SON_MAX};
use coeur::gma::Gma;
use coeur::parcours::Inventaire;
use coeur::types::{ApercuModele, Cote, FichierSignale, GenreApercu, Materiau};
use coeur::{regles, Erreur, Resultat};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const CACHE_MAX: u64 = 200_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct ApercuPret {
    pub genre: GenreApercu,
    pub fichier: Option<PathBuf>,
    pub texte: Option<String>,
    pub largeur: Option<u32>,
    pub hauteur: Option<u32>,
    pub format: Option<String>,
    pub duree: Option<f64>,
    pub frequence: Option<u32>,
    pub onde: Option<Vec<f32>>,
    pub modele: Option<ApercuModele>,
}

impl ApercuPret {
    fn de(genre: GenreApercu) -> Self {
        ApercuPret {
            genre,
            fichier: None,
            texte: None,
            largeur: None,
            hauteur: None,
            format: None,
            duree: None,
            frequence: None,
            onde: None,
            modele: None,
        }
    }
}

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn dossier_des_apercus(&self) -> PathBuf {
        self.donnees.join("apercus")
    }

    pub fn apercu(&self, id: &str, chemin: &str, cote: Cote) -> Resultat<ApercuPret> {
        regles::verifier_chemin(chemin)
            .map_err(|refus| Erreur::inattendu(refus.raison()).avec_chemin(chemin))?;
        if let Some(groupe) = regles::groupe(chemin) {
            return self.apercu_du_modele(id, groupe, cote);
        }
        match cote {
            Cote::Dossier => {
                let fiche = self.fiche(id)?;
                let fichier = fichier_reel(&fiche, chemin)?;
                let infos = fs::metadata(&fichier).map_err(|e| Erreur::lecture(chemin, &e))?;
                let marque = (id, chemin, infos.len(), infos.modified().ok());
                self.preparer_apercu(chemin, Lieu::Disque(&fichier), &marque)
            }
            Cote::Workshop => {
                let gma = self.ouvrir_en_ligne(id, chemin)?;
                let contenu = gma.trouver(chemin).map(|f| f.contenu());
                self.preparer_apercu(chemin, Lieu::Gma(&gma), &(id, chemin, contenu))
            }
        }
    }

    fn apercu_du_modele(&self, id: &str, groupe: &str, cote: Cote) -> Resultat<ApercuPret> {
        let chemin = format!("{groupe}.mdl");
        let du_groupe = |chemin: &str| regles::groupe(chemin) == Some(groupe);
        let signaler = |chemin: &str, taille| FichierSignale {
            chemin: chemin.to_owned(),
            taille,
        };
        let mut lieux = Vec::new();
        let (lu, mut fichiers) = match cote {
            Cote::Dossier => {
                let fiche = &*self.fiche(id)?;
                let fichier = fichier_reel(fiche, &chemin)?;
                if !fichier.is_file() {
                    return Ok(ApercuPret::de(GenreApercu::Aucun));
                }
                let ici = OuChercher::dossier(fiche);
                let suivis = ici.inventaire().map_or(&[][..], |i| &i.suivis);
                let fichiers: Vec<_> = suivis
                    .iter()
                    .filter(|(f, _)| du_groupe(&f.chemin))
                    .map(|(f, _)| signaler(&f.chemin, f.taille))
                    .collect();
                lieux.push(ici);
                (apercevoir(&chemin, Lieu::Disque(&fichier))?, fichiers)
            }
            Cote::Workshop => {
                let gma = self.ouvrir_en_ligne(id, &chemin)?;
                if gma.trouver(&chemin).is_none() {
                    return Ok(ApercuPret::de(GenreApercu::Aucun));
                }
                let liste = gma.fichiers().iter();
                let fichiers = liste
                    .filter(|f| du_groupe(&f.chemin))
                    .map(|f| signaler(&f.chemin, f.taille))
                    .collect();
                let lu = apercevoir(&chemin, Lieu::Gma(&gma))?;
                lieux.push(OuChercher::en_ligne(id, gma));
                (lu, fichiers)
            }
        };
        fichiers.sort_by(|a, b| (b.taille, &a.chemin).cmp(&(a.taille, &b.chemin)));
        let Apercu::Modele(lu) = lu else {
            return Ok(ApercuPret::de(GenreApercu::Aucun));
        };
        let autres = self.toutes().into_iter().filter(|f| f.id != id);
        lieux.extend(autres.map(|f| OuChercher::dossier(&f)));
        let format = lu.as_ref().map(|m| format!("MDL {}", m.version));
        let materiaux = lu.map_or_else(Vec::new, |m| m.materiaux);
        Ok(ApercuPret {
            format,
            modele: Some(ApercuModele {
                fichiers,
                materiaux: materiaux
                    .iter()
                    .filter_map(|possibles| chercher(possibles, &lieux))
                    .collect(),
            }),
            ..ApercuPret::de(GenreApercu::Modele)
        })
    }

    pub(crate) fn ouvrir_en_ligne(&self, id: &str, chemin: &str) -> Resultat<Gma> {
        let fiche = self.fiche(id);
        let connu = fiche
            .as_ref()
            .ok()
            .and_then(|f| f.etat.lock().gma().cloned());
        if let Some(connu) = connu {
            return Gma::ouvrir(&connu.chemin);
        }
        if let Some(gma) = self.gma_d_une_collection(id)? {
            return Ok(gma);
        }
        fiche?;
        Err(Erreur::inattendu("the online version is not on this PC").avec_chemin(chemin))
    }

    fn preparer_apercu(
        &self,
        chemin: &str,
        lieu: Lieu,
        marque: &impl Hash,
    ) -> Resultat<ApercuPret> {
        let mut empreinte = DefaultHasher::new();
        marque.hash(&mut empreinte);
        let nom = format!("{:016x}", empreinte.finish());
        let dossier = self.dossier_des_apercus();
        let apercu = apercevoir(chemin, lieu)?;
        let genre = apercu.genre();
        Ok(match apercu {
            Apercu::Aucun | Apercu::Modele(_) => ApercuPret::de(genre),
            Apercu::Texte { texte, complet } => ApercuPret {
                texte: Some(if complet { texte } else { texte + "\n…" }),
                ..ApercuPret::de(genre)
            },
            Apercu::Texture {
                largeur,
                hauteur,
                format,
            } => ApercuPret {
                largeur: Some(largeur),
                hauteur: Some(hauteur),
                format: Some(format),
                ..ApercuPret::de(genre)
            },
            Apercu::Image(image) => {
                let fin = if image.mime == "image/jpeg" {
                    "jpg"
                } else {
                    "png"
                };
                let fichier = dossier.join(format!("{nom}.{fin}"));
                deposer(&fichier, |vers| fs::write(vers, &image.octets))?;
                ApercuPret {
                    fichier: Some(fichier),
                    largeur: Some(image.largeur),
                    hauteur: Some(image.hauteur),
                    format: Some(image.format),
                    ..ApercuPret::de(genre)
                }
            }
            Apercu::Son(son) => {
                let fin = chemin.rsplit_once('.').map_or("wav", |(_, fin)| fin);
                let fichier = dossier.join(format!("{nom}.{fin}"));
                match lieu {
                    Lieu::Disque(source) => {
                        if fs::metadata(source).is_ok_and(|m| m.len() > SON_MAX) {
                            return Ok(ApercuPret::de(GenreApercu::Aucun));
                        }
                        deposer(&fichier, |vers| fs::copy(source, vers).map(|_| ()))?;
                    }
                    Lieu::Gma(gma) => match gma.lire(chemin, SON_MAX)? {
                        Some(octets) => deposer(&fichier, |vers| fs::write(vers, octets))?,
                        None => return Ok(ApercuPret::de(GenreApercu::Aucun)),
                    },
                }
                ApercuPret {
                    fichier: Some(fichier),
                    format: Some(son.format.to_owned()),
                    duree: son.duree,
                    frequence: son.frequence,
                    onde: son.onde,
                    ..ApercuPret::de(genre)
                }
            }
        })
        .inspect(|_| borner(&dossier, CACHE_MAX))
    }

    pub(crate) fn vider_apercus(&self) {
        let _ = fs::remove_dir_all(self.dossier_des_apercus());
        let _ = fs::create_dir_all(self.dossier_des_apercus());
    }
}

// ─── Les matériaux d'un modèle ───────────────────────────────────────────────────────────────────

struct OuChercher {
    id: String,
    contenu: Contenu,
}

enum Contenu {
    Inventaire(Arc<Inventaire>),
    Disque(PathBuf),
    EnLigne(Gma),
}

impl OuChercher {
    fn dossier(fiche: &Fiche) -> Self {
        OuChercher {
            id: fiche.id.clone(),
            contenu: match fiche.derniere_comparaison() {
                Some((inventaire, _)) => Contenu::Inventaire(inventaire),
                None => Contenu::Disque(fiche.dossier()),
            },
        }
    }

    fn en_ligne(id: &str, gma: Gma) -> Self {
        OuChercher {
            id: id.to_owned(),
            contenu: Contenu::EnLigne(gma),
        }
    }

    fn inventaire(&self) -> Option<&Inventaire> {
        match &self.contenu {
            Contenu::Inventaire(inventaire) => Some(inventaire),
            _ => None,
        }
    }

    fn contient(&self, chemin: &str) -> bool {
        match &self.contenu {
            Contenu::Inventaire(inventaire) => inventaire.trouver(chemin).is_some(),
            Contenu::Disque(dossier) => dossier.join(chemin).is_file(),
            Contenu::EnLigne(gma) => gma.trouver(chemin).is_some(),
        }
    }
}

fn chercher(possibles: &[String], lieux: &[OuChercher]) -> Option<Materiau> {
    let trouve = lieux.iter().find_map(|ici| {
        let chemin = possibles.iter().find(|chemin| ici.contient(chemin))?;
        Some(Materiau {
            chemin: chemin.clone(),
            dans: Some(ici.id.clone()),
        })
    });
    trouve.or_else(|| {
        Some(Materiau {
            chemin: possibles.first()?.clone(),
            dans: None,
        })
    })
}

// ─── Fichiers ────────────────────────────────────────────────────────────────────────────────────

fn fichier_reel(fiche: &Fiche, chemin: &str) -> Resultat<PathBuf> {
    let reel = fiche.derniere_comparaison().and_then(|(inventaire, _)| {
        let (fichier, _) = inventaire.trouver(chemin)?;
        Some(fichier.reel.clone())
    });
    fichier_reel_dans(&fiche.dossier(), reel.as_deref().unwrap_or(chemin), chemin)
}

pub(crate) fn fichier_reel_dans(dossier: &Path, reel: &str, chemin: &str) -> Resultat<PathBuf> {
    let fichier = dossier.join(reel);
    match (dossier.canonicalize(), fichier.canonicalize()) {
        (Ok(racine), Ok(vrai)) if !vrai.starts_with(&racine) => {
            Err(Erreur::simple("lien").avec_chemin(chemin))
        }
        _ => Ok(fichier),
    }
}

pub(crate) fn deposer(
    fichier: &Path,
    ecrire: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Resultat<()> {
    if fichier.exists() {
        return Ok(());
    }
    let erreur = |e: std::io::Error| Erreur::ecriture(fichier.display().to_string(), &e);
    if let Some(dossier) = fichier.parent() {
        fs::create_dir_all(dossier).map_err(erreur)?;
    }
    let provisoire = fichier.with_extension(format!("{:?}", std::thread::current().id()));
    ecrire(&provisoire)
        .and_then(|()| fs::rename(&provisoire, fichier))
        .inspect_err(|_| {
            let _ = fs::remove_file(&provisoire);
        })
        .map_err(erreur)
}

pub(crate) fn borner(dossier: &Path, max: u64) {
    let Ok(entrees) = fs::read_dir(dossier) else {
        return;
    };
    let mut fichiers: Vec<(SystemTime, u64, PathBuf)> = entrees
        .flatten()
        .filter_map(|e| {
            let infos = e.metadata().ok()?;
            Some((infos.modified().ok()?, infos.len(), e.path()))
        })
        .collect();
    let mut total: u64 = fichiers.iter().map(|f| f.1).sum();
    fichiers.sort();
    let anciens = fichiers.len().saturating_sub(8);
    for (_, taille, chemin) in fichiers.into_iter().take(anciens) {
        if total <= max {
            break;
        }
        if fs::remove_file(chemin).is_ok() {
            total = total.saturating_sub(taille);
        }
    }
}
