use crate::lancement::{demonstration, nom, Arguments};
use coeur::types::{AvancementDossiers, Content, Id, ImageRecue, Tache};
use coeur::{Erreur, Resultat};
use mcp::{Adresse, Assistant, Delais, Ecran, Etat, Niveau, Serveur};
use moteur::{Avance, Moteur, Sortie};
use serde::Deserialize;
use serde_json::json;
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;
use steam::EtatSteam;
use tauri::Config;

const SANS_PERSONNE: Duration = Duration::from_mins(2);

#[derive(Deserialize)]
#[serde(tag = "geste", rename_all = "snake_case")]
enum Geste {
    Lire,
    Regler {
        niveau: Niveau,
        contents: Vec<Id>,
    },
    Repondre {
        cle: u64,
        accord: bool,
        #[serde(default)]
        image: Option<String>,
    },
    Couper,
    Quitter,
}

struct Ecrit;

fn dire(evenement: &str, valeur: impl serde::Serialize) {
    let ligne = json!({"evenement": evenement, "valeur": valeur}).to_string();
    let mut sortie = std::io::stdout().lock();
    let _ = writeln!(sortie, "{ligne}").and_then(|()| sortie.flush());
}

impl Sortie for Ecrit {
    fn steam(&self, _: &EtatSteam) {}
    fn content(&self, _: &Content) {}
    fn image(&self, _: &ImageRecue) {}
    fn avancement_dossiers(&self, _: &AvancementDossiers) {}
    fn tache(&self, tache: &Tache) {
        dire("tache", tache);
    }
    fn taches(&self, _: &[Tache]) {}
    fn avance(&self, _: Avance) {}
    fn lot_fini(&self, _: &str) {}
    fn repos(&self, _: bool) {}
}

impl Ecran for Ecrit {
    fn assistant(&self, etat: &Etat, _: bool) {
        dire("assistant", etat);
    }
}

pub fn tenir(config: &Config, arguments: &Arguments) {
    if let Err(e) = essayer(config, arguments) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn essayer(config: &Config, arguments: &Arguments) -> Resultat<()> {
    let nom = nom(config);
    let dossier = arguments.demo.as_deref().unwrap_or_else(|| "".as_ref());
    let moteur = Moteur::ouvrir(demonstration(dossier, arguments, &nom)?, Arc::new(Ecrit))?;
    let assistant = Assistant::ouvrir(moteur.clone(), nom, Arc::new(Ecrit), Delais::default());
    let serveur = Adresse::de(&config.identifier, Some(dossier))
        .and_then(|adresse| Serveur::ouvrir(assistant.clone(), adresse))
        .map_err(|e| Erreur::inattendu(e.to_string()))?;
    dire("pret", ());
    let mut quitte = false;
    for ligne in std::io::stdin().lines().map_while(Result::ok) {
        match serde_json::from_str(&ligne) {
            Ok(Geste::Lire) => dire("etat", assistant.etat()),
            Ok(Geste::Regler { niveau, contents }) => {
                dire("etat", assistant.regler(niveau, contents)?);
            }
            Ok(Geste::Repondre { cle, accord, image }) => {
                dire("compte", assistant.repondre(cle, accord, image));
            }
            Ok(Geste::Couper) => dire("etat", assistant.couper()?),
            Ok(Geste::Quitter) => {
                quitte = true;
                break;
            }
            Err(e) => dire("erreur", e.to_string()),
        }
    }
    if !quitte {
        std::thread::sleep(SANS_PERSONNE);
    }
    drop(serveur);
    moteur.fermer();
    Ok(())
}
