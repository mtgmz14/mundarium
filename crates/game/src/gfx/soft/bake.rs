//! Pictures of the ground. The slow part, what the ground is made of, is painted once and kept; the quick part, light,
//! snow, shadows and the colours of the season, is repeated as the day goes by.
use super::super::env::Env;
use super::super::{Overlay, REALM};
use super::super::ground::*;
use super::art::*;
use super::raster::LAND;
use super::shade::Shade;
use super::simd::*;
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::*;
use mundarium_sim::util::{hash01, smooth};
use std::sync::Arc;

/// 1, 2, 4, up to 128 texels per cell.
pub const LEVELS: usize = 8;
pub fn texels(lv: usize) -> f32 { (1u32 << lv) as f32 }
/// Cells along one side of a picture.
pub fn span(lv: usize) -> usize { 128 >> lv }

/// What the ground is made of, whatever the season.
#[derive(Default, Clone)]
pub struct Paint {
    /// square root of the lasting colour; over 127 in water, the more the shallower it is, and 0 for what glows by itself
    pub a: Vec<[u8; 4]>,
    /// share of lush grass, faded grass and woodland (in 2/3), how well snow lies
    pub b: Vec<[u8; 4]>,
    /// temperature, normal x and z, openness to the sky
    pub c: Vec<[u8; 4]>,
}

impl Paint {
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { [&self.a, &self.b, &self.c].iter().map(|v| v.capacity() * 4).sum() }
}

/// Everything the light depends on at one moment.
pub struct Light { pub id: u32, pub env: Env, pub pal: [[f32; 4]; PALETTE], pub lamps: Vec<[f32; 3]>, pub dark: bool, pub cast: Arc<Shades>, /** Another map laid over the land, one colour per cell, and its strength. */ pub map: Option<Arc<Overlay>>, pub over: f32 }

/// Tables of shadows for one place of the sun. Two moments that follow each other quickly may share them.
#[derive(Default)]
pub struct Shades {
    pub wide: Shade, /** Sharp shadows around the eye, and around the place where it was before or will be soon. */ pub near: [Shade; 2], /** Which of the two came last. */ pub last: usize,
    /** Shade of the hills alone, two cells to a sample. */ pub hills: Shade, /** When they were begun, in seconds. */ pub laid: f32,
    /// What the eye looked at then, and from how far. Things that it did not see throw no shadow.
    pub eye: (Vec2, f32),
}
impl Shades {
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { let [a, b] = &self.near; [&self.wide, a, b, &self.hills].iter().map(|s| s.weight()).sum() }
    /// The land of a chunk has moved.
    pub fn mend(&mut self, g: &Ground, x: usize, z: usize) { let [a, b] = &mut self.near; for s in [&mut self.wide, a, b, &mut self.hills] { s.mend(g, x, z, CHUNK); } }
    /// The sharp tables, the finer one first.
    #[inline(always)]
    fn sharp(&self) -> [&Shade; 2] { let [a, b] = &self.near; if b.w > 1 && b.res > a.res || a.w < 2 { [b, a] } else { [a, b] } }
    /// Samples to a cell of the best sharp table that covers a whole picture, 0 if there is none.
    pub fn grain(&self, g: &Ground, lv: usize, tx: usize, tz: usize) -> f32 {
        let a = glam::vec2((tx * span(lv)) as f32, (tz * span(lv)) as f32);
        let b = (a + (LAND - 1) as f32 / texels(lv)).min(glam::vec2(g.map.w as f32, g.map.h as f32));
        self.sharp().into_iter().find(|t| t.holds(a, b)).map_or(0.0, |t| t.res)
    }
    /// How much of the sun reaches a point.
    pub fn sun(&self, p: glam::Vec3) -> f32 { let [a, b] = self.sharp(); a.sun(p).or_else(|| b.sun(p)).or_else(|| self.wide.sun(p)).unwrap_or(1.0) }
}
type C3 = [F4; 3];
#[inline(always)] fn c3(v: [f32; 4]) -> C3 { [F4::all(v[0]), F4::all(v[1]), F4::all(v[2])] }
#[inline(always)] fn mix3(a: C3, b: C3, t: F4) -> C3 { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
#[inline(always)] fn mul3(a: C3, k: F4) -> C3 { [a[0] * k, a[1] * k, a[2] * k] }
/// The highest number for the depth of still water, in fiftieths of a cell; beyond it are rivers.
pub const DEEPEST: usize = 118;
/// A soft wave between 0 and 1 with a period of one.
#[inline(always)] fn sway(x: F4) -> F4 { let t = (x - x.floor() - 0.5).abs() * 2.0; t * t * (F4::all(3.0) - t * 2.0) }

/// Foam drawn out along the current: broad strands and thin threads in them. The pattern lies along the nearest two of four
/// directions: if it turned with every point, it would be torn wherever the river bends.
fn threads(t: [(&Tiled, f32); 2], x: f32, z: f32, vx: f32, vz: f32) -> f32 {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const AXES: [(f32, f32); 4] = [(1.0, 0.0), (D, D), (0.0, 1.0), (-D, D)];
    let l = (vx * vx + vz * vz).max(1e-6);
    let (mut sum, mut all) = (0.0, 0.0);
    for (i, (c, s)) in AXES.into_iter().enumerate() {
        let a = vx * c + vz * s;
        let w = a * a / l - 0.5;
        if w <= 0.0 { continue; }
        for ((t, fine), share) in t.into_iter().zip([0.45, 0.55]) {
            let k = t.at((x * c + z * s) * 0.18 * fine + i as f32 * 31.0, (z * c - x * s) * fine + i as f32 * 17.0);
            sum += w * share * ((k >> 8 & 255) as f32 * 0.6 + (k >> 24) as f32 * 0.4);
        }
        all += w;
    }
    sum / (all * 255.0)
}

/// Picture without repetition; samples stop at its edge.
struct Still<'a> { px: &'a [[u8; 4]], w: usize, mx: i32, my: i32 }
impl Still<'_> {
    fn new(px: &[[u8; 4]], w: usize, h: usize) -> Still<'_> { assert!(px.len() == w * h && w > 1 && h > 1); Still { px, w, mx: (w as i32 - 1) * 128 - 1, my: (h as i32 - 1) * 128 - 1 } }
    #[inline(always)] fn places(&self, x: F4, y: F4) -> Four { Four::inside(self.w, [self.mx, self.my], x - 0.5, y - 0.5) }
    #[inline(always)] fn four(&self, x: F4, y: F4) -> [F4; 4] { Self::all([self], x, y)[0] }
    /// Four places in each of several pictures of the same size.
    #[inline(always)]
    fn all<const N: usize>(of: [&Still; N], x: F4, y: F4) -> [[F4; 4]; N] {
        let p = of[0].places(x, y);
        of.map(|s| { assert!(s.w == of[0].w && s.my == of[0].my); unsafe { p.mix(s.px.as_ptr() as *const u32, s.w) } })
    }
}
#[inline(always)]
fn four((t, k): (&Tiled, f32), x: F4, z: f32, off: f32) -> [F4; 4] {
    let o = off * t.side as f32 - 0.5;
    t.four(x * k + o, F4::all(z * k + o))
}

