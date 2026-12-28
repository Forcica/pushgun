use crate::reglages::{Lien, Liens, ReglagesGardes};
use crate::secret::CoffreEnMemoire;
use crate::{dossier_de, dossier_des_sauvegardes, stockage, Galerie, Options, Poste};
use coeur::etat::Base;
use coeur::gma::Gma;
use coeur::types::CollectionLue;
use coeur::version::{EnLigne, Metadonnees, Publication};
use coeur::{Erreur, Resultat};
use std::fs;
use std::path::Path;
use std::time::Duration;
use steam::demo::{creer, Demo, VersionDemo, COLLECTION};
use steam::separe::ReglagesSepares;
use steam::simule::Reglages as Simulation;
use steam::{AtelierSepare, Delais, ErreurSteam, Politique};

pub struct Demonstration {
    pub options: Options,
    pub demo: Demo,
}

fn erreur(e: ErreurSteam) -> Erreur {
    crate::erreurs::de_steam(&e, "")
}

pub fn fiche(v: &VersionDemo) -> String {
    let Ok(gma) = Gma::ouvrir(v.gma) else {
        return String::new();
    };
    let precedente = v.precedente.and_then(Metadonnees::lire);
    let en_ligne = EnLigne {
        metadonnees: precedente.as_ref(),
        maj_le: precedente.as_ref().map_or(0, |p| p.date),
        hors_outil: false,
    };
    let mut fiche = Metadonnees::suivantes(
        en_ligne,
        None,
        Publication {
            steam_id: &v.steam_id.to_string(),
            auteur: v.auteur,
            date: v.date,
            note: v.note,
            comptes: (v.ajoutes, v.modifies, v.supprimes),
            fichiers: gma.fichiers(),
        },
    );
    fiche.depart = v.version.saturating_sub(1);
    fiche.ecrire()
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Modes {
    pub premier: bool,
    pub lecture: bool,
}

pub fn preparer(
    dossier: &Path,
    modes: Modes,
    simulation: Simulation,
    nom: &str,
    adresse: fn(&Path) -> String,
) -> Resultat<Demonstration> {
    let demo = creer(
        dossier,
        crate::publier::maintenant(),
        Simulation::default(),
        Delais::default(),
        &fiche,
    )
    .map_err(erreur)?;
    let donnees = dossier.join("donnees");
    let sauvegardes = dossier.join(dossier_des_sauvegardes(nom));
    for ancien in [&donnees, &sauvegardes] {
        if ancien.is_dir() {
            fs::remove_dir_all(ancien)
                .map_err(|e| Erreur::ecriture(ancien.display().to_string(), &e))?;
        }
    }
    if !modes.premier {
        installer(&demo, &donnees)?;
    }
    let reglages = ReglagesSepares {
        lecture: modes.lecture,
        ..ReglagesSepares::nouveaux(donnees.join("steam"))
    };
    let atelier = AtelierSepare::demonstration(&demo.dossier_atelier, reglages, simulation);
    Ok(Demonstration {
        options: Options {
            langue_systeme: coeur::Langue::SECOURS,
            nom: nom.to_owned(),
            atelier: atelier.map_err(erreur)?,
            politique: Politique::default(),
            coffre: Box::new(CoffreEnMemoire::default()),
            poste: Poste::Fichier(dossier.join("dernier-message-discord.txt")),
            galerie: Galerie::Dossier(demo.images.clone()),
            adresse,
            ancien_outil: Some(demo.reglages_ancien_outil.clone()),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            pause: Duration::from_secs(2),
            attente_visible: Duration::from_secs(60),
            donnees,
            sauvegardes,
            lecture: modes.lecture,
        },
        demo,
    })
}

pub fn rythme_humain() -> Simulation {
    Simulation {
        debit: Some(100_000),
        delai_lecture: Duration::from_millis(250),
        pas_horloge: 1,
        a_l_heure: true,
        ..Simulation::default()
    }
}

pub fn installer(demo: &Demo, donnees: &Path) -> Resultat<()> {
    let mut liens = Liens::default();
    for addon in &demo.addons {
        let (Some(id), Some(dossier)) = (addon.id, &addon.dossier) else {
            continue;
        };
        let id = id.to_string();
        if let Some(base) = &addon.base {
            let fichiers = Gma::ouvrir(&base.gma)?.fichiers().to_vec();
            Base::nouvelle(base.version, base.maj_le, fichiers)
                .enregistrer(&dossier_de(donnees, &id).join("base.json"))?;
        }
        liens.liens.push(Lien {
            id,
            dossier: dossier.display().to_string(),
            titre: addon.titre.to_owned(),
        });
    }
    stockage::ecrire(&donnees.join("liens.json"), &liens)?;
    let reglages = ReglagesGardes {
        dossiers: demo
            .dossiers
            .iter()
            .map(|d| d.display().to_string())
            .collect(),
        collection: demo.atelier.item(COLLECTION).map(|c| CollectionLue {
            item: COLLECTION.to_string(),
            titre: c.titre,
            contents: c.enfants.len() as u32,
        }),
        ..ReglagesGardes::default()
    };
    stockage::ecrire(&donnees.join("reglages.json"), &reglages)
}
