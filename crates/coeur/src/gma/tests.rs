use super::ecriture::TAILLE_LOT;
use super::*;
use crate::essais::{poser, Bac, Hasard};
use crate::types::{Contenu, Fichier};
use crate::{disque, Resultat, Suivi};
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

fn fichier(chemin: &str, octets: &[u8]) -> Fichier {
    let contenu = Contenu {
        taille: octets.len() as u64,
        crc: crc32fast::hash(octets),
    };
    Fichier::nouveau(chemin, contenu)
}

fn pack(dossier: &Path, contenus: &[(&str, Vec<u8>)]) -> Vec<Entree> {
    contenus
        .iter()
        .map(|(chemin, octets)| {
            poser(dossier, chemin, octets);
            Entree {
                fichier: fichier(chemin, octets),
                source: Source::Disque(dossier.join(chemin)),
            }
        })
        .collect()
}

fn en_tete() -> EnTete {
    EnTete {
        titre: "Sons".into(),
        auteur: "Omar".into(),
        date: 1_798_300_000,
        genre: String::new(),
    }
}

fn brut(entrees: &[(&[u8], i64, u32)], contenus: &[u8]) -> Vec<u8> {
    let mut o = b"GMAD\x03".to_vec();
    o.extend([0; 8]);
    o.extend(7u64.to_le_bytes());
    o.extend(b"\0titre\0{}\0auteur\0");
    o.extend(1i32.to_le_bytes());
    for (n, (chemin, taille, crc)) in entrees.iter().enumerate() {
        o.extend((n as u32 + 1).to_le_bytes());
        o.extend(*chemin);
        o.push(0);
        o.extend(taille.to_le_bytes());
        o.extend(crc.to_le_bytes());
    }
    o.extend([0; 4]);
    o.extend(contenus);
    o.extend([1, 2, 3, 4]);
    o
}

fn ouvrir_brut(bac: &Bac, octets: &[u8]) -> Resultat<Gma> {
    let chemin = bac.chemin("brut.gma");
    fs::write(&chemin, octets).unwrap();
    Gma::ouvrir(&chemin)
}

#[test]
fn format_exact() {
    let bac = Bac::nouveau();
    let entrees = pack(&bac.chemin("p"), &[("lua/a.lua", b"abc".to_vec())]);
    let ecrit = ecrire(&bac.chemin("x.gma"), &en_tete(), &entrees, Suivi::muet()).unwrap();
    let mut attendu = b"GMAD\x03".to_vec();
    attendu.extend([0; 8]);
    attendu.extend(1_798_300_000u64.to_le_bytes());
    attendu.push(0);
    attendu.extend(b"Sons\0");
    attendu.extend(b"{\"description\":\"\",\"type\":\"ServerContent\",\"tags\":[]}\0");
    attendu.extend(b"Omar\0\x01\0\0\0");
    attendu.extend(b"\x01\0\0\0lua/a.lua\0\x03\0\0\0\0\0\0\0");
    attendu.extend(crc32fast::hash(b"abc").to_le_bytes());
    attendu.extend(b"\0\0\0\0abc");
    attendu.extend(crc32fast::hash(&attendu).to_le_bytes());
    let lu = fs::read(&ecrit.chemin).unwrap();
    assert_eq!(lu, attendu);
    assert_eq!(ecrit.taille, lu.len() as u64);
}

