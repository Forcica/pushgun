use crate::lignes::Ligne;
use crate::soucis::Souci;
use coeur::regles;
use coeur::types::{
    Changement, Content, Doublon, EnDouble, Etat, Fiche, Garder, Genre, GenreDoublon, Phase, Sens,
    TypeAsset, Version, Visibilite,
};
use serde_json::{json, Value};
use std::path::Path;

// ─── Mots ────────────────────────────────────────────────────────────────────────────────────────

const VISIBILITES: [(Visibilite, &str); 4] = [
    (Visibilite::Moi, "private"),
    (Visibilite::Amis, "friends"),
    (Visibilite::NonListe, "unlisted"),
    (Visibilite::Public, "public"),
];

pub fn sens(sens: Sens) -> &'static str {
    match sens {
        Sens::Publier => "publish",
        Sens::Recuperer => "download",
        Sens::Comparer => "compare",
        Sens::Doublons => "find_duplicates",
    }
}

pub fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Attente => "waiting",
        Phase::Controle => "reading_folder",
        Phase::Verification => "checking_online_version",
        Phase::Gma => "packing",
        Phase::Steam => "uploading",
        Phase::Telechargement => "downloading",
        Phase::Application => "comparing_or_writing_files",
        Phase::Discord => "announcing",
        Phase::Fini => "done",
        Phase::Bloque | Phase::Echec => "failed",
        Phase::Annule => "cancelled",
    }
}

pub fn etat(etat: Etat) -> &'static str {
    match etat {
        Etat::Inconnu => "never_compared",
        Etat::Verification => "not_checked_since_start",
        Etat::AJour => "up_to_date",
        Etat::APublier => "changes_to_publish",
        Etat::ARecuperer => "changes_to_download",
        Etat::RecupererPuisPublier => "download_then_publish",
        Etat::Conflit => "conflict",
        Etat::ATrancher => "differs_without_common_version",
        Etat::DossierVide => "empty_folder",
        Etat::DossierAbsent => "missing_folder",
        Etat::Erreur => "error",
        Etat::Distant => "no_folder_on_this_pc",
    }
}

pub fn genre(genre: Genre) -> &'static str {
    match genre {
        Genre::Ajoute => "added",
        Genre::Modifie => "modified",
        Genre::Supprime => "removed",
    }
}

pub fn type_d_asset(type_asset: TypeAsset) -> &'static str {
    match type_asset {
        TypeAsset::Texture => "texture",
        TypeAsset::Materiau => "material",
        TypeAsset::Modele => "model",
        TypeAsset::Son => "sound",
        TypeAsset::Map => "map",
        TypeAsset::Particules => "particles",
        TypeAsset::Police => "font",
        TypeAsset::Autre => "other",
    }
}

pub fn genre_de_doublon(genre: GenreDoublon) -> &'static str {
    match genre {
        GenreDoublon::Identique => "identical",
        GenreDoublon::Different => "different",
        GenreDoublon::Copie => "copy",
    }
}

fn cote(garder: Garder) -> &'static str {
    match garder {
        Garder::Mien => "mine",
        Garder::Leur => "theirs",
    }
}

pub fn visibilite(voulue: Visibilite) -> &'static str {
    let trouvee = VISIBILITES.iter().find(|(v, _)| *v == voulue);
    trouvee.map_or("private", |(_, mot)| mot)
}

pub fn lire_visibilite(mot: &str) -> Option<Visibilite> {
    VISIBILITES.iter().find(|(_, m)| *m == mot).map(|(v, _)| *v)
}

