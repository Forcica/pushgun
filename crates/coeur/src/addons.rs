use crate::disque;
use crate::exclusions::en_texte;
use crate::regles::{dossier_proposable, est_cache, est_dossier_de_gmod};
use crate::{Erreur, Resultat};
use std::fs;
use std::path::{Path, PathBuf};

pub fn est_un_addon(dossier: &Path) -> bool {
    dossier.join("addon.json").is_file()
        || (!est_le_jeu(dossier)
            && sous_dossiers(dossier).any(|(nom, _)| est_dossier_de_gmod(&nom)))
}

fn est_le_jeu(dossier: &Path) -> bool {
    dossier.join("gameinfo.txt").is_file()
}

fn sous_dossiers(dossier: &Path) -> impl Iterator<Item = (String, PathBuf)> {
    fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
}

pub fn addons_de(chemin: &Path) -> Resultat<Vec<PathBuf>> {
    let mut chemin = disque::absolu(chemin);
    let entrees = fs::read_dir(&chemin).map_err(|_| Erreur::dossier_absent(&chemin))?;
    let vide = entrees
        .flatten()
        .all(|e| est_cache(&e.file_name().to_string_lossy()));
    if vide || chemin.join("addon.json").is_file() {
        return Ok(vec![chemin]);
    }
    if est_le_jeu(&chemin) {
        chemin.push("addons");
    }
    let mut trouves: Vec<PathBuf> = sous_dossiers(&chemin)
        .filter(|(nom, _)| dossier_proposable(nom) && !est_dossier_de_gmod(nom))
        .map(|(_, dossier)| dossier)
        .filter(|dossier| est_un_addon(dossier))
        .collect();
    if est_un_addon(&chemin) {
        trouves.push(chemin);
    }
    trouves.sort();
    Ok(trouves)
}

pub fn racine_de(chemin: &Path) -> Option<PathBuf> {
    let addons = chemin.join("addons");
    if est_le_jeu(chemin) && addons.is_dir() {
        return Some(addons);
    }
    (chemin.is_dir() && !est_un_addon(chemin)).then(|| chemin.to_path_buf())
}

pub fn genre(dossier: &Path) -> &'static str {
    const PAR_DEFAUT: &str = "ServerContent";
    const CONNUS: [&str; 10] = [
        "map", "Gamemode", "Weapon", "Vehicle", "NPC", "Entity", "Effects", "Model", "tool",
        PAR_DEFAUT,
    ];
    fs::read(dossier.join("addon.json"))
        .ok()
        .and_then(|octets| serde_json::from_str::<serde_json::Value>(&en_texte(&octets)).ok())
        .and_then(|fiche| {
            let ecrit = fiche.get("type")?.as_str()?.trim();
            CONNUS.into_iter().find(|c| c.eq_ignore_ascii_case(ecrit))
        })
        .unwrap_or(PAR_DEFAUT)
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{poser, Bac};

    fn noms(chemin: &Path) -> Vec<String> {
        let nom = |c: PathBuf| c.file_name().unwrap().to_string_lossy().into_owned();
        addons_de(chemin).unwrap().into_iter().map(nom).collect()
    }

    #[test]
    fn un_dossier_qui_en_contient_plusieurs() {
        let bac = Bac::nouveau();
        let racine = bac.chemin("r");
        for chemin in [
            "lampes/lua/autorun/a.lua",
            "Cartes/Maps/gm_a.bsp",
            "avec fiche/addon.json",
            "photos/ete/plage.jpg",
            "photos/lua.txt",
            "_vieux/lua/a.lua",
            ".git/lua/a.lua",
            "notes.txt",
        ] {
            poser(&racine, chemin, b"x");
        }
        assert_eq!(noms(&racine), ["Cartes", "avec fiche", "lampes"]);
        assert_eq!(noms(&racine.join("lampes")), ["lampes"], "un addon seul");
        assert!(noms(&racine.join("photos")).is_empty());
        assert!(addons_de(&racine.join("absent")).is_err());
        fs::create_dir(racine.join("neuf")).unwrap();
        assert_eq!(noms(&racine.join("neuf")), ["neuf"], "vide : a remplir");
        assert!(!noms(&racine).contains(&"neuf".to_owned()));
    }

    #[test]
    fn un_addon_n_est_pas_ouvert() {
        let bac = Bac::nouveau();
        let racine = bac.chemin("seul");
        poser(&racine, "materials/models/a.vmt", b"x");
        poser(&racine, "gamemodes/course/content/maps/a.bsp", b"x");
        assert_eq!(noms(&racine), ["seul"]);
        poser(&racine, "copie/lua/a.lua", b"x");
        assert_eq!(noms(&racine), ["seul", "copie"]);
        poser(&racine, "addon.json", b"{}");
        assert_eq!(noms(&racine), ["seul"]);
    }

    #[test]
    fn le_dossier_du_jeu() {
        let bac = Bac::nouveau();
        let jeu = bac.chemin("garrysmod");
        poser(&jeu, "gameinfo.txt", b"x");
        poser(&jeu, "lua/a.lua", b"x");
        poser(&jeu, "maps/gm_flatgrass.bsp", b"x");
        poser(&jeu, "addons/lampes/lua/a.lua", b"x");
        assert!(!est_un_addon(&jeu));
        assert_eq!(noms(&jeu), ["lampes"]);
        assert_eq!(noms(&jeu.join("addons")), ["lampes"]);
        assert_eq!(racine_de(&jeu), Some(jeu.join("addons")));
        assert_eq!(racine_de(&jeu.join("addons")), Some(jeu.join("addons")));
        assert_eq!(racine_de(&jeu.join("addons/lampes")), None);
    }

    #[test]
    fn genres() {
        let bac = Bac::nouveau();
        let avec = bac.chemin("avec");
        assert_eq!(genre(&avec), "ServerContent");
        for (texte, attendu) in [
            (r#"{"title":"x","type":"weapon"}"#, "Weapon"),
            (r#"{"type":"invente"}"#, "ServerContent"),
            (r#"{"type":3}"#, "ServerContent"),
            ("pas du json", "ServerContent"),
        ] {
            poser(&avec, "addon.json", texte.as_bytes());
            assert_eq!(genre(&avec), attendu);
        }
    }
}
