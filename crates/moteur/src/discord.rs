use crate::erreurs::{discord_echec, discord_refus};
use crate::file::Annonce;
use coeur::langue::valeurs;
use coeur::{Langue, Resultat};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::Agent;

const OR: u32 = 16_101_376;

const BLOCS: u32 = 1 << 15;

const SANS_APERCU: u32 = 1 << 2;

const LIGNES_AVEC_NOTE: usize = 10;

const NOTE_COURTE: usize = 120;

const TEXTE_MAX: usize = 4_000;

const TEXTE_SIMPLE_MAX: usize = 2_000;

const ESSAIS: usize = 3;

const PATIENCE_MAX: Duration = Duration::from_secs(15);

// ─── Envoyer ─────────────────────────────────────────────────────────────────────────────────────

pub enum Poste {
    Discord,
    Essai { prefixe: String, pause: Duration },
    Fichier(PathBuf),
}

impl Poste {
    pub fn verifier(&self, url: &str) -> Resultat<()> {
        let bonne = match self {
            Poste::Essai { prefixe, .. } => url.starts_with(prefixe.as_str()),
            _ => adresse_valide(url),
        };
        bonne.then_some(()).ok_or_else(discord_refus)
    }

    pub fn annoncer(
        &self,
        langue: Langue,
        url: &str,
        auteur: Option<&str>,
        annonces: &[Annonce],
    ) -> Resultat<()> {
        match composer(langue, auteur, annonces) {
            Some(texte) => self.envoyer(url, &texte),
            None => Ok(()),
        }
    }

    pub fn essayer(&self, langue: Langue, url: &str) -> Resultat<()> {
        let (titre, texte) = (
            langue.simple("discord.essai.titre"),
            langue.simple("discord.essai.texte"),
        );
        self.envoyer(url, &format!("### {titre}\n-# {texte}"))
    }

    fn envoyer(&self, url: &str, texte: &str) -> Resultat<()> {
        self.verifier(url)?;
        if let Poste::Fichier(chemin) = self {
            let _ = std::fs::write(chemin, texte);
            return Ok(());
        }
        let pause = match self {
            Poste::Essai { pause, .. } => *pause,
            _ => Duration::from_secs(2),
        };
        let agent = agent();
        let blocs = (
            format!("{url}?wait=true&with_components=true"),
            en_blocs(texte),
        );
        let simple = (format!("{url}?wait=true"), en_texte(texte));
        let mut forme = &blocs;
        let mut essai = 1;
        loop {
            match poster(&agent, &forme.0, &forme.1) {
                Reponse::Recu => return Ok(()),
                Reponse::Refus => return Err(discord_refus()),
                Reponse::MiseEnPage if std::ptr::eq(forme, &blocs) => {
                    forme = &simple;
                    continue;
                }
                Reponse::MiseEnPage => return Err(discord_echec()),
                Reponse::Plus(_) if essai >= ESSAIS => return Err(discord_echec()),
                Reponse::Plus(attente) => {
                    let attente = attente.unwrap_or(pause * essai as u32);
                    std::thread::sleep(attente.min(PATIENCE_MAX));
                }
            }
            essai += 1;
        }
    }
}

enum Reponse {
    Recu,
    MiseEnPage,
    Refus,
    Plus(Option<Duration>),
}

pub(crate) fn agent() -> Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into()
}

fn poster(agent: &Agent, url: &str, message: &Value) -> Reponse {
    let envoi = agent
        .post(url)
        .header("Content-Type", "application/json")
        .send(message.to_string());
    let Ok(mut reponse) = envoi else {
        return Reponse::Plus(None);
    };
    match reponse.status().as_u16() {
        200..=299 => Reponse::Recu,
        401 | 403 | 404 => Reponse::Refus,
        429 => {
            let corps = reponse.body_mut().read_to_string().unwrap_or_default();
            let attente = serde_json::from_str::<Value>(&corps)
                .ok()
                .and_then(|v| v.get("retry_after")?.as_f64())
                .filter(|s| s.is_finite() && *s >= 0.0)
                .map(|s| Duration::from_secs_f64(s.min(PATIENCE_MAX.as_secs_f64())));
            Reponse::Plus(attente)
        }
        400..=499 => Reponse::MiseEnPage,
        _ => Reponse::Plus(None),
    }
}

