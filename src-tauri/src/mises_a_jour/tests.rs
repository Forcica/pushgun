use super::bascule::LISTE;
use super::*;
use crate::relais::DLL;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use minisign::KeyPair;
use serde_json::json;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::async_runtime::block_on;
use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};
use tauri::App;
use tempfile::TempDir;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

const ICI: &str = "0.5.0";
const FICHE: &str = "/quelqu-un/outil/releases/latest/download/latest.json";

pub fn archive(autour: &str, fichiers: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (nom, octets) in fichiers {
        let options = SimpleFileOptions::default();
        zip.start_file(format!("{autour}{nom}"), options).unwrap();
        zip.write_all(octets).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn version_publiee(version: &str, programme: &[u8]) -> Vec<(String, Vec<u8>)> {
    let texte = |debut: &str| format!("{debut} {version}").into_bytes();
    let mut fichiers = vec![
        (
            format!("Outil{}", std::env::consts::EXE_SUFFIX),
            programme.to_vec(),
        ),
        (DLL[0].to_owned(), texte("dll")),
        ("LICENSE.txt".to_owned(), b"GPL".to_vec()),
        ("LISEZ-MOI.txt".to_owned(), texte("lisez")),
    ];
    let contenus: HashMap<&str, (usize, u32)> = fichiers
        .iter()
        .map(|(nom, o)| (nom.as_str(), (o.len(), crc32fast::hash(o))))
        .collect();
    let liste = json!({ "fichiers": contenus }).to_string();
    fichiers.push((LISTE.to_owned(), liste.into_bytes()));
    fichiers
}

pub fn emballer(version: &[(String, Vec<u8>)]) -> Vec<u8> {
    let fichiers: Vec<_> = version
        .iter()
        .map(|(n, o)| (n.as_str(), o.as_slice()))
        .collect();
    archive("outil/", &fichiers)
}

#[derive(Clone)]
struct Page {
    corps: Vec<u8>,
    taille: usize,
}

struct FauxGitHub {
    adresse: String,
    pages: Arc<Mutex<HashMap<String, Page>>>,
    demandes: Arc<Mutex<Vec<String>>>,
}

impl FauxGitHub {
    fn ouvrir() -> Self {
        let ecoute = TcpListener::bind("127.0.0.1:0").unwrap();
        let adresse = format!("http://{}", ecoute.local_addr().unwrap());
        let pages = Arc::new(Mutex::new(HashMap::<String, Page>::new()));
        let demandes = Arc::new(Mutex::new(Vec::new()));
        let (servies, notees) = (pages.clone(), demandes.clone());
        std::thread::spawn(move || {
            for mut client in ecoute.incoming().flatten() {
                let mut lignes = BufReader::new(client.try_clone().unwrap()).lines();
                let premiere = lignes.next().unwrap().unwrap();
                while lignes
                    .next()
                    .is_some_and(|l| l.is_ok_and(|l| !l.is_empty()))
                {}
                let chemin = premiere.split(' ').nth(1).unwrap().to_owned();
                let page = servies.lock().get(&chemin).cloned();
                notees.lock().push(chemin);
                let (etat, page) = match page {
                    Some(page) => ("200 OK", page),
                    None => ("404 Not Found", page_entiere(b"")),
                };
                let taille = page.taille;
                let tete = format!(
                    "HTTP/1.1 {etat}\r\nContent-Length: {taille}\r\nConnection: close\r\n\r\n"
                );
                let _ = client.write_all(tete.as_bytes());
                let _ = client.write_all(&page.corps);
            }
        });
        FauxGitHub {
            adresse,
            pages,
            demandes,
        }
    }

    fn poser(&self, chemin: &str, page: Page) {
        self.pages.lock().insert(chemin.to_owned(), page);
    }

    fn publier(&self, annoncee: &str, signature: &str, page: Page) {
        let url = format!("{}/installeur.exe", self.adresse);
        let fiche = json!({
            "version": annoncee,
            "notes": "Plus rapide.",
            "pub_date": "2027-01-02T03:04:05Z",
            "platforms": {
                "windows-x86_64": { "signature": signature, "url": url },
                "windows-x86_64-portable": { "signature": signature, "url": url },
            },
        });
        self.poser(FICHE, page_entiere(fiche.to_string().as_bytes()));
        self.poser("/installeur.exe", page);
    }

    fn telechargements(&self) -> usize {
        let demandes = self.demandes.lock();
        demandes.iter().filter(|c| *c == "/installeur.exe").count()
    }
}

fn page_entiere(corps: &[u8]) -> Page {
    Page {
        corps: corps.to_vec(),
        taille: corps.len(),
    }
}

fn cles() -> KeyPair {
    KeyPair::generate_unencrypted_keypair().unwrap()
}

fn signer(cles: &KeyPair, octets: &[u8], version: Option<&str>) -> String {
    let version = version
        .map(|v| format!("\tversion:{v}"))
        .unwrap_or_default();
    let note = format!("timestamp:1700000000\tfile:installeur.exe{version}");
    let signature = minisign::sign(None, &cles.sk, octets, Some(&note), Some("essai")).unwrap();
    STANDARD.encode(signature.into_string())
}

#[derive(Default)]
struct FauxOutil {
    dits: Mutex<Vec<MiseAJour>>,
    gestes: Mutex<Vec<&'static str>>,
    installes: Mutex<Vec<Vec<u8>>>,
    occupe: AtomicBool,
    occupe_ensuite: AtomicBool,
    ne_cherche_pas: AtomicBool,
}

impl Outil for FauxOutil {
    fn dire(&self, etat: &MiseAJour) {
        self.dits.lock().push(etat.clone());
    }
    fn cherche_seul(&self) -> bool {
        !self.ne_cherche_pas.load(Ordering::SeqCst)
    }
    fn verifier_le_calme(&self) -> Resultat<()> {
        match self.occupe.load(Ordering::SeqCst) {
            true => Err(Erreur::simple("maj_travail")),
            false => Ok(()),
        }
    }
    fn se_retirer(&self) -> Resultat<()> {
        if self.occupe_ensuite.load(Ordering::SeqCst) {
            return Err(Erreur::simple("maj_travail"));
        }
        self.gestes.lock().push("retire");
        self.verifier_le_calme()
    }
    fn revenir(&self) {
        self.gestes.lock().push("revenu");
    }
    fn installer(&self, _: &Update, octets: &[u8]) -> Error {
        self.gestes.lock().push("installe");
        self.installes.lock().push(octets.to_vec());
        Error::UnsupportedOs
    }
    fn se_lance(&self, _: &Path) -> bool {
        true
    }
    fn rouvrir(&self) {
        self.gestes.lock().push("rouvert");
    }
    fn ouvrir_la_page(&self, page: &str) {
        assert!(page.ends_with("/quelqu-un/outil/releases/latest"));
        self.gestes.lock().push("page");
    }
    fn noter(&self, _: String) {}
}

struct Scene {
    github: FauxGitHub,
    donnees: TempDir,
    outil: Arc<FauxOutil>,
    cles: KeyPair,
}

impl Scene {
    fn nouvelle() -> Self {
        Scene {
            github: FauxGitHub::ouvrir(),
            donnees: tempfile::tempdir().unwrap(),
            outil: Arc::default(),
            cles: cles(),
        }
    }

    fn avec(version: &str, octets: &[u8]) -> Self {
        let scene = Scene::nouvelle();
        let signature = signer(&scene.cles, octets, Some(version));
        let page = page_entiere(octets);
        scene.github.publier(version, &signature, page);
        scene
    }

    fn application(&self) -> (App<MockRuntime>, Source) {
        let mut contexte = mock_context(noop_assets());
        contexte.package_info_mut().version = ICI.parse().unwrap();
        let cle = self.cles.pk.to_box().unwrap().into_string();
        let regles = json!({
            "depot": format!("{}/quelqu-un/outil/", self.github.adresse),
            "pubkey": STANDARD.encode(cle),
            "requireSignedVersion": regle("requireSignedVersion"),
        });
        let config = contexte.config_mut();
        config.plugins.0.insert("updater".to_owned(), regles);
        let source = Source::de(config).unwrap();
        let application = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .build(contexte)
            .unwrap();
        (application, source)
    }

    fn ouvrir_en(&self, place: Option<Place>) -> Arc<MisesAJour> {
        let (application, source) = self.application();
        let outil = self.outil.clone();
        let donnees = self.donnees.path();
        MisesAJour::ouvrir(application.handle(), source, outil, donnees, place).unwrap()
    }

    fn ouvrir(&self) -> Arc<MisesAJour> {
        self.ouvrir_en(None)
    }

    fn rien_n_est_installe(&self) {
        assert!(self.outil.installes.lock().is_empty());
        assert!(!self.donnees.path().join(FICHIER).exists());
    }
}

fn regle(cle: &str) -> serde_json::Value {
    let config = include_str!("../../tauri.conf.json");
    let config: serde_json::Value = serde_json::from_str(config).unwrap();
    config["plugins"]["updater"][cle].clone()
}

#[test]
fn les_reglages_du_depot() {
    assert_eq!(regle("requireSignedVersion"), true);
    for dangereux in [
        "allowDowngrades",
        "dangerousInsecureTransportProtocol",
        "dangerousAcceptInvalidCerts",
        "dangerousAcceptInvalidHostnames",
    ] {
        assert!(regle(dangereux).is_null(), "{dangereux}");
    }
    let (depot, cle) = (regle("depot"), regle("pubkey"));
    let (depot, cle) = (depot.as_str().unwrap(), cle.as_str().unwrap());
    assert!(depot.starts_with("https://github.com/"), "{depot}");
    if !cle.is_empty() {
        let cle = String::from_utf8(STANDARD.decode(cle).unwrap()).unwrap();
        minisign::PublicKeyBox::from_string(&cle).unwrap();
        assert!(!cle.contains("secret"), "c'est la clé privée");
    }
}

#[test]
fn sans_adresse_ou_sans_cle_rien_n_existe() {
    let mut config = mock_context::<MockRuntime, _>(noop_assets())
        .config_mut()
        .clone();
    assert_eq!(Source::de(&config), None);
    for (depot, cle) in [("", ""), ("https://a/b", " "), ("", "abc")] {
        let regles = json!({ "depot": depot, "pubkey": cle });
        config.plugins.0.insert("updater".to_owned(), regles);
        assert_eq!(Source::de(&config), None);
    }
    let regles = json!({ "depot": "https://a/b/", "pubkey": "abc" });
    config.plugins.0.insert("updater".to_owned(), regles);
    let source = Source::de(&config).unwrap();
    assert_eq!(source.page(), "https://a/b/releases/latest");
}

#[test]
fn une_bonne_mise_a_jour_va_jusqu_a_l_installeur() {
    let octets = vec![7u8; 400_000];
    let scene = Scene::avec("0.6.0", &octets);
    let mises = scene.ouvrir();
    assert_eq!(mises.etat().phase, PhaseMaj::Rien);
    let vue = block_on(mises.chercher()).unwrap();
    assert_eq!(vue.phase, PhaseMaj::Disponible);
    assert_eq!(vue.version.as_deref(), Some("0.6.0"));
    assert_eq!(vue.notes.as_deref(), Some("Plus rapide."));
    assert_eq!(vue.date, Some(1_798_859_045));
    assert_eq!(scene.github.telechargements(), 0, "rien sans un clic");
    scene.rien_n_est_installe();

    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, "maj_ratee");
    assert_eq!(*scene.outil.installes.lock(), [octets]);
    assert_eq!(
        *scene.outil.gestes.lock(),
        ["retire", "installe", "rouvert"]
    );
    let dits = scene.outil.dits.lock();
    let mut phases: Vec<PhaseMaj> = dits.iter().map(|e| e.phase).collect();
    phases.dedup();
    assert_eq!(
        phases,
        [
            PhaseMaj::Recherche,
            PhaseMaj::Disponible,
            PhaseMaj::Telechargement,
            PhaseMaj::Installation,
            PhaseMaj::Disponible
        ]
    );
    assert!(dits
        .iter()
        .any(|e| e.fait == 400_000 && e.total == Some(400_000)));
    assert!(scene.donnees.path().join(FICHIER).exists());
}

#[test]
fn recherche_coupee_aucune_connexion_sans_un_clic() {
    let scene = Scene::avec("0.6.0", b"MZ");
    let mises = scene.ouvrir();
    let demandes = || scene.github.demandes.lock().len();
    scene.outil.ne_cherche_pas.store(true, Ordering::SeqCst);
    mises.chercher_seul();
    assert_eq!((demandes(), mises.etat().phase), (0, PhaseMaj::Rien));
    block_on(mises.chercher()).unwrap();
    assert_eq!((demandes(), mises.etat().phase), (1, PhaseMaj::Disponible));
    scene.outil.ne_cherche_pas.store(false, Ordering::SeqCst);
    mises.chercher_seul();
    assert_eq!(demandes(), 2);
}

#[test]
fn l_ouverture_suivante_dit_si_c_est_fait() {
    let scene = Scene::nouvelle();
    let marque = |version: &str| {
        let marque = Marque {
            version: version.to_owned(),
        };
        stockage::ecrire(&scene.donnees.path().join(FICHIER), &marque).unwrap();
        scene.ouvrir().etat()
    };
    let faite = marque(ICI);
    assert_eq!((faite.faite.as_deref(), faite.ratee), (Some(ICI), None));
    let ratee = marque("0.6.0");
    assert_eq!(ratee.faite, None);
    assert_eq!(ratee.ratee.unwrap().code, "maj_ratee");
    let ensuite = scene.ouvrir().etat();
    assert_eq!(
        (ensuite.faite, ensuite.ratee),
        (None, None),
        "une seule fois"
    );
}

fn refusee(scene: &Scene, code: &str) -> Erreur {
    let mises = scene.ouvrir();
    assert_eq!(
        block_on(mises.chercher()).unwrap().phase,
        PhaseMaj::Disponible
    );
    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, code, "{e}");
    scene.rien_n_est_installe();
    assert!(scene.outil.gestes.lock().is_empty(), "l'outil reste ouvert");
    assert_eq!(mises.etat().phase, PhaseMaj::Disponible);
    e
}

