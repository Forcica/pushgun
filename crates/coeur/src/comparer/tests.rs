use super::*;
use crate::essais::Hasard;
use crate::types::{Choix, Genre, RaisonConseil};
use std::collections::BTreeMap;

type Monde = BTreeMap<String, u32>;

fn comparer_sauf(
    base: Option<&[Fichier]>,
    dossier: &[Fichier],
    en_ligne: Option<&[Fichier]>,
    exclusions: &Exclusions,
    options: Options,
) -> Comparaison {
    let dossier = dossier.iter();
    let dossier = dossier.map(|f| (f.chemin.as_str(), regles::classer(&f.chemin), f.contenu()));
    aligner(base, dossier, en_ligne, exclusions, options)
}

fn comparer_listes(
    base: Option<&[Fichier]>,
    dossier: &[Fichier],
    en_ligne: Option<&[Fichier]>,
    options: Options,
) -> Comparaison {
    comparer_sauf(base, dossier, en_ligne, &Exclusions::default(), options)
}

fn liste(monde: &Monde) -> Vec<Fichier> {
    monde
        .iter()
        .map(|(c, &v)| Fichier {
            chemin: c.clone(),
            taille: 10,
            crc: v,
        })
        .collect()
}

fn monde(fichiers: &[(&str, u32)]) -> Monde {
    fichiers
        .iter()
        .map(|(c, v)| ((*c).to_owned(), *v))
        .collect()
}

fn trois(base: Option<&Monde>, dossier: &Monde, en_ligne: &Monde) -> Comparaison {
    let base = base.map(liste);
    let options = Options::default();
    comparer_listes(
        base.as_deref(),
        &liste(dossier),
        Some(&liste(en_ligne)),
        options,
    )
}

fn appliquer(dossier: &Monde, operations: &[Operation]) -> Monde {
    let mut apres = dossier.clone();
    for o in operations {
        assert_eq!(o.avant.map(|c| c.crc), dossier.get(&o.chemin).copied());
        match o.apres {
            Some(c) => apres.insert(o.chemin.clone(), c.crc),
            None => apres.remove(&o.chemin),
        };
    }
    apres
}

fn decision(b: Option<Option<u32>>, d: Option<u32>, e: Option<u32>) -> Option<Decision> {
    let un = |v: Option<u32>| v.map_or_else(Monde::new, |v| monde(&[("lua/a.lua", v)]));
    let ecarts = trois(b.map(un).as_ref(), &un(d), &un(e)).ecarts;
    ecarts.first().map(|e| e.decision)
}

#[test]
fn table_de_verite() {
    use Decision::*;
    const O: Option<u32> = None;
    const A: Option<u32> = Some(1);
    const B: Option<u32> = Some(2);
    const C: Option<u32> = Some(3);
    for (base, dossier, en_ligne, attendu, cas) in [
        (O, O, O, None, "rien nulle part"),
        (A, A, A, None, "inchange"),
        (A, B, A, Some(Publier), "modifie ici"),
        (A, O, A, Some(Publier), "supprime ici"),
        (O, A, O, Some(Publier), "ajoute ici"),
        (A, A, B, Some(Recuperer), "modifie en ligne"),
        (A, A, O, Some(Recuperer), "supprime en ligne"),
        (O, O, A, Some(Recuperer), "ajoute en ligne"),
        (A, B, B, None, "modifie des deux cotes a l'identique"),
        (O, A, A, None, "ajoute des deux cotes a l'identique"),
        (A, O, O, None, "supprime des deux cotes"),
        (A, B, C, Some(Conflit), "modifie des deux cotes"),
        (O, A, B, Some(Conflit), "ajoute des deux cotes"),
        (A, O, B, Some(Conflit), "supprime ici, modifie en ligne"),
        (A, B, O, Some(Conflit), "modifie ici, supprime en ligne"),
    ] {
        assert_eq!(decision(Some(base), dossier, en_ligne), attendu, "{cas}");
    }
    for (dossier, en_ligne, attendu) in [
        (O, O, None),
        (A, A, None),
        (A, B, Some(Conflit)),
        (A, O, Some(Conflit)),
        (O, A, Some(Conflit)),
    ] {
        assert_eq!(decision(None, dossier, en_ligne), attendu, "sans base");
    }
}