#[test]
fn aller_retour_avec_gros_et_petits_fichiers() {
    let bac = Bac::nouveau();
    let mut hasard = Hasard::nouveau(1);
    let mut contenus = vec![
        ("sound/gros.wav", hasard.octets(3 * TAILLE_LOT + 17)),
        ("lua/vide.lua", vec![]),
        ("materials/pile.vtf", hasard.octets(TAILLE_LOT)),
        ("materials/deux.vtf", hasard.octets(2 * TAILLE_LOT)),
        ("lua/fin.lua", vec![]),
    ];
    let noms: Vec<String> = (0..700).map(|i| format!("lua/{i}.lua")).collect();
    for nom in &noms {
        let longueur = hasard.sous(20_000) as usize;
        contenus.push((nom, hasard.octets(longueur)));
    }
    let entrees = pack(&bac.chemin("p"), &contenus);
    let ecrit = ecrire(&bac.chemin("x.gma"), &en_tete(), &entrees, Suivi::muet()).unwrap();
    let gma = Gma::ouvrir(&ecrit.chemin).unwrap();
    assert_eq!(gma.fichiers(), ecrit.fichiers);
    assert_eq!((gma.titre.as_str(), gma.auteur.as_str()), ("Sons", "Omar"));
    assert_eq!(gma.taille, ecrit.taille);
    assert!(gma.crc_final_juste().unwrap());
    assert!(gma.verifier(Suivi::muet()).unwrap().is_empty());
    for (chemin, octets) in &contenus {
        assert_eq!(
            gma.lire(chemin, u64::MAX).unwrap().as_ref(),
            Some(octets),
            "{chemin}"
        );
    }
    let vers = bac.chemin("extrait");
    assert_eq!(
        gma.extraire("sound/gros.wav", &vers).unwrap(),
        entrees[0].fichier.contenu()
    );
    assert_eq!(fs::read(&vers).unwrap(), contenus[0].1);
    assert_eq!(gma.lire("sound/gros.wav", 10).unwrap(), None);
    assert_eq!(
        gma.lire_debut("sound/gros.wav", 10).unwrap(),
        contenus[0].1[..10]
    );
    assert!(gma.lire("lua/absent.lua", 10).is_err());
    let gros = &contenus[0].1;
    for (debut, octets) in [
        (0, 9),
        (70_000, 500),
        (gros.len() - 3, 50),
        (gros.len() + 9, 5),
    ] {
        let fin = gros.len().min(debut + octets);
        let attendu = gros.get(debut..fin).unwrap_or_default();
        let lu = gma.lire_morceau("sound/gros.wav", debut as u64, octets as u64);
        assert_eq!(lu.unwrap(), attendu, "{debut}");
    }
}

#[test]
fn meme_octets_que_le_disque() {
    let bac = Bac::nouveau();
    let bloc = disque::BLOC;
    for taille in [0, 1, bloc - 1, bloc, bloc + 1, 3 * bloc + 7] {
        let octets = vec![b'a'; taille];
        let contenus = [("lua/a.lua", octets.clone()), ("lua/b.lua", vec![b'a'; 9])];
        let entrees = pack(&bac.chemin("p"), &contenus);
        let ecrit = ecrire(&bac.chemin("x.gma"), &en_tete(), &entrees, Suivi::muet()).unwrap();
        let gma = Gma::ouvrir(&ecrit.chemin).unwrap();
        let pareil = |octets: &[u8]| {
            poser(&bac.chemin("p"), "autre", octets);
            gma.est_identique("lua/a.lua", &bac.chemin("p/autre"))
                .unwrap()
        };
        assert!(pareil(&octets), "{taille}");
        assert!(!pareil(&vec![b'a'; taille + 1]), "{taille}");
        if taille > 0 {
            assert!(!pareil(&octets[1..]), "{taille}");
            for ou in [0, taille / 2, taille - 1] {
                let mut autre = octets.clone();
                autre[ou] = b'b';
                assert!(!pareil(&autre), "{taille}, {ou}");
            }
        }
    }
    let absent = bac.chemin("p/absent");
    let gma = Gma::ouvrir(&bac.chemin("x.gma")).unwrap();
    assert!(gma.est_identique("lua/a.lua", &absent).is_err());
    assert!(gma
        .est_identique("lua/absent.lua", &bac.chemin("p/autre"))
        .is_err());
}

#[test]
fn deux_sources() {
    let bac = Bac::nouveau();
    let ancien = pack(
        &bac.chemin("ancien"),
        &[
            ("lua/a.lua", b"vieux a".to_vec()),
            ("sound/b.wav", vec![7; TAILLE_LOT + 5]),
        ],
    );
    let premier = ecrire(&bac.chemin("1.gma"), &en_tete(), &ancien, Suivi::muet()).unwrap();
    let premier = Gma::ouvrir(&premier.chemin).unwrap();
    let mut entrees = pack(&bac.chemin("p"), &[("lua/c.lua", b"neuf".to_vec())]);
    for chemin in ["sound/b.wav", "lua/a.lua"] {
        entrees.push(Entree {
            fichier: premier.trouver(chemin).unwrap().clone(),
            source: premier.source(chemin).unwrap(),
        });
    }
    let second = ecrire(&bac.chemin("2.gma"), &en_tete(), &entrees, Suivi::muet()).unwrap();
    let second = Gma::ouvrir(&second.chemin).unwrap();
    let ordre: Vec<_> = second
        .fichiers()
        .iter()
        .map(|f| f.chemin.as_str())
        .collect();
    assert_eq!(ordre, ["lua/c.lua", "sound/b.wav", "lua/a.lua"]);
    assert_eq!(second.lire("lua/a.lua", 99).unwrap().unwrap(), b"vieux a");
    assert!(second.verifier(Suivi::muet()).unwrap().is_empty());
    assert!(second.crc_final_juste().unwrap());

    let mut octets = fs::read(&premier.chemin).unwrap();
    let fin = octets.len() - 10;
    octets[fin] ^= 1;
    fs::write(&premier.chemin, octets).unwrap();
    let e = ecrire(&bac.chemin("3.gma"), &en_tete(), &entrees, Suivi::muet()).unwrap_err();
    assert!(e.est("telechargement_abime"));
    assert_eq!(e.chemin.as_deref(), Some("sound/b.wav"));
}

