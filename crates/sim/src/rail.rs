//! Railways. A line joins towns one after the other. Its course is a curve with a point for every cell of the way, and its bed
//! rises and falls gently: where the ground does not, it is dug away or heaped up, and over water and hollows the rails run on
//! piers. A train goes to and fro and carries goods in bulk from where there is plenty to where they are wanted.
use crate::chronicle::{Fact, Fate, Peril};
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::town::KEEP;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Most that a bed rises from one point to the next.
pub const GRADE: f32 = 0.17;
/// The same with the little that is left over when a bed is smoothed.
fn gentle(rise: f32) -> bool { rise.abs() < GRADE + 0.015 }
/// Most that the ground is dug away or heaped up. Where more is missing, the rails run on piers.
const DIG: f32 = 0.85;
/// The same for the yard of a station.
const COURT: f32 = 1.7;
/// Piers are at most this high, hold in water of this depth, and so many cells of water may follow each other.
const HIGH: f32 = 4.2;
const DEEP: f32 = 3.2;
const SPAN: usize = 11;
/// Rails lie this high above the water they cross.
const OVER: f32 = 0.46;
/// Half of the strip that belongs to a line: nobody builds, ploughs or plants there.
const STRIP: f32 = 0.80;
/// Points on either side of the place where a train stops: a little more than half of the longest train.
pub const YARD: usize = 5;
/// From the middle of the track to the middle of the house of a station, and to the far edge of the platform between them.
const BESIDE: f32 = 1.72;
pub(crate) const PLATFORM: f32 = 1.47;
/// Straight points between a yard and the first bend.
const LEAD: usize = 3;
/// Sharpest bend, in radians from one length of track to the next.
const BEND: f32 = 0.34;
/// Ticks from one length of track to the next while a line is built.
const CREW: u64 = 7;
/// Fastest train in cells a tick, and how quickly it gains and loses speed.
const TOP: f32 = 0.42;
const PULL: f32 = 0.011;
/// Ticks that a train waits in a station.
const STAY: u64 = 90;
/// Goods in a waggon, and how many of them a train has besides its coach.
const WAGGON: f32 = 22.0;
pub const WAGGONS: usize = 4;
/// Seats in the coach.
const SEATS: usize = 8;
/// From the middle of a train to either end of it.
pub const HALF: f32 = 4.1;
/// Steepest step of the ground that a line may take, before it is dug or built upon.
pub const CLIFF: f32 = 1.25;
/// Towns closer together than this go on foot, and those farther apart never find the money.
const NEAR: f32 = 17.0;
const FAR: f32 = 120.0;
/// Towns on one line at most.
const STOPS: usize = 7;

/// What there is of a line between one point of its course and the next.
pub mod track { pub const NONE: u8 = 0; pub const GROUND: u8 = 1; pub const PIERS: u8 = 2; /** Torn up, the rails bent. */ pub const WRECK: u8 = 3; }

