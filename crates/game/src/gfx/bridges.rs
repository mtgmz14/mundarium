//! Bridges as they are seen. The simulation knows which cells a road runs over. Here it is found out where that road meets water
//! in the picture, where a deck begins and ends on dry ground, how high it has to lie and how it goes round a bend. Everybody
//! who walks over a bridge asks here for the height of the planks. Where a road leads over rails that lie higher than the land,
//! ramps lead up to them.
use super::ground::{FINE, Ground};
use super::mesh::{Mesh, mat, mesh};
use super::models::{DARKWOOD, IRON};
use super::scene::{Inst, Library, fl};
use super::trains::{crossing_at, level};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::CHUNK;
use mundarium_sim::rail::track;
use mundarium_sim::util::{hash01, lerp, sat};

/// Half the width of a deck, and how far its railings are from the middle.
const HALF: f32 = 0.43;
const RAILING: f32 = 0.38;
/// The planks are so far above the highest water under them, and above the lower edge of their beams.
const HIGH: f32 = 0.26;
const TOP: f32 = 0.105;
/// On the bank the beams sink into the ground, and the planks are a small step above it.
const LIE: f32 = 0.05;
/// A deck reaches so far onto a flat bank.
const LANDING: f32 = 0.30;
/// Where the land lies deeper than this below the water, nobody gets over dry-shod.
const WET: f32 = 0.04;
/// Longest piles, down from the planks.
const PILES: f32 = 2.5;

/// The eight neighbours of a cell, from the east round by the south.
const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
fn way(k: usize) -> Vec2 { vec2(RING[k].0 as f32, RING[k].1 as f32).normalize() }

/// One straight length of a deck between two points on top of its planks.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Deck { pub a: Vec3, pub b: Vec3, /** Slabs on iron instead of planks. */ pub iron: bool }
/// What carries the decks where they meet: a row of piles under a straight one, and at a bend a platform with the railing on
/// the outside. `dir` looks along the bridge, or towards the inside of the bend.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pile { pub at: Vec3, pub dir: Vec2, pub what: Joint, pub iron: bool }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Joint { Row, Bend, Corner, Star }
impl Joint {
    pub const ALL: [Joint; 4] = [Joint::Row, Joint::Bend, Joint::Corner, Joint::Star];
    /// How far from the middle of the joint the decks begin, so that their inner corners just touch.
    fn cut(self) -> f32 { match self { Joint::Row => 0.0, Joint::Bend => HALF * 0.4142, Joint::Corner | Joint::Star => HALF } }
}
/// Where a road crosses rails: planks between the rails, which belong to the track, and a ramp on every side where the land lies
/// lower. A ramp leads down from `a` to `b`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Crossing { pub over: Deck, pub ramps: [Option<Deck>; 2] }
impl Crossing {
    /// How far from the middle of the track the ramps begin, and the planks above its bed.
    const EDGE: f32 = 0.41;
    const RISE: f32 = 0.07;
    /// How steep a ramp may be, and how far it may reach.
    const STEEP: f32 = 0.42;
    const FAR: f32 = 2.6;
    /// Looks for the way down on both sides of a length of track whose middle is `mid` and that looks along `d`.
    fn new(g: &Ground, mid: Vec3, d: Vec2) -> Crossing {
        let at = |v: f32, y: f32| vec3(mid.x + d.perp().x * v, y, mid.z + d.perp().y * v);
        let top = mid.y + Self::RISE;
        let ramps = [1.0f32, -1.0].map(|s| {
            let lies = |v: f32| g.height(vec2(mid.x, mid.z) + d.perp() * s * v);
            // Whoever can step up to it needs no ramp.
            if lies(Self::EDGE + 0.12) > top - 0.09 { return None; }
            let foot = (2..).map(|k| k as f32 * 0.1).take_while(|v| *v <= Self::FAR).find(|v| lies(Self::EDGE + v) > top - v * Self::STEEP - 0.02).unwrap_or(Self::FAR);
            Some(Deck { a: at(s * Self::EDGE, top), b: at(s * (Self::EDGE + foot), lies(Self::EDGE + foot) + 0.01), iron: false })
        });
        Crossing { over: Deck { a: at(Self::EDGE, top), b: at(-Self::EDGE, top), iron: false }, ramps }
    }
}
/// The bridges in one chunk, and where its roads lead over rails.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Span { pub decks: Vec<Deck>, pub piles: Vec<Pile>, pub crossings: Vec<Crossing> }
impl Span {
    /// Everything that people walk on.
    pub fn walks(&self) -> impl Iterator<Item = &Deck> { self.decks.iter().chain(self.crossings.iter().flat_map(|c| std::iter::once(&c.over).chain(c.ramps.iter().flatten()))) }
}

