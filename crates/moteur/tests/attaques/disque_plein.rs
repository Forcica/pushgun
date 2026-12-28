use crate::commun::*;
use coeur::types::Etat;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::Duration;

tests! {
    disque_plein_a_un_moment_quelconque
}

struct PetitDisque(std::path::PathBuf);

impl PetitDisque {
    fn sur(dossier: &Path, octets: u64) -> Option<Self> {
        let garde = photo_brute(dossier);
        let monte = std::process::Command::new("mount")
            .args(["-t", "tmpfs", "-o", &format!("size={octets}"), "tmpfs"])
            .arg(dossier)
            .status();
        if !monte.is_ok_and(|s| s.success()) {
            return None;
        }
        for (chemin, octets) in garde {
            let vers = dossier.join(chemin);
            fs::create_dir_all(vers.parent().unwrap()).unwrap();
            fs::write(vers, octets).unwrap();
        }
        Some(PetitDisque(dossier.to_path_buf()))
    }
    fn remplir(&self) {
        use std::io::Write;
        let mut f = fs::File::create(self.0.join(".remplissage")).unwrap();
        for taille in [65_536, 4_096, 1] {
            while f.write_all(&vec![1; taille]).is_ok() {}
        }
    }
    fn vider(&self) {
        let _ = fs::remove_file(self.0.join(".remplissage"));
    }
}

impl Drop for PetitDisque {
    fn drop(&mut self) {
        let _ = std::process::Command::new("umount")
            .arg("-l")
            .arg(&self.0)
            .status();
    }
}

fn disque_plein_a_un_moment_quelconque() {
    let mut vus: BTreeMap<String, u32> = BTreeMap::new();
    for tour in 0..60u64 {
        let b = Banc::installe();
        b.grossir(9, 250);
        for n in 0..250 {
            b.ecrire(
                9,
                &format!("materials/gros/{}/{n:05}.vmt", n % 40),
                &[7; 3_000],
            );
        }
        let (dossier, donnees, sauvegardes) = (b.dossier(9), b.donnees(), b.sauvegardes());
        fs::create_dir_all(&sauvegardes).unwrap();
        let disques = [
            (tour % 4 != 1).then(|| PetitDisque::sur(&dossier, 6_000_000)),
            (tour % 4 != 0).then(|| PetitDisque::sur(&sauvegardes, 6_000_000)),
            (tour % 4 == 3).then(|| PetitDisque::sur(&donnees, 6_000_000)),
        ];
        if disques.iter().flatten().any(Option::is_none) {
            println!("  sauté : impossible de monter un petit disque");
            return;
        }
        let disques: Vec<PetitDisque> = disques.into_iter().flatten().flatten().collect();
        let m = b.ouvrir();
        let id = b.id(9);
        m.comparer(vec![id.clone()]).unwrap();
        b.attendre_tout(&m);
        let changements = m.changements(&id).unwrap();
        let choix: Vec<coeur::types::Choix> = changements
            .workshop
            .unwrap()
            .into_iter()
            .filter(|c| c.conflit)
            .map(|c| coeur::types::Choix {
                chemin: c.chemin,
                garder: coeur::types::Garder::Leur,
            })
            .collect();
        let propre = |mut p: Photo| {
            p.retain(|c, _| !c.starts_with(".remplissage") && !c.starts_with(".recuperation"));
            p
        };
        let avant = propre(b.photo(9));
        let attendu = b.chemins_en_ligne(9);
        let fini = std::sync::atomic::AtomicBool::new(false);
        let resultat = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_micros(tour * 1_700));
                disques.iter().for_each(PetitDisque::remplir);
                while !fini.load(std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
            });
            let r = m.resoudre(&id, choix.clone());
            fini.store(true, std::sync::atomic::Ordering::Relaxed);
            r
        });
        let code = resultat
            .as_ref()
            .err()
            .map_or("fini".into(), |e| e.code.clone());
        *vus.entry(code.clone()).or_default() += 1;
        let gardes: std::collections::HashSet<Vec<u8>> = photo_brute(&dossier)
            .into_values()
            .chain(photo_brute(&sauvegardes).into_values())
            .collect();
        for (chemin, octets) in &avant {
            assert!(
                gardes.contains(octets),
                "tour {tour}, {code} : {chemin} perdu"
            );
        }
        disques.iter().for_each(PetitDisque::vider);
        m.fermer();
        let m = b.ouvrir();
        m.demarrage();
        m.verifier(None).unwrap();
        let apres = propre(b.photo(9));
        let content = b.content(&m, 9);
        if apres != avant {
            assert_eq!(
                b.fichiers(9),
                attendu,
                "tour {tour}, {code} : dossier à moitié"
            );
            assert_eq!(content.etat, Etat::AJour, "tour {tour}, {code}");
        } else {
            m.comparer(vec![id.clone()]).unwrap();
            b.attendre_tout(&m);
            m.resoudre(&id, choix).unwrap();
            assert_eq!(b.fichiers(9), attendu);
        }
        assert!(
            !dossier.join(".recuperation").exists(),
            "tour {tour}, {code}"
        );
        m.fermer();
    }
    println!("  issues : {vus:?}");
}
