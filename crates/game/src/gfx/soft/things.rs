//! Houses, people, animals and props for the software renderer: meshes are lit at their corners and cut into triangles
//! sorted by the tiles of the screen they fall into.
use super::super::cam::View;
use super::super::env::Env;
use super::super::mesh::{Mesh, bone, mat};
use super::super::scene::{Inst, SWIM, fl};
use super::art::*;
use super::crowd::Crowd;
use super::raster::*;
use super::simd::F4;
use glam::{Affine3A, Mat4, Quat, Vec2, Vec3, Vec3A, Vec4, vec3, vec3a};
use mundarium_sim::model::Act;
use mundarium_sim::util::{hash01, smooth};
use std::f32::consts::PI;
use std::sync::{Mutex, MutexGuard};

/// How far a swimmer leans forward; the same number stands in the shader.
const SLANT: f32 = 1.22;

/// Mesh laid out for quick lighting. Parts are ordered from large to small, so that details can be left out from afar.
pub struct Model {
    joints: Vec<(u8, Vec3)>,
    pos: Vec<Vec3A>, nrm: Vec<Vec3A>, base: Vec<Vec3A>, ao: Vec<f32>, mat: Vec<u8>, joint: Vec<u8>, uv: Vec<[f32; 2]>,
    /// How far the building has to be until a triangle is there, see `Vertex::joint`.
    since: Vec<f32>,
    tris: Vec<[u16; 3]>, sizes: Vec<f32>, upto: Vec<u16>, /** Which surface a triangle belongs to. */ tags: Vec<u8>,
    /** Planes of the triangles, facing out. */ planes: Vec<Vec4>, /** The same corners four triangles at a time, for things without moving parts. */ packs: Vec<[F4; 9]>, /** Corners that always look alike share a number. */ same: Vec<u16>, looks: usize,
    pub height: f32, pub radius: f32, /** How far its walls stand from the middle, across and along. */ pub walls: [f32; 2],
    /// Mean colour of the lower and the upper part, as far as it is always the same, and how much of them takes the colour
    /// of a banner or a coat.
    pub mean: [Vec3A; 2], pub tinted: [f32; 2],
    /// It goes on four legs.
    pub beast: bool,
    pub tris_total: usize,
    /// Some part of it turns or swings.
    pub lively: bool,
    /// A person or an animal.
    body: bool,
}
fn lin(c: u8) -> f32 { (c as f32 / 255.0).powf(2.2) }

impl Model {
    /// Places before the two walls that face `way`, as seen from the middle of a thing turned by `rot`, and how much each of
    /// them is turned that way. `gap` is the distance from the wall.
    pub fn fronts(&self, rot: [f32; 2], scale: f32, way: Vec3, gap: f32) -> [(Vec3, f32); 2] {
        let (x, z) = (vec3(rot[0], 0.0, rot[1]), vec3(-rot[1], 0.0, rot[0]));
        [(x, self.walls[0]), (z, self.walls[1])].map(|(n, far)| { let to = n.dot(way); (n * to.signum() * (far * scale + gap), to.abs()) })
    }
    pub fn new(m: &Mesh) -> Model {
        let mut o = Model { joints: vec![], pos: vec![], nrm: vec![], base: vec![], ao: vec![], mat: vec![], joint: vec![], uv: vec![], since: vec![], tris: vec![], sizes: vec![], upto: vec![], tags: vec![], planes: vec![], packs: vec![], same: vec![], looks: 0, height: m.height, radius: m.radius, walls: [0, 2].map(|i| m.verts.iter().filter(|v| v.pos[1] < m.height * 0.4).map(|v| v.pos[i].abs()).fold(0.0, f32::max)), mean: [Vec3A::ONE; 2], tinted: [0.0; 2], beast: false, tris_total: m.index.len() / 3 , lively: false, body: false};
        if m.index.is_empty() { return o; }
        // Pieces that share corners form one part.
        let key = |p: [f32; 3]| p.map(|v| (v * 400.0).round() as i32);
        let mut ids = std::collections::BTreeMap::new();
        let spot: Vec<usize> = m.verts.iter().map(|v| { let n = ids.len(); *ids.entry(key(v.pos)).or_insert(n) }).collect();
        let mut root: Vec<usize> = (0..ids.len()).collect();
        fn find(r: &mut [usize], mut i: usize) -> usize { while r[i] != i { r[i] = r[r[i]]; i = r[i]; } i }
        for t in m.index.chunks_exact(3) { let a = find(&mut root, spot[t[0] as usize]); for &i in &t[1..] { let b = find(&mut root, spot[i as usize]); root[b] = a; } }
        let at = |i: u32| Vec3::from_array(m.verts[i as usize].pos);
        let mut areas = vec![0.0f32; ids.len()];
        let part: Vec<usize> = m.index.chunks_exact(3).map(|t| find(&mut root, spot[t[0] as usize])).collect();
        for (t, &p) in m.index.chunks_exact(3).zip(&part) { areas[p] += (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length() * 0.5; }
        let mut order: Vec<usize> = (0..part.len()).collect();
        // From afar the smallest parts are left out. A pane is a little smaller than its frame, but of the two it is the one that
        // shines at night, so it counts for more.
        let size = |i: usize| (areas[part[i]] * 0.25).sqrt() * if m.verts[m.index[i * 3] as usize].color[3] == mat::WINDOW { 1.7 } else { 1.0 };
        order.sort_by(|&a, &b| size(b).total_cmp(&size(a)).then(part[a].cmp(&part[b])).then(a.cmp(&b)));
        // Leaves are laid on the side of the crown that faces them most, so their corners may be needed once for each side.
        let mut place = vec![[u16::MAX; 3]; m.verts.len()];
        let (mut sum, mut weight) = ([Vec3A::ZERO; 2], [0.0f32; 2]);
        for i in order {
            let t = &m.index[i * 3..i * 3 + 3];
            let mut tri = [0u16; 3];
            let leaves = matches!(m.verts[t[0] as usize].color[3], mat::LEAF | mat::EVER);
            let side = if leaves { let n = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).abs(); if n.y >= n.x && n.y >= n.z { 0 } else if n.x > n.z { 1 } else { 2 } } else { 0 };
            for (k, &v) in t.iter().enumerate() {
                if place[v as usize][side] == u16::MAX {
                    place[v as usize][side] = o.pos.len() as u16;
                    let q = &m.verts[v as usize];
                    let j = Vec3::new(q.joint[0] as f32, q.joint[1] as f32, q.joint[2] as f32) / 60.0;
                    let b = q.normal[3] as u8;
                    let j = if b == bone::BODY { Vec3::ZERO } else { j };
                    let g = o.joints.iter().position(|x| x.0 == b && x.1.distance(j) < 0.004).unwrap_or_else(|| { o.joints.push((b, j)); o.joints.len() - 1 });
                    let n = Vec3A::new(q.normal[0] as f32, q.normal[1] as f32, q.normal[2] as f32).normalize_or(Vec3A::Y);
                    let p = Vec3A::from_array(q.pos);
                    let k = q.color[3];
                    o.pos.push(p); o.nrm.push(n); o.mat.push(k); o.joint.push(g as u8);
                    o.base.push(if k == mat::BANNER { Vec3A::ONE } else { vec3a(lin(q.color[0]), lin(q.color[1]), lin(q.color[2])) });
                    o.ao.push(if matches!(k, mat::LEAF | mat::EVER | mat::NEEDLE) { 0.60 + 0.40 * smooth(0.0, 0.6, p.y) } else { 0.62 + 0.38 * smooth(0.0, 0.5, p.y) });
                    let u = if n.x.abs() > n.z.abs() { p.z } else { p.x };
                    o.uv.push(if leaves { [[p.x, p.z], [p.z, p.y], [p.x, p.y]][side] } else { [u, if n.y.abs() > 0.97 { p.z } else { p.y / (1.0 - n.y * n.y).max(0.0).sqrt().max(0.25) }] });
                }
                tri[k] = place[v as usize][side];
            }
            let a = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).length();
            let top = (at(t[0]).y + at(t[1]).y + at(t[2]).y) / 3.0 > m.height * 0.62;
            if m.verts[t[0] as usize].color[3] == mat::BANNER { o.tinted[top as usize] += a; } else { sum[top as usize] += o.base[tri[0] as usize] * a; }
            weight[top as usize] += a;
            let n = (at(t[1]) - at(t[0])).cross(at(t[2]) - at(t[0])).normalize_or(Vec3::Y) * 3.0;
            o.tags.push((n.x.round() as i32 * 7 + n.y.round() as i32 * 19 + n.z.round() as i32 * 43 + m.verts[t[0] as usize].color[3] as i32 * 11 + part[i] as i32 * 29) as u8);
            o.tris.push(tri);
            o.since.push(m.verts[t[0] as usize].joint[3] as f32 / 16.0);
            { let p = at(t[0]); let n = (at(t[1]) - p).cross(at(t[2]) - p).normalize_or_zero(); o.planes.push(n.extend(-n.dot(p))); }
            o.sizes.push(size(i));
            o.upto.push(o.pos.len() as u16);
        }
        let mut looks = std::collections::BTreeMap::new();
        for i in 0..o.pos.len() {
            let (p, n, b) = (o.pos[i], o.nrm[i], o.base[i]);
            let q = |v: f32| (v * 200.0).round() as i32;
            // Windows are lit one by one; everything else differs only by its height above the ground.
            let own = if o.mat[i] == mat::WINDOW { [q(p.x), q(p.z)] } else { [0; 2] };
            let k = ([q(p.y), q(n.x), q(n.y), q(n.z)], [q(b.x), q(b.y), q(b.z)], own, o.mat[i], o.joint[i]);
            let n = looks.len() as u16;
            o.same.push(*looks.entry(k).or_insert(n));
        }
        o.looks = looks.len();
        o.lively = o.joints.iter().any(|j| j.0 != 0);
        o.body = o.joints.iter().any(|j| matches!(j.0, bone::LEG_L | bone::FORE_L));
        let from: [usize; 2] = std::array::from_fn(|i| if weight[i] > 0.0 { i } else { 1 - i });
        o.mean = from.map(|i| sum[i] / weight[i].max(1e-6));
        o.tinted = from.map(|i| o.tinted[i] / weight[i].max(1e-6));
        o.beast = o.joints.iter().any(|j| j.0 == bone::FORE_L);
        if !o.lively {
            let at = |i: usize, k: usize, c: usize| o.tris.get(i).map_or(0.0, |t| o.pos[t[k] as usize][c]);
            o.packs = (0..o.tris.len().div_ceil(4)).map(|g| std::array::from_fn(|v| F4::new(at(g * 4, v / 3, v % 3), at(g * 4 + 1, v / 3, v % 3), at(g * 4 + 2, v / 3, v % 3), at(g * 4 + 3, v / 3, v % 3)))).collect();
        }
        o
    }
    /// Finds which of the first `n` triangles turn towards the viewer and cover the middle of at least one point. It takes
    /// four at a time, which only things without moving parts allow.
    fn sift(&self, n: usize, clip: &Mat4, cut: f32, near: f32, size: Vec2, grid: &Grid, found: &mut Vec<Found>) {
        let m = clip.to_cols_array();
        let row = |r: usize| [F4::all(m[r]), F4::all(m[4 + r]), F4::all(m[8 + r]), F4::all(m[12 + r])];
        let (rx, ry, rw) = (row(0), row(1), row(3));
        let (one, half, near, cut) = (F4::all(1.0), F4::all(0.5), F4::all(near), F4::all(cut));
        let (hw, hh, w, h, rim) = (F4::all(size.x * 0.5), F4::all(size.y * 0.5), F4::all(grid.w as f32 + 2.0), F4::all(grid.h as f32 + 2.0), F4::all(-2.0));
        for (g, q) in self.packs[..n.div_ceil(4)].iter().enumerate() {
            let mut close = 0;
            let [a, b, c]: [[F4; 3]; 3] = std::array::from_fn(|k| {
                let (x, y, z) = (q[k * 3], q[k * 3 + 1].min(cut), q[k * 3 + 2]);
                let on = |r: &[F4; 4]| r[0] * x + r[1] * y + r[2] * z + r[3];
                let w = on(&rw);
                close |= w.lt(near).bits();
                let iw = one / w;
                [hw + on(&rx) * iw * hw, hh - on(&ry) * iw * hh, iw]
            });
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            let (x0, x1, y0, y1) = (a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0]), a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
            let past = |v: F4| (half - v).floor();
            let good = area.lt(F4::all(-0.02)).and(past(x1).lt(past(x0))).and(past(y1).lt(past(y0))).and(rim.lt(x1)).and(rim.lt(y1)).and(x0.lt(w)).and(y0.lt(h));
            let mut left = good.bits() & !close;
            if g * 4 + 4 > n { left &= (1 << (n - g * 4)) - 1; }
            if left == 0 { continue; }
            let (p, box_) = ([a, b, c].map(|v| v.map(F4::arr)), [x0, y0, x1, y1].map(F4::arr));
            while left != 0 {
                let j = left.trailing_zeros() as usize;
                left &= left - 1;
                found.push(Found { i: (g * 4 + j) as u16, p: std::array::from_fn(|k| P { x: p[k][0][j], y: p[k][1][j], z: p[k][2][j] }), rim: box_.map(|v| v[j]) });
            }
        }
    }
}

