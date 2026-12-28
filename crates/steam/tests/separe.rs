mod commun;
use commun::*;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use steam::separe::{comptes_rendus, ReglagesSepares, Suite};
use steam::simule::{AtelierSimule, Effet, Operation, Panne, Reglages};
use steam::*;

fn main() {
    steam::servir();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.first().is_some_and(|a| a == "--application") {
        return application(Path::new(&arguments[1]));
    }
    if arguments.first().is_some_and(|a| a == "--dormeur") {
        return std::thread::sleep(Duration::from_secs(60));
    }
    let filtre = arguments.iter().find(|a| !a.starts_with('-'));
    let mut echecs = 0;
    for (nom, test) in TESTS {
        if filtre.is_some_and(|f| !nom.contains(f.as_str())) {
            continue;
        }
        let ok = std::panic::catch_unwind(test).is_ok();
        println!("test {nom} ... {}", if ok { "ok" } else { "FAILED" });
        echecs += usize::from(!ok);
    }
    println!("test result: {} echecs", echecs);
    std::process::exit(i32::from(echecs > 0));
}

macro_rules! tests {
    ($($nom:ident)*) => { const TESTS: &[(&str, fn())] = &[$((stringify!($nom), $nom)),*]; };
}

tests! {
    memes_reponses_a_travers_l_enfant
    appels_en_parallele
    etat_immediat_sans_reveil
    repos_puis_reveil
    dormir_tout_de_suite
    enfant_tue_pendant_une_lecture
    enfant_tue_pendant_un_telechargement
    enfant_tue_pendant_un_envoi
    enfant_tue_apres_la_reussite
    enfant_tue_pendant_une_creation
    enfant_fige
    telechargement_annule
    steam_ferme_puis_revient
    application_morte_pendant_un_envoi
    application_morte_avant_l_envoi
    application_et_enfant_morts
    enfant_sans_application
    numero_garde_si_tout_s_arrete
    lecture_refusee_par_l_enfant
    lecture_refusee_sans_steam
    lecture_a_travers_l_atelier
    enfant_part_avec_son_parent
    enfant_finit_l_envoi_sans_son_parent
    steam_ne_rend_pas_la_main
}

struct Lieu {
    dossier: tempfile::TempDir,
    base: u64,
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn reglages(dossier: &Path) -> ReglagesSepares {
    ReglagesSepares {
        repos: Duration::from_secs(20),
        battement: ms(50),
        fige: ms(1_500),
        memoire: ms(300),
        delais: Delais {
            requete: Duration::from_secs(5),
            ..Delais::courts()
        },
        ..ReglagesSepares::nouveaux(dossier.join("travail"))
    }
}

impl Lieu {
    fn nouveau() -> Self {
        let dossier = tempfile::tempdir().unwrap();
        let w = Self::ouvrir(dossier.path());
        w.nommer(LINA, "Lina").unwrap();
        w.nommer(OMAR, "Omar").unwrap();
        w.ajouter_item(ID, "Sons", LINA, &[OMAR]).unwrap();
        w.ajouter_collection(20, "Mes Contents", OMAR).unwrap();
        w.donner_image(ID, b"\x89PNG").unwrap();
        let base = w.publier_comme(&de(OMAR, "v1")).unwrap();
        Lieu { dossier, base }
    }

    fn ouvrir(dossier: &Path) -> AtelierSimule {
        AtelierSimule::ouvrir(
            &dossier.join("w"),
            LINA,
            Reglages::default(),
            Delais::courts(),
        )
        .unwrap()
    }

    fn monde(&self) -> AtelierSimule {
        Self::ouvrir(self.dossier.path())
    }

    fn atelier(&self, simulation: Reglages) -> AtelierSepare {
        self.atelier_avec(reglages(self.dossier.path()), simulation)
    }

    fn atelier_avec(&self, r: ReglagesSepares, simulation: Reglages) -> AtelierSepare {
        AtelierSepare::demonstration(&self.dossier.path().join("w"), r, simulation).unwrap()
    }

    fn versions(&self) -> usize {
        self.monde().item(ID).unwrap().versions.len()
    }

    fn envoi(&self, version: &str) -> Envoi {
        envoi(self.dossier.path(), version, Some(self.base))
    }

