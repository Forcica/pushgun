use super::compte::{ADDONS, A_COTE};
use super::ecoute::Ecoute;
use super::fabrique::maintenant;
use super::OUTIL;
use coeur::gma::{self, EnTete, Entree, Source};
use coeur::parcours::parcourir;
use coeur::types::Fichier;
use coeur::{Langue, Suivi};
use moteur::demenagement::{demenager, Demenagement, Lieux};
use moteur::demo::{fiche, installer};
use moteur::{CoffreEnMemoire, Galerie, Moteur, Options, Poste};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use steam::demo::{AddonDemo, Decor, Demo, LINA};
use steam::separe::ReglagesSepares;
use steam::simule::{AtelierSimule, PublicationSimulee, Reglages as Simulation};
use steam::{AtelierSepare, Delais, Politique};

pub struct Banc {
    _bac: Option<tempfile::TempDir>,
    dossier: PathBuf,
    pub demo: Demo,
    pub sortie: Arc<Ecoute>,
    pub(super) discord: Mutex<Option<String>>,
    pub(super) images: Mutex<Option<String>>,
    compte: u64,
    nom: Mutex<&'static str>,
}

impl Banc {
    pub fn installe() -> Self {
        let b = Self::neuf();
        installer(&b.demo, &b.donnees()).unwrap();
        b
    }

    pub fn neuf() -> Self {
        let bac = tempfile::tempdir().unwrap();
        let decor = Decor {
            modeles: &ADDONS,
            sans_lien: &[21],
            a_cote: &A_COTE,
            leger: true,
        };
        let demo = steam::demo::creer_avec(
            bac.path(),
            &decor,
            maintenant(),
            Simulation::default(),
            Delais::courts(),
            &fiche,
        )
        .unwrap();
        demo.atelier.avancer_horloge(maintenant() - 600);
        Self::autour(bac, demo)
    }

    fn autour(bac: tempfile::TempDir, demo: Demo) -> Self {
        Banc {
            dossier: bac.path().to_path_buf(),
            _bac: Some(bac),
            demo,
            sortie: Arc::default(),
            discord: Mutex::default(),
            images: Mutex::default(),
            compte: LINA,
            nom: Mutex::new(OUTIL),
        }
    }

    pub fn reprendre(dossier: &Path) -> Self {
        let demo = Demo {
            atelier: monde(&dossier.join("atelier")),
            dossier_atelier: dossier.join("atelier"),
            racine: dossier.join("Mes Contents"),
            dossiers: vec![dossier.join("Mes Contents")],
            images: dossier.join("atelier/images"),
            addons: Vec::new(),
            reglages_ancien_outil: dossier.join("rien.json"),
        };
        Banc {
            _bac: None,
            dossier: dossier.to_path_buf(),
            demo,
            sortie: Arc::default(),
            discord: Mutex::default(),
            images: Mutex::default(),
            compte: LINA,
            nom: Mutex::new(OUTIL),
        }
    }

    pub fn compte(items: &[(u64, &str)]) -> Self {
        let bac = tempfile::tempdir().unwrap();
        let racine = bac.path().join("Mes Contents");
        fs::create_dir_all(&racine).unwrap();
        let atelier = monde(&bac.path().join("atelier"));
        atelier.nommer(LINA, "Lina").unwrap();
        for (id, titre) in items {
            atelier.ajouter_item(*id, titre, LINA, &[]).unwrap();
        }
        let demo = Demo {
            atelier,
            dossier_atelier: bac.path().join("atelier"),
            dossiers: vec![racine.clone()],
            images: bac.path().join("atelier/images"),
            racine,
            addons: Vec::new(),
            reglages_ancien_outil: bac.path().join("ancien.json"),
        };
        Self::autour(bac, demo)
    }

    #[allow(dead_code)]
    pub fn pc_de(&self, compte: u64) -> Self {
        let bac = tempfile::tempdir().unwrap();
        let racine = bac.path().join("Mes Contents");
        fs::create_dir_all(&racine).unwrap();
        let demo = Demo {
            atelier: self.demo.atelier.pour(compte),
            dossier_atelier: self.demo.dossier_atelier.clone(),
            dossiers: vec![racine.clone()],
            images: self.demo.images.clone(),
            racine,
            addons: Vec::new(),
            reglages_ancien_outil: bac.path().join("ancien.json"),
        };
        Banc {
            compte,
            ..Self::autour(bac, demo)
        }
    }

    pub fn poser_addon(&self, nom: &str, chemins: &[String]) -> PathBuf {
        let dossier = self.racine().join(nom);
        for chemin in chemins {
            let fichier = dossier.join(chemin);
            fs::create_dir_all(fichier.parent().unwrap()).unwrap();
            fs::write(fichier, format!("{nom} {chemin}")).unwrap();
        }
        dossier
    }

