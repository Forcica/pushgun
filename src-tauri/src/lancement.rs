use crate::anciens_noms::ANCIENS_NOMS;
use crate::choisies::Choisies;
use crate::fenetre::{self, Fenetre};
use crate::mises_a_jour::bascule::Place;
use crate::mises_a_jour::{self, Source};
use crate::relais::Relais;
use crate::{assistant, commandes, sans_fenetre};
use coeur::{Erreur, Langue, Resultat};
use moteur::demenagement::{demenager, Demenagement, Lieux};
use moteur::effacer::effacer;
use moteur::{demo, stockage, Coffre, Galerie, Moteur, Options, Poste};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use steam::separe::ReglagesSepares;
use steam::{AtelierSepare, Politique};
use tauri::{AppHandle, Config, Manager};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

const LECTURE: &str = "--lecture";

const EFFACER: &str = "--effacer-les-reglages";

const RETIRER: &str = "--retirer-l-assistant";

pub const VERIFIER: &str = "--verifier-le-depart";

const VERSION_D_ESSAI: bool = cfg!(feature = "essai");

// ─── Arguments ───────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
pub struct Arguments {
    pub demo: Option<PathBuf>,
    premier: bool,
    pub lecture: bool,
    mcp: bool,
    sans_fenetre: bool,
}

pub struct EnDemonstration(pub bool);

fn lire_arguments(identifiant: &str) -> Arguments {
    let mut lus = Arguments::default();
    let mut suite = std::env::args_os().skip(1).peekable();
    while let Some(argument) = suite.next() {
        if argument == "--demo" {
            let dossier = suite.next_if(|a| !a.to_string_lossy().starts_with("--"));
            lus.demo = Some(dossier.map_or_else(
                || std::env::temp_dir().join(format!("{identifiant}-demonstration")),
                PathBuf::from,
            ));
        } else if argument == "--premier" {
            lus.premier = true;
        } else if argument == LECTURE {
            lus.lecture = true;
        } else if argument == "--mcp" {
            lus.mcp = true;
        } else if argument == "--sans-fenetre" {
            lus.sans_fenetre = true;
        }
    }
    lus.lecture |= VERSION_D_ESSAI && lus.demo.is_none();
    lus
}

pub fn nom(config: &Config) -> String {
    config.product_name.clone().unwrap_or_default()
}

pub fn langue_de_windows() -> Langue {
    #[cfg(windows)]
    let preferees = crate::windows::langues();
    #[cfg(not(windows))]
    let preferees: Vec<String> = std::env::var("LANG").into_iter().collect();
    Langue::choisir(&preferees)
}

// ─── Lancer ──────────────────────────────────────────────────────────────────────────────────────

pub fn lancer() {
    let contexte = tauri::generate_context!();
    let nom_de_l_outil = nom(contexte.config());
    let seul = |attendu: &str| std::env::args_os().skip(1).eq([attendu]);
    if seul(VERIFIER) {
        return;
    }
    if seul(EFFACER) {
        return finir(effacer_les_reglages(contexte.config()));
    }
    if seul(RETIRER) {
        return finir(retirer_l_assistant(contexte.config()));
    }
    let arguments = lire_arguments(&contexte.config().identifier);
    if let Some(autre) = une_autre_application(contexte.config(), &arguments) {
        let suite: Vec<_> = std::env::args_os().skip(1).collect();
        return finir(mcp::lancer(&autre, &suite).map_err(|e| Erreur::inattendu(e.to_string())));
    }
    if arguments.mcp {
        return assistant::traduire(contexte.config(), &arguments);
    }
    let en_demonstration = arguments.demo.is_some();
    if en_demonstration && arguments.sans_fenetre {
        return sans_fenetre::tenir(contexte.config(), &arguments);
    }
    let mut application = tauri::Builder::default();
    #[cfg(windows)]
    if !en_demonstration {
        let lecture = arguments.lecture;
        application = application.plugin(tauri_plugin_single_instance::init(
            move |app, demandes, _| {
                fenetre::remontrer(app);
                if (VERSION_D_ESSAI || demandes.iter().any(|a| a == LECTURE)) != lecture {
                    dire_l_autre_mode(app, lecture);
                }
            },
        ));
    }
    if !en_demonstration && Source::de(contexte.config()).is_some() {
        application = application.plugin(tauri_plugin_updater::Builder::new().build());
    }
    application = application
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(EnDemonstration(en_demonstration))
        .invoke_handler(commandes::toutes())
        .setup(move |app| {
            #[cfg(windows)]
            crate::windows::declarer(&app.config().identifier, &nom(app.config()));
            Choisies::ecouter(app.handle());
            ouvrir(app.handle(), &arguments);
            Ok(())
        });
    match application.build(contexte) {
        Ok(app) => app.run(fenetre::evenement),
        Err(e) => {
            eprintln!("{nom_de_l_outil} does not start: {e}");
            std::process::exit(1);
        }
    }
}

