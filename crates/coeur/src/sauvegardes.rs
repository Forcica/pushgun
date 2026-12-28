use crate::application::{appliquer, Demande, Geste};
use crate::disque::{self, afficher};
use crate::parcours::Inventaire;
use crate::regles;
use crate::types::{Contenu, Id};
use crate::{Erreur, Resultat, Suivi};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

const FICHE: &str = ".sauvegarde.json";
const FORMAT: u32 = 1;
const JOUR: u64 = 24 * 3600;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motif {
    Recuperation,
    Restauration,
    Reprise,
    Retrait,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FichierSauve {
    pub chemin: String,
    pub reel: String,
    #[serde(flatten)]
    pub contenu: Contenu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sauvegarde {
    pub dossier: PathBuf,
    pub id: Id,
    pub nom: String,
    pub date: u64,
    pub motif: Motif,
    pub version: Option<u32>,
    pub fichiers: Vec<FichierSauve>,
}

#[derive(Serialize, Deserialize)]
struct Fiche {
    format: u32,
    complete: bool,
    id: Id,
    nom: String,
    date: u64,
    motif: Motif,
    version: Option<u32>,
    fichiers: Vec<FichierSauve>,
}

// ─── Sauvegardes ─────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Sauvegardes {
    racine: PathBuf,
}

impl Sauvegardes {
    pub fn dans(racine: &Path) -> Self {
        Self {
            racine: disque::absolu(racine),
        }
    }

    pub fn racine(&self) -> &Path {
        &self.racine
    }

    pub fn liste(&self, id: &str) -> Resultat<Vec<Sauvegarde>> {
        let mut liste: Vec<_> = self.toutes()?.into_iter().filter(|s| s.id == id).collect();
        liste.sort_by(|a, b| (b.date, &b.dossier).cmp(&(a.date, &a.dossier)));
        Ok(liste)
    }

    pub fn purger(&self, jours: u32) -> Resultat<usize> {
        self.purger_au(jours, disque::maintenant())
    }

    fn purger_au(&self, jours: u32, maintenant: u64) -> Resultat<usize> {
        if jours == 0 {
            return Ok(0);
        }
        let limite = maintenant.saturating_sub(u64::from(jours) * JOUR);
        let mut toutes = self.toutes()?;
        toutes.sort_by(|a, b| (&a.id, b.date, &b.dossier).cmp(&(&b.id, a.date, &a.dossier)));
        let mut supprimees = 0;
        let mut precedent: Option<&str> = None;
        for sauvegarde in &toutes {
            let plus_recente = precedent != Some(&sauvegarde.id);
            precedent = Some(&sauvegarde.id);
            if !plus_recente && sauvegarde.date < limite {
                self.effacer(&sauvegarde.dossier)?;
                supprimees += 1;
            }
        }
        for (dossier, fiche) in self.fiches()? {
            if !fiche.complete && fiche.date < maintenant.saturating_sub(JOUR) {
                self.effacer(&dossier)?;
            }
        }
        Ok(supprimees)
    }

    pub fn restaurer(
        &self,
        sauvegarde: &Sauvegarde,
        inventaire: &Inventaire,
        chemins: Option<&[String]>,
        suivi: Suivi,
    ) -> Resultat<usize> {
        inventaire.exiger_complet()?;
        let mut gestes = Vec::new();
        for f in &sauvegarde.fichiers {
            if chemins.is_some_and(|c| !c.contains(&f.chemin)) {
                continue;
            }
            let local = inventaire.trouver(&f.chemin);
            let avant = match local {
                Some((_, contenu)) => Some(*contenu),
                None => inventaire.lire_exclu(&f.chemin, &f.reel)?,
            };
            if avant != Some(f.contenu) {
                gestes.push(Geste {
                    chemin: f.chemin.clone(),
                    reel: local.map_or(&f.reel, |(local, _)| &local.reel).clone(),
                    avant,
                    apres: Some(f.contenu),
                });
            }
        }
        let remis = gestes.len();
        let deposer = |geste: &Geste, vers: &Path, compte: &dyn Fn(u64) -> Resultat<()>| {
            let source = sauvegarde
                .fichiers
                .iter()
                .find(|f| f.chemin == geste.chemin);
            let source = source
                .map(|f| sauvegarde.dossier.join(&f.reel))
                .unwrap_or_default();
            let mut flux =
                File::open(&source).map_err(|e| Erreur::lecture(afficher(&source), &e))?;
            disque::copier(&mut flux, vers, compte, &geste.chemin)
        };
        appliquer(
            Demande {
                dossier: &inventaire.dossier,
                id: &sauvegarde.id,
                nom: &sauvegarde.nom,
                gestes,
                deposer: &deposer,
                sauvegardes: self,
                motif: Motif::Restauration,
                version: None,
                base: None,
            },
            suivi,
        )?;
        Ok(remis)
    }

    fn toutes(&self) -> Resultat<Vec<Sauvegarde>> {
        Ok(self
            .fiches()?
            .into_iter()
            .filter(|(_, fiche)| fiche.complete)
            .map(|(dossier, fiche)| Sauvegarde {
                dossier,
                id: fiche.id,
                nom: fiche.nom,
                date: fiche.date,
                motif: fiche.motif,
                version: fiche.version,
                fichiers: fiche.fichiers,
            })
            .collect())
    }

    fn fiches(&self) -> Resultat<Vec<(PathBuf, Fiche)>> {
        let mut fiches = Vec::new();
        for date in sous_dossiers(&self.racine)? {
            for dossier in sous_dossiers(&date)? {
                let lue = fs::read(dossier.join(FICHE))
                    .ok()
                    .and_then(|octets| serde_json::from_slice::<Fiche>(&octets).ok())
                    .filter(|fiche| {
                        fiche.format == FORMAT
                            && fiche.fichiers.iter().all(|f| {
                                regles::verifier_chemin(&f.reel).is_ok()
                                    && regles::normaliser(&f.reel) == f.chemin
                            })
                    });
                if let Some(fiche) = lue {
                    fiches.push((dossier, fiche));
                }
            }
        }
        Ok(fiches)
    }

    fn effacer(&self, dossier: &Path) -> Resultat<()> {
        fs::remove_dir_all(dossier).map_err(|e| Erreur::ecriture(afficher(dossier), &e))?;
        disque::retirer_dossiers_vides(&self.racine, dossier.parent());
        Ok(())
    }

    pub(crate) fn retrouver(&self, relatif: &str) -> Option<PathBuf> {
        let chemin = Path::new(relatif);
        let sur = chemin
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        (sur && !relatif.is_empty()).then(|| self.racine.join(chemin))
    }

    pub(crate) fn commencer(
        &self,
        id: &str,
        nom: &str,
        motif: Motif,
        version: Option<u32>,
    ) -> Resultat<Ebauche<'_>> {
        let instant = chrono::Local::now();
        let date = self
            .racine
            .join(instant.format("%Y-%m-%d %Hh%Mm%S").to_string());
        disque::creer_dossier(&date)?;
        let propre = nom_de_dossier(nom, id);
        for rang in 1..1000 {
            let dossier = match rang {
                1 => date.join(&propre),
                n => date.join(format!("{propre} ({n})")),
            };
            match fs::create_dir(&dossier) {
                Ok(()) => {
                    let fiche = Fiche {
                        format: FORMAT,
                        complete: false,
                        id: id.to_owned(),
                        nom: nom.to_owned(),
                        date: disque::maintenant(),
                        motif,
                        version,
                        fichiers: vec![],
                    };
                    let ebauche = Ebauche {
                        sauvegardes: self,
                        dossier,
                        fiche,
                    };
                    ebauche.ecrire_fiche()?;
                    return Ok(ebauche);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(Erreur::ecriture(afficher(&dossier), &e)),
            }
        }
        Err(Erreur::inattendu("too many backups in the same second"))
    }
}

// ─── Sauvegarde en cours ─────────────────────────────────────────────────────────────────────────

pub(crate) struct Ebauche<'a> {
    sauvegardes: &'a Sauvegardes,
    dossier: PathBuf,
    fiche: Fiche,
}

