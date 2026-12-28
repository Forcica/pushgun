use crate::lignes::premieres;
use crate::soucis::Souci;
use crate::vues;
use coeur::types::{Id, Phase, Sens, Tache};
use moteur::Moteur;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SUIVIS_GARDES: usize = 500;
const TRAVAUX_EN_MEME_TEMPS: usize = 8;
const FINIES_RAPPELEES: usize = 5;
const LIGNES_RAPPELEES: usize = 20;

// ─── Types ───────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum Etape {
    Attente,
    Refuse,
    Expire,
    Annule,
    EnCours,
    Taches(Vec<u64>),
    Fini(Value),
    Echec(Value),
}

impl Etape {
    pub fn mot(&self) -> &'static str {
        match self {
            Etape::Attente => "waiting_for_user",
            Etape::Refuse => "refused",
            Etape::Expire => "expired",
            Etape::Annule => "cancelled",
            Etape::EnCours | Etape::Taches(_) => "running",
            Etape::Fini(_) => "done",
            Etape::Echec(_) => "failed",
        }
    }

    fn active(&self) -> bool {
        matches!(self, Etape::Attente | Etape::EnCours | Etape::Taches(_))
    }
}

struct Suivi {
    connexion: u64,
    outil: &'static str,
    id: Option<Id>,
    resume: Value,
    pas_compares: Value,
    etape: Etape,
}

pub struct Suivis {
    depart: u64,
    connus: Mutex<BTreeMap<u64, Suivi>>,
}

// ─── Suivi ───────────────────────────────────────────────────────────────────────────────────────

pub fn nom(suivi: u64) -> String {
    format!("task-{suivi}")
}

pub fn lire_nom(nom: &str) -> Option<u64> {
    nom.strip_prefix("task-")?.parse().ok()
}

impl Suivis {
    pub fn depuis(heure: u64) -> Self {
        Suivis {
            depart: heure,
            connus: Mutex::default(),
        }
    }

    pub fn ajouter(
        &self,
        connexion: u64,
        outil: &'static str,
        id: Option<Id>,
        mut resume: Value,
        etape: Etape,
    ) -> u64 {
        abreger(&mut resume);
        let mut suivis = self.connus.lock();
        let cle = suivis.keys().next_back().map_or(self.depart, |c| *c) + 1;
        while suivis.len() >= SUIVIS_GARDES {
            let vieux = suivis.iter().find(|(_, s)| !s.etape.active());
            let Some(vieux) = vieux.map(|(cle, _)| *cle) else {
                break;
            };
            suivis.remove(&vieux);
        }
        suivis.insert(
            cle,
            Suivi {
                connexion,
                outil,
                id,
                resume,
                pas_compares: Value::Null,
                etape,
            },
        );
        cle
    }

    pub fn exiger_place(&self) -> Result<(), Souci> {
        let suivis = self.connus.lock();
        let en_cours = suivis.values();
        let en_cours = en_cours.filter(|s| matches!(s.etape, Etape::EnCours));
        if en_cours.count() < TRAVAUX_EN_MEME_TEMPS {
            return Ok(());
        }
        Err(Souci::nouveau(
            "too_many_requests",
            "Too many tasks have just been started.",
            "Call wait_for_tasks first.",
        ))
    }

    pub fn avancer(&self, cle: u64, etape: Etape) {
        if let Some(suivi) = self.connus.lock().get_mut(&cle) {
            suivi.etape = etape;
        }
    }

    pub fn reserver(&self, cle: u64, pas_compares: Value) {
        if let Some(suivi) = self.connus.lock().get_mut(&cle) {
            suivi.pas_compares = pas_compares;
        }
    }

    pub fn existe(&self, cle: u64) -> bool {
        self.connus.lock().contains_key(&cle)
    }

    pub fn attend_l_utilisateur(&self, cle: u64) -> bool {
        let suivis = self.connus.lock();
        let suivi = suivis.get(&cle);
        suivi.is_some_and(|s| matches!(s.etape, Etape::Attente))
    }

