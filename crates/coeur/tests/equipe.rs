use coeur::comparer::{comparer, Decision, Options, Reponse};
use coeur::envoi::{composer, Selection};
use coeur::etat::{Base, Cochage};
use coeur::gma::{self, EnTete, Gma};
use coeur::parcours::{inventorier, Cache, Inventaire};
use coeur::recuperer::{recuperer, reprendre, Recuperation, Reprise};
use coeur::regles::cle;
use coeur::sauvegardes::Sauvegardes;
use coeur::types::{Choix, Garder};
use coeur::Suivi;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

const CHEMINS: [&str; 9] = [
    "lua/a.lua",
    "lua/b/c.lua",
    "materials/d.vtf",
    "materials/d.vmt",
    "models/m.mdl",
    "models/m.vvd",
    "models/m.dx90.vtx",
    "sound/s.wav",
    "maps/x.bsp",
];

type Photo = BTreeMap<String, Vec<u8>>;

struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, limite: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % limite
    }
}

struct Personne {
    pack: PathBuf,
    base: PathBuf,
    cochage: Cochage,
    cache: Cache,
}

impl Personne {
    fn nouvelle(racine: &Path, nom: &str) -> Self {
        let pack = racine.join(nom);
        fs::create_dir_all(&pack).unwrap();
        Self {
            pack,
            base: racine.join(format!("{nom}.json")),
            cochage: Cochage::default(),
            cache: Cache::en_memoire(),
        }
    }

    fn inventaire(&mut self) -> Inventaire {
        inventorier(&self.pack, &mut self.cache, Suivi::muet()).unwrap()
    }

    fn photo(&self) -> Photo {
        CHEMINS
            .iter()
            .filter_map(|c| Some(((*c).to_owned(), fs::read(self.pack.join(c)).ok()?)))
            .collect()
    }

    fn travailler(&self, hasard: &mut Hasard, numero: &mut u32) {
        for chemin in CHEMINS {
            let cible = self.pack.join(chemin);
            match hasard.sous(6) {
                0 | 1 => {
                    *numero += 1;
                    fs::create_dir_all(cible.parent().unwrap()).unwrap();
                    fs::write(cible, format!("contenu {numero}")).unwrap();
                }
                2 => drop(fs::remove_file(cible)),
                _ => {}
            }
        }
        fs::create_dir_all(self.pack.join("sound")).unwrap();
        fs::write(self.pack.join("sound/projet.psd"), b"projet").unwrap();
    }
}

fn contenu(gma: &Gma) -> Photo {
    gma.fichiers()
        .iter()
        .map(|f| {
            (
                f.chemin.clone(),
                gma.lire(&f.chemin, 1 << 20).unwrap().unwrap(),
            )
        })
        .collect()
}

#[test]
fn deux_personnes_ne_perdent_rien() {
    let memoire = Path::new("/dev/shm");
    let parent = if memoire.is_dir() {
        memoire.into()
    } else {
        std::env::temp_dir()
    };
    let racine = parent.join(format!("coeur-equipe-{}", std::process::id()));
    for graine in 1..=12 {
        let _ = fs::remove_dir_all(&racine);
        scenario(&racine, &mut Hasard(0x9e37_79b9 * graine));
    }
    fs::remove_dir_all(&racine).unwrap();
}

