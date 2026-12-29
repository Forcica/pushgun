use super::en_ligne::{EnLigneConnu, VersionEnLigne};
use super::{Comparee, Contexte, DossierVu, EtatFiche, Fiche, Lu};
use crate::erreurs::lien_douteux;
use crate::noms;
use crate::publier::{maintenant, Suspens};
use crate::reconnaitre::sans_rapport;
use crate::reglages::Lien;
use coeur::comparer::{comparer, Comparaison, Dates};
use coeur::parcours::{FichierLocal, Inventaire};
use coeur::types::{Content, Etat, Fichier};
use coeur::version::{self};
use coeur::vignettes::{candidates, Texture, NOMBRE};
use coeur::{Erreur, Resultat};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use steam::{Code, ErreurSteam};

// ─── Évaluer ─────────────────────────────────────────────────────────────────────────────────────

impl Fiche {
    pub fn evaluer(&self, lu: Resultat<Lu>, contexte: &Contexte) -> Content {
        let mut etat = self.etat.lock();
        etat.verifie = true;
        let (inventaire, survol) = match lu {
            Ok(Lu::Complet(i)) => {
                etat.regarder(i.suivis.iter().map(|(f, _)| f));
                if etat.base.is_none() && etat.liste_en_ligne().is_none() {
                    let taille = i.suivis.iter().map(|(_, c)| c.taille).sum();
                    (None, Some((i.suivis.len() as u32, taille)))
                } else {
                    (Some(i), None)
                }
            }
            Ok(Lu::Survole(parcours)) => {
                let suivis = parcours.fichiers.iter().filter(|f| f.classe.est_suivi());
                etat.regarder(suivis.clone());
                let taille = suivis.clone().map(|f| f.taille).sum();
                (None, Some((suivis.count() as u32, taille)))
            }
            Err(e) => return etat.en_erreur(e, contexte),
        };
        if etat.garde.en_ligne.as_ref().is_some_and(|l| l.introuvable) {
            let nom = etat.content.nom.clone();
            let absent = ErreurSteam::nouvelle(Code::SteamIntrouvable);
            return etat.en_erreur(crate::erreurs::de_steam(&absent, &nom), contexte);
        }
        let Some(inventaire) = inventaire else {
            etat.comparaison = None;
            return etat.jamais_compare(survol.unwrap_or_default(), contexte);
        };
        if inventaire.problemes.is_empty() && etat.suivre_dossier(&inventaire) {
            let _ = fs::remove_file(self.fichier_base());
        }
        for _ in 0..2 {
            let comparaison = match etat.comparer(&inventaire, contexte) {
                Ok(comparaison) => comparaison,
                Err(e) => return etat.en_erreur(e, contexte),
            };
            if etat.base_a_prendre(&comparaison) {
                if let Some(base) = etat.version_en_ligne().map(|v| v.base()) {
                    if let Err(e) = base.enregistrer(&self.fichier_base()) {
                        return etat.en_erreur(e, contexte);
                    }
                    etat.base = Some(Arc::new(base));
                    etat.vue = None;
                    continue;
                }
            }
            let comparee = Comparee {
                en_ligne: etat.version_en_ligne(),
                comparaison,
            };
            return etat.compare(&inventaire, comparee, contexte);
        }
        etat.content.clone()
    }

    pub fn recompter(&self, contexte: &Contexte) -> bool {
        let mut etat = self.etat.lock();
        let connus = etat.comparaison.clone().zip(etat.inventaire.clone());
        let Some((comparaison, (_, inventaire))) = connus else {
            return false;
        };
        etat.compare(&inventaire, (*comparaison).clone(), contexte);
        true
    }

    pub fn annoncer_creation(&self, suspens: &Suspens, contexte: &Contexte) {
        let mut etat = self.etat.lock();
        etat.verifie = true;
        etat.en_creation = true;
        let nombre = suspens.fichiers.len() as u32;
        etat.content = Content {
            etat: Etat::APublier,
            a_publier: nombre,
            a_recuperer: Some(0),
            fichiers: nombre,
            taille: suspens.taille,
            ..etat.socle(contexte)
        };
    }

    pub fn prendre_base(&self, version: &VersionEnLigne) -> Resultat<()> {
        let mut etat = self.etat.lock();
        if !etat.est_toujours_en_ligne(version) {
            return Err(etat.plus_recent());
        }
        if etat.base_a_jour() {
            return Ok(());
        }
        let base = version.base();
        base.enregistrer(&self.fichier_base())?;
        etat.base = Some(Arc::new(base));
        etat.vue = None;
        Ok(())
    }
}

// ─── Comparer ────────────────────────────────────────────────────────────────────────────────────

impl EtatFiche {
    pub fn proprietaire(&self) -> Option<u64> {
        self.garde.en_ligne.as_ref()?.proprietaire
    }

