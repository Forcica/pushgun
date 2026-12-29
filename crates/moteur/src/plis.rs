use base64::prelude::{Engine as _, BASE64_STANDARD_NO_PAD};
use crypto_box::aead::OsRng;
use crypto_box::{PublicKey, SecretKey};
use sha2::{Digest, Sha256};

pub struct Cles(SecretKey);

impl Cles {
    pub fn neuves() -> Self {
        Cles(SecretKey::generate(&mut OsRng))
    }

    pub fn lire(texte: &str) -> Option<Self> {
        octets(texte).map(|cle| Cles(SecretKey::from(cle)))
    }

    pub fn ecrire(&self) -> String {
        BASE64_STANDARD_NO_PAD.encode(self.0.to_bytes())
    }

    pub fn publique(&self) -> String {
        BASE64_STANDARD_NO_PAD.encode(self.0.public_key().as_bytes())
    }

    pub fn ouvrir(&self, pli: &str) -> Option<String> {
        let ferme = BASE64_STANDARD_NO_PAD.decode(pli).ok()?;
        String::from_utf8(self.0.unseal(&ferme).ok()?).ok()
    }
}

pub fn fermer(pour: &str, texte: &str) -> Option<String> {
    let cle = PublicKey::from(octets(pour)?);
    let ferme = cle.seal(&mut OsRng, texte.as_bytes()).ok()?;
    Some(BASE64_STANDARD_NO_PAD.encode(ferme))
}

pub fn trace(texte: &str) -> String {
    let empreinte = Sha256::digest(texte.as_bytes());
    empreinte
        .iter()
        .take(8)
        .map(|o| format!("{o:02x}"))
        .collect()
}

fn octets(texte: &str) -> Option<[u8; 32]> {
    BASE64_STANDARD_NO_PAD.decode(texte).ok()?.try_into().ok()
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    const ADRESSE: &str = "https://discord.com/api/webhooks/123/abc-DEF_9";

    #[test]
    fn seul_le_destinataire_ouvre() {
        let (lina, omar) = (Cles::neuves(), Cles::neuves());
        let pli = fermer(&lina.publique(), ADRESSE).unwrap();
        assert!(!pli.contains("discord"));
        assert_eq!(lina.ouvrir(&pli).as_deref(), Some(ADRESSE));
        assert_eq!(omar.ouvrir(&pli), None);
        assert_ne!(
            fermer(&lina.publique(), ADRESSE).unwrap(),
            pli,
            "deux plis ne se ressemblent pas"
        );
        let relue = Cles::lire(&lina.ecrire()).unwrap();
        assert_eq!(relue.ouvrir(&pli).as_deref(), Some(ADRESSE));
    }

    #[test]
    fn ce_qui_est_abime_ne_s_ouvre_pas() {
        let lina = Cles::neuves();
        let mut pli = fermer(&lina.publique(), ADRESSE).unwrap();
        pli.replace_range(60..61, if &pli[60..61] == "A" { "B" } else { "A" });
        for abime in [pli.as_str(), "", "é", "AAAA"] {
            assert_eq!(lina.ouvrir(abime), None);
        }
        for cle in ["", "pas une clé", "AAAA"] {
            assert!(fermer(cle, ADRESSE).is_none());
            assert!(Cles::lire(cle).is_none());
        }
        assert_eq!(trace(ADRESSE).len(), 16);
    }
}
