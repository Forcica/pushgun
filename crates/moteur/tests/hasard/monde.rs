use crate::fabrique::{ecrire_gma, Photo};
use crate::hasard::Hasard;
use coeur::gma::Gma;
use coeur::types::{Content, DemandeEnvoi, Tache};
use coeur::version::{EnLigne, Metadonnees, Publication};
use moteur::{Avance, CoffreEnMemoire, Moteur, Options, Poste, Sortie};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use steam::demo::OMAR;
use steam::separe::ReglagesSepares;
use steam::simule::{AtelierSimule, PublicationSimulee, Reglages as Simulation};
use steam::{AtelierSepare, Delais, EtatSteam, Politique};

pub(super) const ITEM: u64 = 9_700_000_123;
pub(super) const SUIVIS: [&[&str]; 11] = [
    &["lua/a.lua", "lua/A.lua"],
    &["lua/Sous Dossier/É à.lua", "lua/sous dossier/é à.lua"],
    &["materials/m/x.vmt"],
    &["materials/m/X.VTF", "materials/m/x.vtf"],
    &["models/p/t.mdl"],
    &["models/p/t.vvd"],
    &["models/p/t.phy"],
    &["models/p/T.dx80.vtx"],
    &["models/q.mdl"],
    &["sound/profond/un/deux/s.wav"],
    &["maps/carte.bsp"],
];

pub(super) const A_PART: [&str; 3] = ["materials/m/x.psd", "notes.txt", "materials/m/x.tga"];

// ─── Le moteur ───────────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Muette(Mutex<Vec<String>>);

impl Sortie for Muette {
    fn avancement_dossiers(&self, _: &coeur::types::AvancementDossiers) {}
    fn steam(&self, _: &EtatSteam) {}
    fn content(&self, _: &Content) {}
    fn image(&self, _: &coeur::types::ImageRecue) {}
    fn tache(&self, _: &Tache) {}
    fn taches(&self, _: &[Tache]) {}
    fn avance(&self, _: Avance) {}
    fn lot_fini(&self, texte: &str) {
        self.0.lock().unwrap().push(texte.to_owned());
    }
    fn repos(&self, _: bool) {}
}

pub(super) fn ouvrir(monde: &Path, nom: &str, compte: u64, simulation: Simulation) -> Arc<Moteur> {
    ouvrir_en(monde, nom, compte, simulation, false)
}

pub(super) fn ouvrir_en(
    monde: &Path,
    nom: &str,
    compte: u64,
    simulation: Simulation,
    lecture: bool,
) -> Arc<Moteur> {
    let ms = Duration::from_millis;
    let donnees = monde.join(nom).join("donnees");
    let reglages = ReglagesSepares {
        repos: Duration::from_secs(20),
        battement: ms(50),
        fige: ms(8_000),
        memoire: ms(300),
        delais: Delais::courts(),
        lecture,
        ..ReglagesSepares::nouveaux(donnees.join("steam"))
    };
    let simulation = Simulation {
        debit: std::env::var("HASARD_DEBIT")
            .ok()
            .map(|d| d.parse().unwrap()),
        ..simulation
    };
    let atelier =
        AtelierSepare::demonstration(&monde.join("atelier"), reglages, simulation).unwrap();
    atelier.jouer(compte);
    let options = Options {
        nom: "Essai".into(),
        langue_systeme: coeur::Langue::SECOURS,
        galerie: moteur::Galerie::Dossier(monde.join("atelier/images")),
        adresse: |fichier| fichier.display().to_string(),
        donnees,
        sauvegardes: monde
            .join(nom)
            .join(moteur::dossier_des_sauvegardes("Essai")),
        lecture,
        atelier,
        politique: Politique {
            attente_steam: Duration::from_secs(20),
            ..Politique::courte()
        },
        coffre: Box::new(CoffreEnMemoire::default()),
        poste: Poste::Discord,
        ancien_outil: None,
        version: "0.0.0".into(),
        pause: ms(10),
        attente_visible: Duration::from_secs(2),
    };
    Moteur::ouvrir(options, Arc::new(Muette::default())).unwrap()
}

