use crate::etat::Base;
use crate::types::{Fichier, Version};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const TAILLE_MAX: usize = 4_900;
const TOLERANCE: u64 = 30 * 60;
const VERSIONS_GARDEES: usize = 5;
const NOTE_MINIMALE: usize = 40;
const AUTEUR_MAX: usize = 32;

// ─── Fiche en ligne ──────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadonnees {
    #[serde(rename = "s")]
    pub format: u32,
    #[serde(rename = "v")]
    pub version: u32,
    #[serde(rename = "b")]
    pub depart: u32,
    #[serde(rename = "k")]
    pub empreinte: String,
    #[serde(rename = "p")]
    pub steam_id: String,
    #[serde(rename = "n")]
    pub auteur: String,
    #[serde(rename = "t")]
    pub date: u64,
    #[serde(rename = "h", default)]
    pub historique: Vec<Passage>,
    #[serde(rename = "w", default, skip_serializing_if = "Option::is_none")]
    pub partage: Option<Partage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    #[serde(rename = "v")]
    pub version: u32,
    #[serde(rename = "n", default)]
    pub auteur: String,
    #[serde(rename = "t", default)]
    pub date: u64,
    #[serde(rename = "m", default)]
    pub note: String,
    #[serde(rename = "a", default)]
    pub ajoutes: u32,
    #[serde(rename = "c", default)]
    pub modifies: u32,
    #[serde(rename = "d", default)]
    pub supprimes: u32,
    #[serde(rename = "e", default, skip_serializing_if = "std::ops::Not::not")]
    pub annoncee: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Partage {
    #[serde(rename = "g", default, skip_serializing_if = "String::is_empty")]
    pub gerant: String,
    #[serde(rename = "n", default, skip_serializing_if = "String::is_empty")]
    pub nom: String,
    #[serde(rename = "i", default, skip_serializing_if = "String::is_empty")]
    pub adresse: String,
    #[serde(rename = "q", default)]
    pub personnes: Vec<Personne>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Personne {
    #[serde(rename = "p")]
    pub steam_id: String,
    #[serde(rename = "c")]
    pub cle: String,
    #[serde(rename = "x", default, skip_serializing_if = "Option::is_none")]
    pub pli: Option<String>,
}

// ─── Marque ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Marque {
    v: u32,
    k: String,
    p: String,
    #[serde(default)]
    t: u64,
}

impl PartialEq for Marque {
    fn eq(&self, autre: &Self) -> bool {
        (self.v, &self.k, &self.p) == (autre.v, &autre.k, &autre.p)
    }
}

impl Eq for Marque {}

impl Marque {
    pub fn de(fiche: Option<&Metadonnees>) -> Self {
        fiche.map_or_else(Self::default, |fiche| Self {
            v: fiche.version,
            k: fiche.empreinte.clone(),
            p: fiche.steam_id.clone(),
            t: fiche.date,
        })
    }

    pub fn est_recouverte_par(&self, suivante: &Metadonnees) -> bool {
        if self.v == 0 {
            return false;
        }
        if suivante.version <= self.v {
            return *self != Self::de(Some(suivante));
        }
        let mut passees = suivante.historique.iter();
        passees
            .find(|p| p.version == self.v)
            .is_some_and(|p| self.t != 0 && p.date != self.t)
    }
}

// ─── Publication ─────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, Default)]
pub struct EnLigne<'a> {
    pub metadonnees: Option<&'a Metadonnees>,
    pub maj_le: u64,
    pub hors_outil: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Publication<'a> {
    pub steam_id: &'a str,
    pub auteur: &'a str,
    pub date: u64,
    pub note: &'a str,
    pub comptes: (u32, u32, u32),
    pub fichiers: &'a [Fichier],
}

impl Metadonnees {
    pub fn lire(texte: &str) -> Option<Self> {
        let lues: Self = serde_json::from_str(texte.trim_matches(['\0', ' '])).ok()?;
        (lues.format >= 1 && lues.version >= 1).then_some(lues)
    }

    pub fn ecrire(&self) -> String {
        let mut reduites = self.clone();
        loop {
            let texte = serde_json::to_string(&reduites).unwrap_or_default();
            if texte.len() <= TAILLE_MAX || !reduites.reduire() {
                return texte;
            }
        }
    }

    fn reduire(&mut self) -> bool {
        if self.historique.len() > VERSIONS_GARDEES {
            self.historique.pop();
            return true;
        }
        let plus_longue = self.historique.iter_mut().max_by_key(|p| p.note.len());
        if let Some(passage) = plus_longue.filter(|p| p.note.len() > NOTE_MINIMALE) {
            passage.note = couper(&passage.note, passage.note.len() * 3 / 4);
            return true;
        }
        self.historique.pop().is_some()
    }

