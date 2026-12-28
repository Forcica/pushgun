use super::*;
use crate::essais::Hasard;

fn classe_de(classe: Classe, chemins: &[&str]) {
    for chemin in chemins {
        assert_eq!(classer(chemin), classe, "{chemin}");
    }
}

#[test]
fn un_exemple_par_motif() {
    for motif in LISTE_OFFICIELLE {
        let exemple = motif.trim_start_matches('!').replace('*', "abc");
        let attendu = if motif.starts_with('!') {
            Classe::Interdit
        } else {
            Classe::Accepte
        };
        assert_eq!(classer(&exemple), attendu, "{motif} -> {exemple}");
    }
}

#[test]
fn etoile_traverse_les_dossiers() {
    classe_de(
        Classe::Accepte,
        &[
            "lua/autorun/client/a.lua",
            "materials/vgui/essai/icons/chat.png",
            "materials/models/statue/épée.vtf",
            "maps/graphs/rp.ain",
            "models/a/b/c.dx90.vtx",
            "resource/localization/fr/menu.properties",
            "gamemodes/karting/entities/entities/npc/init.lua",
            "gamemodes/karting/karting.txt",
            "data_static/a/b.json",
        ],
    );
}

#[test]
fn hors_liste_signale() {
    classe_de(
        Classe::Interdit,
        &[
            "materials/icone.tga",
            "materials/notes.txt",
            "materials/icone.gif",
            "models/a.sw.vtx",
            "models/a.360.vtx",
            "models/a.xbox.vtx",
            "gamemodes/karting/content/models/a.sw.vtx",
            "gamemodes/karting/docs/lisez.txt",
            "gamemodes/karting/docs/a.fgd",
            "resource/fonts/anton.otf",
            "resource/localization/menu.properties",
            "icone.vtf",
            "programme.exe",
            "lua/outil.exe",
            "lua.lua",
            "materials2/a.vtf",
            "lua/addon.json",
            "sound/a.flac",
            "!models/a.mdl",
        ],
    );
}

#[test]
fn inutiles() {
    classe_de(
        Classe::Inutile,
        &[
            "models/a.dx80.vtx",
            "gamemodes/karting/content/models/x/a.dx80.vtx",
        ],
    );
    classe_de(Classe::Interdit, &["materials/a.dx80.vtx"]);
    assert!(Classe::Inutile.est_suivi() && Classe::Accepte.est_suivi());
    assert!(!Classe::Ignore.est_suivi() && !Classe::Interdit.est_suivi());
}

#[test]
fn ignores_sans_bruit() {
    classe_de(
        Classe::Ignore,
        &[
            "addon.json",
            "thumbs.db",
            "materials/a/thumbs.db",
            "materials/desktop.ini",
            ".git/config",
            ".gitignore",
            "materials/.svn/a.vtf",
            "materials/.atelier/._eau.vtf",
            "materials/.atelier/notes.txt",
            "materials/.gitkeep",
            ".atelier/materials/eau.vtf",
            ".recuperation/journal.json",
            "materials/icone.psd",
            "maps/rp.vmf",
            "maps/rp.vmx",
            "models/src/a.blend",
            "models/src/a.blend1",
            "models/src/a.blend12",
            "models/src/a.qc",
            "notes.txt",
            "lisezmoi.md",
            "licence",
        ],
    );
    classe_de(Classe::Interdit, &["models/a.blender", "materials/licence"]);
}

#[test]
fn un_point_ne_cache_rien_au_jeu() {
    classe_de(
        Classe::Accepte,
        &[
            "materials/.atelier/eau.vmt",
            "materials/.atelier/.lac/eau.vtf",
            "models/statue/.essai/a.mdl",
            "sound/.voix.wav",
        ],
    );
    classe_de(Classe::Inutile, &["models/.essai/a.dx80.vtx"]);
}

