//! Pictures and tables the software renderer needs: tiling noise, patterns of materials, tone curve.
use super::super::noise;
use mundarium_sim::util::{hash01, lerp, smooth};

/// Picture that repeats in both directions. One extra row and column spare the wrap in the inner loop.
pub struct Tiled { pub side: usize, pub px: Vec<u32> }
impl Tiled {
    fn new(p: &[[u8; 4]], side: usize) -> Tiled { let n = side + 1; Tiled { side, px: (0..n * n).map(|i| u32::from_le_bytes(p[(i / n % side) * side + i % n % side])).collect() } }
    /// Smooth sample; coordinates in texels.
    #[inline(always)]
    pub fn at(&self, x: f32, y: f32) -> u32 {
        let (u, v) = ((x * 256.0).floor() as i32, (y * 256.0).floor() as i32);
        let m = self.side as i32 - 1;
        let i = ((v >> 8 & m) as usize) * (self.side + 1) + (u >> 8 & m) as usize;
        unsafe { blend(self.px.as_ptr().add(i), self.side + 1, (u >> 1 & 127) as u32, (v >> 1 & 127) as u32) }
    }
}
/// Mixes four neighbouring pixels; `fu` and `fv` in 1/128.
/// # Safety
/// `p` must point to a picture with at least one more column and row after it.
#[inline(always)]
pub unsafe fn blend(p: *const u32, row: usize, fu: u32, fv: u32) -> u32 {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let (r0, r1) = (_mm_loadl_epi64(p as *const _), _mm_loadl_epi64(p.add(row) as *const _));
        // Weights of the rows are signed bytes, so they are given in 1/64.
        let fv = fv >> 1;
        let m = _mm_maddubs_epi16(_mm_unpacklo_epi8(r0, r1), _mm_set1_epi16((64 - fv | fv << 8) as i16));
        let q = _mm_madd_epi16(_mm_unpacklo_epi16(m, _mm_unpackhi_epi64(m, m)), _mm_set1_epi32((128 - fu | fu << 16) as i32));
        let w = _mm_packs_epi32(_mm_srli_epi32::<13>(q), _mm_setzero_si128());
        _mm_cvtsi128_si32(_mm_packus_epi16(w, w)) as u32
    }
    #[cfg(not(target_arch = "x86_64"))]
    unsafe {
        let (a, b, c, d) = (*p, *p.add(1), *p.add(row), *p.add(row + 1));
        let mut o = 0;
        for s in [0, 8, 16, 24] { let k = |x: u32| x >> s & 255; o |= (((k(a) * (128 - fu) + k(b) * fu) * (128 - fv) + (k(c) * (128 - fu) + k(d) * fu) * fv) >> 14) << s; }
        o
    }
}

/// Side of the largest pattern picture; smaller ones follow for things far away.
pub const PATTERN: usize = 128;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Pattern { Grain, Thatch, Tile, Stone, Plank, Leaf, Strata, Wood, Needle, Turf }
pub const PATTERNS: usize = 10;
/// Pattern texels per unit of the model, along the surface and up the slope.
pub const DENSITY: [[f32; 2]; PATTERNS] = [[61.0, 61.0], [70.0, 34.0], [8.5 * 8.0, 6.5 * 8.0], [3.6 * 16.0, 6.2 * 8.0], [7.0 * 8.0, 24.0], [70.0, 70.0], [5.0, 9.0], [2.2, 12.0], [84.0, 84.0], [115.0, 115.0]];
/// Logarithm of the larger of the two.
pub const FINEST: [f32; PATTERNS] = [5.9307, 6.1293, 6.0875, 5.8480, 5.8074, 6.1293, 3.1699, 3.5850, 6.3923, 6.8455];

pub struct Art {
    pub noise: Vec<Tiled>,
    /// Pattern pictures with half, quarter and eighth sizes; 128 leaves the colour as it is.
    pub cloth: Vec<Vec<Vec<u8>>>,
    /// Small waves in three sizes, `CHOP` points wide. Every row stands there twice, so that it can be read from any place on.
    pub chop: [Vec<i8>; 3],
    /// Foam at the beach, `LACE` points wide, and the run of the surf, `SWAY` points wide.
    pub lace: Vec<[u8; 2]>, pub sway: Vec<u8>,
    pub sheet: super::raster::Sheet,
    /// Display value for the square root of light, as bytes and as numbers.
    pub tone: Vec<u8>,
    pub curve: Vec<f32>,
}
/// Highest square root of light in the tone table.
pub const TONE_TOP: f32 = 3.0;
pub const TONE: usize = 3072;
pub const CHOP: [usize; 3] = [256, 128, 512];
pub const LACE: usize = 128;
pub const SWAY: usize = 128;

