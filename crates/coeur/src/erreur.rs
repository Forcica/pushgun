use crate::langue::{valeurs, Langue, Valeur, Valeurs};
use crate::regles;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::path::Path;

// ─── Codes ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Reessayer,
    Recuperer,
    OuvrirSteam,
    ChoisirDossier,
    OuvrirPage,
    OuvrirDossier,
    Aucune,
}

#[rustfmt::skip]
pub const CODES: &[(&str, &[&str], Action)] = &[
    // ─── Fichiers et disque ──────────────────────────────────────────────────────────────────────
    ("dossier_absent", &["nom"], Action::ChoisirDossier),
    ("racine_absente", &["dossier"], Action::ChoisirDossier),
    ("aucun_dossier", &[], Action::ChoisirDossier),
    ("pas_de_content", &[], Action::ChoisirDossier),
    ("dossier_commun", &[], Action::ChoisirDossier),
    ("dossier_occupe", &[], Action::ChoisirDossier),
    ("dossier_vide", &[], Action::Recuperer),
    ("dossier_change", &[], Action::Reessayer),
    ("fichier_ouvert", &[], Action::Reessayer),
    ("fichier_protege", &[], Action::OuvrirDossier),
    ("place_prise_dossier", &[], Action::OuvrirDossier),
    ("place_prise_fichier", &[], Action::OuvrirDossier),
    ("disque_plein", &["disque"], Action::Reessayer),
    ("disque_plein_manque", &["disque", "manque"], Action::Reessayer),
    ("disque_plein_steam", &[], Action::Reessayer),
    ("trop_gros", &["nom", "taille", "surplus", "limite"], Action::OuvrirDossier),
    ("nom_trop_long", &[], Action::OuvrirDossier),
    ("nom_interdit", &[], Action::OuvrirDossier),
    ("nom_fin_interdite", &[], Action::OuvrirDossier),
    ("nom_reserve", &[], Action::OuvrirDossier),
    ("collision_casse", &["a", "b"], Action::OuvrirDossier),
    ("lien", &[], Action::OuvrirDossier),
    ("addon_json_illisible", &[], Action::OuvrirDossier),
    ("fichier_exclu", &[], Action::OuvrirDossier),
    ("apercu_impossible", &[], Action::Aucune),

    // ─── Télécharger ─────────────────────────────────────────────────────────────────────────────
    ("telechargement_abime", &[], Action::Reessayer),
    ("chemin_dangereux", &[], Action::OuvrirPage),
    ("versions_sans_arret", &[], Action::Reessayer),
    ("reprise_necessaire", &[], Action::Aucune),
    ("reprise_impossible", &[], Action::Aucune),
    ("reprise_en_attente", &[], Action::Aucune),
    ("retour_incomplet", &[], Action::Aucune),
    ("retour_incomplet_ouvert", &[], Action::Aucune),
    ("retour_incomplet_protege", &[], Action::Aucune),
    ("retour_incomplet_plein", &[], Action::Aucune),

    // ─── Versions et publication ─────────────────────────────────────────────────────────────────
    ("rien_a_publier", &[], Action::Aucune),
    ("jamais_compare", &[], Action::Aucune),
    ("conflit", &["n"], Action::Aucune),
    ("plus_recent", &[], Action::Recuperer),
    ("plus_recent_version", &["version"], Action::Recuperer),
    ("plus_recent_auteur", &["auteur", "version"], Action::Recuperer),
    ("choix_depasses", &[], Action::Aucune),
    ("choix_depasses_auteur", &["auteur", "version"], Action::Aucune),
    ("envoi_croise", &[], Action::Recuperer),
    ("envoi_croise_auteur", &["auteur"], Action::Recuperer),
    ("envoi_recouvrant", &[], Action::OuvrirPage),
    ("envoi_recouvrant_auteur", &["auteur"], Action::OuvrirPage),
    ("pas_encore_visible", &["nom"], Action::OuvrirPage),
    ("envoi_en_suspens", &[], Action::Reessayer),
    ("envoi_coupe", &["nom"], Action::Reessayer),
    ("envoi_en_cours", &[], Action::Reessayer),
    ("accord_depasse", &[], Action::Aucune),
    ("deja_en_cours", &[], Action::Reessayer),
    ("suivi_en_retard", &["nom"], Action::Aucune),
    ("suivi_abime", &[], Action::Reessayer),

    // ─── Liens ───────────────────────────────────────────────────────────────────────────────────
    ("lien_invalide", &[], Action::Aucune),
    ("lien_deja_pris", &["nom"], Action::Aucune),
    ("dossier_deja_pris", &["nom"], Action::Aucune),
    ("lien_douteux", &["communs", "total", "titre", "nom"], Action::ChoisirDossier),

    // ─── Doublons ────────────────────────────────────────────────────────────────────────────────
    ("collection_introuvable", &[], Action::Aucune),
    ("pas_une_collection", &[], Action::Aucune),
    ("collection_vide", &[], Action::Aucune),
    ("doublon_change", &[], Action::Aucune),
    ("retrait_disparu", &["n", "nom"], Action::Aucune),
    ("retrait_inconnu", &["n", "nom"], Action::Aucune),

    // ─── Steam ───────────────────────────────────────────────────────────────────────────────────
    ("steam_ferme", &[], Action::OuvrirSteam),
    ("steam_hors_ligne", &[], Action::OuvrirSteam),
    ("steam_droits", &[], Action::OuvrirSteam),
    ("steam_jeu_absent", &[], Action::OuvrirSteam),
    ("steam_ancien", &[], Action::OuvrirSteam),
    ("steam_compte", &[], Action::OuvrirSteam),
    ("steam_ferme_envoi", &["nom"], Action::OuvrirSteam),
    ("steam_acces", &["nom"], Action::OuvrirPage),
    ("steam_acces_lecture", &["nom"], Action::OuvrirPage),
    ("steam_acces_fiche", &["nom"], Action::OuvrirPage),
    ("page_bannie", &["nom"], Action::OuvrirPage),
    ("steam_introuvable", &["nom"], Action::OuvrirPage),
    ("steam_conditions", &["nom"], Action::OuvrirPage),
    ("steam_delai", &[], Action::Reessayer),
    ("steam_indisponible", &[], Action::Reessayer),
    ("steam_coupe", &[], Action::Reessayer),
    ("steam_limite", &[], Action::Reessayer),
    ("steam_frequence", &[], Action::Reessayer),
    ("steam_lecture", &[], Action::Reessayer),
    ("steam_demande_ratee", &[], Action::Reessayer),
    ("steam_delai_envoi", &["essais"], Action::Reessayer),
    ("steam_delai_incertain", &["nom"], Action::OuvrirPage),
    ("steam_indisponible_incertain", &["nom"], Action::OuvrirPage),
    ("steam_pas_a_jour", &["nom"], Action::Reessayer),
    ("steam_verrou", &["nom"], Action::Reessayer),
    ("steam_verrou_jeu", &["nom"], Action::Reessayer),
    ("steam_refus", &["numero"], Action::Reessayer),
    ("steam_refus_envoi", &["numero"], Action::Reessayer),
    ("fiche_incertaine", &[], Action::Reessayer),
    ("image_refusee", &[], Action::Aucune),
    ("image_refusee_steam", &[], Action::Aucune),

    // ─── Discord ─────────────────────────────────────────────────────────────────────────────────
    ("discord_refus", &[], Action::Aucune),
    ("discord_echec", &[], Action::Aucune),
    ("trop_de_webhooks", &[], Action::Aucune),
    ("discord_essai", &[], Action::Aucune),

    // ─── Outil ───────────────────────────────────────────────────────────────────────────────────
    ("mode_lecture", &[], Action::Aucune),
    ("deja_ouvert", &[], Action::Aucune),
    ("ancien_outil_ouvert", &["nom", "outil"], Action::Aucune),
    ("ancien_outil_envoie", &["nom", "outil"], Action::Aucune),
    ("demenagement_rate", &["nom", "outil"], Action::Aucune),
    ("outil_ancien", &[], Action::Aucune),
    ("outil_ancien_reglages", &[], Action::Aucune),
    ("annule", &[], Action::Aucune),

    // ─── Mises à jour ────────────────────────────────────────────────────────────────────────────
    ("maj_introuvable", &[], Action::Reessayer),
    ("maj_coupee", &[], Action::Reessayer),
    ("maj_refusee", &[], Action::Reessayer),
    ("maj_ancienne", &["version"], Action::Aucune),
    ("maj_travail", &[], Action::Reessayer),
    ("maj_demande", &[], Action::Aucune),
    ("maj_dossier_protege", &[], Action::Aucune),
    ("maj_en_cours", &[], Action::Aucune),
    ("maj_ratee", &["version"], Action::Reessayer),
    ("inattendu", &[], Action::Reessayer),
];

