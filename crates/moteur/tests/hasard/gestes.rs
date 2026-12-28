use super::monde::{a_part, demande, groupe, noms, suivis, Monde, ITEM};
use crate::fabrique::Photo;

use super::naif::Naif;
use coeur::types::{Choix, Garder, Phase};
use std::collections::{BTreeMap, BTreeSet};

impl Monde {
    pub(super) fn verifier(&mut self, qui: usize) {
        self.ouvrir(qui);
        let avant = self.photo(qui);
        self.moteur(qui).verifier(None).unwrap();
        assert_eq!(self.photo(qui), avant, "vérifier a changé le dossier");
        self.dire(qui, "vérifier", "");
        self.controler(qui, "vérifier");
    }

    pub(super) fn comparer(&mut self, qui: usize) {
        self.ouvrir(qui);
        let avant = self.photo(qui);
        self.moteur(qui).comparer(vec![ITEM.to_string()]).unwrap();
        let tache = self.attendre(qui);
        assert_eq!(tache.phase, Phase::Fini, "{tache:?}");
        assert_eq!(self.photo(qui), avant, "comparer a changé le dossier");
        self.dire(qui, "comparer", "");
        self.controler(qui, "comparer");
    }

    pub(super) fn cocher(&mut self, qui: usize) {
        let naif = self.naif(qui);
        let chemins: Vec<String> = naif.ecarts.keys().cloned().collect();
        if chemins.is_empty() {
            return;
        }
        let chemin = chemins[self.hasard.sous(chemins.len())].clone();
        let coche = self.hasard.chance(3);
        self.moteur(qui)
            .cocher(&ITEM.to_string(), std::slice::from_ref(&chemin), coche)
            .unwrap();
        self.joueurs[qui].cases.insert(groupe(&chemin), coche);
        self.dire(qui, "cocher", format!("{chemin} {coche}"));
        self.verifier(qui);
    }

    pub(super) fn attendu(&self, qui: usize, choisis: Option<&[String]>) -> Option<Photo> {
        let naif = self.naif(qui);
        let base_juste = self.base_juste(qui);
        if !base_juste && !(naif.evident() && self.joueurs[qui].base.is_some()) {
            return None;
        }
        let a_jour = Naif::nouveau(Some(&naif.en_ligne), &naif.dossier, &naif.en_ligne);
        a_jour.publier(|c| match choisis {
            Some(liste) => liste.iter().any(|l| groupe(l) == groupe(c)),
            None => a_jour.coche(c, &self.joueurs[qui].cases),
        })
    }

    pub(super) fn noter_publication(&mut self, qui: usize, avant: &Photo, apres: Photo) {
        let naif = Naif::nouveau(Some(avant), &suivis(&self.photo(qui)), &apres);
        let rang = self.versions() - 1;
        let j = &mut self.joueurs[qui];
        j.rang = rang;
        for chemin in avant.keys().chain(apres.keys()) {
            if avant.get(chemin) != apres.get(chemin) {
                j.cases.remove(&groupe(chemin));
            }
        }
        for chemin in naif.ecarts.keys() {
            if !naif.dossier.contains_key(chemin) {
                j.cases.insert(groupe(chemin), false);
            }
        }
        j.base = Some(apres);
    }

    pub(super) fn publier(&mut self, qui: usize) {
        self.ouvrir(qui);
        let choisis = self.hasard.chance(4).then(|| {
            let naif = self.naif(qui);
            let chemins: Vec<String> = naif.ecarts.into_keys().collect();
            chemins
                .into_iter()
                .filter(|_| self.hasard.chance(2))
                .collect::<Vec<_>>()
        });
        let avant = self.photo(qui);
        let (versions, en_ligne) = (self.versions(), self.en_ligne());
        let base_juste = self.base_juste(qui);
        let attendu = self.attendu(qui, choisis.as_deref());
        self.moteur(qui)
            .publier(vec![demande(choisis.clone())])
            .unwrap();
        let tache = self.attendre(qui);
        self.dire(
            qui,
            "publier",
            format!(
                "{:?} {:?}",
                tache.phase,
                tache.erreur.as_ref().map(|e| &e.code)
            ),
        );
        assert_eq!(self.photo(qui), avant, "publier a changé le dossier");
        let connue = self
            .moteur(qui)
            .lister_contents()
            .pop()
            .unwrap()
            .a_telecharger
            == Some(0);
        match attendu {
            Some(attendu) if tache.phase == Phase::Fini => {
                assert_eq!(self.versions(), versions + 1);
                assert_eq!(
                    noms(&self.en_ligne()),
                    noms(&attendu),
                    "contenu publié, choisis {choisis:?}, cases {:?}",
                    self.joueurs[qui].cases
                );
                assert_eq!(self.en_ligne(), attendu, "contenu publié");
                self.noter_publication(qui, &en_ligne, attendu);
            }
            Some(_) => assert!(!connue && !base_juste, "publication attendue, {tache:?}"),
            None => {
                assert_ne!(
                    tache.phase,
                    Phase::Fini,
                    "rien ne devait partir : {tache:?}"
                );
                assert_eq!(
                    self.versions(),
                    versions,
                    "une version est partie sans droit"
                );
            }
        }
        self.sans_reste(qui, "publier");
        self.controler(qui, "publier");
    }

