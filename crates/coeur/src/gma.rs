mod ecriture;
mod index;
mod lecture;
#[cfg(test)]
mod tests;

pub use ecriture::{ecrire, EnTete, Entree, GmaEcrit, Source};
pub use lecture::Gma;

const VERSION: u8 = 3;