impl Ebauche<'_> {
    pub(crate) fn dossier(&self) -> &Path {
        &self.dossier
    }

    pub(crate) fn relatif(&self) -> String {
        afficher(
            self.dossier
                .strip_prefix(&self.sauvegardes.racine)
                .unwrap_or(&self.dossier),
        )
    }

    pub(crate) fn copier(
        &self,
        source: &Path,
        reel: &str,
        compte: &dyn Fn(u64) -> Resultat<()>,
    ) -> Resultat<Contenu> {
        let vers = self.dossier.join(reel);
        if let Some(parent) = vers.parent() {
            disque::creer_dossier(parent)?;
        }
        let mut flux = File::open(source).map_err(|e| Erreur::lecture(reel, &e))?;
        disque::copier(&mut flux, &vers, compte, reel)
    }

    pub(crate) fn finir(&mut self, fichiers: Vec<FichierSauve>) -> Resultat<()> {
        self.fiche.fichiers = fichiers;
        self.fiche.complete = true;
        self.ecrire_fiche()
    }

    pub(crate) fn abandonner(self) {
        let _ = self.sauvegardes.effacer(&self.dossier);
    }

    fn ecrire_fiche(&self) -> Resultat<()> {
        let octets =
            serde_json::to_vec(&self.fiche).map_err(|e| Erreur::inattendu(e.to_string()))?;
        disque::ecrire_atomique(&self.dossier.join(FICHE), &octets)
    }
}

