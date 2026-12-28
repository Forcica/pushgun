use super::coupures::{tuer, tuer_quand};
use crate::commun::*;
use coeur::types::{Creation, Phase, Visibilite};
use std::fs;
use std::sync::Arc;
use steam::simule::{Effet, Operation, Panne, Reglages as Simulation};

tests! {
    creation_puis_echec_puis_nouvel_essai
    image_dessinee
    image_dessinee_refusee
    creation_ratee_puis_redemarrage
    creation_coupee_a_tout_moment
}

pub(super) const BOSS: &str = "Boss";

pub(super) fn boss(dossier: &str) -> Creation {
    Creation {
        dossier: dossier.into(),
        titre: "Boss final".into(),
        visibilite: Visibilite::Moi,
        image: None,
        image_dessinee: None,
        note: "Le boss".into(),
    }
}

pub(super) fn chemin_du_boss(b: &Banc) -> String {
    b.racine().join(BOSS).display().to_string()
}

pub(super) fn dossier_du_boss(b: &Banc) {
    for n in 0..12 {
        let chemin = format!("{BOSS}/models/boss/boss_{n}.mdl");
        let chemin = b.racine().join(chemin);
        fs::create_dir_all(chemin.parent().unwrap()).unwrap();
        fs::write(chemin, format!("IDST {n}")).unwrap();
    }
}

pub(super) fn boss_en_ligne(b: &Banc, m: &Arc<moteur::Moteur>, avant: &[u64]) -> String {
    let neufs: Vec<u64> = b.demo.atelier.numeros();
    let neufs: Vec<u64> = neufs.into_iter().filter(|n| !avant.contains(n)).collect();
    assert_eq!(neufs.len(), 1, "une seule page : {neufs:?}");
    let item = b.demo.atelier.item(neufs[0]).unwrap();
    assert_eq!(item.titre, "Boss final");
    assert_eq!(item.visibilite, steam::Visibilite::Moi);
    assert_eq!(item.versions.len(), 1);
    let id = neufs[0].to_string();
    let content = lies(m).into_iter().find(|c| c.id == id);
    let content = content.expect("le Content est suivi");
    assert_eq!(
        (content.nom.as_str(), content.base_version),
        ("Boss final", Some(1))
    );
    let gardees = fs::read_to_string(b.donnees().join("pages_vides.json")).unwrap_or_default();
    assert!(!gardees.contains(&id), "{gardees}");
    assert_eq!(b.travaux_en_reste(), 0);
    id
}

fn creation_puis_echec_puis_nouvel_essai() {
    let b = Banc::installe();
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    dossier_du_boss(&b);
    let avant = b.demo.atelier.numeros();
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 5, Effet::Resultat(25)));
    let id = m.creer_content(boss(&chemin_du_boss(&b))).unwrap();
    b.attendre(&m);
    let tache = m.lister_taches().pop().unwrap();
    assert_eq!(
        (tache.id.as_str(), tache.phase),
        (id.as_str(), Phase::Echec)
    );
    let erreur = tache.erreur.unwrap();
    assert_eq!(erreur.code, "steam_limite");
    assert_eq!(erreur.valeurs["page"], "vide".into());
    let page = b.demo.atelier.item(id.parse().unwrap()).unwrap();
    assert!(page.versions.is_empty(), "la page reste, vide");
    assert!(lies(&m).iter().all(|c| c.id != id));
    let proposes = m.proposer_liens(&b.dossiers(), None).unwrap();
    assert!(
        proposes
            .iter()
            .all(|p| p.id.as_deref() != Some(id.as_str())),
        "une page vide n'est pas un addon à lier"
    );

    let demande = |note: &str| coeur::types::DemandeEnvoi {
        id: id.clone(),
        chemins: None,
        exclure: Vec::new(),
        note: note.into(),
        discord: false,
        retraits_confirmes: false,
    };
    m.publier(vec![demande("Le boss, encore")]).unwrap();
    b.attendre(&m);
    let tache = m.lister_taches().pop().unwrap();
    assert_eq!(
        (tache.phase, tache.version, tache.id.as_str()),
        (Phase::Fini, Some(1), id.as_str()),
        "{tache:?}"
    );
    assert_eq!(boss_en_ligne(&b, &m, &avant), id);
    assert_eq!(
        m.creer_content(boss(&chemin_du_boss(&b))).unwrap_err().code,
        "dossier_deja_pris"
    );

    fs::write(b.racine().join(BOSS).join("models/neuf.mdl"), "IDST").unwrap();
    m.verifier(None).unwrap();
    m.publier(vec![demande("Suite")]).unwrap();
    b.attendre(&m);
    let tache = m.lister_taches().pop().unwrap();
    assert_eq!((tache.phase, tache.version), (Phase::Fini, Some(2)));
    m.fermer();
    assert_eq!(b.ouvrir_et(|m| lies(m).len()), 24);
}

