use super::{lire_arguments, repondre};
use crate::assistant::Assistant;
use crate::canal::Reponse;
use crate::lignes::{premieres, POIDS_MAX};
use crate::soucis::Souci;
use crate::suivis::{self, Etape};
use coeur::types::{Content, Etat, Id, Sens};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

const SECONDES_MAX: u64 = 45;

// ─── Vérifier ────────────────────────────────────────────────────────────────────────────────────

pub(super) fn verifier(
    assistant: &Arc<Assistant>,
    connexion: u64,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_ids: Option<Vec<Id>>,
        #[serde(default)]
        download_online_version: bool,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let suivis: Vec<Id> = assistant
        .moteur
        .lister_contents()
        .into_iter()
        .filter(|c| c.etat != Etat::Distant)
        .map(|c| c.id)
        .collect();
    if let Some(ids) = &demande.content_ids {
        if ids.is_empty() || ids.iter().any(|id| !suivis.contains(id)) {
            return Err(Souci::inconnu());
        }
    }
    assistant.suivis.exiger_place()?;
    let seul = demande.content_ids.as_ref().filter(|ids| ids.len() == 1);
    let resume = json!({"content_ids": demande.content_ids});
    let suivi = assistant.suivis.ajouter(
        connexion,
        "check_contents",
        seul.map(|ids| ids[0].clone()),
        resume,
        Etape::EnCours,
    );
    let telecharger = demande.download_online_version;
    assistant.en_arriere_plan(suivi, "check_contents", move |a| {
        comparer(a, suivi, demande.content_ids, telecharger)
    });
    let vue = assistant.attendre_un_peu(connexion, suivi);
    let texte = match vue["status"].as_str().unwrap_or_default() {
        "running" => "The check has started. Call wait_for_tasks, then list_contents.",
        "done" => "Everything asked has been compared. Call list_contents.",
        "nothing_compared" => "NOTHING was compared. Read not_compared.",
        "partly_compared" => "Some content packs were NOT compared. Read not_compared.",
        _ => "The check did not work, or not for all. Read the error, or the steps.",
    };
    Ok(repondre(texte, vue))
}

fn comparer(
    assistant: &Assistant,
    suivi: u64,
    ids: Option<Vec<Id>>,
    telecharger: bool,
) -> Result<Etape, Souci> {
    let moteur = &assistant.moteur;
    moteur.verifier(ids.clone())?;
    let mut contents = moteur.lister_contents();
    contents.retain(|c| {
        let voulu = ids.as_ref().is_none_or(|ids| ids.contains(&c.id));
        voulu && c.etat != Etat::Distant
    });
    let illisible = |c: &Content| matches!(c.etat, Etat::DossierAbsent | Etat::Erreur);
    let (illisibles, contents): (Vec<_>, Vec<_>) = contents.into_iter().partition(illisible);
    let ici = |c: &Content| telecharger || c.a_telecharger == Some(0);
    let (prets, loin): (Vec<_>, Vec<_>) = contents.into_iter().partition(ici);
    if !(illisibles.is_empty() && loin.is_empty()) {
        assistant
            .suivis
            .reserver(suivi, pas_compares(&illisibles, &loin));
    }
    let prets: Vec<Id> = prets.into_iter().map(|c| c.id).collect();
    if prets.is_empty() {
        return Ok(Etape::Taches(Vec::new()));
    }
    moteur.comparer(prets.clone())?;
    let mut cles: BTreeMap<Id, u64> = BTreeMap::new();
    for tache in moteur.lister_taches() {
        if tache.sens == Sens::Comparer && prets.contains(&tache.id) {
            cles.insert(tache.id, tache.cle);
        }
    }
    Ok(Etape::Taches(cles.into_values().collect()))
}