pub const ROW: usize = LAND + 2;
/// Smooth values along one row of texels: elevation, depth of water, current x and z, normal x and z, openness.
pub struct Row { pub y: [f32; ROW], pub depth: [f32; ROW], pub vx: [f32; ROW], pub vz: [f32; ROW], pub nx: [f32; ROW], pub nz: [f32; ROW], pub open: [f32; ROW], pub deep: [f32; ROW] }
impl Row {
    pub fn new() -> Row { Row { y: [0.0; ROW], depth: [0.0; ROW], vx: [0.0; ROW], vz: [0.0; ROW], nx: [0.0; ROW], nz: [0.0; ROW], open: [0.0; ROW], deep: [0.0; ROW] } }
    pub fn fill(&mut self, g: &Ground, x: f32, z: f32, step: f32, all: bool) {
        let v = (z * FINE as f32).clamp(0.0, g.fh as f32 - 1.001);
        let (iz, fz) = (v as usize, v.fract());
        let k = step * FINE as f32;
        let u0 = x * FINE as f32;
        let top = g.fw as f32 - 1.001;
        let (o0, o1) = (iz * g.fw, (iz + 1) * g.fw);
        let (f0, f1) = (&g.fine[o0..o0 + g.fw], &g.fine[o1..o1 + g.fw]);
        let (w0, w1) = (&g.wet[o0..o0 + g.fw], &g.wet[o1..o1 + g.fw]);
        let (n0, n1) = (&g.norm[o0..o0 + g.fw], &g.norm[o1..o1 + g.fw]);
        // Values change only where a new fine square begins.
        let mut at = usize::MAX;
        let (mut a, mut b) = ([0.0f32; 8], [0.0f32; 8]);
        for i in 0..ROW {
            let u = (u0 + k * i as f32).clamp(0.0, top);
            let ix = u as usize;
            let f = u - ix as f32;
            if ix != at {
                let col = |q: usize| -> [f32; 8] {
                    let m = |a: f32, b: f32| a + (b - a) * fz;
                    let y = m(f0[q], f1[q]);
                    let d = m(w0[q][1], w1[q][1]);
                    if !all { return [y, d, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]; }
                    let c = |i: usize| m(n0[q][i] as f32, n1[q][i] as f32) * (1.0 / 255.0);
                    [y, d, m(w0[q][2], w1[q][2]), m(w0[q][3], w1[q][3]), c(0) * 2.0 - 1.0, c(1) * 2.0 - 1.0, c(2), c(3)]
                };
                a = if at.wrapping_add(1) == ix && at != usize::MAX { b } else { col(ix) };
                b = col(ix + 1);
                at = ix;
            }
            let m = |q: usize| a[q] + (b[q] - a[q]) * f;
            self.y[i] = m(0); self.depth[i] = m(1);
            if all { self.vx[i] = m(2); self.vz[i] = m(3); self.nx[i] = m(4); self.nz[i] = m(5); self.open[i] = m(6); self.deep[i] = m(7) * SOUND; }
        }
    }
}
impl Default for Row { fn default() -> Self { Row::new() } }

/// Broken stone under rails; the shader has the same numbers.
const GRAVEL: [f32; 3] = [0.235, 0.208, 0.170];
/// Height of the crowns painted on the ground.
const CROWN: f32 = 1.7;
/// How much of the woodland is painted instead of planted: closed canopies when seen from afar.
pub fn canopy(lv: usize) -> f32 { [1.0, 1.0, 0.55, 0.0, 0.0, 0.0, 0.0, 0.0][lv] }

/// Where along a row of the ground something rare may be near: within two cells. All the rest is spared the search for it.
struct Near<'a> { of: &'a [u8], w: usize, h: usize, on: bool, at: usize, near: [bool; 128 + 2], room: Vec<u8> }
impl Near<'_> {
    /// Without `on` there is nothing of the kind in the whole picture.
    fn new(of: &[u8], w: usize, h: usize, on: bool) -> Near<'_> { Near { of, w, h, on, at: usize::MAX, near: [false; 130], room: vec![] } }
    /// The next row of points lies in the cells of line `z`, `n` of them from `x` on.
    fn row(&mut self, x: usize, z: usize, n: usize) {
        if !self.on || self.at == z { return; }
        self.at = z;
        // Two more cells on both sides; beyond the edge of the land there is nothing.
        let (from, to) = (x.saturating_sub(2), (x + n + 4).min(self.w));
        self.room.clear();
        self.room.resize(n + 6, 0);
        for v in z.saturating_sub(2)..(z + 3).min(self.h) {
            for (o, c) in self.room[from + 2 - x..].iter_mut().zip(&self.of[v * self.w + from..v * self.w + to]) { *o |= *c; }
        }
        for (i, o) in self.near.iter_mut().enumerate().take(n + 2) { *o = self.room[i..i + 5].iter().any(|v| *v != 0); }
    }
    /// Whether it may be near one of the cells from the first to the second, counted from the edge of the picture.
    #[inline(always)]
    fn any(&self, [a, b]: [usize; 2]) -> bool { self.on && self.near[a..=b].iter().any(|n| *n) }
}

pub struct Painter<'a> { pub g: &'a Ground, pub art: &'a Art, pub pal: &'a [[f32; 4]; PALETTE] }

fn hash2(x: f32, y: f32) -> f32 { let q = vec2((x * 0.1031 + y * 0.0973).rem_euclid(1.0), (y * 0.1030 + x * 0.0973).rem_euclid(1.0)); let d = q.x * (q.y + 33.33) + q.y * (q.x + 33.33); ((q.x + q.y + d * 2.0) * d).rem_euclid(1.0) }
fn smf(a: f32, b: f32, x: f32) -> f32 { smooth(a, b, x) }

