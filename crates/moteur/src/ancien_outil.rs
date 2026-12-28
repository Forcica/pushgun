use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const CLE: &str = "my_workshop_local_paths";

pub fn lire(fichier: &Path) -> Vec<(u64, PathBuf)> {
    fs::read(fichier)
        .map(|octets| extraire(&octets))
        .unwrap_or_default()
}

fn extraire(octets: &[u8]) -> Vec<(u64, PathBuf)> {
    let octets = octets.strip_prefix(b"\xef\xbb\xbf").unwrap_or(octets);
    let Ok(reglages) = serde_json::from_slice::<Value>(octets) else {
        return Vec::new();
    };
    let paires: Vec<(Option<u64>, Option<PathBuf>)> = match reglages.get(CLE) {
        Some(Value::Object(table)) => table
            .iter()
            .map(|(cle, valeur)| (cle.trim().parse().ok(), dossier(valeur)))
            .collect(),
        Some(Value::Array(liste)) => liste
            .iter()
            .map(|v| (v.get(0).and_then(id), v.get(1).and_then(dossier)))
            .collect(),
        _ => Vec::new(),
    };
    paires
        .into_iter()
        .filter_map(|(id, dossier)| Some((id.filter(|id| *id != 0)?, dossier?)))
        .collect()
}

fn id(valeur: &Value) -> Option<u64> {
    valeur
        .as_u64()
        .or_else(|| valeur.as_str()?.trim().parse().ok())
}

fn dossier(valeur: &Value) -> Option<PathBuf> {
    let texte = valeur.as_str()?.trim();
    (!texte.is_empty()).then(|| PathBuf::from(texte))
}

pub fn dossiers(liens: &[(u64, PathBuf)]) -> Vec<PathBuf> {
    let addons: BTreeSet<&Path> = liens
        .iter()
        .map(|(_, dossier)| dossier.as_path())
        .filter(|dossier| dossier.is_dir())
        .collect();
    let mut par_parent: BTreeMap<&Path, Vec<&Path>> = BTreeMap::new();
    for addon in addons {
        par_parent
            .entry(addon.parent().unwrap_or(addon))
            .or_default()
            .push(addon);
    }
    let mut dossiers: Vec<(usize, PathBuf)> = par_parent
        .into_iter()
        .map(|(parent, addons)| match addons.as_slice() {
            [seul] => (1, seul.to_path_buf()),
            plusieurs => (plusieurs.len(), parent.to_path_buf()),
        })
        .collect();
    dossiers.sort_by_key(|(nombre, _)| std::cmp::Reverse(*nombre));
    dossiers.into_iter().map(|(_, dossier)| dossier).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formes_acceptees() {
        let lire = |texte: &str| extraire(texte.as_bytes());
        let attendu = vec![(9000000105, PathBuf::from("D:/a/lampe"))];
        for texte in [
            r#"{"my_workshop_local_paths":{"9000000105":"D:/a/lampe"}}"#,
            "\u{feff}{\"my_workshop_local_paths\":{\" 9000000105\":\"D:/a/lampe \"}}",
            r#"{"my_workshop_local_paths":[[9000000105,"D:/a/lampe"],["x","y"],3,null]}"#,
            r#"{"my_workshop_local_paths":[["9000000105","D:/a/lampe"]]}"#,
            r#"{"my_workshop_local_paths":{"9000000105":"D:/a/lampe","abc":"D:/b","7":null,"8":""}}"#,
        ] {
            assert_eq!(lire(texte), attendu, "{texte}");
        }
        for texte in [
            "",
            "null",
            "[]",
            "{",
            r#"{"my_workshop_local_paths":3}"#,
            "{}",
        ] {
            assert!(lire(texte).is_empty(), "{texte}");
        }
    }

    #[test]
    fn dossiers_a_proposer() {
        let bac = tempfile::tempdir().unwrap();
        let chemin = |c: &str| bac.path().join(c);
        for addon in ["un/a", "deux/b", "deux/c", "deux/d", "trois/e", "trois/f"] {
            fs::create_dir_all(chemin(addon)).unwrap();
        }
        let places = ["un/a", "deux/b", "deux/c", "deux/d", "trois/e", "trois/f"];
        let mut liens: Vec<_> = (1u64..).zip(places.map(chemin)).collect();
        liens.push((9, "/disparu/x".into()));
        liens.push((10, chemin("trois/parti")));
        assert_eq!(
            dossiers(&liens),
            [chemin("deux"), chemin("trois"), chemin("un/a")]
        );
        assert!(dossiers(&[(9, "/disparu/x".into())]).is_empty());
    }
}