// ─── Erreur ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Erreur {
    pub code: String,
    pub valeurs: Valeurs,
    pub technique: Option<String>,
    pub chemin: Option<String>,
    pub action: Action,
}

impl Erreur {
    pub fn nouvelle(code: &str, valeurs: Valeurs) -> Self {
        let connu = CODES.iter().find(|(nom, ..)| *nom == code);
        debug_assert!(connu.is_some(), "{code} is missing from CODES");
        debug_assert!(
            connu.is_none_or(|(_, noms, _)| {
                noms.len() == valeurs.len() && noms.iter().all(|n| valeurs.contains_key(*n))
            }),
            "{code} : {valeurs:?}"
        );
        Self {
            code: code.to_owned(),
            valeurs,
            technique: None,
            chemin: None,
            action: connu.map_or(Action::Aucune, |(.., action)| *action),
        }
    }

    pub fn simple(code: &str) -> Self {
        Self::nouvelle(code, Valeurs::new())
    }

    pub fn avec_chemin(mut self, chemin: impl Into<String>) -> Self {
        self.chemin = Some(chemin.into());
        self
    }

    pub fn avec_technique(mut self, technique: impl Into<String>) -> Self {
        self.technique = Some(technique.into());
        self
    }

    pub fn est(&self, code: &str) -> bool {
        self.code == code
    }

