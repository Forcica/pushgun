use coeur::gma::{self, EnTete, Entree, Source};
use coeur::types::{AvancementDossiers, Content, Fichier, ImageRecue, Tache};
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
const DOSSIERS: usize = 29;
const SOUS_DOSSIERS: usize = 345;
const FICHIERS: usize = 10;
const PAGES: u64 = 90;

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
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [geste, racine] = arguments.as_slice() else {
        return Err("premier preparer|mesurer <dossier>".into());
    };
    let racine = PathBuf::from(racine);
    match geste.as_str() {
        "preparer" => preparer(&racine),
        _ => mesurer(&racine),
    }
}

fn mesurer(racine: &Path) -> Result<(), Box<dyn Error>> {
    let donnees = racine.join("donnees");
    let _ = fs::remove_dir_all(&donnees);
    let m = ouvrir(racine)?;
    m.demarrage();
    let dossiers = [racine.join("addons").display().to_string()];
    let depart = Instant::now();
    let chrono = |quoi: &str, debut: Instant| {
        println!("{quoi} : {} ms", debut.elapsed().as_millis());
    };
    let debut = Instant::now();
    let mut liens = m.proposer_liens(&dossiers, None)?;
    chrono("proposer_liens", debut);
    liens.retain(|l| l.dossier.is_some() && l.id.is_some());
    println!("  {} dossiers reconnus", liens.len());
    let debut = Instant::now();
    m.enregistrer_liens(liens)?;
    chrono("enregistrer_liens", debut);
    m.lister_contents();
    chrono("clic -> la liste", depart);
    let debut = Instant::now();
    m.verifier(None)?;
    chrono("verifier", debut);
    let debut = Instant::now();
    m.proposer_liens(&dossiers, None)?;
    chrono("proposer_liens, encore", debut);
    chrono("tout", depart);
    m.fermer();
    if let Ok(journal) = fs::read_to_string(donnees.join("journal.txt")) {
        print!("{journal}");
    }
    Ok(())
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
        sauvegardes: racine.join("sauvegardes"),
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

fn preparer(racine: &Path) -> Result<(), Box<dyn Error>> {
    let w = AtelierSimule::ouvrir(
        &racine.join("w"),
        MOI,
        Reglages::default(),
        Delais::courts(),
    )?;
    w.nommer(MOI, "Lina")?;
    for page in 1..=PAGES {
        w.ajouter_item(9_000 + page, &format!("Banc {page}"), MOI, &[])?;
    }
    for numero in 1..=DOSSIERS {
        let dossier = racine.join(format!("addons/banc {numero}"));
        let mut entrees = Vec::new();
        for d in 0..SOUS_DOSSIERS {
            let parent = format!("materials/banc{numero}/{:02}/{d:03}", d % 40);
            fs::create_dir_all(dossier.join(&parent))?;
            for n in 0..FICHIERS {
                let chemin = format!("{parent}/{n}.vmt");
                let octets = format!("{numero} {d} {n} {}", "x".repeat(150));
                fs::write(dossier.join(&chemin), &octets)?;
                entrees.push(Entree {
                    fichier: Fichier {
                        chemin: chemin.clone(),
                        taille: octets.len() as u64,
                        crc: crc32fast::hash(octets.as_bytes()),
                    },
                    source: Source::Disque(dossier.join(&chemin)),
                });
            }
        }
        let vers = racine.join("neuf.gma");
        gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet())?;
        w.publier_comme(&PublicationSimulee {
            par: MOI,
            id: 9_000 + numero as u64,
            gma: fs::read(&vers)?,
            note: String::new(),
            metadonnees: String::new(),
        })?;
        fs::remove_file(vers)?;
    }
    println!(
        "{DOSSIERS} dossiers, {} fichiers",
        DOSSIERS * SOUS_DOSSIERS * FICHIERS
    );
    Ok(())
}
