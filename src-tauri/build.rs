use std::path::{Path, PathBuf};
use std::{env, fs};

const DLL: &str = "steam_api64.dll";
const PAQUET: &str = "steamworks-sys";
const VERSION: &str = "0.13.0";
const TAILLE: usize = 317_080;
const CRC: u32 = 0xC8BD_FF80;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        poser_la_dll();
    }
    tauri_build::build()
}

fn poser_la_dll() {
    let ici = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let verrou = ici.join("../Cargo.lock");
    println!("cargo:rerun-if-changed={}", verrou.display());
    let verrou = fs::read_to_string(verrou).unwrap().replace('\r', "");
    let attendu = format!("name = \"{PAQUET}\"\nversion = \"{VERSION}\"\n");
    assert!(
        verrou.contains(&attendu),
        "{PAQUET} is not {VERSION} any more: check {DLL}, then update build.rs"
    );
    let source = trouver().unwrap_or_else(|| panic!("{DLL} not found in {PAQUET} {VERSION}"));
    let octets = fs::read(&source).unwrap();
    assert!(
        octets.len() == TAILLE && crc32fast::hash(&octets) == CRC,
        "{} is not the expected file",
        source.display()
    );
    let dossier = ici.join("steam");
    let cible = dossier.join(DLL);
    if fs::read(&cible).is_ok_and(|posee| posee == octets) {
        return;
    }
    fs::create_dir_all(dossier).unwrap();
    fs::write(cible, octets).unwrap();
}

fn trouver() -> Option<PathBuf> {
    let cargo = env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| {
        let maison = env::var_os("USERPROFILE").or(env::var_os("HOME"))?;
        Some(Path::new(&maison).join(".cargo"))
    })?;
    let depots = fs::read_dir(cargo.join("registry/src")).ok()?;
    let mut chemins = depots.flatten().map(|depot| {
        let paquet = depot.path().join(format!("{PAQUET}-{VERSION}"));
        paquet.join("lib/steam/redistributable_bin/win64").join(DLL)
    });
    chemins.find(|chemin| chemin.is_file())
}
