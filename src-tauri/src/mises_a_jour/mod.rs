pub mod bascule;
pub mod branchement;

use bascule::Place;
use coeur::langue::valeurs;
use coeur::{Erreur, Resultat};
use moteur::{maintenant, stockage};
use parking_lot::Mutex;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{Config, Manager, Runtime};
use tauri_plugin_updater::{Error, Update, Updater, UpdaterExt};
use url::Url;

const AVANT_LA_PREMIERE: Duration = Duration::from_secs(10);
const ENTRE_DEUX_RECHERCHES: Duration = Duration::from_hours(24);
const SILENCE_DU_RESEAU: Duration = Duration::from_secs(30);
const ENTRE_DEUX_NOUVELLES: Duration = Duration::from_millis(100);
const FICHIER: &str = "mise_a_jour.json";

// ─── Où chercher ─────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    depot: String,
}

impl Source {
    pub fn de(config: &Config) -> Option<Self> {
        let reglee = config.plugins.0.get("updater")?;
        let texte = |cle: &str| reglee.get(cle)?.as_str().map(str::trim);
        let depot = texte("depot")?.trim_end_matches('/');
        let cle = texte("pubkey")?;
        (!depot.is_empty() && !cle.is_empty()).then(|| Source {
            depot: depot.to_owned(),
        })
    }

    pub fn page(&self) -> String {
        format!("{}/releases/latest", self.depot)
    }

    fn fiche(&self) -> Result<Url, url::ParseError> {
        format!("{}/releases/latest/download/latest.json", self.depot).parse()
    }
}

// ─── Ce que voit l'écran ─────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseMaj {
    Rien,
    Recherche,
    AJour,
    Disponible,
    Telechargement,
    Installation,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MiseAJour {
    phase: PhaseMaj,
    portable: bool,
    version: Option<String>,
    notes: Option<String>,
    date: Option<i64>,
    fait: u64,
    total: Option<u64>,
    verifie_le: Option<u64>,
    faite: Option<String>,
    ratee: Option<Erreur>,
}

#[derive(Serialize, Deserialize)]
struct Marque {
    version: String,
}

// ─── Chercher et installer ───────────────────────────────────────────────────────────────────────

pub trait Outil: Send + Sync {
    fn dire(&self, etat: &MiseAJour);
    fn cherche_seul(&self) -> bool;
    fn verifier_le_calme(&self) -> Resultat<()>;
    fn se_retirer(&self) -> Resultat<()>;
    fn revenir(&self);
    fn installer(&self, mise_a_jour: &Update, octets: &[u8]) -> Error;
    fn se_lance(&self, programme: &Path) -> bool;
    fn rouvrir(&self);
    fn ouvrir_la_page(&self, page: &str);
    fn noter(&self, message: String);
}

#[derive(Clone)]
struct Trouvee {
    mise_a_jour: Update,
    octets: Option<Arc<Vec<u8>>>,
}

pub struct MisesAJour {
    pub source: Source,
    chercheur: Updater,
    outil: Arc<dyn Outil>,
    marque: PathBuf,
    ici: String,
    etat: Mutex<MiseAJour>,
    trouvee: Mutex<Option<Trouvee>>,
    place: Option<Place>,
}