fn trois_sans(
    base: Option<&Monde>,
    dossier: &Monde,
    en_ligne: &Monde,
    exclusions: &Exclusions,
) -> Comparaison {
    let base = base.map(liste);
    comparer_sauf(
        base.as_deref(),
        &liste(dossier),
        Some(&liste(en_ligne)),
        exclusions,
        Options::default(),
    )
}

const V: u64 = 1_000_000;

fn premiere(fichiers: &[(&str, u32, i64, u32)], sures: bool) -> Comparaison {
    let temoins: Vec<String> = (0..20).map(|n| format!("lua/temoin{n}.lua")).collect();
    let temoins = temoins.iter().map(|c| (c.as_str(), 1, -50, 1));
    premiere_avec(
        &temoins.chain(fichiers.iter().copied()).collect::<Vec<_>>(),
        sures,
    )
}

fn premiere_avec(fichiers: &[(&str, u32, i64, u32)], sures: bool) -> Comparaison {
    let contenu = |crc| Contenu { taille: 10, crc };
    let mut inventaire = Inventaire::default();
    let mut en_ligne = Vec::new();
    for (chemin, ici, date, la) in fichiers {
        if *ici > 0 {
            let local = crate::parcours::FichierLocal {
                chemin: (*chemin).into(),
                reel: (*chemin).into(),
                taille: 10,
                date: (V as i64 + date) * 1_000_000_000,
                classe: regles::classer(chemin),
            };
            inventaire.suivis.push((local, contenu(*ici)));
        }
        if *la > 0 {
            en_ligne.push(Fichier::nouveau(*chemin, contenu(*la)));
        }
    }
    inventaire
        .suivis
        .sort_by(|a, b| a.0.chemin.cmp(&b.0.chemin));
    let options = Options::default();
    let mut c = comparer(None, &inventaire, Some(&en_ligne), options).unwrap();
    let dates = Dates {
        publiee_le: V,
        maintenant: V + 1_000,
        sures,
    };
    c.dater(&inventaire, &en_ligne, dates);
    c
}

#[test]
fn les_dates_tranchent_ou_conseillent() {
    use Decision::*;
    use RaisonConseil::*;
    let (mien, leur) = (Some(Garder::Mien), Some(Garder::Leur));
    for (quoi, fichier, decision, conseil, raison) in [
        ("ajoute", ("lua/a.lua", 5, 10, 0), Publier, None, None),
        (
            "vieux, pas en ligne",
            ("lua/a.lua", 5, -10, 0),
            Conflit,
            None,
            Some(Melange),
        ),
        (
            "meme seconde",
            ("lua/a.lua", 5, 0, 0),
            Conflit,
            None,
            Some(Melange),
        ),
        (
            "modifie",
            ("lua/a.lua", 5, 10, 6),
            Conflit,
            mien,
            Some(PlusRecents),
        ),
        (
            "vieux",
            ("lua/a.lua", 5, -10, 6),
            Conflit,
            leur,
            Some(PlusAnciens),
        ),
        (
            "manque",
            ("lua/a.lua", 0, 0, 6),
            Conflit,
            leur,
            Some(SeulementEnLigne),
        ),
        (
            "date du futur",
            ("lua/a.lua", 5, 5_000, 6),
            Conflit,
            None,
            Some(Melange),
        ),
    ] {
        let c = premiere(&[fichier], true);
        let vu = (c.ecarts[0].decision, c.conseil());
        assert_eq!(vu, (decision, (conseil, raison)), "{quoi}");
        let c = premiere(&[fichier], false);
        let vu = (c.ecarts[0].decision, c.conseil());
        assert_eq!(vu, (Conflit, (None, Some(DatesDouteuses))), "{quoi}");
    }
    let ajouts = premiere(&[("lua/a.lua", 5, 10, 0), ("lua/b.lua", 5, 20, 0)], true);
    assert!(ajouts.base_evidente());
    assert_eq!(ajouts.changements_en_ligne(), Some(Vec::new()));
    let deux = premiere(&[("lua/a.lua", 5, 10, 0), ("lua/b.lua", 5, 10, 6)], true);
    assert_eq!(deux.conseil(), (mien, Some(PlusRecents)));
    let vus = deux.changements_du_dossier(&Cochage::default());
    let vus: Vec<_> = vus
        .iter()
        .map(|c| (c.conflit, c.conseil, c.coche))
        .collect();
    assert_eq!(vus, [(false, None, true), (true, mien, true)]);
    assert_eq!(deux.changements_en_ligne().unwrap().len(), 1);
    let melange = premiere(&[("lua/a.lua", 5, -10, 6), ("lua/b.lua", 5, 10, 6)], true);
    assert_eq!(melange.conseil(), (None, Some(Melange)));
}

