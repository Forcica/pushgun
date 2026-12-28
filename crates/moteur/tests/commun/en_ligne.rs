use super::banc::Banc;
use super::fabrique::{ecrire_gma, maintenant, Photo};
use coeur::gma::{self, EnTete, Entree, Gma, Source};
use coeur::types::Fichier;
use coeur::version::{EnLigne, Metadonnees, Publication};
use coeur::Suivi;
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use steam::simule::{ItemSimule, PublicationSimulee};

impl Banc {
    pub fn item(&self, numero: u32) -> ItemSimule {
        self.demo.atelier.item(self.item_id(numero)).unwrap()
    }

    pub fn nombre_de_versions(&self, numero: u32) -> usize {
        self.item(numero).versions.len()
    }

    pub fn fiche_en_ligne(&self, numero: u32) -> Option<Metadonnees> {
        Metadonnees::lire(&self.item(numero).versions.last()?.metadonnees)
    }

    pub fn version(&self, numero: u32) -> u32 {
        self.fiche_en_ligne(numero).map_or(0, |f| f.version)
    }

    pub fn chemin_gma_en_ligne(&self, numero: u32) -> PathBuf {
        let rang = self.nombre_de_versions(numero) - 1;
        self.demo
            .atelier
            .gma_en_ligne(self.item_id(numero), rang)
            .unwrap()
    }

    pub fn gma_en_ligne(&self, numero: u32) -> Gma {
        Gma::ouvrir(&self.chemin_gma_en_ligne(numero)).unwrap()
    }

    pub fn photo_en_ligne(&self, numero: u32) -> Photo {
        let gma = self.gma_en_ligne(numero);
        gma.fichiers()
            .iter()
            .map(|f| {
                let octets = gma.lire(&f.chemin, u64::MAX).unwrap().unwrap();
                (f.chemin.clone(), octets)
            })
            .collect()
    }

    pub fn chemins_en_ligne(&self, numero: u32) -> BTreeSet<String> {
        let gma = self.gma_en_ligne(numero);
        gma.fichiers().iter().map(|f| f.chemin.clone()).collect()
    }

    #[allow(dead_code)]
    pub fn image_en_ligne(&self, id: &str) -> Option<Vec<u8>> {
        let adresse = self.demo.atelier.item(id.parse().unwrap()).unwrap().image?;
        let nom = adresse.rsplit('/').next().unwrap();
        Some(fs::read(self.demo.images.join(nom)).unwrap())
    }

    // ─── Publier comme un autre ──────────────────────────────────────────────────────────────────

    fn enrichir(&self, numero: u32, neufs: &[(String, Vec<u8>)]) -> (Vec<u8>, Vec<Fichier>) {
        let mut contenu = self.photo_en_ligne(numero);
        contenu.extend(neufs.iter().cloned());
        ecrire_gma(&contenu)
    }

    pub fn fiche_de(
        &self,
        numero: u32,
        auteur: &str,
        par: u64,
        date: u64,
        fichiers: &[Fichier],
    ) -> Metadonnees {
        let precedente = self.fiche_en_ligne(numero);
        let en_ligne = EnLigne {
            metadonnees: precedente.as_ref(),
            maj_le: 0,
            hors_outil: false,
        };
        let mut fiche = Metadonnees::suivantes(
            en_ligne,
            None,
            Publication {
                steam_id: &par.to_string(),
                auteur,
                date,
                note: "D'un collègue",
                comptes: (1, 0, 0),
                fichiers,
            },
        );
        fiche.depart = fiche.version - 1;
        fiche
    }

    fn sa_fiche(&self, numero: u32, auteur: &str, par: u64, fichiers: &[Fichier]) -> String {
        self.fiche_de(numero, auteur, par, maintenant() - 300, fichiers)
            .ecrire()
    }

    pub fn fiche_suivante(&self, numero: u32, auteur: &str, par: u64) -> String {
        self.sa_fiche(numero, auteur, par, self.gma_en_ligne(numero).fichiers())
    }

    pub fn publier_comme(&self, par: u64, auteur: &str, numero: u32) {
        let (gma, fiche) = self.preparer_comme(par, auteur, numero);
        self.publier_octets(par, numero, gma, &fiche);
    }

    pub fn preparer_comme(&self, par: u64, auteur: &str, numero: u32) -> (Vec<u8>, String) {
        let neuf = format!("lua/autorun/de_{}.lua", auteur.to_lowercase());
        let (gma, fichiers) = self.enrichir(numero, &[(neuf, b"-- neuf".to_vec())]);
        (gma, self.sa_fiche(numero, auteur, par, &fichiers))
    }

    pub fn publier_avec(&self, par: u64, auteur: &str, numero: u32, neufs: &[(String, Vec<u8>)]) {
        let (gma, fichiers) = self.enrichir(numero, neufs);
        let fiche = self.sa_fiche(numero, auteur, par, &fichiers);
        self.publier_octets(par, numero, gma, &fiche);
    }

    pub fn grossir(&self, numero: u32, nombre: usize) {
        let neufs: Vec<(String, Vec<u8>)> = (0..nombre)
            .map(|n| {
                let chemin = format!("materials/gros/{}/{n:05}.vmt", n % 40);
                (chemin, vec![(n % 251) as u8; 4_000])
            })
            .collect();
        let (gma, fichiers) = self.enrichir(numero, &neufs);
        let fiche = self.sa_fiche(numero, "Omar", steam::demo::OMAR, &fichiers);
        self.publier_octets(steam::demo::OMAR, numero, gma, &fiche);
    }

    pub fn publier_brut(
        &self,
        par: u64,
        numero: u32,
        neufs: &[(&str, &[u8])],
        fiche: &str,
        avance: u64,
    ) {
        let neufs: Vec<_> = neufs
            .iter()
            .map(|(c, o)| ((*c).to_owned(), o.to_vec()))
            .collect();
        let (gma, _) = self.enrichir(numero, &neufs);
        self.demo.atelier.avancer_horloge(maintenant() + avance);
        self.publier_octets(par, numero, gma, fiche);
    }

    pub fn publier_octets(&self, par: u64, numero: u32, gma: Vec<u8>, fiche: &str) {
        self.demo
            .atelier
            .publier_comme(&PublicationSimulee {
                par,
                id: self.item_id(numero),
                gma,
                note: String::new(),
                metadonnees: fiche.to_owned(),
            })
            .unwrap();
    }
}
