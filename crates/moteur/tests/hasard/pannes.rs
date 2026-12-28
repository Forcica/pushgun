use super::monde::{demande, lire_dossier, ouvrir, ouvrir_en, Monde, ITEM};
use crate::fabrique::{ecrire_gma, Photo};

use super::suite::active;
use coeur::gma::Gma;
use coeur::types::{Choix, Garder, Phase};
use std::collections::BTreeMap;
use std::fs;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::simule::{Effet, Operation, Panne, PublicationSimulee, Reglages as Simulation};

impl Monde {
    pub(super) fn couper(&mut self, qui: usize) {
        self.fermer(qui);
        let quoi = ["publier", "recuperer"][self.hasard.sous(2)];
        let avant = self.photo(qui);
        let naif = self.naif(qui);
        let (versions, en_ligne) = (self.versions(), self.en_ligne());
        let publie = self.attendu(qui, None);
        let j = &self.joueurs[qui];
        let mut commande = Command::new(std::env::current_exe().unwrap());
        commande
            .arg("--joueur")
            .arg(&self.dossier)
            .args([j.nom, &j.compte.to_string(), quoi])
            .env("HASARD_DEBIT", "200000")
            .stdout(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            commande.process_group(0);
        }
        let mut processus = commande.spawn().unwrap();
        let groupe_unix = processus.id();
        {
            use std::io::Read;
            let mut un = [0; 7];
            processus
                .stdout
                .as_mut()
                .unwrap()
                .read_exact(&mut un)
                .unwrap();
        }
        let attente = self.hasard.sous(260) as u64;
        std::thread::sleep(Duration::from_millis(attente));
        let avec_steam = self.hasard.chance(2) && cfg!(unix);
        if avec_steam {
            Command::new("kill")
                .args(["-9", "--", &format!("-{groupe_unix}")])
                .status()
                .unwrap();
        } else {
            processus.kill().unwrap();
        }
        processus.wait().unwrap();
        self.dire(
            qui,
            "couper",
            format!("{quoi} après {attente} ms, avec Steam {avec_steam}"),
        );
        self.rien_perdu(qui, &avant, "une coupure");
        if self.hasard.chance(3) {
            let reste = if quoi == "publier" && !avec_steam {
                3_000
            } else {
                100
            };
            std::thread::sleep(Duration::from_millis(reste));
            self.regarder(qui);
        }
        self.ouvrir(qui);
        let m = self.moteur(qui);
        m.demarrage();
        let debut = Instant::now();
        while m.travaille() {
            assert!(debut.elapsed() < Duration::from_secs(40), "reprise bloquée");
            std::thread::sleep(Duration::from_millis(5));
        }
        if quoi == "publier" {
            std::thread::sleep(Duration::from_millis(400));
            assert_eq!(self.photo(qui), avant, "publier a changé le dossier");
            if self.versions() > versions {
                assert_eq!(self.versions(), versions + 1, "envoyé deux fois");
                let publie = publie.expect("une version est partie sans droit");
                assert_eq!(self.en_ligne(), publie, "contenu publié avant la coupure");
                self.noter_publication(qui, &en_ligne, publie);
            }
        } else {
            let apres = self.photo(qui);
            let rang = self.base_ecrite(qui).map(|(rang, _)| rang);
            let deja = self.joueurs[qui].rang == self.versions() - 1;
            if apres != avant || (rang == Some(self.versions() - 1) && !deja) {
                let attendu = naif.recuperer(&BTreeMap::new());
                self.verdict(qui, &avant, attendu, true, "récupérer, coupé");
            }
        }
        self.sans_reste(qui, "une coupure");
        self.verifier(qui);
    }

    pub(super) fn regarder(&mut self, qui: usize) {
        let j = &self.joueurs[qui];
        let m = ouvrir_en(&self.dossier, j.nom, j.compte, Simulation::default(), true);
        let (dossier, versions) = (lire_dossier(&j.dossier), self.versions());
        let id = ITEM.to_string();
        m.demarrage();
        m.verifier(None).unwrap();
        m.comparer(vec![id.clone()]).unwrap();
        let debut = Instant::now();
        while m.lister_taches().iter().any(active) {
            assert!(debut.elapsed() < Duration::from_secs(40), "lecture bloquée");
            std::thread::sleep(Duration::from_millis(2));
        }
        let _ = m.changements(&id);
        let _ = m.controler(&id, None);
        let choix = vec![Choix {
            chemin: "lua/a.lua".into(),
            garder: Garder::Leur,
        }];
        for refus in [
            m.publier(vec![demande(None)]),
            m.recuperer(vec![id.clone()]),
            m.resoudre(&id, choix),
        ] {
            assert_eq!(refus.unwrap_err().code, "mode_lecture");
        }
        m.fermer();
        assert_eq!(
            lire_dossier(&self.joueurs[qui].dossier),
            dossier,
            "le mode lecture a écrit"
        );
        assert_eq!(self.versions(), versions, "le mode lecture a publié");
        self.dire(qui, "mode lecture", "");
    }

