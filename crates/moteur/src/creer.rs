use crate::erreurs::{self, de_steam, Arret};
use crate::fiche::Fiche;
use crate::file::{Annonce, Cle};
use crate::liens::meme_chemin;
use crate::page::{poser_image_dessinee, vers_steam};
use crate::publier::{maintenant, Mesure, Suspens, ESSAIS};
use crate::reglages::Lien;
use crate::{dossier_de, noms, stockage, Moteur};
use coeur::comparer::Options as Comparer;
use coeur::envoi::{composer, Selection};
use coeur::etat::Cochage;
use coeur::parcours::{inventorier, Cache};
use coeur::types::{Creation, Id, Phase, Sens};
use coeur::version::{EnLigne, Metadonnees, Publication as Version};
use coeur::{Erreur, Resultat, Suivi};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};
use std::time::Instant;
use steam::{
    creer_avec_reprises, retrouver_creation, Atelier, Details, ErreurSteam, Etape, PhaseSteam,
};

const PAGES_VIDES: &str = "pages_vides.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageVide {
    pub id: steam::Id,
    pub dossier: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AvantCreation {
    pub compte: Option<u64>,
    pub items: Vec<steam::Id>,
}

#[derive(Default)]
struct Suivie {
    cle: Option<Cle>,
    fiche: Option<Arc<Fiche>>,
}

