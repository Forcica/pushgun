#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Rgba8888,
    Abgr8888,
    Rgb888,
    Bgr888,
    Rgb565,
    I8,
    Ia88,
    A8,
    Argb8888,
    Bgra8888,
    Dxt1,
    Dxt3,
    Dxt5,
    Bgrx8888,
    Bgr565,
    Bgrx5551,
    Bgra4444,
    Bgra5551,
    Uv88,
    Rgba16f,
    Rgba16,
}

impl Format {
    pub(super) fn de(numero: u32) -> Option<Self> {
        Some(match numero {
            0 => Self::Rgba8888,
            1 => Self::Abgr8888,
            2 | 9 => Self::Rgb888,
            3 | 10 => Self::Bgr888,
            4 => Self::Rgb565,
            5 => Self::I8,
            6 => Self::Ia88,
            8 => Self::A8,
            11 => Self::Argb8888,
            12 => Self::Bgra8888,
            13 | 20 => Self::Dxt1,
            14 => Self::Dxt3,
            15 => Self::Dxt5,
            16 => Self::Bgrx8888,
            17 => Self::Bgr565,
            18 => Self::Bgrx5551,
            19 => Self::Bgra4444,
            21 => Self::Bgra5551,
            22 => Self::Uv88,
            23 | 26 => Self::Rgba8888,
            24 => Self::Rgba16f,
            25 => Self::Rgba16,
            _ => return None,
        })
    }

    pub(super) fn bloc(self) -> (usize, usize) {
        match self {
            Self::Dxt1 => (4, 8),
            Self::Dxt3 | Self::Dxt5 => (4, 16),
            Self::I8 | Self::A8 => (1, 1),
            Self::Rgb888 | Self::Bgr888 => (1, 3),
            Self::Rgb565
            | Self::Ia88
            | Self::Bgr565
            | Self::Bgrx5551
            | Self::Bgra4444
            | Self::Bgra5551
            | Self::Uv88 => (1, 2),
            Self::Rgba16f | Self::Rgba16 => (1, 8),
            _ => (1, 4),
        }
    }

    pub(super) fn taille(self, largeur: usize, hauteur: usize) -> usize {
        let (cote, octets) = self.bloc();
        largeur.div_ceil(cote) * hauteur.div_ceil(cote) * octets
    }
}

pub(super) fn nom_du_format(numero: u32) -> String {
    const NOMS: [&str; 30] = [
        "RGBA8888",
        "ABGR8888",
        "RGB888",
        "BGR888",
        "RGB565",
        "I8",
        "IA88",
        "P8",
        "A8",
        "RGB888",
        "BGR888",
        "ARGB8888",
        "BGRA8888",
        "DXT1",
        "DXT3",
        "DXT5",
        "BGRX8888",
        "BGR565",
        "BGRX5551",
        "BGRA4444",
        "DXT1",
        "BGRA5551",
        "UV88",
        "UVWQ8888",
        "RGBA16161616F",
        "RGBA16161616",
        "UVLX8888",
        "R32F",
        "RGB323232F",
        "RGBA32323232F",
    ];
    match NOMS.get(numero as usize) {
        Some(nom) => (*nom).to_owned(),
        None => format!("VTF {numero}"),
    }
}