fn scenario(racine: &Path, hasard: &mut Hasard) {
    let sauvegardes = Sauvegardes::dans(&racine.join("sauvegardes"));
    let mut equipe = [
        Personne::nouvelle(racine, "lina"),
        Personne::nouvelle(racine, "omar"),
    ];
    let mut en_ligne: Option<Gma> = None;
    let (mut version, mut numero) = (0, 0);
    for _ in 0..40 {
        let qui = &mut equipe[hasard.sous(2) as usize];
        qui.travailler(hasard, &mut numero);
        if hasard.sous(4) == 0 {
            continue;
        }
        if let Some(gma) = &en_ligne {
            recuperer_au_hasard(qui, gma, version, &sauvegardes, hasard);
        }

        let inventaire = qui.inventaire();
        let base = Base::lire(&qui.base).unwrap();
        let liste = base.as_ref().map_or(&[][..], |b| b.fichiers.as_slice());
        let coches: Vec<String> = CHEMINS
            .iter()
            .filter(|_| hasard.sous(4) > 0)
            .map(|c| (*c).to_owned())
            .collect();
        let choix = Selection {
            chemins: Some(&coches),
            cochage: &qui.cochage,
            exclure: &[],
        };
        let Ok(composition) = composer(liste, &inventaire, choix, Options::default()) else {
            continue;
        };
        if composition.est_vide() {
            continue;
        }
        version += 1;
        let entrees = composition.entrees(&inventaire, en_ligne.as_ref()).unwrap();
        if entrees.is_empty() {
            version -= 1;
            continue;
        }
        let vers = racine.join(format!("{version}.gma"));
        let ecrit = gma::ecrire(&vers, &EnTete::default(), &entrees, Suivi::muet()).unwrap();
        let publie = Gma::ouvrir(&vers).unwrap();

        let avant = en_ligne.as_ref().map(contenu).unwrap_or_default();
        let (local, apres) = (qui.photo(), contenu(&publie));
        let cles: Vec<&str> = coches.iter().map(|c| cle(c)).collect();
        for chemin in CHEMINS {
            let source = if cles.contains(&cle(chemin)) {
                &local
            } else {
                &avant
            };
            assert_eq!(
                apres.get(chemin),
                source.get(chemin),
                "version {version}, {chemin}"
            );
        }
        let base = Base::nouvelle(version, u64::from(version), ecrit.fichiers);
        base.enregistrer(&qui.base).unwrap();
        composition.retenir(&mut qui.cochage);
        en_ligne = Some(publie);
    }
    assert!(version > 10);
}

fn recuperer_au_hasard(
    qui: &mut Personne,
    gma: &Gma,
    version: u32,
    sauvegardes: &Sauvegardes,
    hasard: &mut Hasard,
) {
    let avant = qui.photo();
    let inventaire = qui.inventaire();
    let base = Base::lire(&qui.base).unwrap();
    let anciens = base.as_ref().map(|b| b.fichiers.as_slice());
    let comparaison = comparer(
        anciens,
        &inventaire,
        Some(gma.fichiers()),
        Options::default(),
    )
    .unwrap();
    let mut gardes: HashMap<&str, Garder> = HashMap::new();
    for ecart in comparaison
        .ecarts
        .iter()
        .filter(|e| e.decision == Decision::Conflit)
    {
        let garder = if hasard.sous(2) == 0 {
            Garder::Mien
        } else {
            Garder::Leur
        };
        gardes.entry(cle(&ecart.chemin)).or_insert(garder);
    }
    let choix: Vec<Choix> = CHEMINS
        .iter()
        .filter_map(|c| {
            Some(Choix {
                chemin: (*c).into(),
                garder: *gardes.get(cle(c))?,
            })
        })
        .collect();
    let bilan = recuperer(
        Recuperation {
            id: "5",
            nom: "UI",
            inventaire: &inventaire,
            comparaison: &comparaison,
            reponse: Reponse::Choix(&choix),
            gma,
            version,
            maj_le: u64::from(version),
            marque: None,
            version_avant: base.as_ref().map(|b| b.version),
            sauvegardes,
            fichier_base: &qui.base,
        },
        Suivi::muet(),
    )
    .unwrap();
    assert_eq!(
        reprendre(&qui.pack, sauvegardes, &qui.base).unwrap(),
        Reprise::Rien
    );

    let (eux, apres) = (contenu(gma), qui.photo());
    let de_base = |chemin: &str| anciens?.iter().find(|f| f.chemin == chemin).cloned();
    for chemin in CHEMINS {
        let (moi, leur) = (avant.get(chemin), eux.get(chemin));
        let attendu = match gardes.get(cle(chemin)) {
            _ if avant.is_empty() => leur,
            Some(Garder::Mien) => moi,
            Some(Garder::Leur) => leur,
            None => {
                let inchange = moi.map(|o| (o.len() as u64, crc(o)))
                    == de_base(chemin).map(|f| (f.taille, f.crc));
                if inchange {
                    leur
                } else {
                    moi
                }
            }
        };
        assert_eq!(apres.get(chemin), attendu, "{chemin}");
        if let Some(octets) = moi.filter(|_| apres.get(chemin) != moi) {
            let copie = bilan.sauvegarde.as_ref().unwrap().join(chemin);
            assert_eq!(
                &fs::read(copie).unwrap(),
                octets,
                "{chemin} remplacé sans copie"
            );
        }
    }
    assert!(qui.pack.join("sound/projet.psd").exists());
}

fn crc(octets: &[u8]) -> u32 {
    !octets.iter().fold(!0u32, |mut etat, octet| {
        etat ^= u32::from(*octet);
        for _ in 0..8 {
            etat = (etat >> 1) ^ (0xedb8_8320 & (etat & 1).wrapping_neg());
        }
        etat
    })
}