    fn travail(&self) -> PathBuf {
        self.dossier.path().join("travail")
    }
}

fn envoi(dossier: &Path, version: &str, base: Option<u64>) -> Envoi {
    let contenu = dossier.join(version);
    std::fs::create_dir_all(&contenu).unwrap();
    std::fs::write(contenu.join("contenu.gma"), gma(version)).unwrap();
    Envoi {
        id: ID,
        dossier: contenu,
        note: "Tenues corrigées".into(),
        metadonnees: format!(r#"{{"v":"{version}"}}"#),
        maj_le_attendue: base,
        metadonnees_attendues: None,
    }
}

fn lent(contenu: &str, pas: u64) -> Reglages {
    let taille = gma(contenu).len() as u64;
    Reglages {
        debit: Some((taille * 1_000 / (pas * 8)).max(1)),
        ..Reglages::default()
    }
}

fn attendre(quoi: &str, mut f: impl FnMut() -> bool) {
    let fin = Instant::now() + Duration::from_secs(15);
    while !f() {
        assert!(Instant::now() < fin, "trop long : {quoi}");
        std::thread::sleep(ms(5));
    }
}

fn tuer(pid: u32) {
    let pid = pid.to_string();
    let mut commande = if cfg!(windows) {
        let mut c = Command::new("taskkill");
        c.args(["/F", "/PID", &pid]);
        c
    } else {
        let mut c = Command::new("kill");
        c.args(["-9", &pid]);
        c
    };
    commande.stdout(Stdio::null()).stderr(Stdio::null());
    assert!(commande.status().unwrap().success());
}

fn existe(pid: u32) -> bool {
    if cfg!(windows) {
        let sortie = Command::new("tasklist").output().unwrap();
        let texte = String::from_utf8_lossy(&sortie.stdout).into_owned();
        return texte
            .split_whitespace()
            .flat_map(|m| m.split(','))
            .any(|m| m == pid.to_string());
    }
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|t| !t.contains(") Z"))
}

fn jamais() -> Annulation {
    Annulation::nouvelle()
}

fn publier(a: &dyn Atelier, envoi: &Envoi) -> Resultat<Publication> {
    publier_avec_reprises(a, envoi, &Politique::courte(), &jamais(), &mut |_| {})
}

fn memes_reponses_a_travers_l_enfant() {
    let l = Lieu::nouveau();
    let a = l.atelier(Reglages::default());
    assert!(a.attendre_connexion(Duration::from_secs(5), &jamais()));
    let etat = a.etat();
    assert_eq!(
        (etat.connecte, etat.nom.as_deref(), etat.steam_id),
        (true, Some("Lina"), Some(LINA))
    );
    let direct = l.monde();
    pret(&direct);
    assert_eq!(
        a.details(&[ID, 20, 999]).unwrap(),
        direct.details(&[ID, 20, 999]).unwrap()
    );
    assert_eq!(a.mes_items().unwrap(), direct.mes_items().unwrap());
    assert_eq!(a.droit(ID).unwrap(), Droit::Proprietaire);

    let page = a
        .modifier(&Modification {
            id: ID,
            titre: Some("Sons du port".into()),
            ..Modification::default()
        })
        .unwrap();
    assert_eq!(page, a.detail(ID).unwrap());
    assert_eq!(page.titre, "Sons du port");

    assert!(!a.telecharge_deja(ID).unwrap().present);
    let mut vus = 0;
    let t = a.telecharger(ID, &mut |_| vus += 1, &jamais()).unwrap();
    assert!(vus > 0);
    assert_eq!(std::fs::read(&t.gma).unwrap(), gma("contenu v1"));
    assert_eq!(a.telecharge_deja(ID).unwrap().chemin, Some(t.gma));

    let mut phases = Vec::new();
    let p = a
        .publier(&l.envoi("v2"), &mut |x| phases.push(x.phase))
        .unwrap();
    assert_eq!((p.confirmation, l.versions()), (Confirmation::Confirmee, 2));
    assert!(phases.contains(&PhaseSteam::Relecture));
    assert_eq!(
        l.monde().item(ID).unwrap().versions[1].note,
        "Tenues corrigées"
    );
    let e = a.publier(&l.envoi("v3"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.pendant), (Code::PlusRecent, Pendant::Envoi));
    assert_eq!(Some(e.en_ligne.unwrap().maj_le), p.maj_le);
    a.jouer(INCONNU);
    a.dormir();
    let e = a
        .publier(&envoi(l.dossier.path(), "v4", None), &mut |_| {})
        .unwrap_err();
    assert_eq!(
        (e.code, e.numero, e.incertain),
        (Code::SteamAcces, Some(15), false)
    );
    assert!(
        comptes_rendus(&l.travail()).is_empty(),
        "rien à retrouver plus tard"
    );
}

fn appels_en_parallele() {
    let l = Lieu::nouveau();
    let a = Arc::new(l.atelier(Reglages {
        delai_lecture: ms(200),
        ..Reglages::default()
    }));
    a.detail(ID).unwrap();
    let pid = a.pid_enfant();
    let debut = Instant::now();
    let fils: Vec<_> = (0..10)
        .map(|i| {
            let a = a.clone();
            std::thread::spawn(move || a.details(&[ID, i]).unwrap()[1].id)
        })
        .collect();
    let ids: Vec<Id> = fils.into_iter().map(|f| f.join().unwrap()).collect();
    assert_eq!(ids, (0..10).collect::<Vec<_>>(), "chacun reçoit sa réponse");
    assert!(debut.elapsed() < ms(1_500), "les appels ne s'attendent pas");
    assert_eq!(a.pid_enfant(), pid, "un seul enfant");
}

fn etat_immediat_sans_reveil() {
    let l = Lieu::nouveau();
    let a = l.atelier(Reglages::default());
    let debut = Instant::now();
    for _ in 0..100 {
        assert!(a.etat().connecte);
        assert!(a.derniere_erreur().is_none());
    }
    assert!(debut.elapsed() < ms(300));
    assert_eq!(a.pid_enfant(), None);
    a.detail(ID).unwrap();
    attendre("nom du compte", || a.etat().nom.as_deref() == Some("Lina"));
    drop(a);
    let a = l.atelier(Reglages::default());
    assert_eq!(
        (a.etat().nom.as_deref(), a.etat().steam_id),
        (Some("Lina"), Some(LINA))
    );
    assert_eq!(a.pid_enfant(), None);
}

fn repos_puis_reveil() {
    let l = Lieu::nouveau();
    let r = ReglagesSepares {
        repos: ms(400),
        ..reglages(l.dossier.path())
    };
    let a = l.atelier_avec(
        r,
        Reglages {
            delai_lecture: ms(700),
            ..Reglages::default()
        },
    );
    a.detail(ID).unwrap();
    let pid = a.pid_enfant().unwrap();
    attendre("arrêt au repos", || a.pid_enfant().is_none());
    attendre("fin du processus", || !existe(pid));
    assert!(a.etat().connecte);
    assert_eq!(a.pid_enfant(), None);
    a.detail(ID).unwrap();
    assert_ne!(a.pid_enfant(), Some(pid));
}

fn dormir_tout_de_suite() {
    let l = Lieu::nouveau();
    let a = l.atelier(Reglages::default());
    a.dormir();
    a.detail(ID).unwrap();
    let pid = a.pid_enfant().unwrap();
    a.dormir();
    assert_eq!(a.pid_enfant(), None);
    attendre("fin du processus", || !existe(pid));
}

fn enfant_tue_pendant_une_lecture() {
    let l = Lieu::nouveau();
    let a = Arc::new(l.atelier(Reglages {
        delai_lecture: ms(1_500),
        ..Reglages::default()
    }));
    let lecteur = a.clone();
    let fil = std::thread::spawn(move || lecteur.detail(ID));
    attendre("enfant lancé", || a.pid_enfant().is_some());
    std::thread::sleep(ms(300));
    let pid = a.pid_enfant().unwrap();
    let debut = Instant::now();
    tuer(pid);
    let e = fil.join().unwrap().unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamIndisponible, false));
    assert!(debut.elapsed() < ms(1_000), "l'erreur arrive tout de suite");
    assert!(a.detail(ID).is_ok(), "un enfant neuf répond");
    assert_ne!(a.pid_enfant(), Some(pid));
}