#[test]
fn globe_comme_gmad() {
    let cas: &[(&str, &str, bool)] = &[
        ("a*c", "abbbc", true),
        ("a*c", "a/b/c", true),
        ("a*c", "ac", true),
        ("a*c", "acb", false),
        ("*.x", "a.x.x", true),
        ("a*b*c", "a__b__b_c", true),
        ("a?c", "abc", true),
        ("a?c", "ac", false),
        ("a*", "a", true),
        ("a", "", false),
        ("", "", true),
        ("*", "", true),
    ];
    for (motif, texte, attendu) in cas {
        assert_eq!(
            correspond(motif.as_bytes(), texte.as_bytes()),
            *attendu,
            "{motif} {texte}"
        );
    }
    let long = "a".repeat(5_000);
    assert!(!correspond(b"*a*a*a*a*b", long.as_bytes()));
}

#[test]
fn normalisation() {
    assert_eq!(
        normaliser("Materials\\VGUI\\Épée.VTF"),
        "materials/vgui/épée.vtf"
    );
    assert_eq!(normaliser("İ"), "İ");
    for texte in ["ÉÈÀÇ Œ ẞ Σς", "日本語.PNG", "a/B/c.Lua"] {
        let une_fois = normaliser(texte);
        assert_eq!(normaliser(&une_fois), une_fois);
    }
}

#[test]
fn chemins_surs() {
    for bon in [
        "lua/a.lua",
        "materials/épée de feu.vtf",
        "materials/日本.vmt",
        "materials/a..b.vtf",
        "models/com10.mdl",
        "models/console.mdl",
        "models/nulle.mdl",
        "models/comx.mdl",
        "sound/été/pluie.mp3",
    ] {
        assert_eq!(verifier_chemin(bon), Ok(()), "{bon}");
    }
}

#[test]
fn chemins_dangereux() {
    let long = format!("lua/{}.lua", "a".repeat(300));
    let tres_long = "a/".repeat(600) + "a.lua";
    for mauvais in [
        "",
        "/etc/passwd",
        "\\\\serveur\\partage\\a.lua",
        "\\\\?\\c:\\a.lua",
        "c:/windows/a.lua",
        "c:a.lua",
        "../a.lua",
        "lua/../../a.lua",
        "lua\\..\\..\\a.lua",
        "lua/./a.lua",
        "lua//a.lua",
        "lua/",
        "lua/a.lua:flux",
        "lua/a.lua::$data",
        "lua/con",
        "lua/con.lua",
        "lua/nul .lua",
        "lua/aux/a.lua",
        "lua/com1.lua",
        "lua/lpt9.x.lua",
        "lua/com¹.lua",
        "lua/conin$",
        "lua/a.lua.",
        "lua/a.lua ",
        "lua/dossier./a.lua",
        "lua/.. /a.lua",
        "lua/a\0.lua",
        "lua/a\n.lua",
        "lua/a?.lua",
        "lua/a*.lua",
        "lua/a|b.lua",
        &long,
        &tres_long,
    ] {
        assert!(verifier_chemin(mauvais).is_err(), "{mauvais:?}");
    }
}

#[test]
fn groupes_de_modeles() {
    for fin in ["mdl", "vvd", "phy", "ani", "dx90.vtx", "dx80.vtx", "sw.vtx"] {
        assert_eq!(
            groupe(&format!("models/a/tenue.{fin}")),
            Some("models/a/tenue")
        );
    }
    assert_eq!(groupe("models/a/tenue.v2.mdl"), Some("models/a/tenue.v2"));
    assert_eq!(groupe("models/a/.mdl"), None);
    assert_eq!(groupe("materials/a.vtf"), None);
    assert_eq!(cle("materials/a.vtf"), "materials/a.vtf");
    assert_eq!(cle("models/a.phy"), "models/a");
}

