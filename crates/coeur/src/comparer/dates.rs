use super::{unir_les_modeles, Comparaison, Decision};
use crate::parcours::Inventaire;
use crate::regles;
use crate::types::{Fichier, Garder, RaisonConseil};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct Dates {
    pub publiee_le: u64,
    pub maintenant: u64,
    pub sures: bool,
}

pub const AVANCE_PERMISE: u64 = 5 * 60;
const TEMOINS_MIN: usize = 20;
const REDATES_MAX: usize = 20;

fn sont_fiables(inventaire: &Inventaire, en_ligne: &[Fichier], dates: Dates) -> bool {
    let identiques = en_ligne.iter().filter_map(|f| {
        let (local, contenu) = inventaire.trouver(&f.chemin)?;
        (*contenu == f.contenu()).then(|| secondes(local.date))
    });
    let (mut nombre, mut redates) = (0, 0);
    for date in identiques {
        nombre += 1;
        redates += usize::from(date.is_none_or(|d| d > dates.publiee_le));
    }
    dates.sures && nombre >= TEMOINS_MIN && redates * REDATES_MAX < nombre
}

pub(super) fn secondes(date: i64) -> Option<u64> {
    u64::try_from(date / 1_000_000_000).ok()
}

impl Comparaison {
    pub fn dater(&mut self, inventaire: &Inventaire, en_ligne: &[Fichier], dates: Dates) {
        if !self.sans_base {
            return;
        }
        let fiables = sont_fiables(inventaire, en_ligne, dates);
        self.dates_fiables = Some(fiables);
        if !fiables {
            return;
        }
        for ecart in self.ecarts.iter_mut().filter(|e| !e.exclu) {
            let connue = |d: &u64| *d <= dates.maintenant + AVANCE_PERMISE;
            let recent = ecart.date.filter(connue).map(|d| d > dates.publiee_le);
            ecart.conseil = match (ecart.dossier, ecart.en_ligne, recent) {
                (Some(_), None, Some(true)) => {
                    ecart.decision = Decision::Publier;
                    Some(Garder::Mien)
                }
                (Some(_), Some(_), Some(true)) => Some(Garder::Mien),
                (Some(_), Some(_), Some(false)) => Some(Garder::Leur),
                (None, _, _) => Some(Garder::Leur),
                (Some(_), _, _) => None,
            };
        }
        unir_les_modeles(&mut self.ecarts);
        self.unir_les_conseils();
    }

    fn unir_les_conseils(&mut self) {
        let mut conseils: HashMap<String, (bool, Option<Garder>)> = HashMap::new();
        for ecart in self.ecarts.iter().filter(|e| !e.exclu) {
            let Some(groupe) = regles::groupe(&ecart.chemin) else {
                continue;
            };
            let neuf = (ecart.dossier.is_some(), ecart.conseil);
            conseils
                .entry(groupe.to_owned())
                .and_modify(|(ici, conseil)| match (*ici, neuf.0) {
                    (true, false) => {}
                    (false, true) => (*ici, *conseil) = neuf,
                    _ if *conseil != neuf.1 => *conseil = None,
                    _ => {}
                })
                .or_insert(neuf);
        }
        for ecart in self.ecarts.iter_mut().filter(|e| !e.exclu) {
            if let Some((_, c)) = regles::groupe(&ecart.chemin).and_then(|g| conseils.get(g)) {
                ecart.conseil = *c;
            }
            if ecart.decision != Decision::Conflit {
                ecart.conseil = None;
            }
        }
    }

    pub fn conseil(&self) -> (Option<Garder>, Option<RaisonConseil>) {
        let choix = || {
            let ecarts = self.ecarts.iter();
            ecarts.filter(|e| e.decision == Decision::Conflit)
        };
        let Some(fiables) = self.dates_fiables.filter(|_| choix().next().is_some()) else {
            return (None, None);
        };
        if !fiables {
            return (None, Some(RaisonConseil::DatesDouteuses));
        }
        let tous = |cote| choix().all(|e| e.conseil == Some(cote));
        if tous(Garder::Mien) {
            (Some(Garder::Mien), Some(RaisonConseil::PlusRecents))
        } else if tous(Garder::Leur) {
            let raison = match choix().all(|e| e.dossier.is_none()) {
                true => RaisonConseil::SeulementEnLigne,
                false => RaisonConseil::PlusAnciens,
            };
            (Some(Garder::Leur), Some(raison))
        } else {
            (None, Some(RaisonConseil::Melange))
        }
    }
}
