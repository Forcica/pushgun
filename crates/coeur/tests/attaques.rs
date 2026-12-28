use coeur::comparer::{comparer, Options, Reponse};
use coeur::envoi::{composer, Selection};
use coeur::etat::{Base, Cochage};
use coeur::gma::{self, EnTete, Entree, Gma, Source};
use coeur::parcours::{inventorier, Cache};
use coeur::recuperer::{recuperer, reprendre, Recuperation, Reprise};
use coeur::sauvegardes::Sauvegardes;
use coeur::types::Fichier;
use coeur::{Resultat, Suivi};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

struct Bac(PathBuf);
impl Bac {
    fn nouveau(nom: &str) -> Self {
        let chemin =
            std::env::temp_dir().join(format!("coeur-attaques-{}-{nom}", std::process::id()));
        let _ = fs::remove_dir_all(&chemin);
        fs::create_dir_all(&chemin).unwrap();
        Bac(chemin)
    }
}
impl Drop for Bac {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Hasard(u64);
impl Hasard {
    fn sous(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 16) % n
    }
}

fn poser(chemin: &Path, octets: &[u8]) {
    fs::create_dir_all(chemin.parent().unwrap()).unwrap();
    fs::write(chemin, octets).unwrap();
}

fn publier(racine: &Path, nom: &str, contenu: &BTreeMap<String, Vec<u8>>) -> Gma {
    let source = racine.join(format!("source-{nom}"));
    let entrees: Vec<Entree> = contenu
        .iter()
        .enumerate()
        .map(|(rang, (chemin, octets))| {
            let lieu = source.join(format!("{}/{rang}", rang % 100));
            poser(&lieu, octets);
            Entree {
                fichier: Fichier {
                    chemin: chemin.clone(),
                    taille: octets.len() as u64,
                    crc: crc32fast::hash(octets),
                },
                source: Source::Disque(lieu),
            }
        })
        .collect();
    let vers = racine.join(format!("{nom}.gma"));
    gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
    Gma::ouvrir(&vers).unwrap()
}

fn tout_prendre(racine: &Path, gma: &Gma, base: Option<&[Fichier]>) -> Resultat<()> {
    let pack = racine.join("pack");
    let inventaire = inventorier(&pack, &mut Cache::en_memoire(), Suivi::muet())?;
    let comparaison = comparer(base, &inventaire, Some(gma.fichiers()), Options::default())?;
    recuperer(
        Recuperation {
            id: "1",
            nom: "Essai",
            inventaire: &inventaire,
            comparaison: &comparaison,
            reponse: Reponse::PrendreEnLigne,
            gma,
            version: 2,
            maj_le: 2,
            marque: None,
            version_avant: None,
            sauvegardes: &Sauvegardes::dans(&racine.join("sauvegardes")),
            fichier_base: &racine.join("base.json"),
        },
        Suivi::muet(),
    )
    .map(drop)
}

fn sort_du_dossier(chemin: &str) -> bool {
    chemin.starts_with(['/', '\\'])
        || chemin.contains([':', '\0'])
        || chemin
            .split(['/', '\\'])
            .any(|n| n.is_empty() || n == "." || n == ".." || n.ends_with(['.', ' ']))
}

