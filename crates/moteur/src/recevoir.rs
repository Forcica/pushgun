use crate::accord::{retenir, verifier_choix, Montre, Sujet};
use crate::distants::dossier_libre;
use crate::erreurs::{self, arret_de_steam, Arret};
use crate::fiche::{Comparee, EnLigneConnu, Etabli, Fiche, GmaConnu, Lu};
use crate::file::{Cle, Frein, Voie};
use crate::lectures::Lectures;
use crate::liens::{contient, contient_des_contents};
use crate::verifier::noter_liste;
use crate::Moteur;
use coeur::addons::est_un_addon;
use coeur::comparer::{Comparaison, Reponse};
use coeur::gma::Gma;
use coeur::parcours::Inventaire;
use coeur::recuperer::{recuperer, Recuperation};
use coeur::types::{Choix, Content, Etat, Garder, Id, Phase, Sens};
use coeur::version::empreinte;
use coeur::{Erreur, Resultat, Suivi};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use steam::telecharger_avec_reprises;

const ESSAIS: u32 = 3;
const POURSUITES: u32 = 3;

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn recuperer(self: &Arc<Self>, ids: Vec<Id>) -> Resultat<()> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let mut demandes = Vec::new();
        let mut en_travaux = false;
        for id in ids {
            let fiche = self.fiche(&id)?;
            if self.occupe(&id) {
                en_travaux |= self.file.occupe(&id, Sens::Publier);
            } else if let Some(neuf) = self.dossier_a_part(&fiche) {
                self.preparer_dossier(&id, &neuf.display().to_string())?;
            } else {
                let version = fiche.etat.lock().numero_en_ligne();
                demandes.push((id, Sens::Recuperer, version));
            }
        }
        if !demandes.is_empty() {
            self.file.ajouter(demandes, Some(Voie::Recuperation), true);
        } else if en_travaux {
            return Err(erreurs::content_occupe());
        }
        Ok(())
    }

    fn dossier_a_part(&self, fiche: &Fiche) -> Option<PathBuf> {
        let commun = fiche.dossier();
        let partage = contient_des_contents(&commun)
            || !est_un_addon(&commun)
                && self
                    .toutes()
                    .iter()
                    .any(|f| f.id != fiche.id && contient(&commun, &f.dossier()));
        let titre = fiche.content().titre_workshop;
        partage
            .then(|| dossier_libre(&commun, &titre, &fiche.id))
            .flatten()
    }

    pub fn comparer(&self, ids: Vec<Id>) -> Resultat<()> {
        self.attendre_depart();
        self.exiger_steam()?;
        let mut fiches = Vec::new();
        for id in ids {
            let fiche = self.fiche(&id)?;
            if self.file.redemander(&id, Sens::Comparer) {
                self.file.devancer(Voie::Comparaison, &id);
            } else {
                fiches.push(fiche);
            }
        }
        if let Err(e) = self.demander_a_steam(&fiches) {
            self.journal.erreur(format!("comparison: {e}"));
        }
        let mut ordre: Vec<(u64, Id, Option<u32>)> = fiches
            .iter()
            .map(|f| {
                let etat = f.etat.lock();
                let taille = etat.garde.en_ligne.as_ref().map_or(0, |l| l.taille);
                let reste = if etat.gma().is_some() { 0 } else { taille };
                (reste, f.id.clone(), etat.numero_en_ligne())
            })
            .collect();
        ordre.sort();
        let total: u64 = ordre.iter().map(|(reste, ..)| reste).sum();
        if let Some(dossier) = self.dossier_du_workshop().filter(|_| total > 0) {
            coeur::exiger_place(&dossier, total)?;
        }
        let seul = ordre.len() == 1;
        let demandes: Vec<_> = ordre
            .into_iter()
            .map(|(_, id, version)| (id, Sens::Comparer, version))
            .collect();
        let premier = demandes.first().map(|(id, ..)| id.clone());
        if demandes.is_empty() {
            return Ok(());
        }
        self.file.ajouter(demandes, Some(Voie::Comparaison), false);
        if let Some(id) = premier.filter(|_| seul) {
            self.file.devancer(Voie::Comparaison, &id);
        }
        Ok(())
    }

    fn dossier_du_workshop(&self) -> Option<PathBuf> {
        self.toutes().iter().find_map(|f| {
            let etat = f.etat.lock();
            let dossier = etat.garde.gma.as_ref()?.chemin.parent()?;
            dossier.is_dir().then(|| dossier.to_path_buf())
        })
    }

    pub fn resoudre(self: &Arc<Self>, id: &str, choix: Vec<Choix>) -> Resultat<()> {
        self.resoudre_si(id, choix, None)
    }

    pub(crate) fn resoudre_si(
        self: &Arc<Self>,
        id: &str,
        choix: Vec<Choix>,
        montre: Option<&Montre>,
    ) -> Resultat<()> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        let Some(mut etabli) = fiche.travail.try_lock_for(Duration::from_secs(20)) else {
            return Err(erreurs::content_occupe());
        };
        let content = self.actualiser(&fiche, &mut etabli, Suivi::muet());
        if let Some(erreur) = content.erreur {
            return Err(erreur);
        }
        let sans_base = content.etat == Etat::ATrancher;
        let Some((_, comparaison)) = fiche.derniere_comparaison() else {
            return Err(Erreur::jamais_compare());
        };
        let Some(en_ligne) = comparaison.en_ligne.clone() else {
            return Err(choix_depasses(&fiche));
        };
        let gestes = comparaison.effets(Reponse::Choix(&choix))?;
        verifier_choix(montre, &comparaison, &choix)?;
        if gestes.is_empty() {
            fiche
                .prendre_base(&en_ligne)
                .map_err(|e| a_choisir_de_nouveau(e, &fiche))?;
            laisser_en_ligne(&fiche, &comparaison, &choix, sans_base)?;
            etabli.tour += 1;
            self.actualiser(&fiche, &mut etabli, Suivi::muet());
            return Ok(());
        }
        let a_jour = fiche.etat.lock().base_a_jour();
        let cle = if a_jour {
            None
        } else {
            let demande = (fiche.id.clone(), Sens::Recuperer, content.version_en_ligne);
            self.file.ajouter(vec![demande], None, false).pop()
        };
        let resultat = self.appliquer_choix(cle, &fiche, &mut etabli, &choix, sans_base, montre);
        drop(etabli);
        let (phase, erreur) = match resultat {
            Ok(()) => (Phase::Fini, None),
            Err(Arret::Bloque(e)) => (Phase::Bloque, Some(e)),
            Err(Arret::Annule) => (Phase::Annule, Some(Erreur::annule())),
            Err(Arret::SteamAbsent) => {
                let ferme = steam::ErreurSteam::nouvelle(steam::Code::SteamFerme);
                (Phase::Echec, Some(erreurs::de_steam(&ferme, &content.nom)))
            }
            Err(Arret::Echec(e)) => (Phase::Echec, Some(e)),
        };
        if let Some(cle) = cle {
            self.finir(cle, phase, erreur.clone(), None);
        }
        erreur.map_or(Ok(()), Err)
    }

    fn appliquer_choix(
        &self,
        cle: Option<Cle>,
        fiche: &Fiche,
        etabli: &mut Etabli,
        choix: &[Choix],
        sans_base: bool,
        montre: Option<&Montre>,
    ) -> Result<(), Arret> {
        let frein = Frein::default();
        let numero = cle.unwrap_or(0);
        let avant = {
            let etat = fiche.etat.lock();
            etat.liste_en_ligne().map(|l| l.k.clone())
        };
        let gma = self.assurer_gma(numero, &frein, fiche)?;
        if avant.as_deref() != Some(empreinte(gma.fichiers()).as_str()) {
            self.actualiser(fiche, etabli, Suivi::muet());
            return Err(Arret::Echec(choix_depasses(fiche)));
        }
        let mut essai = 1;
        loop {
            let (inventaire, comparaison) = self.relire(numero, &frein, fiche, etabli)?.1?;
            let reponse = Reponse::Choix(choix);
            verifier_choix(montre, &comparaison, choix)?;
            let ecrit = self.ecrire_dossier(
                numero,
                &frein,
                fiche,
                etabli,
                (&inventaire, &comparaison),
                reponse,
                &gma,
            );
            match ecrit {
                Err(Arret::Echec(e)) if e.est_passagere() && essai < ESSAIS => {
                    essai += 1;
                    std::thread::sleep(self.pause);
                    douter_des_empreintes(&e, essai, fiche, etabli);
                }
                Err(Arret::Bloque(e)) => {
                    self.actualiser(fiche, etabli, Suivi::muet());
                    return Err(Arret::Echec(a_choisir_de_nouveau(e, fiche)));
                }
                Err(arret) => return Err(arret),
                Ok(()) => {
                    laisser_en_ligne(fiche, &comparaison, choix, sans_base)?;
                    self.actualiser(fiche, etabli, Suivi::muet());
                    return Ok(());
                }
            }
        }
    }
}

