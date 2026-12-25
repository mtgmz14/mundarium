//! Keeps pictures of the ground at eight levels of sharpness, chooses which to show and turns them into a net of squares.
use super::super::cam::{Ahead, View};
use super::super::env::Env;
use super::super::ground::*;
use super::super::scene::Scene;
use super::art::*;
use super::bake::*;
use super::finish::{corner, fade};
use super::raster::*;
use super::shade::Shade;
use super::simd::F4;
use crate::pool::{Pool, Split};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::CHUNK;
use mundarium_sim::util::{lerp, smooth};
use std::sync::Arc;
use std::time::Instant;

/// Pictures kept in memory; each takes about 400 kB.
const SLOTS: usize = 420;
const NONE: u16 = u16::MAX;
/// Side of a chunk in steps of the fine net, and its logarithm.
const SIDE: usize = CHUNK * FINE;
const TOPE: usize = SIDE.trailing_zeros() as usize;
/// How many changes of light the coarsest pictures may miss, and for how many seconds slow changes of the land are gathered.
const OLD: u32 = 12;
const PATIENCE: f32 = 1.2;
/// Urgency of work that has to be done at once, whatever time there is.
const URGENT: f32 = -10.0;

#[derive(Default)]
struct Pic { lv: usize, tx: usize, tz: usize, paint: Paint, lit: Vec<u32>, lit_id: u32, /** Sun and sky for which it was lit, see `glow`. */ was: (Vec3, Vec3), next: Vec<u32>, next_id: u32, used: u64, full: bool, busy: bool, dirty: Option<[usize; 4]>, /** Time from which the changed part should be painted. */ due: f32 }

/// A square of land to draw with a picture that covers it. Place and size in cells, `n` squares along each side.
#[derive(Clone, Copy, Debug)]
pub struct Item { slot: u16, x: usize, z: usize, size: usize, n: usize, first: usize, bbox: [i32; 4], px: f32 }

/// Moment for which pictures are lit, with everything needed to do it.
struct Moment { light: Light, ready: bool, /** Another map lies over the land: nothing lit before may be shown any more. */ recast: bool }

/// Work on the ground that may go on while a frame is being put together.
pub struct Desk { slot: usize, lv: usize, tx: usize, tz: usize, job: Job, paint: Paint, lit: Vec<u32>, next: Vec<u32>, rect: [usize; 4], both: bool, pub ms: f32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job { /** Something new or changed on the land. */ Paint, /** Light of the next moment. */ Relight, /** Shadows over the whole map. */ Wide, /** Sharp shadows around the eye. */ Near }
/// All that the workers need.
pub struct Shop<'a> { pub g: &'a Ground, pub art: &'a Art, pub pal: [[f32; 4]; PALETTE], pub casters: &'a (dyn Fn(&mut Shade) + Sync), next: Option<Moment> }