pub fn date(unix: u64) -> Option<String> {
    let date = chrono::DateTime::from_timestamp(i64::try_from(unix).ok()?, 0)?;
    Some(date.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

pub fn nom_du_dossier(dossier: &str) -> Option<String> {
    let nom = Path::new(dossier).file_name()?;
    Some(nom.to_string_lossy().into_owned())
}

fn sans(mut vue: Value, inutiles: &[(&str, bool)]) -> Value {
    if let Some(champs) = vue.as_object_mut() {
        for (champ, _) in inutiles.iter().filter(|(_, inutile)| *inutile) {
            champs.remove(*champ);
        }
    }
    vue
}

// ─── Contents ────────────────────────────────────────────────────────────────────────────────────

pub fn content(c: &Content) -> Value {
    let vue = json!({
        "content_id": c.id,
        "title": c.nom,
        "folder_name": c.dossier.as_deref().and_then(nom_du_dossier),
        "state": etat(c.etat),
        "changes_to_publish": c.a_publier,
        "unselected_changes": c.decoches,
        "changes_to_download": c.a_recuperer,
        "conflicts": c.conflits,
        "needs_download_bytes": c.a_telecharger,
        "folder_version": c.base_version,
        "online_version": c.version_en_ligne,
        "last_author": c.auteur,
        "last_published": c.date.and_then(date),
        "published_with_another_tool": c.hors_outil,
        "size_bytes": c.taille,
        "files": c.fichiers,
        "account_can_publish": c.peut_publier,
        "error": c.erreur.clone().map(|e| Souci::from(e).vue()),
    });
    sans(
        vue,
        &[
            ("folder_name", c.dossier.is_none()),
            ("changes_to_publish", c.a_publier == 0),
            ("unselected_changes", c.decoches == 0),
            ("changes_to_download", c.a_recuperer == Some(0)),
            ("conflicts", c.conflits == Some(0)),
            ("needs_download_bytes", c.a_telecharger == Some(0)),
            ("folder_version", c.base_version.is_none()),
            ("last_author", c.auteur.is_none()),
            ("published_with_another_tool", !c.hors_outil),
            ("files", c.fichiers == 0),
            ("account_can_publish", c.peut_publier),
            ("error", c.erreur.is_none()),
        ],
    )
}

pub fn version(v: &Version) -> Value {
    let vue = json!({
        "version": v.version,
        "author": v.auteur,
        "date": date(v.date),
        "note": v.note,
        "added": v.ajoutes,
        "modified": v.modifies,
        "removed": v.supprimes,
        "online_now": v.en_ligne,
        "folder_is_based_on_it": v.base,
        "published_with_another_tool": v.hors_outil,
    });
    sans(
        vue,
        &[
            ("online_now", !v.en_ligne),
            ("folder_is_based_on_it", !v.base),
            ("published_with_another_tool", !v.hors_outil),
        ],
    )
}

pub fn fiche(f: &Fiche) -> Value {
    json!({
        "content_id": f.id,
        "title": f.titre,
        "tags": f.etiquettes,
        "visibility": visibilite(f.visibilite),
        "subscribers": f.abonnes,
        "created": date(f.cree_le),
        "updated": date(f.maj_le),
        "online_size_bytes": f.taille,
    })
}

// ─── Changements ─────────────────────────────────────────────────────────────────────────────────

pub fn changement(c: &Changement) -> Value {
    let vue = json!({
        "path": c.chemin,
        "type": type_d_asset(c.type_asset),
        "kind": genre(c.genre),
        "size_bytes": c.taille,
        "previous_size_bytes": c.taille_avant,
        "selected": c.coche,
        "conflict": c.conflit,
    });
    let inutiles = [
        ("previous_size_bytes", c.taille_avant.is_none()),
        ("conflict", !c.conflit),
    ];
    let mut vue = sans(vue, &inutiles);
    if let Some(groupe) = &c.groupe {
        vue["model"] = json!(groupe);
    }
    if c.exclu {
        vue["ignored_by_addon_json"] = json!(true);
    }
    if let Some(garder) = c.conseil {
        vue["suggested_keep"] = json!(cote(garder));
    }
    vue
}

pub fn changements(ligne: &Ligne<(Changement, bool)>) -> Value {
    let [(premier, a_la_main), ..] = ligne.fichiers[..] else {
        return Value::Null;
    };
    let mut vue = changement(premier);
    if *a_la_main {
        vue["unselected_by_user"] = json!(true);
    }
    if !ligne.fins.is_empty() {
        let fichiers = || ligne.fichiers.iter().map(|(c, _)| c);
        vue["size_bytes"] = json!(fichiers().map(|c| c.taille).sum::<u64>());
        if premier.taille_avant.is_some() {
            let avant = fichiers().filter_map(|c| c.taille_avant);
            vue["previous_size_bytes"] = json!(avant.sum::<u64>());
        }
        nommer_le_modele(&mut vue, ligne.chemin, &ligne.fins);
    }
    vue
}

fn nommer_le_modele(vue: &mut Value, chemin: &str, fins: &[&str]) {
    vue["path"] = json!(chemin);
    vue["extensions"] = json!(fins);
    if let Some(champs) = vue.as_object_mut() {
        champs.remove("model");
    }
}

pub fn comptes(fichiers: &[Changement]) -> (usize, usize, usize) {
    let nombre = |genre| fichiers.iter().filter(|c| c.genre == genre).count();
    (
        nombre(Genre::Ajoute),
        nombre(Genre::Modifie),
        nombre(Genre::Supprime),
    )
}

pub fn poids(fichiers: &[Changement]) -> u64 {
    let gardes = fichiers.iter().filter(|c| c.genre != Genre::Supprime);
    gardes.map(|c| c.taille).sum()
}

// ─── Doublons ────────────────────────────────────────────────────────────────────────────────────

const AILLEURS_MAX: usize = 5;

pub fn en_double(ligne: &Ligne<EnDouble>) -> Value {
    let [premier, ..] = ligne.fichiers[..] else {
        return Value::Null;
    };
    let mut vue = json!({
        "path": premier.chemin,
        "other_content_id": premier.autre_id,
        "same_content": premier.identique,
    });
    if !ligne.fins.is_empty() {
        nommer_le_modele(&mut vue, ligne.chemin, &ligne.fins);
    }
    vue
}

pub fn doublon(d: &Doublon) -> Value {
    let ailleurs = d.ailleurs.iter().take(AILLEURS_MAX).map(|a| {
        let vue = json!({"content_id": a.item, "title": a.titre, "path": a.chemin, "size_bytes": a.taille});
        let inutiles = [
            ("path", a.chemin == d.chemin),
            ("size_bytes", a.taille == d.taille),
        ];
        sans(vue, &inutiles)
    });
    let mut vue = json!({
        "path": d.chemin,
        "type": type_d_asset(d.type_asset),
        "kind": genre_de_doublon(d.genre),
        "size_bytes": d.taille,
        "online_now": d.en_ligne,
        "also_in": ailleurs.collect::<Vec<_>>(),
        "also_in_total": d.ailleurs.len(),
    });
    if let Some(groupe) = &d.groupe {
        vue["model"] = json!(groupe);
    }
    vue
}

pub fn doublons(ligne: &Ligne<Doublon>) -> Value {
    let [premier, ..] = ligne.fichiers[..] else {
        return Value::Null;
    };
    let mut vue = doublon(premier);
    if !ligne.fins.is_empty() {
        let tailles = ligne.fichiers.iter().map(|d| d.taille);
        vue["size_bytes"] = json!(tailles.sum::<u64>());
        nommer_le_modele(&mut vue, ligne.chemin, &ligne.fins);
        let ailleurs = premier.ailleurs.iter().take(AILLEURS_MAX).map(|a| {
            let chemin = regles::cle(&a.chemin);
            let vue = json!({"content_id": a.item, "title": a.titre, "path": chemin});
            sans(vue, &[("path", chemin == ligne.chemin)])
        });
        vue["also_in"] = ailleurs.collect();
    }
    vue
}

pub fn endroits(d: &Doublon) -> Vec<(&str, &str)> {
    let ailleurs = d.ailleurs.iter();
    ailleurs
        .map(|a| (a.item.as_str(), regles::cle(&a.chemin)))
        .collect()
}
