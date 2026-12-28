use coeur::apercu::son::{lire, POINTS};

fn fichiers() -> Vec<(String, Vec<u8>)> {
    let dossier = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sons");
    let mut trouves: Vec<_> = std::fs::read_dir(dossier)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|c| {
            (
                c.file_name().unwrap().to_str().unwrap().to_owned(),
                std::fs::read(&c).unwrap(),
            )
        })
        .collect();
    trouves.sort();
    assert_eq!(trouves.len(), 6);
    trouves
}

fn extension(nom: &str) -> &str {
    nom.rsplit_once('.').unwrap().1
}

#[test]
fn chaque_format() {
    for (nom, octets) in fichiers() {
        let son = lire(octets, extension(&nom));
        let duree = son.duree.unwrap_or_else(|| panic!("{nom}"));
        let marge = if nom == "adpcm.wav" { 0.18 } else { 0.08 };
        assert!((duree - 1.5).abs() < marge, "{nom} {duree}");
        assert!([8_000, 11_025, 44_100].contains(&son.frequence.unwrap()));
        let onde = son.onde.unwrap();
        assert_eq!(onde.len(), POINTS);
        let (debut, milieu, fin) = (onde[2], onde[POINTS / 2], onde[POINTS - 7]);
        assert!(
            debut < 0.15 && (0.35..0.65).contains(&milieu),
            "{nom} {onde:?}"
        );
        assert!(fin > 0.8, "{nom} {onde:?}");
        assert!(onde.contains(&1.0));
    }
}

#[test]
fn abimes_sans_panique() {
    let tours: u64 = std::env::var("TOURS").map_or(60, |t| t.parse().unwrap());
    let mut graine = 0x2545_f491_4f6c_dd1d_u64;
    let mut hasard = |limite: usize| {
        graine ^= graine << 13;
        graine ^= graine >> 7;
        graine ^= graine << 17;
        (graine >> 16) as usize % limite
    };
    for (nom, bon) in fichiers() {
        for tour in 0..tours {
            let mut octets = bon.clone();
            if tour % 5 == 0 {
                octets.truncate(hasard(bon.len()));
            }
            for _ in 0..=hasard(12) {
                let zone = if tour % 2 == 0 { 400 } else { octets.len() };
                let zone = zone.min(octets.len());
                if zone > 0 {
                    let rang = hasard(zone);
                    octets[rang] = hasard(256) as u8;
                }
            }
            let son = lire(octets, extension(&nom));
            assert!(son.duree.is_none_or(|d| d.is_finite() && d > 0.0));
            if let Some(onde) = son.onde {
                assert!(onde.len() == POINTS && onde.iter().all(|p| (0.0..=1.0).contains(p)));
            }
        }
    }
}