    fn celles_de(&self, connexion: u64) -> Vec<u64> {
        let suivis = self.connus.lock();
        let siennes = suivis.iter().filter(|(_, s)| s.connexion == connexion);
        siennes.map(|(cle, _)| *cle).collect()
    }

    pub fn en_cours(&self, connexion: u64, moteur: &Moteur) -> Vec<u64> {
        let active = |cle: &u64| self.vue(*cle, moteur).is_some_and(|(finie, _)| !finie);
        let siennes = self.celles_de(connexion).into_iter();
        siennes.filter(active).collect()
    }

    pub fn dernieres(&self, connexion: u64, moteur: &Moteur) -> Value {
        let siennes = self.celles_de(connexion).into_iter().rev();
        let vues = siennes.filter_map(|cle| self.vue(cle, moteur));
        let finies = vues.filter(|(finie, _)| *finie).take(FINIES_RAPPELEES);
        let court = |(_, vue): (bool, Value)| {
            let champs = ["task_id", "tool", "content_id", "status"];
            let dits = champs.iter().map(|c| ((*c).to_owned(), vue[c].clone()));
            Value::Object(dits.filter(|(_, v)| !v.is_null()).collect())
        };
        finies.map(court).collect()
    }

    pub fn vue(&self, cle: u64, moteur: &Moteur) -> Option<(bool, Value)> {
        let (outil, id, resume, pas_compares, etape) = {
            let suivis = self.connus.lock();
            let suivi = suivis.get(&cle)?;
            let (id, resume) = (suivi.id.clone(), suivi.resume.clone());
            let pas_compares = suivi.pas_compares.clone();
            (suivi.outil, id, resume, pas_compares, suivi.etape.clone())
        };
        let mut vue = json!({
            "task_id": nom(cle),
            "tool": outil,
            "status": etape.mot(),
        });
        if let Some(id) = &id {
            vue["content_id"] = json!(id);
        }
        if !resume.is_null() {
            vue["request"] = resume;
        }
        let mut finie = !etape.active();
        match etape {
            Etape::Attente => {
                vue["next"] = json!("Nothing has happened yet. Call wait_for_tasks.");
            }
            Etape::Refuse => {
                vue["next"] = json!("Nothing was done. Do not ask again unless the user wants it.");
            }
            Etape::Expire => {
                vue["next"] = json!("Nothing was done: the user did not answer in 5 minutes.");
            }
            Etape::Annule => vue["next"] = json!("Nothing was done."),
            Etape::EnCours => {}
            Etape::Fini(resultat) => vue["result"] = resultat,
            Etape::Echec(erreur) => vue["error"] = erreur,
            Etape::Taches(cles) => {
                let mut taches = moteur.lister_taches();
                taches.retain(|t| cles.contains(&t.cle));
                finie = taches.iter().all(est_finie);
                if outil == "check_contents" {
                    raconter_la_verification(&mut vue, &taches, finie, &pas_compares, moteur);
                } else {
                    raconter(&mut vue, &taches, finie, moteur);
                }
            }
        }
        if !pas_compares.is_null() {
            vue["not_compared"] = pas_compares;
        }
        Some((finie, vue))
    }
}

fn abreger(resume: &mut Value) {
    let Some(champs) = resume.as_object_mut() else {
        return;
    };
    let mut totaux = Vec::new();
    for (champ, valeur) in champs.iter_mut() {
        if let Some(liste) = valeur.as_array_mut().filter(|l| l.len() > LIGNES_RAPPELEES) {
            totaux.push((format!("{champ}_total"), json!(liste.len())));
            liste.truncate(LIGNES_RAPPELEES);
        }
    }
    champs.extend(totaux);
}

// ─── Récit ───────────────────────────────────────────────────────────────────────────────────────

