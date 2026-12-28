use super::{Comparaison, Decision, Ecart};
use crate::etat::Cochage;
use crate::types::{Changement, Changements, Choix, Contenu, Garder, Genre};
use crate::{note, regles, Langue};
use std::collections::{HashMap, HashSet};

pub(crate) fn empreinte(dossier: Option<Contenu>, en_ligne: Option<Contenu>) -> String {
    let cote = |contenu: Option<Contenu>| {
        contenu.map_or_else(
            || "-".to_owned(),
            |c| format!("{:x}.{:08x}", c.taille, c.crc),
        )
    };
    format!("{}/{}", cote(dossier), cote(en_ligne))
}

impl Comparaison {
    pub fn coches(&self, cochage: &Cochage) -> HashSet<&str> {
        let mut defauts: HashMap<&str, bool> = HashMap::new();
        for ecart in self.du_dossier() {
            *defauts.entry(regles::cle(&ecart.chemin)).or_default() |= ecart.dossier.is_some();
        }
        self.du_dossier()
            .filter(|e| {
                let defaut = defauts
                    .get(regles::cle(&e.chemin))
                    .copied()
                    .unwrap_or_default();
                cochage.choix(&e.chemin).unwrap_or(defaut)
            })
            .map(|e| e.chemin.as_str())
            .collect()
    }

    fn du_dossier(&self) -> impl Iterator<Item = &Ecart> {
        self.ecarts
            .iter()
            .filter(|e| self.sans_base || e.dossier != e.base)
    }

    pub fn changements_du_dossier(&self, cochage: &Cochage) -> Vec<Changement> {
        let coches = self.coches(cochage);
        self.du_dossier()
            .filter_map(|e| {
                let avant = if self.sans_base { e.en_ligne } else { e.base };
                let coche = coches.contains(e.chemin.as_str());
                changement(e, avant, e.dossier, coche)
            })
            .collect()
    }

    pub fn changements_en_ligne(&self) -> Option<Vec<Changement>> {
        self.en_ligne_connue.then(|| {
            self.ecarts
                .iter()
                .filter(|e| match self.sans_base {
                    true => e.decision != Decision::Publier,
                    false => e.en_ligne != e.base,
                })
                .filter_map(|e| {
                    let avant = if self.sans_base { e.dossier } else { e.base };
                    changement(e, avant, e.en_ligne, true)
                })
                .collect()
        })
    }

    pub fn changements(&self, id: &str, cochage: &Cochage, langue: Langue) -> Changements {
        let dossier = self.changements_du_dossier(cochage);
        Changements {
            id: id.to_owned(),
            note_proposee: note::proposer(&dossier, langue),
            dossier,
            workshop: self.changements_en_ligne(),
        }
    }

    pub fn gardes(&self, choix: &[Choix]) -> Vec<Changement> {
        let miens = choix.iter().filter(|c| c.garder == Garder::Mien);
        let cles: HashSet<&str> = miens.map(|c| regles::cle(&c.chemin)).collect();
        self.ecarts
            .iter()
            .filter(|e| !e.exclu && cles.contains(regles::cle(&e.chemin)))
            .filter_map(|e| changement(e, e.en_ligne, e.dossier, true))
            .collect()
    }
}

pub(super) fn changement(
    ecart: &Ecart,
    avant: Option<Contenu>,
    apres: Option<Contenu>,
    coche: bool,
) -> Option<Changement> {
    let (genre, taille) = match (avant, apres) {
        (None, Some(a)) => (Genre::Ajoute, a.taille),
        (Some(_), Some(a)) => (Genre::Modifie, a.taille),
        (Some(a), None) => (Genre::Supprime, a.taille),
        (None, None) => return None,
    };
    Some(Changement {
        chemin: ecart.chemin.clone(),
        type_asset: regles::type_d_asset(&ecart.chemin),
        genre,
        taille,
        taille_avant: avant.map(|a| a.taille),
        coche,
        conflit: ecart.decision == Decision::Conflit,
        conseil: ecart.conseil,
        exclu: ecart.exclu,
        date: ecart.date,
        empreinte: empreinte(ecart.dossier, ecart.en_ligne),
        groupe: regles::groupe(&ecart.chemin).map(str::to_owned),
    })
}
