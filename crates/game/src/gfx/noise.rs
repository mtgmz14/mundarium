//! Tiling noise and particle pictures, painted once at start and shared by both renderers.
use mundarium_sim::util::{lerp, sat, smooth};

pub const NOISE: usize = 256;
fn hash(x: i32, y: i32, s: u32) -> f32 { let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ s.wrapping_mul(0xc2b2_ae3d); h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d); h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39); ((h ^ (h >> 15)) & 0xffffff) as f32 / 16_777_215.0 }
/// Value noise that repeats every `period` lattice steps.
fn value(x: f32, y: f32, period: i32, s: u32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let (u, v) = (fx * fx * fx * (fx * (fx * 6.0 - 15.0) + 10.0), fy * fy * fy * (fy * (fy * 6.0 - 15.0) + 10.0));
    let h = |a: i32, b: i32| hash((ix + a).rem_euclid(period), (iy + b).rem_euclid(period), s);
    lerp(lerp(h(0, 0), h(1, 0), u), lerp(h(0, 1), h(1, 1), u), v)
}
fn fbm(x: f32, y: f32, base: i32, oct: u32, s: u32) -> f32 {
    let (mut a, mut sum, mut f) = (0.5, 0.0, 1.0);
    for o in 0..oct { sum += a * value(x * f * base as f32, y * f * base as f32, base * f as i32, s + o * 17); a *= 0.5; f *= 2.0; }
    sum / (1.0 - 0.5f32.powi(oct as i32))
}
fn spread(v: f32) -> u8 { (sat((v - 0.5) * 1.75 + 0.5) * 255.0) as u8 }

/// Four kinds of roughness: grain, soft blotches, ridges and medium clumps.
pub fn noise() -> Vec<[u8; 4]> {
    let n = NOISE as f32;
    (0..NOISE * NOISE).map(|i| {
        let (x, y) = ((i % NOISE) as f32 / n, (i / NOISE) as f32 / n);
        let r = 1.0 - (fbm(x, y, 9, 4, 71) * 2.0 - 1.0).abs() * 1.6;
        [spread(fbm(x, y, 40, 3, 11)), spread(fbm(x, y, 5, 4, 23)), (sat(r) * 255.0) as u8, spread(fbm(x, y, 16, 3, 41))]
    }).collect()
}

/// Particle pictures in a 4x4 sheet.
pub const SHEET: usize = 512;
pub const CELL: usize = SHEET / 4;
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pic { Glow, Smoke, Flame, Spark, Ring, Foam, Flake, Cloud, Smoke2, Cloud2, Star, Shadow, Splash, Leaf, Mist, Dust, /** A plain thin line; it has no place in the sheet. */ Line }

/// How dark a soft shadow is at a share `r` of the way from its middle to its edge.
pub fn blot(r: f32) -> f32 { smooth(1.0, 0.15, r) * 0.75 }
pub fn sheet() -> Vec<[u8; 4]> {
    let mut out = vec![[0u8; 4]; SHEET * SHEET];
    for k in 0..16usize {
        for y in 0..CELL { for x in 0..CELL {
            let (u, v) = ((x as f32 + 0.5) / CELL as f32 * 2.0 - 1.0, (y as f32 + 0.5) / CELL as f32 * 2.0 - 1.0);
            let r = (u * u + v * v).sqrt();
            let a = v.atan2(u);
            let edge = smooth(0.98, 0.80, r);
            let puff = |s: u32, soft: f32| { let n = fbm(u * 0.5 + 0.5, v * 0.5 + 0.5, 4, 4, s); let d = 1.0 - r * 1.05 + (n - 0.5) * 1.05; (smooth(0.0, soft, d) * edge, 0.68 + 0.32 * sat(n * 0.9 - v * 0.42 + 0.18)) };
            let (al, lum) = match k {
                0 => ((1.0 - r).max(0.0).powf(2.4), 1.0),
                1 => puff(5, 0.55), 8 => puff(91, 0.60), 7 => puff(33, 0.42), 9 => puff(57, 0.42), 15 => puff(77, 0.75),
                2 => { let w = 0.52 * smooth(-1.0, 0.25, v) * smooth(1.05, 0.55, v) + 0.03; let n = fbm(u * 0.5 + 0.5, v * 0.5 + 0.5, 5, 3, 19) - 0.5; (smooth(1.0, 0.15, (u + n * 0.45 * (1.0 - v)).abs() / w) * smooth(1.0, 0.7, v), 0.72 + 0.28 * smooth(-0.4, 0.8, v)) }
                3 => (smooth(1.0, 0.0, u.abs() * 1.3) * smooth(1.0, 0.2, v.abs()), 1.0),
                4 => (smooth(0.16, 0.0, (r - 0.80).abs()), 1.0),
                // Water beaten white: threads drawn out along the current, with holes between them, not a cloud.
                5 => {
                    let (x, y) = (u * 0.5 + 0.5, v * 0.5 + 0.5);
                    let bend = (fbm(x, y, 3, 2, 219) - 0.5) * 0.22;
                    let (n, thread) = (fbm(x, y, 4, 3, 211), fbm(x + bend, y * 0.30, 9, 3, 223));
                    (sat(smooth(0.47, 0.68, thread) * 0.95 + smooth(0.62, 0.80, n) * 0.35) * smooth(0.96, 0.25, r + (n - 0.5) * 0.9) * edge, 1.0)
                }
                6 => { let s = ((a * 3.0).cos().abs()).powf(6.0); (smooth(0.9, 0.2, r) * (0.35 + 0.65 * s), 1.0) }
                10 => { let s = (0.05 / (u.abs() + 0.02)).min(1.0) * (1.0 - v.abs()).max(0.0) + (0.05 / (v.abs() + 0.02)).min(1.0) * (1.0 - u.abs()).max(0.0); ((s * 0.5 + (1.0 - r).max(0.0).powi(4)) * edge, 1.0) }
                11 => (blot(r), 0.0),
                12 => { let n = fbm(a / std::f32::consts::TAU + 0.5, r * 0.25, 9, 2, 3); (smooth(0.22, 0.0, (r - 0.55 - n * 0.3).abs()) * edge, 1.0) }
                13 => (smooth(0.55, 0.45, (u * 0.8).hypot(v * 1.6)), 0.85 + 0.15 * (u * 3.0).sin()),
                _ => { let n = fbm(u * 0.5 + 0.5, v * 0.5 + 0.5, 3, 4, 127); (smooth(0.95, 0.0, r) * (0.45 + 0.55 * n), 0.9 + 0.1 * n) }
            };
            let l = (lum * 255.0) as u8;
            out[(k / 4 * CELL + y) * SHEET + k % 4 * CELL + x] = [l, l, l, (sat(al) * 255.0) as u8];
        } }
    }
    out
}