    fn regarder<'a>(&mut self, fichiers: impl Iterator<Item = &'a FichierLocal> + Clone) {
        let dates = fichiers.clone().map(|f| f.date);
        let derniere = dates.filter(|d| (0..i64::MAX).contains(d)).max();
        self.modifie_ici = derniere.map(|d| d as u64 / 1_000_000_000);

        let gardees = &mut self.garde.vignettes;
        let nombre = gardees.choisies.len();
        let trouvees: Vec<&FichierLocal> = match nombre {
            0 => Vec::new(),
            _ => {
                let choisie =
                    |f: &&FichierLocal| gardees.choisies.iter().any(|t| t.chemin == f.chemin);
                fichiers.clone().filter(choisie).collect()
            }
        };
        let place = |t: &Texture| trouvees.iter().find(|f| f.chemin == t.chemin);
        let intactes = gardees
            .choisies
            .iter()
            .all(|t| place(t).is_some_and(|f| t.est(f)));
        gardees.choisies.retain(|t| place(t).is_some());
        self.a_regarder = None;
        if intactes && nombre == NOMBRE {
            return;
        }
        let mut textures = candidates(fichiers);
        let connue = |t: &Texture| gardees.choisies.contains(t) || gardees.ecartees.contains(t);
        if intactes && textures.iter().all(connue) {
            return;
        }
        let mut ordre: Vec<Texture> = trouvees.iter().map(|f| Texture::de(f)).collect();
        ordre.sort_by_key(|t| gardees.choisies.iter().position(|c| c.chemin == t.chemin));
        textures.retain(|t| ordre.iter().all(|o| o.chemin != t.chemin));
        ordre.extend(textures);
        self.a_regarder = Some(ordre);
    }

    fn suivre_dossier(&mut self, inventaire: &Inventaire) -> bool {
        let fichiers: Vec<Fichier> = inventaire
            .suivis
            .iter()
            .map(|(f, c)| Fichier::nouveau(f.chemin.as_str(), *c))
            .collect();
        let vu = DossierVu {
            chemin: self.lien.dossier.clone(),
            k: version::empreinte(&fichiers),
        };
        let avant = self.garde.dossier_vu.replace(vu.clone());
        let autre = avant.is_some_and(|a| a.chemin != vu.chemin && a.k != vu.k);
        if !autre || self.base.is_none() {
            return false;
        }
        if self.base_a_jour() {
            self.vue = self.base.clone();
        }
        self.base = None;
        true
    }

    fn comparer(&self, inventaire: &Inventaire, contexte: &Contexte) -> Resultat<Comparaison> {
        let en_ligne = self.liste_en_ligne();
        let sure = self.base_a_jour()
            || en_ligne.is_none()
            || !(self.hors_outil() || self.base_recouverte());
        let base = self.base.as_ref().filter(|_| sure);
        let mut comparaison = comparer(
            base.map(|b| b.fichiers.as_slice()),
            inventaire,
            en_ligne.map(|l| l.fichiers.as_slice()),
            contexte.options,
        )?;
        if let (None, Some(liste)) = (&self.base, en_ligne) {
            let dates = Dates {
                publiee_le: liste.publiee_le(),
                maintenant: maintenant(),
                sures: contexte.horloge_sure && !est_dans_un_depot(&inventaire.dossier),
            };
            comparaison.dater(inventaire, &liste.fichiers, dates);
        }
        if self.base.is_none() && !self.lien_confirme {
            self.verifier_lien(inventaire)?;
        }
        Ok(comparaison)
    }

    fn verifier_lien(&self, inventaire: &Inventaire) -> Resultat<()> {
        let Some(en_ligne) = self.liste_en_ligne() else {
            return Ok(());
        };
        let miens: HashSet<&str> = inventaire
            .suivis
            .iter()
            .map(|(f, _)| f.chemin.as_str())
            .collect();
        let leurs: Vec<&str> = en_ligne
            .fichiers
            .iter()
            .map(|f| f.chemin.as_str())
            .filter(|chemin| !inventaire.exclusions.visent(chemin))
            .collect();
        let communs = leurs.iter().filter(|c| miens.contains(*c)).count();
        if !sans_rapport(communs, miens.len(), leurs.len()) {
            return Ok(());
        }
        let titre = self
            .garde
            .en_ligne
            .as_ref()
            .map_or(self.lien.titre.as_str(), |l| l.titre.as_str());
        Err(lien_douteux(
            &noms::nom_du_dossier(Path::new(&self.lien.dossier)),
            titre,
            communs,
            leurs.len(),
        ))
    }

    fn base_a_prendre(&self, comparaison: &Comparaison) -> bool {
        !self.base_a_jour() && comparaison.base_evidente()
    }
}

fn est_dans_un_depot(dossier: &Path) -> bool {
    dossier.ancestors().any(|d| d.join(".git").exists())
}

// ─── La ligne à montrer ──────────────────────────────────────────────────────────────────────────