    pub fn suivantes(en_ligne: EnLigne, base: Option<&Base>, publication: Publication) -> Self {
        let precedente = numero_en_ligne(en_ligne, base)
            .unwrap_or(0)
            .min(u32::MAX - 1);
        let auteur: String = publication.auteur.chars().take(AUTEUR_MAX).collect();
        let (ajoutes, modifies, supprimes) = publication.comptes;
        let mut historique = vec![Passage {
            version: precedente + 1,
            auteur: auteur.clone(),
            date: publication.date,
            note: publication.note.trim().to_owned(),
            ajoutes,
            modifies,
            supprimes,
            annoncee: false,
        }];
        if en_ligne.hors_outil && precedente > 0 {
            historique.push(passage_hors_outil(precedente, en_ligne.maj_le));
        }
        if let Some(anciennes) = en_ligne.metadonnees {
            historique.extend(anciennes.historique.iter().cloned());
        }
        Self {
            format: 1,
            version: precedente + 1,
            depart: base.map_or(0, |b| b.version),
            empreinte: empreinte(publication.fichiers),
            steam_id: publication.steam_id.to_owned(),
            auteur,
            date: publication.date,
            historique,
            partage: None,
        }
    }
}

fn passage_hors_outil(version: u32, date: u64) -> Passage {
    let (auteur, note) = (String::new(), String::new());
    Passage {
        version,
        auteur,
        date,
        note,
        ajoutes: 0,
        modifies: 0,
        supprimes: 0,
        annoncee: false,
    }
}

// ─── Numéros et historique ───────────────────────────────────────────────────────────────────────

pub fn hors_outil(
    metadonnees: Option<&Metadonnees>,
    maj_le: u64,
    empreinte_du_gma: Option<&str>,
) -> bool {
    let Some(metadonnees) = metadonnees else {
        return true;
    };
    match empreinte_du_gma {
        Some(k) => k != metadonnees.empreinte,
        None => maj_le.abs_diff(metadonnees.date) > TOLERANCE,
    }
}

pub fn numero_en_ligne(en_ligne: EnLigne, base: Option<&Base>) -> Option<u32> {
    let marque = Marque::de(en_ligne.metadonnees);
    if let Some(base) = base.filter(|b| b.est_la_version(en_ligne.maj_le, Some(&marque))) {
        return Some(base.version);
    }
    let connue = en_ligne
        .metadonnees
        .map(|m| m.version)
        .or(base.map(|b| b.version))?;
    Some(connue.saturating_add(u32::from(en_ligne.hors_outil)))
}

pub fn historique(en_ligne: EnLigne, base: Option<&Base>) -> Vec<Version> {
    let numero = numero_en_ligne(en_ligne, base);
    let externe = numero
        .filter(|_| en_ligne.hors_outil)
        .map(|numero| passage_hors_outil(numero, en_ligne.maj_le));
    let passees = en_ligne
        .metadonnees
        .map_or(&[][..], |m| m.historique.as_slice());
    let base = base.filter(|b| {
        let fiche = en_ligne.metadonnees.filter(|_| !en_ligne.hors_outil);
        !fiche.is_some_and(|f| b.est_recouverte_par(f))
    });
    let mut vus = HashSet::new();
    externe
        .iter()
        .chain(passees)
        .filter(|p| vus.insert(p.version))
        .map(|p| Version {
            version: p.version,
            auteur: p.auteur.clone(),
            date: p.date,
            note: p.note.clone(),
            ajoutes: p.ajoutes,
            modifies: p.modifies,
            supprimes: p.supprimes,
            en_ligne: Some(p.version) == numero,
            base: base.is_some_and(|b| b.version == p.version),
            hors_outil: p.auteur.is_empty(),
        })
        .collect()
}

// ─── Textes ──────────────────────────────────────────────────────────────────────────────────────

fn couper(texte: &str, octets: usize) -> String {
    const SUITE: char = '…';
    if texte.len() <= octets {
        return texte.to_owned();
    }
    let mut fin = octets.saturating_sub(SUITE.len_utf8());
    while !texte.is_char_boundary(fin) {
        fin -= 1;
    }
    let mut coupe = texte[..fin].trim_end_matches([' ', SUITE]).to_owned();
    coupe.push(SUITE);
    coupe
}

// ─── Empreinte d'une liste ───────────────────────────────────────────────────────────────────────

