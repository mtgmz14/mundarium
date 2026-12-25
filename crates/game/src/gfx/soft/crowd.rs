//! People and animals seen from afar: small pictures of the true models, painted once for every direction and posture and
//! put wherever somebody stands. Clothes and banners have a channel of their own, so one picture serves all colours.
use super::super::mesh::{Mesh, bone, mat};
use super::super::scene::{Library, SWIM};
use super::art::*;
use super::grove::LASTS;
use super::raster::{Cutout, P, spans};
use super::things::pose;
use glam::{Mat3A, Vec3, Vec3A, vec3, vec3a};
use mundarium_sim::model::Act;
use mundarium_sim::util::smooth;
use std::sync::atomic::{AtomicU8, Ordering};

/// Points per unit of the painted sizes.
const SIZES: [f32; 7] = [8.0, 11.0, 15.0, 20.0, 27.0, 38.0, 53.0];
/// Directions, counted from the right-hand side of the picture.
const TURNS: usize = 8;
/// Standing, a step with either leg, tool up, tool down (animals: grazing), lying, swimming.
const POSES: usize = 7;
/// The light in which the pictures are painted, and what cloth shows of it at its brightest.
pub const WHITE: f32 = 2.0;
const FINE: usize = 4;

pub struct Picture { pub cut: Cutout, /** Place of the feet. */ pub foot: (f32, f32), pub ppu: f32, /** Whether the clothes are dyed, and their colour before that; banners otherwise. */ pub dyed: bool, pub own: Vec3A, pitch: f32, at: u64, /** When it was last asked for. */ used: u64 }
pub struct Crowd { pub pictures: Vec<Option<Picture>>, wanted: Vec<AtomicU8>, frame: u64, /** The picture looked at last by [`Self::tidy`]. */ eye: usize }
/// A picture on its way.
pub struct Sketch { key: usize, pitch: f32, at: u64, picture: Option<Picture> }

fn key(slot: usize, turn: usize, pose: usize, size: usize) -> usize { ((slot * TURNS + turn) * POSES + pose) * SIZES.len() + size }