/// What a pier has on one of its eight sides: another pier, a bank with a road, a bank without one, a bank with or without a
/// road that is a step farther away than the next cell, or nothing that a deck could be joined to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Bank { Pier, Road, Dry, FarRoad, Far, None }
/// Which ways the decks lead from a pier, one bit for each. All piers beside each other are joined, but only one deck leads to
/// the bank: the one that goes on straightest. So a bridge is a line and not a star.
fn decks(near: impl Fn(usize) -> Bank) -> u8 {
    let at = |k: usize| near(k % 8);
    let piers: Vec<usize> = (0..8).filter(|&k| at(k) == Bank::Pier && (k % 2 == 0 || at(k + 1) != Bank::Pier && at(k + 7) != Bank::Pier)).collect();
    let sum = |l: &[usize]| l.iter().fold(0u8, |s, k| s | 1 << (k % 8));
    // Straight on first, then ever more to the side; a bank without a road will do if there is no other.
    let onward = |from: usize, turns: &[usize]| [Bank::Road, Bank::Dry, Bank::FarRoad, Bank::Far].into_iter().find_map(|b| turns.iter().map(|t| (from + t) % 8).find(|&k| at(k) == b));
    match piers[..] {
        [] => {
            let roads: Vec<usize> = (0..8).filter(|&k| at(k) == Bank::Road).collect();
            // Of two ways the one along the sides is a little better than the one across the corners.
            let apart = |a: usize, b: usize| { let d = a.abs_diff(b); d.min(8 - d) * 4 - (a % 2) - (b % 2) };
            let pair = roads.iter().enumerate().flat_map(|(i, &a)| roads[i + 1..].iter().map(move |&b| (a, b))).max_by_key(|&(a, b)| (apart(a, b), 8 - a));
            match (pair, roads.first()) {
                (Some((a, b)), _) if apart(a, b) >= 6 => sum(&[a, b]),
                (_, Some(&a)) => sum(&[a, onward(a, &[4, 3, 5]).unwrap_or(a)]),
                _ => 0,
            }
        }
        [p] => sum(&[p, onward(p, &[4, 3, 5, 2, 6]).unwrap_or(p)]),
        _ => sum(&piers),
    }
}

/// How deep the middle of a cell lies under water in the picture.
fn deep(g: &Ground, c: usize) -> f32 { let (x, y) = (c % g.map.w, c / g.map.w); g.wet[(y * FINE + FINE / 2) * g.fw + x * FINE + FINE / 2][1] }
/// Whether a road leads through water here.
pub fn wades(g: &Ground, c: usize) -> bool { g.map.road[c] != 0 && deep(g, c) > WET }
fn near(g: &Ground, c: usize, k: usize) -> Option<usize> { g.map.idx((c % g.map.w) as i32 + RING[k].0, (c / g.map.w) as i32 + RING[k].1) }
fn mid(g: &Ground, c: usize) -> Vec2 { vec2((c % g.map.w) as f32 + 0.5, (c / g.map.w) as f32 + 0.5) }
/// The highest water in and around a cell. At rapids it stands much higher on one side than on the other.
fn crest(g: &Ground, c: usize) -> f32 {
    let (x, y) = (c % g.map.w * FINE, c / g.map.w * FINE);
    (0..=FINE).flat_map(|j| (0..=FINE).map(move |i| (i, j))).map(|(i, j)| g.wet[(y + j) * g.fw + x + i]).filter(|w| w[1] > 0.0).map(|w| w[0]).fold(f32::MIN, f32::max)
}
/// Where on a way over the water a deck comes to lie on the ground, if that is not too far.
fn landing(g: &Ground, from: Vec2, d: Vec2, most: f32) -> Option<Vec3> {
    const STEP: f32 = 0.05;
    let at = |t: f32| from + d * t;
    let wet = |t: f32| g.water(at(t)).1 > 0.0;
    // The first dry place that is no mere clod in the water.
    let mut shore = 0.0;
    while wet(shore) || wet(shore + STEP * 3.0) || wet(shore + STEP * 6.0) { shore += STEP; if shore > most { return None; } }
    let level = g.water(at((shore - STEP).max(0.0))).0;
    // A steep bank meets the planks where it is as high as they are, and on a flat one they reach a little way inland.
    let mut t = shore;
    while t < shore + LANDING && g.height(at(t)) < level + HIGH - LIE { t += STEP * 0.5; }
    let p = at(t);
    Some(vec3(p.x, (g.height(p) + LIE).max(level + 0.10), p.y))
}
/// How far a deck may reach from the middle of the last pier.
const REACH: f32 = 2.4;

/// One end of a deck: at another pier, or on the bank.
#[derive(Clone, Copy)]
enum End { Pier(usize), Shore(Vec3) }

