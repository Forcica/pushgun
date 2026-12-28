use coeur::erreur::CODES;
use coeur::langue::{valeurs, Valeur, Valeurs};
use coeur::Erreur;
use std::path::Path;
use steam::{Code, ErreurSteam, Pendant, Seul};

const ENVOI: &str = "envoi";

const PAGE: &str = "page";

#[derive(Debug)]
pub enum Arret {
    Annule,
    SteamAbsent,
    Bloque(Erreur),
    Echec(Erreur),
}

impl From<Erreur> for Arret {
    fn from(e: Erreur) -> Self {
        if e.est("annule") {
            Arret::Annule
        } else {
            Arret::Echec(e)
        }
    }
}

// ─── Erreurs de Steam ────────────────────────────────────────────────────────────────────────────

pub fn arret_de_steam(e: &ErreurSteam, nom: &str) -> Arret {
    if e.code == Code::Annule {
        Arret::Annule
    } else if e.code.seul() == Seul::Attend {
        Arret::SteamAbsent
    } else {
        Arret::Echec(de_steam(e, nom))
    }
}

pub fn de_steam(e: &ErreurSteam, nom: &str) -> Erreur {
    let nom = if nom.trim().is_empty() {
        "Workshop"
    } else {
        nom
    };
    let mut erreur = match (e.phrase(), &e.chemin) {
        ("disque_plein", Some(chemin)) => Erreur::disque_plein(Path::new(chemin), None),
        ("trop_gros", _) => Erreur::trop_gros(nom, e.taille.unwrap_or_default()),
        (code, _) => {
            let voulues = CODES.iter().find(|(connu, ..)| *connu == code);
            let possibles = valeurs([
                ("nom", nom.into()),
                ("essais", e.essais.into()),
                ("numero", e.numero.unwrap_or_default().into()),
            ]);
            let voulues = voulues.map_or(&[][..], |(_, noms, _)| noms);
            let garder = |(cle, _): &(String, _)| voulues.contains(&cle.as_str());
            Erreur::nouvelle(
                code,
                possibles.into_iter().filter(garder).collect::<Valeurs>(),
            )
        }
    };
    if e.incertain && matches!(e.pendant, Pendant::Envoi | Pendant::Creation) {
        erreur.valeurs.insert(ENVOI.into(), "inconnu".into());
    }
    erreur.chemin.clone_from(&e.chemin);
    let numero = e.numero.map(|n| format!("Steam result {n}"));
    let technique: Vec<String> = numero.into_iter().chain(e.technique.clone()).collect();
    if !technique.is_empty() {
        erreur.technique = Some(technique.join(", "));
    }
    erreur
}

fn avec_noms(code: &'static str, nom: &str, outil: &str) -> Erreur {
    Erreur::nouvelle(
        code,
        valeurs([("nom", nom.into()), ("outil", outil.into())]),
    )
}

// ─── Ce qui est en ligne après un échec ──────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reste {
    Ancienne,
    Rien,
    Inconnu,
    Dit,
}

pub fn reste(erreur: &Erreur) -> Reste {
    let cas = |cle: &str| match erreur.valeurs.get(cle) {
        Some(Valeur::Texte(cas)) => Some(cas.as_str()),
        _ => None,
    };
    let dit = ["envoi_croise", "steam_introuvable", "page_bannie"];
    match (cas(PAGE), cas(ENVOI)) {
        (Some("inconnue"), _) | (None, Some("inconnu")) => Reste::Inconnu,
        (Some(_), _) => Reste::Rien,
        _ if erreur.est("envoi_en_suspens") => Reste::Inconnu,
        _ if dit.iter().any(|d| erreur.code.starts_with(d)) => Reste::Dit,
        _ => Reste::Ancienne,
    }
}

pub fn dire_le_reste(mut erreur: Erreur) -> Erreur {
    if reste(&erreur) == Reste::Ancienne {
        erreur.valeurs.insert(ENVOI.into(), "ancienne".into());
    }
    erreur
}