    pub fn est_passagere(&self) -> bool {
        self.est("fichier_ouvert") || self.est("dossier_change")
    }

    pub fn titre(&self, langue: Langue) -> String {
        langue.phrase(&format!("erreur.{}.titre", self.code), &self.valeurs)
    }

    pub fn detail(&self, langue: Langue) -> String {
        langue.phrase(&format!("erreur.{}.detail", self.code), &self.valeurs)
    }

    // ─── Fichiers et disque ──────────────────────────────────────────────────────────────────────

    pub fn dossier_absent(dossier: &Path) -> Self {
        let nom = dossier
            .file_name()
            .unwrap_or(dossier.as_os_str())
            .to_string_lossy();
        Self::nouvelle(
            "dossier_absent",
            valeurs([("nom", nom.into_owned().into())]),
        )
        .avec_chemin(dossier.display().to_string())
    }

    pub fn dossier_vide() -> Self {
        Self::simple("dossier_vide")
    }

    pub fn dossier_change(chemin: &str) -> Self {
        Self::simple("dossier_change").avec_chemin(chemin)
    }

    pub fn place_prise(chemin: &str) -> Self {
        Self::simple("place_prise_dossier").avec_chemin(chemin)
    }

    pub fn dossier_pris(chemin: &str) -> Self {
        Self::simple("place_prise_fichier").avec_chemin(chemin)
    }

    pub fn fichier_ouvert(chemin: impl Into<String>) -> Self {
        Self::simple("fichier_ouvert").avec_chemin(chemin)
    }