fn choix_depasses(fiche: &Fiche) -> Erreur {
    let etat = fiche.etat.lock();
    erreurs::choix_depasses(etat.auteur_en_ligne().as_deref(), etat.numero_en_ligne())
}

fn a_choisir_de_nouveau(erreur: Erreur, fiche: &Fiche) -> Erreur {
    if erreur.code.starts_with("plus_recent") {
        choix_depasses(fiche)
    } else {
        erreur
    }
}

fn laisser_en_ligne(
    fiche: &Fiche,
    comparaison: &Comparaison,
    choix: &[Choix],
    sans_base: bool,
) -> Resultat<()> {
    if !sans_base {
        return Ok(());
    }
    let gardes: Vec<&str> = choix
        .iter()
        .filter(|c| c.garder == Garder::Mien)
        .map(|c| coeur::regles::cle(&c.chemin))
        .collect();
    let laisses: Vec<&str> = comparaison
        .ecarts
        .iter()
        .filter(|e| e.dossier.is_none() && e.en_ligne.is_some())
        .map(|e| e.chemin.as_str())
        .filter(|chemin| gardes.contains(&coeur::regles::cle(chemin)))
        .collect();
    if laisses.is_empty() {
        return Ok(());
    }
    fiche.etat.lock().cochage.cocher(&laisses, false);
    fiche.enregistrer_cochage()
}