#[derive(Clone, Copy)]
pub struct Tri { pub p: [P; 3], pub c: [[u8; 3]; 3], pub uv: [[f32; 2]; 3], pub tex: u8, pub mip: u8, /** Which surface it is; edges between surfaces are smoothed at the end. Nothing for none. */ pub mark: u8 }
/// Things drawn after the ground because their edges are soft.
#[derive(Clone, Copy)]
pub enum Late { Blot(Blot), Dot { x0: f32, y0: f32, x1: f32, y1: f32, z: f32, c: u32 }, Dash(Dash), Stamp { put: Put, image: u32 }, Figure { put: Feet, picture: u32 } }

/// A triangle that will be seen: its number, its corners and the box around them.
#[derive(Clone, Copy)]
struct Found { i: u16, p: [P; 3], rim: [f32; 4] }
/// One part of a thing that moves as a whole.
struct Bone { clip: Mat4, /** The sun, the zenith and the eye as this part sees them. */ sun: Vec3A, up: Vec3A, eye: Vec4, seen: bool }
struct Dyes { mul: [Vec3A; 16], glow: [Vec3A; 16], soot: f32, snow: f32, on: f32, rise: f32, sun: Vec3A, sky: Vec3A, low: Vec3A, bounce: Vec3A, mist: f32, dim: f32, extra: Vec3A }
/// What one worker has prepared in this frame.
#[derive(Default)]
pub struct Out { pub tris: Vec<Tri>, pub bins: Vec<Vec<u32>>, pub late: Vec<Late>, pub late_bins: Vec<Vec<(f32, u32)>>, place: Vec<P>, /** Colours reckoned so far; zero where there is none yet. */ known: Vec<u32>, bones: Vec<Bone>, found: Vec<Found> }
impl Out {
    pub fn clear(&mut self, tiles: usize) { self.tris.clear(); self.late.clear(); self.bins.resize_with(tiles, Vec::new); self.late_bins.resize_with(tiles, Vec::new); for b in &mut self.bins { b.clear(); } for b in &mut self.late_bins { b.clear(); } }
}
#[derive(Clone, Copy)]
pub struct Grid { pub w: i32, pub h: i32, pub cols: i32, pub rows: i32, /** Height of a tile. */ pub tall: i32, /** Rounded up, so that a product with it is a division by the height. */ part: u64 }
impl Grid {
    pub fn new(w: usize, h: usize, tall: usize) -> Grid { Grid { w: w as i32, h: h as i32, cols: w.div_ceil(TW) as i32, rows: h.div_ceil(tall) as i32, tall: tall as i32, part: (1u64 << 32).div_ceil(tall as u64) } }
    pub fn tiles(&self) -> usize { (self.cols * self.rows) as usize }
    /// Tiles touched by a box, or nothing if it lies outside the screen. One pixel around every tile belongs to it too.
    #[inline(always)]
    pub fn touch(&self, x0: f32, y0: f32, x1: f32, y1: f32, mut f: impl FnMut(usize)) {
        if !(x1 > -2.0 && y1 > -2.0 && x0 < self.w as f32 + 2.0 && y0 < self.h as f32 + 2.0) { return; }
        let row = |y: i32| (y as u64 * self.part >> 32) as i32;
        let (a, b) = (((x0 as i32 - 3).max(0) as u32 / TW as u32) as i32, row((y0 as i32 - 3).max(0)));
        let (c, d) = (((x1 as i32 + 3).clamp(0, self.w - 1) as u32 / TW as u32) as i32, row((y1 as i32 + 3).clamp(0, self.h - 1)));
        for y in b..=d { for x in a..=c { f((y * self.cols + x) as usize); } }
    }
}

