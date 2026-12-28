use crate::pilote::Fiche;
use crate::types::{ETIQUETTE, IMAGE_MAX, METADONNEES_MAX, NOTE_MAX, TAILLE_MAX, TITRE_MAX};
use crate::{Code, Creation, ErreurSteam, Id, Modification, Resultat, Visibilite};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

const SIGNATURE: &[u8; 4] = b"GMAD";
const ETIQUETTES_MAX: usize = 1024;
const ETIQUETTE_MAX: usize = 255;
const MEMOIRE_LZMA: usize = 512 * 1024 * 1024;

// ─── Dossier à envoyer ───────────────────────────────────────────────────────────────────────────

pub(crate) struct Prepare {
    pub dossier: PathBuf,
    pub note: String,
    pub taille: u64,
}

fn illisible(chemin: &Path) -> ErreurSteam {
    ErreurSteam::nouvelle(Code::SteamLecture).sur(chemin)
}

pub(crate) fn preparer(dossier: &Path, note: &str, metadonnees: &str) -> Resultat<Prepare> {
    if metadonnees.trim().is_empty() {
        return Err(ErreurSteam::inattendue(
            "empty version data: the upload could not be checked",
        ));
    }
    if metadonnees.len() > METADONNEES_MAX {
        return Err(ErreurSteam::inattendue(format!(
            "version data of {} bytes, Steam accepts {METADONNEES_MAX}",
            metadonnees.len()
        )));
    }
    if metadonnees.contains('\0') || note.contains('\0') {
        return Err(ErreurSteam::inattendue(
            "null character in the note or the version data",
        ));
    }
    let dossier = absolu(dossier)?;
    let gma = seul_gma(&dossier)?;
    let taille = fs::metadata(&gma).map_err(|_| illisible(&gma))?.len();
    if taille >= TAILLE_MAX {
        return Err(ErreurSteam {
            taille: Some(taille),
            ..ErreurSteam::nouvelle(Code::TropGros).sur(&gma)
        });
    }
    if debut(&gma).map_err(|_| illisible(&gma))? != *SIGNATURE {
        return Err(illisible(&gma));
    }
    Ok(Prepare {
        dossier,
        note: couper(note, NOTE_MAX),
        taille,
    })
}

pub(crate) fn encore_lisible(dossier: &Path) -> bool {
    seul_gma(dossier)
        .and_then(|gma| debut(&gma))
        .is_ok_and(|d| d == *SIGNATURE)
}

fn seul_gma(dossier: &Path) -> Resultat<PathBuf> {
    let mut gma = None;
    for entree in fs::read_dir(dossier).map_err(|_| illisible(dossier))? {
        let chemin = entree.map_err(|_| illisible(dossier))?.path();
        if !est_gma(&chemin) || !chemin.is_file() || gma.is_some() {
            return Err(ErreurSteam::inattendue(
                "the work folder contains something other than one .gma",
            )
            .sur(&chemin));
        }
        gma = Some(chemin);
    }
    gma.ok_or_else(|| illisible(dossier))
}

// ─── Page ────────────────────────────────────────────────────────────────────────────────────────

pub(crate) fn preparer_fiche(creation: &Creation) -> Resultat<Fiche> {
    preparer_page(&Modification {
        id: 0,
        titre: Some(creation.titre.clone()),
        etiquettes: Some(vec![creation.genre.clone()]),
        visibilite: Some(creation.visibilite),
        image: creation.image.clone(),
    })
}

pub(crate) fn preparer_page(voulue: &Modification) -> Resultat<Fiche> {
    let titre = voulue.titre.as_deref().map(|t| couper(t.trim(), TITRE_MAX));
    if titre
        .as_ref()
        .is_some_and(|t| t.is_empty() || t.contains('\0'))
    {
        return Err(ErreurSteam::inattendue("empty or unreadable title"));
    }
    if voulue.visibilite == Some(Visibilite::Inconnue) {
        return Err(ErreurSteam::inattendue("unexpected visibility"));
    }
    let etiquettes = voulue.etiquettes.as_deref().map(preparer_etiquettes);
    Ok(Fiche {
        titre,
        etiquettes: etiquettes.transpose()?,
        visibilite: voulue.visibilite,
        image: voulue.image.as_deref().map(preparer_image).transpose()?,
    })
}

