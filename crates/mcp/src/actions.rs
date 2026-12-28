use crate::assistant::{Assistant, Projet, Toujours};
use crate::canal::Reponse;
use crate::discret::{est_trompeur, retrouver};
use crate::gestes::{Action, Geste, Liste};
use crate::lectures::doublons::doublons_de;
use crate::lectures::{content, lire_arguments, repondre, Un};
use crate::outils::NOTE_MAX;
use crate::soucis::Souci;
use crate::vues;
use coeur::regles;
use coeur::types::{
    Changement, Choix, Content, Creation, DemandeEnvoi, Doublon, Garder, ModificationFiche,
    Visibilite,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const RETRAITS_SANS_CLIC_MAX: usize = 20;

pub fn demander(
    assistant: &Arc<Assistant>,
    connexion: u64,
    outil: &'static str,
    arguments: Map<String, Value>,
) -> Result<Reponse, Souci> {
    let projet = match outil {
        "publish" => publier(assistant, arguments),
        "download_latest" => telecharger(assistant, arguments),
        "select_files" => choisir(assistant, arguments),
        "resolve_conflicts" => resoudre(assistant, arguments),
        "remove_duplicates" => retirer_doublons(assistant, arguments),
        "edit_details" => modifier_fiche(assistant, arguments),
        "create_content" => creer(assistant, arguments),
        _ => Err(Souci::arguments("Unknown tool.")),
    }?;
    let suivi = assistant.proposer(connexion, projet)?;
    let vue = assistant.attendre_un_peu(connexion, suivi);
    let texte = match vue["status"].as_str().unwrap_or_default() {
        "waiting_for_user" => "Nothing has happened yet: the user has to approve this in the app. Call wait_for_tasks.",
        "running" => "Started. Call wait_for_tasks to learn how it ends.",
        "done" if !vue["warning"].is_null() => "Sent or done, with a warning. Read it.",
        "done" => "Done.",
        _ => "This did not work. Read the error.",
    };
    let ratee = matches!(
        vue["status"].as_str(),
        Some("failed" | "refused" | "cancelled")
    );
    Ok(Reponse {
        erreur: ratee,
        ..repondre(texte, vue)
    })
}

// ─── Arguments ───────────────────────────────────────────────────────────────────────────────────

fn avec_dossier(assistant: &Assistant, id: &str) -> Result<Content, Souci> {
    let content = content(assistant, id)?;
    if content.dossier.is_some() {
        Ok(content)
    } else {
        Err(Souci::nouveau(
            "no_folder",
            "This content pack has no folder on this PC.",
            "Ask the user to download it once in the app, where they choose its folder.",
        ))
    }
}

fn se_lit(texte: &str, lignes: bool) -> bool {
    let refuse = |c: char| {
        est_trompeur(c) || (c.is_control() && !(lignes && matches!(c, '\n' | '\r' | '\t')))
    };
    let vide = |c: char| c.is_whitespace() || matches!(c, '\u{200c}' | '\u{200d}');
    !texte.chars().any(refuse) && !texte.chars().all(vide)
}

fn note(texte: String) -> Result<String, Souci> {
    let texte = texte.trim().to_owned();
    if texte.chars().count() > NOTE_MAX || !se_lit(&texte, true) {
        Err(Souci::arguments(format!(
            "note must have 1 to {NOTE_MAX} characters, none of them invisible."
        )))
    } else {
        Ok(texte)
    }
}

fn titre(texte: String) -> Result<String, Souci> {
    let texte = texte.trim().to_owned();
    if texte.len() > 128 || !se_lit(&texte, false) {
        Err(Souci::arguments(
            "title must have 1 to 128 bytes, on one line, without invisible characters.",
        ))
    } else {
        Ok(texte)
    }
}

fn visibilite(mot: &str) -> Result<Visibilite, Souci> {
    vues::lire_visibilite(mot).ok_or_else(|| Souci::arguments("Unknown visibility."))
}

fn connus(chemins: &[String], listes: &[&[Changement]]) -> Result<Vec<String>, Souci> {
    let connus = listes.iter().flat_map(|l| l.iter().map(|c| &*c.chemin));
    vrais_chemins(chemins, connus.collect(), "list_changes")
}

fn vrais_chemins(
    dits: &[String],
    connus: HashSet<&str>,
    outil: &str,
) -> Result<Vec<String>, Souci> {
    if dits.is_empty() {
        return Err(Souci::arguments("Give at least one path."));
    }
    let vrai = |dit: &String| match connus.contains(dit.as_str()) {
        true => Some(dit.clone()),
        false => retrouver(dit, connus.iter().copied()).map(str::to_owned),
    };
    dits.iter().map(vrai).collect::<Option<_>>().ok_or_else(|| {
        Souci::nouveau(
            "unknown_path",
            format!("{outil} does not have one of these paths for this content pack."),
            &format!("Call {outil} and use its paths without changing them."),
        )
    })
}

// ─── Publier et télécharger ──────────────────────────────────────────────────────────────────────

fn publier(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: String,
        note: String,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = avec_dossier(assistant, &demande.content_id)?;
    let note = note(demande.note)?;
    let prevu = assistant.moteur.envoi_prevu(&content.id)?;
    let reglages = assistant.moteur.lire_reglages();
    let discord = reglages.discord_actif && reglages.discord_configure;
    let liste = Liste::de(prevu.partent.clone());
    let pertes: Vec<String> = liste.retires().map(str::to_owned).collect();
    let toujours = if trop(assistant, &content.id, "publish", &pertes, prevu.en_ligne) {
        Some(Toujours::Retraits)
    } else {
        (!prevu.recoches.is_empty()).then_some(Toujours::Decoches)
    };
    let mut resume = resume(&liste, prevu.version);
    if !prevu.recoches.is_empty() {
        resume["unselected_by_user"] = json!(prevu.recoches);
    }
    Ok(Projet {
        outil: "publish",
        toujours,
        resume,
        pertes,
        geste: Geste::Publier(
            DemandeEnvoi {
                id: content.id.clone(),
                chemins: None,
                exclure: Vec::new(),
                note: note.clone(),
                discord,
                retraits_confirmes: false,
            },
            prevu.partent,
            prevu.recoches.clone(),
        ),
        action: Action::Publier {
            note,
            discord,
            version: prevu.version,
            recoches: prevu.recoches,
            liste,
        },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

fn telecharger(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    let demande: Un = lire_arguments(arguments)?;
    let content = avec_dossier(assistant, &demande.content_id)?;
    let prevu = assistant.moteur.telechargement_prevu(&content.id)?;
    if prevu.arrivent.is_empty() {
        return Err(Souci::nouveau(
            "nothing_to_download",
            "The folder already has everything that is online.",
            "Nothing to do.",
        ));
    }
    let liste = Liste::de(prevu.arrivent.clone());
    let (outil, dossier) = ("download_latest", prevu.dans_le_dossier);
    let beaucoup = trop(assistant, &content.id, outil, &prevu.perdus, dossier);
    Ok(Projet {
        outil,
        toujours: beaucoup.then_some(Toujours::Effacements),
        resume: resume(&liste, content.version_en_ligne),
        pertes: prevu.perdus,
        geste: Geste::Telecharger(content.id.clone(), prevu.arrivent),
        action: Action::Telecharger {
            version: content.version_en_ligne,
            auteur: content.auteur,
            liste,
        },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

fn trop(
    assistant: &Assistant,
    id: &str,
    outil: &'static str,
    pertes: &[String],
    total: usize,
) -> bool {
    let mut perdus = assistant.deja_perdus(id, outil);
    let total = total + perdus.len();
    perdus.extend(pertes.iter().cloned());
    !pertes.is_empty() && (perdus.len() > RETRAITS_SANS_CLIC_MAX || perdus.len() * 10 > total)
}

fn resume(liste: &Liste, version: Option<u32>) -> Value {
    json!({
        "version": version,
        "added": liste.ajoutes,
        "modified": liste.modifies,
        "removed": liste.supprimes,
        "size_bytes": liste.taille,
    })
}

// ─── Choisir ─────────────────────────────────────────────────────────────────────────────────────

fn choisir(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: String,
        paths: Vec<String>,
        selected: bool,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = avec_dossier(assistant, &demande.content_id)?;
    let changements = assistant.moteur.changements(&content.id)?.dossier;
    let vrais = connus(&demande.paths, &[&changements])?;
    let cles: HashSet<&str> = vrais.iter().map(|c| regles::cle(c)).collect();
    let fichiers: Vec<Changement> = changements
        .into_iter()
        .filter(|c| cles.contains(regles::cle(&c.chemin)))
        .collect();
    let chemins = fichiers.iter().map(|c| c.chemin.clone()).collect();
    Ok(Projet {
        outil: "select_files",
        toujours: None,
        resume: json!({"files": fichiers.len(), "selected": demande.selected}),
        pertes: Vec::new(),
        geste: Geste::Choisir(content.id.clone(), chemins, demande.selected),
        action: Action::Choisir {
            coche: demande.selected,
            fichiers,
        },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

fn resoudre(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Garde {
        Mine,
        Theirs,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Un {
        path: String,
        keep: Garde,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: String,
        choices: Vec<Un>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = avec_dossier(assistant, &demande.content_id)?;
    let changements = assistant.moteur.changements(&content.id)?;
    let en_ligne = changements.workshop.unwrap_or_default();
    let chemins: Vec<String> = demande.choices.iter().map(|c| c.path.clone()).collect();
    let vrais = connus(&chemins, &[&changements.dossier, &en_ligne])?;
    let choix: Vec<Choix> = vrais
        .into_iter()
        .zip(demande.choices)
        .map(|(chemin, c)| Choix {
            chemin,
            garder: match c.keep {
                Garde::Mine => Garder::Mien,
                Garde::Theirs => Garder::Leur,
            },
        })
        .collect();
    let (gardes, prevu) = assistant.moteur.resolution_prevue(&content.id, &choix)?;
    let choisis: HashMap<&str, Garder> = choix
        .iter()
        .map(|c| (regles::cle(&c.chemin), c.garder))
        .collect();
    let choix_de = |c: &Changement| choisis.get(regles::cle(&c.chemin)).copied();
    let montre = [gardes.as_slice(), prevu.as_slice()].concat();
    let (pris, autres): (Vec<_>, Vec<_>) =
        prevu.iter().cloned().partition(|c| choix_de(c).is_some());
    Ok(Projet {
        outil: "resolve_conflicts",
        toujours: Some(Toujours::Choix),
        resume: json!({
            "kept_from_folder": gardes.len(),
            "taken_from_online": pris.len(),
            "other_online_changes": autres.len(),
        }),
        pertes: Vec::new(),
        geste: Geste::Resoudre(content.id.clone(), choix, prevu.len(), montre),
        action: Action::Resoudre {
            version: content.version_en_ligne,
            auteur: content.auteur,
            gardes,
            pris,
            autres,
        },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

fn retirer_doublons(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: String,
        paths: Vec<String>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = avec_dossier(assistant, &demande.content_id)?;
    let (vus, montres) = doublons_de(assistant, &content.id)?;
    let connus = vus.liste.iter().map(|d| &*d.chemin).collect();
    let vrais = vrais_chemins(&demande.paths, connus, "find_duplicates")?;
    let cles: HashSet<&str> = vrais.iter().map(|c| regles::cle(c)).collect();
    let fichiers: Vec<Doublon> = vus
        .liste
        .into_iter()
        .filter(|d| cles.contains(regles::cle(&d.chemin)))
        .collect();
    let taille = fichiers.iter().map(|d| d.taille).sum();
    Ok(Projet {
        outil: "remove_duplicates",
        toujours: Some(Toujours::Doublons),
        resume: json!({
            "files": fichiers.len(),
            "size_bytes": taille,
            "also_online_now": fichiers.iter().filter(|d| d.en_ligne).count(),
        }),
        pertes: Vec::new(),
        geste: Geste::RetirerDoublons(
            content.id.clone(),
            fichiers.iter().map(|d| d.chemin.clone()).collect(),
            montres,
        ),
        action: Action::RetirerDoublons { fichiers, taille },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

// ─── Page ────────────────────────────────────────────────────────────────────────────────────────

fn modifier_fiche(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        content_id: String,
        title: Option<String>,
        tags: Option<Vec<String>>,
        visibility: Option<String>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let content = content(assistant, &demande.content_id)?;
    let avant = assistant.moteur.lire_fiche(&content.id)?;
    let voulue = demande.visibility.as_deref().map(visibilite).transpose()?;
    let bonne = |t: &String| t.len() <= 255 && !t.contains(',') && se_lit(t, false);
    if demande.tags.iter().flatten().any(|t| !bonne(t)) {
        return Err(Souci::arguments(
            "A tag is empty, too long, or has a comma or an invisible character.",
        ));
    }
    let modification = ModificationFiche {
        titre: demande
            .title
            .map(titre)
            .transpose()?
            .filter(|t| *t != avant.titre),
        etiquettes: demande.tags.filter(|t| *t != avant.etiquettes),
        visibilite: voulue.filter(|v| *v != avant.visibilite),
        image: None,
    };
    if modification == ModificationFiche::default() {
        return Err(Souci::nouveau(
            "nothing_to_change",
            "The page already looks like this, or no field was given.",
            "Call get_details to see the page.",
        ));
    }
    Ok(Projet {
        outil: "edit_details",
        toujours: modification.visibilite.map(|_| Toujours::Visibilite),
        resume: json!({
            "title": modification.titre,
            "tags": modification.etiquettes,
            "visibility": modification.visibilite.map(vues::visibilite),
        }),
        pertes: Vec::new(),
        geste: Geste::ModifierFiche(avant.clone(), modification.clone()),
        action: Action::ModifierFiche {
            avant,
            modification,
        },
        id: Some(content.id),
        nom: content.nom,
        image: content.image,
    })
}

fn creer(assistant: &Assistant, arguments: Map<String, Value>) -> Result<Projet, Souci> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Demande {
        folder_id: String,
        title: String,
        note: String,
        visibility: Option<String>,
    }
    let demande: Demande = lire_arguments(arguments)?;
    let dossier = assistant
        .dossier_propose(&demande.folder_id)
        .ok_or_else(|| {
            Souci::nouveau(
                "unknown_folder",
                "No folder has this folder_id.",
                "Call list_contents with include_new_folders set to true.",
            )
        })?;
    let titre = titre(demande.title)?;
    let note = note(demande.note)?;
    let visibilite = match demande.visibility.as_deref() {
        None => Visibilite::Moi,
        Some("friends") => return Err(Souci::arguments("Unknown visibility.")),
        Some(mot) => visibilite(mot)?,
    };
    let prevu = assistant.moteur.creation_prevue(&dossier)?;
    let taille = vues::poids(&prevu);
    Ok(Projet {
        outil: "create_content",
        toujours: Some(Toujours::Creation),
        resume: json!({
            "files": prevu.len(),
            "size_bytes": taille,
            "visibility": vues::visibilite(visibilite),
        }),
        pertes: Vec::new(),
        action: Action::Creer {
            dossier: dossier.clone(),
            visibilite,
            note: note.clone(),
            fichiers: prevu.len(),
            taille,
        },
        geste: Geste::Creer(
            Creation {
                dossier,
                titre: titre.clone(),
                visibilite,
                image: None,
                image_dessinee: None,
                note,
            },
            prevu,
        ),
        id: None,
        nom: titre,
        image: None,
    })
}