/// Slopes of small water waves, tiling, and in the other two channels what covers the ground, see [`turf`].
pub fn wave() -> Vec<[u8; 4]> {
    let n = NOISE;
    let h: Vec<f32> = (0..n * n).map(|i| { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); fbm(x, y, 7, 4, 301) + 0.6 * (1.0 - (fbm(x, y, 5, 3, 377) * 2.0 - 1.0).abs()) }).collect();
    let at = |x: usize, y: usize| h[(y % n) * n + x % n];
    let turf = turf();
    (0..n * n).map(|i| { let (x, y) = (i % n, i / n); let k = 14.0; let q = |v: f32| (sat(v * k * 0.5 + 0.5) * 255.0) as u8; [q(at(x + 1, y) - at(x + n - 1, y)), q(at(x, y + 1) - at(x, y + n - 1)), turf[i][0], turf[i][1]] }).collect()
}
/// The picture of [`turf`] repeats after so many cells; the shader has the same number.
pub const TURF: f32 = 1.9;
/// What covers the ground from close by, tiling: blades of grass lying one over the other, and grains of earth with little stones
/// among them. Seen from afar both are an even grey.
pub fn turf() -> Vec<[u8; 2]> {
    let n = NOISE as i32;
    let at = |x: i32, y: i32| (y.rem_euclid(n) * n + x.rem_euclid(n)) as usize;
    let (mut blades, mut grains) = (vec![0.0f32; (n * n) as usize], vec![0.0f32; (n * n) as usize]);
    // Blades lean in one direction, more or less, and get lighter towards the tip.
    for k in 0..3400 {
        let r = |s: u32| hash(k, 7, 500 + s);
        let (x, y) = (r(0) * n as f32, r(1) * n as f32);
        let (lean, bend, long) = ((r(2) - 0.5) * 2.3, (r(3) - 0.5) * 0.09, 7.0 + 11.0 * r(4));
        let shade = (r(5) - 0.5) * 1.5;
        let mut t = 0.0;
        while t < long {
            let a = lean + bend * t;
            let (px, py) = (x + a.sin() * t, y - a.cos() * t);
            let (ix, iy) = (px.floor() as i32, py.floor() as i32);
            for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let near = (1.15 - (px - (ix + i) as f32).hypot(py - (iy + j) as f32)).clamp(0.0, 1.0) * (1.0 - t / long * 0.45);
                let o = &mut blades[at(ix + i, iy + j)];
                *o += (shade + t / long * 0.55 - 0.28 - *o) * near * 0.75;
            }
            t += 0.6;
        }
    }
    for (i, o) in grains.iter_mut().enumerate() {
        let (x, y) = ((i as i32 % n) as f32 / n as f32, (i as i32 / n) as f32 / n as f32);
        *o = (fbm(x, y, 61, 2, 611) - 0.5) * 1.7 + (hash(i as i32, 3, 617) - 0.5) * 0.35;
    }
    // Stones have a light side and a dark one, and a shadow beside them.
    for k in 0..900 {
        let r = |s: u32| hash(k, 9, 700 + s);
        let (x, y, size, shade) = (r(0) * n as f32, r(1) * n as f32, 0.9 + 2.6 * r(2) * r(2), (r(3) - 0.45) * 0.7);
        let (turn, flat) = (r(4) * 3.1, 0.62 + 0.38 * r(5));
        let m = size.ceil() as i32 + 1;
        for j in -m..=m { for i in -m..=m {
            let (dx, dy) = ((x.floor() as i32 + i) as f32 - x, (y.floor() as i32 + j) as f32 - y);
            let (u, v) = (dx * turn.cos() + dy * turn.sin(), (dy * turn.cos() - dx * turn.sin()) / flat);
            let inside = sat(size + 0.5 - u.hypot(v));
            if inside > 0.0 { let o = &mut grains[at(x.floor() as i32 + i, y.floor() as i32 + j)]; *o += (shade - (dx + dy) / size * 0.42 - *o) * inside; }
        } }
    }
    // The mean has to be the middle, or the ground would change its colour with the distance.
    let even = |v: &[f32], deep: f32| -> Vec<u8> {
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        let wide = (v.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / v.len() as f32).sqrt();
        v.iter().map(|v| (sat(0.5 + (v - mean) / wide * deep) * 255.0 + 0.5) as u8).collect()
    };
    even(&blades, 0.19).into_iter().zip(even(&grains, 0.17)).map(|(a, b)| [a, b]).collect()
}
/// Slopes of small waves as light from one side shows them, `n` points wide and repeating, usually between -1 and 1. The crests
/// are drawn out across the light.
pub fn chop(n: usize, base: i32, oct: u32, s: u32) -> Vec<f32> {
    // Leaning the noise over by its whole width stretches it, and its edges still match.
    let h: Vec<f32> = (0..n * n).map(|i| { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); let x = (x + y).fract(); fbm(x, y, base, oct, s) + 0.6 * (1.0 - (fbm(x, y, base - 2, oct - 1, s + 76) * 2.0 - 1.0).abs()) }).collect();
    let at = |x: usize, y: usize| h[y % n * n + x % n];
    let slope: Vec<f32> = (0..n * n).map(|i| { let (x, y) = (i % n, i / n); (at(x + 1, y) - at(x + n - 1, y)) * 0.53 + (at(x, y + 1) - at(x, y + n - 1)) * 0.85 }).collect();
    let mean = (slope.iter().map(|v| v * v).sum::<f32>() / slope.len() as f32).sqrt();
    slope.into_iter().map(|v| v / mean).collect()
}
/// Foam at a beach: how much of it holds together, and how ragged the rim of the water is.
pub fn lace(n: usize) -> Vec<[u8; 2]> {
    (0..n * n).map(|i| {
        let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32);
        let ridge = 1.0 - (fbm(x, y, 9, 4, 71) * 2.0 - 1.0).abs() * 1.6;
        [(sat((sat(ridge) + spread(fbm(x, y, 16, 3, 41)) as f32 / 255.0 * 0.45) / 1.45) * 255.0) as u8, spread(fbm(x, y, 20, 3, 11))]
    }).collect()
}
/// By how much of a wave the surf runs ahead from place to place.
pub fn sway(n: usize) -> Vec<u8> { (0..n * n).map(|i| spread(fbm((i % n) as f32 / n as f32, (i / n) as f32 / n as f32, 8, 3, 23))).collect() }
/// Smaller and smaller versions of a square picture.
pub fn mips(base: Vec<[u8; 4]>, side: usize) -> Vec<Vec<[u8; 4]>> {
    let mut out = vec![base];
    let mut n = side;
    while n > 1 {
        let p = out.last().unwrap();
        let m = n / 2;
        out.push((0..m * m).map(|i| { let (x, y) = (i % m * 2, i / m * 2); std::array::from_fn(|c| ((p[y * n + x][c] as u32 + p[y * n + x + 1][c] as u32 + p[(y + 1) * n + x][c] as u32 + p[(y + 1) * n + x + 1][c] as u32 + 2) / 4) as u8) }).collect());
        n = m;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_covers_the_ground_repeats_without_a_seam() {
        let (n, t) = (NOISE, turf());
        for k in 0..2 {
            let at = |x: usize, y: usize| t[(y % n) * n + x % n][k] as i32;
            // From afar only the mean is left. It must not make the ground lighter or darker.
            let mean = t.iter().map(|p| p[k] as f32).sum::<f32>() / t.len() as f32;
            assert!((mean - 127.5).abs() < 2.0, "{k}: {mean}");
            // Across the edge neighbours differ no more than anywhere else.
            let step = |x: usize| (0..n).map(|y| (at(x + 1, y) - at(x, y)).abs() + (at(y, x + 1) - at(y, x)).abs()).sum::<i32>() as f32 / n as f32;
            let inside = (0..n - 1).map(step).sum::<f32>() / (n - 1) as f32;
            assert!(inside > 10.0, "{k} has something to show: {inside}");
            assert!((step(n - 1) - inside).abs() < inside * 0.35, "{k}: {} at the edge, {inside} inside", step(n - 1));
        }
    }
}
