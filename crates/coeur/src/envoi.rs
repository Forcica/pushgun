use crate::comparer::{comparer, Options};
use crate::etat::Cochage;
use crate::gma::{Entree, Gma, Source};
use crate::parcours::Inventaire;
use crate::regles;
use crate::types::{Changement, Cote, Fichier, Genre};
use crate::{Erreur, Resultat};
use std::collections::HashSet;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy)]
pub struct Selection<'a> {
    pub chemins: Option<&'a [String]>,
    pub cochage: &'a Cochage,
    pub exclure: &'a [String],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub fichier: Fichier,
    pub cote: Cote,
}

#[derive(Debug, Clone, Default)]
pub struct Composition {
    pub pieces: Vec<Piece>,
    pub partent: Vec<Changement>,
    pub restent: Vec<Changement>,
    pub ecartes: Vec<Changement>,
}

// ─── Composition ─────────────────────────────────────────────────────────────────────────────────

pub fn composer(
    base: &[Fichier],
    inventaire: &Inventaire,
    selection: Selection,
    options: Options,
) -> Resultat<Composition> {
    let comparaison = comparer(Some(base), inventaire, None, options)?;
    if comparaison.dossier_vide {
        return Err(Erreur::dossier_vide());
    }
    let demandes: Option<HashSet<&str>> = selection
        .chemins
        .map(|chemins| chemins.iter().map(|c| regles::cle(c)).collect());
    let coches = comparaison.coches(selection.cochage);
    let coche = |chemin: &str| match &demandes {
        Some(demandes) => demandes.contains(regles::cle(chemin)),
        None => coches.contains(chemin),
    };
    let exclus: HashSet<&str> = selection.exclure.iter().map(String::as_str).collect();

    let mut composition = Composition::default();
    for mut changement in comparaison.changements_du_dossier(selection.cochage) {
        changement.coche = coche(&changement.chemin);
        if exclus.contains(changement.chemin.as_str()) {
            continue;
        }
        if changement.coche {
            composition.partent.push(changement);
        } else {
            composition.restent.push(changement);
        }
    }

    let mut en_ligne = HashSet::with_capacity(base.len());
    for fichier in base {
        let chemin = fichier.chemin.as_str();
        en_ligne.insert(chemin);
        let local = inventaire.trouver(chemin);
        let suivi = local.map_or_else(|| options.suit(chemin), |(f, _)| options.garde(f.classe));
        if !suivi {
            composition.ecartes.push(retrait(fichier, false));
            continue;
        }
        let local = local.map(|(_, contenu)| *contenu);
        if exclus.contains(chemin) {
            let exclu = inventaire.exclusions.visent(chemin);
            composition.partent.push(retrait(fichier, exclu));
        } else if local == Some(fichier.contenu()) {
            composition.pieces.push(Piece {
                fichier: fichier.clone(),
                cote: Cote::Dossier,
            });
        } else if !coche(chemin) {
            composition.pieces.push(Piece {
                fichier: fichier.clone(),
                cote: Cote::Workshop,
            });
        } else if let Some(contenu) = local {
            let fichier = Fichier::nouveau(chemin, contenu);
            composition.pieces.push(Piece {
                fichier,
                cote: Cote::Dossier,
            });
        }
    }
    for (local, contenu) in &inventaire.suivis {
        let chemin = local.chemin.as_str();
        let nouveau = !en_ligne.contains(chemin) && options.garde(local.classe);
        if nouveau && !exclus.contains(chemin) && coche(chemin) {
            let fichier = Fichier::nouveau(chemin, *contenu);
            composition.pieces.push(Piece {
                fichier,
                cote: Cote::Dossier,
            });
        }
    }
    Ok(composition)
}