impl Crowd {
    pub fn new() -> Crowd { let n = Library::FOLK * TURNS * POSES * SIZES.len(); Crowd { pictures: (0..n).map(|_| None).collect(), wanted: (0..n).map(|_| AtomicU8::new(0)).collect(), frame: 0, eye: 0 } }
    /// The picture of somebody, or one like it; asks for the right one if it is missing. `side` and `ahead` are the heading
    /// as the viewer sees it, `px` the points per unit.
    #[inline]
    pub fn find(&self, slot: usize, side: f32, ahead: f32, act: u8, phase: f32, px: f32) -> Option<usize> {
        let turn = ((ahead.atan2(side) * (TURNS as f32 / std::f32::consts::TAU)).round() as i32).rem_euclid(TURNS as i32) as usize;
        let s = phase.sin();
        let beast = slot >= Library::PERSONS;
        let pose = match act {
            1..=3 => if s > 0.45 { 1 } else if s < -0.45 { 2 } else { 0 },
            _ if beast => if act == Act::Graze as u8 { 3 } else { 0 },
            4..=7 | 11 => if s > 0.0 { 3 } else { 4 },
            14 | 16 => 5,
            SWIM => 6,
            _ => 0,
        };
        let size = SIZES.partition_point(|s| *s < px * 0.94).min(SIZES.len() - 1);
        let k = key(slot, turn, pose, size);
        self.wanted[k].store(1, Ordering::Relaxed);
        let have = |k: usize| self.pictures[k].is_some().then_some(k);
        if self.pictures[k].is_some() { return Some(k); }
        let other = (0..SIZES.len()).rev().find_map(|s| have(key(slot, turn, pose, s))).or_else(|| have(key(slot, turn, 0, size))).or_else(|| (0..TURNS).find_map(|t| have(key(slot, t, 0, size))));
        // What stands in for something else is in use as well.
        if let Some(o) = other { self.wanted[o].fetch_or(2, Ordering::Relaxed); }
        other
    }
    /// What to paint next: whatever was asked for in the last frame, then pictures seen from another height than now.
    /// While the world rushes past (`rush`) that may be a little more.
    pub fn plan(&mut self, pitch: f32, spare: f32, rush: bool) -> Vec<Sketch> {
        self.frame += 1;
        let mut todo: Vec<(f32, usize)> = vec![];
        for (k, w) in self.wanted.iter_mut().enumerate() {
            let asked = std::mem::take(w.get_mut());
            if asked == 0 { continue; }
            match &mut self.pictures[k] {
                None => todo.push((1e3, k)),
                Some(p) => { p.used = self.frame; let off = (p.pitch - pitch).abs(); if off > if rush { 0.16 } else { 0.05 } && asked & 1 != 0 { todo.push((off * (1.0 + (self.frame - p.at) as f32 * 0.02), k)); } }
            }
        }
        self.tidy();
        todo.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut time = spare;
        let mut out = vec![];
        for (u, k) in todo {
            let c = 0.03 + 0.12 * (SIZES[k % SIZES.len()] / 20.0).powi(2);
            if time - c < if u > 500.0 { -spare } else { 0.0 } { break; }
            time -= c;
            out.push(Sketch { key: k, pitch, at: self.frame, picture: None });
        }
        out
    }
    pub fn collect(&mut self, done: Vec<Sketch>) { for s in done { if s.picture.is_some() { self.pictures[s.key] = s.picture; } } }
    /// Looks at a few pictures before every frame and drops those that nobody has needed for a long time. Once somebody is on
    /// the way to the screen nothing may go any more: a picture often stands in for another one that is still missing.
    fn tidy(&mut self) {
        for _ in 0..64 { self.eye = (self.eye + 1) % self.pictures.len(); let p = &mut self.pictures[self.eye]; if p.as_ref().is_some_and(|p| p.used + LASTS < self.frame) { *p = None; } }
    }
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { self.pictures.iter().flatten().map(|p| p.cut.weight()).sum() }
}
impl Default for Crowd { fn default() -> Self { Self::new() } }

impl Sketch {
    pub fn draw(&mut self, lib: &Library, art: &Art) {
        let (size, k) = (self.key % SIZES.len(), self.key / SIZES.len());
        let (step, k) = (k % POSES, k / POSES);
        let (turn, slot) = (k % TURNS, k / TURNS);
        let beast = slot >= Library::PERSONS;
        if step == 6 && !beast { let a = turn as f32 / TURNS as f32 * std::f32::consts::TAU; self.picture = Some(paint(&lib.meshes[lib.folk_mesh(slot)], art, self.pitch, a, SWIM, 0.9, 0, if slot % 6 > 0 { mat::BANNER } else { mat::CLOTH }, SIZES[size], self.at)); return; }
        let (act, phase) = match (step, beast) { (1, _) => (Act::Run, 1.2), (2, _) => (Act::Run, -1.2), (3, true) => (Act::Graze, 0.0), (3, _) => (Act::Hammer, 1.4), (4, _) => (Act::Hammer, -1.4), (5, false) => (Act::Fall, 0.0), _ => (Act::Stand, 0.0) };
        let kind = slot % 6;
        // Those who fight carry the arms of their age, everybody else a tool when at work.
        let tool = if beast { 0 } else if kind > 3 { bone::GUN } else if kind > 0 { bone::BLADE } else if step == 3 || step == 4 { bone::HOE } else { 0 };
        let dyed = if beast || kind > 0 { mat::BANNER } else { mat::CLOTH };
        let a = turn as f32 / TURNS as f32 * std::f32::consts::TAU;
        self.picture = Some(paint(&lib.meshes[lib.folk_mesh(slot)], art, self.pitch, a, act as u8, phase, tool, dyed, SIZES[size], self.at));
    }
}

fn lin(c: u8) -> f32 { (c as f32 / 255.0).powf(2.2) }