fn tuer_pendant<T: Send>(
    a: &AtelierSepare,
    f: impl FnOnce(&AtelierSepare, &mut dyn FnMut(Avancement)) -> T + Send,
    quand: impl Fn(&Avancement) -> bool + Send,
) -> T {
    let mut fait = false;
    f(a, &mut |avancement| {
        if !fait && quand(&avancement) {
            fait = true;
            tuer(a.pid_enfant().unwrap());
        }
    })
}

fn enfant_tue_pendant_un_telechargement() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("contenu v1", 60));
    let moitie = |x: &Avancement| x.phase == PhaseSteam::Telechargement && x.fait * 2 > x.total;
    let e = tuer_pendant(&a, |a, suivi| a.telecharger(ID, suivi, &jamais()), moitie).unwrap_err();
    assert_eq!(
        (e.code, e.pendant, e.incertain),
        (Code::SteamIndisponible, Pendant::Telechargement, false)
    );

    let mut tue = false;
    let t = telecharger_avec_reprises(&a, ID, &Politique::courte(), &jamais(), &mut |e| {
        if matches!(e, Etape::Avancement(x) if moitie(&x)) && !tue {
            tue = true;
            tuer(a.pid_enfant().unwrap());
        }
    })
    .unwrap();
    assert!(tue);
    assert_eq!(std::fs::read(t.gma).unwrap(), gma("contenu v1"));
}

