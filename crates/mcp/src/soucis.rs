use coeur::erreur::Action;
use coeur::langue::Valeur;
use coeur::{Erreur, Langue};
use moteur::{reste, Reste};
use serde_json::{json, Value};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct Souci {
    pub code: String,
    pub message: String,
    pub suite: String,
    chemin: Option<Box<str>>,
    technique: Option<Box<str>>,
    incertain: bool,
    rapporte: bool,
}

impl Souci {
    pub fn nouveau(code: &str, message: impl Into<String>, suite: &str) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
            suite: suite.to_owned(),
            chemin: None,
            technique: None,
            incertain: false,
            rapporte: false,
        }
    }

    pub fn phrase(&self) -> String {
        if self.rapporte {
            format!("This did not work ({}). {}", self.code, self.suite)
        } else {
            format!("{} {}", self.message, self.suite)
        }
    }

    pub fn arguments(message: impl Into<String>) -> Self {
        Self::nouveau(
            "invalid_arguments",
            message,
            "Fix the arguments and call the tool again.",
        )
    }

    pub fn inconnu() -> Self {
        Self::nouveau(
            "unknown_content_pack",
            "No content pack has this content_id.",
            "Call list_contents to get the right content_id.",
        )
    }

    pub fn vue(&self) -> Value {
        let mut vue = json!({
            "code": self.code,
            "message": self.message,
            "next": self.suite,
        });
        if let Some(chemin) = &self.chemin {
            vue["path"] = json!(chemin);
        }
        if let Some(technique) = &self.technique {
            vue["technical"] = json!(technique);
        }
        if self.incertain {
            vue["outcome"] = json!("unknown");
        }
        vue
    }
}

// ─── Erreurs du moteur ───────────────────────────────────────────────────────────────────────────

const PAS_ENCORE: &str = "Do not publish again now. Wait a few minutes, then call check_contents.";

impl From<Erreur> for Souci {
    fn from(e: Erreur) -> Self {
        let anglais = Langue::SECOURS;
        let mut dite = e.clone();
        if let Some(Valeur::Texte(nom)) = dite.valeurs.get_mut("auteur") {
            *nom = format!("{nom:?}");
        }
        let page = e.est("fiche_incertaine");
        let incertain = reste(&e) == Reste::Inconnu;
        let message = format!("{}. {}", dite.titre(anglais), dite.detail(anglais));
        Self {
            message: cacher(&match e.code.as_str() {
                "envoi_en_suspens" => message,
                _ if incertain => format!("{message} It may be online: nobody knows yet."),
                _ => message,
            }),
            suite: match incertain {
                true => PAS_ENCORE.to_owned(),
                false => suite(&e).to_owned(),
            },
            incertain: incertain || page,
            rapporte: true,
            chemin: e.chemin.as_deref().map(|c| cacher(c).into()),
            technique: e.technique.as_deref().map(|t| cacher(t).into()),
            code: e.code,
        }
    }
}

