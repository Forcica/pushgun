use std::time::Instant;

pub type Groupe = &'static [(&'static str, fn())];

macro_rules! tests {
    ($($nom:ident)*) => {
        pub const TESTS: crate::lanceur::Groupe = &[$((stringify!($nom), $nom)),*];
    };
}

pub fn lancer(arguments: &[String], groupes: &[Groupe]) -> ! {
    crate::ensemble::partir_ensemble();
    let filtre = arguments.iter().find(|a| !a.starts_with('-'));
    let mut echecs = Vec::new();
    for (nom, test) in groupes.iter().copied().flatten() {
        if filtre.is_some_and(|f| !nom.contains(f.as_str())) {
            continue;
        }
        let debut = Instant::now();
        let ok = std::panic::catch_unwind(test).is_ok();
        let resultat = if ok { "ok" } else { "FAILED" };
        let duree = debut.elapsed().as_millis();
        println!("test {nom} ... {resultat} ({duree} ms)");
        if !ok {
            echecs.push(*nom);
        }
    }
    println!("test result: {} echecs {echecs:?}", echecs.len());
    std::process::exit(i32::from(!echecs.is_empty()));
}