fn retrait(fichier: &Fichier, exclu: bool) -> Changement {
    Changement {
        chemin: fichier.chemin.clone(),
        type_asset: regles::type_d_asset(&fichier.chemin),
        genre: Genre::Supprime,
        taille: fichier.taille,
        taille_avant: Some(fichier.taille),
        coche: true,
        conflit: false,
        conseil: None,
        exclu,
        date: None,
        empreinte: crate::comparer::empreinte(None, Some(fichier.contenu())),
        groupe: regles::groupe(&fichier.chemin).map(str::to_owned),
    }
}

impl Composition {
    pub fn est_vide(&self) -> bool {
        self.partent.is_empty()
    }

    pub fn effets(&self) -> Vec<Changement> {
        self.partent.iter().chain(&self.ecartes).cloned().collect()
    }

    pub fn gma_en_ligne_requis(&self) -> bool {
        self.pieces.iter().any(|p| p.cote == Cote::Workshop)
    }

    pub fn taille(&self) -> u64 {
        self.pieces.iter().map(|p| p.fichier.taille).sum()
    }

    pub fn verifier_taille(&self, nom: &str) -> Resultat<()> {
        match self.taille() {
            taille if taille > regles::LIMITE => Err(Erreur::trop_gros(nom, taille)),
            _ => Ok(()),
        }
    }

    pub fn comptes(&self) -> (u32, u32, u32) {
        let nombre = |genre| self.partent.iter().filter(|c| c.genre == genre).count() as u32;
        (
            nombre(Genre::Ajoute),
            nombre(Genre::Modifie),
            nombre(Genre::Supprime),
        )
    }

    pub fn entrees(
        &self,
        inventaire: &Inventaire,
        en_ligne: Option<&Gma>,
    ) -> Resultat<Vec<Entree>> {
        let source = |piece: &Piece| {
            let chemin = piece.fichier.chemin.as_str();
            match piece.cote {
                Cote::Dossier => {
                    let (local, _) = inventaire.trouver(chemin)?;
                    Some(Source::Disque(inventaire.sur_disque(local)))
                }
                Cote::Workshop => {
                    let gma = en_ligne?;
                    (gma.trouver(chemin) == Some(&piece.fichier)).then(|| gma.source(chemin))?
                }
            }
        };
        self.pieces
            .iter()
            .map(|piece| match source(piece) {
                Some(source) => Ok(Entree {
                    fichier: piece.fichier.clone(),
                    source,
                }),
                None => Err(
                    Erreur::inattendu("the online version is needed for this file")
                        .avec_chemin(piece.fichier.chemin.as_str()),
                ),
            })
            .collect()
    }

    pub fn retenir(&self, cochage: &mut Cochage) {
        let partis: Vec<&str> = self.partent.iter().map(|c| c.chemin.as_str()).collect();
        let laissees: Vec<&str> = self
            .restent
            .iter()
            .filter(|c| c.genre == Genre::Supprime)
            .map(|c| c.chemin.as_str())
            .collect();
        cochage.apres_envoi(&partis, &laissees);
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{poser, Bac};
    use crate::etat::Base;
    use crate::gma::{self, EnTete};
    use crate::parcours::{inventorier, Cache};
    use crate::Suivi;
    use std::fs;

    struct Scene {
        bac: Bac,
        base: Base,
        en_ligne: Gma,
    }

    fn inventaire(bac: &Bac) -> Inventaire {
        inventorier(&bac.chemin("p"), &mut Cache::en_memoire(), Suivi::muet()).unwrap()
    }

    fn selection(cochage: &Cochage) -> Selection<'_> {
        Selection {
            chemins: None,
            cochage,
            exclure: &[],
        }
    }

    fn publier(bac: &Bac, nom: &str, composition: &Composition, gma: Option<&Gma>) -> Gma {
        let entrees = composition.entrees(&inventaire(bac), gma).unwrap();
        let ecrit = gma::ecrire(
            &bac.chemin(nom),
            &EnTete::default(),
            &entrees,
            Suivi::muet(),
        )
        .unwrap();
        Gma::ouvrir(&ecrit.chemin).unwrap()
    }