/// Colours of the corners of things. They change so slowly that they are worked out anew only every few pictures.
pub struct Tints { slots: Vec<Mutex<Tint>>, now: u32, on: bool, /** Old colours are good enough. */ keep: bool }
#[derive(Default)]
struct Tint { key: u64, at: u32, used: u32, known: Vec<u32> }
impl Tints {
    pub fn new() -> Tints { Tints { slots: (0..1 << 14).map(|_| Mutex::default()).collect(), now: 0, on: false, keep: false } }
    /// The next picture begins. Without `on` nothing is remembered.
    pub fn turn(&mut self, on: bool) {
        self.now = self.now.wrapping_add(1); self.on = on; self.keep = false;
        // A few places are looked at in every picture, all of them in a second. Colours are of no use after half of one, so
        // whatever has left the view gives its memory back.
        let from = self.now as usize * 256 % self.slots.len();
        for t in &mut self.slots[from..from + 256] { let t = t.get_mut().unwrap_or_else(|e| e.into_inner()); if t.known.capacity() > 0 && self.now.wrapping_sub(t.used) > 60 { *t = Tint::default(); } }
    }
    /// The next picture is a hurried one: whoever has colours keeps them, for there is no time to mix new ones.
    pub fn hold(&mut self, on: bool) { self.on = on; self.keep = true; }
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { self.slots.iter().map(|t| t.lock().map_or(0, |t| t.known.capacity() * 4)).sum() }
    /// The colours of a thing as far as they are known; nothing if other things are using its places. They are kept for
    /// about `keep` pictures.
    fn find(&self, key: u64, looks: usize, keep: u32) -> Option<MutexGuard<'_, Tint>> {
        if !self.on { return None; }
        // Every thing has two places to choose from and takes the one that has been idle for longer.
        let i = (key >> 40) as usize & (self.slots.len() - 1);
        let mut t = self.slots[i].try_lock().ok();
        if t.as_ref().is_none_or(|t| t.key != key) && let Ok(o) = self.slots[i ^ 1].try_lock() && t.as_ref().is_none_or(|t| o.key == key || self.now.wrapping_sub(o.used) > self.now.wrapping_sub(t.used)) { t = Some(o); }
        let mut t = t?;
        let old = self.now.wrapping_sub(t.at);
        // Not all of them on the same day.
        if t.key != key || !self.keep && old >= keep + (key >> 60) as u32 % (keep / 2) {
            (t.key, t.at) = (key, self.now);
            t.known.clear();
            // A post must not sit for hours on the room that a cathedral once needed.
            if t.known.capacity() > looks * 2 { t.known = Vec::with_capacity(looks); }
            t.known.resize(looks, 0);
        }
        t.used = self.now;
        Some(t)
    }
}
impl Default for Tints { fn default() -> Self { Self::new() } }

/// Which parts of a thing are wanted.
#[derive(Clone, Copy, PartialEq)]
pub enum Parts { All, /** Those that stand still. */ Still, /** Those that turn or swing. */ Moving }

/// Light of the moment, prepared for many small questions.
#[derive(Clone, Copy)]
pub struct Sun<'a> { pub env: &'a Env, pub art: &'a Art, pub view: &'a View, pub fog: Vec3A, pub fogk: (f32, f32), pub autumn: f32, pub bare: f32, pub clock: f32 }

/// Arm of a body in motion; the same movement is written in the shader.
fn arm(act: u8, ph: f32, left: bool) -> f32 {
    let s = ph.sin();
    let side = if left { 1.0 } else { -1.0 };
    match act {
        1 => -0.50 * s * side, 2 => 0.35 - 0.95 * s * side, 3 => if left { 0.2 - 0.3 * s } else { 2.15 }, 4 => 1.55 + 0.95 * s, 5 => 0.95 + 0.40 * s, 6 => if left { 0.75 } else { 1.35 + 0.80 * s }, 7 => 1.05 + 0.50 * s, 8 => 0.55 + 0.05 * s,
        9 => if left { 0.15 + 0.2 * (ph * 0.7).cos() } else { 0.75 + 0.45 * s }, 10 => 2.35 + 0.12 * s, 11 => if left { 1.15 } else { 1.45 + 1.05 * s }, 12 => 1.50, 13 => 0.85 + 0.45 * s,
        // One arm after the other comes forward over the water.
        SWIM => -ph + if left { 0.0 } else { PI }, _ => 0.05 * s * side,
    }
}
fn tool(act: u8, ph: f32, b: u8) -> f32 {
    let s = ph.sin();
    match b { 11 => return if act == 12 || act == 11 { -0.12 } else { 0.95 }, 10 | 14 => return -0.05, 12 => return 0.0, _ => {} }
    match act { 4 => -0.75 + 1.05 * s, 5 => -2.55 + 0.30 * s, 6 => -0.70 + 0.90 * s, 7 => -1.75 + 0.55 * s, 11 => -0.70 + 0.95 * s, _ => -0.22 }
}
/// How far the pin of a wheel is from its axle; the same number stands in the shader.
const CRANK: f32 = 0.055;
/// Movement of one bone, or `None` if the part is not shown.
pub(super) fn pose(b: u8, j: Vec3, act: u8, held: u8, ph: f32) -> Option<Affine3A> {
    let around = |a: f32| Affine3A::from_translation(j) * Affine3A::from_quat(Quat::from_rotation_z(a)) * Affine3A::from_translation(-j);
    let s = ph.sin();
    let walk = act == Act::Walk as u8 || act == Act::Carry as u8;
    let run = act == Act::Run as u8;
    let m = match b {
        0 => if walk || run { Affine3A::from_translation(vec3(0.0, ph.cos().abs() * 0.012, 0.0)) } else { Affine3A::IDENTITY },
        1 => around(-0.06 + 0.05 * (ph * 0.5).sin()),
        2 | 3 => around(arm(act, ph, b == 2)),
        4 | 5 => { let side = if b == 4 { 1.0 } else { -1.0 }; around(if walk { 0.52 * s * side } else if run { 0.92 * s * side } else if matches!(act, 11 | 4 | 7 | 5) { 0.28 * side } else if act == 13 { 1.2 } else if act == SWIM { 0.24 * (ph * 2.0).sin() * side } else { 0.0 }) }
        6..=14 => {
            if b != held { return None; }
            if b == 13 { Affine3A::IDENTITY } else {
                let shoulder = vec3(j.x - 0.02, j.y * 1.88, j.z);
                let turn = |a: f32| Affine3A::from_quat(Quat::from_rotation_z(a));
                Affine3A::from_translation(shoulder + turn(arm(act, ph, false)).transform_vector3(j - shoulder)) * turn(tool(act, ph, b)) * Affine3A::from_translation(-j)
            }
        }
        16 => Affine3A::from_translation(j) * Affine3A::from_quat(Quat::from_rotation_x(ph)) * Affine3A::from_translation(-j),
        17..=20 => { let side = if b == 17 || b == 20 { 1.0 } else { -1.0 }; around(if act == 1 { 0.45 * s * side } else if act == 2 { 0.85 * s * side } else { 0.0 }) }
        21 => around(if act == 15 { -1.15 + 0.07 * s } else if act == 2 { -0.18 + 0.08 * s } else { 0.06 * (ph * 0.6).sin() }),
        22 => around(-(held as f32) / 256.0 * std::f32::consts::TAU),
        23 => { let (s, c) = (-(held as f32) / 256.0 * std::f32::consts::TAU).sin_cos(); Affine3A::from_translation(vec3(c, s, 0.0) * CRANK) }
        _ => Affine3A::IDENTITY,
    };
    // The dead and the sleeping lie on their backs.
    if act == Act::Fall as u8 || act == Act::Lie as u8 { return Some(Affine3A::from_cols(vec3a(0.0, 1.0, 0.0), vec3a(-1.0, 0.0, 0.0), vec3a(0.0, 0.0, 1.0), vec3a(0.2, 0.07, 0.0)) * m); }
    // A swimmer lies on the chest, with the head out of the water and the legs a little lower.
    if act == SWIM { let (s, c) = SLANT.sin_cos(); return Some(Affine3A::from_cols(vec3a(c, -s, 0.0), vec3a(s, c, 0.0), vec3a(0.0, 0.0, 1.0), vec3a(-0.20, -0.07, 0.0)) * m); }
    Some(m)
}

