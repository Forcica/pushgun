use super::{Operation, Panne, PublicationSimulee, Reglages};
use crate::fichiers::remplacer;
use crate::pilote::*;
use crate::types::{Nature, Visibilite, ETIQUETTE, METADONNEES_MAX, PAR_PAGE};
use crate::{Details, ErreurSteam, Id, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub(super) const IMAGES: &str = "images";
pub(super) const FICHIER_ETAT: &str = "atelier.json";
pub(super) const PREMIERE_DATE: u64 = 1_790_000_000;
const PREMIER_NUMERO: Id = 9_700_000_000;
pub(super) const PARAMETRE_INVALIDE: i32 = 8;
pub(super) const PAS_DE_CONNEXION: i32 = 3;
const INTROUVABLE: i32 = 9;
const REFUS: i32 = 15;

// ─── Pages ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionSimulee {
    pub maj_le: u64,
    pub auteur: u64,
    pub note: String,
    pub metadonnees: String,
    pub fichier: PathBuf,
    pub taille: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemSimule {
    pub titre: String,
    pub proprietaire: u64,
    pub contributeurs: Vec<u64>,
    pub visibilite: Visibilite,
    pub nature: Nature,
    pub etiquettes: Vec<String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub abonnes: u64,
    pub cree_le: u64,
    pub banni: bool,
    pub ancien_format: bool,
    #[serde(default)]
    pub enfants: Vec<Id>,
    pub versions: Vec<VersionSimulee>,
}

impl ItemSimule {
    pub(super) fn nouveau(titre: &str, proprietaire: u64, cree_le: u64) -> Self {
        ItemSimule {
            titre: titre.to_string(),
            proprietaire,
            contributeurs: Vec::new(),
            visibilite: Visibilite::Public,
            nature: Nature::Content,
            etiquettes: vec![ETIQUETTE.to_owned()],
            image: None,
            abonnes: 0,
            cree_le,
            banni: false,
            ancien_format: false,
            enfants: Vec::new(),
            versions: Vec::new(),
        }
    }
    fn changer_page(&mut self, monde: &Path, id: Id, fiche: &Fiche) -> Resultat<()> {
        let choisie = fiche.image.as_ref().and_then(|i| fs::read(i).ok());
        if let Some(octets) = choisie {
            self.image = Some(ranger_image(monde, id, &octets)?);
        }
        if let Some(titre) = &fiche.titre {
            self.titre = titre.clone();
        }
        if let Some(visibilite) = fiche.visibilite {
            self.visibilite = visibilite;
        }
        if let Some(etiquettes) = &fiche.etiquettes {
            self.etiquettes = etiquettes.clone();
        }
        Ok(())
    }
    fn modifiable_par(&self, qui: u64) -> bool {
        self.proprietaire == qui || self.contributeurs.contains(&qui)
    }
    pub(super) fn visible_par(&self, qui: u64) -> bool {
        self.modifiable_par(qui)
            || matches!(self.visibilite, Visibilite::Public | Visibilite::NonListe)
    }
}

pub(super) fn ranger_image(monde: &Path, id: Id, octets: &[u8]) -> Resultat<String> {
    let nom = format!("{id}-{:08x}.png", crc32fast::hash(octets));
    let chemin = monde.join(IMAGES).join(&nom);
    fs::create_dir_all(monde.join(IMAGES))
        .and_then(|()| fs::write(&chemin, octets))
        .map_err(|e| ErreurSteam::disque(&chemin, &e))?;
    Ok(format!("https://images.invalid/{nom}"))
}

// ─── Monde ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Etat {
    pub horloge: u64,
    pub noms: BTreeMap<u64, String>,
    pub items: BTreeMap<Id, ItemSimule>,
    pub installes: BTreeMap<u64, BTreeMap<Id, usize>>,
}

pub(super) struct Monde {
    pub dossier: PathBuf,
    pub etat: Etat,
    pub reglages: Reglages,
    pub ouvert: bool,
    pub retour: Option<Instant>,
    pub en_ligne: bool,
    pub connexions: u32,
    pub pannes: Vec<Panne>,
    pub retards_lecture: HashMap<Id, u32>,
    pub retards_livraison: HashMap<Id, u32>,
    pub vu: Option<(SystemTime, u64)>,
}

pub(super) fn echec(numero: i32) -> ErreurSteam {
    ErreurSteam::depuis_resultat(numero)
}

impl Monde {
    fn signature(&self) -> Option<(SystemTime, u64)> {
        let infos = fs::metadata(self.dossier.join(FICHIER_ETAT)).ok()?;
        Some((infos.modified().ok()?, infos.len()))
    }

