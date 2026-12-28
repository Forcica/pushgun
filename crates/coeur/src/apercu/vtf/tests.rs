use super::pixels::rouge_565;
use super::*;
use crate::essais::Hasard;

struct Modele {
    mineure: u32,
    cotes: (u16, u16),
    format: u32,
    niveaux: u8,
    drapeaux: u32,
}

fn texture(t: &Modele, remplir: impl Fn(usize) -> Vec<u8>) -> Vec<u8> {
    let taille: u32 = if t.mineure >= 3 { 80 + 8 } else { 80 };
    let mut o = b"VTF\0".to_vec();
    o.extend(7u32.to_le_bytes());
    o.extend(t.mineure.to_le_bytes());
    o.extend(taille.to_le_bytes());
    o.extend(t.cotes.0.to_le_bytes());
    o.extend(t.cotes.1.to_le_bytes());
    o.extend(t.drapeaux.to_le_bytes());
    o.extend(1u16.to_le_bytes());
    o.resize(52, 0);
    o.extend(t.format.to_le_bytes());
    o.push(t.niveaux);
    o.extend(13u32.to_le_bytes());
    o.extend([4, 4]);
    o.extend(1u16.to_le_bytes());
    o.resize(taille as usize, 0);
    if t.mineure >= 3 {
        o[68] = 1;
        o[80..84].copy_from_slice(&[0x30, 0, 0, 0]);
        o[84..88].copy_from_slice(&(taille + 8).to_le_bytes());
    }
    o.extend([0xee; 8]);
    let faces = if t.drapeaux & CARTE_ENVIRONNEMENT == 0 {
        1
    } else {
        6
    };
    for niveau in (0..t.niveaux as usize).rev() {
        let format = Format::de(t.format).unwrap_or(Format::Rgba8888);
        let (l, h) = (t.cotes.0 as usize >> niveau, t.cotes.1 as usize >> niveau);
        let octets = format.taille(l.max(1), h.max(1));
        let motif = remplir(niveau);
        for _ in 0..faces {
            o.extend(motif.iter().copied().cycle().take(octets));
        }
    }
    o
}

fn simple(format: u32, cotes: (u16, u16), bloc: &[u8]) -> Option<(RgbaImage, u32, u32)> {
    let t = Modele {
        mineure: 2,
        cotes,
        format,
        niveaux: 1,
        drapeaux: 0,
    };
    decoder(&texture(&t, |_| bloc.to_vec()), 1024, true)
}

#[test]
fn couleurs_de_chaque_format() {
    let rouge = |format, bloc: &[u8]| {
        let (image, ..) = simple(format, (4, 4), bloc).unwrap();
        image.get_pixel(3, 3).0
    };
    assert_eq!(rouge(0, &[200, 1, 2, 9]), [200, 1, 2, 9]);
    assert_eq!(rouge(1, &[9, 2, 1, 200]), [200, 1, 2, 9]);
    assert_eq!(rouge(2, &[200, 1, 2]), [200, 1, 2, 255]);
    assert_eq!(rouge(3, &[2, 1, 200]), [200, 1, 2, 255]);
    assert_eq!(rouge(5, &[7]), [7, 7, 7, 255]);
    assert_eq!(rouge(6, &[7, 8]), [7, 7, 7, 8]);
    assert_eq!(rouge(8, &[8]), [255, 255, 255, 8]);
    assert_eq!(rouge(11, &[9, 200, 1, 2]), [200, 1, 2, 9]);
    assert_eq!(rouge(12, &[2, 1, 200, 9]), [200, 1, 2, 9]);
    assert_eq!(rouge(16, &[2, 1, 200, 9]), [200, 1, 2, 255]);
    assert_eq!(rouge(17, &0xf800u16.to_le_bytes()), [255, 0, 0, 255]);
    assert_eq!(rouge(4, &0x001fu16.to_le_bytes()), [255, 0, 0, 255]);
    assert_eq!(rouge(18, &0x7c00u16.to_le_bytes()), [255, 0, 0, 255]);
    assert_eq!(rouge(21, &0x7c00u16.to_le_bytes()), [255, 0, 0, 0]);
    assert_eq!(rouge(19, &0x8f00u16.to_le_bytes()), [255, 0, 0, 136]);
    assert_eq!(rouge(24, &[0, 0x3c, 0, 0, 0, 0, 0, 0x3c]), [255, 0, 0, 255]);
    assert_eq!(rouge(25, &[0, 200, 0, 1, 0, 2, 0, 9]), [200, 1, 2, 9]);
    let dxt1 = [0x00, 0xf8, 0x1f, 0x00, 0xaa, 0xaa, 0xaa, 0xaa];
    assert_eq!(rouge(13, &dxt1), [170, 0, 85, 255]);
    let transparent = [0x1f, 0x00, 0x00, 0xf8, 0xff, 0xff, 0xff, 0xff];
    assert_eq!(rouge(20, &transparent), [0, 0, 0, 0]);
    let dxt3 = [&[0x88; 8][..], &dxt1].concat();
    assert_eq!(rouge(14, &dxt3), [170, 0, 85, 136]);
    let dxt5 = [&[255, 0, 0, 0, 0, 0, 0, 0][..], &dxt1].concat();
    assert_eq!(rouge(15, &dxt5), [170, 0, 85, 255]);
}

