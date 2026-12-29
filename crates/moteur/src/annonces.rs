use super::Moteur;
use crate::file::{Annonce, Cle};
use crate::partage::Secrets;
use crate::{discord, erreurs, stockage};
use coeur::types::{Id, Salon, SalonVoulu};
use coeur::version::Passage;
use coeur::{Erreur, Resultat};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

const FICHIER: &str = "annonces.json";
const SALONS_MAX: usize = 10;
const NOM_MAX: usize = 40;

pub(crate) fn lire_les_vues(donnees: &Path) -> Resultat<BTreeMap<Id, u32>> {
    Ok(stockage::lire(&donnees.join(FICHIER))?
        .bon()
        .unwrap_or_default())
}

// ─── Régler ──────────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn enregistrer_salon(&self, voulu: SalonVoulu) -> Resultat<()> {
        let url = voulu.url.as_deref().map(discord::nettoyer).transpose()?;
        if let Some(url) = &url {
            self.poste.verifier(url)?;
        }
        let connus = self.reglages.lock().salons.clone();
        let connu = |id: &String| connus.iter().any(|s| s.id == *id);
        let id = match voulu.id.filter(connu) {
            Some(id) => id,
            None if url.is_none() => return Err(erreurs::discord_refus()),
            None if connus.len() >= SALONS_MAX => return Err(Erreur::simple("trop_de_webhooks")),
            None => numero_libre(&connus),
        };
        if let Some(url) = url {
            self.changer_secrets(|s| {
                s.webhooks.insert(id.clone(), url);
            })?;
        }
        let salon = Salon {
            id,
            nom: voulu.nom.trim().chars().take(NOM_MAX).collect(),
            contents: voulu.contents,
            contributeurs: voulu.contributeurs,
        };
        self.changer_reglages(|r| r.garder_salon(salon))?;
        self.journal.note("Discord webhook saved");
        self.noter_les_vues()
    }

    pub fn retirer_salon(&self, id: &str) -> Resultat<()> {
        self.changer_secrets(|s| {
            s.webhooks.remove(id);
        })?;
        self.changer_reglages(|r| r.salons.retain(|s| s.id != id))?;
        self.journal.note("Discord webhook removed");
        Ok(())
    }

    pub fn tester_salon(&self, id: &str) -> Resultat<()> {
        let url = self.secrets().webhooks.remove(id);
        let url = url.ok_or_else(erreurs::discord_refus)?;
        self.poste
            .essayer(self.langue(), &url)
            .map_err(|e| match e.code.as_str() {
                "discord_refus" => e,
                _ => erreurs::discord_essai(),
            })
    }

    // ─── Annoncer ────────────────────────────────────────────────────────────────────────────────

    pub fn renvoyer_annonce(&self, cle: Cle) -> Resultat<()> {
        let Some(annonces) = self.annonces_ratees.lock().get(&cle).cloned() else {
            return Ok(());
        };
        self.annoncer_les_miennes(cle, &annonces)?;
        self.file.changer(cle, |t| {
            t.erreur = t.erreur.take().filter(|e| !e.code.starts_with("discord_"));
        });
        Ok(())
    }

    pub(super) fn annonces_a_faire(&self, annonces: &[Annonce]) -> Vec<Annonce> {
        let mut a_faire = annonces.to_vec();
        a_faire.retain(|a| a.discord && self.webhook_de(&a.id).is_some());
        a_faire
    }

    pub(super) fn annoncer_les_miennes(&self, cle: Cle, annonces: &[Annonce]) -> Resultat<()> {
        let auteur = self.identite().nom;
        let mut ratees = Vec::new();
        let mut refus = None;
        for (url, annonces) in self.par_webhook(annonces) {
            if let Err(e) = self.annoncer(&url, auteur.as_deref(), &annonces) {
                ratees.extend(annonces);
                refus = refus.or(Some(e));
            }
        }
        let mut gardees = self.annonces_ratees.lock();
        match refus {
            Some(e) => {
                gardees.insert(cle, ratees);
                Err(e)
            }
            None => {
                gardees.remove(&cle);
                Ok(())
            }
        }
    }

    fn par_webhook(&self, annonces: &[Annonce]) -> Vec<(String, Vec<Annonce>)> {
        let mut groupes: Vec<(String, Vec<Annonce>)> = Vec::new();
        for annonce in annonces {
            let Some(url) = self.webhook_de(&annonce.id) else {
                continue;
            };
            match groupes.iter_mut().find(|(connue, _)| *connue == url) {
                Some((_, groupe)) => groupe.push(annonce.clone()),
                None => groupes.push((url, vec![annonce.clone()])),
            }
        }
        groupes
    }

    fn annoncer(&self, url: &str, auteur: Option<&str>, annonces: &[Annonce]) -> Resultat<()> {
        let resultat = self.poste.annoncer(self.langue(), url, auteur, annonces);
        match &resultat {
            Ok(()) => self.journal.note(format!(
                "Discord announcement sent, content packs: {}",
                annonces.len()
            )),
            Err(e) => self
                .journal
                .erreur(format!("Discord announcement: {}", e.code)),
        }
        resultat
    }

    // ─── Annoncer pour un contributeur ───────────────────────────────────────────────────────────

    pub(crate) fn noter_ma_version(&self, id: &str, version: u32) {
        let mut vues = self.annonces_vues.lock();
        if let Some(vue) = vues.get_mut(id).filter(|v| **v < version) {
            *vue = version;
            self.garder_les_vues(&vues);
        }
    }

    fn noter_les_vues(&self) -> Resultat<()> {
        let mut vues = self.annonces_vues.lock();
        for fiche in self.toutes() {
            let suivi = self
                .salon_de(&fiche.id)
                .is_some_and(|(s, _)| s.contributeurs);
            let version = fiche.etat.lock().numero_en_ligne();
            match version.filter(|_| suivi) {
                Some(version) => {
                    vues.entry(fiche.id.clone()).or_insert(version);
                }
                None => {
                    vues.remove(&fiche.id);
                }
            }
        }
        stockage::ecrire(&self.donnees.join(FICHIER), &*vues)
    }

    fn garder_les_vues(&self, vues: &BTreeMap<Id, u32>) {
        if let Err(e) = stockage::ecrire(&self.donnees.join(FICHIER), vues) {
            self.journal.erreur(format!("announced versions: {e}"));
        }
    }

    pub(crate) fn annoncer_les_autres(self: &Arc<Self>) {
        let actif = self.reglages.lock().discord_actif;
        if self.lecture || !actif {
            return;
        }
        let mut groupes: Vec<(String, String, Vec<Annonce>)> = Vec::new();
        for fiche in self.toutes() {
            let Some((_, url)) = self.salon_de(&fiche.id).filter(|(s, _)| s.contributeurs) else {
                continue;
            };
            let Some((version, passages)) = self.passages_a_annoncer(&fiche.id) else {
                continue;
            };
            let nom = fiche.nom();
            for passage in passages {
                let annonce = Annonce {
                    id: fiche.id.clone(),
                    nom: nom.clone(),
                    version: passage.version,
                    fichiers: (passage.ajoutes + passage.modifies + passage.supprimes) as usize,
                    note: passage.note,
                    discord: true,
                };
                let meme = |(u, a, _): &&mut (String, String, _)| *u == url && *a == passage.auteur;
                match groupes.iter_mut().find(meme) {
                    Some((.., annonces)) => annonces.push(annonce),
                    None => groupes.push((url.clone(), passage.auteur, vec![annonce])),
                }
            }
            self.noter_ma_version(&fiche.id, version);
        }
        if groupes.is_empty() {
            return;
        }
        self.en_arriere_plan(move |m| {
            for (url, auteur, annonces) in groupes {
                let envoi = m.annoncer(&url, Some(&auteur), &annonces);
                if envoi.is_err_and(|e| e.est("discord_echec")) {
                    m.reprendre_plus_tard(&annonces);
                }
            }
        });
    }

    fn passages_a_annoncer(&self, id: &str) -> Option<(u32, Vec<Passage>)> {
        let fiche = self.fiche(id).ok()?;
        let en_ligne = {
            let etat = fiche.etat.lock();
            if etat.hors_outil() || etat.suspens.is_some() {
                return None;
            }
            etat.garde.en_ligne.as_ref()?.fiche()?
        };
        let vue = {
            let mut vues = self.annonces_vues.lock();
            if !vues.contains_key(id) {
                vues.insert(id.to_owned(), en_ligne.version);
                self.garder_les_vues(&vues);
            }
            vues[id]
        };
        if en_ligne.version <= vue || self.occupe(id) {
            return None;
        }
        let a_dire = |p: &Passage| p.version > vue && !p.annoncee && !p.auteur.is_empty();
        let mut passages: Vec<Passage> = en_ligne.historique.into_iter().filter(a_dire).collect();
        passages.sort_by_key(|p| p.version);
        Some((en_ligne.version, passages))
    }

    fn reprendre_plus_tard(&self, annonces: &[Annonce]) {
        let mut vues = self.annonces_vues.lock();
        for annonce in annonces {
            if let Some(vue) = vues.get_mut(&annonce.id) {
                *vue = (*vue).min(annonce.version.saturating_sub(1));
            }
        }
        self.garder_les_vues(&vues);
    }
}

fn numero_libre(salons: &[Salon]) -> String {
    let ancien: u32 = Secrets::ANCIEN.parse().unwrap_or(1);
    let plus_grand = salons.iter().filter_map(|s| s.id.parse().ok()).max();
    plus_grand.map_or(ancien, |n: u32| n + 1).to_string()
}
