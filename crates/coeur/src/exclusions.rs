use crate::disque::lire_si_present;
use crate::regles::{correspond, normaliser};
use crate::{Erreur, Resultat};
use serde_json::Value;
use std::path::Path;

const FICHE: &str = "addon.json";
const CLE: &str = "ignore";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exclusions(Vec<Motif>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Motif {
    texte: String,
    lettres: Vec<char>,
}

impl Exclusions {
    pub(crate) fn lire(dossier: &Path) -> Resultat<Self> {
        let lu = lire_si_present(&dossier.join(FICHE));
        let Some(octets) = lu.map_err(|e| Erreur::lecture(FICHE, &e))? else {
            return Ok(Self::default());
        };
        let texte = en_texte(&octets);
        let motifs = match serde_json::from_str::<Value>(&texte) {
            Ok(Value::Object(fiche)) => fiche
                .iter()
                .find(|(cle, _)| cle.eq_ignore_ascii_case(CLE))
                .map_or(Some(Vec::new()), |(_, liste)| motifs(liste)),
            _ => (!texte.to_ascii_lowercase().contains(CLE)).then(Vec::new),
        };
        match motifs {
            Some(motifs) => Ok(Self::nouvelles(&motifs)),
            None => Err(Erreur::simple("addon_json_illisible").avec_chemin(FICHE)),
        }
    }

    pub fn nouvelles<S: AsRef<str>>(motifs: &[S]) -> Self {
        let motifs = motifs.iter().filter_map(|motif| {
            let texte = normaliser(motif.as_ref().trim());
            let texte = texte.strip_prefix("./").unwrap_or(&texte);
            let texte = texte.trim_matches('/');
            (!texte.is_empty()).then(|| Motif {
                lettres: texte.chars().collect(),
                texte: texte.to_owned(),
            })
        });
        Self(motifs.collect())
    }

    pub fn visent(&self, chemin: &str) -> bool {
        if self.0.is_empty() {
            return false;
        }
        let lettres: Vec<char> = chemin.chars().collect();
        self.0.iter().any(|motif| {
            let dedans = chemin
                .strip_prefix(motif.texte.as_str())
                .is_some_and(|reste| reste.starts_with('/'));
            dedans || correspond(&motif.lettres, &lettres)
        })
    }
}

pub(crate) fn en_texte(octets: &[u8]) -> String {
    let utf16 = |lire: fn([u8; 2]) -> u16| {
        let (paires, _) = octets[2..].as_chunks::<2>();
        String::from_utf16_lossy(&paires.iter().map(|p| lire(*p)).collect::<Vec<_>>())
    };
    match octets {
        [0xFF, 0xFE, ..] => utf16(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => utf16(u16::from_be_bytes),
        _ => {
            let texte = String::from_utf8_lossy(octets);
            texte.trim_start_matches('\u{FEFF}').to_owned()
        }
    }
}

fn motifs(liste: &Value) -> Option<Vec<String>> {
    match liste {
        Value::Null => Some(Vec::new()),
        Value::String(seul) => Some(vec![seul.clone()]),
        Value::Array(motifs) => motifs
            .iter()
            .map(|motif| motif.as_str().map(str::to_owned))
            .collect(),
        _ => None,
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{poser, Bac};

    fn visent(motif: &str, chemin: &str) -> bool {
        Exclusions::nouvelles(&[motif]).visent(&normaliser(chemin))
    }

    #[test]
    fn motifs_de_gmad() {
        for (motif, chemin) in [
            ("*.phy", "models/lampe.phy"),
            ("*.PHY", "Models/Lampe.phy"),
            ("materials/dev/*", "materials/dev/a/b.vmt"),
            ("materials\\dev\\*", "materials/dev/a.vmt"),
            ("lua/a?.lua", "lua/a1.lua"),
            ("lua/?.lua", "lua/é.lua"),
            ("LUA/É*", "lua/été.lua"),
            ("*brouillon*", "sound/mes brouillons/a.wav"),
            ("lua/a.lua", "lua/a.lua"),
            ("./lua/a.lua", "lua/a.lua"),
            (" lua/a.lua ", "lua/a.lua"),
            ("*", "lua/a.lua"),
        ] {
            assert!(visent(motif, chemin), "{motif} : {chemin}");
        }
        for (motif, chemin) in [
            ("*.phy", "models/lampe.phy2"),
            ("a.lua", "lua/a.lua"),
            ("lua/a?.lua", "lua/a.lua"),
            ("lua/a?.lua", "lua/a12.lua"),
            ("dev/*", "materials/dev/a.vmt"),
            ("", "lua/a.lua"),
            ("/", "lua/a.lua"),
            ("lua/[ab].lua", "lua/a.lua"),
        ] {
            assert!(!visent(motif, chemin), "{motif} : {chemin}");
        }
    }

    #[test]
    fn un_dossier_nomme() {
        for motif in ["materials/dev", "materials/dev/", "Materials\\Dev\\"] {
            assert!(visent(motif, "materials/dev/a/b.vmt"), "{motif}");
            assert!(!visent(motif, "materials/developpement/a.vmt"), "{motif}");
            assert!(!visent(motif, "materials/a.vmt"), "{motif}");
        }
    }

    #[test]
    fn un_motif_piege_ne_ralentit_rien() {
        let motif = "*a".repeat(200) + "b";
        assert!(!visent(&motif, &"a".repeat(1000)));
    }

    fn lire(fiche: &[u8]) -> Resultat<Exclusions> {
        let bac = Bac::nouveau();
        let dossier = bac.chemin("p");
        poser(&dossier, "addon.json", fiche);
        Exclusions::lire(&dossier)
    }

    #[test]
    fn listes_lues() {
        let attendu = Exclusions::nouvelles(&["*.phy"]);
        let liste = r#"{"title":"Épées","ignore":["*.phy"]}"#;
        let grands: Vec<u8> = liste.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let ansi: Vec<u8> = [
            b"{\"title\":\"\xC9p\xE9es\",",
            &br#""ignore":["*.phy"]}"#[..],
        ]
        .concat();
        for fiche in [
            liste.as_bytes(),
            &["\u{FEFF}", liste].concat().into_bytes(),
            &[&[0xFF, 0xFE], grands.as_slice()].concat(),
            &ansi,
            br#"{"Ignore":"*.phy"}"#,
            br#"{"ignore":["", "*.phy"]}"#,
        ] {
            let lu = lire(fiche);
            assert_eq!(lu.unwrap(), attendu, "{}", String::from_utf8_lossy(fiche));
        }
        for sans in [
            "{}",
            r#"{"title":"a","ignore":[]}"#,
            r#"{"ignore":null}"#,
            "abime {",
            "",
            "[]",
        ] {
            assert_eq!(lire(sans.as_bytes()).unwrap(), Exclusions::default());
        }
        let bac = Bac::nouveau();
        assert_eq!(
            Exclusions::lire(&bac.chemin("vide")).unwrap(),
            Exclusions::default()
        );
    }

    #[test]
    fn une_liste_incomprise_arrete_tout() {
        for fiche in [
            r#"{"ignore":["*.phy",]}"#,
            r#"{"ignore":["*.phy"]"#,
            r#"{"ignore":["*.phy", 3]}"#,
            r#"{"ignore":{"a":"*.phy"}}"#,
            r#"{"ignore":true}"#,
            r#"["ignore"]"#,
        ] {
            let e = lire(fiche.as_bytes()).unwrap_err();
            assert!(e.est("addon_json_illisible"), "{fiche}");
        }
    }
}