/// One figure, sixteen samples to a point, lit softly from above and from the left.
#[allow(clippy::too_many_arguments)]
fn paint(m: &Mesh, art: &Art, pitch: f32, turn: f32, act: u8, phase: f32, tool: u8, dyed: u8, ppu: f32, at: u64) -> Picture {
    let blank = Picture { cut: Cutout::default(), foot: (0.0, 0.0), ppu, dyed: false, own: Vec3A::ONE, pitch, at, used: at };
    if m.index.is_empty() { return blank; }
    let k = ppu * FINE as f32;
    let (sp, cp) = pitch.sin_cos();
    // The viewer looks into the picture and down; the heading is given in the same frame.
    let (up, fwd) = (vec3a(0.0, cp, -sp), vec3a(0.0, -sp, -cp));
    let (s, c) = turn.sin_cos();
    let yaw = Mat3A::from_cols(vec3a(c, 0.0, -s), Vec3A::Y, vec3a(s, 0.0, c));
    let flat = |p: Vec3A| P { x: p.x * k, y: -p.dot(up) * k, z: -p.dot(fwd) };
    let mut pos = Vec::with_capacity(m.verts.len());
    let mut nrm = Vec::with_capacity(m.verts.len());
    let mut shown = Vec::with_capacity(m.verts.len());
    let mut bones: Vec<([i8; 4], Option<glam::Affine3A>)> = vec![];
    for v in &m.verts {
        let id = [v.joint[0], v.joint[1], v.joint[2], v.normal[3]];
        let b = id[3] as u8;
        let a = match bones.iter().find(|x| x.0 == id) { Some(x) => x.1, None => { let j = vec3(v.joint[0] as f32, v.joint[1] as f32, v.joint[2] as f32) / 60.0; let a = pose(b, if b == bone::BODY { Vec3::ZERO } else { j }, act, tool, phase); bones.push((id, a)); a } };
        let q = a.unwrap_or(glam::Affine3A::IDENTITY);
        pos.push(yaw * q.transform_point3a(Vec3A::from_array(v.pos)));
        nrm.push((yaw * q.transform_vector3a(vec3a(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32))).normalize_or(Vec3A::Y));
        shown.push(a.is_some());
    }
    let scr: Vec<P> = pos.iter().map(|p| flat(*p)).collect();
    // The soft shade under the feet, as long and as wide as the body.
    let (mut rx, mut rz, mut mx, mut mz) = ((f32::MAX, f32::MIN), (f32::MAX, f32::MIN), 0.0, 0.0);
    for (p, ok) in pos.iter().zip(&shown) { if *ok && p.y < m.height * 0.75 { rx = (rx.0.min(p.x), rx.1.max(p.x)); rz = (rz.0.min(p.z), rz.1.max(p.z)); } }
    if rx.0 < rx.1 { mx = (rx.0 + rx.1) * 0.5; mz = (rz.0 + rz.1) * 0.5; }
    let (wx, wz) = ((rx.1 - rx.0).max(0.1) * 0.62, (rz.1 - rz.0).max(0.1) * 0.62);
    let (mut x0, mut y0, mut x1, mut y1) = ((mx - wx) * k, (mz - wz) * sp * k, (mx + wx) * k, (mz + wz) * sp * k);
    for (p, ok) in scr.iter().zip(&shown) { if *ok { x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y); } }
    let f = FINE as f32;
    // One empty point all round lets the edges be blended.
    let (ox, oy) = ((x0 / f - 1.0).floor() * f, (y0 / f - 1.0).floor() * f);
    let (w, h) = (((x1 - ox) / f + 1.0).ceil() as usize + 1, ((y1 - oy) / f + 1.0).ceil() as usize + 1);
    if w >= super::raster::WIDE { return blank; }
    let (sw, sh) = (w * FINE, h * FINE);
    let mut dep = vec![f32::MIN; sw * sh];
    let mut col = vec![([0u8; 3], 0u8); sw * sh];
    let sun = vec3a(-0.50, 0.72, 0.48).normalize();
    let tone = |v: f32| art.tone[((v.max(0.0).sqrt() * (TONE as f32 / TONE_TOP)) as usize).min(TONE)];
    for t in m.index.chunks_exact(3) {
        let i = [t[0] as usize, t[1] as usize, t[2] as usize];
        if !shown[i[0]] { continue; }
        let q = i.map(|i| P { x: scr[i].x - ox, y: scr[i].y - oy, z: scr[i].z });
        let a = super::raster::area(&q);
        if a > -1e-4 { continue; }
        let (zx, zy) = super::raster::slope(&q, [q[0].z, q[1].z, q[2].z], 1.0 / a);
        let v = &m.verts[i[0]];
        let kind = v.color[3];
        let n = (nrm[i[0]] + nrm[i[1]] + nrm[i[2]]).normalize_or(Vec3A::Y);
        let high = (pos[i[0]].y + pos[i[1]].y + pos[i[2]].y) / 3.0;
        // Small things need stronger light and shade than large ones to look round.
        let e = 0.80 * n.dot(sun).max(0.0) + (0.20 + 0.26 * (n.y * 0.5 + 0.5)) * (0.70 + 0.30 * smooth(0.0, m.height * 0.45, high));
        let c = if kind == dyed { ([0; 3], ((e.min(1.2) / 1.2).sqrt() * 255.0) as u8) } else {
            let own = if kind == mat::BANNER { vec3a(0.20, 0.13, 0.07) } else { vec3a(lin(v.color[0]), lin(v.color[1]), lin(v.color[2])) };
            // Seen from afar everything is a little greyer.
            let own = own.lerp(Vec3A::splat(own.dot(vec3a(0.30, 0.59, 0.11))), 0.18);
            let c = own * (e * WHITE * 1.05 + if kind == mat::METAL { 0.25 } else { 0.0 });
            ([tone(c.x), tone(c.y), tone(c.z)], 0)
        };
        spans(q, [0, 0, sw as i32, sh as i32], |y, xa, xb| {
            let mut z = q[0].z + (xa as f32 + 0.5 - q[0].x) * zx + (y as f32 + 0.5 - q[0].y) * zy;
            for x in xa..xb { let o = y as usize * sw + x as usize; if z > dep[o] { dep[o] = z; col[o] = c; } z += zx; }
        });
    }
    let mut body = vec![[0u8; 8]; w * h];
    let all = (FINE * FINE) as u32;
    for y in 0..h { for x in 0..w {
        let (mut s, mut c, mut n) = ([0u32; 3], 0u32, 0u32);
        for j in 0..FINE { for i in 0..FINE { let o = (y * FINE + j) * sw + x * FINE + i; if dep[o] > f32::MIN { n += 1; for (a, b) in s.iter_mut().zip(col[o].0) { *a += b as u32; } c += col[o].1 as u32; } } }
        let (gx, gz) = ((((x as f32 + 0.5) * f + ox) / k - mx) / wx, (((y as f32 + 0.5) * f + oy) / k / sp - mz) / wz);
        let shade = 0.46 * smooth(1.0, 0.30, (gx * gx + gz * gz).sqrt()) * (1.0 - n as f32 / all as f32);
        let a = n * 255 / all + (shade * 255.0) as u32;
        body[y * w + x] = [(s[2] / all) as u8, (s[1] / all) as u8, (s[0] / all) as u8, a.min(255) as u8, (c / all) as u8, 0, 0, 0];
    } }
    let dress: Vec<Vec3A> = m.verts.iter().filter(|v| v.color[3] == mat::CLOTH && dyed == mat::CLOTH).map(|v| vec3a(lin(v.color[0]), lin(v.color[1]), lin(v.color[2]))).collect();
    let own = if dress.is_empty() { Vec3A::ONE } else { dress.iter().sum::<Vec3A>() / dress.len() as f32 };
    Picture { cut: Cutout::new(w, h, body), foot: (-ox / f, -oy / f), ppu, dyed: dyed == mat::CLOTH, own, pitch, at, used: at }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Pictures nobody asks for go in time; what is on the screen stays, also when it stands in for something else.
    #[test]
    fn the_forgotten_make_room() {
        let mut c = Crowd::new();
        let blank = |used: u64| Some(Picture { cut: Cutout::new(1, 1, vec![[0; 8]]), foot: (0.0, 0.0), ppu: 1.0, dyed: false, own: Vec3A::ONE, pitch: 0.9, at: 0, used });
        let far = key(3, 0, 0, 0);
        for k in [key(1, 0, 0, 2), key(2, 0, 0, 0), far] { c.pictures[k] = blank(0); }
        let round = c.pictures.len() / 64 + 1;
        for i in 0..3 * round {
            if i == round { assert!(c.weight() == 3 * c.pictures[far].as_ref().unwrap().cut.weight(), "nothing goes before its time"); c.frame += LASTS; }
            assert_eq!(c.plan(0.9, 0.0, false).len(), 0);
            // The first is seen as it is, the second only in a size that is not there, the third not at all.
            let seen = [c.find(1, 1.0, 0.0, 0, 0.0, SIZES[2]), c.find(2, 1.0, 0.0, 0, 0.0, SIZES[4])];
            assert_eq!(seen, [Some(key(1, 0, 0, 2)), Some(key(2, 0, 0, 0))]);
            c.collect(vec![]);
            assert!(seen.iter().flatten().all(|k| c.pictures[*k].is_some()), "gone while still in use");
        }
        assert!(c.pictures[far].is_none(), "a picture stays for ever");
    }
    /// How long it takes to put small people into a finished band. Run with
    /// `cargo test --profile fast -p mundarium --lib speed_of_people -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures, checks nothing"]
    fn speed_of_people() {
        use super::super::{loom::{Grain, Ledge, Under}, raster::{Feet, figure}};
        let (lib, art) = (Library::new(), Art::new());
        let mut rng = mundarium_sim::util::Rng::new(5);
        for ppu in [11.0f32, 20.0, 38.0] {
            let size = SIZES.partition_point(|s| *s < ppu * 0.94);
            let kinds: Vec<Picture> = (0..64).map(|i| { let mut s = Sketch { key: key(i % 24, i % TURNS, i / 8 % 5, size), pitch: 0.9, at: 0, picture: None }; s.draw(&lib, &art); s.picture.unwrap() }).collect();
            for n in [2usize, 4] {
                let (w, h) = (1920, super::super::finish::BAND);
                let (lw, lh) = (w / n, h / n);
                let deep: Vec<f32> = (0..lw * lh).map(|i| 0.01 + i as f32 * 1e-9).collect();
                let low = vec![0x203040u32; lw * lh];
                let under = Under { low: &low, deep: &deep, grain: Grain { n, at: (0, 1) }, size: (lw, lh) };
                let mut rows = vec![0x506070u32; w * h];
                let list: Vec<(usize, Feet)> = (0..4000).map(|_| {
                    let k = rng.below(kinds.len());
                    let f = ppu / kinds[k].ppu;
                    let (x, y) = (rng.range(2.0, w as f32 - 70.0), rng.range(-4.0, h as f32 - 6.0));
                    (k, Feet { x, y, f, foot: y + kinds[k].foot.1 * f, z: 0.0101, up: 1e-7, down: 1e-7, tint: [250, 256, 240], cloth: [90, 120, 60] })
                }).collect();
                let mut best = f64::MAX;
                for _ in 0..30 {
                    let t = std::time::Instant::now();
                    let mut ledge = Ledge::new(&mut rows, w, (0, w), 0, &under);
                    for (k, p) in &list { figure(&mut ledge, p, &kinds[*k].cut); }
                    best = best.min(t.elapsed().as_secs_f64());
                }
                println!("{ppu} points per unit, grain {n}: {:.0} ns for a person of {} x {}", best * 1e9 / list.len() as f64, kinds[0].cut.w, kinds[0].cut.h);
            }
        }
    }
}
