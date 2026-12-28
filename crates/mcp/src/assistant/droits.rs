use super::{Assistant, Etat, Interne};
use crate::outils;
use crate::soucis::Souci;
use crate::suivis::Etape;
use coeur::types::Id;
use coeur::Resultat;
use moteur::stockage;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Niveau {
    #[default]
    Arrete,
    Regarder,
    Demander,
    Autoriser,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Droits {
    pub niveau: Niveau,
    pub contents: BTreeSet<Id>,
}

// ─── Réglage ─────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    pub fn regler(&self, niveau: Niveau, contents: Vec<Id>) -> Resultat<Etat> {
        let droits = Droits {
            niveau,
            contents: contents.into_iter().collect(),
        };
        let mut interne = self.interne.lock();
        let mut garde = Ok(());
        if droits != interne.droits {
            garde = self.garder(&droits);
            if garde.is_ok() {
                interne.droits = droits;
            } else {
                let avant = &mut interne.droits;
                avant.niveau = avant.niveau.min(droits.niveau);
                avant.contents.retain(|id| droits.contents.contains(id));
            }
            self.moteur.journal().note(format!(
                "assistant: level set to {:?}, content packs allowed without a click: {}",
                interne.droits.niveau,
                interne.droits.contents.len()
            ));
        }
        if self.niveau(&interne) < Niveau::Demander {
            self.retirer(&mut interne, |_| true, Etape::Annule);
        }
        let etat = self.dire(interne);
        garde.map(|()| etat)
    }

    fn garder(&self, droits: &Droits) -> Resultat<()> {
        stockage::ecrire(&self.fichier, droits).inspect_err(|_| {
            let _ = std::fs::remove_file(&self.fichier);
        })
    }

    pub fn couper(&self) -> Resultat<Etat> {
        let mut interne = self.interne.lock();
        interne.droits.niveau = Niveau::Arrete;
        let garde = self.garder(&interne.droits);
        self.moteur
            .journal()
            .note("assistant: disconnected by the user");
        self.retirer(&mut interne, |_| true, Etape::Annule);
        for connexion in std::mem::take(&mut interne.connexions).into_values() {
            connexion.coupure.notify_one();
        }
        let etat = self.dire(interne);
        garde.map(|()| etat)
    }
}

// ─── Contrôle ────────────────────────────────────────────────────────────────────────────────────

impl Assistant {
    pub(super) fn niveau(&self, interne: &Interne) -> Niveau {
        match interne.droits.niveau {
            niveau if self.moteur.en_lecture() => niveau.min(Niveau::Regarder),
            niveau => niveau,
        }
    }

    pub(super) fn niveau_de(&self, interne: &Interne, connexion: u64) -> Niveau {
        match interne.connexions.get(&connexion) {
            None => Niveau::Arrete,
            Some(c) if c.lecture => self.niveau(interne).min(Niveau::Regarder),
            Some(_) => self.niveau(interne),
        }
    }

    pub(crate) fn niveau_reel(&self, connexion: u64) -> (Niveau, Vec<Id>) {
        let interne = self.interne.lock();
        let contents = interne.droits.contents.iter().cloned().collect();
        (self.niveau_de(&interne, connexion), contents)
    }

    pub(super) fn permettre(
        &self,
        interne: &Interne,
        connexion: u64,
        outil: &str,
    ) -> Result<(), Souci> {
        let niveau = self.niveau_de(interne, connexion);
        if niveau == Niveau::Arrete {
            return Err(Souci::nouveau(
                "assistant_off",
                format!("The user has not allowed assistants in {}.", self.nom),
                &ou_le_permettre(&self.nom),
            ));
        }
        let outil = outils::trouver(outil).ok_or_else(outil_inconnu)?;
        if outil.droit <= niveau {
            Ok(())
        } else if self.moteur.en_lecture() || self.niveau(interne) > niveau {
            Err(coeur::Erreur::simple("mode_lecture").into())
        } else {
            Err(Souci::nouveau(
                "not_allowed",
                "The user lets assistants look, not change anything.",
                &ou_le_permettre(&self.nom),
            ))
        }
    }
}

fn ou_le_permettre(nom: &str) -> String {
    format!("Stop here. Tell the user they can allow it in {nom}: Settings, \"Assistant (MCP)\".")
}

pub(super) fn outil_inconnu() -> Souci {
    Souci::nouveau(
        "unknown_tool",
        "This tool does not exist.",
        "Use a tool from the list.",
    )
}
