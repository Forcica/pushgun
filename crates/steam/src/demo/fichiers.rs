use super::{Decor, Genre};
use std::collections::BTreeMap;

// ─── Hasard ──────────────────────────────────────────────────────────────────────────────────────

pub(super) type Fichiers = BTreeMap<String, Vec<u8>>;

pub(super) struct Alea {
    etat: u64,
    leger: bool,
}

impl Alea {
    pub(super) fn nouveau(etat: u64, decor: &Decor) -> Self {
        Alea {
            etat,
            leger: decor.leger,
        }
    }

    fn suivant(&mut self) -> u64 {
        self.etat = self.etat.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.etat;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn entre(&mut self, min: u64, max: u64) -> u64 {
        min + self.suivant() % (max - min + 1)
    }

    fn octets(&mut self, debut: &[u8], taille: u64) -> Vec<u8> {
        let mut octets = debut.to_vec();
        while (octets.len() as u64) < taille {
            octets.extend(self.suivant().to_le_bytes());
        }
        octets.truncate(taille.max(debut.len() as u64) as usize);
        octets
    }
}

// ─── Contenus ────────────────────────────────────────────────────────────────────────────────────

pub(super) fn contenu(chemin: &str, alea: &mut Alea) -> Vec<u8> {
    let taille = alea.entre(400, 6_000);
    match chemin.rsplit('.').next().unwrap_or_default() {
        "vmt" => format!(
            "\"VertexLitGeneric\"\n{{\n\t\"$basetexture\" \"{}\"\n\t\"$phongexponent\" \"{}\"\n}}\n",
            chemin.trim_start_matches("materials/").trim_end_matches(".vmt"),
            alea.entre(5, 60)
        )
        .into_bytes(),
        "png" => icone(alea),
        "wav" => {
            let notes = if alea.leger { 1 } else { alea.entre(3, 9) };
            wav(notes, alea)
        }
        "vtf" => vtf(chemin.ends_with("_n.vtf"), alea),
        "mdl" => mdl(chemin, alea),
        "vvd" => alea.octets(b"IDSV", taille),
        "bsp" => alea.octets(b"VBSP", 40_000),
        _ => alea.octets(b"", taille),
    }
}

// ─── Noms et versions ────────────────────────────────────────────────────────────────────────────

pub(super) fn chemins(genre: Genre, nom: &str, combien: usize) -> Vec<String> {
    let lot = nom.to_ascii_lowercase().replace(['-', ' '], "_");
    let modele = |i: usize| match i % 8 {
        r if r < 5 => {
            let fin = ["mdl", "vvd", "phy", "dx90.vtx", "dx80.vtx"][r];
            format!("models/{lot}/objet_{:02}.{fin}", i / 8)
        }
        r => {
            let fin = ["_d.vmt", "_d.vtf", "_n.vtf"][r - 5];
            format!("materials/models/{lot}/objet_{:02}{fin}", i / 8)
        }
    };
    (0..combien)
        .map(|i| match genre {
            Genre::Carte if i == 0 => format!("maps/{lot}.bsp"),
            Genre::Carte => format!("materials/maps/{lot}/ciel_{i:02}.vtf"),
            Genre::Modeles => modele(i),
            Genre::Animations => format!("models/anims/{lot}_{i:02}.mdl"),
            Genre::Materiaux => {
                let fin = ["vmt", "vtf"][i % 2];
                format!("materials/{lot}/surface_{:02}.{fin}", i / 2)
            }
            Genre::Particules if i % 3 == 0 => format!("particles/{lot}_{i:02}.pcf"),
            Genre::Particules => {
                let fin = ["vmt", "vtf"][i % 3 - 1];
                format!("materials/particle/{lot}_{:02}.{fin}", i / 3)
            }
            Genre::Sons => format!("sound/{lot}/piste_{i:02}.wav"),
            Genre::Interface if i % 5 == 4 => format!("resource/fonts/{lot}_{:02}.ttf", i / 5),
            Genre::Interface => format!("materials/{lot}/icone_{i:02}.png"),
            Genre::Armes if i < 3 => format!("sound/weapons/{lot}/coup_{i:02}.wav"),
            Genre::Armes => modele(i - 3),
        })
        .collect()
}

pub(super) fn faire_evoluer(
    fichiers: &mut Fichiers,
    suffixe: &str,
    alea: &mut Alea,
) -> Option<String> {
    let noms: Vec<String> = fichiers.keys().cloned().collect();
    let premier = noms
        .get(alea.entre(0, noms.len().max(1) as u64 - 1) as usize)?
        .clone();
    let second = noms
        .get(alea.entre(0, noms.len() as u64 - 1) as usize)?
        .clone();
    for nom in [&premier, &second] {
        let neuf = contenu(nom, alea);
        fichiers.insert(nom.clone(), neuf);
    }
    let (tige, fin) = premier.split_once('.')?;
    let ajout = format!("{tige}_{suffixe}.{fin}");
    let neuf = contenu(&ajout, alea);
    fichiers.insert(ajout, neuf);
    Some(premier)
}

pub(super) fn differences(avant: Option<&Fichiers>, apres: &Fichiers) -> (u32, u32, u32) {
    let vide = Fichiers::new();
    let avant = avant.unwrap_or(&vide);
    let ajoutes = apres.keys().filter(|c| !avant.contains_key(*c)).count();
    let modifies = apres
        .iter()
        .filter(|(c, o)| avant.get(*c).is_some_and(|a| a != *o))
        .count();
    let supprimes = avant.keys().filter(|c| !apres.contains_key(*c)).count();
    (ajoutes as u32, modifies as u32, supprimes as u32)
}

pub(super) fn wav(notes: u64, alea: &mut Alea) -> Vec<u8> {
    const FREQUENCE: u32 = 8_000;
    let mut sons: Vec<u8> = Vec::new();
    for _ in 0..notes {
        let (periode, fort) = (alea.entre(12, 60), alea.entre(10, 100) as i64);
        let duree = alea.entre(1_000, 3_000) as i64;
        sons.extend((0..duree).map(|i| {
            let ampleur = fort * (duree - i) / duree;
            let haut = (i as u64 / periode).is_multiple_of(2);
            (128 + if haut { ampleur } else { -ampleur }) as u8
        }));
    }
    let mut f = Vec::new();
    f.extend(b"RIFF");
    f.extend((36 + sons.len() as u32).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend([1u8, 0, 1, 0]);
    f.extend(FREQUENCE.to_le_bytes());
    f.extend(FREQUENCE.to_le_bytes());
    f.extend([1u8, 0, 8, 0]);
    f.extend(b"data");
    f.extend((sons.len() as u32).to_le_bytes());
    f.extend(sons);
    f
}

fn vtf(relief: bool, alea: &mut Alea) -> Vec<u8> {
    const DXT5: u32 = 15;
    let cote: u16 = if alea.leger { 32 } else { 128 };
    let en_565 = |[r, v, b]: [u8; 3]| {
        (u16::from(r) >> 3 << 11 | u16::from(v) >> 2 << 5 | u16::from(b) >> 3).to_le_bytes()
    };
    let teintes = match relief {
        true => [[128, 128, 255]; 2],
        false => [teinte(alea), teinte(alea)],
    };
    let carreau = alea.entre(2, 6) as u16;
    let mut f = b"VTF\0".to_vec();
    for n in [7u32, 2, 80] {
        f.extend(n.to_le_bytes());
    }
    f.extend(cote.to_le_bytes());
    f.extend(cote.to_le_bytes());
    f.extend(0x300u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.resize(52, 0);
    f.extend(DXT5.to_le_bytes());
    f.push(1);
    f.extend(u32::MAX.to_le_bytes());
    f.resize(63, 0);
    f.extend(1u16.to_le_bytes());
    f.resize(80, 0);
    for y in 0..cote / 4 {
        for x in 0..cote / 4 {
            let clair = (x / carreau + y / carreau).is_multiple_of(2);
            f.extend([255, 255, 0, 0, 0, 0, 0, 0]);
            f.extend(en_565(teintes[usize::from(clair)]));
            f.extend(en_565(teintes[usize::from(!clair)]));
            f.extend([0, 0, 0, 0xaa]);
        }
    }
    f
}

fn mdl(chemin: &str, alea: &mut Alea) -> Vec<u8> {
    const ENTETE: usize = 408;
    const MATERIAU: usize = 64;
    let tige = chemin.trim_end_matches(".mdl");
    let (dossier, nom) = tige.rsplit_once('/').unwrap_or(("models", tige));
    let noms = [format!("{nom}_d"), "debugwhite".to_owned()];
    let dossiers = [format!("{dossier}/"), "models/debug/".to_owned()];
    let table_des_dossiers = ENTETE + noms.len() * MATERIAU;
    let mut f = b"IDST".to_vec();
    f.extend(48u32.to_le_bytes());
    f.resize(table_des_dossiers + dossiers.len() * 4, 0);
    let poser = |f: &mut Vec<u8>, position: usize, n: usize| {
        f[position..position + 4].copy_from_slice(&(n as u32).to_le_bytes());
    };
    for (position, n) in [
        (204, noms.len()),
        (208, ENTETE),
        (212, dossiers.len()),
        (216, table_des_dossiers),
    ] {
        poser(&mut f, position, n);
    }
    for (rang, nom) in noms.iter().enumerate() {
        let (structure, ici) = (ENTETE + rang * MATERIAU, f.len());
        poser(&mut f, structure, ici - structure);
        f.extend(nom.as_bytes());
        f.push(0);
    }
    for (rang, dossier) in dossiers.iter().enumerate() {
        let ici = f.len();
        poser(&mut f, table_des_dossiers + rang * 4, ici);
        f.extend(dossier.as_bytes());
        f.push(0);
    }
    let taille = f.len() as u64 + alea.entre(400, 6_000);
    let mut f = alea.octets(&f, taille);
    let taille = f.len();
    poser(&mut f, 76, taille);
    f
}

fn png(cote: u32, couleur: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut lignes = Vec::new();
    for y in 0..cote {
        lignes.push(0);
        for x in 0..cote {
            lignes.extend(couleur(x, y));
        }
    }
    let (mut a, mut b) = (1u32, 0u32);
    for o in &lignes {
        a = (a + u32::from(*o)) % 65_521;
        b = (b + a) % 65_521;
    }
    let taille = lignes.len() as u16;
    let mut zlib = vec![0x78, 0x01, 0x01];
    zlib.extend(taille.to_le_bytes());
    zlib.extend((!taille).to_le_bytes());
    zlib.extend(&lignes);
    zlib.extend((b << 16 | a).to_be_bytes());

    let mut entete = Vec::new();
    entete.extend(cote.to_be_bytes());
    entete.extend(cote.to_be_bytes());
    entete.extend([8, 2, 0, 0, 0]);
    let mut f = b"\x89PNG\r\n\x1a\n".to_vec();
    for (nom, donnees) in [(b"IHDR", &entete), (b"IDAT", &zlib), (b"IEND", &Vec::new())] {
        f.extend((donnees.len() as u32).to_be_bytes());
        let corps = [nom.as_slice(), donnees].concat();
        f.extend(&corps);
        f.extend(crc32fast::hash(&corps).to_be_bytes());
    }
    f
}

fn teinte(alea: &mut Alea) -> [u8; 3] {
    [0; 3].map(|_| alea.entre(40, 210) as u8)
}

fn icone(alea: &mut Alea) -> Vec<u8> {
    let couleur = teinte(alea);
    png(48, |x, y| {
        couleur.map(|c| c.saturating_add(((x + y) / 3) as u8))
    })
}

pub(super) fn vignette(alea: &mut Alea) -> Vec<u8> {
    const COTE: u32 = 128;
    let (haut, bas) = (teinte(alea), teinte(alea));
    let (cx, cy) = (alea.entre(36, 92) as i64, alea.entre(36, 92) as i64);
    let rayon = alea.entre(18, 34) as i64;
    png(COTE, |x, y| {
        let (dx, dy) = (i64::from(x) - cx, i64::from(y) - cy);
        let clair = if dx * dx + dy * dy < rayon * rayon {
            45
        } else {
            0
        };
        [0, 1, 2].map(|i| {
            let melange = u32::from(haut[i]) * (COTE - y) + u32::from(bas[i]) * y;
            ((melange / COTE) as u8).saturating_add(clair)
        })
    })
}

// ─── Archive ─────────────────────────────────────────────────────────────────────────────────────

pub(super) fn gma(titre: &str, auteur: &str, date: u64, fichiers: &Fichiers) -> Vec<u8> {
    let mut f = b"GMAD\x03".to_vec();
    f.extend(0u64.to_le_bytes());
    f.extend(date.to_le_bytes());
    f.push(0);
    for texte in [
        titre,
        r#"{"description":"","type":"ServerContent","tags":[]}"#,
        auteur,
    ] {
        f.extend(texte.as_bytes());
        f.push(0);
    }
    f.extend(1i32.to_le_bytes());
    for (rang, (chemin, octets)) in fichiers.iter().enumerate() {
        f.extend((rang as u32 + 1).to_le_bytes());
        f.extend(chemin.as_bytes());
        f.push(0);
        f.extend((octets.len() as i64).to_le_bytes());
        f.extend(crc32fast::hash(octets).to_le_bytes());
    }
    f.extend(0u32.to_le_bytes());
    for octets in fichiers.values() {
        f.extend(octets);
    }
    let crc = crc32fast::hash(&f);
    f.extend(crc.to_le_bytes());
    f
}
