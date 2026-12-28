use super::monde::{Monde, A_PART, SUIVIS};
use std::fs;
use std::time::{Duration, SystemTime};

impl Monde {
    fn contenu_neuf(&mut self, qui: usize) -> Vec<u8> {
        self.numero += 1;
        let mut octets = format!("{} {}", self.joueurs[qui].nom, self.numero).into_bytes();
        let taille = [12, 12, 12, 40, 3_000, 70_000][self.hasard.sous(6)];
        if octets.len() < taille {
            octets.resize(taille, b'.');
        }
        octets
    }

    fn reel(&self, qui: usize, chemin: &str) -> Option<String> {
        let voulu = chemin.to_lowercase();
        let photo = self.photo(qui);
        photo.into_keys().find(|c| c.to_lowercase() == voulu)
    }

    fn poser(&mut self, qui: usize, chemin: &str, octets: &[u8]) {
        let reel = self.reel(qui, chemin).unwrap_or_else(|| chemin.to_owned());
        let cible = self.joueurs[qui].dossier.join(&reel);
        if let Ok(ancien) = fs::read(&cible) {
            self.joueurs[qui].detruits.insert(ancien);
        }
        fs::create_dir_all(cible.parent().unwrap()).unwrap();
        let provisoire = self.dossier.join(format!("ecriture-{}", self.numero));
        fs::write(&provisoire, octets).unwrap();
        self.numero += 1;
        let date = SystemTime::now() - Duration::from_secs(900_000)
            + Duration::from_millis(self.numero * 7);
        fs::File::options()
            .write(true)
            .open(&provisoire)
            .unwrap()
            .set_modified(date)
            .unwrap();
        fs::rename(&provisoire, &cible).unwrap();
    }

    pub(super) fn modifier(&mut self, qui: usize) {
        self.modifier_pendant(qui, false);
    }

    pub(super) fn modifier_pendant(&mut self, qui: usize, outil: bool) {
        let formes = SUIVIS[self.hasard.sous(SUIVIS.len())];
        let chemin = formes[self.hasard.sous(formes.len())];
        let chemin = if self.reel(qui, chemin).is_some() {
            chemin.to_owned()
        } else if outil {
            formes[0].to_lowercase()
        } else {
            formes[0].to_owned()
        };
        let octets = self.contenu_neuf(qui);
        self.poser(qui, &chemin, &octets);
        self.dire(qui, "modifier", &chemin);
    }

    pub(super) fn modifier_a_part(&mut self, qui: usize) {
        let chemin = A_PART[self.hasard.sous(A_PART.len())];
        let octets = self.contenu_neuf(qui);
        self.poser(qui, chemin, &octets);
        self.dire(qui, "fichier à part", chemin);
    }

    fn un_fichier(&mut self, qui: usize) -> Option<String> {
        let photo = self.photo(qui);
        let noms: Vec<String> = photo
            .into_keys()
            .filter(|c| !A_PART.contains(&c.as_str()))
            .collect();
        (!noms.is_empty()).then(|| noms[self.hasard.sous(noms.len())].clone())
    }

    pub(super) fn supprimer(&mut self, qui: usize) {
        if let Some(chemin) = self.un_fichier(qui) {
            let cible = self.joueurs[qui].dossier.join(&chemin);
            let octets = fs::read(&cible).unwrap();
            self.joueurs[qui].detruits.insert(octets);
            fs::remove_file(cible).unwrap();
            self.dire(qui, "supprimer", chemin);
        }
    }

    pub(super) fn renommer(&mut self, qui: usize) {
        let Some(chemin) = self.un_fichier(qui) else {
            return;
        };
        let dossier = self.joueurs[qui].dossier.clone();
        let vers = if self.hasard.chance(2) {
            let (parent, nom) = chemin.rsplit_once('/').unwrap();
            let autre = if nom == nom.to_lowercase() {
                nom.to_uppercase()
            } else {
                nom.to_lowercase()
            };
            format!("{parent}/{autre}")
        } else {
            SUIVIS[self.hasard.sous(SUIVIS.len())][0].to_owned()
        };
        let meme = vers.to_lowercase() == chemin.to_lowercase();
        if !meme && self.reel(qui, &vers).is_some() {
            return;
        }
        fs::create_dir_all(dossier.join(&vers).parent().unwrap()).unwrap();
        fs::rename(dossier.join(&chemin), dossier.join(&vers)).unwrap();
        self.dire(qui, "renommer", format!("{chemin} en {vers}"));
    }

    pub(super) fn vider(&mut self, qui: usize) {
        while self.un_fichier(qui).is_some() {
            self.supprimer(qui);
        }
        self.dire(qui, "vider le dossier", "");
    }

    pub(super) fn copier_du_workshop(&mut self, qui: usize) {
        let en_ligne: Vec<(String, Vec<u8>)> = self.en_ligne().into_iter().collect();
        let (chemin, octets) = en_ligne[self.hasard.sous(en_ligne.len())].clone();
        self.poser(qui, &chemin, &octets);
        self.dire(qui, "copier un fichier en ligne", chemin);
    }
}
