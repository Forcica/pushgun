use crate::disque::{self, afficher};
use crate::regles;
use crate::types::Fichier;
use crate::version::{empreinte, Marque, Metadonnees};
use crate::{Erreur, Resultat};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const FORMAT: u32 = 1;

// ─── Base ────────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BaseEcrite", into = "BaseEcrite")]
pub struct Base {
    pub version: u32,
    pub maj_le: u64,
    pub marque: Option<Marque>,
    pub ecrit_le: Option<u64>,
    pub k: String,
    pub fichiers: Vec<Fichier>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BaseEcrite {
    format: u32,
    version: u32,
    maj_le: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    marque: Option<Marque>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ecrit_le: Option<u64>,
    k: String,
    fichiers: Vec<(String, u64, u32)>,
}

impl From<Base> for BaseEcrite {
    fn from(base: Base) -> Self {
        Self {
            format: FORMAT,
            version: base.version,
            maj_le: base.maj_le,
            marque: base.marque,
            ecrit_le: base.ecrit_le,
            k: base.k,
            fichiers: base
                .fichiers
                .into_iter()
                .map(|f| (f.chemin, f.taille, f.crc))
                .collect(),
        }
    }
}

impl From<BaseEcrite> for Base {
    fn from(lue: BaseEcrite) -> Self {
        let fichiers = lue
            .fichiers
            .into_iter()
            .map(|(chemin, taille, crc)| Fichier {
                chemin,
                taille,
                crc,
            })
            .collect();
        Self {
            version: lue.version,
            maj_le: lue.maj_le,
            marque: lue.marque,
            ecrit_le: lue.ecrit_le,
            k: lue.k,
            fichiers,
        }
    }
}

impl Base {
    pub fn nouvelle(version: u32, maj_le: u64, fichiers: Vec<Fichier>) -> Self {
        Self {
            version,
            maj_le,
            marque: None,
            ecrit_le: None,
            k: empreinte(&fichiers),
            fichiers,
        }
    }

    pub fn avec_marque(self, marque: Option<Marque>) -> Self {
        Self { marque, ..self }
    }

    pub fn avec_date(self, ecrit_le: u64) -> Self {
        Self {
            ecrit_le: Some(ecrit_le),
            ..self
        }
    }

    pub fn publiee_le(&self) -> u64 {
        let ecrit = self.ecrit_le.filter(|d| *d > 0);
        ecrit.map_or(self.maj_le, |d| d.min(self.maj_le))
    }

    pub fn est_la_version(&self, maj_le: u64, marque: Option<&Marque>) -> bool {
        self.maj_le == maj_le && self.marque.as_ref().zip(marque).is_none_or(|(a, b)| a == b)
    }

    pub fn est_recouverte_par(&self, en_ligne: &Metadonnees) -> bool {
        let marque = self.marque.as_ref();
        marque.is_some_and(|marque| marque.est_recouverte_par(en_ligne))
    }

    pub fn lire(fichier: &Path) -> Resultat<Option<Self>> {
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let lu = disque::lire_si_present(fichier);
        let Some(octets) = lu.map_err(|e| Erreur::lecture(afficher(fichier), &e))? else {
            return Ok(None);
        };
        let abime = || Erreur::simple("suivi_abime").avec_chemin(afficher(fichier));
        let format = serde_json::from_slice::<Format>(&octets)
            .map_err(|_| abime())?
            .format;
        if format > FORMAT {
            return Err(Erreur::simple("outil_ancien"));
        }
        let base: Base = serde_json::from_slice(&octets).map_err(|_| abime())?;
        if base.k != empreinte(&base.fichiers) {
            return Err(abime());
        }
        Ok(Some(base))
    }

    pub fn enregistrer(&self, fichier: &Path) -> Resultat<()> {
        let octets = serde_json::to_vec(self).map_err(|e| Erreur::inattendu(e.to_string()))?;
        disque::ecrire_atomique(&disque::absolu(fichier), &octets)
    }