#[test]
fn un_modele_n_a_qu_un_conseil() {
    let mien = Some(Garder::Mien);
    let modele = |vvd, phy| {
        let c = premiere(&[("models/m.mdl", 5, 10, 6), vvd, phy], true);
        assert!(c.ecarts.iter().all(|e| e.decision == Decision::Conflit));
        let premier = c.ecarts[0].conseil;
        assert!(c.ecarts.iter().all(|e| e.conseil == premier));
        premier
    };
    let neuf = ("models/m.vvd", 5, 10, 6);
    assert_eq!(modele(neuf, ("models/m.phy", 5, 10, 0)), mien, "un ajout");
    assert_eq!(modele(neuf, ("models/m.phy", 0, 0, 6)), mien, "efface ici");
    assert_eq!(
        modele(neuf, ("models/m.phy", 5, -10, 6)),
        None,
        "des deux ages"
    );
    let neufs = [("models/n.mdl", 5, 10, 0), ("models/n.vvd", 5, 10, 0)];
    assert!(premiere(&neufs, true).base_evidente());
}

#[test]
fn une_copie_recente_ne_passe_pas_pour_neuve() {
    let pack = |nombre: usize, redates: usize| {
        let noms: Vec<String> = (0..nombre).map(|n| format!("lua/{n:03}.lua")).collect();
        let mut fichiers: Vec<(&str, u32, i64, u32)> = noms
            .iter()
            .enumerate()
            .map(|(n, c)| (c.as_str(), 1, if n < redates { 10 } else { -10 }, 1))
            .collect();
        fichiers.push(("lua/vieux.lua", 5, 10, 6));
        fichiers.push(("lua/retire.lua", 5, 10, 0));
        let c = premiere_avec(&fichiers, true);
        assert!(!c.base_evidente());
        c.dates_fiables.unwrap()
    };
    assert!(!pack(100, 100), "copie entiere");
    assert!(!pack(100, 5), "un sur vingt");
    assert!(pack(100, 4));
    assert!(!pack(19, 0), "trop peu pour en juger");
    assert!(pack(20, 0));
    assert!(!pack(20, 1));
}