/// All piers that belong together, in the order of their cells.
struct Bridge { cells: Vec<usize>, /** Those that have to go again, because no deck leads on from them. */ gone: Vec<bool>, ways: Vec<u8> }
impl Bridge {
    fn over(g: &Ground, c: usize) -> Bridge {
        let mut cells = vec![c];
        let mut k = 0;
        while k < cells.len() && cells.len() < 200 {
            let c = cells[k];
            for n in (0..8).filter_map(|i| near(g, c, i)) { if wades(g, n) && !cells.contains(&n) { cells.push(n); } }
            k += 1;
        }
        cells.sort_unstable();
        let mut b = Bridge { gone: vec![false; cells.len()], ways: vec![0; cells.len()], cells };
        b.join(g);
        b
    }
    fn at(&self, c: usize) -> Option<usize> { self.cells.binary_search(&c).ok().filter(|&i| !self.gone[i]) }
    fn bank(&self, g: &Ground, c: usize, k: usize) -> Bank {
        let Some(n) = near(g, c, k) else { return Bank::None };
        if wades(g, n) { return if self.at(n).is_some() { Bank::Pier } else { Bank::None }; }
        if deep(g, n) <= WET { return if g.map.road[n] != 0 { Bank::Road } else { Bank::Dry }; }
        // The bank that the road was led to lies under water in the picture, or a single cell is missing to it.
        match landing(g, mid(g, c), way(k), REACH) { Some(p) => if g.map.road[g.map.cell(vec2(p.x, p.z))] != 0 { Bank::FarRoad } else { Bank::Far }, None => Bank::None }
    }
    /// Joins the piers with each other and with the banks. A deck that ends above the water is no bridge.
    fn join(&mut self, g: &Ground) {
        loop {
            for i in 0..self.cells.len() {
                self.ways[i] = if self.gone[i] { 0 } else { decks(|k| self.bank(g, self.cells[i], k)) };
            }
            let ends: Vec<usize> = (0..self.cells.len()).filter(|&i| !self.gone[i] && self.ways[i].count_ones() < 2).collect();
            if ends.is_empty() { break; }
            for i in ends { self.gone[i] = true; }
        }
        // Nor is one that touches the bank in a single place, or nowhere.
        let mut seen = vec![false; self.cells.len()];
        for s in 0..self.cells.len() {
            if seen[s] || self.gone[s] { continue; }
            seen[s] = true;
            let (mut part, mut banks) = (vec![s], vec![]);
            let mut k = 0;
            while k < part.len() {
                let i = part[k];
                k += 1;
                for n in (0..8).filter(|w| self.ways[i] >> w & 1 != 0).filter_map(|w| near(g, self.cells[i], w)) {
                    match self.at(n) { Some(j) => if !seen[j] { seen[j] = true; part.push(j); }, None => if !banks.contains(&n) { banks.push(n); } }
                }
            }
            if banks.len() < 2 { for i in part { self.gone[i] = true; self.ways[i] = 0; } }
        }
    }
    /// How the decks go on from a pier, and which way that looks.
    fn joint(&self, i: usize) -> (Joint, Vec2) {
        let on: Vec<usize> = (0..8).filter(|k| self.ways[i] >> k & 1 != 0).collect();
        match on[..] {
            [a, b] => { let d = b - a; match d.min(8 - d) { 4 => (Joint::Row, way(a)), 3 => (Joint::Bend, (way(a) + way(b)).normalize()), 2 => (Joint::Corner, (way(a) + way(b)).normalize()), _ => (Joint::Star, way(a)) } }
            _ => (Joint::Star, Vec2::X),
        }
    }
    /// Puts the decks and piles of those cells for which `mine` is true into a list.
    fn build(&self, g: &Ground, mine: impl Fn(usize) -> bool, out: &mut Span) {
        let n = self.cells.len();
        let links: Vec<Vec<(usize, End)>> = (0..n).map(|i| (0..8).filter(|k| self.ways[i] >> k & 1 != 0).filter_map(|k| {
            let (c, to) = (self.cells[i], near(g, self.cells[i], k)?);
            let shore = || { let p = mid(g, to); landing(g, mid(g, c), way(k), REACH).unwrap_or_else(|| vec3(p.x, g.height(p).max(g.water(p).0) + 0.10, p.y)) };
            Some((k, self.at(to).map_or_else(|| End::Shore(shore()), End::Pier)))
        }).collect()).collect();
        // The planks lie like a rope pulled over the water from bank to bank, so that a bridge over rapids has one slope and no steps.
        let least: Vec<f32> = self.cells.iter().map(|&c| crest(g, c) + HIGH).collect();
        let mut top = least.clone();
        for _ in 0..40 {
            for i in (0..n).filter(|&i| !self.gone[i]) {
                let own = mid(g, self.cells[i]);
                let (s, w) = links[i].iter().map(|&(k, e)| match e { End::Pier(j) => (top[j], if k % 2 == 1 { std::f32::consts::SQRT_2 } else { 1.0 }), End::Shore(p) => (p.y, own.distance(vec2(p.x, p.z)).max(0.2)) }).fold((0.0, 0.0), |(s, w), (y, l)| (s + y / l, w + 1.0 / l));
                top[i] = least[i].max(s / w);
            }
        }
        for i in (0..n).filter(|&i| !self.gone[i]) {
            let c = self.cells[i];
            let own = mid(g, c);
            let (what, dir) = self.joint(i);
            let iron = |i: usize| g.map.road[self.cells[i]] > 2;
            if mine(c) { out.piles.push(Pile { at: vec3(own.x, top[i], own.y), dir, what, iron: iron(i) }); }
            for &(k, e) in &links[i] {
                let d = way(k);
                let a = own + d * what.cut();
                let a = vec3(a.x, top[i], a.y);
                let b = match e {
                    // Two piers share the deck between them.
                    End::Pier(j) if j < i => continue,
                    End::Pier(j) => { let b = mid(g, self.cells[j]) - d * self.joint(j).0.cut(); vec3(b.x, top[j], b.y) }
                    End::Shore(p) => p,
                };
                if mine(c) && (vec2(b.x, b.z) - vec2(a.x, a.z)).dot(d) > 0.04 { out.decks.push(Deck { a, b, iron: iron(i) }); }
            }
        }
    }
}
/// A stream so narrow that the road has a dry cell on both sides of it gets a deck without any piles.
fn brook(g: &Ground, c: usize, out: &mut Span) {
    let road = |k: usize| near(g, c, k).is_some_and(|n| g.map.road[n] != 0);
    for k in 0..4 {
        let Some(n) = near(g, c, k).filter(|&n| g.map.road[n] != 0 && !wades(g, n)) else { continue };
        if k % 2 == 1 && (road(k - 1) || road((k + 1) % 8)) { continue; }
        let (p, q) = (mid(g, c), mid(g, n));
        let wet: Vec<(f32, f32)> = (1..20).map(|i| i as f32 / 20.0).map(|t| (t, g.water(p.lerp(q, t)))).filter(|(_, w)| w.1 > WET).map(|(t, w)| (t, w.0)).collect();
        let (Some(first), Some(last)) = (wet.first(), wet.last()) else { continue };
        let over = p.lerp(q, (first.0 + last.0) * 0.5);
        let d = way(k);
        let (Some(mut a), Some(mut b)) = (landing(g, over, -d, REACH), landing(g, over, d, REACH)) else { continue };
        // It bends for nobody: where the middle would get wet both ends are raised.
        let (long, high) = (vec2(a.x, a.z).distance(vec2(b.x, b.z)).max(0.1), wet.iter().map(|w| w.1).fold(f32::MIN, f32::max) + HIGH * 0.7);
        let line = lerp(a.y, b.y, sat(over.distance(vec2(a.x, a.z)) / long));
        let lift = (high - line).max(0.0);
        (a.y, b.y) = (a.y + lift, b.y + lift);
        out.decks.push(Deck { a, b, iron: g.map.road[c].min(g.map.road[n]) > 2 });
    }
}
/// The bridges of a chunk. One that reaches into the next chunk is looked at as a whole, and each keeps its own part of it.
pub fn span(g: &Ground, i: usize) -> Span {
    let m = &g.map;
    let (cx, cy) = (i % g.cols() * CHUNK, i / g.cols() * CHUNK);
    let mine = |c: usize| { let (x, y) = (c % m.w, c / m.w); (cx..cx + CHUNK).contains(&x) && (cy..cy + CHUNK).contains(&y) };
    let mut out = Span::default();
    let mut done: Vec<usize> = vec![];
    for y in cy..(cy + CHUNK).min(m.h) { for x in cx..(cx + CHUNK).min(m.w) {
        let c = y * m.w + x;
        if m.road[c] == 0 { continue; }
        if !wades(g, c) { brook(g, c, &mut out); continue; }
        if done.contains(&c) { continue; }
        let b = Bridge::over(g, c);
        b.build(g, mine, &mut out);
        done.extend(b.cells);
    } }
    for t in g.tracks() {
        for i in (0..t.laid.len()).filter(|&i| t.laid[i] == track::GROUND) {
            let (a, b) = (t.course[i], t.course[i + 1]);
            let mid = (a + b) * 0.5;
            if !mine(m.cell(mid)) || !crossing_at(t, g, i) { continue; }
            out.crossings.push(Crossing::new(g, vec3(mid.x, (level(t, g, i) + level(t, g, i + 1)) * 0.5, mid.y), (b - a).normalize_or(Vec2::X)));
        }
    }
    out
}
impl Deck {
    /// How high the planks are at a place, and how far that is from their middle line. Nothing beside them.
    pub fn under(&self, p: Vec2) -> Option<(f32, f32)> {
        let (a, b) = (vec2(self.a.x, self.a.z), vec2(self.b.x, self.b.z));
        let t = sat((p - a).dot(b - a) / (b - a).length_squared().max(1e-6));
        let off = p.distance(a.lerp(b, t));
        (off < HALF + 0.05).then(|| (off, lerp(self.a.y, self.b.y, t)))
    }
    /// The cells of a map so many cells wide that it touches.
    pub fn cells(&self, w: usize) -> Vec<u32> {
        let (a, b) = (vec2(self.a.x, self.a.z), vec2(self.b.x, self.b.z));
        let d = (b - a).normalize_or(Vec2::X);
        let n = (a.distance(b) / 0.2).ceil() as usize;
        let mut all: Vec<u32> = (0..=n).flat_map(|i| [-HALF, 0.0, HALF].map(|v| a.lerp(b, i as f32 / n.max(1) as f32) + d.perp() * v)).map(|p| p.y as u32 * w as u32 + p.x as u32).collect();
        // Around the corner of a platform as well.
        all.extend([a - d * 0.2, b + d * 0.2].map(|p| p.y as u32 * w as u32 + p.x as u32));
        all.sort_unstable();
        all.dedup();
        all
    }
}
/// The models that make up the bridges of a chunk.
pub fn lay(s: &Span, lib: &Library, list: &mut Vec<(usize, Inst)>) {
    let inst = |at: Vec3, rot: Vec2, phase: f32, lean: u8| Inst { pos: [at.x, at.y - TOP, at.z], scale: 1.0, rot: [rot.x, rot.y], cut: 1e6, phase, tint: [255, 255, 255, 0], anim: [0, 0, (hash01((at.x * 8.0) as i32, (at.z * 8.0) as i32, 9) * 255.0) as u8, lean], extra: [0; 4] };
    for d in &s.decks {
        let flat = vec2(d.b.x - d.a.x, d.b.z - d.a.z);
        let k = LENGTHS.iter().position(|&(l, _)| flat.length() < l * 1.2).unwrap_or(LENGTHS.len() - 1);
        let long = LENGTHS[k].0;
        list.push((lib.deck(k, d.iron), inst((d.a + d.b) * 0.5, flat / long, (d.b.y - d.a.y) / long, fl::LEAN)));
    }
    for p in &s.piles { list.push((lib.pile(p.what, p.iron), inst(p.at, p.dir, 0.0, 0))); }
    for r in s.crossings.iter().flat_map(|c| c.ramps).flatten() {
        let flat = vec2(r.b.x - r.a.x, r.b.z - r.a.z);
        let k = RAMPS.iter().position(|&(l, _)| flat.length() < l * 1.3).unwrap_or(RAMPS.len() - 1);
        list.push((lib.ramp(k), inst(r.a, flat, r.b.y - r.a.y, fl::LEAN)));
    }
}

