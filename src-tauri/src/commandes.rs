use crate::choisies::Choisies;
use crate::fenetre::Fenetre;
use crate::lancement::EnDemonstration;
use coeur::types::{
    Apercu, Changements, Choix, Content, Cote, Creation, DemandeEnvoi, Demarrage, Destination,
    Doublons, Fiche, Id, LienPropose, ModificationFiche, Rapport, Reglages, SalonVoulu, Tache,
    Version,
};
use coeur::{Erreur, Resultat};
use moteur::Moteur;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use std::path::Path;
use std::sync::Arc;
use steam::Atelier;
use tauri::ipc::Invoke;
use tauri::{AppHandle, Manager, State, Wry};
use tauri_plugin_opener::OpenerExt;

const AIDE_DISCORD: &str = "https://support.discord.com/hc/en-us/articles/228383668";

type EtatMoteur<'a> = State<'a, Arc<Moteur>>;

pub fn toutes() -> impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        demarrage,
        lire_reglages,
        ecrire_reglages,
        enregistrer_salon,
        retirer_salon,
        tester_salon,
        annonce_prevue,
        proposer_liens,
        demander_images,
        enregistrer_liens,
        retirer_lien,
        creer_content,
        lister_contents,
        verifier,
        changements,
        controler,
        apercu,
        apercu_image,
        vignettes,
        comparer,
        cocher,
        publier,
        recuperer,
        resoudre,
        regler_collection,
        doublons,
        chercher_doublons,
        retirer_doublons,
        remettre_doublons,
        lister_taches,
        annuler_tache,
        renvoyer_annonce,
        historique,
        fiche,
        modifier_fiche,
        proposer_dossier,
        telecharger_dans,
        ouvrir_dossier,
        ouvrir_page,
        ouvrir_historique_steam,
        ouvrir_sauvegardes,
        ouvrir_journal,
        ouvrir_aide_discord,
        ouvrir_steam,
        quitter,
        interface_prete,
        crate::assistant::lire_assistant,
        crate::assistant::regler_assistant,
        crate::assistant::couper_assistant,
        crate::assistant::repondre_assistant,
        crate::assistant::configuration_assistant,
        crate::mises_a_jour::branchement::lire_mise_a_jour,
        crate::mises_a_jour::branchement::chercher_mise_a_jour,
        crate::mises_a_jour::branchement::installer_mise_a_jour,
        crate::mises_a_jour::branchement::ouvrir_page_mise_a_jour,
    ]
}

async fn faire<T: Send + 'static>(
    moteur: EtatMoteur<'_>,
    travail: impl FnOnce(&Arc<Moteur>) -> Resultat<T> + Send + 'static,
) -> Resultat<T> {
    let moteur = moteur.inner().clone();
    tauri::async_runtime::spawn_blocking(move || travail(&moteur))
        .await
        .unwrap_or_else(|e| Err(Erreur::inattendu(e.to_string())))
}

// ─── Réglages ────────────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn demarrage(moteur: EtatMoteur<'_>) -> Resultat<Demarrage> {
    faire(moteur, |m| Ok(m.demarrage())).await
}

#[tauri::command]
async fn lire_reglages(moteur: EtatMoteur<'_>) -> Resultat<Reglages> {
    faire(moteur, |m| Ok(m.lire_reglages())).await
}

#[tauri::command]
async fn ecrire_reglages(moteur: EtatMoteur<'_>, reglages: Reglages) -> Resultat<()> {
    faire(moteur, |m| m.ecrire_reglages(reglages)).await
}

#[tauri::command]
async fn enregistrer_salon(moteur: EtatMoteur<'_>, salon: SalonVoulu) -> Resultat<()> {
    faire(moteur, |m| m.enregistrer_salon(salon)).await
}

#[tauri::command]
async fn retirer_salon(moteur: EtatMoteur<'_>, id: String) -> Resultat<()> {
    faire(moteur, move |m| m.retirer_salon(&id)).await
}

#[tauri::command]
async fn tester_salon(moteur: EtatMoteur<'_>, id: String) -> Resultat<()> {
    faire(moteur, move |m| m.tester_salon(&id)).await
}

