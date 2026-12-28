use super::liens::lua;
use crate::commun::*;
use coeur::types::{Choix, Content, Etat, Garder, ModificationFiche, OrigineLien, Phase, Sens};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::simule::Reglages as Simulation;

tests! {
    comparer_en_pause_puis_reprise
    premiere_comparaison_par_les_dates
    dates_qui_ne_prouvent_rien
    un_lien_ne_dit_jamais_a_jour
    comparaison_croisee_avec_une_verification
    comparaison_redemandee_en_cours_de_route
    verification_demandee_pendant_une_comparaison
}

pub(super) fn jamais_compare(
    change: impl FnOnce(&Banc, &Path),
) -> (Banc, Arc<moteur::Moteur>, Content) {
    let b = Banc::compte(&[(1, "Lampe")]);
    let quand = maintenant() - 3_600;
    b.demo.atelier.avancer_horloge(quand);
    let mut en_ligne = lua("lampe", 40);
    en_ligne.extend(["lua/a.lua", "lua/b.lua"].map(String::from));
    b.publier_fichiers(1, &en_ligne, true);
    b.demo.atelier.avancer_horloge(maintenant());
    let dossier = b.racine().join("Lampe");
    for chemin in &en_ligne {
        b.poser_date(&dossier.join(chemin), &[b'x'; 40], quand - 5_000);
    }
    change(&b, &dossier);
    let m = b.ouvrir();
    let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
    m.enregistrer_liens(liens).unwrap();
    m.comparer(vec!["1".into()]).unwrap();
    b.attendre_tout(&m);
    let content = lies(&m).remove(0);
    (b, m, content)
}

fn deux_jamais_compares() -> (Banc, Arc<moteur::Moteur>, [u32; 2]) {
    let b = Banc::neuf();
    b.regler(Simulation {
        delai_lecture: Duration::from_millis(150),
        ..Simulation::default()
    });
    let deux = [1, 4];
    let liens = deux.map(|n| {
        let dossier = b.dossier(n).display().to_string();
        serde_json::json!({ "id": b.id(n), "dossier": dossier, "titre": "" })
    });
    let liens = serde_json::json!({ "liens": liens });
    fs::create_dir_all(b.donnees()).unwrap();
    moteur::stockage::ecrire(&b.donnees().join("liens.json"), &liens).unwrap();
    let m = b.ouvrir();
    b.poser_racine(&m);
    m.verifier(None).unwrap();
    for numero in deux {
        assert_eq!(b.content(&m, numero).etat, Etat::Inconnu);
    }
    assert!(m.lister_taches().is_empty());
    (b, m, deux)
}

