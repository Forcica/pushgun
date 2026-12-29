use super::JETON;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct FauxDiscord {
    pub(super) prefixe: String,
    messages: Arc<Mutex<Vec<serde_json::Value>>>,
    chemins: Arc<Mutex<Vec<String>>>,
    reponses: Arc<Mutex<VecDeque<u16>>>,
}

impl FauxDiscord {
    pub(super) fn nouveau() -> Self {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let prefixe = format!("http://{}/", ecoute.local_addr().unwrap());
        let messages: Arc<Mutex<Vec<serde_json::Value>>> = Arc::default();
        let reponses: Arc<Mutex<VecDeque<u16>>> = Arc::default();
        let chemins: Arc<Mutex<Vec<String>>> = Arc::default();
        let (recus, codes) = (messages.clone(), reponses.clone());
        let vus = chemins.clone();
        std::thread::spawn(move || {
            for client in ecoute.incoming().flatten() {
                let code = codes.lock().unwrap().pop_front().unwrap_or(200);
                servir(client, code, &recus, &vus);
            }
        });
        FauxDiscord {
            prefixe,
            messages,
            chemins,
            reponses,
        }
    }

    pub fn adresse(&self) -> String {
        format!("{}api/webhooks/1/{JETON}", self.prefixe)
    }
    #[allow(dead_code)]
    pub fn prefixe(&self) -> &str {
        &self.prefixe
    }
    #[allow(dead_code)]
    pub fn chemins(&self) -> Vec<String> {
        self.chemins.lock().unwrap().clone()
    }
    pub fn messages(&self) -> Vec<serde_json::Value> {
        self.messages.lock().unwrap().clone()
    }
    pub fn repondre(&self, codes: &[u16]) {
        self.reponses.lock().unwrap().extend(codes);
    }
}

fn servir(
    mut client: TcpStream,
    code: u16,
    recus: &Mutex<Vec<serde_json::Value>>,
    chemins: &Mutex<Vec<String>>,
) -> Option<()> {
    client
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut recu = Vec::new();
    let mut bloc = [0; 4096];
    let corps = loop {
        let n = client.read(&mut bloc).ok().filter(|n| *n > 0)?;
        recu.extend_from_slice(&bloc[..n]);
        let texte = String::from_utf8_lossy(&recu).into_owned();
        let Some((entete, corps)) = texte.split_once("\r\n\r\n") else {
            continue;
        };
        let taille: usize = entete.lines().find_map(|l| {
            l.to_lowercase()
                .strip_prefix("content-length:")?
                .trim()
                .parse()
                .ok()
        })?;
        if corps.len() >= taille {
            let demande = entete.split_whitespace().nth(1)?;
            chemins.lock().unwrap().push(demande.to_owned());
            break corps.to_owned();
        }
    };
    recus
        .lock()
        .unwrap()
        .push(serde_json::from_str(&corps).ok()?);
    let reponse = if code == 429 {
        r#"{"retry_after":0.01}"#
    } else {
        "{}"
    };
    let _ = write!(
        client,
        "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reponse}",
        if code == 204 { 0 } else { reponse.len() }
    );
    Some(())
}

// ─── Images ──────────────────────────────────────────────────────────────────────────────────────

#[allow(dead_code)]
pub fn png(largeur: u32, hauteur: u32) -> Vec<u8> {
    let mut lignes = Vec::new();
    for y in 0..hauteur {
        lignes.push(0);
        lignes.extend((0..largeur).flat_map(|x| [x as u8, y as u8, 90]));
    }
    let (mut a, mut b) = (1u32, 0u32);
    for octet in &lignes {
        a = (a + u32::from(*octet)) % 65_521;
        b = (b + a) % 65_521;
    }
    let mut zlib = vec![0x78, 0x01];
    let blocs: Vec<&[u8]> = lignes.chunks(65_535).collect();
    for (rang, bloc) in blocs.iter().enumerate() {
        zlib.push(u8::from(rang + 1 == blocs.len()));
        zlib.extend((bloc.len() as u16).to_le_bytes());
        zlib.extend((!(bloc.len() as u16)).to_le_bytes());
        zlib.extend(*bloc);
    }
    zlib.extend((b << 16 | a).to_be_bytes());
    let entete = [
        &largeur.to_be_bytes()[..],
        &hauteur.to_be_bytes(),
        &[8, 2, 0, 0, 0],
    ]
    .concat();
    let mut f = b"\x89PNG\r\n\x1a\n".to_vec();
    for (nom, donnees) in [(b"IHDR", entete), (b"IDAT", zlib), (b"IEND", Vec::new())] {
        f.extend((donnees.len() as u32).to_be_bytes());
        let corps = [nom.as_slice(), &donnees].concat();
        f.extend(&corps);
        f.extend(crc32fast::hash(&corps).to_be_bytes());
    }
    f
}

#[allow(dead_code)]
pub fn adresse_png(octets: &[u8]) -> String {
    use base64::Engine;
    let base64 = base64::engine::general_purpose::STANDARD.encode(octets);
    format!("data:image/png;base64,{base64}")
}
