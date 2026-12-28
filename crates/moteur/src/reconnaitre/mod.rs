use crate::noms;
use coeur::types::OrigineLien;
use std::collections::{HashMap, HashSet};

const POUR_CENT_DU_PLUS_GRAND_POUR_RESSEMBLER: usize = 60;
const POUR_CENT_DU_PLUS_PETIT_POUR_RIVALISER: usize = 30;
const POUR_CENT_EN_TROP_POUR_UN_AUTRE: usize = 10;
const COMMUNS_MIN: usize = 5;
const FICHIERS_POUR_DOUTER: usize = 10;
pub type Chemins = HashSet<String>;

pub struct Dossier {
    pub nom: String,
    pub fichiers: HashMap<String, u64>,
}

pub struct Item {
    pub id: u64,
    pub titre: String,
    pub taille: u64,
    pub chemins: Option<Chemins>,
}

#[derive(Default)]
pub struct Indices {
    pub choisis: Vec<(usize, u64)>,
    pub gmpublisher: Vec<(usize, u64)>,
    pub pris: HashSet<u64>,
    pub refuses: HashSet<(usize, u64)>,
    pub liste_incomplete: bool,
}

pub type Liens = HashMap<usize, (u64, OrigineLien)>;

pub fn associer(dossiers: &[&Dossier], items: &[Item], indices: &Indices) -> Liens {
    let communs = Communs::compter(dossiers, items);
    let rang_de: HashMap<u64, usize> = items.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
    let permis = |d: usize, id: u64| !indices.refuses.contains(&(d, id));
    let mut pris = indices.pris.clone();
    let mut liens = Liens::new();
    for (d, id) in &indices.choisis {
        pris.insert(*id);
        liens.insert(*d, (*id, OrigineLien::Aucune));
    }

    for (d, id) in &indices.gmpublisher {
        let seul = indices
            .gmpublisher
            .iter()
            .all(|(autre, i)| (autre == d) == (i == id));
        let contredit = rang_de.get(id).is_some_and(|i| communs.etrangers(*d, *i));
        if seul && !contredit && permis(*d, *id) && !liens.contains_key(d) && pris.insert(*id) {
            liens.insert(*d, (*id, OrigineLien::Gmpublisher));
        }
    }

    if indices.liste_incomplete {
        return liens;
    }
    let par_contenu: Vec<(usize, u64)> = (0..dossiers.len())
        .filter(|d| !liens.contains_key(d))
        .filter_map(|d| {
            let id = items[communs.reconnaitre(d, &pris)?].id;
            (permis(d, id) && !pris.contains(&id)).then_some((d, id))
        })
        .collect();
    for (d, id) in par_contenu {
        pris.insert(id);
        liens.insert(d, (id, OrigineLien::Contenu));
    }

    let cles: Vec<String> = dossiers.iter().map(|d| noms::cle(&d.nom)).collect();
    let mut par_titre: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, item) in items.iter().enumerate() {
        par_titre.entry(noms::cle(&item.titre)).or_default().push(i);
    }
    for (d, cle) in cles.iter().enumerate() {
        let seul = !cle.is_empty() && cles.iter().filter(|c| *c == cle).count() == 1;
        let [i] = par_titre.get(cle).map_or(&[][..], Vec::as_slice) else {
            continue;
        };
        let id = items[*i].id;
        let libre = seul && !liens.contains_key(&d) && !pris.contains(&id) && permis(d, id);
        if libre && communs.confirme(d, *i) {
            pris.insert(id);
            liens.insert(d, (id, OrigineLien::Titre));
        }
    }
    liens
}

pub fn sans_rapport(communs: usize, a: usize, b: usize) -> bool {
    let plus_petit = a.min(b);
    plus_petit >= FICHIERS_POUR_DOUTER && communs * 10 < plus_petit
}

struct Communs<'a> {
    dossiers: &'a [&'a Dossier],
    items: &'a [Item],
    nombres: HashMap<(usize, usize), usize>,
}

