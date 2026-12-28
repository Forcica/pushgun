use super::{EtatDemo, Genre, Modele};

pub(super) const PAR_CONTENU: u32 = 4;
pub(super) const PAR_TITRE: u32 = 7;
pub(super) const SANS_IMAGE: u32 = 10;
pub(super) const PARTAGE: u32 = 2;

const fn modele(
    numero: u32,
    titre: &'static str,
    dossier: &'static str,
    genre: Genre,
    fichiers: usize,
    versions: u32,
    etat: EtatDemo,
) -> Modele {
    Modele {
        numero,
        titre,
        dossier,
        genre,
        fichiers,
        versions,
        etat,
    }
}

#[rustfmt::skip]
pub(super) const MODELES: [Modele; 13] = [
    modele(1, "Armes", "Mes Contents/armes", Genre::Armes, 26, 3, EtatDemo::APublier),
    modele(2, "Véhicules", "Mes Contents/vehicules", Genre::Modeles, 32, 3, EtatDemo::ARecuperer),
    modele(3, "Map du port, partie 1", "Map du port/partie 1", Genre::Carte, 5, 3, EtatDemo::AJour),
    modele(4, "Map du port, partie 2", "Mes Contents/port_textures", Genre::Materiaux, 70, 2, EtatDemo::AJour),
    modele(5, "Sons et musiques", "Mes Contents/sons", Genre::Sons, 24, 2, EtatDemo::APublier),
    modele(6, "Interface", "Mes Contents/interface", Genre::Interface, 20, 4, EtatDemo::Conflit),
    modele(7, "Particules", "Mes Contents/particules", Genre::Particules, 18, 2, EtatDemo::AJour),
    modele(8, "Personnages", "Mes Contents/personnages", Genre::Modeles, 24, 3, EtatDemo::ARecuperer),
    modele(9, "Meubles", "Mes Contents/meubles", Genre::Modeles, 40, 2, EtatDemo::HorsOutil),
    modele(10, "Végétation", "Mes Contents/vegetation", Genre::Modeles, 16, 2, EtatDemo::AJour),
    modele(11, "Enseignes", "Mes Contents/enseignes", Genre::Materiaux, 12, 0, EtatDemo::PasEnLigne),
    modele(12, "Animations", "Mes Contents/animations", Genre::Animations, 6, 2, EtatDemo::AJour),
    modele(13, "Map des collines", "", Genre::Carte, 4, 1, EtatDemo::SansDossier),
];

pub(super) const A_COTE: [(&str, &[u8]); 6] = [
    ("Mes Contents/armes/materials/interface/icone_01.png", b""),
    ("Mes Contents/armes/materials/models/armes/plan.docx", b"PK"),
    (
        "Mes Contents/armes/notes.txt",
        "à faire : refaire les normales".as_bytes(),
    ),
    (
        "Mes Contents/interface/materials/interface/menu.psd",
        b"8BPS",
    ),
    (
        "Mes Contents/_anciens/vieille_map/maps/rp_brouillon.bsp",
        b"VBSP",
    ),
    ("Mes Contents/captures/essai.jpg", b"\xff\xd8\xff"),
];

pub(super) const NOTES: [&str; 6] = [
    "Première version",
    "Nouvelles textures, plus nettes de près",
    "Corrige les fichiers manquants signalés par les joueurs",
    "Allège les textures les plus lourdes",
    "Ajoute des effets de lumière",
    "Retire les fichiers en double",
];