fn creation_ratee_puis_redemarrage() {
    let b = Banc::installe();
    dossier_du_boss(&b);
    let avant = b.demo.atelier.numeros();
    let id = b.ouvrir_et(|m| {
        m.atelier()
            .programmer(Panne::nouvelle(Operation::Publier, 5, Effet::Resultat(25)));
        let id = m.creer_content(boss(&chemin_du_boss(&b))).unwrap();
        b.attendre(m);
        id
    });
    let m = b.ouvrir();
    assert_eq!(
        m.creer_content(boss(&chemin_du_boss(&b))).unwrap(),
        id,
        "la même page"
    );
    b.attendre(&m);
    assert_eq!(boss_en_ligne(&b, &m, &avant), id);
    m.fermer();
}

fn creation_coupee_a_tout_moment() {
    let b = Banc::installe();
    dossier_du_boss(&b);
    let avant = b.demo.atelier.numeros();
    let enfant = tuer_quand(
        &b,
        &format!("creer-sans-reponse:{}", chemin_du_boss(&b)),
        |_| b.demo.atelier.numeros().len() > avant.len(),
    );
    tuer(enfant);
    let m = b.ouvrir();
    m.creer_content(boss(&chemin_du_boss(&b))).unwrap();
    b.attendre(&m);
    boss_en_ligne(&b, &m, &avant);
    m.fermer();

    let lent = Simulation {
        debit: Some(2_000),
        ..Simulation::default()
    };
    let en_envoi = |ligne: &str| ligne.starts_with("Steam ") && ligne != "Steam 0";

    let b = Banc::installe();
    dossier_du_boss(&b);
    let avant = b.demo.atelier.numeros();
    b.regler(lent.clone());
    let enfant = tuer_quand(&b, &format!("creer:{}", chemin_du_boss(&b)), en_envoi);
    tuer(enfant);
    b.regler(Simulation::default());
    let m = b.ouvrir();
    m.verifier(None).unwrap();
    assert!(b.demo.atelier.numeros().len() == avant.len() + 1);
    m.creer_content(boss(&chemin_du_boss(&b))).unwrap();
    b.attendre(&m);
    boss_en_ligne(&b, &m, &avant);
    m.fermer();

    let b = Banc::installe();
    dossier_du_boss(&b);
    let avant = b.demo.atelier.numeros();
    b.regler(lent);
    tuer_quand(&b, &format!("creer:{}", chemin_du_boss(&b)), en_envoi);
    let m = b.ouvrir();
    let refus = m.creer_content(boss(&chemin_du_boss(&b))).unwrap_err();
    assert_eq!(
        refus.code, "dossier_deja_pris",
        "attend, puis voit la réussite"
    );
    boss_en_ligne(&b, &m, &avant);
    m.fermer();
}

// ─── L'image dessinée ────────────────────────────────────────────────────────────────────────────

