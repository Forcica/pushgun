use crate::garde;
use std::io::Cursor;
use std::time::{Duration, Instant};
use symphonia::core::audio::{AudioBufferRef, SampleBuffer};
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub const POINTS: usize = 56;
const PATIENCE: Duration = Duration::from_secs(4);
const PAS: usize = 512;

#[derive(Debug, Clone, PartialEq)]
pub struct Son {
    pub format: &'static str,
    pub duree: Option<f64>,
    pub frequence: Option<u32>,
    pub onde: Option<Vec<f32>>,
}

pub fn lire(octets: Vec<u8>, extension: &str) -> Son {
    let format = match extension {
        "wav" => "WAV",
        "mp3" => "MP3",
        _ => "OGG",
    };
    garde::essayer(|| analyser(octets, extension, format)).unwrap_or(Son {
        format,
        duree: None,
        frequence: None,
        onde: None,
    })
}

fn analyser(octets: Vec<u8>, extension: &str, format: &'static str) -> Option<Son> {
    let debut = Instant::now();
    let flux = MediaSourceStream::new(Box::new(Cursor::new(octets)), Default::default());
    let mut indice = Hint::new();
    indice.with_extension(extension);
    let options = FormatOptions {
        enable_gapless: true,
        ..FormatOptions::default()
    };
    let mut lecteur = symphonia::default::get_probe()
        .format(&indice, flux, &options, &MetadataOptions::default())
        .ok()?
        .format;
    let piste = lecteur
        .tracks()
        .iter()
        .find(|p| p.codec_params.codec != CODEC_TYPE_NULL)?;
    let (id, parametres) = (piste.id, piste.codec_params.clone());
    let mut decodeur = symphonia::default::get_codecs()
        .make(&parametres, &DecoderOptions::default())
        .ok()?;
    let mut mesure = Mesure::default();
    let mut frequence = parametres.sample_rate;
    let mut fini = true;
    loop {
        if debut.elapsed() > PATIENCE {
            fini = false;
            break;
        }
        let paquet = match lecteur.next_packet() {
            Ok(paquet) => paquet,
            Err(_) => break,
        };
        if paquet.track_id() != id {
            continue;
        }
        match decodeur.decode(&paquet) {
            Ok(son) => {
                frequence = Some(son.spec().rate);
                mesure.ajouter(son);
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    let frequence = frequence.filter(|f| *f > 0)?;
    let annonces = parametres.n_frames.filter(|_| !fini);
    let duree = annonces.unwrap_or(mesure.nombre) as f64 / f64::from(frequence);
    Some(Son {
        format,
        duree: (duree > 0.0).then_some(duree),
        frequence: Some(frequence),
        onde: mesure.onde().filter(|_| fini),
    })
}

#[derive(Default)]
struct Mesure {
    sommets: Vec<f32>,
    en_cours: f32,
    nombre: u64,
    tampon: Option<SampleBuffer<f32>>,
}

impl Mesure {
    fn ajouter(&mut self, son: AudioBufferRef) {
        let canaux = son.spec().channels.count().max(1);
        let place = son.capacity() as u64;
        let assez = |t: &SampleBuffer<f32>| t.capacity() >= place as usize * canaux;
        let tampon = match &mut self.tampon {
            Some(tampon) if assez(tampon) => tampon,
            vide => vide.insert(SampleBuffer::new(place, *son.spec())),
        };
        tampon.copy_interleaved_ref(son);
        for instant in tampon.samples().chunks_exact(canaux) {
            for valeur in instant.iter().filter(|v| v.is_finite()) {
                self.en_cours = self.en_cours.max(valeur.abs());
            }
            self.nombre += 1;
            if self.nombre.is_multiple_of(PAS as u64) {
                self.sommets.push(std::mem::take(&mut self.en_cours));
            }
        }
    }

    fn onde(mut self) -> Option<Vec<f32>> {
        if !self.nombre.is_multiple_of(PAS as u64) {
            self.sommets.push(self.en_cours);
        }
        let nombre = self.sommets.len();
        if nombre == 0 {
            return None;
        }
        let points = (0..POINTS).map(|point| {
            let debut = point * nombre / POINTS;
            let fin = ((point + 1) * nombre / POINTS).max(debut + 1);
            self.sommets[debut..fin].iter().copied().fold(0.0, f32::max)
        });
        let points: Vec<f32> = points.collect();
        let fort = points.iter().copied().fold(0.0, f32::max);
        Some(match fort > 0.0 {
            true => points.iter().map(|p| p / fort).collect(),
            false => points,
        })
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{wav, Hasard};

    #[test]
    fn duree_frequence_et_onde() {
        let echantillon = |n: usize| match n {
            0..22_050 => 0,
            _ => ((n - 22_050) / 2) as i16 * if n.is_multiple_of(2) { 1 } else { -1 },
        };
        let octets = wav(22_050, 1, (0..44_100).map(echantillon));
        let son = lire(octets, "wav");
        assert_eq!((son.format, son.frequence), ("WAV", Some(22_050)));
        assert!((son.duree.unwrap() - 2.0).abs() < 0.001, "{son:?}");
        let onde = son.onde.unwrap();
        assert_eq!(onde.len(), POINTS);
        assert!(onde[..27].iter().all(|p| *p < 0.01));
        assert!(onde[29..].windows(2).all(|p| p[0] <= p[1]));
        assert_eq!(onde[POINTS - 1], 1.0);
    }

    #[test]
    fn cas_limites() {
        let silence = lire(wav(8_000, 2, (0..32_000).map(|_| 0)), "wav");
        assert_eq!(silence.duree, Some(2.0));
        assert_eq!(silence.onde, Some(vec![0.0; POINTS]));
        let court = lire(wav(8_000, 1, [0, i16::MAX, 0].into_iter()), "wav");
        assert_eq!(court.onde, Some(vec![1.0; POINTS]));
        let vide = lire(wav(8_000, 1, std::iter::empty()), "wav");
        assert_eq!((vide.duree, vide.onde), (None, None));
        let faux = lire(b"pas un son".to_vec(), "mp3");
        assert_eq!((faux.format, faux.duree, faux.onde), ("MP3", None, None));
        let autre = lire(wav(8_000, 1, (0..8_000).map(|n| n as i16)), "ogg");
        assert_eq!(autre.duree, Some(1.0));
    }

    #[test]
    fn coupe_en_route() {
        let entier = wav(8_000, 1, (0..16_000).map(|n| (n % 100) as i16));
        let son = lire(entier[..entier.len() / 2].to_vec(), "wav");
        let duree = son.duree.unwrap();
        assert!((0.8..=1.1).contains(&duree), "{duree}");
        assert!(son.onde.is_some());
    }

    #[test]
    fn abime_sans_panique() {
        let bon = wav(8_000, 2, (0..4_000).map(|n| (n * 7 % 3_000) as i16));
        let mut hasard = Hasard::nouveau(21);
        for coupe in 0..200 {
            lire(bon[..coupe].to_vec(), "wav");
        }
        for tour in 0..3_000 {
            let mut octets = bon.clone();
            for _ in 0..=hasard.sous(4) {
                let rang = hasard.sous(if tour % 2 == 0 { 60 } else { 8_000 }) as usize;
                octets[rang] = hasard.suivant() as u8;
            }
            if let Some(onde) = lire(octets, "wav").onde {
                assert!(onde.len() == POINTS && onde.iter().all(|p| (0.0..=1.0).contains(p)));
            }
        }
        for extension in ["wav", "mp3", "ogg"] {
            for taille in [0, 1, 100, 5_000] {
                let octets: Vec<u8> = (0..taille).map(|_| hasard.suivant() as u8).collect();
                lire(octets, extension);
            }
        }
    }
}
