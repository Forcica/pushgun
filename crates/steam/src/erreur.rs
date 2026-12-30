use crate::{Details, Id};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::path::Path;

pub type Resultat<T> = Result<T, ErreurSteam>;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    SteamFerme,
    SteamHorsLigne,
    SteamJeuAbsent,
    SteamAcces,
    SteamDelai,
    SteamIndisponible,
    SteamLimite,
    SteamVerrou,
    SteamFrequence,
    SteamIntrouvable,
    SteamCompte,
    SteamConditions,
    SteamLecture,
    SteamRefus,
    DisquePlein,
    FichierOuvert,
    FichierProtege,
    TropGros,
    TelechargementAbime,
    PlusRecent,
    EnvoiCroise,
    LienInvalide,
    ImageRefusee,
    ModeLecture,
    Inattendu,
    Annule,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cas {
    #[default]
    Normal,
    Droits,
    Ancien,
    Bannie,
    PasAJour,
    Coupe,
    EnvoiEnCours,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seul {
    Non,
    Essais(u32),
    Attend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pendant {
    Lecture,
    Telechargement,
    Envoi,
    Creation,
    Fiche,
}

impl Code {
    pub const TOUS: [Code; 26] = [
        Code::SteamFerme,
        Code::SteamHorsLigne,
        Code::SteamJeuAbsent,
        Code::SteamAcces,
        Code::SteamDelai,
        Code::SteamIndisponible,
        Code::SteamLimite,
        Code::SteamVerrou,
        Code::SteamFrequence,
        Code::SteamIntrouvable,
        Code::SteamCompte,
        Code::SteamConditions,
        Code::SteamLecture,
        Code::SteamRefus,
        Code::DisquePlein,
        Code::FichierOuvert,
        Code::FichierProtege,
        Code::TropGros,
        Code::TelechargementAbime,
        Code::PlusRecent,
        Code::EnvoiCroise,
        Code::LienInvalide,
        Code::ImageRefusee,
        Code::ModeLecture,
        Code::Inattendu,
        Code::Annule,
    ];

    pub fn texte(self) -> &'static str {
        match self {
            Code::SteamFerme => "steam_ferme",
            Code::SteamHorsLigne => "steam_hors_ligne",
            Code::SteamJeuAbsent => "steam_jeu_absent",
            Code::SteamAcces => "steam_acces",
            Code::SteamDelai => "steam_delai",
            Code::SteamIndisponible => "steam_indisponible",
            Code::SteamLimite => "steam_limite",
            Code::SteamVerrou => "steam_verrou",
            Code::SteamFrequence => "steam_frequence",
            Code::SteamIntrouvable => "steam_introuvable",
            Code::SteamCompte => "steam_compte",
            Code::SteamConditions => "steam_conditions",
            Code::SteamLecture => "steam_lecture",
            Code::SteamRefus => "steam_refus",
            Code::DisquePlein => "disque_plein",
            Code::FichierOuvert => "fichier_ouvert",
            Code::FichierProtege => "fichier_protege",
            Code::TropGros => "trop_gros",
            Code::TelechargementAbime => "telechargement_abime",
            Code::PlusRecent => "plus_recent",
            Code::EnvoiCroise => "envoi_croise",
            Code::LienInvalide => "lien_invalide",
            Code::ImageRefusee => "image_refusee",
            Code::ModeLecture => "mode_lecture",
            Code::Inattendu => "inattendu",
            Code::Annule => "annule",
        }
    }

    pub fn seul(self) -> Seul {
        match self {
            Code::SteamFerme | Code::SteamHorsLigne | Code::SteamJeuAbsent => Seul::Attend,
            Code::SteamDelai
            | Code::SteamIndisponible
            | Code::SteamVerrou
            | Code::FichierOuvert => Seul::Essais(3),
            Code::SteamLecture | Code::SteamRefus => Seul::Essais(2),
            _ => Seul::Non,
        }
    }

    pub fn depuis_resultat(numero: i32) -> Code {
        match numero {
            3 | 6 | 21 | 34 | 35 | 36 | 48 | 49 | 50 => Code::SteamHorsLigne,
            15 | 24 => Code::SteamAcces,
            16 => Code::SteamDelai,
            10 | 20 | 22 | 32 | 37 | 38 | 44 | 55 | 76 | 80 | 131 => Code::SteamIndisponible,
            25 | 95 => Code::SteamLimite,
            33 => Code::SteamVerrou,
            84 | 87 | 96 | 108 => Code::SteamFrequence,
            9 | 42 | 86 => Code::SteamIntrouvable,
            17 | 26 | 43 | 45 | 69 | 73 | 82 | 83 | 105 | 112 | 114 | 116 | 118 | 123 => {
                Code::SteamCompte
            }
            53 => Code::SteamLecture,
            54 => Code::DisquePlein,
            _ => Code::SteamRefus,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.texte())
    }
}

// ─── Erreur ──────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ErreurSteam {
    pub code: Code,
    pub numero: Option<i32>,
    pub chemin: Option<String>,
    #[serde(default)]
    pub cas: Cas,
    pub technique: Option<String>,
    #[serde(default)]
    pub taille: Option<u64>,
    pub pendant: Pendant,
    pub incertain: bool,
    pub essais: u32,
    pub item_vide: Option<Id>,
    pub en_ligne: Option<Box<Details>>,
}