// ─── L'adresse ───────────────────────────────────────────────────────────────────────────────────

fn adresse_valide(url: &str) -> bool {
    let Some(reste) = url.strip_prefix("https://") else {
        return false;
    };
    let Some((hote, chemin)) = reste.split_once('/') else {
        return false;
    };
    let connu = matches!(
        hote,
        "discord.com" | "ptb.discord.com" | "canary.discord.com" | "discordapp.com"
    );
    let morceaux: Vec<&str> = chemin.split('/').collect();
    let (id, jeton) = match morceaux.as_slice() {
        ["api", "webhooks", id, jeton] => (*id, *jeton),
        ["api", version, "webhooks", id, jeton] if version.starts_with('v') => (*id, *jeton),
        _ => return false,
    };
    connu
        && !id.is_empty()
        && id.bytes().all(|o| o.is_ascii_digit())
        && !jeton.is_empty()
        && jeton
            .bytes()
            .all(|o| o.is_ascii_alphanumeric() || matches!(o, b'-' | b'_'))
}

pub fn nettoyer(url: &str) -> Resultat<String> {
    let url = url.trim().split(['?', '#']).next().unwrap_or_default();
    let url = url.trim_end_matches('/');
    if url.is_empty() {
        Err(discord_refus())
    } else {
        Ok(url.to_owned())
    }
}

// ─── Le message ──────────────────────────────────────────────────────────────────────────────────

fn composer(langue: Langue, auteur: Option<&str>, annonces: &[Annonce]) -> Option<String> {
    let premiere = annonces.first()?;
    let mut texte = String::new();
    if let [a] = annonces {
        let titre = langue.phrase("discord.un", &valeurs([("nom", lien(a).into())]));
        let _ = writeln!(texte, "### {titre}");
        if !a.note.trim().is_empty() {
            let _ = writeln!(texte, "{}", a.note.trim());
        }
        let mut du_pied = valeurs([("version", a.version.into()), ("n", a.fichiers.into())]);
        let pied = match auteur {
            Some(auteur) => {
                du_pied.insert("auteur".into(), auteur.into());
                langue.phrase("discord.pied_auteur", &du_pied)
            }
            None => langue.phrase("discord.pied", &du_pied),
        };
        let _ = write!(texte, "-# {pied}");
        return Some(texte);
    }
    let premiere = premiere.note.trim();
    let commune = annonces.iter().all(|a| a.note.trim() == premiere);
    let titre = langue.phrase(
        "discord.plusieurs",
        &valeurs([("n", annonces.len().into())]),
    );
    let _ = writeln!(texte, "### {titre}");
    if commune && !premiere.is_empty() {
        let _ = writeln!(texte, "{premiere}");
    }
    let avec_notes = !commune && annonces.len() <= LIGNES_AVEC_NOTE;
    for a in annonces {
        let ligne = langue.phrase(
            "discord.ligne",
            &valeurs([
                ("nom", lien(a).into()),
                ("version", a.version.into()),
                ("n", a.fichiers.into()),
            ]),
        );
        let _ = writeln!(texte, "{ligne}");
        let note = a.note.split_whitespace().collect::<Vec<_>>().join(" ");
        if avec_notes && !note.is_empty() {
            let _ = writeln!(texte, "{}", couper(&note, NOTE_COURTE));
        }
    }
    if let Some(auteur) = auteur {
        let par = langue.phrase("discord.auteur", &valeurs([("auteur", auteur.into())]));
        let _ = write!(texte, "-# {par}");
    }
    Some(texte.trim_end().to_owned())
}

fn en_blocs(texte: &str) -> Value {
    json!({
        "flags": BLOCS,
        "allowed_mentions": { "parse": [] },
        "components": [{
            "type": 17,
            "accent_color": OR,
            "components": [{ "type": 10, "content": couper(texte, TEXTE_MAX) }],
        }],
    })
}