#[test]
fn un_fichier_exclu_est_une_suppression() {
    let exclusions = Exclusions::nouvelles(&["lua/dev/*"]);
    let choix = |garder| Choix {
        chemin: "lua/dev/x.lua".into(),
        garder,
    };
    let dossier = monde(&[("lua/a.lua", 1)]);
    let en_ligne = monde(&[("lua/a.lua", 1), ("lua/dev/x.lua", 2)]);
    for base in [
        None,
        Some(monde(&[("lua/a.lua", 1)])),
        Some(monde(&[("lua/a.lua", 1), ("lua/dev/x.lua", 1)])),
        Some(en_ligne.clone()),
    ] {
        let c = trois_sans(base.as_ref(), &dossier, &en_ligne, &exclusions);
        assert!(c.base_evidente(), "rien a demander");
        let cochage = Cochage::default();
        let changements = c.changements_du_dossier(&cochage);
        let vu: Vec<_> = changements
            .iter()
            .map(|c| (c.chemin.as_str(), c.genre, c.coche, c.conflit, c.exclu))
            .collect();
        let attendu = ("lua/dev/x.lua", Genre::Supprime, false, false, true);
        assert_eq!(vu, [attendu]);
        assert_eq!(c.changements_en_ligne(), Some(Vec::new()));
        for reponse in [
            Reponse::Choix(&[]),
            Reponse::Choix(&[choix(Garder::Mien)]),
            Reponse::PrendreEnLigne,
        ] {
            assert!(c.planifier(reponse).unwrap().is_empty());
        }
        let e = c.planifier(Reponse::Choix(&[choix(Garder::Leur)]));
        assert!(e.unwrap_err().est("fichier_exclu"));
    }
    let c = trois_sans(Some(&en_ligne), &dossier, &dossier, &exclusions);
    assert!(c.ecarts.is_empty());
}

#[test]
fn empreinte_des_deux_contenus() {
    let vue = |dossier: u32, en_ligne: Option<u32>| {
        let un = |v: Option<u32>| v.map_or_else(Monde::new, |v| monde(&[("lua/a.lua", v)]));
        let comparaison = trois(Some(&un(Some(1))), &un(Some(dossier)), &un(en_ligne));
        let mien = comparaison.changements_du_dossier(&Cochage::default());
        let leur = comparaison.changements_en_ligne().unwrap();
        assert_eq!(
            mien[0].empreinte, leur[0].empreinte,
            "la meme des deux cotes"
        );
        mien[0].empreinte.clone()
    };
    let depart = vue(2, Some(3));
    assert_eq!(depart, vue(2, Some(3)));
    for autre in [vue(4, Some(3)), vue(2, Some(4)), vue(2, None)] {
        assert_ne!(depart, autre);
    }
}

#[test]
fn version_en_ligne_inconnue() {
    let base = monde(&[("lua/a.lua", 1), ("lua/b.lua", 1)]);
    let dossier = monde(&[("lua/a.lua", 2), ("lua/b.lua", 1)]);
    let options = Options::default();
    let c = comparer_listes(Some(&liste(&base)), &liste(&dossier), None, options);
    assert_eq!(c.comptes(&Cochage::default()).a_publier, 1);
    assert_eq!(c.changements_en_ligne(), None);
    assert!(c.planifier(Reponse::Choix(&[])).is_err());
    assert!(!c.base_evidente());
    let e = comparer(None, &Inventaire::default(), None, options).unwrap_err();
    assert!(e.est("jamais_compare"));
}

#[test]
fn modele_change_des_deux_cotes() {
    let base = monde(&[
        ("models/a.mdl", 1),
        ("models/a.vvd", 1),
        ("models/a.phy", 1),
        ("lua/a.lua", 1),
    ]);
    let mut dossier = base.clone();
    dossier.insert("models/a.mdl".into(), 2);
    let mut en_ligne = base.clone();
    en_ligne.insert("models/a.vvd".into(), 3);
    en_ligne.insert("lua/a.lua".into(), 3);
    let c = trois(Some(&base), &dossier, &en_ligne);
    let comptes = c.comptes(&Cochage::default());
    assert_eq!(
        (comptes.conflits, comptes.a_recuperer, comptes.a_publier),
        (1, 1, 0)
    );
    assert_eq!(c.etat(&Cochage::default()), Etat::Conflit);
    assert_eq!(
        c.planifier(Reponse::Choix(&[])).unwrap_err().code,
        "conflit"
    );

    let ici = c.changements_du_dossier(&Cochage::default());
    assert_eq!(ici.len(), 1);
    assert!(ici[0].conflit && ici[0].groupe.as_deref() == Some("models/a"));
    let la = c.changements_en_ligne().unwrap();
    assert_eq!(
        la.iter().map(|c| c.conflit).collect::<Vec<_>>(),
        [false, true]
    );

    let choix = |garder| {
        [Choix {
            chemin: "models/a.phy".into(),
            garder,
        }]
    };
    let mien = appliquer(
        &dossier,
        &c.planifier(Reponse::Choix(&choix(Garder::Mien))).unwrap(),
    );
    assert_eq!(
        (
            mien["models/a.mdl"],
            mien["models/a.vvd"],
            mien["lua/a.lua"]
        ),
        (2, 1, 3)
    );
    let leur = appliquer(
        &dossier,
        &c.planifier(Reponse::Choix(&choix(Garder::Leur))).unwrap(),
    );
    assert_eq!(leur, en_ligne);
    let suite = trois(Some(&en_ligne), &mien, &en_ligne);
    assert_eq!(suite.comptes(&Cochage::default()).a_publier, 2);

    let contraires = [
        Choix {
            chemin: "models/a.mdl".into(),
            garder: Garder::Mien,
        },
        Choix {
            chemin: "models/a.vvd".into(),
            garder: Garder::Leur,
        },
    ];
    assert!(c.planifier(Reponse::Choix(&contraires)).is_err());
}