#[test]
fn source_modifiee_ou_absente() {
    let bac = Bac::nouveau();
    let p = bac.chemin("p");
    let contenus = [
        ("lua/a.lua", b"abc".to_vec()),
        ("lua/b.lua", b"def".to_vec()),
    ];
    let entrees = pack(&p, &contenus);
    let cible = bac.chemin("x.gma");
    fs::write(&cible, b"ancien").unwrap();
    for autre in [&b"abd"[..], b"ab", b"abcd"] {
        fs::write(p.join("lua/a.lua"), autre).unwrap();
        let e = ecrire(&cible, &en_tete(), &entrees, Suivi::muet()).unwrap_err();
        assert!(e.est("dossier_change"), "{e}");
        assert_eq!(e.chemin.as_deref(), Some("lua/a.lua"));
    }
    fs::remove_file(p.join("lua/a.lua")).unwrap();
    let e = ecrire(&cible, &en_tete(), &entrees, Suivi::muet()).unwrap_err();
    assert!(e.est("dossier_change"));
    assert_eq!(fs::read(&cible).unwrap(), b"ancien");
    assert!(!bac.chemin("x.gma.partiel").exists());
}

#[test]
fn modifie_pendant_l_ecriture() {
    let bac = Bac::nouveau();
    let p = bac.chemin("p");
    let noms: Vec<String> = (0..60).map(|i| format!("sound/{i:02}.wav")).collect();
    let contenus: Vec<_> = noms
        .iter()
        .map(|n| (n.as_str(), vec![1; TAILLE_LOT]))
        .collect();
    let entrees = pack(&p, &contenus);
    let dernier = p.join("sound/59.wav");
    let jamais = AtomicBool::new(false);
    let modifier = |fait: u64, _: u64| {
        if fait == TAILLE_LOT as u64 {
            fs::write(&dernier, vec![2; TAILLE_LOT]).unwrap();
        }
    };
    let suivi = Suivi::nouveau(&modifier, &jamais);
    let e = ecrire(&bac.chemin("x.gma"), &en_tete(), &entrees, suivi).unwrap_err();
    assert!(e.est("dossier_change"));
    assert_eq!(e.chemin.as_deref(), Some("sound/59.wav"));
    assert!(!bac.chemin("x.gma").exists());
}

#[test]
fn progression_et_annulation() {
    let bac = Bac::nouveau();
    let contenus = [
        ("a/1.lua", vec![1; TAILLE_LOT]),
        ("a/2.lua", vec![1; TAILLE_LOT]),
    ];
    let entrees = pack(&bac.chemin("p"), &contenus);
    let vus = std::sync::Mutex::new(vec![]);
    let annule = AtomicBool::new(false);
    let noter = |fait, total| vus.lock().unwrap().push((fait, total));
    ecrire(
        &bac.chemin("x.gma"),
        &en_tete(),
        &entrees,
        Suivi::nouveau(&noter, &annule),
    )
    .unwrap();
    let lot = TAILLE_LOT as u64;
    assert_eq!(
        *vus.lock().unwrap(),
        [(0, 2 * lot), (lot, 2 * lot), (2 * lot, 2 * lot)]
    );

    let arreter = |fait, _| annule.store(fait > 0, Ordering::Relaxed);
    let suivi = Suivi::nouveau(&arreter, &annule);
    let e = ecrire(&bac.chemin("y.gma"), &en_tete(), &entrees, suivi).unwrap_err();
    assert!(e.est("annule"));
    assert!(!bac.chemin("y.gma").exists() && !bac.chemin("y.gma.partiel").exists());
}

#[test]
fn entrees_refusees_a_l_ecriture() {
    let bac = Bac::nouveau();
    let source = Source::Disque(bac.chemin("rien"));
    for chemins in [
        &["Lua/A.lua"][..],
        &["../a.lua"],
        &["lua/a.lua", "lua/a.lua"],
    ] {
        let entrees: Vec<_> = chemins
            .iter()
            .map(|c| Entree {
                fichier: fichier(c, b""),
                source: source.clone(),
            })
            .collect();
        assert!(ecrire(&bac.chemin("x.gma"), &en_tete(), &entrees, Suivi::muet()).is_err());
    }
    let e = ecrire(&bac.chemin("x.gma"), &en_tete(), &[], Suivi::muet()).unwrap_err();
    assert!(e.est("dossier_vide"));
}

