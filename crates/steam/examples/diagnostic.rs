use std::io::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use steam::separe::ReglagesSepares;
use steam::*;

const PETIT: u64 = 60 * 1000 * 1000;
const COMPTE_RENDU: &str = "steam-report.txt";
const TOUT_MONTRER: &str = "--show-names";

#[derive(Default)]
struct Rapport {
    texte: String,
    masque: Masque,
}

impl Rapport {
    fn dire(&mut self, ligne: impl AsRef<str>) {
        let ligne = self.masque.appliquer(ligne.as_ref());
        println!("{ligne}");
        self.texte.push_str(&ligne);
        self.texte.push('\n');
    }
    fn titre(&mut self, titre: &str) {
        self.dire(format!("\n=== {titre}"));
    }
    fn erreur(&mut self, e: &ErreurSteam) {
        self.dire(format!("  FAILED: {e}"));
    }
    fn mesurer<T>(&mut self, quoi: &str, f: impl FnOnce() -> Resultat<T>) -> Option<T> {
        let debut = Instant::now();
        let resultat = f();
        self.dire(format!("{quoi}: {:.1} s", debut.elapsed().as_secs_f32()));
        resultat.map_err(|e| self.erreur(&e)).ok()
    }
    fn cacher(&mut self, d: &Details) {
        self.masque.cacher(&d.titre, "<title>");
        self.masque.cacher(&d.id.to_string(), "<item>");
        self.masque.cacher(&d.proprietaire.to_string(), "<owner>");
        if let Some(nom) = &d.proprietaire_nom {
            self.masque.cacher(nom, "<owner>");
        }
    }
}

fn demander(question: &str) -> String {
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let mut reponse = String::new();
    let _ = std::io::stdin().read_line(&mut reponse);
    reponse.trim().to_lowercase()
}

fn taille(octets: u64) -> String {
    let mo = octets as f64 / 1e6;
    if mo >= 1000.0 {
        format!("{:.2} GB", mo / 1000.0)
    } else {
        format!("{mo:.1} MB")
    }
}

fn date(secondes: u64) -> String {
    let jours = (secondes / 86_400) as i64 + 719_468;
    let ere = jours.div_euclid(146_097);
    let j = jours.rem_euclid(146_097);
    let a = (j - j / 1_460 + j / 36_524 - j / 146_096) / 365;
    let jour_an = j - (365 * a + a / 4 - a / 100);
    let m = (5 * jour_an + 2) / 153;
    let jour = jour_an - (153 * m + 2) / 5 + 1;
    let mois = if m < 10 { m + 3 } else { m - 9 };
    let annee = a + ere * 400 + i64::from(mois <= 2);
    let (h, min) = (secondes % 86_400 / 3_600, secondes % 3_600 / 60);
    format!("{annee}-{mois:02}-{jour:02} {h:02}:{min:02} UTC")
}

fn auteur(masque: &Masque, d: &Details, moi: Option<u64>) -> String {
    match &d.proprietaire_nom {
        _ if Some(d.proprietaire) == moi => "yours".into(),
        Some(nom) => format!("owned by {}", masque.nom(nom, "<owner>")),
        None => format!("owned by account {}", d.proprietaire),
    }
}

fn montrer(r: &mut Rapport, rang: usize, d: &Details, moi: Option<u64>) {
    r.cacher(d);
    if !d.trouve {
        r.dire(format!("  {rang}. {}: not found or hidden", d.id));
        return;
    }
    r.dire(format!(
        "  {rang}. {} | {} | {} | {} | {} | {:?} | [{}] | version data {} bytes{}",
        d.id,
        r.masque.nom(&d.titre, "<title>"),
        auteur(&r.masque, d, moi),
        taille(d.taille),
        date(d.maj_le),
        d.visibilite,
        d.etiquettes.join(", "),
        d.metadonnees.as_ref().map_or(0, String::len),
        if d.banni { " | BANNED" } else { "" },
    ));
}