    pub(super) fn suivre(&mut self) {
        self.relire();
        if self.reglages.a_l_heure {
            let depuis = SystemTime::now().duration_since(UNIX_EPOCH);
            let ici = depuis.map_or(0, |d| d.as_secs());
            self.etat.horloge = self.etat.horloge.max(ici);
        }
    }

    fn relire(&mut self) {
        let signature = self.signature();
        if signature == self.vu {
            return;
        }
        let lu = fs::read(self.dossier.join(FICHIER_ETAT));
        if let Some(etat) = lu.ok().and_then(|t| serde_json::from_slice(&t).ok()) {
            self.etat = etat;
            self.vu = signature;
        }
    }

    pub(super) fn exclusif(&mut self) -> Option<fs::File> {
        let chemin = self.dossier.join("atelier.verrou");
        let fichier = fs::File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(chemin)
            .ok()?;
        fichier.lock().ok()?;
        self.suivre();
        Some(fichier)
    }

    pub(super) fn enregistrer(&mut self) -> Resultat<()> {
        let chemin = self.dossier.join(FICHIER_ETAT);
        let provisoire = self.dossier.join("atelier.json.partiel");
        let texte =
            serde_json::to_vec(&self.etat).map_err(|e| ErreurSteam::inattendue(e.to_string()))?;
        fs::write(&provisoire, texte)
            .and_then(|()| remplacer(&provisoire, &chemin))
            .map_err(|e| ErreurSteam::disque(&chemin, &e))?;
        self.vu = self.signature();
        Ok(())
    }

    pub(super) fn valider(
        &mut self,
        p: &PublicationSimulee,
        fiche: Option<&Fiche>,
    ) -> Resultat<u64> {
        let _verrou = self.exclusif();
        let item = self
            .etat
            .items
            .get_mut(&p.id)
            .ok_or_else(|| echec(INTROUVABLE))?;
        if !item.modifiable_par(p.par) {
            return Err(echec(REFUS));
        }
        if p.metadonnees.len() > METADONNEES_MAX {
            return Err(echec(PARAMETRE_INVALIDE));
        }
        let maj_le = self.etat.horloge + self.reglages.pas_horloge.max(1);
        let rang = item.versions.len();
        let fichier = PathBuf::from("contenus")
            .join(p.id.to_string())
            .join(format!("{rang:03}.gma"));
        let complet = self.dossier.join(&fichier);
        let parent = complet.parent().unwrap_or(&self.dossier);
        fs::create_dir_all(parent)
            .and_then(|()| fs::write(&complet, &p.gma))
            .map_err(|e| ErreurSteam::disque(&complet, &e))?;
        if let Some(fiche) = fiche {
            item.changer_page(&self.dossier, p.id, fiche)?;
        }
        item.versions.push(VersionSimulee {
            maj_le,
            auteur: p.par,
            note: p.note.clone(),
            metadonnees: p.metadonnees.clone(),
            fichier,
            taille: p.gma.len() as u64,
        });
        self.etat.horloge = maj_le;
        self.retards_lecture
            .insert(p.id, self.reglages.lectures_en_retard);
        self.retards_livraison
            .insert(p.id, self.reglages.livraisons_en_retard);
        self.enregistrer()?;
        Ok(maj_le)
    }

    pub(super) fn modifier(&mut self, qui: u64, id: Id, fiche: &Fiche) -> Resultat<u64> {
        let _verrou = self.exclusif();
        let item = self
            .etat
            .items
            .get_mut(&id)
            .ok_or_else(|| echec(INTROUVABLE))?;
        if !item.modifiable_par(qui) {
            return Err(echec(REFUS));
        }
        item.changer_page(&self.dossier, id, fiche)?;
        if self.reglages.page_change_la_date {
            self.etat.horloge += self.reglages.pas_horloge.max(1);
            if let Some(version) = item.versions.last_mut() {
                version.maj_le = self.etat.horloge;
            }
        }
        self.enregistrer()?;
        Ok(self.etat.horloge)
    }

    pub(super) fn creer(&mut self, qui: u64) -> Resultat<Id> {
        let _verrou = self.exclusif();
        let id = self
            .etat
            .items
            .last_key_value()
            .map_or(PREMIER_NUMERO, |(id, _)| id + 1)
            .max(PREMIER_NUMERO);
        let mut item = ItemSimule::nouveau("", qui, self.etat.horloge);
        item.visibilite = Visibilite::Moi;
        item.etiquettes.clear();
        self.etat.items.insert(id, item);
        self.enregistrer()?;
        Ok(id)
    }