pub(super) fn demande(chemins: Option<Vec<String>>) -> DemandeEnvoi {
    DemandeEnvoi {
        id: ITEM.to_string(),
        chemins,
        exclure: Vec::new(),
        note: "au hasard".into(),
        discord: false,
        retraits_confirmes: false,
    }
}

pub(super) fn jouer_seul(arguments: &[String]) {
    let m = ouvrir(
        Path::new(&arguments[0]),
        &arguments[1],
        arguments[2].parse().unwrap(),
        Simulation::default(),
    );
    println!("ouvert");
    match arguments[3].as_str() {
        "recuperer" => drop(m.recuperer(vec![ITEM.to_string()])),
        "publier" => drop(m.publier(vec![demande(None)])),
        _ => drop(m.verifier(None)),
    }
    while m.travaille() {
        std::thread::sleep(Duration::from_millis(1));
    }
    println!("fini");
    std::thread::sleep(Duration::from_secs(30));
}

// ─── Les joueurs ─────────────────────────────────────────────────────────────────────────────────

pub(super) struct Joueur {
    pub(super) nom: &'static str,
    pub(super) compte: u64,
    pub(super) dossier: PathBuf,
    pub(super) moteur: Option<Arc<Moteur>>,
    pub(super) base: Option<Photo>,
    pub(super) rang: usize,
    pub(super) cases: BTreeMap<String, bool>,
    pub(super) detruits: HashSet<Vec<u8>>,
}

pub(super) struct Monde {
    pub(super) dossier: PathBuf,
    pub(super) atelier: AtelierSimule,
    pub(super) joueurs: Vec<Joueur>,
    pub(super) hasard: Hasard,
    pub(super) numero: u64,
    pub(super) gestes: BTreeMap<&'static str, u32>,
    pub(super) bavard: bool,
}

impl Monde {
    pub(super) fn dire(&mut self, qui: usize, geste: &'static str, detail: impl std::fmt::Display) {
        *self.gestes.entry(geste).or_default() += 1;
        if self.bavard {
            println!("   {} {geste} {detail}", self.joueurs[qui].nom);
        }
    }

    pub(super) fn ouvrir(&mut self, qui: usize) {
        let j = &mut self.joueurs[qui];
        if j.moteur.is_none() {
            j.moteur = Some(ouvrir(
                &self.dossier,
                j.nom,
                j.compte,
                Simulation::default(),
            ));
        }
    }

    pub(super) fn fermer(&mut self, qui: usize) {
        if let Some(m) = self.joueurs[qui].moteur.take() {
            m.fermer();
        }
    }

    pub(super) fn moteur(&self, qui: usize) -> Arc<Moteur> {
        self.joueurs[qui].moteur.clone().unwrap()
    }
}

// ─── Les fichiers ────────────────────────────────────────────────────────────────────────────────

pub(super) fn groupe(chemin: &str) -> String {
    let nom = chemin.rsplit('/').next().unwrap();
    for fin in [
        ".mdl",
        ".vvd",
        ".phy",
        ".ani",
        ".dx90.vtx",
        ".dx80.vtx",
        ".sw.vtx",
    ] {
        if nom.ends_with(fin) {
            return chemin[..chemin.len() - fin.len()].to_owned();
        }
    }
    chemin.to_owned()
}

pub(super) fn lire_dossier(racine: &Path) -> Photo {
    fn visiter(racine: &Path, dossier: &Path, photo: &mut Photo) {
        let Ok(entrees) = fs::read_dir(dossier) else {
            return;
        };
        for entree in entrees.flatten() {
            let chemin = entree.path();
            if chemin.is_dir() {
                visiter(racine, &chemin, photo);
            } else if let Ok(octets) = fs::read(&chemin) {
                let relatif = chemin.strip_prefix(racine).unwrap().to_str().unwrap();
                photo.insert(relatif.replace(std::path::MAIN_SEPARATOR, "/"), octets);
            }
        }
    }
    let mut photo = Photo::new();
    visiter(racine, racine, &mut photo);
    photo
}

pub(super) fn suivis(photo: &Photo) -> Photo {
    photo
        .iter()
        .filter(|(c, _)| !A_PART.contains(&c.as_str()) && !c.starts_with(".recuperation"))
        .map(|(c, o)| (c.to_lowercase(), o.clone()))
        .collect()
}