fn telecharger(r: &mut Rapport, atelier: &AtelierSepare, item: &Details) {
    r.titre("Download");
    let titre = r.masque.nom(&item.titre, "<title>");
    r.dire(format!("Chosen: {titre} ({})", taille(item.taille)));
    let avant = r.mesurer("Already on this PC?", || atelier.telecharge_deja(item.id));
    if let Some(p) = avant {
        r.dire(format!(
            "  present: {}, to download: {}",
            p.present,
            taille(p.a_telecharger)
        ));
    }
    let mut dernier = Instant::now();
    let mut suivi = |a: Avancement| {
        if dernier.elapsed() > Duration::from_secs(1) {
            dernier = Instant::now();
            println!("  {} of {}", taille(a.fait), taille(a.total));
        }
    };
    let recu = r.mesurer("Download", || {
        atelier.telecharger(item.id, &mut suivi, &Annulation::nouvelle())
    });
    let Some(recu) = recu else { return };
    let sur_disque = std::fs::metadata(&recu.gma).map(|m| m.len()).unwrap_or(0);
    r.dire(format!("  file: {}", recu.gma.display()));
    r.dire(format!("  already present: {}", recu.deja_present));
    let (recue, en_ligne) = (recu.maj_le, recu.en_ligne.maj_le);
    r.dire(format!("  received version: {recue} ({})", date(recue)));
    r.dire(format!(
        "  online version:   {en_ligne} ({})",
        date(en_ligne)
    ));
    r.dire(format!("  same date: {}", oui(recue == en_ligne)));
    r.dire(format!(
        "  file size: {sur_disque}, online size: {}",
        recu.en_ligne.taille
    ));
    r.dire(format!(
        "  same size: {}",
        oui(sur_disque == recu.en_ligne.taille)
    ));
}

fn oui(vrai: bool) -> &'static str {
    if vrai {
        "YES"
    } else {
        "NO"
    }
}

fn reconnexion(r: &mut Rapport, atelier: &AtelierSepare) {
    r.titre("Reconnection");
    if demander("Test the reconnection? You will have to exit Steam, then open it again. (y/n)")
        != "y"
    {
        r.dire("Skipped.");
        return;
    }
    println!("Exit Steam (Steam menu, Exit), wait 10 seconds, then open it again.");
    let fin = Instant::now() + Duration::from_secs(300);
    let mut etat = atelier.etat();
    let mut coupe = false;
    while Instant::now() < fin && !(coupe && etat.connecte) {
        std::thread::sleep(Duration::from_millis(500));
        let vu = atelier.etat();
        if vu != etat {
            r.dire(format!(
                "  connected: {}, reason: {:?}",
                vu.connecte, vu.raison
            ));
            coupe |= !vu.connecte;
            etat = vu;
        }
    }
    r.dire(format!(
        "Steam lost, then found again: {}",
        oui(coupe && etat.connecte)
    ));
    if etat.connecte {
        let items = r.mesurer("Reading after the reconnection", || atelier.mes_items());
        r.dire(format!("  items read: {}", items.map_or(0, |i| i.len())));
    }
}

fn cacher_le_compte(r: &mut Rapport, etat: &EtatSteam) {
    if let Some(id) = etat.steam_id {
        r.masque.cacher(&id.to_string(), "<you>");
    }
    if let Some(nom) = &etat.nom {
        r.masque.cacher(nom, "<you>");
    }
}

fn collection(r: &mut Rapport, atelier: &AtelierSepare, id: Id) {
    let lue = r.mesurer("Collection, linked collections included", || {
        atelier.collection(id)
    });
    let Some(lue) = lue else {
        return;
    };
    let caches = lue.items.iter().filter(|d| !d.trouve).count();
    let sans_numero = lue.items.iter().filter(|d| d.id == 0).count();
    let (mut presents, mut reste) = (0, 0);
    for item in lue.items.iter().filter(|d| d.nature == Nature::Content) {
        if let Ok(p) = atelier.presence(item) {
            presents += usize::from(p.present);
            reste += p.a_telecharger;
        }
    }
    r.dire(format!(
        "  {} direct children, {} items in all, {caches} hidden or deleted, {sans_numero} without a number",
        lue.page.enfants.len(),
        lue.items.len(),
    ));
    r.dire(format!(
        "  {presents} on this PC, {} left to download",
        taille(reste)
    ));
}

