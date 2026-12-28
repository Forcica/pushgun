use super::VERSION;
use crate::disque::{self, afficher};
use crate::regles::{self, Refus};
use crate::suivi::{Compteur, Suivi};
use crate::types::Fichier;
use crate::{Erreur, Resultat};
use crc32fast::Hasher;
use rayon::prelude::*;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const GENRE_PAR_DEFAUT: &str = "ServerContent";
pub(super) const TAILLE_LOT: usize = 2 * 1024 * 1024;
const FICHIERS_PAR_LOT: usize = 256;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default)]
pub struct EnTete {
    pub titre: String,
    pub auteur: String,
    pub date: u64,
    pub genre: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Disque(PathBuf),
    Gma { archive: PathBuf, position: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entree {
    pub fichier: Fichier,
    pub source: Source,
}

#[derive(Debug, Clone)]
pub struct GmaEcrit {
    pub chemin: PathBuf,
    pub taille: u64,
    pub fichiers: Vec<Fichier>,
}

// ─── Écriture ────────────────────────────────────────────────────────────────────────────────────

pub fn ecrire(
    destination: &Path,
    en_tete: &EnTete,
    entrees: &[Entree],
    suivi: Suivi,
) -> Resultat<GmaEcrit> {
    verifier_entrees(entrees)?;
    let destination = disque::absolu(destination);
    let index = composer_index(en_tete, entrees);
    let contenus: u64 = entrees.iter().map(|e| e.fichier.taille).sum();
    let taille = index.len() as u64 + contenus + 4;
    let dossier = destination.parent().unwrap_or(&destination);
    disque::creer_dossier(dossier)?;
    let provisoire = disque::avec_suffixe(&destination, ".partiel");
    let _ = fs::remove_file(&provisoire);
    disque::exiger_place(dossier, taille)?;

    let ecriture = |e: io::Error| Erreur::ecriture(afficher(&destination), &e);
    let resultat = (|| {
        let mut sortie = File::create(&provisoire).map_err(ecriture)?;
        sortie.set_len(taille).map_err(ecriture)?;
        sortie.write_all(&index).map_err(ecriture)?;
        let mut crc_total = Hasher::new();
        crc_total.update(&index);
        let compteur = Compteur::nouveau(suivi, contenus);
        ecrire_contenus(&mut sortie, entrees, &mut crc_total, &compteur, &ecriture)?;
        sortie
            .write_all(&crc_total.finalize().to_le_bytes())
            .map_err(ecriture)?;
        drop(sortie);
        suivi.verifier()?;
        disque::renommer(&provisoire, &destination).map_err(ecriture)
    })();
    if let Err(e) = resultat {
        let _ = fs::remove_file(&provisoire);
        return Err(e);
    }
    let fichiers = entrees.iter().map(|e| e.fichier.clone()).collect();
    Ok(GmaEcrit {
        chemin: destination,
        taille,
        fichiers,
    })
}

fn verifier_entrees(entrees: &[Entree]) -> Resultat<()> {
    let mut vus = HashSet::with_capacity(entrees.len());
    for Entree { fichier, .. } in entrees {
        let chemin = fichier.chemin.as_str();
        let refus = if chemin != regles::normaliser(chemin) {
            Some("path is not lowercase")
        } else if !vus.insert(chemin) {
            Some("duplicate path")
        } else {
            regles::verifier_chemin(chemin).err().map(Refus::raison)
        };
        if let Some(raison) = refus {
            return Err(Erreur::inattendu(raison).avec_chemin(chemin));
        }
    }
    if entrees.is_empty() {
        return Err(Erreur::dossier_vide());
    }
    Ok(())
}

// ─── Index ───────────────────────────────────────────────────────────────────────────────────────

fn composer_index(en_tete: &EnTete, entrees: &[Entree]) -> Vec<u8> {
    let mut index = Vec::with_capacity(256 + entrees.len() * 96);
    let texte = |index: &mut Vec<u8>, texte: &str| {
        index.extend(texte.bytes().filter(|&c| c != 0));
        index.push(0);
    };
    index.extend(b"GMAD");
    index.push(VERSION);
    index.extend(0u64.to_le_bytes());
    index.extend(en_tete.date.to_le_bytes());
    index.push(0);
    texte(&mut index, &en_tete.titre);
    let genre = match en_tete.genre.as_str() {
        "" => GENRE_PAR_DEFAUT,
        genre => genre,
    };
    let genre = serde_json::Value::from(genre);
    let description = format!(r#"{{"description":"","type":{genre},"tags":[]}}"#);
    texte(&mut index, &description);
    texte(&mut index, &en_tete.auteur);
    index.extend(1i32.to_le_bytes());
    for (numero, Entree { fichier, .. }) in (1u32..).zip(entrees) {
        index.extend(numero.to_le_bytes());
        texte(&mut index, &fichier.chemin);
        index.extend(fichier.taille.to_le_bytes());
        index.extend(fichier.crc.to_le_bytes());
    }
    index.extend(0u32.to_le_bytes());
    index
}

// ─── Contenus, par lots ──────────────────────────────────────────────────────────────────────────

struct Morceau {
    entree: usize,
    debut: u64,
    longueur: usize,
}

#[derive(Default)]
struct Lot {
    morceaux: Vec<Morceau>,
    longueur: usize,
}

#[derive(Default)]
struct Tampon {
    octets: Vec<u8>,
    crcs: Vec<u32>,
}

fn decouper(entrees: &[Entree]) -> Vec<Lot> {
    let mut lots = vec![];
    let mut lot = Lot::default();
    for (entree, Entree { fichier, .. }) in entrees.iter().enumerate() {
        let mut debut = 0;
        loop {
            let reste = fichier.taille - debut;
            let place = TAILLE_LOT - lot.longueur;
            let plein = place == 0 || lot.morceaux.len() == FICHIERS_PAR_LOT;
            if plein || (reste > place as u64 && reste <= TAILLE_LOT as u64) {
                lots.push(std::mem::take(&mut lot));
                continue;
            }
            let longueur = usize::try_from(reste).map_or(place, |r| r.min(place));
            lot.morceaux.push(Morceau {
                entree,
                debut,
                longueur,
            });
            lot.longueur += longueur;
            debut += longueur as u64;
            if debut == fichier.taille {
                break;
            }
        }
    }
    lots.push(lot);
    lots
}

fn ecrire_contenus(
    sortie: &mut File,
    entrees: &[Entree],
    crc_total: &mut Hasher,
    compteur: &Compteur,
    ecriture: &(dyn Fn(io::Error) -> Erreur + Sync),
) -> Resultat<()> {
    let lots = decouper(entrees);
    let largeur = (rayon::current_num_threads() * 2).clamp(2, 16);
    let nouveaux = || (0..largeur).map(|_| Tampon::default()).collect::<Vec<_>>();
    let (mut prets, mut suivants) = (nouveaux(), nouveaux());
    let mut fenetres = lots.chunks(largeur);
    let mut courante = fenetres.next().unwrap_or_default();
    lire_fenetre(entrees, courante, &mut prets)?;

    let mut crc_fichier = Hasher::new();
    while !courante.is_empty() {
        let prochaine = fenetres.next().unwrap_or_default();
        let ecrire = || -> Resultat<()> {
            for (lot, tampon) in courante.iter().zip(&prets) {
                for (morceau, &crc) in lot.morceaux.iter().zip(&tampon.crcs) {
                    let Fichier {
                        chemin,
                        taille,
                        crc: attendu,
                    } = &entrees[morceau.entree].fichier;
                    if morceau.debut == 0 {
                        crc_fichier = Hasher::new();
                    }
                    crc_fichier
                        .combine(&Hasher::new_with_initial_len(crc, morceau.longueur as u64));
                    if morceau.debut + morceau.longueur as u64 == *taille
                        && crc_fichier.clone().finalize() != *attendu
                    {
                        return Err(source_changee(&entrees[morceau.entree], chemin));
                    }
                    crc_total.combine(&Hasher::new_with_initial_len(crc, morceau.longueur as u64));
                }
                sortie.write_all(&tampon.octets).map_err(ecriture)?;
                compteur.avancer(tampon.octets.len() as u64)?;
            }
            Ok(())
        };
        let (ecrit, lu) = rayon::join(ecrire, || lire_fenetre(entrees, prochaine, &mut suivants));
        ecrit?;
        lu?;
        std::mem::swap(&mut prets, &mut suivants);
        courante = prochaine;
    }
    Ok(())
}

fn lire_fenetre(entrees: &[Entree], lots: &[Lot], tampons: &mut [Tampon]) -> Resultat<()> {
    lots.par_iter()
        .zip(tampons)
        .try_for_each(|(lot, tampon)| lire_lot(entrees, lot, tampon))
}

fn lire_lot(entrees: &[Entree], lot: &Lot, tampon: &mut Tampon) -> Resultat<()> {
    tampon.octets.resize(lot.longueur, 0);
    tampon.crcs.clear();
    let mut archive_ouverte: Option<(&Path, File)> = None;
    let mut position = 0;
    for morceau in &lot.morceaux {
        let entree = &entrees[morceau.entree];
        let chemin = entree.fichier.chemin.as_str();
        let lecture = |e: io::Error| match e.kind() {
            io::ErrorKind::UnexpectedEof => source_changee(entree, chemin),
            _ => Erreur::lecture(chemin, &e),
        };
        let zone = &mut tampon.octets[position..position + morceau.longueur];
        match &entree.source {
            Source::Disque(reel) => {
                let mut fichier = File::open(reel).map_err(lecture)?;
                if fichier.metadata().map_err(lecture)?.len() != entree.fichier.taille {
                    return Err(source_changee(entree, chemin));
                }
                if morceau.debut > 0 {
                    fichier
                        .seek(SeekFrom::Start(morceau.debut))
                        .map_err(lecture)?;
                }
                fichier.read_exact(zone).map_err(lecture)?;
            }
            Source::Gma { archive, position } => {
                let fichier = match &mut archive_ouverte {
                    Some((ouverte, fichier)) if *ouverte == archive.as_path() => fichier,
                    autre => {
                        let fichier = File::open(archive).map_err(lecture)?;
                        &mut autre.insert((archive, fichier)).1
                    }
                };
                fichier
                    .seek(SeekFrom::Start(position + morceau.debut))
                    .map_err(lecture)?;
                fichier.read_exact(zone).map_err(lecture)?;
            }
        }
        tampon.crcs.push(crc32fast::hash(zone));
        position += morceau.longueur;
    }
    Ok(())
}

fn source_changee(entree: &Entree, chemin: &str) -> Erreur {
    match entree.source {
        Source::Disque(_) => Erreur::dossier_change(chemin),
        Source::Gma { .. } => Erreur::telechargement_abime().avec_chemin(chemin),
    }
}