#[test]
fn types_d_assets() {
    for (chemin, attendu) in [
        ("materials/a.vtf", TypeAsset::Texture),
        ("materials/vgui/a.png", TypeAsset::Texture),
        ("materials/maps/rp_a/ciel.vtf", TypeAsset::Texture),
        ("materials/a.vmt", TypeAsset::Materiau),
        ("models/a.mdl", TypeAsset::Modele),
        ("models/a.dx90.vtx", TypeAsset::Modele),
        ("sound/a.ogg", TypeAsset::Son),
        ("maps/rp_a.bsp", TypeAsset::Map),
        ("maps/thumb/rp_a.png", TypeAsset::Map),
        ("maps/graphs/rp_a.ain", TypeAsset::Map),
        ("gamemodes/x/content/maps/a.nav", TypeAsset::Map),
        ("gamemodes/x/content/sound/a.wav", TypeAsset::Son),
        ("particles/a.pcf", TypeAsset::Particules),
        ("resource/fonts/a.ttf", TypeAsset::Police),
        ("lua/a.lua", TypeAsset::Autre),
        ("materials/colorcorrection/a.raw", TypeAsset::Autre),
        ("sans_extension", TypeAsset::Autre),
    ] {
        assert_eq!(type_d_asset(chemin), attendu, "{chemin}");
    }
    let resume = par_type(
        [
            ("models/a.mdl", 10),
            ("models/a.vvd", 20),
            ("models/b.mdl", 5),
            ("sound/a.wav", 40),
        ]
        .into_iter(),
    );
    let lu: Vec<_> = resume
        .iter()
        .map(|p| (p.type_asset, p.nombre, p.taille))
        .collect();
    assert_eq!(lu, [(TypeAsset::Son, 1, 40), (TypeAsset::Modele, 2, 35)]);
}

#[test]
fn dossiers_proposes() {
    assert!(dossier_proposable("Chaises-de-café"));
    assert!(!dossier_proposable("_retire_vieux"));
    assert!(!dossier_proposable(".git"));
    assert!(!dossier_proposable(""));
    for motif in LISTE_OFFICIELLE {
        let premier = motif.trim_start_matches('!').split('/').next().unwrap();
        assert!(est_dossier_de_gmod(premier), "{motif}");
    }
    assert!(est_dossier_de_gmod("Materials") && !est_dossier_de_gmod("textures"));
}

#[test]
fn les_dossiers_d_un_logiciel_sont_caches() {
    assert!(listes::A_UN_LOGICIEL.iter().all(|nom| est_cache(nom)));
}

#[test]
fn motif_comme_une_recherche_naive() {
    fn naif(motif: &[u8], texte: &[u8]) -> bool {
        match (motif.split_first(), texte.split_first()) {
            (None, reste) => reste.is_none(),
            (Some((b'*', suite)), None) => naif(suite, texte),
            (Some((b'*', suite)), Some((_, reste))) => naif(suite, texte) || naif(motif, reste),
            (Some((c, suite)), Some((o, reste))) => (*c == b'?' || c == o) && naif(suite, reste),
            (Some(_), None) => false,
        }
    }
    let mut hasard = Hasard::nouveau(7);
    let mut tirer = |signes: &[u8], max: u64| -> Vec<u8> {
        let longueur = hasard.sous(max + 1);
        let signe = |_| signes[hasard.sous(signes.len() as u64) as usize];
        (0..longueur).map(signe).collect()
    };
    let mut accords = 0;
    for _ in 0..200_000 {
        let (motif, texte) = (tirer(b"ab*?", 7), tirer(b"ab", 9));
        let attendu = naif(&motif, &texte);
        accords += usize::from(attendu);
        assert_eq!(correspond(&motif, &texte), attendu, "{motif:?} {texte:?}");
    }
    assert!((20_000..180_000).contains(&accords), "{accords}");
}

fn accepte_motif_par_motif(chemin: &str) -> bool {
    let mut valide = false;
    for motif in LISTE_OFFICIELLE {
        match motif.strip_prefix('!') {
            Some(exclu) => valide &= !correspond(exclu.as_bytes(), chemin.as_bytes()),
            None => valide = valide || correspond(motif.as_bytes(), chemin.as_bytes()),
        }
    }
    valide
}

