mod lecture;
mod sdk;

use crate::journal::lire_la_raison;
use crate::pilote::*;
use crate::sonde::{dossier_de_steam, Sonde};
use crate::types::{Visibilite, APP_GMOD};
use crate::{Cas, Code, ErreurSteam, Id, Resultat};
use sdk::{
    amis, chaine, chaine_chemin, entier, outils, texte_borne, texte_c, ugc, utilisateur,
    SteamAPI_ISteamUGC_GetItemUpdateProgress, SteamAPI_InitFlat,
};
use std::collections::HashMap;
use std::ffi::c_char;
use std::mem::{size_of, MaybeUninit};
use std::path::PathBuf;
use std::ptr::addr_of;
use steamworks::sys;

const REQUETE_INVALIDE: u64 = u64::MAX;
const VARIABLES: [&str; 3] = ["SteamAppId", "SteamGameId", "SteamOverlayGameId"];
const RAPPELS_PAR_TOUR: usize = 2_000;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

enum Attendu {
    Page {
        poignee: sys::UGCQueryHandle_t,
        enfants: bool,
    },
    Envoi,
    Creation,
}

impl Attendu {
    fn resultat(&self) -> (i32, usize) {
        match self {
            Attendu::Page { .. } => (
                sys::SteamUGCQueryCompleted_t_k_iCallback as i32,
                size_of::<sys::SteamUGCQueryCompleted_t>(),
            ),
            Attendu::Envoi => (
                sys::SubmitItemUpdateResult_t_k_iCallback as i32,
                size_of::<sys::SubmitItemUpdateResult_t>(),
            ),
            Attendu::Creation => (
                sys::CreateItemResult_t_k_iCallback as i32,
                size_of::<sys::CreateItemResult_t>(),
            ),
        }
    }
}

#[derive(Default)]
pub(crate) struct PiloteReel {
    ouvert: bool,
    attendus: HashMap<Appel, Attendu>,
    tampon: Vec<u64>,
}

fn retirer_variables() {
    for nom in VARIABLES {
        std::env::remove_var(nom);
    }
}

fn demande_refusee(quoi: &str) -> ErreurSteam {
    ErreurSteam::nouvelle(Code::SteamRefus)
        .avec_technique(format!("Steam did not take the request: {quoi}"))
}

fn verifier(accepte: bool, quoi: &str) -> Resultat<()> {
    accepte.then_some(()).ok_or_else(|| demande_refusee(quoi))
}

impl PiloteReel {
    fn liberer(poignee: u64) {
        if let Some(ugc) = ugc() {
            unsafe { sys::SteamAPI_ISteamUGC_ReleaseQueryUGCRequest(ugc, poignee) };
        }
    }

    // ─── Réponses ────────────────────────────────────────────────────────────────────────────────

    fn reponse(
        &mut self,
        pipe: sys::HSteamPipe,
        fini: *const sys::SteamAPICallCompleted_t,
    ) -> Option<Evenement> {
        let (appel, rappel, taille) = unsafe {
            (
                entier!(fini, m_hAsyncCall, u64),
                entier!(fini, m_iCallback, i32),
                entier!(fini, m_cubParam, u32) as usize,
            )
        };
        let attendu = self.attendus.remove(&appel)?;
        let (rappel_voulu, taille_voulue) = attendu.resultat();
        self.tampon.clear();
        self.tampon.resize(taille.max(taille_voulue) / 8 + 1, 0);
        let mut rate = false;
        let lu = rappel == rappel_voulu
            && taille >= taille_voulue
            && unsafe {
                sys::SteamAPI_ManualDispatch_GetAPICallResult(
                    pipe,
                    appel,
                    self.tampon.as_mut_ptr().cast(),
                    taille as i32,
                    rappel,
                    &mut rate,
                )
            };
        let resultat = if lu && !rate {
            self.lire_reponse(&attendu)
        } else {
            let doute = matches!(attendu, Attendu::Envoi | Attendu::Creation);
            Err(ErreurSteam::nouvelle(Code::SteamIndisponible).incertaine(doute))
        };
        if let Attendu::Page { poignee, .. } = attendu {
            Self::liberer(poignee);
        }
        Some(Evenement::Reponse(appel, resultat))
    }