#[test]
fn une_fausse_signature_est_refusee() {
    let scene = Scene::nouvelle();
    let signature = signer(&cles(), b"MZ faux", Some("0.6.0"));
    scene
        .github
        .publier("0.6.0", &signature, page_entiere(b"MZ faux"));
    refusee(&scene, "maj_refusee");

    let signature = signer(&scene.cles, b"MZ vrai", Some("0.6.0"));
    scene
        .github
        .publier("0.6.0", &signature, page_entiere(b"MZ faux"));
    refusee(&scene, "maj_refusee");

    scene
        .github
        .publier("0.6.0", "pas une signature", page_entiere(b"MZ faux"));
    refusee(&scene, "maj_refusee");
}

#[test]
fn un_fichier_coupe_est_refuse() {
    let scene = Scene::nouvelle();
    let octets = vec![3u8; 50_000];
    let signature = signer(&scene.cles, &octets, Some("0.6.0"));
    let coupe = Page {
        corps: octets[..20_000].to_vec(),
        taille: octets.len(),
    };
    scene.github.publier("0.6.0", &signature, coupe);
    refusee(&scene, "maj_coupee");
    let court = page_entiere(&octets[..20_000]);
    scene.github.publier("0.6.0", &signature, court);
    refusee(&scene, "maj_refusee");
}