#[test]
fn archives_abimees_au_hasard() {
    let bac = Bac::nouveau("abimees");
    let travail = bac.0.join("travail");
    fs::create_dir_all(&travail).unwrap();
    let contenu: BTreeMap<String, Vec<u8>> = [
        ("lua/a.lua", &b"print(1)"[..]),
        ("lua/vide.lua", b""),
        ("materials/x/y.vmt", b"\"VMT\" {}"),
        ("models/p/t.mdl", b"IDST............"),
        ("sound/s.wav", b"RIFF"),
    ]
    .into_iter()
    .map(|(c, o)| (c.to_owned(), o.to_vec()))
    .collect();
    let bon = fs::read(&publier(&travail, "bon", &contenu).chemin).unwrap();
    let mut hasard = Hasard(42);
    let (mut ouvertes, mut refusees, mut ecrites) = (0, 0, 0);
    let index = bon.windows(4).position(|f| f == b"lua/").unwrap();
    for tour in 0..30_000 {
        let mut octets = bon.clone();
        for _ in 0..1 + hasard.sous(3) {
            let rang = if hasard.sous(4) == 0 {
                hasard.sous(octets.len() as u64) as usize
            } else {
                index.saturating_sub(8) + hasard.sous(180) as usize
            }
            .min(octets.len() - 1);
            match hasard.sous(6) {
                0 => octets.truncate(rang.max(1)),
                1 => {
                    octets[rang] = [0, 0xff, b'/', b'\\', b'.', b':', b' '][hasard.sous(7) as usize]
                }
                2 => octets.insert(rang, hasard.sous(256) as u8),
                3 => drop(octets.remove(rang)),
                4 => {
                    let morceau = [
                        &b"../"[..],
                        b"..\\",
                        b"c:/",
                        b"con",
                        b"\0\0\0\0",
                        b"\xff\xff\xff\xff\xff\xff\xff\x7f",
                    ][hasard.sous(6) as usize];
                    for (n, o) in morceau.iter().enumerate() {
                        if let Some(place) = octets.get_mut(rang + n) {
                            *place = *o;
                        }
                    }
                }
                _ => octets[rang] ^= 1 << hasard.sous(8),
            }
            if octets.is_empty() {
                octets.push(0);
            }
        }
        let chemin = travail.join("abime.gma");
        fs::write(&chemin, &octets).unwrap();
        let Ok(gma) = Gma::ouvrir(&chemin) else {
            refusees += 1;
            continue;
        };
        ouvertes += 1;
        for f in gma.fichiers() {
            assert!(!sort_du_dossier(&f.chemin), "tour {tour} : {:?}", f.chemin);
        }
        let _ = gma.verifier(Suivi::muet()).unwrap();
        if tour % 10 == 0 {
            let racine = travail.join("scene");
            let _ = fs::remove_dir_all(&racine);
            fs::create_dir_all(racine.join("pack")).unwrap();
            let pris = tout_prendre(&racine, &gma, None);
            if pris.is_ok() {
                ecrites += 1;
            } else {
                assert_eq!(
                    fs::read_dir(racine.join("pack")).unwrap().count(),
                    0,
                    "tour {tour}"
                );
            }
        }
    }
    let presents = fs::read_dir(&bac.0).unwrap().map(|e| e.unwrap().path());
    let presents: Vec<PathBuf> = presents.collect();
    assert_eq!(presents, [travail], "écrit dehors");
    println!("{ouvertes} ouvertes, {refusees} refusées, {ecrites} écrites");
    assert!(ouvertes > 500 && refusees > 500 && ecrites > 50);
}

#[test]
fn cent_mille_fichiers() {
    let bac = Bac::nouveau("cent-mille");
    let contenu: BTreeMap<String, Vec<u8>> = (0..100_000)
        .map(|n| {
            (
                format!("materials/{}/{n}.vmt", n % 300),
                format!("vmt {n}").into_bytes(),
            )
        })
        .collect();
    let gma = publier(&bac.0, "gros", &contenu);
    fs::create_dir_all(bac.0.join("pack")).unwrap();
    let debut = Instant::now();
    tout_prendre(&bac.0, &gma, None).unwrap();
    println!("récupérer : {:?}", debut.elapsed());
    let inventaire =
        inventorier(&bac.0.join("pack"), &mut Cache::en_memoire(), Suivi::muet()).unwrap();
    assert_eq!(inventaire.suivis.len(), 100_000);
    let base = Base::lire(&bac.0.join("base.json")).unwrap().unwrap();
    assert!(
        comparer(Some(&base.fichiers), &inventaire, None, Options::default())
            .unwrap()
            .ecarts
            .is_empty()
    );
}

#[test]
#[ignore = "écrit 4 Go"]
fn presque_quatre_go() {
    let bac = Bac::nouveau("quatre-go");
    let pack = bac.0.join("pack");
    let creux = |nom: &str, taille: u64| {
        let chemin = pack.join(nom);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::File::create(chemin).unwrap().set_len(taille).unwrap();
    };
    creux("maps/un.bsp", 2_500_000_000);
    creux("maps/deux.bsp", 1_499_999_990);
    creux("maps/trois.bsp", 10);
    let composer_tout = || {
        let inventaire = inventorier(&pack, &mut Cache::en_memoire(), Suivi::muet()).unwrap();
        let cochage = Cochage::default();
        let selection = Selection {
            chemins: None,
            cochage: &cochage,
            exclure: &[],
        };
        let composition = composer(&[], &inventaire, selection, Options::default()).unwrap();
        (composition, inventaire)
    };
    let (composition, inventaire) = composer_tout();
    composition.verifier_taille("Gros").unwrap();
    let entrees = composition.entrees(&inventaire, None).unwrap();
    let debut = Instant::now();
    let ecrit = gma::ecrire(
        &bac.0.join("gros.gma"),
        &EnTete::default(),
        &entrees,
        Suivi::muet(),
    )
    .unwrap();
    println!("{} octets en {:?}", ecrit.taille, debut.elapsed());
    assert!(ecrit.taille < 4 * 1024 * 1024 * 1024);
    let gma = Gma::ouvrir(&ecrit.chemin).unwrap();
    assert!(gma.verifier(Suivi::muet()).unwrap().is_empty() && gma.crc_final_juste().unwrap());
    creux("maps/trois.bsp", 11);
    let (composition, _) = composer_tout();
    let e = composition.verifier_taille("Gros").unwrap_err();
    assert!(e.est("trop_gros"), "{e}");
    println!("{e}");
}

