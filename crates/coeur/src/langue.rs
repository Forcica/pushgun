mod modeles;

pub use modeles::variables;

use modeles::{Morceau, Morceaux};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const FICHIERS: [(&str, &str); 2] = [
    ("en", include_str!("../../../langues/en/moteur.json")),
    ("fr", include_str!("../../../langues/fr/moteur.json")),
];

const EN_OCTETS: [&str; 4] = ["taille", "surplus", "manque", "limite"];

// ─── Valeurs ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Valeur {
    Nombre(i64),
    Texte(String),
}

pub type Valeurs = BTreeMap<String, Valeur>;

impl From<&str> for Valeur {
    fn from(texte: &str) -> Self {
        Valeur::Texte(texte.to_owned())
    }
}

impl From<String> for Valeur {
    fn from(texte: String) -> Self {
        Valeur::Texte(texte)
    }
}

impl From<u64> for Valeur {
    fn from(n: u64) -> Self {
        Valeur::Nombre(i64::try_from(n).unwrap_or(i64::MAX))
    }
}

impl From<usize> for Valeur {
    fn from(n: usize) -> Self {
        Valeur::from(n as u64)
    }
}

impl From<u32> for Valeur {
    fn from(n: u32) -> Self {
        Valeur::Nombre(n.into())
    }
}

impl From<i32> for Valeur {
    fn from(n: i32) -> Self {
        Valeur::Nombre(n.into())
    }
}

pub fn valeurs<const N: usize>(paires: [(&str, Valeur); N]) -> Valeurs {
    paires
        .into_iter()
        .map(|(cle, valeur)| (cle.to_owned(), valeur))
        .collect()
}

// ─── Langues ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Langue(usize);

impl Langue {
    pub const SECOURS: Langue = Langue(0);

    pub fn toutes() -> impl Iterator<Item = Langue> {
        (0..FICHIERS.len()).map(Langue)
    }

