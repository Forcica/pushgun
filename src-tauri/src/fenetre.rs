use crate::lancement::{langue_de_windows, nom};
use crate::place::{Ecran, Place};
use coeur::langue::valeurs;
use coeur::types::{AvancementDossiers, Content, ImageRecue, Tache};
use coeur::Langue;
use moteur::{stockage, Avance, Moteur, Sortie};
use parking_lot::Mutex;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;
use steam::{Atelier, EtatSteam};
use tauri::window::{ProgressBarState, ProgressBarStatus};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, RunEvent, UserAttentionType,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const FENETRE: &str = "main";
const INTERFACE_MUETTE: Duration = Duration::from_secs(6);
const ARRET_DU_MOTEUR: Duration = Duration::from_secs(4);
const SANS_STEAM: Duration = Duration::from_mins(2);

pub struct Fenetre {
    app: AppHandle,
    moteur: Mutex<Weak<Moteur>>,
    terminer: AtomicBool,
    montree: AtomicBool,
    en_echec: AtomicBool,
    part: Mutex<Option<(u64, bool)>>,
    place: Mutex<Option<Place>>,
}

// ─── Ouvrir et fermer ────────────────────────────────────────────────────────────────────────────

impl Fenetre {
    pub fn nouvelle(app: AppHandle) -> Arc<Self> {
        Arc::new(Fenetre {
            app,
            moteur: Mutex::default(),
            terminer: AtomicBool::new(false),
            montree: AtomicBool::new(false),
            en_echec: AtomicBool::new(false),
            part: Mutex::default(),
            place: Mutex::default(),
        })
    }

    pub fn brancher(&self, moteur: &Arc<Moteur>) {
        *self.moteur.lock() = Arc::downgrade(moteur);
    }

    pub fn creer(self: &Arc<Self>, web: Option<PathBuf>, lecture: bool) -> tauri::Result<()> {
        let conf = self
            .app
            .config()
            .app
            .windows
            .iter()
            .find(|w| w.label == FENETRE);
        let conf = conf.cloned().unwrap_or_default();
        let titre = match lecture {
            true => {
                let valeurs = valeurs([("nom", nom(self.app.config()).into())]);
                self.langue().phrase("fenetre.titre_lecture", &valeurs)
            }
            false => nom(self.app.config()),
        };
        let mut vue = WebviewWindowBuilder::from_config(&self.app, &conf)?
            .title(titre)
            .initialization_script(include_str!("interface.js"));
        if let Some(web) = web {
            vue = vue.data_directory(web);
        }
        let vue = vue.build()?;
        let lue = self
            .fichier()
            .and_then(|f| stockage::lire::<Place>(&f).ok());
        self.placer(&vue, lue.and_then(stockage::Lecture::bon));
        let fenetre = self.clone();
        std::thread::spawn(move || {
            std::thread::sleep(INTERFACE_MUETTE);
            if !fenetre.montree.load(Ordering::Relaxed) {
                fenetre.montrer();
            }
        });
        Ok(())
    }

    pub fn montrer(&self) {
        self.montree.store(true, Ordering::Relaxed);
        if let Some(vue) = self.vue() {
            let _ = vue.show();
            let _ = vue.unminimize();
            let _ = vue.set_focus();
        }
    }

    pub fn quitter(self: &Arc<Self>, terminer: bool) {
        self.enregistrer_place();
        if let Some(vue) = self.vue() {
            let _ = vue.hide();
        }
        let moteur = self.moteur.lock().upgrade();
        if terminer && moteur.as_ref().is_some_and(|m| m.travaille()) {
            self.terminer.store(true, Ordering::SeqCst);
            if moteur.is_some_and(|m| m.travaille()) {
                return;
            }
        }
        self.partir();
    }

    fn partir(self: &Arc<Self>) {
        let fenetre = self.clone();
        std::thread::spawn(move || {
            fenetre.arreter_le_moteur();
            fenetre.app.exit(0);
        });
    }

