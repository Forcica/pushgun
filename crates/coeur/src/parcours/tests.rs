use super::*;
use crate::essais::{poser, vieillir, Bac};
use crate::Suivi;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

fn chemins(parcours: &Parcours) -> Vec<&str> {
    parcours
        .fichiers
        .iter()
        .map(|f| f.chemin.as_str())
        .collect()
}

fn inventaire(dossier: &Path, cache: &mut Cache) -> Inventaire {
    inventorier(dossier, cache, Suivi::muet()).unwrap()
}

#[test]
fn liste_un_dossier() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("Pack à moi");
    poser(&pack, "Materials/VGUI/Épée.VTF", b"abc");
    poser(&pack, "lua/autorun/a.lua", b"");
    poser(&pack, "materials/notes.psd", b"x");
    poser(&pack, "materials/icone.tga", b"xy");
    poser(&pack, "materials/.Atelier/eau.vmt", b"eau");
    poser(&pack, "materials/.Atelier/.SVN/entries.vmt", b"x");
    poser(&pack, ".git/config", b"x");
    poser(&pack, "addon.json", b"{}");
    let parcours = parcourir(&pack).unwrap();
    assert!(parcours.problemes.is_empty(), "{:?}", parcours.problemes);
    assert_eq!(
        chemins(&parcours),
        [
            "lua/autorun/a.lua",
            "materials/.atelier/eau.vmt",
            "materials/icone.tga",
            "materials/vgui/épée.vtf"
        ]
    );
    assert_eq!(parcours.fichiers[1].reel, "materials/.Atelier/eau.vmt");
    assert_eq!(parcours.fichiers[3].reel, "Materials/VGUI/Épée.VTF");
    assert_eq!(parcours.fichiers[3].taille, 3);
    assert_eq!(parcours.fichiers[2].classe, Classe::Interdit);
    assert_eq!(parcours.ignores, 4);
}

#[test]
fn fichiers_exclus() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("p");
    for chemin in [
        "lua/a.lua",
        "Lua/Dev/essai.lua",
        "lua/outil.exe",
        "models/m.mdl",
        "models/M.PHY",
    ] {
        poser(&pack, chemin, b"x");
    }
    poser(
        &pack,
        "addon.json",
        br#"{"title":"P","ignore":["*.phy","lua/dev/*","*.exe"]}"#,
    );
    let lu = inventaire(&pack, &mut Cache::en_memoire());
    let fichiers = lu.fichiers().unwrap();
    let noms: Vec<&str> = fichiers.iter().map(|f| f.chemin.as_str()).collect();
    assert_eq!(noms, ["lua/a.lua", "models/m.mdl"]);
    assert!(lu.interdits.is_empty(), "plus rien a signaler");
    assert_eq!(lu.ignores, 4, "les trois exclus et addon.json");

    poser(&pack, "addon.json", br#"{"ignore":["*.phy",]}"#);
    let e = inventaire(&pack, &mut Cache::en_memoire()).fichiers();
    assert!(e.unwrap_err().est("addon_json_illisible"));
}

#[cfg(unix)]
#[test]
fn raccourci_exclu() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("p");
    poser(&pack, "lua/a.lua", b"x");
    std::os::unix::fs::symlink(bac.chemin("ailleurs"), pack.join("sources")).unwrap();
    assert!(!parcourir(&pack).unwrap().problemes.is_empty());
    poser(&pack, "addon.json", br#"{"ignore":["sources"]}"#);
    assert!(parcourir(&pack).unwrap().problemes.is_empty());
}

#[test]
fn dossier_absent_ou_fichier() {
    let bac = Bac::nouveau();
    assert!(parcourir(&bac.chemin("rien"))
        .unwrap_err()
        .est("dossier_absent"));
    poser(&bac.chemin(""), "fichier", b"");
    assert!(parcourir(&bac.chemin("fichier"))
        .unwrap_err()
        .est("dossier_absent"));
}

#[test]
fn chemins_tres_longs() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    let long = format!(
        "materials/{}/a.vmt",
        vec!["dossier_plutot_long_é"; 18].join("/")
    );
    assert!(long.len() > 300);
    poser(&pack, &long, b"abc");
    let inventaire = inventaire(&pack, &mut Cache::en_memoire());
    assert_eq!(inventaire.fichiers().unwrap()[0].chemin, long);
}

