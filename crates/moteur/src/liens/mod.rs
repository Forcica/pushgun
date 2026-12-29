mod enregistrer;
mod lire;

use crate::erreurs::{self, de_steam};
use crate::images::LectureEnCours;
use crate::noms::{self, nom_du_dossier};
use crate::reconnaitre::{associer, Chemins, Dossier, Indices, Item};
use crate::Moteur;
use coeur::addons::{addons_de, est_un_addon};
use coeur::types::{AvancementDossiers, Etat, LienPropose, OrigineLien, PartDeType};
use coeur::Resultat;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::panic::resume_unwind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use steam::{Atelier, Code, Details, Nature, Presence};

struct Local {
    chemin: PathBuf,
    fichiers: u32,
    taille: u64,
    types: Vec<PartDeType>,
    reconnu: Dossier,
}

struct EnLigne {
    details: Details,
    presence: Option<Presence>,
    chemins: Option<Chemins>,
}

impl EnLigne {
    fn a_telecharger(&self) -> Option<u64> {
        self.presence.as_ref().map(|p| p.a_telecharger)
    }
}

struct Compte {
    items: HashMap<u64, EnLigne>,
    supprimes: HashSet<u64>,
    incomplet: bool,
}

impl Moteur {
    pub fn proposer_liens(
        self: &Arc<Self>,
        dossiers: &[String],
        lien: Option<String>,
    ) -> Resultat<Vec<LienPropose>> {
        self.attendre_depart();
        let resultat = match lien {
            Some(lien) => self.proposer_un_lien(&lien),
            None => self.proposer_tout(dossiers),
        };
        self.laisser_dormir();
        resultat
    }

    fn proposer_un_lien(&self, lien: &str) -> Resultat<Vec<LienPropose>> {
        let id = steam::lire_lien(lien).map_err(|e| de_steam(&e, ""))?;
        let page = match self.atelier.detail(id) {
            Ok(page) => page,
            Err(e) if e.code == Code::SteamIntrouvable => return Err(erreurs::lien_invalide()),
            Err(e) => return Err(de_steam(&e, "")),
        };
        if page.nature != Nature::Content {
            return Err(erreurs::lien_invalide());
        }
        self.noter_images(std::slice::from_ref(&page));
        let page = EnLigne {
            presence: self.atelier.presence(&page).ok(),
            details: page,
            chemins: None,
        };
        Ok(vec![self.sans_dossier(&page)])
    }

    fn proposer_tout(self: &Arc<Self>, dossiers: &[String]) -> Resultat<Vec<LienPropose>> {
        self.sortie.avancement_dossiers(&AvancementDossiers {
            fait: 0,
            total: 0,
            dossier: dossiers.first().map(|d| nom_du_dossier(Path::new(d))),
        });
        let anciens = self.liens_de_l_ancien_outil();
        let _lecture = LectureEnCours::nouvelle(self);
        let refus = AtomicBool::new(false);
        let (locaux, compte) = std::thread::scope(|s| {
            let compte = s.spawn(|| {
                let lu = self.lire_compte(&anciens);
                refus.store(lu.is_err(), Ordering::SeqCst);
                lu
            });
            let locaux = self.lire_dossiers(dossiers, &refus);
            let compte = compte
                .join()
                .unwrap_or_else(|panique| resume_unwind(panique));
            (locaux, compte)
        });
        let (compte, locaux) = (compte?, locaux?);
        let debut = Instant::now();
        let indices = Indices {
            liste_incomplete: compte.incomplet,
            ..self.indices(&locaux, &anciens, &compte.supprimes)
        };
        let propositions = self.assembler(&locaux, compte.items, &indices);
        self.chronometrer(&format!("matching {} folders", locaux.len()), debut);
        Ok(propositions)
    }

    fn indices(
        &self,
        locaux: &[Local],
        anciens: &[(u64, PathBuf)],
        morts: &HashSet<u64>,
    ) -> Indices {
        let rang = |chemin: &Path| locaux.iter().position(|l| meme_chemin(&l.chemin, chemin));
        let mut indices = Indices::default();
        for fiche in self.toutes() {
            let dossier = fiche.dossier();
            match rang(&dossier) {
                Some(rang) => indices.choisis.push((rang, fiche.item)),
                None if self.est_en_place(&dossier) => {
                    indices.pris.insert(fiche.item);
                }
                None => {}
            }
        }
        let vivants = anciens.iter().filter(|(id, _)| !morts.contains(id));
        indices.gmpublisher = vivants
            .filter_map(|(id, chemin)| Some((rang(chemin)?, *id)))
            .collect();
        let douteux = &self.liens.lock().douteux;
        indices.refuses = douteux
            .iter()
            .filter_map(|(id, chemin)| Some((rang(Path::new(chemin))?, id.parse().ok()?)))
            .collect();
        indices
    }

    fn est_en_place(&self, dossier: &Path) -> bool {
        let donnes = self.reglages.lock().dossiers.clone();
        let donne = donnes.is_empty() || donnes.iter().any(|d| contient(Path::new(d), dossier));
        donne && fs::read_dir(dossier).is_ok_and(|mut d| d.next().is_some())
    }