    pub fn fichier_protege(chemin: impl Into<String>) -> Self {
        Self::simple("fichier_protege").avec_chemin(chemin)
    }

    pub fn nom_refuse(chemin: &str, refus: regles::Refus) -> Self {
        Self::simple(refus.code())
            .avec_technique(refus.raison())
            .avec_chemin(chemin)
    }

    pub fn disque_plein(chemin: &Path, manque: Option<u64>) -> Self {
        let disque: Valeur = nom_du_disque(chemin).into();
        match manque {
            Some(manque) => Self::nouvelle(
                "disque_plein_manque",
                valeurs([("disque", disque), ("manque", manque.into())]),
            ),
            None => Self::nouvelle("disque_plein", valeurs([("disque", disque)])),
        }
    }

    pub fn trop_gros(nom: &str, taille: u64) -> Self {
        let surplus = taille.saturating_sub(regles::LIMITE);
        Self::nouvelle(
            "trop_gros",
            valeurs([
                ("nom", nom.into()),
                ("taille", taille.into()),
                ("surplus", surplus.into()),
                ("limite", regles::LIMITE.into()),
            ]),
        )
    }

    pub fn lecture(chemin: impl Into<String>, source: &io::Error) -> Self {
        Self::du_systeme(chemin.into(), source)
    }

    pub fn ecriture(chemin: impl Into<String>, source: &io::Error) -> Self {
        Self::du_systeme(chemin.into(), source)
    }

    fn du_systeme(chemin: String, source: &io::Error) -> Self {
        let erreur = match cause(source) {
            Cause::Ouvert => Self::fichier_ouvert(chemin),
            Cause::Protege => Self::fichier_protege(chemin),
            Cause::DisquePlein => Self::disque_plein(Path::new(&chemin), None),
            Cause::Absent => Self::dossier_change(&chemin),
            Cause::NomTropLong => Self::simple("nom_trop_long").avec_chemin(chemin),
            Cause::Autre => Self::simple("inattendu").avec_chemin(chemin),
        };
        erreur.avec_technique(source.to_string())
    }

    // ─── Versions et publication ─────────────────────────────────────────────────────────────────

    pub fn telechargement_abime() -> Self {
        Self::simple("telechargement_abime")
    }

    pub fn rien_a_publier() -> Self {
        Self::simple("rien_a_publier")
    }

    pub fn jamais_compare() -> Self {
        Self::simple("jamais_compare")
    }

    pub fn conflit(restants: usize) -> Self {
        Self::nouvelle("conflit", valeurs([("n", restants.into())]))
    }

    // ─── Outil ───────────────────────────────────────────────────────────────────────────────────

    pub fn annule() -> Self {
        Self::simple("annule")
    }

    pub fn inattendu(technique: impl Into<String>) -> Self {
        Self::simple("inattendu").avec_technique(technique)
    }
}

