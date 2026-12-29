use crate::liens::{contient, meme_chemin};
use crate::noms;
use coeur::types::{CollectionLue, Id, Reglages, Salon};
use coeur::{Erreur, Langue, Resultat};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const JOURS_PAR_DEFAUT: u32 = 30;
const JOURS_MAX: u32 = 3_650;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ReglagesGardes {
    pub dossiers: Vec<String>,
    pub discord_actif: bool,
    pub exclure_inutiles: bool,
    pub jours_sauvegarde: u32,
    pub langue: Option<String>,
    pub cherche_maj: bool,
    pub ignores: Vec<String>,
    pub collection: Option<CollectionLue>,
    pub salons: Vec<Salon>,
}

impl Default for ReglagesGardes {
    fn default() -> Self {
        ReglagesGardes {
            dossiers: Vec::new(),
            discord_actif: true,
            exclure_inutiles: false,
            jours_sauvegarde: JOURS_PAR_DEFAUT,
            langue: None,
            cherche_maj: true,
            ignores: Vec::new(),
            collection: None,
            salons: Vec::new(),
        }
    }
}

impl ReglagesGardes {
    pub fn vus(&self) -> Reglages {
        Reglages {
            dossiers: self.dossiers.clone(),
            discord_actif: self.discord_actif,
            discord_configure: !self.salons.is_empty(),
            exclure_inutiles: self.exclure_inutiles,
            jours_sauvegarde: self.jours_sauvegarde,
            langue: self.langue.clone(),
            cherche_maj: self.cherche_maj,
            salons: self.salons.clone(),
        }
    }

    pub fn appliquer(&mut self, voulus: Reglages) -> Resultat<()> {
        let mut dossiers: Vec<String> = Vec::new();
        for dossier in &voulus.dossiers {
            let chemin = noms::chemin_absolu(dossier)?;
            if !dossiers.iter().any(|d| meme_chemin(Path::new(d), &chemin)) {
                dossiers.push(chemin.display().to_string());
            }
        }
        let langue = match voulus.langue.as_deref() {
            Some(code) => {
                let inconnue = || Erreur::inattendu(format!("unknown language: {code}"));
                Some(Langue::nommee(code).ok_or_else(inconnue)?.code().to_owned())
            }
            None => None,
        };
        self.dossiers = dossiers;
        self.langue = langue;
        self.discord_actif = voulus.discord_actif;
        self.exclure_inutiles = voulus.exclure_inutiles;
        self.cherche_maj = voulus.cherche_maj;
        self.jours_sauvegarde = voulus.jours_sauvegarde.min(JOURS_MAX);
        Ok(())
    }

    pub fn reprendre_les_webhooks(&mut self, connus: impl Iterator<Item = String>) {
        for id in connus {
            if self.salons.iter().any(|s| s.id == id) {
                continue;
            }
            let libre = self.salons.iter().all(|s| s.contents.is_some());
            self.salons.push(Salon {
                id,
                nom: String::new(),
                contents: (!libre).then(Vec::new),
                contributeurs: false,
            });
        }
    }

    pub fn garder_salon(&mut self, salon: Salon) {
        for autre in self.salons.iter_mut().filter(|s| s.id != salon.id) {
            match (&mut autre.contents, &salon.contents) {
                (Some(siens), Some(pris)) => siens.retain(|id| !pris.contains(id)),
                (sien @ None, None) => *sien = Some(Vec::new()),
                _ => {}
            }
        }
        match self.salons.iter_mut().find(|s| s.id == salon.id) {
            Some(place) => *place = salon,
            None => self.salons.push(salon),
        }
    }

    pub fn garder_dossiers(&mut self, addons: &[PathBuf]) {
        for addon in addons {
            if !self.dossiers.iter().any(|d| contient(Path::new(d), addon)) {
                self.dossiers.push(addon.display().to_string());
            }
        }
        self.ne_plus_ignorer(addons);
    }

    pub fn ignorer(&mut self, dossiers: &[PathBuf]) {
        for dossier in dossiers {
            self.ne_plus_ignorer(std::slice::from_ref(dossier));
            self.ignores.push(dossier.display().to_string());
        }
    }

    pub fn ne_plus_ignorer(&mut self, dossiers: &[PathBuf]) {
        self.ignores
            .retain(|i| !dossiers.iter().any(|d| meme_chemin(d, Path::new(i))));
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lien {
    pub id: Id,
    pub dossier: String,
    pub titre: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Liens {
    pub liens: Vec<Lien>,
    pub douteux: Vec<(Id, String)>,
}

impl Liens {
    pub fn est_douteux(&self, id: &str, dossier: &str) -> bool {
        self.douteux.iter().any(|(i, d)| i == id && d == dossier)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_recherche_de_mises_a_jour_se_coupe_et_reste_coupee() {
        let d_avant: ReglagesGardes = serde_json::from_str(r#"{"langue":"fr"}"#).unwrap();
        assert!(d_avant.cherche_maj);
        let mut reglages = d_avant;
        let voulus = Reglages {
            cherche_maj: false,
            ..reglages.vus()
        };
        reglages.appliquer(voulus).unwrap();
        let gardes = serde_json::to_string(&reglages).unwrap();
        let relus: ReglagesGardes = serde_json::from_str(&gardes).unwrap();
        assert!(!relus.vus().cherche_maj);
    }

    #[test]
    fn un_content_a_un_seul_webhook() {
        let salon = |id: &str, contents: Option<&[&str]>| Salon {
            id: id.into(),
            nom: String::new(),
            contents: contents.map(|c| c.iter().map(|id| (*id).to_owned()).collect()),
            contributeurs: false,
        };
        let mut r = ReglagesGardes::default();
        r.reprendre_les_webhooks(["1".to_owned()].into_iter());
        assert_eq!(r.salons, [salon("1", None)], "l'ancien webhook sert à tout");
        r.garder_salon(salon("2", Some(&["5", "8"])));
        r.garder_salon(salon("3", Some(&["8"])));
        r.garder_salon(salon("4", None));
        r.reprendre_les_webhooks(["1", "4"].map(str::to_owned).into_iter());
        assert_eq!(
            r.salons,
            [
                salon("1", Some(&[])),
                salon("2", Some(&["5"])),
                salon("3", Some(&["8"])),
                salon("4", None),
            ]
        );
    }
}