    fn noms(composition: &Composition) -> Vec<&str> {
        composition
            .pieces
            .iter()
            .map(|p| p.fichier.chemin.as_str())
            .collect()
    }

    fn scene() -> Scene {
        let bac = Bac::nouveau();
        let p = bac.chemin("p");
        for (chemin, octets) in [
            ("lua/a.lua", "a1"),
            ("lua/b.lua", "b1"),
            ("lua/c.lua", "c1"),
        ] {
            poser(&p, chemin, octets.as_bytes());
        }
        let cochage = Cochage::default();
        let premiere = composer(
            &[],
            &inventaire(&bac),
            selection(&cochage),
            Options::default(),
        )
        .unwrap();
        let en_ligne = publier(&bac, "1.gma", &premiere, None);
        let base = Base::nouvelle(1, 1, en_ligne.fichiers().to_vec());
        poser(&p, "lua/a.lua", b"a2");
        poser(&p, "Lua/D.lua", b"d1");
        fs::remove_file(p.join("lua/b.lua")).unwrap();
        Scene {
            bac,
            base,
            en_ligne,
        }
    }

    #[test]
    fn suppressions_decochees_par_defaut() {
        let Scene {
            bac,
            base,
            en_ligne,
        } = scene();
        let mut cochage = Cochage::default();
        let i = inventaire(&bac);
        let c = composer(&base.fichiers, &i, selection(&cochage), Options::default()).unwrap();
        assert_eq!(
            noms(&c),
            ["lua/a.lua", "lua/b.lua", "lua/c.lua", "lua/d.lua"]
        );
        assert_eq!(c.comptes(), (1, 1, 0));
        assert_eq!(c.restent.len(), 1);
        assert!(c.gma_en_ligne_requis());
        assert!(c.entrees(&i, None).is_err());

        let publie = publier(&bac, "2.gma", &c, Some(&en_ligne));
        assert_eq!(publie.lire("lua/a.lua", 9).unwrap().unwrap(), b"a2");
        assert_eq!(publie.lire("lua/b.lua", 9).unwrap().unwrap(), b"b1");
        assert_eq!(publie.lire("lua/d.lua", 9).unwrap().unwrap(), b"d1");

        c.retenir(&mut cochage);
        let base = Base::nouvelle(2, 2, publie.fichiers().to_vec());
        let suite = comparer(Some(&base.fichiers), &i, None, Options::default()).unwrap();
        let comptes = suite.comptes(&cochage);
        assert_eq!((comptes.a_publier, comptes.decoches), (0, 1));
        assert!(
            composer(&base.fichiers, &i, selection(&cochage), Options::default())
                .unwrap()
                .est_vide()
        );
    }