    pub fn poser_date(&self, fichier: &Path, octets: &[u8], quand: u64) {
        fs::create_dir_all(fichier.parent().unwrap()).unwrap();
        fs::write(fichier, octets).unwrap();
        let date = UNIX_EPOCH + std::time::Duration::from_secs(quand);
        let ouvert = fs::File::options().write(true).open(fichier).unwrap();
        ouvert.set_modified(date).unwrap();
    }

    pub fn publier_fichiers(&self, id: u64, chemins: &[String], ici: bool) {
        let fichiers = chemins.iter().map(|c| (c.as_str(), &[b'x'; 40][..]));
        self.mettre_en_ligne(LINA, id, fichiers);
        if ici {
            self.demo.atelier.installer(id).unwrap();
        }
    }

    pub fn mettre_en_ligne<'a>(
        &self,
        par: u64,
        id: u64,
        fichiers: impl IntoIterator<Item = (&'a str, &'a [u8])>,
    ) {
        let bac = tempfile::tempdir().unwrap();
        let entrees: Vec<Entree> = fichiers
            .into_iter()
            .enumerate()
            .map(|(rang, (chemin, octets))| {
                let source = bac.path().join(rang.to_string());
                fs::write(&source, octets).unwrap();
                Entree {
                    fichier: Fichier {
                        chemin: chemin.to_owned(),
                        taille: octets.len() as u64,
                        crc: crc32fast::hash(octets),
                    },
                    source: Source::Disque(source),
                }
            })
            .collect();
        let vers = bac.path().join("neuf.gma");
        gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
        self.demo
            .atelier
            .publier_comme(&PublicationSimulee {
                par,
                id,
                gma: fs::read(vers).unwrap(),
                note: String::new(),
                metadonnees: String::new(),
            })
            .unwrap();
    }

    pub fn ecrire_ancien_outil(&self, liens: &[(u64, PathBuf)]) {
        let liens: BTreeMap<String, String> = liens
            .iter()
            .map(|(id, dossier)| (id.to_string(), dossier.display().to_string()))
            .collect();
        let texte = serde_json::json!({ "my_workshop_local_paths": liens }).to_string();
        fs::write(&self.demo.reglages_ancien_outil, texte).unwrap();
    }

    pub fn dossiers(&self) -> Vec<String> {
        let dossiers = self.demo.dossiers.iter();
        dossiers.map(|d| d.display().to_string()).collect()
    }

    pub fn regler(&self, simulation: Simulation) {
        let texte = serde_json::to_vec(&simulation).unwrap();
        fs::write(self.dossier.join("simulation.json"), texte).unwrap();
    }

    pub fn ouvrir(&self) -> Arc<Moteur> {
        self.ouvrir_en(false)
    }

    pub fn ouvrir_en_lecture(&self) -> Arc<Moteur> {
        self.ouvrir_en(true)
    }

    fn ouvrir_en(&self, lecture: bool) -> Arc<Moteur> {
        let simulation = fs::read(self.dossier.join("simulation.json"))
            .map(|t| serde_json::from_slice(&t).unwrap())
            .unwrap_or_default();
        let ms = Duration::from_millis;
        let reglages = ReglagesSepares {
            repos: Duration::from_secs(20),
            battement: ms(50),
            fige: ms(5_000),
            memoire: ms(300),
            delais: Delais {
                requete: Duration::from_secs(5),
                envoi_immobile: Duration::from_secs(5),
                telechargement_immobile: Duration::from_secs(5),
                ..Delais::courts()
            },
            lecture,
            ..ReglagesSepares::nouveaux(self.donnees().join("steam"))
        };
        let atelier =
            AtelierSepare::demonstration(&self.demo.dossier_atelier, reglages, simulation).unwrap();
        atelier.jouer(self.compte);
        let poste = match &*self.discord.lock().unwrap() {
            Some(prefixe) => Poste::Essai {
                prefixe: prefixe.clone(),
                pause: ms(5),
            },
            None => Poste::Discord,
        };
        let galerie = match &*self.images.lock().unwrap() {
            Some(prefixe) => Galerie::Essai {
                prefixe: prefixe.clone(),
            },
            None => Galerie::Dossier(self.demo.images.clone()),
        };
        let options = Options {
            nom: self.nom().to_owned(),
            langue_systeme: Langue::nommee("fr").unwrap(),
            galerie,
            adresse: |fichier| fichier.display().to_string(),
            donnees: self.donnees(),
            sauvegardes: self.sauvegardes(),
            lecture,
            atelier,
            politique: Politique {
                attente_steam: Duration::from_secs(20),
                ..Politique::courte()
            },
            coffre: Box::new(CoffreEnMemoire::default()),
            poste,
            ancien_outil: Some(self.demo.reglages_ancien_outil.clone()),
            version: "0.0.0".into(),
            pause: ms(20),
            attente_visible: Duration::from_secs(2),
        };
        Moteur::ouvrir(options, self.sortie.clone()).unwrap()
    }

    pub fn ouvrir_et<T>(&self, faire: impl FnOnce(&Arc<Moteur>) -> T) -> T {
        let m = self.ouvrir();
        let resultat = faire(&m);
        m.fermer();
        resultat
    }

    // ─── Lieux ───────────────────────────────────────────────────────────────────────────────────

    pub fn racine_du_banc(&self) -> &Path {
        &self.dossier
    }

    pub fn racine(&self) -> &Path {
        &self.demo.racine
    }

    pub fn donnees(&self) -> PathBuf {
        match self.nom() {
            OUTIL => self.dossier.join("donnees"),
            nom => self.dossier.join(format!("donnees de {nom}")),
        }
    }

    pub fn sauvegardes(&self) -> PathBuf {
        self.dossier
            .join(moteur::dossier_des_sauvegardes(self.nom()))
    }

    fn nom(&self) -> &'static str {
        *self.nom.lock().unwrap()
    }

    fn lieux(&self) -> Lieux {
        Lieux {
            nom: self.nom().to_owned(),
            donnees: self.donnees(),
            sauvegardes: self.sauvegardes(),
            coffre: Box::<CoffreEnMemoire>::default(),
        }
    }

    #[allow(dead_code)]
    pub fn renommer(&self, nom: &'static str) -> coeur::Resultat<Demenagement> {
        let ancien = self.lieux();
        let avant = std::mem::replace(&mut *self.nom.lock().unwrap(), nom);
        demenager(&[ancien], &self.lieux()).inspect_err(|_| *self.nom.lock().unwrap() = avant)
    }

    pub(super) fn du_numero(&self, numero: u32) -> &AddonDemo {
        let trouve = self.demo.addons.iter().find(|c| c.numero == numero);
        trouve.unwrap_or_else(|| panic!("addon {numero}"))
    }

    pub fn a_un_item(&self, numero: u32) -> bool {
        let content = self.demo.addons.iter().find(|c| c.numero == numero);
        content.is_some_and(|c| c.id.is_some())
    }

    pub fn item_id(&self, numero: u32) -> u64 {
        self.du_numero(numero).id.unwrap()
    }

    pub fn id(&self, numero: u32) -> String {
        self.item_id(numero).to_string()
    }

    pub fn numero(&self, id: &str) -> u32 {
        let id = id.parse().unwrap();
        let content = self.demo.addons.iter().find(|c| c.id == Some(id));
        content.unwrap().numero
    }

    pub fn dossier(&self, numero: u32) -> PathBuf {
        self.du_numero(numero).dossier.clone().unwrap()
    }

    pub fn travaux_en_reste(&self) -> usize {
        fs::read_dir(self.donnees().join("envois")).map_or(0, |d| d.count())
    }
}

