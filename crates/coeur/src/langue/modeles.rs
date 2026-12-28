use std::collections::BTreeSet;

pub(super) enum Morceau<'a> {
    Texte(&'a str),
    Variable(&'a str),
    Nombre(&'a str),
    Pluriel(&'a str, Vec<(&'a str, &'a str)>),
}

pub(super) struct Morceaux<'a>(pub(super) &'a str);

impl<'a> Iterator for Morceaux<'a> {
    type Item = Option<Morceau<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        let debut = self.0.find(['{', '}']).unwrap_or(self.0.len());
        if debut > 0 {
            let (texte, suite) = self.0.split_at(debut);
            self.0 = suite;
            return Some(Some(Morceau::Texte(texte)));
        }
        if self.0.is_empty() {
            return None;
        }
        let morceau = accolade(self.0).and_then(|(dedans, suite)| {
            self.0 = suite;
            let mut parties = dedans.splitn(3, ',');
            let nom = parties.next()?.trim();
            match (parties.next().map(str::trim), parties.next()) {
                (None, None) => Some(Morceau::Variable(nom)),
                (Some("number"), None) => Some(Morceau::Nombre(nom)),
                (Some("plural"), Some(cas)) => Some(Morceau::Pluriel(nom, decouper(cas)?)),
                _ => None,
            }
        });
        if morceau.is_none() {
            self.0 = "";
        }
        Some(morceau)
    }
}

fn accolade(texte: &str) -> Option<(&str, &str)> {
    let mut profondeur = 0usize;
    for (place, signe) in texte.char_indices() {
        match signe {
            '{' => profondeur += 1,
            '}' => profondeur = profondeur.checked_sub(1)?,
            _ => {}
        }
        if profondeur == 0 {
            return Some((texte.get(1..place)?, texte.get(place + 1..)?));
        }
    }
    None
}

fn decouper(texte: &str) -> Option<Vec<(&str, &str)>> {
    let mut cas = Vec::new();
    let mut reste = texte.trim();
    while !reste.is_empty() {
        let (nom, suite) = reste.split_at(reste.find('{')?);
        let (phrase, suite) = accolade(suite)?;
        cas.push((nom.trim(), phrase));
        reste = suite.trim_start();
    }
    cas.iter().any(|(nom, _)| *nom == "other").then_some(cas)
}

pub fn variables(modele: &str) -> Option<BTreeSet<String>> {
    let mut noms = BTreeSet::new();
    for morceau in Morceaux(modele) {
        match morceau? {
            Morceau::Texte(_) => {}
            Morceau::Variable(nom) | Morceau::Nombre(nom) => {
                noms.insert(nom.to_owned());
            }
            Morceau::Pluriel(nom, cas) => {
                noms.insert(nom.to_owned());
                for (_, phrase) in cas {
                    noms.extend(variables(phrase)?);
                }
            }
        }
    }
    Some(noms)
}
