use coeur::{Erreur, Resultat};
use std::path::{Path, PathBuf};

pub fn nom_du_dossier(dossier: &Path) -> String {
    dossier.file_name().map_or_else(
        || dossier.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

pub fn nom(titre: &str, dossier: &Path) -> String {
    match titre.trim() {
        "" => nom_du_dossier(dossier),
        titre => titre.to_owned(),
    }
}

pub fn en_ligne(titre: &str, id: &str) -> String {
    match titre.trim() {
        "" => format!("Content {id}"),
        titre => titre.to_owned(),
    }
}

pub fn cle(nom: &str) -> String {
    nom.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn dossier_pour(titre: &str, id: &str) -> String {
    let propre: String = titre
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .take(80)
        .collect();
    let propre = propre.trim_matches([' ', '.', '_', '-']);
    let base = propre.split('.').next().unwrap_or_default().to_uppercase();
    let reserve = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str())
        || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")));
    if propre.is_empty() || reserve {
        format!("Content {id}")
    } else {
        propre.to_owned()
    }
}

pub fn chemin_absolu(dossier: &str) -> Resultat<PathBuf> {
    let chemin = Path::new(dossier.trim());
    if chemin.is_absolute() {
        Ok(chemin.to_path_buf())
    } else {
        Err(Erreur::dossier_absent(chemin))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titre_puis_dossier() {
        let dossier = Path::new("/a/lampe_v2");
        assert_eq!(nom("Lampe tempête", dossier), "Lampe tempête");
        assert_eq!(nom("  ", dossier), "lampe_v2");
    }

    #[test]
    fn noms_identiques() {
        let meme = |a: &str, b: &str| cle(a) == cle(b);
        assert!(meme("Lampe Tempête", "lampe-tempête"));
        assert!(meme("Старый порт", "старый_порт"));
        assert!(meme("🔥 Feu", "🔥feu"));
        for (a, b) in [
            ("Lampe tempête", "Lampe tempete"),
            ("Lampe 1", "Lampe 2"),
            ("Lampe", "Lampe (essai)"),
            ("[Lampe]", "Lampe"),
        ] {
            assert!(!meme(a, b), "{a} / {b}");
        }
        assert_eq!(cle(" -_ "), "");
    }

    #[test]
    fn noms_de_dossier() {
        for (titre, attendu) in [
            ("Lampe tempête", "Lampe tempête"),
            ("Cartes: nuit/jour?", "Cartes- nuit-jour"),
            ("_caché.", "caché"),
            ("con", "Content 9"),
            ("COM1.x", "Content 9"),
            ("???", "Content 9"),
        ] {
            assert_eq!(dossier_pour(titre, "9"), attendu, "{titre}");
        }
    }
}