fn mix(a: Vec3A, b: Vec3A, t: f32) -> Vec3A { a + (b - a) * t }

/// Light falling on a place, the same for the whole thing standing there.
#[derive(Clone, Copy)]
pub struct Spot { /** Share of the sun at the foot and at the top. */ pub sun: [f32; 2], pub lamps: Vec3A, pub shade: f32 }

impl Sun<'_> {
    #[inline(always)]
    fn show(&self, c: Vec3A) -> [u8; 3] {
        let v = (c.max(Vec3A::ZERO).powf_half() * (TONE as f32 / TONE_TOP)).min(Vec3A::splat(TONE as f32));
        [self.art.tone[v.x as usize], self.art.tone[v.y as usize], self.art.tone[v.z as usize]]
    }
    /// Darkness of the corners at a place on the screen.
    pub fn corner(&self, x: f32, y: f32) -> f32 { super::finish::corner(x / self.view.size.x, y / self.view.size.y) }
    pub fn mist_at(&self, w: f32, y: f32) -> f32 { ((1.0 - super::finish::fade(w * self.fogk.0 * 0.0011)) + self.fogk.1 * super::finish::fade(y.max(0.0) * 0.55)).clamp(0.0, 0.85) }

    /// Lights one instance and hands out its triangles.
    /// Edges are smoothed unless only the parts at rest are wanted: these are woven from many pictures.
    #[allow(clippy::too_many_arguments)]
    pub fn place(&self, m: &Model, k: &Inst, spot: &dyn Fn() -> Spot, grid: &Grid, px: f32, parts: Parts, tints: Option<&Tints>, out: &mut Out) {
        if m.tris.is_empty() || k.scale <= 0.0 { return; }
        let (e, inst) = (self.env, k);
        let size = px * k.scale;
        // Parts smaller than a point or two of the window only flicker.
        let n = m.sizes.partition_point(|s| s * size * self.view.fine > 1.9).max(m.sizes.partition_point(|s| *s >= m.sizes[0] * 0.999));
        let at = Vec3::from_array(k.pos);
        let [cs, sn] = k.heading();
        let turn = Affine3A::from_cols(vec3a(cs, 0.0, sn), Vec3A::Y, vec3a(-sn, 0.0, cs), Vec3A::from(at));
        let slant = Affine3A::from_cols(vec3a(k.rot[0], k.lean(), k.rot[1]), turn.matrix3.y_axis, turn.matrix3.z_axis, turn.translation);
        let world = slant * Affine3A::from_scale(Vec3::splat(k.scale));
        let clip: Mat4 = self.view.vp * Mat4::from(world);
        let sun_l = turn.matrix3.transpose() * Vec3A::from(e.sun);
        let wind = e.wind.length();
        let cut = if k.cut < 1e5 { k.cut / k.scale } else { f32::MAX };
        let sway = if wind > 0.0 && m.mat[0] == mat::LEAF { (0.02 + wind * 0.3) * (e.time * (1.1 + wind * 3.0) + at.x * 0.55 + at.z * 0.35).sin() } else { 0.0 };
        let Out { tris, bins, place, known: spare, bones, found, .. } = out;
        bones.clear();
        found.clear();
        if !m.packs.is_empty() && sway == 0.0 {
            if parts == Parts::Moving { return; }
            bones.push(Bone { clip, sun: sun_l, up: Vec3A::Y, eye: Vec4::ZERO, seen: true });
            m.sift(n, &clip, cut, self.view.near, self.view.size, grid, found);
        } else {
            let (act, held) = (k.anim[0], k.anim[1]);
            // The eye as seen by every part, to tell at once which surfaces are turned away. Bones only turn and move, so
            // going back is easy.
            let back = world.inverse().transform_point3a(Vec3A::from(self.view.eye));
            bones.extend(m.joints.iter().take(24).map(|(b, j)| match pose(*b, *j, act, held, k.phase) {
                None => Bone { clip, sun: sun_l, up: Vec3A::Y, eye: Vec4::ZERO, seen: false },
                Some(a) => { let t = a.matrix3.transpose(); Bone { clip: clip * Mat4::from(a), sun: t * sun_l, up: t * Vec3A::Y, eye: (t * (back - a.translation)).extend(1.0), seen: true } }
            }));
            let (hw, hh) = (self.view.size.x * 0.5, self.view.size.y * 0.5);
            let whole = k.cut >= 1e5 && sway == 0.0;
            place.clear();
            place.resize(m.upto[n - 1] as usize, P { x: 0.0, y: 0.0, z: -1.0 });
            let put = |i: usize| -> P {
                let b = &bones[m.joint[i] as usize];
                let mut p = m.pos[i];
                if p.y > cut { p.y = cut; }
                if sway != 0.0 { p.x += sway * p.y; }
                let c: Vec4 = b.clip.x_axis * p.x + b.clip.y_axis * p.y + b.clip.z_axis * p.z + b.clip.w_axis;
                if !b.seen || c.w < self.view.near { return P { x: f32::NAN, y: 0.0, z: 0.0 }; }
                let iw = 1.0 / c.w;
                P { x: hw + c.x * iw * hw, y: hh - c.y * iw * hh, z: iw }
            };
            for (i, t) in m.tris[..n].iter().enumerate() {
                if whole && m.planes[i].dot(bones[m.joint[t[0] as usize] as usize].eye) <= 0.0 { continue; }
                if parts != Parts::All && (m.joints[m.joint[t[0] as usize] as usize].0 == 0) != (parts == Parts::Still) { continue; }
                let p = t.map(|i| { let q = &mut place[i as usize]; if q.z < 0.0 { *q = put(i as usize); } *q });
                // Written so that hidden parts, marked by a missing number, fail the test as well.
                if !(area(&p) < -0.02) { continue; }
                let (x0, x1) = (p[0].x.min(p[1].x).min(p[2].x), p[0].x.max(p[1].x).max(p[2].x));
                let (y0, y1) = (p[0].y.min(p[1].y).min(p[2].y), p[0].y.max(p[1].y).max(p[2].y));
                // Triangles that miss every pixel centre.
                if (x0 - 0.5).ceil() >= (x1 - 0.5).ceil() || (y0 - 0.5).ceil() >= (y1 - 0.5).ceil() { continue; }
                if x1 < -2.0 || y1 < -2.0 || x0 > grid.w as f32 + 2.0 || y0 > grid.h as f32 + 2.0 { continue; }
                found.push(Found { i: i as u16, p, rim: [x0, y0, x1, y1] });
            }
        }
        // What is above the line of building has not been begun.
        if cut < f32::MAX { found.retain(|f| m.since[f.i as usize] < cut); }
        if found.is_empty() { return; }
        // Anything that changes at once makes it another thing. Whoever walks about is known by looks, direction and
        // whereabouts; limbs swing too fast to keep their colours for long.
        let mut kept = tints.and_then(|t| {
            let mut key = m as *const Model as u64 ^ (parts == Parts::Moving) as u64;
            let q = |v: f32, n: f32| (v * n).round() as i32 as u32;
            let place = if m.body { [q(k.pos[0], 0.25), q(k.pos[2], 0.25), q(k.rot[0], 7.0) << 8 ^ q(k.rot[1], 7.0)] } else { [k.pos[0].to_bits(), k.pos[2].to_bits(), k.rot[0].to_bits()] };
            for v in [place[0], place[1], place[2], k.cut.to_bits(), k.scale.to_bits(), u32::from_le_bytes(k.tint), u32::from_le_bytes(k.anim), u32::from_le_bytes(k.extra)] { key = (key.rotate_left(23) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15); }
            // From afar nobody sees that a shadow comes a moment late.
            t.find(key, m.looks, if m.body { 3 } else if size > 12.0 { 8 } else { 18 })
        });
        let known = if let Some(t) = &mut kept { &mut t.known } else { spare.clear(); spare.resize(m.looks, 0); &mut *spare };
        // What the colours are made of. Mostly they are known from the pictures before, and nobody asks.
        let mut dyes: Option<(Dyes, Spot)> = None;
        let (seed, two) = (k.anim[2] as f32 / 255.0, k.extra[1] as f32 / 255.0);
        let (flags, k_snow) = (k.anim[3], k.tint[3]);
        let colour = |i: usize, d: &Dyes, spot: &Spot| -> u32 {
            let b = &bones[m.joint[i] as usize];
            let p = m.pos[i];
            let nn = m.nrm[i];
            let ny = nn.dot(b.up);
            let mt = m.mat[i] as usize;
            let mut col = m.base[i] * d.mul[mt];
            if mt == mat::HAIR as usize && flags & fl::OLD != 0 { col = vec3a(0.52, 0.51, 0.49); }
            if d.soot > 0.0 { col = mix(col, vec3a(0.022, 0.019, 0.017), d.soot * 0.78); }
            if flags & fl::RUIN != 0 { col = mix(col, vec3a(0.085, 0.115, 0.035), smooth(0.05, 0.75, ny) * 0.6); }
            // Leaves that stay all winter hold little of it: a crown white all over looks like a boulder.
            if d.snow > 0.0 && mt != 2 && mt != 4 { col = mix(col, vec3a(0.86, 0.90, 0.95), d.snow * smooth(0.25, 0.70, ny) * if mt == mat::EVER as usize { 0.50 } else { 1.0 }); }
            let ao = m.ao[i];
            let h = ny * 0.5 + 0.5;
            let sun = d.sun * (spot.sun[0] + (spot.sun[1] - spot.sun[0]) * (p.y.min(cut) * d.rise).clamp(0.0, 1.0));
            // Lamps shine from the side: they light walls more than roofs, but also what lies low, like the boards of a platform.
            let light = sun * nn.dot(b.sun).max(0.0) + (d.low + (d.sky - d.low) * h) * ao + d.bounce * ((1.0 - ny * 0.6) * ao) + spot.lamps * ((0.55 + 0.45 * ao) * (1.0 - 0.72 * smooth(0.05, 0.75, ny) * smooth(0.15, 0.55, m.pos[i].y)));
            let mut v = col * light + col * d.glow[mt];
            if mt == mat::WINDOW as usize && d.on > 0.0 { let h = hash01((m.pos[i].z * 3.0).floor() as i32, (m.pos[i].y * 3.0).floor() as i32, k.anim[2] as u32); v += vec3a(2.6, 1.35, 0.48) * (d.on * if h > 0.28 { 0.75 + h * 0.5 } else { 0.2 }); }
            if mt == mat::METAL as usize { v += (d.sky * 0.18 + sun * 0.10) * (col + 0.3); }
            v += d.extra * (0.3 + 0.7 * h);
            let mut s = self.show(v);
            for c in 0..3 { s[c] = ((s[c] as f32 + (self.fog[c] - s[c] as f32) * d.mist) * d.dim) as u8; }
            s[0] as u32 | (s[1] as u32) << 8 | (s[2] as u32) << 16 | 1 << 24
        };
        // Patterns are as fine as the window shows them, also when only some of its points are drawn at a time.
        let (depth, shift) = ((size * self.view.fine).max(1.0).log2(), [seed * 61.0, two * 47.0]);
        let own = (at.x * 37.0) as i32 as u8 ^ (at.z * 53.0) as i32 as u8;
        for &Found { i, p, rim } in found.iter() {
            let t = &m.tris[i as usize];
            // A plain loop: `map` becomes a call of its own here, for every triangle.
            let mut c = [[0u8; 3]; 3];
            for (c, i) in c.iter_mut().zip(t) {
                let k = &mut known[m.same[*i as usize] as usize];
                if *k == 0 { let (d, s) = dyes.get_or_insert_with(|| { let s = spot(); (self.dyes(m, inst, s), s) }); *k = colour(*i as usize, d, s); }
                *c = [*k as u8, (*k >> 8) as u8, (*k >> 16) as u8];
            }
            let (tex, mip, uv) = match weave(m.mat[t[0] as usize], depth > 5.4 && !m.body) {
                Some(w) => {
                    // How many times the pattern has to be halved so that it does not flicker.
                    let l = (FINEST[w as usize] - depth).ceil().max(0.0) as usize;
                    if l > 3 { (255, 0, [[0.0; 2]; 3]) } else {
                        let d = DENSITY[w as usize];
                        let s = [1.0, 0.5, 0.25, 0.125][l];
                        // Snow lies over tiles and thatch.
                        let deep = if k_snow == 0 || m.mat[t[0] as usize] == mat::EVER { 0 } else { let i = t[0] as usize; ((k_snow as f32 / 255.0 * smooth(0.25, 0.70, m.nrm[i].dot(bones[m.joint[i] as usize].up)) * 3.0) as usize).min(2) };
                        ((w as usize + deep * PATTERNS) as u8, l as u8, t.map(|i| { let q = m.uv[i as usize]; [(q[0] * d[0] + shift[0]) * s, (q[1] * d[1] + shift[1]) * s] }))
                    }
                }
                None => (255, 0, [[0.0; 2]; 3]),
            };
            let id = tris.len() as u32;
            let mark = if parts == Parts::Still { 0 } else { m.tags[i as usize].wrapping_add(own) | 128 };
            tris.push(Tri { p, c, uv, tex, mip, mark });
            grid.touch(rim[0], rim[1], rim[2], rim[3], |b| bins[b].push(id));
        }
    }
    /// Colour factors of every material and the light for one very thing.
    fn dyes(&self, m: &Model, k: &Inst, spot: Spot) -> Dyes {
        let e = self.env;
        let at = Vec3::from_array(k.pos);
        let (seed, two) = (k.anim[2] as f32 / 255.0, k.extra[1] as f32 / 255.0);
        let (flags, night) = (k.anim[3], e.night);
        let mut mul = [Vec3A::ONE; 16];
        let mut glow = [Vec3A::ZERO; 16];
        mul[mat::BANNER as usize] = vec3a(lin(k.tint[0]), lin(k.tint[1]), lin(k.tint[2]));
        // By day glass shows a little of the sky.
        let glass = { let c = crate::gfx::models::GLASS; vec3a(lin((c >> 16) as u8), lin((c >> 8) as u8), lin(c as u8)) };
        mul[mat::WINDOW as usize] = (glass * 0.65 + vec3a(0.20, 0.27, 0.34) * 0.35) / glass;
        glow[mat::GLOW as usize] = Vec3A::splat((1.1 + 2.4 * night) * (0.86 + 0.14 * (e.time * 7.0 + at.x * 3.0 + seed * 40.0).sin()));
        mul[mat::CLOTH as usize] = dye(seed) * (0.78 + two * 0.44);
        mul[mat::SKIN as usize] = mix(vec3a(0.46, 0.40, 0.36), vec3a(1.06, 1.02, 1.0), smooth(0.0, 0.75, two)) * if flags & fl::SICK != 0 { vec3a(0.62, 0.95, 0.55) } else { Vec3A::ONE };
        mul[mat::HAIR as usize] = Vec3A::splat(0.45 + seed * 1.1);
        let fall = k.extra[2] as f32 / 255.0;
        mul[mat::LEAF as usize] = mix(Vec3A::ONE, vec3a(1.12, 1.0, 0.72), seed * 0.6) * (0.80 + 0.38 * two) * mix(Vec3A::ONE, vec3a(1.7, 0.95, 0.35), smooth(seed * 0.55, seed * 0.55 + 0.45, fall)) * mix(Vec3A::ONE, vec3a(0.74, 0.60, 0.58), self.bare);
        mul[mat::NEEDLE as usize] = Vec3A::splat(0.80 + 0.38 * two);
        mul[mat::EVER as usize] = mix(Vec3A::ONE, vec3a(1.12, 1.0, 0.72), seed * 0.6) * (0.80 + 0.38 * two);
        let snow = k.tint[3] as f32 / 255.0;
        let w0 = (at - self.view.eye).dot(self.view.fwd).max(self.view.near);
        let c = self.view.vp * at.extend(1.0);
        let w = 1.0 / c.w.max(self.view.near);
        Dyes {
            mul, glow, snow, soot: k.extra[0] as f32 / 255.0,
            on: (flags & fl::LIT != 0) as u8 as f32 * smooth(two * 0.5, two * 0.5 + 0.12, night),
            sun: Vec3A::from(e.sun_col) * spot.shade, rise: 1.0 / m.height.max(0.01), sky: Vec3A::from(e.sky), low: Vec3A::from(e.low),
            bounce: Vec3A::from(e.sun_col) * (e.sun.y.max(0.0) * 0.055 * spot.shade * (1.0 + 3.0 * snow)),
            mist: self.mist_at(w0, at.y), dim: self.corner((c.x * w * 0.5 + 0.5) * self.view.size.x, (0.5 - c.y * w * 0.5) * self.view.size.y),
            extra: if flags & fl::PICKED != 0 { vec3a(0.55, 0.40, 0.18) } else { Vec3A::ZERO } + if flags & fl::GLOW != 0 { vec3a(0.12, 0.34, 0.07) * (0.25 + 0.75 * night) } else { Vec3A::ZERO },
        }
    }
    fn curve(&self, v: f32) -> f32 { self.art.curve[(((v.max(0.0) * 0.18).sqrt() * (TONE as f32 / TONE_TOP)) as usize).min(TONE)] }
    /// A person or an animal seen from afar, as a small picture. Returns false as long as there is none like it.
    pub fn figure(&self, crowd: &Crowd, slot: usize, k: &Inst, spot: Spot, grid: &Grid, out: &mut Out) -> bool {
        let (v, e) = (self.view, self.env);
        let at = Vec3::from_array(k.pos);
        let c = v.vp * at.extend(1.0);
        if c.w < v.near { return true; }
        let iw = 1.0 / c.w;
        let (x, y) = ((c.x * iw * 0.5 + 0.5) * v.size.x, (0.5 - c.y * iw * 0.5) * v.size.y);
        let px = v.scale * iw * k.scale;
        let flat = (1.0 - v.fwd.y * v.fwd.y).sqrt().max(0.05);
        let ahead = (k.rot[0] * v.fwd.x + k.rot[1] * v.fwd.z) / flat;
        let Some(i) = crowd.find(slot, k.rot[0] * v.right.x + k.rot[1] * v.right.z, ahead, k.anim[0], k.phase, px) else { return false };
        let p = crowd.pictures[i].as_ref().unwrap();
        let f = px / p.ppu;
        let (seed, two, flags) = (k.anim[2] as f32 / 255.0, k.extra[1] as f32 / 255.0, k.anim[3]);
        let here = e.sun_col * (0.62 * spot.sun[1] * spot.shade) + e.sky * 0.85 + Vec3::from(spot.lamps);
        let m = (1.0 - self.mist_at(c.w, at.y) * 0.6) * self.corner(x, y);
        let mut own = if flags & fl::SICK != 0 { vec3(0.72, 1.02, 0.66) } else { Vec3::ONE };
        if flags & fl::PICKED != 0 { own *= 1.35; }
        if flags & fl::GLOW != 0 { own *= vec3(0.8, 1.45, 0.7); }
        let white = self.curve(super::crowd::WHITE);
        let tint = std::array::from_fn(|i| (self.curve(here[i]) / white * own[i] * m * 256.0).clamp(0.0, 1600.0) as u16);
        // From afar all dyes look a little more alike.
        let dress = if p.dyed { mix(dye(seed), Vec3A::ONE, 0.30) * p.own * (0.72 + two * 0.40) } else { vec3a(lin(k.tint[0]), lin(k.tint[1]), lin(k.tint[2])) };
        let dress = self.show(dress * Vec3A::from(here * own) * 1.15);
        let cloth = dress.map(|v| (v as f32 * m * 1.004) as u16);
        let step = if matches!(k.anim[0], 1..=3) { k.phase.cos().abs() * 0.02 * px } else { 0.0 };
        let (x0, y0) = (x - p.foot.0 * f, y - p.foot.1 * f - step);
        let put = Feet { x: x0, y: y0, f, foot: y, z: iw * 1.0006, up: -v.fwd.y / flat * iw / v.scale, down: flat / (-v.fwd.y).max(0.1) * iw / v.scale * 1.06, tint, cloth };
        let id = out.late.len() as u32;
        out.late.push(Late::Figure { put, picture: i as u32 });
        let bins = &mut out.late_bins;
        grid.touch(x0, y0, x0 + p.cut.w as f32 * f, y0 + p.cut.h as f32 * f, |b| bins[b].push((iw, id)));
        true
    }
    /// The same while its picture is still being painted: soft patches of colour.
    pub fn speck(&self, m: &Model, k: &Inst, spot: Spot, grid: &Grid, wide: f32, out: &mut Out) {
        let at = Vec3::from_array(k.pos);
        let c = self.view.vp * at.extend(1.0);
        if c.w < self.view.near { return; }
        let w = 1.0 / c.w;
        let (x, y) = ((c.x * w * 0.5 + 0.5) * self.view.size.x, (0.5 - c.y * w * 0.5) * self.view.size.y);
        let px = self.view.scale * w * k.scale;
        let e = self.env;
        let light = Vec3A::from(e.sun_col) * (0.42 * spot.sun[1] * spot.shade) + Vec3A::from(e.sky) * 0.85 + spot.lamps * 0.9;
        let (seed, two) = (k.anim[2] as f32 / 255.0, k.extra[1] as f32 / 255.0);
        let cloth = if m.beast { Vec3A::ONE } else { dye(seed) * (0.78 + two * 0.44) };
        let tint = vec3a(lin(k.tint[0]), lin(k.tint[1]), lin(k.tint[2]));
        let own = [m.mean[0] * cloth + tint * m.tinted[0], m.mean[1] + tint * m.tinted[1]];
        let mist = self.mist_at(c.w, at.y);
        let dim = self.corner(x, y);
        let pack = |v: Vec3A| { let s = self.show(v); let s: [u32; 3] = std::array::from_fn(|i| ((s[i] as f32 + (self.fog[i] - s[i] as f32) * mist) * dim) as u32); s[0] << 16 | s[1] << 8 | s[2] };
        let step = if k.anim[0] == 1 || k.anim[0] == 2 { k.phase.sin().abs() * 0.10 } else { 0.0 };
        let h = m.height * px * 0.86;
        let half = (wide * px * 0.5).max(0.8);
        let z = w * 1.0008;
        let lying = k.anim[0] == Act::Fall as u8 || k.anim[0] == Act::Lie as u8 || k.anim[0] == SWIM;
        let parts: [(f32, f32, f32, u32); 2] = if lying { [(half * 2.2, 0.0, h * 0.26, pack(own[0] * light)), (0.0, 0.0, 0.0, 0)] } else { [(half, h * step, h * 0.68, pack(own[0] * light)), (half * 0.72, h * 0.62, h, pack(own[1] * light))] };
        for (hw, lo, hi, c) in parts {
            if hw <= 0.0 { continue; }
            let id = out.late.len() as u32;
            let d = (x - hw, y - hi, x + hw, y - lo);
            out.late.push(Late::Dot { x0: d.0, y0: d.1, x1: d.2, y1: d.3, z, c });
            let bins = &mut out.late_bins;
            grid.touch(d.0, d.1, d.2, d.3, |b| bins[b].push((z, id)));
        }
    }
}
/// What a material looks like from close by. That plaster and felt are uneven shows only from very near.
fn weave(m: u8, near: bool) -> Option<Pattern> { match m { mat::THATCH => Some(Pattern::Thatch), mat::TILE => Some(Pattern::Tile), mat::STONE => Some(Pattern::Stone), mat::PLANK => Some(Pattern::Plank), mat::LEAF => Some(Pattern::Leaf), mat::NEEDLE | mat::EVER => Some(Pattern::Needle), mat::TURF => Some(Pattern::Turf), mat::PLAIN if near => Some(Pattern::Grain), _ => None } }
/// Colour of somebody's clothes relative to the common cloth of their people: linen, madder, woad, moss, plain.
fn dye(seed: f32) -> Vec3A { DYES[((seed * 255.0 + 0.5) as usize * 7 >> 4) % DYES.len()] }
const DYES: [Vec3A; 7] = [vec3a(1.45, 1.75, 2.30), vec3a(1.05, 0.46, 0.55), vec3a(1.0, 1.0, 1.0), vec3a(0.42, 0.78, 1.90), vec3a(1.30, 1.45, 1.60), vec3a(0.60, 0.98, 0.80), vec3a(0.62, 0.60, 0.66)];