    pub(super) fn recuperer(&mut self, qui: usize) {
        self.ouvrir(qui);
        let avant = self.photo(qui);
        let naif = self.naif(qui);
        self.moteur(qui).recuperer(vec![ITEM.to_string()]).unwrap();
        let tache = self.attendre(qui);
        self.dire(
            qui,
            "récupérer",
            format!(
                "{:?} {:?}",
                tache.phase,
                tache.erreur.as_ref().map(|e| &e.code)
            ),
        );
        self.verdict(
            qui,
            &avant,
            naif.recuperer(&BTreeMap::new()),
            tache.phase == Phase::Fini,
            "récupérer",
        );
        self.controler(qui, "récupérer");
    }

    pub(super) fn verdict(
        &mut self,
        qui: usize,
        avant: &Photo,
        attendu: Result<Photo, ()>,
        reussi: bool,
        geste: &str,
    ) {
        let apres = self.photo(qui);
        match attendu {
            Ok(attendu) => {
                assert!(reussi, "{geste} devait réussir");
                assert_eq!(noms(&suivis(&apres)), noms(&attendu), "{geste} : dossier");
                assert_eq!(suivis(&apres), attendu, "{geste} : contenus");
                assert_eq!(a_part(&apres), a_part(avant), "{geste} : fichiers à part");
                self.joueurs[qui].base = Some(self.en_ligne());
                self.joueurs[qui].rang = self.versions() - 1;
            }
            Err(()) => {
                assert!(!reussi, "{geste} devait demander un choix");
                assert_eq!(&apres, avant, "{geste} refusé a changé le dossier");
            }
        }
        self.rien_perdu(qui, avant, geste);
        self.sans_reste(qui, geste);
    }

    pub(super) fn resoudre(&mut self, qui: usize) {
        self.comparer(qui);
        if self.joueurs[qui].base.is_none() && self.naif(qui).vide() {
            return;
        }
        let naif = self.naif(qui);
        if naif.vide() {
            return;
        }
        let mut choix = BTreeMap::new();
        let oubli = self.hasard.chance(6);
        let cles: BTreeSet<String> = naif.ecarts.keys().map(|c| groupe(c)).collect();
        let conflits = naif.conflits();
        for cle in cles {
            let garder = if self.hasard.chance(2) {
                Garder::Mien
            } else {
                Garder::Leur
            };
            if (conflits.contains(&cle) && !oubli) || self.hasard.chance(5) {
                choix.insert(cle, garder);
            }
        }
        let liste: Vec<Choix> = naif
            .ecarts
            .keys()
            .filter_map(|chemin| {
                let garder = *choix.get(&groupe(chemin))?;
                Some(Choix {
                    chemin: chemin.clone(),
                    garder,
                })
            })
            .collect();
        let avant = self.photo(qui);
        let resultat = self.moteur(qui).resoudre(&ITEM.to_string(), liste);
        self.dire(
            qui,
            "résoudre",
            format!("{choix:?} {:?}", resultat.as_ref().err().map(|e| &e.code)),
        );
        let attendu = naif.recuperer(&choix);
        if attendu.is_ok() && naif.base.is_none() && !naif.ecarts.is_empty() {
            for chemin in naif.ecarts.keys() {
                let laisse = !naif.dossier.contains_key(chemin)
                    && choix.get(&groupe(chemin)) == Some(&Garder::Mien);
                if laisse {
                    self.joueurs[qui].cases.insert(groupe(chemin), false);
                }
            }
        }
        self.verdict(qui, &avant, attendu, resultat.is_ok(), "résoudre");
        self.controler(qui, "résoudre");
    }
}
