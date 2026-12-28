use super::creer::boss;
use crate::commun::*;
use coeur::types::{Etat, Phase};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    application_tuee_pendant_une_recuperation
    application_tuee_pendant_un_envoi
    racine_debranchee
}

pub(super) fn application(dossier: &Path, quoi: &str) {
    let b = Banc::reprendre(dossier);
    let m = b.ouvrir();
    let (sens, id) = quoi.split_once(':').unwrap();
    m.verifier(None).unwrap();
    match sens {
        "recuperer" => m.recuperer(vec![id.into()]).unwrap(),
        "creer" | "creer-sans-reponse" => {
            if sens == "creer-sans-reponse" {
                let perdue = Panne::nouvelle(Operation::Creer, 1, Effet::ReponsePerdue);
                m.atelier().programmer(perdue);
                m.atelier().dormir();
            }
            let (m, dossier) = (m.clone(), id.to_owned());
            std::thread::spawn(move || m.creer_content(boss(&dossier)));
        }
        _ => m
            .publier(vec![coeur::types::DemandeEnvoi {
                id: id.into(),
                chemins: None,
                exclure: Vec::new(),
                note: "Avant la panne".into(),
                discord: false,
                retraits_confirmes: false,
            }])
            .unwrap(),
    }
    loop {
        for tache in m.lister_taches() {
            println!("{:?} {}", tache.phase, tache.fait);
        }
        println!("Enfant {}", m.atelier().pid_enfant().unwrap_or(0));
        std::thread::sleep(Duration::from_millis(2));
    }
}

pub(super) fn tuer_quand(b: &Banc, quoi: &str, moment: impl Fn(&str) -> bool) -> u32 {
    let mut processus = Command::new(std::env::current_exe().unwrap())
        .arg("--application")
        .arg(b.racine_du_banc())
        .arg(quoi)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let sortie = BufReader::new(processus.stdout.take().unwrap());
    let mut enfant = 0;
    for ligne in sortie.lines().map_while(Result::ok) {
        assert!(!ligne.starts_with("Echec"), "{ligne}");
        assert!(!ligne.starts_with("Fini"), "trop tard pour la panne");
        if let Some(pid) = ligne.strip_prefix("Enfant ") {
            enfant = pid.parse().unwrap();
        }
        if moment(&ligne) {
            break;
        }
    }
    processus.kill().unwrap();
    processus.wait().unwrap();
    enfant
}

pub(super) fn tuer(pid: u32) {
    let (outil, arguments): (_, &[&str]) = if cfg!(windows) {
        ("taskkill", &["/F", "/PID"])
    } else {
        ("kill", &["-9"])
    };
    let _ = Command::new(outil)
        .args(arguments)
        .arg(pid.to_string())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

fn application_tuee_pendant_une_recuperation() {
    for rang in 0..3 {
        let b = Banc::installe();
        let nombre = 1_500;
        b.grossir(9, nombre);
        let attendus = b.chemins_en_ligne(9);
        let avant = b.photo(9);
        let limite = [1u64, 1_000_000, 4_000_000][rang];
        tuer_quand(&b, &format!("recuperer:{}", b.id(9)), |ligne| {
            ligne
                .strip_prefix("Application ")
                .is_some_and(|fait| fait.parse::<u64>().unwrap() >= limite)
        });
        let m = b.ouvrir();
        let depart = m.demarrage();
        let photo: BTreeSet<String> = b.fichiers(9);
        match depart.reprises.as_slice() {
            [] => assert_eq!(b.photo(9), avant, "coupée avant tout remplacement"),
            [reprise] if reprise.terminee => assert_eq!(photo, attendus),
            [_] => assert_eq!(b.photo(9), avant),
            trop => panic!("{trop:?}"),
        }
        assert!(!b.dossier(9).join(".recuperation").exists());
        m.verifier(None).unwrap();
        if b.content(&m, 9).etat != Etat::AJour {
            m.recuperer(vec![b.id(9)]).unwrap();
            assert_eq!(b.attendre(&m)[0].phase, Phase::Fini);
        }
        assert_eq!(b.fichiers(9), attendus);
        m.fermer();
    }
}

fn application_tuee_pendant_un_envoi() {
    let b = Banc::installe();
    let avant = b.version(5);
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    tuer_quand(&b, &format!("publier:{}", b.id(5)), |ligne| {
        ligne.starts_with("Steam ") && ligne != "Steam 0"
    });
    let m = b.ouvrir();
    m.demarrage();
    b.attendre(&m);
    m.verifier(None).unwrap();
    assert_eq!(
        b.version(5),
        avant + 1,
        "la version est partie, une seule fois"
    );
    let content = b.content(&m, 5);
    assert_eq!(
        (content.etat, content.base_version),
        (Etat::AJour, Some(avant + 1))
    );
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}

fn racine_debranchee() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let ailleurs = b.racine_du_banc().join("debranchee");
    fs::rename(b.racine(), &ailleurs).unwrap();
    assert_eq!(m.verifier(None).unwrap_err().code, "racine_absente");
    assert_eq!(
        b.content(&m, 5).etat,
        Etat::APublier,
        "la ligne garde son état"
    );
    fs::rename(&ailleurs, b.racine()).unwrap();
    fs::rename(b.dossier(5), b.racine().join("_ailleurs")).unwrap();
    m.verifier(None).unwrap();
    let content = b.content(&m, 5);
    assert_eq!(content.etat, Etat::DossierAbsent);
    let mut lien = b.lien(5);
    lien.dossier = Some(b.racine().join("_ailleurs").display().to_string());
    m.enregistrer_liens(vec![lien]).unwrap();
    assert_eq!(b.content(&m, 5).etat, Etat::APublier);
    m.fermer();
}