#[test]
fn premier_lancement() {
    let dossier = monde(&[("lua/a.lua", 1), ("lua/b.lua", 2), ("lua/moi.lua", 5)]);
    let en_ligne = monde(&[("lua/a.lua", 1), ("lua/b.lua", 3), ("lua/eux.lua", 6)]);
    let c = trois(None, &dossier, &en_ligne);
    assert_eq!(c.etat(&Cochage::default()), Etat::ATrancher);
    assert_eq!(c.comptes(&Cochage::default()).conflits, 3);
    assert!(c.planifier(Reponse::Choix(&[])).unwrap_err().est("conflit"));
    assert!(!c.base_evidente());

    assert!(c.planifier(Reponse::GarderDossier).unwrap().is_empty());
    let apres = trois(Some(&en_ligne), &dossier, &en_ligne);
    let changements = apres.changements_du_dossier(&Cochage::default());
    let vus: Vec<_> = changements
        .iter()
        .map(|c| (c.chemin.as_str(), c.genre, c.coche))
        .collect();
    assert_eq!(
        vus,
        [
            ("lua/b.lua", Genre::Modifie, true),
            ("lua/eux.lua", Genre::Supprime, false),
            ("lua/moi.lua", Genre::Ajoute, true),
        ]
    );

    let pris = appliquer(&dossier, &c.planifier(Reponse::PrendreEnLigne).unwrap());
    let attendu = [
        ("lua/a.lua", 1),
        ("lua/b.lua", 3),
        ("lua/eux.lua", 6),
        ("lua/moi.lua", 5),
    ];
    assert_eq!(pris, monde(&attendu));

    let choix = [
        Choix {
            chemin: "lua/b.lua".into(),
            garder: Garder::Mien,
        },
        Choix {
            chemin: "lua/eux.lua".into(),
            garder: Garder::Leur,
        },
        Choix {
            chemin: "lua/moi.lua".into(),
            garder: Garder::Leur,
        },
    ];
    let un_par_un = appliquer(&dossier, &c.planifier(Reponse::Choix(&choix)).unwrap());
    assert_eq!(
        un_par_un,
        monde(&[("lua/a.lua", 1), ("lua/b.lua", 2), ("lua/eux.lua", 6)])
    );

    let identiques = trois(None, &en_ligne, &en_ligne);
    assert!(identiques.base_evidente());
    assert_eq!(identiques.etat(&Cochage::default()), Etat::AJour);
}

#[test]
fn dossier_vide_se_remplit_sans_question() {
    let en_ligne = monde(&[("lua/a.lua", 1), ("lua/b.lua", 3)]);
    for base in [None, Some(&en_ligne)] {
        let c = trois(base, &Monde::new(), &en_ligne);
        assert_eq!(c.etat(&Cochage::default()), Etat::DossierVide);
        assert!(!c.base_evidente());
        let plan = c.planifier(Reponse::Choix(&[])).unwrap();
        assert_eq!(appliquer(&Monde::new(), &plan), en_ligne);
    }
}

