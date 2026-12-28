mod formats;
mod pixels;
#[cfg(test)]
mod tests;

use formats::{nom_du_format, Format};
use image::RgbaImage;
use pixels::decoder_bloc;

const COTE_ACCEPTE: usize = 16_384;
const CARTE_ENVIRONNEMENT: u32 = 0x4000;
const RESSOURCE_IMAGE: [u8; 3] = [0x30, 0, 0];

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug)]
pub struct Texture {
    pub image: Option<RgbaImage>,
    pub largeur: u32,
    pub hauteur: u32,
    pub format: String,
}

struct Lecteur<'a>(&'a [u8]);

impl Lecteur<'_> {
    fn u8(&self, position: usize) -> Option<usize> {
        self.0.get(position).map(|&o| usize::from(o))
    }

    fn u16(&self, position: usize) -> Option<usize> {
        let octets = self.0.get(position..position.checked_add(2)?)?;
        Some(usize::from(u16::from_le_bytes(octets.try_into().ok()?)))
    }

    fn u32(&self, position: usize) -> Option<u32> {
        let octets = self.0.get(position..position.checked_add(4)?)?;
        Some(u32::from_le_bytes(octets.try_into().ok()?))
    }
}

// ─── Lecture ─────────────────────────────────────────────────────────────────────────────────────

pub fn lire(octets: &[u8], cote_max: u32, alpha: bool) -> Option<Texture> {
    let entete = Lecteur(octets);
    if octets.get(..4)? != b"VTF\0" || entete.u32(4)? != 7 {
        return None;
    }
    let numero = entete.u32(52)?;
    let format = nom_du_format(numero);
    if Format::de(numero).is_some() {
        let (image, largeur, hauteur) = decoder(octets, cote_max, alpha)?;
        return Some(Texture {
            image: Some(image),
            largeur,
            hauteur,
            format,
        });
    }
    let valide = 1..=COTE_ACCEPTE;
    let (largeur, hauteur) = (entete.u16(16)?, entete.u16(18)?);
    (valide.contains(&largeur) && valide.contains(&hauteur)).then_some(Texture {
        image: None,
        largeur: largeur as u32,
        hauteur: hauteur as u32,
        format,
    })
}

fn decoder(octets: &[u8], cote_max: u32, alpha: bool) -> Option<(RgbaImage, u32, u32)> {
    let cote_max = cote_max as usize;
    let plan = prevoir(octets, Voulu::AuPlus(cote_max))?;
    let pixels = octets.get(plan.position..plan.position.checked_add(plan.octets)?)?;
    let (l, h) = plan.cotes;
    let image = reduire(pixels, plan.format, l, h, cote_max, alpha)?;
    let (largeur, hauteur) = plan.origine;
    Some((image, largeur as u32, hauteur as u32))
}

pub const ENTETE: usize = 512;

pub fn petite(
    entete: &[u8],
    cote: u32,
    alpha: bool,
    octets_max: usize,
    lire: impl FnOnce(u64, usize) -> Option<Vec<u8>>,
) -> Option<RgbaImage> {
    let cote = cote.max(1) as usize;
    let plan = prevoir(entete, Voulu::AuMoins(cote))?;
    if plan.octets > octets_max {
        return None;
    }
    let pixels = lire(plan.position as u64, plan.octets)?;
    let (l, h) = plan.cotes;
    let cote_max = (l.max(h) * 2 * cote).div_ceil(l.min(h));
    reduire(
        pixels.get(..plan.octets)?,
        plan.format,
        l,
        h,
        cote_max,
        alpha,
    )
}

// ─── En-tête ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Voulu {
    AuPlus(usize),
    AuMoins(usize),
}

struct Plan {
    format: Format,
    origine: (usize, usize),
    cotes: (usize, usize),
    position: usize,
    octets: usize,
}

