use crate::{ErreurSteam, Resultat};
use std::ffi::{c_char, CStr, CString};
use std::path::Path;
use steamworks::sys;

// ─── Fonctions brutes ────────────────────────────────────────────────────────────────────────────

#[allow(clashing_extern_declarations)]
extern "C" {
    pub(super) fn SteamAPI_InitFlat(message: *mut sys::SteamErrMsg) -> i32;
    pub(super) fn SteamAPI_ISteamUGC_GetItemUpdateProgress(
        ugc: *mut sys::ISteamUGC,
        poignee: u64,
        fait: *mut u64,
        total: *mut u64,
    ) -> i32;
}

macro_rules! entier {
    ($p:expr, $champ:ident, $type:ty) => {
        addr_of!((*$p).$champ).cast::<$type>().read_unaligned()
    };
}
pub(super) use entier;

// ─── Interfaces ──────────────────────────────────────────────────────────────────────────────────

pub(super) fn ugc() -> Option<*mut sys::ISteamUGC> {
    let p = unsafe { sys::SteamAPI_SteamUGC_v021() };
    (!p.is_null()).then_some(p)
}

pub(super) fn utilisateur() -> Option<*mut sys::ISteamUser> {
    let p = unsafe { sys::SteamAPI_SteamUser_v023() };
    (!p.is_null()).then_some(p)
}

pub(super) fn amis() -> Option<*mut sys::ISteamFriends> {
    let p = unsafe { sys::SteamAPI_SteamFriends_v018() };
    (!p.is_null()).then_some(p)
}

pub(super) fn outils() -> Option<*mut sys::ISteamUtils> {
    let p = unsafe { sys::SteamAPI_SteamUtils_v010() };
    (!p.is_null()).then_some(p)
}

// ─── Textes ──────────────────────────────────────────────────────────────────────────────────────

pub(super) fn texte_borne(source: &[c_char]) -> String {
    let octets: Vec<u8> = source
        .iter()
        .take_while(|c| **c != 0)
        .map(|c| *c as u8)
        .collect();
    String::from_utf8_lossy(&octets).into_owned()
}

pub(super) fn texte_c(source: *const c_char) -> Option<String> {
    if source.is_null() {
        return None;
    }
    let texte = unsafe { CStr::from_ptr(source) }
        .to_string_lossy()
        .into_owned();
    (!texte.is_empty() && texte != "[unknown]").then_some(texte)
}

pub(super) fn chaine(quoi: &str, valeur: &str) -> Resultat<CString> {
    CString::new(valeur)
        .map_err(|_| ErreurSteam::inattendue(format!("null character in the {quoi}")))
}

pub(super) fn chaine_chemin(chemin: &Path) -> Resultat<CString> {
    let texte = chemin.to_str().ok_or_else(|| {
        ErreurSteam::inattendue("this file name is not valid Unicode").sur(chemin)
    })?;
    chaine("path", texte)
}
