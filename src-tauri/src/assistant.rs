use crate::fenetre::Fenetre;
use crate::lancement::{nom, relais, Arguments};
use crate::relais::Relais;
use coeur::types::Id;
use coeur::{Erreur, Resultat};
use mcp::{Adresse, Assistant, Delais, Etat, Niveau, Serveur, Traduction};
use moteur::Moteur;
use parking_lot::Mutex;
use std::ffi::OsString;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, Config, Manager, State};

struct Canal(Mutex<Option<Serveur>>);

type EtatAssistant<'a> = State<'a, Arc<Assistant>>;

pub fn ouvrir(app: &AppHandle, moteur: &Arc<Moteur>, fenetre: &Arc<Fenetre>, demo: Option<&Path>) {
    let nom = nom(app.config());
    let assistant = Assistant::ouvrir(moteur.clone(), nom, fenetre.clone(), Delais::default());
    app.manage(assistant.clone());
    let serveur = Adresse::de(&app.config().identifier, demo)
        .and_then(|adresse| Serveur::ouvrir(assistant, adresse));
    match serveur {
        Ok(serveur) => {
            app.manage(Canal(Mutex::new(Some(serveur))));
        }
        Err(e) => moteur.journal().erreur(format!("assistant channel: {e}")),
    }
}

pub fn fermer(app: &AppHandle) {
    if let Some(canal) = app.try_state::<Canal>() {
        *canal.0.lock() = None;
    }
}

pub fn traduire(config: &Config, arguments: &Arguments) {
    let suite: Vec<OsString> = std::env::args_os()
        .skip(1)
        .filter(|a| a != "--mcp")
        .collect();
    let fin = Adresse::de(&config.identifier, arguments.demo.as_deref()).and_then(|adresse| {
        let ici = std::env::current_exe()?;
        let relais = relais(config).map_err(|e| std::io::Error::other(e.to_string()))?;
        if arguments.demo.is_none() {
            std::env::set_current_dir(std::env::temp_dir())?;
        }
        mcp::traduire(Traduction {
            nom: nom(config),
            version: config.version.clone().unwrap_or_default(),
            adresse,
            lecture: arguments.lecture,
            ouvrir: Box::new(move || mcp::lancer(&relais.application(&ici)?, &suite)),
        })
    });
    if let Err(e) = fin {
        eprintln!("{e}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

#[tauri::command]
pub async fn lire_assistant(assistant: EtatAssistant<'_>) -> Resultat<Etat> {
    Ok(assistant.etat())
}

#[tauri::command]
pub async fn regler_assistant(
    assistant: EtatAssistant<'_>,
    niveau: Niveau,
    contents: Vec<Id>,
) -> Resultat<Etat> {
    assistant.regler(niveau, contents)
}

#[tauri::command]
pub async fn couper_assistant(assistant: EtatAssistant<'_>) -> Resultat<Etat> {
    assistant.couper()
}

#[tauri::command]
pub async fn repondre_assistant(
    assistant: EtatAssistant<'_>,
    cle: u64,
    accord: bool,
    image_dessinee: Option<String>,
) -> Resultat<bool> {
    Ok(assistant.inner().repondre(cle, accord, image_dessinee))
}

#[tauri::command]
pub async fn configuration_assistant(app: AppHandle) -> Resultat<String> {
    let relais = relais(app.config())?;
    if let Some(tenu) = app.try_state::<Arc<Relais>>() {
        let tenu = tenu.inner().clone();
        let pose = tauri::async_runtime::spawn_blocking(move || {
            std::env::current_exe().and_then(|ici| tenu.tenir_a_jour(&ici))
        });
        let pose = pose.await.map_err(|e| Erreur::inattendu(e.to_string()))?;
        pose.map_err(|e| Erreur::ecriture(relais.dossier().display().to_string(), &e))?;
    }
    Ok(mcp::configuration(&nom(app.config()), relais.programme()))
}
