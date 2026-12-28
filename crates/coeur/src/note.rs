use crate::langue::{valeurs, Langue};
use crate::regles;
use crate::types::{Changement, Genre};
use std::collections::{BTreeMap, BTreeSet};

const LONGUEUR_MAX: usize = 500;
const LIEUX_MAX: usize = 3;

pub fn proposer(changements: &[Changement], langue: Langue) -> String {
    let coches: Vec<&Changement> = changements.iter().filter(|c| c.coche).collect();
    let commun = prefixe_commun(&coches);
    let phrases: Vec<String> = [
        (Genre::Ajoute, "ajoute"),
        (Genre::Modifie, "modifie"),
        (Genre::Supprime, "retire"),
    ]
    .into_iter()
    .filter_map(|(genre, verbe)| {
        let du_genre = coches.iter().filter(|c| c.genre == genre);
        let chemins: Vec<&str> = du_genre.map(|c| c.chemin.as_str()).collect();
        (!chemins.is_empty()).then(|| decrire(langue, verbe, &chemins, &commun))
    })
    .collect();
    phrases.join(" ").chars().take(LONGUEUR_MAX).collect()
}

fn decrire(langue: Langue, verbe: &str, chemins: &[&str], commun: &[&str]) -> String {
    let mut objets: BTreeSet<&str> = BTreeSet::new();
    let mut natures: BTreeSet<Nature> = BTreeSet::new();
    let mut lieux: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for chemin in chemins {
        let (nature, objet) = nature(chemin);
        objets.insert(objet);
        natures.insert(nature);
        lieux.entry(lieu(chemin, commun)).or_default().insert(objet);
    }
    if objets.len() == 1 {
        let seul = if chemins.len() == 1 && !natures.contains(&Nature::Modele) {
            chemins[0]
        } else {
            objets.first().copied().unwrap_or_default()
        };
        let nom = seul.rsplit('/').next().unwrap_or(seul);
        return langue.phrase(&format!("note.{verbe}.un"), &valeurs([("nom", nom.into())]));
    }
    let nature = match natures.len() {
        1 => natures.first().copied().unwrap_or(Nature::Autre),
        _ => Nature::Autre,
    };
    let mut lieux: Vec<(String, usize)> = lieux
        .into_iter()
        .map(|(lieu, objets)| (lieu, objets.len()))
        .collect();
    lieux.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let montres = match lieux.len() {
        n if n > LIEUX_MAX => LIEUX_MAX - 1,
        n => n,
    };
    let noms: Vec<&str> = lieux[..montres].iter().map(|(l, _)| l.as_str()).collect();
    let mut ou = noms.join(", ");
    if montres < lieux.len() {
        ou.push_str(&format!(" (+{})", lieux.len() - montres));
    }
    langue.phrase(
        &format!("note.{verbe}.{}", nature.cle()),
        &valeurs([("n", objets.len().into()), ("lieux", ou.into())]),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Nature {
    Texture,
    Image,
    Modele,
    Son,
    Map,
    Script,
    Autre,
}

impl Nature {
    fn cle(self) -> &'static str {
        match self {
            Nature::Texture => "texture",
            Nature::Image => "image",
            Nature::Modele => "modele",
            Nature::Son => "son",
            Nature::Map => "map",
            Nature::Script => "script",
            Nature::Autre => "autre",
        }
    }
}

fn nature(chemin: &str) -> (Nature, &str) {
    if let Some(modele) = regles::groupe(chemin) {
        return (Nature::Modele, modele);
    }
    let Some((tronc, extension)) = chemin.rsplit_once('.') else {
        return (Nature::Autre, chemin);
    };
    match extension {
        "vtf" | "vmt" => (Nature::Texture, tronc),
        "png" | "jpg" | "jpeg" => (Nature::Image, chemin),
        "wav" | "mp3" | "ogg" => (Nature::Son, chemin),
        "bsp" => (Nature::Map, chemin),
        "lua" => (Nature::Script, chemin),
        _ => (Nature::Autre, chemin),
    }
}

fn dossiers(chemin: &str) -> Vec<&str> {
    let mut noms: Vec<&str> = chemin.split('/').collect();
    noms.pop();
    noms
}

fn prefixe_commun<'a>(changements: &[&'a Changement]) -> Vec<&'a str> {
    let mut listes = changements.iter().map(|c| dossiers(&c.chemin));
    let mut commun = listes.next().unwrap_or_default();
    for liste in listes {
        let egaux = commun
            .iter()
            .zip(&liste)
            .take_while(|(a, b)| a == b)
            .count();
        commun.truncate(egaux);
    }
    commun
}

