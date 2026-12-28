use crate::{Code, ErreurSteam, Id, Resultat};

pub fn lire_lien(texte: &str) -> Resultat<Id> {
    trouver(texte.trim())
        .filter(|id| *id != 0)
        .ok_or_else(|| ErreurSteam::nouvelle(Code::LienInvalide))
}

fn trouver(texte: &str) -> Option<Id> {
    if texte.bytes().all(|o| o.is_ascii_digit()) {
        return texte.parse().ok();
    }
    if let Some(reste) = sans_prefixe(texte, "steam://") {
        if let Some(page) = sans_prefixe(reste, "openurl/") {
            return page_web(page);
        }
        return premier_nombre(sans_prefixe(reste, "url/CommunityFilePage/")?);
    }
    page_web(texte)
}

fn page_web(texte: &str) -> Option<Id> {
    let reste = sans_prefixe(texte, "https://")
        .or_else(|| sans_prefixe(texte, "http://"))
        .unwrap_or(texte);
    let (hote, chemin) = reste.split_once('/')?;
    if !["steamcommunity.com", "www.steamcommunity.com"]
        .iter()
        .any(|h| hote.eq_ignore_ascii_case(h))
    {
        return None;
    }
    let chemin = chemin.split('#').next().unwrap_or_default();
    let (page, question) = chemin.split_once('?').unwrap_or((chemin, ""));
    let mut morceaux = page
        .split('/')
        .filter(|m| !m.is_empty())
        .map(str::to_ascii_lowercase);
    if !matches!(morceaux.next()?.as_str(), "sharedfiles" | "workshop")
        || morceaux.next()? != "filedetails"
    {
        return None;
    }
    match morceaux.next().as_deref() {
        Some("changelog" | "comments" | "discussions") => premier_nombre(&morceaux.next()?),
        Some(_) => None,
        None => question
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(cle, _)| cle.eq_ignore_ascii_case("id"))
            .and_then(|(_, valeur)| premier_nombre(valeur)),
    }
}

fn sans_prefixe<'a>(texte: &'a str, prefixe: &str) -> Option<&'a str> {
    let debut = texte.get(..prefixe.len())?;
    debut
        .eq_ignore_ascii_case(prefixe)
        .then(|| &texte[prefixe.len()..])
}

fn premier_nombre(texte: &str) -> Option<Id> {
    let fin = texte
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(texte.len());
    let suite = &texte[fin..];
    let propre = suite.is_empty() || suite.starts_with(['/', '?', '&', '#']);
    propre.then(|| texte[..fin].parse().ok()).flatten()
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liens_acceptes() {
        for lien in [
            "9712345678",
            "  9712345678\n",
            "https://steamcommunity.com/sharedfiles/filedetails/?id=9712345678",
            "http://steamcommunity.com/workshop/filedetails/?id=9712345678",
            "https://www.steamcommunity.com/sharedfiles/filedetails/?l=french&id=9712345678&searchtext=",
            "steamcommunity.com/sharedfiles/filedetails?id=9712345678#comments",
            "HTTPS://SteamCommunity.com/sharedfiles/filedetails/?ID=9712345678",
            "https://steamcommunity.com/sharedfiles/filedetails/changelog/9712345678",
            "steam://url/CommunityFilePage/9712345678",
            "steam://openurl/https://steamcommunity.com/sharedfiles/filedetails/?id=9712345678",
        ] {
            assert_eq!(lire_lien(lien).ok(), Some(9_712_345_678), "{lien}");
        }
    }

    #[test]
    fn liens_refuses() {
        for lien in [
            "",
            "0",
            "bonjour",
            "https://example.com/sharedfiles/filedetails/?id=9712345678",
            "https://steamcommunity.com.example.com/sharedfiles/filedetails/?id=9712345678",
            "https://example.com/steamcommunity.com/sharedfiles/filedetails/?id=9712345678",
            "https://steamcommunity.com/id/quelquun",
            "https://steamcommunity.com/app/4000",
            "https://steamcommunity.com/sharedfiles/filedetails/",
            "https://steamcommunity.com/sharedfiles/filedetails/?id=12abc",
            "steam://run/4000",
            "99999999999999999999999999",
            "é",
        ] {
            assert_eq!(
                lire_lien(lien).err().map(|e| e.code),
                Some(Code::LienInvalide),
                "{lien}"
            );
        }
    }
}