    pub fn code(self) -> &'static str {
        FICHIERS[self.0].0
    }

    pub fn nommee(code: &str) -> Option<Langue> {
        Self::toutes().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    pub fn choisir<T: AsRef<str>>(preferees: &[T]) -> Langue {
        let racine = |code: &str| code.split(['-', '_']).next().map(str::to_ascii_lowercase);
        preferees
            .iter()
            .map(AsRef::as_ref)
            .find_map(|voulue| {
                Self::nommee(voulue)
                    .or_else(|| Self::toutes().find(|l| racine(l.code()) == racine(voulue)))
            })
            .unwrap_or_default()
    }

    pub fn phrase(self, cle: &str, valeurs: &Valeurs) -> String {
        [self, Self::SECOURS]
            .into_iter()
            .find_map(|langue| {
                let modele = langue.modeles().get(cle)?;
                langue.remplir(modele, valeurs, None)
            })
            .unwrap_or_else(|| cle.to_owned())
    }

    pub fn simple(self, cle: &str) -> String {
        self.phrase(cle, &Valeurs::new())
    }

    pub fn modeles(self) -> &'static BTreeMap<String, String> {
        static LUS: OnceLock<Vec<BTreeMap<String, String>>> = OnceLock::new();
        let lus = LUS.get_or_init(|| {
            FICHIERS
                .iter()
                .map(|(_, texte)| {
                    let mut modeles = BTreeMap::new();
                    if let Ok(arbre) = serde_json::from_str(texte) {
                        aplatir(String::new(), arbre, &mut modeles);
                    }
                    modeles
                })
                .collect()
        });
        &lus[self.0]
    }

    fn remplir(self, modele: &str, valeurs: &Valeurs, diese: Option<i64>) -> Option<String> {
        let mut texte = String::with_capacity(modele.len());
        for morceau in Morceaux(modele) {
            match (morceau?, diese) {
                (Morceau::Texte(t), Some(n)) => texte.push_str(&t.replace('#', &self.nombre(n))),
                (Morceau::Texte(t), None) => texte.push_str(t),
                (Morceau::Variable(nom), _) => match valeurs.get(nom)? {
                    Valeur::Texte(t) => texte.push_str(t),
                    Valeur::Nombre(n) if EN_OCTETS.contains(&nom) => {
                        texte.push_str(&self.taille(u64::try_from(*n).unwrap_or(0)));
                    }
                    Valeur::Nombre(n) => texte.push_str(&n.to_string()),
                },
                (Morceau::Nombre(nom), _) => {
                    let Valeur::Nombre(n) = valeurs.get(nom)? else {
                        return None;
                    };
                    texte.push_str(&self.nombre(*n));
                }
                (Morceau::Pluriel(nom, cas), _) => {
                    let Valeur::Nombre(n) = *valeurs.get(nom)? else {
                        return None;
                    };
                    let exact = format!("={n}");
                    let choisi = [
                        exact.as_str(),
                        forme(self.code(), n.unsigned_abs()),
                        "other",
                    ]
                    .into_iter()
                    .find_map(|voulu| cas.iter().find(|(nom, _)| *nom == voulu))?;
                    texte.push_str(&self.remplir(choisi.1, valeurs, Some(n))?);
                }
            }
        }
        Some(texte)
    }

    pub fn nombre(self, n: i64) -> String {
        let chiffres = n.unsigned_abs().to_string();
        let (separateur, minimum) = match self.code().split('-').next().unwrap_or_default() {
            "fr" => ("\u{202f}", 4),
            "de" | "it" | "nl" | "tr" => (".", 4),
            "pt" => (".", 4),
            "es" => (".", 5),
            "ru" | "uk" => ("\u{a0}", 4),
            "pl" => ("\u{a0}", 5),
            _ => (",", 4),
        };
        let mut texte = String::new();
        for (rang, chiffre) in chiffres.chars().enumerate() {
            let restants = chiffres.len() - rang;
            if rang > 0 && restants.is_multiple_of(3) && chiffres.len() >= minimum {
                texte.push_str(separateur);
            }
            texte.push(chiffre);
        }
        if n < 0 {
            texte.insert(0, '-');
        }
        texte
    }

    pub fn taille(self, octets: u64) -> String {
        const UNITES: [&str; 4] = ["octets.o", "octets.ko", "octets.mo", "octets.go"];
        let mut valeur = octets as f64;
        let mut rang = 0;
        while rang < 3 && valeur >= 999.5 {
            valeur /= 1000.0;
            rang += 1;
        }
        let decimales = match rang {
            0 => 0,
            1 => i32::from(valeur < 10.0),
            2 => i32::from(valeur < 100.0),
            _ => 1 + i32::from(valeur < 10.0),
        };
        let facteur = 10f64.powi(decimales);
        let arrondi = ((valeur * facteur).round() / facteur).to_string();
        let virgule = match self.code() {
            "en" | "ja" | "ko" | "zh-CN" => ".",
            _ => ",",
        };
        let n = arrondi.replace('.', virgule);
        self.phrase(UNITES[rang], &valeurs([("n", n.into())]))
    }
}

// ─── Règles des langues ──────────────────────────────────────────────────────────────────────────

fn aplatir(cle: String, valeur: Value, modeles: &mut BTreeMap<String, String>) {
    match valeur {
        Value::String(phrase) => {
            modeles.insert(cle, phrase);
        }
        Value::Object(branches) => {
            for (nom, valeur) in branches {
                let cle = if cle.is_empty() {
                    nom
                } else {
                    format!("{cle}.{nom}")
                };
                aplatir(cle, valeur, modeles);
            }
        }
        _ => {}
    }
}