pub fn creation_ratee(mut erreur: Erreur, page: bool, incertain: bool) -> Erreur {
    let cas = match (incertain, page) {
        (true, _) => "inconnue",
        (false, true) => "vide",
        (false, false) => "aucune",
    };
    erreur.valeurs.remove(ENVOI);
    erreur.valeurs.insert(PAGE.into(), cas.into());
    erreur
}

// ─── Contents et dossiers ────────────────────────────────────────────────────────────────────────

pub fn inconnu() -> Erreur {
    Erreur::inattendu("this content pack is not tracked")
}

pub fn content_occupe() -> Erreur {
    Erreur::simple("deja_en_cours")
}

pub fn mode_lecture() -> Erreur {
    Erreur::simple("mode_lecture")
}

pub fn racine_absente(racine: &str) -> Erreur {
    Erreur::nouvelle("racine_absente", valeurs([("dossier", racine.into())]))
}

pub fn dossier_occupe(dossier: &Path) -> Erreur {
    Erreur::simple("dossier_occupe").avec_chemin(dossier.display().to_string())
}

pub fn dossier_deja_pris(nom: &str) -> Erreur {
    Erreur::nouvelle("dossier_deja_pris", valeurs([("nom", nom.into())]))
}

pub fn lien_invalide() -> Erreur {
    Erreur::simple("lien_invalide")
}

pub fn lien_deja_pris(nom: &str) -> Erreur {
    Erreur::nouvelle("lien_deja_pris", valeurs([("nom", nom.into())]))
}

pub fn lien_douteux(dossier: &str, titre: &str, communs: usize, en_ligne: usize) -> Erreur {
    Erreur::nouvelle(
        "lien_douteux",
        valeurs([
            ("communs", communs.into()),
            ("total", en_ligne.into()),
            ("titre", titre.into()),
            ("nom", dossier.into()),
        ]),
    )
}

pub fn choix_depasses(auteur: Option<&str>, version: Option<u32>) -> Erreur {
    match (auteur, version) {
        (Some(auteur), Some(version)) => Erreur::nouvelle(
            "choix_depasses_auteur",
            valeurs([("auteur", auteur.into()), ("version", version.into())]),
        ),
        _ => Erreur::simple("choix_depasses"),
    }
}

pub fn retrait_douteux(disparu: bool, n: usize, nom: &str) -> Erreur {
    let code = if disparu {
        "retrait_disparu"
    } else {
        "retrait_inconnu"
    };
    Erreur::nouvelle(code, valeurs([("n", n.into()), ("nom", nom.into())]))
}

// ─── Envois ──────────────────────────────────────────────────────────────────────────────────────

fn avec_auteur(code: &str, auteur: Option<&str>) -> Erreur {
    match auteur {
        Some(auteur) => Erreur::nouvelle(
            &format!("{code}_auteur"),
            valeurs([("auteur", auteur.into())]),
        ),
        None => Erreur::simple(code),
    }
}

pub fn plus_recent(auteur: Option<&str>, version: Option<u32>) -> Erreur {
    match (auteur, version) {
        (Some(auteur), Some(version)) => Erreur::nouvelle(
            "plus_recent_auteur",
            valeurs([("auteur", auteur.into()), ("version", version.into())]),
        ),
        (None, Some(version)) => Erreur::nouvelle(
            "plus_recent_version",
            valeurs([("version", version.into())]),
        ),
        _ => Erreur::simple("plus_recent"),
    }
}

pub fn envoi_croise(auteur: Option<&str>) -> Erreur {
    avec_auteur("envoi_croise", auteur)
}

pub fn envoi_recouvrant(auteur: Option<&str>) -> Erreur {
    avec_auteur("envoi_recouvrant", auteur)
}

pub fn pas_encore_visible(nom: &str) -> Erreur {
    Erreur::nouvelle("pas_encore_visible", valeurs([("nom", nom.into())]))
}

pub fn envoi_en_suspens() -> Erreur {
    Erreur::simple("envoi_en_suspens")
}

pub fn suivi_en_retard(nom: &str, cause: &Erreur) -> Erreur {
    let erreur = Erreur::nouvelle("suivi_en_retard", valeurs([("nom", nom.into())]));
    Erreur {
        chemin: cause.chemin.clone(),
        ..erreur.avec_technique(cause.to_string())
    }
}

