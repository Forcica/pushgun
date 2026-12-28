#[allow(dead_code)]
#[path = "../../../moteur/tests/commun/mod.rs"]
mod commun;
pub use commun::*;

use coeur::gma::{ecrire as ecrire_gma, EnTete, Entree};
use coeur::regles;
use coeur::types::{Fichier, Id};
use coeur::version::{EnLigne, Metadonnees, Publication};
use coeur::Suivi;
use mcp::{
    ecrire, lire, Adresse, Appel, Assistant, Bonjour, Delais, Ecran, Etat, Niveau, Reponse,
    Serveur, PROTOCOLE, REPONSE_MAX,
};
use moteur::Moteur;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use steam::demo::OMAR;
use tokio::io::{split, BufReader, ReadHalf, WriteHalf};
use tokio::runtime::Runtime;

pub const COLLECTION: u64 = 9_000_000_100;

pub type Groupe = &'static [(&'static str, fn())];

macro_rules! tests {
    ($($nom:ident)*) => {
        pub const TESTS: crate::scene::Groupe = &[$((stringify!($nom), $nom)),*];
    };
}

pub fn lancer(groupes: &[Groupe]) {
    steam::servir();
    let filtre = std::env::args().skip(1).find(|a| !a.starts_with('-'));
    let mut echecs = Vec::new();
    for (nom, test) in groupes.iter().copied().flatten() {
        if filtre.as_ref().is_some_and(|f| !nom.contains(f.as_str())) {
            continue;
        }
        let debut = Instant::now();
        let ok = std::panic::catch_unwind(test).is_ok();
        let resultat = if ok { "ok" } else { "FAILED" };
        let duree = debut.elapsed().as_millis();
        println!("test {nom} ... {resultat} ({duree} ms)");
        if !ok {
            echecs.push(*nom);
        }
    }
    println!("test result: {} echecs {echecs:?}", echecs.len());
    std::process::exit(i32::from(!echecs.is_empty()));
}

#[derive(Default)]
pub struct Retenu(pub Mutex<Vec<Value>>);

impl Ecran for Retenu {
    fn assistant(&self, etat: &Etat, _: bool) {
        self.0
            .lock()
            .unwrap()
            .push(serde_json::to_value(etat).unwrap());
    }
}

pub struct Scene {
    pub b: Banc,
    pub m: Arc<Moteur>,
    pub a: Arc<Assistant>,
    pub ecran: Arc<Retenu>,
    pub adresse: Adresse,
    pub serveur: Option<Serveur>,
}

pub const COURTS: Delais = Delais {
    reponse: Duration::from_secs(30),
    garde: Duration::ZERO,
};

impl Scene {
    pub fn nouvelle(niveau: Niveau) -> Self {
        Self::avec(Banc::installe(), niveau, COURTS, false)
    }

    pub fn avec(b: Banc, niveau: Niveau, delais: Delais, lecture: bool) -> Self {
        let m = if lecture {
            b.ouvrir_en_lecture()
        } else {
            b.ouvrir()
        };
        m.verifier(None).unwrap();
        let ecran = Arc::new(Retenu::default());
        let a = Assistant::ouvrir(m.clone(), OUTIL.into(), ecran.clone(), delais);
        a.regler(niveau, Vec::new()).unwrap();
        let adresse = Adresse::de("essai", Some(b.racine_du_banc())).unwrap();
        let serveur = Some(Serveur::ouvrir(a.clone(), adresse.clone()).unwrap());
        Scene {
            b,
            m,
            a,
            ecran,
            adresse,
            serveur,
        }
    }

    pub fn client(&self) -> Client {
        Client::nouveau(&self.adresse, "Essai")
    }

    pub fn repondre(&self, accord: bool) -> Value {
        let demande = self.demande();
        let cle = demande["cle"].as_u64().unwrap();
        assert!(self.a.repondre(cle, accord, None));
        demande
    }

    #[allow(dead_code)]
    pub fn accepter_avec(&self, image: String) {
        let cle = self.demande()["cle"].as_u64().unwrap();
        assert!(self.a.repondre(cle, true, Some(image)));
    }

    pub fn demande(&self) -> Value {
        serde_json::to_value(self.a.etat()).unwrap()["demande"].clone()
    }