pub fn empreinte(fichiers: &[Fichier]) -> String {
    let mut tries: Vec<&Fichier> = fichiers.iter().collect();
    tries.sort_unstable_by(|a, b| a.chemin.cmp(&b.chemin));
    let etat = tries.iter().fold(FNV_DEPART, |etat, fichier| {
        let etat = fnv(fnv(etat, fichier.chemin.as_bytes()), &[0]);
        fnv(
            fnv(etat, &fichier.taille.to_le_bytes()),
            &fichier.crc.to_le_bytes(),
        )
    });
    format!("{etat:032x}")
}

const FNV_DEPART: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
const FNV_PREMIER: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;

fn fnv(etat: u128, octets: &[u8]) -> u128 {
    octets.iter().fold(etat, |etat, &o| {
        (etat ^ u128::from(o)).wrapping_mul(FNV_PREMIER)
    })
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn fichiers() -> Vec<Fichier> {
        let f = |chemin: &str, crc| Fichier {
            chemin: chemin.into(),
            taille: 3,
            crc,
        };
        vec![f("lua/b.lua", 1), f("lua/a.lua", 2)]
    }

    fn publication<'a>(note: &'a str, fichiers: &'a [Fichier]) -> Publication<'a> {
        Publication {
            steam_id: "76561202255230000",
            auteur: "Omar",
            date: 1_798_300_000,
            note,
            comptes: (4, 18, 0),
            fichiers,
        }
    }

    fn enchainer(nombre: usize, note: &str) -> Metadonnees {
        let fichiers = fichiers();
        let mut m = Metadonnees::suivantes(EnLigne::default(), None, publication(note, &fichiers));
        for _ in 1..nombre {
            let en_ligne = EnLigne {
                metadonnees: Some(&m),
                maj_le: 0,
                hors_outil: false,
            };
            m = Metadonnees::suivantes(en_ligne, None, publication(note, &fichiers));
        }
        m
    }

    #[test]
    fn empreinte_stable() {
        assert_eq!(
            format!("{:x}", fnv(FNV_DEPART, b"a")),
            "d228cb696f1a8caf78912b704e4a8964"
        );
        let mut liste = fichiers();
        let k = empreinte(&liste);
        assert_eq!(k.len(), 32);
        liste.reverse();
        assert_eq!(empreinte(&liste), k);
        liste[0].crc += 1;
        assert_ne!(empreinte(&liste), k);
        assert_eq!(empreinte(&[]), "6c62272e07bb014262b821756295c58d");
    }

    #[test]
    fn json_du_contrat() {
        let m = enchainer(1, "note courte");
        let k = empreinte(&fichiers());
        let texte = m.ecrire();
        assert_eq!(
            texte,
            format!(
                r#"{{"s":1,"v":1,"b":0,"k":"{k}","p":"76561202255230000","n":"Omar","t":1798300000,"h":[{{"v":1,"n":"Omar","t":1798300000,"m":"note courte","a":4,"c":18,"d":0}}]}}"#
            )
        );
        assert_eq!(Metadonnees::lire(&texte), Some(m));
        for autre in [
            "",
            "{}",
            "null",
            "[]",
            r#"{"s":1}"#,
            "bonjour",
            &texte[..50],
        ] {
            assert_eq!(Metadonnees::lire(autre), None);
        }
    }

    #[test]
    fn coupe_les_vieilles_versions_puis_les_notes() {
        let m = enchainer(60, "Ajoute 18 icônes de compagnons.");
        let texte = m.ecrire();
        assert!(texte.len() <= TAILLE_MAX);
        let lues = Metadonnees::lire(&texte).unwrap();
        assert!(lues.historique.len() > 25);
        assert_eq!(lues.historique[0], m.historique[0]);
        assert_eq!(lues.version, 60);

        for note in [
            "é".repeat(500),
            "🐍\"\\\n".repeat(200),
            "a".repeat(9_000),
            "\u{1}".repeat(500),
        ] {
            let texte = enchainer(12, &note).ecrire();
            assert!(texte.len() <= TAILLE_MAX, "{}", texte.len());
            let lues = Metadonnees::lire(&texte).unwrap();
            assert_eq!(lues.version, 12);
            assert!((1..=VERSIONS_GARDEES).contains(&lues.historique.len()));
            assert!(lues.historique.iter().any(|p| p.note.ends_with('…')));
            assert_eq!(lues.historique[0].version, 12);
        }
    }

    #[test]
    fn coupe_entre_deux_caracteres() {
        assert_eq!(couper("été", 5), "été");
        assert_eq!(couper("été!", 5), "é…");
        assert_eq!(couper("🐍🐍", 7), "🐍…");
        assert_eq!(couper("abc", 0), "…");
        assert_eq!(couper("bonjour le monde", 11), "bonjour…");
    }

    #[test]
    fn publication_hors_outil() {
        let m = enchainer(13, "note");
        let k = m.empreinte.clone();
        assert!(hors_outil(None, 0, None));
        assert!(!hors_outil(Some(&m), m.date + 400, None));
        assert!(hors_outil(Some(&m), m.date + 7_200, None));
        assert!(!hors_outil(Some(&m), m.date + 7_200, Some(&k)));
        assert!(hors_outil(Some(&m), m.date + 10, Some("autre")));

        let maj_le = m.date + 7_200;
        let en_ligne = EnLigne {
            metadonnees: Some(&m),
            maj_le,
            hors_outil: true,
        };
        let base = Base::nouvelle(13, m.date, fichiers());
        assert_eq!(numero_en_ligne(en_ligne, Some(&base)), Some(14));
        let vues = historique(en_ligne, Some(&base));
        assert_eq!(
            (vues[0].version, vues[0].hors_outil, vues[0].en_ligne),
            (14, true, true)
        );
        assert_eq!(
            (vues[1].version, vues[1].base, vues[1].en_ligne),
            (13, true, false)
        );

        let base = Base::nouvelle(14, maj_le, fichiers());
        assert_eq!(numero_en_ligne(en_ligne, Some(&base)), Some(14));
        let liste = fichiers();
        let suite = Metadonnees::suivantes(en_ligne, Some(&base), publication("x", &liste));
        assert_eq!((suite.version, suite.depart), (15, 14));
        let numeros: Vec<u32> = suite.historique.iter().map(|p| p.version).take(3).collect();
        assert_eq!(numeros, [15, 14, 13]);
        let apres = EnLigne {
            metadonnees: Some(&suite),
            maj_le: suite.date,
            hors_outil: false,
        };
        let vues = historique(apres, None);
        assert_eq!(vues.iter().filter(|v| v.hors_outil).count(), 1);
        assert_eq!(vues.iter().filter(|v| v.en_ligne).count(), 1);
    }

    #[test]
    fn version_recouverte() {
        let liste = fichiers();
        let trois = enchainer(3, "x");
        let suite = |avant: &Metadonnees, auteur: &str, date: u64| {
            let en_ligne = EnLigne {
                metadonnees: Some(avant),
                maj_le: 0,
                hors_outil: false,
            };
            let publication = Publication {
                auteur,
                steam_id: auteur,
                date,
                ..publication("x", &liste)
            };
            Metadonnees::suivantes(en_ligne, None, publication)
        };
        let lina = suite(&trois, "Lina", 100);
        let omar = suite(&trois, "Omar", 104);
        let notre = Marque::de(Some(&lina));
        assert!(!notre.est_recouverte_par(&lina));
        assert!(!notre.est_recouverte_par(&suite(&lina, "Omar", 200)));
        assert!(notre.est_recouverte_par(&omar), "meme numero");
        assert!(notre.est_recouverte_par(&suite(&omar, "Omar", 200)));
        assert!(notre.est_recouverte_par(&trois), "revenue en arriere");
        assert!(!Marque::de(Some(&trois)).est_recouverte_par(&omar));

        let mut courte = suite(&omar, "Omar", 200);
        courte.historique.truncate(1);
        assert!(!notre.est_recouverte_par(&courte));
        let ancienne: Marque = serde_json::from_str(r#"{"v":4,"k":"","p":"Lina"}"#).unwrap();
        assert!(!ancienne.est_recouverte_par(&suite(&lina, "Omar", 200)));
        assert!(!Marque::default().est_recouverte_par(&omar));

        let base = Base::nouvelle(4, 100, fichiers()).avec_marque(Some(notre));
        let en_ligne = EnLigne {
            metadonnees: Some(&omar),
            maj_le: 104,
            hors_outil: false,
        };
        let vues = historique(en_ligne, Some(&base));
        assert!(
            vues.iter().all(|v| !v.base),
            "la 4 en ligne n'est pas la notre"
        );
    }

    #[test]
    fn numerotation_sans_metadonnees() {
        let en_ligne = EnLigne {
            metadonnees: None,
            maj_le: 50,
            hors_outil: true,
        };
        assert_eq!(numero_en_ligne(en_ligne, None), None);
        assert!(historique(en_ligne, None).is_empty());
        let base = Base::nouvelle(3, 50, vec![]);
        assert_eq!(numero_en_ligne(en_ligne, Some(&base)), Some(3));
        let base = Base::nouvelle(3, 40, vec![]);
        assert_eq!(numero_en_ligne(en_ligne, Some(&base)), Some(4));
    }
}