fn essayer(r: &mut Rapport, voulu: Option<String>) {
    let reglages = ReglagesSepares::nouveaux(std::env::temp_dir().join("steam-report"));
    let atelier = match AtelierSepare::avec(reglages) {
        Ok(atelier) => atelier,
        Err(e) => return r.erreur(&e),
    };

    r.titre("Before any connection");
    let etat = atelier.etat();
    cacher_le_compte(r, &etat);
    r.dire(format!(
        "Guessed without Steam: connected {}, reason {:?}, account {:?}",
        oui(etat.connecte),
        etat.raison,
        etat.steam_id
    ));

    r.titre("Steam");
    let debut = Instant::now();
    atelier.attendre_connexion(Duration::from_secs(20), &Annulation::nouvelle());
    let etat = atelier.etat();
    cacher_le_compte(r, &etat);
    r.dire(format!(
        "Connected: {} in {:.1} s",
        oui(etat.connecte),
        debut.elapsed().as_secs_f32()
    ));
    let nom = etat.nom.as_deref().unwrap_or("unknown");
    let nom = r.masque.nom(nom, "<you>");
    r.dire(format!("Account: {nom} ({:?})", etat.steam_id));
    if let Some(e) = atelier.derniere_erreur() {
        r.erreur(&e);
        return;
    }
    let moi = etat.steam_id;

    r.titre("Your items");
    let items = r
        .mesurer("Reading the list", || atelier.mes_items())
        .unwrap_or_default();
    std::thread::sleep(Duration::from_secs(2));
    let ids: Vec<Id> = items.iter().map(|d| d.id).collect();
    let items = r
        .mesurer("Reading the details again", || atelier.details(&ids))
        .unwrap_or(items);
    items.iter().for_each(|d| r.cacher(d));
    for (rang, d) in items.iter().enumerate() {
        montrer(r, rang + 1, d, moi);
    }
    let autres = items
        .iter()
        .filter(|d| d.trouve && Some(d.proprietaire) != moi)
        .count();
    let caches = items.iter().filter(|d| !d.trouve).count();
    r.dire(format!(
        "{} items, {autres} owned by someone else, {caches} without details.",
        items.len()
    ));
    r.dire("If you are a contributor of an item that is missing here, please say so.");

    if let Some(texte) = voulu {
        r.titre("Given link");
        if let Some(id) = r.mesurer("Reading the link", || lire_lien(&texte)) {
            r.masque.cacher(&id.to_string(), "<item>");
            let nature = r.mesurer("Kind", || atelier.nature(id));
            r.dire(format!("  {id}: {nature:?}"));
            if let Some(d) = r.mesurer("Details", || atelier.detail(id)) {
                montrer(r, 0, &d, moi);
                if r.masque.tout_montrer {
                    let donnees = d.metadonnees.as_deref().unwrap_or("none");
                    r.dire(format!("  version data: {donnees}"));
                }
                let droit = r.mesurer("Right to publish", || atelier.droit(id));
                r.dire(format!("  {droit:?}"));
            }
            if nature == Some(Nature::Collection) {
                collection(r, &atelier, id);
            }
        }
    }

    let petit = items
        .iter()
        .filter(|d| d.nature == Nature::Content && !d.banni && (1..=PETIT).contains(&d.taille))
        .min_by_key(|d| d.taille);
    match petit {
        Some(item) => telecharger(r, &atelier, item),
        None => r.dire(format!(
            "\nNo content pack under {} to download.",
            taille(PETIT)
        )),
    }

    r.titre("Garry's Mod in Steam");
    let en_cours = |quand: &str, r: &mut Rapport| {
        let reponse = demander("Does Steam show Garry's Mod as running? (y/n)");
        r.dire(format!("{quand}: {reponse}"));
    };
    println!("Look at your Steam library, without starting the game.");
    let _ = atelier.mes_items();
    en_cours("While the tool works", r);
    atelier.dormir();
    std::thread::sleep(Duration::from_secs(5));
    r.dire(format!(
        "Connection stopped: {}",
        oui(atelier.pid_enfant().is_none())
    ));
    en_cours("Tool open, connection stopped", r);
    let etat = atelier.etat();
    r.dire(format!(
        "Guessed without Steam: connected {}, name known {}",
        oui(etat.connecte),
        oui(etat.nom.is_some())
    ));

    reconnexion(r, &atelier);
}

fn main() {
    steam::servir();
    let (options, liens): (Vec<_>, Vec<_>) =
        std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let mut r = Rapport::default();
    r.masque.tout_montrer = options.iter().any(|o| o == TOUT_MONTRER);
    let maintenant = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    r.dire(format!("Steam report, {}", date(maintenant)));
    r.dire("Read only: nothing is published, created or deleted.");
    if !r.masque.tout_montrer {
        r.dire(format!(
            "Names, titles and account numbers are hidden. {TOUT_MONTRER} keeps them."
        ));
    }
    essayer(&mut r, liens.into_iter().next());
    match std::fs::write(COMPTE_RENDU, &r.texte) {
        Ok(()) => println!("\nReport saved in {COMPTE_RENDU}."),
        Err(e) => println!("\nReport not saved: {e}. Copy the text above."),
    }
    demander("Press Enter to close.");
}
