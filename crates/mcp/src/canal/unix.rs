use super::{Adresse, Flux};
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::PathBuf;
use tokio::net::{UnixListener, UnixStream};

pub type Lieu = PathBuf;

pub fn lieu(nom: &str) -> io::Result<Lieu> {
    let compte = fs::metadata("/proc/self")?.uid();
    let dossier = std::env::temp_dir().join(format!("canal-{compte}"));
    Ok(dossier.join(nom))
}

fn verifier(lieu: &Lieu) -> io::Result<()> {
    let dossier = lieu.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let infos = fs::symlink_metadata(dossier)?;
    let notre = infos.is_dir() && infos.uid() == fs::metadata("/proc/self")?.uid();
    if notre && infos.mode() & 0o077 == 0 {
        Ok(())
    } else {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

pub async fn joindre(lieu: &Lieu) -> io::Result<Box<dyn Flux>> {
    verifier(lieu)?;
    match UnixStream::connect(lieu).await {
        Ok(flux) => Ok(Box::new(flux)),
        Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => {
            Err(io::ErrorKind::NotFound.into())
        }
        Err(e) => Err(e),
    }
}

pub struct Ecoute {
    socket: UnixListener,
    lieu: Lieu,
}

impl Ecoute {
    pub fn ouvrir(adresse: &Adresse) -> io::Result<Self> {
        let lieu = adresse.0.clone();
        let dossier = lieu.parent().ok_or(io::ErrorKind::InvalidInput)?;
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dossier)?;
        verifier(&lieu)?;
        if std::os::unix::net::UnixStream::connect(&lieu).is_ok() {
            return Err(io::ErrorKind::AddrInUse.into());
        }
        let _ = fs::remove_file(&lieu);
        Ok(Self {
            socket: UnixListener::bind(&lieu)?,
            lieu,
        })
    }

    pub async fn accepter(&mut self) -> io::Result<Box<dyn Flux>> {
        Ok(Box::new(self.socket.accept().await?.0))
    }
}

impl Drop for Ecoute {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.lieu);
    }
}
