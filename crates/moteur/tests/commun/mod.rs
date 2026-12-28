#![allow(unused_imports)]

mod banc;
mod compte;
mod ecoute;
mod en_ligne;
mod fabrique;
mod gestes;
mod serveurs;

pub use banc::*;
pub use compte::*;
pub use ecoute::*;
pub use en_ligne::*;
pub use fabrique::*;
pub use gestes::*;
pub use serveurs::*;

use std::time::Duration;

pub const JETON: &str = "jeton-tres-secret-123";
const PATIENCE: Duration = Duration::from_secs(60);
pub const OUTIL: &str = "Essai";
