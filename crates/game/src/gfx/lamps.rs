//! Light of lamps, torches, fires and flashes on the ground, one texel for every cell of the land.
//!
//! Most of a large world lies outside the picture, and hardly anything there changes from one picture to the next. So the
//! land is gone through chunk by chunk: what is in view several times a second, the rest when its turn comes. Flashes are laid
//! on top of that for as long as they last.
use super::env::Env;
use super::streets::{self, Posts};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::map::{CHUNK, Map};
use mundarium_sim::model::Kind;
use mundarium_sim::rail::{along, track};
use mundarium_sim::util::{hash01, sat, smooth};
use mundarium_sim::view::*;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

/// How much of a chunk can be seen.
pub mod seen { /** Something of it. */ pub const SOME: u8 = 1; /** Even figures as small as people. */ pub const FOLK: u8 = 2; /** So near that lamps flicker. */ pub const NEAR: u8 = 4; }

/// What is known of the light on one chunk.
#[derive(Clone, Copy)]
struct Patch { /** When its lamps were looked at. */ at: f32, /** On its way to the goal. */ going: bool, /** Something shines in it. */ shines: bool, /** The picture in which its light changed. */ count: u32 }
/// A light: where, how far it reaches, and its colour.
type Lamp = (Vec2, f32, Vec3);

/// Light on the ground.
#[derive(Default)]
pub struct Lamps {
    /// Glow of lamps, fires, lava and flashes.
    pub light: Vec<[f32; 3]>,
    /// Where it is going without the flashes, chunk after chunk. Lights that jump would leave a pattern in a picture woven from
    /// several ones.
    goal: Vec<[f32; 3]>,
    patches: Vec<Patch>,
    /// Size of the land.
    size: (usize, usize),
    last: f32, count: u32,
    /// Short-lived lights. Filled by the effects.
    pub glows: Vec<Lamp>,
    /// Lights that are over in a moment, for a renderer that lays them over the finished picture.
    pub glints: Vec<(Vec3, f32, Vec3)>,
    /// Cells lit by flashes, one after the other, and what was there before.
    laid: Vec<[usize; 4]>, under: Vec<[f32; 3]>,
    /// Places and reach of the flashes in the last frame, of which there are `gone`, and in this one.
    struck: Vec<(Vec2, f32)>, gone: usize,
    /// Chunks whose turn it is: how late they are, and in a list of all chunks what there is to do.
    due: Vec<(f32, u32)>, turn: Vec<u8>,
    /// Lamps, and fires, that reach one of them.
    lamps: Vec<Lamp>, fires: Vec<Lamp>,
}

/// Pictures are counted for all worlds together, so that nobody mistakes one of a new world for an old one.
static COUNT: AtomicU32 = AtomicU32::new(0);
/// So many chunks are gone through for one picture at most.
const MOST: usize = 110;
/// It is the turn of a chunk, and there is some light in it.
const TURN: u8 = 1;
const WORK: u8 = 2;

/// Cells that a light reaches, clipped to the land: from, and up to but not including.
fn reach((w, h): (usize, usize), p: Vec2, r: f32) -> Option<[usize; 4]> {
    let q = [(p.x - r).max(0.0) as usize, (p.y - r).max(0.0) as usize, ((p.x + r).max(0.0) as usize + 1).min(w), ((p.y + r).max(0.0) as usize + 1).min(h)];
    (q[0] < q[2] && q[1] < q[3] && p.x + r > 0.0 && p.y + r > 0.0).then_some(q)
}
/// Chunks that some cells lie in.
fn chunks([x0, y0, x1, y1]: [usize; 4], cols: usize) -> impl Iterator<Item = usize> { (y0 / CHUNK..=(y1 - 1) / CHUNK).flat_map(move |y| (x0 / CHUNK..=(x1 - 1) / CHUNK).map(move |x| y * cols + x)) }
/// Adds a light to some cells: columns `x0..x1` of row `y`.
fn splat(to: &mut [[f32; 3]], (x0, y): (usize, usize), (p, r, k): Lamp) {
    let (dy, part) = (y as f32 + 0.5 - p.y, 1.0 / (r * r));
    for (i, l) in to.iter_mut().enumerate() {
        let dx = (x0 + i) as f32 + 0.5 - p.x;
        let d = (dx * dx + dy * dy) * part;
        if d < 1.0 { let f = (1.0 - d) * (1.0 - d); l[0] += k.x * f; l[1] += k.y * f; l[2] += k.z * f; }
    }
}

