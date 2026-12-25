//! Trees as pictures: every kind is painted from the current angle and light, then stamped thousands of times.
use super::super::cam::View;
use super::super::env::Env;
use super::super::mesh::{Mesh, mat};
use super::super::scene::Library;
use super::art::*;
use super::raster::{P, spans};
use glam::{Vec3, Vec3A, vec3, vec3a};
use mundarium_sim::util::smooth;
use std::sync::atomic::{AtomicU8, Ordering};

/// Pixels per unit of the painted sizes.
pub const SIZES: [f32; 8] = [9.0, 14.0, 21.0, 32.0, 48.0, 72.0, 108.0, 150.0];
/// Different looks of one kind: three shapes, each from two sides.
pub const LOOKS: usize = 6;
const SNOWS: usize = 3;
const KINDS: usize = 10;

pub struct Image { pub w: usize, pub h: usize, /** Foot of the tree in pixels from the left and from the top. */ pub foot: (f32, f32), /** How much nearer to the eye than its foot the tree is: at the height of the foot in the picture, and for every unit above it. */ pub lean: (f32, f32), pub ppu: f32, pub tex: Vec<u32>, /** Ends of the visible part of every row. */ pub rim: Vec<(u16, u16)>, /** What is left of the colours when no sun falls on the tree. */ pub shade: Vec3, made: Made, /** When it was last asked for. */ used: u64 }
#[derive(Clone, Copy)]
struct Made { sun: Vec3, pub light: Vec3, autumn: f32, bare: f32, fwd: Vec3, at: u64 }

pub struct Grove { pub images: Vec<Option<Image>>, wanted: Vec<AtomicU8>, frame: u64, pub painted: usize, /** The picture looked at last by [`Self::tidy`]. */ eye: usize }
/// So many frames after it was last asked for, a picture goes. The seasons bring other ones, and far places too.
pub const LASTS: u64 = 10_000;

pub fn key(kind: usize, look: usize, size: usize, snow: usize) -> usize { ((kind * LOOKS + look) * SIZES.len() + size) * SNOWS + snow }
/// Light by which pictures are compared: what a leaf in the open receives.
pub fn level(e: &Env) -> Vec3 { e.sun_col * 0.62 + e.sky * 0.85 }

impl Grove {
    pub fn new() -> Grove { let n = KINDS * LOOKS * SIZES.len() * SNOWS; Grove { images: (0..n).map(|_| None).collect(), wanted: (0..n).map(|_| AtomicU8::new(0)).collect(), frame: 0, painted: 0, eye: 0 } }
    /// The picture for a tree, or the closest one there is; asks for the right one if it is missing.
    #[inline]
    pub fn find(&self, kind: usize, look: usize, px: f32, snow: f32) -> Option<usize> {
        let size = SIZES.partition_point(|s| *s < px * 0.92).min(SIZES.len() - 1);
        let snow = ((snow * 2.0 + 0.5) as usize).min(2);
        let k = key(kind, look, size, snow);
        self.wanted[k].store(1, Ordering::Relaxed);
        if self.images[k].is_some() { return Some(k); }
        let sizes = (1..4).flat_map(|d| [size + d, size.wrapping_sub(d)]).filter(|s| *s < SIZES.len()).map(|s| key(kind, look, s, snow));
        let other = sizes.chain((0..SNOWS).map(|s| key(kind, look, size, s))).find(|k| self.images[*k].is_some());
        // What stands in for something else is in use as well.
        if let Some(o) = other { self.wanted[o].fetch_or(2, Ordering::Relaxed); }
        other
    }
    /// Colour change between the light in a picture and the light of now.
    pub fn light_of(&self, k: usize) -> Vec3 { self.images[k].as_ref().map_or(Vec3::ONE, |i| i.made.light) }

