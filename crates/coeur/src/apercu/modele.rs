use crate::regles;

const VERSIONS: std::ops::RangeInclusive<u32> = 44..=49;
const VERSION: usize = 4;
const NOMBRE_DE_MATERIAUX: usize = 204;
const MATERIAUX: usize = 208;
const NOMBRE_DE_DOSSIERS: usize = 212;
const DOSSIERS: usize = 216;
const TAILLE_MATERIAU: usize = 64;
const MATERIAUX_MAX: u32 = 256;
const DOSSIERS_MAX: u32 = 64;
const NOM_MAX: usize = 260;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modele {
    pub version: u32,
    pub materiaux: Vec<Vec<String>>,
}

fn u32_a(octets: &[u8], position: usize) -> Option<u32> {
    let lus = octets.get(position..position.checked_add(4)?)?;
    Some(u32::from_le_bytes(lus.try_into().ok()?))
}

fn position_a(octets: &[u8], position: usize) -> Option<usize> {
    usize::try_from(u32_a(octets, position)?).ok()
}

fn texte_a(octets: &[u8], position: usize) -> Option<String> {
    let suite = octets.get(position..)?;
    let suite = &suite[..suite.len().min(NOM_MAX)];
    let fin = suite.iter().position(|o| *o == 0)?;
    Some(String::from_utf8_lossy(&suite[..fin]).into_owned())
}

pub fn lire(octets: &[u8]) -> Option<Modele> {
    if octets.get(..4)? != b"IDST" {
        return None;
    }
    let version = u32_a(octets, VERSION).filter(|v| VERSIONS.contains(v))?;
    let nombre = u32_a(octets, NOMBRE_DE_MATERIAUX).filter(|n| *n <= MATERIAUX_MAX)?;
    let dossiers = u32_a(octets, NOMBRE_DE_DOSSIERS).filter(|n| *n <= DOSSIERS_MAX)?;
    let (table, table_des_dossiers) = (
        position_a(octets, MATERIAUX)?,
        position_a(octets, DOSSIERS)?,
    );
    let dossiers = (0..dossiers as usize)
        .map(|rang| {
            let position = table_des_dossiers.checked_add(rang * 4)?;
            texte_a(octets, position_a(octets, position)?)
        })
        .collect::<Option<Vec<String>>>()?;
    let materiaux = (0..nombre as usize)
        .map(|rang| {
            let structure = table.checked_add(rang * TAILLE_MATERIAU)?;
            let nom = structure.checked_add(position_a(octets, structure)?)?;
            Some(chercher(&dossiers, &texte_a(octets, nom)?))
        })
        .collect::<Option<Vec<Vec<String>>>>()?;
    Some(Modele {
        version,
        materiaux: materiaux.into_iter().filter(|m| !m.is_empty()).collect(),
    })
}

fn chercher(dossiers: &[String], nom: &str) -> Vec<String> {
    let mut chemins: Vec<String> = Vec::new();
    if nom.is_empty() {
        return chemins;
    }
    for dossier in dossiers {
        let complet = regles::normaliser(&format!("materials/{dossier}/{nom}.vmt"));
        let morceaux: Vec<&str> = complet.split('/').filter(|m| !m.is_empty()).collect();
        let chemin = morceaux.join("/");
        if regles::verifier_chemin(&chemin).is_ok() && !chemins.contains(&chemin) {
            chemins.push(chemin);
        }
    }
    chemins
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{modele, Hasard};

    #[test]
    fn materiaux_et_dossiers() {
        let octets = modele(
            48,
            &["Lampe_Cuivre", "verre"],
            &["Models\\Port\\", "models/commun/"],
        );
        let lu = lire(&octets).unwrap();
        assert_eq!(lu.version, 48);
        assert_eq!(
            lu.materiaux,
            [
                [
                    "materials/models/port/lampe_cuivre.vmt",
                    "materials/models/commun/lampe_cuivre.vmt"
                ],
                [
                    "materials/models/port/verre.vmt",
                    "materials/models/commun/verre.vmt"
                ],
            ]
        );
        let lu = lire(&modele(44, &["models/port/lampe"], &[""])).unwrap();
        assert_eq!(lu.materiaux, [["materials/models/port/lampe.vmt"]]);
        assert!(lire(&modele(49, &[], &[])).unwrap().materiaux.is_empty());
        assert!(lire(&modele(48, &[""], &["a"]))
            .unwrap()
            .materiaux
            .is_empty());
    }

    #[test]
    fn faux_modeles() {
        for version in [0, 37, 43, 50, u32::MAX] {
            assert_eq!(lire(&modele(version, &["a"], &["b"])), None);
        }
        assert_eq!(lire(b""), None);
        assert_eq!(lire(b"IDST"), None);
        let ruse = modele(48, &["../../lua/autorun/a", "bon"], &["models/"]);
        let lu = lire(&ruse).unwrap();
        assert_eq!(lu.materiaux, [["materials/models/bon.vmt"]]);
    }

    #[test]
    fn nombres_et_positions_faux() {
        let bon = modele(48, &["a", "b"], &["models/x/"]);
        for champ in [NOMBRE_DE_MATERIAUX, MATERIAUX, NOMBRE_DE_DOSSIERS, DOSSIERS] {
            for valeur in [
                u32::MAX,
                i32::MAX as u32,
                0x8000_0000,
                bon.len() as u32,
                bon.len() as u32 - 1,
                bon.len() as u32 - 3,
            ] {
                let mut octets = bon.clone();
                octets[champ..champ + 4].copy_from_slice(&valeur.to_le_bytes());
                assert_eq!(lire(&octets), None, "{champ} {valeur}");
            }
        }
        for coupe in 0..bon.len() {
            assert_eq!(lire(&bon[..coupe]), None, "{coupe}");
        }
    }

    #[test]
    fn abime_sans_panique() {
        let bon = modele(48, &["a", "b", "c"], &["models/x/", "models/y/"]);
        let mut hasard = Hasard::nouveau(11);
        for _ in 0..200_000 {
            let mut octets = bon.clone();
            for _ in 0..=hasard.sous(4) {
                let rang = match hasard.sous(3) {
                    0 => 204 + hasard.sous(16) as usize,
                    1 => octets.len() - 1 - hasard.sous(150) as usize,
                    _ => hasard.sous(octets.len() as u64) as usize,
                };
                octets[rang] = hasard.suivant() as u8;
            }
            if let Some(lu) = lire(&octets) {
                assert!(lu.materiaux.len() <= MATERIAUX_MAX as usize);
                for chemin in lu.materiaux.iter().flatten() {
                    assert!(chemin.starts_with("materials/"));
                    assert_eq!(regles::verifier_chemin(chemin), Ok(()));
                }
            }
        }
    }
}
