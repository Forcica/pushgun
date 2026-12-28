mod deux_personnes;
mod listes;
mod recherche;
mod retirer;

pub use listes::Montres;

use crate::erreurs::{de_steam, Arret};
use crate::fiche::{EnLigneConnu, Fiche, GmaConnu};
use crate::file::{Frein, Voie};
use crate::{stockage, Moteur};
use coeur::parcours::Inventaire;
use coeur::types::{CollectionLue, Contenu, Doublons, Id, Sens};
use coeur::{Erreur, Resultat, Suivi};
use deux_personnes::Doute;
use listes::mes_fichiers_en_ligne;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use steam::{Atelier, Collection, Details, ErreurSteam, Nature};

const FICHIER: &str = "doublons.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recherche {
    collection: Option<CollectionLue>,
    membres: Vec<Membre>,
    verifie_le: Option<u64>,
    retires: Vec<Retire>,
    refus: Vec<String>,
    montres: BTreeMap<String, Doute>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Membre {
    item: Id,
    page: EnLigneConnu,
    #[serde(default)]
    rate: bool,
    #[serde(default)]
    gma: Option<GmaConnu>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Retire {
    chemin: String,
    #[serde(flatten)]
    contenu: Contenu,
    collection: Id,
    preuves: Vec<Preuve>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Preuve {
    item: Id,
    titre: String,
    chemin: String,
    #[serde(flatten)]
    contenu: Contenu,
}

impl Recherche {
    pub fn ouvrir(donnees: &Path) -> Resultat<Self> {
        let lue = stockage::lire(&donnees.join(FICHIER))?;
        Ok(lue.bon().unwrap_or_default())
    }

    fn membre(&mut self, item: &str) -> Option<&mut Membre> {
        self.membres.iter_mut().find(|m| m.item == item)
    }

    fn vient_de(&self, collection: &str) -> bool {
        let sienne = self.collection.as_ref();
        sienne.is_some_and(|c| c.item == collection)
    }
}

impl Membre {
    fn de(details: &Details, anciens: &[Membre]) -> Self {
        let item = details.id.to_string();
        let ancien = anciens.iter().find(|m| m.item == item);
        let mut page = EnLigneConnu::de(details);
        if page.introuvable {
            page.titre = ancien.map_or_else(String::new, |m| m.page.titre.clone());
        }
        Membre {
            gma: ancien.and_then(|m| m.gma.clone()),
            rate: details.banni,
            item,
            page,
        }
    }

    fn details(&self) -> Option<Details> {
        let id = self.item.parse().ok()?;
        Some(Details {
            trouve: !self.page.introuvable,
            titre: self.page.titre.clone(),
            maj_le: self.page.maj_le,
            taille: self.page.taille,
            metadonnees: self.page.metadonnees.clone(),
            nature: Nature::Content,
            ..Details::introuvable(id)
        })
    }

    fn gma(&self) -> Option<&GmaConnu> {
        self.gma
            .as_ref()
            .filter(|g| g.maj_le == self.page.maj_le && g.marque == Some(self.page.marque()))
            .filter(|g| g.est_intact())
    }

    fn titre(&self) -> String {
        match self.page.titre.trim() {
            "" => self.item.clone(),
            titre => titre.to_owned(),
        }
    }
}

fn membres(collection: &Collection, anciens: &[Membre]) -> Vec<Membre> {
    let items = collection.items.iter();
    items
        .filter(|d| !d.trouve || d.nature == Nature::Content)
        .map(|d| Membre::de(d, anciens))
        .collect()
}

fn verifier_nature(collection: &Collection) -> Resultat<()> {
    let refus = match collection.page.nature {
        Nature::Collection => return Ok(()),
        Nature::Content => "pas_une_collection",
        Nature::Introuvable => "collection_introuvable",
        Nature::Autre => "lien_invalide",
    };
    Err(Erreur::simple(refus))
}

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn regler_collection(&self, id: &str, lien: Option<String>) -> Resultat<Doublons> {
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        let Some(lien) = lien else {
            noter_recherche(&fiche, |r| {
                r.collection = None;
                r.membres.clear();
                r.verifie_le = None;
            })?;
            return self.doublons(id);
        };
        let item = steam::lire_lien(&lien).map_err(|e| de_steam(&e, ""))?;
        self.exiger_steam()?;
        let lue = self.atelier.collection(item);
        let lue = lue.map_err(|e| de_steam(&e, ""))?;
        verifier_nature(&lue)?;
        let choisie = self.retenir_collection(&fiche, &lue)?;
        self.changer_reglages(|r| r.collection = Some(choisie.clone()))?;
        let sur_place = self.lire_sur_place(&fiche, &choisie.item, &Frein::default());
        sur_place.map_err(|arret| match arret {
            Arret::Echec(e) | Arret::Bloque(e) => e,
            Arret::Annule | Arret::SteamAbsent => {
                de_steam(&ErreurSteam::nouvelle(steam::Code::SteamFerme), "")
            }
        })?;
        self.ranger_listes();
        self.laisser_dormir();
        self.doublons(id)
    }

    pub fn doublons(&self, id: &str) -> Resultat<Doublons> {
        let (vus, montres) = self.doublons_a_montrer(id)?;
        *self.fiche(id)?.doublons_montres.lock() = montres;
        Ok(vus)
    }

    pub fn doublons_a_montrer(&self, id: &str) -> Resultat<(Doublons, Montres)> {
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        let recherche = fiche.recherche.lock().clone();
        let Some(collection) = recherche.collection.clone() else {
            let vide = Doublons {
                id: id.to_owned(),
                collection: None,
                proposee: self.reglages.lock().collection.clone(),
                compares: 0,
                a_telecharger: Vec::new(),
                illisibles: Vec::new(),
                verifie_le: None,
                liste: Vec::new(),
            };
            return Ok((vide, Montres::new()));
        };
        let miens = self.mon_inventaire(&fiche)?.fichiers()?;
        let voisinage = self.voisinage(&fiche, &recherche);
        let en_ligne = mes_fichiers_en_ligne(&fiche);
        let trouves = voisinage.chercher(&miens);
        let liste = trouves.iter().map(|t| voisinage.montrer(t, &en_ligne));
        let liste = liste.collect();
        let montres = voisinage.retenir(&trouves);
        let vus = Doublons {
            id: id.to_owned(),
            collection: Some(collection),
            proposee: None,
            compares: voisinage.listes.len() as u32,
            a_telecharger: voisinage.a_telecharger,
            illisibles: voisinage.illisibles,
            verifie_le: recherche.verifie_le,
            liste,
        };
        Ok((vus, montres))
    }

    pub fn chercher_doublons(&self, id: &str, telecharger: bool) -> Resultat<()> {
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        if fiche.recherche.lock().collection.is_none() {
            return Err(Erreur::simple("collection_introuvable"));
        }
        self.exiger_steam()?;
        *self.recherches.lock().entry(fiche.id.clone()).or_default() |= telecharger;
        if !self.file.redemander(id, Sens::Doublons) {
            let demande = (fiche.id.clone(), Sens::Doublons, None);
            self.file
                .ajouter(vec![demande], Some(Voie::Doublons), false);
        }
        Ok(())
    }

    // ─── Données ─────────────────────────────────────────────────────────────────────────────────

    fn mon_inventaire(&self, fiche: &Fiche) -> Resultat<Arc<Inventaire>> {
        if let Some(connu) = fiche.inventaire_connu() {
            return Ok(connu);
        }
        let mut etabli = fiche.travail.lock();
        if let Some(connu) = fiche.inventaire_connu() {
            return Ok(connu);
        }
        fiche.reprendre(self.pour_reprendre())?;
        fiche.inventorier(&mut etabli, &fiche.dossier(), Suivi::muet())
    }
}

fn noter_recherche(fiche: &Fiche, changement: impl FnOnce(&mut Recherche)) -> Resultat<()> {
    let mut recherche = fiche.recherche.lock();
    let mut neuve = recherche.clone();
    changement(&mut neuve);
    if neuve != *recherche {
        stockage::ecrire(&fiche.donnees().join(FICHIER), &neuve)?;
        *recherche = neuve;
    }
    Ok(())
}
