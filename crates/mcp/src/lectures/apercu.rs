use super::{content, lire_arguments, repondre, tourner};
use crate::assistant::Assistant;
use crate::canal::{Image, Reponse};
use crate::discret::retrouver;
use crate::lignes::{paginer, premieres};
use crate::soucis::Souci;
use base64::Engine;
use coeur::regles;
use coeur::types::{Cote, Id};
use moteur::ApercuPret;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

const IMAGE_MAX: u64 = 5_000_000;
const LIGNES_COMPAREES_MAX: usize = 1500;
const SIGNES_PAR_LIGNE: usize = 400;

// ─── Images et faits ─────────────────────────────────────────────────────────────────────────────

pub(super) fn montrer(
    assistant: &Assistant,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: Id,
        path: String,
        page: Option<usize>,
    }
    let mut demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let moteur = &assistant.moteur;
    if let Some(vrai) = moteur.vrai_chemin(&content.id, |connus| {
        retrouver(&demande.path, connus).map(str::to_owned)
    })? {
        demande.path = vrai;
    }
    let (mut ici, mut la) = moteur.connait(&content.id, &demande.path)?;
    if let Some(modele) = regles::groupe(&demande.path).map(|m| format!("{m}.mdl")) {
        let presence = moteur.connait(&content.id, &modele)?;
        if presence != (false, false) {
            (ici, la) = presence;
            demande.path = modele;
        }
    }
    if !ici && !la {
        return Err(Souci::nouveau(
            "unknown_path",
            "This path is not a file of this content pack.",
            "Call list_changes and use its paths without changing them.",
        ));
    }
    let mut images = Vec::new();
    let mut voir = |cote, existe: bool| {
        let absent = |vue: Value| (vue, String::new());
        if !existe {
            return absent(json!({"available": false, "reason": "not_in_this_version"}));
        }
        if cote == Cote::Workshop && content.a_telecharger != Some(0) {
            return absent(json!({
                "available": false,
                "reason": "online_version_not_on_this_pc",
                "next": "Call check_contents with download_online_version set to true.",
            }));
        }
        match assistant.moteur.apercu(&content.id, &demande.path, cote) {
            Ok(pret) => {
                let faits = faits(&pret, &mut images);
                (faits, pret.texte.unwrap_or_default())
            }
            Err(e) => absent(json!({"available": false, "error": Souci::from(e).vue()})),
        }
    };
    let (dossier, texte_du_dossier) = voir(Cote::Dossier, ici);
    let (en_ligne, texte_en_ligne) = voir(Cote::Workshop, la);
    let mut suite = String::new();
    let mut donnees = json!({
        "path": demande.path,
        "in_folder": dossier,
        "online": en_ligne,
    });
    if !(texte_du_dossier.is_empty() && texte_en_ligne.is_empty()) {
        let lignes = lignes_changees(&texte_en_ligne, &texte_du_dossier);
        donnees["changed_lines_total"] = json!(lignes.len());
        let page = paginer(&mut donnees, "changed_lines", lignes, demande.page, false);
        suite = tourner(&page);
    }
    let texte = match images.len() {
        0 => "Facts about both versions.",
        1 => "One version has an image.",
        _ => "Two images: the folder version, then the online version.",
    };
    let texte = format!("{texte}{suite}");
    Ok(Reponse {
        images,
        ..repondre(texte, donnees)
    })
}

fn faits(pret: &ApercuPret, images: &mut Vec<Image>) -> Value {
    let mut faits = json!({
        "available": true,
        "format": pret.format,
        "width": pret.largeur,
        "height": pret.hauteur,
        "duration_seconds": pret.duree,
        "sample_rate_hz": pret.frequence,
    });
    if let Some(modele) = &pret.modele {
        faits["model_files"] = modele
            .fichiers
            .iter()
            .map(|f| json!({"path": f.chemin, "size_bytes": f.taille}))
            .collect();
        let materiaux = modele.materiaux.iter();
        let materiaux = materiaux.map(|m| json!({"path": m.chemin, "found_in_content_id": m.dans}));
        faits["materials"] = json!(premieres(materiaux, 2000));
        faits["materials_total"] = json!(modele.materiaux.len());
    }
    if let (Some(faits), true) = (faits.as_object_mut(), pret.modele.is_none()) {
        faits.retain(|_, valeur| !valeur.is_null());
    }
    let image = pret
        .fichier
        .as_deref()
        .filter(|_| pret.genre == coeur::types::GenreApercu::Image);
    if let Some(image) = image.and_then(charger) {
        faits["image"] = json!(images.len() + 1);
        images.push(image);
    }
    faits
}