impl MisesAJour {
    pub fn ouvrir<R: Runtime>(
        app: &impl Manager<R>,
        source: Source,
        outil: Arc<dyn Outil>,
        donnees: &Path,
        place: Option<Place>,
    ) -> Result<Arc<Self>, Error> {
        let chercheur = app
            .updater_builder()
            .endpoints(vec![source.fiche()?])?
            .target(match place {
                Some(_) => "windows-x86_64-portable",
                None => "windows-x86_64",
            })
            .configure_client(|client| {
                client
                    .connect_timeout(SILENCE_DU_RESEAU)
                    .read_timeout(SILENCE_DU_RESEAU)
            })
            .build()?;
        let marque = donnees.join(FICHIER);
        let tentee = stockage::lire::<Marque>(&marque).ok();
        let tentee = tentee.and_then(stockage::Lecture::bon).map(|m| m.version);
        let _ = std::fs::remove_file(&marque);
        let ici = app.package_info().version.to_string();
        let (faite, ratee) = match tentee {
            Some(version) if version == ici => (Some(version), None),
            Some(version) => (None, Some(ratee(&version))),
            None => (None, None),
        };
        Ok(Arc::new(MisesAJour {
            source,
            chercheur,
            outil,
            marque,
            etat: Mutex::new(MiseAJour {
                phase: PhaseMaj::Rien,
                portable: place.is_some(),
                version: None,
                notes: None,
                date: None,
                fait: 0,
                total: None,
                verifie_le: None,
                faite,
                ratee,
            }),
            trouvee: Mutex::default(),
            ici,
            place,
        }))
    }

    pub fn veiller(self: &Arc<Self>) {
        let veille = Arc::downgrade(self);
        std::thread::spawn(move || {
            let mut attente = AVANT_LA_PREMIERE;
            loop {
                std::thread::sleep(attente);
                attente = ENTRE_DEUX_RECHERCHES;
                let Some(moi) = veille.upgrade() else {
                    return;
                };
                moi.ranger();
                moi.chercher_seul();
            }
        });
    }

    fn ranger(&self) {
        let etat = self.etat.lock();
        let echange = matches!(
            etat.phase,
            PhaseMaj::Telechargement | PhaseMaj::Installation
        );
        if let Some(place) = self.place.as_ref().filter(|_| !echange) {
            place.ranger(&self.ici);
        }
    }

    fn chercher_seul(&self) {
        if self.outil.cherche_seul() {
            let _ = tauri::async_runtime::block_on(self.chercher());
        }
    }

    pub fn etat(&self) -> MiseAJour {
        self.etat.lock().clone()
    }

    fn changer(&self, changement: impl FnOnce(&mut MiseAJour)) {
        let mut etat = self.etat.lock();
        changement(&mut etat);
        self.outil.dire(&etat);
    }

    fn commencer(&self, phase: PhaseMaj) -> Option<PhaseMaj> {
        let mut etat = self.etat.lock();
        let occupe = matches!(
            etat.phase,
            PhaseMaj::Recherche | PhaseMaj::Telechargement | PhaseMaj::Installation
        );
        if occupe {
            return None;
        }
        let avant = std::mem::replace(&mut etat.phase, phase);
        etat.fait = 0;
        etat.total = None;
        self.outil.dire(&etat);
        Some(avant)
    }

    pub async fn chercher(&self) -> Resultat<MiseAJour> {
        let Some(avant) = self.commencer(PhaseMaj::Recherche) else {
            return Ok(self.etat());
        };
        match self.chercheur.check().await {
            Ok(trouvee) => {
                let vue = trouvee.clone();
                self.retenir(trouvee);
                self.changer(|etat| {
                    etat.phase = match vue {
                        Some(_) => PhaseMaj::Disponible,
                        None => PhaseMaj::AJour,
                    };
                    etat.date = vue.as_ref().and_then(|v| Some(v.date?.unix_timestamp()));
                    etat.notes = vue.as_ref().and_then(|v| v.body.clone());
                    etat.version = vue.map(|v| v.version);
                    etat.verifie_le = Some(maintenant());
                });
                Ok(self.etat())
            }
            Err(e) => {
                self.outil.noter(format!("update check: {e}"));
                self.changer(|etat| etat.phase = avant);
                Err(Erreur::simple("maj_introuvable").avec_technique(e.to_string()))
            }
        }
    }

    fn retenir(&self, trouvee: Option<Update>) {
        let mut place = self.trouvee.lock();
        let gardee = place.take();
        *place = trouvee.map(|mise_a_jour| {
            let meme = gardee.filter(|g| g.mise_a_jour.signature == mise_a_jour.signature);
            Trouvee {
                octets: meme.and_then(|g| g.octets),
                mise_a_jour,
            }
        });
    }