pub fn envoi_coupe(nom: &str) -> Erreur {
    let mut erreur = Erreur::nouvelle("envoi_coupe", valeurs([("nom", nom.into())]));
    erreur.valeurs.insert(ENVOI.into(), "inconnu".into());
    erreur
}

pub fn steam_occupe() -> Erreur {
    Erreur::simple("envoi_en_cours")
}

// ─── Discord ─────────────────────────────────────────────────────────────────────────────────────

pub fn discord_refus() -> Erreur {
    Erreur::simple("discord_refus")
}

pub fn discord_echec() -> Erreur {
    Erreur::simple("discord_echec")
}

pub fn discord_essai() -> Erreur {
    Erreur::simple("discord_essai")
}

// ─── Changement de nom ───────────────────────────────────────────────────────────────────────────

pub fn ancien_outil_ouvert(nom: &str, outil: &str) -> Erreur {
    avec_noms("ancien_outil_ouvert", nom, outil)
}

pub fn ancien_outil_envoie(nom: &str, outil: &str) -> Erreur {
    avec_noms("ancien_outil_envoie", nom, outil)
}

pub fn demenagement_rate(cause: Erreur, nom: &str, outil: &str) -> Erreur {
    if cause.code.starts_with("disque_plein") {
        return cause;
    }
    let mut erreur = avec_noms("demenagement_rate", nom, outil);
    erreur.technique = Some(match &cause.technique {
        Some(technique) => format!("{}: {technique}", cause.code),
        None => cause.code.clone(),
    });
    erreur.chemin = cause.chemin;
    erreur
}

#[cfg(test)]
mod tests {
    use super::*;
    use steam::{Cas, Pendant};

    #[test]
    fn toutes_les_erreurs_de_steam() {
        let cas = [
            Cas::Normal,
            Cas::Droits,
            Cas::Ancien,
            Cas::Bannie,
            Cas::PasAJour,
            Cas::Coupe,
            Cas::EnvoiEnCours,
        ];
        let pendant = [
            Pendant::Lecture,
            Pendant::Telechargement,
            Pendant::Envoi,
            Pendant::Creation,
            Pendant::Fiche,
        ];
        for code in Code::TOUS {
            for cas in cas {
                for pendant in pendant {
                    for (incertain, numero, chemin) in [
                        (false, None, None),
                        (true, Some(16), Some("/tmp/a.gma".to_owned())),
                    ] {
                        let e = de_steam(
                            &ErreurSteam {
                                cas,
                                pendant,
                                incertain,
                                numero,
                                chemin,
                                ..ErreurSteam::nouvelle(code)
                            },
                            "Lampes",
                        );
                        let connu = CODES.iter().find(|(nom, ..)| *nom == e.code);
                        let (_, noms, _) = connu.unwrap_or_else(|| panic!("{}", e.code));
                        assert!(noms.iter().all(|n| e.valeurs.contains_key(*n)), "{e:?}");
                        assert_eq!(e.technique.is_some(), numero.is_some());
                        let envoi = matches!(pendant, Pendant::Envoi | Pendant::Creation);
                        assert_eq!(reste(&e) == Reste::Inconnu, envoi && incertain, "{e:?}");
                        let dite = dire_le_reste(e.clone());
                        assert_eq!(
                            dite.valeurs.get(ENVOI) == Some(&"ancienne".into()),
                            reste(&e) == Reste::Ancienne
                        );
                        assert_eq!(
                            reste(&creation_ratee(e, true, incertain)) == Reste::Inconnu,
                            incertain
                        );
                    }
                }
            }
        }
        assert_eq!(reste(&envoi_coupe("X")), Reste::Inconnu);
        assert_eq!(reste(&envoi_en_suspens()), Reste::Inconnu);
        assert_eq!(reste(&envoi_croise(Some("Omar"))), Reste::Dit);
        let sans_nom = de_steam(&ErreurSteam::nouvelle(Code::SteamAcces), "");
        assert_eq!(sans_nom.valeurs["nom"], "Workshop".into());
    }
}