#[test]
fn formats_non_decodes() {
    for (numero, nom, decode) in [
        (0, "RGBA8888", true),
        (7, "P8", false),
        (13, "DXT1", true),
        (14, "DXT3", true),
        (15, "DXT5", true),
        (20, "DXT1", true),
        (26, "UVLX8888", true),
        (29, "RGBA32323232F", false),
        (34, "VTF 34", false),
        (u32::MAX, "VTF 4294967295", false),
    ] {
        let t = Modele {
            mineure: 2,
            cotes: (64, 32),
            format: numero,
            niveaux: 1,
            drapeaux: 0,
        };
        let octets = texture(&t, |_| vec![0; 16]);
        let lue = lire(&octets, 1024, false).unwrap();
        assert_eq!((lue.format.as_str(), lue.image.is_some()), (nom, decode));
        assert_eq!((lue.largeur, lue.hauteur), (64, 32));
    }
    let mut sans_taille = vec![0u8; 80];
    sans_taille[..8].copy_from_slice(b"VTF\0\x07\0\0\0");
    sans_taille[52] = 34;
    assert!(lire(&sans_taille, 1024, false).is_none());
    assert!(lire(&sans_taille[..53], 1024, false).is_none());
}

#[test]
fn choisit_le_niveau_et_reduit() {
    for mineure in [1, 2, 3, 5] {
        let t = Modele {
            mineure,
            cotes: (2048, 1024),
            format: 0,
            niveaux: 12,
            drapeaux: 0,
        };
        let octets = texture(&t, |niveau| vec![niveau as u8, 0, 0, 255]);
        let (image, l, h) = decoder(&octets, 1024, false).unwrap();
        assert_eq!(
            (image.width(), image.height(), l, h),
            (1024, 512, 2048, 1024)
        );
        assert_eq!(image.get_pixel(0, 0).0, [1, 0, 0, 255], "7.{mineure}");
    }
    for (cotes, attendu) in [
        ((2048, 2048), (1024, 1024)),
        ((1500, 10), (750, 5)),
        ((1030, 3), (515, 1)),
    ] {
        let (image, ..) = simple(12, cotes, &[0, 0, 100, 255]).unwrap();
        assert_eq!((image.width(), image.height()), attendu);
        assert!(image.pixels().all(|p| p.0 == [100, 0, 0, 255]));
    }
    let t = Modele {
        mineure: 5,
        cotes: (64, 64),
        format: 13,
        niveaux: 7,
        drapeaux: CARTE_ENVIRONNEMENT,
    };
    let octets = texture(&t, |n| {
        if n == 0 {
            vec![0, 0xf8, 0, 0, 0, 0, 0, 0]
        } else {
            vec![0; 8]
        }
    });
    assert_eq!(
        decoder(&octets, 1024, true).unwrap().0.get_pixel(0, 0).0,
        [255, 0, 0, 255]
    );
    let (image, ..) = simple(13, (5, 7), &[0, 0xf8, 0, 0, 0, 0, 0, 0]).unwrap();
    assert_eq!((image.width(), image.height()), (5, 7));
}

