use crate::fiche::{Comparee, Fiche, ATTENTE_DU_DOSSIER};
use crate::file::{Cle, Voie};
use crate::{erreurs, noms, Moteur};
use coeur::comparer::{Comparaison, Options as Comparer, Reponse};
use coeur::envoi::{composer, Selection};
use coeur::etat::Cochage;
use coeur::parcours::{inventorier, Cache, Inventaire};
use coeur::types::{Changement, Choix, Creation, DemandeEnvoi, Id, Sens};
use coeur::{Erreur, Resultat, Suivi};
use std::collections::hash_map::Entry;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Sujet {
    Tache(Cle),
    Creation(PathBuf),
}

pub(crate) type Montre = BTreeSet<(String, String)>;

const RECOCHE: &str = "recoche";

#[derive(Debug, Clone)]
pub struct EnvoiPrevu {
    pub partent: Vec<Changement>,
    pub recoches: Vec<String>,
    pub version: Option<u32>,
    pub en_ligne: usize,
}

#[derive(Debug, Clone)]
pub struct TelechargementPrevu {
    pub arrivent: Vec<Changement>,
    pub perdus: Vec<String>,
    pub dans_le_dossier: usize,
}

// ─── Montrer ─────────────────────────────────────────────────────────────────────────────────────

impl Moteur {
    pub fn en_lecture(&self) -> bool {
        self.lecture
    }

    pub fn connait(&self, id: &str, chemin: &str) -> Resultat<(bool, bool)> {
        let fiche = self.fiche(id)?;
        let (inventaire, _) = self.comparaison(&fiche)?;
        let etat = fiche.etat.lock();
        let liste = etat.liste_en_ligne().or(etat.base.as_ref());
        let en_ligne = liste.is_some_and(|l| l.fichiers.iter().any(|f| f.chemin == chemin));
        Ok((inventaire.trouver(chemin).is_some(), en_ligne))
    }

    pub fn vrai_chemin(
        &self,
        id: &str,
        choisir: impl FnOnce(&mut dyn Iterator<Item = &str>) -> Option<String>,
    ) -> Resultat<Option<String>> {
        let fiche = self.fiche(id)?;
        let (inventaire, _) = self.comparaison(&fiche)?;
        let etat = fiche.etat.lock();
        let liste = etat.liste_en_ligne().or(etat.base.as_ref());
        let en_ligne = liste.into_iter().flat_map(|l| &l.fichiers);
        let en_ligne = en_ligne.map(|f| f.chemin.as_str());
        let ici = inventaire.suivis.iter().map(|(f, _)| f.chemin.as_str());
        Ok(choisir(&mut ici.chain(en_ligne)))
    }