enum Issue {
    EnLigne(Details),
    Vide(steam::Id),
    Rien,
    AutreCompte,
}

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn creer_content(self: &Arc<Self>, creation: Creation) -> Resultat<Id> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let (reponse, attend) = mpsc::channel();
        self.lancer("creation", move |m| m.creer(&creation, None, &reponse));
        attend
            .recv()
            .unwrap_or_else(|_| Err(Erreur::inattendu("the creation stopped")))
    }

    // ─── Faire ───────────────────────────────────────────────────────────────────────────────────

    pub(crate) fn creer(
        self: &Arc<Self>,
        creation: &Creation,
        cle: Option<Cle>,
        reponse: &mpsc::Sender<Resultat<Id>>,
    ) {
        let suivie = Mutex::new(Suivie { cle, fiche: None });
        let resultat = self.creer_une(creation, &suivie, reponse);
        let Suivie { cle, fiche } = suivie.into_inner();
        match (resultat, cle, fiche) {
            (Ok(erreur), Some(cle), Some(fiche)) => {
                self.chercher_images(&[fiche.item]);
                let annonce = Annonce {
                    id: fiche.id.clone(),
                    nom: fiche.nom(),
                    version: 1,
                    fichiers: fiche.content().fichiers as usize,
                    note: creation.note.clone(),
                    discord: false,
                };
                self.finir(cle, Phase::Fini, erreur, Some(annonce));
            }
            (Ok(_), ..) => {}
            (Err(erreur), cle, fiche) => {
                if let Some(fiche) = fiche {
                    self.fiches.write().remove(&fiche.id);
                    fiche.effacer();
                    self.creations_ratees
                        .lock()
                        .insert(fiche.id.clone(), creation.clone());
                }
                if let Some(cle) = cle {
                    let erreur = match erreur.valeurs.contains_key("page") {
                        true => erreur.clone(),
                        false => erreurs::creation_ratee(erreur.clone(), true, false),
                    };
                    self.finir(cle, Phase::Echec, Some(erreur), None);
                } else {
                    self.journal.erreur(format!("creation: {erreur}"));
                }
                let _ = reponse.send(Err(erreur));
            }
        }
    }

    fn creer_une(
        self: &Arc<Self>,
        creation: &Creation,
        suivie: &Mutex<Suivie>,
        reponse: &mpsc::Sender<Resultat<Id>>,
    ) -> Resultat<Option<Erreur>> {
        let _seul = self.envoi.lock();
        let voulu = noms::chemin_absolu(&creation.dossier)?;
        let retrouvees = self.retrouver_creations()?;
        if let Some(fiche) = retrouvees
            .into_iter()
            .find(|f| meme_chemin(&f.dossier(), &voulu))
        {
            let _ = reponse.send(Ok(fiche.id.clone()));
            let mut suivie = suivie.lock();
            if let Some(cle) = suivie.cle {
                self.file.changer(cle, |t| t.id = fiche.id.clone());
            }
            suivie.fiche = Some(fiche);
            return Ok(None);
        }
        let dossier = self.dossier_a_creer(voulu)?;
        let nom = noms::nom(&creation.titre, &dossier);
        let travail = self.nouveau_travail("creation");
        let dessinee = creation.image_dessinee.as_deref();
        let image = match (&creation.image, dessinee) {
            (Some(choisie), _) => Some(PathBuf::from(choisie)),
            (None, Some(dessinee)) => {
                let posee = poser_image_dessinee(dessinee, &travail);
                Some(posee.inspect_err(|_| self.effacer_travail(&travail))?)
            }
            (None, None) => None,
        };
        let prepare = self.preparer_creation(creation, &dossier, &nom, &travail);
        let suspens = prepare.inspect_err(|_| self.effacer_travail(&travail))?;
        suspens
            .ecrire()
            .inspect_err(|_| self.effacer_travail(&travail))?;

        let demande = steam::Creation {
            titre: suspens.titre.clone(),
            genre: coeur::addons::genre(&suspens.dossier).to_owned(),
            visibilite: vers_steam(creation.visibilite),
            image,
            dossier: travail.join("contenu"),
            note: creation.note.clone(),
            metadonnees: suspens.metadonnees.clone(),
            item: self.page_gardee(&dossier),
        };
        let debut = Instant::now();
        let mesure = Mutex::new(Mesure::default());
        let mut suivi = |etape: Etape| match &etape {
            Etape::Avancement(a) if a.phase == PhaseSteam::Cree => {
                self.page_prete(a.fait, &suspens, suivie);
                let _ = reponse.send(Ok(a.fait.to_string()));
            }
            _ => {
                let suivie = suivie.lock();
                if let (Some(cle), Some(_)) = (suivie.cle, &suivie.fiche) {
                    self.suivre_envoi(cle, &etape, &mesure);
                    self.file.changer(cle, |t| t.annulable = false);
                }
            }
        };
        let avant = suspens.creation.as_ref().map_or(&[][..], |c| &c.items);
        let resultat = creer_avec_reprises(
            &self.atelier,
            &demande,
            avant,
            &self.politique,
            &self.fermeture,
            &mut suivi,
        );
        let publication = match resultat {
            Ok(publication) => publication,
            Err(e) => return Err(self.creation_ratee(&e, suspens, &nom)),
        };
        let id = publication.id;
        if !suivie.lock().fiche.as_ref().is_some_and(|f| f.item == id) {
            self.page_prete(id, &suspens, suivie);
            let _ = reponse.send(Ok(id.to_string()));
        }
        let (cle, fiche) = {
            let suivie = suivie.lock();
            match (suivie.cle, suivie.fiche.clone()) {
                (Some(cle), Some(fiche)) => (cle, fiche),
                _ => return Err(erreurs::inconnu()),
            }
        };
        let envoyes = mesure.into_inner().envoyes;
        self.file.changer(cle, |t| {
            t.envoyes = Some(envoyes);
            t.duree_ms = Some(debut.elapsed().as_millis() as u64);
        });
        fiche.etat.lock().en_creation = false;
        self.enregistrer_lien(Lien {
            id: fiche.id.clone(),
            dossier: suspens.dossier.display().to_string(),
            titre: suspens.titre.clone(),
        })?;
        self.oublier_page(id);
        let suspens = suspens.avec_page(Some(id)).recu(&publication);
        match self.conclure_envoi(cle, &fiche, &suspens, &publication) {
            Ok(erreur) => Ok(erreur),
            Err(Arret::Echec(e) | Arret::Bloque(e)) => Ok(Some(e)),
            Err(_) => Ok(None),
        }
    }

    fn preparer_creation(
        &self,
        creation: &Creation,
        dossier: &Path,
        nom: &str,
        travail: &Path,
    ) -> Resultat<Suspens> {
        let options = Comparer {
            exclure_inutiles: self.reglages.lock().exclure_inutiles,
        };
        let mut essai = 1;
        let (ecrit, composition) = loop {
            let ecrire = || {
                let inventaire = inventorier(dossier, &mut Cache::en_memoire(), Suivi::muet())?;
                let selection = Selection {
                    chemins: None,
                    cochage: &Cochage::default(),
                    exclure: &[],
                };
                let composition = composer(&[], &inventaire, selection, options)?;
                composition.verifier_taille(nom)?;
                self.accord_de_creation(dossier, &composition.partent)?;
                let titre = creation.titre.trim();
                let muet = Suivi::muet();
                let ecrit =
                    self.ecrire_gma(travail, titre, &composition, &inventaire, None, muet)?;
                Ok((ecrit, composition))
            };
            match ecrire() {
                Err(e) if Erreur::est_passagere(&e) && essai < ESSAIS => {
                    essai += 1;
                    std::thread::sleep(self.pause);
                }
                resultat => break resultat?,
            }
        };
        let steam = self.identite();
        let items = self
            .politique
            .executer(&self.atelier, &self.fermeture, &mut |_| {}, |_| {
                self.atelier.mes_items()
            })
            .map_err(|e| de_steam(&e, nom))?;
        let date = self.heure(0);
        let metadonnees = Metadonnees::suivantes(
            EnLigne::default(),
            None,
            Version {
                steam_id: &steam.steam_id.unwrap_or_default().to_string(),
                auteur: steam.nom.as_deref().unwrap_or_default(),
                date,
                note: &creation.note,
                comptes: composition.comptes(),
                fichiers: &ecrit.fichiers,
            },
        );
        Ok(Suspens {
            id: None,
            dossier: dossier.to_path_buf(),
            titre: creation.titre.trim().to_owned(),
            version: metadonnees.version,
            metadonnees: metadonnees.ecrire(),
            maj_le_avant: 0,
            fichiers: ecrit.fichiers,
            partent: composition.partent,
            restent: Vec::new(),
            taille: ecrit.taille,
            metadonnees_avant: None,
            en_doute_depuis: maintenant(),
            travail: travail.to_path_buf(),
            recu: false,
            envoye_le: None,
            creation: Some(AvantCreation {
                compte: steam.steam_id,
                items: items.iter().map(|d| d.id).collect(),
            }),
        })
    }

    pub(crate) fn dossier_a_creer(&self, dossier: PathBuf) -> Resultat<PathBuf> {
        if !dossier.is_dir() {
            return Err(Erreur::dossier_absent(&dossier));
        }
        let occupant = self
            .toutes()
            .into_iter()
            .find(|f| meme_chemin(&f.dossier(), &dossier));
        match occupant {
            Some(_) => Err(erreurs::dossier_deja_pris(&noms::nom_du_dossier(&dossier))),
            None => Ok(dossier),
        }
    }

    fn page_prete(self: &Arc<Self>, item: steam::Id, suspens: &Suspens, suivie: &Mutex<Suivie>) {
        self.garder_page(item, &suspens.dossier);
        let mut suivie = suivie.lock();
        if suivie.fiche.as_ref().is_some_and(|f| f.item == item) {
            return;
        }
        let id = item.to_string();
        self.journal.note(format!("page {id} is ready"));
        let lien = Lien {
            id: id.clone(),
            dossier: suspens.dossier.display().to_string(),
            titre: suspens.titre.clone(),
        };
        let fiche = match Fiche::ouvrir(dossier_de(&self.donnees, &id), item, lien, true) {
            Ok(fiche) => Arc::new(fiche),
            Err(e) => return self.journal.erreur(format!("page {id}: {e}")),
        };
        if let Some(ancienne) = suivie.fiche.take() {
            self.fiches.write().remove(&ancienne.id);
            ancienne.effacer();
        }
        fiche.annoncer_creation(suspens, &self.contexte(&id));
        self.fiches.write().insert(id.clone(), fiche.clone());
        self.redire(&fiche);
        match suivie.cle {
            Some(cle) => self.file.changer(cle, |t| t.id = id),
            None => {
                let cles = self
                    .file
                    .ajouter(vec![(id, Sens::Publier, Some(1))], None, true);
                suivie.cle = cles.first().copied();
            }
        }
        if let Some(cle) = suivie.cle {
            self.file.changer(cle, |t| {
                t.phase = Phase::Steam;
                t.annulable = false;
            });
        }
        suivie.fiche = Some(fiche);
    }

    fn creation_ratee(&self, e: &ErreurSteam, suspens: Suspens, nom: &str) -> Erreur {
        if let Some(page) = e.item_vide {
            self.garder_page(page, &suspens.dossier);
        }
        if e.incertain {
            let suspens = suspens.avec_page(e.item_vide);
            self.creations_coupees.lock().push(suspens);
        } else {
            self.effacer_travail(&suspens.travail);
        }
        erreurs::creation_ratee(de_steam(e, nom), e.item_vide.is_some(), e.incertain)
    }
}