fn enfant_tue_pendant_un_envoi() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("v2", 60));
    let en_envoi = |x: &Avancement| x.phase == PhaseSteam::Envoi && x.fait > 0;
    let e = tuer_pendant(&a, |a, suivi| a.publier(&l.envoi("v2"), suivi), en_envoi).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamIndisponible, true));
    assert_eq!(e.phrase(), "steam_indisponible_incertain");
    assert_eq!(l.versions(), 1);

    let mut tue = false;
    let p = publier_avec_reprises(
        &a,
        &l.envoi("v2"),
        &Politique::courte(),
        &jamais(),
        &mut |e| {
            if matches!(e, Etape::Avancement(x) if en_envoi(&x)) && !tue {
                tue = true;
                tuer(a.pid_enfant().unwrap());
            }
        },
    )
    .unwrap();
    assert!(tue);
    assert_eq!((p.essais, p.reponse_perdue, l.versions()), (2, false, 2));
    assert!(comptes_rendus(&l.travail()).is_empty());
}

fn enfant_tue_apres_la_reussite() {
    let l = Lieu::nouveau();
    let a = l.atelier(Reglages::default());
    a.programmer(Panne::nouvelle(Operation::Publier, 1, Effet::ReponsePerdue));
    let p = std::thread::scope(|s| {
        let fil = s.spawn(|| publier(&a, &l.envoi("v2")));
        attendre("version en ligne", || l.versions() == 2);
        if let Some(pid) = a.pid_enfant() {
            tuer(pid);
        }
        fil.join().unwrap().unwrap()
    });
    assert!(p.reponse_perdue);
    assert_eq!(l.versions(), 2, "pas de second envoi");
}

fn enfant_tue_pendant_une_creation() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("Boss", 60));
    let avant = l.monde().numeros().len();
    let e = envoi(l.dossier.path(), "Boss", None);
    let creation = Creation {
        genre: "tool".into(),
        titre: "Addon 26".into(),
        visibilite: Visibilite::Moi,
        image: None,
        dossier: e.dossier,
        note: e.note,
        metadonnees: e.metadonnees,
        item: None,
    };
    let mut tue = false;
    let p = creer_avec_reprises(
        &a,
        &creation,
        &l.monde().numeros(),
        &Politique::courte(),
        &jamais(),
        &mut |e| {
            if matches!(e, Etape::Avancement(x) if x.phase == PhaseSteam::Envoi && x.fait > 0)
                && !tue
            {
                tue = true;
                tuer(a.pid_enfant().unwrap());
            }
        },
    )
    .unwrap();
    assert!(tue);
    assert_eq!((p.essais, p.reponse_perdue), (2, false));
    assert_eq!(l.monde().item(p.id).unwrap().versions.len(), 1);
    assert_eq!(l.monde().numeros().len(), avant + 1, "un seul item créé");
}

