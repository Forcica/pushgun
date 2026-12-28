use super::*;
use std::ops::Range;

fn chemins(lot: &str, rangs: Range<usize>) -> Chemins {
    rangs.map(|n| format!("lua/{lot}/{n}.lua")).collect()
}
fn dossier(nom: &str, chemins: Chemins) -> Dossier {
    Dossier {
        nom: nom.into(),
        fichiers: chemins.into_iter().map(|c| (c, 100)).collect(),
    }
}
fn item(id: u64, titre: &str, chemins: Chemins) -> Item {
    Item {
        id,
        titre: titre.into(),
        taille: chemins.len() as u64 * 100,
        chemins: Some(chemins),
    }
}
fn inconnu(id: u64, titre: &str, taille: u64) -> Item {
    Item {
        id,
        titre: titre.into(),
        taille,
        chemins: None,
    }
}
fn reunir(a: Chemins, b: Chemins) -> Chemins {
    a.into_iter().chain(b).collect()
}
fn relier(dossiers: &[Dossier], items: &[Item], indices: &Indices) -> Vec<u64> {
    let emprunts: Vec<&Dossier> = dossiers.iter().collect();
    let liens = associer(&emprunts, items, indices);
    (0..dossiers.len())
        .map(|d| liens.get(&d).map_or(0, |(id, _)| *id))
        .collect()
}
fn seuls(dossiers: &[Dossier], items: &[Item]) -> Vec<u64> {
    relier(dossiers, items, &Indices::default())
}

#[test]
fn contenu_reconnu_sous_un_autre_nom() {
    let dossiers = [
        dossier("final_v2", chemins("lampe", 0..20)),
        dossier("truc", chemins("train", 2..24)),
        dossier("autre", chemins("inedit", 0..20)),
    ];
    let items = [
        item(1, "Lampe", chemins("lampe", 0..20)),
        item(2, "Train", chemins("train", 0..20)),
        item(3, "Chaise", chemins("chaise", 0..20)),
    ];
    assert_eq!(seuls(&dossiers, &items), [1, 2, 0]);
    let liens = associer(&[&dossiers[0]], &items, &Indices::default());
    assert_eq!(liens[&0].1, OrigineLien::Contenu);
}

#[test]
fn soixante_pour_cent_des_deux_cotes() {
    let items = [item(1, "Lampe", chemins("lampe", 0..100))];
    let lie = |rangs| seuls(&[dossier("x", chemins("lampe", rangs))], &items)[0];
    assert_eq!((lie(0..60), lie(0..59)), (1, 0), "il en manque trop");
    assert_eq!((lie(0..166), lie(0..167)), (1, 0), "il y en a trop en plus");
    let petit = [item(1, "Lampe", chemins("lampe", 0..4))];
    assert_eq!(seuls(&[dossier("x", chemins("lampe", 0..4))], &petit), [0]);
}

#[test]
fn deux_addons_presque_identiques() {
    let essai = reunir(chemins("lampe", 0..50), chemins("essai", 0..2));
    let items = [
        item(1, "Lampe", chemins("lampe", 0..50)),
        item(2, "Lampe (essai)", essai.clone()),
    ];
    let d = |nom: &str| [dossier(nom, essai.clone())];
    assert_eq!(seuls(&d("lampe_dev"), &items), [0]);
    assert_eq!(seuls(&d("lampe"), &items), [1], "le titre tranche");
    let cache = |taille| {
        [
            item(1, "Lampe", chemins("lampe", 0..50)),
            inconnu(2, "Lampe (essai)", taille),
        ]
    };
    assert_eq!(seuls(&d("lampe_dev"), &cache(5_200)), [0]);
    assert_eq!(seuls(&d("lampe_dev"), &cache(9_000)), [0]);
    assert_eq!(seuls(&d("lampe_dev"), &cache(900_000)), [1]);
    let indices = Indices {
        pris: HashSet::from([2]),
        ..Indices::default()
    };
    assert_eq!(relier(&d("lampe_dev"), &cache(5_200), &indices), [1]);
}

#[test]
fn une_vieille_copie() {
    let items = [item(1, "Lampe", chemins("lampe", 0..50))];
    let dossiers = [
        dossier("travail", chemins("lampe", 0..52)),
        dossier("copie de mars", chemins("lampe", 0..35)),
    ];
    assert_eq!(seuls(&dossiers, &items), [0, 0]);
    let indices = Indices {
        gmpublisher: vec![(0, 1)],
        ..Indices::default()
    };
    assert_eq!(relier(&dossiers, &items, &indices), [1, 0]);
}

