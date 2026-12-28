use super::{Adresse, Flux};
use std::ffi::c_void;
use std::io;
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;
use std::time::Duration;
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
use windows_sys::Win32::Foundation::{
    CloseHandle, LocalFree, ERROR_PIPE_BUSY, ERROR_SUCCESS, HANDLE,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetSecurityInfo,
    SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenUser, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub type Lieu = String;

pub fn lieu(nom: &str) -> io::Result<Lieu> {
    Ok(format!(r"\\.\pipe\{nom}-{}", compte()?))
}

// ─── Compte ──────────────────────────────────────────────────────────────────────────────────────

fn reussi(resultat: i32) -> io::Result<()> {
    if resultat == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn en_texte(sid: PSID) -> io::Result<String> {
    let mut texte = null_mut();
    unsafe {
        reussi(ConvertSidToStringSidW(sid, &mut texte))?;
        let long = (0..).take_while(|&n| *texte.add(n) != 0).count();
        let copie = String::from_utf16_lossy(std::slice::from_raw_parts(texte, long));
        LocalFree(texte.cast());
        Ok(copie)
    }
}

fn compte() -> io::Result<String> {
    let mut jeton: HANDLE = null_mut();
    let mut place = [0u64; 32];
    let mut ecrits = 0;
    unsafe {
        reussi(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut jeton,
        ))?;
        let lu = reussi(GetTokenInformation(
            jeton,
            TokenUser,
            place.as_mut_ptr().cast::<c_void>(),
            size_of_val(&place) as u32,
            &mut ecrits,
        ));
        CloseHandle(jeton);
        lu?;
        en_texte((*place.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

fn proprietaire(tube: &impl AsRawHandle) -> io::Result<String> {
    let mut sid = null_mut();
    let mut description: PSECURITY_DESCRIPTOR = null_mut();
    unsafe {
        let code = GetSecurityInfo(
            tube.as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut sid,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut description,
        );
        if code != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let texte = en_texte(sid);
        LocalFree(description);
        texte
    }
}

// ─── Tube ────────────────────────────────────────────────────────────────────────────────────────

pub async fn joindre(lieu: &Lieu) -> io::Result<Box<dyn Flux>> {
    let mut essais = 0;
    let tube = loop {
        match ClientOptions::new().open(lieu) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && essais < 40 => {
                essais += 1;
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            autre => break autre?,
        }
    };
    if proprietaire(&tube)? == compte()? {
        Ok(Box::new(tube))
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

pub struct Ecoute {
    lieu: Lieu,
    prochain: NamedPipeServer,
}

impl Ecoute {
    pub fn ouvrir(adresse: &Adresse) -> io::Result<Self> {
        match ClientOptions::new().open(&adresse.0) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            _ => return Err(io::ErrorKind::AddrInUse.into()),
        }
        Ok(Self {
            lieu: adresse.0.clone(),
            prochain: creer(&adresse.0, true)?,
        })
    }

    pub async fn accepter(&mut self) -> io::Result<Box<dyn Flux>> {
        self.prochain.connect().await?;
        let suivant = creer(&self.lieu, false)?;
        Ok(Box::new(std::mem::replace(&mut self.prochain, suivant)))
    }
}

fn creer(lieu: &Lieu, premier: bool) -> io::Result<NamedPipeServer> {
    let compte = compte()?;
    let regle = format!("O:{compte}D:P(D;;GA;;;NU)(A;;GA;;;{compte})\0");
    let regle: Vec<u16> = regle.encode_utf16().collect();
    let mut description: PSECURITY_DESCRIPTOR = null_mut();
    unsafe {
        reussi(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            regle.as_ptr(),
            SDDL_REVISION_1,
            &mut description,
            null_mut(),
        ))?;
        let mut attributs = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: description,
            bInheritHandle: 0,
        };
        let tube = ServerOptions::new()
            .first_pipe_instance(premier)
            .reject_remote_clients(true)
            .create_with_security_attributes_raw(lieu, (&raw mut attributs).cast());
        LocalFree(description);
        tube
    }
}
