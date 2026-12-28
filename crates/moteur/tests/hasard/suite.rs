use super::monde::{lire_dossier, suivis, Joueur, Monde, ITEM};
use crate::fabrique::{maintenant, Photo};
use crate::hasard::Hasard;

use coeur::types::{Choix, Etat, Garder, Phase, Sens, Tache};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::time::{Duration, Instant};
use steam::demo::{HUGO, LINA, OMAR};
use steam::simule::{AtelierSimule, Reglages as Simulation};
use steam::Delais;

pub(super) fn une_suite(graine: u64, pas: usize) -> BTreeMap<&'static str, u32> {
    let bac = tempfile::tempdir().unwrap();
    let racine = bac.path().to_path_buf();
    let mut hasard = Hasard::nouveau(graine);
    for _ in 0..5 {
        let _ = hasard.tirer();
    }
    let atelier = AtelierSimule::ouvrir(
        &racine.join("atelier"),
        LINA,
        Simulation::default(),
        Delais::courts(),
    )
    .unwrap();
    let comptes = [("lina", LINA), ("omar", OMAR), ("hugo", HUGO)];
    for (nom, compte) in comptes {
        atelier.nommer(compte, nom).unwrap();
    }
    atelier
        .ajouter_item(ITEM, "Essai", LINA, &[OMAR, HUGO])
        .unwrap();
    let horloge = [
        maintenant() - 600,
        maintenant() - 90_000,
        maintenant() + 86_400,
    ];
    atelier.avancer_horloge(horloge[hasard.sous(3)]);
    let nombre = 2 + hasard.sous(2);
    let mut m = Monde {
        dossier: racine.clone(),
        atelier,
        joueurs: Vec::new(),
        hasard,
        numero: 0,
        gestes: BTreeMap::new(),
        bavard: std::env::var("HASARD_BAVARD").is_ok(),
    };
    for (nom, compte) in comptes.into_iter().take(nombre) {
        let dossier = racine.join(nom).join("Mes Contents/Essai");
        fs::create_dir_all(&dossier).unwrap();
        m.joueurs.push(Joueur {
            nom,
            compte,
            dossier,
            moteur: None,
            base: None,
            rang: usize::MAX,
            cases: BTreeMap::new(),
            detruits: HashSet::new(),
        });
    }
    for _ in 0..6 {
        m.modifier(0);
    }
    let premiere = suivis(&lire_dossier(&m.joueurs[0].dossier));
    let premiere = if premiere.is_empty() {
        Photo::from([("lua/z.lua".to_owned(), b"premiere".to_vec())])
    } else {
        premiere
    };
    m.publier_ailleurs(&premiere, "");
    for qui in 0..nombre {
        m.ouvrir(qui);
        let moteur = m.joueurs[qui].moteur.clone().unwrap();
        let mut reglages = moteur.lire_reglages();
        let dossier = m.joueurs[qui].dossier.clone();
        reglages.dossiers = vec![dossier.parent().unwrap().display().to_string()];
        moteur.ecrire_reglages(reglages).unwrap();
        let lien = serde_json::from_value(serde_json::json!({
            "dossier": dossier, "taille": null, "nom": "Essai", "id": ITEM.to_string(),
            "titreWorkshop": "Essai", "origine": "aucune", "vide": false, "ignore": false,
            "majLe": null, "fichiers": null, "aTelecharger": null, "image": null
        }));
        moteur.enregistrer_liens(vec![lien.unwrap()]).unwrap();
        m.comparer(qui);
    }
    for n in 0..pas {
        let qui = m.hasard.sous(nombre);
        if m.bavard {
            println!("-- pas {n}");
        }
        m.un_pas(qui);
    }
    for qui in 0..nombre {
        m.regler_tout(qui);
    }
    for joueur in &mut m.joueurs {
        if let Some(moteur) = joueur.moteur.take() {
            moteur.fermer();
        }
    }
    m.gestes
}

impl Monde {
    fn un_pas(&mut self, qui: usize) {
        match self.hasard.sous(44) {
            0..=7 => self.modifier(qui),
            8 => self.modifier_a_part(qui),
            9..=10 => self.supprimer(qui),
            11..=12 => self.renommer(qui),
            13 => self.copier_du_workshop(qui),
            14 if self.hasard.chance(4) => self.vider(qui),
            14..=16 => self.cocher(qui),
            17..=22 => self.publier(qui),
            23..=26 => self.recuperer(qui),
            27..=30 => self.resoudre(qui),
            31..=32 => self.autre_outil(),
            33 => {
                self.fermer(qui);
                self.ouvrir(qui);
                self.dire(qui, "relancer", "");
                self.verifier(qui);
            }
            34..=35 => self.couper(qui),
            36..=37 => self.travailler_pendant(qui),
            38 => self.comparer(qui),
            39..=41 => self.publier_en_panne(qui),
            42 => {
                self.fermer(qui);
                self.regarder(qui);
                self.verifier(qui);
            }
            _ => self.verifier(qui),
        }
    }

