use crate::commandes::adresse;
use coeur::{Erreur, Resultat};
use parking_lot::Mutex;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use tauri::scope::fs::Event;
use tauri::{AppHandle, Manager};

const RETENUES: usize = 64;

#[derive(Default)]
pub struct Choisies(Mutex<Vec<PathBuf>>);

impl Choisies {
    pub fn ecouter(app: &AppHandle) {
        let choisies = Arc::new(Choisies::default());
        app.manage(choisies.clone());
        app.asset_protocol_scope().listen(move |quoi| {
            if let Event::PathAllowed(chemin) = quoi {
                choisies.retenir(chemin);
            }
        });
    }

    fn retenir(&self, chemin: &Path) {
        if chemin.is_file() {
            let mut retenues = self.0.lock();
            let trop = (retenues.len() + 1).saturating_sub(RETENUES);
            retenues.drain(..trop);
            retenues.push(simple(chemin));
        }
    }

    pub fn apercu(&self, chemin: &str) -> Resultat<String> {
        let refus = || Erreur::simple("image_refusee").avec_chemin(chemin);
        let voulu = simple(Path::new(chemin));
        if !self.0.lock().contains(&voulu) {
            return Err(refus().avec_technique("not chosen in the file dialog"));
        }
        let image = moteur::image_acceptee(&voulu)?;
        let date = image.metadata().and_then(|m| m.modified()).ok();
        let date = date.and_then(|d| d.duration_since(UNIX_EPOCH).ok());
        let date = date.unwrap_or_default().as_millis();
        Ok(format!("{}?{date}", adresse(&image)))
    }
}

fn simple(chemin: &Path) -> PathBuf {
    let texte = chemin.to_string_lossy();
    match texte.strip_prefix(r"\\?\") {
        Some(reste) if reste.as_bytes().get(1) == Some(&b':') => PathBuf::from(reste),
        _ => chemin.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn seulement_ce_qui_a_ete_choisi() {
        let bac = std::env::temp_dir().join(format!("choisies-{}", std::process::id()));
        fs::create_dir_all(&bac).unwrap();
        let poser = |nom: &str, octets: &[u8]| {
            fs::write(bac.join(nom), octets).unwrap();
            bac.join(nom)
        };
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[0; 40]].concat();
        let (bonne, autre) = (poser("à moi.png", &png), poser("autre.png", &png));
        let texte = poser("notes.png", b"ceci n'est pas une image");
        let lourde = poser("lourde.png", &[png.as_slice(), &[0; 1024 * 1024]].concat());
        let choisies = Choisies::default();
        let code = |chemin: &Path| {
            let chemin = chemin.display().to_string();
            choisies.apercu(&chemin).map_err(|e| e.code)
        };
        let refuse = Err("image_refusee".to_owned());

        assert_eq!(code(&bonne), refuse, "pas encore choisie");
        choisies.retenir(&bac);
        assert_eq!(code(&bonne), refuse, "son dossier, pas elle");
        for choisie in [&bonne, &texte, &lourde] {
            choisies.retenir(choisie);
        }
        let vue = code(&bonne).unwrap();
        assert!(vue.contains("%C3%A0%20moi.png?"), "{vue}");
        for refusee in [&autre, &texte, &lourde] {
            assert_eq!(code(refusee), refuse, "{}", refusee.display());
        }
        let detour = bac.join("..").join(bac.file_name().unwrap());
        assert_eq!(code(&detour.join("autre.png")), refuse);
        assert_eq!(choisies.apercu("").unwrap_err().code, "image_refusee");
        fs::remove_file(&bonne).unwrap();
        assert_eq!(code(&bonne), refuse, "effacée depuis");
        fs::remove_dir_all(&bac).unwrap();
    }

    #[test]
    fn chemins_de_windows() {
        assert_eq!(simple(Path::new(r"\\?\C:\a.png")), Path::new(r"C:\a.png"));
        let reseau = Path::new(r"\\?\UNC\serveur\a.png");
        assert_eq!(simple(reseau), reseau);
    }
}
