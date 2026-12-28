use super::{Lieu, COTE};
use crate::apercu::{en_png, vignette};
use image::RgbaImage;

pub struct Vignette(pub(super) RgbaImage);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avis {
    Parlante,
    Grise,
    Muette,
}

impl Vignette {
    pub fn lire(chemin: &str, lieu: Lieu) -> Option<Self> {
        vignette(chemin, lieu, COTE).map(Self)
    }

    pub fn png(&self) -> Option<Vec<u8>> {
        en_png(&self.0)
    }

    pub fn avis(&self) -> Avis {
        let vus: Vec<[f32; 3]> = self
            .0
            .pixels()
            .filter(|p| p.0[3] >= 32)
            .map(|p| [0, 1, 2].map(|c| f32::from(p.0[c])))
            .collect();
        let total = (self.0.width() * self.0.height()) as usize;
        if vus.len() * 20 < total || vus.is_empty() {
            return Avis::Muette;
        }
        let nombre = vus.len() as f32;
        let part =
            |bon: &dyn Fn(&[f32; 3]) -> bool| vus.iter().filter(|p| bon(p)).count() as f32 / nombre;
        let moyenne = [0, 1, 2].map(|c| vus.iter().map(|p| p[c]).sum::<f32>() / nombre);
        let ecarts = vus.iter().flat_map(|p| {
            let ecart = |c: usize| (p[c] - moyenne[c]).powi(2);
            [ecart(0), ecart(1), ecart(2)]
        });
        if (ecarts.sum::<f32>() / nombre).sqrt() < 9.0 {
            return Avis::Muette;
        }
        let direction = |c: f32| c / 127.5 - 1.0;
        let relief = part(&|p| {
            let [x, y, z] = p.map(direction);
            z > 0.3 && ((x * x + y * y + z * z).sqrt() - 1.0).abs() < 0.1
        });
        let droite = direction(moyenne[0]).abs() < 0.15 && direction(moyenne[1]).abs() < 0.15;
        if relief > 0.85 && droite {
            return Avis::Muette;
        }
        let grise = part(&|[r, v, b]| r.max(*v).max(*b) - r.min(*v).min(*b) <= 8.0) > 0.97;
        let tranchee = part(&|p| p[1] <= 24.0 || p[1] >= 231.0) > 0.9;
        match (grise, tranchee) {
            (true, true) => Avis::Muette,
            (true, false) => Avis::Grise,
            _ => Avis::Parlante,
        }
    }

    pub fn ressemble(&self, autre: &Self) -> bool {
        let (a, b) = (self.cases(), autre.cases());
        let ecart: i32 = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).sum();
        ecart / (a.len() as i32) < 6
    }

    fn cases(&self) -> [i32; 192] {
        let mut sommes = [0; 192];
        let mut nombres = [0; 192];
        let (l, h) = self.0.dimensions();
        for (x, y, p) in self.0.enumerate_pixels() {
            let case = ((y * 8 / h) * 8 + x * 8 / l) as usize * 3;
            for c in 0..3 {
                sommes[case + c] += i32::from(p.0[c]) * i32::from(p.0[3]) / 255;
                nombres[case + c] += 1;
            }
        }
        std::array::from_fn(|n| sommes[n] / nombres[n].max(1))
    }
}