// ─── Faire ───────────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub(crate) fn recuperer_une(self: &Arc<Self>, cle: Cle, frein: &Frein) -> Result<(), Arret> {
        let fiche = self.id_de(cle).and_then(|id| self.fiche(&id))?;
        self.file.phase(cle, Phase::Verification);
        self.relire_page(cle, frein, &fiche)?;
        let version = fiche.etat.lock().numero_en_ligne();
        self.file.changer(cle, |t| t.version = version);
        let mut etabli = fiche.travail.lock();
        let gma = self.assurer_gma(cle, frein, &fiche)?;
        let mut essai = 1;
        loop {
            self.file.changer(cle, |t| {
                t.phase = Phase::Controle;
                t.fait = 0;
                t.total = 0;
                t.version = fiche.etat.lock().numero_en_ligne();
            });
            let (content, comparee) = self.relire(cle, frein, &fiche, &mut etabli)?;
            let (inventaire, comparaison) = match comparee {
                Err(e) if e.est_passagere() && essai < ESSAIS => {
                    essai += 1;
                    std::thread::sleep(self.pause);
                    continue;
                }
                comparee => comparee?,
            };
            match content.etat {
                Etat::Conflit | Etat::ATrancher => {
                    let nombre = content.conflits.unwrap_or(1) as usize;
                    return Err(Arret::Bloque(Erreur::conflit(nombre)));
                }
                Etat::AJour | Etat::APublier => break,
                _ => {}
            }
            self.exiger_accord(&Sujet::Tache(cle), || {
                Ok(retenir(&comparaison.effets(Reponse::Choix(&[]))?))
            })?;
            let ecrit = self.ecrire_dossier(
                cle,
                frein,
                &fiche,
                &mut etabli,
                (&inventaire, &comparaison),
                Reponse::Choix(&[]),
                &gma,
            );
            match ecrit {
                Err(Arret::Echec(e)) if e.est_passagere() && essai < ESSAIS => {
                    essai += 1;
                    std::thread::sleep(self.pause);
                    douter_des_empreintes(&e, essai, &fiche, &mut etabli);
                }
                Err(arret) => {
                    self.actualiser(&fiche, &mut etabli, Suivi::muet());
                    return Err(arret);
                }
                Ok(()) => {
                    self.actualiser(&fiche, &mut etabli, Suivi::muet());
                    break;
                }
            }
        }
        drop(etabli);
        self.finir(cle, Phase::Fini, None, None);
        Ok(())
    }

    pub(crate) fn comparer_une(self: &Arc<Self>, cle: Cle, frein: &Frein) -> Result<(), Arret> {
        let fiche = self.id_de(cle).and_then(|id| self.fiche(&id))?;
        loop {
            self.file.commencer(cle);
            let fin = self.comparer_une_fois(cle, frein, &fiche);
            if matches!(fin, Err(Arret::SteamAbsent)) {
                return fin;
            }
            if !self.file.recommencer(cle) {
                fin?;
                break;
            }
        }
        let version = fiche.etat.lock().numero_en_ligne();
        self.file.changer(cle, |t| t.version = version);
        self.finir(cle, Phase::Fini, None, None);
        Ok(())
    }

    fn comparer_une_fois(&self, cle: Cle, frein: &Frein, fiche: &Fiche) -> Result<(), Arret> {
        self.file.phase(cle, Phase::Verification);
        self.relire_page(cle, frein, fiche)?;
        let mut etabli = fiche.travail.lock();
        self.assurer_gma(cle, frein, fiche)?;
        self.file.phase(cle, Phase::Application);
        let mut essai = 1;
        loop {
            match self.relire(cle, frein, fiche, &mut etabli)?.1 {
                Err(e) if e.est_passagere() && essai < ESSAIS => {
                    essai += 1;
                    std::thread::sleep(self.pause);
                }
                Err(e) => return Err(e.into()),
                Ok(_) => return Ok(()),
            }
        }
    }

    fn id_de(&self, cle: Cle) -> Resultat<Id> {
        self.file
            .vue(cle)
            .map(|t| t.id)
            .ok_or_else(erreurs::inconnu)
    }

    #[allow(clippy::type_complexity)]
    fn relire(
        &self,
        cle: Cle,
        frein: &Frein,
        fiche: &Fiche,
        etabli: &mut Etabli,
    ) -> Result<(Content, Resultat<(Arc<Inventaire>, Arc<Comparee>)>), Arret> {
        let neuves = Lectures::default();
        let compare = self.file.vue(cle).is_some_and(|t| t.sens == Sens::Comparer);
        let lectures = if compare { &self.lectures } else { &neuves };
        let lu = self.file.suivre(cle, frein, |suivi| {
            fiche.lire(etabli, self.pour_reprendre(), lectures, suivi)
        });
        frein.verifier()?;
        let complet = matches!(lu, Ok(Lu::Complet(_)));
        let content = fiche.evaluer(lu, &self.contexte(&fiche.id));
        self.montrer(fiche);
        let comparee = match &content.erreur {
            Some(erreur) => Err(erreur.clone()),
            None if complet => fiche
                .derniere_comparaison()
                .ok_or_else(Erreur::jamais_compare),
            None => Err(Erreur::jamais_compare()),
        };
        Ok((content, comparee))
    }
}