#[test]
fn reprendre_un_fichier_sans_conflit() {
    let base = monde(&[("lua/a.lua", 1), ("lua/b.lua", 1)]);
    let dossier = monde(&[("lua/a.lua", 2), ("lua/b.lua", 2)]);
    let c = trois(Some(&base), &dossier, &base);
    let choix = [Choix {
        chemin: "lua/a.lua".into(),
        garder: Garder::Leur,
    }];
    let apres = appliquer(&dossier, &c.planifier(Reponse::Choix(&choix)).unwrap());
    assert_eq!(apres, monde(&[("lua/a.lua", 1), ("lua/b.lua", 2)]));
}

#[test]
fn cases_et_comptes() {
    let base = monde(&[
        ("lua/m.lua", 1),
        ("lua/s.lua", 1),
        ("models/x.mdl", 1),
        ("models/x.phy", 1),
        ("models/y.mdl", 1),
        ("models/y.phy", 1),
    ]);
    let dossier = monde(&[("lua/m.lua", 2), ("lua/n.lua", 1), ("models/x.mdl", 2)]);
    let c = trois(Some(&base), &dossier, &base);
    let mut cochage = Cochage::default();
    let attendu = HashSet::from(["lua/m.lua", "lua/n.lua", "models/x.mdl", "models/x.phy"]);
    assert_eq!(c.coches(&cochage), attendu);
    assert_eq!(c.comptes(&cochage).a_publier, 7);
    cochage.cocher(&["models/y.mdl", "lua/m.lua"], false);
    cochage.cocher(&["lua/s.lua"], true);
    assert_eq!(
        c.comptes(&cochage),
        Comptes {
            a_publier: 4,
            decoches: 3,
            ..Default::default()
        }
    );
    assert!(c.coches(&cochage).contains("lua/s.lua"));
    assert!(!c.coches(&cochage).contains("lua/m.lua"));
    let mut tout = Cochage::default();
    tout.cocher(
        &base.keys().chain(dossier.keys()).collect::<Vec<_>>(),
        false,
    );
    assert_eq!(c.etat(&tout), Etat::AJour);
}

#[test]
fn fichiers_hors_jeu() {
    let en_ligne = monde(&[("models/a.dx80.vtx", 1), ("virus.exe", 1), ("lua/a.lua", 1)]);
    let dossier = monde(&[("lua/a.lua", 1), ("notes.psd", 1)]);
    let avec = trois(None, &dossier, &en_ligne);
    assert_eq!(avec.ecarts.len(), 1);
    let options = Options {
        exclure_inutiles: true,
    };
    let sans = comparer_listes(None, &liste(&dossier), Some(&liste(&en_ligne)), options);
    assert!(sans.ecarts.is_empty() && sans.base_evidente());
}

fn exclure_ne_change_rien_d_autre(base: Option<&Monde>, dossier: &Monde, en_ligne: &Monde) {
    let exclusions = Exclusions::nouvelles(&["*.phy", "models/n*"]);
    let sans = |monde: &Monde| -> Monde {
        let gardes = monde.iter().filter(|(c, _)| !exclusions.visent(c));
        gardes.map(|(c, v)| (c.clone(), *v)).collect()
    };
    let avec = trois_sans(base, &sans(dossier), en_ligne, &exclusions);
    let attendu = trois(base.map(sans).as_ref(), &sans(dossier), &sans(en_ligne));
    let (exclus, autres): (Vec<_>, Vec<_>) = avec.ecarts.iter().cloned().partition(|e| e.exclu);
    assert_eq!(autres, attendu.ecarts);
    let plan = |c: &Comparaison| c.planifier(Reponse::PrendreEnLigne).unwrap();
    assert_eq!(plan(&avec), plan(&attendu));
    let en_ligne = en_ligne.keys().filter(|c| exclusions.visent(c));
    assert!(exclus.iter().map(|e| &e.chemin).eq(en_ligne));
}