impl<'a> Communs<'a> {
    fn compter(dossiers: &'a [&'a Dossier], items: &'a [Item]) -> Self {
        let mut porteurs: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, item) in items.iter().enumerate() {
            for chemin in item.chemins.iter().flatten() {
                porteurs.entry(chemin).or_default().push(i);
            }
        }
        let mut nombres = HashMap::new();
        for (d, dossier) in dossiers.iter().enumerate() {
            for chemin in dossier.fichiers.keys() {
                for i in porteurs.get(chemin.as_str()).into_iter().flatten() {
                    *nombres.entry((d, *i)).or_default() += 1;
                }
            }
        }
        Communs {
            dossiers,
            items,
            nombres,
        }
    }

    fn mesurer(&self, d: usize, i: usize) -> Option<(usize, usize, usize)> {
        let en_ligne = self.items[i].chemins.as_ref()?.len();
        let communs = self.nombres.get(&(d, i)).copied().unwrap_or(0);
        Some((communs, self.dossiers[d].fichiers.len(), en_ligne))
    }

    fn ressemblent(&self, d: usize, i: usize) -> bool {
        self.mesurer(d, i).is_some_and(|(communs, a, b)| {
            communs >= COMMUNS_MIN
                && communs * 100 >= POUR_CENT_DU_PLUS_GRAND_POUR_RESSEMBLER * a.max(b)
        })
    }

    fn rivaux(&self, d: usize, i: usize) -> bool {
        self.mesurer(d, i).is_some_and(|(communs, a, b)| {
            communs > 0 && communs * 100 >= POUR_CENT_DU_PLUS_PETIT_POUR_RIVALISER * a.min(b)
        })
    }

    fn etrangers(&self, d: usize, i: usize) -> bool {
        self.mesurer(d, i)
            .is_some_and(|(communs, a, b)| sans_rapport(communs, a, b))
    }

    fn reconnaitre(&self, d: usize, pris: &HashSet<u64>) -> Option<usize> {
        let mut proches = (0..self.items.len()).filter(|i| self.rivaux(d, *i));
        let (Some(i), None) = (proches.next(), proches.next()) else {
            return None;
        };
        let dossier_seul =
            (0..self.dossiers.len()).all(|autre| autre == d || !self.rivaux(autre, i));
        let inconnu = self
            .items
            .iter()
            .any(|x| x.chemins.is_none() && !pris.contains(&x.id) && self.peut_expliquer(x, d, i));
        (self.ressemblent(d, i) && dossier_seul && !inconnu).then_some(i)
    }

    fn peut_expliquer(&self, inconnu: &Item, d: usize, i: usize) -> bool {
        let proche = |taille: u64| {
            inconnu.taille.saturating_mul(2) >= taille && inconnu.taille <= taille.saturating_mul(2)
        };
        let fichiers = &self.dossiers[d].fichiers;
        let connus = self.items[i].chemins.as_ref();
        let en_trop: Vec<u64> = fichiers
            .iter()
            .filter(|(chemin, _)| connus.is_some_and(|c| !c.contains(*chemin)))
            .map(|(_, taille)| *taille)
            .collect();
        proche(fichiers.values().sum())
            || proche(self.items[i].taille)
            || (en_trop.len() * 100 >= POUR_CENT_EN_TROP_POUR_UN_AUTRE * fichiers.len()
                && proche(en_trop.iter().sum()))
    }

    fn confirme(&self, d: usize, i: usize) -> bool {
        if self.ressemblent(d, i) {
            return true;
        }
        let rien_de_commun = matches!(self.mesurer(d, i), Some((0, a, b)) if a > 0 && b > 0);
        let autre = (0..self.items.len()).any(|j| j != i && self.rivaux(d, j));
        !rien_de_commun && !self.etrangers(d, i) && !autre
    }
}

#[cfg(test)]
mod tests;