fn monde(dossier: &Path) -> AtelierSimule {
    AtelierSimule::ouvrir(dossier, LINA, Simulation::default(), Delais::courts()).unwrap()
}

// ─── Dossiers ────────────────────────────────────────────────────────────────────────────────────

impl Banc {
    pub fn ecrire(&self, numero: u32, chemin: &str, octets: &[u8]) {
        let chemin = self.dossier(numero).join(chemin);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, octets).unwrap();
    }

    pub fn photo(&self, numero: u32) -> BTreeMap<String, Vec<u8>> {
        photo_brute(&self.dossier(numero))
            .into_iter()
            .filter(|(c, _)| !c.starts_with(".recuperation"))
            .collect()
    }

    pub fn empreinte(&self) -> BTreeMap<PathBuf, (SystemTime, Vec<u8>)> {
        fn visiter(dossier: &Path, vus: &mut BTreeMap<PathBuf, (SystemTime, Vec<u8>)>) {
            let date = |c: &Path| fs::metadata(c).unwrap().modified().unwrap();
            vus.insert(dossier.to_path_buf(), (date(dossier), Vec::new()));
            for entree in fs::read_dir(dossier).unwrap() {
                let chemin = entree.unwrap().path();
                if chemin.is_dir() {
                    visiter(&chemin, vus);
                } else {
                    let octets = fs::read(&chemin).unwrap();
                    vus.insert(chemin.clone(), (date(&chemin), octets));
                }
            }
        }
        let mut vus = BTreeMap::new();
        visiter(self.racine(), &mut vus);
        vus
    }

    pub fn fichiers(&self, numero: u32) -> BTreeSet<String> {
        parcourir(&self.dossier(numero))
            .unwrap()
            .fichiers
            .into_iter()
            .filter(|f| f.classe.est_suivi())
            .map(|f| f.chemin)
            .collect()
    }
}

pub fn photo_brute(dossier: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visiter(racine: &Path, dossier: &Path, photo: &mut BTreeMap<String, Vec<u8>>) {
        for entree in fs::read_dir(dossier).unwrap().flatten() {
            let chemin = entree.path();
            if chemin.is_dir() {
                visiter(racine, &chemin, photo);
            } else if let Ok(octets) = fs::read(&chemin) {
                let relatif = chemin.strip_prefix(racine).unwrap().to_string_lossy();
                photo.insert(relatif.replace('\\', "/"), octets);
            }
        }
    }
    let mut photo = BTreeMap::new();
    visiter(dossier, dossier, &mut photo);
    photo
}