    pub async fn installer(&self) -> Resultat<()> {
        self.outil.verifier_le_calme()?;
        if let Some(place) = &self.place {
            place.exiger_le_droit().inspect_err(|e| {
                self.outil.noter(format!("update: {e}"));
                if e.est("maj_dossier_protege") {
                    self.outil.ouvrir_la_page(&self.source.page());
                }
            })?;
        }
        let Some(trouvee) = self.trouvee.lock().clone() else {
            return Err(Erreur::inattendu("no update was found yet"));
        };
        if self.commencer(PhaseMaj::Telechargement).is_none() {
            return Ok(());
        }
        self.changer(|etat| etat.ratee = None);
        let resultat = self.aller_au_bout(trouvee).await;
        if let Err(e) = &resultat {
            self.outil.noter(format!("update: {e}"));
            self.changer(|etat| etat.phase = PhaseMaj::Disponible);
        }
        resultat
    }

    async fn aller_au_bout(&self, trouvee: Trouvee) -> Resultat<()> {
        let Trouvee {
            mise_a_jour,
            octets,
        } = trouvee;
        let octets = match octets {
            Some(octets) => octets,
            None => Arc::new(self.telecharger(&mise_a_jour).await?),
        };
        if let Some(trouvee) = self.trouvee.lock().as_mut() {
            trouvee.octets = Some(octets.clone());
        }
        let version = mise_a_jour.version.as_str();
        let prete = self.place.as_ref().map(|place| {
            let se_lance = |programme: &Path| self.outil.se_lance(programme);
            place.preparer(version, &octets, se_lance)
        });
        let prete = prete.transpose()?;
        let marque = Marque {
            version: version.to_owned(),
        };
        let retire = self.outil.se_retirer().and_then(|()| {
            stockage::ecrire(&self.marque, &marque).inspect_err(|_| self.outil.revenir())
        });
        if let Err(e) = retire {
            if let Some(prete) = prete {
                prete.abandonner();
            }
            return Err(e);
        }
        self.changer(|etat| etat.phase = PhaseMaj::Installation);
        self.outil.noter(format!("update: installing {version}"));
        let Some(prete) = prete else {
            let e = self.outil.installer(&mise_a_jour, &octets);
            self.outil.rouvrir();
            return Err(ratee(version).avec_technique(e.to_string()));
        };
        match prete.basculer() {
            Ok(()) => {
                self.outil.rouvrir();
                Ok(())
            }
            Err(e) => {
                let _ = std::fs::remove_file(&self.marque);
                self.outil.revenir();
                Err(ratee(version).avec_technique(e.to_string()))
            }
        }
    }

    async fn telecharger(&self, mise_a_jour: &Update) -> Resultat<Vec<u8>> {
        let mut dit = Instant::now();
        let mut fait = 0;
        let recu = mise_a_jour.download(
            |morceau, total| {
                fait += morceau as u64;
                if dit.elapsed() >= ENTRE_DEUX_NOUVELLES || total == Some(fait) {
                    dit = Instant::now();
                    self.changer(|etat| {
                        etat.fait = fait;
                        etat.total = total;
                    });
                }
            },
            || {},
        );
        recu.await.map_err(|e| refus(&e))
    }
}

fn refus(erreur: &Error) -> Erreur {
    let refus = match erreur {
        Error::Reqwest(_) | Error::Network(_) => Erreur::simple("maj_coupee"),
        Error::SignedVersionMismatch { signed, announced }
            if Version::parse(signed).ok() < Version::parse(announced).ok() =>
        {
            let version = valeurs([("version", signed.as_str().into())]);
            Erreur::nouvelle("maj_ancienne", version)
        }
        _ => Erreur::simple("maj_refusee"),
    };
    refus.avec_technique(erreur.to_string())
}

fn ratee(version: &str) -> Erreur {
    Erreur::nouvelle("maj_ratee", valeurs([("version", version.into())]))
}

#[cfg(test)]
mod tests;