fn en_texte(texte: &str) -> Value {
    json!({
        "flags": SANS_APERCU,
        "allowed_mentions": { "parse": [] },
        "content": couper(texte, TEXTE_SIMPLE_MAX),
    })
}

fn lien(a: &Annonce) -> String {
    let nom = a.nom.replace('[', "(").replace(']', ")");
    format!(
        "[{nom}](https://steamcommunity.com/sharedfiles/filedetails/?id={})",
        a.id
    )
}

fn couper(texte: &str, max: usize) -> String {
    if texte.chars().count() <= max {
        return texte.to_owned();
    }
    let coupe: String = texte.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", coupe.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fr() -> Langue {
        Langue::nommee("fr").unwrap()
    }

    fn annonce(id: u32, nom: &str, version: u32, fichiers: usize, note: &str) -> Annonce {
        Annonce {
            id: id.to_string(),
            nom: nom.into(),
            version,
            fichiers,
            note: note.into(),
            discord: true,
        }
    }

    #[test]
    fn un_addon() {
        let a = || [annonce(905, "Lampe tempête", 42, 28, "Ajoute 18 couleurs.")];
        assert_eq!(
            composer(fr(), Some("Lina"), &a()).unwrap(),
            "### Content en ligne\u{a0}: [Lampe tempête](https://steamcommunity.com/sharedfiles/filedetails/?id=905)\n\
             Ajoute 18 couleurs.\n\
             -# Version 42, 28 fichiers. Publié par Lina."
        );
        assert!(composer(fr(), None, &a())
            .unwrap()
            .ends_with("28 fichiers."));
    }

    #[test]
    fn plusieurs_addons() {
        let meme = [
            annonce(5, "UI", 42, 28, "Noé"),
            annonce(8, "Animations [x]", 7, 1, "Noé"),
        ];
        let texte = composer(fr(), Some("Lina"), &meme).unwrap();
        assert!(texte.starts_with("### 2 Contents en ligne\nNoé\n[UI](https"));
        assert!(texte.contains("\n[Animations (x)](https"));
        assert!(texte.contains("version 7, 1 fichier\n"));
        assert_eq!(texte.matches("Noé").count(), 1);

        let longue = "mot ".repeat(60);
        let autres = [
            annonce(5, "UI", 42, 28, "Une"),
            annonce(8, "Anim", 7, 12, &longue),
        ];
        let texte = composer(fr(), Some("Lina"), &autres).unwrap();
        let lignes: Vec<&str> = texte.lines().collect();
        assert_eq!((lignes.len(), lignes[2]), (6, "Une"));
        assert!(lignes[4].ends_with('…') && lignes[4].chars().count() <= NOTE_COURTE);

        let beaucoup: Vec<Annonce> = (1..=11)
            .map(|n| annonce(n, "X", 1, 1, &format!("note {n}")))
            .collect();
        let texte = composer(fr(), Some("Lina"), &beaucoup).unwrap();
        assert!(!texte.contains("note 3"));
        assert_eq!(composer(fr(), Some("Lina"), &[]), None);
    }

    #[test]
    fn adresses() {
        for bonne in [
            "https://discord.com/api/webhooks/123/abc-DEF_9",
            "https://ptb.discord.com/api/v10/webhooks/123/abc",
        ] {
            assert!(adresse_valide(bonne), "{bonne}");
        }
        for fausse in [
            "http://discord.com/api/webhooks/123/abc",
            "https://discord.com.pirate.fr/api/webhooks/123/abc",
            "https://discord.com@pirate.fr/api/webhooks/123/abc",
            "https://discord.com/api/webhooks/123/",
            "https://discord.com/api/webhooks/123/a/../../x",
            "https://discord.com/channels/1/2",
            "",
        ] {
            assert!(!adresse_valide(fausse), "{fausse}");
        }
        assert_eq!(nettoyer("  https://x/y/?a=1 ").unwrap(), "https://x/y");
    }
}
