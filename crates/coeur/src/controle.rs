use crate::doublons::{chercher, Trouve};
use crate::envoi::Composition;
use crate::parcours::Inventaire;
use crate::regles::{self, Classe};
use crate::types::{EnDouble, Fichier, FichierSignale, GenreDoublon, Id, Rapport};

#[derive(Debug, Clone, Copy)]
pub struct AutreContent<'a> {
    pub id: &'a str,
    pub nom: &'a str,
    pub fichiers: &'a [Fichier],
}

pub fn controler(
    id: &str,
    en_ligne: &[Fichier],
    inventaire: &Inventaire,
    composition: &Composition,
    autres: &[AutreContent],
) -> Rapport {
    let fichiers = || composition.pieces.iter().map(|piece| &piece.fichier);
    let inutiles: Vec<FichierSignale> = fichiers()
        .filter(|f| regles::classer(&f.chemin) == Classe::Inutile)
        .map(|f| FichierSignale {
            chemin: f.chemin.clone(),
            taille: f.taille,
        })
        .collect();
    let mut hors_liste: Vec<String> = en_ligne
        .iter()
        .filter(|f| {
            matches!(
                regles::classer(&f.chemin),
                Classe::Interdit | Classe::Ignore
            )
        })
        .map(|f| f.chemin.clone())
        .collect();
    hors_liste.sort_unstable();
    let taille = composition.taille();
    let taille_inutile: u64 = inutiles.iter().map(|f| f.taille).sum();
    Rapport {
        id: Id::from(id),
        interdits: inventaire.interdits.clone(),
        taille,
        taille_sans_inutiles: taille - taille_inutile,
        inutiles,
        doublons: doublons(id, &fichiers().cloned().collect::<Vec<_>>(), autres),
        hors_liste,
        limite: regles::LIMITE,
    }
}

fn doublons(id: &str, fichiers: &[Fichier], autres: &[AutreContent]) -> Vec<EnDouble> {
    let autres: Vec<&AutreContent> = autres.iter().filter(|autre| autre.id != id).collect();
    let listes: Vec<&[Fichier]> = autres.iter().map(|autre| autre.fichiers).collect();
    let mut doublons: Vec<EnDouble> = chercher(fichiers, &listes)
        .into_iter()
        .filter(|trouve| trouve.genre != GenreDoublon::Copie)
        .flat_map(|trouve| {
            let Trouve {
                fichier,
                genre,
                ailleurs,
            } = trouve;
            ailleurs
                .into_iter()
                .map(move |(rang, _)| (fichier, genre, rang))
        })
        .map(|(fichier, genre, rang)| EnDouble {
            chemin: fichier.chemin.clone(),
            autre_id: autres[rang].id.to_owned(),
            autre_nom: autres[rang].nom.to_owned(),
            identique: genre == GenreDoublon::Identique,
        })
        .collect();
    doublons.sort_by(|a, b| (&a.chemin, &a.autre_id).cmp(&(&b.chemin, &b.autre_id)));
    doublons
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envoi::Piece;
    use crate::types::Cote;

    #[test]
    fn rapport_complet() {
        let f = |chemin: &str, taille, crc| Fichier {
            chemin: chemin.into(),
            taille,
            crc,
        };
        let a_moi = [
            f("lua/a.lua", 10, 1),
            f("models/a.dx80.vtx", 30, 1),
            f("models/a.mdl", 5, 1),
            f("models/b.mdl", 5, 2),
        ];
        let pieces = a_moi.iter().map(|f| Piece {
            fichier: f.clone(),
            cote: Cote::Dossier,
        });
        let composition = Composition {
            pieces: pieces.collect(),
            ..Default::default()
        };
        let interdit = FichierSignale {
            chemin: "materials/a.tga".into(),
            taille: 7,
        };
        let inventaire = Inventaire {
            interdits: vec![interdit.clone()],
            ..Default::default()
        };
        let autre = [
            f("models/b.mdl", 5, 2),
            f("lua/a.lua", 10, 9),
            f("lua/z.lua", 1, 1),
        ];
        let autres = [
            AutreContent {
                id: "5",
                nom: "moi",
                fichiers: &a_moi,
            },
            AutreContent {
                id: "6",
                nom: "PM Materials",
                fichiers: &autre,
            },
        ];
        let en_ligne = [
            f("materials/z.psd", 9, 1),
            f("lua/a.lua", 10, 1),
            f("data_static/a.yaml", 5, 1),
            f("models/a.dx80.vtx", 30, 1),
        ];
        let rapport = controler("5", &en_ligne, &inventaire, &composition, &autres);
        assert_eq!(
            rapport.hors_liste,
            ["data_static/a.yaml", "materials/z.psd"]
        );
        assert_eq!(rapport.interdits, [interdit]);
        assert_eq!(rapport.inutiles.len(), 1);
        assert_eq!((rapport.taille, rapport.taille_sans_inutiles), (50, 20));
        assert_eq!(rapport.limite, 4_000_000_000);
        let vus: Vec<_> = rapport
            .doublons
            .iter()
            .map(|d| (d.chemin.as_str(), d.identique))
            .collect();
        assert_eq!(vus, [("lua/a.lua", false), ("models/b.mdl", true)]);
        assert_eq!(rapport.doublons[0].autre_nom, "PM Materials");
    }
}