/// The same film curve the other renderer applies at the end.
pub fn tone(l: f32) -> f32 {
    let x = l.max(0.0) * 0.37;
    let f = ((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0).powf(1.0 / 2.2);
    lerp(f, f * f * (3.0 - 2.0 * f), 0.18)
}

impl Art {
    pub fn new() -> Art {
        let base = noise::noise();
        let mips = noise::mips(base.clone(), noise::NOISE);
        let noise: Vec<Tiled> = mips.iter().enumerate().map(|(i, p)| Tiled::new(p, noise::NOISE >> i)).collect();
        let raw = |x: usize, y: usize, c: usize| base[(y % noise::NOISE) * noise::NOISE + x % noise::NOISE][c] as f32 / 255.0;
        let q = |v: f32| (v * 128.0).clamp(0.0, 255.0) as u8;
        let mut cloth = vec![];
        for k in 0..PATTERNS {
            let full: Vec<u8> = (0..PATTERN * PATTERN).map(|i| {
                let (x, y) = (i % PATTERN, i / PATTERN);
                let fy = y as f32;
                // The noise repeats every 256 texels, so stretching by whole numbers keeps the pattern seamless.
                let n = |a: usize, b: usize, c: usize| raw(x * a, y * b, c);
                q(match k {
                    0 => 0.88 + 0.24 * n(2, 2, 0),
                    1 => { let b = (fy * 12.0 / PATTERN as f32 + raw(x * 2, 40, 1) * 0.9).fract(); (0.76 + 0.48 * (raw(x * 6, y * 2, 0) * 0.65 + raw(x * 4 + 3, y * 2 + 90, 3) * 0.35)) * (0.84 + 0.16 * smooth(0.0, 0.40, b)) }
                    2 => { let row = y / 8; let u = x + if row % 2 == 1 { 4 } else { 0 }; let h = hash01((u / 8 % 16) as i32, row as i32, 5); let side = if u % 8 == 0 { 0.80 } else { 1.0 }; let low = [0.62, 0.86, 1.0, 1.02, 1.04, 1.04, 1.04, 1.02][7 - y % 8]; (0.85 + 0.30 * h) * side * low }
                    3 => { let row = y / 8; let u = x + if row % 2 == 1 { 8 } else { 0 }; let h = hash01((u / 16 % 8) as i32, row as i32, 9); let edge = if u % 16 == 0 || y % 8 == 0 { 0.72 } else { 1.0 }; (0.88 + 0.24 * h) * edge * (0.92 + 0.16 * n(2, 2, 0)) }
                    4 => { let h = hash01((x / 8) as i32, 3, 11); let edge = if x % 8 == 0 { 0.62 } else { 1.0 }; (0.88 + 0.24 * h) * edge * (0.86 + 0.28 * raw(x * 4, y / 2 * 2, 0)) }
                    5 => 0.52 + 0.86 * raw(x * 2, y * 2, 0) * (0.55 + 0.75 * raw(x * 2 + 31, y * 2 + 77, 3)),
                    6 => { let a = n(2, 2, 0); let b = raw(x * 2, y * 4, 2); 0.74 + 0.36 * a + 0.22 * smooth(0.6, 0.9, b) }
                    7 => { let ring = raw(x * 2, y * 2, 1); let fibre = raw(x / 4 * 2, y * 6, 0); 0.55 + 0.55 * ring + 0.35 * fibre }
                    8 => { let b = raw(x * 4, y * 2, 0); 0.58 + 0.78 * b }
                    // The other renderer smooths between the points of its noise, so it needs less here.
                    _ => 0.62 + 0.45 * n(2, 2, 0) + 0.33 * (raw(x * 6 + 40, y * 4 + 90, 0) + raw(x * 6 + 41, y * 4 + 91, 0)) * 0.5,
                })
            }).collect();
            let mut set = vec![full];
            let mut s = PATTERN;
            while s > 16 { let p = set.last().unwrap(); let m = s / 2; set.push((0..m * m).map(|i| { let (x, y) = (i % m * 2, i / m * 2); ((p[y * s + x] as u32 + p[y * s + x + 1] as u32 + p[(y + 1) * s + x] as u32 + p[(y + 1) * s + x + 1] as u32 + 2) / 4) as u8 }).collect()); s = m; }
            cloth.push(set);
        }
        let chop = [(7, 4, 301, 26.0), (6, 3, 311, 22.0), (5, 3, 331, 13.0)];
        let chop = std::array::from_fn(|k| {
            let (n, (base, oct, seed, size)) = (CHOP[k], chop[k]);
            let one = noise::chop(n, base, oct, seed);
            (0..n * n * 2).map(|i| (one[i / (2 * n) * n + i % n] * size).clamp(-90.0, 90.0) as i8).collect()
        });
        let sheet = super::raster::Sheet::new(&noise::sheet());
        let curve: Vec<f32> = (0..TONE + 4).map(|i| { let r = i as f32 / TONE as f32 * TONE_TOP; tone(r * r) }).collect();
        let tone = curve.iter().map(|v| (v * 255.0 + 0.5) as u8).collect();
        Art { noise, cloth, chop, lace: noise::lace(LACE), sway: noise::sway(SWAY), sheet, tone, curve }
    }
    /// Noise that repeats every `period` cells, at the sharpness that suits a sampling distance of `step` cells.
    pub fn noise(&self, period: f32, step: f32) -> (&Tiled, f32) {
        let m = (step / (period / noise::NOISE as f32)).log2().round().clamp(0.0, 6.0) as usize;
        let t = &self.noise[m];
        (t, t.side as f32 / period)
    }
    /// Display colour of linear light.
    pub fn show(&self, c: glam::Vec3) -> [u8; 3] { c.to_array().map(|v| self.tone[((v.max(0.0).sqrt() * (TONE as f32 / TONE_TOP)) as usize).min(TONE)]) }
}
impl Default for Art { fn default() -> Self { Self::new() } }
