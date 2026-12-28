use super::Moteur;
use crate::file::{Annonce, Cle};
use crate::{discord, erreurs};
use coeur::Resultat;

impl Moteur {
    pub fn regler_discord(&self, url: Option<String>) -> Resultat<()> {
        let url = url.as_deref().map(discord::nettoyer).transpose()?;
        if let Some(url) = &url {
            self.poste.verifier(url)?;
        }
        self.coffre.ecrire(url.as_deref())?;
        self.journal.note(match url {
            Some(_) => "Discord address saved",
            None => "Discord address removed",
        });
        Ok(())
    }

    pub fn tester_discord(&self) -> Resultat<()> {
        let url = self.coffre.lire().ok_or_else(erreurs::discord_refus)?;
        self.poste
            .essayer(self.langue(), &url)
            .map_err(|e| match e.code.as_str() {
                "discord_refus" => e,
                _ => erreurs::discord_essai(),
            })
    }

    pub fn renvoyer_annonce(&self, cle: Cle) -> Resultat<()> {
        let Some(annonces) = self.annonces_ratees.lock().get(&cle).cloned() else {
            return Ok(());
        };
        let url = self.coffre.lire().ok_or_else(erreurs::discord_refus)?;
        self.annoncer(&url, &annonces)?;
        self.annonces_ratees.lock().remove(&cle);
        self.file.changer(cle, |t| {
            t.erreur = t.erreur.take().filter(|e| !e.code.starts_with("discord_"));
        });
        Ok(())
    }

    pub(super) fn annonce_a_faire(&self, annonces: &mut Vec<Annonce>) -> Option<String> {
        annonces.retain(|a| a.discord);
        if annonces.is_empty() {
            None
        } else {
            self.coffre.lire()
        }
    }

    pub(super) fn annoncer(&self, url: &str, annonces: &[Annonce]) -> Resultat<()> {
        let auteur = self.identite().nom;
        let resultat = self
            .poste
            .annoncer(self.langue(), url, auteur.as_deref(), annonces);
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
}
