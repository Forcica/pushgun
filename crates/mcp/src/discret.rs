use coeur::regles;
use moteur::Moteur;
use serde_json::Value;

// ─── Signes ──────────────────────────────────────────────────────────────────────────────────────

pub fn est_trompeur(c: char) -> bool {
    matches!(c, '\u{00ad}' | '\u{061c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}')
}

pub fn visible(texte: &str) -> String {
    let mut clair = String::with_capacity(texte.len());
    for c in texte.chars() {
        if est_trompeur(c) {
            clair.push_str(&format!("<U+{:04X}>", u32::from(c)));
        } else {
            clair.push(c);
        }
    }
    clair
}

pub fn retrouver<'a>(dit: &str, connus: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let est_dit = |c: &str| c == dit || (dit.contains("<U+") && visible(c) == dit);
    let mut du_modele = None;
    for connu in connus {
        if est_dit(connu) {
            return Some(connu);
        }
        if du_modele.is_none() && regles::groupe(connu).is_some_and(est_dit) {
            du_modele = Some(connu);
        }
    }
    du_modele
}

// ─── Réponse ─────────────────────────────────────────────────────────────────────────────────────

pub fn eclaircir(valeur: &mut Value, cacher: &dyn Fn(&str) -> String) {
    match valeur {
        Value::String(texte) => {
            if texte.chars().any(est_trompeur) {
                *texte = visible(texte);
            }
        }
        Value::Array(liste) => liste.iter_mut().for_each(|v| eclaircir(v, cacher)),
        Value::Object(champs) => {
            for (cle, v) in champs.iter_mut() {
                if matches!(cle.as_str(), "error" | "warning") {
                    sans_chemin(v, cacher);
                }
                eclaircir(v, cacher);
            }
        }
        _ => {}
    }
}

fn sans_chemin(erreur: &mut Value, cacher: &dyn Fn(&str) -> String) {
    for (_, v) in erreur.as_object_mut().into_iter().flatten() {
        if let Value::String(texte) = v {
            *texte = cacher(texte);
        }
    }
}

// ─── Chemins ─────────────────────────────────────────────────────────────────────────────────────

const SEPARATEURS: [char; 2] = ['\\', '/'];

pub struct Dossiers(Vec<(Vec<String>, String)>);

impl Dossiers {
    pub fn de(moteur: &Moteur) -> Self {
        let contents = moteur.lister_contents().into_iter();
        let contents = contents.filter_map(|c| Some((c.dossier?, c.nom)));
        let racines = moteur.lire_reglages().dossiers.into_iter();
        Self::nommes(contents.chain(racines.map(|r| (r, "folder".to_owned()))))
    }

    fn nommes(noms: impl Iterator<Item = (String, String)>) -> Self {
        let mut connus: Vec<(Vec<String>, String)> = noms
            .map(|(dossier, nom)| {
                let morceaux = dossier.split(['\\', '/']).filter(|m| !m.is_empty());
                (morceaux.map(str::to_lowercase).collect(), nom)
            })
            .filter(|(morceaux, _): &(Vec<String>, String)| !morceaux.is_empty())
            .collect();
        connus.sort_by_key(|(morceaux, _)| {
            let dernier = morceaux.last().map_or(0, String::len);
            std::cmp::Reverse((morceaux.len(), dernier))
        });
        Self(connus)
    }

    pub fn cacher(&self, texte: &str) -> String {
        let mut propre = String::with_capacity(texte.len());
        let mut fait = 0;
        let mut place = 0;
        while let Some(c) = texte[place..].chars().next() {
            let Some(fin) = fin_du_chemin(texte, place) else {
                place += c.len_utf8();
                continue;
            };
            propre.push_str(&texte[fait..place]);
            propre.push_str(&self.dire(&texte[place..fin]));
            (fait, place) = (fin, fin);
        }
        propre.push_str(&texte[fait..]);
        crate::soucis::cacher(&propre)
    }