    pub fn taille(&self) -> u64 {
        self.fichiers.iter().map(|f| f.taille).sum()
    }
}

// ─── Cases ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "BTreeMap<String, bool>", into = "BTreeMap<String, bool>")]
pub struct Cochage {
    choix: BTreeMap<String, bool>,
    auteurs: Auteurs,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Auteurs {
    libres: BTreeSet<String>,
    recochees: BTreeSet<String>,
}

impl From<BTreeMap<String, bool>> for Cochage {
    fn from(choix: BTreeMap<String, bool>) -> Self {
        Self {
            choix,
            auteurs: Auteurs::default(),
        }
    }
}

impl From<Cochage> for BTreeMap<String, bool> {
    fn from(cochage: Cochage) -> Self {
        cochage.choix
    }
}

impl Cochage {
    pub fn avec_auteurs(self, auteurs: Auteurs) -> Self {
        Self { auteurs, ..self }
    }

    pub fn auteurs(&self) -> &Auteurs {
        &self.auteurs
    }

    pub fn cocher<S: AsRef<str>>(&mut self, chemins: &[S], coche: bool) {
        for chemin in chemins {
            let cle = regles::cle(chemin.as_ref());
            self.auteurs.oublier(cle);
            self.choix.insert(cle.to_owned(), coche);
        }
    }

    pub fn cocher_pour_lui<S: AsRef<str>>(&mut self, chemins: &[S], coche: bool) {
        for chemin in chemins {
            let cle = regles::cle(chemin.as_ref());
            let refuse = self.est_decochee_a_la_main(cle);
            self.auteurs.oublier(cle);
            match (coche, refuse) {
                (true, true) => drop(self.auteurs.recochees.insert(cle.to_owned())),
                (false, false) => drop(self.auteurs.libres.insert(cle.to_owned())),
                _ => {}
            }
            self.choix.insert(cle.to_owned(), coche);
        }
    }

    fn laisser(&mut self, chemins: &[&str]) {
        for chemin in chemins {
            match self.choix(chemin) {
                Some(false) => {}
                Some(true) => self.cocher(&[chemin], false),
                None => self.cocher_pour_lui(&[chemin], false),
            }
        }
    }

    pub fn est_decochee_a_la_main(&self, chemin: &str) -> bool {
        let cle = regles::cle(chemin);
        let decochee = self.choix.get(cle) == Some(&false) && !self.auteurs.libres.contains(cle);
        decochee || self.est_recochee(cle)
    }

    pub fn est_recochee(&self, chemin: &str) -> bool {
        self.auteurs.recochees.contains(regles::cle(chemin))
    }

    pub fn oublier(&mut self, chemin: &str) {
        let cle = regles::cle(chemin);
        self.auteurs.oublier(cle);
        self.choix.remove(cle);
    }

    pub fn choix(&self, chemin: &str) -> Option<bool> {
        self.choix.get(regles::cle(chemin)).copied()
    }