impl Lamps {
    /// Everything but flashes: what stays long enough to be painted into remembered pictures.
    pub fn steady(&self, out: &mut Vec<[f32; 3]>) {
        out.clone_from(&self.light);
        Self::lift(out, self.size.0, &self.laid, &self.under);
    }
    /// Takes away what was laid on top, the last first.
    fn lift(light: &mut [[f32; 3]], w: usize, laid: &[[usize; 4]], under: &[[f32; 3]]) {
        let mut o = under.len();
        for &[x0, y0, x1, y1] in laid.iter().rev() {
            o -= (x1 - x0) * (y1 - y0);
            for (y, row) in (y0..y1).zip(under[o..].chunks(x1 - x0)) { light[y * w + x0..y * w + x1].copy_from_slice(row); }
        }
    }
    /// Whether any lamp or fire shines anywhere.
    pub fn burn(&self) -> bool { self.patches.iter().any(|p| p.shines) }
    /// The same, or a flash.
    pub fn shine(&self) -> bool { !self.glows.is_empty() || self.burn() }
    /// Whether something in a square of land flashes now or did so in the last frame.
    pub fn flashes(&self, at: Vec2, size: f32) -> bool { self.struck.iter().any(|&(p, r)| p.distance_squared(p.clamp(at, at + size)) < r * r) }
    /// Number of the last picture.
    pub fn count(&self) -> u32 { self.count }
    /// Cells whose light has changed after a picture, in as few pieces as there are rows of chunks.
    pub fn news(&self, after: u32) -> impl Iterator<Item = [usize; 4]> + '_ {
        let (w, h) = self.size;
        self.patches.chunks(w.div_ceil(CHUNK).max(1)).enumerate().filter_map(move |(j, row)| {
            let a = row.iter().position(|p| p.count > after)?;
            let b = row.iter().rposition(|p| p.count > after)?;
            Some([a * CHUNK, j * CHUNK, ((b + 1) * CHUNK).min(w), ((j + 1) * CHUNK).min(h)])
        })
    }

    /// Brings the light of lamps and fires up to date; `flash` comes after it. `open` tells how much can be seen of every chunk;
    /// `alpha` is the place in time between two steps of the world. With `at_once` nothing fades in or out.
    pub fn paint(&mut self, f: &Frame, map: &Map, posts: &Posts, env: &Env, alpha: f32, open: &[u8], at_once: bool) {
        let size = (map.w, map.h);
        let (w, cols) = (map.w, map.w.div_ceil(CHUNK));
        self.count = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        let first = self.size != size || self.light.len() != map.len();
        if first {
            self.size = size;
            self.patches = vec![Patch { at: f32::NEG_INFINITY, going: false, shines: false, count: self.count }; cols * map.h.div_ceil(CHUNK)];
            for (l, n) in [(&mut self.light, map.len()), (&mut self.goal, self.patches.len() * CHUNK * CHUNK)] { l.clear(); l.resize(n, [0.0; 3]); }
        } else {
            // The flashes of the last picture go.
            Self::lift(&mut self.light, w, &self.laid, &self.under);
            for q in &self.laid { for i in chunks(*q, cols) { self.patches[i].count = self.count; } }
        }
        self.laid.clear();
        self.under.clear();
        // By day, with nothing on fire, there is nothing to look at.
        if first || env.night > 0.02 || !f.fires.is_empty() || !f.lava.is_empty() || self.patches.iter().any(|p| p.shines || p.going) {
            self.look(f, map, posts, env, alpha, open, first || at_once);
            self.go(1.0 - (-(env.time - self.last).abs() * 9.0).exp());
        }
        self.last = env.time;
    }
    /// Lays the flashes on top.
    pub fn flash(&mut self) {
        let (w, cols) = (self.size.0, self.size.0.div_ceil(CHUNK));
        self.struck.drain(..self.gone);
        self.gone = self.struck.len();
        self.struck.extend(self.glows.iter().map(|g| (g.0, g.1 + 1.0)));
        for g in &self.glows {
            let Some(q @ [x0, y0, x1, y1]) = reach(self.size, g.0, g.1) else { continue };
            for y in y0..y1 {
                let row = &mut self.light[y * w + x0..y * w + x1];
                self.under.extend_from_slice(row);
                splat(row, (x0, y), *g);
            }
            for i in chunks(q, cols) { self.patches[i].count = self.count; }
            self.laid.push(q);
        }
    }
    /// Reckons the goal of all chunks whose turn it is.
    #[allow(clippy::too_many_arguments)]
    fn look(&mut self, f: &Frame, map: &Map, posts: &Posts, env: &Env, alpha: f32, open: &[u8], at_once: bool) {
        let (size, cols) = (self.size, self.size.0.div_ceil(CHUNK));
        let (t, night) = (env.time, env.night);
        self.due.clear();
        for (i, p) in self.patches.iter().enumerate() {
            let wait = match open[i] { o if o & seen::NEAR != 0 => 0.14, o if o & seen::SOME != 0 => 0.45, _ => 2.0 };
            let late = (t - p.at).abs() / wait;
            if late > 1.0 { self.due.push((late, i as u32)); }
        }
        let all = self.due.iter().all(|d| d.0 == f32::INFINITY);
        if self.due.len() > MOST && !all { self.due.select_nth_unstable_by(MOST, |a, b| b.0.total_cmp(&a.0)); self.due.truncate(MOST); }
        if self.due.is_empty() { return; }
        self.turn.clear();
        self.turn.resize(self.patches.len(), 0);
        for d in &self.due { let p = &self.patches[d.1 as usize]; self.turn[d.1 as usize] = if p.shines || p.going { TURN | WORK } else { TURN }; }
        // Most lamps burn where nobody looks at the moment. They are left out, and so is all land without a lamp.
        self.lamps.clear();
        self.fires.clear();
        let turn = Cell::from_mut(&mut self.turn[..]).as_slice_of_cells();
        let wanted = |p: Vec2, r: f32| reach(size, p, r).is_some_and(|q| chunks(q, cols).any(|i| turn[i].get() != 0));
        let add = |list: &mut Vec<Lamp>, l: Lamp| if wanted(l.0, l.1) {
            for i in chunks(reach(size, l.0, l.1).unwrap(), cols) { if turn[i].get() != 0 { turn[i].set(TURN | WORK); } }
            list.push(l);
        };
        if night > 0.02 {
            // From afar nobody sees them flicker.
            let stir = if open.iter().any(|o| o & seen::NEAR != 0) { 0.07 } else { 0.0 };
            for b in &f.buildings {
                if !b.lit || !wanted(b.pos, 8.5) { continue; }
                // Not everybody goes to bed at the same time.
                let late = hash01(b.seed as i32, 3, 8);
                let on = smooth(late * 0.5, late * 0.5 + 0.12, night);
                let Some((r, k)) = hearth(b.kind) else { continue };
                if on > 0.0 { add(&mut self.lamps, (b.pos + vec2(b.angle.cos(), b.angle.sin()) * b.kind.half(), r, lamp_of(b) * k * on * (0.93 + stir * (t * 2.0 + b.seed as f32).sin()))); }
            }
        }
        // Electric light along the streets.
        if night > 0.1 && posts.any() { for i in 0..open.len() { for p in posts.of(i) { let on = Posts::lit(p, night); if on > 0.0 { add(&mut self.lamps, (p.pos + p.out * 0.2, 2.6, streets::LIGHT * 2.7 * on)); } } } }
        // Two lamps on every platform.
        if night > 0.05 { for t in &f.tracks { for &(at, side) in &t.stops { for off in [-3.5f32, 3.5] {
            let (p, on) = along(&t.course, at as f32 + off);
            if t.laid.get((at as f32 + off) as usize) == Some(&track::GROUND) { add(&mut self.lamps, (p + on.perp() * side * 0.92, 3.6, vec3(1.0, 0.82, 0.52) * 1.15 * night)); }
        } } } }
        // Armies and wanderers find their way by torches.
        if night > 0.1 { for p in &f.people { if torch(p) { add(&mut self.lamps, (p.prev.lerp(p.pos, alpha), 3.4, torch_light(p.epoch) * 0.62 * night)); } } }
        for &(c, f_) in &f.fires { let k = f_ as f32 / 255.0; if (c + (t * 9.0) as u32) % 3 != 0 || f.fires.len() < 400 { add(&mut self.fires, (map.center(c as usize), 4.6, vec3(1.0, 0.42, 0.12) * k * 0.55 * (0.8 + 0.2 * (t * 11.0 + c as f32).sin()))); } }
        for &(c, l) in &f.lava { add(&mut self.fires, (map.center(c as usize), 3.4, vec3(1.0, 0.30, 0.06) * sat(l * 1.4) * 0.65)); }
        // Whoever fights is lit from many sides at once. Troops that meet do not turn the night into day, so their light counts
        // among the small lamps.
        for p in &f.parties { if night > 0.1 && !p.afloat { let r = 4.2 + if p.fighting { (p.n as f32).sqrt() * 0.55 } else { 0.0 }; add(&mut self.lamps, (p.pos, r, torch_light(p.epoch) * if p.fighting { 0.95 } else { 0.55 } * night)); } }

        const ROOM: usize = CHUNK * CHUNK;
        let (goal, turn) = (&mut self.goal, &self.turn);
        let lay = |goal: &mut [[f32; 3]], list: &[Lamp]| for l in list {
            let q @ [x0, y0, x1, y1] = reach(size, l.0, l.1).unwrap();
            for i in chunks(q, cols) {
                if turn[i] & WORK == 0 { continue; }
                let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
                let (a, b) = (x0.max(cx), x1.min(cx + CHUNK));
                for y in y0.max(cy)..y1.min(cy + CHUNK) { let o = i * ROOM + (y - cy) * CHUNK; splat(&mut goal[o + a - cx..o + b - cx], (a, y), *l); }
            }
        };
        let work = || self.due.iter().map(|d| d.1 as usize).filter(|i| turn[*i] & WORK != 0);
        for i in work() { goal[i * ROOM..][..ROOM].fill([0.0; 3]); }
        lay(goal, &self.lamps);
        // Many small lamps together do not make a floodlight.
        if !self.lamps.is_empty() { for i in work() { for v in goal[i * ROOM..][..ROOM].as_flattened_mut() { *v = *v * 1.12 / (1.0 + *v * 0.62); } } }
        lay(goal, &self.fires);
        for d in &self.due {
            let i = d.1 as usize;
            let p = &mut self.patches[i];
            p.at = t;
            if turn[i] & WORK == 0 { continue; }
            let (mut other, mut shines) = (false, false);
            Self::rows(size, i, |row, y| {
                let (light, goal) = (&self.light[row.clone()], &goal[i * ROOM + y * CHUNK..][..row.len()]);
                for (c, g) in light.as_flattened().iter().zip(goal.as_flattened()) { other |= (c - g).abs() > NIGH; shines |= c.max(*g) > NIGH; }
            });
            if at_once && other {
                Self::rows(size, i, |row, y| { let n = row.len(); self.light[row].copy_from_slice(&goal[i * ROOM + y * CHUNK..][..n]); });
                p.count = self.count;
            }
            (p.going, p.shines) = (other && !at_once, shines);
        }
    }
    /// Goes through the rows of a chunk: cells of the land, and the number of the row.
    fn rows((w, h): (usize, usize), i: usize, mut f: impl FnMut(std::ops::Range<usize>, usize)) {
        let cols = w.div_ceil(CHUNK);
        let (x, y) = (i % cols * CHUNK, i / cols * CHUNK);
        for j in y..(y + CHUNK).min(h) { f(j * w + x..j * w + (x + CHUNK).min(w), j - y); }
    }
    /// Lets the light go on towards its goal.
    fn go(&mut self, ease: f32) {
        for (i, p) in self.patches.iter_mut().enumerate().filter(|(_, p)| p.going) {
            let mut left = false;
            Self::rows(self.size, i, |row, y| {
                let goal = &self.goal[(i * CHUNK + y) * CHUNK..][..row.len()];
                for (c, g) in self.light[row].as_flattened_mut().iter_mut().zip(goal.as_flattened()) { let d = g - *c; *c += d * ease; left |= d.abs() > NIGH; }
            });
            (p.going, p.count) = (left, self.count);
        }
    }
}
/// What is as near as this to its goal has arrived.
const NIGH: f32 = 0.004;