fn finir(resultat: Resultat<()>) {
    if let Err(e) = resultat {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn effacer_les_reglages(config: &Config) -> Resultat<()> {
    let local = donnees_locales()?;
    effacer(&lieux(&local, &nom(config), &config.identifier))
}

pub fn relais(config: &Config) -> Resultat<Relais> {
    let donnees = donnees_locales()?.join(&config.identifier);
    Ok(Relais::dans(&donnees, &nom(config)))
}

fn retirer_l_assistant(config: &Config) -> Resultat<()> {
    let relais = relais(config)?;
    #[cfg(windows)]
    crate::windows::arreter_les_programmes(relais.dossier());
    let retire = relais.retirer();
    retire.map_err(|e| Erreur::ecriture(relais.dossier().display().to_string(), &e))
}

fn une_autre_application(config: &Config, arguments: &Arguments) -> Option<PathBuf> {
    if arguments.mcp || arguments.demo.is_some() {
        return None;
    }
    let ici = std::env::current_exe().ok()?;
    let relais = relais(config).ok()?;
    if relais.est(&ici) {
        return relais.application(&ici).ok();
    }
    Place::de(&ici, &nom(config))?.secourir()
}

// ─── Ouvrir l'application ────────────────────────────────────────────────────────────────────────

fn ouvrir(app: &AppHandle, arguments: &Arguments) {
    let fenetre = Fenetre::nouvelle(app.clone());
    let demenagement = match &arguments.demo {
        Some(_) => Ok(None),
        None => reprendre_les_donnees(app).map(Some),
    };
    let moteur = demenagement.and_then(|demenagement| {
        let moteur = Moteur::ouvrir(options(app, arguments)?, fenetre.clone())?;
        Ok((moteur, demenagement))
    });
    let (moteur, demenagement) = match moteur {
        Ok(ouverts) => ouverts,
        Err(e) => return refuser(app, &e),
    };
    if let Some(demenagement) = demenagement {
        if let Some(fait) = &demenagement.fait {
            moteur.journal().note(fait);
        }
        app.manage(demenagement);
    }
    noter_les_paniques(&moteur);
    fenetre.brancher(&moteur);
    let lisibles = [
        moteur.dossier_des_apercus(),
        moteur.dossier_des_vignettes(),
        moteur.dossier_des_images().into(),
    ];
    for dossier in lisibles {
        if let Err(e) = app.asset_protocol_scope().allow_directory(&dossier, false) {
            let dossier = dossier.display();
            moteur.journal().erreur(format!("{dossier}: {e}"));
        }
    }
    app.manage(moteur.clone());
    app.manage(fenetre.clone());
    assistant::ouvrir(app, &moteur, &fenetre, arguments.demo.as_deref());
    if arguments.demo.is_none() {
        let place = mises_a_jour::branchement::place(app);
        if let Some(place) = &place {
            place.ranger(&app.package_info().version.to_string());
        }
        mises_a_jour::branchement::ouvrir(app, &moteur, &fenetre, place);
        preparer_le_relais(app, &moteur);
    }
    let web = arguments.demo.as_ref().map(|d| d.join("navigateur"));
    if let Err(e) = fenetre.creer(web, arguments.lecture) {
        moteur.journal().erreur(format!("window: {e}"));
        refuser(app, &Erreur::inattendu(e.to_string()));
    }
}

fn reprendre_les_donnees(app: &AppHandle) -> Resultat<Demenagement> {
    let local = donnees_locales()?;
    let anciens: Vec<Lieux> = ANCIENS_NOMS
        .iter()
        .map(|(nom, identifiant)| lieux(&local, nom, identifiant))
        .collect();
    let config = app.config();
    #[cfg(windows)]
    let _attente = prevenir_si_c_est_long(app);
    demenager(&anciens, &lieux(&local, &nom(config), &config.identifier))
}

#[cfg(windows)]
fn prevenir_si_c_est_long(app: &AppHandle) -> std::sync::mpsc::Sender<()> {
    use std::sync::mpsc::{channel, RecvTimeoutError};
    let (fini, attend) = channel();
    let app = app.clone();
    std::thread::spawn(move || {
        let attente = attend.recv_timeout(Duration::from_secs(2));
        if attente == Err(RecvTimeoutError::Timeout) {
            let valeurs = coeur::langue::valeurs([("nom", nom(app.config()).into())]);
            let texte = langue_connue(&app).phrase("fenetre.reprise", &valeurs);
            crate::windows::notifier(&app, &texte);
        }
    });
    fini
}

fn preparer_le_relais(app: &AppHandle, moteur: &Arc<Moteur>) {
    let Ok(relais) = relais(app.config()) else {
        return;
    };
    let relais = Arc::new(relais);
    app.manage(relais.clone());
    let journal = moteur.journal().clone();
    std::thread::spawn(move || {
        let tenu = std::env::current_exe().and_then(|ici| {
            relais.effacer_les_ecartes_de(&ici);
            relais.tenir_a_jour(&ici)
        });
        if let Err(e) = tenu {
            journal.erreur(format!("assistant program: {e}"));
        }
    });
}

#[cfg(windows)]
fn dire_l_autre_mode(app: &AppHandle, en_lecture: bool) {
    let langue = app
        .try_state::<Arc<Fenetre>>()
        .map_or_else(langue_de_windows, |f| f.langue());
    let (titre, detail) = if en_lecture {
        (
            "fenetre.ouvert_en_lecture.titre",
            "fenetre.ouvert_en_lecture.detail",
        )
    } else {
        (
            "fenetre.ouvert_sans_lecture.titre",
            "fenetre.ouvert_sans_lecture.detail",
        )
    };
    app.dialog()
        .message(langue.simple(detail))
        .title(langue.simple(titre))
        .kind(MessageDialogKind::Warning)
        .show(|_| {});
}

// ─── Réglages du moteur ──────────────────────────────────────────────────────────────────────────

fn options(app: &AppHandle, arguments: &Arguments) -> Resultat<Options> {
    let nom = nom(app.config());
    if let Some(dossier) = &arguments.demo {
        return demonstration(dossier, arguments, &nom);
    }
    let Lieux {
        donnees,
        sauvegardes,
        coffre,
        ..
    } = lieux(&donnees_locales()?, &nom, &app.config().identifier);
    let ancien_outil = app
        .path()
        .data_dir()
        .ok()
        .map(|d| d.join("gmpublisher").join("settings.json"));
    let atelier = AtelierSepare::avec(ReglagesSepares {
        lecture: arguments.lecture,
        ..ReglagesSepares::nouveaux(donnees.join("steam"))
    })
    .map_err(|e| Erreur::inattendu(e.to_string()))?;
    Ok(Options {
        nom,
        langue_systeme: langue_de_windows(),
        galerie: Galerie::Internet,
        adresse: commandes::adresse,
        donnees,
        sauvegardes,
        lecture: arguments.lecture,
        atelier,
        politique: Politique::default(),
        coffre,
        poste: Poste::Discord,
        ancien_outil,
        version: app.package_info().version.to_string(),
        pause: Duration::from_secs(2),
        attente_visible: Duration::from_mins(5),
    })
}

pub fn demonstration(dossier: &Path, arguments: &Arguments, nom: &str) -> Resultat<Options> {
    let modes = demo::Modes {
        premier: arguments.premier,
        lecture: arguments.lecture,
    };
    let rythme = demo::rythme_humain();
    let demonstration = demo::preparer(dossier, modes, rythme, nom, commandes::adresse)?;
    Ok(Options {
        langue_systeme: langue_de_windows(),
        ..demonstration.options
    })
}

fn donnees_locales() -> Resultat<PathBuf> {
    dirs::data_local_dir().ok_or_else(|| Erreur::inattendu("no local data folder"))
}

fn lieux(local: &Path, nom: &str, identifiant: &str) -> Lieux {
    Lieux {
        nom: nom.to_owned(),
        donnees: local.join(identifiant),
        sauvegardes: local.join(moteur::dossier_des_sauvegardes(nom)),
        coffre: coffre(identifiant),
    }
}

fn coffre(identifiant: &str) -> Box<dyn Coffre> {
    #[cfg(windows)]
    let coffre = moteur::CoffreWindows::nouveau(&format!("{identifiant}/webhook-discord"));
    #[cfg(not(windows))]
    let coffre = {
        let _ = identifiant;
        moteur::CoffreEnMemoire::default()
    };
    Box::new(coffre)
}

// ─── En cas de problème ──────────────────────────────────────────────────────────────────────────

fn refuser(app: &AppHandle, erreur: &Erreur) {
    let langue = langue_connue(app);
    let details = [
        Some(erreur.detail(langue)),
        erreur.chemin.clone(),
        erreur.technique.clone(),
    ];
    let message: Vec<String> = details.into_iter().flatten().collect();
    let suite = app.clone();
    app.dialog()
        .message(message.join("\n\n"))
        .title(erreur.titre(langue))
        .kind(MessageDialogKind::Error)
        .show(move |_| suite.exit(1));
}

fn langue_connue(app: &AppHandle) -> Langue {
    let identifiants = std::iter::once(app.config().identifier.as_str())
        .chain(ANCIENS_NOMS.iter().map(|(_, identifiant)| *identifiant));
    let local = dirs::data_local_dir();
    local
        .and_then(|local| {
            let mut dossiers = identifiants.map(|identifiant| local.join(identifiant));
            dossiers.find_map(|donnees| stockage::langue_gardee(&donnees))
        })
        .unwrap_or_else(langue_de_windows)
}

fn noter_les_paniques(moteur: &Arc<Moteur>) {
    let journal = moteur.journal().clone();
    let precedente = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |infos| {
        if coeur::garde::est_garde() {
            journal.erreur(format!("unreadable file, no preview: {infos}"));
        } else {
            journal.erreur(format!("crash: {infos}"));
        }
        precedente(infos);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sources(dossier: &Path, trouvees: &mut Vec<PathBuf>) {
        for entree in fs::read_dir(dossier).unwrap().flatten() {
            let chemin = entree.path();
            if chemin.is_dir() {
                sources(&chemin, trouvees);
            } else if chemin.extension().is_some_and(|e| e == "rs" || e == "toml") {
                trouvees.push(chemin);
            }
        }
    }

    #[test]
    fn un_seul_endroit_pour_le_nom() {
        let ici = Path::new(env!("CARGO_MANIFEST_DIR"));
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let nom = config["productName"].as_str().unwrap().to_lowercase();
        let identifiant = config["identifier"].as_str().unwrap();
        assert_eq!(config["mainBinaryName"], config["productName"]);
        assert!(identifiant.contains(&nom));
        let mut interdits = vec![nom];
        for (ancien, sien) in ANCIENS_NOMS {
            assert_ne!(sien, identifiant);
            interdits.push(ancien.to_lowercase());
        }
        let mut trouvees = vec![ici.join("Cargo.toml")];
        sources(&ici.join("src"), &mut trouvees);
        sources(&ici.join("../crates"), &mut trouvees);
        trouvees.retain(|source| !source.ends_with("src-tauri/src/anciens_noms.rs"));
        assert!(trouvees.len() > 50);
        for source in trouvees {
            let texte = fs::read_to_string(&source).unwrap().to_lowercase();
            for nom in &interdits {
                assert!(!texte.contains(nom), "{nom} dans {}", source.display());
            }
        }
    }
}