    /// What to paint next: trees asked for in the last frame, then the oldest pictures. `spare` is processor time in milliseconds.
    /// While the world rushes past (`rush`) a tree may be seen a little from the wrong side.
    pub fn plan(&mut self, env: &Env, view: &View, spare: f32, rush: bool) -> Vec<Seedling> {
        self.frame += 1;
        let (fwd, frame) = (view.fwd, self.frame);
        let light = level(env);
        let (autumn, bare) = (env.autumn(), env.bare());
        let mut todo: Vec<(f32, usize)> = vec![];
        let least = if rush { 1.0 } else { 0.30 };
        for (k, w) in self.wanted.iter_mut().enumerate() {
            let asked = std::mem::take(w.get_mut());
            if asked == 0 { continue; }
            let cost = (SIZES[k / SNOWS % SIZES.len()] / 48.0).powi(2);
            match &mut self.images[k] {
                None => todo.push((1e3 - cost, k)),
                Some(i) => {
                    i.used = frame;
                    let m = &i.made;
                    let off = m.fwd.angle_between(fwd) * 14.0 + m.sun.angle_between(env.sun) * 5.0 + (m.light - light).length() / (light.length() + 0.05) * 1.2 + (m.autumn - autumn).abs() * 8.0 + (m.bare - bare).abs() * 8.0;
                    if off > least && asked & 1 != 0 { todo.push((off * (1.0 + (frame - m.at) as f32 * 0.02), k)); }
                }
            }
        }
        self.tidy();
        todo.sort_by(|a, b| b.0.total_cmp(&a.0));
        let made = Made { sun: env.sun, light, autumn, bare, fwd, at: frame };
        let mut time = spare;
        let mut out = vec![];
        for (u, k) in todo {
            let c = 0.35 + (SIZES[k / SNOWS % SIZES.len()] / 48.0).powi(2) * 2.0;
            // Trees with no picture at all come first and may take three times as long.
            if !out.is_empty() && time - c < if u > 500.0 { -spare * 2.0 } else { 0.0 } { break; }
            time -= c;
            out.push(Seedling { key: k, made, image: None });
        }
        self.painted = out.len();
        out
    }
    pub fn collect(&mut self, done: Vec<Seedling>) { for s in done { if s.image.is_some() { self.images[s.key] = s.image; } } }
    /// Looks at a few pictures before every frame and drops those that nobody has needed for a long time.
    fn tidy(&mut self) {
        for _ in 0..8 { self.eye = (self.eye + 1) % self.images.len(); let i = &mut self.images[self.eye]; if i.as_ref().is_some_and(|i| i.used + LASTS < self.frame) { *i = None; } }
    }
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { self.images.iter().flatten().map(|i| i.tex.capacity() * 4 + i.rim.capacity() * 4).sum() }
    pub fn clear(&mut self) { for i in &mut self.images { *i = None; } }
}
/// A picture of a tree on its way.
pub struct Seedling { key: usize, made: Made, image: Option<Image> }
impl Seedling {
    pub fn grow(&mut self, lib: &Library, art: &Art, env: &Env, view: &View) {
        let k = self.key;
        let (snow, size, look, kind) = (k % SNOWS, k / SNOWS % SIZES.len(), k / SNOWS / SIZES.len() % LOOKS, k / SNOWS / SIZES.len() / LOOKS);
        let mesh = &lib.meshes[lib.tree(kind as u8, look % 3, false)];
        let seed = [0.10, 0.83, 0.47, 0.62, 0.28, 0.95][look];
        let two = [0.55, 0.30, 0.82, 0.12, 0.68, 0.45][look];
        let yaw = [0.0, 0.0, 0.0, 2.5, 3.4, 2.9][look];
        self.image = Some(paint(mesh, art, env, view, yaw, SIZES[size], snow as f32 * 0.5, seed, two, self.made));
    }
}
impl Default for Grove { fn default() -> Self { Self::new() } }

fn lin(c: u8) -> f32 { (c as f32 / 255.0).powf(2.2) }

