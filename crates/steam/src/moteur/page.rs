use super::Moteur;
use crate::fichiers::preparer_page;
use crate::pilote::*;
use crate::{Atelier, Details, Modification, Resultat};
use std::time::Instant;

impl Moteur {
    pub(super) fn modifier_page(&self, voulue: &Modification) -> Resultat<Details> {
        self.partage.verifier_permis()?;
        let fiche = preparer_page(voulue)?;
        let _un_seul = self.un_seul_envoi()?;
        let avant = self.detail(voulue.id)?;
        Self::verifier_item(&avant)?;
        if voulue.est_vide() {
            return Ok(avant);
        }
        let colis = Colis {
            id: voulue.id,
            contenu: None,
            fiche: Some(fiche.clone()),
        };
        self.envoyer(colis, &avant, &mut |_| {})?;
        let fin = Instant::now() + self.delais.relecture;
        loop {
            let vue = self.detail(voulue.id);
            if let Ok(page) = &vue {
                if fiche.se_voit(page, &avant) {
                    return vue;
                }
            }
            if Instant::now() >= fin {
                return Ok(fiche.appliquee(vue.unwrap_or(avant)));
            }
            std::thread::sleep(self.delais.pas_relecture);
        }
    }
}

impl Fiche {
    fn se_voit(&self, page: &Details, avant: &Details) -> bool {
        self.titre.as_ref().is_none_or(|t| *t == page.titre)
            && self.visibilite.is_none_or(|v| v == page.visibilite)
            && self.image.is_none() | (page.image != avant.image)
            && self.etiquettes.as_ref().is_none_or(|voulues| {
                voulues.len() == page.etiquettes.len()
                    && voulues
                        .iter()
                        .all(|v| page.etiquettes.iter().any(|e| e.eq_ignore_ascii_case(v)))
            })
    }

    fn appliquee(self, page: Details) -> Details {
        Details {
            titre: self.titre.unwrap_or(page.titre),
            visibilite: self.visibilite.unwrap_or(page.visibilite),
            etiquettes: self.etiquettes.unwrap_or(page.etiquettes),
            ..page
        }
    }
}