fn douter_des_empreintes(e: &Erreur, essai: u32, fiche: &Fiche, etabli: &mut Etabli) {
    if e.est("dossier_change") && essai == ESSAIS {
        fiche.oublier_empreintes(etabli);
    }
}

impl Moteur {
    #[allow(clippy::too_many_arguments)]
    fn ecrire_dossier(
        &self,
        cle: Cle,
        frein: &Frein,
        fiche: &Fiche,
        etabli: &mut Etabli,
        (inventaire, comparaison): (&Inventaire, &Comparee),
        reponse: Reponse,
        gma: &Gma,
    ) -> Result<(), Arret> {
        let _geste = self.exiger_ecriture()?;
        frein.verifier()?;
        let en_ligne = comparaison.en_ligne.as_ref();
        let en_ligne = en_ligne.ok_or_else(Erreur::jamais_compare)?;
        let version = en_ligne.numero;
        let version_avant = {
            let etat = fiche.etat.lock();
            let meme_liste = en_ligne.liste.k == empreinte(gma.fichiers());
            if !meme_liste || !etat.est_toujours_en_ligne(en_ligne) {
                return Err(Arret::Bloque(etat.plus_recent()));
            }
            etat.base.as_ref().map(|b| b.version)
        };
        self.file.changer(cle, |t| {
            t.phase = Phase::Application;
            t.annulable = false;
            t.fait = 0;
            t.total = 0;
        });
        let nom = fiche.nom();
        let bilan = self.file.suivre(cle, frein, |suivi| {
            recuperer(
                Recuperation {
                    id: &fiche.id,
                    nom: &nom,
                    inventaire,
                    comparaison,
                    reponse,
                    gma,
                    version,
                    maj_le: en_ligne.liste.maj_le,
                    marque: en_ligne.marque.clone(),
                    version_avant,
                    sauvegardes: &self.sauvegardes,
                    fichier_base: &fiche.fichier_base(),
                },
                suivi,
            )
        });
        etabli.tour += 1;
        let bilan = bilan?;
        self.journal.note(format!(
            "{nom}: {} added, {} modified, {} removed, version {version}",
            bilan.ajoutes, bilan.modifies, bilan.supprimes
        ));
        let mut etat = fiche.etat.lock();
        etat.base = Some(Arc::new(bilan.base));
        if etat.base_a_jour() {
            etat.vue = None;
        }
        Ok(())
    }