    pub(crate) fn apres_envoi(&mut self, partis: &[&str], laisses: &[&str]) {
        partis.iter().for_each(|c| self.oublier(c));
        self.laisser(laisses);
    }
}

impl Auteurs {
    fn oublier(&mut self, cle: &str) {
        self.libres.remove(cle);
        self.recochees.remove(cle);
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::Bac;
    use std::fs;

    fn base() -> Base {
        let f = |chemin: &str, taille, crc| Fichier {
            chemin: chemin.into(),
            taille,
            crc,
        };
        Base::nouvelle(
            13,
            1_798_300_000,
            vec![f("lua/z.lua", 3, 9), f("lua/é.lua", 0, 0)],
        )
    }

    #[test]
    fn aller_retour() {
        let bac = Bac::nouveau();
        let fichier = bac.chemin("suivi/5.json");
        assert_eq!(Base::lire(&fichier).unwrap(), None);
        base().enregistrer(&fichier).unwrap();
        assert_eq!(Base::lire(&fichier).unwrap(), Some(base()));
        assert_eq!(base().taille(), 3);
        assert!(fs::read_to_string(&fichier)
            .unwrap()
            .starts_with(r#"{"format":1,"version":13,"majLe":1798300000,"#));
    }

    #[test]
    fn deux_versions_de_la_meme_seconde() {
        let fiche = |version| {
            let texte = format!(r#"{{"s":1,"v":{version},"b":0,"k":"a","p":"7","n":"","t":5}}"#);
            Marque::de(crate::version::Metadonnees::lire(&texte).as_ref())
        };
        let sue = base().avec_marque(Some(fiche(13)));
        let date = sue.maj_le;
        assert!(sue.est_la_version(date, Some(&fiche(13))));
        assert!(!sue.est_la_version(date, Some(&fiche(14))));
        assert!(!sue.est_la_version(date, Some(&Marque::default())));
        assert!(!sue.est_la_version(date + 1, Some(&fiche(13))));
        assert!(sue.est_la_version(date, None));
        assert!(
            base().est_la_version(date, Some(&fiche(14))),
            "ancien suivi"
        );
        let bac = Bac::nouveau();
        let fichier = bac.chemin("5.json");
        sue.enregistrer(&fichier).unwrap();
        assert_eq!(Base::lire(&fichier).unwrap(), Some(sue));
    }

    #[test]
    fn fichier_abime() {
        let bac = Bac::nouveau();
        let fichier = bac.chemin("5.json");
        base().enregistrer(&fichier).unwrap();
        let bon = fs::read_to_string(&fichier).unwrap();
        let change = bon.replace("lua/z.lua", "lua/y.lua");
        for abime in [
            "",
            "{",
            "null",
            "{\"format\":1}",
            &bon[..bon.len() - 3],
            change.as_str(),
        ] {
            fs::write(&fichier, abime).unwrap();
            assert!(
                Base::lire(&fichier).unwrap_err().est("suivi_abime"),
                "{abime}"
            );
        }
        fs::write(&fichier, "{\"format\":2,\"nouveau\":true}").unwrap();
        assert!(Base::lire(&fichier).unwrap_err().est("outil_ancien"));
    }

    #[test]
    fn une_case_par_modele() {
        let mut cochage = Cochage::default();
        cochage.cocher(&["models/a.mdl"], false);
        assert_eq!(cochage.choix("models/a.dx90.vtx"), Some(false));
        assert_eq!(cochage.choix("models/b.mdl"), None);
        cochage.cocher(&["models/a.vvd"], true);
        assert_eq!(cochage.choix("models/a.mdl"), Some(true));
        let json = serde_json::to_string(&cochage).unwrap();
        assert_eq!(json, r#"{"models/a":true}"#);
        assert_eq!(serde_json::from_str::<Cochage>(&json).unwrap(), cochage);
        cochage.oublier("models/a.mdl");
        assert_eq!(cochage, Cochage::default());
    }

    #[test]
    fn qui_a_decoche() {
        let mut c = Cochage::default();
        let a = "models/a.mdl";
        c.cocher_pour_lui(&[a], false);
        assert!(!c.est_decochee_a_la_main(a));
        c.cocher_pour_lui(&[a], true);
        assert!(!c.est_recochee(a), "il reprend ce qu'il avait decoche");
        c.cocher(&[a], false);
        for coche in [true, false, false, true] {
            c.cocher_pour_lui(&["models/a.vvd"], coche);
            assert_eq!(c.choix(a), Some(coche));
            assert!(c.est_decochee_a_la_main(a));
            assert_eq!(c.est_recochee(a), coche);
        }
        let relire = |c: &Cochage| -> Cochage {
            serde_json::from_str(&serde_json::to_string(c).unwrap()).unwrap()
        };
        assert_eq!(relire(&c).avec_auteurs(c.auteurs().clone()), c);
        c.cocher_pour_lui(&["lua/b.lua"], false);
        assert!(relire(&c).est_decochee_a_la_main("lua/b.lua"));
        c.cocher(&[a], true);
        assert!(!c.est_decochee_a_la_main(a));
        c.cocher(&[a], false);
        c.apres_envoi(&[], &[a, "lua/b.lua", "lua/c.lua"]);
        assert!(c.est_decochee_a_la_main(a));
        assert!(!c.est_decochee_a_la_main("lua/b.lua"));
        assert_eq!(c.choix("lua/c.lua"), Some(false));
        assert!(!c.est_decochee_a_la_main("lua/c.lua"), "jamais cochee");
        c.apres_envoi(&[a], &[]);
        assert_eq!(c.choix(a), None);
    }
}