impl fmt::Display for Erreur {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let anglais = Langue::SECOURS;
        let (titre, detail) = (self.titre(anglais), self.detail(anglais));
        write!(
            f,
            "{}. {detail} [{}]",
            titre.trim_end_matches('.'),
            self.code
        )?;
        for suite in [&self.chemin, &self.technique].into_iter().flatten() {
            write!(f, " {suite}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Erreur {}

// ─── Erreurs du système ──────────────────────────────────────────────────────────────────────────

enum Cause {
    Ouvert,
    Protege,
    DisquePlein,
    Absent,
    NomTropLong,
    Autre,
}

fn cause(source: &io::Error) -> Cause {
    if cfg!(windows) {
        match source.raw_os_error() {
            Some(32 | 33 | 1224) => return Cause::Ouvert,
            Some(39 | 112) => return Cause::DisquePlein,
            Some(206) => return Cause::NomTropLong,
            Some(5 | 19 | 225 | 226) => return Cause::Protege,
            _ => {}
        }
    }
    match source.kind() {
        io::ErrorKind::NotFound => Cause::Absent,
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => Cause::Protege,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Cause::DisquePlein,
        io::ErrorKind::InvalidFilename => Cause::NomTropLong,
        io::ErrorKind::ResourceBusy | io::ErrorKind::ExecutableFileBusy => Cause::Ouvert,
        _ => Cause::Autre,
    }
}

fn nom_du_disque(chemin: &Path) -> String {
    let texte = chemin.to_string_lossy();
    let texte = texte.trim_start_matches(r"\\?\");
    if let Some(reseau) = texte.strip_prefix(r"UNC\").or(texte.strip_prefix(r"\\")) {
        let partage: Vec<&str> = reseau.split('\\').take(2).collect();
        return format!(r"\\{}", partage.join(r"\"));
    }
    match texte.as_bytes() {
        [lettre, b':', ..] if lettre.is_ascii_alphabetic() => {
            format!("{}:", char::from(lettre.to_ascii_uppercase()))
        }
        _ => "/".to_owned(),
    }
}

// ─── Essais ──────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn causes_connues() {
        for (genre, code) in [
            (io::ErrorKind::StorageFull, "disque_plein"),
            (io::ErrorKind::NotFound, "dossier_change"),
            (io::ErrorKind::PermissionDenied, "fichier_protege"),
            (io::ErrorKind::ReadOnlyFilesystem, "fichier_protege"),
            (io::ErrorKind::ResourceBusy, "fichier_ouvert"),
        ] {
            assert_eq!(Erreur::lecture("x", &genre.into()).code, code);
        }
        let e = Erreur::ecriture("a.vtf", &io::Error::other("bizarre"));
        assert!(e.est("inattendu") && e.technique.as_deref() == Some("bizarre"));
        assert_eq!(e.chemin.as_deref(), Some("a.vtf"));
        assert!(e.to_string().ends_with("[inattendu] a.vtf bizarre"), "{e}");
    }

    #[test]
    fn disques() {
        for (chemin, attendu) in [
            (r"d:\addons\a", "D:"),
            (r"\\?\c:\a", "C:"),
            (r"\\serveur\partage\a\b", r"\\serveur\partage"),
            (r"\\?\UNC\serveur\partage\a", r"\\serveur\partage"),
            ("/tmp", "/"),
        ] {
            assert_eq!(nom_du_disque(Path::new(chemin)), attendu);
        }
    }

    #[test]
    fn phrases() {
        let (fr, en) = (Langue::nommee("fr").unwrap(), Langue::SECOURS);
        let e = Erreur::disque_plein(Path::new(r"d:\addons\a"), Some(1_200_000_000));
        assert_eq!(e.titre(fr), "Il manque 1,2\u{a0}Go sur D:");
        assert_eq!(e.titre(en), "D: needs 1.2\u{a0}GB more free space");
        let e = Erreur::trop_gros("Lampes", 4_120_000_000);
        assert_eq!(e.titre(fr), "«\u{a0}Lampes\u{a0}» dépasse 4\u{a0}Go");
        assert_eq!(
            e.detail(fr),
            "Il pèse 4,12\u{a0}Go. Retire au moins 120\u{a0}Mo."
        );
        assert_eq!(Erreur::conflit(1).titre(fr), "1 choix à faire");
        assert_eq!(Erreur::conflit(2).titre(en), "2 choices to make");
    }

    #[test]
    fn forme_du_contrat() {
        let json = serde_json::to_value(Erreur::trop_gros("Lampes", 4_120_000_000)).unwrap();
        assert_eq!(json["valeurs"]["taille"], 4_120_000_000_u64);
        assert_eq!(json["valeurs"]["nom"], "Lampes");
        assert_eq!(
            (&json["code"], &json["action"]),
            (&"trop_gros".into(), &"ouvrir_dossier".into())
        );
        assert!(json["technique"].is_null() && json["chemin"].is_null());
        assert_eq!(json.as_object().unwrap().len(), 5);
    }
}