fn pas_compares(illisibles: &[Content], loin: &[Content]) -> Value {
    let ids = |contents: &[Content]| {
        let ids = contents.iter().map(|c| Value::from(c.id.as_str()));
        json!({"total": contents.len(), "content_ids": premieres(ids, 1500)})
    };
    let mut vue = json!({"total": illisibles.len() + loin.len()});
    if !illisibles.is_empty() {
        vue["folder_missing_or_unreadable"] = ids(illisibles);
        vue["folder_missing_or_unreadable"]["next"] =
            json!("Call list_contents to read the error of each one.");
    }
    if !loin.is_empty() {
        let poids: Option<u64> = loin.iter().map(|c| c.a_telecharger).sum();
        let ici = &mut vue["online_version_not_on_this_pc"];
        *ici = ids(loin);
        ici["download_bytes"] = json!(poids);
        ici["next"] =
            json!("To compare them, call check_contents with download_online_version set to true. Ask the user first if it is big.");
    }
    vue
}

// ─── Attendre ────────────────────────────────────────────────────────────────────────────────────

pub(super) fn attendre(
    assistant: &Arc<Assistant>,
    connexion: u64,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        task_ids: Option<Vec<String>>,
        timeout_seconds: Option<u64>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let suivis: Vec<u64> = match demande.task_ids {
        None => assistant.suivis.en_cours(connexion, &assistant.moteur),
        Some(noms) => {
            let lire = |nom: &String| {
                let cle = suivis::lire_nom(nom).filter(|cle| assistant.suivis.existe(*cle));
                cle.ok_or_else(|| {
                    Souci::nouveau(
                        "unknown_task",
                        "No task has this task_id. The app may have been closed since.",
                        "Call get_status and list_contents to see where things are.",
                    )
                })
            };
            let suivis: BTreeSet<u64> = noms.iter().map(lire).collect::<Result<_, _>>()?;
            suivis.into_iter().collect()
        }
    };
    let duree = demande
        .timeout_seconds
        .unwrap_or(SECONDES_MAX)
        .min(SECONDES_MAX);
    let vues = assistant.attendre(connexion, &suivis, Duration::from_secs(duree));
    let nombre = |mots: &[&str]| {
        let bons = vues
            .iter()
            .filter(|v| mots.contains(&v["status"].as_str().unwrap_or_default()));
        bons.count()
    };
    let attend = nombre(&["waiting_for_user"]);
    let cours = nombre(&["running"]);
    let faites = nombre(&["done"]);
    let partielles = nombre(&["nothing_compared", "partly_compared"]);
    let ratees = vues.len() - attend - cours - faites - partielles;
    let averties = vues.iter().filter(|v| !v["warning"].is_null()).count();
    let mut donnees = json!({"all_finished": attend + cours == 0});
    if vues.is_empty() {
        donnees["all_succeeded"] = Value::Null;
        donnees["tasks"] = json!([]);
        donnees["last_finished"] = assistant.suivis.dernieres(connexion, &assistant.moteur);
        return Ok(repondre(
            "No unfinished task. This is NOT a success: read last_finished to learn how your last tasks ended.",
            donnees,
        ));
    }
    let reste = match partielles {
        0 => String::new(),
        n => format!(" {n} finished WITHOUT comparing everything: read not_compared."),
    };
    let texte = match (ratees, attend, cours) {
        (0, 0, 0) if averties > 0 => {
            format!("{faites} done, {averties} with a warning. Read it.{reste}")
        }
        (0, 0, 0) if partielles == 0 => "Everything is done.".to_owned(),
        _ => format!(
            "{faites} done, {ratees} NOT done (refused, expired, cancelled or failed), {attend} waiting for the user, {cours} running.{reste}"
        ),
    };
    donnees["all_succeeded"] = json!(faites == vues.len());
    let montrees = premieres(vues.iter().cloned(), POIDS_MAX - 1500);
    let cachees = vues[montrees.len()..].iter().map(|v| v["task_id"].clone());
    let cachees: Vec<Value> = cachees.collect();
    if !cachees.is_empty() {
        donnees["tasks_not_shown"] = json!({
            "total": cachees.len(),
            "task_ids": premieres(cachees, 800),
        });
    }
    donnees["tasks"] = json!(montrees);
    Ok(repondre(texte, donnees))
}
