use coeur::erreur::CODES;
use coeur::langue::{variables, Langue};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn racine() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn cles(langue: Langue) -> BTreeSet<&'static str> {
    langue.modeles().keys().map(String::as_str).collect()
}

#[test]
fn chaque_langue_a_les_memes_cles_et_variables() {
    let anglais = Langue::SECOURS;
    assert_eq!(anglais.code(), "en");
    for langue in Langue::toutes() {
        assert_eq!(cles(langue), cles(anglais), "{}", langue.code());
        for (cle, modele) in langue.modeles() {
            let ou = format!("{} {cle} : {modele}", langue.code());
            let lues = variables(modele).unwrap_or_else(|| panic!("mal écrite, {ou}"));
            let attendues = variables(&anglais.modeles()[cle]).unwrap();
            assert_eq!(lues, attendues, "{ou}");
            assert!(!modele.trim().is_empty() && modele.trim() == modele, "{ou}");
            for piege in ["'{", "'}", "'#", "''", "<"] {
                assert!(!modele.contains(piege), "{piege} dans {ou}");
            }
        }
    }
}

#[test]
fn chaque_langue_est_dans_le_programme() {
    let dossiers: BTreeSet<String> = fs::read_dir(racine().join("langues"))
        .unwrap()
        .flatten()
        .filter(|d| d.path().join("moteur.json").is_file())
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .collect();
    let connues: BTreeSet<String> = Langue::toutes().map(|l| l.code().to_owned()).collect();
    assert_eq!(connues, dossiers, "une ligne par langue dans `FICHIERS`");
}

#[test]
fn chaque_code_a_sa_phrase() {
    let mut attendues = BTreeSet::new();
    for (code, noms, _) in CODES {
        let mut utiles = BTreeSet::new();
        for partie in ["titre", "detail"] {
            let cle = format!("erreur.{code}.{partie}");
            let modele = Langue::SECOURS.modeles().get(&cle);
            let modele = modele.unwrap_or_else(|| panic!("{cle} manque"));
            utiles.extend(variables(modele).unwrap());
            attendues.insert(cle);
        }
        let connues: BTreeSet<String> = noms.iter().map(|n| (*n).to_owned()).collect();
        assert_eq!(
            utiles, connues,
            "{code} : une valeur sans usage, ou l'inverse"
        );
    }
    let presentes: BTreeSet<String> = cles(Langue::SECOURS)
        .into_iter()
        .filter(|c| c.starts_with("erreur."))
        .map(str::to_owned)
        .collect();
    assert_eq!(presentes, attendues);
}

struct Ecrit {
    ligne: usize,
    texte: String,
}

fn textes_du_code(source: &str) -> Vec<Ecrit> {
    let tests = source.match_indices("#[cfg(").find(|(place, _)| {
        let mut lignes = source[*place..].lines();
        lignes.next().is_some_and(|l| l.contains("test"))
            && lignes
                .next()
                .is_some_and(|l| l.trim_start().starts_with("mod "))
    });
    let source = tests.map_or(source, |(place, _)| &source[..place]);
    let signes: Vec<char> = source.chars().collect();
    let voir = |place: usize| signes.get(place).copied().unwrap_or('\0');
    let (mut place, mut ligne) = (0, 1);
    let mut trouves = Vec::new();
    while place < signes.len() {
        let signe = signes[place];
        match signe {
            '/' if voir(place + 1) == '/' => {
                while place < signes.len() && signes[place] != '\n' {
                    place += 1;
                }
                continue;
            }
            '\'' if voir(place + 1) == '\\' => {
                place += 3;
                while voir(place) != '\'' {
                    place += 1;
                }
            }
            '\'' if voir(place + 2) == '\'' => place += 2,
            '"' => {
                let mut dieses = 0;
                while place > dieses && signes[place - 1 - dieses] == '#' {
                    dieses += 1;
                }
                let brut = place > dieses && signes[place - 1 - dieses] == 'r';
                let depart = ligne;
                let mut texte = String::new();
                place += 1;
                while place < signes.len() {
                    let fini = signes[place] == '"'
                        && (!brut || (1..=dieses).all(|n| voir(place + n) == '#'));
                    if fini {
                        break;
                    }
                    if signes[place] == '\\' && !brut {
                        texte.push(signes[place]);
                        place += 1;
                    }
                    ligne += usize::from(voir(place) == '\n');
                    texte.push(voir(place));
                    place += 1;
                }
                trouves.push(Ecrit {
                    ligne: depart,
                    texte,
                });
            }
            '\n' => ligne += 1,
            _ => {}
        }
        place += 1;
    }
    trouves
}

fn est_du_francais(texte: &str) -> bool {
    const MOTS: [&str; 61] = [
        "le",
        "la",
        "les",
        "un",
        "une",
        "du",
        "des",
        "de",
        "au",
        "aux",
        "est",
        "sont",
        "pas",
        "dans",
        "pour",
        "sur",
        "avec",
        "sans",
        "ce",
        "cette",
        "ces",
        "son",
        "sa",
        "ses",
        "et",
        "ou",
        "par",
        "plus",
        "rien",
        "aucun",
        "aucune",
        "ton",
        "ta",
        "tes",
        "que",
        "qui",
        "il",
        "elle",
        "fichier",
        "fichiers",
        "dossier",
        "dossiers",
        "envoi",
        "liste",
        "liens",
        "compte",
        "annonce",
        "adresse",
        "ouverture",
        "fermeture",
        "sauvegardes",
        "lecture",
        "reprise",
        "publier",
        "ligne",
        "en",
        "fiche",
        "titre",
        "taille",
        "autre",
        "nombre",
    ];
    let accent = |c: char| "àâäçéèêëîïôöùûüÿœæÀÂÇÉÈÊÎÔÙŒ«»".contains(c);
    let texte: String = texte
        .split('{')
        .map(|morceau| morceau.rsplit('}').next().unwrap_or_default())
        .collect();
    let mots: Vec<String> = texte
        .split(|c: char| !c.is_alphabetic())
        .filter(|m| !m.is_empty())
        .map(str::to_lowercase)
        .collect();
    texte.contains(accent)
        || (texte.contains(' ') && mots.len() > 1 && mots.iter().any(|m| MOTS.contains(&&**m)))
}

