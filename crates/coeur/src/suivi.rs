use crate::{Erreur, Resultat};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[derive(Clone, Copy)]
pub struct Suivi<'a> {
    progression: &'a (dyn Fn(u64, u64) + Sync),
    annule: &'a AtomicBool,
}

static JAMAIS: AtomicBool = AtomicBool::new(false);

impl<'a> Suivi<'a> {
    pub fn nouveau(progression: &'a (dyn Fn(u64, u64) + Sync), annule: &'a AtomicBool) -> Self {
        Self {
            progression,
            annule,
        }
    }

    pub fn muet() -> Suivi<'static> {
        Suivi {
            progression: &|_, _| {},
            annule: &JAMAIS,
        }
    }

    pub(crate) fn verifier(&self) -> Resultat<()> {
        if self.annule.load(Ordering::Relaxed) {
            Err(Erreur::annule())
        } else {
            Ok(())
        }
    }
}

pub(crate) struct Compteur<'a> {
    suivi: Suivi<'a>,
    fait: Mutex<u64>,
    total: u64,
}

impl<'a> Compteur<'a> {
    pub(crate) fn nouveau(suivi: Suivi<'a>, total: u64) -> Self {
        (suivi.progression)(0, total);
        Self {
            suivi,
            fait: Mutex::new(0),
            total,
        }
    }

    pub(crate) fn avancer(&self, octets: u64) -> Resultat<()> {
        self.suivi.verifier()?;
        let mut fait = self.fait.lock().unwrap_or_else(|e| e.into_inner());
        *fait = (*fait + octets).min(self.total);
        (self.suivi.progression)(*fait, self.total);
        Ok(())
    }
}
