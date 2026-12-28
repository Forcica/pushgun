use super::sdk::{entier, texte_borne, ugc};
use super::PiloteReel;
use crate::pilote::Page;
use crate::types::{Nature, Visibilite, APP_GMOD, PAR_PAGE};
use crate::{Code, Details, ErreurSteam, Id, Resultat};
use std::ffi::c_char;
use std::mem::MaybeUninit;
use std::ptr::addr_of;
use steamworks::sys;

const TAMPON_METADONNEES: usize = 8_192;
const TAMPON_ADRESSE: usize = 2_048;
const ENFANTS_MAX: u32 = 20_000;

impl PiloteReel {
    pub(super) fn lire_page(
        poignee: u64,
        enfants: bool,
        retour: *const sys::SteamUGCQueryCompleted_t,
    ) -> Resultat<Page> {
        let (resultat, recus, total, en_cache) = unsafe {
            (
                entier!(retour, m_eResult, i32),
                entier!(retour, m_unNumResultsReturned, u32),
                entier!(retour, m_unTotalMatchingResults, u32),
                entier!(retour, m_bCachedData, u8) != 0,
            )
        };
        if resultat != 1 {
            return Err(ErreurSteam::depuis_resultat(resultat));
        }
        let ugc = ugc().ok_or_else(ErreurSteam::steam_ferme)?;
        let mut items = Vec::new();
        for rang in 0..recus.min(PAR_PAGE as u32) {
            let item = Self::lire_item(ugc, poignee, rang, enfants)
                .ok_or_else(|| ErreurSteam::nouvelle(Code::SteamIndisponible))?;
            items.push(item);
        }
        Ok(Page {
            items,
            recus,
            total,
            en_cache,
        })
    }

    fn lire_item(
        ugc: *mut sys::ISteamUGC,
        poignee: u64,
        rang: u32,
        enfants: bool,
    ) -> Option<Details> {
        let mut brut = Box::new(MaybeUninit::<sys::SteamUGCDetails_t>::zeroed());
        let p = brut.as_mut_ptr();
        unsafe {
            if !sys::SteamAPI_ISteamUGC_GetQueryUGCResult(ugc, poignee, rang, p) {
                return None;
            }
            let id = entier!(p, m_nPublishedFileId, u64);
            if entier!(p, m_eResult, i32) != 1 {
                return (id != 0).then(|| Details::introuvable(id));
            }
            let total = entier!(p, m_ulTotalFilesSize, u64);
            let fichier = entier!(p, m_nFileSize, i32);
            let titre: [c_char; 129] = addr_of!((*p).m_rgchTitle).read_unaligned();
            let etiquettes: [c_char; 1025] = addr_of!((*p).m_rgchTags).read_unaligned();
            let etiquettes: Vec<String> = texte_borne(&etiquettes)
                .split(',')
                .map(|e| e.trim().to_string())
                .filter(|e| !e.is_empty())
                .collect();
            let nature = nature(
                entier!(p, m_nConsumerAppID, u32),
                entier!(p, m_eFileType, i32),
                &etiquettes,
            );
            let enfants = match nature {
                Nature::Collection if enfants => {
                    let nombre = entier!(p, m_unNumChildren, u32);
                    Self::lire_enfants(ugc, poignee, rang, nombre)?
                }
                _ => Vec::new(),
            };
            Some(Details {
                id,
                trouve: true,
                titre: texte_borne(&titre),
                proprietaire: entier!(p, m_ulSteamIDOwner, u64),
                proprietaire_nom: None,
                maj_le: entier!(p, m_rtimeUpdated, u32).into(),
                cree_le: entier!(p, m_rtimeCreated, u32).into(),
                taille: if total > 0 {
                    total
                } else {
                    fichier.max(0) as u64
                },
                visibilite: Visibilite::depuis(entier!(p, m_eVisibility, i32)),
                metadonnees: Self::lire_metadonnees(ugc, poignee, rang),
                banni: entier!(p, m_bBanned, u8) != 0,
                nature,
                etiquettes,
                image: Self::lire_image(ugc, poignee, rang),
                abonnes: Self::lire_abonnes(ugc, poignee, rang),
                enfants,
            })
        }
    }

    fn lire_enfants(
        ugc: *mut sys::ISteamUGC,
        poignee: u64,
        rang: u32,
        nombre: u32,
    ) -> Option<Vec<Id>> {
        if nombre == 0 {
            return Some(Vec::new());
        }
        let mut enfants: Vec<Id> = vec![0; nombre.min(ENFANTS_MAX) as usize];
        let lu = unsafe {
            sys::SteamAPI_ISteamUGC_GetQueryUGCChildren(
                ugc,
                poignee,
                rang,
                enfants.as_mut_ptr(),
                enfants.len() as u32,
            )
        };
        lu.then_some(enfants)
    }

    fn lire_metadonnees(ugc: *mut sys::ISteamUGC, poignee: u64, rang: u32) -> Option<String> {
        let mut tampon: Vec<c_char> = vec![0; TAMPON_METADONNEES];
        let lu = unsafe {
            sys::SteamAPI_ISteamUGC_GetQueryUGCMetadata(
                ugc,
                poignee,
                rang,
                tampon.as_mut_ptr(),
                TAMPON_METADONNEES as u32 - 1,
            )
        };
        let texte = lu.then(|| texte_borne(&tampon))?;
        (!texte.is_empty()).then_some(texte)
    }

    fn lire_abonnes(ugc: *mut sys::ISteamUGC, poignee: u64, rang: u32) -> Option<u64> {
        let quoi = sys::EItemStatistic::k_EItemStatistic_NumSubscriptions;
        let mut nombre = 0u64;
        let lu = unsafe {
            sys::SteamAPI_ISteamUGC_GetQueryUGCStatistic(ugc, poignee, rang, quoi, &mut nombre)
        };
        lu.then_some(nombre)
    }

    fn lire_image(ugc: *mut sys::ISteamUGC, poignee: u64, rang: u32) -> Option<String> {
        let mut tampon: Vec<c_char> = vec![0; TAMPON_ADRESSE];
        let lu = unsafe {
            sys::SteamAPI_ISteamUGC_GetQueryUGCPreviewURL(
                ugc,
                poignee,
                rang,
                tampon.as_mut_ptr(),
                TAMPON_ADRESSE as u32 - 1,
            )
        };
        let texte = lu.then(|| texte_borne(&tampon))?;
        (!texte.is_empty()).then_some(texte)
    }
}

fn nature(app: u32, genre: i32, etiquettes: &[String]) -> Nature {
    let autre = ["save", "dupe", "demo"];
    match genre {
        _ if app != APP_GMOD => Nature::Autre,
        2 => Nature::Collection,
        0 if !etiquettes
            .iter()
            .any(|e| autre.iter().any(|a| e.eq_ignore_ascii_case(a))) =>
        {
            Nature::Content
        }
        _ => Nature::Autre,
    }
}