// ─── Dossiers ────────────────────────────────────────────────────────────────────────────────────

fn sous_dossiers(dossier: &Path) -> Resultat<Vec<PathBuf>> {
    let lecture = |e: io::Error| Erreur::lecture(afficher(dossier), &e);
    let entrees = match fs::read_dir(dossier) {
        Ok(entrees) => entrees,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(lecture(e)),
    };
    let mut trouves = Vec::new();
    for entree in entrees {
        let entree = entree.map_err(lecture)?;
        if entree.file_type().map_err(lecture)?.is_dir() {
            trouves.push(entree.path());
        }
    }
    Ok(trouves)
}

fn nom_de_dossier(nom: &str, id: &str) -> String {
    let nettoyer = |texte: &str| {
        let propre: String = texte
            .chars()
            .take(80)
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
                c if c.is_control() => ' ',
                c => c,
            })
            .collect();
        propre.trim_matches([' ', '.']).to_owned()
    };
    [nettoyer(nom), nettoyer(id)]
        .into_iter()
        .find(|n| regles::verifier_chemin(n).is_ok())
        .unwrap_or_else(|| "Content".to_owned())
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{photo, poser, Bac};
    use crate::parcours::{inventorier, Cache};

    fn sauver(s: &Sauvegardes, bac: &Bac, id: &str, nom: &str, date: u64) -> PathBuf {
        poser(&bac.chemin("p"), "lua/A.lua", b"abc");
        let mut e = s.commencer(id, nom, Motif::Recuperation, Some(4)).unwrap();
        e.fiche.date = date;
        let contenu = e
            .copier(&bac.chemin("p/lua/A.lua"), "lua/A.lua", &|_| Ok(()))
            .unwrap();
        let sauve = FichierSauve {
            chemin: "lua/a.lua".into(),
            reel: "lua/A.lua".into(),
            contenu,
        };
        e.finir(vec![sauve]).unwrap();
        e.dossier.clone()
    }

    #[test]
    fn rangement_lisible() {
        let bac = Bac::nouveau();
        let s = Sauvegardes::dans(&bac.chemin("s"));
        assert!(s.liste("5").unwrap().is_empty());
        let un = sauver(&s, &bac, "5", "Mur: Pierre / Toit?", 10);
        let deux = sauver(&s, &bac, "5", "Mur: Pierre / Toit?", 20);
        assert_ne!(un, deux);
        assert!(un.join("lua/A.lua").is_file());
        assert_eq!(un.file_name().unwrap(), "Mur  Pierre   Toit");
        assert_eq!(un.parent().unwrap().parent().unwrap(), s.racine());
        let liste = s.liste("5").unwrap();
        assert_eq!(liste.iter().map(|s| s.date).collect::<Vec<_>>(), [20, 10]);
        assert_eq!(
            (liste[0].version, liste[0].fichiers[0].contenu.taille),
            (Some(4), 3)
        );
        assert!(s.liste("6").unwrap().is_empty());
        assert_eq!(nom_de_dossier("con", "42"), "42");
        assert_eq!(nom_de_dossier("..", ":"), "Content");
    }

    #[test]
    fn purge() {
        let bac = Bac::nouveau();
        let s = Sauvegardes::dans(&bac.chemin("s"));
        let maintenant = 100 * JOUR;
        for (id, jour) in [
            ("5", 10),
            ("5", 20),
            ("5", 95),
            ("6", 1),
            ("7", 2),
            ("7", 3),
        ] {
            sauver(&s, &bac, id, id, jour * JOUR);
        }
        let illisible = sauver(&s, &bac, "8", "8", JOUR);
        fs::write(illisible.join(FICHE), b"{").unwrap();
        let mut ebauche = s.commencer("9", "9", Motif::Recuperation, None).unwrap();
        ebauche.fiche.date = JOUR;
        ebauche.ecrire_fiche().unwrap();
        let coupee = ebauche.dossier.clone();

        assert_eq!(s.purger_au(0, maintenant).unwrap(), 0);
        assert_eq!(s.purger_au(30, maintenant).unwrap(), 3);
        let dates = |id| {
            s.liste(id)
                .unwrap()
                .iter()
                .map(|s| s.date / JOUR)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            (dates("5"), dates("6"), dates("7")),
            (vec![95], vec![1], vec![3])
        );
        assert!(illisible.exists() && !coupee.exists());
        assert_eq!(s.purger_au(7, 10_000 * JOUR).unwrap(), 0);
        assert_eq!(dates("5"), [95]);
    }

    #[test]
    fn restauration() {
        let bac = Bac::nouveau();
        let p = bac.chemin("p");
        let s = Sauvegardes::dans(&bac.chemin("s"));
        sauver(&s, &bac, "5", "UI", 10);
        let inventaire = || inventorier(&p, &mut Cache::en_memoire(), Suivi::muet()).unwrap();
        let sauvegarde = s.liste("5").unwrap().remove(0);

        assert_eq!(
            s.restaurer(&sauvegarde, &inventaire(), None, Suivi::muet())
                .unwrap(),
            0
        );
        poser(&p, "lua/A.lua", b"nouveau");
        poser(&p, "lua/autre.lua", b"x");
        assert_eq!(
            s.restaurer(&sauvegarde, &inventaire(), Some(&[]), Suivi::muet())
                .unwrap(),
            0
        );
        assert_eq!(
            s.restaurer(&sauvegarde, &inventaire(), None, Suivi::muet())
                .unwrap(),
            1
        );
        assert_eq!(fs::read(p.join("lua/A.lua")).unwrap(), b"abc");
        assert_eq!(photo(&p).len(), 2);
        let derniere = s.liste("5").unwrap().remove(0);
        assert_eq!(derniere.motif, Motif::Restauration);
        assert_eq!(
            fs::read(derniere.dossier.join("lua/A.lua")).unwrap(),
            b"nouveau"
        );

        fs::remove_dir_all(p.join("lua")).unwrap();
        fs::write(sauvegarde.dossier.join("lua/A.lua"), b"abX").unwrap();
        assert!(s
            .restaurer(&sauvegarde, &inventaire(), None, Suivi::muet())
            .is_err());
        assert!(photo(&p).is_empty());
    }

    #[test]
    fn restauration_d_un_fichier_exclu() {
        let bac = Bac::nouveau();
        let p = bac.chemin("p");
        let s = Sauvegardes::dans(&bac.chemin("s"));
        sauver(&s, &bac, "5", "UI", 10);
        let sauvegarde = s.liste("5").unwrap().remove(0);
        poser(&p, "addon.json", br#"{"ignore":["lua/a.lua"]}"#);
        poser(&p, "lua/A.lua", b"nouveau");
        for remis in [1, 0] {
            let inventaire = inventorier(&p, &mut Cache::en_memoire(), Suivi::muet()).unwrap();
            assert!(inventaire.suivis.is_empty());
            let n = s.restaurer(&sauvegarde, &inventaire, None, Suivi::muet());
            assert_eq!(n.unwrap(), remis);
        }
        assert_eq!(fs::read(p.join("lua/A.lua")).unwrap(), b"abc");
        let derniere = s.liste("5").unwrap().remove(0);
        assert_eq!(
            fs::read(derniere.dossier.join("lua/A.lua")).unwrap(),
            b"nouveau"
        );
    }
}