fn enfant_fige() {
    if cfg!(windows) {
        return;
    }
    let l = Lieu::nouveau();
    let a = l.atelier(lent("contenu v1", 100));
    let pid = Arc::new(parking_lot::Mutex::new(0));
    let vu = pid.clone();
    let debut = Instant::now();
    let e = a
        .telecharger(
            ID,
            &mut |x| {
                if x.fait > 0 && *vu.lock() == 0 {
                    *vu.lock() = a.pid_enfant().unwrap();
                    let etat = Command::new("kill")
                        .args(["-STOP", &vu.lock().to_string()])
                        .status();
                    assert!(etat.unwrap().success());
                }
            },
            &jamais(),
        )
        .unwrap_err();
    assert_eq!(e.code, Code::SteamIndisponible);
    assert!(debut.elapsed() < Duration::from_secs(8));
    let pid = *pid.lock();
    attendre("enfant figé arrêté", || !existe(pid));
    assert!(a.detail(ID).is_ok());
}

fn telechargement_annule() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("contenu v1", 400));
    let annulation = jamais();
    let copie = annulation.clone();
    let debut = Instant::now();
    let e = a
        .telecharger(ID, &mut |_| copie.annuler(), &annulation)
        .unwrap_err();
    assert_eq!(e.code, Code::Annule);
    assert!(debut.elapsed() < Duration::from_secs(2));
    assert!(a.detail(ID).is_ok());
}

fn steam_ferme_puis_revient() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("v2", 30));
    let fermeture = Effet::FermerSteam(Some(ms(300)));
    a.programmer(Panne::nouvelle(Operation::Publier, 5, fermeture));
    let mut pause = false;
    let p = publier_avec_reprises(
        &a,
        &l.envoi("v2"),
        &Politique::courte(),
        &jamais(),
        &mut |e| {
            pause |= matches!(e, Etape::EnPause(ref e) if e.code == Code::SteamFerme);
        },
    )
    .unwrap();
    assert!(pause);
    assert_eq!((p.essais, l.versions()), (2, 2));
}

fn application(dossier: &Path) {
    let consigne = std::fs::read_to_string(dossier.join("consigne")).unwrap();
    let simulation = match consigne.as_str() {
        "envoi" => lent("v2", 150),
        "preparation" => Reglages {
            delai_lecture: ms(1_200),
            ..Reglages::default()
        },
        autre => panic!("{autre}"),
    };
    let a =
        AtelierSepare::demonstration(&dossier.join("w"), reglages(dossier), simulation).unwrap();
    let _ = a.publier(&envoi(dossier, "v2", None), &mut |x| {
        std::fs::write(dossier.join("pid"), a.pid_enfant().unwrap().to_string()).unwrap();
        if x.phase == PhaseSteam::Envoi && x.fait > 0 {
            std::fs::write(dossier.join("parti"), b"").unwrap();
        }
    });
    std::fs::write(dossier.join("fini"), b"").unwrap();
}

fn tuer_l_application(l: &Lieu, consigne: &str, signe: &str) -> u32 {
    let d = l.dossier.path();
    std::fs::write(d.join("consigne"), consigne).unwrap();
    let mut application: Child = Command::new(std::env::current_exe().unwrap())
        .arg("--application")
        .arg(d)
        .spawn()
        .unwrap();
    attendre(signe, || std::fs::read_to_string(d.join(signe)).is_ok());
    let mut pid = None;
    attendre("numéro de l'enfant", || {
        pid = std::fs::read_to_string(d.join("pid"))
            .ok()
            .and_then(|t| t.parse().ok());
        pid.is_some()
    });
    application.kill().unwrap();
    application.wait().unwrap();
    assert!(!d.join("fini").exists(), "tuée avant la fin");
    pid.unwrap()
}

fn application_morte_pendant_un_envoi() {
    let l = Lieu::nouveau();
    let pid = tuer_l_application(&l, "envoi", "parti");

    let a = l.atelier(Reglages::default());
    let rendus = a.comptes_rendus();
    assert_eq!(rendus.len(), 1);
    assert_eq!(rendus[0].suite, Suite::EnCours);
    let e = a.publier(&l.envoi("v2-bis"), &mut |_| {}).unwrap_err();
    assert_eq!((e.code, e.incertain), (Code::SteamVerrou, false));

    attendre("fin de l'envoi", || {
        a.comptes_rendus()[0].suite != Suite::EnCours
    });
    let rendu = a.comptes_rendus().remove(0);
    let Suite::Fini(resultat) = &rendu.suite else {
        panic!("{rendu:?}")
    };
    let p = resultat.as_ref().as_ref().unwrap();
    assert_eq!(p.confirmation, Confirmation::Confirmee);
    let separe::Demandee::Publication(envoi) = &rendu.demandee else {
        panic!()
    };
    assert_eq!((envoi.id, envoi.note.as_str()), (ID, "Tenues corrigées"));
    assert_eq!(a.detail(ID).unwrap().maj_le, p.maj_le.unwrap());
    assert_eq!(l.versions(), 2);
    rendu.effacer();
    assert!(a.comptes_rendus().is_empty());
    attendre("fin de l'enfant seul", || !existe(pid));
}

