use crate::assistant::{Assistant, CONNEXIONS_MAX};
use crate::canal::{ecrire, lire, Adresse, Appel, Bonjour, Ecoute, Flux, DEMANDE_MAX, PROTOCOLE};
use std::io;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::io::{split, BufReader};
use tokio::sync::{mpsc, oneshot, Semaphore};
use tokio::time::timeout;

const APPELS_MAX: usize = 8;
const PATIENCE: Duration = Duration::from_secs(20);

pub struct Serveur {
    arret: Option<oneshot::Sender<()>>,
    fil: Option<JoinHandle<()>>,
}

impl Serveur {
    pub fn ouvrir(assistant: Arc<Assistant>, adresse: Adresse) -> io::Result<Self> {
        let (arret, arrete) = oneshot::channel();
        let (pret, attend) = std::sync::mpsc::channel();
        let fil = std::thread::Builder::new()
            .name("canal".to_owned())
            .spawn(move || {
                let environnement = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .max_blocking_threads(APPELS_MAX * CONNEXIONS_MAX)
                    .build();
                let environnement = match environnement {
                    Ok(environnement) => environnement,
                    Err(e) => return drop(pret.send(Err(e))),
                };
                environnement.block_on(async {
                    match Ecoute::ouvrir(&adresse) {
                        Ok(ecoute) => {
                            let _ = pret.send(Ok(()));
                            tokio::select! {
                                () = servir(assistant.clone(), ecoute) => {}
                                () = surveiller(&assistant) => {}
                                _ = arrete => {}
                            }
                        }
                        Err(e) => drop(pret.send(Err(e))),
                    }
                });
                environnement.shutdown_background();
            })?;
        attend
            .recv()
            .unwrap_or_else(|_| Err(io::ErrorKind::BrokenPipe.into()))?;
        Ok(Serveur {
            arret: Some(arret),
            fil: Some(fil),
        })
    }
}

impl Drop for Serveur {
    fn drop(&mut self) {
        if let Some(arret) = self.arret.take() {
            let _ = arret.send(());
        }
        if let Some(fil) = self.fil.take() {
            let _ = fil.join();
        }
    }
}

async fn surveiller(assistant: &Assistant) {
    loop {
        tokio::time::sleep(Duration::from_millis(200)).await;
        assistant.expirer();
    }
}

async fn servir(assistant: Arc<Assistant>, mut ecoute: Ecoute) {
    loop {
        match ecoute.accepter().await {
            Ok(flux) => {
                tokio::spawn(parler(assistant.clone(), flux));
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(500)).await,
        }
    }
}

async fn parler(assistant: Arc<Assistant>, flux: Box<dyn Flux>) {
    let (recoit, mut envoie) = split(flux);
    let mut recoit = BufReader::new(recoit);
    let Ok(Ok(Some(bonjour))) = timeout(PATIENCE, lire::<Bonjour>(&mut recoit, DEMANDE_MAX)).await
    else {
        return;
    };
    let notre = Bonjour {
        protocole: PROTOCOLE,
        nom: assistant.nom.clone(),
        version: Some(assistant.version.clone()),
        lecture: assistant.moteur.en_lecture(),
    };
    if ecrire(&mut envoie, &notre).await.is_err() || bonjour.protocole != PROTOCOLE {
        return;
    }
    let Some((cle, coupure)) = assistant.arriver(&bonjour) else {
        return;
    };
    let places = Arc::new(Semaphore::new(APPELS_MAX));
    let (repond, mut reponses) = mpsc::channel(APPELS_MAX);
    let appels = async {
        while let Ok(Some(appel)) = lire::<Appel>(&mut recoit, DEMANDE_MAX).await {
            let Ok(place) = places.clone().acquire_owned().await else {
                break;
            };
            let (assistant, repond) = (assistant.clone(), repond.clone());
            tokio::task::spawn_blocking(move || {
                let _ = repond.blocking_send(assistant.appeler(cle, appel));
                drop(place);
            });
        }
    };
    let reponses = async {
        while let Some(reponse) = reponses.recv().await {
            if !matches!(
                timeout(PATIENCE, ecrire(&mut envoie, &reponse)).await,
                Ok(Ok(()))
            ) {
                break;
            }
        }
    };
    tokio::select! {
        () = appels => {}
        () = reponses => {}
        () = coupure.notified() => {}
    }
    assistant.partir(cle);
}