#[test]
fn enregistrer_pendant_une_recuperation() {
    let mut perdus = Vec::new();
    let mut reussies = 0;
    let duree = std::env::var("ATTAQUE_SECONDES").map_or(20, |s| s.parse().unwrap());
    let nombre: u64 = std::env::var("ATTAQUE_FICHIERS").map_or(1, |s| s.parse().unwrap());
    let debut = Instant::now();
    let mut largeur = 5_000;
    let mut tour = 0u64;
    while debut.elapsed() < Duration::from_secs(duree) {
        tour += 1;
        let bac = Bac::nouveau("pendant");
        let pack = bac.0.join("pack");
        let noms: Vec<String> = (0..nombre).map(|n| format!("lua/{n}.lua")).collect();
        let v1 = noms
            .iter()
            .map(|n| (n.clone(), b"version 1".to_vec()))
            .collect();
        let v2 = noms
            .iter()
            .map(|n| (n.clone(), b"version 2 en ligne".to_vec()))
            .collect();
        let base = publier(&bac.0, "v1", &v1);
        let gma = publier(&bac.0, "v2", &v2);
        for nom in &noms {
            poser(&pack.join(nom), b"version 1");
        }
        let fini = AtomicBool::new(false);
        let attente = Duration::from_micros(Hasard(tour * 7919 + 1).sous(largeur));
        let (resultat, ecrits) = std::thread::scope(|s| {
            let ecrivain = s.spawn(|| {
                let mut ecrits: BTreeMap<String, Vec<u8>> = BTreeMap::new();
                let mut hasard = Hasard(tour * 104_729 + 1);
                std::thread::sleep(attente);
                let nom = &noms[hasard.sous(nombre) as usize];
                let octets = format!("mon travail {tour}").into_bytes();
                let a_cote = bac.0.join("a-cote");
                fs::write(&a_cote, &octets).unwrap();
                while fs::rename(&a_cote, pack.join(nom)).is_err() {
                    std::thread::yield_now();
                }
                ecrits.insert(nom.clone(), octets);
                while !fini.load(Ordering::Relaxed) {
                    std::thread::yield_now();
                }
                ecrits
            });
            let depart = Instant::now();
            let resultat = tout_prendre(&bac.0, &gma, Some(base.fichiers()));
            if resultat.is_ok() {
                largeur = depart.elapsed().as_micros() as u64 + 200;
            }
            fini.store(true, Ordering::Relaxed);
            (resultat, ecrivain.join().unwrap())
        });
        reussies += u32::from(resultat.is_ok());
        assert_eq!(
            reprendre(
                &pack,
                &Sauvegardes::dans(&bac.0.join("sauvegardes")),
                &bac.0.join("base.json")
            )
            .unwrap(),
            Reprise::Rien
        );
        for (nom, octets) in ecrits {
            let ici = fs::read(pack.join(&nom)).is_ok_and(|lu| lu == octets);
            let garde = contient(&bac.0.join("sauvegardes"), &octets);
            if !ici && !garde {
                perdus.push((tour, nom));
            }
        }
    }
    println!("{tour} récupérations, {reussies} réussies, perdus : {perdus:?}");
    assert!(
        perdus.is_empty(),
        "{} enregistrements perdus sur {tour}",
        perdus.len()
    );
}

fn contient(dossier: &Path, octets: &[u8]) -> bool {
    let Ok(entrees) = fs::read_dir(dossier) else {
        return false;
    };
    entrees.flatten().any(|e| {
        let chemin = e.path();
        if chemin.is_dir() {
            contient(&chemin, octets)
        } else {
            fs::read(chemin).is_ok_and(|lu| lu == octets)
        }
    })
}