fn charger(fichier: &Path) -> Option<Image> {
    if fs::metadata(fichier).ok()?.len() > IMAGE_MAX {
        return None;
    }
    let mime = match fichier.extension()?.to_str()? {
        "jpg" => "image/jpeg",
        _ => "image/png",
    };
    Some(Image {
        mime: mime.to_owned(),
        base64: base64::engine::general_purpose::STANDARD.encode(fs::read(fichier).ok()?),
    })
}

// ─── Lignes de texte ─────────────────────────────────────────────────────────────────────────────

fn lignes_changees(avant: &str, apres: &str) -> Vec<Value> {
    let (avant, apres): (Vec<&str>, Vec<&str>) = (avant.lines().collect(), apres.lines().collect());
    let pareilles = |(a, b): &(&&str, &&str)| a == b;
    let debut = avant.iter().zip(&apres).take_while(pareilles).count();
    let (a, b) = (&avant[debut..], &apres[debut..]);
    let fin = a.iter().rev().zip(b.iter().rev());
    let fin = fin.take_while(pareilles).count();
    let (a, b) = (&a[..a.len() - fin], &b[..b.len() - fin]);
    let ligne = |signe: &str, n: usize, texte: &str| {
        let court: String = texte.chars().take(SIGNES_PAR_LIGNE).collect();
        let mut vue = json!({"change": signe, "line": debut + n + 1, "text": court});
        if court.len() < texte.len() {
            vue["cut"] = json!(true);
        }
        vue
    };
    if a.len() > LIGNES_COMPAREES_MAX || b.len() > LIGNES_COMPAREES_MAX {
        let toutes = |signe, lignes: &[&str]| -> Vec<Value> {
            let lignes = lignes.iter().enumerate();
            lignes.map(|(n, texte)| ligne(signe, n, texte)).collect()
        };
        return [toutes("removed", a), toutes("added", b)].concat();
    }
    let large = b.len() + 1;
    let mut communes = vec![0u16; (a.len() + 1) * large];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            communes[i * large + j] = if a[i] == b[j] {
                communes[(i + 1) * large + j + 1] + 1
            } else {
                communes[(i + 1) * large + j].max(communes[i * large + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut lignes = Vec::new();
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            (i, j) = (i + 1, j + 1);
        } else if j == b.len()
            || (i < a.len() && communes[(i + 1) * large + j] >= communes[i * large + j + 1])
        {
            lignes.push(ligne("removed", i, a[i]));
            i += 1;
        } else {
            lignes.push(ligne("added", j, b[j]));
            j += 1;
        }
    }
    lignes
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn dire(avant: &str, apres: &str) -> Vec<String> {
        let lignes = lignes_changees(avant, apres);
        let mot = |l: &Value| {
            format!(
                "{}{} {}",
                if l["change"] == "added" { '+' } else { '-' },
                l["line"],
                l["text"].as_str().unwrap()
            )
        };
        lignes.iter().map(mot).collect()
    }

    #[test]
    fn seulement_les_lignes_changees() {
        assert_eq!(
            dire("a\nb\nc\nd", "a\nx\nc\nd\ne"),
            ["-2 b", "+2 x", "+5 e"]
        );
        assert_eq!(dire("", "a\nb"), ["+1 a", "+2 b"]);
        assert_eq!(dire("a\na\na", "a\na"), ["-3 a"]);
        assert!(dire("a\r\nb", "a\nb").is_empty());
        let long = "x\n".repeat(LIGNES_COMPAREES_MAX + 1);
        let toutes = dire(&long, &"y\n".repeat(3));
        assert_eq!(toutes.len(), LIGNES_COMPAREES_MAX + 4);
        assert_eq!(toutes.last().unwrap(), "+3 y");
        let lignes = lignes_changees("", &"é".repeat(SIGNES_PAR_LIGNE + 1));
        assert_eq!(lignes[0]["cut"], true);
        assert_eq!(lignes[0]["text"], "é".repeat(SIGNES_PAR_LIGNE));
    }
}
