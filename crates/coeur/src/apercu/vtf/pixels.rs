use super::formats::Format;

pub(super) fn decoder_bloc(format: Format, o: &[u8]) -> [[u8; 4]; 16] {
    let lu = |n: usize| o.get(n).copied().unwrap_or(0);
    let mot = |n: usize| u16::from_le_bytes([lu(n), lu(n + 1)]);
    let pixel = match format {
        Format::Dxt1 => return couleurs_dxt(o, true),
        Format::Dxt3 => {
            let mut pixels = couleurs_dxt(o.get(8..).unwrap_or_default(), false);
            for (n, pixel) in pixels.iter_mut().enumerate() {
                pixel[3] = ((lu(n / 2) >> ((n % 2) * 4)) & 0xf) * 17;
            }
            return pixels;
        }
        Format::Dxt5 => {
            let mut pixels = couleurs_dxt(o.get(8..).unwrap_or_default(), false);
            let alphas = alphas_dxt5(lu(0), lu(1));
            let indices = u64::from_le_bytes([lu(2), lu(3), lu(4), lu(5), lu(6), lu(7), 0, 0]);
            for (n, pixel) in pixels.iter_mut().enumerate() {
                pixel[3] = alphas[(indices >> (3 * n) & 7) as usize];
            }
            return pixels;
        }
        Format::Rgba8888 => [lu(0), lu(1), lu(2), lu(3)],
        Format::Abgr8888 => [lu(3), lu(2), lu(1), lu(0)],
        Format::Argb8888 => [lu(1), lu(2), lu(3), lu(0)],
        Format::Bgra8888 => [lu(2), lu(1), lu(0), lu(3)],
        Format::Bgrx8888 | Format::Bgr888 => [lu(2), lu(1), lu(0), 255],
        Format::Rgb888 => [lu(0), lu(1), lu(2), 255],
        Format::I8 => [lu(0), lu(0), lu(0), 255],
        Format::Ia88 => [lu(0), lu(0), lu(0), lu(1)],
        Format::A8 => [255, 255, 255, lu(0)],
        Format::Uv88 => [lu(0), lu(1), 255, 255],
        Format::Bgr565 => rouge_565(mot(0)),
        Format::Rgb565 => {
            let [b, v, r, a] = rouge_565(mot(0));
            [r, v, b, a]
        }
        Format::Bgrx5551 | Format::Bgra5551 => {
            let m = mot(0);
            let a = if format == Format::Bgrx5551 {
                255
            } else {
                etendre(m >> 15, 1)
            };
            [etendre(m >> 10, 5), etendre(m >> 5, 5), etendre(m, 5), a]
        }
        Format::Bgra4444 => {
            let m = mot(0);
            [
                etendre(m >> 8, 4),
                etendre(m >> 4, 4),
                etendre(m, 4),
                etendre(m >> 12, 4),
            ]
        }
        Format::Rgba16 => [lu(1), lu(3), lu(5), lu(7)],
        Format::Rgba16f => {
            let canal = |n: usize| (demi(mot(n)).clamp(0.0, 1.0) * 255.0) as u8;
            [canal(0), canal(2), canal(4), canal(6)]
        }
    };
    let mut pixels = [[0; 4]; 16];
    pixels[0] = pixel;
    pixels
}

pub(super) fn rouge_565(couleur: u16) -> [u8; 4] {
    [
        etendre(couleur >> 11, 5),
        etendre(couleur >> 5, 6),
        etendre(couleur, 5),
        255,
    ]
}

fn etendre(valeur: u16, bits: u32) -> u8 {
    let max = (1u32 << bits) - 1;
    ((u32::from(valeur) & max) * 255 / max) as u8
}

fn couleurs_dxt(o: &[u8], transparence: bool) -> [[u8; 4]; 16] {
    let lu = |n: usize| o.get(n).copied().unwrap_or(0);
    let (a, b) = (
        u16::from_le_bytes([lu(0), lu(1)]),
        u16::from_le_bytes([lu(2), lu(3)]),
    );
    let (ca, cb) = (rouge_565(a), rouge_565(b));
    let melange = |poids_a: u16, poids_b: u16| {
        let total = poids_a + poids_b;
        [0, 1, 2, 3]
            .map(|c| ((u16::from(ca[c]) * poids_a + u16::from(cb[c]) * poids_b) / total) as u8)
    };
    let palette = if a > b || !transparence {
        [ca, cb, melange(2, 1), melange(1, 2)]
    } else {
        [ca, cb, melange(1, 1), [0; 4]]
    };
    let indices = u32::from_le_bytes([lu(4), lu(5), lu(6), lu(7)]);
    std::array::from_fn(|n| palette[(indices >> (2 * n) & 3) as usize])
}

fn alphas_dxt5(a: u8, b: u8) -> [u8; 8] {
    let (x, y) = (u16::from(a), u16::from(b));
    std::array::from_fn(|n| {
        let n = n as u16;
        match n {
            0 => a,
            1 => b,
            _ if a > b => (((8 - n) * x + (n - 1) * y) / 7) as u8,
            6 => 0,
            7 => 255,
            _ => (((6 - n) * x + (n - 1) * y) / 5) as u8,
        }
    })
}

fn demi(mot: u16) -> f32 {
    let signe = if mot >> 15 == 0 { 1.0 } else { -1.0 };
    let exposant = i32::from(mot >> 10 & 0x1f);
    let fraction = f32::from(mot & 0x3ff) / 1024.0;
    match exposant {
        0 => signe * fraction * 2f32.powi(-14),
        31 => signe * f32::MAX,
        _ => signe * (1.0 + fraction) * 2f32.powi(exposant - 15),
    }
}
