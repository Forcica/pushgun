use crate::scene::*;
use coeur::gma::{ecrire as ecrire_gma, EnTete, Entree, Source};
use coeur::types::{Fichier, Id};
use coeur::version::{EnLigne, Metadonnees, Publication};
use coeur::Suivi;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use steam::demo::LINA;
use steam::simule::PublicationSimulee;

pub(super) const CONTENTS: u64 = 108;

pub(super) const DOSSIERS: u64 = 24;

pub(super) const LOIN: [u64; 2] = [23, 24];

pub(super) const PAREIL: [u8; 40] = [b'x'; 40];

pub(super) const FINS: [&str; 5] = [".dx80.vtx", ".dx90.vtx", ".mdl", ".phy", ".vvd"];

pub(super) fn id(n: u64) -> Id {
    (9_100_000_000 + n).to_string()
}

pub(super) fn titre(n: u64) -> String {
    format!("Pack #{n} : décors et accessoires du port, série Lanterne")
}

pub(super) fn chemins(n: u64) -> Vec<String> {
    let modeles = (0..500).map(|m| format!("models/lanterne/pack_{n}/quais/objet_{m:04}"));
    let communs = match n {
        1 | 2 => 750,
        3 | 4 => 524,
        _ => 0,
    };
    let communs =
        (0..communs).map(|m| format!("models/lanterne/commun_{}/objet_{m:04}", n.div_ceil(2)));
    let mut tous: Vec<String> = communs
        .chain(modeles)
        .flat_map(|m| FINS.map(|fin| format!("{m}{fin}")))
        .collect();
    let restent = 3750usize.saturating_sub(tous.len());
    tous.truncate(3750);
    tous.extend((0..restent).map(|m| {
        let fin = if m % 2 == 0 { "vmt" } else { "vtf" };
        format!(
            "materials/models/lanterne/pack_{n}/quais/texture_{:04}.{fin}",
            m / 2
        )
    }));
    tous.sort();
    tous
}

fn publier(b: &Banc, n: u64, chemins: &[String], metadonnees: String) {
    let source = b.racine_du_banc().join("source");
    fs::write(&source, PAREIL).unwrap();
    let entrees: Vec<Entree> = chemins
        .iter()
        .map(|chemin| Entree {
            fichier: Fichier {
                chemin: chemin.clone(),
                taille: PAREIL.len() as u64,
                crc: crc32fast::hash(&PAREIL),
            },
            source: Source::Disque(source.clone()),
        })
        .collect();
    let vers = b.racine_du_banc().join("neuf.gma");
    ecrire_gma(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
    let publication = PublicationSimulee {
        par: LINA,
        id: id(n).parse().unwrap(),
        gma: fs::read(vers).unwrap(),
        note: String::new(),
        metadonnees,
    };
    b.demo.atelier.publier_comme(&publication).unwrap();
}

fn longue_histoire(chemins: &[String]) -> String {
    let fichiers: Vec<Fichier> = chemins
        .iter()
        .map(|chemin| Fichier {
            chemin: chemin.clone(),
            taille: PAREIL.len() as u64,
            crc: crc32fast::hash(&PAREIL),
        })
        .collect();
    let mut fiche: Option<Metadonnees> = None;
    for n in 0..90 {
        let en_ligne = EnLigne {
            metadonnees: fiche.as_ref(),
            maj_le: 0,
            hors_outil: false,
        };
        let version = Publication {
            steam_id: &LINA.to_string(),
            auteur: "Lina",
            date: maintenant() - 100_000 + n,
            note: "x",
            comptes: (1, 0, 0),
            fichiers: &fichiers,
        };
        fiche = Some(Metadonnees::suivantes(en_ligne, None, version));
    }
    fiche.unwrap().ecrire()
}

pub(super) fn poser(fichier: &Path, octets: &[u8]) {
    fs::create_dir_all(fichier.parent().unwrap()).unwrap();
    fs::write(fichier, octets).unwrap();
}

pub(super) fn compte() -> Banc {
    let titres: Vec<String> = (1..=CONTENTS).map(titre).collect();
    let items: Vec<(u64, &str)> = (1..)
        .map(|n| id(n).parse().unwrap())
        .zip(titres.iter().map(String::as_str))
        .collect();
    let b = Banc::compte(&items);
    let mut liens = Vec::new();
    for n in 1..=CONTENTS {
        let chemins = if n <= DOSSIERS {
            chemins(n)
        } else {
            vec!["lua/seul.lua".to_owned()]
        };
        let histoire = if n == 5 {
            longue_histoire(&chemins)
        } else {
            String::new()
        };
        publier(&b, n, &chemins, histoire);
        if n > DOSSIERS {
            continue;
        }
        let dossier = b.racine().join(format!("Pack-{n}-Port_V1_Lanterne"));
        for chemin in &chemins {
            poser(&dossier.join(chemin), &PAREIL);
        }
        if !LOIN.contains(&n) {
            b.demo.atelier.installer(id(n).parse().unwrap()).unwrap();
        }
        liens.push(
            json!({"id": id(n), "dossier": dossier.display().to_string(), "titre": titre(n)}),
        );
    }
    let garder = |nom: &str, contenu: Value| {
        let texte = json!({"format": 1, "contenu": contenu}).to_string();
        poser(&b.donnees().join(nom), texte.as_bytes());
    };
    garder("liens.json", json!({"liens": liens, "douteux": []}));
    garder("reglages.json", json!({"dossiers": b.dossiers()}));
    b
}