    fn relire_pour_montrer(&self, fiche: &Fiche) -> Resultat<(Arc<Inventaire>, Arc<Comparee>)> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        if self.occupe(&fiche.id) {
            return Err(erreurs::content_occupe());
        }
        let etabli = fiche.travail.try_lock_for(ATTENTE_DU_DOSSIER);
        self.comparer_maintenant(fiche, etabli.ok_or_else(erreurs::content_occupe)?)
    }

    pub fn envoi_prevu(&self, id: &str) -> Resultat<EnvoiPrevu> {
        let fiche = self.fiche(id)?;
        let (inventaire, _) = self.relire_pour_montrer(&fiche)?;
        let (base, cochage, version) = {
            let etat = fiche.etat.lock();
            if etat.suspens.as_ref().is_some_and(|s| s.recu) {
                return Err(erreurs::envoi_en_suspens());
            }
            let base = etat.base.clone().ok_or_else(Erreur::jamais_compare)?;
            let version = etat.numero_en_ligne();
            if !etat.base_a_jour() {
                let auteur = etat.auteur_en_ligne();
                return Err(erreurs::plus_recent(auteur.as_deref(), version));
            }
            (base, etat.cochage.clone(), version)
        };
        let selection = Selection {
            chemins: None,
            cochage: &cochage,
            exclure: &[],
        };
        let options = self.contexte(id).options;
        let composition = composer(&base.fichiers, &inventaire, selection, options)?;
        if composition.est_vide() {
            return Err(Erreur::rien_a_publier());
        }
        composition.verifier_taille(&fiche.nom())?;
        Ok(EnvoiPrevu {
            recoches: recoches(&composition.partent, &cochage),
            partent: composition.effets(),
            version: version.map(|v| v.saturating_add(1)),
            en_ligne: base.fichiers.len(),
        })
    }

    pub fn telechargement_prevu(&self, id: &str) -> Resultat<TelechargementPrevu> {
        let fiche = self.fiche(id)?;
        let (inventaire, comparaison) = self.relire_pour_montrer(&fiche)?;
        if !comparaison.en_ligne_connue {
            return Err(Erreur::jamais_compare());
        }
        let arrivent = comparaison.effets(Reponse::Choix(&[]))?;
        let vises = arrivent.iter().map(|c| c.chemin.as_str()).collect();
        let perdus = comparaison.perdus(&vises).map(str::to_owned).collect();
        Ok(TelechargementPrevu {
            arrivent,
            perdus,
            dans_le_dossier: inventaire.suivis.len(),
        })
    }

    pub fn decoches_a_la_main(&self, id: &str, changements: &[Changement]) -> Resultat<Vec<bool>> {
        let fiche = self.fiche(id)?;
        let etat = fiche.etat.lock();
        let decoche = |c: &Changement| etat.cochage.est_decochee_a_la_main(&c.chemin);
        Ok(changements.iter().map(decoche).collect())
    }

    pub fn resolution_prevue(
        &self,
        id: &str,
        choix: &[Choix],
    ) -> Resultat<(Vec<Changement>, Vec<Changement>)> {
        let fiche = self.fiche(id)?;
        let (_, comparaison) = self.relire_pour_montrer(&fiche)?;
        if !comparaison.en_ligne_connue {
            return Err(Erreur::jamais_compare());
        }
        let effets = comparaison.effets(Reponse::Choix(choix))?;
        Ok((comparaison.gardes(choix), effets))
    }

    pub fn creation_prevue(&self, dossier: &str) -> Resultat<Vec<Changement>> {
        let _geste = self.exiger_ecriture()?;
        let dossier = self.dossier_a_creer(noms::chemin_absolu(dossier)?)?;
        let inventaire = inventorier(&dossier, &mut Cache::en_memoire(), Suivi::muet())?;
        let selection = Selection {
            chemins: None,
            cochage: &Cochage::default(),
            exclure: &[],
        };
        let options = Comparer {
            exclure_inutiles: self.reglages.lock().exclure_inutiles,
        };
        Ok(composer(&[], &inventaire, selection, options)?.partent)
    }

    // ─── Faire ───────────────────────────────────────────────────────────────────────────────────

    pub fn publier_comme_montre(
        self: &Arc<Self>,
        demande: DemandeEnvoi,
        montre: &[Changement],
        recoches: &[String],
    ) -> Resultat<Cle> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let fiche = self.fiche(&demande.id)?;
        let mut table = self.demandes.lock();
        if self.occupe(&demande.id) {
            return Err(erreurs::content_occupe());
        }
        let version = fiche.etat.lock().numero_en_ligne();
        let version = version.map(|n| n.saturating_add(1));
        let cle = self.ajouter_avec_accord(
            (demande.id.clone(), Sens::Publier, version),
            Voie::Preparation,
            retenir_envoi(montre, recoches),
        )?;
        table.insert(cle, demande);
        Ok(cle)
    }

    pub fn recuperer_comme_montre(&self, id: &str, montre: &[Changement]) -> Resultat<Cle> {
        let _geste = self.exiger_ecriture()?;
        self.attendre_depart();
        self.exiger_steam()?;
        let fiche = self.fiche(id)?;
        if self.occupe(id) {
            return Err(erreurs::content_occupe());
        }
        let version = fiche.etat.lock().numero_en_ligne();
        let demande = (id.to_owned(), Sens::Recuperer, version);
        self.ajouter_avec_accord(demande, Voie::Recuperation, retenir(montre))
    }

    pub fn resoudre_comme_montre(
        self: &Arc<Self>,
        id: &str,
        choix: Vec<Choix>,
        montre: &[Changement],
    ) -> Resultat<()> {
        self.resoudre_si(id, choix, Some(&retenir(montre)))
    }

    pub fn creer_comme_montre(
        self: &Arc<Self>,
        creation: Creation,
        montre: &[Changement],
    ) -> Resultat<Id> {
        let sujet = Sujet::Creation(noms::chemin_absolu(&creation.dossier)?);
        match self.accords.lock().entry(sujet.clone()) {
            Entry::Occupied(_) => return Err(erreurs::content_occupe()),
            Entry::Vacant(place) => place.insert(retenir(montre)),
        };
        let id = self.creer_content(creation);
        self.accords.lock().remove(&sujet);
        id
    }

    // ─── Tenir l'accord ──────────────────────────────────────────────────────────────────────────

    fn ajouter_avec_accord(
        &self,
        demande: (Id, Sens, Option<u32>),
        voie: Voie,
        montre: Montre,
    ) -> Resultat<Cle> {
        let mut accords = self.accords.lock();
        let cles = self.file.ajouter(vec![demande], Some(voie), true);
        let cle = cles.into_iter().next().ok_or_else(erreurs::inconnu)?;
        accords.insert(Sujet::Tache(cle), montre);
        Ok(cle)
    }

    pub(crate) fn exiger_accord(
        &self,
        sujet: &Sujet,
        faits: impl FnOnce() -> Resultat<Montre>,
    ) -> Resultat<()> {
        let montre = self.accords.lock().get(sujet).cloned();
        montre.map_or(Ok(()), |montre| comparer_a(&montre, &faits()?))
    }

    pub(crate) fn oublier_accord(&self, cle: Cle) {
        self.accords.lock().remove(&Sujet::Tache(cle));
    }

    pub(crate) fn accord_de_creation(
        &self,
        dossier: &Path,
        partent: &[Changement],
    ) -> Resultat<()> {
        let sujet = Sujet::Creation(dossier.to_path_buf());
        self.exiger_accord(&sujet, || Ok(retenir(partent)))
    }
}