fn forme(langue: &str, n: u64) -> &'static str {
    let (unite, centaine) = (n % 10, n % 100);
    let peu = (2..=4).contains(&unite) && !(12..=14).contains(&centaine);
    match langue.split('-').next().unwrap_or_default() {
        "ja" | "ko" | "zh" => "other",
        "fr" | "pt" if n < 2 => "one",
        "ru" | "uk" => match unite {
            1 if centaine != 11 => "one",
            _ if peu => "few",
            _ => "many",
        },
        "pl" => match n {
            1 => "one",
            _ if peu => "few",
            _ => "many",
        },
        "fr" | "pt" => "other",
        _ if n == 1 => "one",
        _ => "other",
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn langue(code: &str) -> Langue {
        Langue::nommee(code).unwrap()
    }

    fn remplir(code: &str, modele: &str, n: i64) -> Option<String> {
        let mut valeurs = valeurs([("nom", "Lampes".into())]);
        valeurs.insert("n".into(), Valeur::Nombre(n));
        langue(code).remplir(modele, &valeurs, None)
    }

    #[test]
    fn langue_de_windows() {
        for (preferees, attendue) in [
            (vec!["fr-FR"], "fr"),
            (vec!["fr"], "fr"),
            (vec!["FR-ca", "en-US"], "fr"),
            (vec!["sv-SE", "fr-FR"], "fr"),
            (vec!["en-GB", "fr-FR"], "en"),
            (vec!["sv-SE"], "en"),
            (vec![""], "en"),
            (vec![], "en"),
        ] {
            assert_eq!(Langue::choisir(&preferees).code(), attendue);
        }
        assert_eq!(Langue::nommee("xx"), None);
    }

    #[test]
    fn modeles_remplis() {
        let pluriel = "{n, plural, one {# file of {nom}} other {# files of {nom}}}.";
        assert_eq!(remplir("en", pluriel, 1).unwrap(), "1 file of Lampes.");
        assert_eq!(remplir("en", pluriel, 0).unwrap(), "0 files of Lampes.");
        assert_eq!(
            remplir("en", pluriel, 1234).unwrap(),
            "1,234 files of Lampes."
        );
        assert_eq!(remplir("fr", pluriel, 0).unwrap(), "0 file of Lampes.");
        assert_eq!(
            remplir("en", "v{n} # {nom}", 1234).unwrap(),
            "v1234 # Lampes"
        );
        let zero = "{n, plural, =0 {none} other {#}}";
        assert_eq!(remplir("en", zero, 0).unwrap(), "none");
        assert_eq!(remplir("en", "{n, number}", 12_345).unwrap(), "12,345");
        assert_eq!(remplir("en", "{nom, number}", 1), None);
        for casse in [
            "{",
            "}",
            "{nom",
            "a } b",
            "{absent}",
            "{n, plural, one {#}}",
            "{n, plural, other {#}",
            "{nom, plural, other {#}}",
            "{n, date, short}",
        ] {
            assert_eq!(remplir("en", casse, 1), None, "{casse}");
        }
        assert_eq!(variables(pluriel).unwrap().len(), 2);
        assert_eq!(variables("{n, plural, other {{nom}}"), None);
    }

    #[test]
    fn une_cle_absente_ne_casse_rien() {
        assert_eq!(Langue::SECOURS.simple("rien.de.tel"), "rien.de.tel");
    }

    #[test]
    fn formes_du_pluriel() {
        let formes = |code: &str| [0, 1, 2, 5, 11, 12, 21, 22, 25, 112].map(|n| forme(code, n));
        let russe = [
            "many", "one", "few", "many", "many", "many", "one", "few", "many", "many",
        ];
        assert_eq!(formes("ru"), russe);
        assert_eq!(formes("uk"), russe);
        assert_eq!(
            formes("pl"),
            ["many", "one", "few", "many", "many", "many", "many", "few", "many", "many"]
        );
        assert_eq!(formes("fr")[..3], ["one", "one", "other"]);
        assert_eq!(formes("pt-BR")[..3], ["one", "one", "other"]);
        assert_eq!(formes("de")[..3], ["other", "one", "other"]);
        assert_eq!(formes("ja")[..3], ["other"; 3]);
    }

    #[test]
    fn tailles_et_nombres() {
        for (octets, fr, en) in [
            (0, "0 o", "0 B"),
            (999, "999 o", "999 B"),
            (38_400, "38 Ko", "38 KB"),
            (1_940_000, "1,9 Mo", "1.9 MB"),
            (2_000_000, "2 Mo", "2 MB"),
            (416_400_000, "416 Mo", "416 MB"),
            (999_700_000, "1 Go", "1 GB"),
            (1_372_000_000, "1,37 Go", "1.37 GB"),
            (27_800_000_000, "27,8 Go", "27.8 GB"),
        ] {
            assert_eq!(langue("fr").taille(octets), fr.replace(' ', "\u{a0}"));
            assert_eq!(langue("en").taille(octets).replace('\u{a0}', " "), en);
        }
        assert_eq!(langue("fr").nombre(1_234_567), "1\u{202f}234\u{202f}567");
        assert_eq!(langue("en").nombre(-12_345), "-12,345");
        assert_eq!(langue("en").nombre(999), "999");
    }
}
