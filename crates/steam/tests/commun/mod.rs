#![allow(dead_code)]
use std::path::PathBuf;
use std::time::Duration;
use steam::simule::{AtelierSimule, Effet, Operation, Panne, PublicationSimulee, Reglages};
use steam::*;
use tempfile::TempDir;

pub const LINA: u64 = 76_561_198_000_000_001;
pub const OMAR: u64 = 76_561_198_000_000_002;
pub const INCONNU: u64 = 76_561_198_000_000_066;
pub const ID: Id = 9_600_000_005;
pub const DERNIERE: u32 = 11;

pub struct Banc {
    pub dossier: TempDir,
    pub lina: AtelierSimule,
    pub base: u64,
}

pub fn gma(texte: &str) -> Vec<u8> {
    format!("GMAD\x03{texte}").into_bytes()
}

pub fn banc() -> Banc {
    banc_avec(Reglages::default())
}

pub fn banc_avec(reglages: Reglages) -> Banc {
    let dossier = tempfile::tempdir().unwrap();
    let lina =
        AtelierSimule::ouvrir(&dossier.path().join("w"), LINA, reglages, Delais::courts()).unwrap();
    lina.nommer(LINA, "Lina").unwrap();
    lina.nommer(OMAR, "Omar").unwrap();
    lina.ajouter_item(ID, "Sons", LINA, &[OMAR]).unwrap();
    let base = lina.publier_comme(&de(OMAR, "v1")).unwrap();
    let banc = Banc {
        dossier,
        lina,
        base,
    };
    pret(&banc.lina);
    banc
}

pub fn pret(atelier: &AtelierSimule) {
    assert!(atelier.attendre_connexion(Duration::from_secs(5), &Annulation::nouvelle()));
}

pub fn de(par: u64, version: &str) -> PublicationSimulee {
    PublicationSimulee {
        par,
        id: ID,
        gma: gma(&format!("contenu {version}")),
        note: format!("note {version}"),
        metadonnees: format!(r#"{{"v":"{version}","p":"{par}"}}"#),
    }
}

impl Banc {
    pub fn preparer(&self, nom: &str) -> PathBuf {
        let dossier = self.dossier.path().join(nom);
        std::fs::create_dir_all(&dossier).unwrap();
        std::fs::write(dossier.join("contenu.gma"), gma(nom)).unwrap();
        dossier
    }

    pub fn envoi(&self, version: &str) -> Envoi {
        Envoi {
            id: ID,
            dossier: self.preparer(version),
            note: format!("note {version}"),
            metadonnees: format!(r#"{{"v":"{version}","p":"{LINA}"}}"#),
            maj_le_attendue: Some(self.base),
            metadonnees_attendues: None,
        }
    }

    pub fn creation(&self, titre: &str) -> Creation {
        Creation {
            genre: "tool".into(),
            titre: titre.into(),
            visibilite: Visibilite::Moi,
            image: None,
            dossier: self.preparer(titre),
            note: "Première version".into(),
            metadonnees: format!(r#"{{"v":1,"n":"{titre}"}}"#),
            item: None,
        }
    }

    pub fn panne(&self, operation: Operation, etape: u32, effet: Effet) {
        self.lina
            .programmer(Panne::nouvelle(operation, etape, effet));
    }

    pub fn versions(&self) -> usize {
        self.lina.item(ID).unwrap().versions.len()
    }

    pub fn publier(&self, envoi: &Envoi) -> (Resultat<Publication>, Vec<Etape>) {
        let mut etapes = Vec::new();
        let resultat = publier_avec_reprises(
            &self.lina,
            envoi,
            &Politique::courte(),
            &Annulation::nouvelle(),
            &mut |e| etapes.push(e),
        );
        (resultat, etapes)
    }

    pub fn creer(&self, creation: &Creation) -> Resultat<Publication> {
        creer_avec_reprises(
            &self.lina,
            creation,
            &self.lina.numeros(),
            &Politique::courte(),
            &Annulation::nouvelle(),
            &mut |_| {},
        )
    }
}

pub fn telecharger(atelier: &dyn Atelier, id: Id) -> Resultat<Telechargement> {
    atelier.telecharger(id, &mut |_| {}, &Annulation::nouvelle())
}