impl ErreurSteam {
    pub fn nouvelle(code: Code) -> Self {
        ErreurSteam {
            code,
            numero: None,
            chemin: None,
            cas: Cas::Normal,
            technique: None,
            taille: None,
            pendant: Pendant::Lecture,
            incertain: false,
            essais: 1,
            item_vide: None,
            en_ligne: None,
        }
    }

    pub fn depuis_resultat(numero: i32) -> Self {
        ErreurSteam {
            numero: Some(numero),
            ..Self::nouvelle(Code::depuis_resultat(numero))
        }
    }

    pub(crate) fn cas(mut self, cas: Cas) -> Self {
        self.cas = cas;
        self
    }

    pub(crate) fn selon_la_raison(mut self, raison: String) -> Self {
        if self.code == Code::SteamRefus && raison.contains("Access Denied") {
            self.code = Code::SteamAcces;
        }
        self.avec_technique(raison)
    }

    pub fn avec_technique(mut self, texte: impl Into<String>) -> Self {
        self.technique = Some(texte.into());
        self
    }

    pub fn sur(mut self, chemin: &Path) -> Self {
        self.chemin = Some(chemin.display().to_string());
        self
    }

    pub fn incertaine(mut self, incertain: bool) -> Self {
        self.incertain = incertain;
        self
    }

    pub(crate) fn pendant(mut self, pendant: Pendant) -> Self {
        self.pendant = pendant;
        if pendant == Pendant::Telechargement && self.code == Code::SteamLecture {
            self.code = Code::TelechargementAbime;
        }
        self
    }

    pub(crate) fn steam_ferme() -> Self {
        Self::nouvelle(Code::SteamFerme)
    }

    pub(crate) fn annulee() -> Self {
        Self::nouvelle(Code::Annule)
    }

    pub(crate) fn inattendue(technique: impl Into<String>) -> Self {
        Self::nouvelle(Code::Inattendu).avec_technique(technique)
    }

    pub(crate) fn disque(chemin: &Path, cause: &io::Error) -> Self {
        let code = match (cause.kind(), cause.raw_os_error()) {
            (_, Some(32 | 33)) if cfg!(windows) => Code::FichierOuvert,
            (io::ErrorKind::PermissionDenied, _) => Code::FichierProtege,
            (io::ErrorKind::StorageFull, _) => Code::DisquePlein,
            (_, Some(39 | 112)) if cfg!(windows) => Code::DisquePlein,
            _ => Code::Inattendu,
        };
        Self::nouvelle(code)
            .sur(chemin)
            .avec_technique(cause.to_string())
    }

    pub fn essais_permis(&self, attend: u32) -> u32 {
        match self.code.seul() {
            Seul::Non => 1,
            Seul::Essais(n) => n,
            Seul::Attend => attend,
        }
    }

    pub fn phrase(&self) -> &'static str {
        let envoi = matches!(self.pendant, Pendant::Envoi | Pendant::Creation);
        let fiche = self.pendant == Pendant::Fiche;
        match (self.code, self.cas) {
            _ if fiche && self.incertain => "fiche_incertaine",
            (Code::SteamFerme, _) if self.incertain => "steam_ferme_envoi",
            (Code::SteamDelai, _) if self.incertain => "steam_delai_incertain",
            (Code::SteamIndisponible, _) if self.incertain => "steam_indisponible_incertain",
            (_, Cas::Droits) => "steam_droits",
            (_, Cas::Ancien) => "steam_ancien",
            (_, Cas::Bannie) => "page_bannie",
            (_, Cas::PasAJour) => "steam_pas_a_jour",
            (_, Cas::Coupe) => "steam_coupe",
            (_, Cas::EnvoiEnCours) => "envoi_en_cours",
            (Code::SteamAcces, _) if fiche => "steam_acces_fiche",
            (Code::SteamAcces, _) if !envoi => "steam_acces_lecture",
            (Code::SteamLimite, _) if fiche => "image_refusee_steam",
            (Code::SteamDelai, _) if envoi => "steam_delai_envoi",
            (Code::SteamVerrou, _) if self.pendant == Pendant::Telechargement => "steam_verrou_jeu",
            (Code::SteamRefus, _) if self.numero.is_none() => "steam_demande_ratee",
            (Code::SteamRefus, _) if envoi => "steam_refus_envoi",
            (Code::DisquePlein, _) if self.chemin.is_none() => "disque_plein_steam",
            (code, _) => code.texte(),
        }
    }
}

impl fmt::Display for ErreurSteam {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.phrase())?;
        if let Some(numero) = self.numero {
            write!(f, ", Steam result {numero}")?;
        }
        if self.incertain {
            write!(f, ", may have worked")?;
        }
        if self.essais > 1 {
            write!(f, ", {} tries", self.essais)?;
        }
        for suite in [&self.chemin, &self.technique].into_iter().flatten() {
            write!(f, ", {suite}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ErreurSteam {}