// ---- models ------------------------------------------------------------------------------------------------

/// Lengths of deck that there are, and of how many boards each is made. In between they are stretched a little.
pub const LENGTHS: [(f32, usize); 4] = [(0.2, 1), (0.6, 3), (1.0, 5), (std::f32::consts::SQRT_2, 7)];
const RAIL: f32 = 0.32;
const MORTAR: (u32, u8) = (0x625d54, mat::STONE);
/// Ramps are one unit long, whatever they are stretched to. So many rows of slabs lie on one that is meant to be so long.
pub const RAMPS: [(f32, usize); 4] = [(0.32, 1), (0.64, 2), (1.2, 4), (2.2, 7)];

/// What a bridge is made of: boards that take turns, beams under them, railings.
struct Stuff { boards: [(u32, u8); 2], beam: (u32, u8), rail: (u32, u8), thick: f32 }
fn stuff(iron: bool) -> Stuff {
    if iron { Stuff { boards: [(0x9a9488, mat::STONE), (0x8e887c, mat::STONE)], beam: (0x565a60, mat::METAL), rail: (IRON, mat::METAL), thick: 0.030 } }
    else { Stuff { boards: [(0xa3825a, mat::PLAIN), (0x957550, mat::PLAIN)], beam: (0x8a6a45, mat::PLAIN), rail: (0x7a5c3a, mat::PLAIN), thick: 0.035 } }
}
/// A straight deck running along x, with a railing on both sides.
pub fn deck(k: usize, iron: bool) -> Mesh {
    let (l, n) = LENGTHS[k];
    let (w, s) = (l / n as f32, stuff(iron));
    mesh(|b| {
        // Slabs lie in mortar; only between boards one sees the water.
        if iron { b.col(MORTAR).boxy(vec3(0.0, 0.055, 0.0), vec3(l, TOP - 0.055 - 0.008, HALF * 2.0 - 0.02)); }
        for i in 0..n { b.col(s.boards[i % 2]).boxy(vec3((i as f32 + 0.5) * w - l * 0.5, 0.07, 0.0), vec3(w * if iron { 0.97 } else { 0.9 }, TOP - 0.07, HALF * 2.0)); }
        for z in [1.0f32, -1.0] {
            b.col(s.beam).boxy(vec3(0.0, 0.0, z * 0.32), vec3(l, 0.07, 0.08));
            b.col(s.rail);
            // Posts are half a unit apart, however many decks follow each other.
            let posts = [0usize, 1, 2, 3][k];
            for i in 0..posts { let x = ((i as f32 + 0.5) / posts as f32 - 0.5) * l; b.beam(vec3(x, 0.0, z * RAILING), vec3(x, RAIL + 0.02, z * RAILING), if iron { 0.04 } else { 0.05 }); }
            b.beam(vec3(-l * 0.5, RAIL, z * RAILING), vec3(l * 0.5, RAIL, z * RAILING), s.thick);
            if iron { b.beam(vec3(-l * 0.5, 0.21, z * RAILING), vec3(l * 0.5, 0.21, z * RAILING), 0.022); }
        }
    })
}
/// A ramp of broken stone with slabs on it, from its upper edge along x.
pub fn ramp(k: usize) -> Mesh {
    let n = RAMPS[k].1;
    let w = 1.0 / n as f32;
    mesh(|b| {
        b.col(0x857e72).block(vec3(0.5, -0.9, 0.0), vec3(1.0, 0.9 + TOP - 0.012, 1.34), vec2(1.0, 0.76));
        for i in 0..n {
            // Joints between slabs do not go on from one row to the next.
            let shift = [0.0f32, 0.17][i % 2];
            let edges = [-0.49f32, -0.16 - shift * 0.5, 0.17 - shift * 0.5, 0.49];
            for (j, z) in edges.windows(2).enumerate() {
                b.col([0x9f9686, 0x938a7b, 0xa59c8b, 0x978f81, 0xa39a8a][(i * 2 + j) % 5]).boxy(vec3((i as f32 + 0.5) * w, TOP - 0.03, (z[0] + z[1]) * 0.5), vec3(w * 0.94, 0.03, z[1] - z[0] - 0.018));
            }
        }
    })
}
/// Piles go down through any water that a bridge is built over.
fn piles(b: &mut super::mesh::Builder, iron: bool, feet: &[Vec2]) {
    for &p in feet {
        if iron { b.col((0x8b8578, mat::STONE)).block(vec3(p.x, -PILES, p.y), vec3(0.20, PILES, 0.20), Vec2::splat(0.85)); }
        else { b.col(0x7a5c3a).beam(vec3(p.x * 1.22, -PILES, p.y * 1.22), vec3(p.x, 0.04, p.y), 0.09); }
    }
}
pub fn pile(what: Joint, iron: bool) -> Mesh {
    let s = stuff(iron);
    match what {
        Joint::Row => mesh(|b| {
            if iron { b.col((0x8b8578, mat::STONE)).block(vec3(0.0, -PILES, 0.0), vec3(0.24, PILES, 0.80), vec2(0.8, 0.92)); }
            else { piles(b, iron, &[vec2(0.0, 0.31), vec2(0.0, -0.31)]); b.col(DARKWOOD).boxy(vec3(0.0, -0.075, 0.0), vec3(0.10, 0.075, 0.84)); }
        }),
        Joint::Star => mesh(|b| {
            piles(b, iron, &[vec2(0.30, 0.30), vec2(-0.30, 0.30), vec2(0.30, -0.30), vec2(-0.30, -0.30)]);
            b.col(s.boards[0]).lathe(vec3(0.0, 0.03, 0.0), 8, &[(0.60, 0.0), (0.62, 0.085), (0.0, 0.085)], false);
        }),
        Joint::Bend | Joint::Corner => {
            // The two decks end where their inner corners touch. What is open between them is a kite around the bisector.
            let half = if what == Joint::Bend { 67.5f32 } else { 45.0 }.to_radians();
            let (sin, cos) = half.sin_cos();
            let (cut, side) = (what.cut(), vec2(sin, -cos));
            let d = vec2(cos, sin);
            let at = |off: f32| { let p = d * cut - side * off; [p, vec2(-off / sin, 0.0), vec2(p.x, -p.y)] };
            let (edge, rail) = (at(HALF), at(RAILING));
            let inner = vec2(HALF / sin, 0.0);
            mesh(|b| {
                piles(b, iron, &[inner * 0.72, edge[0] * 0.78, edge[2] * 0.78]);
                // Boards that spread from the inner corner.
                let rim: Vec<Vec2> = vec![edge[0], edge[0].lerp(edge[1], 0.5), edge[1], edge[1].lerp(edge[2], 0.5), edge[2]];
                let up = |p: Vec2, y: f32| vec3(p.x, y, p.y);
                if iron { for r in rim.windows(2) { b.col(MORTAR).tri(up(inner, TOP - 0.008), up(r[1] * 0.985, TOP - 0.008), up(r[0] * 0.985, TOP - 0.008)); } }
                for (i, r) in rim.windows(2).enumerate() {
                    let gap = (r[0] - r[1]).normalize_or(Vec2::X) * 0.012;
                    let (p, q) = (r[0] - gap, r[1] + gap);
                    b.col(s.boards[i % 2]).tri(up(inner, TOP), up(q, TOP), up(p, TOP)).quad(up(q, 0.07), up(p, 0.07), up(p, TOP), up(q, TOP));
                    b.col(s.beam).quad(up(q * 0.97, 0.0), up(p * 0.97, 0.0), up(p * 0.97, 0.07), up(q * 0.97, 0.07));
                }
                b.col(s.rail);
                for w in rail.windows(2) { b.beam(up(w[0], RAIL), up(w[1], RAIL), s.thick); if iron { b.beam(up(w[0], 0.21), up(w[1], 0.21), 0.022); } }
                // A post on the outside and one in the inner corner, where the railings of the decks meet.
                for p in [rail[1], d * cut * vec2(1.0, 0.0) + vec2(RAILING * sin, 0.0)] { b.beam(up(p, 0.0), up(p, RAIL + 0.02), if iron { 0.045 } else { 0.055 }); }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::{bridge::over_water, culture::Culture, map::{MapCfg, Shape}, rail::Track, util::{Id, Rng}, world::{World, WorldCfg}};
    use std::sync::Arc;
    /// Decks of a pier whose neighbours are written down from the east round by the south.
    fn ways(ring: &str) -> Vec<usize> {
        let b: Vec<Bank> = ring.bytes().map(|c| match c { b'p' => Bank::Pier, b'r' => Bank::Road, b'.' => Bank::Dry, _ => Bank::None }).collect();
        let d = decks(|k| b[k]);
        (0..8).filter(|k| d >> k & 1 != 0).collect()
    }
    #[test]
    fn a_bridge_is_a_line_from_bank_to_bank() {
        // In the middle of the water a deck leads to the pier before and to the one behind.
        assert_eq!(ways("p~~~p~~~"), [0, 4]);
        assert_eq!(ways("~p~~~p~~"), [1, 5]);
        // At the end it goes straight on, however many roads there are on the bank.
        assert_eq!(ways("prrrrrrr"), [0, 4]);
        assert_eq!(ways("p~~r~~r~"), [0, 3]);
        // Where the road has been overgrown, or was never there, it still reaches the bank.
        assert_eq!(ways("p~~~.~~~"), [0, 4]);
        assert_eq!(ways("p~~~~~~~"), [0]);
        // A brook one step wide: the two banks that lie opposite.
        assert_eq!(ways("rr~~rr~~"), [0, 4]);
        assert_eq!(ways("r~~~.~~~"), [0, 4]);
        // Three piers at a corner are joined along the sides and not across.
        assert_eq!(ways("ppp~~~~~"), [0, 2]);
        assert_eq!(ways("........"), Vec::<usize>::new());
    }
    /// Looks at every bridge and every crossing of a world and at everybody's way over it.
    struct Survey { decks: usize, crossings: usize, ramps: usize, /** Road cells that lie under water without planks. */ bare: Vec<usize>, wet: usize, /** Planks under water, ends in the air, and steps between two decks. */ faults: Vec<String> }
    fn survey(g: &Ground) -> Survey {
        let m = &g.map;
        let all: Vec<Deck> = g.spans.iter().flat_map(|s| s.decks.iter().copied()).collect();
        let piles: Vec<Pile> = g.spans.iter().flat_map(|s| s.piles.iter().copied()).collect();
        let mut s = Survey { decks: all.len(), crossings: 0, ramps: 0, bare: vec![], wet: 0, faults: vec![] };
        for c in (0..m.w * m.h).filter(|&c| wades(g, c)) { s.wet += 1; if !piles.iter().any(|p| m.cell(vec2(p.at.x, p.at.z)) == c) { s.bare.push(c); } }
        for d in &all {
            for k in 0..=10 {
                let p = d.a.lerp(d.b, k as f32 / 10.0);
                let (level, deep) = g.water(vec2(p.x, p.z));
                if deep > 0.0 && p.y < level + 0.08 { s.faults.push(format!("planks {:.2} above the water at {:.1}, {:.1}", p.y - level, p.x, p.z)); break; }
                let here = g.here(vec2(p.x, p.z));
                if (here.surface() - p.y).abs() > 0.12 { s.faults.push(format!("feet {:.2} from the planks at {:.1}, {:.1}", here.surface() - p.y, p.x, p.z)); break; }
            }
            for e in [d.a, d.b] {
                let q = vec2(e.x, e.z);
                let pier = piles.iter().find(|p| vec2(p.at.x, p.at.z).distance(q) < 0.45 && (p.at.y - e.y).abs() < 0.01);
                if pier.is_none() && (e.y - g.height(q) > 0.45 || g.water(q).1 > 0.12) { s.faults.push(format!("an end {:.2} above the land and {:.2} above its water at {:.1}, {:.1}", e.y - g.height(q), g.water(q).1, e.x, e.z)); }
            }
        }
        for c in g.spans.iter().flat_map(|s| &s.crossings) {
            s.crossings += 1;
            let feet = |p: Vec3| g.here(vec2(p.x, p.z)).surface() - p.y;
            let mid = c.over.a.lerp(c.over.b, 0.5);
            if feet(mid).abs() > 0.12 { s.faults.push(format!("feet {:.2} from the crossing at {:.1}, {:.1}", feet(mid), mid.x, mid.z)); }
            for (r, side) in c.ramps.iter().zip([c.over.a, c.over.b]) {
                let out = side + (side - mid).normalize() * 0.12;
                let Some(r) = r else { if g.height(vec2(out.x, out.z)) < side.y - 0.12 { s.faults.push(format!("a step of {:.2} at the crossing {:.1}, {:.1}", side.y - g.height(vec2(out.x, out.z)), mid.x, mid.z)); } continue };
                s.ramps += 1;
                let long = vec2(r.b.x - r.a.x, r.b.z - r.a.z).length();
                // The land may be a little higher than a ramp in its middle. Nobody walks below the slabs.
                for k in 0..=10 { let p = r.a.lerp(r.b, k as f32 / 10.0); if !(-0.05..0.25).contains(&feet(p)) { s.faults.push(format!("feet {:.2} from the ramp at {:.1}, {:.1}", feet(p), p.x, p.z)); break; } }
                if (r.a.y - r.b.y) / long > 0.75 || r.b.y - g.height(vec2(r.b.x, r.b.z)) > 0.05 || g.water(vec2(r.b.x, r.b.z)).1 > 0.12 { s.faults.push(format!("a ramp {long:.1} long goes down by {:.2} to {:.1}, {:.1}, where water stands {:.2} deep", r.a.y - r.b.y, r.b.x, r.b.z, g.water(vec2(r.b.x, r.b.z)).1)); }
            }
        }
        s
    }
    /// The ground of a world as it is drawn.
    fn ground(mut w: World) -> Ground {
        let mut g = Ground::new(w.map.w, w.map.h);
        let mut out = mundarium_sim::view::Frame::default();
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        g.update(&out.chunks);
        g.lay(&out.tracks);
        g
    }
    /// Roads lead in bends over the rivers, rapids and shores of five lands. Every deck lies above the water and ends on a pier
    /// or on the bank, and whoever walks there is on it.
    #[test]
    fn everybody_crosses_dry_shod() {
        let (mut decks, mut bends, mut wet, mut bare) = (0, 0, 0, 0);
        for seed in 1..=5u64 {
            let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape: Shape::ALL[seed as usize % 5], ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
            let mut rng = Rng::new(seed);
            for _ in 0..9000 {
                let (mut x, mut y, mut k) = (rng.int(4, 251), rng.int(4, 251), rng.below(8));
                let (mut way, mut dry, mut over) = (vec![], 0, 0);
                for _ in 0..16 {
                    let Some(c) = w.map.idx(x, y) else { break };
                    if w.map.pitch(c) > 1.0 && !over_water(&w.map, c) || w.map.neighbors8(c).any(|n| w.map.road[n] != 0) { break; }
                    way.push(c);
                    if !over_water(&w.map, c) { over += way.len() - 1 - dry; dry = way.len(); } else if way.len() - dry > 5 || way.len() == 1 { break; }
                    if rng.chance(0.3) { k = (k + [1, 7][rng.below(2)]) % 8; }
                    (x, y) = (x + RING[k].0, y + RING[k].1);
                }
                if over > 0 { for &c in &way[..dry] { w.map.road[c] = 1; } }
            }
            let g = ground(w);
            let s = survey(&g);
            assert!(s.faults.is_empty(), "seed {seed}: {:#?}", s.faults);
            bends += g.spans.iter().flat_map(|s| &s.piles).filter(|p| p.what != Joint::Row).count();
            (decks, wet, bare) = (decks + s.decks, wet + s.wet, bare + s.bare.len());
        }
        println!("{decks} decks with {bends} bends, {wet} road cells under water, {bare} of them bare");
        assert!(decks > 500 && bends > 50, "only {decks} decks and {bends} bends");
        assert!(bare * 50 <= wet, "{bare} of {wet} road cells under water have no planks");
    }
    /// Rails lie higher than the land around them. Wherever a road leads over them there is a way up, on both sides.
    #[test]
    fn a_road_climbs_to_the_rails() {
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 16, size: 256, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        let mut rng = Rng::new(5);
        let mut tracks = vec![];
        for n in 0..12000 {
            let mid = vec2(rng.range(20.0, 236.0), rng.range(20.0, 236.0));
            let d = Vec2::from_angle(rng.range(0.0, 3.1));
            let course: Vec<Vec2> = (-6..=6).map(|i| mid + d * i as f32).collect();
            let dry = |p: Vec2| { let c = w.map.cell(p); w.map.depth(c) < 0.01 && w.map.water[c] < -100.0 };
            let high = course.iter().map(|&p| w.map.ground(p)).fold(f32::MIN, f32::max);
            let around = |r: f32| course.iter().flat_map(move |&p| [-r, 0.0, r].map(|v| p + d.perp() * v));
            if around(3.0).chain(around(1.5)).any(|p| !dry(p) || w.map.ground(p) < high - 0.9 || w.map.road[w.map.cell(p)] != 0) || tracks.iter().any(|t: &Arc<Track>| t.course[6].distance(mid) < 18.0) { continue; }
            for v in -28..=28 { let c = w.map.cell(mid + d.perp() * v as f32 * 0.25); w.map.road[c] = 2; }
            let bed = high + rng.range(0.05, 0.6);
            tracks.push(Arc::new(Track { id: Id(n + 1), serial: 1, culture: Culture::Halmar, hue: 0, course, bed: vec![bed; 13], laid: vec![track::GROUND; 12], stops: vec![], wired: false }));
        }
        let mut g = ground(w);
        assert_eq!(survey(&g).crossings, 0);
        g.lay(&tracks);
        let s = survey(&g);
        println!("{} tracks, {} crossings, {} ramps", tracks.len(), s.crossings, s.ramps);
        assert!(s.faults.is_empty(), "{:#?}", s.faults);
        assert!(tracks.len() >= 12 && s.crossings >= tracks.len() && s.ramps > s.crossings);
        // When the rails are taken up the ramps go with them.
        g.lay(&[]);
        assert_eq!(survey(&g).crossings, 0);
    }
    /// `MUN=file cargo test --profile fast -p mundarium --lib count_the_bridges -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn count_the_bridges() {
        let g = ground(mundarium_sim::save::read(&mut std::io::BufReader::new(std::fs::File::open(std::env::var("MUN").expect("MUN=file")).unwrap())).unwrap().1);
        let s = survey(&g);
        println!("{} decks, {} road cells under water, {} of them bare, {} crossings with {} ramps, {} faults", s.decks, s.wet, s.bare.len(), s.crossings, s.ramps, s.faults.len());
        for c in s.bare.iter().take(12) { println!("  bare {}, {}", c % g.map.w, c / g.map.w); }
        for f in s.faults.iter().take(25) { println!("  {f}"); }
    }
}