    fn dire(&self, chemin: &str) -> String {
        let morceaux = decouper(chemin);
        for (dossier, nom) in &self.0 {
            if let Some(fin) = commence_par(chemin, &morceaux, dossier) {
                return format!("<{nom}>{}", &chemin[fin..]);
            }
        }
        let sans_disque = usize::from(chemin[1..].starts_with(':'));
        let compte = morceaux.get(sans_disque).map(|(d, f)| &chemin[*d..*f]);
        let du_compte = compte
            .is_some_and(|m| m.eq_ignore_ascii_case("users") || m.eq_ignore_ascii_case("home"));
        match morceaux.last() {
            Some((debut, _)) if !du_compte && morceaux.len() > sans_disque + 1 => {
                format!("…{}", &chemin[debut - 1..])
            }
            _ => chemin.to_owned(),
        }
    }
}

fn fin_du_chemin(texte: &str, place: usize) -> Option<usize> {
    let avant = texte[..place].chars().next_back();
    let ici = &texte[place..];
    let mut signes = ici.chars();
    let premier = signes.next()?;
    let suite = signes.as_str();
    let nomme = |s: &str| {
        let s = s.trim_start_matches(SEPARATEURS);
        s.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '$'))
    };
    let detache = avant.is_none_or(|c| !c.is_alphanumeric());
    let disque = premier.is_ascii_alphabetic()
        && suite.starts_with(':')
        && suite[1..].starts_with(SEPARATEURS);
    let reseau = premier == '\\' && suite.starts_with('\\') && avant != Some('\\');
    let racine = premier == '/'
        && !suite.starts_with('/')
        && avant.is_none_or(|c| {
            c.is_whitespace() || matches!(c, '"' | '\'' | '(' | '=' | '[' | '«' | '“')
        });
    let debut = match (disque && detache, reseau && detache && nomme(ici), racine) {
        (true, ..) => place + 2,
        (_, true, _) => place,
        (.., true) if nomme(ici) => place,
        _ => return None,
    };
    let fin = texte[debut..].find(['"', '<', '>', '|', '?', '*', ':', '\r', '\n', '\t']);
    let fin = fin.map_or(texte.len(), |n| debut + n);
    let autre = texte[..fin].char_indices().next_back().filter(|(rang, c)| {
        let detache = texte[..*rang].ends_with(|c: char| !c.is_alphanumeric());
        c.is_ascii_alphabetic() && detache && texte[fin..].starts_with(':') && *rang > debut
    });
    let suivi = |s: &str| s[1..].starts_with(SEPARATEURS);
    Some(match autre {
        Some((rang, _)) if suivi(&texte[fin..]) => rang,
        _ => fin,
    })
}

fn decouper(chemin: &str) -> Vec<(usize, usize)> {
    let mut morceaux = Vec::new();
    let mut debut = 0;
    for (place, signe) in chemin.char_indices().chain([(chemin.len(), '/')]) {
        if SEPARATEURS.contains(&signe) {
            if place > debut {
                morceaux.push((debut, place));
            }
            debut = place + 1;
        }
    }
    morceaux
}