/// How far somebody who takes the train has got, kept in the stage of the person.
pub mod ride { pub const OUT: u8 = 0; pub const WAIT: u8 = 1; pub const ABOARD: u8 = 2; pub const GUEST: u8 = 3; pub const BACK: u8 = 4; pub const WAIT_BACK: u8 = 5; pub const HOMEWARD: u8 = 6; /** Walks to the square of the other town, and stands there. */ pub const LOOK: u8 = 7; pub const CHAT: u8 = 8; /** Walks to an airship, and waits below it. */ pub const AIR: u8 = 9; pub const WAIT_AIR: u8 = 10; }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stop {
    pub town: Id,
    /// Point of the course where the middle of a train comes to rest.
    pub at: u32,
    /// Its house, and the side of the track on which it stands.
    pub house: Id,
    pub side: f32,
    /// Whether a train has ever come here.
    pub reached: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Freight { pub good: Good, pub n: f32, pub from: Id }
/// Somebody in a train, and the town where they want to get off.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rider { pub who: Id, pub to: Id }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Train {
    /// Place of its middle on the course, and cells a tick.
    pub at: f32,
    pub speed: f32,
    /// Runs towards the beginning of the course.
    pub back: bool,
    /// The stop it is bound for, or where it stands.
    pub next: u8,
    pub until: u64,
    pub freight: Vec<Freight>,
    pub riders: Vec<Rider>,
    pub trips: u32,
    /// Where it was one tick before, for the picture.
    #[serde(skip)]
    pub was: Option<f32>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Line {
    pub state: Id,
    pub culture: Culture,
    /// Without any stops it is a line that has been given up, and it is taken apart.
    pub stops: Vec<Stop>,
    pub course: Vec<Vec2>,
    /// Height of the rails at every point of the course.
    pub bed: Vec<f32>,
    /// What lies between each point and the next.
    pub laid: Vec<u8>,
    pub train: Option<Train>,
    pub since: u64,
    /// Nobody works on it before this tick.
    pub rest: u64,
    #[serde(skip)]
    pub shown: Option<Arc<Track>>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Rails { pub lines: Pool<Line>, /** Stretches opened, trains lost, goods and people carried since the world began. */ pub opened: u32, pub lost: u32, pub hauled: f32, pub rode: u32 }

/// A line as it is seen. The picture shares it, and it is made anew only when something about it has changed.
#[derive(Debug)]
pub struct Track { pub id: Id, pub serial: u64, pub culture: Culture, pub hue: u8, pub course: Vec<Vec2>, pub bed: Vec<f32>, pub laid: Vec<u8>, /** Points where a train stops, and the side of the platform. */ pub stops: Vec<(u32, f32)>, /** The wires of a telegraph go along with it. */ pub wired: bool }
#[derive(Clone, Copy, Debug)]
pub struct TrainView {
    pub line: Id,
    /// Place of its track in the list of the frame.
    pub track: u16,
    pub at: f32, pub prev: f32, pub back: bool, pub speed: f32, pub stands: bool,
    /// Good in every waggon plus one, 0 for an empty one.
    pub load: [u8; WAGGONS], pub riders: u8,
    pub hue: u8, pub culture: Culture, pub from: Id, pub to: Id, pub pos: Vec2,
}

fn runs(l: u8) -> bool { matches!(l, track::GROUND | track::PIERS) }
pub(crate) fn angle(a: Vec2, b: Vec2) -> f32 { m::atan2(a.perp_dot(b), a.dot(b)) }
pub(crate) fn turned(d: Vec2, a: f32) -> Vec2 { vec2(d.x * m::cos(a) - d.y * m::sin(a), d.x * m::sin(a) + d.y * m::cos(a)) }

/// What it costs to lay rails over a cell.
pub(crate) fn toll(map: &Map, c: usize) -> f32 {
    if map.occ[c] != 0 || map.rail[c] != 0 || map.lava[c] > 0.0 { return f32::INFINITY; }
    let mut k = 1.0;
    if map.is_water(c) { let deep = map.water[c] - map.height[c]; if deep > DEEP { return f32::INFINITY; } k += 3.0 + deep; }
    if map.crop[c] != 0 { k += 0.7; }
    // Across a road, not along it.
    if map.road[c] != 0 { k += 1.6; }
    if map.tree[c] != 0 { k += 0.15; }
    if map.rad[c] > 40 { k += 4.0; }
    k += match map.biome(c) { Biome::Swamp => 1.2, Biome::Rock => 0.9, Biome::Snow => 0.5, _ => 0.0 };
    // Not along the walls of houses, if there is any other way.
    if map.neighbors8(c).any(|n| map.occ[n] != 0) { k += 2.6; }
    k
}

impl Train {
    /// From where to where on its course nobody may be: under it and, while it runs, a good way ahead.
    fn reach(&self) -> (f32, f32) {
        let ahead = if self.speed > 0.0 { 0.6 + self.speed * 11.0 } else { 0.0 };
        if self.back { (self.at - HALF - ahead, self.at + HALF + 0.2) } else { (self.at - HALF - 0.2, self.at + HALF + ahead) }
    }
}
impl Line {
    pub fn whole(&self) -> bool { self.missing() == 0 }
    /// Lengths of track that have not been laid yet, or have been torn up.
    pub fn missing(&self) -> usize { self.laid.iter().filter(|&&l| !runs(l)).count() }
    /// Whether a train can go from one place of the line to another.
    fn clear(&self, a: f32, b: f32) -> bool {
        let (lo, hi) = (a.min(b), a.max(b));
        self.laid[(lo - HALF).max(0.0) as usize..((hi + HALF) as usize + 1).min(self.laid.len())].iter().all(|&l| runs(l))
    }
    /// How far a train that stands or runs at `at` can go before its front meets a gap, at most to `goal`.
    fn free(&self, at: f32, goal: f32) -> f32 {
        let far = (goal - at).abs();
        let gap = |i: usize| self.laid.get(i).is_some_and(|&l| !runs(l));
        let hole = if goal > at { (at as usize..self.laid.len()).find(|&i| gap(i)).map(|i| i as f32 - at) } else { (0..(at.ceil() as usize).min(self.laid.len())).rev().find(|&i| gap(i)).map(|i| at - i as f32 - 1.0) };
        hole.map_or(far, |h| (h - HALF).clamp(0.0, far))
    }
    /// A place on the line, and the way it leads there.
    pub fn place(&self, s: f32) -> (Vec2, Vec2) { along(&self.course, s) }
    fn mid(&self, i: usize) -> Vec2 { (self.course[i] + self.course[i + 1]) * 0.5 }
    /// The same line, told from its other end.
    fn turn_round(&mut self) {
        let last = self.course.len() - 1;
        self.course.reverse(); self.bed.reverse(); self.laid.reverse(); self.stops.reverse();
        for s in &mut self.stops { s.at = last as u32 - s.at; s.side = -s.side; }
        if let Some(t) = &mut self.train { t.at = last as f32 - t.at; t.was = None; t.back = !t.back; t.next = (self.stops.len() - 1).saturating_sub(t.next as usize) as u8; }
        self.shown = None;
    }
    fn calls(&self, town: Id) -> bool { self.stops.iter().any(|s| s.town == town) }
}
/// A place on a curve with points at equal distances, and the direction it runs there.
pub fn along(course: &[Vec2], s: f32) -> (Vec2, Vec2) {
    let i = (s.max(0.0) as usize).min(course.len() - 2);
    let (a, b, f) = (course[i], course[i + 1], s - i as f32);
    // The direction turns evenly from one length to the next instead of leaping at every point.
    let way = |k: usize| (course[(k + 1).min(course.len() - 1)] - course[k.saturating_sub(1)]).normalize_or(Vec2::X);
    (a + (b - a) * f, way(i).lerp(way(i + 1), sat(f)).normalize_or(Vec2::X))
}

/// The same line with its points at equal distances, about a cell apart.
fn evenly(x: &[Vec2]) -> Vec<Vec2> {
    let long: f32 = x.windows(2).map(|w| w[0].distance(w[1])).sum();
    let count = (long.round() as usize).max(2);
    let (mut i, mut gone) = (0, 0.0);
    (0..=count).map(|k| {
        let s = long * k as f32 / count as f32;
        while i + 2 < x.len() && gone + x[i].distance(x[i + 1]) < s { gone += x[i].distance(x[i + 1]); i += 1; }
        x[i].lerp(x[i + 1], sat((s - gone) / x[i].distance(x[i + 1]).max(1e-4)))
    }).collect()
}

/// Where a station can stand: the middle of its track, the way it runs, and on which side its house is.
#[derive(Clone, Copy, Debug)]
struct Halt { at: Vec2, on: Vec2, side: f32 }

impl World {
    // ---- plans -------------------------------------------------------------------------------------------

    /// Now and then a state that knows how looks for two towns worth joining.
    pub(crate) fn plan_rails(&mut self, id: Id) {
        let s = &self.states[id];
        if !s.known.has(Tech::Railways) || s.weariness > 0.5 || !self.rng.chance(0.14) { return; }
        let s = &self.states[id];
        if self.wars.iter().any(|w| w.a == id || w.b == id) { return; }
        // Nobody begins without timber and iron for the first half of the way.
        if self.stuff(id).is_none_or(|s| s[0].0 < 30.0 || s[2].0 < 10.0 && s[1].0 < 20.0) { return; }
        // One after the other, and no more than there are hands to keep them in order.
        let own = || self.rails.lines.iter().map(|x| x.1).filter(|l| l.state == id && !l.stops.is_empty());
        if own().any(|l| !l.whole()) || own().map(|l| l.course.len()).sum::<usize>() as f32 > 60.0 + s.people as f32 * 0.32 { return; }
        let fit = |t: Id| self.towns.get(t).is_some_and(|t| t.people.len() >= 48 && !t.moving && t.unrest < 0.5 && t.held == 0);
        let from: Vec<Id> = s.towns.iter().copied().filter(|&t| fit(t)).collect();
        // Friends who can build as well are met half way.
        let friends = s.relations.iter().filter(|r| matches!(r.pact, Pact::Trade | Pact::Ally)).filter_map(|r| self.states.get(r.with)).filter(|o| o.known.has(Tech::Railways));
        let to: Vec<Id> = from.iter().copied().chain(friends.flat_map(|o| o.towns.iter().copied()).filter(|&t| fit(t))).collect();
        let calls = |t: Id| self.rails.lines.iter().filter(|(_, l)| l.calls(t)).count();
        let mut all: Vec<(f32, Id, Id)> = vec![];
        for (k, &a) in from.iter().enumerate() {
            if calls(a) >= 3 { continue; }
            let reach = self.by_rail(a);
            for &b in &to[k + 1..] {
                let (p, q) = (&self.towns[a], &self.towns[b]);
                let d = p.pos.distance(q.pos);
                if a == b || !(NEAR..FAR).contains(&d) || calls(b) >= 3 { continue; }
                // Nobody builds a second line beside one that goes there already.
                if reach.iter().any(|&(t, far)| t == b && far < d * 2.3 + 20.0) { continue; }
                all.push(((p.people.len() as f32 * q.people.len() as f32).sqrt() / (d + 30.0), a, b));
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        if all.is_empty() { return; }
        let k = self.rng.below(all.len().min(4)).min(self.rng.below(4));
        let (_, a, b) = all[k];
        self.build_line(id, a, b);
    }
    /// Towns that can be reached by rail, and how far they are that way.
    pub fn by_rail(&self, from: Id) -> Vec<(Id, f32)> {
        let mut seen = vec![(from, 0.0f32)];
        loop {
            let mut new = false;
            for (_, l) in self.rails.lines.iter() { for i in 0..l.stops.len() {
                let Some(&(_, d)) = seen.iter().find(|s| s.0 == l.stops[i].town) else { continue };
                for j in [i.wrapping_sub(1), i + 1] {
                    let Some(o) = l.stops.get(j) else { continue };
                    let far = d + (o.at as f32 - l.stops[i].at as f32).abs();
                    match seen.iter_mut().find(|s| s.0 == o.town) { Some(s) if s.1 <= far + 0.01 => {} Some(s) => { s.1 = far; new = true; } None => { seen.push((o.town, far)); new = true; } }
                }
            } }
            if !new { return seen; }
        }
    }
    /// Joins two towns: by leading on a line that ends in one of them, if the other lies ahead, or else with a new one.
    pub fn build_line(&mut self, state: Id, a: Id, b: Id) -> Option<Id> {
        let ends: Vec<(Id, bool, Id)> = self.rails.lines.iter().filter(|(_, l)| l.state == state && (2..STOPS).contains(&l.stops.len()) && !(l.calls(a) && l.calls(b)))
            .flat_map(|(i, l)| [(i, true, l.stops[0].town), (i, false, l.stops[l.stops.len() - 1].town)]).filter(|e| e.2 == a || e.2 == b).collect();
        for (id, first, town) in ends {
            let goal = if town == a { b } else { a };
            let l = &self.rails.lines[id];
            let n = l.course.len();
            let (p, d) = if first { (l.course[0], l.course[0] - l.course[1]) } else { (l.course[n - 1], l.course[n - 1] - l.course[n - 2]) };
            let d = d.normalize_or(Vec2::X);
            if (self.towns[goal].pos - p).normalize_or_zero().dot(d) < 0.30 { continue; }
            let Some((way, halt)) = self.way_to(p, d, goal) else { continue };
            if first { self.rails.lines[id].turn_round(); }
            if self.lead_on(id, way, goal, halt) { return Some(id); }
        }
        let on = (self.towns[b].pos - self.towns[a].pos).normalize_or(Vec2::X);
        for h in self.some_halts(a, on, 2) {
            let from = h.at + h.on * YARD as f32;
            let Some((way, halt)) = self.way_to(from, h.on, b) else { continue };
            let course: Vec<Vec2> = (0..=YARD * 2).map(|k| h.at + h.on * (k as f32 - YARD as f32)).collect();
            let culture = self.towns[a].culture;
            let bed = self.grade(&course, &[], 0, self.lowest(&h))?;
            let laid = vec![track::NONE; course.len() - 1];
            let stops = vec![Stop { town: a, at: YARD as u32, house: Id::NONE, side: h.side, reached: false }];
            let id = self.rails.lines.add(Line { state, culture, stops, course, bed, laid, train: None, since: self.tick, rest: self.tick, shown: None });
            if self.lead_on(id, way, b, halt) { return Some(id); }
            self.rails.lines.remove(id);
        }
        None
    }
    /// Adds a way and the yard at its end to a line. Tells whether the bed that lies already can be led on like that.
    fn lead_on(&mut self, id: Id, way: Vec<Vec2>, town: Id, h: Halt) -> bool {
        let l = &self.rails.lines[id];
        let mut course = l.course.clone();
        course.extend(way.into_iter().skip(1));
        let yard = course.len() - 1;
        course.extend((1..=YARD * 2).map(|k| h.at + h.on * (k as f32 - YARD as f32)));
        let Some(bed) = self.grade(&course, &l.bed, yard, self.lowest(&h)) else { return false };
        let l = &mut self.rails.lines[id];
        l.laid.resize(course.len() - 1, track::NONE);
        (l.course, l.bed, l.shown) = (course, bed, None);
        l.stops.push(Stop { town, at: (yard + YARD) as u32, house: Id::NONE, side: h.side, reached: false });
        self.claim_strips();
        for k in 0..self.rails.lines[id].stops.len() { self.raise_house(id, k); }
        true
    }
    /// A few of the places where a station could stand, picked at random, so that what fails today is not tried again tomorrow.
    fn some_halts(&mut self, town: Id, on: Vec2, n: usize) -> Vec<Halt> {
        let mut all = self.halts(town, on);
        (0..n.min(all.len())).map(|_| { let k = self.rng.below(all.len()).min(self.rng.below(all.len())); all.remove(k) }).collect()
    }
    /// Places for a station at the edge of a town, for a line that comes from one side and may go on to the other. The best first.
    fn halts(&self, town: Id, on: Vec2) -> Vec<Halt> {
        let t = &self.towns[town];
        // What stands around the town: where it is from the middle, and whether it belongs to the wall.
        let all: Vec<(Vec2, bool)> = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| !matches!(b.kind, Kind::Mill | Kind::Mine | Kind::Dock | Kind::Wonder | Kind::Station)).map(|b| (b.pos - t.pos, b.kind.barrier())).collect();
        // The town ends where the last houses of most streets stand, or at its wall.
        let edge = |way: Vec2| {
            let near = |x: &&(Vec2, bool)| x.0.dot(way) > x.0.length() * 0.8;
            let mut far: Vec<f32> = all.iter().filter(near).filter(|x| !x.1).map(|x| x.0.dot(way)).collect();
            far.sort_by(|a, b| a.total_cmp(b));
            let wall = all.iter().filter(near).filter(|x| x.1).map(|x| x.0.dot(way)).fold(0.0, f32::max);
            far.get(far.len() * 7 / 8).copied().unwrap_or(4.0).max(wall)
        };
        let mut all: Vec<(f32, Halt)> = vec![];
        for side in [1.0f32, -1.0] { for turn in [0.0, 0.35, -0.35, 0.7, -0.7, 1.05, -1.05] {
            let d = turned(on, turn);
            let edge = edge(d.perp() * -side);
            for shift in [0.0, -5.0, 5.0, -10.0, 10.0] { for k in 0..10 {
                // The house stands between the track and the town.
                let h = Halt { at: t.pos - d.perp() * side * (edge + 2.2 + k as f32 * 1.3) + d * shift, on: d, side };
                if let Some(v) = self.level_yard(town, &h) { all.push((v + k as f32 * 0.8 + turn.abs() * 3.0 + shift.abs() * 0.25, h)); break; }
            } }
        } }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().take(8).map(|x| x.1).collect()
    }
    /// What it costs to make a yard here. Nothing if anything stands or flows in the way.
    fn level_yard(&self, town: Id, h: &Halt) -> Option<f32> {
        let (mut lo, mut hi, mut price) = (f32::MAX, f32::MIN, 0.0);
        let t = &self.towns[town];
        // A tower is broader than the ground it takes.
        let wall: Vec<Vec2> = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| b.kind.barrier()).map(|b| b.pos).chain(t.ring.iter().map(|r| r.0)).filter(|p| p.distance(h.at) < 12.0).collect();
        for k in -16i32..=16 { for q in [-0.8, 0.0, 0.8, 1.4] {
            if q > 1.0 && k.abs() > 11 { continue; }
            let p = h.at + h.on * (k as f32 * 0.5) + h.on.perp() * h.side * q;
            if p.x < 4.0 || p.y < 4.0 || p.x > self.map.w as f32 - 4.0 || p.y > self.map.h as f32 - 4.0 { return None; }
            let c = self.map.cell(p);
            if toll(&self.map, c).is_infinite() || self.map.depth(c) > 0.0 || wall.iter().any(|q| q.distance_squared(p) < 1.7) { return None; }
            if k.abs() <= 11 { lo = lo.min(self.map.height[c]); hi = hi.max(self.map.height[c]); }
            if self.map.crop[c] != 0 { price += 0.12; }
        } }
        let house = self.beside(h.at, h.on, h.side);
        if hi - lo > 1.9 || !self.fits(town, Kind::Station, house) || self.map.disc(house, 1.6).iter().any(|c| self.map.rail[c.0] != 0) { return None; }
        Some(price + (hi - lo) * 4.0)
    }
    fn beside(&self, at: Vec2, on: Vec2, side: f32) -> Vec2 { at + on.perp() * side * BESIDE }

    // ---- the way -----------------------------------------------------------------------------------------

    /// The way from the end of a yard, which leads in the direction `out`, to a town, and the station there.
    fn way_to(&mut self, from: Vec2, out: Vec2, town: Id) -> Option<(Vec<Vec2>, Halt)> {
        let on = (self.towns[town].pos - from).normalize_or(Vec2::X);
        for h in self.some_halts(town, on, 2) {
            let Some(way) = self.course(from, out, h.at - h.on * YARD as f32, h.on) else { continue };
            // Rails cannot climb everything that feet can.
            let n = way.len();
            let mut all = way.clone();
            all.extend((1..=YARD * 2).map(|k| h.at + h.on * (k as f32 - YARD as f32)));
            if self.grade(&all, &[], n - 1, self.lowest(&h)).is_some() { return Some((way, h)); }
        }
        None
    }
    /// A curve from one place and direction to another: the cheapest way over the cells, then a band stretched between its ends
    /// that bends as little as it can, but not into a house, a cliff or deep water.
    fn course(&mut self, from: Vec2, out: Vec2, to: Vec2, on: Vec2) -> Option<Vec<Vec2>> {
        let (a, b) = (from + out * LEAD as f32, to - on * LEAD as f32);
        if !self.map.inside(a) || !self.map.inside(b) { return None; }
        let far = a.distance(b);
        // Where a wall is to rise there is no way through, even if nobody has begun with it.
        let posts: Vec<Vec2> = self.towns.iter().flat_map(|(_, t)| t.ring.iter().map(|r| r.0)).filter(|p| p.distance(a) + p.distance(b) < far * 1.6 + 20.0).collect();
        let path = self.pather.find_rails(&self.map, self.map.cell(a), self.map.cell(b), out, on, ((far * far * 8.0) as usize + 4000).min(60_000))?;
        let mut course: Vec<Vec2> = (0..=LEAD).map(|k| from + out * k as f32).collect();
        course.extend(path.iter().skip(1).rev().map(|&c| self.map.center(c as usize)));
        course.extend((0..=LEAD).rev().map(|k| to - on * k as f32));
        // Pulled tight at first, the band keeps away from walls and off the fields. Then it springs back into even bends.
        for pass in 0..5 {
            for _ in 0..100 { self.stretch(&mut course, if pass < 2 { 0.3 } else { 0.0 }, &posts); }
            course = evenly(&course);
        }
        let mut wet = 0;
        for k in 0..course.len() {
            let c = self.map.cell(course[k]);
            if self.map.is_water(c) { wet += 1; if wet > SPAN { return None; } } else { wet = 0; }
            if k > 0 && k + 1 < course.len() && angle(course[k] - course[k - 1], course[k + 1] - course[k]).abs() > BEND { return None; }
            // The first and the last points lie in yards, which belong to the line itself.
            if k > 1 && k + 2 < course.len() && (toll(&self.map, c).is_infinite() || self.tight(course[k], &posts) || self.tight((course[k] + course[k + 1]) * 0.5, &posts)) { return None; }
        }
        Some(course)
    }
    /// Whether a train would brush against a house at this place, or against a piece of a wall.
    fn tight(&self, p: Vec2, posts: &[Vec2]) -> bool { posts.iter().any(|q| q.distance_squared(p) < 1.7) || [(0.0, 0.0), (0.45, 0.0), (-0.45, 0.0), (0.0, 0.45), (0.0, -0.45)].into_iter().any(|(x, y)| { let q = p + vec2(x, y); !self.map.inside(q) || self.map.occ[self.map.cell(q)] != 0 }) }
    /// Lets a band of points between two fixed ends give way a little, towards even bends and, if it is pulled, a straight line.
    fn stretch(&self, x: &mut [Vec2], pull: f32, posts: &[Vec2]) {
        for i in LEAD + 1..x.len() - LEAD - 1 {
            let mean = (x[i - 1] + x[i + 1]) * 0.5;
            let fair = ((x[i - 1] + x[i + 1]) * 4.0 - x[i - 2] - x[i + 2]) / 6.0;
            let want = x[i].lerp(fair.lerp(mean, pull), 0.7);
            if !self.map.inside(want) || self.tight(want, posts) && !self.tight(x[i], posts) { continue; }
            let (c, d) = (self.map.cell(x[i]), self.map.cell(want));
            if c != d {
                let t = toll(&self.map, d);
                // Nor does it slide into a house or along a river.
                if t.is_infinite() || self.map.is_water(d) && !self.map.is_water(c) || pull > 0.0 && t > 2.2 && t > toll(&self.map, c) { continue; }
            }
            x[i] = want;
        }
    }
    /// Heights of the rails along a course: as near to the ground as a gentle slope allows. The first points may lie already,
    /// and from the point `yard` on, where trains will stand, the bed is level and not below `lowest`. Nothing if a hill or a gorge is too much.
    fn grade(&self, course: &[Vec2], old: &[f32], yard: usize, lowest: f32) -> Option<Vec<f32>> {
        let n = course.len();
        // The height of the ground, or of what a bridge has to clear, and how far below that the bed may lie.
        let mut ground: Vec<(f32, f32)> = course.iter().map(|&p| {
            let c = self.map.cell(p);
            if self.map.is_water(c) { (self.map.water[c] + OVER, 0.0) } else { let g = self.map.ground(p); (g, (g - self.shore(c)).clamp(0.15, DIG)) }
        }).collect();
        if yard < n { let mean = ground[yard..].iter().map(|g| g.0).sum::<f32>() / (n - yard) as f32; let mean = mean.max(lowest); for g in &mut ground[yard..] { *g = (mean, g.1.min(mean - lowest)); } }
        let mut bed: Vec<f32> = ground.iter().map(|g| g.0).collect();
        bed[..old.len()].copy_from_slice(old);
        for _ in 0..30 { for i in old.len().max(1)..n - 1 {
            let (g, down) = ground[i];
            let mean = lerp(bed[i], (bed[i - 1] + bed[i + 1]) * 0.5, 0.7);
            bed[i] = mean.clamp(g - down, g + DIG);
        } }
        // Too steep a step is shared between both of its ends, until none is left.
        for _ in 0..400 {
            let mut steep = false;
            for i in old.len().max(1)..n {
                let rise = bed[i] - bed[i - 1];
                let over = rise.abs() - GRADE;
                if over < 0.002 { continue; }
                steep = true;
                let both = i > old.len();
                let part = over * rise.signum() * if both { 0.5 } else { 1.0 };
                bed[i] = (bed[i] - part).max(ground[i].0 - ground[i].1);
                if both { bed[i - 1] = (bed[i - 1] + part).max(ground[i - 1].0 - ground[i - 1].1); }
            }
            if !steep { break; }
        }
        let fine = (old.len()..n).all(|i| (-DIG - 0.01..HIGH).contains(&(bed[i] - ground[i].0)) && (i == 0 || gentle(bed[i] - bed[i - 1])));
        fine.then_some(bed)
    }
    /// How deep one may dig here before the water that is near runs in.
    fn shore(&self, c: usize) -> f32 { self.map.disc(self.map.center(c), 2.4).iter().filter(|x| self.map.is_water(x.0)).map(|x| self.map.water[x.0] + 0.30).fold(f32::MIN, f32::max) }
    /// How low the rails of a yard may lie: where water is near, its platform cannot be dug away to any depth.
    fn lowest(&self, h: &Halt) -> f32 {
        (-(YARD as i32) * 2..=YARD as i32 * 2).flat_map(|k| [0.7, 1.2].map(|q| {
            let c = self.map.cell(h.at + h.on * (k as f32 * 0.5) + h.on.perp() * h.side * q);
            self.shore(c).min(self.map.height[c])
        })).fold(f32::MIN, f32::max) - 0.15
    }
    /// Digs a cell away or heaps it up towards a height, all the way if `k` is 1, but no further than `most`.
    fn even_out(&mut self, c: usize, want: f32, k: f32, most: f32) {
        if k <= 0.0 || self.map.occ[c] != 0 || self.map.is_water(c) { return; }
        let h = self.map.height[c];
        let want = if want < h { want.max(self.shore(c)).min(h) } else { want };
        let new = lerp(h, want.clamp(h - most, h + most), k);
        if (new - h).abs() > 0.015 { self.map.height[c] = new; self.map.mark_wide(c, DIRTY_SHAPE | DIRTY_GROUND); }
    }
    /// Marks the ground that belongs to the lines, so that nobody builds, ploughs or plants there. Always done for all of them
    /// in the same order, so that a world that has been loaded knows the same as one that has not.
    pub(crate) fn claim_strips(&mut self) {
        self.map.rail.fill(0);
        for (id, l) in self.rails.lines.iter() {
            let slot = id.slot() as u16;
            // Around the middle of every length as well: a cell may touch the rails there and be too far from both ends.
            let middles = l.course.windows(2).map(|s| (s[0] + s[1]) * 0.5);
            let mut own: Vec<usize> = l.course.iter().copied().chain(middles).flat_map(|p| self.map.disc(p, STRIP)).map(|c| c.0).collect();
            for s in &l.stops {
                let (at, on) = l.place(s.at as f32);
                for k in -(YARD as i32) * 2..=YARD as i32 * 2 { for q in [1.0, PLATFORM] { let p = at + on * (k as f32 * 0.5) + on.perp() * s.side * q; if self.map.inside(p) { own.push(self.map.cell(p)); } } }
            }
            for c in own { if self.map.rail[c] == 0 { self.map.rail[c] = slot; } }
        }
    }
    /// How far a place is from the middle of the nearest track, if that is nearer than `most`.
    pub(crate) fn off_rails(&self, p: Vec2, most: f32) -> Option<f32> {
        let mut near: Vec<u16> = self.map.disc(p, most + STRIP).iter().map(|c| self.map.rail[c.0]).filter(|&s| s != 0).collect();
        near.sort_unstable();
        near.dedup();
        let far = |l: &Line| l.course.windows(2).map(|s| { let d = s[1] - s[0]; p.distance(s[0] + d * sat((p - s[0]).dot(d) / d.length_squared().max(1e-4))) }).fold(f32::MAX, f32::min);
        near.into_iter().filter_map(|s| self.rails.lines.at(s as usize)).map(far).min_by(f32::total_cmp).filter(|&d| d < most)
    }
    /// Levels the ground of a stop: the yard, the platform and the place of the house. Trees and fields there have to go.
    fn level_court(&mut self, id: Id, k: usize) {
        let l = &self.rails.lines[id];
        let s = &l.stops[k];
        let ((at, on), side, want) = (l.place(s.at as f32), s.side, l.bed[s.at as usize]);
        let out = on.perp() * side;
        for (c, _) in self.map.disc(at + out * 0.8, YARD as f32 + 2.5) {
            let p = self.map.center(c) - at;
            let (u, v) = (p.dot(on).abs(), p.dot(out));
            // How far it is outside of the yard with its platform, and of the court with the house.
            let off = |long: f32, from: f32, to: f32| (u - long).max(from - v).max(v - to);
            let off = off(YARD as f32 + 0.3, -0.7, PLATFORM + 0.1).min(off(1.35, 0.0, 2.75));
            if off > 0.95 { continue; }
            if off < 0.35 {
                if self.map.crop[c] != 0 { self.unplough(c); }
                if self.map.tree[c] != 0 { (self.map.tree[c], self.map.tree_size[c]) = (0, 0); self.map.mark(c, DIRTY_TREES); }
            }
            // A yard is worth more work than a length of track: nobody gets off a train onto a mound.
            self.even_out(c, want, smooth(0.95, 0.15, off), COURT);
        }
    }
    /// A house beside the platform, if there is none.
    fn raise_house(&mut self, id: Id, k: usize) {
        let l = &self.rails.lines[id];
        let s = &l.stops[k];
        if self.buildings.get(s.house).is_some_and(|b| b.ruin == 0) { return; }
        let ((at, on), side, town) = (l.place(s.at as f32), s.side, s.town);
        let Some(t) = self.towns.get(town) else { return };
        let (p, culture, epoch) = (self.beside(at, on, side), t.culture, t.epoch);
        let (w, st, _) = Kind::Station.cost(epoch);
        if t.stock[Good::Stone as usize] < st { return; }
        self.level_court(id, k);
        if !self.fits(town, Kind::Station, p) { return; }
        let t = &mut self.towns[town];
        t.stock[Good::Stone as usize] -= st;
        t.stock[Good::Wood as usize] = (t.stock[Good::Wood as usize] - w).max(0.0);
        let to = -on.perp() * side;
        let house = self.add_building(Kind::Station, town, p, m::atan2(to.y, to.x), culture, epoch, 0.02);
        self.rails.lines[id].stops[k].house = house;
    }

    // ---- day by day --------------------------------------------------------------------------------------

    pub(crate) fn rail_step(&mut self) {
        for s in 1..self.rails.lines.slots() {
            let Some(id) = self.rails.lines.id_at(s) else { continue };
            if self.rails.lines[id].stops.is_empty() { if (self.tick + s as u64) % 9 == 0 { self.take_apart(id); } continue; }
            if (self.tick + s as u64 * 5) % 16 == 0 { self.inspect(id); }
            if (self.tick + s as u64) % CREW == 0 && self.rails.lines.has(id) { self.lay_rails(id); }
            if self.rails.lines.has(id) { self.drive(id); }
        }
    }
    /// Where trains are in this moment or will be in the next. Nobody steps in front of them.
    pub(crate) fn watch_trains(&mut self) {
        let mut busy = std::mem::take(&mut self.map.busy);
        busy.clear();
        // One that stands may be there for long. Then people climb between its waggons after a while.
        let patient = !(self.tick / 32).is_multiple_of(7);
        for (_, l) in self.rails.lines.iter() {
            let Some(t) = l.train.as_ref().filter(|t| t.speed > 0.0 || patient) else { continue };
            let (from, to) = t.reach();
            for i in 0..=((to - from) / 0.35) as i32 {
                let s = from + i as f32 * 0.35;
                let (at, on) = l.place(s);
                // On a viaduct it passes above the heads of everybody.
                let k = (s.max(0.0) as usize).min(l.bed.len() - 2);
                if lerp(l.bed[k], l.bed[k + 1], sat(s - k as f32)) > self.map.surface(self.map.cell(at)) + 1.0 { continue; }
                busy.extend([-APART, 0.0, APART].map(|q| Busy { cell: self.map.cell(at + on.perp() * q) as u32, at, out: on.perp() }));
            }
        }
        // For every cell the rails that run nearest to its middle.
        let far = |b: &Busy| b.at.distance_squared(self.map.center(b.cell as usize));
        busy.sort_by(|a, b| a.cell.cmp(&b.cell).then(far(a).total_cmp(&far(b))));
        busy.dedup_by_key(|b| b.cell);
        self.map.busy = busy;
    }
    /// Whoever is still between the rails when a train comes jumps aside, people and animals.
    pub(crate) fn clear_the_way(&mut self) {
        for s in 1..self.rails.lines.slots() {
            let Some(l) = self.rails.lines.at(s) else { continue };
            let Some(t) = l.train.as_ref().filter(|t| t.speed > 0.0) else { continue };
            let (from, to) = t.reach();
            let (mid, r) = (l.place((from + to) * 0.5).0, (to - from) * 0.5 + 0.8);
            let aside = |map: &Map, p: Vec2| map.train_at(map.cell(p)).filter(|b| b.off(p).abs() < CLEAR).map(|b| b.out * if b.off(p) < 0.0 { -1.0 } else { 1.0 });
            for (k, _) in self.crowd.near(mid, r) {
                let Some(p) = self.people.at_mut(k as usize).filter(|p| !p.inside) else { continue };
                let Some(out) = aside(&self.map, p.pos) else { continue };
                let q = p.pos + out * 0.09;
                let c = self.map.cell(q);
                if self.map.inside(q) && self.map.occ[c] == 0 && self.map.depth(c) < 0.4 { p.pos = q; }
            }
            for (k, _) in self.herd.near(mid, r) {
                let Some(a) = self.beasts.at_mut(k as usize) else { continue };
                if let Some(out) = aside(&self.map, a.pos) { (a.goal, a.run, a.until) = (a.pos + out * 2.6, true, self.tick + 14); }
            }
        }
    }
    /// The next length of track: where it has never been, or where it was torn up.
    fn lay_rails(&mut self, id: Id) {
        let l = &self.rails.lines[id];
        if self.tick < l.rest || l.stops.is_empty() { return; }
        let Some(i) = l.laid.iter().position(|&s| !runs(s)) else { return };
        // Whoever has forgotten how it is done can only look at what the grandfathers built.
        if !self.knows(l.state, Tech::Railways) { return; }
        let mid = l.mid(i);
        let c = self.map.cell(mid);
        if self.map.fire[c] != 0 || self.map.lava[c] > 0.0 || self.map.flood[c] > 0.12 || self.map.rad[c] > 110 { return; }
        // Sleepers and rails come from whichever town of the state has the most to spare.
        let Some([wood, ore, tools]) = self.stuff(l.state) else { return };
        let (a, b, ha, hb) = (l.course[i], l.course[i + 1], l.bed[i], l.bed[i + 1]);
        let high = (ha + hb) * 0.5;
        let (ground, wet) = (self.map.ground(mid), self.map.is_water(c));
        // Where the land has changed too much since the line was planned, it has to go another way.
        if ground - high > 1.7 || high - ground > HIGH + DEEP || wet && (self.map.water[c] > high - 0.08) || self.map.occ[c] != 0 { self.lead_round(id, i); return; }
        self.towns[wood.1].stock[Good::Wood as usize] -= 0.45;
        if tools.0 >= 4.0 { self.towns[tools.1].stock[Good::Tools as usize] -= 0.13; } else { self.towns[ore.1].stock[Good::Ore as usize] -= 0.30; }
        if !wet && high - ground < DIG + 0.1 { self.dig(a, b, ha, hb); }
        // Where nothing could be heaped up, the rails run on piers.
        let piers = wet || high - self.map.ground(mid) > 0.32;
        for (c, _) in self.map.disc(mid, STRIP + 0.2) {
            if self.map.crop[c] != 0 { self.unplough(c); }
            if self.map.tree[c] != 0 { self.map.tree[c] = 0; self.map.tree_size[c] = 0; }
            if !self.map.is_water(c) { self.map.grass[c] = self.map.grass[c].min(70); }
            self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
        }
        self.fx.push(Fx::Rail(mid));
        let l = &mut self.rails.lines[id];
        l.laid[i] = if piers { track::PIERS } else { track::GROUND };
        l.shown = None;
        // Has it reached a town?
        for k in 1..self.rails.lines[id].stops.len() {
            let l = &self.rails.lines[id];
            if !l.stops[k].reached && l.clear(l.stops[k - 1].at as f32, l.stops[k].at as f32) { self.opened(id, k); }
        }
    }
    /// Where a state takes wood, ore and tools for its tracks from, and how much there is. Nothing if there is not enough.
    fn stuff(&self, state: Id) -> Option<[(f32, Id); 3]> {
        let s = self.states.get(state)?;
        let most = |g: Good| s.towns.iter().filter_map(|&t| self.towns.get(t).map(|x| (x.stock[g as usize], t))).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
        let all = [most(Good::Wood)?, most(Good::Ore)?, most(Good::Tools)?];
        (all[0].0 >= 6.0 && (all[2].0 >= 4.0 || all[1].0 >= 6.0)).then_some(all)
    }
    /// Digs the ground away or heaps it up along one length of track.
    fn dig(&mut self, a: Vec2, b: Vec2, ha: f32, hb: f32) {
        let d = b - a;
        for (c, _) in self.map.disc((a + b) * 0.5, 1.6) {
            let t = sat((self.map.center(c) - a).dot(d) / d.length_squared().max(1e-4));
            let off = self.map.center(c).distance(a + d * t);
            self.even_out(c, lerp(ha, hb, t), smooth(1.10, 0.60, off), DIG);
        }
    }
    /// The first train comes to a town.
    fn opened(&mut self, id: Id, k: usize) {
        let now = self.tick;
        let l = &mut self.rails.lines[id];
        for s in &mut l.stops[k - 1..=k] { s.reached = true; }
        let (a, b, state) = (l.stops[k - 1].town, l.stops[k].town, l.state);
        let pos = l.place(l.stops[k].at as f32).0;
        if l.train.is_none() { l.train = Some(Train { at: l.stops[k - 1].at as f32, speed: 0.0, back: k == l.stops.len(), next: k as u8 - 1, until: now + STAY, freight: vec![], riders: vec![], trips: 0, was: None }); }
        self.rails.opened += 1;
        let first = self.rails.opened == 1;
        let (from, to, name) = (self.town_name(a), self.town_name(b), self.state_name(state));
        self.note(pos, if first { 4 } else { 2 }, state, Fact::RailOpened { from, to, state: name, first });
        self.fx.push(Fx::Cheer(pos));
        let (x, y) = (self.towns.get(a).map_or(Id::NONE, |t| t.state), self.towns.get(b).map_or(Id::NONE, |t| t.state));
        if x != y && x.some() && y.some() { self.traded(x, y, 60.0); }
    }

    /// Looks at the whole line: what the ground, water and people have done to it, and whether its towns still stand.
    fn inspect(&mut self, id: Id) {
        // Towns that nobody lives in any more are not served.
        if let Some(k) = self.rails.lines[id].stops.iter().position(|s| self.towns.get(s.town).is_none_or(|t| t.moving || t.people.len() < 5)) { self.drop_stop(id, k); return; }
        // The rails belong to whoever holds the greatest town on them.
        let l = &self.rails.lines[id];
        if self.states.get(l.state).is_none_or(|s| !l.stops.iter().any(|x| s.towns.contains(&x.town))) {
            let owner = l.stops.iter().filter_map(|s| self.towns.get(s.town)).max_by_key(|t| t.people.len()).map_or(Id::NONE, |t| t.state);
            let l = &mut self.rails.lines[id];
            (l.state, l.shown) = (owner, None);
        }
        // Nobody leaves the rubble of a house lying on the rails.
        let rubble: Vec<Id> = self.buildings.iter().filter(|(_, b)| b.ruin > 0).filter(|(_, b)| self.off_rails(b.pos, b.kind.half() + 0.45).is_some()).map(|x| x.0).collect();
        for b in rubble { self.remove_building(b); }
        let l = &self.rails.lines[id];
        let mut bad = vec![];
        for i in 0..l.laid.len() {
            if !runs(l.laid[i]) { continue; }
            let p = l.mid(i);
            let c = self.map.cell(p);
            let (high, ground) = ((l.bed[i] + l.bed[i + 1]) * 0.5, self.map.ground(p));
            let gone = if l.laid[i] == track::GROUND { (ground - high).abs() > 0.62 } else { ground > high + 0.40 || self.map.is_water(c) && self.map.water[c] > high };
            if gone || self.map.lava[c] > 0.02 { bad.push((i, None)); } else if self.map.flood[c] > 0.45 && self.map.surface(c) > high + 0.10 { bad.push((i, Some(Peril::Flood))); }
        }
        for (i, why) in bad { self.tear_track(id, i, i + 1, why); }
        // Whoever marches through the land of an enemy pulls up the rails.
        let home = self.rails.lines[id].state;
        if self.wars.iter().any(|w| w.a == home || w.b == home) {
            let l = &self.rails.lines[id];
            let foes: Vec<Vec2> = self.parties.iter().filter(|(_, p)| matches!(p.errand, Errand::Conquer | Errand::Raid) && self.at_war(p.state, home) && !p.afloat && p.men.len() > 4).map(|(_, p)| p.pos).collect();
            let near = foes.into_iter().filter_map(|q| (0..l.laid.len()).filter(|&i| runs(l.laid[i])).map(|i| (l.mid(i).distance_squared(q), i)).min_by(|a, b| a.0.total_cmp(&b.0))).find(|x| x.0 < 9.0).map(|x| x.1);
            if let Some(i) = near && self.rng.chance(0.30) {
                let at = self.rails.lines[id].mid(i);
                self.tear_track(id, i.saturating_sub(1), i + 2, Some(Peril::War));
                self.fx.push(Fx::Crash(at, 0.4));
            }
        }
        // Once a year somebody asks for the station that has fallen down.
        if (self.tick / 16) % (YEAR / 16) == id.slot() as u64 % (YEAR / 16) { for k in 0..self.rails.lines[id].stops.len() { self.raise_house(id, k); } }
        // A lost train is replaced once the line is whole again.
        let l = &self.rails.lines[id];
        if l.train.is_none() && self.tick > l.rest + YEAR / 3 && self.knows(l.state, Tech::Railways) && let Some(k) = (1..l.stops.len()).find(|&k| l.stops[k].reached && l.clear(l.stops[k - 1].at as f32, l.stops[k].at as f32)) {
            let (at, until) = (l.stops[k - 1].at as f32, self.tick + STAY);
            self.rails.lines[id].train = Some(Train { at, speed: 0.0, back: false, next: k as u8 - 1, until, freight: vec![], riders: vec![], trips: 0, was: None });
        }
    }
    /// Something has hit the ground here.
    pub(crate) fn tear_rails(&mut self, c: usize) {
        let slot = self.map.rail[c] as usize;
        if slot == 0 { return; }
        let Some(id) = self.rails.lines.id_at(slot) else { return };
        let (p, l) = (self.map.center(c), &self.rails.lines[id]);
        let hit = |i: &usize| l.mid(*i).distance_squared(p) < 0.85;
        let Some(a) = (0..l.laid.len()).find(hit) else { return };
        let b = (0..l.laid.len()).rfind(hit).unwrap_or(a);
        // A line may pass the same place twice only at its ends, far from here, so what lies between belongs together.
        if b - a < 6 { self.tear_track(id, a, b + 1, self.peril); } else { self.tear_track(id, a, a + 1, self.peril); }
    }
    /// A whirlwind lifts a train from the rails if it passes over it.
    pub(crate) fn catch_train(&mut self, pos: Vec2, r: f32) {
        let hit: Vec<Id> = self.rails.lines.iter().filter(|(_, l)| l.train.as_ref().is_some_and(|t| l.place(t.at).0.distance_squared(pos) < r * r)).map(|x| x.0).collect();
        for id in hit { if self.rng.chance(0.06) { self.lose_train(id, self.peril); } }
    }
    /// The rails from one point to another are torn up, and a train on them is lost.
    fn tear_track(&mut self, id: Id, a: usize, b: usize, why: Option<Peril>) {
        let now = self.tick;
        let l = &mut self.rails.lines[id];
        let b = b.min(l.laid.len());
        let mut hit = false;
        for x in &mut l.laid[a..b] { if runs(*x) { *x = track::WRECK; hit = true; } }
        if !hit { return; }
        l.shown = None;
        l.rest = l.rest.max(now + YEAR / 4);
        if l.train.as_ref().is_some_and(|t| t.at + HALF > a as f32 && t.at - HALF < b as f32) { self.lose_train(id, why); }
    }
    fn lose_train(&mut self, id: Id, why: Option<Peril>) {
        let l = &mut self.rails.lines[id];
        let Some(t) = l.train.take() else { return };
        l.rest = l.rest.max(self.tick + YEAR / 4);
        let (at, on) = l.place(t.at);
        let ends = (l.stops[0].town, l.stops[l.stops.len() - 1].town);
        let state = l.state;
        self.rails.lost += 1;
        self.fx.push(Fx::Crash(at, 1.3));
        for k in [-3.4f32, 0.0, 3.4] { self.fx.push(Fx::Steam(at + on * k)); }
        // Whoever sat in it is thrown out. The harder it was hit, the fewer get up again.
        let (least, most) = match why {
            Some(Peril::Bomb | Peril::Atom | Peril::Meteor | Peril::Volcano | Peril::Beam) => (75.0, 260.0),
            Some(Peril::War | Peril::Quake | Peril::Tornado) => (35.0, 160.0),
            _ => (15.0, 120.0),
        };
        let mut dead = 0;
        for r in t.riders {
            if !self.rides(r.who) { continue; }
            let q = at + self.in_disc(1.6);
            self.step_down(r.who, if self.map.inside(q) && !self.wet(q) { q } else { at });
            let harm = self.rng.range(least, most);
            dead += self.hurt(r.who, harm, Fate::Peril(why.unwrap_or(Peril::Quake))) as u32;
        }
        let (from, to, near) = (self.town_name(ends.0), self.town_name(ends.1), self.near_name(at));
        self.note(at, if dead > 4 { 3 } else { 2 }, state, Fact::TrainLost { from, to, near, dead, peril: why });
        self.scare(at, 7.0, 90);
    }

    // ---- changes of a line -------------------------------------------------------------------------------

    /// A town is taken off the line. What lies beyond the last stop is given up.
    fn drop_stop(&mut self, id: Id, k: usize) {
        let l = &mut self.rails.lines[id];
        l.stops.remove(k);
        l.shown = None;
        if let Some(t) = &mut l.train { t.next = if t.next as usize > k { t.next - 1 } else { t.next }.min(l.stops.len().saturating_sub(1) as u8); }
        if l.stops.len() < 2 { self.give_up(id); return; }
        let (first, last) = (l.stops[0].at as usize - YARD, l.stops[l.stops.len() - 1].at as usize + YARD);
        self.cut(id, first, last);
    }
    /// Keeps the points from `a` to `b` of a line. The rest becomes a line without stops, which is taken apart.
    fn cut(&mut self, id: Id, a: usize, b: usize) {
        let l = &mut self.rails.lines[id];
        let n = l.course.len();
        if a == 0 && b + 1 >= n { return; }
        let (state, culture) = (l.state, l.culture);
        let part = |l: &Line, a: usize, b: usize| Line { state, culture, stops: vec![], course: l.course[a..=b].to_vec(), bed: l.bed[a..=b].to_vec(), laid: l.laid[a..b].to_vec(), train: None, since: 0, rest: 0, shown: None };
        let rest: Vec<Line> = [(0, a), (b, n - 1)].into_iter().filter(|r| r.1 > r.0 + 1).map(|r| part(l, r.0, r.1)).collect();
        l.course = l.course[a..=b].to_vec(); l.bed = l.bed[a..=b].to_vec(); l.laid = l.laid[a..b].to_vec();
        for s in &mut l.stops { s.at -= a as u32; }
        l.shown = None;
        let mut stranded = false;
        if let Some(t) = &mut l.train { t.at -= a as f32; t.was = None; stranded = t.at < HALF || t.at > (b - a) as f32 - HALF; }
        if stranded { self.withdraw(id); }
        for r in rest { self.rails.lines.add(r); }
        self.claim_strips();
    }
    /// The train is taken off the line, and everybody gets out.
    fn withdraw(&mut self, id: Id) {
        let l = &mut self.rails.lines[id];
        let Some(t) = l.train.take() else { return };
        let at = l.place(t.at.clamp(0.0, l.course.len() as f32 - 1.0)).0;
        for r in t.riders { if self.rides(r.who) { self.step_down(r.who, at); } }
    }
    /// A line that serves nobody any more.
    fn give_up(&mut self, id: Id) {
        self.withdraw(id);
        let l = &mut self.rails.lines[id];
        l.stops.clear();
        l.shown = None;
    }
    /// Rails are worth something: those of a line that serves nobody go one after the other.
    fn take_apart(&mut self, id: Id) {
        let l = &mut self.rails.lines[id];
        l.shown = None;
        l.course.pop(); l.bed.pop(); l.laid.pop();
        if l.course.len() < 2 { self.rails.lines.remove(id); }
        self.claim_strips();
    }
    /// A stretch that cannot be mended where it ran is led another way, or the line ends there.
    fn lead_round(&mut self, id: Id, i: usize) {
        let l = &self.rails.lines[id];
        let Some(k) = (1..l.stops.len()).find(|&k| (l.stops[k - 1].at as usize..=l.stops[k].at as usize).contains(&i)) else { self.drop_stop(id, if i < l.stops[0].at as usize { 0 } else { l.stops.len() - 1 }); return };
        let (a, b) = (l.stops[k - 1].at as usize + YARD, l.stops[k].at as usize - YARD);
        if !(a..b).contains(&i) { self.drop_stop(id, if i >= b { k } else { k - 1 }); return; }
        let (from, to) = (l.course[a], l.course[b]);
        let (out, on) = ((from - l.course[a - 1]).normalize_or(Vec2::X), (l.course[b + 1] - to).normalize_or(Vec2::X));
        let old: Vec<Vec2> = l.course[a + 2..b - 1].to_vec();
        // The old strip is out of the way while a new one is looked for.
        let slot = id.slot() as u16;
        for &p in &old { for (c, _) in self.map.disc(p, STRIP) { if self.map.rail[c] == slot { self.map.rail[c] = 0; } } }
        let found = self.course(from, out, to, on).and_then(|way| {
            let l = &self.rails.lines[id];
            let mut course = l.course[..=a].to_vec();
            course.extend(&way[1..]);
            // The bed of the yard beyond must not move.
            let mut bed = self.grade(&course, &l.bed[..=a], course.len(), f32::MIN)?;
            let (last, off) = (bed.len() - 1, l.bed[b] - bed[bed.len() - 1]);
            if off.abs() > GRADE * 6.0 { return None; }
            let long = (last - a).min(36);
            for j in 0..long { bed[last - j] += off * (1.0 - j as f32 / long as f32); }
            if !bed[a..].windows(2).all(|b| gentle(b[1] - b[0])) { return None; }
            Some((way, bed))
        });
        let Some((way, bed)) = found else {
            // No way round: two lines are left, or one, or none.
            self.claim_strips();
            self.part(id, k);
            return;
        };
        if self.rails.lines[id].train.as_ref().is_some_and(|t| t.at + HALF > a as f32 && t.at - HALF < b as f32) { self.withdraw(id); }
        let l = &mut self.rails.lines[id];
        let (new, was) = (way.len() - 1, b - a);
        l.course.splice(a..=b, way);
        l.bed.splice(a..=b, bed.into_iter().skip(a));
        l.laid.splice(a..b, std::iter::repeat_n(track::NONE, new));
        for s in &mut l.stops[k..] { s.at = (s.at as usize + new - was) as u32; }
        if let Some(t) = &mut l.train { if t.at > b as f32 { t.at += new as f32 - was as f32; } t.was = None; }
        l.shown = None;
        self.claim_strips();
    }
    /// Gives up the stretch before stop `k`: what comes after it becomes a line of its own.
    fn part(&mut self, id: Id, k: usize) {
        let l = &mut self.rails.lines[id];
        let from = l.stops[k].at as usize - YARD;
        if l.train.as_ref().is_some_and(|t| t.at > l.stops[k - 1].at as f32 + YARD as f32) { self.withdraw(id); }
        let l = &mut self.rails.lines[id];
        let tail: Vec<Stop> = l.stops.split_off(k).into_iter().map(|s| Stop { at: s.at - from as u32, ..s }).collect();
        let (course, bed, laid) = (l.course[from..].to_vec(), l.bed[from..].to_vec(), l.laid[from..].to_vec());
        let other = Line { state: l.state, culture: l.culture, stops: tail, course, bed, laid, train: None, since: l.since, rest: l.rest, shown: None };
        l.course.truncate(from + 1); l.bed.truncate(from + 1); l.laid.truncate(from);
        if let Some(t) = &mut l.train { t.next = t.next.min(l.stops.len() as u8 - 1); }
        l.shown = None;
        let (alone, single) = (l.stops.len() < 2, other.stops.len() < 2);
        let end = l.stops[l.stops.len() - 1].at as usize + YARD;
        let new = self.rails.lines.add(other);
        if alone { self.give_up(id); } else { self.cut(id, 0, end); }
        if single { self.give_up(new); }
        self.claim_strips();
    }

    // ---- trains ------------------------------------------------------------------------------------------

    fn drive(&mut self, id: Id) {
        let now = self.tick;
        let l = &mut self.rails.lines[id];
        let Some(t) = &mut l.train else { return };
        t.was = Some(t.at);
        if now < t.until { t.speed = 0.0; return; }
        t.next = t.next.min(l.stops.len() as u8 - 1);
        let (at, k, speed) = (t.at, t.next as usize, t.speed);
        let goal = l.stops[k].at as f32;
        let left = goal - at;
        if left.abs() < 0.01 { self.depart(id, k); return; }
        let free = l.free(at, goal);
        let t = l.train.as_mut().unwrap();
        t.back = left < 0.0;
        if free < left.abs() - 0.01 && speed < 0.02 && free < 1.0 {
            // The way ahead is cut: back to where it came from, or wait there for better times.
            t.until = now + 50;
            let behind = if left > 0.0 { l.stops.iter().rposition(|s| (s.at as f32) < at + 0.01) } else { l.stops.iter().position(|s| s.at as f32 > at - 0.01) };
            if let Some(j) = behind && l.clear(at, l.stops[j].at as f32) { let t = l.train.as_mut().unwrap(); (t.next, t.until) = (j as u8, now + 20); }
            return;
        }
        // As fast as it can still stop before the station, or before a gap if it is seen in time.
        let brake = (2.0 * PULL * free).sqrt();
        t.speed = (speed + PULL).min(TOP).min((brake + 0.012).max(speed - PULL * 1.6));
        if free < 0.02 && free < left.abs() - 0.01 {
            if t.speed > 0.06 { let why = self.peril; self.lose_train(id, why); } else { t.speed = 0.0; }
            return;
        }
        let there = left.abs() <= t.speed + 0.01;
        if there { (t.at, t.speed, t.until) = (goal, 0.0, now + STAY); t.trips += 1; } else { t.at += t.speed * left.signum(); }
        let riders = t.riders.clone();
        let p = l.place(l.train.as_ref().unwrap().at).0;
        for r in riders { if self.rides(r.who) { let q = &mut self.people[r.who]; (q.pos, q.prev) = (p, p); } }
        if there { self.arrive(id, k); }
    }
    /// The next stop for a train that stands at the `k`th: on in the same direction, or back from the end of the line.
    fn onward(&self, l: &Line, k: usize, back: bool) -> Option<(usize, bool)> {
        let state = |j: usize| self.towns.get(l.stops[j].town).map_or(Id::NONE, |t| t.state);
        let open = |j: usize| state(j).some() && !self.at_war(state(k), state(j)) && self.towns[l.stops[j].town].held == 0 && l.clear(l.stops[k].at as f32, l.stops[j].at as f32);
        [back, !back].into_iter().find_map(|b| { let j = if b { k.checked_sub(1)? } else { k + 1 }; (j < l.stops.len() && open(j)).then_some((j, b)) })
    }
    fn ahead(&self, l: &Line, k: usize, back: bool) -> Vec<Id> {
        let s = if back { &l.stops[..k] } else { &l.stops[k + 1..] };
        s.iter().map(|s| s.town).filter(|&t| self.towns.has(t)).collect()
    }
    /// A train has come to a platform. What is worth the most here is unloaded, and people get off.
    fn arrive(&mut self, id: Id, k: usize) {
        let l = &self.rails.lines[id];
        let Some(t) = &l.train else { return };
        let (here, pos, back) = (l.stops[k].town, l.place(l.stops[k].at as f32).0, t.back);
        if !self.towns.has(here) { return; }
        let turns = self.onward(l, k, back).is_none_or(|n| n.1 != back);
        let ahead = if turns { vec![] } else { self.ahead(l, k, back) };
        let mut full = vec![];
        for f in t.freight.clone() {
            let g = f.good as usize;
            let now = self.price(&self.towns[here], g);
            let later = ahead.iter().map(|&t| self.price(&self.towns[t], g)).fold(0.0, f32::max);
            if f.from != here && later > now * 1.05 { full.push(f); continue; }
            let pay = now * f.n * 0.5;
            let u = &mut self.towns[here];
            u.stock[g] += f.n;
            if g == 0 { u.food_in[0] += f.n; }
            self.rails.hauled += f.n;
            if f.from == here { continue; }
            self.towns[here].wealth -= pay * 0.5;
            if let Some(o) = self.towns.get_mut(f.from) { o.wealth += pay; }
            self.tally.trades += 1;
            let (a, b) = (self.towns.get(f.from).map_or(Id::NONE, |t| t.state), self.towns[here].state);
            if a.some() && a != b { self.traded(a, b, pay); }
            self.fx.push(Fx::Coin(pos));
        }
        self.rails.lines[id].train.as_mut().unwrap().freight = full;
        // Those who wanted to come here get off, and so does everybody who would only be carried back again.
        let riders = std::mem::take(&mut self.rails.lines[id].train.as_mut().unwrap().riders);
        let (off, stay): (Vec<Rider>, Vec<Rider>) = riders.into_iter().filter(|r| self.rides(r.who)).partition(|r| r.to == here || !ahead.contains(&r.to));
        self.rails.lines[id].train.as_mut().unwrap().riders = stay;
        for (i, r) in off.into_iter().enumerate() {
            let q = self.platform(id, k, i);
            self.step_down(r.who, q);
            self.rails.rode += 1;
            let p = &mut self.people[r.who];
            p.until = self.tick + 8 + i as u64 * 6;
            if p.party.none() { (p.plan, p.stage, p.goal) = (Plan::Ride, if p.town == here { ride::HOMEWARD } else { ride::GUEST }, here); }
        }
    }
    /// It is time to go on: the waggons are loaded with what is wanted farther on, and whoever waits gets in.
    fn depart(&mut self, id: Id, k: usize) {
        let now = self.tick;
        let l = &self.rails.lines[id];
        let t = l.train.as_ref().unwrap();
        let here = l.stops[k].town;
        let Some((j, back)) = self.onward(l, k, t.back).filter(|_| self.towns.has(here)) else { self.rails.lines[id].train.as_mut().unwrap().until = now + 40; return };
        let ahead = self.ahead(l, k, back);
        let mut full = t.freight.clone();
        while full.len() < WAGGONS {
            let u = &self.towns[here];
            let mut best = (0.25, 0usize, 0.0f32);
            for g in 0..GOODS {
                if full.iter().filter(|f| f.good as usize == g).count() >= 2 { continue; }
                let spare = u.stock[g] - u.people.len() as f32 * KEEP[g] * 1.05;
                if spare < 9.0 { continue; }
                let own = self.price(u, g);
                let gain = (ahead.iter().map(|&t| self.price(&self.towns[t], g)).fold(0.0, f32::max) - own) / own.max(0.2);
                if gain > best.0 { best = (gain, g, spare.min(WAGGON * if g == 0 { 1.8 } else { 1.0 })); }
            }
            let (_, g, n) = best;
            if n <= 0.0 { break; }
            self.towns[here].stock[g] -= n;
            full.push(Freight { good: Good::ALL[g], n, from: here });
        }
        let mut riders = t_riders(&self.rails.lines[id]);
        let (at, side) = { let s = &self.rails.lines[id].stops[k]; (s.at as f32, s.side) };
        let (mid, on) = self.rails.lines[id].place(at);
        for (s, _) in self.crowd.near(mid + on.perp() * side * 0.8, YARD as f32) {
            if riders.len() >= SEATS { break; }
            let Some(who) = self.people.id_at(s as usize) else { continue };
            let p = &self.people[who];
            if p.plan != Plan::Ride || p.party.some() || p.inside { continue; }
            let to = match p.stage {
                ride::WAIT if p.town == here => ahead[self.rng.below(ahead.len())],
                ride::WAIT_BACK if ahead.contains(&p.town) => p.town,
                _ => continue,
            };
            let p = &mut self.people[who];
            (p.stage, p.inside, p.goal, p.until, p.pos, p.prev) = (if p.stage == ride::WAIT { ride::ABOARD } else { ride::HOMEWARD }, true, Id::NONE, now + YEAR, mid, mid);
            p.path.clear();
            riders.push(Rider { who, to });
        }
        let t = self.rails.lines[id].train.as_mut().unwrap();
        (t.freight, t.riders, t.next, t.back) = (full, riders, j as u8, back);
    }

    // ---- passengers --------------------------------------------------------------------------------------

    /// Whether somebody really sits in a train. A ruler or a war may have called them away.
    pub(crate) fn rides(&self, id: Id) -> bool { self.people.get(id).is_some_and(|p| p.inside && p.plan == Plan::Ride && matches!(p.stage, ride::ABOARD | ride::HOMEWARD)) }
    pub(crate) fn step_down(&mut self, id: Id, at: Vec2) {
        let now = self.tick;
        let Some(p) = self.people.get_mut(id) else { return };
        (p.pos, p.prev, p.seen, p.inside, p.plan, p.stage, p.goal, p.act, p.until) = (at, at, Vec2::ZERO, false, Plan::None, 0, Id::NONE, Act::Stand, now + 10);
        p.path.clear();
    }
    /// A place on the platform, for the `i`th of those who stand there.
    fn platform(&self, id: Id, k: usize, i: usize) -> Vec2 {
        let l = &self.rails.lines[id];
        let s = &l.stops[k];
        let (at, on) = l.place(s.at as f32 + (i % 7) as f32 * 0.55 - 1.65);
        at + on.perp() * s.side * (0.62 + 0.16 * (i / 7) as f32)
    }
    /// Somebody with time to spare takes a train to see another town. Who has no roof at home may stay there.
    pub(crate) fn go_by_rail(&mut self, id: Id, town: Id) -> bool { self.walk_to_train(id, town, ride::OUT) }
    fn walk_to_train(&mut self, id: Id, town: Id, stage: u8) -> bool {
        let stop = self.rails.lines.iter().filter(|(_, l)| l.train.is_some()).find_map(|(i, l)| Some((i, l.stops.iter().position(|s| s.town == town && s.reached)?)));
        let Some((line, k)) = stop else { return false };
        let i = self.rng.below(14);
        let p = self.platform(line, k, i);
        let c = self.map.cell(p);
        self.go(id, c, Plan::Ride, stage)
    }
    /// What comes next for somebody who takes the train.
    pub(crate) fn ride_on(&mut self, id: Id, here: bool) {
        let now = self.tick;
        let (stage, goal, inside) = { let p = &self.people[id]; (p.stage, p.goal, p.inside) };
        match stage {
            ride::OUT | ride::BACK | ride::AIR if here => {
                let p = &mut self.people[id];
                (p.stage, p.until, p.act) = (stage + 1, now + YEAR * 3 / 4, Act::Stand);
            }
            // The seat is theirs until the train arrives, or the airship. Only if there is none any more do they have to walk.
            ride::ABOARD | ride::HOMEWARD if inside => if self.rails.lines.iter().any(|(_, l)| l.train.as_ref().is_some_and(|t| t.riders.iter().any(|r| r.who == id))) || self.fleet.ships.iter().any(|(_, a)| a.riders.contains(&id)) { self.people[id].until = now + YEAR; } else { let at = self.people[id].pos; self.step_down(id, at); }
            ride::GUEST if self.towns.has(goal) => {
                let home = self.people[id].town;
                // Whoever has found a better place stays there.
                if self.people[id].home.none() && self.free_rooms(goal) > 6 && self.towns.get(home).is_none_or(|h| h.hunger + 0.02 >= self.towns[goal].hunger) { self.move_in(id, goal); self.people[id].plan = Plan::None; self.people[id].stage = 0; return; }
                let heart = self.square(goal);
                let q = heart + self.in_disc(3.0);
                let c = self.dry(q, heart);
                if self.go(id, c, Plan::Ride, ride::LOOK) { self.people[id].goal = goal; }
            }
            ride::LOOK => { let n = 120 + self.rng.below(160) as u64; let p = &mut self.people[id]; (p.stage, p.until, p.act) = (ride::CHAT, now + n, Act::Talk); }
            ride::CHAT if self.towns.has(goal) => { if !self.walk_to_train(id, goal, ride::BACK) { let p = &mut self.people[id]; (p.plan, p.stage) = (Plan::None, 0); } }
            _ => { let p = &mut self.people[id]; (p.plan, p.stage, p.goal, p.until) = (Plan::None, 0, Id::NONE, now + 5); p.path.clear(); }
        }
    }

    // ---- pictures ----------------------------------------------------------------------------------------

    pub(crate) fn show_rails(&mut self, tracks: &mut Vec<Arc<Track>>, trains: &mut Vec<TrainView>) {
        tracks.clear();
        trains.clear();
        for s in 1..self.rails.lines.slots() {
            let Some(id) = self.rails.lines.id_at(s) else { continue };
            let l = &mut self.rails.lines[id];
            if l.course.len() < 2 { continue; }
            let (hue, wired) = self.states.get(l.state).map_or((255, false), |s| (s.hue, s.known.has(Tech::Telegraph)));
            if l.shown.as_ref().is_some_and(|t| t.hue != hue || t.wired != wired) { l.shown = None; }
            let serial = self.tick << 12 | s as u64;
            let track = l.shown.get_or_insert_with(|| Arc::new(Track { id, serial, culture: l.culture, hue, course: l.course.clone(), bed: l.bed.clone(), laid: l.laid.clone(), stops: l.stops.iter().map(|s| (s.at, s.side)).collect(), wired })).clone();
            if let Some(t) = &l.train {
                let mut load = [0; WAGGONS];
                for (to, f) in load.iter_mut().zip(&t.freight) { *to = f.good as u8 + 1; }
                let town = |j: usize| l.stops.get(j).map_or(Id::NONE, |s| s.town);
                let from = if t.back { town(t.next as usize + 1) } else { town((t.next as usize).wrapping_sub(1)) };
                trains.push(TrainView { line: id, track: tracks.len() as u16, at: t.at, prev: t.was.unwrap_or(t.at), back: t.back, speed: t.speed, stands: self.tick < t.until, load, riders: t.riders.len() as u8, hue, culture: l.culture, from, to: town(t.next as usize), pos: l.place(t.at).0 });
            }
            tracks.push(track);
        }
    }
}
fn t_riders(l: &Line) -> Vec<Rider> { l.train.as_ref().map_or(vec![], |t| t.riders.clone()) }
