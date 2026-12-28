use crate::soucis::Souci;
use crate::suivis::Etape;
use crate::vues;
use coeur::types::{
    Changement, Choix, Creation, DemandeEnvoi, Doublon, Fiche, Genre, Id, ModificationFiche, Sens,
    Visibilite,
};
use coeur::Erreur;
use moteur::{Montres, Moteur};
use serde::Serialize;
use serde_json::json;
use std::sync::Arc;

// ─── Montré ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "genre", rename_all = "snake_case")]
pub enum Action {
    Publier {
        note: String,
        discord: bool,
        version: Option<u32>,
        recoches: Vec<String>,
        #[serde(flatten)]
        liste: Liste,
    },
    Telecharger {
        version: Option<u32>,
        auteur: Option<String>,
        #[serde(flatten)]
        liste: Liste,
    },
    Choisir {
        coche: bool,
        fichiers: Vec<Changement>,
    },
    Resoudre {
        version: Option<u32>,
        auteur: Option<String>,
        gardes: Vec<Changement>,
        pris: Vec<Changement>,
        autres: Vec<Changement>,
    },
    RetirerDoublons {
        fichiers: Vec<Doublon>,
        taille: u64,
    },
    ModifierFiche {
        avant: Fiche,
        modification: ModificationFiche,
    },
    Creer {
        dossier: String,
        visibilite: Visibilite,
        note: String,
        fichiers: usize,
        taille: u64,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Liste {
    pub fichiers: Vec<Changement>,
    pub ajoutes: usize,
    pub modifies: usize,
    pub supprimes: usize,
    pub taille: u64,
}

impl Liste {
    pub fn de(fichiers: Vec<Changement>) -> Self {
        let (ajoutes, modifies, supprimes) = vues::comptes(&fichiers);
        Liste {
            ajoutes,
            modifies,
            supprimes,
            taille: vues::poids(&fichiers),
            fichiers,
        }
    }

    pub fn retires(&self) -> impl Iterator<Item = &str> {
        let retires = self.fichiers.iter();
        let retires = retires.filter(|c| c.genre == Genre::Supprime);
        retires.map(|c| c.chemin.as_str())
    }
}

// ─── Fait ────────────────────────────────────────────────────────────────────────────────────────

pub enum Geste {
    Publier(DemandeEnvoi, Vec<Changement>, Vec<String>),
    Telecharger(Id, Vec<Changement>),
    Choisir(Id, Vec<String>, bool),
    Resoudre(Id, Vec<Choix>, usize, Vec<Changement>),
    RetirerDoublons(Id, Vec<String>, Montres),
    ModifierFiche(Fiche, ModificationFiche),
    Creer(Creation, Vec<Changement>),
}

impl Geste {
    pub fn faire(self, moteur: &Arc<Moteur>) -> Result<Etape, Souci> {
        Ok(match self {
            Geste::Publier(demande, montre, recoches) => Etape::Taches(vec![
                moteur.publier_comme_montre(demande, &montre, &recoches)?
            ]),
            Geste::Telecharger(id, montre) => {
                Etape::Taches(vec![moteur.recuperer_comme_montre(&id, &montre)?])
            }
            Geste::Choisir(id, chemins, coche) => {
                moteur.cocher_pour_lui(&id, &chemins, coche)?;
                Etape::Fini(json!({"files": chemins.len(), "selected": coche}))
            }
            Geste::Resoudre(id, choix, nombre, montre) => {
                moteur.resoudre_comme_montre(&id, choix, &montre)?;
                Etape::Fini(json!({"changed_files_in_folder": nombre}))
            }
            Geste::RetirerDoublons(id, chemins, montres) => {
                let nombre = moteur.retirer_comme_montre(&id, &chemins, &montres)?;
                Etape::Fini(json!({
                    "files_removed_from_folder": nombre,
                    "next": "Nothing changed online. They are kept in the backups. publish sends the removal.",
                }))
            }
            Geste::ModifierFiche(avant, modification) => {
                let page = moteur.lire_fiche(&avant.id)?;
                let vue = |f: &Fiche| (f.titre.clone(), f.etiquettes.clone(), f.visibilite);
                if vue(&page) != vue(&avant) {
                    return Err(Erreur::simple("accord_depasse").into());
                }
                let apres = moteur.modifier_fiche(&avant.id, modification)?;
                Etape::Fini(vues::fiche(&apres))
            }
            Geste::Creer(creation, montre) => {
                let id = moteur.creer_comme_montre(creation, &montre)?;
                let taches = moteur.lister_taches();
                let sienne = |t: &&coeur::types::Tache| t.id == id && t.sens == Sens::Publier;
                match taches.iter().rev().find(sienne) {
                    Some(tache) => Etape::Taches(vec![tache.cle]),
                    None => Etape::Fini(json!({
                        "content_id": id,
                        "page_url": moteur.adresses(&id)?.page_web,
                    })),
                }
            }
        })
    }
}
