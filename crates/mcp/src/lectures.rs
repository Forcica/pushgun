mod apercu;
mod controle;
pub mod doublons;
mod verification;

use crate::assistant::{Assistant, Niveau};
use crate::canal::{empreinte, Reponse};
use crate::discret::Dossiers;
use crate::lignes::{paginer, par_modele, premieres, Page, LIGNES_PAR_PAGE, POIDS_MAX};
use crate::soucis::Souci;
use crate::suivis;
use crate::vues;
use coeur::types::{Changement, Content, Id};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use steam::Atelier;

const FIN_DU_JOURNAL: u64 = 256 * 1024;

pub fn lire(
    assistant: &Arc<Assistant>,
    connexion: u64,
    outil: &'static str,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    match outil {
        "get_status" => statut(assistant, connexion, arguments),
        "list_contents" => lister(assistant, arguments),
        "check_contents" => verification::verifier(assistant, connexion, arguments),
        "wait_for_tasks" => verification::attendre(assistant, connexion, arguments),
        "list_changes" => changements(assistant, arguments),
        "preview_file" => apercu::montrer(assistant, arguments),
        "get_history" => historique(assistant, arguments),
        "get_details" => fiche(assistant, arguments),
        "run_checks" => controle::controler(assistant, arguments),
        "find_duplicates" => doublons::trouver(assistant, connexion, arguments),
        "get_log" => journal(assistant, arguments),
        _ => Err(Souci::arguments("Unknown tool.")),
    }
}

// ─── Demandes et réponses ────────────────────────────────────────────────────────────────────────

pub fn lire_arguments<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, Souci> {
    serde_json::from_value(Value::Object(arguments)).map_err(|e| Souci::arguments(e.to_string()))
}