#[test]
fn petite_image_sans_tout_lire() {
    for (cotes, niveaux, format, lue) in [
        ((2048, 2048), 12, 15, (128, 128)),
        ((1024, 512), 11, 13, (256, 128)),
        ((512, 512), 1, 13, (512, 512)),
        ((64, 64), 7, 0, (64, 64)),
        ((4096, 32), 13, 13, (4096, 32)),
    ] {
        for mineure in [2, 4] {
            let t = Modele {
                mineure,
                cotes,
                format,
                niveaux,
                drapeaux: 0,
            };
            let octets = texture(&t, |n| match format {
                0 => vec![n as u8 * 10, 0, 0, 255],
                13 => vec![0, n as u8 * 8, 0, 0, 0, 0, 0, 0],
                _ => [vec![255; 8], vec![0, n as u8 * 8, 0, 0, 0, 0, 0, 0]].concat(),
            });
            let mut demande = None;
            let entete = &octets[..ENTETE.min(octets.len())];
            let image = petite(entete, 80, false, usize::MAX, |position, taille| {
                demande = Some(taille);
                let position = position as usize;
                octets.get(position..position + taille).map(<[u8]>::to_vec)
            });
            let image = image.unwrap();
            let (l, h) = lue;
            let format = Format::de(format).unwrap();
            assert_eq!(demande, Some(format.taille(l, h)), "{cotes:?}");
            let niveau = (cotes.0 as usize / l).ilog2() as u8;
            let rouge = match format {
                Format::Rgba8888 => niveau * 10,
                _ => rouge_565(u16::from(niveau) << 11)[0],
            };
            assert!(image.pixels().all(|p| p.0[0] == rouge), "{cotes:?}");
            let petit = image.width().min(image.height()) as usize;
            assert!(
                petit >= 80.min(l.min(h)) && petit < 320,
                "{cotes:?} : {petit}"
            );
            assert!(petite(entete, 80, false, 100, |_, _| panic!()).is_none());
            assert!(petite(entete, 80, false, usize::MAX, |_, _| None).is_none());
            let courte = petite(entete, 80, false, usize::MAX, |_, n| Some(vec![0; n - 1]));
            assert!(courte.is_none());
        }
    }
}

#[test]
fn abimee_sans_panique() {
    let mut hasard = Hasard::nouveau(5);
    for format in [0, 13, 15, 24] {
        for mineure in [2, 4] {
            let t = Modele {
                mineure,
                cotes: (32, 16),
                format,
                niveaux: 6,
                drapeaux: 0,
            };
            let bonne = texture(&t, |_| vec![1, 2, 3, 4, 5]);
            assert!(decoder(&bonne, 1024, true).is_some());
            for coupe in 0..bonne.len() {
                assert!(decoder(&bonne[..coupe], 1024, true).is_none());
            }
            for _ in 0..1_000 {
                let mut octets = bonne.clone();
                for _ in 0..=hasard.sous(3) {
                    let rang = hasard.sous(90) as usize;
                    octets[rang] = hasard.suivant() as u8;
                }
                let _ = decoder(&octets, 1024, true);
                let entete = &octets[..ENTETE.min(octets.len())];
                let _ = petite(entete, 80, true, 1 << 20, |_, n| Some(vec![7; n]));
            }
        }
    }
}