fn image_dessinee() {
    let (une, autre) = (png(512, 512), png(128, 128));
    let dessine = |b: &Banc, octets: &[u8]| Creation {
        image_dessinee: Some(adresse_png(octets)),
        ..boss(&chemin_du_boss(b))
    };
    let b = Banc::installe();
    dossier_du_boss(&b);
    let m = b.ouvrir();
    let numeros = b.demo.atelier.numeros();
    m.atelier()
        .programmer(Panne::nouvelle(Operation::Publier, 5, Effet::Resultat(25)));
    let id = m.creer_content(dessine(&b, &une)).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Echec);
    let encore = coeur::types::DemandeEnvoi {
        id: id.clone(),
        ..b.demande(1, "Encore")
    };
    m.publier(vec![encore.clone()]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    boss_en_ligne(&b, &m, &numeros);
    assert_eq!(b.image_en_ligne(&id).as_ref(), Some(&une));

    let deja = m.creer_content(dessine(&b, &autre)).unwrap_err();
    assert_eq!(deja.code, "dossier_deja_pris");
    fs::write(b.racine().join(BOSS).join("models/neuf.mdl"), "IDST").unwrap();
    m.verifier(None).unwrap();
    m.publier(vec![encore]).unwrap();
    assert_eq!(b.attendre(&m).pop().unwrap().phase, Phase::Fini);
    assert_eq!(b.image_en_ligne(&id).as_ref(), Some(&une));
    m.fermer();

    let b = Banc::installe();
    dossier_du_boss(&b);
    let choisie = b.racine_du_banc().join("la mienne.png");
    fs::write(&choisie, &autre).unwrap();
    b.ouvrir_et(|m| {
        let creation = Creation {
            image: Some(choisie.display().to_string()),
            ..dessine(&b, &une)
        };
        let id = m.creer_content(creation).unwrap();
        b.attendre(m);
        assert_eq!(b.image_en_ligne(&id).as_ref(), Some(&autre));
    });

    let b = Banc::installe();
    dossier_du_boss(&b);
    let numeros = b.demo.atelier.numeros();
    b.regler(Simulation {
        debit: Some(2_000),
        ..Simulation::default()
    });
    tuer_quand(&b, &format!("creer:{}", chemin_du_boss(&b)), |ligne| {
        ligne.starts_with("Steam ") && ligne != "Steam 0"
    });
    let m = b.ouvrir();
    let refus = m.creer_content(dessine(&b, &une)).unwrap_err();
    assert_eq!(refus.code, "dossier_deja_pris");
    let id = boss_en_ligne(&b, &m, &numeros);
    assert_eq!(b.image_en_ligne(&id), None);
    m.fermer();
}

fn image_dessinee_refusee() {
    let b = Banc::installe();
    dossier_du_boss(&b);
    let m = b.ouvrir();
    let numeros = b.demo.atelier.numeros();
    let bonne = png(256, 256);
    let mut abimee = bonne.clone();
    abimee[20_000] ^= 1;
    let mut menteuse = bonne.clone();
    menteuse[16..24].copy_from_slice(&[0, 0, 4, 0, 0, 0, 4, 0]);
    let jpeg = [&[0xFF, 0xD8, 0xFF][..], &[0; 200]].concat();
    for (quoi, adresse) in [
        ("rien", String::new()),
        ("un canevas vide", "data:,".into()),
        ("sans données", "data:image/png;base64,".into()),
        ("pas du base64", "data:image/png;base64,é".into()),
        ("un chemin", chemin_du_boss(&b)),
        (
            "un autre type",
            adresse_png(&bonne).replace("image/png", "image/svg+xml"),
        ),
        ("un JPG", adresse_png(&jpeg)),
        ("coupée", adresse_png(&bonne[..bonne.len() / 2])),
        ("l'en-tête seul", adresse_png(&bonne[..33])),
        ("abîmée", adresse_png(&abimee)),
        ("une taille fausse", adresse_png(&menteuse)),
        ("pas carrée", adresse_png(&png(512, 256))),
        ("trop petite", adresse_png(&png(64, 64))),
        ("trop grande", adresse_png(&png(1_100, 1_100))),
        ("trop lourde", adresse_png(&png(1_024, 1_024))),
    ] {
        let creation = Creation {
            image_dessinee: Some(adresse),
            ..boss(&chemin_du_boss(&b))
        };
        let refus = m.creer_content(creation).unwrap_err();
        assert_eq!(refus.code, "image_refusee", "{quoi} : {refus}");
    }
    assert_eq!(b.demo.atelier.numeros(), numeros, "aucune page");
    assert_eq!(b.travaux_en_reste(), 0);
    m.fermer();
}
