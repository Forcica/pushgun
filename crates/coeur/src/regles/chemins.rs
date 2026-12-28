const LONGUEUR_CHEMIN: usize = 1024;
const LONGUEUR_NOM: usize = 255;

pub fn normaliser(chemin: &str) -> String {
    let mut sortie = String::with_capacity(chemin.len());
    for c in chemin.chars() {
        if c == '\\' {
            sortie.push('/');
        } else if c.is_ascii() {
            sortie.push(c.to_ascii_lowercase());
        } else {
            let mut petits = c.to_lowercase();
            match (petits.next(), petits.next()) {
                (Some(petit), None) => sortie.push(petit),
                _ => sortie.push(c),
            }
        }
    }
    sortie
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refus {
    TropLong,
    Caractere,
    Fin,
    Reserve,
    Hors,
}

impl Refus {
    pub fn code(self) -> &'static str {
        match self {
            Refus::TropLong => "nom_trop_long",
            Refus::Caractere | Refus::Hors => "nom_interdit",
            Refus::Fin => "nom_fin_interdite",
            Refus::Reserve => "nom_reserve",
        }
    }

    pub fn raison(self) -> &'static str {
        match self {
            Refus::TropLong => "path or name too long",
            Refus::Caractere => "forbidden character in a name",
            Refus::Fin => "name ends with a dot or a space",
            Refus::Reserve => "name reserved by Windows",
            Refus::Hors => "path is empty, absolute, or leaves the folder",
        }
    }
}

pub fn verifier_chemin(chemin: &str) -> Result<(), Refus> {
    if chemin.is_empty() || chemin.starts_with(['/', '\\']) {
        return Err(Refus::Hors);
    }
    if chemin.len() > LONGUEUR_CHEMIN {
        return Err(Refus::TropLong);
    }
    chemin.split(['/', '\\']).try_for_each(verifier_nom)
}

fn verifier_nom(nom: &str) -> Result<(), Refus> {
    let interdit = |c: char| c.is_control() || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*');
    if matches!(nom, "" | "." | "..") {
        Err(Refus::Hors)
    } else if nom.encode_utf16().count() > LONGUEUR_NOM {
        Err(Refus::TropLong)
    } else if nom.contains(interdit) {
        Err(Refus::Caractere)
    } else if nom.ends_with(['.', ' ']) {
        Err(Refus::Fin)
    } else if nom_reserve(nom) {
        Err(Refus::Reserve)
    } else {
        Ok(())
    }
}

fn nom_reserve(nom: &str) -> bool {
    let tronc = nom.split('.').next().unwrap_or(nom).trim_end_matches(' ');
    let tronc = tronc.to_ascii_lowercase();
    if matches!(
        tronc.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) {
        return true;
    }
    let Some(numero) = tronc
        .strip_prefix("com")
        .or_else(|| tronc.strip_prefix("lpt"))
    else {
        return false;
    };
    let mut chiffres = numero.chars();
    matches!(
        (chiffres.next(), chiffres.next()),
        (Some('0'..='9' | '¹' | '²' | '³'), None)
    )
}
