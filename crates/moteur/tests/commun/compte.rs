use steam::demo::{EtatDemo, Genre, Modele};

pub(super) const fn addon(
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
pub(super) const ADDONS: [Modele; 24] = [
    addon(1, "Effets", "Mes Contents/01 effets", Genre::Particules, 24, 3, EtatDemo::AJour),
    addon(2, "Passants", "Mes Contents/02 passants", Genre::Modeles, 12, 2, EtatDemo::AJour),
    addon(3, "Port, carte", "Mes Contents/03 port", Genre::Carte, 3, 1, EtatDemo::AJour),
    addon(4, "Port, textures", "Mes Contents/04 port_textures", Genre::Materiaux, 36, 2, EtatDemo::AJour),
    addon(5, "Compteur", "Mes Contents/05 compteur", Genre::Interface, 20, 4, EtatDemo::APublier),
    addon(6, "Tissus", "Mes Contents/06 tissus", Genre::Materiaux, 28, 3, EtatDemo::Conflit),
    addon(7, "Musiques", "Mes Contents/07 musiques", Genre::Sons, 12, 2, EtatDemo::AJour),
    addon(8, "Animations", "Mes Contents/08 animations", Genre::Animations, 6, 2, EtatDemo::AJour),
    addon(9, "Outils de jardin", "Mes Contents/09 jardin", Genre::Modeles, 20, 4, EtatDemo::ARecuperer),
    addon(10, "Bruitages", "Mes Contents/10 bruitages", Genre::Sons, 32, 2, EtatDemo::AJour),
    addon(11, "Meubles", "Mes Contents/11 meubles", Genre::Modeles, 24, 3, EtatDemo::APublier),
    addon(12, "Murs", "Mes Contents/12 murs", Genre::Materiaux, 20, 2, EtatDemo::AJour),
    addon(13, "Vaisselle", "Mes Contents/13 vaisselle", Genre::Modeles, 40, 2, EtatDemo::HorsOutil),
    addon(14, "Fête foraine", "Mes Contents/14 fete", Genre::Modeles, 28, 2, EtatDemo::AJour),
    addon(15, "", "Mes Contents/15 brouillon", Genre::Modeles, 0, 0, EtatDemo::PasEnLigne),
    addon(16, "Gestes", "Mes Contents/16 gestes", Genre::Animations, 4, 1, EtatDemo::AJour),
    addon(17, "Manteaux", "Mes Contents/17 manteaux", Genre::Modeles, 16, 3, EtatDemo::ARecuperer),
    addon(18, "Port, ciel", "Mes Contents/18 port_ciel", Genre::Materiaux, 12, 1, EtatDemo::AJour),
    addon(19, "Port, quais", "Mes Contents/19 port_quais", Genre::Materiaux, 24, 1, EtatDemo::AJour),
    addon(21, "Chapeaux de paille", "Mes Contents/chapeaux-de-paille", Genre::Modeles, 8, 2, EtatDemo::AJour),
    addon(22, "Grotte, textures", "Mes Contents/22 grotte", Genre::Materiaux, 28, 2, EtatDemo::AJour),
    addon(23, "Fumées", "Mes Contents/23 fumees", Genre::Particules, 6, 1, EtatDemo::HorsOutil),
    addon(24, "Grotte, carte", "Mes Contents/24 grotte_carte", Genre::Carte, 2, 3, EtatDemo::AJour),
    addon(25, "Rochers", "Mes Contents/25 rochers", Genre::Modeles, 40, 2, EtatDemo::AJour),
];

pub(super) const A_COTE: [(&str, &[u8]); 6] = [
    (
        "Mes Contents/11 meubles/materials/05_compteur/icone_00.png",
        b"\x89PNG",
    ),
    (
        "Mes Contents/05 compteur/materials/05_compteur/cadran.psd",
        b"8BPS",
    ),
    (
        "Mes Contents/11 meubles/materials/models/11_meubles/plan.docx",
        b"PK",
    ),
    ("Mes Contents/11 meubles/notes.txt", b"a refaire"),
    ("Mes Contents/_retires/maps/gm_ancienne.bsp", b"VBSP"),
    ("Mes Contents/_essais/models/test.mdl", b"IDST"),
];

pub const DOSSIERS_DU_COMPTE: [(&str, u64); 18] = [
    ("Lot-1-Vaisselle", 9000000200),
    ("Lot-2-Clotures", 9000000201),
    ("Lot-4-Village_Nord", 9000000202),
    ("Lot-5-Village_Sud", 9000000203),
    ("Lot-6-Panneaux", 9000000204),
    ("Lot-7-Tissus", 9000000205),
    ("Lot-8-Cloches", 9000000206),
    ("Lot-10-Barques", 9000000207),
    ("Lot-11-Jardin", 9000000208),
    ("Lot-12-Horloges", 9000000209),
    ("Lot-13-Jardin2", 9000000210),
    ("Lot-14-Village_Est", 9000000211),
    ("Lot-16-Foire", 9000000212),
    ("Lot-17-Ruines", 9000000213),
    ("Lot-18-PRIVE-Phare", 9000000214),
    ("Lot-20-PRIVE-Brume", 9000000215),
    ("Lot-21-PRIVE-Phare-Modeles", 9000000216),
    ("Lot-22-Fontaines", 9000000217),
];

pub fn pages_du_compte() -> Vec<(u64, String)> {
    let numero = |nom: &str| nom.split('-').nth(1).unwrap().to_owned();
    let mut pages: Vec<(u64, String)> = DOSSIERS_DU_COMPTE
        .iter()
        .map(|(nom, id)| (*id, format!("Lot-{}-Belvedere", numero(nom))))
        .collect();
    let repris = [1, 3, 5, 6, 6, 8, 11, 12, 15, 16];
    let series = [
        (1..=16)
            .map(|n| format!("Lot #{n} Belvedere"))
            .collect::<Vec<_>>(),
        repris.map(|n| format!("Lot #{n} ancien")).to_vec(),
        (17..=23).map(|n| format!("Lot #{n} ancien")).collect(),
        (2..=6).map(|n| format!("({n}) Lot Moulin")).collect(),
        (1..=5).map(|n| format!("Objets #{n}")).collect(),
        (1..=4).map(|n| format!("brouillon{n}")).collect(),
        [
            "Lot #9   ancien",
            "Lot #2 Moulin",
            "Lot #12 Moulin",
            "Lot #1",
            "Lot #3",
            "Lot-2-Belvedere-copie",
            "Lot-5-Belvedere-copie",
            "Lot-8-Atelier",
            "Carte du phare",
            "Carte du phare refaite",
            "(BRV) LOT VIDE #1",
            "BRV LOT",
            "Belvedere",
            "[LOT CARTE] RP_PHARE",
            "Lot Essai Modele",
            "Petite Gare",
            "aaa",
        ]
        .map(str::to_owned)
        .to_vec(),
    ];
    let anciennes = (9_000_000_001..).zip(series.into_iter().flatten());
    pages.extend(anciennes);
    pages
}