    pub fn publier_sans(&self, numero: u32, chemins: &[String]) {
        let gma = self.b.gma_en_ligne(numero);
        let restent = gma.fichiers().iter();
        let restent: Vec<Fichier> = restent
            .filter(|f| !chemins.contains(&f.chemin))
            .cloned()
            .collect();
        let entrees: Vec<Entree> = restent
            .iter()
            .map(|f| Entree {
                fichier: f.clone(),
                source: gma.source(&f.chemin).unwrap(),
            })
            .collect();
        let vers = self.b.racine_du_banc().join("sans.gma");
        ecrire_gma(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
        let precedente = self.b.fiche_en_ligne(numero);
        let en_ligne = EnLigne {
            metadonnees: precedente.as_ref(),
            maj_le: 0,
            hors_outil: false,
        };
        let version = Publication {
            steam_id: &OMAR.to_string(),
            auteur: "Omar",
            date: maintenant() - 300,
            note: "Moins",
            comptes: (0, 0, chemins.len() as u32),
            fichiers: &restent,
        };
        let mut fiche = Metadonnees::suivantes(en_ligne, None, version);
        fiche.depart = fiche.version - 1;
        let octets = std::fs::read(vers).unwrap();
        self.b.publier_octets(OMAR, numero, octets, &fiche.ecrire());
    }

    pub fn donner_collection(&self) -> (Vec<String>, String) {
        let miens = self.b.photo(11);
        let suivis = self.b.fichiers(11);
        let modele = suivis.iter().find_map(|c| regles::groupe(c)).unwrap();
        let modele: Vec<String> = suivis
            .iter()
            .filter(|c| regles::groupe(c) == Some(modele))
            .cloned()
            .collect();
        assert!(modele.len() > 1);
        let seul = |c: &&String| regles::groupe(c).is_none();
        let autre = suivis.iter().find(seul).unwrap().clone();
        let mut neufs: Vec<_> = modele
            .iter()
            .map(|c| (c.clone(), miens[c].clone()))
            .collect();
        neufs.push((autre.clone(), b"autre contenu".to_vec()));
        self.b.publier_avec(OMAR, "Omar", 12, &neufs);
        let atelier = &self.b.demo.atelier;
        atelier.installer(self.b.item_id(12)).unwrap();
        atelier
            .ajouter_collection(COLLECTION, "Le serveur", OMAR)
            .unwrap();
        let enfants = [11, 12].map(|n| self.b.item_id(n)).to_vec();
        atelier
            .modifier_item(COLLECTION, |i| i.enfants = enfants)
            .unwrap();
        let lien = Some(COLLECTION.to_string());
        self.m.regler_collection(&self.b.id(11), lien).unwrap();
        (modele, autre)
    }

    pub fn versions(&self) -> Vec<(Id, usize)> {
        let items = self.b.demo.addons.iter().filter(|a| a.id.is_some());
        items
            .map(|a| (self.b.id(a.numero), self.b.nombre_de_versions(a.numero)))
            .collect()
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        drop(self.serveur.take());
        self.m.fermer();
    }
}

pub type Flux = Box<dyn mcp::Flux>;

pub struct Client {
    pub rt: Runtime,
    pub lit: BufReader<ReadHalf<Flux>>,
    pub ecrit: WriteHalf<Flux>,
    pub dernier: u64,
    pub lecture: bool,
}

impl Client {
    pub fn brut(adresse: &Adresse) -> Self {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (lit, ecrit) = split(rt.block_on(adresse.joindre()).unwrap());
        Client {
            rt,
            lit: BufReader::new(lit),
            ecrit,
            dernier: 0,
            lecture: false,
        }
    }

    pub fn nouveau(adresse: &Adresse, nom: &str) -> Self {
        let mut c = Self::brut(adresse);
        let salut = c.saluer(nom, PROTOCOLE).expect("bonjour");
        assert_eq!((salut.nom.as_str(), salut.protocole), (OUTIL, PROTOCOLE));
        c
    }

    pub fn saluer(&mut self, nom: &str, protocole: u32) -> Option<Bonjour> {
        let bonjour = Bonjour {
            protocole,
            nom: nom.into(),
            version: Some("1.0".into()),
            lecture: self.lecture,
        };
        self.rt.block_on(ecrire(&mut self.ecrit, &bonjour)).ok()?;
        self.rt.block_on(lire(&mut self.lit, REPONSE_MAX)).ok()?
    }

    pub fn envoyer(&mut self, outil: &str, arguments: Value) -> u64 {
        self.dernier += 1;
        let Value::Object(arguments) = arguments else {
            panic!()
        };
        let appel = Appel {
            id: self.dernier,
            outil: outil.into(),
            arguments,
        };
        self.rt.block_on(ecrire(&mut self.ecrit, &appel)).unwrap();
        self.dernier
    }

    pub fn recevoir(&mut self) -> Option<Reponse> {
        let attente = Duration::from_secs(60);
        let lue = self.rt.block_on(async {
            tokio::time::timeout(attente, lire(&mut self.lit, REPONSE_MAX)).await
        });
        lue.expect("pas de réponse").ok()?
    }

    pub fn appeler(&mut self, outil: &str, arguments: Value) -> Reponse {
        let id = self.envoyer(outil, arguments);
        let reponse = self.recevoir().expect("connexion coupée");
        assert_eq!(reponse.id, id);
        reponse
    }

    pub fn bon(&mut self, outil: &str, arguments: Value) -> Value {
        let reponse = self.appeler(outil, arguments);
        assert!(!reponse.erreur, "{outil} : {reponse:?}");
        reponse.donnees
    }

    pub fn refus(&mut self, outil: &str, arguments: Value) -> String {
        let reponse = self.appeler(outil, arguments);
        assert!(reponse.erreur, "{outil} : {reponse:?}");
        assert!(!reponse.donnees["error"]["next"]
            .as_str()
            .unwrap()
            .is_empty());
        reponse.donnees["error"]["code"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub fn demander(&mut self, outil: &str, arguments: Value) -> String {
        let vue = self.bon(outil, arguments);
        assert_eq!(vue["status"], "waiting_for_user", "{vue}");
        vue["task_id"].as_str().unwrap().to_owned()
    }

    pub fn fin(&mut self, tache: &str) -> Value {
        let vue = self.bon("wait_for_tasks", json!({"task_ids": [tache]}));
        assert_eq!(vue["all_finished"], true, "{vue}");
        vue["tasks"][0].clone()
    }

    pub fn comparer(&mut self, ids: &[Id]) {
        let vue = self.bon(
            "check_contents",
            json!({"content_ids": ids, "download_online_version": true}),
        );
        let fin = self.fin(vue["task_id"].as_str().unwrap());
        assert_eq!(fin["status"], "done", "{fin}");
    }
}

pub fn laisser_voir() {
    if cfg!(windows) {
        std::thread::sleep(Duration::from_secs(1));
    }
}

pub fn jusqu_a(quoi: &str, vrai: impl Fn() -> bool) {
    let debut = Instant::now();
    while !vrai() {
        assert!(
            debut.elapsed() < Duration::from_secs(30),
            "trop long : {quoi}"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}