// ─── Pages vides ─────────────────────────────────────────────────────────────────────────────────

pub fn lire_pages_vides(donnees: &Path) -> Resultat<Vec<PageVide>> {
    let lues = stockage::lire(&donnees.join(PAGES_VIDES))?;
    Ok(lues.bon().unwrap_or_default())
}

impl Moteur {
    fn page_gardee(&self, dossier: &Path) -> Option<steam::Id> {
        let pages = self.pages_vides.lock();
        pages
            .iter()
            .find(|p| meme_chemin(&p.dossier, dossier))
            .map(|p| p.id)
    }

    pub(crate) fn garder_page(&self, id: steam::Id, dossier: &Path) {
        self.changer_pages(|pages| {
            pages.retain(|p| p.id != id && !meme_chemin(&p.dossier, dossier));
            pages.push(PageVide {
                id,
                dossier: dossier.to_path_buf(),
            });
        });
    }

    pub(crate) fn oublier_page(&self, id: steam::Id) {
        self.creations_ratees.lock().remove(&id.to_string());
        self.changer_pages(|pages| pages.retain(|p| p.id != id));
    }

    fn changer_pages(&self, changement: impl FnOnce(&mut Vec<PageVide>)) {
        let mut pages = self.pages_vides.lock();
        let avant = pages.clone();
        changement(&mut pages);
        if *pages != avant {
            if let Err(e) = stockage::ecrire(&self.donnees.join(PAGES_VIDES), &*pages) {
                self.journal.erreur(format!("empty pages: {e}"));
            }
        }
    }

