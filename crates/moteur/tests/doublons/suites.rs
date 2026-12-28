use super::monde::{
    contenir, demande, derniere, lien, mes_fichiers, monde, octets, publier, versions, COLLECTION,
    LAMPES, LIEN, MIEN, TRAINS,
};
use crate::commun::*;
use crate::hasard::Hasard;
use coeur::types::{DemandeEnvoi, GenreDoublon, LienPropose, Phase, Sens, Tache};
use moteur::Moteur;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::Arc;
use steam::demo::{JADE, LINA, OMAR};

tests! {
    personne_ne_perd_rien
}

struct Personne {
    b: Banc,
    m: Option<Arc<Moteur>>,
    compte: u64,
    item: u64,
}

impl Personne {
    fn arriver(monde: &Banc, compte: u64, item: u64, fichiers: &Lot) -> Self {
        let b = monde.pc_de(compte);
        for (chemin, contenu) in fichiers {
            let fichier = b.racine().join("mien").join(chemin);
            fs::create_dir_all(fichier.parent().unwrap()).unwrap();
            fs::write(fichier, contenu).unwrap();
        }
        let m = b.ouvrir();
        b.poser_racine(&m);
        let sien = LienPropose {
            dossier: Some(b.racine().join("mien").display().to_string()),
            id: Some(item.to_string()),
            nom: item.to_string(),
            ..lien(&b)
        };
        m.enregistrer_liens(vec![sien]).unwrap();
        m.comparer(vec![item.to_string()]).unwrap();
        b.attendre_tout(&m);
        m.regler_collection(&item.to_string(), Some(LIEN.into()))
            .unwrap();
        let m = Some(m);
        Personne { b, m, compte, item }
    }

    fn moteur(&self) -> &Arc<Moteur> {
        self.m.as_ref().unwrap()
    }

    fn id(&self) -> String {
        self.item.to_string()
    }

    fn lancer_publier(&self) {
        let demande = DemandeEnvoi {
            id: self.id(),
            ..demande()
        };
        self.moteur().publier(vec![demande]).unwrap();
    }

    fn fin(&self, sens: Sens) -> Tache {
        derniere(&self.b, self.moteur(), sens)
    }
}

type Lot = BTreeMap<&'static str, Vec<u8>>;
const EN_PLUS: [&str; 8] = [
    "lua/a.lua",
    "lua/b.lua",
    "lua/c.lua",
    "materials/d.vmt",
    "materials/e.vmt",
    "models/f.mdl",
    "models/f.vvd",
    "sound/g.wav",
];

fn sur_le_serveur(b: &Banc) -> BTreeSet<(String, u32)> {
    let mut tout = BTreeSet::new();
    for item in [MIEN, LAMPES, TRAINS] {
        let rang = versions(b, item) - 1;
        let gma = b.demo.atelier.gma_en_ligne(item, rang).unwrap();
        let gma = coeur::gma::Gma::ouvrir(&gma).unwrap();
        tout.extend(gma.fichiers().iter().map(|f| (f.chemin.clone(), f.crc)));
    }
    tout
}

fn personne_ne_perd_rien() {
    let graines = std::env::var("DOUBLONS_GRAINES").unwrap_or("1..7".into());
    let (de, a) = graines.split_once("..").unwrap();
    let mut faits: BTreeMap<String, u32> = BTreeMap::new();
    for graine in de.parse::<u64>().unwrap()..a.parse().unwrap() {
        println!("graine {graine}");
        une_suite(graine, &mut faits);
    }
    println!("gestes : {faits:?}");
}

