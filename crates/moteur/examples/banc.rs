use coeur::etat::Base;
use coeur::parcours::{inventorier, Cache};
use coeur::types::{AvancementDossiers, Content, ImageRecue, LienPropose, OrigineLien, Tache};
use coeur::Suivi;
use moteur::{Avance, CoffreEnMemoire, Galerie, Moteur, Options, Poste, Sortie};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::separe::ReglagesSepares;
use steam::simule::{AtelierSimule, PublicationSimulee, Reglages};
use steam::{AtelierSepare, Delais, EtatSteam, Politique};

const MOI: u64 = steam::demo::LINA;

struct Muette;

impl Sortie for Muette {
    fn avancement_dossiers(&self, _: &AvancementDossiers) {}
    fn steam(&self, _: &EtatSteam) {}
    fn content(&self, _: &Content) {}
    fn image(&self, _: &ImageRecue) {}
    fn tache(&self, _: &Tache) {}
    fn taches(&self, _: &[Tache]) {}
    fn avance(&self, _: Avance) {}
    fn lot_fini(&self, _: &str) {}
    fn repos(&self, _: bool) {}
}

fn main() -> Result<(), Box<dyn Error>> {
    steam::servir();
    let mut arguments = std::env::args().skip(1);
    let racine = arguments
        .next()
        .map_or_else(|| std::env::temp_dir().join("moteur-banc"), PathBuf::from);
    let nombre: usize = arguments
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(4_200);
    if !racine.join("pret").exists() {
        println!("Création de 24 dossiers de {nombre} fichiers");
        preparer(&racine, nombre)?;
    }
    for tour in ["à froid", "à chaud"] {
        println!("{tour}");
        if tour == "à froid" {
            vider_le_cache();
        }
        let debut = Instant::now();
        let m = ouvrir(&racine)?;
        m.demarrage();
        println!("  ouverture : {} ms", debut.elapsed().as_millis());
        let debut = Instant::now();
        let contents = m.lister_contents();
        println!("  liste : {} ms", debut.elapsed().as_millis());
        for essai in ["vérification", "vérification, une seconde fois"] {
            let debut = Instant::now();
            m.verifier(None)?;
            println!("  {essai} : {} ms", debut.elapsed().as_millis());
        }
        let id = contents.first().map(|c| c.id.clone()).unwrap_or_default();
        let debut = Instant::now();
        m.changements(&id)?;
        m.controler(&id, None)?;
        println!("  page d'un addon : {} ms", debut.elapsed().as_millis());
        let debut = Instant::now();
        m.proposer_liens(&[racine.join("addons").display().to_string()], None)?;
        println!("  page des liens : {} ms", debut.elapsed().as_millis());
        m.fermer();
    }
    vignettes(&racine)
}

