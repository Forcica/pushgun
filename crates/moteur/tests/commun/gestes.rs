use super::banc::Banc;
use super::serveurs::FauxDiscord;
use super::PATIENCE;
use coeur::types::{
    Content, DemandeEnvoi, Etat, LienPropose, OrigineLien, Phase, SalonVoulu, Sens, Tache,
};
use moteur::Moteur;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub fn lies(m: &Moteur) -> Vec<Content> {
    let mut contents = m.lister_contents();
    contents.retain(|c| c.etat != Etat::Distant);
    contents
}

#[allow(dead_code)]
pub fn sans_vignettes(content: Content) -> Content {
    Content {
        vignettes: Vec::new(),
        ..content
    }
}

#[allow(dead_code)]
pub fn tout_annoncer(url: String) -> SalonVoulu {
    SalonVoulu {
        id: None,
        nom: String::new(),
        url: Some(url),
        contents: None,
        contributeurs: false,
    }
}

impl Banc {
    pub fn content(&self, m: &Moteur, numero: u32) -> Content {
        let id = self.id(numero);
        lies(m).into_iter().find(|c| c.id == id).unwrap()
    }

    pub fn demande(&self, numero: u32, note: &str) -> DemandeEnvoi {
        DemandeEnvoi {
            id: self.id(numero),
            chemins: None,
            exclure: Vec::new(),
            note: note.into(),
            discord: true,
            retraits_confirmes: false,
        }
    }

    pub fn lien(&self, numero: u32) -> LienPropose {
        let dossier = self.dossier(numero);
        LienPropose {
            dossier: Some(dossier.display().to_string()),
            taille: None,
            nom: String::new(),
            id: Some(self.id(numero)),
            titre_workshop: Some(self.du_numero(numero).titre.to_owned()),
            origine: OrigineLien::Aucune,
            vide: false,
            ignore: false,
            maj_le: None,
            fichiers: None,
            a_telecharger: None,
            image: None,
            types: Vec::new(),
        }
    }

    pub fn poser_racine(&self, m: &Moteur) {
        let mut reglages = m.lire_reglages();
        reglages.dossiers = self.dossiers();
        m.ecrire_reglages(reglages).unwrap();
    }

    pub fn lier_tout(&self, m: &Arc<Moteur>) {
        self.poser_racine(m);
        let numeros = self.demo.addons.iter().filter(|a| a.id.is_some());
        let liens = numeros.map(|a| self.lien(a.numero)).collect();
        m.enregistrer_liens(liens).unwrap();
    }

    pub fn patienter(&self, m: &Moteur, pret: impl Fn() -> bool) {
        let debut = Instant::now();
        while !pret() {
            assert!(
                debut.elapsed() < PATIENCE,
                "trop long : {:#?}\n{}",
                m.lister_taches(),
                fs::read_to_string(m.journal().chemin()).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn jusqu_a(&self, m: &Moteur, pret: impl Fn(&[Tache]) -> bool) {
        self.patienter(m, || {
            let taches = m.lister_taches();
            !taches.is_empty() && pret(&taches)
        });
    }

    pub fn attendre(&self, m: &Moteur) -> Vec<Tache> {
        self.patienter(m, || !m.travaille());
        let mut taches = m.lister_taches();
        taches.retain(|t| t.sens != Sens::Comparer);
        taches
    }

    pub fn attendre_tout(&self, m: &Moteur) -> Vec<Tache> {
        let finie = |t: &Tache| {
            matches!(
                t.phase,
                Phase::Fini | Phase::Bloque | Phase::Echec | Phase::Annule
            )
        };
        self.patienter(m, || m.lister_taches().iter().all(finie));
        m.lister_taches()
    }

    #[allow(dead_code)]
    pub fn poster_vers(&self, prefixe: &str) {
        *self.discord.lock().unwrap() = Some(prefixe.to_owned());
    }

    #[allow(dead_code)]
    pub fn images_de(&self, prefixe: &str) {
        *self.images.lock().unwrap() = Some(prefixe.to_owned());
    }

    pub fn discord(&self) -> FauxDiscord {
        let faux = FauxDiscord::nouveau();
        *self.discord.lock().unwrap() = Some(faux.prefixe.clone());
        faux
    }
}