    fn arreter_le_moteur(&self) {
        let (app, moteur) = (self.app.clone(), self.moteur.lock().upgrade());
        let (fini, attend) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            crate::assistant::fermer(&app);
            if let Some(moteur) = moteur {
                moteur.fermer();
            }
            let _ = fini.send(());
        });
        let _ = attend.recv_timeout(ARRET_DU_MOTEUR);
    }

    pub fn fermer_le_moteur(&self) {
        self.enregistrer_place();
        if let Some(vue) = self.vue() {
            let _ = vue.hide();
        }
        self.arreter_le_moteur();
    }
}

pub fn evenement(app: &AppHandle, evenement: RunEvent) {
    let Some(fenetre) = app.try_state::<Arc<Fenetre>>() else {
        return;
    };
    match evenement {
        RunEvent::WindowEvent { event, .. } => match event {
            WindowEvent::Resized(_) | WindowEvent::Moved(_) => fenetre.retenir_place(),
            WindowEvent::Focused(true) => fenetre.revenue_au_premier_plan(),
            WindowEvent::Focused(false) => fenetre.enregistrer_place(),
            _ => {}
        },
        RunEvent::Exit => fenetre.enregistrer_place(),
        _ => {}
    }
}

#[cfg(windows)]
pub fn remontrer(app: &AppHandle) {
    if let Some(fenetre) = app.try_state::<Arc<Fenetre>>() {
        fenetre.terminer.store(false, Ordering::SeqCst);
        fenetre.montrer();
    }
}

// ─── Place ───────────────────────────────────────────────────────────────────────────────────────

impl Fenetre {
    fn fichier(&self) -> Option<PathBuf> {
        let moteur = self.moteur.lock().upgrade()?;
        Some(moteur.journal().chemin().with_file_name("fenetre.json"))
    }

    fn placer(&self, vue: &WebviewWindow, gardee: Option<Place>) {
        let ecrans: Vec<Ecran> = vue
            .available_monitors()
            .map_or_default(|liste| liste.iter().map(Ecran::from).collect());
        let place = gardee.and_then(|p| p.dans(&ecrans)).or_else(|| {
            let ecran = vue.primary_monitor().ok().flatten();
            let ecran = ecran
                .as_ref()
                .map(Ecran::from)
                .or(ecrans.first().copied())?;
            let taille = vue.inner_size().ok()?;
            Some(Place::au_milieu(ecran, taille.width, taille.height))
        });
        if let Some(place) = place {
            let _ = vue.set_size(PhysicalSize::new(place.largeur, place.hauteur));
            let _ = vue.set_position(PhysicalPosition::new(place.x, place.y));
            *self.place.lock() = Some(place);
        }
        if gardee.is_some_and(|p| p.agrandie) {
            let _ = vue.maximize();
        }
    }

    fn retenir_place(&self) {
        let Some(vue) = self.vue() else {
            return;
        };
        if vue.is_minimized().unwrap_or(true) || !vue.is_visible().unwrap_or(false) {
            return;
        }
        let agrandie = vue.is_maximized().unwrap_or(false);
        let mut place = self.place.lock();
        if agrandie {
            if let Some(place) = place.as_mut() {
                place.agrandie = true;
                return;
            }
        }
        if let (Ok(coin), Ok(taille)) = (vue.outer_position(), vue.inner_size()) {
            *place = Some(Place {
                x: coin.x,
                y: coin.y,
                largeur: taille.width,
                hauteur: taille.height,
                agrandie,
            });
        }
    }

    fn enregistrer_place(&self) {
        let place = *self.place.lock();
        if let (Some(fichier), Some(place)) = (self.fichier(), place) {
            let _ = stockage::ecrire(&fichier, &place);
        }
    }

    // ─── Dire ────────────────────────────────────────────────────────────────────────────────────

    fn vue(&self) -> Option<WebviewWindow> {
        self.app.get_webview_window(FENETRE)
    }

    pub fn langue(&self) -> Langue {
        let moteur = self.moteur.lock().upgrade();
        moteur.map_or_else(langue_de_windows, |m| m.langue())
    }

    pub fn dire<T: Serialize + Clone>(&self, nom: &str, valeur: T) {
        if let Err(e) = self.app.emit_to(FENETRE, nom, valeur) {
            if let Some(moteur) = self.moteur.lock().upgrade() {
                moteur.journal().erreur(format!("event {nom}: {e}"));
            }
        }
    }