fn une_suite(graine: u64, faits: &mut BTreeMap<String, u32>) {
    let mut hasard = Hasard::nouveau(graine);
    let mut noter = |quoi: &str| *faits.entry(quoi.to_owned()).or_default() += 1;
    let b = monde();
    let comptes = [(LINA, MIEN), (OMAR, LAMPES), (JADE, TRAINS)];
    let gens: Vec<Personne> = {
        let mut tout = mes_fichiers();
        for chemin in EN_PLUS {
            tout.insert(chemin, octets(chemin, 300));
        }
        let lots: Vec<Lot> = comptes
            .iter()
            .map(|(compte, item)| {
                let mut lot = tout.clone();
                lot.retain(|_, _| hasard.sous(5) > 0);
                lot.insert("lua/reste.lua", octets(&item.to_string(), 40));
                publier(&b, *compte, *item, &lot);
                lot
            })
            .collect();
        contenir(&b, COLLECTION, &[MIEN, LAMPES, TRAINS]);
        let mut gens = Vec::new();
        for ((compte, item), lot) in comptes.iter().zip(&lots) {
            gens.push(Personne::arriver(&b, *compte, *item, lot));
        }
        gens
    };
    let mut gens = gens;
    let depart = sur_le_serveur(&b);
    for _ in 0..30 {
        let qui = hasard.sous(gens.len());
        match hasard.sous(12) {
            0..=3 => {
                let p = &gens[qui];
                if hasard.sous(2) == 0 {
                    p.moteur().chercher_doublons(&p.id(), true).unwrap();
                    p.fin(Sens::Doublons);
                }
                let vus = p.moteur().doublons(&p.id()).unwrap();
                let mut chemins: Vec<String> = Vec::new();
                for doublon in &vus.liste {
                    if doublon.genre == GenreDoublon::Identique && hasard.sous(2) == 0 {
                        chemins.push(doublon.chemin.clone());
                    }
                }
                if chemins.is_empty() {
                    continue;
                }
                match p.moteur().retirer_doublons(&p.id(), &chemins) {
                    Ok(_) => noter("retirer"),
                    Err(e) => noter(&e.code),
                }
            }
            4..=5 => {
                gens[qui].lancer_publier();
                let tache = gens[qui].fin(Sens::Publier);
                noter(tache.erreur.as_ref().map_or("publier", |e| &e.code));
            }
            6 => {
                let p = &gens[qui];
                p.moteur().remettre_doublons(&p.id()).unwrap();
                noter("remettre");
            }
            7 => {
                let p = &gens[qui];
                p.moteur().chercher_doublons(&p.id(), true).unwrap();
                assert_eq!(p.fin(Sens::Doublons).phase, Phase::Fini);
                noter("chercher");
            }
            8 => {
                gens[qui].m.take().unwrap().fermer();
                gens[qui].m = Some(gens[qui].b.ouvrir());
                gens[qui].moteur().verifier(None).unwrap();
                noter("relancer");
            }
            9..=10 => {
                let p = &gens[qui];
                let chemin = EN_PLUS[hasard.sous(EN_PLUS.len())];
                let fichier = p.b.racine().join("mien").join(chemin);
                fs::create_dir_all(fichier.parent().unwrap()).unwrap();
                fs::write(fichier, octets(chemin, 300)).unwrap();
                p.moteur().verifier(None).unwrap();
                noter("copier");
            }
            _ => {
                gens.iter().for_each(Personne::lancer_publier);
                let mut avertis: Vec<&Personne> = Vec::new();
                for p in &gens {
                    let tache = p.fin(Sens::Publier);
                    let code = tache.erreur.map_or("publier".into(), |e| e.code);
                    noter(&format!("ensemble : {code} {:?}", tache.phase));
                    if code.starts_with("retrait_") {
                        avertis.push(p);
                    }
                }
                if sur_le_serveur(&b) != depart {
                    noter("perdu, puis remis");
                    for p in avertis {
                        p.moteur().remettre_doublons(&p.id()).unwrap();
                        p.lancer_publier();
                        p.fin(Sens::Publier);
                    }
                }
            }
        }
        let manque: Vec<_> = depart.difference(&sur_le_serveur(&b)).cloned().collect();
        let noms: Vec<u64> = gens.iter().map(|p| p.compte).collect();
        assert!(manque.is_empty(), "graine {graine}, {noms:?} : {manque:?}");
    }
    for p in &mut gens {
        p.m.take().unwrap().fermer();
    }
}