    #[test]
    fn un_fichier_exclu_ne_part_pas() {
        let Scene {
            bac,
            base,
            en_ligne,
        } = scene();
        let p = bac.chemin("p");
        poser(&p, "lua/c.lua", b"brouillon");
        poser(&p, "addon.json", br#"{"ignore":["lua/c.lua","lua/d.lua"]}"#);
        let i = inventaire(&bac);
        let cochage = Cochage::default();
        let c = composer(&base.fichiers, &i, selection(&cochage), Options::default()).unwrap();
        assert_eq!(noms(&c), ["lua/a.lua", "lua/b.lua", "lua/c.lua"]);
        assert_eq!(c.comptes(), (0, 1, 0));
        let publie = publier(&bac, "2.gma", &c, Some(&en_ligne));
        assert_eq!(publie.lire("lua/c.lua", 99).unwrap().unwrap(), b"c1");

        let chemins = ["lua/c.lua", "lua/d.lua", "addon.json"].map(str::to_owned);
        let choix = Selection {
            chemins: Some(&chemins),
            cochage: &cochage,
            exclure: &[],
        };
        let c = composer(&base.fichiers, &i, choix, Options::default()).unwrap();
        assert_eq!(noms(&c), ["lua/a.lua", "lua/b.lua"]);
        assert_eq!(c.comptes(), (0, 0, 1));
        let c = composer(&[], &i, selection(&cochage), Options::default()).unwrap();
        assert_eq!(noms(&c), ["lua/a.lua"]);
    }

    #[test]
    fn publication_partielle() {
        let Scene {
            bac,
            base,
            en_ligne,
        } = scene();
        let cochage = Cochage::default();
        let chemins = ["lua/b.lua".to_owned()];
        let choix = Selection {
            chemins: Some(&chemins),
            cochage: &cochage,
            exclure: &[],
        };
        let c = composer(&base.fichiers, &inventaire(&bac), choix, Options::default()).unwrap();
        assert_eq!(noms(&c), ["lua/a.lua", "lua/c.lua"]);
        assert_eq!(c.comptes(), (0, 0, 1));
        let publie = publier(&bac, "2.gma", &c, Some(&en_ligne));
        assert_eq!(publie.lire("lua/a.lua", 9).unwrap().unwrap(), b"a1");
        assert_eq!(publie.fichiers().len(), 2);
    }

    #[test]
    fn exclusions_inutiles_et_interdits() {
        let bac = Bac::nouveau();
        let p = bac.chemin("p");
        for chemin in [
            "models/a.mdl",
            "models/a.dx80.vtx",
            "models/a.sw.vtx",
            "lua/x.lua",
            "n.psd",
        ] {
            poser(&p, chemin, chemin.as_bytes());
        }
        let i = inventaire(&bac);
        assert_eq!(i.interdits.len(), 1);
        let cochage = Cochage::default();
        let tout = composer(&[], &i, selection(&cochage), Options::default()).unwrap();
        assert_eq!(
            noms(&tout),
            ["lua/x.lua", "models/a.dx80.vtx", "models/a.mdl"]
        );
        let base: Vec<Fichier> = tout.pieces.iter().map(|p| p.fichier.clone()).collect();

        let options = Options {
            exclure_inutiles: true,
        };
        let sans = composer(&base, &i, selection(&cochage), options).unwrap();
        assert!(sans.est_vide(), "activer l'option ne suffit pas a publier");
        assert_eq!(noms(&sans), ["lua/x.lua", "models/a.mdl"]);

        let exclure = ["lua/x.lua".to_owned()];
        let choix = Selection {
            chemins: None,
            cochage: &cochage,
            exclure: &exclure,
        };
        let c = composer(&base, &i, choix, Options::default()).unwrap();
        assert_eq!(noms(&c), ["models/a.dx80.vtx", "models/a.mdl"]);
        assert_eq!(c.comptes(), (0, 0, 1));
    }

    #[test]
    fn dossier_vide_refuse() {
        let Scene { bac, base, .. } = scene();
        fs::remove_dir_all(bac.chemin("p")).unwrap();
        fs::create_dir_all(bac.chemin("p")).unwrap();
        poser(&bac.chemin("p"), "reste.psd", b"x");
        let cochage = Cochage::default();
        let e = composer(
            &base.fichiers,
            &inventaire(&bac),
            selection(&cochage),
            Options::default(),
        );
        assert!(e.unwrap_err().est("dossier_vide"));
    }

    #[test]
    fn limite_de_taille() {
        let piece = |taille| Piece {
            fichier: Fichier {
                chemin: "maps/a.bsp".into(),
                taille,
                crc: 0,
            },
            cote: Cote::Dossier,
        };
        let c = Composition {
            pieces: vec![piece(regles::LIMITE)],
            ..Default::default()
        };
        c.verifier_taille("Lampes").unwrap();
        let c = Composition {
            pieces: vec![piece(4_120_000_000)],
            ..Default::default()
        };
        assert!(c.verifier_taille("Lampes").unwrap_err().est("trop_gros"));
    }
}