    pub(super) fn publier_en_panne(&mut self, qui: usize) {
        self.fermer(qui);
        let j = &self.joueurs[qui];
        let compte = j.compte;
        let simulation = Simulation {
            lectures_en_retard: [0, 0, 2, 400][self.hasard.sous(4)],
            ..Simulation::default()
        };
        let retard = simulation.lectures_en_retard;
        let m = ouvrir(&self.dossier, j.nom, compte, simulation);
        self.joueurs[qui].moteur = Some(m.clone());
        let etape = 1 + self.hasard.sous(11) as u32;
        let mut autre = self.en_ligne();
        self.numero += 1;
        autre.insert(
            "lua/a.lua".into(),
            format!("croisé {}", self.numero).into_bytes(),
        );
        let effet = match self.hasard.sous(9) {
            0 => Effet::ReponsePerdue,
            1 => Effet::Abandon,
            2 => Effet::Resultat([2, 10, 15, 16, 25, 33][self.hasard.sous(6)]),
            3 => Effet::FermerSteam(Some(Duration::from_millis(100))),
            4 => Effet::Coupure,
            5 => Effet::Fige,
            6 | 7 => Effet::AutrePublie(PublicationSimulee {
                par: 7,
                id: ITEM,
                gma: ecrire_gma(&autre).0,
                note: String::new(),
                metadonnees: String::new(),
            }),
            _ => Effet::Resultat(9),
        };
        self.atelier
            .modifier_item(ITEM, |i| {
                if !i.contributeurs.contains(&7) {
                    i.contributeurs.push(7);
                }
            })
            .unwrap();
        let coupure = matches!(effet, Effet::Coupure);
        let texte = format!("{:?}", effet).chars().take(24).collect::<String>();
        m.atelier()
            .programmer(Panne::nouvelle(Operation::Publier, etape, effet));
        let avant = self.photo(qui);
        let (versions, en_ligne) = (self.versions(), self.en_ligne());
        let attendu = self.attendu(qui, None);
        m.publier(vec![demande(None)]).unwrap();
        if coupure {
            let debut = Instant::now();
            while m.travaille() {
                std::thread::sleep(Duration::from_millis(20));
                if debut.elapsed() > Duration::from_secs(1) {
                    m.lister_taches()
                        .iter()
                        .for_each(|t| m.annuler_tache(t.cle));
                }
                assert!(
                    debut.elapsed() < Duration::from_secs(20),
                    "tâche impossible à retirer : {:?}",
                    m.lister_taches()
                );
            }
        }
        let tache = self.attendre(qui);
        let code = tache.erreur.as_ref().map(|e| e.code.clone());
        let contexte = format!(
            "{texte} étape {etape}, retard {retard} : {:?} {code:?}",
            tache.phase
        );
        self.dire(qui, "publier en panne", &contexte);
        assert_eq!(self.photo(qui), avant, "publier a changé le dossier");
        let item = self.atelier.item(ITEM).unwrap();
        let neuves = &item.versions[versions..];
        let miennes = neuves.iter().filter(|v| v.auteur == compte).count();
        assert!(miennes <= 1 || retard > 0, "envoyé deux fois, {contexte}");
        if miennes >= 1 {
            let attendu = attendu.expect("une version est partie sans droit");
            let rang = versions + neuves.iter().rposition(|v| v.auteur == compte).unwrap();
            let gma = Gma::ouvrir(&self.atelier.gma_en_ligne(ITEM, rang).unwrap()).unwrap();
            let noms: Vec<&String> = gma.fichiers().iter().map(|f| &f.chemin).collect();
            assert_eq!(noms.len(), attendu.len(), "contenu publié");
            assert!(
                tache.phase == Phase::Fini
                    || code
                        .as_deref()
                        .is_some_and(|c| c.starts_with("envoi_croise")),
                "la version est en ligne, l'outil dit le contraire, {contexte}"
            );
            let trompe = retard > 2
                && tache.phase == Phase::Echec
                && code
                    .as_deref()
                    .is_some_and(|c| c.starts_with("envoi_croise"));
            if rang == self.versions() - 1 && !trompe {
                self.noter_publication(qui, &en_ligne, attendu);
            }
            if miennes > 1 {
                let rang = self.base_ecrite(qui).map(|(rang, _)| rang);
                assert!(
                    rang >= Some(versions),
                    "base plus vieille que notre version"
                );
                self.joueurs[qui].rang = rang.unwrap();
            }
        } else {
            assert_ne!(tache.phase, Phase::Fini, "rien n'est en ligne, {contexte}");
        }
        self.fermer(qui);
        self.verifier(qui);
        let travaux = self
            .dossier
            .join(self.joueurs[qui].nom)
            .join("donnees/envois");
        let restes = fs::read_dir(travaux).map_or(0, |d| d.count());
        assert!(
            restes == 0 || miennes == 0,
            "dossier d'envoi oublié, {contexte}"
        );
    }