    fn assembler(
        &self,
        locaux: &[Local],
        mut items: HashMap<u64, EnLigne>,
        indices: &Indices,
    ) -> Vec<LienPropose> {
        let dossiers: Vec<&Dossier> = locaux.iter().map(|l| &l.reconnu).collect();
        let connus: Vec<Item> = items
            .values_mut()
            .map(|item| Item {
                id: item.details.id,
                titre: item.details.titre.clone(),
                taille: item.details.taille,
                chemins: item.chemins.take(),
            })
            .collect();
        let liens = associer(&dossiers, &connus, indices);
        let ignores = self.reglages.lock().ignores.clone();
        let mut propositions = Vec::new();
        for (rang, local) in locaux.iter().enumerate() {
            let lien = liens.get(&rang);
            let item = lien.and_then(|(id, _)| items.remove(id));
            let details = item.as_ref().map(|i| &i.details);
            let titre = details.map(|d| d.titre.trim()).filter(|t| !t.is_empty());
            propositions.push(LienPropose {
                dossier: Some(local.chemin.display().to_string()),
                taille: Some(local.taille),
                nom: noms::nom(titre.unwrap_or_default(), &local.chemin),
                id: lien.map(|(id, _)| id.to_string()),
                titre_workshop: titre.map(str::to_owned),
                origine: lien.map_or(OrigineLien::Aucune, |(_, origine)| *origine),
                vide: local.fichiers == 0,
                ignore: !indices.choisis.iter().any(|(choisi, _)| *choisi == rang)
                    && ignores
                        .iter()
                        .any(|i| meme_chemin(Path::new(i), &local.chemin)),
                maj_le: details.map(|d| d.maj_le.to_string()),
                fichiers: Some(local.fichiers),
                a_telecharger: item.as_ref().and_then(EnLigne::a_telecharger),
                image: lien.and_then(|(id, _)| self.image(*id)),
                types: local.types.clone(),
            });
        }
        let ailleurs = self.toutes().into_iter().filter(|f| {
            !locaux.iter().any(|l| meme_chemin(&l.chemin, &f.dossier()))
                && f.dossier().is_dir()
                && !liens.values().any(|(id, _)| *id == f.item)
        });
        for fiche in ailleurs {
            let item = items.remove(&fiche.item);
            let content = fiche.content();
            propositions.push(LienPropose {
                dossier: Some(fiche.dossier().display().to_string()),
                taille: Some(content.taille),
                fichiers: Some(content.fichiers),
                vide: content.etat == Etat::DossierVide,
                ..match &item {
                    Some(item) => self.sans_dossier(item),
                    None => lien_nu(&fiche.id, content.nom),
                }
            });
        }
        let mut autres: Vec<EnLigne> = items.into_values().filter(|i| i.details.trouve).collect();
        autres.sort_by_key(|i| std::cmp::Reverse(i.details.id));
        propositions.extend(autres.iter().map(|i| self.sans_dossier(i)));
        propositions
    }

    fn sans_dossier(&self, item: &EnLigne) -> LienPropose {
        let details = &item.details;
        let id = details.id.to_string();
        let nom = noms::en_ligne(&details.titre, &id);
        LienPropose {
            taille: Some(details.taille),
            titre_workshop: Some(details.titre.clone()),
            maj_le: Some(details.maj_le.to_string()),
            a_telecharger: item.a_telecharger(),
            image: self.image(details.id),
            ..lien_nu(&id, nom)
        }
    }
}

pub(crate) fn lien_nu(id: &str, nom: String) -> LienPropose {
    LienPropose {
        dossier: None,
        taille: None,
        nom,
        id: Some(id.to_owned()),
        titre_workshop: None,
        origine: OrigineLien::Aucune,
        vide: false,
        ignore: false,
        maj_le: None,
        fichiers: None,
        a_telecharger: None,
        image: None,
        types: Vec::new(),
    }
}

pub(crate) fn meme_chemin(a: &Path, b: &Path) -> bool {
    let propre = |c: &Path| {
        let texte = c.to_string_lossy();
        let texte = texte.trim_start_matches(r"\\?\").replace('\\', "/");
        let texte = texte.trim_end_matches('/').to_owned();
        if cfg!(windows) {
            texte.to_lowercase()
        } else {
            texte
        }
    };
    propre(a) == propre(b)
}

pub(crate) fn contient_des_contents(dossier: &Path) -> bool {
    !est_un_addon(dossier)
        && addons_de(dossier).is_ok_and(|a| a.iter().any(|a| !meme_chemin(a, dossier)))
}

pub(crate) fn contient(dossier: &Path, chemin: &Path) -> bool {
    chemin.ancestors().any(|a| meme_chemin(a, dossier))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chemins_dans_un_dossier() {
        let dans = |d: &str, c: &str| contient(Path::new(d), Path::new(c));
        assert!(dans("/a/addons", "/a/addons/lampe"));
        assert!(dans("/a/addons/", "/a/addons"));
        assert!(!dans("/a/addons", "/a/addons2/lampe"));
        assert!(!dans("/a/addons/lampe", "/a/addons"));
    }
}