fn application_morte_avant_l_envoi() {
    let l = Lieu::nouveau();
    let pid = tuer_l_application(&l, "preparation", "pid");
    attendre("fin de l'enfant seul", || !existe(pid));
    assert!(comptes_rendus(&l.travail()).is_empty());
    assert_eq!(
        l.versions(),
        1,
        "rien n'est parti après la mort de l'application"
    );
}

fn application_et_enfant_morts() {
    let l = Lieu::nouveau();
    let pid = tuer_l_application(&l, "envoi", "parti");
    tuer(pid);
    attendre("enfant mort", || !existe(pid));
    let a = l.atelier(Reglages::default());
    attendre("verrou rendu", || {
        a.comptes_rendus()[0].suite != Suite::EnCours
    });
    let rendus = a.comptes_rendus();
    assert_eq!((rendus.len(), &rendus[0].suite), (1, &Suite::Perdu));
    let separe::Demandee::Publication(envoi) = rendus[0].demandee.clone() else {
        panic!()
    };
    let p = publier(
        &a,
        &Envoi {
            maj_le_attendue: Some(l.base),
            ..envoi
        },
    )
    .unwrap();
    assert_eq!((p.confirmation, l.versions()), (Confirmation::Confirmee, 2));
}

fn enfant_sans_application() {
    let l = Lieu::nouveau();
    let lancer = |entree: &[u8]| {
        let mut enfant = Command::new(std::env::current_exe().unwrap())
            .arg("--steam-demo")
            .arg(l.dossier.path().join("w"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        enfant.stdin.take().unwrap().write_all(entree).unwrap();
        String::from_utf8(enfant.wait_with_output().unwrap().stdout).unwrap()
    };
    let debut = Instant::now();
    assert!(lancer(b"").contains("refus"));
    assert!(lancer(b"n'importe quoi\n").contains("refus"));
    let ancien = br#"{"bonjour":{"protocole":999,"travail":"","delais":null}}"#;
    assert!(lancer(ancien).contains("refus"));
    assert!(debut.elapsed() < Duration::from_secs(5));
}

fn numero_garde_si_tout_s_arrete() {
    let l = Lieu::nouveau();
    let a = l.atelier(lent("Boss", 200));
    let e = envoi(l.dossier.path(), "Boss", None);
    let creation = Creation {
        genre: "tool".into(),
        titre: "Boss".into(),
        visibilite: Visibilite::Moi,
        image: None,
        dossier: e.dossier,
        note: e.note,
        metadonnees: e.metadonnees,
        item: None,
    };
    std::thread::scope(|s| {
        s.spawn(|| a.creer(&creation, &mut |_| {}));
        attendre("numéro écrit", || {
            comptes_rendus(&l.travail())
                .iter()
                .any(|c| c.item.is_some())
        });
        let rendu = comptes_rendus(&l.travail()).remove(0);
        let item = l.monde().item(rendu.item.unwrap()).unwrap();
        assert!(item.versions.is_empty());
        tuer(a.pid_enfant().unwrap());
    });
}

struct EnfantSeul {
    processus: Child,
    lignes: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl EnfantSeul {
    fn lancer(arguments: &[&std::ffi::OsStr], travail: &Path, lecture: bool) -> Self {
        Self::lancer_pour(std::process::id(), arguments, travail, lecture, None)
    }

    fn lancer_pour(
        parent: u32,
        arguments: &[&std::ffi::OsStr],
        travail: &Path,
        lecture: bool,
        reglages: Option<Reglages>,
    ) -> Self {
        let simulation = reglages.map(
            |reglages| serde_json::json!({ "compte": LINA, "reglages": reglages, "pannes": [] }),
        );
        let mut processus = Command::new(std::env::current_exe().unwrap())
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lignes = BufReader::new(processus.stdout.take().unwrap()).lines();
        let mut enfant = EnfantSeul { processus, lignes };
        enfant.dire(serde_json::json!({ "bonjour": {
            "protocole": 6,
            "parent": parent,
            "travail": travail,
            "delais": Delais::courts(),
            "battement": Duration::from_millis(50),
            "lecture": lecture,
            "simulation": simulation,
        }}));
        enfant
    }

    fn dire(&mut self, message: serde_json::Value) {
        let entree = self.processus.stdin.as_mut().unwrap();
        writeln!(entree, "{message}").unwrap();
        entree.flush().unwrap();
    }

    fn demander(&mut self, n: u64, question: serde_json::Value) -> serde_json::Value {
        self.dire(serde_json::json!({ "appel": { "n": n, "question": question } }));
        loop {
            let ligne = self.lignes.next().expect("l'enfant répond").unwrap();
            let Ok(message) = serde_json::from_str::<serde_json::Value>(&ligne) else {
                continue;
            };
            assert!(message.get("refus").is_none(), "{message}");
            assert!(message.get("avancement").is_none(), "{message}");
            if message["fin"]["n"] == n {
                return message["fin"]["resultat"].clone();
            }
        }
    }
}

impl EnfantSeul {
    fn attendre_la_fin(&mut self, delai: Duration) -> Duration {
        let debut = Instant::now();
        while self.processus.try_wait().unwrap().is_none() {
            assert!(debut.elapsed() < delai, "l'enfant est toujours là");
            std::thread::sleep(ms(20));
        }
        debut.elapsed()
    }
}

impl Drop for EnfantSeul {
    fn drop(&mut self) {
        let _ = self.processus.kill();
        let _ = self.processus.wait();
    }
}

fn ecritures(dossier: &Path, base: u64) -> Vec<serde_json::Value> {
    let e = envoi(dossier, "v2", Some(base));
    let creation = Creation {
        genre: "tool".into(),
        titre: "Boss".into(),
        visibilite: Visibilite::Public,
        image: None,
        dossier: e.dossier.clone(),
        note: String::new(),
        metadonnees: "{}".into(),
        item: None,
    };
    let garde = Creation {
        item: Some(ID),
        ..creation.clone()
    };
    vec![
        serde_json::json!({ "publier": { "cle": "a", "envoi": e } }),
        serde_json::json!({ "creer": { "cle": "b", "creation": creation } }),
        serde_json::json!({ "creer": { "cle": "c", "creation": garde } }),
        serde_json::json!({ "modifier": Modification {
            id: ID,
            titre: Some("Autre".into()),
            ..Modification::default()
        } }),
    ]
}

fn lecture_refusee_par_l_enfant() {
    let l = Lieu::nouveau();
    let monde = l.dossier.path().join("w");
    let arguments = ["--steam-demo".as_ref(), monde.as_os_str()];
    let numeros = l.monde().numeros();
    let mut enfant = EnfantSeul::lancer(&arguments, &l.travail(), true);
    for (n, question) in ecritures(l.dossier.path(), l.base).into_iter().enumerate() {
        let fin = enfant.demander(n as u64, question);
        assert_eq!(fin["erreur"]["code"], "mode_lecture", "{fin}");
        assert_eq!(fin["erreur"]["incertain"], false);
    }
    assert_eq!((l.versions(), l.monde().numeros()), (1, numeros.clone()));
    assert!(comptes_rendus(&l.travail()).is_empty());
    let fin = enfant.demander(10, serde_json::json!({ "details": [ID] }));
    assert_eq!(fin["ok"]["details"][0]["titre"], "Sons");
    assert!(enfant.demander(11, serde_json::json!("mes_items"))["ok"].is_object());
    drop(enfant);

    let mut enfant = EnfantSeul::lancer(&arguments, &l.travail(), false);
    let question = ecritures(l.dossier.path(), l.base).remove(0);
    enfant.dire(serde_json::json!({ "appel": { "n": 1, "question": question } }));
    attendre("version en ligne", || l.versions() == 2);
}

fn lecture_refusee_sans_steam() {
    let l = Lieu::nouveau();
    let mut enfant = EnfantSeul::lancer(&["--steam".as_ref()], &l.travail(), true);
    for (n, question) in ecritures(l.dossier.path(), l.base).into_iter().enumerate() {
        let fin = enfant.demander(n as u64, question);
        assert_eq!(fin["erreur"]["code"], "mode_lecture", "{fin}");
    }
}

fn lecture_a_travers_l_atelier() {
    let l = Lieu::nouveau();
    let reglages = ReglagesSepares {
        lecture: true,
        ..reglages(l.dossier.path())
    };
    let a = l.atelier_avec(reglages, Reglages::default());
    let e = publier_avec_reprises(
        &a,
        &l.envoi("v2"),
        &Politique::courte(),
        &jamais(),
        &mut |_| {},
    )
    .unwrap_err();
    assert_eq!(
        (e.code, e.essais, e.incertain),
        (Code::ModeLecture, 1, false)
    );
    tuer(a.pid_enfant().unwrap());
    attendre("enfant arrêté", || a.pid_enfant().is_none());
    assert_eq!(
        publier(&a, &l.envoi("v3")).unwrap_err().code,
        Code::ModeLecture
    );
    assert!(a.telecharger(ID, &mut |_| {}, &jamais()).is_ok());
    assert_eq!(l.versions(), 1);
}

fn dormeur() -> Child {
    Command::new(std::env::current_exe().unwrap())
        .arg("--dormeur")
        .spawn()
        .unwrap()
}

fn enfant_part_avec_son_parent() {
    let l = Lieu::nouveau();
    let monde = l.dossier.path().join("w");
    let arguments = ["--steam-demo".as_ref(), monde.as_os_str()];
    let mut parent = dormeur();
    let mut enfant = EnfantSeul::lancer_pour(parent.id(), &arguments, &l.travail(), false, None);
    enfant.demander(1, serde_json::json!("mes_items"));
    std::thread::sleep(ms(600));
    assert!(enfant.processus.try_wait().unwrap().is_none());
    parent.kill().unwrap();
    parent.wait().unwrap();
    enfant.attendre_la_fin(Duration::from_secs(4));
}

fn enfant_finit_l_envoi_sans_son_parent() {
    let l = Lieu::nouveau();
    let monde = l.dossier.path().join("w");
    let arguments = ["--steam-demo".as_ref(), monde.as_os_str()];
    let mut parent = dormeur();
    let mut enfant = EnfantSeul::lancer_pour(
        parent.id(),
        &arguments,
        &l.travail(),
        false,
        Some(lent("v2", 150)),
    );
    let question = ecritures(l.dossier.path(), l.base).remove(0);
    enfant.dire(serde_json::json!({ "appel": { "n": 1, "question": question } }));
    let parti = enfant.lignes.by_ref().map_while(Result::ok).any(|ligne| {
        serde_json::from_str::<serde_json::Value>(&ligne).is_ok_and(|m| {
            m["avancement"]["avancement"]["phase"] == "envoi"
                && m["avancement"]["avancement"]["fait"].as_u64() > Some(0)
        })
    });
    assert!(parti);
    parent.kill().unwrap();
    parent.wait().unwrap();
    assert_eq!(l.versions(), 1);
    enfant.attendre_la_fin(Duration::from_secs(10));
    assert_eq!(l.versions(), 2);
    let rendus = comptes_rendus(&l.travail());
    assert!(matches!(&rendus[0].suite, Suite::Fini(r) if r.is_ok()));
}

fn steam_ne_rend_pas_la_main() {
    let l = Lieu::nouveau();
    let monde = l.dossier.path().join("w");
    let arguments = ["--steam-demo".as_ref(), monde.as_os_str()];
    let bloque = Reglages {
        fermeture_bloquee: true,
        ..Reglages::default()
    };
    let pid = std::process::id();
    let mut enfant = EnfantSeul::lancer_pour(pid, &arguments, &l.travail(), false, Some(bloque));
    enfant.demander(1, serde_json::json!("mes_items"));
    drop(enfant.processus.stdin.take());
    let duree = enfant.attendre_la_fin(Duration::from_secs(9));
    assert!(
        duree > Duration::from_secs(4),
        "Steam a eu le temps : {duree:?}"
    );
}
