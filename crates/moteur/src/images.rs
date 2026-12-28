use crate::discord::agent;
use crate::Moteur;
use coeur::types::{Id, ImageRecue};
use coeur::{ecrire_atomique, Resultat};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::{Atelier, Details, Nature};
use ureq::http::Uri;

const TAILLE_MAX: u64 = 4 * 1024 * 1024;

const PLACE_MAX: u64 = 200_000_000;

const EN_MEME_TEMPS: usize = 4;

const PAUSE_APRES_UN_ECHEC: Duration = Duration::from_mins(10);

// ─── Aller les chercher ──────────────────────────────────────────────────────────────────────────

pub enum Galerie {
    Internet,
    Essai { prefixe: String },
    Dossier(PathBuf),
}

impl Galerie {
    fn lire(&self, adresse: &str) -> Option<Vec<u8>> {
        match self {
            Galerie::Dossier(dossier) => {
                let nom = adresse
                    .rsplit('/')
                    .next()
                    .filter(|n| !n.contains(['\\', ':']))?;
                fs::read(dossier.join(nom)).ok()
            }
            Galerie::Essai { prefixe } if adresse.starts_with(prefixe) => telecharger(adresse),
            _ if adresse_permise(adresse) => telecharger(adresse),
            _ => None,
        }
    }
}

fn adresse_permise(adresse: &str) -> bool {
    adresse.parse::<Uri>().is_ok_and(|uri| {
        let hote = uri.authority().map_or("", |a| a.as_str());
        uri.scheme_str() == Some("https") && !hote.is_empty() && !hote.contains('@')
    })
}

fn telecharger(adresse: &str) -> Option<Vec<u8>> {
    let mut reponse = agent().get(adresse).call().ok()?;
    if reponse.status().as_u16() != 200 {
        return None;
    }
    let mut octets = Vec::new();
    let corps = reponse.body_mut().as_reader();
    corps.take(TAILLE_MAX + 1).read_to_end(&mut octets).ok()?;
    (octets.len() as u64 <= TAILLE_MAX).then_some(octets)
}

fn genre(octets: &[u8]) -> Option<&'static str> {
    match octets {
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("webp"),
        _ => None,
    }
}

// ─── Les garder ──────────────────────────────────────────────────────────────────────────────────

#[derive(Clone)]
struct Voulue {
    id: steam::Id,
    adresse: String,
    marque: String,
}

impl Voulue {
    fn de(details: &Details) -> Option<Self> {
        let adresse = details.image.clone()?;
        let mut empreinte = DefaultHasher::new();
        (&adresse, details.maj_le).hash(&mut empreinte);
        Some(Voulue {
            id: details.id,
            marque: format!("{:016x}", empreinte.finish()),
            adresse,
        })
    }
}

struct Gardee {
    marque: String,
    fichier: PathBuf,
}

#[derive(Default)]
struct Attente {
    file: VecDeque<Voulue>,
    prevues: HashSet<steam::Id>,
    ratees: HashMap<steam::Id, Instant>,
    actifs: usize,
}

pub struct Images {
    dossier: PathBuf,
    galerie: Galerie,
    dites: Mutex<HashMap<steam::Id, Option<Voulue>>>,
    gardees: Mutex<HashMap<steam::Id, Gardee>>,
    attente: Mutex<Attente>,
}

impl Images {
    pub fn dans(dossier: PathBuf, galerie: Galerie) -> Self {
        Images {
            gardees: Mutex::new(retrouver(&dossier)),
            dossier,
            galerie,
            dites: Mutex::default(),
            attente: Mutex::default(),
        }
    }

    pub fn dossier(&self) -> &Path {
        &self.dossier
    }

    pub fn noter(&self, details: &Details) {
        if !details.trouve {
            return;
        }
        let voulue = Voulue::de(details);
        if voulue.is_none() {
            if let Some(ancienne) = self.gardees.lock().remove(&details.id) {
                let _ = fs::remove_file(ancienne.fichier);
            }
        }
        self.dites.lock().insert(details.id, voulue);
    }

    pub fn fichier(&self, id: steam::Id) -> Option<PathBuf> {
        self.gardees.lock().get(&id).map(|g| g.fichier.clone())
    }

