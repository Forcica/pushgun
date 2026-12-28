mod collection;
mod decors;
mod fichiers;

use crate::simule::{AtelierSimule, PublicationSimulee, Reglages};
use crate::{Delais, ErreurSteam, Id, Resultat, Visibilite};
use collection::creer_collection;
use decors::{A_COTE, MODELES, NOTES, PARTAGE, PAR_CONTENU, PAR_TITRE, SANS_IMAGE};
use fichiers::{chemins, contenu, differences, faire_evoluer, gma, vignette, Alea, Fichiers};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

// ─── Personnes et lieux ──────────────────────────────────────────────────────────────────────────

pub const LINA: u64 = 76_561_198_000_000_001;
pub const OMAR: u64 = 76_561_198_000_000_002;
pub const JADE: u64 = 76_561_198_000_000_003;
pub const HUGO: u64 = 76_561_198_000_000_004;
pub const NILS: u64 = 76_561_198_000_000_005;

pub const COLLECTION: Id = 9_500_000_000;

const TEMOIN: &str = "demonstration.txt";
const RACINE: &str = "Mes Contents";
const JOUR: u64 = 86_400;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EtatDemo {
    AJour,
    APublier,
    ARecuperer,
    Conflit,
    HorsOutil,
    PasEnLigne,
    SansDossier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseDemo {
    pub version: u32,
    pub maj_le: u64,
    pub gma: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddonDemo {
    pub numero: u32,
    pub titre: &'static str,
    pub id: Option<Id>,
    pub dossier: Option<PathBuf>,
    pub etat: EtatDemo,
    pub base: Option<BaseDemo>,
}

pub struct Demo {
    pub atelier: AtelierSimule,
    pub dossier_atelier: PathBuf,
    pub racine: PathBuf,
    pub dossiers: Vec<PathBuf>,
    pub addons: Vec<AddonDemo>,
    pub reglages_ancien_outil: PathBuf,
    pub images: PathBuf,
}

pub struct VersionDemo<'a> {
    pub id: Id,
    pub version: u32,
    pub auteur: &'a str,
    pub steam_id: u64,
    pub date: u64,
    pub note: &'a str,
    pub gma: &'a Path,
    pub ajoutes: u32,
    pub modifies: u32,
    pub supprimes: u32,
    pub precedente: Option<&'a str>,
}

pub struct Decor<'a> {
    pub modeles: &'a [Modele],
    pub sans_lien: &'a [u32],
    pub a_cote: &'a [(&'a str, &'a [u8])],
    pub leger: bool,
}

pub struct Modele {
    pub numero: u32,
    pub titre: &'static str,
    pub dossier: &'static str,
    pub genre: Genre,
    pub fichiers: usize,
    pub versions: u32,
    pub etat: EtatDemo,
}

