use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(90);

pub(super) fn seul() -> MutexGuard<'static, ()> {
    static SEUL: Mutex<()> = Mutex::new(());
    SEUL.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn programme() -> Vec<String> {
    let voulu = std::env::var("PROGRAMME").ok();
    voulu.map_or_else(
        || vec![env!("CARGO_BIN_EXE_application").to_owned()],
        |p| p.split(' ').map(str::to_owned).collect(),
    )
}

pub(super) fn lieu(dossier: &Path) -> String {
    let texte = dossier.join("demo").display().to_string();
    match std::env::var("PROGRAMME") {
        Ok(_) => format!("Z:{}", texte.replace('/', "\\")),
        Err(_) => texte,
    }
}

pub(super) struct Application {
    pub(super) enfant: Child,
    pub(super) entree: ChildStdin,
    pub(super) sortie: Receiver<Value>,
    pub(super) assistant: Value,
}

impl Application {
    pub(super) fn ouvrir(dossier: &Path, suite: &[&str]) -> Self {
        let programme = programme();
        let mut enfant = Command::new(&programme[0])
            .args(&programme[1..])
            .args(["--demo", &lieu(dossier), "--sans-fenetre"])
            .args(suite)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let lignes = BufReader::new(enfant.stdout.take().unwrap()).lines();
        let (dit, sortie) = channel();
        std::thread::spawn(move || {
            for ligne in lignes.map_while(Result::ok) {
                let _ = dit.send(serde_json::from_str(&ligne).unwrap());
            }
        });
        let entree = enfant.stdin.take().unwrap();
        let mut a = Application {
            enfant,
            entree,
            sortie,
            assistant: Value::Null,
        };
        a.attendre("pret");
        a
    }

    pub(super) fn attendre(&mut self, evenement: &str) -> Value {
        let fin = Instant::now() + PATIENCE;
        loop {
            let reste = fin.saturating_duration_since(Instant::now());
            let recu = self
                .sortie
                .recv_timeout(reste)
                .unwrap_or_else(|e| panic!("{evenement} : {e}"));
            if recu["evenement"] == "assistant" {
                self.assistant = recu["valeur"].clone();
            }
            if recu["evenement"] == evenement {
                return recu["valeur"].clone();
            }
        }
    }

    pub(super) fn geste(&mut self, geste: Value, reponse: &str) -> Value {
        writeln!(self.entree, "{geste}").unwrap();
        self.attendre(reponse)
    }

    pub(super) fn regler(&mut self, niveau: &str, contents: &[&str]) {
        self.geste(
            json!({"geste": "regler", "niveau": niveau, "contents": contents}),
            "etat",
        );
    }

    pub(super) fn cliquer(&mut self, accord: bool) -> Value {
        while self.assistant["demande"].is_null() {
            self.attendre("assistant");
        }
        let demande = self.assistant["demande"].take();
        let geste = json!({"geste": "repondre", "cle": demande["cle"], "accord": accord});
        if accord {
            assert_eq!(
                self.geste(geste.clone(), "compte"),
                false,
                "un clic trop rapide"
            );
            std::thread::sleep(Duration::from_millis(1100));
        }
        assert_eq!(self.geste(geste, "compte"), true);
        demande
    }

    pub(super) fn quitter(mut self) {
        let _ = writeln!(self.entree, "{}", json!({"geste": "quitter"}));
        let debut = Instant::now();
        while self.enfant.try_wait().unwrap().is_none() {
            assert!(debut.elapsed() < PATIENCE, "l'application ne se ferme pas");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Application {
    fn drop(&mut self) {
        let _ = self.enfant.kill();
        let _ = self.enfant.wait();
    }
}
