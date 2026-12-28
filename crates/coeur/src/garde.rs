use std::cell::Cell;
use std::panic::{self, AssertUnwindSafe};

thread_local! {
    static GARDE: Cell<bool> = const { Cell::new(false) };
}

pub fn arreter_sur_panique() {
    let precedente = panic::take_hook();
    panic::set_hook(Box::new(move |infos| {
        if !est_garde() {
            precedente(infos);
            std::process::abort();
        }
    }));
}

pub fn est_garde() -> bool {
    GARDE.get()
}

pub fn essayer<T>(decodeur: impl FnOnce() -> Option<T>) -> Option<T> {
    let avant = GARDE.replace(true);
    let resultat = panic::catch_unwind(AssertUnwindSafe(decodeur));
    GARDE.set(avant);
    resultat.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_panique_prevue_ne_sort_pas() {
        assert_eq!(essayer(|| Some(est_garde())), Some(true));
        assert_eq!(essayer(|| None::<u8>), None);
        let vide: [u8; 0] = [];
        let rang = std::hint::black_box(3);
        assert_eq!(essayer(|| Some(vide[rang])), None);
        assert!(!est_garde());
    }
}
