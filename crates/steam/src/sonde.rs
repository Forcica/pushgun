#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) enum Sonde {
    Ferme,
    SansCompte,
    Compte(u32),
    Inconnue,
}

#[cfg(windows)]
pub(crate) use windows::{dossier_de_steam, regarder};

#[cfg(not(windows))]
pub(crate) fn regarder() -> Sonde {
    Sonde::Inconnue
}

#[cfg(not(windows))]
pub(crate) fn dossier_de_steam() -> Option<std::path::PathBuf> {
    None
}

#[cfg(windows)]
mod windows {
    use super::Sonde;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    const UTILISATEUR: isize = 0x8000_0001_u32 as i32 as isize;
    const NOMBRE: u32 = 0x10;
    const TEXTE: u32 = 0x02;
    const ABSENT: i32 = 2;
    const ACCES_REFUSE: u32 = 5;
    const QUESTION_LIMITEE: u32 = 0x1000;
    const EN_VIE: u32 = 259;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(
            cle: isize,
            sous_cle: *const u16,
            valeur: *const u16,
            filtre: u32,
            genre: *mut u32,
            donnee: *mut u32,
            taille: *mut u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(droits: u32, heritage: i32, pid: u32) -> isize;
        fn GetExitCodeProcess(processus: isize, code: *mut u32) -> i32;
        fn QueryFullProcessImageNameW(
            processus: isize,
            options: u32,
            nom: *mut u16,
            taille: *mut u32,
        ) -> i32;
        fn CloseHandle(poignee: isize) -> i32;
        fn GetLastError() -> u32;
    }

    fn lire(valeur: &str) -> Result<Option<u32>, ()> {
        let large = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let cle = large(r"Software\Valve\Steam\ActiveProcess");
        let valeur = large(valeur);
        let (mut donnee, mut taille) = (0u32, 4u32);
        let resultat = unsafe {
            RegGetValueW(
                UTILISATEUR,
                cle.as_ptr(),
                valeur.as_ptr(),
                NOMBRE,
                std::ptr::null_mut(),
                &mut donnee,
                &mut taille,
            )
        };
        match resultat {
            0 => Ok(Some(donnee)),
            ABSENT => Ok(None),
            _ => Err(()),
        }
    }

    pub(crate) fn dossier_de_steam() -> Option<PathBuf> {
        let large = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let cle = large(r"Software\Valve\Steam");
        let valeur = large("SteamPath");
        let mut donnee = [0u16; 1024];
        let mut taille = size_of_val(&donnee) as u32;
        let resultat = unsafe {
            RegGetValueW(
                UTILISATEUR,
                cle.as_ptr(),
                valeur.as_ptr(),
                TEXTE,
                std::ptr::null_mut(),
                donnee.as_mut_ptr().cast(),
                &mut taille,
            )
        };
        let lu = donnee.split(|lettre| *lettre == 0).next()?;
        (resultat == 0 && !lu.is_empty()).then(|| PathBuf::from(OsString::from_wide(lu)))
    }

    fn est_steam(pid: u32) -> bool {
        unsafe {
            let processus = OpenProcess(QUESTION_LIMITEE, 0, pid);
            if processus == 0 {
                return GetLastError() == ACCES_REFUSE;
            }
            let mut code = 0;
            let vivant = GetExitCodeProcess(processus, &mut code) != 0 && code == EN_VIE;
            let mut nom = [0u16; 1024];
            let mut taille = nom.len() as u32;
            let nomme =
                QueryFullProcessImageNameW(processus, 0, nom.as_mut_ptr(), &mut taille) != 0;
            CloseHandle(processus);
            let nom = String::from_utf16_lossy(nom.get(..taille as usize).unwrap_or_default());
            vivant && (!nomme || nom.to_ascii_lowercase().ends_with(r"\steam.exe"))
        }
    }

    pub(crate) fn regarder() -> Sonde {
        match lire("pid") {
            Ok(None | Some(0)) => return Sonde::Ferme,
            Ok(Some(pid)) if !est_steam(pid) => return Sonde::Ferme,
            Ok(Some(_)) => {}
            Err(()) => return Sonde::Inconnue,
        }
        match lire("ActiveUser") {
            Ok(None | Some(0)) => Sonde::SansCompte,
            Ok(Some(compte)) => Sonde::Compte(compte),
            Err(()) => Sonde::Inconnue,
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn le_dossier_de_steam_est_celui_du_registre() {
            let dit = std::process::Command::new("reg")
                .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
                .output()
                .map(|sortie| String::from_utf8_lossy(&sortie.stdout).into_owned())
                .unwrap_or_default();
            let attendu = dit
                .lines()
                .find_map(|ligne| ligne.split_once("REG_SZ"))
                .map(|(_, chemin)| chemin.trim().to_owned());
            let lu = super::dossier_de_steam().map(|d| d.display().to_string());
            assert_eq!(lu, attendu);
        }
    }
}