fn sources(dossier: &Path, trouvees: &mut Vec<PathBuf>) {
    for entree in fs::read_dir(dossier).unwrap().flatten() {
        let chemin = entree.path();
        if chemin.is_dir() {
            sources(&chemin, trouvees);
        } else if chemin.extension().is_some_and(|e| e == "rs") && !chemin.ends_with("tests.rs") {
            trouvees.push(chemin);
        }
    }
}

fn tout_le_code() -> Vec<(PathBuf, String)> {
    let mut trouvees = Vec::new();
    for dossier in [
        "crates/coeur/src",
        "crates/steam/src",
        "crates/steam/examples",
        "crates/moteur/src",
        "crates/mcp/src",
        "src-tauri/src",
    ] {
        sources(&racine().join(dossier), &mut trouvees);
    }
    let lire = |chemin: PathBuf| (chemin.clone(), fs::read_to_string(chemin).unwrap());
    trouvees.into_iter().map(lire).collect()
}

#[test]
fn aucune_phrase_francaise_dans_le_code() {
    assert!(est_du_francais("le dossier de travail"));
    assert!(est_du_francais("Arrêté"));
    assert!(!est_du_francais("the work folder contains one .gma"));
    assert!(!est_du_francais("materials/vgui"));
    let mut fautes = Vec::new();
    for (chemin, source) in tout_le_code() {
        let demonstration = racine().join("crates/steam/src/demo");
        if chemin.starts_with(&demonstration) || chemin == demonstration.with_extension("rs") {
            continue;
        }
        for Ecrit { ligne, texte } in textes_du_code(&source) {
            if est_du_francais(&texte) {
                fautes.push(format!("{}:{ligne} {texte}", chemin.display()));
            }
        }
    }
    assert!(fautes.is_empty(), "\n{}", fautes.join("\n"));
}

#[test]
fn aucune_cle_inutile() {
    let ecrits: BTreeSet<String> = tout_le_code()
        .iter()
        .flat_map(|(_, source)| textes_du_code(source))
        .map(|e| e.texte)
        .collect();
    for cle in cles(Langue::SECOURS) {
        let utile = match cle.split('.').next().unwrap() {
            "erreur" => true,
            "note" => cle
                .split('.')
                .skip(1)
                .all(|m| m == "un" || ecrits.contains(m)),
            "creation" => ecrits.contains(cle.rsplit('_').next().unwrap()),
            "envoi" => ecrits.contains(cle.rsplit('.').next().unwrap()),
            _ => ecrits.contains(cle),
        };
        assert!(utile, "{cle} ne sert à rien");
    }
}

fn phrases_de_l_installeur(fichier: &Path) -> Vec<(String, String)> {
    let lues = fs::read_to_string(fichier).unwrap();
    let lignes = lues.lines().filter_map(|l| l.strip_prefix("LangString "));
    let couper = |ligne: &str| {
        let (nom, reste) = ligne.split_once(' ').unwrap();
        let (_, texte) = reste.split_once(' ').unwrap();
        (nom.to_owned(), texte.to_owned())
    };
    lignes.map(couper).collect()
}

#[test]
fn l_installeur_a_les_memes_phrases_partout() {
    let lire = |nom: &str| -> serde_json::Value {
        let texte = fs::read_to_string(racine().join("src-tauri").join(nom)).unwrap();
        serde_json::from_str(&texte).unwrap()
    };
    let outil = lire("tauri.conf.json")["productName"].clone();
    let outil = outil.as_str().unwrap().to_lowercase();
    let nsis = lire("tauri.windows.conf.json")["bundle"]["windows"]["nsis"].clone();
    let fichiers = nsis["customLanguageFiles"].as_object().unwrap();
    let langues = nsis["languages"].as_array().unwrap();
    assert_eq!(langues[0], "English", "celle des langues qui manquent");
    let voulues: BTreeSet<&str> = langues.iter().filter_map(|l| l.as_str()).collect();
    assert_eq!(voulues, fichiers.keys().map(String::as_str).collect());

    let ouvrir = |langue: &str| {
        racine()
            .join("src-tauri")
            .join(fichiers[langue].as_str().unwrap())
    };
    let anglaises = phrases_de_l_installeur(&ouvrir("English"));
    let mut noms = BTreeSet::new();
    for langue in voulues {
        let fichier = ouvrir(langue);
        assert!(noms.insert(fichier.file_name().unwrap().to_owned()));
        let phrases = phrases_de_l_installeur(&fichier);
        assert_eq!(phrases.len(), anglaises.len(), "{langue}");
        for ((nom, texte), (attendu, anglais)) in phrases.iter().zip(&anglaises) {
            assert_eq!(nom, attendu, "{langue}");
            assert!(texte.len() > 2 && texte.ends_with('"'), "{langue} {nom}");
            assert!(!texte.to_lowercase().contains(&outil), "{langue} {nom}");
            for variable in ["${PRODUCTNAME}", "{{product_name}}", "$ExistingVersionKind"] {
                let ici = texte.contains(variable);
                assert_eq!(ici, anglais.contains(variable), "{langue} {nom}");
            }
        }
    }
}