trait Half { fn powf_half(self) -> Self; }
impl Half for Vec3A { #[inline(always)] fn powf_half(self) -> Vec3A { let v = super::simd::F4::new(self.x, self.y, self.z, 0.0).sqrt().arr(); vec3a(v[0], v[1], v[2]) } }

/// Thin line that fades towards its ends, or a small soft spot if both ends are the same: a drop, a flake, a spark.
#[derive(Clone, Copy)]
pub struct Dash { pub a: [f32; 2], pub b: [f32; 2], /** Inverse distances of the ends. */ pub z: [f32; 2], /** Half of the width. */ pub half: f32, /** Its light, see [`Puff`]. */ pub light: [f32; 3], pub strength: f32, /** 1 adds light, 0 covers. */ pub add: f32 }
impl Dash {
    /// Corners of the box around it.
    pub fn ends(&self) -> [f32; 4] { let r = self.half + 0.5; [self.a[0].min(self.b[0]) - r, self.a[1].min(self.b[1]) - r, self.a[0].max(self.b[0]) + r, self.a[1].max(self.b[1]) + r] }
}
pub fn dash(t: &mut impl Floor, d: &Dash) {
    let [left, top, right, low] = t.ends();
    let e = d.ends();
    let (iy0, iy1) = (((e[1] - 0.5).ceil() as i32).max(top), ((e[3] - 0.5).ceil() as i32).min(low));
    let (cx, cy) = ((d.a[0] + d.b[0]) * 0.5, (d.a[1] + d.b[1]) * 0.5);
    let (dx, dy) = (d.b[0] - d.a[0], d.b[1] - d.a[1]);
    let len = (dx * dx + dy * dy).sqrt();
    let spot = len < 0.5;
    let (ux, uy) = if spot { (0.0, 1.0) } else { (dx / len, dy / len) };
    let (reach, long) = (d.half + 0.5, if spot { d.half + 0.5 } else { len * 0.5 });
    // What is thinner than a point covers only a part of it.
    let full = (d.half * 2.0).min(1.0) * d.strength;
    let (z, dz) = ((d.z[0] + d.z[1]) * 0.5, (d.z[1] - d.z[0]) / len.max(0.5));
    t.expect((e[0] - 1.0) as i32 - 1, (e[2] + 1.0) as i32 + 1);
    for y in iy0..iy1 {
        let py = y as f32 + 0.5 - cy;
        let (mut l, mut r) = (e[0], e[2]);
        if uy.abs() > 1e-3 { let (m, w) = (cx + py * ux / uy, reach / uy.abs()); l = l.max(m - w); r = r.min(m + w); }
        if ux.abs() > 1e-3 { let (m, w) = (cx - py * uy / ux, long / ux.abs()); l = l.max(m - w); r = r.min(m + w); }
        let (x0, x1) = (((l - 0.5).ceil() as i32).max(left), ((r - 0.5).ceil() as i32).min(right));
        if x0 >= x1 { continue; }
        let (col, dep, veil) = t.row(x0, y, (x1 - x0) as usize);
        for (i, (o, far)) in col.iter_mut().zip(dep).enumerate() {
            let px = (x0 + i as i32) as f32 + 0.5 - cx;
            let (side, along) = (px * uy - py * ux, px * ux + py * uy);
            let k = if spot { (reach - (side * side + along * along).sqrt()).clamp(0.0, 1.0) } else { let f = along / long; (reach - side.abs()).clamp(0.0, 1.0) * (1.0 - f * f).max(0.0) };
            if z + dz * along <= *far { continue; }
            let a = k * full * veil.map_or(1.0, |v| 1.0 - v[i] as f32 / 255.0);
            if a > 0.01 { *o = *o & 0xff000000 | kindle(*o, 1.0 - a * (1.0 - d.add), d.light.map(|c| c * a)); }
        }
    }
}
/// Soft shadow of something small, lying on the ground.
#[derive(Clone, Copy)]
pub struct Blot { /** Middle and both half axes on the screen. */ pub c: [f32; 2], pub a: [f32; 2], pub b: [f32; 2], /** Inverse distance of the middle, and how much it grows along each half axis. */ pub z: [f32; 3], /** Share of the light that is missing in the middle. */ pub dark: f32 }
impl Blot {
    /// Corners of the box around it.
    pub fn ends(&self) -> [f32; 4] { let (w, h) = (self.a[0].hypot(self.b[0]), self.a[1].hypot(self.b[1])); [self.c[0] - w, self.c[1] - h, self.c[0] + w, self.c[1] + h] }
}
/// Steps in which a shadow fades from its middle to its edge.
const FADE: usize = 64;
pub fn blot(t: &mut impl Floor, d: &Blot) {
    // The same course as in the picture that a graphics card uses.
    static COURSE: std::sync::LazyLock<[f32; FADE + 1]> = std::sync::LazyLock::new(|| std::array::from_fn(|i| super::super::noise::blot((i as f32 / FADE as f32).sqrt()) * 256.0));
    let det = d.a[0] * d.b[1] - d.a[1] * d.b[0];
    if det.abs() < 0.05 { return; }
    let [left, top, right, low] = t.ends();
    let e = d.ends();
    let (iy0, iy1) = (((e[1] - 0.5).ceil() as i32).max(top), ((e[3] - 0.5).ceil() as i32).min(low));
    if iy0 >= iy1 || e[2] <= left as f32 || e[0] >= right as f32 { return; }
    let dark: [u32; FADE + 1] = std::array::from_fn(|i| (COURSE[i] * d.dark) as u32);
    // Where a point lies between the axes: from the middle 0 to the edge 1.
    let (ux, uy, vx, vy) = (d.b[1] / det, -d.b[0] / det, -d.a[1] / det, d.a[0] / det);
    let (zx, zy) = (d.z[1] * ux + d.z[2] * vx, d.z[1] * uy + d.z[2] * vy);
    let q = ux * ux + vx * vx;
    // The land is never quite as even as the shadow. It takes it a little above and more below, and less and less of it, in cells.
    let cells = 1.0 / (d.z[0] * d.z[0]);
    t.expect(e[0] as i32 - 2, e[2] as i32 + 2);
    for y in iy0..iy1 {
        let py = y as f32 + 0.5 - d.c[1];
        // The ends of the row within the ellipse.
        let half = (uy * ux + vy * vx) * py;
        let (mid, rest) = (-half / q, half * half - q * ((uy * uy + vy * vy) * py * py - 1.0));
        if rest <= 0.0 { continue; }
        let wide = rest.sqrt() / q;
        let (x0, x1) = (((d.c[0] + mid - wide - 0.5).ceil() as i32).max(left), ((d.c[0] + mid + wide - 0.5).ceil() as i32).min(right));
        if x0 >= x1 { continue; }
        let (col, dep, veil) = t.row(x0, y, (x1 - x0) as usize);
        let px = x0 as f32 + 0.5 - d.c[0];
        let (mut u, mut v, mut z) = (px * ux + py * uy, px * vx + py * vy, d.z[0] + px * zx + py * zy);
        for (i, (o, far)) in col.iter_mut().zip(dep).enumerate() {
            let k = dark[((u * u + v * v) * FADE as f32).min(FADE as f32) as usize];
            let above = (*far - z) * cells;
            (u, v, z) = (u + ux, v + vx, z + zx);
            let take = (1.0 - ((above - 0.10) * 5.0).max((-0.40 - above) * 1.6)).clamp(0.0, 1.0);
            if take <= 0.0 { continue; }
            let k = (k as f32 * take) as u32;
            let k = 256 - veil.map_or(k, |v| k * (256 - v[i] as u32) >> 8);
            let c = *o;
            *o = c & 0xff000000 | (c & 0xff00ff) * k >> 8 & 0xff00ff | (c & 0x00ff00) * k >> 8 & 0x00ff00;
        }
    }
}
/// Rectangle with soft edges: every pixel is covered as much as the shape covers it.
pub fn dot<F: Floor>(t: &mut F, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, c: u32) {
    let [left, top, right, low] = t.ends();
    let (ix0, iy0) = ((x0.floor() as i32).max(left), (y0.floor() as i32).max(top));
    let (ix1, iy1) = ((x1.ceil() as i32).min(right), (y1.ceil() as i32).min(low));
    if ix0 >= ix1 { return; }
    t.expect(ix0, ix1);
    for y in iy0..iy1 {
        let v = (y1.min(y as f32 + 1.0) - y0.max(y as f32)).clamp(0.0, 1.0);
        let (col, dep, veil) = t.row(ix0, y, (ix1 - ix0) as usize);
        for (i, (o, d)) in col.iter_mut().zip(dep).enumerate() {
            let x = (ix0 + i as i32) as f32;
            let thin = veil.map_or(256, |v| 256 - v[i] as u32);
            let a = ((x1.min(x + 1.0) - x0.max(x)).clamp(0.0, 1.0) * v * thin as f32) as u32;
            if a < 8 || z <= *d { continue; }
            let b = *o;
            let ch = |s: u32| ((c >> s & 255) * a + (b >> s & 255) * (256 - a)) >> 8;
            *o = ch(16) << 16 | ch(8) << 8 | ch(0);
            if F::KEEPS && a > 150 { *d = z; }
        }
    }
}
/// Draws the triangles of one tile. They lie in the caches of other cores, so they are asked for a little ahead.
pub fn paint_all(t: &mut Tile, o: &Out, bin: usize, art: &Art) {
    let list = &o.bins[bin][..];
    #[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))]
    for (n, &i) in list.iter().enumerate() {
        #[cfg(target_arch = "x86_64")]
        if let Some(&next) = list.get(n + 6) && let Some(k) = o.tris.get(next as usize) {
            use std::arch::x86_64::*;
            let at = k as *const Tri as *const i8;
            unsafe { _mm_prefetch::<_MM_HINT_T0>(at); _mm_prefetch::<_MM_HINT_T0>(at.add(std::mem::size_of::<Tri>() - 1)); }
        }
        paint(t, &o.tris[i as usize], art);
    }
}
/// Draws a prepared triangle.
pub fn paint(t: &mut Tile, k: &Tri, art: &Art) {
    let mark = (k.mark as u32) << 24;
    if k.tex == 255 && k.c[0] == k.c[1] && k.c[1] == k.c[2] { let c = k.c[0]; flat(t, &k.p, (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32 | mark); return; }
    let c = k.c.map(|c| F4::new(c[2] as f32 + 0.5, c[1] as f32 + 0.5, c[0] as f32 + 0.5, 0.0));
    let tex = (k.tex != 255).then(|| (&art.cloth[k.tex as usize][k.mip as usize][..], PATTERN >> k.mip));
    shaded(t, &k.p, c, &Cloth { tex, uv: k.uv, mark });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{cam::Camera, ground::Ground, scene::Library};
    use mundarium_sim::{culture::Culture, model::Kind, util::Rng};
    /// In a long game very many things pass by. Only those in view may hold on to memory.
    #[test]
    fn colours_of_things_that_have_left_the_view_are_forgotten() {
        let mut t = Tints::new();
        let mut picture = |from: u64, n: u64, looks: usize| {
            t.turn(true);
            for i in from..from + n { if let Some(mut c) = t.find((i + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15), looks, 18) { c.known[looks - 1] = 1; } }
            t.weight() as f32 / 1048576.0
        };
        // An hour over great towns, with new houses in every picture.
        let mut most = 0.0f32;
        for p in 0..600 { let w = picture(p * 20, 2000, 6000); if p % 50 == 49 { most = most.max(w); } }
        // What is in view needs 46 MB, and what has just left it may take as much again.
        assert!((30.0..110.0).contains(&most), "{most:.0} MB");
        // Then a village of small things, partly in the places that the large ones had.
        let mut rest = 0.0;
        for _ in 0..140 { rest = picture(5, 2000, 400); }
        assert!((2.0..7.0).contains(&rest), "{rest:.1} MB are left");
    }
    /// A large house asks for the sun before its walls, never inside them, however it is turned.
    #[test]
    fn light_is_asked_for_before_the_walls() {
        let lib = Library::new();
        let m = Model::new(&lib.meshes[lib.building(Kind::Hall, Culture::Skarn, 3, 0)]);
        assert!(m.walls[0] > 1.0 && m.walls[1] > 1.0 && m.walls[0].max(m.walls[1]) <= m.radius, "{:?} {}", m.walls, m.radius);
        for i in 0..48 { for j in 0..16 {
            let (t, a) = (i as f32 * 0.131, j as f32 * 0.393);
            let way = vec3(a.cos(), 0.0, a.sin());
            let f = m.fronts([t.cos(), t.sin()], 1.0, way, 0.2);
            assert!(f[0].1 + f[1].1 > 0.99, "turned away from both walls");
            for (p, share) in f {
                let (x, z) = (p.x * t.cos() + p.z * t.sin(), p.z * t.cos() - p.x * t.sin());
                assert!(x.abs() > m.walls[0] + 0.19 || z.abs() > m.walls[1] + 0.19, "{x} {z} lies inside");
                assert!(share < 0.01 || p.dot(way) > 0.0, "a wall that looks away");
            }
        } }
    }
    /// How long it takes to place buildings. Run with `cargo test --profile fast -p mundarium --lib speed_of_placing -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures, checks nothing"]
    fn speed_of_placing() {
        let (lib, art) = (Library::new(), Art::new());
        let g = Ground::new(384, 384);
        for (name, dist, far) in [("whole map", 370.0, true), ("half of it", 200.0, true), ("near models", 90.0, false)] {
            let mut cam = Camera::new(glam::vec2(384.0, 384.0));
            (cam.at, cam.dist) = (glam::vec2(192.0, 192.0), dist);
            cam.settle(&g, 10.0);
            let view = cam.view(glam::vec2(480.0, 270.0));
            let env = Env::new(3.0, 0.4, 0.3, 0.0, 0.0, 0.1, glam::vec2(0.1, 0.0), glam::Vec2::ZERO, 0.0);
            let sun = Sun { env: &env, art: &art, view: &view, fog: Vec3A::splat(120.0), fogk: (1.0, 0.0), autumn: 0.0, bare: 0.0, clock: 3.0 };
            let mut rng = Rng::new(7);
            let mut list: Vec<(usize, Inst)> = (0..3000).map(|_| {
                let (k, c, e) = ([Kind::House, Kind::Wall, Kind::Granary, Kind::House, Kind::Wall, Kind::Craft][rng.below(6)], Culture::ALL[rng.below(4)], rng.below(5) as u8);
                let a = rng.f() * std::f32::consts::TAU;
                let r = dist * 0.36;
                let at = [192.0 + rng.range(-r, r), 0.0, 192.0 + rng.range(-r, r) * 0.6];
                (if far { lib.building_far(k, c, e, 0) } else { lib.building(k, c, e, 0) }, Inst { pos: at, scale: 1.0, rot: [a.cos(), a.sin()], cut: 1e6, phase: 0.0, tint: [120, 60, 40, 0], anim: [0, 0, rng.below(255) as u8, 0], extra: [0, rng.below(255) as u8, 0, 0] })
            }).collect();
            list.sort_by_key(|x| x.0);
            let models: Vec<Option<Model>> = (0..lib.meshes.len()).map(|i| list.iter().any(|x| x.0 == i).then(|| Model::new(&lib.meshes[i]))).collect();
            let grid = Grid::new(480, 270, 90);
            let (mut out, mut tints) = (Out::default(), Tints::new());
            let mut best = f64::MAX;
            for _ in 0..8 {
                let t = std::time::Instant::now();
                for _ in 0..12 {
                    tints.turn(true);
                    out.clear(grid.tiles());
                    for (i, k) in &list { sun.place(models[*i].as_ref().unwrap(), k, &|| Spot { sun: [1.0; 2], lamps: Vec3A::ZERO, shade: 1.0 }, &grid, view.px(Vec3::from_array(k.pos)), Parts::Still, Some(&tints), &mut out); }
                }
                best = best.min(t.elapsed().as_secs_f64());
            }
            println!("{name}: {:.0} ns for a building, {:.1} triangles of it drawn", best * 1e9 / 12.0 / 3000.0, out.tris.len() as f32 / 3000.0);
        }
    }
}