impl EtatFiche {
    fn compare(
        &mut self,
        inventaire: &Inventaire,
        comparaison: Comparee,
        contexte: &Contexte,
    ) -> Content {
        let comptes = comparaison.comptes(&self.cochage);
        let changements = comparaison.changements_du_dossier(&self.cochage);
        let decoches = changements
            .iter()
            .filter(|c| self.cochage.choix(&c.chemin) == Some(false))
            .count();
        let a_publier = changements.len() - decoches;
        let nouvelle = !self.base_a_jour();
        let connue = self.liste_en_ligne().is_some();
        let etat = if !connue && nouvelle && !comparaison.dossier_vide {
            if a_publier > 0 {
                Etat::RecupererPuisPublier
            } else {
                Etat::ARecuperer
            }
        } else {
            comparaison.etat(&self.cochage)
        };
        let vide = etat == Etat::DossierVide;
        let a_recuperer = if vide {
            let ecarts = comparaison.ecarts.iter();
            let arrivent = ecarts.filter(|e| e.en_ligne.is_some() && !e.exclu);
            Some(arrivent.count() as u32)
        } else if !nouvelle {
            Some(0)
        } else if connue {
            comparaison
                .changements_en_ligne()
                .map(|liste| liste.len() as u32)
        } else {
            self.annonces()
        };
        let conflits = match () {
            () if vide || !nouvelle => Some(0),
            () if connue => Some(comptes.conflits as u32),
            () if a_publier > 0 => None,
            () => Some(0),
        };
        let (conseil, raison_conseil) = match etat {
            Etat::ATrancher => comparaison.conseil(),
            _ => (None, None),
        };
        self.content = Content {
            etat,
            conseil,
            raison_conseil,
            a_publier: if vide { 0 } else { a_publier as u32 },
            decoches: if vide { 0 } else { decoches as u32 },
            a_recuperer,
            conflits,
            fichiers: inventaire.suivis.len() as u32,
            taille: inventaire.suivis.iter().map(|(_, c)| c.taille).sum(),
            ..self.socle(contexte)
        };
        self.comparaison = Some(Arc::new(comparaison));
        self.content.clone()
    }

    fn jamais_compare(&mut self, (fichiers, taille): (u32, u64), contexte: &Contexte) -> Content {
        self.content = Content {
            etat: if fichiers == 0 {
                Etat::DossierVide
            } else {
                Etat::Inconnu
            },
            fichiers,
            taille,
            ..self.socle(contexte)
        };
        self.content.clone()
    }

    fn en_erreur(&mut self, erreur: Erreur, contexte: &Contexte) -> Content {
        let avant = &self.content;
        let absent = erreur.est("dossier_absent");
        let mut socle = self.socle(contexte);
        if absent {
            socle.vignettes = Vec::new();
        }
        self.content = Content {
            etat: if absent {
                Etat::DossierAbsent
            } else {
                Etat::Erreur
            },
            taille: avant.taille,
            fichiers: avant.fichiers,
            erreur: Some(erreur),
            ..socle
        };
        self.content.clone()
    }

    fn socle(&self, contexte: &Contexte) -> Content {
        let refuse = contexte
            .steam_id
            .is_some_and(|id| self.garde.refus.contains_key(&id.to_string()));
        let en_ligne = self.garde.en_ligne.as_ref();
        Content {
            image: contexte.image.clone(),
            a_telecharger: match (self.gma(), en_ligne) {
                (Some(_), _) => Some(0),
                (None, l) => l.map(|l| l.taille),
            },
            base_version: self.base.as_ref().map(|b| b.version),
            version_en_ligne: self.numero_en_ligne(),
            auteur: self.auteur_en_ligne(),
            hors_outil: self.hors_outil(),
            peut_publier: !refuse,
            modifie_ici: self.modifie_ici,
            vignettes: self.garde.vignettes.chemins(),
            ..content_neuf(&self.lien, en_ligne)
        }
    }

    fn annonces(&self) -> Option<u32> {
        let fiche = self.garde.en_ligne.as_ref()?.fiche()?;
        let base = self.base.as_ref()?;
        if self.hors_outil()
            || self.base_recouverte()
            || fiche.depart != base.version
            || Some(fiche.version) != base.version.checked_add(1)
        {
            return None;
        }
        let derniere = fiche.historique.first()?;
        derniere
            .ajoutes
            .checked_add(derniere.modifies)?
            .checked_add(derniere.supprimes)
    }
}

pub(super) fn content_neuf(lien: &Lien, en_ligne: Option<&EnLigneConnu>) -> Content {
    let titre = en_ligne.map(|l| l.titre.trim()).filter(|t| !t.is_empty());
    let titre = titre.unwrap_or(lien.titre.trim());
    Content {
        id: lien.id.clone(),
        nom: noms::nom(titre, Path::new(&lien.dossier)),
        titre_workshop: titre.to_owned(),
        dossier: Some(lien.dossier.clone()),
        dossier_nom: Some(noms::nom_du_dossier(Path::new(&lien.dossier))),
        image: None,
        etat: Etat::Inconnu,
        a_publier: 0,
        decoches: 0,
        a_recuperer: None,
        conflits: Some(0),
        conseil: None,
        raison_conseil: None,
        a_telecharger: en_ligne.map(|l| l.taille),
        base_version: None,
        version_en_ligne: None,
        auteur: None,
        date: en_ligne.map(|l| l.maj_le),
        modifie_ici: None,
        vignettes: Vec::new(),
        hors_outil: false,
        taille: 0,
        fichiers: 0,
        peut_publier: true,
        erreur: None,
    }
}