    fn lire_reponse(&self, attendu: &Attendu) -> Resultat<Reponse> {
        let tampon = self.tampon.as_ptr();
        let conclure = |resultat: i32, reponse: Reponse| {
            if resultat == 1 {
                Ok(reponse)
            } else {
                Err(ErreurSteam::depuis_resultat(resultat))
            }
        };
        unsafe {
            match attendu {
                Attendu::Page { poignee, enfants } => {
                    Self::lire_page(*poignee, *enfants, tampon.cast()).map(Reponse::Page)
                }
                Attendu::Envoi => {
                    let p = tampon.cast::<sys::SubmitItemUpdateResult_t>();
                    let accord = entier!(p, m_bUserNeedsToAcceptWorkshopLegalAgreement, u8) != 0;
                    let le = self.heure();
                    conclure(entier!(p, m_eResult, i32), Reponse::Envoye { accord, le })
                }
                Attendu::Creation => {
                    let p = tampon.cast::<sys::CreateItemResult_t>();
                    let id = entier!(p, m_nPublishedFileId, u64);
                    let accord = entier!(p, m_bUserNeedsToAcceptWorkshopLegalAgreement, u8) != 0;
                    conclure(entier!(p, m_eResult, i32), Reponse::Cree { id, accord })
                }
            }
        }
    }

    // ─── Demandes ────────────────────────────────────────────────────────────────────────────────

    fn lire(&mut self, ugc: *mut sys::ISteamUGC, poignee: u64, enfants: bool) -> Resultat<Appel> {
        const QUOI: &str = "Workshop query";
        if poignee == REQUETE_INVALIDE {
            return Err(demande_refusee(QUOI));
        }
        let appel = unsafe {
            let regle = sys::SteamAPI_ISteamUGC_SetReturnMetadata(ugc, poignee, true)
                && sys::SteamAPI_ISteamUGC_SetAllowCachedResponse(ugc, poignee, 0)
                && (!enfants || sys::SteamAPI_ISteamUGC_SetReturnChildren(ugc, poignee, true));
            if regle {
                sys::SteamAPI_ISteamUGC_SendQueryUGCRequest(ugc, poignee)
            } else {
                sys::k_uAPICallInvalid
            }
        };
        if appel == sys::k_uAPICallInvalid {
            Self::liberer(poignee);
            return Err(demande_refusee(QUOI));
        }
        self.attendus
            .insert(appel, Attendu::Page { poignee, enfants });
        Ok(appel)
    }

    fn remplir_fiche(ugc: *mut sys::ISteamUGC, poignee: u64, fiche: &Fiche) -> Resultat<()> {
        use sys::ERemoteStoragePublishedFileVisibility as V;
        if let Some(titre) = &fiche.titre {
            let titre = chaine("title", titre)?;
            let accepte =
                unsafe { sys::SteamAPI_ISteamUGC_SetItemTitle(ugc, poignee, titre.as_ptr()) };
            verifier(accepte, "title")?;
        }
        if let Some(visibilite) = fiche.visibilite {
            let visibilite = match visibilite {
                Visibilite::Public => V::k_ERemoteStoragePublishedFileVisibilityPublic,
                Visibilite::Amis => V::k_ERemoteStoragePublishedFileVisibilityFriendsOnly,
                Visibilite::NonListe => V::k_ERemoteStoragePublishedFileVisibilityUnlisted,
                _ => V::k_ERemoteStoragePublishedFileVisibilityPrivate,
            };
            let accepte =
                unsafe { sys::SteamAPI_ISteamUGC_SetItemVisibility(ugc, poignee, visibilite) };
            verifier(accepte, "visibility")?;
        }
        if let Some(etiquettes) = &fiche.etiquettes {
            let etiquettes = etiquettes
                .iter()
                .map(|e| chaine("tag", e))
                .collect::<Resultat<Vec<_>>>()?;
            let mut pointeurs: Vec<*const c_char> = etiquettes.iter().map(|e| e.as_ptr()).collect();
            let liste = sys::SteamParamStringArray_t {
                m_ppStrings: pointeurs.as_mut_ptr(),
                m_nNumStrings: pointeurs.len() as i32,
            };
            let accepte =
                unsafe { sys::SteamAPI_ISteamUGC_SetItemTags(ugc, poignee, &liste, false) };
            verifier(accepte, "tags")?;
        }
        if let Some(image) = &fiche.image {
            let image = chaine_chemin(image)?;
            let accepte =
                unsafe { sys::SteamAPI_ISteamUGC_SetItemPreview(ugc, poignee, image.as_ptr()) };
            verifier(accepte, "image")?;
        }
        Ok(())
    }

