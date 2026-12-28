use crate::erreurs::{reste, Reste};
use coeur::langue::valeurs;
use coeur::types::{Phase, Sens, Tache};
use coeur::Langue;

const PHRASES_MAX: usize = 3;

pub fn fin_de_lot(
    langue: Langue,
    finies: &[Tache],
    nom: impl Fn(&str) -> String,
    choix: impl Fn(&str) -> Option<u32>,
) -> Option<String> {
    let dans = |phase: Phase| finies.iter().filter(move |t| t.phase == phase);
    let mut phrases = Vec::new();
    for (sens, cle) in [
        (Sens::Publier, "notification.publies"),
        (Sens::Recuperer, "notification.telecharges"),
    ] {
        let n = dans(Phase::Fini).filter(|t| t.sens == sens).count();
        if n > 0 {
            phrases.push(langue.phrase(cle, &valeurs([("n", n.into())])));
        }
    }
    for tache in dans(Phase::Bloque) {
        let conflits = choix(&tache.id).unwrap_or(0);
        phrases.push(if tache.sens == Sens::Recuperer && conflits > 0 {
            let valeurs = valeurs([("nom", nom(&tache.id).into()), ("n", conflits.into())]);
            langue.phrase("notification.choix", &valeurs)
        } else {
            langue.phrase(
                "notification.plus_recent",
                &valeurs([("nom", nom(&tache.id).into())]),
            )
        });
    }
    for tache in dans(Phase::Echec) {
        let cle = match (tache.sens, tache.erreur.as_ref().map(reste)) {
            (Sens::Publier, Some(Reste::Ancienne)) => "notification.mise_a_jour_ratee",
            (Sens::Publier, Some(Reste::Rien)) => "notification.creation_ratee",
            (Sens::Publier, Some(Reste::Inconnu)) => "notification.envoi_incertain",
            (Sens::Publier, _) => "notification.echec",
            _ => "notification.pas_telecharge",
        };
        let cause = match &tache.erreur {
            Some(erreur) => erreur.titre(langue),
            None => langue.simple("erreur.inattendu.titre"),
        };
        let valeurs = valeurs([
            ("nom", nom(&tache.id).into()),
            ("cause", cause.trim_end_matches('.').into()),
        ]);
        phrases.push(langue.phrase(cle, &valeurs));
    }
    let reste = phrases.len().saturating_sub(PHRASES_MAX);
    if reste > 0 {
        phrases.truncate(PHRASES_MAX);
        phrases.push(langue.phrase("notification.autres", &valeurs([("n", reste.into())])));
    }
    (!phrases.is_empty()).then(|| phrases.join("\n"))
}
