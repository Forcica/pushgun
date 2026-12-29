use crate::erreurs::{self, de_steam};
use crate::{noms, stockage, Moteur};
use coeur::addons::racine_de;
use coeur::types::{Content, Etat, Id, LienPropose, OrigineLien};
use coeur::version::Metadonnees;
use coeur::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use steam::{Atelier, Details, Nature};

const FICHIER: &str = "distants.json";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Distants {
    compte: Option<u64>,
    contents: Vec<Content>,
}

pub fn lire(donnees: &Path) -> Resultat<Distants> {
    let lus = stockage::lire(&donnees.join(FICHIER))?;
    Ok(lus.bon().unwrap_or_default())
}

pub(crate) fn est_un_content(d: &Details) -> bool {
    d.nature == Nature::Content && !(d.est_vide() && d.titre.trim().is_empty())
}

fn distant(d: &Details) -> Content {
    let id = d.id.to_string();
    let fiche = d.metadonnees.as_deref().and_then(Metadonnees::lire);
    Content {
        nom: noms::en_ligne(&d.titre, &id),
        titre_workshop: d.titre.clone(),
        id,
        dossier: None,
        dossier_nom: None,
        image: None,
        etat: Etat::Distant,
        a_publier: 0,
        decoches: 0,
        a_recuperer: None,
        conflits: Some(0),
        conseil: None,
        raison_conseil: None,
        a_telecharger: Some(d.taille),
        base_version: None,
        version_en_ligne: fiche.as_ref().map(|f| f.version),
        auteur: fiche.map(|f| f.auteur).filter(|a| !a.is_empty()),
        date: Some(d.maj_le),
        modifie_ici: None,
        vignettes: Vec::new(),
        hors_outil: false,
        taille: d.taille,
        fichiers: 0,
        peut_publier: true,
        erreur: None,
    }
}

impl Moteur {
    pub(crate) fn relire_distants(&self) {
        match self.atelier.mes_items() {
            Ok(items) => self.noter_distants(&items),
            Err(e) => self.journal.erreur(format!("account list: {e}")),
        }
    }

    pub(crate) fn noter_distants(&self, items: &[Details]) {
        self.noter_images(items);
        let neufs = Distants {
            compte: self.atelier.etat().steam_id,
            contents: items
                .iter()
                .filter(|d| est_un_content(d) && !d.est_vide())
                .map(distant)
                .collect(),
        };
        let mut connus = self.distants.lock();
        if *connus != neufs {
            if let Err(e) = stockage::ecrire(&self.donnees.join(FICHIER), &neufs) {
                self.journal.erreur(format!("online content packs: {e}"));
            }
            *connus = neufs;
        }
    }

    pub(crate) fn noter_distant(&self, page: &Details) {
        let mut connus = self.distants.lock();
        let id = page.id.to_string();
        let Some(place) = connus.contents.iter_mut().find(|c| c.id == id) else {
            return;
        };
        *place = distant(page);
        if let Err(e) = stockage::ecrire(&self.donnees.join(FICHIER), &*connus) {
            self.journal.erreur(format!("online content packs: {e}"));
        }
    }

    pub(crate) fn contents_distants(&self) -> Vec<Content> {
        let connecte = self.atelier.etat().steam_id;
        let connus = self.distants.lock().clone();
        if connecte.is_some() && connus.compte != connecte {
            return Vec::new();
        }
        let suivis = self.fiches.read();
        let mut contents = connus.contents;
        contents.retain(|c| !suivis.contains_key(&c.id));
        drop(suivis);
        for content in &mut contents {
            content.image = content.id.parse().ok().and_then(|id| self.image(id));
        }
        contents
    }

    pub fn proposer_dossier(&self, id: &str, parent: Option<String>) -> Resultat<Option<String>> {
        let parent = match parent {
            Some(parent) => Some(noms::chemin_absolu(&parent)?),
            None => self.premier_dossier(),
        };
        let titre = self.titre_connu(id);
        let libre = parent.and_then(|parent| dossier_libre(&parent, &titre, id));
        Ok(libre.map(|d| d.display().to_string()))
    }

    fn titre_connu(&self, id: &str) -> String {
        if let Ok(fiche) = self.fiche(id) {
            return fiche.content().titre_workshop;
        }
        let connus = self.distants.lock();
        let content = connus.contents.iter().find(|c| c.id == id);
        content.map_or_else(String::new, |c| c.titre_workshop.clone())
    }

    pub(crate) fn premier_dossier(&self) -> Option<PathBuf> {
        let dossiers = self.reglages.lock().dossiers.clone();
        dossiers.iter().find_map(|d| racine_de(Path::new(d)))
    }

    pub fn telecharger_dans(self: &Arc<Self>, id: &str, dossier: &str) -> Resultat<()> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let demande = self.preparer_dossier(id, dossier);
        self.laisser_dormir();
        demande
    }

    pub(crate) fn preparer_dossier(self: &Arc<Self>, id: &str, dossier: &str) -> Resultat<()> {
        let item = id.parse().map_err(|_| erreurs::lien_invalide())?;
        let dossier = noms::chemin_absolu(dossier)?;
        if !est_vide_ou_absent(&dossier) {
            return Err(erreurs::dossier_occupe(&dossier));
        }
        let page = self.atelier.detail(item).map_err(|e| de_steam(&e, id))?;
        if page.nature != Nature::Content || page.est_vide() {
            return Err(erreurs::lien_invalide());
        }
        let neuf = !dossier.exists();
        fs::create_dir_all(&dossier)
            .map_err(|e| Erreur::ecriture(dossier.display().to_string(), &e))?;
        let lien = LienPropose {
            dossier: Some(dossier.display().to_string()),
            titre_workshop: Some(page.titre.clone()),
            origine: OrigineLien::Aucune,
            ..crate::liens::lien_nu(id, page.titre)
        };
        if let Err(e) = self.enregistrer_liens(vec![lien]) {
            if neuf {
                let _ = fs::remove_dir(&dossier);
            }
            return Err(e);
        }
        self.recuperer(vec![Id::from(id)])
    }
}

fn est_vide_ou_absent(dossier: &Path) -> bool {
    match fs::read_dir(dossier) {
        Ok(mut entrees) => entrees.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

pub(crate) fn dossier_libre(parent: &Path, titre: &str, id: &str) -> Option<PathBuf> {
    let nom = noms::dossier_pour(titre, id);
    (1..100)
        .map(|n| match n {
            1 => parent.join(&nom),
            n => parent.join(format!("{nom} ({n})")),
        })
        .find(|dossier| est_vide_ou_absent(dossier))
}
