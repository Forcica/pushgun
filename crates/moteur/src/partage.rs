use crate::fiche::Fiche;
use crate::plis::{self, Cles};
use crate::Moteur;
use coeur::types::{Destination, Salon};
use coeur::version::{Metadonnees, Partage, Personne};
use coeur::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const PERSONNES_MAX: usize = 8;

// ─── Ce qui reste secret ─────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Secrets {
    #[serde(rename = "c", skip_serializing_if = "Option::is_none")]
    cle: Option<String>,
    #[serde(rename = "w")]
    pub webhooks: BTreeMap<String, String>,
}

impl Secrets {
    pub const ANCIEN: &'static str = "1";

    pub fn lire(texte: &str) -> Self {
        serde_json::from_str(texte).unwrap_or_else(|_| Secrets {
            cle: None,
            webhooks: BTreeMap::from([(Self::ANCIEN.to_owned(), texte.to_owned())]),
        })
    }

    fn cles(&self) -> Option<Cles> {
        Cles::lire(self.cle.as_deref()?)
    }
}

impl Moteur {
    pub(crate) fn secrets(&self) -> Secrets {
        let lus = self.coffre.lire();
        lus.map(|t| Secrets::lire(&t)).unwrap_or_default()
    }

    pub(crate) fn changer_secrets(&self, changement: impl FnOnce(&mut Secrets)) -> Resultat<()> {
        let _seul = self.secrets.lock();
        let avant = self.secrets();
        let mut neufs = avant.clone();
        changement(&mut neufs);
        if neufs == avant {
            return Ok(());
        }
        if neufs == Secrets::default() {
            return self.coffre.ecrire(None);
        }
        let texte = serde_json::to_string(&neufs)
            .map_err(|e| Erreur::inattendu(format!("secrets: {e}")))?;
        self.coffre.ecrire(Some(&texte))
    }

    fn mes_cles(&self) -> Option<Cles> {
        if let Some(cles) = self.secrets().cles() {
            return Some(cles);
        }
        let neuves = Cles::neuves();
        let ecrit = self.changer_secrets(|s| {
            if s.cles().is_none() {
                s.cle = Some(neuves.ecrire());
            }
        });
        if let Err(e) = ecrit {
            self.journal.erreur(format!("Discord key: {e}"));
            return None;
        }
        self.secrets().cles()
    }

    // ─── Quel webhook ────────────────────────────────────────────────────────────────────────────

    pub(crate) fn salon_de(&self, id: &str) -> Option<(Salon, String)> {
        let salon = {
            let reglages = self.reglages.lock();
            let choisi = |s: &&Salon| {
                let contents = s.contents.as_ref();
                contents.is_some_and(|c| c.iter().any(|c| c == id))
            };
            let trouve = reglages.salons.iter().find(choisi);
            let reste = || reglages.salons.iter().find(|s| s.contents.is_none());
            trouve.or_else(reste).cloned()?
        };
        let url = self.secrets().webhooks.remove(&salon.id)?;
        Some((salon, url))
    }

    pub(crate) fn webhook_de(&self, id: &str) -> Option<String> {
        if let Some((_, url)) = self.salon_de(id) {
            return Some(url);
        }
        self.webhook_recu(&self.partage_en_ligne(id)?)
    }

    pub fn annonce_prevue(&self, id: &str) -> Option<Destination> {
        if !self.reglages.lock().discord_actif {
            return None;
        }
        if let Some((salon, _)) = self.salon_de(id) {
            return Some(Destination {
                nom: salon.nom,
                de: None,
            });
        }
        let partage = self.partage_en_ligne(id)?;
        self.webhook_recu(&partage).map(|_| Destination {
            nom: String::new(),
            de: Some(partage.nom),
        })
    }

    fn partage_en_ligne(&self, id: &str) -> Option<Partage> {
        let fiche = self.fiche(id).ok()?;
        let etat = fiche.etat.lock();
        etat.garde.en_ligne.as_ref()?.fiche()?.partage
    }

    fn webhook_recu(&self, partage: &Partage) -> Option<String> {
        let plis = partage.personnes.iter().filter_map(|p| p.pli.as_deref());
        let mut plis = plis.peekable();
        plis.peek()?;
        let cles = self.secrets().cles()?;
        plis.find_map(|pli| cles.ouvrir(pli))
            .filter(|url| self.poste.verifier(url).is_ok())
    }

    // ─── Donner aux contributeurs ────────────────────────────────────────────────────────────────

    pub(crate) fn partager(
        &self,
        fiche: &Fiche,
        en_ligne: Option<&Metadonnees>,
        (steam_id, nom): (&str, &str),
    ) -> Option<Partage> {
        let mut partage = en_ligne.and_then(|m| m.partage.clone()).unwrap_or_default();
        let proprietaire = fiche.etat.lock().proprietaire();
        let a_moi = proprietaire.is_some_and(|p| p.to_string() == steam_id);
        let je_gere = partage.gerant.is_empty() || partage.gerant == steam_id || a_moi;
        let local = self.salon_de(&fiche.id);
        let mut donner = None;
        match &local {
            Some((salon, url)) if salon.contributeurs && je_gere => {
                let trace = plis::trace(url);
                if !partage.adresse.is_empty() && partage.adresse != trace {
                    partage.personnes.clear();
                }
                partage.gerant = steam_id.to_owned();
                partage.nom = nom.to_owned();
                partage.adresse = trace;
                donner = Some(url.clone());
            }
            _ if partage.gerant == steam_id => {
                let mut personnes = std::mem::take(&mut partage.personnes);
                personnes.iter_mut().for_each(|p| p.pli = None);
                partage = Partage {
                    personnes,
                    ..Partage::default()
                };
            }
            _ => donner = self.webhook_recu(&partage),
        }
        if local.is_none() && (!a_moi || partage != Partage::default()) {
            if let Some(cles) = self.mes_cles() {
                presenter(&mut partage.personnes, steam_id, &cles.publique());
            }
        }
        if let Some(url) = donner {
            for personne in partage.personnes.iter_mut().filter(|p| p.pli.is_none()) {
                personne.pli = plis::fermer(&personne.cle, &url);
            }
        }
        (partage != Partage::default()).then_some(partage)
    }
}

fn presenter(personnes: &mut Vec<Personne>, steam_id: &str, cle: &str) {
    if personnes.iter().any(|p| p.cle == cle) {
        return;
    }
    if personnes.len() >= PERSONNES_MAX {
        personnes.remove(0);
    }
    personnes.push(Personne {
        steam_id: steam_id.to_owned(),
        cle: cle.to_owned(),
        pli: None,
    });
}