fn un_lien_ne_dit_jamais_a_jour() {
    use coeur::types::LienPropose;
    fn ignorant(etat: Etat) -> bool {
        matches!(etat, Etat::Inconnu | Etat::Verification | Etat::DossierVide)
    }
    let b = Banc::compte(&[(1, "Lampe"), (2, "Lampe"), (3, "Chaise"), (4, "Table")]);
    for (item, nom) in [(1, "lampe"), (2, "autre"), (3, "chaise"), (4, "table")] {
        b.publier_fichiers(item, &lua(nom, 12), item != 4);
        let dossier = b.poser_addon(nom, &lua(nom, 12));
        for n in 0..12 {
            let octet = if (nom, n) == ("chaise", 7) {
                b'y'
            } else {
                b'x'
            };
            let contenu = [&[octet], [b'x'; 39].as_slice()].concat();
            fs::write(dossier.join(format!("lua/{nom}/{n}.lua")), contenu).unwrap();
        }
    }
    for origine in [
        OrigineLien::Gmpublisher,
        OrigineLien::Contenu,
        OrigineLien::Titre,
        OrigineLien::Aucune,
    ] {
        b.sortie.vider();
        let m = b.ouvrir();
        let vus = m.proposer_liens(&b.dossiers(), None).unwrap();
        let ligne = |nom: &str| -> LienPropose {
            let trouve = vus.iter().find(|l| {
                let dossier = l.dossier.as_deref().map(Path::new);
                dossier.is_some_and(|d| d.ends_with(nom))
            });
            trouve.unwrap().clone()
        };
        let lier = |nom: &str, id: &str| LienPropose {
            id: Some(id.to_owned()),
            origine,
            ..ligne(nom)
        };
        m.enregistrer_liens(vec![
            lier("lampe", "1"),
            lier("autre", "2"),
            lier("chaise", "3"),
            lier("table", "4"),
        ])
        .unwrap();
        let debut = Instant::now();
        while m
            .lister_taches()
            .iter()
            .filter(|t| t.phase == Phase::Fini)
            .count()
            < 3
        {
            assert!(
                debut.elapsed() < Duration::from_secs(30),
                "{:#?}",
                m.lister_taches()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        b.attendre_tout(&m);
        assert!(
            b.sortie.rien_de_sur_avant_comparaison(ignorant),
            "{origine:?}"
        );
        let etat = |id: &str| {
            let liste = lies(&m);
            let content = liste.iter().find(|c| c.id == id).unwrap();
            (content.etat, content.a_telecharger)
        };
        assert_eq!(etat("1").0, Etat::AJour, "comparé seul, et identique");
        assert_eq!(etat("2").0, Etat::AJour);
        assert_eq!(etat("3").0, Etat::ATrancher, "un seul octet, vu");
        let (inconnu, reste) = etat("4");
        assert!(inconnu == Etat::Inconnu && reste.unwrap() > 0, "{reste:?}");
        assert!(m
            .lister_taches()
            .iter()
            .all(|t| t.id != "4" && t.sens == Sens::Comparer));
        for id in ["1", "2", "3", "4"] {
            m.retirer_lien(id).unwrap();
        }
        m.fermer();
    }
}

fn comparer_en_pause_puis_reprise() {
    let b = Banc::neuf();
    b.regler(Simulation {
        debit: Some(80_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    b.lier_tout(&m);
    let ids: Vec<String> = lies(&m).iter().map(|c| c.id.clone()).collect();
    m.comparer(ids.clone()).unwrap();
    b.jusqu_a(&m, |t| {
        t.iter().filter(|t| t.phase == Phase::Fini).count() >= 2
    });
    for tache in m.lister_taches() {
        m.annuler_tache(tache.cle);
    }
    b.attendre_tout(&m);
    let restants: Vec<String> = lies(&m)
        .into_iter()
        .filter(|c| c.etat == Etat::Inconnu)
        .map(|c| c.id)
        .collect();
    assert!(!restants.is_empty() && restants.len() < ids.len());
    m.fermer();
    b.regler(Simulation::default());
    let m = b.ouvrir();
    m.comparer(restants).unwrap();
    b.attendre_tout(&m);
    assert!(lies(&m).iter().all(|c| c.etat != Etat::Inconnu));
    m.fermer();
}

// ─── Les dates ───────────────────────────────────────────────────────────────────────────────────

fn premiere_comparaison_par_les_dates() {
    use coeur::types::{Genre, RaisonConseil};
    let recent = maintenant() - 600;
    let vieux = maintenant() - 7_200;

    let (b, m, content) = jamais_compare(|b, dossier| {
        for n in 0..13 {
            b.poser_date(&dossier.join(format!("lua/neuf{n}.lua")), b"neuf", recent);
        }
    });
    assert_eq!(content.etat, Etat::APublier);
    assert_eq!((content.a_publier, content.conflits), (13, Some(0)));
    assert_eq!((content.conseil, content.raison_conseil), (None, None));
    let dossier = m.changements("1").unwrap().dossier;
    assert!(dossier.iter().all(|c| c.coche && c.genre == Genre::Ajoute));
    m.fermer();
    let _ = b;

    let (b, m, content) = jamais_compare(|b, dossier| {
        b.poser_date(&dossier.join("lua/a.lua"), b"change", recent);
        b.poser_date(&dossier.join("lua/neuf.lua"), b"neuf", recent);
    });
    assert_eq!((content.etat, content.conflits), (Etat::ATrancher, Some(1)));
    assert_eq!(
        (content.conseil, content.raison_conseil),
        (Some(Garder::Mien), Some(RaisonConseil::PlusRecents))
    );
    let conseil = |m: &moteur::Moteur| -> Vec<Choix> {
        let dossier = m.changements("1").unwrap().dossier.into_iter();
        dossier
            .filter_map(|c| Some((c.chemin, c.conseil?)))
            .map(|(chemin, garder)| Choix { chemin, garder })
            .collect()
    };
    let choix = conseil(&m);
    assert_eq!(choix.len(), 1);
    m.fermer();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert_eq!(lies(&m)[0].conseil, Some(Garder::Mien));
    m.resoudre("1", choix).unwrap();
    let content = lies(&m).remove(0);
    assert_eq!((content.etat, content.a_publier), (Etat::APublier, 2));
    assert_eq!(content.conseil, None);
    m.fermer();

    let (b, m, content) = jamais_compare(|b, dossier| {
        b.poser_date(&dossier.join("lua/a.lua"), b"change", vieux);
        fs::remove_file(dossier.join("lua/b.lua")).unwrap();
    });
    assert_eq!(
        (content.etat, content.conseil, content.raison_conseil),
        (
            Etat::ATrancher,
            Some(Garder::Leur),
            Some(RaisonConseil::PlusAnciens)
        )
    );
    m.resoudre("1", conseil(&m)).unwrap();
    assert_eq!(lies(&m)[0].etat, Etat::AJour);
    let lu = fs::read(b.racine().join("Lampe/lua/a.lua")).unwrap();
    assert_eq!(lu, [b'x'; 40]);
    m.fermer();
}

fn dates_qui_ne_prouvent_rien() {
    use coeur::types::RaisonConseil;
    let recent = maintenant() - 600;
    let changer = |b: &Banc, dossier: &Path| {
        b.poser_date(&dossier.join("lua/a.lua"), b"vieille version", recent);
        b.poser_date(&dossier.join("lua/retire.lua"), b"retire", recent);
    };
    type Piege<'a> = (&'a str, Box<dyn Fn(&Banc, &Path) + 'a>);
    let pieges: [Piege; 3] = [
        (
            "tout à la date du jour",
            Box::new(|b, dossier| {
                for chemin in lua("lampe", 40) {
                    b.poser_date(&dossier.join(chemin), &[b'x'; 40], recent);
                }
            }),
        ),
        (
            "un dépôt git, dont seuls les fichiers changés sont redatés",
            Box::new(|b, _| fs::create_dir(b.racine().join(".git")).unwrap()),
        ),
        (
            "une horloge en avance",
            Box::new(|b, _| b.demo.atelier.avancer_horloge(maintenant() + 1_000)),
        ),
    ];
    for (quoi, piege) in pieges {
        let (_b, m, content) = jamais_compare(|b, dossier| {
            changer(b, dossier);
            piege(b, dossier);
        });
        assert_eq!(content.etat, Etat::ATrancher, "{quoi}");
        assert_eq!(content.conflits, Some(2), "{quoi}");
        assert_eq!(
            (content.conseil, content.raison_conseil),
            (None, Some(RaisonConseil::DatesDouteuses)),
            "{quoi}"
        );
        m.fermer();
    }
}

// ─── Deux lectures à la fois ─────────────────────────────────────────────────────────────────────

pub(super) fn titre(titre: &str) -> ModificationFiche {
    ModificationFiche {
        titre: Some(titre.to_owned()),
        ..ModificationFiche::default()
    }
}

fn comparaison_croisee_avec_une_verification() {
    let (b, m, deux) = deux_jamais_compares();
    let (arrete, repartir) = b.sortie.arreter_au_content(|_| true);
    let ids: Vec<String> = deux.iter().map(|n| b.id(*n)).collect();
    let verification = {
        let (m, ids) = (m.clone(), ids.clone());
        std::thread::spawn(move || m.verifier(Some(ids)).unwrap())
    };
    let dit = arrete.recv_timeout(Duration::from_secs(20)).unwrap();
    let autre = *deux.iter().find(|n| b.id(**n) != dit.id).unwrap();
    b.ecrire(autre, "lua/entre_temps.lua", b"-- neuf");
    m.comparer(vec![b.id(autre)]).unwrap();
    assert_eq!(b.attendre_tout(&m).pop().unwrap().phase, Phase::Fini);
    let compare = sans_vignettes(b.content(&m, autre));
    assert_eq!(compare.etat, Etat::ATrancher);
    repartir.send(()).unwrap();
    verification.join().unwrap();
    assert_eq!(sans_vignettes(b.content(&m, autre)), compare);
    let dossier = m.changements(&b.id(autre)).unwrap().dossier;
    assert!(dossier.iter().any(|c| c.chemin == "lua/entre_temps.lua"));
    m.fermer();
}

fn comparaison_redemandee_en_cours_de_route() {
    let (b, m, [un, _]) = deux_jamais_compares();
    let id = b.id(un);
    let (arrete, repartir) = b
        .sortie
        .arreter_au_content(|content| content.etat != Etat::Inconnu);
    m.comparer(vec![id.clone()]).unwrap();
    let vu = arrete.recv_timeout(Duration::from_secs(20)).unwrap();
    assert_eq!(vu.id, id);
    b.ecrire(un, "lua/entre_temps.lua", b"-- neuf");
    m.comparer(vec![id.clone()]).unwrap();
    repartir.send(()).unwrap();
    let taches = b.attendre_tout(&m);
    assert!(taches.iter().all(|t| t.phase == Phase::Fini), "{taches:#?}");
    let vus = m.changements(&id).unwrap().dossier;
    assert!(vus.iter().any(|c| c.chemin == "lua/entre_temps.lua"));
    assert_ne!(b.content(&m, un), vu);
    m.fermer();
}

fn verification_demandee_pendant_une_comparaison() {
    let (b, m, [un, _]) = deux_jamais_compares();
    let id = b.id(un);
    let (arrete, repartir) = b
        .sortie
        .arreter_au_content(|content| content.etat != Etat::Inconnu);
    m.comparer(vec![id.clone()]).unwrap();
    arrete.recv_timeout(Duration::from_secs(20)).unwrap();
    b.ecrire(un, "lua/entre_temps.lua", b"-- neuf");
    let verification = {
        let m = m.clone();
        std::thread::spawn(move || m.verifier(None).unwrap())
    };
    std::thread::sleep(Duration::from_millis(400));
    repartir.send(()).unwrap();
    verification.join().unwrap();
    b.attendre_tout(&m);
    let vus = m.changements(&id).unwrap().dossier;
    assert!(vus.iter().any(|c| c.chemin == "lua/entre_temps.lua"));
    m.fermer();
}
