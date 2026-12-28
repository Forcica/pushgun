use coeur::comparer::{comparer, Options, Reponse};
use coeur::envoi::{composer, Selection};
use coeur::etat::Cochage;
use coeur::gma::{self, EnTete, Gma};
use coeur::parcours::{inventorier, Cache};
use coeur::recuperer::{recuperer, Recuperation};
use coeur::sauvegardes::Sauvegardes;
use coeur::{Resultat, Suivi};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() {
    if let Err(e) = lancer() {
        eprintln!("{e} {}", e.chemin.as_deref().unwrap_or_default());
        std::process::exit(1);
    }
}

fn lancer() -> Resultat<()> {
    let (options, valeurs): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let froid = options.iter().any(|o| o == "--froid");
    let nombre = |rang: usize, defaut: u64| {
        valeurs
            .get(rang)
            .and_then(|v| v.parse().ok())
            .unwrap_or(defaut)
    };
    let racine = valeurs
        .first()
        .map_or_else(|| std::env::temp_dir().join("coeur-banc"), PathBuf::from);
    let (fichiers, octets) = (nombre(1, 15_000).max(1), nombre(2, 2_000) * 1_000_000);
    let pack = racine.join("pack");
    if !pack.exists() {
        println!("Création de {fichiers} fichiers");
        remplir(&pack, fichiers, octets);
        std::thread::sleep(std::time::Duration::from_secs(4));
    }

    let fichier_cache = racine.join("cache.json");
    let _ = fs::remove_file(&fichier_cache);
    let mut cache = Cache::ouvrir(&fichier_cache, &pack);
    let muet = Suivi::muet();
    mesurer("premier inventaire", froid, || {
        inventorier(&pack, &mut cache, muet)
    })?;
    mesurer("enregistrement du cache", false, || cache.enregistrer())?;
    let inventaire = mesurer("inventaire sans changement", froid, || {
        inventorier(&pack, &mut Cache::ouvrir(&fichier_cache, &pack), muet)
    })?;
    println!(
        "  {} fichiers, {} relus",
        inventaire.suivis.len(),
        inventaire.relus
    );

    let cochage = Cochage::default();
    let selection = Selection {
        chemins: None,
        cochage: &cochage,
        exclure: &[],
    };
    let composition = mesurer("composition", false, || {
        composer(&[], &inventaire, selection, Options::default())
    })?;
    let entrees = composition.entrees(&inventaire, None)?;
    let vers = racine.join("pack.gma");
    let ecrit = mesurer("écriture du GMA", froid, || {
        gma::ecrire(&vers, &EnTete::default(), &entrees, muet)
    })?;
    println!("  {} Mo", ecrit.taille / 1_000_000);
    let gma = mesurer("lecture de l'index", froid, || Gma::ouvrir(&vers))?;
    let abimes = mesurer("vérification des crc", froid, || gma.verifier(muet))?;
    println!(
        "  {} abîmé, crc final juste : {}",
        abimes.len(),
        gma.crc_final_juste()?
    );

    let neuf = racine.join("neuf");
    let _ = fs::remove_dir_all(&neuf);
    let _ = fs::create_dir_all(&neuf);
    let vide = inventorier(&neuf, &mut Cache::en_memoire(), muet)?;
    let muettes = Options::default();
    let mut ancienne = gma.fichiers().to_vec();
    ancienne.truncate(ancienne.len() - ancienne.len() / 20);
    for fichier in ancienne.iter_mut().step_by(20) {
        fichier.crc ^= 1;
    }
    let croisee = mesurer("comparaison", false, || {
        (1..20).for_each(|_| {
            drop(comparer(
                Some(&ancienne),
                &inventaire,
                Some(gma.fichiers()),
                muettes,
            ))
        });
        comparer(Some(&ancienne), &inventaire, Some(&ancienne), muettes)
    })?;
    let cochage = Cochage::default();
    mesurer("listes de changements", false, || {
        (0..20).for_each(|_| {
            drop(croisee.changements("1", &cochage, coeur::Langue::nommee("fr").unwrap()))
        })
    });
    println!(
        "  {} changements",
        croisee.changements_du_dossier(&cochage).len()
    );
    let comparaison = comparer(None, &vide, Some(gma.fichiers()), Options::default())?;
    mesurer("récupération dans un dossier vide", froid, || {
        recuperer(
            Recuperation {
                id: "1",
                nom: "Banc",
                inventaire: &vide,
                comparaison: &comparaison,
                reponse: Reponse::Choix(&[]),
                gma: &gma,
                version: 1,
                maj_le: 1,
                marque: None,
                version_avant: None,
                sauvegardes: &Sauvegardes::dans(&racine.join("sauvegardes")),
                fichier_base: &racine.join("base.json"),
            },
            muet,
        )
    })?;
    if let Some(memoire) = memoire_maximale() {
        println!("mémoire maximale : {memoire}");
    }
    Ok(())
}

fn mesurer<T>(nom: &str, froid: bool, travail: impl FnOnce() -> T) -> T {
    if froid {
        let _ = std::process::Command::new("sync").status();
        let _ = fs::write("/proc/sys/vm/drop_caches", "3");
    }
    let (debut, avant) = (Instant::now(), processeur());
    let resultat = travail();
    let (duree, occupe) = (debut.elapsed().as_secs_f64(), processeur() - avant);
    println!("{nom} : {duree:.3} s, processeur {occupe:.2} s");
    resultat
}

fn remplir(pack: &Path, fichiers: u64, octets: u64) {
    let petit = octets / fichiers / 5;
    let gros = (octets - petit * fichiers * 9 / 10) / (fichiers / 10).max(1);
    let mut etat = 0x9e37_79b9_7f4a_7c15u64;
    let mut contenu = Vec::new();
    for n in 0..fichiers {
        let taille = if n % 10 == 0 { gros } else { petit } as usize;
        contenu.clear();
        while contenu.len() < taille {
            etat ^= etat << 13;
            etat ^= etat >> 7;
            etat ^= etat << 17;
            contenu.extend(etat.to_le_bytes());
        }
        contenu.truncate(taille);
        let dossier = pack.join(format!("materials/banc/{}", n / 50));
        fs::create_dir_all(&dossier).expect("dossier du banc");
        fs::write(dossier.join(format!("{n}.vtf")), &contenu).expect("fichier du banc");
    }
}

fn processeur() -> f64 {
    let etat = fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let champs = etat.rsplit_once(") ").map_or("", |(_, suite)| suite);
    let coups = champs.split(' ').skip(11).take(2);
    coups.filter_map(|c| c.parse::<f64>().ok()).sum::<f64>() / 100.0
}

fn memoire_maximale() -> Option<String> {
    let etat = fs::read_to_string("/proc/self/status").ok()?;
    let ligne = etat.lines().find_map(|l| l.strip_prefix("VmHWM:"))?;
    Some(ligne.trim().to_owned())
}
