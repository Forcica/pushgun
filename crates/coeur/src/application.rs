mod atelier;
mod etabli;
mod preparation;

use crate::disque;
use crate::etat::Base;
use crate::sauvegardes::{Ebauche, Motif, Sauvegardes};
use crate::suivi::Suivi;
use crate::types::Contenu;
use crate::{Erreur, Resultat};
use atelier::{Atelier, Direction, Journal, ATELIER, FORMAT, IMPOSSIBLE, JOURNAL};
use etabli::Etabli;
use preparation::{preparer, Prepare};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Geste {
    pub chemin: String,
    pub reel: String,
    pub avant: Option<Contenu>,
    pub apres: Option<Contenu>,
}

pub(crate) type Deposer<'a> =
    dyn Fn(&Geste, &Path, &dyn Fn(u64) -> Resultat<()>) -> Resultat<Contenu> + Sync + 'a;

pub(crate) struct Demande<'a> {
    pub dossier: &'a Path,
    pub id: &'a str,
    pub nom: &'a str,
    pub gestes: Vec<Geste>,
    pub deposer: &'a Deposer<'a>,
    pub sauvegardes: &'a Sauvegardes,
    pub motif: Motif,
    pub version: Option<u32>,
    pub base: Option<(&'a Path, Base)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reprise {
    Rien,
    Terminee,
    Annulee,
}

// ─── Appliquer ───────────────────────────────────────────────────────────────────────────────────

pub(crate) fn appliquer(mut demande: Demande, suivi: Suivi) -> Resultat<Option<PathBuf>> {
    if demande.gestes.is_empty() {
        if let Some((fichier, base)) = demande.base {
            base.enregistrer(fichier)?;
        }
        return Ok(None);
    }
    demande
        .gestes
        .sort_by(|a, b| (a.apres.is_some(), &a.chemin).cmp(&(b.apres.is_some(), &b.chemin)));
    if demande.sauvegardes.racine().starts_with(demande.dossier) {
        return Err(Erreur::inattendu(
            "the backups are inside the content pack folder",
        ));
    }
    let atelier = Atelier::ouvrir(demande.dossier)?;
    if atelier.journal().exists() {
        return Err(Erreur::simple("reprise_necessaire"));
    }
    atelier.vider();
    let _ = fs::remove_dir_all(atelier.anciens());
    let prepare = match preparer(&atelier, &demande, suivi) {
        Ok(prepare) => prepare,
        Err(e) => {
            atelier.fermer();
            return Err(e);
        }
    };
    let Prepare {
        ebauche,
        signatures,
        dossiers_crees,
    } = prepare;
    let (fichier_base, base) = demande
        .base
        .map_or((None, None), |(f, b)| (Some(f), Some(b)));
    let mut journal = Journal {
        format: FORMAT,
        direction: Direction::Avancer,
        id: demande.id.to_owned(),
        nom: demande.nom.to_owned(),
        sauvegarde: ebauche.as_ref().map(Ebauche::relatif),
        gestes: demande.gestes,
        dossiers_crees,
        base,
    };
    if let Err(e) = atelier.ecrire_journal(&journal) {
        if let Some(ebauche) = ebauche {
            ebauche.abandonner();
        }
        atelier.fermer();
        return Err(e);
    }
    let sauvegarde = ebauche.as_ref().map(|e| e.dossier().to_path_buf());
    let etabli = Etabli {
        atelier: &atelier,
        sauvegardes: demande.sauvegardes,
        fichier_base,
    };
    let avance = etabli.avancer(&journal, Some(&signatures));
    if let Err(cause) = avance {
        journal.direction = Direction::Reculer;
        let recule = atelier
            .ecrire_journal(&journal)
            .and_then(|()| etabli.reculer(&journal, sauvegarde.as_deref()));
        if let Err(e) = recule {
            return Err(retour_incomplet(&cause, &e));
        }
        atelier.terminer(journal);
        return Err(cause);
    }
    atelier.terminer(journal);
    Ok(sauvegarde)
}

// ─── Reprendre après une coupure ─────────────────────────────────────────────────────────────────

pub fn reprise_en_attente(dossier: &Path) -> bool {
    disque::absolu(dossier).join(ATELIER).join(JOURNAL).exists()
}

pub fn reprendre(
    dossier: &Path,
    sauvegardes: &Sauvegardes,
    fichier_base: &Path,
) -> Resultat<Reprise> {
    let dossier = disque::absolu(dossier);
    if !dossier.join(ATELIER).is_dir() {
        return Ok(Reprise::Rien);
    }
    let atelier = Atelier::ouvrir(&dossier)?;
    let journal = match atelier.lire_journal() {
        Err(e) if e.est(IMPOSSIBLE) => return Err(atelier.renoncer(e)),
        lu => lu?,
    };
    let Some(mut journal) = journal else {
        atelier.fermer();
        return Ok(Reprise::Rien);
    };
    let sauvegarde = journal
        .sauvegarde
        .as_deref()
        .and_then(|s| sauvegardes.retrouver(s));
    let etabli = Etabli {
        atelier: &atelier,
        sauvegardes,
        fichier_base: Some(fichier_base),
    };
    if journal.direction == Direction::Avancer {
        if etabli.avancer(&journal, None).is_ok() {
            atelier.terminer(journal);
            return Ok(Reprise::Terminee);
        }
        journal.direction = Direction::Reculer;
        atelier.ecrire_journal(&journal)?;
    }
    let reprise = match journal.direction {
        Direction::Reculer => match etabli.reculer(&journal, sauvegarde.as_deref()) {
            Err(e) if e.est(IMPOSSIBLE) => return Err(atelier.renoncer(e)),
            recule => recule.map(|()| Reprise::Annulee)?,
        },
        _ => Reprise::Terminee,
    };
    atelier.terminer(journal);
    Ok(reprise)
}

fn retour_incomplet(cause: &Erreur, retour: &Erreur) -> Erreur {
    let code = match retour.code.as_str() {
        "fichier_ouvert" => "retour_incomplet_ouvert",
        "fichier_protege" => "retour_incomplet_protege",
        "disque_plein" | "disque_plein_manque" => "retour_incomplet_plein",
        _ => "retour_incomplet",
    };
    Erreur {
        chemin: retour.chemin.clone().or_else(|| cause.chemin.clone()),
        ..Erreur::simple(code).avec_technique(format!("rollback: {retour}; first error: {cause}"))
    }
}