fn vignettes(racine: &Path) -> Result<(), Box<dyn Error>> {
    let m = ouvrir(racine)?;
    m.demarrage();
    println!("vignettes");
    m.verifier(None)?;
    let debut = Instant::now();
    let contents = loop {
        let contents = m.lister_contents();
        let choisies: usize = contents.iter().map(|c| c.vignettes.len()).sum();
        if choisies == contents.len() * 4 || debut.elapsed() > Duration::from_secs(20) {
            let duree = debut.elapsed().as_millis();
            println!(
                "  {choisies} choisies pour {} addons : {duree} ms",
                contents.len()
            );
            break contents;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let mut pages: Vec<(String, Vec<String>)> = Vec::new();
    let id = contents[7].id.clone();
    let numero: u32 = id[2..].parse()?;
    let page = (0..40).map(|n| {
        let objet = n * 7;
        let famille = objet % 12;
        format!("materials/models/banc{numero}/{famille:02}/{objet:04}/objet_d.vtf")
    });
    pages.push((id, page.collect()));
    pages.extend(contents.iter().map(|c| (c.id.clone(), c.vignettes.clone())));
    let demander = |pages: &[(String, Vec<String>)]| -> Result<usize, Box<dyn Error>> {
        let mut lues = 0;
        for (id, chemins) in pages {
            let images = m.vignettes(id, coeur::types::Cote::Dossier, chemins.clone())?;
            lues += images.iter().flatten().count();
        }
        Ok(lues)
    };
    for (quoi, pages) in [
        ("40 fichiers", &pages[..1]),
        ("24 lignes de 4", &pages[1..]),
    ] {
        for (tour, effacer, froid) in [
            ("jamais lues, disque froid", true, true),
            ("jamais lues, disque chaud", true, false),
            ("déjà gardées, disque froid", false, true),
            ("déjà gardées, disque chaud", false, false),
        ] {
            if effacer {
                let _ = fs::remove_dir_all(m.dossier_des_vignettes());
            }
            if froid {
                vider_le_cache();
            }
            let debut = Instant::now();
            let lues = demander(pages)?;
            println!(
                "  {quoi}, {tour} : {} ms ({lues})",
                debut.elapsed().as_millis()
            );
        }
    }
    m.fermer();
    Ok(())
}

fn vider_le_cache() {
    if fs::write("/proc/sys/vm/drop_caches", "3").is_err() {
        println!("  (le cache du disque n'a pas pu être vidé)");
    }
}

fn ouvrir(racine: &Path) -> Result<Arc<Moteur>, Box<dyn Error>> {
    let donnees = racine.join("donnees");
    let reglages = ReglagesSepares::nouveaux(donnees.join("steam"));
    let options = Options {
        nom: "Banc".into(),
        langue_systeme: coeur::Langue::SECOURS,
        galerie: Galerie::Dossier(racine.join("images")),
        adresse: |fichier| fichier.display().to_string(),
        atelier: AtelierSepare::demonstration(&racine.join("w"), reglages, Reglages::default())?,
        sauvegardes: donnees.join("sauvegardes"),
        lecture: false,
        donnees,
        politique: Politique::default(),
        coffre: Box::new(CoffreEnMemoire::default()),
        poste: Poste::Discord,
        ancien_outil: None,
        version: String::new(),
        pause: Duration::from_secs(2),
        attente_visible: Duration::from_secs(5),
    };
    Ok(Moteur::ouvrir(options, Arc::new(Muette))?)
}

fn preparer(racine: &Path, nombre: usize) -> Result<(), Box<dyn Error>> {
    let w = AtelierSimule::ouvrir(
        &racine.join("w"),
        MOI,
        Reglages::default(),
        Delais::courts(),
    )?;
    w.nommer(MOI, "Lina")?;
    let mut liens = Vec::new();
    for numero in 1..=24u32 {
        let dossier = racine.join(format!("addons/banc {numero}"));
        for n in 0..nombre {
            let (objet, rang) = (n / 10, n % 10);
            let famille = objet % 12;
            let (racine, fin) = match rang {
                0 => ("models", ".mdl"),
                1 => ("models", ".vvd"),
                2 => ("models", ".dx90.vtx"),
                3 => ("models", ".phy"),
                4 => ("materials/models", ".vmt"),
                5 => ("materials/models", "_b.vmt"),
                6 => ("materials/models", "_d.vtf"),
                7 => ("materials/models", "_n.vtf"),
                8 => ("materials/models", "_b.vtf"),
                _ => ("materials/models", "_s.vtf"),
            };
            let chemin = format!("{racine}/banc{numero}/{famille:02}/{objet:04}/objet{fin}");
            let chemin = dossier.join(chemin);
            if let Some(parent) = chemin.parent() {
                fs::create_dir_all(parent)?;
            }
            let cote = if objet % 10 == 0 { 512 } else { 128 };
            let octets = match fin.ends_with(".vtf") {
                true => texture(cote, numero * 100_000 + n as u32),
                false => format!("{numero} {n} {}", "x".repeat(400)).into_bytes(),
            };
            fs::write(chemin, octets)?;
        }
        let id = 9_000 + u64::from(numero);
        w.ajouter_item(id, &format!("Banc {numero}"), MOI, &[])?;
        let maj_le = w.publier_comme(&PublicationSimulee {
            par: MOI,
            id,
            gma: b"GMAD".to_vec(),
            note: String::new(),
            metadonnees: String::new(),
        })?;
        let inventaire = inventorier(&dossier, &mut Cache::en_memoire(), Suivi::muet())?;
        let base = racine.join(format!("donnees/contents/{id}/base.json"));
        Base::nouvelle(1, maj_le, inventaire.fichiers()?).enregistrer(&base)?;
        liens.push(LienPropose {
            dossier: Some(dossier.display().to_string()),
            taille: None,
            nom: String::new(),
            id: Some(id.to_string()),
            titre_workshop: None,
            origine: OrigineLien::Aucune,
            vide: false,
            ignore: false,
            maj_le: None,
            fichiers: None,
            a_telecharger: None,
            image: None,
            types: Vec::new(),
        });
    }
    let m = ouvrir(racine)?;
    m.enregistrer_liens(liens)?;
    m.fermer();
    std::thread::sleep(Duration::from_secs(4));
    fs::write(racine.join("pret"), "")?;
    Ok(())
}

fn texture(cote: u32, graine: u32) -> Vec<u8> {
    let teinte = |n: u32| (graine.wrapping_mul(2_654_435_761).wrapping_add(n * 40_503) >> 9) as u16;
    let niveaux = cote.ilog2() + 1;
    let mut f = b"VTF\0".to_vec();
    for n in [7, 2, 80] {
        f.extend(u32::to_le_bytes(n));
    }
    f.extend((cote as u16).to_le_bytes());
    f.extend((cote as u16).to_le_bytes());
    f.resize(24, 0);
    f.extend(1u16.to_le_bytes());
    f.resize(52, 0);
    f.extend(13u32.to_le_bytes());
    f.push(niveaux as u8);
    f.extend(u32::MAX.to_le_bytes());
    f.resize(80, 0);
    for niveau in (0..niveaux).rev() {
        let blocs = (cote >> niveau).div_ceil(4).max(1);
        for bloc in 0..blocs * blocs {
            let clair = (bloc % blocs * 8 / blocs + bloc / blocs * 8 / blocs) % 2;
            f.extend(teinte(clair).to_le_bytes());
            f.extend(teinte(clair + 2).to_le_bytes());
            f.extend([0x1b, 0xe4, 0x1b, 0xe4]);
        }
    }
    f
}