impl Painter<'_> {
    /// Colour of a field strip, if there is one here.
    #[allow(clippy::too_many_arguments)]
    fn field(&self, p: Vec2, warp: Vec2, grain: f32, [blade, speck]: [f32; 2], clump: f32, midg: f32, step: f32, green: [f32; 3]) -> Option<[f32; 3]> {
        let g = self.g;
        let (w, h) = (g.map.w as i32, g.map.h as i32);
        let f = p + warp * 0.10 - 0.5;
        let (ix, iz) = (f.x.floor() as i32, f.y.floor() as i32);
        let (fx, fz) = (f.x - ix as f32, f.y - iz as f32);
        let mut ids = [-1i32; 4];
        let mut crops = [0u8; 4];
        let ws = [(1.0 - fx) * (1.0 - fz), fx * (1.0 - fz), (1.0 - fx) * fz, fx * fz];
        let mut any = false;
        for i in 0..4 { let c = ((iz + (i as i32 >> 1)).clamp(0, h - 1) * w + (ix + (i as i32 & 1)).clamp(0, w - 1)) as usize; crops[i] = g.map.crop[c]; if crops[i] > 0 { ids[i] = g.map.plot[c] as i32; any = true; } }
        if !any { return None; }
        let (mut best, mut second, mut who) = (0.0f32, 0.0f32, 0usize);
        for i in 0..4 { let sum: f32 = (0..4).filter(|&j| ids[j] == ids[i]).map(|j| ws[j]).sum(); if sum > best + 1e-4 { if ids[i] != ids[who] { second = best; } best = sum; who = i; } else if ids[i] != ids[who] { second = second.max(sum); } }
        if crops[who] == 0 { return None; }
        let crop = crops[who] as f32 / 255.0;
        let plot = ids[who] as u32;
        let ang = (plot & 7) as f32 * std::f32::consts::FRAC_PI_8;
        let u = p.dot(vec2(ang.cos(), ang.sin())) * 3.4 + midg * 0.6;
        let near = smf(0.75, 0.25, 3.4 * step);
        let row = 0.5 + ((u.rem_euclid(1.0) - 0.5).abs() * 2.0 - 0.5) * near;
        let c = |i: usize| [self.pal[i][0], self.pal[i][1], self.pal[i][2]];
        let (mut ripe, mut young) = (c(14), c(13));
        match plot >> 3 & 3 { 2 => { ripe = [0.50, 0.40, 0.13]; young = [young[0] * 0.75, young[1], young[2] * 0.95]; } 3 => { ripe = [0.24, 0.27, 0.06]; young = [young[0] * 0.62, young[1] * 0.86, young[2] * 0.60]; } _ => {} }
        // Pale straw, beaten down by the first frost.
        let pale = crops[who] == mundarium_sim::map::WITHERED;
        if pale { ripe = [0.27, 0.215, 0.125]; }
        let t = smf(0.52, 0.92, crop + grain * 0.10);
        let cover = if pale { 0.62 } else { 1.0 } * smf(0.02, 0.45, crop) * (0.25 + 0.75 * smf(0.95 - crop * 0.95, 0.75 - crop * 0.7, row));
        let furrow = c(15);
        let edge = smf(0.34, 0.12, best - second) * 0.80;
        Some(std::array::from_fn(|i| {
            let leaf = (young[i] + (ripe[i] - young[i]) * t) * (0.86 + 0.20 * (1.0 - row) + grain * 0.25 + clump * 0.12 + blade * 0.80);
            let f = furrow[i] * (0.80 + 0.30 * row + grain * 0.3 + speck * 0.90);
            let v = f + (leaf - f) * cover;
            v + (green[i] * 0.78 - v) * edge
        }))
    }
    /// How much of a road is here, and its sign, see `KINDS` in `ground.rs`.
    fn road(&self, x: f32, z: f32) -> (f32, f32) {
        let w = self.g.map.w * ROAD;
        let h = self.g.map.h * ROAD;
        let (u, v) = ((x * ROAD as f32 - 0.5).clamp(0.0, w as f32 - 1.001), (z * ROAD as f32 - 0.5).clamp(0.0, h as f32 - 1.001));
        let (ix, iz) = (u as usize, v as usize);
        let o = iz * w + ix;
        let r = &self.g.road;
        let (a, b, c, d) = (r[o], r[o + 1], r[o + w], r[o + w + 1]);
        if a[0] | b[0] | c[0] | d[0] == 0 { return (0.0, 0.0); }
        let (fx, fz) = (u - ix as f32, v - iz as f32);
        let m = |i: usize| { let (l, r) = (a[i] as f32 + (b[i] as f32 - a[i] as f32) * fx, c[i] as f32 + (d[i] as f32 - c[i] as f32) * fx); (l + (r - l) * fz) / 255.0 };
        (m(0), m(1))
    }

    /// Paints a part of one picture: columns `r[0]..r[2]`, rows `r[1]..r[3]`.
    pub fn paint(&self, lv: usize, tx: usize, tz: usize, r: [usize; 4], out: &mut Paint) {
        let g = self.g;
        let n = LAND * LAND;
        out.a.resize(n, [0; 4]); out.b.resize(n, [0; 4]); out.c.resize(n, [0; 4]);
        let step = 1.0 / texels(lv);
        let (ox, oz) = ((tx * span(lv)) as f32, (tz * span(lv)) as f32);
        let (w, h) = (g.map.w, g.map.h);
        let (big, midt, fint) = (self.art.noise(83.0, step), self.art.noise(13.0, step), self.art.noise(2.9, step));
        let (floet, wallt) = (self.art.noise(67.0, step), self.art.noise(8.6, step));
        let strands = [self.art.noise(5.65, step), self.art.noise(1.9, step)];
        let turf = self.art.turf(step);
        let stream = self.art.noise(197.0, step);
        // From close by the joints between setts are cut more sharply.
        let joint = match lv { 7.. => 0.86, 6 => 0.80, _ => 0.72 };
        let mats = [Still::new(&g.mats[0], w, h), Still::new(&g.mats[1], w, h), Still::new(&g.mats[2], w, h)];
        let far = canopy(lv);
        let pal = |i: usize| c3(self.pal[i]);
        // Rare things are looked for once per picture.
        let (cx0, cz0) = ((ox as usize).saturating_sub(2), (oz as usize).saturating_sub(2));
        let (cx1, cz1) = ((ox as usize + span(lv) + 3).min(w), (oz as usize + span(lv) + 3).min(h));
        let (mut farms, mut roads, mut lava, mut scars) = (false, false, false, false);
        for z in cz0..cz1 { for c in z * w + cx0..z * w + cx1 { farms |= g.map.crop[c] > 0; roads |= g.ways[c] > 0; lava |= g.cell[c][3] > 0; scars |= g.map.scorch[c] > 8 || g.map.rad[c] > 0 || g.mats[2][c][3] > 0; } }
        let (mut tilth, mut ways) = (Near::new(&g.map.crop, w, h, farms), Near::new(&g.ways, w, h, roads));
        let green0: [f32; 3] = std::array::from_fn(|i| self.pal[2][i] * 0.6 + self.pal[3][i] * 0.4);
        let mut row = Row::new();
        for j in r[1]..r[3].min(LAND) {
            let z = oz + j as f32 * step;
            row.fill(g, ox, z, step, true);
            tilth.row(ox as usize, z as usize, span(lv));
            ways.row(ox as usize, z as usize, span(lv));
            let mut i = r[0] & !3;
            while i < r[2].min(LAND) {
                let xs: [f32; 4] = std::array::from_fn(|k| ox + (i + k) as f32 * step);
                let x = F4::read(&xs);
                let b = four(big, x, z, 0.0);
                let m = four(midt, x, z, 0.37);
                let f = four(fint, x, z, 0.71);
                let wx = (m[1] - 0.5) * 1.5 + (f[1] - 0.5) * 0.35;
                let wz = (m[3] - 0.5) * 1.5 + (f[3] - 0.5) * 0.35;
                let [ma, mb, mc] = Still::all([&mats[0], &mats[1], &mats[2]], x + wx, wz + z);
                let depth = F4::read(&row.depth[i..]);
                let (nx, nz) = (F4::read(&row.nx[i..]), F4::read(&row.nz[i..]));
                let ny = (F4::all(1.0) - nx * nx - nz * nz).max(F4::all(0.02)).sqrt();
                let ao = F4::read(&row.open[i..]);
                let (grain, clump, broad) = (f[0] - 0.5, m[3] - 0.5, b[1] - 0.5);
                // Blades of grass, and grains of earth with little stones among them.
                let [blade, speck] = match turf { Some(t) => { let v = four(t, x, z, 0.0); [v[0] - 0.5, v[1] - 0.5] } None => [F4::all(0.0); 2] };

                let damp = sat(mb[1] + sm(-0.32, 0.05, depth) * 0.9);
                let mut col = mul3(mix3(pal(0), pal(1), damp), grain * 0.35 + speck * 0.75 + 1.0);
                let sand = sm(0.30, 0.62, ma[2] + clump * 0.35);
                let ripple = if lv >= 3 { (sway((x * 0.6 + z + m[1] * 7.0) * 1.43) - 0.5) * 0.07 } else { F4::all(0.0) };
                col = mix3(col, mul3(pal(5), (grain * 0.16 + speck * 0.45 + broad * 0.22 + ripple + 1.0) * (F4::all(1.0) - sm(-0.22, 0.10, depth) * 0.42)), sand);
                let grass = sm(0.16, 0.52, ma[0] + clump * 0.45 + grain * 0.22 + blade * 0.40) * (F4::all(1.0) - sand * 0.55);
                let juicy = sat(ma[1] * 1.15 - 0.05 + broad * 0.50 + clump * 0.24);
                let gb = grain * 0.36 + blade * 1.15 + clump * 0.30 + broad * 0.15 + 1.0;
                col = mul3(col, not(grass));
                let (mut lush, mut faded) = (grass * gb * juicy, grass * gb * not(juicy));
                let wood = sm(0.18, 0.75, mb[0] + clump * 0.35) * (0.80 + 0.12 * far);
                let crown = f[2] * m[0] * 0.75 + (m[2] - 0.5) * 0.3 + 0.62;
                let wb = mix(grain * 0.4 + (blade + speck) * 0.60 + 1.0, crown, F4::all(far));
                let k = not(wood);
                col = mul3(col, k); lush = lush * k; faded = faded * k;
                let mut woods = wood * wb;
                // Rock shows its layers on slopes. The grain of a steep face is seen from the side it looks to, not from above.
                let rock = sm(0.34, 0.66, ma[3] + clump * 0.35 + grain * 0.2);
                let steep = sm(0.95, 0.80, ny) * F4::pick(F4::all(0.0).lt(rock), F4::all(1.0), F4::all(0.0));
                let sheer = F4::all(0.0).lt(steep).bits() != 0;
                let y = F4::read(&row.y[i..]);
                let turn = sm(0.40, 0.60, nx.abs() / (nx.abs() + nz.abs() + 0.001));
                let (mut rough, mut relief) = ([f[1], f[2], f[3]], [F4::all(0.0); 2]);
                if sheer {
                    let k = wallt.1;
                    let o = 0.71 * wallt.0.side as f32 - 0.5;
                    let see = |u: F4, v: F4| wallt.0.four(u * k + o, v * 1.3 * k + o);
                    let (fx, fz) = (see(F4::all(z), y), see(x, y));
                    for (r, q) in rough.iter_mut().zip([1, 2, 3]) { *r = mix(*r, mix(fz[q], fx[q], turn), steep); }
                    if lv >= 3 {
                        let on = F4::all(0.5).lt(turn);
                        let here = F4::pick(on, fx[3], fz[3]);
                        let e = 0.12f32.max(step);
                        let drop = F4::all(e) / ny;
                        relief = [see(F4::pick(on, F4::all(z), x + e), y - nx * drop)[3] - here, see(F4::pick(on, F4::all(z + e), x), y - nz * drop)[3] - here].map(|v| v * rock * steep * (1.3 * 0.12 / e * if lv == 3 { 0.5 } else { 1.0 }));
                    }
                }
                let layer = sway(y * 0.382 + m[2] * 0.477 + broad * 1.432);
                let stone = mul3(mix3(pal(7), pal(6), sat(layer * 0.30 * steep + (rough[0] - 0.5) * 0.5 + broad * 0.6 + (m[0] - 0.5) * 0.6 + 0.34)), (rough[2] * 0.30 + speck * 0.45 * not(steep) + 0.84) * (F4::all(1.0) - sm(0.86, 0.99, rough[1]) * 0.34));
                let mut fade = |col: &mut C3, over: C3, t: F4| { *col = mix3(*col, over, t); let k = not(t); lush = lush * k; faded = faded * k; woods = woods * k; };
                fade(&mut col, stone, rock);
                let worn = sm(0.32, 0.72, mc[0] + clump * 0.55 + grain * 0.25);
                let mut tilled = F4::all(0.0);
                if scars { fade(&mut col, mul3([F4::all(0.115), F4::all(0.108), F4::all(0.105)], f[2] * 0.6 + 0.75), sm(0.2, 0.7, mc[3]) * 0.85); }
                let cells = [(i as f32 * step) as usize, ((i + 3).min(LAND - 1) as f32 * step) as usize];
                if tilth.any(cells) {
                    let (wxa, wza, gr, bl, sp, cl, mg) = (wx.arr(), wz.arr(), grain.arr(), blade.arr(), speck.arr(), clump.arr(), m[1].arr());
                    let mut c = [[0.0f32; 4]; 3];
                    let mut on = [0.0f32; 4];
                    for q in 0..4 { if let Some(v) = self.field(vec2(xs[q], z), vec2(wxa[q], wza[q]), gr[q], [bl[q], sp[q]], cl[q], mg[q], step, green0) { on[q] = 1.0; for s in 0..3 { c[s][q] = v[s]; } } }
                    // Nobody ploughs the water: along a bank the strip and its balk end where the ground gets wet.
                    tilled = F4::read(&on) * (F4::all(1.0) - sm(-0.10, 0.03, depth));
                    if F4::all(0.001).lt(tilled).bits() != 0 { fade(&mut col, [F4::read(&c[0]), F4::read(&c[1]), F4::read(&c[2])], tilled); }
                }
                // Bare rock does not turn into mud, however many feet pass over it.
                fade(&mut col, mul3(pal(11), grain * 0.35 + speck * 0.80 + clump * 0.2 + 0.80), worn * 0.88 * not(tilled) * (F4::all(1.0) - rock * 0.75));
                let mut way = F4::all(0.0);
                if ways.any(cells) {
                    let (fa, fb, gr, sp, cl, mg, ma_) = (f[1].arr(), f[3].arr(), grain.arr(), speck.arr(), clump.arr(), m[1].arr(), m[3].arr());
                    let (up, tall) = (ny.arr(), y.arr());
                    let mut c = [[0.0f32; 4]; 3];
                    let mut on = [0.0f32; 4];
                    for q in 0..4 {
                        let (px, pz) = (xs[q], z);
                        let (rr, rg) = self.road(px + (fa[q] - 0.5) * 0.10, pz + (fb[q] - 0.5) * 0.10);
                        if rr <= 0.0 { continue; }
                        // Broken stone under rails, trodden earth, paving: see `KINDS`.
                        let (stones, rg) = (smf(0.28, 0.08, rg), ((rg - 0.353) * 1.9).clamp(0.0, 1.0));
                        on[q] = smf(0.30, 0.62, rr + (gr[q] * 0.5 + cl[q] * 0.25) * (1.0 - rg * 0.7));
                        if on[q] <= 0.0 { continue; }
                        let ruts = 1.0 - 0.16 * smf(0.55, 0.75, rr) * smf(0.98, 0.80, rr);
                        let dirt = (0.92 + gr[q] * 0.35 + sp[q] * 0.80) * ruts;
                        let (mut sett, mut warm) = (0.86, 0.0);
                        if rg > 0.0 && lv >= 3 {
                            let (cu, cv) = (px * 3.1 + (mg[q] - 0.5) * 1.2, pz * 3.9 + (ma_[q] - 0.5) * 1.2);
                            let cr = cv.floor();
                            let cu = cu + hash2(cr, 3.7) * 4.0;
                            let cc = cu.floor();
                            let d = ((cu - cc - 0.5).abs() * 2.0).max((cv - cr - 0.5).abs() * 2.0);
                            let near = if lv == 3 { 0.35 } else { 1.0 };
                            let mut stone = (0.72 + 0.42 * hash2(cc, cr)) * (0.42 + 0.58 * smf(0.98, joint, d));
                            // Setts would slide down a steep slope. Steps are cut there instead, each at one height.
                            let steep = smf(0.85, 0.72, up[q]);
                            if steep > 0.0 {
                                let s = tall[q] * 4.6 + (mg[q] - 0.5) * 0.7;
                                let k = s.floor();
                                stone += ((0.80 + 0.26 * hash2(k, 5.3)) * (0.40 + 0.60 * smf(0.0, 0.30, s - k)) - stone) * steep;
                            }
                            sett += (stone - 0.86) * near;
                            warm = hash2(cc + 7.0, cr + 7.0) * (1.0 - steep);
                        }
                        sett *= (0.96 + gr[q] * 0.22 + sp[q] * 0.45) * (1.0 - 0.28 * smf(0.62, 0.42, rr) * rg);
                        let k = smf(0.35, 0.65, rg);
                        let tint = [1.0 + 0.05 * warm, 1.0, 1.0 - 0.10 * warm];
                        for s in 0..3 { let (a, b) = (self.pal[11][s] * dirt, self.pal[12][s] * sett * tint[s]); c[s][q] = a + (b - a) * k; }
                        if stones > 0.0 {
                            let one = if lv >= 4 { hash2((px * 12.0 + mg[q]).floor(), (pz * 12.0 + ma_[q]).floor()) } else { 0.5 };
                            // Oil and rust between the rails.
                            let v = (0.62 + 0.42 * one + gr[q] * 0.55 + sp[q] * 0.60) * (1.0 - 0.22 * smf(0.80, 1.0, rr));
                            for s in 0..3 { c[s][q] += (GRAVEL[s] * v - c[s][q]) * stones; }
                        }
                    }
                    // Under water nobody sees whether the ground was paved.
                    way = F4::read(&on) * (F4::all(1.0) - sm(0.02, 0.16, depth));
                    if way.lt(F4::all(0.001)).bits() != 15 { fade(&mut col, [F4::read(&c[0]), F4::read(&c[1]), F4::read(&c[2])], way); }
                }
                if scars {
                    let burn = sm(0.10, 0.75, mb[3] + clump * 0.4 + grain * 0.25) * F4::pick(mb[3].lt(F4::all(0.02)), F4::all(0.0), F4::all(1.0));
                    fade(&mut col, mul3(pal(9), f[3] * 0.6 + 0.55), burn * 0.90);
                    // Poison bleaches what grows and lies in pale streaks on what has burnt.
                    let streak = sm(0.10, 0.42, clump + grain * 0.5);
                    let rad = sm(0.04, 0.55, mc[2] + clump * 0.2 * F4::pick(mc[2].lt(F4::all(0.02)), F4::all(0.0), F4::all(1.0)));
                    fade(&mut col, mul3([F4::all(0.255), F4::all(0.235), F4::all(0.150)], f[3] * 0.5 + clump * 0.4 + 0.75), rad * (F4::all(0.62) + burn * (streak * 0.30 - 0.52)));
                }
                let rest = sm(0.40, 0.80, ny + grain * 0.20 + clump * 0.12) * (F4::all(1.0) - way * 0.55) * (F4::all(1.0) - worn * 0.45) * (F4::all(1.0) - wood * (0.35 * (1.0 - far)));
                let warmth = mb[2] * 80.0 - 40.0;
                let mut temp = warmth + clump * 4.5 + grain * 2.0;
                let mut lie = rest;
                // Small relief that only light can show.
                let (mut nx, mut nz) = (nx, nz);
                if lv >= 3 {
                    let e = 0.035f32.max(step);
                    let hx = four(fint, x + e, z, 0.71)[0] - f[0];
                    let hz = four(fint, x, z + e, 0.71)[0] - f[0];
                    let k = (rock * 0.26 * not(steep) + worn * 0.10 + 0.16) * (match lv { 3 => 0.5, 4 | 5 => 1.0, 6 => 0.80, _ => 0.60 } * 3.0 * (0.035 / e));
                    nx = nx - hx * k - relief[0]; nz = nz - hz * k - relief[1];
                    let l = (nx * nx + nz * nz + ny * ny).sqrt();
                    nx = nx / l; nz = nz / l;
                    col = mul3(col, f[3] * 0.17 + 0.915);
                }
                // Water covers what lies below it.
                let mut d = depth + (m[0] - 0.5) * 0.05;
                let deepest = F4::read(&row.deep[i..]);
                let (vx, vz) = (F4::read(&row.vx[i..]), F4::read(&row.vz[i..]));
                let run = (vx * vx + vz * vz).sqrt();
                if F4::all(-0.25).lt(depth).bits() != 0 {
                    // The rim of a puddle follows every dent in the ground. A brook keeps to its bed, and what is shallow
                    // everywhere stays in one piece.
                    let pool = sm(0.70, 0.45, deepest) * sm(0.07, 0.02, run);
                    let dents = sm(0.06, 0.36, deepest.max(depth)) * 0.80 + 0.20;
                    d = d + ((m[0] - 0.5) * 0.22 * dents + grain * 0.07 * dents * dents - 0.03) * pool * sm(0.30, 0.05, depth);
                }
                let under = F4::all(0.0).lt(d);
                let mut code = (F4::all(127.0) + d * 50.0).max(F4::all(1.0)).min(F4::all(127.0));
                if under.bits() != 0 {
                    let deep = sm(0.15, 5.5, d + (m[1] - 0.5) * 0.9).sqrt();
                    let body = mix3(pal(17), pal(18), deep);
                    // Beyond the shelf the floor drops away: darker water with slow, wide patches in it.
                    let abyss = sm(4.6, 12.5, d + broad * 8.0 + (m[1] - 0.5) * 1.6);
                    let mut body = mix3(body, [F4::all(0.0012), F4::all(0.0145), F4::all(0.052)], abyss * 0.82);
                    // Even there no two miles are alike: currents and clearer water run through it.
                    if F4::all(0.01).lt(abyss).bits() != 0 {
                        let (k, o) = (stream.1, 0.53 * stream.0.side as f32 - 0.5);
                        let s = stream.0.four((x + z * 0.35) * k + o, (F4::all(z) - x * 0.35) * k + o);
                        body = mul3(body, ((s[1] - 0.5) * 1.05 + (s[2] - 0.5) * 0.40) * abyss + 1.0);
                    }
                    let body = mix3(body, [F4::all(0.040), F4::all(0.115), F4::all(0.120)], sm(0.02, 0.24, run) * 0.60);
                    let body = mix3(body, [F4::all(0.16), F4::all(0.20), F4::all(0.13)], mb[1] * 0.30 * sm(0.03, 0.2, run + 0.03));
                    // 1 - exp(-1.35 d), close enough for the eye.
                    // The bed of a river shows only along the banks.
                    let q = (d + sm(0.02, 0.24, run) * sm(0.05, 0.40, d) * 1.6) * 1.35 * 0.25 + 1.0;
                    let thick = sat((F4::all(1.0) - F4::all(1.0) / (q * q * q * q)) * 1.12);
                    // Whatever grew there has long since turned to dark silt.
                    let silt = lush + faded + woods;
                    let floor: C3 = std::array::from_fn(|s| (col[s] + silt * [0.082, 0.098, 0.060][s]) * 0.80);
                    let mut wet = mix3(floor, body, thick);
                    // White water where a river falls.
                    let rush = sm(0.44, 1.12, run) * sm(0.0, 0.10, d);
                    if F4::all(0.01).lt(rush).bits() != 0 {
                        let (r, vx, vz) = (rush.arr(), vx.arr(), vz.arr());
                        let s: [f32; 4] = std::array::from_fn(|q| if r[q] <= 0.01 { 0.0 } else if lv < 2 { r[q] * 0.42 } else { let top = 0.80 - 0.32 * r[q]; smf(top - 0.10, top + 0.12, threads(strands, xs[q], z, vx[q], vz[q])) * r[q].sqrt() });
                        wet = mix3(wet, pal(19), F4::read(&s) * 0.85);
                    }
                    for s in 0..3 { col[s] = F4::pick(under, wet[s], col[s]); }
                    let z0 = F4::all(0.0);
                    lush = F4::pick(under, z0, lush); faded = F4::pick(under, z0, faded); woods = F4::pick(under, z0, woods);
                    let floe = four(floet, x, z, 0.4);
                    // Ice grows from the banks and leaves the current open until the frost is hard; see `light`.
                    temp = F4::pick(under, warmth + floe[3] * 2.6 + f[3] * 0.9 + d.max(F4::all(0.0)).min(F4::all(2.0)) * 2.4 + run * 9.0 + sm(2.0, 7.0, d) * 5.0 + 1.45, temp);
                    lie = F4::pick(under, F4::all(0.92) - sm(0.80, 0.97, m[2]) * 0.30 + (f[1] - 0.5) * 0.12, lie);
                    // Between land and a river lie the numbers of deep water, which is smooth, and not those of the foam at a beach.
                    // On a flat beach one number is as wide as a hand. A little sand strewn in keeps the foam from lying in steps.
                    let sand = f[0] * 37.0 + f[1] * 91.0 + f[2] * 53.0;
                    let sand = sand - sand.floor() - 0.5;
                    // Rivers have a number of their own, far from those where surf rolls. They take it at once: a slow change
                    // would run through all of the others and draw a white thread across the water.
                    // Surf needs deeper water to come from. Along nineteen of twenty shores of a sea there is some within six cells,
                    // a flooded meadow has none. That, too, is told by the number of the deep sea, and at once. The end of the foam
                    // is torn, or it would show how coarse the net of depths is.
                    let rolls = (d * 1.4).max(F4::all(0.6)).lt(deepest * (m[3] * 0.7 + 0.65));
                    let still = F4::pick(rolls, (d * 50.0).min(F4::all(DEEPEST as f32)), F4::all(DEEPEST as f32));
                    let surf = F4::pick(F4::all(0.07).lt(run + (m[1] - 0.5) * 0.09 + (m[3] - 0.5) * 0.06), F4::all(125.0), still);
                    code = F4::pick(under, (F4::all(255.0) - surf + sand).max(F4::all(128.0)).min(F4::all(255.0)), code);
                }
                let enc = |v: F4| (v.max(F4::all(0.0)).sqrt() * 255.0 + 0.5).min(F4::all(255.0)).ints();
                let byte = |v: F4, k: f32| (v.max(F4::all(0.0)) * k + 0.5).min(F4::all(255.0)).ints();
                let (r0, g0, b0, a0) = (enc(col[0]), enc(col[1]), enc(col[2]), code.ints());
                let (l0, f0, w0, s0) = (byte(lush, 170.0), byte(faded, 170.0), byte(woods, 170.0), byte(lie, 255.0));
                let (t0, x0, z0, o0) = (byte(temp + 40.0, 255.0 / 80.0), byte(nx + 1.0, 127.5), byte(nz + 1.0, 127.5), byte(ao, 255.0));
                for k in 0..4 {
                    if i + k >= LAND { break; }
                    let o = j * LAND + i + k;
                    out.a[o] = [r0[k] as u8, g0[k] as u8, b0[k] as u8, a0[k] as u8];
                    out.b[o] = [l0[k] as u8, f0[k] as u8, w0[k] as u8, s0[k] as u8];
                    out.c[o] = [t0[k] as u8, x0[k] as u8, z0[k] as u8, o0[k] as u8 & !1];
                }
                if lava {
                    let (wxa, wza, fr) = (wx.arr(), wz.arr(), f[2].arr());
                    for k in 0..4 {
                        if i + k >= LAND { break; }
                        let c = g.map.cell(vec2(xs[k] + wxa[k] * 0.8, z + wza[k] * 0.8));
                        let l = g.cell[c][3] as f32 / 255.0;
                        if l <= 0.0 { continue; }
                        let hot = (l * 1.5 + (fr[k] - 0.62) * 1.7).clamp(0.0, 1.0);
                        let on = smf(0.0, 0.12, l);
                        let o = j * LAND + i + k;
                        let c = self.art.show(glam::vec3(5.2, 1.05, 0.10) * hot.powf(2.2) + glam::vec3(0.02, 0.015, 0.012));
                        if on > 0.4 { out.a[o] = [c[0], c[1], c[2], 0]; }
                    }
                }
                i += 4;
            }
        }
        if far > 0.0 { self.crowns(lv, tx, tz, r, out); }
    }

    /// Single trees seen from far away: small round caps that catch the light.
    fn crowns(&self, lv: usize, tx: usize, tz: usize, r: [usize; 4], out: &mut Paint) {
        let g = self.g;
        let t = texels(lv);
        let (ox, oz) = ((tx * span(lv)) as i32, (tz * span(lv)) as i32);
        let s = span(lv) as i32;
        let far = canopy(lv);
        for z in (oz - 2).max(0)..(oz + s + 3).min(g.map.h as i32) { for x in (ox - 2).max(0)..(ox + s + 3).min(g.map.w as i32) {
            let c = z as usize * g.map.w + x as usize;
            let k = g.map.tree[c];
            if k == 0 { continue; }
            let rnd = |q: u32| hash01(x, z, q);
            let Some(glam::Vec2 { x: px, y: pz }) = g.stem(x as usize, z as usize) else { continue };
            let size = (0.30 + 0.78 * (g.map.tree_size[c] as f32 / 255.0).sqrt()) * (0.86 + 0.34 * rnd(3));
            let kind = Tree::from_u8(k);
            let (rad, needle) = match kind { Tree::Pine => (0.40, true), Tree::Birch => (0.42, false), Tree::Palm => (0.44, true), Tree::Jungle => (0.72, true), Tree::Acacia => (0.62, true), Tree::Cactus => (0.16, true), Tree::Dead => (0.16, false), _ => (0.60, false) };
            let rad = (rad * size * t).max(0.75);
            let (cx, cz) = ((px - ox as f32) * t, (pz - oz as f32) * t);
            let (x0, x1) = ((cx - rad).ceil().max(r[0] as f32) as usize, ((cx + rad).floor() + 1.0).clamp(0.0, r[2].min(LAND) as f32) as usize);
            let (y0, y1) = ((cz - rad).ceil().max(r[1] as f32) as usize, ((cz + rad).floor() + 1.0).clamp(0.0, r[3].min(LAND) as f32) as usize);
            let tone = (0.74 + 0.42 * rnd(7)) * if kind == Tree::Dead { 0.45 } else { 1.0 };
            let fixed: [f32; 3] = match kind { Tree::Pine => [0.060, 0.098, 0.048], Tree::Palm => [0.150, 0.200, 0.055], Tree::Jungle => [0.070, 0.135, 0.038], Tree::Acacia => [0.175, 0.185, 0.060], Tree::Cactus => [0.130, 0.190, 0.080], _ => [0.0; 3] };
            for v in y0..y1 { for u in x0..x1 {
                let (dx, dz) = ((u as f32 - cx) / rad, (v as f32 - cz) / rad);
                let d = dx * dx + dz * dz;
                if d >= 1.0 { continue; }
                let o = v * LAND + u;
                if out.a[o][3] > 127 { continue; }
                let bright = tone * (1.42 - 0.50 * d) * (0.75 + 0.25 * far);
                // Snow falls through twigs, and spruces stay green under it: a winter forest is dark.
                let snow = (out.b[o][3] as f32 * if needle { 0.16 + 0.14 * d } else { 0.30 }) as u8;
                if needle { out.a[o] = std::array::from_fn(|i| if i < 3 { ((fixed[i] * bright * 1.15).sqrt() * 255.0).min(255.0) as u8 } else { out.a[o][3] }); out.b[o] = [0, 0, 0, snow]; }
                else { out.a[o] = [0, 0, 0, out.a[o][3]]; out.b[o] = [0, 0, (bright * 175.0).min(255.0) as u8, snow]; }
                let n = |q: f32, old: u8| ((q * 0.62 * 127.5 + old as f32).clamp(0.0, 255.0)) as u8;
                out.c[o] = [out.c[o][0], n(dx, out.c[o][1]), n(dz, out.c[o][2]), (255.0 * (1.0 - 0.35 * d)) as u8 | 1];
            } }
        } }
    }
}

