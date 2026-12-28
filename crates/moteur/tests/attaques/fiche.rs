use super::outils::{omar_publie, publier, recuperer, verifier};
use crate::commun::*;
use coeur::gma::Gma;
use coeur::types::{Etat, Phase};
use std::fs;
use std::time::{Duration, Instant};
use steam::demo::{LINA, OMAR};

tests! {
    numero_de_version_maximal
    comptes_enormes_dans_la_fiche
    json_vides_au_demarrage
    fiche_a_l_heure_de_steam
    deux_versions_dans_la_meme_seconde
    historique_ecrit_a_la_main
}

// ─── Fiche de version ────────────────────────────────────────────────────────────────────────────

fn numero_de_version_maximal() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let contenu = b.photo_en_ligne(1);
    let (gma, fichiers) = ecrire_gma(&contenu);
    let mut fiche = b.fiche_de(1, "Omar", OMAR, maintenant() - 300, &fichiers);
    fiche.version = u32::MAX;
    b.publier_octets(OMAR, 1, gma, &fiche.ecrire());
    verifier(&b, &m, 1);
    recuperer(&b, &m, 1);
    b.ecrire(1, "lua/moi.lua", b"-- moi");
    assert_eq!(verifier(&b, &m, 1).etat, Etat::APublier);
    m.publier(vec![b.demande(1, "Après")]).unwrap();
    let fin = Instant::now() + Duration::from_secs(15);
    while m.travaille() {
        assert!(
            Instant::now() < fin,
            "la tâche ne finit jamais : {:?}",
            m.lister_taches()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(b.version(1) >= 1, "la fiche publiée est illisible");
    m.fermer();
}

fn comptes_enormes_dans_la_fiche() {
    let b = Banc::installe();
    let m = b.ouvrir();
    verifier(&b, &m, 1);
    let mut contenu = b.photo_en_ligne(1);
    contenu.insert("lua/x.lua".into(), b"-- x".to_vec());
    let (gma, fichiers) = ecrire_gma(&contenu);
    let mut fiche = b.fiche_de(1, "Omar", OMAR, maintenant() - 300, &fichiers);
    fiche.historique[0].ajoutes = u32::MAX;
    fiche.historique[0].modifies = u32::MAX;
    b.publier_octets(OMAR, 1, gma, &fiche.ecrire());
    let content = verifier(&b, &m, 1);
    println!("  à récupérer : {:?}", content.a_recuperer);
    assert_eq!(content.etat, Etat::ARecuperer);
    m.fermer();
}

fn fiche_a_l_heure_de_steam() {
    let b = Banc::installe();
    b.demo.atelier.avancer_horloge(maintenant() + 86_400);
    let m = b.ouvrir();
    verifier(&b, &m, 5);
    assert_eq!(publier(&b, &m, 5).phase, Phase::Fini);
    let derniere = b.item(5).versions.pop().unwrap();
    let fiche = b.fiche_en_ligne(5).unwrap();
    m.fermer();
    assert!(
        !coeur::version::hors_outil(Some(&fiche), derniere.maj_le, None),
        "écart de {} s : les collègues liront « autre outil »",
        derniere.maj_le.abs_diff(fiche.date)
    );
}

fn deux_versions_dans_la_meme_seconde() {
    let b = Banc::installe();
    let m = b.ouvrir();
    b.ecrire(1, "lua/moi.lua", b"-- moi");
    verifier(&b, &m, 1);
    assert_eq!(publier(&b, &m, 1).phase, Phase::Fini);
    let mut contenu = b.photo_en_ligne(1);
    contenu.insert("lua/omar.lua".into(), b"-- omar".to_vec());
    omar_publie(&b, 1, &contenu);
    b.demo
        .atelier
        .modifier_item(b.item_id(1), |item| {
            let rang = item.versions.len() - 1;
            item.versions[rang].maj_le = item.versions[rang - 1].maj_le;
        })
        .unwrap();
    let content = verifier(&b, &m, 1);
    println!("  état : {:?}", content.etat);
    b.ecrire(1, "lua/encore.lua", b"-- encore");
    verifier(&b, &m, 1);
    publier(&b, &m, 1);
    assert!(
        b.chemins_en_ligne(1).contains("lua/omar.lua"),
        "la version d'Omar est écrasée sans question"
    );
    m.fermer();
}

// ─── Fichiers des données ────────────────────────────────────────────────────────────────────────

fn json_vides_au_demarrage() {
    let modele = Banc::installe();
    modele.ouvrir_et(|m| m.verifier(None).unwrap());
    let fichiers: Vec<String> = photo_brute(&modele.donnees())
        .into_keys()
        .filter(|c| c.ends_with(".json"))
        .collect();
    let id = modele.id(5);
    for texte in [
        "",
        "{",
        "null",
        "[]",
        "{\"format\":1}",
        "{\"format\":1,\"contenu\":null}",
    ] {
        for fichier in fichiers
            .iter()
            .filter(|f| !f.contains("contents/") || f.contains(&id))
        {
            let chemin = modele.donnees().join(fichier);
            let bon = fs::read(&chemin).unwrap();
            fs::write(&chemin, texte).unwrap();
            let m = modele.ouvrir();
            m.demarrage();
            let _ = m.verifier(None);
            if fichier != "liens.json" {
                let content = modele.content(&m, 5);
                assert!(
                    content.erreur.is_none(),
                    "{fichier} {texte:?} : {content:?}"
                );
            }
            m.fermer();
            let _ = fs::remove_file(chemin.with_extension("abime"));
            fs::write(&chemin, bon).unwrap();
        }
    }
    let _ = (LINA, Gma::ouvrir);
}

fn historique_ecrit_a_la_main() {
    let b = Banc::installe();
    let m = b.ouvrir();
    let (gma, fichiers) = ecrire_gma(&b.photo_en_ligne(1));
    let mut fiche = b.fiche_de(1, "Omar", OMAR, maintenant() - 300, &fichiers);
    let copie = fiche.historique[0].clone();
    fiche.historique.insert(0, copie);
    b.publier_octets(OMAR, 1, gma, &fiche.ecrire());
    verifier(&b, &m, 1);
    let versions: Vec<u32> = m
        .historique(&b.id(1))
        .unwrap()
        .iter()
        .map(|v| v.version)
        .collect();
    let uniques: std::collections::BTreeSet<u32> = versions.iter().copied().collect();
    m.fermer();
    assert_eq!(uniques.len(), versions.len(), "{versions:?}");
}
