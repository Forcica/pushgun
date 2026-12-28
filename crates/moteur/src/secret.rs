use coeur::Resultat;
use parking_lot::Mutex;

pub trait Coffre: Send + Sync {
    fn lire(&self) -> Option<String>;
    fn ecrire(&self, secret: Option<&str>) -> Resultat<()>;
}

#[derive(Default)]
pub struct CoffreEnMemoire(Mutex<Option<String>>);

impl Coffre for CoffreEnMemoire {
    fn lire(&self) -> Option<String> {
        self.0.lock().clone()
    }

    fn ecrire(&self, secret: Option<&str>) -> Resultat<()> {
        *self.0.lock() = secret.map(str::to_owned);
        Ok(())
    }
}

#[cfg(windows)]
pub use windows::CoffreWindows;

#[cfg(windows)]
mod windows {
    use super::Coffre;
    use coeur::{Erreur, Resultat};
    use std::{io, ptr};
    use windows_sys::Win32::Foundation::ERROR_NOT_FOUND;
    use windows_sys::Win32::Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    };

    pub struct CoffreWindows {
        cible: Vec<u16>,
        compte: Vec<u16>,
    }

    fn large(texte: &str) -> Vec<u16> {
        texte.encode_utf16().chain([0]).collect()
    }

    impl CoffreWindows {
        pub fn nouveau(nom: &str) -> Self {
            CoffreWindows {
                cible: large(nom),
                compte: large("webhook"),
            }
        }
    }

    impl Coffre for CoffreWindows {
        fn lire(&self) -> Option<String> {
            let mut lu: *mut CREDENTIALW = ptr::null_mut();
            unsafe {
                if CredReadW(self.cible.as_ptr(), CRED_TYPE_GENERIC, 0, &mut lu) == 0
                    || lu.is_null()
                {
                    return None;
                }
                let taille = (*lu).CredentialBlobSize as usize;
                let octets = if (*lu).CredentialBlob.is_null() {
                    Vec::new()
                } else {
                    std::slice::from_raw_parts((*lu).CredentialBlob, taille).to_vec()
                };
                CredFree(lu.cast());
                String::from_utf8(octets).ok().filter(|s| !s.is_empty())
            }
        }

        fn ecrire(&self, secret: Option<&str>) -> Resultat<()> {
            let refus = || {
                let e = io::Error::last_os_error();
                Erreur::inattendu(format!("Windows Credential Manager refused: {e}"))
            };
            let Some(secret) = secret else {
                let efface = unsafe { CredDeleteW(self.cible.as_ptr(), CRED_TYPE_GENERIC, 0) };
                let absent =
                    io::Error::last_os_error().raw_os_error() == Some(ERROR_NOT_FOUND as i32);
                return if efface != 0 || absent {
                    Ok(())
                } else {
                    Err(refus())
                };
            };
            let mut octets = secret.as_bytes().to_vec();
            let mut fiche: CREDENTIALW = unsafe { std::mem::zeroed() };
            fiche.Type = CRED_TYPE_GENERIC;
            fiche.TargetName = self.cible.as_ptr().cast_mut();
            fiche.UserName = self.compte.as_ptr().cast_mut();
            fiche.CredentialBlob = octets.as_mut_ptr();
            fiche.CredentialBlobSize = octets.len() as u32;
            fiche.Persist = CRED_PERSIST_LOCAL_MACHINE;
            if unsafe { CredWriteW(&fiche, 0) } == 0 {
                return Err(refus());
            }
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn aller_retour() {
            let coffre = CoffreWindows::nouveau("essai-automatique/webhook");
            coffre.ecrire(None).unwrap();
            assert_eq!(coffre.lire(), None);
            coffre.ecrire(Some("https://exemple/é")).unwrap();
            assert_eq!(coffre.lire().as_deref(), Some("https://exemple/é"));
            coffre.ecrire(None).unwrap();
            assert_eq!(coffre.lire(), None);
        }
    }
}
