use coeur::types::{AvancementDossiers, Content, ImageRecue, Tache};
use steam::EtatSteam;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Avance {
    Rien,
    EnCours { part: f64, echec: bool },
    Echec,
}

pub trait Sortie: Send + Sync {
    fn steam(&self, etat: &EtatSteam);
    fn content(&self, content: &Content);
    fn image(&self, image: &ImageRecue);
    fn avancement_dossiers(&self, avancement: &AvancementDossiers);
    fn tache(&self, tache: &Tache);
    fn taches(&self, taches: &[Tache]);
    fn avance(&self, avance: Avance);
    fn lot_fini(&self, texte: &str);
    fn repos(&self, a_voir: bool);
}
