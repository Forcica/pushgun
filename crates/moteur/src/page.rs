use crate::erreurs::{self, de_steam};
use crate::fiche::{EnLigneConnu, Fiche as Suivie};
use crate::Moteur;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use coeur::apercu::{apercevoir, Apercu, Lieu};
use coeur::etat::Base;
use coeur::types::{Fiche, ModificationFiche, Visibilite};
use coeur::version::Marque;
use coeur::{Erreur, Resultat, Suivi};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use steam::{Atelier, Details, ErreurSteam, Modification, Nature};

pub(crate) fn vers_steam(visibilite: Visibilite) -> steam::Visibilite {
    match visibilite {
        Visibilite::Moi => steam::Visibilite::Moi,
        Visibilite::Amis => steam::Visibilite::Amis,
        Visibilite::NonListe => steam::Visibilite::NonListe,
        Visibilite::Public => steam::Visibilite::Public,
    }
}

fn de_la_page(visibilite: steam::Visibilite) -> Visibilite {
    match visibilite {
        steam::Visibilite::Public => Visibilite::Public,
        steam::Visibilite::NonListe => Visibilite::NonListe,
        steam::Visibilite::Amis => Visibilite::Amis,
        steam::Visibilite::Moi | steam::Visibilite::Inconnue => Visibilite::Moi,
    }
}

const IMAGE_DESSINEE_MAX: usize = 1024 * 1024 - 1;
const COTES: std::ops::RangeInclusive<u32> = 128..=1024;

pub fn image_acceptee(image: &Path) -> Resultat<PathBuf> {
    steam::preparer_image(image).map_err(|e| de_steam(&e, ""))
}

pub(crate) fn poser_image_dessinee(adresse: &str, travail: &Path) -> Resultat<PathBuf> {
    let refus = |cause: &str| Erreur::simple("image_refusee").avec_technique(cause);
    let base64 = adresse
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| refus("not a PNG data address"))?;
    if base64.len() > IMAGE_DESSINEE_MAX.div_ceil(3) * 4 {
        return Err(refus("over 1 MB"));
    }
    let octets = BASE64.decode(base64).map_err(|e| refus(&e.to_string()))?;
    let cote = |debut: usize| {
        let lus = octets.get(debut..debut + 4)?;
        Some(u32::from_be_bytes(lus.try_into().ok()?))
    };
    let bon = |cote: &u32| COTES.contains(cote);
    if cote(16).filter(bon).is_none() || cote(16) != cote(20) {
        return Err(refus("not a square image of the expected size"));
    }
    let ecriture = |e| Erreur::ecriture(travail.display().to_string(), &e);
    let fichier = travail.join("image.png");
    fs::create_dir_all(travail)
        .and_then(|()| fs::write(&fichier, &octets))
        .map_err(ecriture)?;
    match apercevoir("image.png", Lieu::Disque(&fichier)) {
        Ok(Apercu::Image(image)) if image.mime == "image/png" => image_acceptee(&fichier),
        _ => Err(refus("unreadable PNG")),
    }
}

impl Moteur {
    pub fn lire_fiche(self: &Arc<Self>, id: &str) -> Resultat<Fiche> {
        self.exiger_steam()?;
        let page = self.lire_page(id);
        let fiche = page.map(|page| self.montrer_page(&page));
        self.laisser_dormir();
        fiche
    }

    fn lire_page(&self, id: &str) -> Resultat<Details> {
        let item = id.parse().map_err(|_| erreurs::lien_invalide())?;
        let page = self.atelier.detail(item).map_err(|e| self.dire(&e, id))?;
        if page.nature == Nature::Content {
            Ok(page)
        } else {
            Err(erreurs::lien_invalide())
        }
    }

    fn dire(&self, e: &ErreurSteam, id: &str) -> Erreur {
        let nom = self.fiche(id).map_or_else(|_| id.to_owned(), |f| f.nom());
        de_steam(e, &nom)
    }

    fn montrer_page(self: &Arc<Self>, page: &Details) -> Fiche {
        self.noter_images(std::slice::from_ref(page));
        self.chercher_images(&[page.id]);
        Fiche {
            id: page.id.to_string(),
            titre: page.titre.clone(),
            etiquettes: page.etiquettes.clone(),
            visibilite: de_la_page(page.visibilite),
            image: self.image(page.id),
            abonnes: page.abonnes,
            cree_le: page.cree_le,
            maj_le: page.maj_le,
            taille: page.taille,
        }
    }

    pub fn modifier_fiche(
        self: &Arc<Self>,
        id: &str,
        voulue: ModificationFiche,
    ) -> Resultat<Fiche> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let fiche = self.changer_page(id, voulue);
        self.laisser_dormir();
        fiche
    }

    fn changer_page(self: &Arc<Self>, id: &str, voulue: ModificationFiche) -> Resultat<Fiche> {
        let suivie = self.fiche(id).ok();
        if self.occupe(id) {
            return Err(erreurs::content_occupe());
        }
        let en_suspens = |f: &Arc<Suivie>| f.etat.lock().suspens.is_some();
        if suivie.as_ref().is_some_and(en_suspens) {
            return Err(erreurs::envoi_en_suspens());
        }
        let _seul = self.envoi.try_lock().ok_or_else(erreurs::steam_occupe)?;
        let avant = self.lire_page(id)?;
        let modification = Modification {
            id: avant.id,
            titre: voulue.titre,
            etiquettes: voulue.etiquettes,
            visibilite: voulue.visibilite.map(vers_steam),
            image: voulue.image.map(PathBuf::from),
        };
        let apres = self.atelier.modifier(&modification).map_err(|e| {
            self.journal.erreur(format!("details of {id}: {e}"));
            self.dire(&e, id)
        })?;
        self.journal.note(format!("details of {id} changed"));
        self.noter_distant(&apres);
        if let Some(suivie) = suivie {
            self.suivre_page(&suivie, &avant, &apres)?;
        }
        Ok(self.montrer_page(&apres))
    }

    fn suivre_page(&self, suivie: &Suivie, avant: &Details, apres: &Details) -> Resultat<()> {
        let Some(mut etabli) = suivie.travail.try_lock_for(Duration::from_secs(20)) else {
            return Ok(());
        };
        etabli.tour += 1;
        suivie.suivre_page(avant, apres)?;
        self.actualiser(suivie, &mut etabli, Suivi::muet());
        Ok(())
    }
}

impl Suivie {
    fn suivre_page(&self, avant: &Details, apres: &Details) -> Resultat<()> {
        let mut etat = self.etat.lock();
        let meme_version = avant.metadonnees == apres.metadonnees && avant.taille == apres.taille;
        if meme_version && avant.maj_le != apres.maj_le {
            let marque = Marque::de(EnLigneConnu::de(avant).fiche().as_ref());
            let redater = |version: &Arc<Base>| {
                version
                    .est_la_version(avant.maj_le, Some(&marque))
                    .then(|| Base {
                        maj_le: apres.maj_le,
                        ..(**version).clone()
                    })
            };
            if let Some(base) = etat.base.as_ref().and_then(redater) {
                base.enregistrer(&self.fichier_base())?;
                etat.base = Some(Arc::new(base));
            }
            if let Some(vue) = etat.vue.as_ref().and_then(redater) {
                etat.vue = Some(Arc::new(vue));
            }
            if let Some(gma) = etat.garde.gma.as_mut().filter(|g| g.maj_le == avant.maj_le) {
                gma.maj_le = apres.maj_le;
            }
        }
        etat.garde.en_ligne = Some(EnLigneConnu::de(apres));
        Ok(())
    }
}