/// Lights a painted picture.
#[allow(clippy::too_many_arguments)]
pub fn light(g: &Ground, art: &Art, p: &Paint, l: &Light, lv: usize, tx: usize, tz: usize, r: [usize; 4], out: &mut Vec<u32>) {
    out.resize(LAND * LAND, 0);
    let step = 1.0 / texels(lv);
    let (ox, oz) = ((tx * span(lv)) as f32, (tz * span(lv)) as f32);
    let e = &l.env;
    let far = canopy(lv);
    let one = |v: glam::Vec3| [F4::all(v.x), F4::all(v.y), F4::all(v.z)];
    let (sun, sky, low) = (one(e.sun_col), one(e.sky), one(e.low));
    let bounce = one(e.sun_col * e.sun.y.max(0.0) * 0.055);
    // Even water seen from above. What it mirrors when seen along its face is added by `raster.rs::swell`.
    let wetsun = one(e.sun_col * e.sun.y.max(0.0) * 0.85 * 0.864);
    let wetsky = one(e.sky * 0.95 * 0.864);
    let mirror = one((e.fog * 1.15 + e.sky * 0.5) * 0.040);
    let pal = |i: usize| c3(l.pal[i]);
    let (lush, faded, wood, white) = (mul3(pal(2), F4::all(1.5)), mul3(pal(3), F4::all(1.5)), mul3(mix3(pal(4), pal(10), F4::all(far)), F4::all(1.5)), pal(8));
    let (sx, sy, sz) = (F4::all(e.sun.x), F4::all(e.sun.y), F4::all(e.sun.z));
    let (w, h) = (g.map.w, g.map.h);
    let lampy = l.dark && { let (x0, z0) = ((ox as usize).saturating_sub(1), (oz as usize).saturating_sub(1)); let (x1, z1) = ((ox as usize + span(lv) + 2).min(w), (oz as usize + span(lv) + 2).min(h)); (z0..z1).any(|z| l.lamps[z * w + x0..z * w + x1].iter().any(|c| c[0] > 0.004)) };
    let tint = l.map.as_deref().filter(|_| l.over > 0.0).map(|o| (Still::new(&o.px, w, h), o.lines));
    let veil = one(glam::Vec3::splat(0.25) + e.sky * 0.9 + e.sun_col * 0.22);
    let mut row = Row::new();
    let mut shade = [[0.0f32; ROW]; 2];
    let tables = l.cast.sharp();
    let k_tone = TONE as f32 / TONE_TOP;
    let soft = if lv >= 3 { 0.22 } else { 0.50 };
    let rim = [1.9, 1.3, 0.7, 0.4][lv.min(3)] * if lv > 3 { 0.6 } else { 1.0 };
    for j in r[1]..r[3].min(LAND) {
        let z = oz + j as f32 * step;
        row.fill(g, ox, z, step, false);
        // Shadows from the sharp table around the viewer, otherwise from the one of the whole map.
        // Pictures at the edge of the map know nothing beyond it.
        let (n, inside) = (LAND.min(((w as f32 - ox) / step) as usize + 1), z.min(h as f32));
        let mut from = |t: &Shade| { let [dark, lit] = &mut shade; t.line(ox, inside, step, [&mut dark[..n], &mut lit[..n]]) };
        let have = lv >= 2 && tables.iter().any(|t| from(t)) || from(&l.cast.wide);
        for s in &mut shade { if have { let end = s[n - 1]; s[n..].fill(end); } else { s.fill(-1e6); } }
        let mut i = r[0] & !3;
        while i < r[2].min(LAND) {
            let at = |v: &[[u8; 4]]| -> [u32; 4] { std::array::from_fn(|k| v.get(j * LAND + i + k).map_or(0, |b| u32::from_le_bytes(*b))) };
            let raw = at(&p.a);
            let a = F4::channels(raw);
            let b = F4::channels(at(&p.b));
            let rest = at(&p.c);
            let c = F4::channels(rest);
            // A painted crown stands above the ground, or it would lie in the shade of its own tree.
            let lift = F4::new((rest[0] >> 24 & 1) as f32, (rest[1] >> 24 & 1) as f32, (rest[2] >> 24 & 1) as f32, (rest[3] >> 24 & 1) as f32) * CROWN;
            let depth = F4::read(&row.depth[i..]);
            let y = F4::read(&row.y[i..]) + depth.max(F4::all(0.0));
            // The sun goes down behind something between two heights that lie the wider apart the farther away it is.
            let (dark, lit) = (F4::read(&shade[0][i..]), F4::read(&shade[1][i..]));
            let t = sat((lit - y - lift - 0.05) / (lit - dark + soft));
            let vis = F4::all(1.0) - t * t * (F4::all(3.0) - t * 2.0);
            let water = F4::all(0.5).lt(a[3]);
            let degrees = c[0] * 80.0 - 40.0 + e.heat;
            // Snow comes gently, ice has a rim. From afar the rim is finer than a texel, which shows as much of it as falls there.
            let cold = F4::pick(water, sm(rim, -rim, degrees), sm(1.2, -3.2, degrees));
            let (nx, nz) = (c[1] * 2.0 - 1.0, c[2] * 2.0 - 1.0);
            let ny = (F4::all(1.0) - nx * nx - nz * nz).max(F4::all(0.0)).sqrt();
            let direct = (nx * sx + ny * sy + nz * sz).max(F4::all(0.0)) * vis;
            let hemi = ny * 0.5 + 0.5;
            let ao = c[3];
            let snow = cold * b[3];
            let lamp: C3 = if lampy { let q: [[f32; 3]; 4] = std::array::from_fn(|k| lamp_at(&l.lamps, w, h, ox + (i + k) as f32 * step, z)); std::array::from_fn(|s| F4::new(q[0][s], q[1][s], q[2][s], q[3][s])) } else { [F4::all(0.0); 3] };
            let veiled = tint.as_ref().map(|t| { let xs: [f32; 4] = std::array::from_fn(|k| ox + (i + k) as f32 * step); overlay(t.0.four(F4::read(&xs), F4::all(z)), t.1, water, l.over) });
            // Shaded sides get light from sunlit ground, much more of it from snow.
            let back = (F4::all(1.0) - ny * 0.6) * ao * (cold * 3.0 + 1.0);
            let mut idx = [[0i32; 4]; 3];
            for s in 0..3 {
                let base = a[s] * a[s];
                let soil = mix(base + b[0] * lush[s] + b[1] * faded[s] + b[2] * wood[s], white[s], snow);
                let e = sun[s] * direct + (low[s] + (sky[s] - low[s]) * hemi) * ao + bounce[s] * back + lamp[s] * (ao * 0.45 + 0.55);
                let mut v = soil * e;
                if water.bits() != 0 { let ice = mix(base, white[s] * (0.78 + 0.07 * s as f32), snow); let e = wetsun[s] * vis + wetsky[s] + lamp[s] * 0.8; v = F4::pick(water, ice * e + mirror[s], v); }
                if let Some((dusk, k, ink)) = &veiled { v = mix(v * *dusk, ink[s] * veil[s], *k); }
                idx[s] = (v.max(F4::all(0.0)).sqrt() * k_tone).min(F4::all(TONE as f32)).ints();
            }
            let (snowy, vis) = (snow.arr(), 0);
            let _ = vis;
            for k in 0..4 {
                if i + k >= LAND { break; }
                let code = raw[k] >> 24;
                let o = j * LAND + i + k;
                if code == 0 { let v = p.a[o]; out[o] = (v[0] as u32) << 16 | (v[1] as u32) << 8 | v[2] as u32; continue; }
                // Frozen water lies still.
                let code = if code > 127 && snowy[k] > 0.35 { 1 } else { code };
                out[o] = code << 24 | (art.tone[idx[0][k] as usize] as u32) << 16 | (art.tone[idx[1][k] as usize] as u32) << 8 | art.tone[idx[2][k] as usize] as u32;
            }
            i += 4;
        }
    }
}
/// What a map laid over the land does to it: how much light is left, how much its ink hides, and the ink. Countries have a line
/// along their borders, dark in a light colour and light in a dark one.
#[inline(always)]
fn overlay(o: [F4; 4], lines: bool, water: F4, over: f32) -> (F4, F4, C3) {
    let one = F4::all(1.0);
    let over = F4::pick(water, F4::all(over * 0.6), F4::all(over));
    let col: C3 = std::array::from_fn(|s| o[s] * o[s]);
    if !lines { return (one, o[3] * over, col); }
    let inside = sm(0.46, 0.54, o[3]);
    let line = (inside * sm(0.67, 0.57, o[3]) * REALM[2] * over).min(one);
    let deep = sm(0.34, 0.24, o[0] * 0.30 + o[1] * 0.59 + o[2] * 0.11);
    let dusk = one - F4::pick(water, F4::all(0.0), (one - inside) * REALM[1]) * over;
    let fill = inside * REALM[0] * over;
    // The line lies on the colour, and both on the land.
    let k = one - (one - fill) * (one - line);
    let part = line / k.max(F4::all(1e-4));
    (dusk, k, std::array::from_fn(|s| mix(col[s], mix(col[s] * 0.10, col[s] * 0.5 + 0.28, deep), part)))
}
/// Colour of water as a whole, without its patches: what the painter above makes of a depth, a current and the ice of a winter.
pub fn water_tone(depth: f32, run: f32, shallow: Vec3, deep: Vec3, degrees: f32) -> Vec3 {
    let body = shallow.lerp(deep, smf(0.15, 5.5, depth).sqrt()).lerp(vec3(0.0012, 0.0145, 0.052), smf(4.6, 12.5, depth) * 0.82).lerp(vec3(0.040, 0.115, 0.120), smf(0.02, 0.24, run) * 0.60);
    let q = (depth + smf(0.02, 0.24, run) * smf(0.05, 0.40, depth) * 1.6) * 1.35 * 0.25 + 1.0;
    let ice = smf(1.0, -1.0, degrees + 3.2 + depth.min(2.0) * 2.4 + run * 9.0 + smf(2.0, 7.0, depth) * 5.0) * 0.85;
    vec3(0.30, 0.24, 0.15).lerp(body, ((1.0 - 1.0 / (q * q * q * q)) * 1.12).min(1.0)).lerp(vec3(0.78, 0.85, 0.92), ice)
}
/// Glow of lamps at a point, smooth between cells.
#[inline(always)]
pub fn lamp_at(l: &[[f32; 3]], w: usize, h: usize, x: f32, z: f32) -> [f32; 3] {
    let (u, v) = ((x - 0.5).clamp(0.0, w as f32 - 1.001), (z - 0.5).clamp(0.0, h as f32 - 1.001));
    let (ix, iz) = (u as usize, v as usize);
    let (fx, fz) = (u - ix as f32, v - iz as f32);
    let o = iz * w + ix;
    let (a, b, c, d) = (&l[o], &l[o + 1], &l[o + w], &l[o + w + 1]);
    std::array::from_fn(|i| { let (p, q) = (a[i] + (b[i] - a[i]) * fx, c[i] + (d[i] - c[i]) * fx); p + (q - p) * fz })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;
    use mundarium_sim::util::Rng;
    /// Four places at once give what they give one after the other: in a pattern without an end, and in a picture with edges.
    #[test]
    fn four_places_are_four_times_one() {
        let mut rng = Rng::new(11);
        let mut some = |n: usize| -> Vec<u32> { (0..n).map(|_| rng.next() as u32).collect() };
        let (side, w, h) = (32, 21, 13);
        let mut px = some((side + 1) * (side + 1));
        for i in 0..=side { px[i * (side + 1) + side] = px[i * (side + 1)]; }
        for i in 0..=side { px[side * (side + 1) + i] = px[i]; }
        let endless = Tiled { side, px };
        let flat: Vec<[u8; 4]> = some(w * h).iter().map(|c| c.to_le_bytes()).collect();
        let still = Still::new(&flat, w, h);
        let one = |x: f32, y: f32| {
            let (u, v) = ((((x - 0.5) * 128.0) as i32).clamp(0, still.mx), (((y - 0.5) * 128.0) as i32).clamp(0, still.my));
            unsafe { super::super::art::blend((flat.as_ptr() as *const u32).add((v >> 7) as usize * w + (u >> 7) as usize), w, (u & 127) as u32, (v & 127) as u32) }
        };
        for round in 0..2000 {
            // Far away on both sides of zero, and right on the points.
            let far = [3.0, 80.0, 900.0][round % 3];
            let mut at = || -> [f32; 4] { std::array::from_fn(|i| { let v = rng.range(-far, far); if (round + i).is_multiple_of(7) { v.round() } else { v } }) };
            let (x, y) = (at(), at());
            let (a, b) = (endless.four(F4::read(&x), F4::read(&y)), F4::channels(std::array::from_fn(|i| endless.at(x[i], y[i]))));
            assert_eq!(a.map(F4::arr), b.map(F4::arr), "pattern at {x:?} {y:?}");
            let (a, b) = (still.four(F4::read(&x), F4::read(&y)), F4::channels(std::array::from_fn(|i| one(x[i], y[i]))));
            assert_eq!(a.map(F4::arr), b.map(F4::arr), "picture at {x:?} {y:?}");
        }
    }
    /// Nothing rare is overlooked, wherever the picture lies.
    #[test]
    fn whatever_is_near_is_searched_for() {
        let mut rng = Rng::new(12);
        let (w, h) = (90, 70);
        for round in 0..60 {
            let of: Vec<u8> = (0..w * h).map(|_| rng.chance(0.002) as u8 * 9).collect();
            let n = [1, 2, 16, 64][round % 4];
            let (x, z) = (rng.below(w - n + 1), rng.below(h));
            let mut near = Near::new(&of, w, h, true);
            for z in z..(z + 9).min(h) {
                near.row(x, z, n);
                for a in 0..n + 1 {
                    let b = (a + rng.below(3)).min(n + 1);
                    let there = (0..w * h).any(|c| of[c] > 0 && (c / w).abs_diff(z) <= 2 && c % w + 2 >= x + a && c % w <= x + b + 2);
                    assert!(near.any([a, b]) == there, "cells {a} to {b} from {x}, line {z}: {} instead of {there}", !there);
                }
            }
        }
        assert!(!Near::new(&[9; 100], 10, 10, false).any([0, 3]));
    }
    /// How long it takes to paint a picture of the ground, to light it, and to lay the shadows of a moment.
    /// `MUN=file cargo test --profile fast -p mundarium speed_of_light -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn speed_of_light() {
        let f = std::fs::File::open(std::env::var("MUN").expect("MUN=file")).unwrap();
        let mut w = mundarium_sim::save::read(&mut std::io::BufReader::new(f)).unwrap().1;
        let mut g = Ground::new(w.map.w, w.map.h);
        let mut out = mundarium_sim::view::Frame::default();
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        g.update(&out.chunks);
        let art = Art::new();
        let pal = palette(0.35, 0.0);
        let best = |mut f: Box<dyn FnMut() + '_>| (0..7).map(|_| { let t = std::time::Instant::now(); f(); t.elapsed().as_secs_f64() * 1e3 }).fold(1e9, f64::min);
        let at = w.towns.iter().next().map_or(Vec2::splat(100.0), |t| t.1.pos);
        for (name, day, dark) in [("noon", 0.5, false), ("night", 0.0, true)] {
            let env = Env::new(0.0, day, 0.95, -8.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
            let lamps = vec![[if dark { 0.3 } else { 0.0 }; 3]; g.map.w * g.map.h];
            let mut l = Light { id: 1, env, pal: palette(env.season, env.warm), lamps, dark, cast: Arc::default(), map: None, over: 0.0 };
            let mut c = Shades::default();
            let size = vec2(g.map.w as f32, g.map.h as f32);
            let none = |_: &mut Shade| {};
            let wide = best(Box::new(|| { c.wide.begin(Vec2::ZERO, size, 2.0, env.sun, 0.0); c.wide.advance(&g, &none, None, 1e6); }));
            let near = best(Box::new(|| { c.near[0].begin(at - 40.0, Vec2::splat(80.0), 12.8, env.sun, 0.0); c.near[0].advance(&g, &none, Some(&c.wide), 1e6); }));
            l.cast = Arc::new(c);
            println!("{name}: shadows of the whole map {wide:.1} ms, sharp ones {near:.1} ms");
            for lv in [0, 1, 3, 5] {
                let (tx, tz) = ((at.x / span(lv) as f32) as usize, (at.y / span(lv) as f32) as usize);
                let mut p = Paint::default();
                let mut lit = vec![];
                let painter = Painter { g: &g, art: &art, pal: &pal };
                let a = best(Box::new(|| painter.paint(lv, tx, tz, [0, 0, LAND, LAND], &mut p)));
                let b = best(Box::new(|| light(&g, &art, &p, &l, lv, tx, tz, [0, 0, LAND, LAND], &mut lit)));
                let mut row = Row::new();
                let step = 1.0 / texels(lv);
                let (ox, oz) = ((tx * span(lv)) as f32, (tz * span(lv)) as f32);
                let c = best(Box::new(|| for j in 0..LAND { row.fill(&g, ox, oz + j as f32 * step, step, false); std::hint::black_box(&row.y); }));
                let mut shade = [[0.0f32; ROW]; 2];
                let d = best(Box::new(|| for j in 0..LAND { let [dark, lit] = &mut shade; std::hint::black_box(l.cast.wide.line(ox, (oz + j as f32 * step).min(size.y), step, [&mut dark[..LAND], &mut lit[..LAND]])); std::hint::black_box(&shade); }));
                println!("  level {lv}: painting {a:.2} ms, lighting {b:.2} ms, of which elevation {c:.2} and shadows {d:.2}");
            }
        }
    }
}
