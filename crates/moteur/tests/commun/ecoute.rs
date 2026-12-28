use super::PATIENCE;
use coeur::types::{AvancementDossiers, Content, Etat, ImageRecue, Phase, Tache};
use moteur::{Avance, Sortie};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use steam::EtatSteam;

type Arrivee = (String, Option<(u64, Phase)>);

struct Barrage<T> {
    quand: Box<dyn Fn(&T) -> bool + Send>,
    arrive: Sender<T>,
    ouvrir: Receiver<()>,
}

impl<T: Clone> Barrage<T> {
    fn poser(
        place: &Mutex<Option<Self>>,
        quand: impl Fn(&T) -> bool + Send + 'static,
    ) -> (Receiver<T>, Sender<()>) {
        let (arrive, attendre) = channel();
        let (repartir, ouvrir) = channel();
        *place.lock().unwrap() = Some(Barrage {
            quand: Box::new(quand),
            arrive,
            ouvrir,
        });
        (attendre, repartir)
    }

    fn passer(place: &Mutex<Option<Self>>, message: &T) {
        let pose = place.lock().unwrap().take_if(|b| (b.quand)(message));
        if let Some(barrage) = pose {
            barrage.arrive.send(message.clone()).unwrap();
            let _ = barrage.ouvrir.recv_timeout(PATIENCE);
        }
    }
}

#[derive(Default)]
pub struct Ecoute {
    ordre: Mutex<Vec<Arrivee>>,
    barrage: Mutex<Option<Barrage<Content>>>,
    avant_un_content: Mutex<Option<Barrage<Content>>>,
    barrage_de_lot: Mutex<Option<Barrage<String>>>,
    contents: Mutex<Vec<Content>>,
    taches: Mutex<Vec<Tache>>,
    steam: Mutex<Vec<bool>>,
    lots: Mutex<Vec<String>>,
    images: Mutex<Vec<ImageRecue>>,
    lectures: Mutex<Vec<AvancementDossiers>>,
}

impl Sortie for Ecoute {
    fn steam(&self, etat: &EtatSteam) {
        self.steam.lock().unwrap().push(etat.connecte);
    }
    fn content(&self, content: &Content) {
        Barrage::passer(&self.avant_un_content, content);
        self.contents.lock().unwrap().push(content.clone());
        let arrive = (content.id.clone(), None);
        self.ordre.lock().unwrap().push(arrive);
        Barrage::passer(&self.barrage, content);
    }
    fn avancement_dossiers(&self, avancement: &AvancementDossiers) {
        self.lectures.lock().unwrap().push(avancement.clone());
    }
    fn image(&self, image: &ImageRecue) {
        self.images.lock().unwrap().push(image.clone());
    }
    fn tache(&self, tache: &Tache) {
        self.taches.lock().unwrap().push(tache.clone());
        let arrive = (tache.id.clone(), Some((tache.cle, tache.phase)));
        self.ordre.lock().unwrap().push(arrive);
    }
    fn taches(&self, taches: &[Tache]) {
        self.taches.lock().unwrap().extend(taches.iter().cloned());
        let arrives = taches
            .iter()
            .map(|t| (t.id.clone(), Some((t.cle, t.phase))));
        self.ordre.lock().unwrap().extend(arrives);
    }
    fn avance(&self, avance: Avance) {
        if let Avance::EnCours { part, .. } = avance {
            assert!((0.0..=1.0).contains(&part), "{part}");
        }
    }
    fn lot_fini(&self, texte: &str) {
        Barrage::passer(&self.barrage_de_lot, &texte.to_owned());
        self.lots.lock().unwrap().push(texte.to_owned());
    }
    fn repos(&self, _: bool) {}
}

impl Ecoute {
    pub fn contents(&self) -> Vec<Content> {
        self.contents.lock().unwrap().clone()
    }
    pub fn lectures(&self) -> Vec<AvancementDossiers> {
        std::mem::take(&mut self.lectures.lock().unwrap())
    }
    pub fn images(&self) -> Vec<ImageRecue> {
        self.images.lock().unwrap().clone()
    }
    pub fn lots(&self) -> Vec<String> {
        self.lots.lock().unwrap().clone()
    }
    pub fn steam(&self) -> Vec<bool> {
        self.steam.lock().unwrap().clone()
    }
    pub fn content_avant_la_fin(&self, tache: &Tache) -> bool {
        let ordre = self.ordre.lock().unwrap();
        let siens: Vec<_> = ordre.iter().filter(|(id, _)| *id == tache.id).collect();
        let de_la_tache = |quand: &dyn Fn(Phase) -> bool| {
            siens
                .iter()
                .position(|(_, t)| t.is_some_and(|(cle, phase)| cle == tache.cle && quand(phase)))
                .unwrap()
        };
        let debut = de_la_tache(&|phase| phase != Phase::Attente);
        let fin = de_la_tache(&|phase| phase == tache.phase);
        siens[debut..fin].iter().any(|(_, t)| t.is_none())
    }
    pub fn rien_de_sur_avant_comparaison(&self, ignorant: fn(Etat) -> bool) -> bool {
        let ordre = self.ordre.lock().unwrap();
        let contents = self.contents.lock().unwrap();
        let mut dits = contents.iter();
        let mut compares: Vec<&str> = Vec::new();
        for (id, tache) in ordre.iter() {
            match tache {
                Some((_, Phase::Application)) => compares.push(id),
                Some(_) => {}
                None => {
                    let content = dits.next().unwrap();
                    if !compares.contains(&id.as_str()) && !ignorant(content.etat) {
                        println!("{} : {:?}", content.nom, content.etat);
                        return false;
                    }
                }
            }
        }
        true
    }
    pub fn phases(&self, cle: u64) -> Vec<Phase> {
        let taches = self.taches.lock().unwrap();
        let siennes = taches.iter().filter(|t| t.cle == cle);
        siennes.map(|t| t.phase).collect()
    }
    pub fn arreter_au_content(
        &self,
        quand: impl Fn(&Content) -> bool + Send + 'static,
    ) -> (Receiver<Content>, Sender<()>) {
        Barrage::poser(&self.barrage, quand)
    }
    pub fn arreter_avant_un_content(
        &self,
        quand: impl Fn(&Content) -> bool + Send + 'static,
    ) -> (Receiver<Content>, Sender<()>) {
        Barrage::poser(&self.avant_un_content, quand)
    }
    pub fn dernier(&self, id: &str) -> Option<Content> {
        let contents = self.contents.lock().unwrap();
        contents.iter().rfind(|c| c.id == id).cloned()
    }
    pub fn arreter_au_lot(&self) -> (Receiver<String>, Sender<()>) {
        Barrage::poser(&self.barrage_de_lot, |_| true)
    }
    pub fn vider(&self) {
        self.ordre.lock().unwrap().clear();
        self.contents.lock().unwrap().clear();
        self.taches.lock().unwrap().clear();
        self.lots.lock().unwrap().clear();
    }
}
