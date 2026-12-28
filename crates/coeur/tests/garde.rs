use coeur::garde;
use std::process::{Command, Stdio};

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--sans-garde") => {
            garde::arreter_sur_panique();
            let fil = std::thread::spawn(paniquer);
            let _ = fil.join();
        }
        Some("--avec-garde") => {
            garde::arreter_sur_panique();
            let fil = std::thread::spawn(|| garde::essayer(|| Some(paniquer())));
            assert_eq!(fil.join().unwrap(), None);
        }
        _ => {
            let reussit = |role: &str| {
                let ici = std::env::current_exe().unwrap();
                let mut enfant = Command::new(ici);
                enfant.arg(role).stderr(Stdio::null());
                enfant.status().unwrap().success()
            };
            assert!(!reussit("--sans-garde"));
            assert!(reussit("--avec-garde"));
            println!("test result: ok");
        }
    }
}

fn paniquer() -> u8 {
    let vide: [u8; 0] = [];
    vide[std::hint::black_box(3)]
}