/// One in five of those who are on the way together carries a light.
pub fn torch(p: &PersonView) -> bool { p.flags & pf::PARTY != 0 && p.flags & (pf::CHILD | pf::AFLOAT) == 0 && p.seed % 5 == 2 }
pub fn torch_light(epoch: u8) -> Vec3 { if epoch >= 4 { vec3(1.0, 0.86, 0.58) } else { vec3(1.0, 0.55, 0.22) } }
/// How far the light from the windows of a building reaches, and how strong it is.
fn hearth(k: Kind) -> Option<(f32, f32)> {
    Some(match k { Kind::Hall => (6.5, 1.5), Kind::House => (3.1, 0.95), Kind::Market | Kind::Shrine | Kind::Factory => (5.2, 1.3), Kind::Station => (3.0, 0.45), Kind::Wall | Kind::Mill | Kind::Granary => return None, _ => (4.0, 0.9) })
}
/// Colour of the lamps people burn: resin, tallow, mushrooms or electricity.
pub fn lamp_of(b: &BuildingView) -> Vec3 { if b.culture == Culture::Yrven { vec3(0.55, 0.95, 0.72) } else if b.epoch >= 4 { vec3(1.0, 0.86, 0.58) } else if b.culture == Culture::Skarn { vec3(1.0, 0.50, 0.18) } else { vec3(1.0, 0.62, 0.28) } }

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::culture::Culture;
    use mundarium_sim::model::Errand;
    use mundarium_sim::util::{Id, Rng};

    const SIZE: (usize, usize) = (150, 91);
    fn night(time: f32, night: f32) -> Env { Env { time, night, ..Env::new(time, 0.5, 0.3, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0) } }
    fn town(rng: &mut Rng) -> Frame {
        let mut f = Frame::default();
        let at = |rng: &mut Rng| vec2(rng.range(-1.0, SIZE.0 as f32 + 1.0), rng.range(-1.0, SIZE.1 as f32 + 1.0));
        for i in 0..70 {
            let kind = [Kind::House, Kind::Hall, Kind::Market, Kind::Wall, Kind::Mine][i % 5];
            f.buildings.push(BuildingView { id: Id(i as u32), kind, pos: at(rng), angle: i as f32, culture: [Culture::Halmar, Culture::Yrven, Culture::Skarn][i % 3], epoch: (i % 6) as u8, seed: i as u16 * 7, done: 1.0, hp: 1.0, burning: false, ruin: 0, hue: 0, lit: i % 4 != 1 });
        }
        for i in 0..5 { f.parties.push(PartyView { id: Id(i), errand: Errand::Scout, pos: at(rng), dir: Vec2::X, n: 20, heart: Vec2::ZERO, close: 20, state: Id(1), hue: 0, emblem: 0, culture: Culture::Tazgar, epoch: 2, afloat: i == 3, fighting: i == 2, ready: true, loot: false }); }
        for _ in 0..12 { f.lava.push((rng.below(SIZE.0 * SIZE.1) as u32, rng.range(0.1, 1.0))); }
        f
    }
    /// All lamps of a land without flicker, one after the other.
    fn plain(f: &Frame, map: &Map, night: f32) -> Vec<[f32; 3]> {
        let mut o = vec![[0.0f32; 3]; map.len()];
        let add = |o: &mut Vec<[f32; 3]>, p: Vec2, r: f32, k: Vec3| for (c, l) in o.iter_mut().enumerate() {
            let d = map.center(c).distance(p) / r;
            if d < 1.0 { let v = k * (1.0 - d * d).powi(2); for i in 0..3 { l[i] += v[i]; } }
        };
        for b in f.buildings.iter().filter(|b| b.lit && !matches!(b.kind, Kind::Wall | Kind::Mill | Kind::Granary)) {
            let late = hash01(b.seed as i32, 3, 8);
            let (r, k) = hearth(b.kind).unwrap();
            add(&mut o, b.pos + vec2(b.angle.cos(), b.angle.sin()) * b.kind.half(), r, lamp_of(b) * k * 0.93 * smooth(late * 0.5, late * 0.5 + 0.12, night));
        }
        for p in f.parties.iter().filter(|p| !p.afloat && night > 0.1) { add(&mut o, p.pos, 4.2 + if p.fighting { 20f32.sqrt() * 0.55 } else { 0.0 }, torch_light(2) * if p.fighting { 0.95 } else { 0.55 } * night); }
        for v in o.as_flattened_mut() { *v = *v * 1.12 / (1.0 + *v * 0.62); }
        for &(c, l) in &f.lava { add(&mut o, map.center(c as usize), 3.4, vec3(1.0, 0.30, 0.06) * sat(l * 1.4) * 0.65); }
        o
    }
    fn apart(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 { a.as_flattened().iter().zip(b.as_flattened()).fold(0.0, |m, (a, b)| m.max((a - b).abs())) }

    /// Whatever the order in which the land is gone through, in the end every lamp shines as it should, and whoever copies only
    /// what is news has the same picture at any time.
    #[test]
    fn every_lamp_shines_in_the_end() {
        let mut rng = Rng::new(4);
        let map = Map::new(SIZE.0, SIZE.1);
        let mut f = town(&mut rng);
        let open: Vec<u8> = (0..SIZE.0.div_ceil(CHUNK) * SIZE.1.div_ceil(CHUNK)).map(|_| [0, 1, 3][rng.below(3)]).collect();
        let mut l = Lamps::default();
        l.paint(&f, &map, &Posts::default(), &night(10.0, 0.3), 0.0, &open, false);
        assert!(apart(&l.light, &plain(&f, &map, 0.3)) < 0.01, "the first picture is complete");
        let (mut copy, mut had, mut calm) = (l.light.clone(), l.count(), vec![]);
        let mut t = 10.0;
        for round in 0..4 {
            // Houses are built and burn down, people go to bed, lava cools down.
            f.buildings.truncate(60 - round * 9);
            f.lava.truncate(9 - round * 3);
            for p in &mut f.parties { p.pos += vec2(7.0, -3.0); }
            let dark = [0.8, 0.2, 1.0, 0.0][round];
            if round == 3 { f.lava.clear(); }
            for i in 0..240 {
                t += 1.0 / 60.0;
                l.paint(&f, &map, &Posts::default(), &night(t, dark), 0.0, &open, round == 2 && i > 5);
                for [x0, y0, x1, y1] in l.news(had) { for y in y0..y1 { copy[y * SIZE.0 + x0..y * SIZE.0 + x1].copy_from_slice(&l.light[y * SIZE.0 + x0..y * SIZE.0 + x1]); } }
                had = l.count();
                assert!(copy == l.light, "news were left out in round {round}, picture {i}");
            }
            let off = apart(&l.light, &plain(&f, &map, dark));
            assert!(off < 0.01, "{off} too much or too little in round {round}");
            l.steady(&mut calm);
            assert!(l.light == calm);
            assert_eq!(l.burn(), round < 3);
        }
        // By day nothing is done at all.
        l.paint(&f, &map, &Posts::default(), &night(t + 9.0, 0.0), 0.0, &open, false);
        assert!(l.news(had).next().is_none(), "work without a need");
    }
    /// How long the lamps of a world take for one picture. `MUN=file cargo test --profile fast -p mundarium --lib speed_of_lamps -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn speed_of_lamps() {
        let f = std::fs::File::open(std::env::var("MUN").expect("MUN=file")).unwrap();
        let mut w = mundarium_sim::save::read(&mut std::io::BufReader::new(f)).unwrap().1;
        let mut f = Frame::default();
        w.frame(Focus::None, 0, &mut f);
        let (cols, rows) = (w.map.w.div_ceil(CHUNK), w.map.h.div_ceil(CHUNK));
        let near: Vec<u8> = (0..cols * rows).map(|i| if (i % cols).abs_diff(cols / 2) < 5 && (i / cols).abs_diff(rows / 2) < 4 { 7 } else { 0 }).collect();
        for (name, open) in [("near", near), ("far", vec![3; cols * rows])] { for flash in [false, true] {
            let mut l = Lamps::default();
            let (mut sum, mut most) = (0.0, 0.0f64);
            for i in 0..300 {
                l.glows.clear();
                if flash { for k in 0..8 { l.glows.push((vec2(300.0 + k as f32 * 3.0, 310.0), 6.0, Vec3::ONE)); } }
                let t = std::time::Instant::now();
                l.paint(&f, &w.map, &Posts::default(), &night(i as f32 / 60.0, 1.0), 0.0, &open, false);
                l.flash();
                let t = t.elapsed().as_secs_f64() * 1e3;
                if i >= 100 { sum += t; most = most.max(t); }
            }
            println!("{name}{}: {:.3} ms a picture, {most:.3} at most; {} houses, {} on their way", if flash { " with flashes" } else { "" }, sum / 200.0, f.buildings.len(), l.patches.iter().filter(|p| p.going).count());
        } }
    }
    /// A flash is there at once, wherever it is, and leaves nothing behind.
    #[test]
    fn flashes_come_and_go_at_once() {
        let mut rng = Rng::new(6);
        let map = Map::new(SIZE.0, SIZE.1);
        let f = town(&mut rng);
        let open = vec![1; SIZE.0.div_ceil(CHUNK) * SIZE.1.div_ceil(CHUNK)];
        let mut l = Lamps::default();
        for i in 0..200 {
            l.glows.clear();
            for _ in 0..if i % 7 < 4 { rng.below(6) } else { 0 } { l.glows.push((vec2(rng.range(-9.0, 160.0), rng.range(-9.0, 100.0)), rng.range(0.5, 40.0), vec3(3.0, 2.0, rng.f()))); }
            l.paint(&f, &map, &Posts::default(), &night(i as f32 / 60.0, 0.5), 0.0, &open, false);
            l.flash();
            let mut to = vec![];
            l.steady(&mut to);
            for &(p, r, k) in &l.glows { for (c, t) in to.iter_mut().enumerate() { let d = map.center(c).distance(p) / r; if d < 1.0 { let v = k * (1.0 - d * d).powi(2); for i in 0..3 { t[i] += v[i]; } } } }
            assert!(apart(&l.light, &to) < 1e-3, "picture {i}: {}", apart(&l.light, &to));
            assert!(l.shine());
            for g in &l.glows { if g.0.x > 0.0 && g.0.y > 0.0 && g.0.x < 150.0 && g.0.y < 91.0 { assert!(l.flashes(g.0 - 0.5, 1.0)); } }
        }
    }
}