pub fn est_finie(tache: &Tache) -> bool {
    matches!(
        tache.phase,
        Phase::Fini | Phase::Bloque | Phase::Echec | Phase::Annule
    )
}

fn n_a_rien_envoye(tache: &Tache) -> bool {
    tache.sens == Sens::Publier && tache.phase == Phase::Fini && tache.envoyes.is_none()
}

fn est_ratee(tache: &Tache) -> bool {
    est_finie(tache) && (tache.phase != Phase::Fini || n_a_rien_envoye(tache))
}

fn issue(taches: &[Tache]) -> &'static str {
    match taches.iter().filter(|t| est_ratee(t)).count() {
        0 => "done",
        n if n < taches.len() => "partly_failed",
        _ if taches.iter().all(|t| t.phase == Phase::Annule) => "cancelled",
        _ => "failed",
    }
}

fn raconter_la_verification(
    vue: &mut Value,
    taches: &[Tache],
    finie: bool,
    pas_compares: &Value,
    moteur: &Moteur,
) {
    if finie {
        vue["status"] = json!(match issue(taches) {
            "done" if taches.is_empty() => "nothing_compared",
            "done" if !pas_compares.is_null() => "partly_compared",
            issue => issue,
        });
    }
    let nombre = |quand: fn(&Tache) -> bool| taches.iter().filter(|t| quand(t)).count();
    let ratees = nombre(est_ratee);
    vue["compared"] = json!(nombre(est_finie) - ratees);
    vue["failed"] = json!(ratees);
    vue["still_to_compare"] = json!(nombre(|t| !est_finie(t)));
    let parlent = |t: &&Tache| est_ratee(t) || (!est_finie(t) && t.phase != Phase::Attente);
    let details = taches.iter().filter(parlent).map(|t| une(t, moteur));
    let details = premieres(details, 3000);
    if !details.is_empty() {
        vue["steps"] = json!(details);
    }
}

fn raconter(vue: &mut Value, taches: &[Tache], finie: bool, moteur: &Moteur) {
    if finie {
        vue["status"] = json!(issue(taches));
    }
    if let [tache] = taches {
        if let (Value::Object(vue), Value::Object(faits)) = (vue, une(tache, moteur)) {
            vue.extend(faits.into_iter().filter(|(cle, _)| cle != "status"));
        }
    } else {
        vue["steps"] = taches.iter().map(|t| une(t, moteur)).collect();
    }
}

pub fn une(tache: &Tache, moteur: &Moteur) -> Value {
    let mut vue = json!({
        "content_id": tache.id,
        "direction": vues::sens(tache.sens),
        "status": match tache.phase {
            Phase::Fini if n_a_rien_envoye(tache) => "failed",
            Phase::Fini => "done",
            Phase::Bloque | Phase::Echec => "failed",
            Phase::Annule => "cancelled",
            _ => "running",
        },
    });
    if !est_finie(tache) {
        vue["progress"] = json!({
            "phase": vues::phase(tache.phase),
            "done_bytes": tache.fait,
            "total_bytes": tache.total,
        });
    }
    if tache.phase == Phase::Fini {
        vue["version"] = json!(tache.version);
        if tache.sens == Sens::Publier {
            vue["sent_bytes"] = json!(tache.envoyes);
            vue["page_url"] = json!(moteur.adresses(&tache.id).ok().map(|a| a.page_web));
        }
    }
    if n_a_rien_envoye(tache) {
        vue["error"] = Souci::nouveau(
            "earlier_upload_found",
            "An earlier upload had in fact reached Steam. This one sent nothing.",
            "Call check_contents, then list_changes. Publish again only if changes remain.",
        )
        .vue();
    } else if let Some(erreur) = &tache.erreur {
        let place = if tache.phase == Phase::Fini {
            "warning"
        } else {
            "error"
        };
        vue[place] = Souci::from(erreur.clone()).vue();
    }
    vue
}
