use super::bascule::Place;
use super::{MiseAJour, MisesAJour, Outil, Source};
use crate::commandes::ouvrir_lien;
use crate::fenetre::Fenetre;
use crate::lancement::{nom, VERIFIER};
use coeur::{Erreur, Resultat};
use mcp::Assistant;
use moteur::Moteur;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Error, Update};

const PATIENCE: Duration = Duration::from_secs(60);

struct Vrai {
    app: AppHandle,
    moteur: Arc<Moteur>,
    assistant: Arc<Assistant>,
    fenetre: Arc<Fenetre>,
}

pub fn ouvrir(app: &AppHandle, moteur: &Arc<Moteur>, fenetre: &Arc<Fenetre>, place: Option<Place>) {
    if !cfg!(windows) {
        return;
    }
    let Some(source) = Source::de(app.config()) else {
        return;
    };
    let Some(assistant) = app.try_state::<Arc<Assistant>>() else {
        return;
    };
    let outil = Arc::new(Vrai {
        app: app.clone(),
        moteur: moteur.clone(),
        assistant: assistant.inner().clone(),
        fenetre: fenetre.clone(),
    });
    let journal = moteur.journal();
    let donnees = journal.chemin().parent().unwrap_or(journal.chemin());
    let genre = match place {
        Some(_) => "portable",
        None => "installed",
    };
    match MisesAJour::ouvrir(app, source, outil, donnees, place) {
        Ok(mises_a_jour) => {
            journal.note(format!("updates: {genre} version"));
            mises_a_jour.veiller();
            app.manage(mises_a_jour);
        }
        Err(e) => journal.erreur(format!("updates: {e}")),
    }
}

pub fn place(app: &AppHandle) -> Option<Place> {
    let nom = nom(app.config());
    #[cfg(windows)]
    if crate::windows::est_installe(&nom) {
        return None;
    }
    Place::de(&std::env::current_exe().ok()?, &nom)
}

impl Vrai {
    fn sans_demande(&self) -> Resultat<()> {
        match self.assistant.demandes_en_attente() {
            0 => Ok(()),
            _ => Err(Erreur::simple("maj_demande")),
        }
    }
}

impl Outil for Vrai {
    fn dire(&self, etat: &MiseAJour) {
        self.fenetre.dire("mise_a_jour", etat);
    }

    fn cherche_seul(&self) -> bool {
        self.moteur.lire_reglages().cherche_maj
    }

    fn verifier_le_calme(&self) -> Resultat<()> {
        self.se_retirer()?;
        self.revenir();
        Ok(())
    }

    fn se_retirer(&self) -> Resultat<()> {
        self.sans_demande()?;
        self.moteur.se_retirer()?;
        self.sans_demande().inspect_err(|_| self.revenir())
    }

    fn revenir(&self) {
        self.moteur.revenir();
    }

    fn installer(&self, mise_a_jour: &Update, octets: &[u8]) -> Error {
        self.fenetre.fermer_le_moteur();
        #[cfg(windows)]
        return match mise_a_jour.install(octets) {
            Ok(()) => Error::UnsupportedOs,
            Err(e) => e,
        };
        #[cfg(not(windows))]
        {
            let _ = (mise_a_jour, octets);
            Error::UnsupportedOs
        }
    }

    fn se_lance(&self, programme: &Path) -> bool {
        let lance = Command::new(programme)
            .arg(VERIFIER)
            .current_dir(std::env::temp_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut lance) = lance else {
            return false;
        };
        let fin = Instant::now() + PATIENCE;
        while Instant::now() < fin {
            match lance.try_wait() {
                Ok(Some(etat)) => return etat.success(),
                Ok(None) => std::thread::sleep(Duration::from_millis(50)),
                Err(_) => break,
            }
        }
        let _ = lance.kill();
        let _ = lance.wait();
        false
    }

    fn rouvrir(&self) {
        self.fenetre.fermer_le_moteur();
        self.app.restart();
    }

    fn ouvrir_la_page(&self, page: &str) {
        if let Err(e) = ouvrir_lien(&self.app, page) {
            self.noter(format!("update page: {e}"));
        }
    }

    fn noter(&self, message: String) {
        self.moteur.journal().note(message);
    }
}

fn la_fonction(app: &AppHandle) -> Resultat<Arc<MisesAJour>> {
    let connue = app.try_state::<Arc<MisesAJour>>();
    let connue = connue.map(|m| m.inner().clone());
    connue.ok_or_else(|| Erreur::inattendu("updates are not set up in this build"))
}

#[tauri::command]
pub async fn lire_mise_a_jour(app: AppHandle) -> Resultat<Option<MiseAJour>> {
    Ok(la_fonction(&app).ok().map(|m| m.etat()))
}

#[tauri::command]
pub async fn chercher_mise_a_jour(app: AppHandle) -> Resultat<MiseAJour> {
    la_fonction(&app)?.chercher().await
}

#[tauri::command]
pub async fn installer_mise_a_jour(app: AppHandle) -> Resultat<()> {
    la_fonction(&app)?.installer().await
}

#[tauri::command]
pub async fn ouvrir_page_mise_a_jour(app: AppHandle) -> Resultat<()> {
    ouvrir_lien(&app, &la_fonction(&app)?.source.page())
}
