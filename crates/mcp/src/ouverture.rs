use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn lancer(programme: &Path, arguments: &[OsString]) -> io::Result<()> {
    let mut commande = Command::new(programme);
    commande
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    return windows::lancer(programme, commande);
    #[cfg(not(windows))]
    commande.spawn().map(drop)
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{
        SetHandleInformation, ERROR_INSUFFICIENT_BUFFER, HANDLE_FLAG_INHERIT,
    };
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
    use windows_sys::Win32::System::Console::{
        GetStdHandle, STD_ERROR_HANDLE, STD_INPUT_HANDLE, STD_OUTPUT_HANDLE,
    };
    use windows_sys::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;

    pub fn lancer(programme: &Path, mut commande: Command) -> io::Result<()> {
        if dans_un_paquet() {
            return par_l_explorateur(programme, &commande);
        }
        ne_pas_transmettre();
        commande
            .creation_flags(CREATE_BREAKAWAY_FROM_JOB)
            .spawn()
            .or_else(|_| commande.creation_flags(0).spawn())
            .map(drop)
    }

    fn dans_un_paquet() -> bool {
        let mut long = 0;
        unsafe { GetCurrentPackageFullName(&mut long, null_mut()) == ERROR_INSUFFICIENT_BUFFER }
    }

    fn par_l_explorateur(programme: &Path, commande: &Command) -> io::Result<()> {
        if commande.get_args().next().is_some() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let racine = std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?;
        Command::new(Path::new(&racine).join("explorer.exe"))
            .arg(programme)
            .spawn()
            .map(drop)
    }

    fn ne_pas_transmettre() {
        for sortie in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            unsafe { SetHandleInformation(GetStdHandle(sortie), HANDLE_FLAG_INHERIT, 0) };
        }
    }
}
