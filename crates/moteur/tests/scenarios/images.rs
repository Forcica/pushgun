use crate::commun::*;
use coeur::types::{Content, Etat, GenreApercu, Phase};
use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use steam::simule::Reglages as Simulation;

tests! {
    images
    apercus
    apercu_d_un_modele
    quatre_vignettes
    une_image_en_retard_n_efface_pas_les_vignettes
    vignettes_demandees
}

// ─── Images des items ────────────────────────────────────────────────────────────────────────────

fn serveur_d_images(reponses: Vec<(&'static str, Vec<u8>)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
    let prefixe = format!("http://{}/", ecoute.local_addr().unwrap());
    let demandes: Arc<Mutex<Vec<String>>> = Arc::default();
    let notees = demandes.clone();
    std::thread::spawn(move || {
        for mut client in ecoute.incoming().flatten() {
            let mut recu = [0; 4096];
            let n = client.read(&mut recu).unwrap_or(0);
            let texte = String::from_utf8_lossy(&recu[..n]).into_owned();
            let chemin = texte.split(' ').nth(1).unwrap_or_default();
            let nom = chemin.trim_start_matches('/').to_owned();
            let corps = reponses.iter().find(|(c, _)| *c == nom);
            let entete = match (nom.as_str(), corps) {
                ("ailleurs", _) => "302 X\r\nLocation: /bonne.png".to_owned(),
                (_, Some((_, corps))) => format!("200 X\r\nContent-Length: {}", corps.len()),
                _ => "404 X\r\nContent-Length: 0".to_owned(),
            };
            notees.lock().unwrap().push(nom.clone());
            let _ = write!(client, "HTTP/1.1 {entete}\r\nConnection: close\r\n\r\n");
            if let Some((_, corps)) = corps {
                let _ = client.write_all(corps);
            }
        }
    });
    (prefixe, demandes)
}

fn donner_une_image(b: &Banc, numero: u32, adresse: String) {
    b.demo
        .atelier
        .modifier_item(b.item_id(numero), |i| i.image = Some(adresse))
        .unwrap();
}

pub(super) fn images() {
    let b = Banc::installe();
    let png = |suite: &[u8]| [b"\x89PNG\r\n\x1a\n", suite].concat();
    let (prefixe, demandes) = serveur_d_images(vec![
        ("bonne.png", png(b"bonne")),
        ("neuve.png", png(b"neuve")),
        ("trop.png", png(&vec![0; 4 * 1024 * 1024])),
        ("page.png", b"<html>".to_vec()),
    ]);
    b.images_de(&prefixe);
    let donner = |numero, adresse| donner_une_image(&b, numero, adresse);
    donner(5, format!("{prefixe}bonne.png"));
    for (numero, nom) in [
        (1, "trop.png"),
        (2, "page.png"),
        (3, "absente.png"),
        (4, "ailleurs"),
    ] {
        donner(numero, format!("{prefixe}{nom}"));
    }
    donner(6, "http://127.0.0.1:9/pas-en-https.png".into());
    donner(7, format!("file://{}", b.racine_du_banc().display()));

    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let nombre = |voulu: usize| {
        let debut = Instant::now();
        while demandes.lock().unwrap().len() < voulu || b.sortie.images().is_empty() {
            assert!(debut.elapsed() < Duration::from_secs(20), "{demandes:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(100));
        demandes.lock().unwrap().len()
    };
    assert_eq!(nombre(5), 5, "{demandes:?}");
    let image = |m: &moteur::Moteur, n| b.content(m, n).image;
    let bonne = image(&m, 5).unwrap();
    assert!(Path::new(&bonne).starts_with(m.dossier_des_images()));
    assert_eq!(fs::read(&bonne).unwrap(), png(b"bonne"));
    for numero in [1, 2, 3, 4, 6, 7, 8] {
        let c = b.content(&m, numero);
        assert!(c.image.is_none() && c.erreur.is_none(), "{c:?}");
    }
    assert_eq!(b.sortie.images().len(), 1);
    assert_eq!(b.sortie.images()[0].id, b.id(5));

    m.verifier(None).unwrap();
    m.demander_images(vec![b.id(5), b.id(8)]).unwrap();
    assert_eq!(nombre(5), 5);
    let liens = m.proposer_liens(&b.dossiers(), None).unwrap();
    let cinq = liens.iter().find(|l| l.id == Some(b.id(5))).unwrap();
    assert_eq!(cinq.image.as_ref(), Some(&bonne));
    m.fermer();

    let m = b.ouvrir();
    assert_eq!(image(&m, 5).as_ref(), Some(&bonne));
    donner(5, format!("{prefixe}neuve.png"));
    let avant = demandes.lock().unwrap().len();
    m.verifier(Some(vec![b.id(5)])).unwrap();
    nombre(avant + 1);
    let neuve = image(&m, 5).unwrap();
    assert_ne!(neuve, bonne);
    assert_eq!(fs::read(&neuve).unwrap(), png(b"neuve"));
    assert!(!Path::new(&bonne).exists(), "une seule image par item");
    b.demo
        .atelier
        .modifier_item(b.item_id(5), |i| i.image = None)
        .unwrap();
    m.verifier(Some(vec![b.id(5)])).unwrap();
    assert_eq!(image(&m, 5), None);
    assert!(!Path::new(&neuve).exists());
    m.fermer();

    donner(5, format!("{prefixe}bonne.png"));
    let m = b.ouvrir();
    m.verifier(Some(vec![b.id(5)])).unwrap();
    let debut = Instant::now();
    while image(&m, 5).is_none() {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    fs::remove_dir_all(m.dossier_des_images()).unwrap();
    m.fermer();
    let m = b.ouvrir();
    assert_eq!(image(&m, 5), None);
    m.fermer();

    let b = Banc::neuf();
    b.demo
        .atelier
        .donner_image(b.item_id(9), &png(b"neuf"))
        .unwrap();
    let m = b.ouvrir();
    m.demander_images(vec![b.id(9), "pas un numéro".into()])
        .unwrap();
    let debut = Instant::now();
    while b.sortie.images().is_empty() {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(b.sortie.images()[0].id, b.id(9));
    m.fermer();
}

// ─── Aperçus ─────────────────────────────────────────────────────────────────────────────────────

fn apercus() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.comparer(vec![b.id(5), b.id(7)]).unwrap();
    b.attendre_tout(&m);
    let image = b
        .fichiers(5)
        .into_iter()
        .find(|c| c.ends_with(".png"))
        .unwrap();
    for cote in [coeur::types::Cote::Dossier, coeur::types::Cote::Workshop] {
        let apercu = m.apercu(&b.id(5), &image, cote).unwrap();
        assert_eq!(
            (apercu.genre, apercu.largeur),
            (GenreApercu::Image, Some(48))
        );
        let fichier = apercu.fichier.unwrap();
        assert!(fichier.starts_with(m.dossier_des_apercus()) && fichier.is_file());
        let son = b
            .fichiers(7)
            .into_iter()
            .find(|c| c.ends_with(".wav"))
            .unwrap();
        let apercu = m.apercu(&b.id(7), &son, cote).unwrap();
        assert_eq!(
            (apercu.genre, apercu.format.as_deref(), apercu.frequence),
            (GenreApercu::Son, Some("WAV"), Some(8_000))
        );
        assert!(apercu.duree.unwrap() > 0.2);
        assert_eq!(apercu.onde.unwrap().len(), 56);
        assert!(fs::read(apercu.fichier.unwrap())
            .unwrap()
            .starts_with(b"RIFF"));
    }
    let sortie = m.apercu(&b.id(5), "../../secret.png", coeur::types::Cote::Dossier);
    assert!(sortie.is_err());
    let rapport = m.controler(&b.id(11), None).unwrap();
    assert_eq!(rapport.interdits.len(), 1);
    assert!(!rapport.inutiles.is_empty());
    assert_eq!(rapport.doublons.len(), 1);
    m.fermer();
}

fn apercu_d_un_modele() {
    use coeur::types::{Cote, Materiau};
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let a_un_modele = |numero: &u32| {
        let fichiers = b.fichiers(*numero);
        let complet = |c: &&String| {
            let tige = c.trim_end_matches(".mdl");
            c.ends_with(".mdl")
                && fichiers.contains(&format!("{tige}.vvd"))
                && fichiers.contains(&format!("materials/{tige}_d.vmt"))
        };
        fichiers.iter().find(complet).cloned()
    };
    let numeros: Vec<u32> = lies(&m)
        .iter()
        .filter_map(|c| (1..=24).find(|n| b.a_un_item(*n) && b.id(*n) == c.id))
        .filter(|n| b.content(&m, *n).etat == Etat::AJour)
        .collect();
    let (numero, mdl) = numeros
        .iter()
        .find_map(|n| Some((*n, a_un_modele(n)?)))
        .expect("un modèle avec ses matériaux");
    let autre = *numeros.iter().find(|n| **n != numero).unwrap();
    m.comparer(vec![b.id(numero)]).unwrap();
    b.attendre_tout(&m);
    let tige = mdl.trim_end_matches(".mdl").to_owned();
    let vmt = format!("materials/{tige}_d.vmt");
    let du_jeu = "materials/models/debug/debugwhite.vmt";
    let voir = |fin: &str, cote| {
        let apercu = m.apercu(&b.id(numero), &format!("{tige}.{fin}"), cote);
        let apercu = apercu.unwrap();
        (apercu.genre, apercu.format, apercu.modele)
    };
    let ou = |cote| -> Vec<Materiau> { voir("mdl", cote).2.unwrap().materiaux };
    let attendu = |chemin: &str, dans: Option<u32>| Materiau {
        chemin: chemin.to_owned(),
        dans: dans.map(|n| b.id(n)),
    };
    for cote in [Cote::Dossier, Cote::Workshop] {
        let (genre, format, modele) = voir("mdl", cote);
        assert_eq!(
            (genre, format.as_deref()),
            (GenreApercu::Modele, Some("MDL 48"))
        );
        let modele = modele.unwrap();
        let noms: BTreeSet<String> = modele.fichiers.iter().map(|f| f.chemin.clone()).collect();
        let mut voulus = b.fichiers(numero);
        voulus.retain(|c| coeur::regles::groupe(c) == Some(tige.as_str()));
        assert_eq!(noms, voulus);
        assert!(modele
            .fichiers
            .windows(2)
            .all(|f| f[0].taille >= f[1].taille));
        assert_eq!(modele.materiaux[0], attendu(&vmt, Some(numero)));
        assert_eq!(modele.materiaux[1].dans, None);
        assert_eq!(voir("vvd", cote), voir("mdl", cote));
    }

    b.ecrire(autre, du_jeu, b"\"UnlitGeneric\" {}");
    let texte = fs::read(b.dossier(numero).join(&vmt)).unwrap();
    fs::remove_file(b.dossier(numero).join(&vmt)).unwrap();
    b.ecrire(autre, &vmt, &texte);
    m.verifier(None).unwrap();
    let dossier = ou(Cote::Dossier);
    assert_eq!(dossier[0], attendu(&vmt, Some(autre)));
    assert_eq!(dossier[1], attendu(du_jeu, Some(autre)));
    assert_eq!(ou(Cote::Workshop)[0], attendu(&vmt, Some(numero)));

    b.ecrire(numero, &mdl, b"IDST coupe");
    m.verifier(None).unwrap();
    let (genre, format, modele) = voir("mdl", Cote::Dossier);
    assert_eq!((genre, format), (GenreApercu::Modele, None));
    let modele = modele.unwrap();
    assert!(!modele.fichiers.is_empty() && modele.materiaux.is_empty());
    fs::remove_file(b.dossier(numero).join(&mdl)).unwrap();
    m.verifier(None).unwrap();
    assert_eq!(voir("vvd", Cote::Dossier).0, GenreApercu::Aucun);
    m.fermer();
}

// ─── Vignettes ───────────────────────────────────────────────────────────────────────────────────

fn ligne_choisie(b: &Banc, m: &moteur::Moteur, numero: u32, nombre: usize) -> Content {
    let debut = Instant::now();
    loop {
        let content = b.content(m, numero);
        if content.vignettes.len() == nombre {
            return content;
        }
        assert!(debut.elapsed() < Duration::from_secs(20), "{content:#?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn attendre_l_annonce(b: &Banc, numero: u32, vignettes: &[String]) {
    let debut = Instant::now();
    let dites = || b.sortie.dernier(&b.id(numero)).unwrap().vignettes;
    while dites() != vignettes {
        assert!(
            debut.elapsed() < Duration::from_secs(20),
            "la fenêtre ne le sait pas"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn une_image_en_retard_n_efface_pas_les_vignettes() {
    let b = Banc::installe();
    let (prefixe, _) = serveur_d_images(vec![("une.png", b"\x89PNG\r\n\x1a\n".to_vec())]);
    b.images_de(&prefixe);
    donner_une_image(&b, 25, format!("{prefixe}une.png"));
    let m = b.ouvrir();
    let id = b.id(25);
    let (arrete, repartir) = b
        .sortie
        .arreter_avant_un_content(|c| c.image.is_some() && c.vignettes.is_empty());
    m.verifier(Some(vec![id])).unwrap();
    let en_retard = arrete.recv_timeout(Duration::from_secs(5)).is_ok();
    let choisie = ligne_choisie(&b, &m, 25, 4);
    std::thread::sleep(Duration::from_millis(300));
    let _ = repartir.send(());
    std::thread::sleep(Duration::from_millis(300));
    println!("  image en retard : {en_retard}");
    attendre_l_annonce(&b, 25, &choisie.vignettes);
    m.fermer();
    attendre_l_annonce(&b, 25, &choisie.vignettes);
}

fn quatre_vignettes() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    let premiere = ligne_choisie(&b, &m, 25, 4);
    assert!(premiere.vignettes.iter().all(|c| c.ends_with("_d.vtf")));
    attendre_l_annonce(&b, 25, &premiere.vignettes);
    let nom = b.dossier(25).file_name().unwrap().to_owned();
    assert_eq!(premiere.dossier_nom.as_deref(), nom.to_str());
    assert!(ligne_choisie(&b, &m, 10, 0).modifie_ici.is_some());
    ligne_choisie(&b, &m, 13, 4);
    m.fermer();

    let m = b.ouvrir();
    let connue = b.content(&m, 25);
    assert_eq!(
        (&connue.vignettes, connue.modifie_ici, &connue.dossier_nom),
        (
            &premiere.vignettes,
            premiere.modifie_ici,
            &premiere.dossier_nom
        )
    );
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 25).vignettes, premiere.vignettes);

    let quand = maintenant() - 100;
    let copie = fs::read(b.dossier(25).join(&premiere.vignettes[0])).unwrap();
    let neuve = b.dossier(25).join("materials/aaa/neuve_d.vtf");
    b.poser_date(&neuve, &copie, quand);
    m.verifier(None).unwrap();
    let apres = b.content(&m, 25);
    assert_eq!(
        (&apres.vignettes, apres.modifie_ici),
        (&premiere.vignettes, Some(quand))
    );

    fs::remove_file(b.dossier(25).join(&premiere.vignettes[1])).unwrap();
    let mut unie = fs::read(b.dossier(25).join(&premiere.vignettes[2])).unwrap();
    unie[80..].fill(0);
    b.poser_date(&b.dossier(25).join(&premiere.vignettes[2]), &unie, quand);
    m.verifier(None).unwrap();
    let perdues = |c: &Content| {
        premiere.vignettes[1..3]
            .iter()
            .any(|v| c.vignettes.contains(v))
    };
    let debut = Instant::now();
    while perdues(&b.content(&m, 25)) || b.content(&m, 25).vignettes.len() < 3 {
        assert!(debut.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
    }
    let apres = b.content(&m, 25).vignettes;
    assert!(apres.contains(&premiere.vignettes[0]) && apres.contains(&premiere.vignettes[3]));

    let ailleurs = b.racine().join("_ailleurs");
    fs::rename(b.dossier(25), &ailleurs).unwrap();
    m.verifier(None).unwrap();
    let absent = b.content(&m, 25);
    assert_eq!(absent.etat, Etat::DossierAbsent);
    assert!(absent.vignettes.is_empty() && absent.dossier_nom == premiere.dossier_nom);
    fs::rename(&ailleurs, b.dossier(25)).unwrap();
    m.verifier(None).unwrap();
    assert_eq!(b.content(&m, 25).vignettes, apres);
    m.fermer();
}

fn vignettes_demandees() {
    use coeur::types::Cote;
    let b = Banc::installe();
    b.regler(Simulation {
        debit: Some(60_000),
        ..Simulation::default()
    });
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    m.comparer(vec![b.id(5)]).unwrap();
    b.attendre_tout(&m);
    let id = b.id(5);
    let images: Vec<String> = b
        .fichiers(5)
        .into_iter()
        .filter(|c| c.ends_with(".png"))
        .collect();
    let voulus = [
        images[3].clone(),
        "materials/absente.vtf".into(),
        images[0].clone(),
        "../../dehors.png".into(),
        b.fichiers(5)
            .iter()
            .find(|c| c.ends_with(".ttf"))
            .unwrap()
            .clone(),
        images[1].clone(),
    ];
    let vues = |cote| m.vignettes(&id, cote, voulus.to_vec()).unwrap();
    m.publier(vec![b.demande(5, "Pendant ce temps")]).unwrap();
    b.jusqu_a(&m, |t| t.last().unwrap().phase == Phase::Steam);
    let debut = Instant::now();
    let dossier = vues(Cote::Dossier);
    assert!(debut.elapsed() < Duration::from_secs(5));
    assert!(m.travaille(), "l'envoi continue sans attendre");
    let lues: Vec<bool> = dossier.iter().map(Option::is_some).collect();
    assert_eq!(lues, [true, false, true, false, false, true]);
    for fichier in dossier.iter().flatten() {
        assert!(fichier.starts_with(m.dossier_des_vignettes()));
        let entete = fs::read(fichier).unwrap();
        assert!(entete.starts_with(b"\x89PNG"));
        let cote = |ou: usize| u32::from_be_bytes(entete[ou..ou + 4].try_into().unwrap());
        assert_eq!((cote(16), cote(20)), (48, 48), "jamais agrandie");
    }
    assert_eq!(vues(Cote::Dossier), dossier, "gardées");
    let en_ligne = vues(Cote::Workshop);
    assert!(en_ligne[0].is_some() && en_ligne[1].is_none());
    let retire = b
        .chemins_en_ligne(5)
        .into_iter()
        .find(|c| c.ends_with(".png") && !b.dossier(5).join(c).exists());
    if let Some(retire) = retire {
        let vue = |cote| m.vignettes(&id, cote, vec![retire.clone()]).unwrap();
        assert!(vue(Cote::Workshop)[0].is_some() && vue(Cote::Dossier)[0].is_none());
    }
    assert!(m
        .vignettes(&id, Cote::Dossier, Vec::new())
        .unwrap()
        .is_empty());
    assert!(m.vignettes("404", Cote::Dossier, voulus.to_vec()).is_err());

    let autre = fs::read(b.dossier(5).join(&voulus[2])).unwrap();
    b.poser_date(&b.dossier(5).join(&voulus[0]), &autre, maintenant() - 50);
    let neuve = vues(Cote::Dossier);
    assert_ne!(neuve[0], dossier[0]);
    assert_eq!(neuve[2], dossier[2]);
    b.attendre_tout(&m);
    let debut = Instant::now();
    m.fermer();
    assert!(debut.elapsed() < Duration::from_secs(2));
    let m = b.ouvrir();
    assert!(neuve.iter().flatten().all(|f| f.is_file()));
    assert_eq!(
        m.vignettes(&id, Cote::Dossier, voulus.to_vec()).unwrap(),
        neuve
    );
    m.fermer();
}
