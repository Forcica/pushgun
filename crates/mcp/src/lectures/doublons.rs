use super::{content, lire_arguments, repondre, tourner};
use crate::assistant::Assistant;
use crate::canal::Reponse;
use crate::lignes::{paginer, par_modele, premieres};
use crate::soucis::Souci;
use crate::suivis::Etape;
use crate::vues;
use coeur::types::{Doublon, Doublons, GenreDoublon, Id, Sens};
use moteur::Montres;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::Arc;

pub fn doublons_de(assistant: &Assistant, id: &str) -> Result<(Doublons, Montres), Souci> {
    let (vus, montres) = assistant.moteur.doublons_a_montrer(id)?;
    if vus.collection.is_none() {
        return Err(Souci::nouveau(
            "no_collection",
            "No collection is set for this content pack: there is nothing to compare it with.",
            "Ask the user to open this content pack in the app, then Duplicates, and to give the link of the collection.",
        ));
    }
    Ok((vus, montres))
}

pub(super) fn trouver(
    assistant: &Arc<Assistant>,
    connexion: u64,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: Id,
        #[serde(default)]
        search_again: bool,
        #[serde(default)]
        download_missing: bool,
        kind: Option<String>,
        page: Option<usize>,
        #[serde(default)]
        every_file: bool,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let (mut vus, _) = doublons_de(assistant, &content.id)?;
    if demande.search_again || demande.download_missing {
        assistant.suivis.exiger_place()?;
        let outil = "find_duplicates";
        let resume = json!({"download_missing": demande.download_missing});
        let id = content.id.clone();
        let suivi =
            assistant
                .suivis
                .ajouter(connexion, outil, Some(id.clone()), resume, Etape::EnCours);
        assistant.en_arriere_plan(suivi, outil, move |a| {
            a.moteur.chercher_doublons(&id, demande.download_missing)?;
            let taches = a.moteur.lister_taches().into_iter();
            let mut siennes = taches.filter(|t| t.sens == Sens::Doublons && t.id == id);
            Ok(Etape::Taches(
                siennes.next_back().map(|t| t.cle).into_iter().collect(),
            ))
        });
        return Ok(repondre(
            "The search has started. Call wait_for_tasks, then find_duplicates again to read the list.",
            assistant.attendre_un_peu(connexion, suivi),
        ));
    }
    let kind = demande.kind.as_deref();
    if kind.is_some_and(|k| !["identical", "different", "copy"].contains(&k)) {
        return Err(Souci::arguments(
            "kind must be identical, different or copy.",
        ));
    }
    let nombre = |genre| vus.liste.iter().filter(|d| d.genre == genre).count();
    let comptes = [
        GenreDoublon::Identique,
        GenreDoublon::Different,
        GenreDoublon::Copie,
    ]
    .map(nombre);
    vus.liste
        .retain(|d| kind.is_none_or(|k| k == vues::genre_de_doublon(d.genre)));
    let seul = |d: &Doublon| demande.every_file.then(|| d.chemin.clone());
    let lignes = par_modele(
        &vus.liste,
        |d| d.chemin.as_str(),
        |d| (d.genre, d.en_ligne, vues::endroits(d), seul(d)),
    );
    let lignes: Vec<Value> = lignes.iter().map(vues::doublons).collect();
    let manquent = vus.a_telecharger.len() + vus.illisibles.len();
    let reserve = match manquent {
        0 => String::new(),
        n => format!(" {n} content packs could NOT be compared."),
    };
    let absents = vus.a_telecharger.iter();
    let absents =
        absents.map(|m| json!({"content_id": m.item, "title": m.titre, "size_bytes": m.taille}));
    let illisibles = vus.illisibles.iter();
    let illisibles = illisibles.map(|m| json!({"content_id": m.item, "title": m.titre}));
    let mut donnees = json!({
        "content_id": content.id,
        "collection": vus.collection.as_ref().map(|c| json!({
            "collection_id": c.item, "title": c.titre, "content_packs": c.contents,
        })),
        "compared_content_packs": vus.compares,
        "not_on_this_pc": premieres(absents, 1000),
        "not_on_this_pc_total": vus.a_telecharger.len(),
        "not_on_this_pc_bytes": vus.a_telecharger.iter().map(|m| m.taille).sum::<u64>(),
        "unreadable": premieres(illisibles, 700),
        "unreadable_total": vus.illisibles.len(),
        "last_search": vus.verifie_le.and_then(vues::date),
        "identical": comptes[0],
        "different": comptes[1],
        "copy": comptes[2],
        "total": vus.liste.len(),
        "meaning": {
            "identical": "Same path, same content: removing it changes nothing in game while the other content pack stays in the collection.",
            "different": "Same path, other content: the game loads only one of them. The user should choose.",
            "copy": "Same content at another path: a model or a material may need it where it is.",
        },
    });
    let page = paginer(
        &mut donnees,
        "duplicates",
        lignes,
        demande.page,
        demande.every_file,
    );
    let texte = format!(
        "{} duplicate files. {} content packs compared.{reserve}{}",
        vus.liste.len(),
        vus.compares,
        tourner(&page)
    );
    Ok(repondre(texte, donnees))
}