#[cfg(unix)]
#[test]
fn collisions_liens_et_dossiers_illisibles() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    poser(&pack, "lua/A.lua", b"1");
    poser(&pack, "lua/a.lua", b"2");
    poser(&bac.chemin("ailleurs"), "secret.vtf", b"2");
    std::os::unix::fs::symlink(bac.chemin("ailleurs"), pack.join("materials")).unwrap();
    std::os::unix::fs::symlink(bac.chemin("ailleurs"), pack.join(".cache")).unwrap();
    poser(&pack, "lua/mauvais\\nom.lua", b"2");
    let parcours = parcourir(&pack).unwrap();
    let codes: Vec<_> = parcours.problemes.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(codes, ["lien", "nom_interdit", "collision_casse"]);
    assert_eq!(chemins(&parcours), ["lua/a.lua"]);
    let inventaire = inventaire(&pack, &mut Cache::en_memoire());
    assert!(inventaire.fichiers().is_err());
    assert!(!inventaire.est_vide());
}

#[test]
fn cache_sans_relecture() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    for i in 0..20 {
        poser(
            &pack,
            &format!("lua/{i}.lua"),
            format!("print({i})").as_bytes(),
        );
        vieillir(&pack.join(format!("lua/{i}.lua")), 100);
    }
    let fichier = bac.chemin("cache/5.json");
    let mut cache = Cache::ouvrir(&fichier, &pack);
    let premier = inventaire(&pack, &mut cache);
    assert_eq!(premier.relus, 20);
    cache.enregistrer().unwrap();

    let mut cache = Cache::ouvrir(&fichier, &pack);
    let second = inventaire(&pack, &mut cache);
    assert_eq!(second.relus, 0);
    assert_eq!(second.suivis, premier.suivis);
    assert!(!cache.modifie);

    poser(&pack, "lua/3.lua", b"print(9)");
    fs::remove_file(pack.join("lua/4.lua")).unwrap();
    let troisieme = inventaire(&pack, &mut cache);
    assert_eq!(troisieme.relus, 1);
    assert_eq!(troisieme.suivis.len(), 19);
    assert_eq!(
        troisieme.trouver("lua/3.lua").unwrap().1.crc,
        crc32fast::hash(b"print(9)")
    );
    assert!(troisieme.trouver("lua/4.lua").is_none());

    fs::write(&fichier, b"{abime").unwrap();
    assert!(Cache::ouvrir(&fichier, &pack).entrees.is_empty());
    cache.enregistrer().unwrap();
    assert!(Cache::ouvrir(&fichier, &bac.chemin("autre"))
        .entrees
        .is_empty());
}

#[test]
fn fichier_tout_juste_modifie_jamais_en_cache() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    poser(&pack, "lua/a.lua", b"un");
    let date = fs::metadata(pack.join("lua/a.lua"))
        .unwrap()
        .modified()
        .unwrap();
    let mut cache = Cache::en_memoire();
    inventaire(&pack, &mut cache);
    poser(&pack, "lua/a.lua", b"de");
    let f = fs::OpenOptions::new()
        .write(true)
        .open(pack.join("lua/a.lua"))
        .unwrap();
    f.set_modified(date).unwrap();
    drop(f);
    let apres = inventaire(&pack, &mut cache);
    assert_eq!(apres.relus, 1);
    assert_eq!(apres.suivis[0].1.crc, crc32fast::hash(b"de"));
}

#[test]
fn fichier_modifie_pendant_la_lecture() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    let gros = pack.join("sound/gros.wav");
    poser(&pack, "sound/gros.wav", &vec![1; 3 * disque::BLOC]);
    vieillir(&gros, 100);
    let fois = AtomicU64::new(0);
    let jamais = AtomicBool::new(false);

    let une_fois = |fait: u64, _: u64| {
        if fait > 0 && fois.fetch_add(1, Ordering::SeqCst) == 0 {
            fs::write(&gros, vec![2; 3 * disque::BLOC]).unwrap();
        }
    };
    let mut cache = Cache::en_memoire();
    let i = inventorier(&pack, &mut cache, Suivi::nouveau(&une_fois, &jamais)).unwrap();
    assert_eq!(
        i.suivis[0].1.crc,
        crc32fast::hash(&vec![2; 3 * disque::BLOC])
    );
    assert!(cache.entrees.is_empty());

    let sans_cesse = |fait: u64, _: u64| {
        if fait > 0 {
            let n = 10 + fois.fetch_add(1, Ordering::SeqCst) as usize;
            fs::write(&gros, vec![3; 3 * disque::BLOC + n]).unwrap();
        }
    };
    let i = inventorier(&pack, &mut cache, Suivi::nouveau(&sans_cesse, &jamais)).unwrap();
    assert!(i.fichiers().unwrap_err().est("dossier_change"));
}

#[test]
fn annulation() {
    let bac = Bac::nouveau();
    let pack = bac.chemin("pack");
    poser(&pack, "lua/a.lua", b"un");
    let oui = AtomicBool::new(true);
    let rien = |_: u64, _: u64| {};
    let e = inventorier(&pack, &mut Cache::en_memoire(), Suivi::nouveau(&rien, &oui));
    assert!(e.unwrap_err().est("annule"));
}