fn suite(e: &Erreur) -> &'static str {
    match e.code.as_str() {
        "accord_depasse" => {
            "Call list_changes to see what changed, then call the same tool again. The user has to approve again."
        }
        "conflit" => "Call list_changes, then resolve_conflicts with one choice for each conflict.",
        "jamais_compare" | "telechargement_abime" => {
            "Call check_contents with download_online_version set to true, then wait_for_tasks."
        }
        "deja_en_cours" | "envoi_en_cours" => "Call wait_for_tasks or get_status, then try again.",
        "maj_en_cours" => "The app closes, then opens again by itself. Try again in one minute.",
        "mode_lecture" => "Stop here. Tell the user the app is open in read-only mode.",
        "doublon_change" => {
            "Nothing was removed. Call check_contents, then find_duplicates, then ask again."
        }
        "retrait_disparu" | "retrait_inconnu" => {
            "Tell the user. Only they can put the files back or confirm, in the app."
        }
        "fiche_incertaine" => "Call get_details to see whether the page changed.",
        "rien_a_publier" => "Nothing to do. Selected files may already be online.",
        "envoi_en_suspens" | "pas_encore_visible" => PAS_ENCORE,
        code if code.starts_with("plus_recent") => {
            "Someone published a newer version. Call check_contents, then download_latest, then publish."
        }
        code if code.starts_with("steam_acces") => "Tell the user this Steam account is not allowed.",
        _ => match e.action {
            Action::Reessayer => "Try again once. If it fails again, tell the user.",
            Action::Recuperer => "Call check_contents, then download_latest.",
            Action::OuvrirSteam => "Ask the user to open Steam and sign in.",
            Action::ChoisirDossier | Action::OuvrirPage | Action::OuvrirDossier => {
                "Tell the user. Only they can fix this, in the app or in the folder."
            }
            Action::Aucune => "Tell the user.",
        },
    }
}

// ─── Données privées ─────────────────────────────────────────────────────────────────────────────

pub fn cacher(texte: &str) -> String {
    let texte = cacher_les_dossiers(texte);
    let mut propre = String::with_capacity(texte.len());
    let mut chiffres = String::new();
    for signe in texte.chars().chain(['\0']) {
        if signe.is_ascii_digit() {
            chiffres.push(signe);
            continue;
        }
        if chiffres.len() == 17 && chiffres.starts_with("76561") {
            propre.push_str("<steam id>");
        } else {
            propre.push_str(&chiffres);
        }
        chiffres.clear();
        propre.push(signe);
    }
    propre.pop();
    propre
}

fn cacher_les_dossiers(texte: &str) -> String {
    let bas = texte.to_ascii_lowercase();
    let mut propre = String::with_capacity(texte.len());
    let mut fait = 0;
    while let Some((place, marque)) = ["\\users\\", "/users/", "/home/", "\\\\users\\\\"]
        .into_iter()
        .filter_map(|m| Some((bas[fait..].find(m)? + fait, m)))
        .min()
    {
        let nom = place + marque.len();
        let fin = bas[nom..]
            .find(['\\', '/', '"', '\r', '\n'])
            .map_or(texte.len(), |n| nom + n);
        let debut = match bas.as_bytes()[..place] {
            [.., lettre, b':'] if lettre.is_ascii_alphabetic() => place - 2,
            _ => place,
        };
        propre.push_str(&texte[fait..debut.max(fait)]);
        propre.push('~');
        fait = fin;
    }
    propre.push_str(&texte[fait..]);
    propre
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rien_de_prive() {
        for (avant, apres) in [
            (
                r"C:\Users\Lina\Contents\a.vtf: denied",
                r"~\Contents\a.vtf: denied",
            ),
            (
                "read /home/lina/x and D:/Users/Omar B/y",
                "read ~/x and ~/y",
            ),
            (r#"{"p":"C:\\Users\\Lina\\x"}"#, r#"{"p":"~\\x"}"#),
            (r"C:\Users\LINA~1", "~"),
            (
                "account 76561202255230001, item 9012345678",
                "account <steam id>, item 9012345678",
            ),
            ("76561202255230001", "<steam id>"),
            ("été \\Users\\é\\ok", "été ~\\ok"),
            ("materials/users.vmt", "materials/users.vmt"),
            ("", ""),
        ] {
            assert_eq!(cacher(avant), apres);
        }
    }

    #[test]
    fn chaque_code_dit_quoi_faire() {
        for (code, noms, _) in coeur::erreur::CODES {
            let valeurs = noms
                .iter()
                .map(|n| ((*n).to_owned(), 1u32.into()))
                .collect();
            let souci = Souci::from(Erreur::nouvelle(code, valeurs));
            assert!(
                !souci.suite.is_empty() && !souci.message.contains('{'),
                "{souci:?}"
            );
        }
    }
}