    pub(super) fn base_ecrite(&self, qui: usize) -> Option<(usize, Photo)> {
        let chemin = self
            .dossier
            .join(self.joueurs[qui].nom)
            .join("donnees/contents")
            .join(ITEM.to_string())
            .join("base.json");
        let base = coeur::etat::Base::lire(&chemin).unwrap()?;
        let item = self.atelier.item(ITEM).unwrap();
        let rang = item.versions.iter().position(|v| v.maj_le == base.maj_le);
        let rang = rang.expect("base d'une version qui n'a jamais été en ligne");
        let gma = Gma::ouvrir(&self.atelier.gma_en_ligne(ITEM, rang).unwrap()).unwrap();
        assert_eq!(
            coeur::version::empreinte(gma.fichiers()),
            base.k,
            "base fausse"
        );
        let photo = gma
            .fichiers()
            .iter()
            .map(|f| {
                (
                    f.chemin.clone(),
                    gma.lire(&f.chemin, u64::MAX).unwrap().unwrap(),
                )
            })
            .collect();
        Some((rang, photo))
    }

    pub(super) fn travailler_pendant(&mut self, qui: usize) {
        self.ouvrir(qui);
        let m = self.moteur(qui);
        let quoi = self.hasard.sous(2);
        let mut vus = self.photo(qui);
        let versions = self.versions();
        let en_ligne = self.en_ligne();
        let fini = Arc::new(AtomicBool::new(false));
        let id = ITEM.to_string();
        if quoi == 0 {
            m.publier(vec![demande(None)]).unwrap();
        } else {
            m.recuperer(vec![id]).unwrap();
        }
        for _ in 0..1 + self.hasard.sous(4) {
            std::thread::sleep(Duration::from_millis(self.hasard.sous(60) as u64));
            self.modifier_pendant(qui, true);
            vus.extend(self.photo(qui));
        }
        fini.store(true, Ordering::Relaxed);
        let tache = self.attendre(qui);
        self.dire(
            qui,
            if quoi == 0 {
                "travailler pendant publier"
            } else {
                "travailler pendant récupérer"
            },
            format!(
                "{:?} {:?}",
                tache.phase,
                tache.erreur.as_ref().map(|e| &e.code)
            ),
        );
        self.rien_perdu(qui, &vus, "un travail pendant l'outil");
        self.sans_reste(qui, "un travail pendant l'outil");
        let ecrite = self.base_ecrite(qui);
        let nouvelle = self.en_ligne();
        let j = &self.joueurs[qui];
        let rang = ecrite.as_ref().map(|(rang, _)| *rang);
        assert!(
            rang == j.base.as_ref().map(|_| j.rang) || rang == Some(self.versions() - 1),
            "base inconnue"
        );
        if self.versions() > versions {
            assert_eq!(rang, Some(self.versions() - 1));
            assert!(
                (self.joueurs[qui].base.is_some() && self.joueurs[qui].rang == versions - 1)
                    || self.naif_sur(qui, &en_ligne).evident(),
                "une version est partie sans que {} ait vu la précédente",
                self.joueurs[qui].nom
            );
            for (chemin, octets) in &nouvelle {
                assert!(
                    en_ligne.get(chemin) == Some(octets)
                        || vus.values().any(|o| o == octets)
                        || self.joueurs[qui].detruits.contains(octets),
                    "{chemin} publié avec un contenu inventé"
                );
            }
            self.noter_publication(qui, &en_ligne, nouvelle);
            self.relire_cases(qui);
        } else {
            self.joueurs[qui].rang = rang.unwrap_or(usize::MAX);
            self.joueurs[qui].base = ecrite.map(|(_, photo)| photo);
        }
        self.verifier(qui);
    }

    fn relire_cases(&mut self, qui: usize) {
        let chemin = self
            .dossier
            .join(self.joueurs[qui].nom)
            .join("donnees/contents")
            .join(ITEM.to_string())
            .join("cochage.json");
        let lu: serde_json::Value = fs::read(chemin)
            .ok()
            .and_then(|t| serde_json::from_slice(&t).ok())
            .unwrap_or_default();
        self.joueurs[qui].cases = serde_json::from_value(lu["contenu"].clone()).unwrap_or_default();
    }
}