    // ─── Créations coupées ───────────────────────────────────────────────────────────────────────

    pub(crate) fn retrouver_creations(&self) -> Resultat<Vec<Arc<Fiche>>> {
        let mut coupees = self.creations_coupees.lock();
        let mut retrouvees = Vec::new();
        let mut rang = 0;
        while let Some(suspens) = coupees.get(rang) {
            let nom = suspens.nom();
            let issue = self.chercher_page(suspens).map_err(|e| {
                self.journal.erreur(format!("creation of {nom}: {e}"));
                de_steam(&e, &nom)
            })?;
            let texte = match issue {
                Issue::AutreCompte => {
                    rang += 1;
                    continue;
                }
                Issue::EnLigne(details) => {
                    let fiche = self.fiche_du_suspens(suspens, details.id)?;
                    self.retenir(&fiche, suspens, details.maj_le)?;
                    retrouvees.push(fiche);
                    format!("it is online, page {}", details.id)
                }
                Issue::Vide(id) => {
                    self.garder_page(id, &suspens.dossier);
                    format!("its page {id} is still empty")
                }
                Issue::Rien => "it did not happen".to_owned(),
            };
            self.journal
                .note(format!("interrupted creation of {nom}: {texte}"));
            self.effacer_travail(&suspens.travail);
            coupees.remove(rang);
        }
        Ok(retrouvees)
    }

    fn chercher_page(&self, suspens: &Suspens) -> Result<Issue, ErreurSteam> {
        let moi = self.identite().steam_id;
        let Some(avant) = suspens.creation.as_ref().filter(|c| c.compte == moi) else {
            return Ok(Issue::AutreCompte);
        };
        let connue = suspens.id.as_ref().and_then(|id| id.parse().ok());
        let trouvee = match connue.or_else(|| self.page_gardee(&suspens.dossier)) {
            Some(id) => self
                .atelier
                .details(&[id])?
                .into_iter()
                .find(|d| d.trouve && Some(d.proprietaire) == moi),
            None => {
                let items = self.atelier.mes_items()?;
                retrouver_creation(items, &avant.items, moi, &suspens.metadonnees)
            }
        };
        Ok(match trouvee {
            Some(d) if d.est_vide() => Issue::Vide(d.id),
            Some(d) if d.est_la_notre(&suspens.metadonnees, 0) => Issue::EnLigne(d),
            _ => Issue::Rien,
        })
    }
}

impl Suspens {
    pub(crate) fn avec_page(self, page: Option<steam::Id>) -> Self {
        Suspens {
            id: self.id.or_else(|| page.map(|p| p.to_string())),
            ..self
        }
    }
}