#[test]
fn crc_final_faux_accepte() {
    let bac = Bac::nouveau();
    let crc = crc32fast::hash(b"abc");
    let gma = ouvrir_brut(&bac, &brut(&[(b"Lua\\A.lua", 3, crc)], b"abc")).unwrap();
    assert_eq!(gma.fichiers(), [fichier("lua/a.lua", b"abc")]);
    assert!(!gma.crc_final_juste().unwrap());
    assert_eq!(gma.lire("lua/a.lua", 10).unwrap().unwrap(), b"abc");
    let mut octets = brut(&[(b"lua/a.lua", 3, crc)], b"abc");
    octets.truncate(octets.len() - 4);
    assert!(!ouvrir_brut(&bac, &octets)
        .unwrap()
        .crc_final_juste()
        .unwrap());
}

#[test]
fn crc_de_fichier_faux_signale() {
    let bac = Bac::nouveau();
    let bon = crc32fast::hash(b"def");
    let octets = brut(&[(b"lua/a.lua", 3, 1), (b"lua/b.lua", 3, bon)], b"abcdef");
    let gma = ouvrir_brut(&bac, &octets).unwrap();
    assert_eq!(gma.verifier(Suivi::muet()).unwrap(), ["lua/a.lua"]);
    assert!(gma
        .lire("lua/a.lua", 10)
        .unwrap_err()
        .est("telechargement_abime"));
    let vers = bac.chemin("extrait");
    assert!(gma.extraire("lua/a.lua", &vers).is_err());
    assert!(!vers.exists());
    gma.extraire("lua/b.lua", &vers).unwrap();
}

#[test]
fn gma_hostiles() {
    let bac = Bac::nouveau();
    for chemin in [
        &b"../a.lua"[..],
        b"lua/../../a.lua",
        b"/etc/passwd",
        b"C:/windows/a.lua",
        b"c:\\windows\\a.lua",
        b"\\\\serveur\\a.lua",
        b"lua/con.lua",
        b"lua/a.lua:cache",
        b"lua/a.lua.",
        b"",
    ] {
        let e = ouvrir_brut(&bac, &brut(&[(chemin, 1, 0)], b"x")).unwrap_err();
        assert!(e.est("chemin_dangereux"), "{chemin:?}");
    }
    for doubles in [
        [&b"lua/a.lua"[..], b"LUA/A.lua"],
        [b"lua/a.lua", b"lua/a.lua/b.lua"],
    ] {
        let octets = brut(&[(doubles[0], 0, 0), (doubles[1], 0, 0)], b"");
        assert!(ouvrir_brut(&bac, &octets)
            .unwrap_err()
            .est("chemin_dangereux"));
    }
    for tailles in [
        [-1, 0],
        [i64::MIN, 0],
        [i64::MAX, i64::MAX],
        [5, 0],
        [1 << 40, 1],
    ] {
        let entrees = [
            (&b"lua/a.lua"[..], tailles[0], 0),
            (b"lua/b.lua", tailles[1], 0),
        ];
        assert!(
            ouvrir_brut(&bac, &brut(&entrees, b"")).is_err(),
            "{tailles:?}"
        );
    }
}

#[test]
fn gma_tronque_ou_abime_sans_panique() {
    let bac = Bac::nouveau();
    let crc = crc32fast::hash(b"abc");
    let bon = brut(&[(b"lua/a.lua", 3, crc), (b"lua/b.lua", 0, 0)], b"abc");
    for coupe in 0..bon.len() - 4 {
        let e = ouvrir_brut(&bac, &bon[..coupe]).unwrap_err();
        assert!(e.est("telechargement_abime"), "{coupe}");
    }
    let mut hasard = Hasard::nouveau(3);
    for _ in 0..2_000 {
        let mut octets = bon.clone();
        for _ in 0..=hasard.sous(4) {
            let rang = hasard.sous(octets.len() as u64) as usize;
            octets[rang] = hasard.suivant() as u8;
        }
        if let Ok(gma) = ouvrir_brut(&bac, &octets) {
            let _ = gma.verifier(Suivi::muet());
        }
    }
    assert!(Gma::ouvrir(&bac.chemin("absent.gma")).is_err());
    assert!(ouvrir_brut(&bac, b"PK\x03\x04").is_err());
}