    fn barre(&self, status: ProgressBarStatus, progress: Option<u64>) {
        if let Some(vue) = self.vue() {
            let _ = vue.set_progress_bar(ProgressBarState {
                status: Some(status),
                progress,
            });
        }
    }

    fn est_devant(&self) -> bool {
        self.vue()
            .is_some_and(|v| v.is_visible().unwrap_or(false) && v.is_focused().unwrap_or(false))
    }

    fn revenue_au_premier_plan(&self) {
        if self.en_echec.swap(false, Ordering::Relaxed) {
            self.barre(ProgressBarStatus::None, None);
        }
    }
}

#[cfg(windows)]
fn notifier(app: &AppHandle, texte: &str) {
    crate::windows::notifier(app, texte);
}

#[cfg(not(windows))]
fn notifier(_: &AppHandle, _: &str) {}

impl Sortie for Fenetre {
    fn avancement_dossiers(&self, avancement: &AvancementDossiers) {
        self.dire("avancement_dossiers", avancement);
    }

    fn image(&self, image: &ImageRecue) {
        self.dire("image", image);
    }

    fn steam(&self, etat: &EtatSteam) {
        self.dire("steam", etat);
        if etat.connecte || !self.terminer.load(Ordering::SeqCst) {
            return;
        }
        let app = self.app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(SANS_STEAM);
            let Some(fenetre) = app.try_state::<Arc<Fenetre>>() else {
                return;
            };
            let moteur = fenetre.moteur.lock().upgrade();
            let absent = moteur.is_some_and(|m| !m.atelier().etat().connecte);
            if absent && fenetre.terminer.swap(false, Ordering::SeqCst) {
                fenetre.montrer();
            }
        });
    }

    fn content(&self, content: &Content) {
        self.dire("content", content);
    }

    fn tache(&self, tache: &Tache) {
        self.dire("tache", tache);
    }

    fn taches(&self, taches: &[Tache]) {
        self.dire("taches", taches);
    }

    fn avance(&self, avance: Avance) {
        let nouvelle = match avance {
            Avance::EnCours { part, echec } => Some(((part * 100.0).round() as u64, echec)),
            _ => None,
        };
        if std::mem::replace(&mut *self.part.lock(), nouvelle) == nouvelle && nouvelle.is_some() {
            return;
        }
        match (avance, nouvelle) {
            (_, Some((part, echec))) => {
                let couleur = if echec {
                    ProgressBarStatus::Error
                } else {
                    ProgressBarStatus::Normal
                };
                self.barre(couleur, Some(part.min(100)));
            }
            (Avance::Echec, None) if !self.est_devant() => {
                self.en_echec.store(true, Ordering::Relaxed);
                self.barre(ProgressBarStatus::Error, Some(100));
            }
            _ => self.barre(ProgressBarStatus::None, None),
        }
    }

    fn lot_fini(&self, texte: &str) {
        if !self.est_devant() {
            notifier(&self.app, texte);
        }
    }

    fn repos(&self, a_voir: bool) {
        if !self.terminer.swap(false, Ordering::SeqCst) {
            return;
        }
        let Some(fenetre) = self.app.try_state::<Arc<Fenetre>>() else {
            return;
        };
        if a_voir {
            if let Some(vue) = self.vue() {
                self.dire("montrer_envois", ());
                let _ = vue.show();
                let _ = vue.request_user_attention(Some(UserAttentionType::Critical));
            }
        } else {
            fenetre.partir();
        }
    }
}

impl mcp::Ecran for Fenetre {
    fn assistant(&self, etat: &mcp::Etat, nouvelle: bool) {
        self.dire("assistant", etat);
        let Some(demande) = etat.demande.as_ref().filter(|_| nouvelle) else {
            return;
        };
        if self.est_devant() {
            return;
        }
        if let Some(vue) = self.vue() {
            let cachee = !vue.is_visible().unwrap_or(true);
            if cachee && self.montree.load(Ordering::Relaxed) {
                self.terminer.store(false, Ordering::SeqCst);
                let _ = vue.show();
            }
            let _ = vue.request_user_attention(Some(UserAttentionType::Informational));
        }
        let nom = valeurs([("nom", demande.nom.as_str().into())]);
        notifier(&self.app, &self.langue().phrase("assistant.attend", &nom));
    }
}