fn classer_motif_par_motif(chemin: &str) -> Classe {
    let a_un_logiciel = |nom: &str| {
        nom.starts_with("._") || A_UN_LOGICIEL.iter().any(|n| n.eq_ignore_ascii_case(nom))
    };
    if chemin.split('/').any(a_un_logiciel) || est_ignore(chemin) {
        Classe::Ignore
    } else if !accepte_motif_par_motif(chemin) {
        match chemin.split('/').any(est_cache) {
            true => Classe::Ignore,
            false => Classe::Interdit,
        }
    } else if chemin.ends_with(".dx80.vtx") {
        Classe::Inutile
    } else {
        Classe::Accepte
    }
}

#[test]
fn chaque_motif_a_une_extension_et_un_dossier_sans_etoile() {
    for motif in LISTE_OFFICIELLE {
        let motif = motif.trim_start_matches('!');
        let fin = extension(motif).unwrap();
        assert!(!fin.is_empty() && !fin.contains(['*', '?', '/']), "{motif}");
        assert!(!motif.split('/').next().unwrap().contains('*'), "{motif}");
    }
}

#[test]
fn meme_reponse_que_motif_par_motif() {
    let morceaux = |motif: &str| -> Vec<String> {
        let motif = motif.trim_start_matches('!');
        motif.split(['/', '*']).map(str::to_owned).collect()
    };
    let mut noms: Vec<String> = LISTE_OFFICIELLE.iter().flat_map(|m| morceaux(m)).collect();
    noms.extend(A_UN_LOGICIEL.iter().map(|nom| (*nom).to_owned()));
    noms.extend(EXTENSIONS_DE_TRAVAIL.iter().map(|fin| format!("a.{fin}")));
    let divers = [
        ".",
        "..",
        "",
        " ",
        ".atelier",
        "._a",
        ".cache.vtf",
        "a",
        "a.b",
        "é.vtf",
        "content",
        "maps",
        "thumb",
        "colorcorrection",
        "logo.png",
        "icon24.png",
        "addon.json",
        "thumbs.db",
        ".vmt",
        "vmt",
        "a.vtf.",
        "a.VTF",
        ".sw.vtx",
        ".360.vtx",
        ".xbox.vtx",
        ".dx80.vtx",
    ];
    noms.extend(divers.map(str::to_owned));
    noms.sort();
    noms.dedup();

    let mut hasard = Hasard::nouveau(11);
    let mut un = |liste: &[String]| liste[hasard.sous(liste.len() as u64) as usize].clone();
    let mut vus: BTreeMap<String, usize> = BTreeMap::new();
    let mut comparer = |chemin: &str| {
        let classe = classer(chemin);
        assert_eq!(
            accepte_par_gmod(chemin),
            accepte_motif_par_motif(chemin),
            "{chemin:?}"
        );
        assert_eq!(classe, classer_motif_par_motif(chemin), "{chemin:?}");
        *vus.entry(format!("{classe:?}")).or_default() += 1;
    };
    let tours: Vec<String> = (0..8).map(|n| n.to_string()).collect();
    for motif in LISTE_OFFICIELLE {
        for _ in 0..1_500 {
            let mut chemin = String::new();
            for signe in motif.trim_start_matches('!').chars() {
                match signe {
                    '*' => chemin.push_str(&un(&noms)),
                    autre => chemin.push(autre),
                }
            }
            comparer(&chemin);
            comparer(&format!("{chemin}{}", un(&noms)));
            comparer(&format!("{}/{chemin}", un(&noms)));
        }
    }
    for _ in 0..200_000 {
        let morceaux = un(&tours).parse::<usize>().unwrap();
        let mut chemin = un(&noms);
        for _ in 0..morceaux {
            chemin.push_str(["/", "", ".", "/"][un(&tours).parse::<usize>().unwrap() % 4]);
            chemin.push_str(&un(&noms));
        }
        comparer(&chemin);
    }
    assert_eq!(vus.len(), 4, "{vus:?}");
    assert!(vus.values().all(|n| *n > 100), "{vus:?}");
}