    fn inconnues(&self, ids: &[steam::Id]) -> Vec<steam::Id> {
        let dites = self.dites.lock();
        let inconnues = ids.iter().filter(|id| !dites.contains_key(id));
        inconnues.copied().collect()
    }

    fn prevoir(&self, ids: &[steam::Id]) -> usize {
        let manquantes: Vec<Voulue> = {
            let (dites, gardees) = (self.dites.lock(), self.gardees.lock());
            ids.iter()
                .filter_map(|id| dites.get(id)?.clone())
                .filter(|v| gardees.get(&v.id).is_none_or(|g| g.marque != v.marque))
                .collect()
        };
        let mut attente = self.attente.lock();
        for voulue in manquantes {
            let ratee = attente.ratees.get(&voulue.id);
            if ratee.is_none_or(|quand| quand.elapsed() >= PAUSE_APRES_UN_ECHEC)
                && attente.prevues.insert(voulue.id)
            {
                attente.file.push_back(voulue);
            }
        }
        let neufs = attente.file.len().min(EN_MEME_TEMPS - attente.actifs);
        attente.actifs += neufs;
        neufs
    }

    fn suivante(
        &self,
        arret: bool,
        suivis: &HashSet<steam::Id>,
        patienter: bool,
    ) -> Option<Voulue> {
        let mut attente = self.attente.lock();
        if arret {
            attente.file.clear();
        }
        let premier = attente.file.iter().position(|v| suivis.contains(&v.id));
        let rang = premier.or((!patienter).then_some(0));
        let suivante = rang.and_then(|rang| attente.file.remove(rang));
        if suivante.is_none() {
            attente.actifs -= 1;
        }
        suivante
    }

    fn prendre(&self, voulue: &Voulue) -> Option<PathBuf> {
        let fichier = self.galerie.lire(&voulue.adresse).and_then(|octets| {
            let nom = format!("{}-{}.{}", voulue.id, voulue.marque, genre(&octets)?);
            let fichier = self.dossier.join(nom);
            ecrire_atomique(&fichier, &octets).ok()?;
            Some(fichier)
        });
        let mut attente = self.attente.lock();
        attente.prevues.remove(&voulue.id);
        let Some(fichier) = fichier else {
            attente.ratees.insert(voulue.id, Instant::now());
            return None;
        };
        attente.ratees.remove(&voulue.id);
        drop(attente);
        let encore =
            matches!(self.dites.lock().get(&voulue.id), Some(Some(v)) if v.marque == voulue.marque);
        if !encore {
            let _ = fs::remove_file(fichier);
            return None;
        }
        let neuve = Gardee {
            marque: voulue.marque.clone(),
            fichier: fichier.clone(),
        };
        let ancienne = self.gardees.lock().insert(voulue.id, neuve);
        if let Some(ancienne) = ancienne.filter(|a| a.fichier != fichier) {
            let _ = fs::remove_file(ancienne.fichier);
        }
        Some(fichier)
    }
}

fn retrouver(dossier: &Path) -> HashMap<steam::Id, Gardee> {
    crate::apercus::borner(dossier, PLACE_MAX);
    let mut gardees = HashMap::new();
    for entree in fs::read_dir(dossier).into_iter().flatten().flatten() {
        let fichier = entree.path();
        let nom = fichier
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned());
        let lue = nom.as_deref().and_then(|n| {
            let (id, marque) = n.split_once('-')?;
            Some((id.parse().ok()?, marque.to_owned()))
        });
        let Some((id, marque)) = lue else {
            continue;
        };
        if let Some(double) = gardees.insert(id, Gardee { marque, fichier }) {
            let _ = fs::remove_file(double.fichier);
        }
    }
    gardees
}

// ─── Attendre la lecture des dossiers ────────────────────────────────────────────────────────────

pub(crate) struct LectureEnCours<'a>(&'a Arc<Moteur>);

impl<'a> LectureEnCours<'a> {
    pub fn nouvelle(moteur: &'a Arc<Moteur>) -> Self {
        moteur.lectures_en_cours.fetch_add(1, Ordering::SeqCst);
        Self(moteur)
    }
}