pub(super) fn a_part(photo: &Photo) -> Photo {
    photo
        .iter()
        .filter(|(c, _)| A_PART.contains(&c.as_str()))
        .map(|(c, o)| (c.clone(), o.clone()))
        .collect()
}

pub(super) fn noms(photo: &Photo) -> Vec<(&String, String)> {
    photo
        .iter()
        .map(|(c, o)| {
            (
                c,
                String::from_utf8_lossy(&o[..o.len().min(14)]).into_owned(),
            )
        })
        .collect()
}

impl Monde {
    pub(super) fn photo(&self, qui: usize) -> Photo {
        let mut photo = lire_dossier(&self.joueurs[qui].dossier);
        photo.retain(|chemin, _| !chemin.starts_with(".recuperation"));
        photo
    }

    // ─── En ligne ────────────────────────────────────────────────────────────────────────────────

    pub(super) fn versions(&self) -> usize {
        self.atelier.item(ITEM).unwrap().versions.len()
    }

    pub(super) fn en_ligne(&self) -> Photo {
        let chemin = self
            .atelier
            .gma_en_ligne(ITEM, self.versions() - 1)
            .unwrap();
        let gma = Gma::ouvrir(&chemin).unwrap();
        gma.fichiers()
            .iter()
            .map(|f| {
                let octets = gma.lire(&f.chemin, u64::MAX).unwrap().unwrap();
                (f.chemin.clone(), octets)
            })
            .collect()
    }

    pub(super) fn hors_outil(&self) -> bool {
        let item = self.atelier.item(ITEM).unwrap();
        let version = item.versions.last().unwrap();
        let gma = Gma::ouvrir(
            &self
                .atelier
                .gma_en_ligne(ITEM, item.versions.len() - 1)
                .unwrap(),
        );
        Metadonnees::lire(&version.metadonnees)
            .is_none_or(|f| f.empreinte != coeur::version::empreinte(gma.unwrap().fichiers()))
    }

    fn date_steam(&self) -> u64 {
        let item = self.atelier.item(ITEM).unwrap();
        item.versions.last().map_or(0, |v| v.maj_le)
    }

    pub(super) fn publier_ailleurs(&mut self, contenu: &Photo, metadonnees: &str) {
        let (gma, _) = ecrire_gma(contenu);
        self.atelier
            .publier_comme(&PublicationSimulee {
                par: OMAR,
                id: ITEM,
                gma,
                note: String::new(),
                metadonnees: metadonnees.to_owned(),
            })
            .unwrap();
    }

    pub(super) fn autre_outil(&mut self) {
        let mut contenu = self.en_ligne();
        for _ in 0..1 + self.hasard.sous(3) {
            let chemin = SUIVIS[self.hasard.sous(SUIVIS.len())][0].to_lowercase();
            if self.hasard.chance(3) && contenu.len() > 1 {
                contenu.remove(&chemin);
            } else {
                self.numero += 1;
                contenu.insert(chemin, format!("ailleurs {}", self.numero).into_bytes());
            }
        }
        let item = self.atelier.item(ITEM).unwrap();
        let ancienne = item.versions.last().unwrap().metadonnees.clone();
        let genre = self.hasard.sous(5);
        let fiche = match genre {
            0 => ancienne,
            1 => String::new(),
            2 => "{\"s\":1,\"v\":".to_owned(),
            _ => {
                let (_, fichiers) = ecrire_gma(&contenu);
                let precedente = Metadonnees::lire(&ancienne);
                let connue = EnLigne {
                    metadonnees: precedente.as_ref(),
                    maj_le: 0,
                    hors_outil: false,
                };
                let publication = Publication {
                    steam_id: "4",
                    auteur: "Ailleurs",
                    date: self.date_steam() + 60,
                    note: "",
                    comptes: (1, 0, 0),
                    fichiers: &fichiers,
                };
                Metadonnees::suivantes(connue, None, publication).ecrire()
            }
        };
        self.publier_ailleurs(&contenu, &fiche);
        self.dire(0, "publier ailleurs", format!("genre {genre}"));
    }
}