pub(crate) fn retenir(montre: &[Changement]) -> Montre {
    montre
        .iter()
        .map(|c| (c.chemin.clone(), c.empreinte.clone()))
        .collect()
}

pub(crate) fn retenir_envoi(partent: &[Changement], recoches: &[String]) -> Montre {
    let recoches = recoches.iter().map(|c| (c.clone(), RECOCHE.to_owned()));
    retenir(partent).into_iter().chain(recoches).collect()
}

pub(crate) fn recoches(partent: &[Changement], cochage: &Cochage) -> Vec<String> {
    let recoches = partent.iter().filter(|c| cochage.est_recochee(&c.chemin));
    recoches.map(|c| c.chemin.clone()).collect()
}

pub(crate) fn verifier_choix(
    montre: Option<&Montre>,
    comparaison: &Comparaison,
    choix: &[Choix],
) -> Resultat<()> {
    let Some(montre) = montre else {
        return Ok(());
    };
    let mut faits = comparaison.gardes(choix);
    faits.extend(comparaison.effets(Reponse::Choix(choix))?);
    comparer_a(montre, &retenir(&faits))
}

fn comparer_a(montre: &Montre, faits: &Montre) -> Resultat<()> {
    if faits == montre {
        Ok(())
    } else {
        Err(Erreur::simple("accord_depasse"))
    }
}