    pub(crate) fn assurer_gma(&self, cle: Cle, frein: &Frein, fiche: &Fiche) -> Result<Gma, Arret> {
        let nom = fiche.nom();
        for _ in 0..POURSUITES {
            let connu = fiche.etat.lock().gma().cloned();
            if let Some(connu) = connu {
                let ouvert = Gma::ouvrir(&connu.chemin);
                if let Some(gma) = ouvert.ok().filter(|_| connu.est_intact()) {
                    noter_liste(fiche, &gma, &connu);
                    return Ok(gma);
                }
                fiche.etat.lock().garde.gma = None;
            }
            self.file.phase(cle, Phase::Telechargement);
            let recu = telecharger_avec_reprises(
                &self.atelier,
                fiche.item,
                &self.politique,
                &frein.steam,
                &mut |etape| self.suivre_lecture(cle, &etape),
            )
            .map_err(|e| arret_de_steam(&e, &nom))?;
            let gma = Gma::ouvrir(&recu.gma)?;
            let page = EnLigneConnu::de(&recu.en_ligne);
            let connu = GmaConnu::nouveau(recu.gma, recu.maj_le, page.marque());
            {
                let mut etat = fiche.etat.lock();
                etat.garde.en_ligne = Some(page);
                etat.garde.gma = connu.clone();
            }
            if let Some(connu) = connu.filter(|c| c.maj_le == recu.en_ligne.maj_le) {
                noter_liste(fiche, &gma, &connu);
                return Ok(gma);
            }
            self.relire_page(cle, frein, fiche)?;
        }
        Err(Erreur::simple("versions_sans_arret").into())
    }
}
