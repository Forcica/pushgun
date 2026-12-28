use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use std::{fs, io, thread};

#[test]
#[ignore]
fn attendre() {
    let _ = io::stdin().read(&mut [0]);
}

pub fn vrai_programme() -> PathBuf {
    if cfg!(unix) {
        return PathBuf::from("/bin/cat");
    }
    std::env::current_exe().unwrap()
}

pub fn vraie_dll(nom: &str, version: &str) -> Vec<u8> {
    let chemins = std::env::var_os("PATH").unwrap_or_default();
    let a_cote = vrai_programme().parent().unwrap().to_owned();
    let mut dossiers = std::iter::once(a_cote).chain(std::env::split_paths(&chemins));
    let trouvee = dossiers.find_map(|dossier| fs::read(dossier.join(nom)).ok());
    let mut octets = trouvee.unwrap_or_default();
    octets.extend_from_slice(format!("dll {version}").as_bytes());
    octets
}

pub fn lancer(programme: &Path) -> Child {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(programme, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let ordre = ["--exact", "programmes::attendre", "--ignored"];
    let lance = Command::new(programme)
        .args(ordre.iter().filter(|_| cfg!(windows)))
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    thread::sleep(Duration::from_millis(500));
    lance.unwrap()
}
