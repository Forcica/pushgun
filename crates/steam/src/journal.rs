use crate::Id;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const DERNIERS_OCTETS: u64 = 256 * 1024;
const LONGUEUR: usize = 300;

pub(crate) fn lire_la_raison(steam: &Path, id: Id) -> Option<String> {
    let mut fichier = File::open(steam.join("logs").join("workshop_log.txt")).ok()?;
    let taille = fichier.metadata().ok()?.len();
    let debut = taille.saturating_sub(DERNIERS_OCTETS);
    fichier.seek(SeekFrom::Start(debut)).ok()?;
    let mut octets = Vec::new();
    fichier
        .take(DERNIERS_OCTETS)
        .read_to_end(&mut octets)
        .ok()?;
    raison(&String::from_utf8_lossy(&octets), id)
}

fn raison(journal: &str, id: Id) -> Option<String> {
    let debut = format!("Upload starting for workshop item {id} ");
    let echec = format!("Upload workshop item {id} failed (");
    let fin = format!("Upload finished for workshop item {id} : ");
    for ligne in journal.lines().rev() {
        if ligne.contains(&debut) {
            return None;
        }
        if let Some((_, raison)) = ligne.split_once(&echec) {
            return courte(raison.trim_end().strip_suffix(')').unwrap_or(raison));
        }
        if let Some((_, resultat)) = ligne.split_once(&fin) {
            return courte(resultat).filter(|r| r != "OK");
        }
    }
    None
}

fn courte(texte: &str) -> Option<String> {
    let texte: String = texte.trim().chars().take(LONGUEUR).collect();
    (!texte.is_empty()).then_some(texte)
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn journal(lignes: &[&str]) -> String {
        let ligne = |l: &&str| format!("[2026-01-02 03:04:05] [AppID 4000] {l}\r\n");
        lignes.iter().map(ligne).collect()
    }

    #[test]
    fn la_raison_du_dernier_envoi() {
        let debut = "Upload starting for workshop item 12 by AppID 4000";
        let refus = "Upload workshop item 12 failed (Failed starting to upload (No Connection) )";
        let lu = |lignes: &[&str]| raison(&journal(lignes), 12);
        assert_eq!(
            lu(&[debut, refus]).as_deref(),
            Some("Failed starting to upload (No Connection)")
        );
        assert_eq!(
            lu(&[
                debut,
                "Upload finished for workshop item 12 : Access Denied"
            ])
            .as_deref(),
            Some("Access Denied")
        );
        for sans in [
            &[debut, refus, debut][..],
            &[
                debut,
                refus,
                debut,
                "Upload finished for workshop item 12 : OK",
            ],
            &["Upload workshop item 123 failed (Autre)"],
            &[],
        ] {
            assert_eq!(lu(sans), None, "{sans:?}");
        }
    }

    #[test]
    fn la_fin_d_un_gros_journal() {
        let steam = tempfile::tempdir().unwrap();
        assert_eq!(lire_la_raison(steam.path(), 12), None);
        std::fs::create_dir(steam.path().join("logs")).unwrap();
        let mut texte = "é".repeat(DERNIERS_OCTETS as usize);
        texte.push('\n');
        texte += &journal(&["Upload workshop item 12 failed (Trop tard)"]);
        std::fs::write(steam.path().join("logs/workshop_log.txt"), texte).unwrap();
        assert_eq!(
            lire_la_raison(steam.path(), 12).as_deref(),
            Some("Trop tard")
        );
    }
}
