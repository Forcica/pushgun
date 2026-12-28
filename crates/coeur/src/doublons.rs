use crate::application::{appliquer, Demande, Geste};
use crate::parcours::Inventaire;
use crate::regles::{self, Classe};
use crate::sauvegardes::{Motif, Sauvegardes};
use crate::types::{Contenu, Fichier, GenreDoublon};
use crate::{Erreur, Resultat, Suivi};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

const COPIE_MIN: u64 = 100 * 1024;
const COPIES_MAX: usize = 50;

// ─── Recherche ───────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouve<'a> {
    pub fichier: &'a Fichier,
    pub genre: GenreDoublon,
    pub ailleurs: Vec<(usize, &'a Fichier)>,
}

pub fn chercher<'a>(miens: &'a [Fichier], autres: &[&'a [Fichier]]) -> Vec<Trouve<'a>> {
    let mut groupes: HashMap<&str, Vec<usize>> = HashMap::new();
    for (rang, mien) in miens.iter().enumerate() {
        let cle = regles::cle(&mien.chemin);
        groupes.entry(cle).or_default().push(rang);
    }
    let vus = Vus::parcourir(miens, &groupes, autres);
    let mut trouves = Vec::new();
    for membres in groupes.into_values() {
        let Some((genre, porteurs)) = vus.juger(&membres) else {
            continue;
        };
        trouves.extend(membres.iter().map(|&m| {
            Trouve {
                fichier: &miens[m],
                genre,
                ailleurs: vus
                    .du_genre(genre, m)
                    .filter(|(autre, _)| porteurs.contains(autre))
                    .collect(),
            }
        }));
    }
    trouves.sort_by(|a, b| (a.genre, &a.fichier.chemin).cmp(&(b.genre, &b.fichier.chemin)));
    trouves
}

struct Vus<'a> {
    miens: &'a [Fichier],
    memes_chemins: Vec<Vec<(usize, &'a Fichier)>>,
    copies: Vec<Vec<(usize, &'a Fichier)>>,
}

impl<'a> Vus<'a> {
    fn parcourir(
        miens: &'a [Fichier],
        groupes: &HashMap<&str, Vec<usize>>,
        autres: &[&'a [Fichier]],
    ) -> Self {
        let par_chemin: HashMap<&str, usize> =
            (miens.iter().map(|f| f.chemin.as_str())).zip(0..).collect();
        let mut par_contenu: HashMap<Contenu, Vec<usize>> = HashMap::new();
        for membres in groupes.values() {
            if membres.iter().map(|m| miens[*m].taille).sum::<u64>() > COPIE_MIN {
                for m in membres {
                    par_contenu.entry(miens[*m].contenu()).or_default().push(*m);
                }
            }
        }
        let mut vus = Vus {
            miens,
            memes_chemins: vec![Vec::new(); miens.len()],
            copies: vec![Vec::new(); miens.len()],
        };
        for (rang, fichiers) in autres.iter().enumerate() {
            for autre in fichiers.iter().filter(|f| regles::est_publiable(&f.chemin)) {
                let meme = par_chemin.get(autre.chemin.as_str()).copied();
                if let Some(m) = meme {
                    vus.memes_chemins[m].push((rang, autre));
                }
                if let Some(memes_contenus) = par_contenu.get_mut(&autre.contenu()) {
                    memes_contenus.retain(|&m| {
                        if Some(m) != meme {
                            vus.copies[m].push((rang, autre));
                        }
                        vus.copies[m].len() < COPIES_MAX
                    });
                }
            }
        }
        vus
    }

    fn du_genre(
        &self,
        genre: GenreDoublon,
        m: usize,
    ) -> impl Iterator<Item = (usize, &'a Fichier)> {
        let liste = match genre {
            GenreDoublon::Copie => &self.copies[m],
            _ => &self.memes_chemins[m],
        };
        let contenu = self.miens[m].contenu();
        let tous = genre != GenreDoublon::Identique;
        let retenu = move |(_, f): &(usize, &Fichier)| tous || f.contenu() == contenu;
        liste.clone().into_iter().filter(retenu)
    }

    fn juger(&self, membres: &[usize]) -> Option<(GenreDoublon, HashSet<usize>)> {
        let lu = |m: &usize| regles::classer(&self.miens[*m].chemin) != Classe::Inutile;
        let mut decident: Vec<usize> = membres.iter().copied().filter(lu).collect();
        if decident.is_empty() {
            decident = membres.to_vec();
        }
        let porteurs = |genre| {
            let mut ensembles = decident
                .iter()
                .map(|m| self.du_genre(genre, *m).map(|(autre, _)| autre).collect());
            let premier: HashSet<usize> = ensembles.next().unwrap_or_default();
            ensembles.fold(premier, |a, b: HashSet<usize>| &a & &b)
        };
        let entiers = porteurs(GenreDoublon::Identique);
        if !entiers.is_empty() {
            return Some((GenreDoublon::Identique, entiers));
        }
        let partout: HashSet<usize> = decident
            .iter()
            .flat_map(|m| self.memes_chemins[*m].iter().map(|(autre, _)| *autre))
            .collect();
        if !partout.is_empty() {
            return Some((GenreDoublon::Different, partout));
        }
        let entiers = porteurs(GenreDoublon::Copie);
        (!entiers.is_empty()).then_some((GenreDoublon::Copie, entiers))
    }
}

// ─── Retrait ─────────────────────────────────────────────────────────────────────────────────────

pub struct Retrait<'a> {
    pub id: &'a str,
    pub nom: &'a str,
    pub inventaire: &'a Inventaire,
    pub chemins: &'a [&'a str],
    pub version: Option<u32>,
    pub sauvegardes: &'a Sauvegardes,
}

pub fn retirer(retrait: &Retrait, suivi: Suivi) -> Resultat<Option<PathBuf>> {
    let inventaire = retrait.inventaire;
    let gestes = retrait
        .chemins
        .iter()
        .map(|chemin| {
            let (local, contenu) = inventaire
                .trouver(chemin)
                .ok_or_else(|| Erreur::dossier_change(chemin))?;
            Ok(Geste {
                chemin: local.chemin.clone(),
                reel: local.reel.clone(),
                avant: Some(*contenu),
                apres: None,
            })
        })
        .collect::<Resultat<Vec<_>>>()?;
    appliquer(
        Demande {
            dossier: &inventaire.dossier,
            id: retrait.id,
            nom: retrait.nom,
            gestes,
            deposer: &|geste, _, _| Err(Erreur::dossier_change(&geste.reel)),
            sauvegardes: retrait.sauvegardes,
            motif: Motif::Retrait,
            version: retrait.version,
            base: None,
        },
        suivi,
    )
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::essais::{photo, poser, Bac, Hasard};
    use crate::parcours::{inventorier, Cache};
    use std::collections::BTreeMap;
    use std::fs;
    use GenreDoublon::*;

    const GROS: u64 = 200 * 1024;

    fn f(chemin: &str, taille: u64, crc: u32) -> Fichier {
        Fichier {
            chemin: chemin.into(),
            taille,
            crc,
        }
    }

    type Vu<'a> = (&'a str, GenreDoublon, Vec<(usize, &'a str)>);

    fn vus<'a>(miens: &'a [Fichier], autres: &[&'a [Fichier]]) -> Vec<Vu<'a>> {
        let ailleurs = |t: &Trouve<'a>| {
            let liste = t.ailleurs.iter();
            liste.map(|(i, f)| (*i, f.chemin.as_str())).collect()
        };
        chercher(miens, autres)
            .iter()
            .map(|t| (t.fichier.chemin.as_str(), t.genre, ailleurs(t)))
            .collect()
    }

    #[test]
    fn trois_genres() {
        let miens = [
            f("sound/a.wav", 10, 1),
            f("sound/b.wav", 10, 2),
            f("sound/gros.wav", GROS, 3),
            f("sound/petit.wav", COPIE_MIN, 4),
            f("sound/seul.wav", GROS, 5),
        ];
        let un = [
            f("sound/b.wav", 11, 9),
            f("sound/a.wav", 10, 1),
            f("sound/copie.wav", GROS, 3),
            f("sound/copie2.wav", COPIE_MIN, 4),
            f("addon.json", GROS, 5),
            f("notes/seul.exe", GROS, 5),
        ];
        let deux = [f("sound/a.wav", 10, 7), f("sound/encore.wav", GROS, 3)];
        assert_eq!(
            vus(&miens, &[&un, &deux]),
            [
                ("sound/a.wav", Identique, vec![(0, "sound/a.wav")]),
                ("sound/b.wav", Different, vec![(0, "sound/b.wav")]),
                (
                    "sound/gros.wav",
                    Copie,
                    vec![(0, "sound/copie.wav"), (1, "sound/encore.wav")]
                ),
            ]
        );
        assert!(chercher(&miens, &[]).is_empty());
    }

    #[test]
    fn un_modele_compte_en_entier() {
        let modele = |nom: &str, crc: u32| {
            [
                f(&format!("models/{nom}.mdl"), 10, crc),
                f(&format!("models/{nom}.vvd"), GROS, crc + 1),
                f(&format!("models/{nom}.dx90.vtx"), 10, crc + 2),
                f(&format!("models/{nom}.dx80.vtx"), 10, crc + 3),
            ]
        };
        let miens = modele("m", 1);
        let genres = |autres: &[&[Fichier]]| {
            let trouves = chercher(&miens, autres);
            assert!(trouves.is_empty() || trouves.len() == 4, "en entier");
            trouves.first().map(|t| t.genre)
        };
        assert_eq!(genres(&[&miens]), Some(Identique));
        assert_eq!(genres(&[&miens[..3]]), Some(Identique), "sans le dx80");
        assert_eq!(genres(&[&miens[..2]]), Some(Different), "une partie");
        assert_eq!(genres(&[&miens[..2], &miens[2..]]), Some(Different));
        let mut change = miens.clone();
        change[0].crc = 99;
        assert_eq!(genres(&[&change]), Some(Different));
        assert_eq!(genres(&[&change, &miens]), Some(Identique));
        assert_eq!(genres(&[&modele("n", 1)]), Some(Copie), "renomme");
        assert_eq!(genres(&[&modele("n", 1)[..2]]), None);
        let partie = vus(&miens, &[&miens[..1]]);
        assert_eq!(partie[1], ("models/m.dx90.vtx", Different, vec![]));
    }

    #[test]
    fn comme_a_la_main() {
        for graine in 0..2_000 {
            let mut hasard = Hasard::nouveau(graine);
            let mut pack = |n: u64| -> Vec<Fichier> {
                let mut chemins: BTreeMap<String, Fichier> = BTreeMap::new();
                for _ in 0..n {
                    let chemin = format!("sound/{}.wav", hasard.sous(8));
                    let taille = [10, GROS][hasard.sous(2) as usize];
                    chemins.insert(chemin.clone(), f(&chemin, taille, hasard.sous(3) as u32));
                }
                chemins.into_values().collect()
            };
            let (miens, a, b) = (pack(5), pack(6), pack(6));
            let autres = [a.as_slice(), &b];
            let trouves = chercher(&miens, &autres);
            for mien in &miens {
                let tous = || autres.iter().flat_map(|a| a.iter());
                let meme = |f: &&Fichier| f.contenu() == mien.contenu();
                let ici = |f: &&Fichier| f.chemin == mien.chemin;
                let attendu = if tous().filter(ici).any(|f| meme(&f)) {
                    Some(Identique)
                } else if tous().any(|f| ici(&f)) {
                    Some(Different)
                } else {
                    let copie = mien.taille > COPIE_MIN && tous().any(|f| meme(&f));
                    copie.then_some(Copie)
                };
                let vu = trouves.iter().find(|t| t.fichier == mien);
                assert_eq!(vu.map(|t| t.genre), attendu, "graine {graine}");
                assert!(vu.is_none_or(|t| !t.ailleurs.is_empty()));
            }
        }
    }

    #[test]
    fn un_pack_piege() {
        let pack = |nom: &str| -> Vec<Fichier> {
            (0..10_000)
                .map(|n| f(&format!("sound/{nom}{n}.wav"), GROS, 1))
                .collect()
        };
        let (miens, siens) = (pack("a"), pack("b"));
        let debut = std::time::Instant::now();
        let trouves = chercher(&miens, &[&siens]);
        assert_eq!(trouves.len(), 10_000);
        assert!(trouves.iter().all(|t| t.ailleurs.len() == COPIES_MAX));
        assert!(debut.elapsed().as_secs() < 20, "{:?}", debut.elapsed());
    }

    #[test]
    fn retirer_garde_une_copie() {
        let bac = Bac::nouveau();
        let p = bac.chemin("p");
        poser(&p, "Sound/A.wav", b"a");
        poser(&p, "sound/b.wav", b"b");
        poser(&p, "sound/vide/c.wav", b"c");
        let sauvegardes = Sauvegardes::dans(&bac.chemin("s"));
        let lire = || inventorier(&p, &mut Cache::en_memoire(), Suivi::muet()).unwrap();
        let sortir = |inventaire: &Inventaire, chemins: &[&str]| {
            retirer(
                &Retrait {
                    id: "5",
                    nom: "Sons",
                    inventaire,
                    chemins,
                    version: Some(3),
                    sauvegardes: &sauvegardes,
                },
                Suivi::muet(),
            )
        };
        let avant = photo(&p);
        let inventaire = lire();
        assert!(sortir(&inventaire, &["sound/a.wav", "sound/z.wav"]).is_err());
        poser(&p, "sound/b.wav", b"X");
        assert!(sortir(&inventaire, &["sound/a.wav", "sound/b.wav"]).is_err());
        poser(&p, "sound/b.wav", b"b");
        assert_eq!(photo(&p), avant);

        let copie = sortir(&lire(), &["sound/a.wav", "sound/vide/c.wav"]).unwrap();
        assert_eq!(photo(&p).len(), 1);
        assert!(!p.join("sound/vide").exists());
        let gardee = sauvegardes.liste("5").unwrap().remove(0);
        assert_eq!(Some(&gardee.dossier), copie.as_ref());
        assert_eq!((gardee.motif, gardee.version), (Motif::Retrait, Some(3)));
        let remis = sauvegardes.restaurer(&gardee, &lire(), None, Suivi::muet());
        assert_eq!(remis.unwrap(), 2);
        assert_eq!(photo(&p), avant);
        assert!(fs::read_dir(p.join("Sound")).is_ok());
    }
}