#[tauri::command]
async fn annonce_prevue(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Option<Destination>> {
    faire(moteur, move |m| Ok(m.annonce_prevue(&id))).await
}

// ─── Liens ───────────────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn proposer_liens(
    moteur: EtatMoteur<'_>,
    dossiers: Vec<String>,
    lien: Option<String>,
) -> Resultat<Vec<LienPropose>> {
    faire(moteur, move |m| m.proposer_liens(&dossiers, lien)).await
}

#[tauri::command]
async fn enregistrer_liens(moteur: EtatMoteur<'_>, liens: Vec<LienPropose>) -> Resultat<()> {
    faire(moteur, |m| m.enregistrer_liens(liens)).await
}

#[tauri::command]
async fn retirer_lien(moteur: EtatMoteur<'_>, id: Id) -> Resultat<()> {
    faire(moteur, move |m| m.retirer_lien(&id)).await
}

#[tauri::command]
async fn proposer_dossier(
    moteur: EtatMoteur<'_>,
    id: Id,
    parent: Option<String>,
) -> Resultat<Option<String>> {
    faire(moteur, move |m| m.proposer_dossier(&id, parent)).await
}

#[tauri::command]
async fn telecharger_dans(moteur: EtatMoteur<'_>, id: Id, dossier: String) -> Resultat<()> {
    faire(moteur, move |m| m.telecharger_dans(&id, &dossier)).await
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn lister_contents(moteur: EtatMoteur<'_>) -> Resultat<Vec<Content>> {
    faire(moteur, |m| Ok(m.lister_contents())).await
}

#[tauri::command]
async fn verifier(moteur: EtatMoteur<'_>, ids: Option<Vec<Id>>) -> Resultat<()> {
    faire(moteur, |m| m.verifier(ids)).await
}

#[tauri::command]
async fn changements(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Changements> {
    faire(moteur, move |m| m.changements(&id)).await
}

#[tauri::command]
async fn controler(
    moteur: EtatMoteur<'_>,
    id: Id,
    chemins: Option<Vec<String>>,
) -> Resultat<Rapport> {
    faire(moteur, move |m| m.controler(&id, chemins)).await
}

#[tauri::command]
async fn comparer(moteur: EtatMoteur<'_>, ids: Vec<Id>) -> Resultat<()> {
    faire(moteur, |m| m.comparer(ids)).await
}

#[tauri::command]
async fn cocher(moteur: EtatMoteur<'_>, id: Id, chemins: Vec<String>, coche: bool) -> Resultat<()> {
    faire(moteur, move |m| m.cocher(&id, &chemins, coche)).await
}

#[tauri::command]
async fn resoudre(moteur: EtatMoteur<'_>, id: Id, choix: Vec<Choix>) -> Resultat<()> {
    faire(moteur, move |m| m.resoudre(&id, choix)).await
}

#[tauri::command]
async fn historique(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Vec<Version>> {
    faire(moteur, move |m| m.historique(&id)).await
}

// ─── Publier et télécharger ──────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn creer_content(moteur: EtatMoteur<'_>, creation: Creation) -> Resultat<Id> {
    faire(moteur, |m| m.creer_content(creation)).await
}

#[tauri::command]
async fn publier(moteur: EtatMoteur<'_>, demandes: Vec<DemandeEnvoi>) -> Resultat<()> {
    faire(moteur, |m| m.publier(demandes)).await
}

#[tauri::command]
async fn recuperer(moteur: EtatMoteur<'_>, ids: Vec<Id>) -> Resultat<()> {
    faire(moteur, |m| m.recuperer(ids)).await
}

#[tauri::command]
async fn lister_taches(moteur: EtatMoteur<'_>) -> Resultat<Vec<Tache>> {
    faire(moteur, |m| Ok(m.lister_taches())).await
}

#[tauri::command]
async fn annuler_tache(moteur: EtatMoteur<'_>, cle: u64) -> Resultat<()> {
    faire(moteur, move |m| {
        m.annuler_tache(cle);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn renvoyer_annonce(moteur: EtatMoteur<'_>, cle: u64) -> Resultat<()> {
    faire(moteur, move |m| m.renvoyer_annonce(cle)).await
}

// ─── Anti-doublon ────────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn regler_collection(
    moteur: EtatMoteur<'_>,
    id: Id,
    lien: Option<String>,
) -> Resultat<Doublons> {
    faire(moteur, move |m| m.regler_collection(&id, lien)).await
}

#[tauri::command]
async fn doublons(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Doublons> {
    faire(moteur, move |m| m.doublons(&id)).await
}

#[tauri::command]
async fn chercher_doublons(moteur: EtatMoteur<'_>, id: Id, telecharger: bool) -> Resultat<()> {
    faire(moteur, move |m| m.chercher_doublons(&id, telecharger)).await
}

#[tauri::command]
async fn retirer_doublons(
    moteur: EtatMoteur<'_>,
    id: Id,
    chemins: Vec<String>,
) -> Resultat<Doublons> {
    faire(moteur, move |m| m.retirer_doublons(&id, &chemins)).await
}

#[tauri::command]
async fn remettre_doublons(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Doublons> {
    faire(moteur, move |m| m.remettre_doublons(&id)).await
}

// ─── Images et aperçus ───────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn demander_images(moteur: EtatMoteur<'_>, ids: Vec<Id>) -> Resultat<()> {
    faire(moteur, |m| m.demander_images(ids)).await
}

#[tauri::command]
async fn apercu(moteur: EtatMoteur<'_>, id: Id, chemin: String, cote: Cote) -> Resultat<Apercu> {
    let pret = faire(moteur, move |m| m.apercu(&id, &chemin, cote)).await?;
    Ok(Apercu {
        genre: pret.genre,
        url: pret.fichier.as_deref().map(adresse),
        texte: pret.texte,
        largeur: pret.largeur,
        hauteur: pret.hauteur,
        format: pret.format,
        duree: pret.duree,
        frequence: pret.frequence,
        onde: pret.onde,
        modele: pret.modele,
    })
}

#[tauri::command]
async fn vignettes(
    moteur: EtatMoteur<'_>,
    id: Id,
    cote: Cote,
    chemins: Vec<String>,
) -> Resultat<Vec<Option<String>>> {
    let images = faire(moteur, move |m| m.vignettes(&id, cote, chemins)).await?;
    let images = images.iter();
    Ok(images.map(|i| i.as_deref().map(adresse)).collect())
}

#[tauri::command]
async fn apercu_image(choisies: State<'_, Arc<Choisies>>, chemin: String) -> Resultat<String> {
    choisies.apercu(&chemin)
}

pub fn adresse(fichier: &Path) -> String {
    const GARDES: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    let chemin = fichier.to_string_lossy();
    let chemin = utf8_percent_encode(&chemin, GARDES);
    if cfg!(windows) {
        format!("http://asset.localhost/{chemin}")
    } else {
        format!("asset://localhost/{chemin}")
    }
}

// ─── Page Workshop ───────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn fiche(moteur: EtatMoteur<'_>, id: Id) -> Resultat<Fiche> {
    faire(moteur, move |m| m.lire_fiche(&id)).await
}

#[tauri::command]
async fn modifier_fiche(
    moteur: EtatMoteur<'_>,
    id: Id,
    modification: ModificationFiche,
) -> Resultat<Fiche> {
    faire(moteur, move |m| m.modifier_fiche(&id, modification)).await
}

// ─── Ouvrir ailleurs ─────────────────────────────────────────────────────────────────────────────

fn ouvrir_chemin(app: &AppHandle, chemin: &Path) -> Resultat<()> {
    app.opener()
        .open_path(chemin.to_string_lossy(), None::<&str>)
        .map_err(|e| Erreur::inattendu(e.to_string()))
}

pub fn ouvrir_lien(app: &AppHandle, lien: &str) -> Resultat<()> {
    if app.state::<EnDemonstration>().0 {
        return Ok(());
    }
    app.opener()
        .open_url(lien, None::<&str>)
        .map_err(|e| Erreur::inattendu(e.to_string()))
}

#[tauri::command]
async fn ouvrir_dossier(app: AppHandle, moteur: EtatMoteur<'_>, id: Id) -> Resultat<()> {
    faire(moteur, move |m| ouvrir_chemin(&app, &m.dossier(&id)?)).await
}

#[tauri::command]
async fn ouvrir_page(app: AppHandle, moteur: EtatMoteur<'_>, id: Id) -> Resultat<()> {
    faire(moteur, move |m| {
        let adresses = m.adresses(&id)?;
        let dans_steam = m.atelier().etat().connecte;
        let lien = if dans_steam {
            adresses.page_steam
        } else {
            adresses.page_web
        };
        ouvrir_lien(&app, &lien)
    })
    .await
}

#[tauri::command]
async fn ouvrir_historique_steam(app: AppHandle, moteur: EtatMoteur<'_>, id: Id) -> Resultat<()> {
    faire(moteur, move |m| {
        let adresses = m.adresses(&id)?;
        let dans_steam = m.atelier().etat().connecte;
        let lien = if dans_steam {
            adresses.notes_steam
        } else {
            adresses.notes_web
        };
        ouvrir_lien(&app, &lien)
    })
    .await
}

#[tauri::command]
async fn ouvrir_sauvegardes(app: AppHandle, moteur: EtatMoteur<'_>) -> Resultat<()> {
    faire(moteur, move |m| {
        ouvrir_chemin(&app, &m.dossier_des_sauvegardes()?)
    })
    .await
}

#[tauri::command]
async fn ouvrir_journal(app: AppHandle, moteur: EtatMoteur<'_>) -> Resultat<()> {
    faire(moteur, move |m| ouvrir_chemin(&app, m.journal().chemin())).await
}

#[tauri::command]
async fn ouvrir_aide_discord(app: AppHandle) -> Resultat<()> {
    ouvrir_lien(&app, AIDE_DISCORD)
}

#[tauri::command]
async fn ouvrir_steam(app: AppHandle) -> Resultat<()> {
    ouvrir_lien(&app, "steam://open/main")
}

// ─── Fenêtre ─────────────────────────────────────────────────────────────────────────────────────

#[tauri::command]
async fn quitter(fenetre: State<'_, Arc<Fenetre>>, terminer: bool) -> Resultat<()> {
    fenetre.quitter(terminer);
    Ok(())
}

#[tauri::command]
async fn interface_prete(fenetre: State<'_, Arc<Fenetre>>) -> Resultat<()> {
    fenetre.montrer();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::ipc::CallbackFn;
    use tauri::test::{get_ipc_response, mock_builder, INVOKE_KEY};
    use tauri::webview::InvokeRequest;
    use tauri::WebviewWindowBuilder;

    #[test]
    fn adresse_d_un_apercu() {
        let vue = adresse(Path::new("/tmp/é à/ab_1.png"));
        let fin = "%2Ftmp%2F%C3%A9%20%C3%A0%2Fab_1.png";
        assert!(vue.ends_with(fin), "{vue}");
    }

    #[test]
    fn la_page_n_a_que_les_droits_dont_elle_se_sert() {
        let app = mock_builder().build(tauri::generate_context!()).unwrap();
        let page = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .unwrap();
        let permise = |commande: &str| {
            let locale = match cfg!(windows) {
                true => "http://tauri.localhost",
                false => "tauri://localhost",
            };
            let demande = InvokeRequest {
                cmd: commande.to_owned(),
                callback: CallbackFn(0),
                error: CallbackFn(1),
                url: locale.parse().unwrap(),
                body: tauri::ipc::InvokeBody::default(),
                headers: tauri::http::HeaderMap::default(),
                invoke_key: INVOKE_KEY.to_string(),
            };
            let refus = get_ipc_response(&page, demande).err();
            !refus.is_some_and(|e| e.to_string().contains("not allowed"))
        };
        for sienne in [
            "event|listen",
            "event|unlisten",
            "window|is_maximized",
            "window|minimize",
            "window|start_dragging",
            "window|toggle_maximize",
            "dialog|open",
        ] {
            assert!(permise(&format!("plugin:{sienne}")), "{sienne}");
        }
        for autre in [
            "event|emit",
            "window|destroy",
            "window|set_title",
            "webview|create_webview_window",
            "menu|new",
            "path|resolve_directory",
            "resources|close",
            "dialog|save",
            "opener|open_url",
            "updater|check",
        ] {
            assert!(!permise(&format!("plugin:{autre}")), "{autre}");
        }
    }
}