pub struct Land {
    slots: Vec<Pic>,
    index: Vec<Vec<u16>>,
    pub items: Vec<Item>,
    pub nodes: Vec<Knot>,
    /// Pictures asked for and not ready: urgency, level, column, row, and whether the eye misses them now.
    wanted: Vec<(f32, usize, usize, usize, bool)>,
    /// How many pictures the view needs, and how much of the usual sharpness they get so that all fit in memory.
    needed: usize,
    ease: f32,
    frame: u64,
    /// Seconds since the start, for changes that may wait.
    born: Instant, clock: f32,
    now: Option<Moment>,
    next: Option<Moment>,
    next_id: u32,
    /// The moment gone by, kept for its large tables.
    past: Option<Moment>,
    /// When the light last changed, and where the eye was when its shadows were laid.
    turned: Instant,
    eye: (Vec2, f32),
    /// The land has moved since the last shadows were begun. They fall far beyond the place that moved.
    shifted: bool,
    /// Number of the first moment with the map that lies over the land now. Pictures lit before it must not be shown.
    since: u32, recast: bool,
    /// Something laid over the land has changed and has to be shown; the second is set while the player waits for it.
    asked: bool,
    pub hasty: bool,
    /// The ground has jumped, as when a bomb falls: every picture of it changes in the same instant, whatever it costs. The
    /// flash hides that this takes a moment, and pictures that follow one by one would show as squares.
    pub heaved: bool,
    /// Lowest and highest point of every chunk, and how far the land departs from nets with squares of 1, 2, 4... fine steps.
    bounds: Vec<[f32; 2]>,
    /// Fingerprint of the shape of every chunk, and chunks that moved while the next shadows were being laid.
    prints: Vec<u64>,
    moved: Vec<u32>,
    rough: Vec<[f32; TOPE + 1]>,
    /// Net of every chunk: squares of `1 << e` fine steps, and how far it has moved on from the net twice as coarse.
    form: Vec<(u8, f32)>,
    /// How far the drawn surface of every chunk lies from the true one.
    dips: Vec<Dip>,
    /// Sharpness of the picture that covers every block of 4x4 cells.
    pub cover: Vec<u8>,
    over: Option<Arc<Vec<[u8; 4]>>>,
    pub sea: Sea,
    pub mist: Vec3,
    /// How ripples come out with nearness, see `Turf::far`.
    haze: [f32; 2],
    seen: (Vec2, f32),
    pub stats: LandStats,
    /// Milliseconds that one picture takes to paint and to light.
    cost: [f32; 2],
}
/// The drawn surface of a chunk against the true one in every fine point, in parts of `UNIT`: first with a net twice as coarse
/// as `of`, then with `of` itself. What is drawn lies between the two.
#[derive(Clone)]
struct Dip { of: u8, by: Vec<[i16; 2]> }
impl Default for Dip { fn default() -> Dip { Dip { of: u8::MAX, by: vec![] } } }
impl Dip {
    const UNIT: f32 = 1024.0;
    fn fill(&mut self, g: &Ground, x: usize, z: usize, e: u8) {
        let mut t = [[0.0f32; SIDE + 1]; SIDE + 1];
        for (j, row) in t.iter_mut().enumerate() { for (i, v) in row.iter_mut().enumerate() { *v = Land::face(g, x + i, z + j); } }
        self.of = e;
        self.by.clear();
        for j in 0..=SIDE { for i in 0..=SIDE {
            self.by.push([e as usize + 1, e as usize].map(|e| {
                let q = 1usize << e.min(TOPE);
                let (a, b) = ((i & !(q - 1)).min(SIDE - q), (j & !(q - 1)).min(SIDE - q));
                let (u, v) = ((i - a) as f32 / q as f32, (j - b) as f32 / q as f32);
                ((lerp(lerp(t[b][a], t[b][a + q], u), lerp(t[b + q][a], t[b + q][a + q], u), v) - t[j][i]) * Self::UNIT).round().clamp(-16000.0, 16000.0) as i16
            }));
        } }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct LandStats { pub items: usize, pub quads: usize, pub painted: usize, pub lit: usize, /** Pictures in view that are not there in the sharpness they should have. */ pub missing: usize, /** Pictures in view that were lit for another moment. */ pub stale: usize, /** The same for the view that comes next. */ pub coming: usize, /** The light has just changed. */ pub turned: bool, /** Milliseconds: planning, choosing pictures, the net, water. */ pub ms: [f32; 4] }

fn stream(x: f32) -> f32 { x - x.floor() }
/// Light of the sun and of the sky on open level ground.
fn glow(e: &Env) -> (Vec3, Vec3) { (e.sun_col * e.sun.y.max(0.0), e.sky * 0.95) }

impl Land {
    pub fn new() -> Land {
        Land { slots: vec![], index: vec![], items: vec![], nodes: vec![], wanted: vec![], needed: 0, ease: 1.0, frame: 0, born: Instant::now(), clock: 0.0, now: None, next: None, next_id: 1, past: None, turned: Instant::now(), eye: (Vec2::ZERO, 1.0), shifted: false, since: 0, recast: false, asked: false, hasty: false, heaved: false, bounds: vec![], prints: vec![], moved: vec![], rough: vec![], form: vec![], dips: vec![], cover: vec![], over: None, sea: Sea { ripple: vec![0; RIPPLE * RIPPLE + 1], code: [0; 256], white: [255; 3] }, mist: Vec3::ZERO, haze: [0.0, -1.0], seen: (Vec2::ZERO, 0.0), stats: LandStats::default(), cost: [3.0, 1.2] }
    }
    /// Forgets everything: another world is coming.
    pub fn reset(&mut self) {
        for s in &mut self.slots { s.full = false; s.lit_id = 0; s.next_id = 0; s.dirty = None; }
        // Places of the old world may not exist in the new one.
        (self.index, self.bounds, self.items, self.wanted, self.moved) = (vec![], vec![], vec![], vec![], vec![]);
        (self.now, self.next, self.past, self.over) = (None, None, None, None);
        (self.asked, self.hasty, self.heaved, self.shifted, self.recast) = (false, false, false, false, false);
    }
    /// The coarse pictures, which stand in for all others, are not there yet.
    pub fn blank(&self, g: &Ground) -> bool { self.now.is_none() || (0..2).any(|lv| (0..g.map.h.div_ceil(span(lv))).any(|tz| (0..Self::cols(g, lv)).any(|tx| self.ready(g, lv, tx, tz).is_none()))) }
    fn cols(g: &Ground, lv: usize) -> usize { g.map.w.div_ceil(span(lv)) }

    /// Lays a map over the land; `other` when it shows something else than the one before.
    pub fn veil(&mut self, o: &[[u8; 4]], other: bool) {
        if self.over.as_ref().is_some_and(|v| v[..] == *o) { return; }
        self.over = Some(Arc::new(o.to_vec()));
        self.asked = true;
        if other { self.recast = true; self.drop_next(); }
    }
    /// Gives up the light that is being prepared: something else is wanted by now.
    fn drop_next(&mut self) { self.hasty = true; if let Some(n) = self.next.take() { self.recast |= n.recast; self.past.get_or_insert(n); } }
    /// Notes which pictures no longer agree with the land.
    pub fn soil(&mut self, g: &mut Ground) {
        let chunks = g.cols() * g.rows();
        if self.index.is_empty() || self.bounds.len() != chunks {
            self.index = (0..LEVELS).map(|lv| vec![NONE; Self::cols(g, lv) * g.map.h.div_ceil(span(lv))]).collect();
            for s in &mut self.slots { s.full = false; }
            self.bounds = vec![[0.0; 2]; chunks];
            self.prints = vec![0; chunks];
            self.rough = vec![[0.0; TOPE + 1]; chunks];
            self.form = vec![(0, 1.0); chunks];
            self.dips = vec![Dip::default(); chunks];
            self.cover = vec![0; (g.map.w / 4) * (g.map.h / 4)];
            g.renew();
        }
        let mut jumps = 0;
        for (i, area, how) in g.fresh() {
            let due = self.born.elapsed().as_secs_f32() + if how & HASTE != 0 { 0.0 } else { PATIENCE };
            let (cx, cz) = (i % g.cols() * CHUNK, i / g.cols() * CHUNK);
            let was = self.bounds[i];
            if how & MOVED != 0 && self.measure(g, i, cx, cz) {
                self.dips[i].of = u8::MAX;
                let b = self.bounds[i];
                if was != [0.0; 2] && ((b[0] - was[0]).abs() > 1.0 || (b[1] - was[1]).abs() > 1.0) { jumps += 1; }
                // Shadows laid before the land moved would leave it in the dark.
                for m in [&mut self.now, &mut self.next].into_iter().flatten() { m.light.mend(g, cx, cz); }
                self.moved.push(i as u32);
                self.shifted = true;
            }
            for lv in 0..LEVELS {
                let (s, t) = (span(lv), texels(lv));
                let (x0, z0, x1, z1) = ((cx + area[0] as usize) as f32 - 2.0, (cz + area[1] as usize) as f32 - 2.0, (cx + area[2] as usize) as f32 + 2.0, (cz + area[3] as usize) as f32 + 2.0);
                let cols = Self::cols(g, lv);
                let lim = |v: f32, n: usize| ((v / s as f32).floor().max(0.0) as usize).min(n - 1);
                for tz in lim(z0, g.map.h.div_ceil(s))..=lim(z1, g.map.h.div_ceil(s)) { for tx in lim(x0, cols)..=lim(x1, cols) {
                    let k = self.index[lv][tz * cols + tx];
                    if k == NONE { continue; }
                    let (ox, oz) = ((tx * s) as f32, (tz * s) as f32);
                    let q = |v: f32| (v * t).clamp(0.0, LAND as f32) as usize;
                    let r = [q(x0 - ox), q(z0 - oz), (q(x1 - ox) + 1).min(LAND), (q(z1 - oz) + 1).min(LAND)];
                    let s = &mut self.slots[k as usize];
                    s.due = if s.dirty.is_some() { s.due.min(due) } else { due };
                    s.dirty = Some(s.dirty.map_or(r, |d| [d[0].min(r[0]), d[1].min(r[1]), d[2].max(r[2]), d[3].max(r[3])]));
                } }
            }
        }
        if jumps > 1 && self.now.is_some() { self.heaved = true; }
    }
    #[inline(always)]
    fn face(g: &Ground, i: usize, j: usize) -> f32 { let o = j.min(g.fh - 1) * g.fw + i.min(g.fw - 1); g.fine[o] + g.wet[o][1].max(0.0) }
    /// Returns true if the shape has changed.
    fn measure(&mut self, g: &Ground, k: usize, cx: usize, cz: usize) -> bool {
        let mut f = [[0.0f32; SIDE + 1]; SIDE + 1];
        let (mut lo, mut hi) = (1e9f32, -1e9f32);
        for (j, row) in f.iter_mut().enumerate() { for (i, v) in row.iter_mut().enumerate() { *v = Self::face(g, cx * FINE + i, cz * FINE + j); lo = lo.min(*v); hi = hi.max(*v); } }
        self.bounds[k] = [lo, hi];
        let print = f.iter().flatten().fold(1u64, |h, v| (h.rotate_left(7) ^ v.to_bits() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let moved = std::mem::replace(&mut self.prints[k], print) != print;
        for (e, out) in self.rough[k].iter_mut().enumerate() {
            let q = 1usize << e;
            let mut worst = 0.0f32;
            for j in 0..SIDE { for i in 0..SIDE {
                let (a, b) = (i & !(q - 1), j & !(q - 1));
                let (u, v) = ((i - a) as f32 / q as f32, (j - b) as f32 / q as f32);
                let h = lerp(lerp(f[b][a], f[b][a + q], u), lerp(f[b + q][a], f[b + q][a + q], u), v);
                worst = worst.max((h - f[j][i]).abs());
            } }
            *out = worst;
        }
        moved
    }

    // ---- shape of the net --------------------------------------------------------------------------------------
    //
    // The drawn surface depends only on the place and on the nets of the chunks around it, never on how the squares are
    // cut. That is why no gaps open between pictures of different sharpness and nothing jumps when the eye comes closer.

    fn shape(&mut self, g: &Ground, v: &View) {
        let c = g.cols();
        let far = self.seen.1 / 0.35;
        // A square has its price too, however few of its points are drawn anew.
        let least = 21.0 * v.fine.sqrt();
        for (i, f) in self.form.iter_mut().enumerate() {
            let b = self.bounds[i];
            let mid = vec3(((i % c) * CHUNK) as f32 + 8.0, (b[0] + b[1]) * 0.5, ((i / c) * CHUNK) as f32 + 8.0);
            let px = v.scale * v.fine / ((mid - v.eye).dot(v.fwd) - 8.0).max(far * 0.5).max(v.near);
            // Larger squares may depart further from the truth, and very small ones are not worth their cost.
            let off = |e: usize| { let s = (1 << e) as f32 / FINE as f32 * px; let k = least / s; self.rough[i][e] * px / (s * 0.10).clamp(1.2, 2.6).max(2.6 * k * k * k * k) };
            let mut e = 0;
            while e < TOPE && off(e + 1) <= 1.0 { e += 1; }
            *f = (e as u8, if e == TOPE { 1.0 } else { ((off(e + 1) - 1.0) / 0.6).clamp(0.0, 1.0) });
        }
    }
    /// Height of the drawn surface over a corner of the fine net.
    fn lay(&self, g: &Ground, x: usize, z: usize) -> f32 {
        let (cols, rows) = (g.cols(), g.rows());
        let (cx, cz) = (x / SIDE, z / SIDE);
        let mut e = usize::MAX;
        let mut f = 1.0f32;
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            if (dx == 1 && x % SIDE != 0) || (dz == 1 && z % SIDE != 0) || cx < dx || cz < dz || cx - dx >= cols || cz - dz >= rows { continue; }
            let (a, b) = self.form[(cz - dz) * cols + cx - dx];
            // Where nets meet, the coarser one rules.
            if e == usize::MAX || a as usize > e { e = a as usize; f = b; } else if a as usize == e { f = f.min(b); }
        }
        let q = 1usize << e;
        let (x0, z0) = (x & !(q - 1), z & !(q - 1));
        let (u, v) = ((x - x0) as f32 / q as f32, (z - z0) as f32 / q as f32);
        let k = |x: usize, z: usize| Self::knot(g, x, z, e, f);
        match (u > 0.0, v > 0.0) { (false, false) => k(x, z), (true, false) => lerp(k(x0, z), k(x0 + q, z), u), (false, true) => lerp(k(x, z0), k(x, z0 + q), v), _ => lerp(lerp(k(x0, z0), k(x0 + q, z0), u), lerp(k(x0, z0 + q), k(x0 + q, z0 + q), u), v) }
    }
    /// Corner of a net between the place it had in the coarser net and the true one.
    #[inline(always)]
    fn knot(g: &Ground, x: usize, z: usize, e: usize, f: f32) -> f32 {
        let t = Self::face(g, x, z);
        if f >= 1.0 || e >= TOPE { return t; }
        let q = 2usize << e;
        let (x0, z0) = (x & !(q - 1), z & !(q - 1));
        let h = match (x0 != x, z0 != z) {
            (false, false) => return t,
            (true, false) => (Self::face(g, x0, z) + Self::face(g, x0 + q, z)) * 0.5,
            (false, true) => (Self::face(g, x, z0) + Self::face(g, x, z0 + q)) * 0.5,
            _ => (Self::face(g, x0, z0) + Self::face(g, x0 + q, z0) + Self::face(g, x0, z0 + q) + Self::face(g, x0 + q, z0 + q)) * 0.25,
        };
        lerp(h, t, f)
    }
    /// How far the drawn surface lies above the true one, so that things can stand on it.
    #[inline]
    pub fn sag(&self, g: &Ground, x: f32, z: f32) -> f32 {
        let (x, z) = (x * FINE as f32, z * FINE as f32);
        if x < 0.0 || z < 0.0 || x >= (g.fw - 1) as f32 || z >= (g.fh - 1) as f32 { return 0.0; }
        let (ix, iz) = (x as usize, z as usize);
        let c = iz / SIDE * g.cols() + ix / SIDE;
        let ((e, f), d) = (self.form[c], &self.dips[c]);
        if e == 0 && f >= 1.0 || d.of != e { return 0.0; }
        let o = iz % SIDE * (SIDE + 1) + ix % SIDE;
        let at = |o: usize| { let b = d.by[o]; b[0] as f32 + (b[1] - b[0]) as f32 * f };
        lerp(lerp(at(o), at(o + 1), x - ix as f32), lerp(at(o + SIDE + 1), at(o + SIDE + 2), x - ix as f32), z - iz as f32) * (1.0 / Dip::UNIT)
    }
    /// Works out anew what `sag` has to know of the chunks in view.
    fn sink(&mut self, g: &Ground, v: &View, pool: &Pool) {
        let cols = g.cols();
        let form = &self.form;
        let todo: Vec<usize> = (0..form.len()).filter(|&i| {
            let ((e, f), b) = (form[i], self.bounds[i]);
            !(e == 0 && f >= 1.0) && self.dips[i].of != e && v.sees(vec3((i % cols * CHUNK) as f32 + 8.0, (b[0] + b[1]) * 0.5, (i / cols * CHUNK) as f32 + 8.0), 24.0)
        }).collect();
        let dips = Split::new(&mut self.dips);
        pool.run(todo.len(), |_, j| { let i = todo[j]; unsafe { dips.at(i) }.fill(g, i % cols * SIDE, i / cols * SIDE, form[i].0); });
    }

    // ---- choosing pictures -------------------------------------------------------------------------------------

    fn range(&self, g: &Ground, lv: usize, tx: usize, tz: usize) -> [f32; 2] {
        let s = span(lv);
        let c = g.cols();
        let (x0, z0) = (tx * s / CHUNK, tz * s / CHUNK);
        let (x1, z1) = (((tx + 1) * s).div_ceil(CHUNK).min(c), ((tz + 1) * s).div_ceil(CHUNK).min(g.rows()));
        let mut o = [1e9f32, -1e9];
        for z in z0..z1 { for x in x0..x1 { let b = self.bounds[z * c + x]; o[0] = o[0].min(b[0]); o[1] = o[1].max(b[1]); } }
        o
    }
    fn ready(&self, g: &Ground, lv: usize, tx: usize, tz: usize) -> Option<u16> {
        let k = self.index[lv][tz * Self::cols(g, lv) + tx];
        let id = self.now.as_ref()?.light.id;
        if k == NONE { return None; }
        let lit = self.slots[k as usize].lit_id;
        // Light that is a few seconds old does less harm than a blurred picture; it is renewed as soon as the eye comes back.
        (lit != 0 && (lit == id || (lit >= self.since && id - lit <= OLD))).then_some(k)
    }
    /// Whether a picture needs the light with this number: those in view always, the coarsest ones now and then or when
    /// `all` have to follow.
    fn wants(s: &Pic, id: u32, frame: u64, all: bool) -> bool { s.full && s.next_id != id && (s.used + 2 > frame || (s.lv < 2 && (all || id - s.lit_id > OLD / 2 + (s.tx + s.tz) as u32 % (OLD / 2)))) }
    fn seen(v: &View, a: Vec3, b: Vec3) -> bool { v.planes.iter().all(|p| p.x * if p.x > 0.0 { b.x } else { a.x } + p.y * if p.y > 0.0 { b.y } else { a.y } + p.z * if p.z > 0.0 { b.z } else { a.z } + p.w > 0.0) }
    fn visit(&mut self, g: &Ground, v: &View, lv: usize, tx: usize, tz: usize, over: Option<(u16, usize)>) {
        let s = span(lv) as f32;
        let (x, z) = (tx as f32 * s, tz as f32 * s);
        if x >= g.map.w as f32 || z >= g.map.h as f32 { return; }
        let [lo, hi] = self.range(g, lv, tx, tz);
        let (a, b) = (vec3(x, lo, z), vec3(x + s, hi, z + s));
        if !Self::seen(v, a, b) { return; }
        let mid = (a + b) * 0.5;
        let px = Self::near(v, a, b);
        let have = self.ready(g, lv, tx, tz).map(|k| (k, lv)).or(over);
        if texels(lv) < px * v.land * 0.62 * self.ease && lv < LEVELS - 1 {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] { self.visit(g, v, lv + 1, tx * 2 + dx, tz * 2 + dz, have); }
            return;
        }
        self.needed += 1;
        let id = self.now.as_ref().map_or(0, |m| m.light.id);
        let new = have.is_none_or(|h| h.1 != lv);
        // Light of another hour beside that of this one makes an ugly seam, and it is soon laid: that comes before everything.
        let stale = !new && self.slots[self.index[lv][tz * Self::cols(g, lv) + tx] as usize].lit_id != id;
        if new || stale || { let s = &self.slots[self.index[lv][tz * Self::cols(g, lv) + tx] as usize]; s.dirty.is_some() && s.due <= self.clock } {
            let c = vec2(mid.x, mid.z).distance(self.seen.0) / (self.seen.1 + 1.0);
            self.wanted.push((if stale { URGENT + c.min(4.0) } else if new { c } else { c + 0.6 }, lv, tx, tz, new));
            // Where there is nothing but the coarsest, one of middling sharpness comes first: it covers sixteen of these.
            if new && have.map_or(0, |h| h.1) + 2 < lv { self.wanted.push((c - 2.0, lv - 2, tx / 4, tz / 4, false)); }
        }
        let Some((slot, shown)) = have else { return };
        self.slots[slot as usize].used = self.frame;
        // Every chunk has a net of its own; pictures smaller than a chunk take their share of it.
        let c = g.cols();
        let part = span(lv).min(CHUNK);
        let (x0, z0) = (tx * span(lv), tz * span(lv));
        for z in (z0..(z0 + span(lv)).min(g.map.h)).step_by(part) { for x in (x0..(x0 + span(lv)).min(g.map.w)).step_by(part) {
            let k = z / CHUNK * c + x / CHUNK;
            if part < span(lv) { let b = self.bounds[k]; if !Self::seen(v, vec3(x as f32, b[0], z as f32), vec3((x + part) as f32, b[1], (z + part) as f32)) { continue; } }
            let n = (part * FINE >> self.form[k].0).max(if part as f32 * px > 110.0 { 2 } else { 1 }).min(part * FINE);
            self.items.push(Item { slot, x, z, size: part, n, first: 0, bbox: [0; 4], px: px * v.fine });
        } }
        let bw = g.map.w / 4;
        for z in z0 / 4..((z0 + span(lv)).div_ceil(4)).min(g.map.h / 4) { for x in x0 / 4..((x0 + span(lv)).div_ceil(4)).min(bw) { self.cover[z * bw + x] = shown as u8; } }
    }

    /// Asks for the pictures that the next view will need, and keeps those that are there already.
    fn foresee(&mut self, g: &Ground, a: &Ahead, lv: usize, tx: usize, tz: usize, room: &mut usize) {
        let v = &a.view;
        let s = span(lv) as f32;
        let (x, z) = (tx as f32 * s, tz as f32 * s);
        if x >= g.map.w as f32 || z >= g.map.h as f32 { return; }
        let [lo, hi] = self.range(g, lv, tx, tz);
        let (p, q) = (vec3(x, lo, z), vec3(x + s, hi, z + s));
        if !Self::seen(v, p, q) { return; }
        let px = Self::near(v, p, q);
        if texels(lv) < px * v.land * 0.62 * self.ease && lv < LEVELS - 1 {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] { self.foresee(g, a, lv + 1, tx * 2 + dx, tz * 2 + dz, room); }
            return;
        }
        if *room == 0 { return; }
        *room -= 1;
        let k = self.index[lv][tz * Self::cols(g, lv) + tx];
        let id = self.now.as_ref().map_or(0, |m| m.light.id);
        if k != NONE {
            let frame = self.frame;
            let s = &mut self.slots[k as usize];
            if s.used == frame { return; }
            s.used = frame;
            if s.full && s.lit_id == id && s.dirty.is_none() { return; }
        }
        self.stats.coming += 1;
        self.wanted.push((0.5 + vec2(x + s * 0.5, z + s * 0.5).distance(a.at) / (a.dist * 0.35 + 1.0), lv, tx, tz, false));
    }
    /// Points for one cell in the middle of a box and its closest corner.
    fn near(v: &View, a: Vec3, b: Vec3) -> f32 {
        let mid = (a + b) * 0.5;
        let deep = |p: Vec3| (p - v.eye).dot(v.fwd);
        let close = [vec3(a.x, mid.y, a.z), vec3(b.x, mid.y, a.z), vec3(a.x, mid.y, b.z), vec3(b.x, mid.y, b.z)].into_iter().map(deep).fold(1e9f32, f32::min).max(v.near);
        v.scale / ((close + deep(mid)) * 0.5).max(v.near)
    }

    /// Everything about the ground that has to be known before things are placed on it.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, g: &Ground, scene: &Scene, env: &Env, view: &View, ahead: Option<&Ahead>, art: &Art, pool: &Pool, focus: Vec2, dist: f32, fog: (f32, f32)) {
        let mut last = Instant::now();
        let mut lap = || { let n = Instant::now(); let d = (n - last).as_secs_f32() * 1000.0; last = n; d };
        self.frame += 1;
        self.clock = self.born.elapsed().as_secs_f32();
        self.seen = (focus, dist * 0.35);
        self.shape(g, view);
        self.sink(g, view, pool);
        self.items.clear();
        self.wanted.clear();
        let (cols, rows) = (Self::cols(g, 0), g.map.h.div_ceil(span(0)));
        self.needed = 0;
        for tz in 0..rows { for tx in 0..cols { self.visit(g, view, 0, tx, tz, None); } }
        // The coarsest pictures of the whole land always stay. If the view needs more than there is room for beside them, all
        // get a little less sharp; otherwise pictures would drive each other out for ever.
        let room = SLOTS - (0..2).map(|lv| Self::cols(g, lv) * g.map.h.div_ceil(span(lv))).sum::<usize>().min(SLOTS / 2);
        if self.needed > room * 90 / 100 { self.ease = (self.ease * 0.92).max(0.25); } else if self.needed < room * 62 / 100 { self.ease = (self.ease * 1.02).min(1.0); }
        self.stats = LandStats { items: self.items.len(), missing: self.wanted.iter().filter(|w| w.4).count(), stale: self.wanted.iter().filter(|w| w.0 < URGENT + 5.0).count(), quads: self.items.iter().map(|i| i.n * i.n).sum(), ..Default::default() };
        if let Some(a) = ahead { let mut room = (room * 95 / 100).saturating_sub(self.needed); for tz in 0..rows { for tx in 0..cols { self.foresee(g, a, 0, tx, tz, &mut room); } } }
        self.stats.ms[1] = lap();
        self.weave(g, scene, env, view, art, pool, fog);
        self.stats.ms[2] = lap();
        self.water(env, art, pool);
        self.stats.ms[3] = lap();
    }