    fn remplir_contenu(ugc: *mut sys::ISteamUGC, poignee: u64, contenu: &Contenu) -> Resultat<()> {
        let dossier = chaine_chemin(&contenu.dossier)?;
        let metadonnees = chaine("version data", &contenu.metadonnees)?;
        unsafe {
            verifier(
                sys::SteamAPI_ISteamUGC_SetItemMetadata(ugc, poignee, metadonnees.as_ptr()),
                "version data too long",
            )?;
            if !sys::SteamAPI_ISteamUGC_SetItemContent(ugc, poignee, dossier.as_ptr()) {
                return Err(ErreurSteam::nouvelle(Code::SteamLecture).sur(&contenu.dossier));
            }
        }
        Ok(())
    }
}

// ─── Pilote ──────────────────────────────────────────────────────────────────────────────────────

impl Pilote for PiloteReel {
    fn steam_lance(&self) -> bool {
        unsafe { sys::SteamAPI_IsSteamRunning() }
    }

    fn ouvrir(&mut self) -> Resultat<()> {
        let app = APP_GMOD.to_string();
        std::env::set_var("SteamAppId", &app);
        std::env::set_var("SteamGameId", &app);
        let mut message: sys::SteamErrMsg = [0; 1024];
        let resultat = unsafe { SteamAPI_InitFlat(&mut message) };
        retirer_variables();
        if resultat != 0 {
            let erreur = match resultat {
                2 => ErreurSteam::nouvelle(Code::SteamHorsLigne).cas(Cas::Droits),
                3 => ErreurSteam::nouvelle(Code::SteamIndisponible).cas(Cas::Ancien),
                _ if matches!(crate::sonde::regarder(), Sonde::Compte(_)) => {
                    ErreurSteam::nouvelle(Code::SteamJeuAbsent)
                }
                _ => ErreurSteam::nouvelle(Code::SteamHorsLigne),
            };
            return Err(ErreurSteam {
                technique: Some(texte_borne(&message)),
                ..erreur
            });
        }
        unsafe { sys::SteamAPI_ManualDispatch_Init() };
        self.ouvert = true;
        if ugc().is_none() || utilisateur().is_none() || amis().is_none() {
            self.fermer();
            return Err(ErreurSteam::nouvelle(Code::SteamIndisponible).cas(Cas::Ancien));
        }
        Ok(())
    }

    fn fermer(&mut self) {
        self.attendus.clear();
        if std::mem::take(&mut self.ouvert) {
            unsafe { sys::SteamAPI_Shutdown() };
        }
    }

