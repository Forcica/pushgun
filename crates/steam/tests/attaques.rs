mod commun;
use commun::*;
use std::time::Duration;
use steam::simule::{AtelierSimule, Effet, Operation, Panne, Reglages};
use steam::*;

#[test]
fn croisement_vu_sur_une_page_en_retard() {
    let b = banc();
    let lina = AtelierSimule::ouvrir(
        &b.dossier.path().join("w"),
        LINA,
        Reglages {
            lectures_en_retard: 100_000,
            ..Reglages::default()
        },
        Delais {
            surveillance: Duration::from_secs(10),
            ..Delais::courts()
        },
    )
    .unwrap();
    pret(&lina);
    lina.programmer(Panne::nouvelle(
        Operation::Publier,
        3,
        Effet::AutrePublie(de(OMAR, "v2-omar")),
    ));
    let p = lina.publier(&b.envoi("v2-lina"), &mut |_| {}).unwrap();
    let derniere = lina.item(ID).unwrap().versions.pop().unwrap();
    assert_eq!(derniere.auteur, LINA, "la version de Lina est la dernière");
    assert_eq!(p.confirmation, Confirmation::NonVisible);
    assert_eq!(p.envoye_le, Some(derniere.maj_le));
}

#[test]
fn meme_seconde_mais_une_autre_fiche() {
    let b = banc();
    let fiche = b.lina.detail(ID).unwrap().metadonnees;
    let envoi = Envoi {
        metadonnees_attendues: fiche,
        ..b.envoi("v2-lina")
    };
    b.lina.publier_comme(&de(OMAR, "v2-omar")).unwrap();
    b.lina
        .modifier_item(ID, |item| item.versions[1].maj_le = item.versions[0].maj_le)
        .unwrap();
    for resultat in [b.lina.publier(&envoi, &mut |_| {}), b.publier(&envoi).0] {
        assert_eq!(resultat.unwrap_err().code, Code::PlusRecent);
    }
    assert_eq!(
        b.versions(),
        2,
        "la version d'Omar est toujours la dernière"
    );
}

#[test]
fn heure_de_steam() {
    let b = banc();
    let avant = b.lina.heure().unwrap();
    b.lina.avancer_horloge(avant + 500);
    assert_eq!(b.lina.heure(), Some(avant + 500));
    b.lina.fermer_steam();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(b.lina.heure(), None);
}