#[test]
fn une_version_plus_ancienne_est_refusee() {
    for ancienne in ["0.4.9", ICI] {
        let scene = Scene::avec(ancienne, b"MZ vieux");
        let mises = scene.ouvrir();
        let vue = block_on(mises.chercher()).unwrap();
        assert_eq!((vue.phase, vue.version), (PhaseMaj::AJour, None));
        assert!(block_on(mises.installer()).is_err());
        assert_eq!(scene.github.telechargements(), 0);
        scene.rien_n_est_installe();
    }
    let scene = Scene::nouvelle();
    let signature = signer(&scene.cles, b"MZ vieux", Some("0.4.0"));
    scene
        .github
        .publier("9.9.9", &signature, page_entiere(b"MZ vieux"));
    let e = refusee(&scene, "maj_ancienne");
    assert_eq!(e.valeurs["version"], "0.4.0".into());
    let signature = signer(&scene.cles, b"MZ vieux", None);
    scene
        .github
        .publier("9.9.9", &signature, page_entiere(b"MZ vieux"));
    refusee(&scene, "maj_refusee");
}

#[test]
fn jamais_pendant_un_travail() {
    let scene = Scene::avec("0.6.0", b"MZ neuf");
    let mises = scene.ouvrir();
    block_on(mises.chercher()).unwrap();
    scene.outil.occupe.store(true, Ordering::SeqCst);
    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, "maj_travail");
    assert_eq!(scene.github.telechargements(), 0);
    scene.outil.occupe.store(false, Ordering::SeqCst);

    scene.outil.occupe_ensuite.store(true, Ordering::SeqCst);
    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, "maj_travail");
    scene.rien_n_est_installe();
    assert_eq!(mises.etat().phase, PhaseMaj::Disponible);

    block_on(mises.chercher()).unwrap();
    scene.outil.occupe_ensuite.store(false, Ordering::SeqCst);
    let _ = block_on(mises.installer());
    assert_eq!(scene.outil.installes.lock().len(), 1);
    assert_eq!(scene.github.telechargements(), 1);
}