    fn relever(&mut self) -> Vec<Evenement> {
        let mut evenements = Vec::new();
        if !self.ouvert {
            return evenements;
        }
        let pipe = unsafe { sys::SteamAPI_GetHSteamPipe() };
        if pipe == 0 {
            evenements.push(Evenement::SteamFerme);
            return evenements;
        }
        unsafe { sys::SteamAPI_ManualDispatch_RunFrame(pipe) };
        for _ in 0..RAPPELS_PAR_TOUR {
            let mut rappel = MaybeUninit::<sys::CallbackMsg_t>::zeroed();
            if !unsafe { sys::SteamAPI_ManualDispatch_GetNextCallback(pipe, rappel.as_mut_ptr()) } {
                break;
            }
            let rappel = unsafe { rappel.assume_init() };
            let assez = |taille: usize| {
                !rappel.m_pubParam.is_null() && rappel.m_cubParam as usize >= taille
            };
            let numero = rappel.m_iCallback;
            if numero == sys::SteamAPICallCompleted_t_k_iCallback as i32 {
                if assez(size_of::<sys::SteamAPICallCompleted_t>()) {
                    evenements.extend(self.reponse(pipe, rappel.m_pubParam.cast()));
                }
            } else if numero == sys::DownloadItemResult_t_k_iCallback as i32 {
                if assez(size_of::<sys::DownloadItemResult_t>()) {
                    let retour = rappel.m_pubParam.cast::<sys::DownloadItemResult_t>();
                    let (app, id, resultat) = unsafe {
                        (
                            addr_of!((*retour).m_unAppID).read_unaligned(),
                            addr_of!((*retour).m_nPublishedFileId).read_unaligned(),
                            addr_of!((*retour).m_eResult).cast::<i32>().read_unaligned(),
                        )
                    };
                    if app == APP_GMOD {
                        let fin = if resultat == 1 {
                            Ok(())
                        } else {
                            Err(ErreurSteam::depuis_resultat(resultat))
                        };
                        evenements.push(Evenement::Telecharge(id, fin));
                    }
                }
            } else if numero == sys::SteamShutdown_t_k_iCallback as i32
                || numero == sys::IPCFailure_t_k_iCallback as i32
            {
                evenements.push(Evenement::SteamFerme);
            }
            unsafe { sys::SteamAPI_ManualDispatch_FreeLastCallback(pipe) };
        }
        evenements
    }

    fn identite(&self) -> Identite {
        let (Some(utilisateur), Some(amis)) = (utilisateur(), amis()) else {
            return Identite::default();
        };
        unsafe {
            Identite {
                en_ligne: sys::SteamAPI_ISteamUser_BLoggedOn(utilisateur),
                nom: texte_c(sys::SteamAPI_ISteamFriends_GetPersonaName(amis)),
                steam_id: sys::SteamAPI_ISteamUser_GetSteamID(utilisateur),
            }
        }
    }

    fn nom(&self, steam_id: u64) -> Option<String> {
        let amis = amis()?;
        unsafe {
            if sys::SteamAPI_ISteamFriends_RequestUserInformation(amis, steam_id, true) {
                return None;
            }
            texte_c(sys::SteamAPI_ISteamFriends_GetFriendPersonaName(
                amis, steam_id,
            ))
        }
    }

    fn heure(&self) -> Option<u64> {
        let outils = outils().filter(|_| self.ouvert)?;
        let secondes = unsafe { sys::SteamAPI_ISteamUtils_GetServerRealTime(outils) };
        (secondes != 0).then_some(secondes.into())
    }

    fn demander(&mut self, demande: &Demande) -> Resultat<Appel> {
        let ugc = ugc().ok_or_else(ErreurSteam::steam_ferme)?;
        let details = |ids: &[Id]| {
            let mut ids = ids.to_vec();
            unsafe {
                sys::SteamAPI_ISteamUGC_CreateQueryUGCDetailsRequest(
                    ugc,
                    ids.as_mut_ptr(),
                    ids.len() as u32,
                )
            }
        };
        let (appel, attendu) = match demande {
            Demande::Details(ids) => return self.lire(ugc, details(ids), false),
            Demande::AvecEnfants(ids) => return self.lire(ugc, details(ids), true),
            Demande::MesItems { page } => {
                let compte = self.identite().steam_id as u32;
                let poignee = unsafe {
                    sys::SteamAPI_ISteamUGC_CreateQueryUserUGCRequest(
                        ugc,
                        compte,
                        sys::EUserUGCList::k_EUserUGCList_Published,
                        sys::EUGCMatchingUGCType::k_EUGCMatchingUGCType_Items,
                        sys::EUserUGCListSortOrder::k_EUserUGCListSortOrder_CreationOrderDesc,
                        APP_GMOD,
                        APP_GMOD,
                        *page,
                    )
                };
                return self.lire(ugc, poignee, false);
            }
            Demande::CreerItem => {
                let genre = sys::EWorkshopFileType::k_EWorkshopFileTypeCommunity;
                (
                    unsafe { sys::SteamAPI_ISteamUGC_CreateItem(ugc, APP_GMOD, genre) },
                    Attendu::Creation,
                )
            }
        };
        if appel == sys::k_uAPICallInvalid {
            return Err(demande_refusee("item creation"));
        }
        self.attendus.insert(appel, attendu);
        Ok(appel)
    }