impl Drop for LectureEnCours<'_> {
    fn drop(&mut self) {
        if self.0.lectures_en_cours.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.chercher_images(&[]);
        }
    }
}

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn dossier_des_images(&self) -> &Path {
        self.images.dossier()
    }

    pub fn demander_images(self: &Arc<Self>, ids: Vec<Id>) -> Resultat<()> {
        let ids: Vec<steam::Id> = ids.iter().filter_map(|id| id.parse().ok()).collect();
        for id in &ids {
            if let Some(image) = self.image(*id) {
                self.dire_image(*id, image);
            }
        }
        self.lancer("images", move |m| {
            let inconnues = m.images.inconnues(&ids);
            if !inconnues.is_empty() && m.atelier.etat().connecte {
                if let Ok(lus) = m.atelier.details(&inconnues) {
                    lus.iter().for_each(|d| m.images.noter(d));
                }
                m.laisser_dormir();
            }
            m.chercher_images(&ids);
        });
        Ok(())
    }

    pub(crate) fn image(&self, id: steam::Id) -> Option<String> {
        self.images.fichier(id).map(|f| (self.adresse)(&f))
    }

    pub(crate) fn chercher_images(self: &Arc<Self>, ids: &[steam::Id]) {
        for _ in 0..self.images.prevoir(ids) {
            self.lancer("images", |m| {
                while let Some(voulue) = m.image_suivante() {
                    if m.images.prendre(&voulue).is_some() {
                        m.image_arrivee(voulue.id);
                    }
                }
            });
        }
    }

    fn image_suivante(&self) -> Option<Voulue> {
        let suivis = self.toutes().iter().map(|f| f.item).collect();
        let patienter = self.lectures_en_cours.load(Ordering::SeqCst) > 0;
        self.images
            .suivante(self.fermeture.demandee(), &suivis, patienter)
    }

    fn image_arrivee(&self, id: steam::Id) {
        let Some(image) = self.image(id) else {
            return;
        };
        if let Ok(fiche) = self.fiche(&id.to_string()) {
            fiche.etat.lock().content.image = Some(image.clone());
            self.montrer(&fiche);
        }
        self.dire_image(id, image);
    }

    fn dire_image(&self, id: steam::Id, image: String) {
        self.sortie.image(&ImageRecue {
            id: id.to_string(),
            image,
        });
    }

    pub(crate) fn noter_images(&self, items: &[Details]) {
        let addons = items.iter().filter(|d| d.nature == Nature::Content);
        addons.for_each(|d| self.images.noter(d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seulement_en_https() {
        assert!(adresse_permise("https://images.exemple.com/ugc/1/ABC/"));
        for refusee in [
            "http://images.exemple.com/1.png",
            "file:///C:/Windows/win.ini",
            "https://quelqu.un@exemple.com/1.png",
            "https:///1.png",
            "//images.exemple.com/1.png",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!adresse_permise(refusee), "{refusee}");
        }
    }

    #[test]
    fn seulement_des_images() {
        assert_eq!(genre(b"\x89PNG\r\n\x1a\n"), Some("png"));
        assert_eq!(genre(b"\xff\xd8\xff\xe0"), Some("jpg"));
        assert_eq!(genre(b"GIF89a"), Some("gif"));
        assert_eq!(genre(b"RIFF\x01\x02\x03\x04WEBPVP8 "), Some("webp"));
        for refuse in [
            b"<svg onload=alert(1)>".as_slice(),
            b"<html>",
            b"RIFF\x01\x02\x03\x04WAVE",
            b"MZ",
            b"",
        ] {
            assert_eq!(genre(refuse), None);
        }
    }

    #[test]
    fn la_galerie_reste_dans_son_dossier() {
        let bac = tempfile::tempdir().unwrap();
        fs::write(bac.path().join("secret.txt"), "x").unwrap();
        fs::create_dir(bac.path().join("images")).unwrap();
        fs::write(bac.path().join("images/1.png"), "y").unwrap();
        let galerie = Galerie::Dossier(bac.path().join("images"));
        assert_eq!(galerie.lire("https://x/1.png"), Some(b"y".to_vec()));
        for refusee in ["https://x/..\\secret.txt", "https://x/..", "https://x/"] {
            assert_eq!(galerie.lire(refusee), None, "{refusee}");
        }
    }
}