fn portable(scene: &Scene) -> (PathBuf, Arc<MisesAJour>) {
    let dossier = scene.donnees.path().join("portable");
    std::fs::create_dir(&dossier).unwrap();
    for (nom, octets) in version_publiee(ICI, b"MZ 0.5.0") {
        std::fs::write(dossier.join(nom), octets).unwrap();
    }
    std::fs::write(dossier.join("mes notes.txt"), b"a moi").unwrap();
    let programme = dossier.join(format!("Outil{}", std::env::consts::EXE_SUFFIX));
    let mises = scene.ouvrir_en(Place::de(&programme, "Outil"));
    (programme, mises)
}

#[test]
fn la_version_portable_se_remplace_en_un_clic() {
    let scene = Scene::avec("0.6.0", &emballer(&version_publiee("0.6.0", b"MZ 0.6.0")));
    let (programme, mises) = portable(&scene);
    assert!(block_on(mises.chercher()).unwrap().portable);
    assert_eq!(std::fs::read(&programme).unwrap(), b"MZ 0.5.0");
    scene.outil.occupe_ensuite.store(true, Ordering::SeqCst);
    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, "maj_travail");
    assert_eq!(std::fs::read(&programme).unwrap(), b"MZ 0.5.0");
    assert_eq!(
        std::fs::read_dir(programme.parent().unwrap())
            .unwrap()
            .count(),
        6
    );

    scene.outil.occupe_ensuite.store(false, Ordering::SeqCst);
    block_on(mises.installer()).unwrap();
    assert_eq!(*scene.outil.gestes.lock(), ["retire", "rouvert"]);
    assert_eq!(std::fs::read(&programme).unwrap(), b"MZ 0.6.0");
    let notes = programme.with_file_name("mes notes.txt");
    assert_eq!(std::fs::read(notes).unwrap(), b"a moi");
    assert_eq!(scene.github.telechargements(), 1);
    assert!(scene.outil.installes.lock().is_empty());
    assert!(scene.donnees.path().join(FICHIER).exists());
}