fn commence_par(chemin: &str, morceaux: &[(usize, usize)], dossier: &[String]) -> Option<usize> {
    let (dernier, parents) = dossier.split_last()?;
    let lu = |rang: usize| morceaux.get(rang).map(|(d, f)| &chemin[*d..*f]);
    let mut rangs = parents.iter().enumerate();
    if !rangs.all(|(rang, p)| lu(rang).is_some_and(|m| m.to_lowercase() == *p)) {
        return None;
    }
    let (debut, _) = morceaux.get(parents.len())?;
    let morceau = lu(parents.len())?;
    let long = dernier.chars().count();
    let fin = morceau.char_indices().nth(long);
    let fin = fin.map_or(morceau.len(), |(place, _)| place);
    let suite = morceau[fin..].chars().next();
    let entier = suite.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '-')));
    (entier && morceau[..fin].to_lowercase() == *dernier).then_some(debut + fin)
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_chemin_devient_un_nom() {
        let connus = Dossiers::nommes(
            [
                (r"D:\Serveurs\Lina", "folder"),
                (r"D:\Serveurs\Lina\Pack 5", "Armes"),
                (r"D:\Serveurs\Lina\Pack 5 bis", "Armes 2"),
                (r"C:\Users\Lina\Packs\Été", "Été"),
                (r"\\NAS\Partage\Pack7", "Sons"),
                ("/srv/lina/pack8", "Cartes"),
            ]
            .map(|(d, n)| (d.to_owned(), n.to_owned()))
            .into_iter(),
        );
        for (avant, apres) in [
            (
                r"D:\Serveurs\Lina\Pack 5\lua\a.lua: denied",
                r"<Armes>\lua\a.lua: denied",
            ),
            (
                r"d:/serveurs/LINA/pack 5 is still on the disk",
                "<Armes> is still on the disk",
            ),
            (r"D:\Serveurs\Lina\Pack 5 bis\x", r"<Armes 2>\x"),
            (r"D:\Serveurs\Lina\Pack 55\x.vtf", r"<folder>\Pack 55\x.vtf"),
            (
                r#"{"p":"D:\\Serveurs\\Lina\\Pack 5\\x"}"#,
                r#"{"p":"<Armes>\\x"}"#,
            ),
            (r"\\?\D:\Serveurs\Lina\Pack 5", r"\\?\<Armes>"),
            (r"C:\Users\Lina\Packs\ÉTÉ\x", r"<Été>\x"),
            (r"C:\Users\Lina\Autre\x", r"~\Autre\x"),
            (r"\\nas\partage\pack7\a.wav", r"<Sons>\a.wav"),
            (r"\\nas\secret\paie\a.xls", r"…\a.xls"),
            (
                r"read /srv/lina/pack8/maps/a.bsp",
                "read <Cartes>/maps/a.bsp",
            ),
            (r"read /srv/omar/a.bsp", "read …/a.bsp"),
            (
                r"D:\Code\Client\a.gma to E:\Autre\b.gma",
                r"…\a.gma to …\b.gma",
            ),
            (r"E:\Code\Client", r"…\Client"),
            (r"E:\seul.txt", r"E:\seul.txt"),
            ("materials/models/a.vmt", "materials/models/a.vmt"),
            (
                "https://steamcommunity.com/a/b?id=3",
                "https://steamcommunity.com/a/b?id=3",
            ),
            ("3/4 done, 12:30:05, a / b", "3/4 done, 12:30:05, a / b"),
            ("", ""),
        ] {
            assert_eq!(connus.cacher(avant), apres, "{avant}");
        }
    }

    #[test]
    fn les_signes_se_voient() {
        let nom = "materials/a\u{202e}ftv.vmt";
        assert_eq!(visible(nom), "materials/a<U+202E>ftv.vmt");
        assert_eq!(visible("été 👩\u{200d}🚀"), "été 👩\u{200d}🚀");
        let connus = ["materials/b.vmt", nom];
        let retrouver = |dit: &str| retrouver(dit, connus.into_iter());
        assert_eq!(retrouver("materials/a<U+202E>ftv.vmt"), Some(nom));
        assert_eq!(retrouver(nom), Some(nom));
        assert_eq!(retrouver("materials/aftv.vmt"), None);
    }

    #[test]
    fn un_modele_par_son_chemin_commun() {
        let connus = [
            "models/a.phy",
            "models/a.mdl",
            "models/a.mdl.vvd",
            "models/\u{200b}b.mdl",
        ];
        let retrouver = |dit: &str| retrouver(dit, connus.into_iter());
        assert_eq!(retrouver("models/a"), Some("models/a.phy"));
        assert_eq!(retrouver("models/a.mdl"), Some("models/a.mdl"));
        assert_eq!(retrouver("models/<U+200B>b"), Some("models/\u{200b}b.mdl"));
        for faux in [
            "models",
            "models/",
            "models/A",
            "models/a.",
            "models/../models/a",
            "",
        ] {
            assert_eq!(retrouver(faux), None, "{faux}");
        }
    }
}