#[test]
fn un_dossier_qui_contient_deux_addons() {
    let tout = reunir(chemins("lampe", 0..80), chemins("train", 0..20));
    let items = [
        item(1, "Lampe", chemins("lampe", 0..80)),
        item(2, "Train", chemins("train", 0..20)),
    ];
    assert_eq!(seuls(&[dossier("tout", tout.clone())], &items), [0]);
    let mut caches = items;
    caches[1] = inconnu(2, "Train", 2_100);
    assert_eq!(seuls(&[dossier("tout", tout.clone())], &caches), [0]);
    caches[1] = inconnu(2, "Chaise", 500_000);
    assert_eq!(seuls(&[dossier("tout", tout)], &caches), [1]);
}

#[test]
fn un_addon_decoupe_en_deux() {
    let items = [item(1, "Ville", chemins("ville", 0..100))];
    let moities = [
        dossier("ville_1", chemins("ville", 0..70)),
        dossier("ville_2", chemins("ville", 70..100)),
    ];
    assert_eq!(seuls(&moities, &items), [0, 0]);
    let items = [
        item(1, "Ville 1", chemins("ville", 0..70)),
        item(2, "Ville 2", chemins("ville", 70..100)),
    ];
    let entier = || [dossier("ville", chemins("ville", 0..100))];
    assert_eq!(seuls(&entier(), &items), [0]);
    let items = [
        item(1, "Ville (ancien)", chemins("ville", 0..100)),
        inconnu(2, "Ville 1", 7_000),
        inconnu(3, "Ville 2", 3_000),
    ];
    assert_eq!(seuls(&moities[..1], &items), [0]);
}

#[test]
fn titre_identique_et_unique() {
    let vide = |nom: &str| dossier(nom, chemins(nom, 0..3));
    let items = [
        inconnu(1, "Lampe Tempête", 1),
        inconnu(2, "Train", 1),
        inconnu(3, "TRAIN", 1),
        inconnu(4, "Chaise 1", 1),
        inconnu(5, "---", 1),
    ];
    let dossiers = [
        vide("lampe_tempête"),
        vide("train"),
        vide("chaise-2"),
        vide("chaise"),
        vide("_"),
    ];
    assert_eq!(seuls(&dossiers, &items), [1, 0, 0, 0, 0]);
    let deux = [vide("lampe tempête"), vide("Lampe-Tempête")];
    assert_eq!(seuls(&deux, &items), [0, 0]);
}

#[test]
fn un_titre_contredit_par_le_contenu() {
    let items = [
        item(1, "Lampe", chemins("ancienne", 0..3)),
        item(2, "Train", chemins("lampe", 0..20)),
    ];
    let d = |n| [dossier("lampe", chemins("lampe", 0..n))];
    assert_eq!(seuls(&d(20), &items), [2], "le contenu d'abord");
    assert_eq!(seuls(&d(3), &items[..1]), [0], "aucun fichier commun");
    let cache = [
        inconnu(1, "Lampe", 2_000),
        item(2, "Train", chemins("lampe", 0..20)),
    ];
    assert_eq!(
        seuls(&d(20), &cache),
        [0],
        "les deux indices se contredisent"
    );
}

#[test]
fn ancien_outil() {
    let dossiers = [
        dossier("a", chemins("lampe", 0..20)),
        dossier("b", chemins("train", 0..20)),
    ];
    let items = [
        item(1, "Lampe", chemins("lampe", 0..20)),
        item(2, "Train", chemins("train", 0..20)),
        inconnu(3, "Chaise", 5),
    ];
    let relier = |gmpublisher: &[(usize, u64)], choisis: &[(usize, u64)]| {
        let indices = Indices {
            gmpublisher: gmpublisher.to_vec(),
            choisis: choisis.to_vec(),
            ..Indices::default()
        };
        relier(&dossiers, &items, &indices)
    };
    assert_eq!(relier(&[(0, 3)], &[]), [3, 2], "le lien exact passe avant");
    assert_eq!(relier(&[(0, 2)], &[]), [1, 2]);
    assert_eq!(relier(&[(0, 3), (0, 1)], &[]), [1, 2]);
    assert_eq!(relier(&[(0, 3), (1, 3)], &[]), [1, 2]);
    assert_eq!(
        relier(&[(0, 1)], &[(1, 1)]),
        [0, 1],
        "le choix passe avant tout"
    );
}

