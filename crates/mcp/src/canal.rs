use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::io;
use std::path::Path;
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt,
};

#[cfg(not(windows))]
#[path = "canal/unix.rs"]
mod systeme;
#[cfg(windows)]
#[path = "canal/windows.rs"]
mod systeme;

pub use systeme::Ecoute;

pub const PROTOCOLE: u32 = 1;
pub const DEMANDE_MAX: usize = 1 << 20;
pub const REPONSE_MAX: usize = 32 << 20;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bonjour {
    pub protocole: u32,
    pub nom: String,
    pub version: Option<String>,
    #[serde(default)]
    pub lecture: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Appel {
    pub id: u64,
    pub outil: String,
    #[serde(default)]
    pub arguments: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Image {
    pub mime: String,
    pub base64: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reponse {
    pub id: u64,
    pub texte: String,
    pub donnees: Value,
    pub images: Vec<Image>,
    pub erreur: bool,
}

pub trait Flux: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Flux for T {}

// ─── Adresse ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresse(systeme::Lieu);

impl Adresse {
    pub fn de(identifiant: &str, demonstration: Option<&Path>) -> io::Result<Self> {
        let suite = match demonstration {
            Some(dossier) => format!("-{:016x}", empreinte(&std::path::absolute(dossier)?)),
            None => String::new(),
        };
        Ok(Self(systeme::lieu(&format!("{identifiant}-mcp{suite}"))?))
    }

    pub async fn joindre(&self) -> io::Result<Box<dyn Flux>> {
        systeme::joindre(&self.0).await
    }
}

pub(crate) fn empreinte(chemin: &Path) -> u64 {
    let texte = chemin.to_string_lossy().replace('\\', "/");
    let texte = texte.trim_end_matches('/').to_lowercase();
    texte.bytes().fold(0xcbf2_9ce4_8422_2325, |h, octet| {
        (h ^ u64::from(octet)).wrapping_mul(0x0100_0000_01b3)
    })
}

// ─── Lecture et écriture ─────────────────────────────────────────────────────────────────────────

pub async fn lire<T: for<'a> Deserialize<'a>>(
    flux: &mut (impl AsyncBufRead + Unpin),
    max: usize,
) -> io::Result<Option<T>> {
    let mut ligne = Vec::new();
    let lus = flux.take(max as u64).read_until(b'\n', &mut ligne).await?;
    if lus == 0 {
        return Ok(None);
    }
    if ligne.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "truncated or oversized message",
        ));
    }
    Ok(Some(serde_json::from_slice(&ligne)?))
}

pub async fn ecrire(
    flux: &mut (impl AsyncWrite + Unpin),
    message: &impl Serialize,
) -> io::Result<()> {
    let mut ligne = serde_json::to_vec(message)?;
    ligne.push(b'\n');
    flux.write_all(&ligne).await?;
    flux.flush().await
}
