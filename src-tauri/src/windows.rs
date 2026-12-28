use crate::fenetre::remontrer;
use crate::lancement::nom;
use std::ffi::OsString;
use std::iter::once;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::ptr;
use tauri::AppHandle;
use tauri_winrt_notification::Toast;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

fn large(texte: &str) -> Vec<u16> {
    texte.encode_utf16().chain(once(0)).collect()
}

pub fn declarer(identifiant: &str, nom: &str) {
    let cle = large(&format!(r"Software\Classes\AppUserModelId\{identifiant}"));
    let (nom, valeur) = (large("DisplayName"), large(nom));
    let mut ouverte: HKEY = ptr::null_mut();
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(large(identifiant).as_ptr());
        let creee = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            cle.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            ptr::null(),
            &mut ouverte,
            ptr::null_mut(),
        );
        if creee == 0 {
            RegSetValueExW(
                ouverte,
                nom.as_ptr(),
                0,
                REG_SZ,
                valeur.as_ptr().cast(),
                (valeur.len() * 2) as u32,
            );
            RegCloseKey(ouverte);
        }
    }
}

pub fn est_installe(nom: &str) -> bool {
    let cle = large(&format!(
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{nom}"
    ));
    let valeur = large("InstallLocation");
    let mut lu = [0u16; 1024];
    let mut taille = size_of_val(&lu) as u32;
    let rendu = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            cle.as_ptr(),
            valeur.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            lu.as_mut_ptr().cast(),
            &mut taille,
        )
    };
    if rendu != 0 {
        return false;
    }
    let lu = lu.split(|c| *c == 0).next().unwrap_or_default();
    let lu = String::from_utf16_lossy(lu);
    let note = Path::new(lu.trim_matches('"'));
    let ici = std::env::current_exe().ok();
    let ici = ici.as_deref().and_then(Path::parent);
    let entier = |dossier: &Path| dossier.canonicalize().ok();
    ici.is_some_and(|ici| entier(ici).is_some() && entier(ici) == entier(note))
}

pub fn arreter_les_programmes(du_relais: &Path) {
    let moi = std::process::id();
    let Ok(ici) = std::env::current_exe() else {
        return;
    };
    let entier = |chemin: &Path| chemin.canonicalize().ok();
    let (Some(ici), dossier) = (entier(&ici), entier(du_relais)) else {
        return;
    };
    for pid in programmes().into_iter().filter(|pid| *pid != moi) {
        unsafe {
            let droits = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | SYNCHRONIZE;
            let processus = OpenProcess(droits, 0, pid);
            if processus.is_null() {
                continue;
            }
            let image = image_de(processus).and_then(|image| entier(&image));
            let a_nous = image.is_some_and(|image| {
                est_l_outil(&image, &ici) || dossier.as_ref().is_some_and(|d| image.starts_with(d))
            });
            if a_nous && TerminateProcess(processus, 0) != 0 {
                WaitForSingleObject(processus, 5_000);
            }
            CloseHandle(processus);
        }
    }
}

fn est_l_outil(image: &Path, ici: &Path) -> bool {
    let texte = |chemin: &Path| {
        let nom = chemin.file_name().unwrap_or_default();
        nom.to_string_lossy().to_lowercase()
    };
    let (nom, attendu) = (texte(image), texte(ici));
    let suite = nom.strip_prefix(&attendu);
    image.parent() == ici.parent()
        && suite.is_some_and(|s| s.is_empty() || (s.starts_with('.') && s.ends_with(".ancien")))
}

fn programmes() -> Vec<u32> {
    let mut trouves = Vec::new();
    unsafe {
        let liste = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if liste == INVALID_HANDLE_VALUE {
            return trouves;
        }
        let mut entree: PROCESSENTRY32W = std::mem::zeroed();
        entree.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut encore = Process32FirstW(liste, &mut entree);
        while encore != 0 {
            trouves.push(entree.th32ProcessID);
            encore = Process32NextW(liste, &mut entree);
        }
        CloseHandle(liste);
    }
    trouves
}

unsafe fn image_de(processus: HANDLE) -> Option<PathBuf> {
    let mut lu = vec![0u16; 32_768];
    let mut long = lu.len() as u32;
    let rendu = unsafe { QueryFullProcessImageNameW(processus, 0, lu.as_mut_ptr(), &mut long) };
    (rendu != 0).then(|| OsString::from_wide(&lu[..long as usize]).into())
}

pub fn langues() -> Vec<String> {
    let (mut nombre, mut taille) = (0, 0);
    let lues = unsafe {
        let demande = MUI_LANGUAGE_NAME;
        if GetUserPreferredUILanguages(demande, &mut nombre, ptr::null_mut(), &mut taille) == 0 {
            return Vec::new();
        }
        let mut lues = vec![0u16; taille as usize];
        if GetUserPreferredUILanguages(demande, &mut nombre, lues.as_mut_ptr(), &mut taille) == 0 {
            return Vec::new();
        }
        lues
    };
    lues.split(|c| *c == 0)
        .filter(|nom| !nom.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

pub fn notifier(app: &AppHandle, texte: &str) {
    let suite = app.clone();
    let _ = Toast::new(&app.config().identifier)
        .title(&nom(app.config()))
        .text1(texte)
        .on_activated(move |_| {
            remontrer(&suite);
            Ok(())
        })
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_programme_ecarte_reste_l_outil() {
        let ici = Path::new(r"C:\Outil\Pushgun.exe");
        let est = |image: &str| est_l_outil(Path::new(image), ici);
        assert!(est(r"C:\Outil\Pushgun.exe"));
        assert!(est(r"C:\Outil\pushgun.exe.4182730.ancien"));
        assert!(!est(r"C:\Outil\Pushgun.exe.copie"));
        assert!(!est(r"C:\Outil\Autre.exe"));
        assert!(!est(r"C:\Ailleurs\Pushgun.exe.4182730.ancien"));
    }
}