#[test]
fn sans_la_liste_du_compte_seulement_les_liens_exacts() {
    let dossiers = [
        dossier("lampe", chemins("lampe", 0..20)),
        dossier("x", chemins("train", 0..20)),
    ];
    let items = [
        item(1, "Lampe", chemins("lampe", 0..20)),
        item(2, "Train", chemins("train", 0..20)),
    ];
    let indices = Indices {
        gmpublisher: vec![(1, 2)],
        liste_incomplete: true,
        ..Indices::default()
    };
    assert_eq!(relier(&dossiers, &items, &indices), [0, 2]);
}

#[test]
fn un_couple_refuse_ne_revient_pas() {
    let dossiers = [dossier("lampe", chemins("lampe", 0..20))];
    let items = [item(1, "Lampe", chemins("lampe", 0..20))];
    let indices = Indices {
        gmpublisher: vec![(0, 1)],
        refuses: HashSet::from([(0, 1)]),
        ..Indices::default()
    };
    assert_eq!(relier(&dossiers, &items, &indices), [0]);
}

#[test]
fn aucun_lien_faux_au_hasard() {
    struct Hasard(u64);
    impl Hasard {
        fn sous(&mut self, max: usize) -> usize {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % max as u64) as usize
        }
        fn cent(&mut self, chances: usize) -> bool {
            self.sous(100) < chances
        }
    }
    let taille = |chemin: &str| {
        let somme = chemin
            .bytes()
            .fold(7u64, |a, o| a.wrapping_mul(31) + u64::from(o));
        100 + somme % 20_000
    };
    let peser = |c: &Chemins| c.iter().map(|c| taille(c)).sum::<u64>();
    let mondes = std::env::var("MONDES").map_or(3_000, |n| n.parse().unwrap());
    let (mut justes, mut dossiers_vus) = (0, 0);
    for graine in 0..mondes {
        let mut h = Hasard(graine);
        let mut vrais: Vec<Chemins> = Vec::new();
        for famille in 0..1 + h.sous(4) {
            let n = 5 + h.sous(60);
            let lot = format!("f{famille}");
            let entier = chemins(&lot, 0..n);
            match h.sous(5) {
                0 => {
                    let neufs = chemins(&format!("{lot}n"), 0..h.sous(1 + n / 5));
                    vrais.push(reunir(entier.clone(), neufs));
                    vrais.push(entier);
                }
                1 => {
                    let coupe = 1 + h.sous(n - 1);
                    vrais.push(chemins(&lot, 0..coupe));
                    vrais.push(chemins(&lot, coupe..n));
                    if h.cent(50) {
                        vrais.push(entier);
                    }
                }
                2 => {
                    if let Some(avant) = vrais.last().cloned() {
                        vrais.push(reunir(entier.clone(), avant));
                    }
                    vrais.push(entier);
                }
                _ => vrais.push(entier),
            }
        }
        let items: Vec<Item> = vrais
            .iter()
            .enumerate()
            .map(|(i, c)| Item {
                id: i as u64 + 1,
                titre: format!("Titre {i}"),
                taille: peser(c) + 40 * c.len() as u64,
                chemins: h.cent(60).then(|| c.clone()),
            })
            .collect();
        let mut dossiers = Vec::new();
        let mut attendus = Vec::new();
        for (i, vrai) in vrais.iter().enumerate() {
            for _ in 0..[1, 1, 0, 2][h.sous(4)] {
                let (perdus, neufs) = (h.sous(25), h.sous(1 + vrai.len() / 4));
                let mut ici: Vec<String> = vrai.iter().cloned().collect();
                ici.sort();
                ici.retain(|_| !h.cent(perdus));
                ici.extend(chemins(&format!("ici{i}"), 0..neufs));
                dossiers.push(Dossier {
                    nom: format!("dossier {}", dossiers.len()),
                    fichiers: ici.into_iter().map(|c| (c.clone(), taille(&c))).collect(),
                });
                attendus.push(i as u64 + 1);
            }
        }
        let trouves = seuls(&dossiers, &items);
        for (trouve, attendu) in trouves.iter().zip(&attendus) {
            assert!(
                *trouve == 0 || trouve == attendu,
                "monde {graine} : lié à {trouve} au lieu de {attendu}"
            );
            justes += usize::from(trouve == attendu);
            dossiers_vus += 1;
        }
    }
    println!("{justes} liens justes sur {dossiers_vus} dossiers, aucun faux");
    assert!(justes * 40 > dossiers_vus, "la reconnaissance ne sert plus");
}