    fn etat_item(&self, id: Id) -> u32 {
        ugc().map_or(0, |ugc| unsafe {
            sys::SteamAPI_ISteamUGC_GetItemState(ugc, id)
        })
    }

    fn installation(&self, id: Id) -> Option<Installation> {
        let ugc = ugc()?;
        let mut chemin: Vec<c_char> = vec![0; 4096];
        let (mut taille, mut horodatage) = (0u64, 0u32);
        let trouve = unsafe {
            sys::SteamAPI_ISteamUGC_GetItemInstallInfo(
                ugc,
                id,
                &mut taille,
                chemin.as_mut_ptr(),
                chemin.len() as u32 - 1,
                &mut horodatage,
            )
        };
        let chemin = texte_borne(&chemin);
        (trouve && !chemin.is_empty()).then(|| Installation {
            chemin: PathBuf::from(chemin),
            horodatage: horodatage.into(),
        })
    }

    fn avancement_telechargement(&self, id: Id) -> Option<(u64, u64)> {
        let ugc = ugc()?;
        let (mut fait, mut total) = (0u64, 0u64);
        unsafe { sys::SteamAPI_ISteamUGC_GetItemDownloadInfo(ugc, id, &mut fait, &mut total) }
            .then_some((fait, total))
    }

    fn telecharger(&mut self, id: Id) -> bool {
        ugc().is_some_and(|ugc| unsafe { sys::SteamAPI_ISteamUGC_DownloadItem(ugc, id, true) })
    }

    fn envoyer(&mut self, colis: &Colis) -> Resultat<(Appel, Poignee)> {
        let ugc = ugc().ok_or_else(ErreurSteam::steam_ferme)?;
        let note = match &colis.contenu {
            Some(contenu) => Some(chaine("note", &contenu.note)?),
            None => None,
        };
        let poignee = unsafe { sys::SteamAPI_ISteamUGC_StartItemUpdate(ugc, APP_GMOD, colis.id) };
        verifier(poignee != REQUETE_INVALIDE, "upload")?;
        if let Some(fiche) = &colis.fiche {
            Self::remplir_fiche(ugc, poignee, fiche)?;
        }
        if let Some(contenu) = &colis.contenu {
            Self::remplir_contenu(ugc, poignee, contenu)?;
        }
        let note = note.as_ref().map_or(std::ptr::null(), |n| n.as_ptr());
        let appel = unsafe { sys::SteamAPI_ISteamUGC_SubmitItemUpdate(ugc, poignee, note) };
        verifier(appel != sys::k_uAPICallInvalid, "envoi")?;
        self.attendus.insert(appel, Attendu::Envoi);
        Ok((appel, poignee))
    }

    fn raison_du_refus(&self, id: Id) -> Option<String> {
        lire_la_raison(&dossier_de_steam()?, id)
    }

    fn avancement_envoi(&self, poignee: Poignee) -> AvancementEnvoi {
        let (mut fait, mut total) = (0u64, 0u64);
        let statut = ugc().map_or(0, |ugc| unsafe {
            SteamAPI_ISteamUGC_GetItemUpdateProgress(ugc, poignee, &mut fait, &mut total)
        });
        AvancementEnvoi {
            statut,
            fait,
            total,
        }
    }
}

impl Drop for PiloteReel {
    fn drop(&mut self) {
        self.fermer();
    }
}
