use crate::discret::visible;
use coeur::regles;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::hash::Hash;

pub const POIDS_MAX: usize = 8 * 1024;
const PLACE_DE_LA_PHRASE: usize = 500;
pub const LIGNES_PAR_PAGE: usize = 200;

// ─── Place ───────────────────────────────────────────────────────────────────────────────────────

fn poids(valeur: &Value) -> usize {
    visible(&valeur.to_string()).len() + 1
}

pub fn premieres(lignes: impl IntoIterator<Item = Value>, mut place: usize) -> Vec<Value> {
    let tient = |ligne: &Value| {
        let poids = poids(ligne);
        let tient = poids <= place;
        place = place.saturating_sub(poids);
        tient
    };
    lignes.into_iter().take_while(tient).collect()
}

pub fn place_libre(donnees: &Value) -> usize {
    POIDS_MAX.saturating_sub(PLACE_DE_LA_PHRASE + poids(donnees))
}

// ─── Pages ───────────────────────────────────────────────────────────────────────────────────────

pub struct Page {
    pub numero: usize,
    pub nombre: usize,
}

pub fn paginer(
    donnees: &mut Value,
    champ: &str,
    lignes: Vec<Value>,
    voulue: Option<usize>,
    entiere: bool,
) -> Page {
    let numero = voulue.unwrap_or(1).max(1);
    let place = place_libre(donnees);
    let (mut nombre, mut dedans, mut reste) = (1, 0, place);
    let mut montrees = Vec::new();
    for ligne in lignes {
        let poids = poids(&ligne);
        let pleine = match entiere {
            true => dedans == LIGNES_PAR_PAGE,
            false => dedans > 0 && poids > reste,
        };
        if pleine {
            (nombre, dedans, reste) = (nombre + 1, 0, place);
        }
        dedans += 1;
        reste = reste.saturating_sub(poids);
        if nombre == numero {
            montrees.push(ligne);
        }
    }
    donnees[champ] = json!(montrees);
    donnees["page"] = json!(numero);
    donnees["pages"] = json!(nombre);
    Page { numero, nombre }
}

// ─── Modèles ─────────────────────────────────────────────────────────────────────────────────────

pub struct Ligne<'a, T> {
    pub chemin: &'a str,
    pub fins: Vec<&'a str>,
    pub fichiers: Vec<&'a T>,
}

pub fn par_modele<'a, T, D: Hash + Eq>(
    fichiers: &'a [T],
    chemin: impl Fn(&'a T) -> &'a str,
    dit: impl Fn(&'a T) -> D,
) -> Vec<Ligne<'a, T>> {
    let mut places: HashMap<(&str, D), usize> = HashMap::new();
    let mut lignes: Vec<Ligne<T>> = Vec::new();
    for fichier in fichiers {
        let cle = regles::cle(chemin(fichier));
        let place = *places.entry((cle, dit(fichier))).or_insert(lignes.len());
        if place == lignes.len() {
            lignes.push(Ligne {
                chemin: cle,
                fins: Vec::new(),
                fichiers: Vec::new(),
            });
        }
        lignes[place].fichiers.push(fichier);
    }
    for ligne in &mut lignes {
        if let [seul] = ligne.fichiers[..] {
            ligne.chemin = chemin(seul);
        } else {
            let fins = ligne
                .fichiers
                .iter()
                .map(|f| &chemin(f)[ligne.chemin.len()..]);
            ligne.fins = fins.collect();
        }
    }
    lignes
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn nombres(donnees: &Value) -> Vec<u64> {
        let lignes = donnees["files"].as_array().unwrap().iter();
        lignes.map(|l| l["n"].as_u64().unwrap()).collect()
    }

    #[test]
    fn rien_ne_se_perd_entre_deux_pages() {
        for large in [1, 40, 700, 3000] {
            let ligne =
                |n: u64| json!({"n": n, "path": "é\u{202e}".repeat(large * (n as usize % 7) / 6)});
            let lignes: Vec<Value> = (0..60).map(ligne).collect();
            for entiere in [false, true] {
                let mut vues = Vec::new();
                let mut numero = 1;
                loop {
                    let mut donnees = json!({"note": "x".repeat(900)});
                    let page =
                        paginer(&mut donnees, "files", lignes.clone(), Some(numero), entiere);
                    let ici = nombres(&donnees);
                    assert!(!ici.is_empty());
                    assert!(entiere || ici.len() == 1 || poids(&donnees) <= POIDS_MAX);
                    vues.extend(ici);
                    if numero == page.nombre {
                        break;
                    }
                    numero += 1;
                }
                assert_eq!(vues, (0..60).collect::<Vec<_>>(), "{large} {entiere}");
            }
        }
        let mut donnees = json!({});
        let page = paginer(&mut donnees, "files", vec![json!({"n": 1})], Some(9), false);
        assert_eq!((page.numero, page.nombre), (9, 1));
        assert!(nombres(&donnees).is_empty());
        paginer(&mut donnees, "files", Vec::new(), Some(0), false);
        assert_eq!(
            (&donnees["page"], &donnees["pages"]),
            (&json!(1), &json!(1))
        );
    }

    #[test]
    fn les_premieres_seulement() {
        let lignes = || (0..50).map(|n| json!({"n": n}));
        assert_eq!(premieres(lignes(), usize::MAX).len(), 50);
        assert_eq!(
            premieres(lignes(), 27),
            [json!({"n": 0}), json!({"n": 1}), json!({"n": 2})]
        );
        assert!(premieres(lignes(), 3).is_empty());
    }

    #[test]
    fn un_modele_sur_une_ligne() {
        let fichiers = [
            ("materials/a.vmt", 1),
            ("models/a.dx90.vtx", 1),
            ("models/a.mdl", 1),
            ("models/a.phy", 2),
            ("models/a_b.mdl", 1),
            ("models/a.vvd", 1),
        ];
        let lignes = par_modele(&fichiers, |f| f.0, |f| f.1);
        let dites: Vec<(&str, &[&str], usize)> = lignes
            .iter()
            .map(|l| (l.chemin, &l.fins[..], l.fichiers.len()))
            .collect();
        assert_eq!(
            dites,
            [
                ("materials/a.vmt", &[][..], 1),
                ("models/a", &[".dx90.vtx", ".mdl", ".vvd"], 3),
                ("models/a.phy", &[], 1),
                ("models/a_b.mdl", &[], 1),
            ]
        );
    }
}
