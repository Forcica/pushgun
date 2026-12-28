use super::listes::{mes_fichiers_en_ligne, Montres, Voisinage};
use super::{Preuve, Retire};
use crate::doublons::noter_recherche;
use crate::erreurs::{self, de_steam};
use crate::fiche::{EnLigneConnu, Fiche, ATTENTE_DU_DOSSIER};
use crate::Moteur;
use coeur::doublons::{retirer, Retrait, Trouve};
use coeur::gma::Gma;
use coeur::parcours::Inventaire;
use coeur::types::{Choix, Contenu, Doublons, Garder, GenreDoublon};
use coeur::{regles, Erreur, Resultat, Suivi};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use steam::Atelier;

// ─── Commandes ───────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn retirer_doublons(&self, id: &str, chemins: &[String]) -> Resultat<Doublons> {
        self.retirer_si(id, chemins, None)?;
        self.doublons(id)
    }

    pub fn retirer_comme_montre(
        &self,
        id: &str,
        chemins: &[String],
        montres: &Montres,
    ) -> Resultat<usize> {
        self.retirer_si(id, chemins, Some(montres))
    }

    fn retirer_si(&self, id: &str, chemins: &[String], vus: Option<&Montres>) -> Resultat<usize> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        let etabli = fiche.travail.try_lock_for(ATTENTE_DU_DOSSIER);
        let (Some(mut etabli), false) = (etabli, self.occupe(id)) else {
            return Err(erreurs::content_occupe());
        };
        let recherche = fiche.recherche.lock().clone();
        let Some(collection) = recherche.collection.as_ref().map(|c| c.item.clone()) else {
            return Err(Erreur::simple("collection_introuvable"));
        };
        fiche.reprendre(self.pour_reprendre())?;
        let inventaire = fiche.inventorier(&mut etabli, &fiche.dossier(), Suivi::muet())?;
        let miens = inventaire.fichiers()?;
        let voisinage = self.voisinage(&fiche, &recherche);
        let trouves = voisinage.chercher(&miens);

        let voulus: HashSet<&str> = chemins.iter().map(|c| regles::cle(c)).collect();
        let cle = |t: &Trouve| regles::cle(&t.fichier.chemin).to_owned();
        let doublons: Vec<&Trouve> = trouves
            .iter()
            .filter(|t| voulus.contains(cle(t).as_str()))
            .collect();
        let connus: HashSet<String> = doublons.iter().map(|t| cle(t)).collect();
        if let Some(perdu) = chemins.iter().find(|c| !connus.contains(regles::cle(c))) {
            return Err(doublon_change(perdu));
        }
        let neufs = voisinage.retenir(doublons.iter().copied());
        {
            let de_l_ecran = fiche.doublons_montres.lock();
            let montres = vus.unwrap_or(&de_l_ecran);
            let tient = |c: &&String| match (montres.get(*c), neufs.get(*c)) {
                (Some(montre), Some(neuf)) => montre.tient(neuf),
                _ => false,
            };
            let siens = montres.keys().filter(|c| voulus.contains(regles::cle(c)));
            if let Some(change) = neufs.keys().chain(siens).find(|c| !tient(c)) {
                return Err(doublon_change(change));
            }
        }
        let retires = self.prouver(&voisinage, &inventaire, &doublons, &collection)?;
        let partent: Vec<&str> = doublons.iter().map(|t| t.fichier.chemin.as_str()).collect();
        noter_recherche(&fiche, |r| {
            r.retires.retain(|r| !partent.contains(&r.chemin.as_str()));
            r.retires.extend(retires);
        })?;
        let nom = fiche.nom();
        let version = fiche.etat.lock().base.as_ref().map(|b| b.version);
        let retrait = Retrait {
            id,
            nom: &nom,
            inventaire: &inventaire,
            chemins: &partent,
            version,
            sauvegardes: &self.sauvegardes,
        };
        let fait = retirer(&retrait, Suivi::muet());
        etabli.tour += 1;
        if let Err(e) = fait {
            self.actualiser(&fiche, &mut etabli, Suivi::muet());
            return Err(match e.est("dossier_change") {
                true => doublon_change(e.chemin.as_deref().unwrap_or_default()),
                false => e,
            });
        }
        let en_ligne = mes_fichiers_en_ligne(&fiche);
        let coches: Vec<&str> = partent
            .iter()
            .copied()
            .filter(|c| en_ligne.contains(*c))
            .collect();
        fiche.etat.lock().cochage.cocher(&coches, true);
        fiche.enregistrer_cochage()?;
        self.journal
            .note(format!("{} duplicate files removed", partent.len()));
        self.actualiser(&fiche, &mut etabli, Suivi::muet());
        Ok(partent.len())
    }

    pub fn remettre_doublons(self: &Arc<Self>, id: &str) -> Resultat<Doublons> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        let fiche = self.fiche(id)?;
        let etabli = fiche.travail.try_lock_for(ATTENTE_DU_DOSSIER);
        let (Some(mut etabli), false) = (etabli, self.occupe(id)) else {
            return Err(erreurs::content_occupe());
        };
        let voulus: Vec<Retire> = {
            let recherche = fiche.recherche.lock();
            let retires = recherche.retires.iter();
            let refuses = retires.filter(|r| recherche.refus.contains(&r.chemin));
            refuses.cloned().collect()
        };
        fiche.reprendre(self.pour_reprendre())?;
        let inventaire = fiche.inventorier(&mut etabli, &fiche.dossier(), Suivi::muet())?;
        let absent = |r: &&Retire| inventaire.trouver(&r.chemin).is_none();
        let mut restent: Vec<&Retire> = voulus.iter().filter(absent).collect();
        for sauvegarde in self.sauvegardes.liste(id)? {
            let gardes: HashMap<&str, Contenu> = sauvegarde
                .fichiers
                .iter()
                .map(|f| (f.chemin.as_str(), f.contenu))
                .collect();
            let (ici, ailleurs): (Vec<&Retire>, Vec<&Retire>) = restent
                .into_iter()
                .partition(|r| gardes.get(r.chemin.as_str()) == Some(&r.contenu));
            restent = ailleurs;
            if !ici.is_empty() {
                let chemins: Vec<String> = ici.iter().map(|r| r.chemin.clone()).collect();
                let muet = Suivi::muet();
                self.sauvegardes
                    .restaurer(&sauvegarde, &inventaire, Some(&chemins), muet)?;
                etabli.tour += 1;
            }
            if restent.is_empty() {
                break;
            }
        }
        let perdus: HashSet<&str> = restent.iter().map(|r| r.chemin.as_str()).collect();
        let tous = voulus.iter().map(|r| r.chemin.as_str());
        let remis: HashSet<&str> = tous.filter(|c| !perdus.contains(c)).collect();
        {
            let mut etat = fiche.etat.lock();
            remis.iter().for_each(|c| etat.cochage.oublier(c));
        }
        fiche.enregistrer_cochage()?;
        noter_recherche(&fiche, |r| {
            r.retires.retain(|r| !remis.contains(r.chemin.as_str()));
            r.refus.retain(|c| !remis.contains(c.as_str()));
            r.montres.retain(|c, _| !remis.contains(c.as_str()));
        })?;
        self.actualiser(&fiche, &mut etabli, Suivi::muet());
        drop(etabli);
        self.reprendre_en_ligne(&fiche, &perdus)?;
        self.doublons(id)
    }

    fn reprendre_en_ligne(self: &Arc<Self>, fiche: &Fiche, perdus: &HashSet<&str>) -> Resultat<()> {
        let Some(premier) = perdus.iter().min() else {
            return Ok(());
        };
        let en_ligne = mes_fichiers_en_ligne(fiche);
        if !perdus.iter().all(|c| en_ligne.contains(*c)) {
            let perdu = Erreur::inattendu("the backup of this file is gone");
            return Err(perdu.avec_chemin(*premier));
        }
        let choix = perdus.iter().map(|chemin| Choix {
            chemin: (*chemin).to_owned(),
            garder: Garder::Leur,
        });
        self.resoudre(&fiche.id, choix.collect())
    }

    // ─── Prouver ─────────────────────────────────────────────────────────────────────────────────

    fn prouver(
        &self,
        voisinage: &Voisinage,
        inventaire: &Inventaire,
        doublons: &[&Trouve],
        collection: &str,
    ) -> Resultat<Vec<Retire>> {
        let cites: BTreeSet<usize> = doublons
            .iter()
            .flat_map(|t| t.ailleurs.iter().map(|(rang, _)| *rang))
            .collect();
        let mut archives: HashMap<usize, Gma> = HashMap::new();
        let mut a_demander = Vec::new();
        for rang in cites {
            let gma = voisinage.voisins[rang].gma.as_ref();
            match gma.map(|g| Gma::ouvrir(&g.chemin)) {
                Some(Ok(gma)) => drop(archives.insert(rang, gma)),
                _ => a_demander.push(rang),
            }
        }
        let inchanges = self.pages_inchangees(voisinage, &a_demander)?;
        let mut retires = Vec::new();
        let mut porteurs: HashMap<&str, HashSet<usize>> = HashMap::new();
        for trouve in doublons {
            let mien = trouve.fichier;
            let change = || doublon_change(&mien.chemin);
            let (local, _) = inventaire.trouver(&mien.chemin).ok_or_else(change)?;
            let reel = inventaire.dossier.join(&local.reel);
            let mut preuves = Vec::new();
            let mut prouvent = HashSet::new();
            for (rang, autre) in &trouve.ailleurs {
                let tient = match archives.get(rang) {
                    None => inchanges.contains(rang),
                    Some(gma) if gma.trouver(&autre.chemin) != Some(*autre) => false,
                    Some(_) if trouve.genre == GenreDoublon::Different => true,
                    Some(gma) => gma.est_identique(&autre.chemin, &reel)?,
                };
                if tient {
                    let voisin = &voisinage.voisins[*rang];
                    prouvent.insert(*rang);
                    preuves.push(Preuve {
                        item: voisin.item.clone(),
                        titre: voisin.titre.clone(),
                        chemin: autre.chemin.clone(),
                        contenu: autre.contenu(),
                    });
                }
            }
            if !trouve.ailleurs.is_empty() {
                let communs = porteurs
                    .entry(regles::cle(&mien.chemin))
                    .and_modify(|tous| tous.retain(|rang| prouvent.contains(rang)))
                    .or_insert_with(|| prouvent.clone());
                let entier = trouve.genre == GenreDoublon::Different || !communs.is_empty();
                if preuves.is_empty() || !entier {
                    return Err(change());
                }
            }
            retires.push(Retire {
                chemin: mien.chemin.clone(),
                contenu: mien.contenu(),
                collection: collection.to_owned(),
                preuves,
            });
        }
        Ok(retires)
    }

    fn pages_inchangees(&self, voisinage: &Voisinage, rangs: &[usize]) -> Resultat<HashSet<usize>> {
        if rangs.is_empty() {
            return Ok(HashSet::new());
        }
        self.exiger_steam()?;
        let ids: Vec<steam::Id> = rangs
            .iter()
            .filter_map(|rang| voisinage.voisins[*rang].item.parse().ok())
            .collect();
        let pages = self.atelier.details(&ids).map_err(|e| de_steam(&e, ""))?;
        self.laisser_dormir();
        let pareille = |rang: &usize| {
            let voisin = &voisinage.voisins[*rang];
            let page = pages.iter().find(|d| d.id.to_string() == voisin.item);
            page.is_some_and(|d| d.trouve && EnLigneConnu::de(d).est_la_version(&voisin.page))
        };
        Ok(rangs.iter().copied().filter(pareille).collect())
    }
}

fn doublon_change(chemin: &str) -> Erreur {
    Erreur::simple("doublon_change").avec_chemin(chemin)
}