#[test]
fn rien_n_est_range_pendant_une_installation() {
    let scene = Scene::nouvelle();
    let (programme, mises) = portable(&scene);
    let preparee = programme.with_file_name("Outil 0.6.0");
    std::fs::create_dir(&preparee).unwrap();
    let marque = r#"{"version":"0.6.0","programme":"Outil","fichiers":[],"commencee":false}"#;
    std::fs::write(preparee.join("bascule.json"), marque).unwrap();
    for phase in [PhaseMaj::Telechargement, PhaseMaj::Installation] {
        mises.etat.lock().phase = phase;
        mises.ranger();
        assert!(preparee.exists(), "{phase:?}");
    }
    mises.etat.lock().phase = PhaseMaj::Disponible;
    mises.ranger();
    assert!(!preparee.exists());
}

#[test]
fn une_archive_mal_signee_ne_touche_pas_au_dossier() {
    let scene = Scene::nouvelle();
    let archive = emballer(&version_publiee("0.6.0", b"MZ 0.6.0"));
    let signature = signer(&cles(), &archive, Some("0.6.0"));
    scene
        .github
        .publier("0.6.0", &signature, page_entiere(&archive));
    let (programme, mises) = portable(&scene);
    block_on(mises.chercher()).unwrap();
    let e = block_on(mises.installer()).unwrap_err();
    assert_eq!(e.code, "maj_refusee");
    assert_eq!(std::fs::read(&programme).unwrap(), b"MZ 0.5.0");
    assert_eq!(
        std::fs::read_dir(programme.parent().unwrap())
            .unwrap()
            .count(),
        6
    );
    scene.rien_n_est_installe();
}

#[test]
fn un_dossier_disparu_refuse_avant_de_telecharger() {
    let scene = Scene::avec("0.6.0", b"archive");
    let (programme, mises) = portable(&scene);
    block_on(mises.chercher()).unwrap();
    std::fs::remove_dir_all(programme.parent().unwrap()).unwrap();
    std::fs::write(programme.parent().unwrap(), b"plus un dossier").unwrap();
    assert!(block_on(mises.installer()).is_err());
    assert_eq!(scene.github.telechargements(), 0);
    assert_eq!(mises.etat().phase, PhaseMaj::Disponible);
}

#[test]
fn sans_reponse_l_etat_d_avant_revient() {
    let scene = Scene::avec("0.6.0", b"MZ neuf");
    let mises = scene.ouvrir();
    block_on(mises.chercher()).unwrap();
    for panne in [
        b"" as &[u8],
        b"<html>",
        b"{\"version\":\"0.7.0\",\"platforms\":{}}",
    ] {
        scene.github.poser(FICHE, page_entiere(panne));
        let e = block_on(mises.chercher()).unwrap_err();
        assert_eq!(e.code, "maj_introuvable");
        let vue = mises.etat();
        assert_eq!(vue.phase, PhaseMaj::Disponible);
        assert_eq!(vue.version.as_deref(), Some("0.6.0"));
    }
    scene.github.pages.lock().clear();
    assert!(block_on(mises.chercher()).is_err());
}