/// One tree in full quality: every sample is lit on its own, leaves have ragged edges and shade each other.
#[allow(clippy::too_many_arguments)]
fn paint(m: &Mesh, art: &Art, e: &Env, v: &View, yaw: f32, ppu: f32, snow: f32, seed: f32, two: f32, made: Made) -> Image {
    if m.index.is_empty() { return Image { w: 1, h: 1, foot: (0.0, 1.0), lean: (0.0, 0.0), ppu, tex: vec![0], rim: vec![(u16::MAX, 0)], shade: Vec3::ONE, made, used: made.at }; }
    let ss = if ppu > 100.0 { 1 } else { 2 };
    let k = ppu * ss as f32;
    let (s, c) = yaw.sin_cos();
    let turn = |p: [f32; 3]| vec3(p[0] * c - p[2] * s, p[1], p[0] * s + p[2] * c);
    let pos: Vec<Vec3> = m.verts.iter().map(|q| turn(q.pos)).collect();
    let flat = |p: Vec3| P { x: p.dot(v.right) * k, y: -p.dot(v.up) * k, z: -p.dot(v.fwd) };
    let mut scr: Vec<P> = pos.iter().map(|p| flat(*p)).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &scr { x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y); }
    let sf = ss as f32;
    // The foot sits on a whole pixel, so that all sizes line up.
    let (ox, oy) = ((x0 / sf - 1.0).floor() * sf, (y0 / sf - 1.0).floor() * sf);
    let (w, h) = (((x1 - ox) / sf + 1.0).ceil() as usize, ((y1 - oy) / sf + 1.0).ceil() as usize);
    let (sw, sh) = (w * ss, h * ss);
    for p in &mut scr { p.x -= ox; p.y -= oy; }
    // Small picture of the tree as the sun sees it, for shade inside the crown.
    const SUN: usize = 56;
    let right = e.sun.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(e.sun);
    let half = m.radius.max(m.height * 0.62);
    let ks = SUN as f32 * 0.5 / half;
    let mid = vec3(0.0, m.height * 0.5, 0.0);
    let to_sun = |p: Vec3| { let d = p - mid; P { x: SUN as f32 * 0.5 + d.dot(right) * ks, y: SUN as f32 * 0.5 + d.dot(up) * ks, z: d.dot(e.sun) } };
    let mut deep = vec![-1e9f32; SUN * SUN];
    let (gaps, hk) = art.noise(0.9, 1.0 / k);
    // Leaves fall in clusters with ragged edges until only branches are left.
    let fallen = |(u, v): (f32, f32)| { let [gr, _, _, ga] = gaps.at(u * hk + seed * 91.0, v * hk + seed * 57.0).to_le_bytes().map(|v| v as f32 / 255.0); made.bare * 1.04 > smooth(0.18, 0.82, ga * 0.62 + gr * 0.38) };
    // The pattern lies on the side of the crown that faces it most: seen edge-on it would be drawn out into streaks.
    let laid = |ps: &[Vec3; 3], l: Vec3| { let side = (ps[1] - ps[0]).cross(ps[2] - ps[0]).abs(); if side.y >= side.x && side.y >= side.z { (l.x, l.z) } else if side.x > side.z { (l.z, l.y) } else { (l.x, l.y) } };
    for t in m.index.chunks_exact(3) {
        // What has fallen leaves the branches in the sun.
        if made.bare > 0.0 && m.verts[t[0] as usize].color[3] == mat::LEAF { let ps = [0, 1, 2].map(|i| Vec3::from_array(m.verts[t[i] as usize].pos)); if fallen(laid(&ps, (ps[0] + ps[1] + ps[2]) / 3.0)) { continue; } }
        let q = [0, 1, 2].map(|i| to_sun(pos[t[i] as usize]));
        let a = super::raster::area(&q);
        if a.abs() < 1e-6 { continue; }
        let (zx, zy) = super::raster::slope(&q, [q[0].z, q[1].z, q[2].z], 1.0 / a);
        spans(q, [0, 0, SUN as i32, SUN as i32], |y, x0, x1| for x in x0..x1 { let z = q[0].z + (x as f32 + 0.5 - q[0].x) * zx + (y as f32 + 0.5 - q[0].y) * zy; let o = &mut deep[y as usize * SUN + x as usize]; *o = o.max(z); });
    }
    let (leaf, lk) = art.noise(1.35, 1.0 / k);
    let (grain, gk) = art.noise(2.1, 1.0 / k);
    let mut dep = vec![-1e9f32; sw * sh];
    let mut col = vec![[0u8; 3]; sw * sh];
    // Every other sample of every other row once more, as it looks without the sun.
    let mut dull = vec![[0u8; 3]; sw.div_ceil(2) * sh.div_ceil(2)];
    let sun = Vec3A::from(e.sun_col);
    let (sky, low) = (Vec3A::from(e.sky), Vec3A::from(e.low));
    let bounce = sun * (e.sun.y.max(0.0) * 0.055 * (1.0 + 3.0 * snow));
    let eye = -v.fwd;
    let mixv = |a: Vec3A, b: Vec3A, t: f32| a + (b - a) * t;
    let warm = { let w = mixv(vec3a(0.62, 0.36, 0.05), vec3a(0.50, 0.13, 0.03), smooth(0.35, 0.8, seed)); mixv(w, vec3a(0.60, 0.48, 0.09), smooth(0.75, 0.9, two)) };
    for t in m.index.chunks_exact(3) {
        let q = [0, 1, 2].map(|i| scr[t[i] as usize]);
        let a = super::raster::area(&q);
        if a > -1e-4 { continue; }
        let vs = [0, 1, 2].map(|i| &m.verts[t[i] as usize]);
        let nr = vs.map(|q| turn([q.normal[0] as f32, q.normal[1] as f32, q.normal[2] as f32]));
        let ps = vs.map(|q| Vec3::from_array(q.pos));
        let ws = [0, 1, 2].map(|i| pos[t[i] as usize]);
        let cs = vs.map(|q| vec3a(lin(q.color[0]), lin(q.color[1]), lin(q.color[2])));
        let raw = vs.map(|q| (q.color[0] as f32 + q.color[1] as f32 + q.color[2] as f32) / 255.0 * 0.42);
        let mt = vs[0].color[3];
        let (leafy, broad) = (mt == mat::LEAF, mt == mat::LEAF || mt == mat::EVER);
        let inv = 1.0 / a;
        spans(q, [0, 0, sw as i32, sh as i32], |y, xa, xb| for x in xa..xb {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let b1 = ((px - q[0].x) * (q[2].y - q[0].y) - (py - q[0].y) * (q[2].x - q[0].x)) * inv;
            let b2 = ((q[1].x - q[0].x) * (py - q[0].y) - (q[1].y - q[0].y) * (px - q[0].x)) * inv;
            let b0 = 1.0 - b1 - b2;
            let z = q[0].z * b0 + q[1].z * b1 + q[2].z * b2;
            let o = y as usize * sw + x as usize;
            if z <= dep[o] { continue; }
            let l = ps[0] * b0 + ps[1] * b1 + ps[2] * b2;
            let mut n = (nr[0] * b0 + nr[1] * b1 + nr[2] * b2).normalize_or(Vec3::Y);
            let mut c = cs[0] * b0 + cs[1] * b1 + cs[2] * b2;
            let ao;
            if broad || mt == mat::NEEDLE {
                let (lu, lv) = if broad { laid(&ps, l) } else { (l.x + l.y * 0.8, l.z + l.y * 0.6) };
                let f = leaf.at(lu * lk + seed * leaf.side as f32, lv * lk + seed * leaf.side as f32);
                let [fr, fg, _, fa] = f.to_le_bytes().map(|v| v as f32 / 255.0);
                if leafy && made.bare > 0.0 && fallen((lu, lv)) { continue; }
                if broad && n.dot(eye) < 0.42 * fa { continue; }
                // Light falls through leaves: more of the sky gets to them than to a wall.
                ao = 0.80 + 0.54 * smooth(0.15, 1.35, l.y);
                c *= mixv(Vec3A::ONE, vec3a(1.12, 1.0, 0.72), seed * 0.6) * (0.80 + 0.38 * two);
                if leafy { c = mixv(c, warm * (0.30 + raw[0] * b0 + raw[1] * b1 + raw[2] * b2), smooth(seed * 0.55, seed * 0.55 + 0.45, made.autumn)); c = mixv(c, vec3a(0.16, 0.12, 0.085), made.bare * 0.8); }
                c *= 0.58 + 0.80 * fr;
                c = mixv(Vec3A::splat(c.dot(vec3a(0.30, 0.59, 0.11))), c, 0.86);
                n = (n + (vec3(fr, fa, fg) - 0.5) * 0.9).normalize_or(Vec3::Y);
            } else {
                ao = 0.62 + 0.38 * smooth(0.0, 0.5, l.y);
                let g = grain.at((l.x + l.y * 0.7) * gk, (l.z + l.y * 0.4) * gk) & 255;
                c *= 0.88 + 0.24 * g as f32 / 255.0;
            }
            if snow > 0.0 {
                let g = grain.at((l.x + l.y * 0.7) * gk + 9.0, (l.z + l.y * 0.4) * gk) & 255;
                // A spruce stays green between the snow, and twigs without leaves hold little.
                let (hold, bare) = (if mt == mat::NEEDLE { -0.15 } else { 0.0 }, if leafy { 1.0 - 0.7 * made.bare } else { 1.0 });
                c = mixv(c, vec3a(0.86, 0.90, 0.95), snow * bare * smooth(0.30, 0.72, n.y + g as f32 / 255.0 * 0.25 - 0.1 + hold));
            }
            dep[o] = z;
            let wp = ws[0] * b0 + ws[1] * b1 + ws[2] * b2;
            let sp = to_sun(wp);
            let mut lit = 0.0;
            for (dx, dy) in [(-0.6f32, -0.6f32), (0.6, -0.6), (0.0, 0.7)] { let (u, w) = ((sp.x + dx).clamp(0.0, SUN as f32 - 1.0) as usize, (sp.y + dy).clamp(0.0, SUN as f32 - 1.0) as usize); if deep[w * SUN + u] - sp.z < 0.09 { lit += 1.0 / 3.0; } }
            let h = n.y * 0.5 + 0.5;
            let still = (low + (sky - low) * h) * ao + bounce * ((1.0 - n.y * 0.6) * ao);
            if x % 2 == 0 && y % 2 == 0 { dull[y as usize / 2 * sw.div_ceil(2) + x as usize / 2] = art.show(Vec3::from(c * still)); }
            let mut out = c * (sun * (n.dot(e.sun).max(0.0) * lit) + still);
            if broad || mt == mat::NEEDLE { out += c * sun * (v.fwd.dot(e.sun).max(0.0).powi(3) * 0.25); }
            col[o] = art.show(Vec3::from(out));
        });
    }
    // Seen from above, the lower branches come to lie below the foot. They must not be hidden by the ground in front of it, so
    // the picture leans as its nearest parts do: a line through them, where broad rows count for more.
    let mut sums = [0.0f32; 5];
    for (y, row) in dep.chunks_exact(sw).enumerate() {
        let (n, near) = row.iter().filter(|d| **d > -1e8).fold((0.0f32, -1e9f32), |a, d| (a.0 + 1.0, a.1.max(*d)));
        if n == 0.0 { continue; }
        let t = (-oy - y as f32 - 0.5) / k;
        for (s, v) in sums.iter_mut().zip([1.0, t, near, t * t, t * near]) { *s += n * v; }
    }
    let [n, t, d, tt, td] = sums;
    let slope = (n * td - t * d) / (n * tt - t * t).max(1e-6);
    let lean = (((d - slope * t) / n.max(1.0)).max(0.04), slope);
    let (mut full, mut less) = (Vec3::splat(1.0), Vec3::splat(1.0));
    for y in (0..sh).step_by(2) { for x in (0..sw).step_by(2) {
        if dep[y * sw + x] > -1e8 { let v = |c: [u8; 3]| vec3(c[0] as f32, c[1] as f32, c[2] as f32); full += v(col[y * sw + x]); less += v(dull[y / 2 * sw.div_ceil(2) + x / 2]); }
    } }
    let mut tex = vec![0u32; w * h];
    for y in 0..h { for x in 0..w {
        let (mut s, mut n) = ([0u32; 3], 0u32);
        for j in 0..ss { for i in 0..ss { let o = (y * ss + j) * sw + x * ss + i; if dep[o] > -1e8 { n += 1; for c in 0..3 { s[c] += col[o][c] as u32; } } } }
        if n > 0 { tex[y * w + x] = (n * 255 / (ss * ss) as u32) << 24 | (s[0] / n) << 16 | (s[1] / n) << 8 | s[2] / n; }
    } }
    Image { w, h, foot: (-ox / sf, -oy / sf), lean, ppu, rim: super::raster::rims(&tex, w), tex, shade: less / full, made, used: made.at }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::cam::Camera;
    /// Pictures nobody asks for go in time; what is on the screen stays, also when it stands in for something else.
    #[test]
    fn forgotten_trees_make_room() {
        let mut g = Grove::new();
        let env = Env::new(0.0, 0.4, 0.3, 0.6, 0.6, 0.0, glam::Vec2::X, glam::Vec2::ZERO, 0.0);
        let view = Camera::new(glam::Vec2::splat(64.0)).view(glam::vec2(960.0, 540.0));
        let made = Made { sun: env.sun, light: level(&env), autumn: env.autumn(), bare: env.bare(), fwd: view.fwd, at: 0 };
        let blank = |used: u64| Some(Image { w: 1, h: 1, foot: (0.0, 1.0), lean: (0.0, 0.0), ppu: 1.0, tex: vec![0], rim: vec![(u16::MAX, 0)], shade: Vec3::ONE, made, used });
        let far = key(3, 0, 0, 0);
        for k in [key(1, 0, 2, 0), key(2, 0, 3, 0), far] { g.images[k] = blank(0); }
        let round = g.images.len() / 8 + 1;
        for i in 0..3 * round {
            if i == round { assert!(g.images[far].is_some(), "nothing goes before its time"); g.frame += LASTS; }
            g.plan(&env, &view, 0.0, false);
            let seen = [g.find(1, 0, SIZES[2], 0.0), g.find(2, 0, SIZES[4], 0.0)];
            assert_eq!(seen, [Some(key(1, 0, 2, 0)), Some(key(2, 0, 3, 0))]);
            assert!(seen.iter().flatten().all(|k| g.images[*k].is_some()), "gone while still in use");
        }
        assert!(g.images[far].is_none(), "a picture stays for ever");
    }
}