fn lieu(chemin: &str, commun: &[&str]) -> String {
    let noms = dossiers(chemin);
    let propres = noms.get(1..).unwrap_or_default();
    let apres = noms.get(commun.len().max(1)..).unwrap_or_default();
    let choisis = if !apres.is_empty() {
        &apres[..apres.len().min(2)]
    } else if !propres.is_empty() {
        &propres[propres.len().saturating_sub(2)..]
    } else {
        &noms[..]
    };
    choisis.join("/")
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn note(changements: &[(Genre, &str)]) -> String {
        let liste: Vec<Changement> = changements
            .iter()
            .map(|(genre, chemin)| Changement {
                chemin: (*chemin).to_owned(),
                type_asset: Default::default(),
                genre: *genre,
                taille: 1,
                taille_avant: None,
                coche: !chemin.contains("decoche"),
                conflit: false,
                conseil: None,
                exclu: false,
                date: None,
                empreinte: String::new(),
                groupe: None,
            })
            .collect();
        proposer(&liste, Langue::nommee("fr").unwrap())
    }

    #[test]
    fn phrases() {
        use Genre::*;
        let ui = "materials/vgui/menu";
        let mut lot: Vec<(Genre, String)> = (0..18)
            .map(|i| (Ajoute, format!("{ui}/companions/icons/{i}.png")))
            .collect();
        lot.push((Modifie, format!("{ui}/chatbox/a.png")));
        lot.push((Modifie, format!("{ui}/chatbox/b.png")));
        lot.push((Supprime, format!("{ui}/capture_zone/x.png")));
        let vue: Vec<_> = lot.iter().map(|(g, c)| (*g, c.as_str())).collect();
        assert_eq!(
            note(&vue),
            "Ajoute 18 images dans companions/icons. Modifie 2 images dans chatbox. Retire x.png."
        );
        assert_eq!(note(&vue[..18]), "Ajoute 18 images dans companions/icons.");
        assert_eq!(note(&vue[18..19]), "Modifie a.png.");
        assert_eq!(note(&[]), "");
        assert_eq!(note(&[(Ajoute, "lua/decoche.lua")]), "");
    }

    #[test]
    fn objets_groupes() {
        use Genre::*;
        assert_eq!(
            note(&[
                (Modifie, "models/t/robot.mdl"),
                (Modifie, "models/t/robot.dx90.vtx")
            ]),
            "Modifie robot."
        );
        assert_eq!(note(&[(Modifie, "models/t/robot.mdl")]), "Modifie robot.");
        assert_eq!(
            note(&[
                (Ajoute, "materials/t/a.vtf"),
                (Ajoute, "materials/t/a.vmt"),
                (Ajoute, "materials/u/b.vtf"),
            ]),
            "Ajoute 2 textures dans t, u."
        );
        assert_eq!(
            note(&[(Ajoute, "lua/a.lua"), (Ajoute, "lua/b.lua")]),
            "Ajoute 2 scripts dans lua."
        );
        assert_eq!(
            note(&[
                (Ajoute, "sound/a/1.wav"),
                (Ajoute, "sound/b/1.wav"),
                (Ajoute, "sound/c/1.wav"),
                (Ajoute, "sound/d/1.wav"),
                (Ajoute, "sound/d/2.wav"),
            ]),
            "Ajoute 5 sons dans d, a (+2)."
        );
        assert_eq!(
            note(&[(Ajoute, "maps/a.bsp"), (Ajoute, "sound/b.wav")]),
            "Ajoute 2 fichiers dans maps, sound."
        );
    }
}