    // ---- work in the background --------------------------------------------------------------------------------

    /// Whether the light is worth laying anew. Colours follow the hour on their own; this is about where shadows fall.
    fn due(&self, env: &Env, focus: Vec2, dist: f32, over: f32) -> bool {
        let Some(now) = &self.now else { return true };
        let (l, since) = (&now.light, self.turned.elapsed().as_secs_f32());
        if self.asked || (l.over - over).abs() > 0.01 { return true; }
        if self.shifted && since > 0.25 { return true; }
        let (at, was) = self.eye;
        if at.distance(focus) > was * 0.22 + 2.0 || !(0.75..1.33).contains(&(dist / was.max(0.1))) { return since > 0.2; }
        let e = &l.env;
        let pale = ((e.sun_col - env.sun_col).length() + (e.sky - env.sky).length()) / (e.sun_col.length() + e.sky.length() + 0.1);
        if e.sun.dot(env.sun) < 0.99994 || pale > 0.02 { return since > 0.35; }
        // New houses and trees, lamps that are lit or put out.
        e.time != env.time && since > 3.0
    }

    #[allow(clippy::too_many_arguments)]
    fn moment(&mut self, old: Option<Moment>, g: &Ground, scene: &Scene, env: &Env, view: &View, focus: Vec2, dist: f32, over: f32) -> Moment {
        self.next_id += 1;
        self.eye = (focus, dist);
        self.asked = false;
        self.shifted = false;
        self.moved.clear();
        // Large tables of the moment gone by are used again.
        let (wide, near, mut hills) = old.map(|m| (m.light.wide, m.light.near, m.light.hills)).unwrap_or_default();
        // Coarse enough to be made at once.
        hills.begin(Vec2::ZERO, vec2(g.map.w as f32, g.map.h as f32), 0.5, env.sun);
        hills.land(g, 0, hills.h);
        while !hills.sweep(64, None) {}
        let recast = std::mem::take(&mut self.recast) || self.now.as_ref().is_none_or(|n| (n.light.over - over).abs() > 0.01);
        let mut light = Light { id: self.next_id, env: *env, pal: palette(env.season, env.warm), lamps: scene.lamps.steady().to_vec(), dark: env.night > 0.02 || scene.lamps.steady().iter().any(|l| l[0] > 0.02), wide, near, hills, map: self.over.clone(), over };
        light.wide.begin(Vec2::ZERO, vec2(g.map.w as f32, g.map.h as f32), 2.0, env.sun);
        // The sharp table covers what the eye sees, with room for a moving camera and for shadows from outside.
        let half = (dist * 0.62).clamp(14.0, 128.0);
        let res = (512.0 / half).clamp(4.0, 24.0);
        let c = focus + vec2(view.fwd.x, view.fwd.z) * dist * 0.12;
        let a = (c - half).max(Vec2::ZERO).floor();
        let b = (c + half).min(vec2(g.map.w as f32, g.map.h as f32)).ceil();
        if half < 127.0 && b.x > a.x + 4.0 && b.y > a.y + 4.0 { light.near.begin(a, b - a, res, env.sun); } else { light.near.w = 0; }
        Moment { light, ready: false, recast }
    }
    /// Decides what the workers should do besides drawing. `spare` is processor time in milliseconds, `longest` the most
    /// that a single piece may take.
    #[allow(clippy::too_many_arguments)]
    pub fn plan<'a>(&mut self, g: &'a Ground, scene: &Scene, casters: &'a (dyn Fn(&mut Shade) + Sync), env: &Env, view: &View, art: &'a Art, focus: Vec2, dist: f32, over: f32, spare: f32, longest: f32) -> (Shop<'a>, Vec<Desk>) {
        let t0 = Instant::now();
        (self.stats.painted, self.stats.lit, self.stats.turned) = (0, 0, false);
        let mut desks = vec![];
        let desk = |slot: usize, job: Job| Desk { slot, lv: 0, tx: 0, tz: 0, job, paint: Paint::default(), lit: vec![], next: vec![], rect: [0, 0, LAND, LAND], both: false, ms: 0.0 };
        if self.next.as_ref().is_some_and(|n| (n.light.over - over).abs() > 0.01) { self.drop_next(); }
        if self.now.as_ref().is_some_and(|n| (n.light.over - over).abs() > 0.01) { self.hasty = true; }
        if self.next.is_none() && self.due(env, focus, dist, over) { let old = self.past.take(); let m = self.moment(old, g, scene, env, view, focus, dist, over); self.next = Some(m); }
        if self.next.as_ref().is_some_and(|n| n.ready) && !self.moved.is_empty() {
            let n = self.next.as_mut().unwrap();
            self.moved.sort_unstable();
            self.moved.dedup();
            for i in std::mem::take(&mut self.moved) { let (x, z) = (i as usize % g.cols() * CHUNK, i as usize / g.cols() * CHUNK); n.light.mend(g, x, z); }
        }
        // When every picture in view has the new light, all change at once.
        let frame = self.frame;
        if let Some((id, all, was)) = self.next.as_ref().filter(|n| n.ready).map(|n| (n.light.id, n.recast, glow(&n.light.env))) {
            if !self.slots.iter().any(|s| Self::wants(s, id, frame, all)) {
                if all { self.since = id; }
                for s in &mut self.slots { if s.next_id == id { std::mem::swap(&mut s.lit, &mut s.next); s.lit_id = id; s.was = was; s.next_id = 0; } }
                self.past = std::mem::replace(&mut self.now, self.next.take());
                self.turned = Instant::now();
                self.stats.turned = true;
                if self.now.as_ref().is_some_and(|n| n.light.over == over) && !self.asked { self.hasty = false; }
            }
        }
        let (ready, id, all) = self.next.as_ref().map_or((false, 0, false), |n| (n.ready, n.light.id, n.recast));
        if let Some(next) = self.next.as_ref().filter(|n| !n.ready && spare > 0.0) { if !next.light.wide.done() { desks.push(desk(0, Job::Wide)); } else if next.light.near.w > 1 && !next.light.near.done() { desks.push(desk(0, Job::Near)); } }
        let mut time = spare - if desks.is_empty() { 0.0 } else { 3.0 };
        // Most urgent pictures first; what is already on the screen can wait a little.
        let mut want = self.wanted.clone();
        for lv in 0..2 { for tz in 0..g.map.h.div_ceil(span(lv)) { for tx in 0..Self::cols(g, lv) { if self.ready(g, lv, tx, tz).is_none() { want.push((-1.0, lv, tx, tz, true)); } } } }
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut must = 12;
        // Changes of the land may not hold up the light: seasons and hours would stand still where much is going on.
        let keep = if ready && self.slots.iter().any(|s| Self::wants(s, id, frame, all)) { time * 0.5 } else { 0.0 };
        let heaved = self.now.is_some() && std::mem::take(&mut self.heaved);
        if self.now.is_some() { for (urgency, lv, tx, tz, blur) in want {
            if !heaved {
                if time <= 0.0 && (urgency > URGENT + 5.0 || must == 0) { break; }
                if time <= keep && !blur && urgency > URGENT + 5.0 { continue; }
            }
            must = (must - 1).max(0);
            let i = tz * Self::cols(g, lv) + tx;
            let mut k = self.index[lv][i];
            if k == NONE { let Some(free) = self.take(g, lv, tx, tz) else { break }; k = free; self.index[lv][i] = k; }
            let s = &mut self.slots[k as usize];
            s.used = frame;
            if s.busy { continue; }
            let whole = !s.full || self.now.as_ref().is_some_and(|m| m.light.id != s.lit_id);
            if !whole && s.dirty.is_none() { continue; }
            let cost = match s.dirty { Some(d) if !whole => self.cost[0] * (0.1 + 0.9 * ((d[2] - d[0]) * (d[3] - d[1])) as f32 / (LAND * LAND) as f32), _ => self.cost[0] };
            if cost > longest && !heaved { continue; }
            let mut d = desk(k as usize, Job::Paint);
            (d.lv, d.tx, d.tz) = (lv, tx, tz);
            if !s.full { s.dirty = None; } else if let Some(r) = s.dirty.take() { d.rect = r; } else { d.rect = [0; 4]; }
            if whole { d.both = false; } else { d.lit.clone_from(&s.lit); d.both = true; }
            // Light for the next moment is only kept in step when it has already been laid.
            if s.next_id == id && ready { d.next.clone_from(&s.next); } else { s.next_id = 0; }
            d.paint = std::mem::take(&mut s.paint);
            s.busy = true;
            time -= cost;
            self.stats.painted += 1;
            desks.push(d);
        } }
        if ready && self.cost[1] <= longest {
            for k in 0..self.slots.len() {
                if time <= 0.0 { break; }
                let s = &mut self.slots[k];
                if s.busy || !Self::wants(s, id, frame, all) { continue; }
                let mut d = desk(k, Job::Relight);
                (d.lv, d.tx, d.tz) = (s.lv, s.tx, s.tz);
                d.paint = std::mem::take(&mut s.paint);
                d.next = std::mem::take(&mut s.next);
                s.busy = true;
                time -= self.cost[1];
                self.stats.lit += 1;
                desks.push(d);
            }
        }
        self.stats.ms[0] = t0.elapsed().as_secs_f32() * 1000.0;
        (Shop { g, art, pal: palette(0.35, 0.0), casters, next: self.next.take() }, desks)
    }
    /// One piece of work, done by any thread.
    /// # Safety
    /// `next` must point to the moment in the shop. Pieces of one plan may run side by side, each at most once.
    pub unsafe fn work(&self, d: &mut Desk, shop: &Shop, next: &Split<Moment_>, most: f32) {
        let t = Instant::now();
        match d.job {
            // The sharp table needs the finished wide one, so they are never worked on at the same time.
            Job::Wide => unsafe { next.at(0).0.light.wide.advance(shop.g, shop.casters, None, most) },
            Job::Near => { let l = unsafe { &mut next.at(0).0.light }; l.near.advance(shop.g, shop.casters, Some(&l.wide), most) }
            Job::Paint => {
                let now = &self.now.as_ref().unwrap().light;
                let painter = Painter { g: shop.g, art: shop.art, pal: &shop.pal };
                if d.rect[2] > d.rect[0] { painter.paint(d.lv, d.tx, d.tz, d.rect, &mut d.paint); }
                let r = if d.both { d.rect } else { [0, 0, LAND, LAND] };
                light(shop.g, shop.art, &d.paint, now, d.lv, d.tx, d.tz, r, &mut d.lit);
                if !d.next.is_empty() { let n = unsafe { &next.at(0).0 }; light(shop.g, shop.art, &d.paint, &n.light, d.lv, d.tx, d.tz, d.rect, &mut d.next); }
            }
            Job::Relight => { let n = unsafe { &next.at(0).0 }; light(shop.g, shop.art, &d.paint, &n.light, d.lv, d.tx, d.tz, [0, 0, LAND, LAND], &mut d.next); }
        }
        d.ms = t.elapsed().as_secs_f32() * 1000.0;
    }
    /// Takes finished work back.
    pub fn collect(&mut self, next: Option<Moment_>, desks: Vec<Desk>) {
        self.next = next.map(|n| n.0);
        let id = self.next.as_ref().map_or(0, |n| n.light.id);
        for d in desks {
            match d.job {
                Job::Wide | Job::Near => {}
                Job::Paint => {
                    let s = &mut self.slots[d.slot];
                    s.paint = d.paint; s.lit = d.lit; s.busy = false; s.full = true;
                    s.lit_id = self.now.as_ref().map_or(0, |n| n.light.id);
                    if let Some(n) = &self.now { s.was = glow(&n.light.env); }
                    if !d.next.is_empty() { s.next = d.next; s.next_id = id; }
                    if d.rect[2] - d.rect[0] == LAND { self.cost[0] += (d.ms - self.cost[0]) * 0.1; }
                }
                Job::Relight => { let s = &mut self.slots[d.slot]; s.paint = d.paint; s.next = d.next; s.next_id = id; s.busy = false; self.cost[1] += (d.ms - self.cost[1]) * 0.1; }
            }
        }
        if let Some(n) = &mut self.next { if !n.ready && n.light.wide.done() && (n.light.near.w < 2 || n.light.near.done()) { n.ready = true; if self.now.is_none() { self.now = self.next.take(); } } }
    }
    /// Finds room for a picture, throwing away the one not used for the longest time. Nothing if all are needed right now.
    fn take(&mut self, g: &Ground, lv: usize, tx: usize, tz: usize) -> Option<u16> {
        let k = if self.slots.len() < SLOTS { self.slots.push(Pic::default()); self.slots.len() - 1 } else { (0..self.slots.len()).filter(|&i| !self.slots[i].busy && self.slots[i].used < self.frame && (self.slots[i].lv > 1 || !self.slots[i].full)).min_by_key(|&i| self.slots[i].used)? };
        let s = &mut self.slots[k];
        if s.full || s.used > 0 { let old = s.tz * Self::cols(g, s.lv) + s.tx; if let Some(e) = self.index[s.lv].get_mut(old) { if *e == k as u16 { *e = NONE; } } }
        (s.lv, s.tx, s.tz, s.full, s.lit_id, s.next_id, s.dirty) = (lv, tx, tz, false, 0, 0, None);
        Some(k as u16)
    }

    /// How much of the sun reaches a point.
    pub fn sun(&self, p: Vec3) -> f32 { self.now.as_ref().map_or(1.0, |m| m.light.near.sun(p).or_else(|| m.light.wide.sun(p)).unwrap_or(1.0)) }
    /// Colours for which the pictures in use were lit.
    pub fn lit_for(&self) -> Option<&Env> { self.now.as_ref().map(|m| &m.light.env) }

    // ---- the net -----------------------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn weave(&mut self, g: &Ground, scene: &Scene, env: &Env, view: &View, art: &Art, pool: &Pool, fog: (f32, f32)) {
        let mut total = 0;
        for it in &mut self.items { it.first = total; total += (it.n + 1) * (it.n + 1); }
        let mut nodes_ = std::mem::take(&mut self.nodes);
        let mut items_ = std::mem::take(&mut self.items);
        nodes_.resize(total, Knot::default());
        let Some(now) = self.now.as_ref().map(|n| &n.light) else { return };
        let (s1, k1) = glow(env);
        let lamps_now = env.night > 0.02 || now.dark || scene.lamps.light.iter().step_by(7).any(|l| l[0] > 0.02);
        let reach = vec2(env.sun.x, env.sun.z) / env.sun.y.max(0.25) * 16.0;
        let cloudy = scene.cloud.len() == 128 * 128 && scene.cloud.iter().any(|c| *c > 3);
        let cloud = |p: Vec2| -> f32 {
            if !cloudy { return 1.0; }
            let q = (p + reach) / vec2(g.map.w as f32, g.map.h as f32) * 128.0 - 0.5;
            let (x, y) = (q.x.clamp(0.0, 126.99), q.y.clamp(0.0, 126.99));
            let o = y as usize * 128 + x as usize;
            let c = &scene.cloud;
            1.0 - 0.62 / 255.0 * lerp(lerp(c[o] as f32, c[o + 1] as f32, x.fract()), lerp(c[o + 128] as f32, c[o + 129] as f32, x.fract()), y.fract())
        };
        // How three colours of light look on the screen.
        let curve = |v: Vec3| -> [f32; 3] {
            let t = (F4::new(v.x, v.y, v.z, 0.0).max(F4::all(0.0)) * F4::all(0.18)).sqrt() * F4::all(TONE as f32 / TONE_TOP);
            let t = t.arr();
            std::array::from_fn(|k| { let i = (t[k] as usize).min(TONE - 1); lerp(art.curve[i], art.curve[i + 1], (t[k] - i as f32).min(1.0)) })
        };
        let light = &scene.lamps.light;
        let whole = light.len() == g.map.w * g.map.h;
        let nodes = Split::new(&mut nodes_);
        let items = Split::new(&mut items_);
        let land = &*self;
        const PART: usize = 8;
        let count = items_.len();
        pool.run(count.div_ceil(PART), |_, p| for i in p * PART..((p + 1) * PART).min(count) {
            let it = unsafe { items.at(i) };
            let n = it.n;
            let step = it.size * FINE / n;
            let shown = &land.slots[it.slot as usize];
            // A picture lit a while ago gets the brightness of now; only its shadows are old.
            let (s0, k0) = shown.was;
            let tpc = texels(shown.lv) * 65536.0;
            let (px, pz) = ((shown.tx * span(shown.lv)) as f32, (shown.tz * span(shown.lv)) as f32);
            let out = unsafe { nodes.range(it.first, (n + 1) * (n + 1)) };
            let mut bb = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
            let part = |v: Vec3| curve(v).map(|v| 1.0 / v.max(0.004));
            // Without lamps and clouds the light of the picture is the same everywhere.
            let open = part(s0 + k0);
            for j in 0..=n { for i in 0..=n {
                let (fx, fz) = (it.x * FINE + i * step, it.z * FINE + j * step);
                let (x, z) = (fx as f32 / FINE as f32, fz as f32 / FINE as f32);
                let p = vec3(x, land.lay(g, fx, fz), z);
                let c = view.vp * p.extend(1.0);
                let o = &mut out[j * (n + 1) + i];
                if c.w < view.near { *o = Knot { y: f32::NAN, ..Knot::default() }; bb = [i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2]; continue; }
                let w = 1.0 / c.w;
                let (sx, sy) = ((c.x * w * 0.5 + 0.5) * view.size.x, (0.5 - c.y * w * 0.5) * view.size.y);
                bb = [bb[0].min(sx as i32 - 1), bb[1].min(sy as i32 - 1), bb[2].max(sx as i32 + 1), bb[3].max(sy as i32 + 1)];
                let over = cloud(vec2(x, z));
                // A cloud takes the sun away only where it shines: what lies in the shade of a hill gets no darker.
                let sunny = if over < 0.99 { now.hills.sun(p + Vec3::Y * 0.3).unwrap_or(1.0) } else { 1.0 };
                let mut b = s1 * (over * sunny) + k1;
                let mut was = if sunny < 1.0 { part(s0 * sunny + k0) } else { open };
                if lamps_now {
                    was = part(s0 * sunny + k0 + Vec3::from_array(lamp_at(&now.lamps, g.map.w, g.map.h, x, z)));
                    if whole { b += Vec3::from_array(lamp_at(light, g.map.w, g.map.h, x, z)); }
                }
                let m = ((1.0 - fade(c.w * fog.0 * 0.0011)) + fog.1 * fade(p.y.max(0.0) * 0.55)).clamp(0.0, 0.85);
                let dim = corner(sx / view.size.x, sy / view.size.y) * GAIN;
                let b = curve(b);
                let gain = |i: usize| (b[i] * was[i]).min(7.0) * (1.0 - m) * dim;
                *o = Knot { a: [sx, w, (x - px) * tpc, (z - pz) * tpc], b: [gain(2), gain(1), gain(0), m * dim], y: sy };
            } }
            it.bbox = bb;
        });
        self.nodes = nodes_;
        self.items = items_;
        // Ripples come out slowly between 2.6 and 7 pixels per cell.
        self.haze = [view.scale * view.fine / 4.4, 2.6 / 4.4];
        self.mist = Vec3::from_array(art.show(env.fog).map(|v| v as f32));
    }
    fn water(&mut self, env: &Env, art: &Art, pool: &Pool) {
        let Some(was) = self.now.as_ref().map(|n| n.light.env) else { return };
        // Water moves in the same direction as the wind, slowly.
        let t = env.time;
        let (du, dv) = ((t * 1.1 + (t * 0.31).sin() * 1.5) * 256.0, (t * 0.8 + (t * 0.23).cos() * 1.5) * 256.0);
        // Two trains of ripples cross each other; the second is twice as long. Added up once, looked up for every pixel.
        const H: usize = RIPPLE / 2;
        let (a0, b0, a1, b1) = (du as i32, dv as i32, -dv as i32, du as i32);
        let spark = (env.sun_col.x * 5.0).min(14.0) as i32;
        let table = Split::new(&mut self.sea.ripple);
        pool.run(RIPPLE / 32, |_, k| for y in k * 32..(k + 1) * 32 {
            let row = unsafe { table.range(y * RIPPLE, RIPPLE) };
            let line = |v: i32| { let j = (v >> 8) as usize & (H - 1); (&art.ripple[j * H..(j + 1) * H], &art.ripple[((j + 1) & (H - 1)) * H..((j + 1) & (H - 1)) * H + H], (v & 255)) };
            let ((p0, p1, pf), (q0, q1, qf)) = (line(y as i32 * 256 + b0), line(y as i32 * 128 + b1));
            for (x, o) in row.iter_mut().enumerate() {
                let get = |r0: &[i8], r1: &[i8], f: i32, u: i32| { let i = (u >> 8) as usize & (H - 1); let k = (i + 1) & (H - 1); let g = u & 255; let l = r0[i] as i32 * (256 - g) + r0[k] as i32 * g; let r = r1[i] as i32 * (256 - g) + r1[k] as i32 * g; (l * (256 - f) + r * f) >> 16 };
                let v = get(p0, p1, pf, x as i32 * 256 + a0) + get(q0, q1, qf, x as i32 * 128 + a1);
                *o = (v + ((v - 44).max(0) * spark >> 3)).clamp(-127, 127) as i8;
            }
        });
        let windy = 0.55 + env.wind.length() * 6.0;
        for c in 0..128 {
            let d = c as f32 / 50.0;
            let roll = stream(d * 1.05 + t * 0.085);
            let line = smooth(0.30, 0.02, roll) * smooth(0.02, 0.10, roll) * smooth(1.45, 0.25, d);
            let edge = smooth(0.13, 0.02, d) * 0.80;
            // At the very edge there is none: between land and water a texel is neither.
            let foam = line.max(edge) * 235.0 * smooth(0.0, 0.07, d);
            let gain = (0.35 + 0.65 * smooth(0.1, 1.6, d)) * windy.min(1.2) * 46.0 * smooth(-0.02, 0.10, d);
            self.sea.code[255 - c] = gain as u32 | (foam as u32) << 16;
        }
        let foam = art.show(palette(env.season, 0.0)[19].map(|v| v).into_iter().take(3).collect::<Vec<_>>().try_into().map(|c: [f32; 3]| Vec3::from_array(c) * (was.sun_col * was.sun.y.max(0.15) * 0.80 + was.sky)).unwrap());
        self.sea.white = [foam[2] as i16, foam[1] as i16, foam[0] as i16];
    }

    /// Paints the part of the land that falls into one tile of the screen.
    pub fn draw(&self, t: &mut Tile) {
        let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
        for it in &self.items {
            let b = it.bbox;
            if b[0] >= clip[2] || b[1] >= clip[3] || b[2] <= clip[0] || b[3] <= clip[1] { continue; }
            let s = &self.slots[it.slot as usize];
            let n = it.n;
            // Ripples shrink to nothing for an eye above the clouds.
            const RP: f32 = 14.0;
            let wave = (it.px > 2.4).then(|| Wave::new([(s.tx * span(s.lv)) as f32 * RP, (s.tz * span(s.lv)) as f32 * RP], RP / texels(s.lv)));
            let f = Turf { tex: &s.lit, mist: [self.mist.z as i16, self.mist.y as i16, self.mist.x as i16], wave, far: self.haze, sea: &self.sea };
            for j in 0..n { for i in 0..n {
                let o = it.first + j * (n + 1) + i;
                let k = [&self.nodes[o], &self.nodes[o + 1], &self.nodes[o + n + 2], &self.nodes[o + n + 1]];
                let (ax, bx) = (k[0].a[0].min(k[1].a[0]).min(k[2].a[0]).min(k[3].a[0]), k[0].a[0].max(k[1].a[0]).max(k[2].a[0]).max(k[3].a[0]));
                let (ay, by) = (k[0].y.min(k[1].y).min(k[2].y).min(k[3].y), k[0].y.max(k[1].y).max(k[2].y).max(k[3].y));
                if bx < clip[0] as f32 || by < clip[1] as f32 || ax > clip[2] as f32 || ay > clip[3] as f32 { continue; }
                if k.iter().any(|n| n.y.is_nan()) { continue; }
                ground(t, k, &f);
            } }
        }
    }
}
/// The moment under preparation, handed to the workers.
pub struct Moment_(Moment);
impl Shop<'_> { pub fn moment(&mut self) -> Vec<Moment_> { self.next.take().map(Moment_).into_iter().collect() } }
impl Default for Land { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::cam::Camera;
    /// Things stand exactly on the surface that is drawn, however coarse its net is.
    #[test]
    fn things_stand_on_the_drawn_land() {
        let mut g = Ground::new(96, 96);
        for j in 0..g.fh { for i in 0..g.fw { let (x, y) = (i as f32 * 0.21, j as f32 * 0.17); let o = j * g.fw + i; g.fine[o] = (x.sin() + (y * 1.3).cos()) * 2.0 + (x * 2.7 + y).sin() * 0.5; g.wet[o][1] = if (x + y).sin() > 0.6 { 0.4 } else { -0.3 }; } }
        let mut land = Land::new();
        land.soil(&mut g);
        let pool = Pool::new(2);
        let mut seen = [0; 2];
        for dist in [40.0, 90.0, 160.0, 260.0] {
            let mut cam = Camera::new(vec2(96.0, 96.0));
            (cam.at, cam.dist) = (vec2(48.0, 48.0), dist);
            cam.settle(&g, 10.0);
            let v = cam.view(vec2(1280.0, 720.0));
            land.shape(&g, &v);
            land.sink(&g, &v, &pool);
            for j in 0..190 { for i in 0..190 {
                let (x, z) = (i as f32 * 0.5 + 0.11, j as f32 * 0.5 + 0.37);
                if !v.sees(vec3(x, 1.0, z), 0.0) { continue; }
                // Right over a corner of the fine net the drawn height is known by another way. Between chunks the coarser net rules.
                let (a, b) = (i + 1, j + 1);
                if a % SIDE == 0 || b % SIDE == 0 { continue; }
                let c = b / SIDE * g.cols() + a / SIDE;
                let want = land.lay(&g, a, b) - Land::face(&g, a, b);
                let got = land.sag(&g, a as f32 / FINE as f32, b as f32 / FINE as f32);
                assert!((want - got).abs() < 0.002, "{want} and {got} at {a} {b} with the net {:?}", land.form[c]);
                seen[(want.abs() > 0.05) as usize] += 1;
            } }
        }
        assert!(seen[1] > 2000, "the land is too flat to tell: {seen:?}");
    }
}