fn preparer_etiquettes(voulues: &[String]) -> Resultat<Vec<String>> {
    let mut etiquettes = vec![ETIQUETTE.to_owned()];
    for voulue in voulues {
        let voulue = voulue.trim();
        let lisible = !voulue.is_empty()
            && voulue.len() <= ETIQUETTE_MAX
            && !voulue.chars().any(|c| c == ',' || c.is_control());
        if !lisible {
            return Err(ErreurSteam::inattendue("empty or unreadable tag"));
        }
        if !etiquettes.iter().any(|e| e.eq_ignore_ascii_case(voulue)) {
            etiquettes.push(voulue.to_owned());
        }
    }
    if etiquettes.iter().map(|e| e.len() + 1).sum::<usize>() > ETIQUETTES_MAX {
        return Err(ErreurSteam::inattendue("too many tags"));
    }
    Ok(etiquettes)
}

pub fn preparer_image(image: &Path) -> Resultat<PathBuf> {
    let refus = || ErreurSteam::nouvelle(Code::ImageRefusee).sur(image);
    let taille = fs::metadata(image).map_err(|_| refus())?.len();
    let debut = debut(image).map_err(|_| refus())?;
    let connue =
        debut.starts_with(&[0xFF, 0xD8, 0xFF]) || debut == *b"\x89PNG" || debut == *b"GIF8";
    if !connue || !(16..=IMAGE_MAX).contains(&taille) {
        return Err(refus());
    }
    absolu(image)
}

fn absolu(chemin: &Path) -> Resultat<PathBuf> {
    std::path::absolute(chemin)
        .map(chemin_simple)
        .map_err(|e| ErreurSteam::disque(chemin, &e))
}

