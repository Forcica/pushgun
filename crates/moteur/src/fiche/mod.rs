mod en_ligne;
mod etat;

pub use en_ligne::{EnLigneConnu, GmaConnu, VersionEnLigne};

use crate::doublons::{Montres, Recherche};
use crate::lectures::Lectures;
use crate::publier::Suspens;
use crate::reglages::Lien;
use crate::{noms, stockage};
use coeur::comparer::{Comparaison, Options};
use coeur::etat::{Base, Cochage};
use coeur::parcours::{inventorier_depuis, parcourir, Cache, Inventaire, Parcours};
use coeur::recuperer::{reprendre, reprise_en_attente, Reprise};
use coeur::sauvegardes::Sauvegardes;
use coeur::types::{Content, Etat, Id};
use coeur::version::Marque;
use coeur::vignettes::Texture;
use coeur::{Erreur, Resultat, Suivi};
use etat::content_neuf;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::Droit;

pub const ATTENTE_DU_DOSSIER: Duration = Duration::from_secs(20);
const FRAIS: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DossierVu {
    pub chemin: String,
    pub k: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Garde {
    pub vu: Option<Content>,
    pub en_ligne: Option<EnLigneConnu>,
    pub gma: Option<GmaConnu>,
    pub ancien_gma: Option<GmaConnu>,
    pub dossier_vu: Option<DossierVu>,
    pub refus: BTreeMap<String, Option<Droit>>,
    pub vignettes: VignettesGardees,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct VignettesGardees {
    pub choisies: Vec<Texture>,
    pub ecartees: Vec<Texture>,
}

impl VignettesGardees {
    pub fn chemins(&self) -> Vec<String> {
        self.choisies.iter().map(|t| t.chemin.clone()).collect()
    }
}

#[derive(Default)]
pub struct Etabli {
    cache: Option<Cache>,
    pub tour: u64,
}

pub struct Fiche {
    pub id: Id,
    pub item: steam::Id,
    page: AtomicU64,
    donnees: PathBuf,
    pub travail: Mutex<Etabli>,
    ecrit: Mutex<Garde>,
    pub etat: Mutex<EtatFiche>,
    pub recherche: Mutex<Recherche>,
    pub doublons_montres: Mutex<Montres>,
    pub annonce: Mutex<()>,
}

pub struct EtatFiche {
    pub lien: Lien,
    pub lien_confirme: bool,
    pub cochage: Cochage,
    pub base: Option<Arc<Base>>,
    pub vue: Option<Arc<Base>>,
    pub garde: Garde,
    pub inventaire: Option<(Instant, Arc<Inventaire>)>,
    pub comparaison: Option<Arc<Comparee>>,
    pub content: Content,
    pub verifie: bool,
    pub suspens: Option<Suspens>,
    pub en_creation: bool,
    pub modifie_ici: Option<u64>,
    pub a_regarder: Option<Vec<Texture>>,
}

#[derive(Clone)]
pub struct Comparee {
    pub comparaison: Comparaison,
    pub en_ligne: Option<VersionEnLigne>,
}

impl Deref for Comparee {
    type Target = Comparaison;

    fn deref(&self) -> &Comparaison {
        &self.comparaison
    }
}

pub enum Lu {
    Complet(Arc<Inventaire>),
    Survole(Arc<Parcours>),
}

pub struct Contexte {
    pub options: Options,
    pub image: Option<String>,
    pub steam_id: Option<u64>,
    pub horloge_sure: bool,
}

impl Fiche {
    pub fn ouvrir(donnees: PathBuf, item: steam::Id, lien: Lien, confirme: bool) -> Resultat<Self> {
        let garde: Garde = stockage::lire(&donnees.join("etat.json"))?
            .bon()
            .unwrap_or_default();
        let cochage: Cochage = stockage::lire(&donnees.join("cochage.json"))?
            .bon()
            .unwrap_or_default();
        let auteurs = stockage::lire(&donnees.join("cochage_auteurs.json"))?;
        let cochage = cochage.avec_auteurs(auteurs.bon().unwrap_or_default());
        let base = lire_base(&donnees.join("base.json"))?;
        let vue = lire_base(&donnees.join("en_ligne.json"))?;
        let content = garde.vu.clone().unwrap_or_else(|| {
            let neuf = content_neuf(&lien, garde.en_ligne.as_ref());
            match &base {
                Some(base) => Content {
                    etat: Etat::AJour,
                    a_recuperer: Some(0),
                    base_version: Some(base.version),
                    version_en_ligne: Some(base.version),
                    date: Some(base.maj_le),
                    ..neuf
                },
                None => neuf,
            }
        });
        let content = Content {
            dossier_nom: Some(noms::nom_du_dossier(Path::new(&lien.dossier))),
            ..content
        };
        let modifie_ici = content.modifie_ici;
        Ok(Fiche {
            id: lien.id.clone(),
            item,
            page: AtomicU64::new(0),
            recherche: Mutex::new(Recherche::ouvrir(&donnees)?),
            doublons_montres: Mutex::default(),
            annonce: Mutex::default(),
            donnees,
            travail: Mutex::default(),
            ecrit: Mutex::new(garde.clone()),
            etat: Mutex::new(EtatFiche {
                lien,
                lien_confirme: confirme,
                cochage,
                base,
                vue,
                garde,
                inventaire: None,
                comparaison: None,
                content,
                verifie: false,
                suspens: None,
                en_creation: false,
                modifie_ici,
                a_regarder: None,
            }),
        })
    }

    pub fn retenir_page(&self, demande: u64) -> bool {
        self.page.fetch_max(demande, Ordering::SeqCst) <= demande
    }

    pub fn fichier_base(&self) -> PathBuf {
        self.donnees.join("base.json")
    }

    pub fn donnees(&self) -> &Path {
        &self.donnees
    }

    pub fn inventaire_connu(&self) -> Option<Arc<Inventaire>> {
        let etat = self.etat.lock();
        etat.inventaire.as_ref().map(|(_, i)| i.clone())
    }

    pub fn nom(&self) -> String {
        self.etat.lock().content.nom.clone()
    }

    pub fn dossier(&self) -> PathBuf {
        PathBuf::from(&self.etat.lock().lien.dossier)
    }

    pub fn content(&self) -> Content {
        self.etat.lock().content.clone()
    }

    pub fn effacer(&self) {
        let _ = fs::remove_dir_all(&self.donnees);
    }

    // ─── Lire le dossier ─────────────────────────────────────────────────────────────────────────

    pub fn reprendre(&self, sauvegardes: Option<&Sauvegardes>) -> Resultat<Reprise> {
        let Some(sauvegardes) = sauvegardes else {
            return if reprise_en_attente(&self.dossier()) {
                Err(Erreur::simple("reprise_en_attente"))
            } else {
                Ok(Reprise::Rien)
            };
        };
        let base = self.fichier_base();
        let reprise = reprendre(&self.dossier(), sauvegardes, &base)?;
        if reprise != Reprise::Rien {
            let base = lire_base(&base)?;
            self.etat.lock().base = base;
        }
        Ok(reprise)
    }

    pub fn lire(
        &self,
        etabli: &mut Etabli,
        sauvegardes: Option<&Sauvegardes>,
        lectures: &Lectures,
        suivi: Suivi,
    ) -> Resultat<Lu> {
        etabli.tour += 1;
        self.reprendre(sauvegardes)?;
        let (dossier, connu) = {
            let etat = self.etat.lock();
            let connu = etat.base.is_some() || etat.liste_en_ligne().is_some();
            (PathBuf::from(&etat.lien.dossier), connu)
        };
        let parcours = lectures.parcourir(&dossier)?;
        if connu {
            let parcours = Arc::unwrap_or_clone(parcours);
            return self
                .inventorier_depuis(etabli, &dossier, parcours, suivi)
                .map(Lu::Complet);
        }
        if let Some(probleme) = parcours.problemes.first() {
            return Err(probleme.clone());
        }
        self.etat.lock().inventaire = None;
        Ok(Lu::Survole(parcours))
    }

    pub fn inventorier(
        &self,
        etabli: &mut Etabli,
        dossier: &Path,
        suivi: Suivi,
    ) -> Resultat<Arc<Inventaire>> {
        self.inventorier_depuis(etabli, dossier, parcourir(dossier)?, suivi)
    }

    fn inventorier_depuis(
        &self,
        etabli: &mut Etabli,
        dossier: &Path,
        parcours: Parcours,
        suivi: Suivi,
    ) -> Resultat<Arc<Inventaire>> {
        etabli.tour += 1;
        let cache = etabli
            .cache
            .get_or_insert_with(|| Cache::ouvrir(&self.donnees.join("cache.json"), dossier));
        let inventaire = Arc::new(inventorier_depuis(parcours, cache, suivi)?);
        let _ = cache.enregistrer();
        self.etat.lock().inventaire = Some((Instant::now(), inventaire.clone()));
        Ok(inventaire)
    }

    pub fn est_frais(&self) -> bool {
        let etat = self.etat.lock();
        etat.inventaire
            .as_ref()
            .is_some_and(|(quand, _)| quand.elapsed() < FRAIS)
    }

    pub fn derniere_comparaison(&self) -> Option<(Arc<Inventaire>, Arc<Comparee>)> {
        let etat = self.etat.lock();
        let (_, inventaire) = etat.inventaire.as_ref()?;
        Some((inventaire.clone(), etat.comparaison.clone()?))
    }

    pub fn oublier_empreintes(&self, etabli: &mut Etabli) {
        if let Some(cache) = etabli.cache.as_mut() {
            cache.vider();
        }
        self.etat.lock().inventaire = None;
    }

    pub fn changer_dossier(&self, dossier: &Path, titre: Option<&str>, confirme: bool) {
        let mut etabli = self.travail.lock();
        etabli.cache = None;
        etabli.tour += 1;
        let mut etat = self.etat.lock();
        etat.lien.dossier = dossier.display().to_string();
        etat.lien_confirme = confirme;
        if let Some(titre) = titre {
            etat.lien.titre = titre.to_owned();
        }
        etat.inventaire = None;
        etat.comparaison = None;
    }

    // ─── Garder pour la prochaine ouverture ──────────────────────────────────────────────────────

    pub fn enregistrer(&self) -> Resultat<()> {
        let (garde, vue) = {
            let mut etat = self.etat.lock();
            if etat.base_a_jour() {
                etat.vue = None;
            }
            etat.garde.vu = Some(etat.content.clone());
            (etat.garde.clone(), etat.vue.clone())
        };
        let mut ecrit = self.ecrit.lock();
        if *ecrit != garde {
            stockage::ecrire(&self.donnees.join("etat.json"), &garde)?;
            *ecrit = garde;
        }
        drop(ecrit);
        let fichier = self.donnees.join("en_ligne.json");
        match vue {
            Some(vue) if lire_repere(&fichier) != Some((vue.maj_le, vue.marque.clone())) => {
                vue.enregistrer(&fichier)
            }
            Some(_) => Ok(()),
            None => {
                let _ = fs::remove_file(fichier);
                Ok(())
            }
        }
    }

    pub fn enregistrer_cochage(&self) -> Resultat<()> {
        let cochage = self.etat.lock().cochage.clone();
        let auteurs = self.donnees.join("cochage_auteurs.json");
        if *cochage.auteurs() != Default::default() || auteurs.exists() {
            stockage::ecrire(&auteurs, cochage.auteurs())?;
        }
        stockage::ecrire(&self.donnees.join("cochage.json"), &cochage)
    }
}

fn lire_base(fichier: &Path) -> Resultat<Option<Arc<Base>>> {
    match Base::lire(fichier) {
        Ok(base) => Ok(base.map(Arc::new)),
        Err(e) if e.est("suivi_abime") => {
            let _ = fs::rename(fichier, fichier.with_extension("abime"));
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

fn lire_repere(fichier: &Path) -> Option<(u64, Option<Marque>)> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Repere {
        maj_le: u64,
        marque: Option<Marque>,
    }
    serde_json::from_slice::<Repere>(&fs::read(fichier).ok()?)
        .ok()
        .map(|r| (r.maj_le, r.marque))
}
