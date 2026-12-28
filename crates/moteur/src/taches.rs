use super::Moteur;
use crate::erreurs::Arret;
use crate::file::{Annonce, Cle, Frein, Lot, Voie};
use crate::{erreurs, textes};
use coeur::types::{Phase, Sens, Tache};
use coeur::Erreur;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use steam::Atelier;

struct Fin(Arc<Moteur>);

impl Fin {
    fn nouvelle(moteur: &Arc<Moteur>) -> Self {
        moteur.annonces.fetch_add(1, Ordering::SeqCst);
        Self(moteur.clone())
    }
}

impl Drop for Fin {
    fn drop(&mut self) {
        if self.0.annonces.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.file.apres();
            self.0.laisser_dormir();
        }
    }
}

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn lister_taches(&self) -> Vec<Tache> {
        self.file.liste()
    }

    pub fn travaille(&self) -> bool {
        self.file.travaille() || self.annonces.load(Ordering::SeqCst) > 0
    }

    pub fn annuler_tache(self: &Arc<Self>, cle: Cle) {
        if self.file.annuler(cle) {
            self.oublier_tache(cle);
            self.finir(cle, Phase::Annule, None, None);
        }
    }

    // ─── Faire ───────────────────────────────────────────────────────────────────────────────────

    pub(super) fn servir(
        self: &Arc<Self>,
        voie: Voie,
        travail: fn(&Arc<Self>, Cle, &Frein) -> Result<(), Arret>,
    ) {
        self.attendre_depart();
        while let Some((cle, frein)) = self.file.prendre(voie) {
            let arret = match self
                .attendre_steam(&frein)
                .and_then(|()| travail(self, cle, &frein))
            {
                Ok(()) => continue,
                Err(arret) => arret,
            };
            let (phase, erreur) = match arret {
                Arret::SteamAbsent => {
                    self.journal
                        .note(format!("task {cle}: paused, Steam is missing"));
                    self.file.mettre_en_pause(voie, cle);
                    continue;
                }
                Arret::Annule => (Phase::Annule, None),
                Arret::Bloque(erreur) => (Phase::Bloque, Some(erreur)),
                Arret::Echec(erreur) => (Phase::Echec, Some(erreur)),
            };
            self.oublier_tache(cle);
            self.finir(cle, phase, erreur, None);
        }
    }

    fn attendre_steam(&self, frein: &Frein) -> Result<(), Arret> {
        loop {
            frein.verifier()?;
            if self.atelier.etat().connecte {
                return Ok(());
            }
            if self.file.est_fermee() {
                return Err(Arret::Annule);
            }
            self.file.patienter(Duration::from_millis(500));
        }
    }

    pub(super) fn en_arriere_plan(
        self: &Arc<Self>,
        travail: impl FnOnce(&Arc<Self>) + Send + 'static,
    ) {
        let fin = Fin::nouvelle(self);
        self.lancer("annonce", move |m| {
            let _fin = fin;
            travail(m);
        });
    }

    pub(super) fn laisser_dormir(&self) {
        if self.file.est_calme() {
            self.atelier.dormir();
        }
    }

    // ─── Finir ───────────────────────────────────────────────────────────────────────────────────

    pub(super) fn finir(
        self: &Arc<Self>,
        cle: Cle,
        phase: Phase,
        erreur: Option<Erreur>,
        annonce: Option<Annonce>,
    ) {
        let _fin = Fin::nouvelle(self);
        self.oublier_accord(cle);
        let publier = self.file.vue(cle).is_some_and(|t| t.sens == Sens::Publier);
        let erreur = match (phase, erreur) {
            (Phase::Echec, Some(e)) if publier => Some(erreurs::dire_le_reste(e)),
            (_, erreur) => erreur,
        };
        self.noter_fin(cle, phase, erreur.as_ref());
        if let (Some(une), true) = (&annonce, self.file.derniere_du_lot(cle)) {
            let mut annonces = self.file.annonces_du_lot(cle);
            annonces.push(une.clone());
            if let Some(url) = self.annonce_a_faire(&mut annonces) {
                self.file.changer(cle, |t| t.phase = Phase::Discord);
                self.en_arriere_plan(move |m| {
                    let refus = m.annoncer(&url, &annonces).err();
                    if refus.is_some() {
                        m.annonces_ratees.lock().insert(cle, annonces);
                    }
                    if let Some(lot) = m.file.clore(cle, phase, erreur.or(refus), annonce) {
                        m.raconter(&lot);
                    }
                });
                return;
            }
        }
        if let Some(mut lot) = self.file.clore(cle, phase, erreur, annonce) {
            self.raconter(&lot);
            let publiee = lot
                .finies
                .iter()
                .rfind(|t| t.phase == Phase::Fini && t.cle != cle)
                .map(|t| t.cle);
            if let (Some(publiee), Some(url)) = (publiee, self.annonce_a_faire(&mut lot.annonces)) {
                self.en_arriere_plan(move |m| {
                    if let Err(e) = m.annoncer(&url, &lot.annonces) {
                        m.annonces_ratees.lock().insert(publiee, lot.annonces);
                        m.file.avertir(publiee, e);
                    }
                });
            }
        }
    }

    fn noter_fin(&self, cle: Cle, phase: Phase, erreur: Option<&Erreur>) {
        let Some(tache) = self.file.vue(cle) else {
            return;
        };
        let debut = format!("task {cle}, {:?} {}: {phase:?}", tache.sens, tache.id);
        match erreur {
            Some(e) => self.journal.erreur(format!("{debut}. {e}")),
            None => self.journal.note(debut),
        }
    }

    fn raconter(&self, lot: &Lot) {
        let nom = |id: &str| match self.fiche(id) {
            Ok(fiche) => fiche.nom(),
            Err(_) => {
                let ratees = self.creations_ratees.lock();
                ratees
                    .get(id)
                    .map_or_else(|| id.to_owned(), |c| c.titre.clone())
            }
        };
        let choix = |id: &str| self.fiche(id).ok().and_then(|f| f.content().conflits);
        if let Some(texte) = textes::fin_de_lot(self.langue(), &lot.finies, nom, choix) {
            self.sortie.lot_fini(&texte);
        }
    }
}