fn prevoir(octets: &[u8], voulu: Voulu) -> Option<Plan> {
    let entete = Lecteur(octets);
    if octets.get(..4)? != b"VTF\0" || entete.u32(4)? != 7 {
        return None;
    }
    let mineure = entete.u32(8)?;
    let taille_entete = entete.u32(12)? as usize;
    let (largeur, hauteur) = (entete.u16(16)?, entete.u16(18)?);
    let drapeaux = entete.u32(20)?;
    let images = entete.u16(24)?.max(1);
    let premiere = entete.u16(26)?;
    let format = Format::de(entete.u32(52)?)?;
    let niveaux = entete.u8(56)?.clamp(1, 16);
    let profondeur = if mineure >= 2 {
        entete.u16(63)?.max(1)
    } else {
        1
    };
    let valide = 1..=COTE_ACCEPTE;
    if !valide.contains(&largeur) || !valide.contains(&hauteur) || profondeur > 1024 {
        return None;
    }

    let debut = match ressource_image(&entete, mineure, taille_entete) {
        Some(position) => position,
        None => {
            let vignette = match Format::de(entete.u32(57)?) {
                Some(format) => format.taille(entete.u8(61)?, entete.u8(62)?),
                None => 0,
            };
            taille_entete.checked_add(vignette)?
        }
    };
    let dimensions = |niveau: usize| {
        let reduire = |cote: usize| (cote >> niveau).max(1);
        (reduire(largeur), reduire(hauteur), reduire(profondeur))
    };
    let octets_du_niveau = |niveau: usize| {
        let (l, h, p) = dimensions(niveau);
        format.taille(l, h) * p * images
    };
    let faces = if drapeaux & CARTE_ENVIRONNEMENT == 0 {
        1
    } else if mineure < 5 && premiere != 0xffff {
        7
    } else {
        6
    };
    let voulu = match voulu {
        Voulu::AuPlus(cote) => (0..niveaux)
            .find(|&n| {
                let (l, h, _) = dimensions(n);
                l.max(h) <= cote
            })
            .unwrap_or(niveaux - 1),
        Voulu::AuMoins(cote) => (0..niveaux)
            .rfind(|&n| {
                let (l, h, _) = dimensions(n);
                l.min(h) >= cote
            })
            .unwrap_or(0),
    };
    let avant: usize = (voulu + 1..niveaux).map(octets_du_niveau).sum();
    let position = debut.checked_add(avant.checked_mul(faces)?)?;
    let (l, h, _) = dimensions(voulu);
    Some(Plan {
        format,
        origine: (largeur, hauteur),
        cotes: (l, h),
        position,
        octets: format.taille(l, h),
    })
}

fn ressource_image(entete: &Lecteur, mineure: u32, taille_entete: usize) -> Option<usize> {
    if mineure < 3 {
        return None;
    }
    let nombre = (entete.u32(68)? as usize).min(taille_entete / 8).min(32);
    (0..nombre).map(|n| 80 + n * 8).find_map(|position| {
        let marque = entete.0.get(position..position + 3)?;
        (marque == RESSOURCE_IMAGE)
            .then(|| entete.u32(position + 4))?
            .map(|p| p as usize)
    })
}

// ─── Réduction ───────────────────────────────────────────────────────────────────────────────────

fn reduire(
    pixels: &[u8],
    format: Format,
    largeur: usize,
    hauteur: usize,
    cote_max: usize,
    alpha: bool,
) -> Option<RgbaImage> {
    let pas = largeur.max(hauteur).div_ceil(cote_max.max(1)).max(1);
    let (l, h) = ((largeur / pas).max(1), (hauteur / pas).max(1));
    let (cote, octets_bloc) = format.bloc();
    let blocs = largeur.div_ceil(cote);
    let mut sommes = vec![[0u32; 5]; l];
    let mut sortie = Vec::with_capacity(l * h * 4);
    let mut bande = vec![[0u8; 4]; blocs * cote * cote];
    for (rang, ligne_de_blocs) in pixels.chunks_exact(blocs * octets_bloc).enumerate() {
        for (n, bloc) in ligne_de_blocs.chunks_exact(octets_bloc).enumerate() {
            let decode = decoder_bloc(format, bloc);
            for y in 0..cote {
                let vers = (y * blocs + n) * cote;
                bande[vers..vers + cote].copy_from_slice(&decode[y * 4..y * 4 + cote]);
            }
        }
        for y in 0..cote.min(hauteur - rang * cote) {
            let ligne = &bande[y * blocs * cote..][..largeur];
            for (x, pixel) in ligne.iter().enumerate() {
                let Some(somme) = sommes.get_mut(x / pas) else {
                    break;
                };
                for (total, valeur) in somme.iter_mut().zip(pixel) {
                    *total += u32::from(*valeur);
                }
                somme[4] += 1;
            }
            let faites = rang * cote + y + 1;
            if (faites % pas == 0 || faites == hauteur) && sortie.len() < l * h * 4 {
                for somme in &mut sommes {
                    let nombre = somme[4].max(1);
                    let [r, v, b, a] = [0, 1, 2, 3].map(|c| (somme[c] / nombre) as u8);
                    sortie.extend([r, v, b, if alpha { a } else { 255 }]);
                    *somme = [0; 5];
                }
            }
        }
    }
    RgbaImage::from_raw(l as u32, h as u32, sortie)
}
