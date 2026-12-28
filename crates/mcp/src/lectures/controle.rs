use super::{content, lire_arguments, repondre};
use crate::assistant::Assistant;
use crate::canal::Reponse;
use crate::lignes::{par_modele, place_libre, premieres, LIGNES_PAR_PAGE};
use crate::soucis::Souci;
use crate::vues;
use coeur::types::{Changement, Cote, EnDouble, FichierSignale, Genre, Id, TypeAsset};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

const MODELES_LUS_MAX: usize = 100;

pub(super) fn controler(
    assistant: &Assistant,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: Id,
        #[serde(default)]
        every_file: bool,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let moteur = &assistant.moteur;
    let rapport = moteur.controler(&content.id, None)?;
    let changes = moteur.changements(&content.id)?.dossier;
    let mdl = |c: &&Changement| c.type_asset == TypeAsset::Modele && c.chemin.ends_with(".mdl");
    let modeles: Vec<&Changement> = changes.iter().filter(mdl).collect();
    let mut manquants = Vec::new();
    for modele in modeles.iter().take(MODELES_LUS_MAX) {
        let Ok(vu) = moteur.apercu(&content.id, &modele.chemin, Cote::Dossier) else {
            continue;
        };
        for materiau in vu.modele.into_iter().flat_map(|m| m.materiaux) {
            if materiau.dans.is_none() {
                manquants.push(json!({"model": modele.chemin, "material": materiau.chemin}));
            }
        }
    }
    let tient = |lignes: Vec<Value>, place: usize| match demande.every_file {
        true => lignes.into_iter().take(LIGNES_PAR_PAGE).collect(),
        false => premieres(lignes, place),
    };
    let signales = |liste: &[FichierSignale]| -> Vec<Value> {
        let vus = liste.iter();
        vus.map(|f| json!({"path": f.chemin, "size_bytes": f.taille}))
            .collect()
    };
    let mut directx8 = signales(&rapport.inutiles);
    if !demande.every_file {
        directx8.truncate(10);
    }
    let changes: HashSet<&str> = changes
        .iter()
        .filter(|c| c.genre != Genre::Supprime)
        .map(|c| c.chemin.as_str())
        .collect();
    let (neufs, anciens): (Vec<EnDouble>, Vec<EnDouble>) = rapport
        .doublons
        .iter()
        .cloned()
        .partition(|d| changes.contains(d.chemin.as_str()));
    let dit = |d: &EnDouble| (d.autre_id.clone(), d.identique);
    let lignes = par_modele(&neufs, |d| d.chemin.as_str(), dit);
    let vues = lignes.iter().map(vues::en_double).collect();
    let trop = rapport.taille > rapport.limite;
    let texte = if trop {
        "Too big to publish.".to_owned()
    } else {
        format!(
            "{} forbidden files, {} materials not found. Files also in another content pack: {} among the changed files, {} already there before.",
            rapport.interdits.len(),
            manquants.len(),
            neufs.len(),
            anciens.len()
        )
    };
    let hors_liste = rapport.hors_liste.iter().map(|c| Value::from(c.as_str()));
    let mut donnees = json!({
        "content_id": content.id,
        "size_bytes": rapport.taille,
        "limit_bytes": rapport.limite,
        "too_big": trop,
        "forbidden_files": {"total": rapport.interdits.len(), "files": tient(signales(&rapport.interdits), 1000), "meaning": "Garry's Mod refuses them. They are never published."},
        "directx8_only_files": {"total": rapport.inutiles.len(), "size_bytes": rapport.taille - rapport.taille_sans_inutiles, "examples": tient(directx8, 1500), "meaning": "Only read by players who force DirectX 8, which Facepunch does not support."},
        "online_files_to_be_removed": {"total": rapport.hors_liste.len(), "files": tient(hors_liste.collect(), 500)},
        "also_in_another_content_pack": {
            "unchanged_files_total": anciens.len(),
            "by_content_pack": tient(par_autre(&rapport.doublons), 1300),
            "next": "Only the changed files matter for this publication. find_duplicates lists the others.",
        },
        "materials_not_found": {"total": manquants.len(), "files": tient(manquants, 1000), "meaning": "No content pack on this PC has them. They may come from the game itself: not always a problem."},
        "models_checked": modeles.len().min(MODELES_LUS_MAX),
        "models_changed": modeles.len(),
    });
    let vues = tient(vues, place_libre(&donnees));
    let montres = lignes[..vues.len()].iter().map(|l| l.fichiers.len());
    let en_double = &mut donnees["also_in_another_content_pack"];
    en_double["changed_files_total"] = json!(neufs.len());
    en_double["changed_files_shown"] = json!(montres.sum::<usize>());
    en_double["changed_files"] = json!(vues);
    Ok(repondre(texte, donnees))
}

fn par_autre(doublons: &[EnDouble]) -> Vec<Value> {
    let mut autres: BTreeMap<&str, (&str, usize, usize)> = BTreeMap::new();
    for d in doublons {
        let (_, identiques, differents) = autres.entry(&d.autre_id).or_insert((&d.autre_nom, 0, 0));
        *(if d.identique { identiques } else { differents }) += 1;
    }
    let mut autres: Vec<_> = autres.into_iter().collect();
    autres.sort_by_key(|(_, (_, identiques, differents))| Reverse(identiques + differents));
    let vue = |(id, (titre, identiques, differents))| json!({"content_id": id, "title": titre, "identical": identiques, "different": differents});
    autres.into_iter().map(vue).collect()
}