    fn regler_tout(&mut self, qui: usize) {
        self.comparer(qui);
        let naif = self.naif(qui);
        if naif.vide() {
            self.recuperer(qui);
            return;
        }
        let liste: Vec<Choix> = naif
            .ecarts
            .keys()
            .map(|c| Choix {
                chemin: c.clone(),
                garder: Garder::Leur,
            })
            .collect();
        let avant = self.photo(qui);
        if !liste.is_empty() {
            self.moteur(qui).resoudre(&ITEM.to_string(), liste).unwrap();
            self.rien_perdu(qui, &avant, "tout reprendre en ligne");
            self.joueurs[qui].base = Some(self.en_ligne());
            self.joueurs[qui].rang = self.versions() - 1;
        }
        self.verifier(qui);
        assert_eq!(suivis(&self.photo(qui)), self.en_ligne());
        let content = self.moteur(qui).lister_contents().pop().unwrap();
        assert_eq!(content.etat, Etat::AJour);
        let _ = Sens::Publier;
    }
}

pub(super) fn active(t: &Tache) -> bool {
    !matches!(
        t.phase,
        Phase::Fini | Phase::Bloque | Phase::Echec | Phase::Annule
    )
}

// ─── Contrôles ───────────────────────────────────────────────────────────────────────────────────

impl Monde {
    pub(super) fn rien_perdu(&self, qui: usize, avant: &Photo, geste: &str) {
        let j = &self.joueurs[qui];
        let mut gardes: HashSet<Vec<u8>> = self.photo(qui).into_values().collect();
        let sauvegardes = self
            .dossier
            .join(j.nom)
            .join(moteur::dossier_des_sauvegardes("Essai"));
        gardes.extend(lire_dossier(&sauvegardes).into_values());
        for (chemin, octets) in avant {
            assert!(
                gardes.contains(octets) || j.detruits.contains(octets),
                "{} a perdu {chemin} après {geste} : {:?}",
                j.nom,
                String::from_utf8_lossy(octets)
            );
        }
    }

    pub(super) fn sans_reste(&self, qui: usize, geste: &str) {
        let j = &self.joueurs[qui];
        assert!(
            !j.dossier.join(".recuperation").exists(),
            "{geste} laisse .recuperation chez {}",
            j.nom
        );
    }

    pub(super) fn attendre(&self, qui: usize) -> Tache {
        let m = self.moteur(qui);
        let debut = Instant::now();
        while m.travaille() || m.lister_taches().iter().any(active) {
            assert!(
                debut.elapsed() < Duration::from_secs(40),
                "{} : l'outil est bloqué, {:#?}",
                self.joueurs[qui].nom,
                m.lister_taches().last()
            );
            std::thread::sleep(Duration::from_millis(2));
        }
        m.lister_taches().pop().unwrap()
    }

    pub(super) fn controler(&mut self, qui: usize, geste: &str) {
        let naif = self.naif(qui);
        let content = self.moteur(qui).lister_contents().pop().unwrap();
        let en_ligne = naif.en_ligne.clone();
        let derniere = self.versions() - 1;
        let j = &mut self.joueurs[qui];
        let deja = j.base.is_some() && j.rang == derniere;
        let connue = content.a_telecharger == Some(0) && content.a_recuperer.is_some();
        let contexte = format!(
            "{} après {geste}\n  montre {content:?}\n  écarts {:?}\n  cases {:?}",
            j.nom, naif.ecarts, j.cases
        );
        if let Some(erreur) = &content.erreur {
            panic!("erreur inattendue {erreur:?}\n{contexte}");
        }
        if content.etat == Etat::Inconnu || (content.etat == Etat::DossierVide && j.base.is_none())
        {
            assert!(j.base.is_none(), "la base est oubliée, {contexte}");
            return;
        }
        if !deja && !connue {
            let permis = [
                Etat::ARecuperer,
                Etat::RecupererPuisPublier,
                Etat::DossierVide,
            ];
            assert!(permis.contains(&content.etat), "{contexte}");
            assert!(content.a_recuperer != Some(0), "{contexte}");
            return;
        }
        if naif.evident() {
            j.base = Some(en_ligne);
            j.rang = derniere;
        }
        let (etat, a_publier, decoches, conflits) = naif.etat(&j.cases);
        let tenue = self.base_ecrite(qui).map(|(rang, _)| rang);
        let j = &self.joueurs[qui];
        assert_eq!(tenue, j.base.as_ref().map(|_| j.rang), "base ; {contexte}");
        assert_eq!(
            (content.etat, content.a_publier, content.decoches),
            (etat, a_publier, decoches),
            "état, à publier, décochés ; {contexte}"
        );
        assert_eq!(content.conflits, Some(conflits), "conflits ; {contexte}");
    }

    pub(super) fn base_juste(&self, qui: usize) -> bool {
        self.joueurs[qui].base.is_some() && self.joueurs[qui].rang == self.versions() - 1
    }
}