#[test]
fn recuperer_puis_publier_ne_perd_rien() {
    const CHEMINS: [&str; 8] = [
        "lua/a.lua",
        "lua/b.lua",
        "materials/c.vtf",
        "models/m.mdl",
        "models/m.vvd",
        "models/m.phy",
        "models/n.mdl",
        "models/n.dx90.vtx",
    ];
    for graine in 0..5_000 {
        let mut hasard = Hasard::nouveau(graine);
        let mut suivant = 100;
        let mut base = Monde::new();
        for chemin in CHEMINS {
            if hasard.sous(3) > 0 {
                base.insert(chemin.into(), 1);
            }
        }
        let mut changer = |depart: &Monde, hasard: &mut Hasard| {
            let mut apres = depart.clone();
            for chemin in CHEMINS {
                match hasard.sous(8) {
                    0 | 1 => {
                        suivant += 1;
                        apres.insert(chemin.into(), suivant);
                    }
                    2 => drop(apres.remove(chemin)),
                    3 => drop(apres.insert(chemin.into(), 50)),
                    _ => {}
                }
            }
            apres
        };
        let dossier = changer(&base, &mut hasard);
        let en_ligne = changer(&base, &mut hasard);
        let connue = hasard.sous(4) > 0;
        let c = trois(connue.then_some(&base), &dossier, &en_ligne);
        exclure_ne_change_rien_d_autre(connue.then_some(&base), &dossier, &en_ligne);

        let mut choix = HashMap::new();
        for ecart in c.ecarts.iter().filter(|e| e.decision == Decision::Conflit) {
            let garder = if hasard.sous(2) == 0 {
                Garder::Mien
            } else {
                Garder::Leur
            };
            choix
                .entry(regles::cle(&ecart.chemin).to_owned())
                .or_insert(garder);
        }
        let demandes: Vec<Choix> = c
            .ecarts
            .iter()
            .filter_map(|e| {
                let garder = *choix.get(regles::cle(&e.chemin))?;
                Some(Choix {
                    chemin: e.chemin.clone(),
                    garder,
                })
            })
            .collect();
        let recupere = appliquer(&dossier, &c.planifier(Reponse::Choix(&demandes)).unwrap());

        let suite = trois(Some(&en_ligne), &recupere, &en_ligne);
        assert!(
            suite.ecarts.iter().all(|e| e.decision == Decision::Publier),
            "{graine}"
        );
        let mut publie = en_ligne.clone();
        for e in &suite.ecarts {
            match e.dossier {
                Some(contenu) => publie.insert(e.chemin.clone(), contenu.crc),
                None => publie.remove(&e.chemin),
            };
        }
        assert_eq!(publie, recupere, "{graine}");

        let vide = dossier.is_empty();
        for chemin in CHEMINS {
            let [b, d, e, p] = [&base, &dossier, &en_ligne, &publie].map(|m| m.get(chemin));
            let garde = choix.get(regles::cle(chemin));
            let note = format!("graine {graine}, {chemin}");
            if vide || d == e {
                assert_eq!(p, e, "{note}");
                continue;
            }
            match garde {
                Some(Garder::Mien) => assert_eq!(p, d, "{note}"),
                Some(Garder::Leur) => assert_eq!(p, e, "{note}"),
                None => {
                    assert!(connue, "{note} : tranche sans l'utilisateur");
                    assert!(d == b || e == b, "{note} : conflit cache");
                    assert_eq!(p, if d == b { e } else { d }, "{note}");
                }
            }
        }
        for groupe in ["models/m", "models/n"] {
            let mut cotes = HashSet::new();
            for chemin in CHEMINS.iter().filter(|c| regles::groupe(c) == Some(groupe)) {
                let [d, e, p] = [&dossier, &en_ligne, &publie].map(|m| m.get(*chemin));
                if d != e {
                    cotes.insert(p == d);
                }
            }
            assert!(cotes.len() < 2, "graine {graine}, {groupe}");
        }
    }
}