impl Modele {
    fn id(&self) -> Id {
        9_600_000_000 + Id::from(self.numero) * 1_000_003
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Genre {
    Carte,
    Modeles,
    Animations,
    Materiaux,
    Particules,
    Sons,
    Interface,
    Armes,
}

const PERSONNES: [(u64, &str); 5] = [
    (LINA, "Lina"),
    (OMAR, "Omar"),
    (JADE, "Jade"),
    (HUGO, "Hugo"),
    (NILS, "Nils"),
];

// ─── Disque ──────────────────────────────────────────────────────────────────────────────────────

fn ecrire(chemin: &Path, octets: &[u8], date: u64) -> Resultat<()> {
    let ecrire = || {
        if let Some(parent) = chemin.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(chemin, octets)?;
        let date = SystemTime::UNIX_EPOCH + Duration::from_secs(date);
        File::options().write(true).open(chemin)?.set_modified(date)
    };
    ecrire().map_err(|e| ErreurSteam::disque(chemin, &e))
}

fn preparer_dossier(dossier: &Path, decor: &Decor) -> Resultat<()> {
    let erreur = |e: std::io::Error| ErreurSteam::disque(dossier, &e);
    fs::create_dir_all(dossier).map_err(erreur)?;
    let occupe = fs::read_dir(dossier).map_err(erreur)?.next().is_some();
    if occupe && !dossier.join(TEMOIN).is_file() {
        return Err(
            ErreurSteam::inattendue("the demo folder contains something else").sur(dossier),
        );
    }
    let premier = |chemin: &'static str| chemin.split('/').next().unwrap_or_default();
    let places = decor.modeles.iter().map(|m| premier(m.dossier));
    let places: BTreeSet<&str> = places
        .chain([RACINE, "atelier", "ancien-outil"])
        .filter(|nom| !nom.is_empty())
        .collect();
    for nom in places {
        let chemin = dossier.join(nom);
        if chemin.is_dir() {
            fs::remove_dir_all(&chemin).map_err(|e| ErreurSteam::disque(&chemin, &e))?;
        }
    }
    let texte = "Dossier de démonstration. Il est effacé et refait à chaque lancement de la démonstration.\n";
    fs::write(dossier.join(TEMOIN), texte).map_err(erreur)
}

// ─── Étapes ──────────────────────────────────────────────────────────────────────────────────────

type Dates = BTreeMap<(usize, u32), u64>;

struct Etape {
    modele: usize,
    version: u32,
    date: u64,
    auteur: usize,
    note: &'static str,
    fichiers: Fichiers,
}

// ─── Démonstration ───────────────────────────────────────────────────────────────────────────────

pub fn creer(
    dossier: &Path,
    maintenant: u64,
    reglages: Reglages,
    delais: Delais,
    fiche: &dyn Fn(&VersionDemo) -> String,
) -> Resultat<Demo> {
    let decor = Decor {
        modeles: &MODELES,
        sans_lien: &[PAR_CONTENU, PAR_TITRE],
        a_cote: &A_COTE,
        leger: false,
    };
    let demo = creer_avec(dossier, &decor, maintenant, reglages, delais, fiche)?;
    for (numero, id) in demo.addons.iter().filter_map(|a| Some((a.numero, a.id?))) {
        match numero {
            PAR_CONTENU => demo.atelier.installer(id)?,
            PARTAGE => demo.atelier.modifier_item(id, |i| {
                i.proprietaire = OMAR;
                i.contributeurs = vec![LINA, JADE, HUGO, NILS];
            })?,
            _ => {}
        }
        if numero != SANS_IMAGE {
            let image = vignette(&mut Alea::nouveau(u64::from(numero) + 76, &decor));
            demo.atelier.donner_image(id, &image)?;
        }
    }
    creer_collection(&demo, &decor, maintenant)?;
    Ok(demo)
}

pub fn creer_avec(
    dossier: &Path,
    decor: &Decor,
    maintenant: u64,
    reglages: Reglages,
    delais: Delais,
    fiche: &dyn Fn(&VersionDemo) -> String,
) -> Resultat<Demo> {
    preparer_dossier(dossier, decor)?;
    let racine = dossier.join(RACINE);
    let dossier_atelier = dossier.join("atelier");
    let atelier = AtelierSimule::ouvrir(&dossier_atelier, LINA, reglages, delais)?;
    for (steam_id, nom) in PERSONNES {
        atelier.nommer(steam_id, nom)?;
    }
    let (etapes, locaux) = imaginer(decor, maintenant);
    creer_les_pages(&atelier, decor.modeles)?;
    let provisoire = dossier_atelier.join("preparation.gma");
    let dates = publier_les_versions(&atelier, decor.modeles, etapes, &provisoire, fiche)?;
    let addons = poser_les_dossiers(dossier, &atelier, decor, &locaux, &dates, maintenant)?;
    poser_a_cote(dossier, decor, maintenant)?;
    let reglages_ancien_outil = ecrire_ancien_outil(dossier, &addons, decor.sans_lien)?;
    let seuls = addons.iter().filter_map(|a| a.dossier.clone());
    let seuls = seuls.filter(|d| !d.starts_with(&racine));
    Ok(Demo {
        images: atelier.dossier_des_images(),
        atelier,
        dossier_atelier,
        dossiers: std::iter::once(racine.clone()).chain(seuls).collect(),
        racine,
        addons,
        reglages_ancien_outil,
    })
}

fn imaginer(decor: &Decor, maintenant: u64) -> (Vec<Etape>, Vec<Fichiers>) {
    let mut etapes = Vec::new();
    let mut locaux: Vec<Fichiers> = Vec::new();
    for (rang, m) in decor.modeles.iter().enumerate() {
        let numero = u64::from(m.numero);
        let mut alea = Alea::nouveau(numero * 7_919, decor);
        let nom = match m.dossier.rsplit('/').next() {
            None | Some("") => "sans_dossier",
            Some(nom) => nom,
        };
        let mut fichiers: Fichiers = chemins(m.genre, nom, m.fichiers)
            .into_iter()
            .map(|c| {
                let octets = contenu(&c, &mut alea);
                (c, octets)
            })
            .collect();
        let retard = matches!(m.etat, EtatDemo::ARecuperer | EtatDemo::Conflit);
        let mut local = fichiers.clone();
        let mut touche = None;
        for version in 1..=m.versions {
            if version > 1 {
                touche = faire_evoluer(&mut fichiers, &format!("v{version}"), &mut alea);
            }
            let age = u64::from(m.versions - version) * 9 * JOUR + numero * 5 * 3_600 + 1_200;
            let auteur = if version == m.versions && retard {
                1 + rang % 4
            } else {
                (rang + version as usize) % 5
            };
            etapes.push(Etape {
                modele: rang,
                version,
                date: maintenant.saturating_sub(age),
                auteur,
                note: NOTES[if version == 1 {
                    0
                } else {
                    1 + (rang + version as usize) % 5
                }],
                fichiers: fichiers.clone(),
            });
            if version < m.versions || !retard {
                local = fichiers.clone();
            }
        }
        match m.etat {
            EtatDemo::APublier => {
                faire_evoluer(&mut local, "neuf", &mut alea);
                local.pop_last();
            }
            EtatDemo::Conflit => {
                faire_evoluer(&mut local, "neuf", &mut alea);
                if let Some(nom) = touche.filter(|n| local.contains_key(n)) {
                    let mien = contenu(&nom, &mut Alea::nouveau(numero, decor));
                    local.insert(nom, mien);
                }
            }
            _ => {}
        }
        locaux.push(local);
    }
    etapes.sort_by_key(|e| (e.date, e.modele));
    (etapes, locaux)
}

fn creer_les_pages(atelier: &AtelierSimule, modeles: &[Modele]) -> Resultat<()> {
    for m in modeles.iter().filter(|m| m.versions > 0) {
        atelier.ajouter_item(m.id(), m.titre, LINA, &[OMAR, JADE, HUGO, NILS])?;
        if m.genre == Genre::Interface {
            atelier.modifier_item(m.id(), |i| i.visibilite = Visibilite::NonListe)?;
        }
    }
    Ok(())
}

fn publier_les_versions(
    atelier: &AtelierSimule,
    modeles: &[Modele],
    etapes: Vec<Etape>,
    provisoire: &Path,
    fiche: &dyn Fn(&VersionDemo) -> String,
) -> Resultat<Dates> {
    let mut fiches: BTreeMap<usize, String> = BTreeMap::new();
    let mut avant: BTreeMap<usize, Fichiers> = BTreeMap::new();
    let mut dates = Dates::new();
    for e in etapes {
        let m = &modeles[e.modele];
        let (steam_id, auteur) = PERSONNES[e.auteur];
        let octets = gma(m.titre, auteur, e.date, &e.fichiers);
        ecrire(provisoire, &octets, e.date)?;
        let (ajoutes, modifies, supprimes) = differences(avant.get(&e.modele), &e.fichiers);
        let hors_outil = m.etat == EtatDemo::HorsOutil && e.version == m.versions;
        let metadonnees = if hors_outil {
            String::new()
        } else {
            fiche(&VersionDemo {
                id: m.id(),
                version: e.version,
                auteur,
                steam_id,
                date: e.date,
                note: e.note,
                gma: provisoire,
                ajoutes,
                modifies,
                supprimes,
                precedente: fiches.get(&e.modele).map(String::as_str),
            })
        };
        atelier.avancer_horloge(e.date);
        let maj_le = atelier.publier_comme(&PublicationSimulee {
            par: steam_id,
            id: m.id(),
            gma: octets,
            note: e.note.to_string(),
            metadonnees: metadonnees.clone(),
        })?;
        dates.insert((e.modele, e.version), maj_le);
        fiches.insert(e.modele, metadonnees);
        avant.insert(e.modele, e.fichiers);
    }
    let _ = fs::remove_file(provisoire);
    Ok(dates)
}

fn poser_les_dossiers(
    dossier: &Path,
    atelier: &AtelierSimule,
    decor: &Decor,
    locaux: &[Fichiers],
    dates: &Dates,
    maintenant: u64,
) -> Resultat<Vec<AddonDemo>> {
    let mut addons = Vec::new();
    for (rang, (m, local)) in decor.modeles.iter().zip(locaux).enumerate() {
        let place = (!m.dossier.is_empty()).then(|| dossier.join(m.dossier));
        if let Some(place) = &place {
            let date = maintenant.saturating_sub(u64::from(m.numero) * 3_600);
            fs::create_dir_all(place).map_err(|e| ErreurSteam::disque(place, &e))?;
            for (chemin, octets) in local {
                ecrire(&place.join(chemin), octets, date)?;
            }
        }
        let en_ligne = (m.versions > 0).then(|| m.id());
        let version = match m.etat {
            EtatDemo::ARecuperer | EtatDemo::Conflit => m.versions.checked_sub(1),
            EtatDemo::AJour | EtatDemo::APublier => Some(m.versions),
            EtatDemo::HorsOutil | EtatDemo::PasEnLigne | EtatDemo::SansDossier => None,
        };
        let base = version.filter(|v| *v > 0).and_then(|version| {
            Some(BaseDemo {
                version,
                maj_le: *dates.get(&(rang, version))?,
                gma: atelier.gma_en_ligne(en_ligne?, version as usize - 1)?,
            })
        });
        addons.push(AddonDemo {
            numero: m.numero,
            titre: m.titre,
            id: en_ligne,
            dossier: place,
            etat: m.etat,
            base,
        });
    }
    Ok(addons)
}

fn poser_a_cote(dossier: &Path, decor: &Decor, maintenant: u64) -> Resultat<()> {
    for (chemin, octets) in decor.a_cote {
        let invente = octets
            .is_empty()
            .then(|| contenu(chemin, &mut Alea::nouveau(7, decor)));
        let octets = invente.as_deref().unwrap_or(octets);
        let date = maintenant.saturating_sub(40 * JOUR);
        ecrire(&dossier.join(chemin), octets, date)?;
    }
    Ok(())
}

fn ecrire_ancien_outil(
    dossier: &Path,
    addons: &[AddonDemo],
    sans_lien: &[u32],
) -> Resultat<PathBuf> {
    let liens: BTreeMap<String, String> = addons
        .iter()
        .filter(|a| !sans_lien.contains(&a.numero))
        .filter_map(|a| Some((a.id?, a.dossier.as_ref()?)))
        .map(|(id, dossier)| (id.to_string(), dossier.display().to_string()))
        .collect();
    let chemin = dossier.join("ancien-outil").join("settings.json");
    let texte = serde_json::json!({ "my_workshop_local_paths": liens }).to_string();
    let ecrire = || {
        fs::create_dir_all(dossier.join("ancien-outil"))?;
        fs::write(&chemin, texte)
    };
    ecrire().map_err(|e: std::io::Error| ErreurSteam::disque(&chemin, &e))?;
    Ok(chemin)
}