pub fn repondre(texte: impl Into<String>, donnees: Value) -> Reponse {
    Reponse {
        texte: texte.into(),
        donnees,
        ..Reponse::default()
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rien {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Un {
    pub content_id: Id,
}

pub fn content(assistant: &Assistant, id: &str) -> Result<Content, Souci> {
    let mut contents = assistant.moteur.lister_contents().into_iter();
    contents.find(|c| c.id == id).ok_or_else(Souci::inconnu)
}

fn tourner(page: &Page) -> String {
    match (page.numero, page.nombre) {
        (1, 1) => String::new(),
        (ici, toutes) => format!(" Page {ici} of {toutes}: use page to read the others."),
    }
}

// ─── État ────────────────────────────────────────────────────────────────────────────────────────

fn statut(
    assistant: &Assistant,
    connexion: u64,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    let Rien {} = lire_arguments(arguments)?;
    let moteur = &assistant.moteur;
    let steam = moteur.atelier().etat();
    let (niveau, contents) = assistant.niveau_reel(connexion);
    let mut taches = moteur.lister_taches();
    taches.retain(|t| !suivis::est_finie(t));
    let total = taches.len();
    let taches = premieres(taches.iter().map(|t| suivis::une(t, moteur)), 4000);
    let permis = contents.len();
    let contents = premieres(contents.into_iter().map(Value::from), 2000);
    let donnees = json!({
        "app": assistant.nom,
        "version": assistant.version,
        "read_only_mode": moteur.en_lecture(),
        "steam": {"connected": steam.connecte, "problem": steam.raison.map(|r| match r {
            steam::Raison::Ferme => "steam_not_running",
            steam::Raison::HorsLigne => "steam_offline",
            steam::Raison::JeuAbsent => "garrys_mod_not_owned",
        })},
        "permission": match niveau {
            Niveau::Arrete => "off",
            Niveau::Regarder => "look_only",
            Niveau::Demander => "ask_every_time",
            Niveau::Autoriser => "allowed_for_some_content_packs",
        },
        "allowed_without_asking": contents,
        "allowed_without_asking_total": permis,
        "requests_waiting_for_user": assistant.demandes_en_attente(),
        "running_tasks": taches,
        "running_tasks_total": total,
    });
    let texte = match steam.connecte {
        true => "The app is open and connected to Steam.",
        false => {
            "The app is open, but Steam is not connected: nothing can be compared or published."
        }
    };
    Ok(repondre(texte, donnees))
}

fn journal(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Reponse, Souci> {
    use std::io::{Read, Seek, SeekFrom};
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        lines: Option<usize>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let nombre = demande.lines.unwrap_or(50).clamp(1, LIGNES_PAR_PAGE);
    let chemin = assistant.moteur.journal().chemin();
    let lue = fs::File::open(chemin).and_then(|mut fichier| {
        let long = fichier.metadata()?.len();
        fichier.seek(SeekFrom::Start(long.saturating_sub(FIN_DU_JOURNAL)))?;
        let mut octets = Vec::new();
        fichier.take(FIN_DU_JOURNAL).read_to_end(&mut octets)?;
        Ok(octets)
    });
    let octets = lue.map_err(|e| coeur::Erreur::lecture("journal.txt", &e))?;
    let texte = String::from_utf8_lossy(&octets);
    let lignes: Vec<&str> = texte.lines().collect();
    let dossiers = Dossiers::de(&assistant.moteur);
    let dernieres = lignes.iter().rev().take(nombre);
    let dernieres = dernieres.map(|l| Value::from(dossiers.cacher(l)));
    let place = match demande.lines {
        Some(_) => usize::MAX,
        None => POIDS_MAX - 500,
    };
    let mut dernieres = premieres(dernieres, place);
    dernieres.reverse();
    Ok(repondre(
        format!("The last {} lines.", dernieres.len()),
        json!({"lines": dernieres}),
    ))
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

fn lister(assistant: &Arc<Assistant>, arguments: Map<String, Value>) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        #[serde(default)]
        include_new_folders: bool,
        #[serde(default)]
        include_without_folder: bool,
        page: Option<usize>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let contents = assistant.moteur.lister_contents().into_iter();
    let (mut contents, sans): (Vec<Content>, Vec<Content>) =
        contents.partition(|c| c.dossier.is_some());
    let avec = contents.len();
    let mut donnees = json!({
        "with_folder_total": avec,
        "without_folder_total": sans.len(),
    });
    let reste = match sans.len() {
        0 => String::new(),
        n if demande.include_without_folder => format!(" Then {n} without a folder on this PC."),
        n => format!(" {n} more have no folder on this PC: include_without_folder lists them."),
    };
    if demande.include_without_folder {
        contents.extend(sans);
    }
    let vues = contents.iter().map(vues::content).collect();
    let page = paginer(&mut donnees, "content_packs", vues, demande.page, false);
    if demande.include_new_folders {
        donnees["new_folders"] = nouveaux(assistant)?;
    }
    let texte = format!(
        "{avec} content packs with a folder on this PC.{reste}{}",
        tourner(&page)
    );
    Ok(repondre(texte, donnees))
}

fn nouveaux(assistant: &Arc<Assistant>) -> Result<Value, Souci> {
    let moteur = &assistant.moteur;
    let dossiers = moteur.lire_reglages().dossiers;
    let mut retenus = HashMap::new();
    let mut vus = Vec::new();
    for lien in moteur.proposer_liens(&dossiers, None)? {
        let Some(dossier) = lien.dossier.filter(|_| lien.id.is_none() && !lien.ignore) else {
            continue;
        };
        let cle = format!("folder-{:016x}", empreinte(Path::new(&dossier)));
        vus.push(json!({
            "folder_id": cle,
            "folder_name": vues::nom_du_dossier(&dossier),
            "files": lien.fichiers,
            "size_bytes": lien.taille,
            "empty": lien.vide,
        }));
        retenus.insert(cle, dossier);
    }
    assistant.retenir_dossiers(retenus);
    Ok(json!(vus))
}

fn changements(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: Id,
        side: Option<String>,
        kind: Option<String>,
        r#type: Option<String>,
        page: Option<usize>,
        #[serde(default)]
        every_file: bool,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let trouves = assistant.moteur.changements(&content.id)?;
    let en_ligne = match demande.side.as_deref() {
        None | Some("to_publish") => false,
        Some("to_download") => true,
        Some(_) => return Err(Souci::arguments("side must be to_publish or to_download.")),
    };
    let mut fichiers: Vec<Changement> = if en_ligne {
        trouves
            .workshop
            .ok_or_else(|| Souci::from(coeur::Erreur::jamais_compare()))?
    } else {
        trouves.dossier
    };
    fichiers.retain(|c| {
        let genre = demande.kind.as_deref();
        let sorte = demande.r#type.as_deref();
        genre.is_none_or(|g| g == vues::genre(c.genre))
            && sorte.is_none_or(|s| s == vues::type_d_asset(c.type_asset))
    });
    let (ajoutes, modifies, supprimes) = vues::comptes(&fichiers);
    let decoches = match en_ligne {
        true => vec![false; fichiers.len()],
        false => assistant
            .moteur
            .decoches_a_la_main(&content.id, &fichiers)?,
    };
    let fichiers: Vec<(Changement, bool)> = fichiers.into_iter().zip(decoches).collect();
    let seul = |c: &Changement| demande.every_file.then(|| c.chemin.clone());
    let dit = |(c, main): &(Changement, bool)| {
        let etat = (c.genre, c.coche, c.conflit, c.exclu, c.conseil);
        (etat, *main, seul(c))
    };
    let lignes = par_modele(&fichiers, |(c, _)| c.chemin.as_str(), dit);
    let lignes: Vec<Value> = lignes.iter().map(vues::changements).collect();
    let (total, nombre) = (fichiers.len(), lignes.len());
    let mut donnees = json!({
        "content_id": content.id,
        "side": if en_ligne { "to_download" } else { "to_publish" },
        "total": total,
        "added": ajoutes,
        "modified": modifies,
        "removed": supprimes,
        "suggested_note": trouves.note_proposee,
    });
    let page = paginer(
        &mut donnees,
        "files",
        lignes,
        demande.page,
        demande.every_file,
    );
    let modeles = match nombre < total {
        true => format!(" in {nombre} lines: one with extensions is several files of one model"),
        false => String::new(),
    };
    let texte = format!("{total} files{modeles}.{}", tourner(&page));
    Ok(repondre(texte, donnees))
}

fn historique(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Reponse, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: Id,
        page: Option<usize>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let versions = assistant.moteur.historique(&content.id)?;
    let mut donnees = json!({"content_id": content.id, "total": versions.len()});
    let vues = versions.iter().map(vues::version).collect();
    let page = paginer(&mut donnees, "versions", vues, demande.page, false);
    let texte = format!(
        "{} versions, the latest first.{}",
        versions.len(),
        tourner(&page)
    );
    Ok(repondre(texte, donnees))
}

fn fiche(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Reponse, Souci> {
    let demande: Un = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let fiche = assistant.moteur.lire_fiche(&content.id)?;
    Ok(repondre("The Workshop page.", vues::fiche(&fiche)))
}
