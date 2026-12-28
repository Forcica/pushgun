use serde::{Deserialize, Serialize};
use tauri::Monitor;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Place {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) largeur: u32,
    pub(super) hauteur: u32,
    pub(super) agrandie: bool,
}

impl Place {
    pub(super) fn dans(self, ecrans: &[Ecran]) -> Option<Place> {
        let commun = |debut: i32, long: u32, bord: i32, place: u32| {
            let fin = (i64::from(debut) + i64::from(long)).min(i64::from(bord) + i64::from(place));
            (fin - i64::from(debut.max(bord))).max(0)
        };
        let montre = |e: &Ecran| {
            commun(self.x, self.largeur, e.x, e.largeur)
                * commun(self.y, self.hauteur, e.y, e.hauteur)
        };
        let ecran = ecrans.iter().max_by_key(|e| montre(e))?;
        if montre(ecran) == 0 {
            return None;
        }
        let largeur = self.largeur.min(ecran.largeur);
        let hauteur = self.hauteur.min(ecran.hauteur);
        let caler = |debut: i32, long: u32, bord: i32, place: u32| {
            debut.clamp(bord, bord.saturating_add_unsigned(place - long))
        };
        Some(Place {
            x: caler(self.x, largeur, ecran.x, ecran.largeur),
            y: caler(self.y, hauteur, ecran.y, ecran.hauteur),
            largeur,
            hauteur,
            agrandie: self.agrandie,
        })
    }

    pub(super) fn au_milieu(ecran: Ecran, largeur: u32, hauteur: u32) -> Place {
        let (largeur, hauteur) = (largeur.min(ecran.largeur), hauteur.min(ecran.hauteur));
        Place {
            x: ecran
                .x
                .saturating_add_unsigned((ecran.largeur - largeur) / 2),
            y: ecran
                .y
                .saturating_add_unsigned((ecran.hauteur - hauteur) / 2),
            largeur,
            hauteur,
            agrandie: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Ecran {
    x: i32,
    y: i32,
    largeur: u32,
    hauteur: u32,
}

impl From<&Monitor> for Ecran {
    fn from(ecran: &Monitor) -> Self {
        let utile = ecran.work_area();
        Ecran {
            x: utile.position.x,
            y: utile.position.y,
            largeur: utile.size.width,
            hauteur: utile.size.height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAND: Ecran = ecran(0, 0, 1920, 1040);
    const PETIT: Ecran = ecran(1920, 0, 1280, 680);

    const fn ecran(x: i32, y: i32, largeur: u32, hauteur: u32) -> Ecran {
        Ecran {
            x,
            y,
            largeur,
            hauteur,
        }
    }

    fn place(x: i32, y: i32, largeur: u32, hauteur: u32) -> Place {
        Place {
            x,
            y,
            largeur,
            hauteur,
            agrandie: false,
        }
    }

    #[test]
    fn une_place_qui_tient_ne_change_pas() {
        let gardee = place(100, 50, 1440, 900);
        assert_eq!(gardee.dans(&[GRAND, PETIT]), Some(gardee));
    }

    #[test]
    fn une_fenetre_trop_grande_rentre_dans_l_ecran() {
        let gardee = place(-170, -100, 1440, 900);
        assert_eq!(
            gardee.dans(&[ecran(0, 0, 1100, 700)]),
            Some(place(0, 0, 1100, 700))
        );
    }

    #[test]
    fn a_cheval_elle_va_sur_l_ecran_qui_en_montre_le_plus() {
        let gardee = place(1800, 0, 1200, 660);
        assert_eq!(
            gardee.dans(&[GRAND, PETIT]),
            Some(place(1920, 0, 1200, 660))
        );
    }

    #[test]
    fn sur_un_ecran_debranche_elle_revient_au_milieu() {
        let gardee = place(2000, 10, 1200, 660);
        assert_eq!(gardee.dans(&[GRAND]), None);
        assert_eq!(gardee.dans(&[]), None);
        assert_eq!(
            Place::au_milieu(GRAND, 1440, 900),
            place(240, 70, 1440, 900)
        );
        assert_eq!(
            Place::au_milieu(ecran(0, 0, 1280, 680), 1440, 900),
            place(0, 0, 1280, 680)
        );
    }

    #[test]
    fn des_valeurs_absurdes_ne_font_rien_planter() {
        let gardee = place(i32::MAX, i32::MIN, u32::MAX, u32::MAX);
        let _ = gardee.dans(&[GRAND, PETIT, ecran(i32::MIN, i32::MAX, u32::MAX, u32::MAX)]);
    }
}