pub(crate) fn remplacer(provisoire: &Path, cible: &Path) -> io::Result<()> {
    const ESSAIS: u32 = 100;
    let mut essai = 1;
    loop {
        match fs::rename(provisoire, cible) {
            Err(_) if essai < ESSAIS && provisoire.exists() => essai += 1,
            resultat => return resultat,
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn couper(texte: &str, max: usize) -> String {
    let mut fin = texte.len().min(max);
    while !texte.is_char_boundary(fin) {
        fin -= 1;
    }
    texte[..fin].to_string()
}

fn chemin_simple(chemin: PathBuf) -> PathBuf {
    let simple = chemin
        .to_str()
        .and_then(|t| t.strip_prefix(r"\\?\"))
        .filter(|t| !t.starts_with("UNC\\"));
    simple.map(PathBuf::from).unwrap_or(chemin)
}

fn est_gma(chemin: &Path) -> bool {
    chemin
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gma"))
}

fn debut(chemin: &Path) -> Resultat<[u8; 4]> {
    let mut lu = [0u8; 4];
    let mut fichier = File::open(chemin).map_err(|e| ErreurSteam::disque(chemin, &e))?;
    match fichier.read_exact(&mut lu) {
        Ok(()) => Ok(lu),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok([0; 4]),
        Err(e) => Err(ErreurSteam::disque(chemin, &e)),
    }
}

// ─── Contenu installé ────────────────────────────────────────────────────────────────────────────

pub(crate) fn gma_installe(
    id: Id,
    horodatage: u64,
    chemin: &Path,
    travail: &Path,
) -> Resultat<PathBuf> {
    let fichier = if chemin.is_dir() {
        plus_gros(chemin)?
    } else {
        chemin.to_path_buf()
    };
    if debut(&fichier)? == *SIGNATURE {
        return Ok(fichier);
    }
    let sortie = travail.join(format!("{id}-{horodatage}.gma"));
    if sortie.is_file() && debut(&sortie)? == *SIGNATURE {
        return Ok(sortie);
    }
    fs::create_dir_all(travail).map_err(|e| ErreurSteam::disque(travail, &e))?;
    let provisoire = travail.join(format!("{id}-{horodatage}.partiel"));
    let resultat = decompresser(&fichier, &provisoire).and_then(|()| {
        if debut(&provisoire)? != *SIGNATURE {
            return Err(abime(&fichier));
        }
        fs::rename(&provisoire, &sortie).map_err(|e| ErreurSteam::disque(&sortie, &e))
    });
    if resultat.is_err() {
        let _ = fs::remove_file(&provisoire);
    }
    resultat.map(|()| sortie)
}

fn abime(chemin: &Path) -> ErreurSteam {
    ErreurSteam::nouvelle(Code::TelechargementAbime).sur(chemin)
}

pub(crate) fn fichier_installe(chemin: &Path) -> Option<PathBuf> {
    if chemin.is_dir() {
        plus_gros(chemin).ok()
    } else {
        chemin.is_file().then(|| chemin.to_path_buf())
    }
}

fn plus_gros(dossier: &Path) -> Resultat<PathBuf> {
    let mut choix: Option<(bool, u64, PathBuf)> = None;
    for entree in fs::read_dir(dossier).map_err(|e| ErreurSteam::disque(dossier, &e))? {
        let entree = entree.map_err(|e| ErreurSteam::disque(dossier, &e))?;
        let chemin = entree.path();
        let gma = est_gma(&chemin);
        let ancien = chemin
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("bin"));
        let Ok(infos) = entree.metadata() else {
            continue;
        };
        if !infos.is_file() || !(gma || ancien) {
            continue;
        }
        let candidat = (gma, infos.len(), chemin);
        if choix.as_ref().is_none_or(|c| candidat > *c) {
            choix = Some(candidat);
        }
    }
    choix.map(|c| c.2).ok_or_else(|| abime(dossier))
}

// ─── Ancien format ───────────────────────────────────────────────────────────────────────────────

struct Borne<W> {
    sortie: W,
    reste: u64,
}

impl<W: Write> Write for Borne<W> {
    fn write(&mut self, octets: &[u8]) -> io::Result<usize> {
        self.reste = self
            .reste
            .checked_sub(octets.len() as u64)
            .ok_or_else(|| io::Error::other("the unpacked content is over 4 GiB"))?;
        self.sortie.write_all(octets)?;
        Ok(octets.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.sortie.flush()
    }
}

fn decompresser(source: &Path, cible: &Path) -> Resultat<()> {
    let entree = File::open(source).map_err(|e| ErreurSteam::disque(source, &e))?;
    let sortie = File::create(cible).map_err(|e| ErreurSteam::disque(cible, &e))?;
    let mut sortie = Borne {
        sortie: BufWriter::new(sortie),
        reste: TAILLE_MAX,
    };
    let options = lzma_rs::decompress::Options {
        memlimit: Some(MEMOIRE_LZMA),
        ..Default::default()
    };
    lzma_rs::lzma_decompress_with_options(&mut BufReader::new(entree), &mut sortie, &options)
        .map_err(|e| match e {
            lzma_rs::error::Error::IoError(e) if e.kind() != io::ErrorKind::UnexpectedEof => {
                ErreurSteam::disque(cible, &e)
            }
            _ => abime(source),
        })?;
    sortie.flush().map_err(|e| ErreurSteam::disque(cible, &e))
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn code(dossier: &Path, metadonnees: &str) -> Option<Code> {
        preparer(dossier, "note", metadonnees).err().map(|e| e.code)
    }

    #[test]
    fn un_seul_gma_accepte() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(code(d.path(), "{}"), Some(Code::SteamLecture));
        fs::write(d.path().join("a.gma"), b"GMAD\x03reste").unwrap();
        assert_eq!(preparer(d.path(), "", "{}").unwrap().taille, 10);
        assert!(encore_lisible(d.path()));
        fs::write(d.path().join("b.txt"), b"x").unwrap();
        assert_eq!(code(d.path(), "{}"), Some(Code::Inattendu));
        assert!(!encore_lisible(d.path()));
    }

    #[test]
    fn faux_gma_et_dossier_absent() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.gma"), b"PK").unwrap();
        assert_eq!(code(d.path(), "{}"), Some(Code::SteamLecture));
        let e = preparer(&d.path().join("absent"), "", "{}").err().unwrap();
        assert_eq!(e.code, Code::SteamLecture);
        assert!(e.chemin.unwrap().contains("absent"));
    }

    #[test]
    fn trop_gros() {
        let d = tempfile::tempdir().unwrap();
        let f = File::create(d.path().join("a.gma")).unwrap();
        f.set_len(TAILLE_MAX + TAILLE_MAX / 8).unwrap();
        let e = preparer(d.path(), "", "{}").err().unwrap();
        assert_eq!(e.code, Code::TropGros);
        assert_eq!(e.taille, Some(TAILLE_MAX + TAILLE_MAX / 8));
    }

    #[test]
    fn metadonnees_a_la_limite() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.gma"), b"GMAD").unwrap();
        assert_eq!(code(d.path(), &"x".repeat(METADONNEES_MAX)), None);
        assert_eq!(
            code(d.path(), &"x".repeat(METADONNEES_MAX + 1)),
            Some(Code::Inattendu)
        );
        assert_eq!(code(d.path(), " "), Some(Code::Inattendu));
        assert_eq!(code(d.path(), "a\0b"), Some(Code::Inattendu));
    }

    #[test]
    fn note_coupee_sans_casser_un_accent() {
        let coupee = couper(&"é".repeat(5_000), NOTE_MAX);
        assert_eq!(coupee.len(), 7_998);
        assert!(coupee.chars().all(|c| c == 'é'));
    }

    #[test]
    fn fiche_d_un_nouvel_item() {
        let d = tempfile::tempdir().unwrap();
        let image = d.path().join("image.png");
        let mut c = Creation {
            titre: "  Sons ".into(),
            genre: "map".into(),
            visibilite: Visibilite::Moi,
            image: Some(image.clone()),
            dossier: d.path().into(),
            note: String::new(),
            metadonnees: "{}".into(),
            item: None,
        };
        let refus = |c: &Creation| preparer_fiche(c).err().map(|e| e.code);
        assert_eq!(refus(&c), Some(Code::ImageRefusee));
        fs::write(&image, b"\x89PNG").unwrap();
        assert_eq!(refus(&c), Some(Code::ImageRefusee));
        fs::write(&image, [b"\x89PNG".as_slice(), &[0; 100]].concat()).unwrap();
        let fiche = preparer_fiche(&c).unwrap();
        assert_eq!(fiche.titre.as_deref(), Some("Sons"));
        assert_eq!(fiche.etiquettes.unwrap(), ["Addon", "map"]);
        fs::write(
            &image,
            [b"\x89PNG".as_slice(), &vec![0; IMAGE_MAX as usize]].concat(),
        )
        .unwrap();
        assert_eq!(refus(&c), Some(Code::ImageRefusee));
        c.image = None;
        c.visibilite = Visibilite::Inconnue;
        assert_eq!(refus(&c), Some(Code::Inattendu));
        c.visibilite = Visibilite::Public;
        c.titre = " ".into();
        assert_eq!(refus(&c), Some(Code::Inattendu));
    }

    #[test]
    fn chemin_long_windows_simplifie() {
        assert_eq!(
            chemin_simple(PathBuf::from(r"\\?\D:\a b\c")),
            PathBuf::from(r"D:\a b\c")
        );
        assert_eq!(
            chemin_simple(PathBuf::from(r"\\?\UNC\s\p")),
            PathBuf::from(r"\\?\UNC\s\p")
        );
    }

    #[test]
    fn ancien_format_decompresse_une_fois() {
        let d = tempfile::tempdir().unwrap();
        let travail = d.path().join("travail");
        let contenu = b"GMAD\x03 un vieux pack".repeat(50);
        let bin = d.path().join("123_legacy.bin");
        let mut sortie = Vec::new();
        lzma_rs::lzma_compress(&mut contenu.as_slice(), &mut sortie).unwrap();
        fs::write(&bin, &sortie).unwrap();
        for source in [bin.as_path(), d.path()] {
            let gma = gma_installe(123, 9, source, &travail).unwrap();
            assert_eq!(fs::read(&gma).unwrap(), contenu);
        }
        assert!(!travail.join("123-9.partiel").exists());
    }

    #[test]
    fn fichier_illisible_refuse_proprement() {
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("x.bin");
        fs::write(&bin, [0xFFu8; 300]).unwrap();
        let e = gma_installe(1, 1, &bin, &d.path().join("t")).err().unwrap();
        assert_eq!(e.code, Code::TelechargementAbime);
        assert_eq!(fs::read_dir(d.path().join("t")).unwrap().count(), 0);
    }

    #[test]
    fn page_a_modifier() {
        let rien = preparer_page(&Modification::default()).unwrap();
        assert!(rien.titre.is_none() && rien.etiquettes.is_none() && rien.visibilite.is_none());
        let etiquettes = |voulues: &[&str]| {
            let voulues = voulues.iter().map(|e| (*e).to_owned()).collect();
            let page = preparer_page(&Modification {
                etiquettes: Some(voulues),
                ..Modification::default()
            });
            page.ok().and_then(|p| p.etiquettes)
        };
        assert_eq!(etiquettes(&[]).unwrap(), ["Addon"]);
        assert_eq!(
            etiquettes(&["map", "addon", " Fun ", "MAP"]).unwrap(),
            ["Addon", "map", "Fun"]
        );
        for refusee in ["", "a,b", "a\0b", &"x".repeat(300)] {
            assert_eq!(etiquettes(&[refusee]), None);
        }
        let beaucoup: Vec<String> = (0..200).map(|n| format!("etiquette{n}")).collect();
        let beaucoup: Vec<&str> = beaucoup.iter().map(String::as_str).collect();
        assert_eq!(etiquettes(&beaucoup), None);
        let titre = |t: &str| {
            preparer_page(&Modification {
                titre: Some(t.into()),
                ..Modification::default()
            })
        };
        assert!(titre("  ").is_err());
        assert!(titre(&"é".repeat(200)).unwrap().titre.unwrap().len() <= TITRE_MAX);
    }
}