    pub(super) fn commencer(&mut self, operation: Operation) -> Vec<Panne> {
        let mut prises = Vec::new();
        self.pannes.retain_mut(|p| {
            if p.operation != operation {
                return true;
            }
            p.passage = p.passage.saturating_sub(1);
            if p.passage == 0 {
                prises.push(p.clone());
            }
            p.passage > 0
        });
        prises
    }

    fn details(&mut self, id: Id, moi: u64) -> Details {
        let Some(item) = self.etat.items.get(&id).filter(|i| i.visible_par(moi)) else {
            return Details::introuvable(id);
        };
        let mut nombre = item.versions.len();
        if let Some(retard) = self.retards_lecture.get_mut(&id).filter(|r| **r > 0) {
            *retard -= 1;
            nombre = nombre.saturating_sub(1);
        }
        let version = nombre
            .checked_sub(1)
            .and_then(|rang| item.versions.get(rang));
        Details {
            id,
            trouve: true,
            titre: item.titre.clone(),
            proprietaire: item.proprietaire,
            proprietaire_nom: None,
            maj_le: version.map_or(item.cree_le, |v| v.maj_le),
            cree_le: item.cree_le,
            taille: version.map_or(0, |v| v.taille),
            visibilite: item.visibilite,
            metadonnees: version
                .map(|v| v.metadonnees.clone())
                .filter(|m| !m.is_empty()),
            banni: item.banni,
            nature: item.nature,
            etiquettes: item.etiquettes.clone(),
            image: item.image.clone(),
            abonnes: Some(item.abonnes),
            enfants: Vec::new(),
        }
    }

    pub(super) fn page(&mut self, demande: &Demande, moi: u64) -> Page {
        self.suivre();
        let en_cache = self.reglages.reponses_en_cache > 0;
        self.reglages.reponses_en_cache = self.reglages.reponses_en_cache.saturating_sub(1);
        let (ids, total) = match demande {
            Demande::Details(ids) | Demande::AvecEnfants(ids) => (ids.clone(), ids.len()),
            Demande::MesItems { page } => {
                let miens = self
                    .etat
                    .items
                    .iter()
                    .filter(|(_, i)| i.nature == Nature::Content && i.modifiable_par(moi));
                let tous: Vec<Id> = miens.map(|(id, _)| *id).rev().collect();
                let debut = (*page as usize).saturating_sub(1) * PAR_PAGE;
                (
                    tous.iter().skip(debut).take(PAR_PAGE).copied().collect(),
                    tous.len(),
                )
            }
            Demande::CreerItem => (Vec::new(), 0),
        };
        let mut items: Vec<Details> = ids.iter().map(|id| self.details(*id, moi)).collect();
        if matches!(demande, Demande::AvecEnfants(_)) {
            for item in items.iter_mut().filter(|i| i.trouve) {
                if let Some(vrai) = self.etat.items.get(&item.id) {
                    item.enfants = vrai.enfants.clone();
                }
            }
        }
        Page {
            recus: items.len() as u32,
            items,
            total: total as u32,
            en_cache,
        }
    }

    pub(super) fn cache(&self, compte: u64, id: Id) -> PathBuf {
        self.dossier
            .join("installes")
            .join(compte.to_string())
            .join(id.to_string())
    }

    pub(super) fn installer(&mut self, compte: u64, id: Id) -> Resultat<()> {
        let _verrou = self.exclusif();
        let item = self.etat.items.get(&id).ok_or_else(|| echec(INTROUVABLE))?;
        let mut rang = item.versions.len().saturating_sub(1);
        if let Some(retard) = self.retards_livraison.get_mut(&id).filter(|r| **r > 0) {
            *retard -= 1;
            rang = rang.saturating_sub(1);
        }
        let version = item.versions.get(rang).ok_or_else(|| echec(INTROUVABLE))?;
        let source = self.dossier.join(&version.fichier);
        let cible = self.cache(compte, id);
        let ancien = item.ancien_format;
        let copie = || -> std::io::Result<()> {
            let _ = fs::remove_dir_all(&cible);
            fs::create_dir_all(&cible)?;
            if ancien {
                let mut compresse = Vec::new();
                lzma_rs::lzma_compress(&mut fs::read(&source)?.as_slice(), &mut compresse)?;
                fs::write(cible.join(format!("{id}_legacy.bin")), compresse)
            } else {
                fs::copy(&source, cible.join("content.gma")).map(|_| ())
            }
        };
        copie().map_err(|e| ErreurSteam::disque(&cible, &e))?;
        self.etat
            .installes
            .entry(compte)
            .or_default()
            .insert(id, rang);
        self.enregistrer()
    }
}
