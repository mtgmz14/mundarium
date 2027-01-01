//! Airships, the last of the great inventions. They fly in a straight line over seas and mountains, carry wares and people who
//! look for a new home, and in a war they drop bombs. Filled with gas, they burn and fall when lightning, a whirlwind, a blast
//! or a lucky shot reaches them.
use crate::chronicle::{Cause, Fact, Fate, Peril};
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::rail::{Freight, angle, ride, turned};
use crate::town::KEEP;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Cells a tick at full speed, and how quickly it gathers speed.
const SPEED: f32 = 0.30;
const PUSH: f32 = 0.0035;
/// How deep the lowest part of its gondola hangs below the middle of its hull.
pub const KEEL: f32 = 1.72;
/// Height of its middle above the ground: on the trestles where it is built, at a mooring, and on the way.
pub const STOCKS: f32 = 2.35;
pub const LOW: f32 = 3.1;
pub const CRUISE: f32 = 7.0;
/// Those that fly west keep so much higher than those that fly east, or they would meet head-on.
const LANE: f32 = 2.8;
/// It climbs no steeper than this, so it begins to rise long before a mountain, which it sees from so far.
const CLIMB: f32 = 0.17;
const SIGHT: f32 = 140.0;
/// Half of its length.
pub const HULL: f32 = 3.9;
/// Ticks at a mooring, and how long it takes to fill a new one with gas.
const STAY: u64 = 260;
pub const FILL: u64 = 900;
const SEATS: usize = 8;
const HOLD: f32 = 34.0;
const NEAR: f32 = 26.0;
const FAR: f32 = 340.0;
pub const BOMBS: u8 = 6;
/// So many ticks a bomb falls, and so many pass between two of them.
const FALL: u64 = 5;
const APART: u64 = 13;
/// So long it takes until the last beam of a wreck has been carried off.
pub const REMAINS: u64 = 1500;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Airship {
    /// It is called after somebody, as ships are.
    pub name: String,
    pub state: Id,
    pub culture: Culture,
    /// The town that built it, the one where it hangs or comes from, and the one it is bound for, if it is on its way.
    pub home: Id,
    pub from: Id,
    pub to: Id,
    /// Where it hangs, or will.
    pub berth: Vec2,
    pub pos: Vec2,
    pub dir: Vec2,
    /// Height of its middle above the sea.
    pub high: f32,
    pub speed: f32,
    pub since: u64,
    /// It stays at its mooring until then; over an enemy the next bomb falls then.
    pub until: u64,
    /// No other raid before this tick.
    pub rest: u64,
    pub freight: Vec<Freight>,
    pub riders: Vec<Id>,
    pub trips: u32,
    pub bombs: u8,
    /// Where one of them comes down, and when.
    pub drop: Option<(Vec2, u64)>,
    /// Whom and what its bombs have cost so far.
    pub toll: (u32, u32),
    /// What set it on fire, and how fast it sinks.
    pub down: Option<Peril>,
    pub sink: f32,
    /// Place, direction and height one tick before, for the picture.
    #[serde(skip)]
    pub was: Option<(Vec2, Vec2, f32)>,
}
impl Airship {
    /// On its way to an enemy, or above one.
    pub fn armed(&self) -> bool { self.bombs > 0 || self.drop.is_some() }
    /// How far it has been built and filled.
    pub fn full(&self, now: u64) -> f32 { sat((now - self.since) as f32 / FILL as f32) }
}
/// The bare frame of a ship that burnt and fell.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wreck { pub pos: Vec2, pub dir: Vec2, pub hue: u8, pub since: u64 }
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Fleet {
    pub ships: Pool<Airship>,
    /// Ships that have flown, burnt, and raids and settlers since the world began.
    pub flown: u32, pub lost: u32, pub raids: u32, pub settled: u32,
    pub wrecks: Vec<Wreck>,
}

#[derive(Clone, Copy, Debug)]
pub struct WreckView { pub pos: Vec2, pub dir: Vec2, pub hue: u8, /** Ticks since it fell. */ pub age: f32, /** How much of it has not been carried off yet. */ pub left: f32 }

#[derive(Clone, Copy, Debug)]
pub struct AirView {
    pub id: Id, pub state: Id, pub hue: u8, pub culture: Culture, pub from: Id, pub to: Id,
    pub pos: Vec2, pub prev: Vec2, pub dir: Vec2, pub was: Vec2, pub high: f32, pub low: f32,
    pub speed: f32, /** How far it has been filled. */ pub full: f32, pub moored: bool, /** It hangs still, on ropes that are tied down. */ pub tied: bool, pub down: bool, pub raids: bool, pub riders: u8,
}

/// How high what people build rises above the ground, spires and all. No ship may touch it.
pub fn roof(k: Kind) -> f32 {
    match k {
        Kind::Wonder => 6.6, Kind::Hall => 4.7, Kind::School | Kind::Shrine => 3.3,
        Kind::House | Kind::Smithy | Kind::Craft | Kind::Barracks | Kind::Mill | Kind::Tower | Kind::Factory => 2.9, _ => 2.2,
    }
}
/// Places on the ground below a hull, from side to side.
fn below(at: Vec2, dir: Vec2) -> impl Iterator<Item = Vec2> { (-4..=4).flat_map(move |x| [-1.0f32, 0.0, 1.0].map(|z| at + dir * x as f32 + dir.perp() * z)) }
/// Seven places along a hull.
fn hull(at: Vec2, dir: Vec2) -> impl Iterator<Item = Vec2> { (-3..=3).map(move |k| at + dir * (k as f32 * 1.1)) }

impl World {
    pub(crate) fn air_step(&mut self) {
        for s in 1..self.fleet.ships.slots() { if let Some(id) = self.fleet.ships.id_at(s) { self.fly(id); } }
        if self.tick.is_multiple_of(20) && !self.fleet.wrecks.is_empty() {
            let (now, map, buildings) = (self.tick, &self.map, &self.buildings);
            // Whoever builds on the spot clears it away, and what the water covers is gone.
            self.fleet.wrecks.retain(|w| now - w.since < REMAINS && !hull(w.pos, w.dir).any(|p| { let c = map.cell(p); map.rail[c] != 0 || map.is_water(c) || buildings.id_at(map.occ[c] as usize).is_some_and(|b| buildings[b].since > w.since) }));
        }
    }

    // ---- building and moorings ---------------------------------------------------------------------------

    /// A state that knows how builds one for its greatest town, and more as it grows.
    pub(crate) fn plan_air(&mut self, id: Id) {
        let s = &self.states[id];
        if !s.known.has(Tech::Airships) || s.weariness > 0.6 || !self.rng.chance(0.05) { return; }
        let s = &self.states[id];
        let own = self.fleet.ships.iter().filter(|(_, a)| a.state == id).count();
        if own >= (1 + s.people as usize / 1300).min(3) { return; }
        let rich = |t: &Town| t.people.len() >= 70 && !t.moving && t.stock[Good::Wood as usize] > 34.0 && t.stock[Good::Tools as usize] > 9.0 && t.stock[Good::Wares as usize] > 14.0;
        let mut towns: Vec<Id> = s.towns.iter().copied().filter(|&t| self.towns.get(t).is_some_and(rich)).collect();
        towns.sort_by_key(|&t| (std::cmp::Reverse(self.towns[t].people.len()), t));
        // Not every town has a dry and open place that is long enough.
        let Some(town) = towns.into_iter().take(3).find(|&t| self.build_airship(t).is_some()) else { return };
        let t = &mut self.towns[town];
        for (g, n) in [(Good::Wood, 24.0), (Good::Tools, 6.0), (Good::Wares, 10.0)] { t.stock[g as usize] -= n; }
    }
    /// Begins an airship in a town, if there is room for one.
    pub fn build_airship(&mut self, town: Id) -> Option<Id> {
        let berth = self.mooring(town, true)?;
        let id = self.towns[town].state;
        let culture = self.states.get(id)?.culture;
        let high = self.map.surface(self.map.cell(berth)) + STOCKS;
        let dir = self.lie(berth).1 * if self.rng.chance(0.5) { 1.0 } else { -1.0 };
        self.clear_mooring(town, berth);
        let name = culture.person_name(self.rng.next() as u32, true);
        self.fx.push(Fx::Built(berth, 1.6));
        Some(self.fleet.ships.add(Airship {
            name, state: id, culture, home: town, from: town, to: Id::NONE, berth, pos: berth, dir, high, speed: 0.0, since: self.tick, until: self.tick + FILL, rest: self.tick,
            freight: vec![], riders: vec![], trips: 0, bombs: 0, drop: None, toll: (0, 0), down: None, sink: 0.0, was: None,
        }))
    }
    /// How well an airship would lie here on its ropes, and which way: nothing built under its hull, no peg in the water, none far
    /// above another.
    fn lie(&self, p: Vec2) -> (f32, Vec2) {
        let ground = |q: Vec2| self.map.surface(self.map.cell(q));
        let here = ground(p);
        (0..8).map(|k| {
            let d = { let a = k as f32 * std::f32::consts::PI / 8.0; vec2(m::cos(a), m::sin(a)) };
            let cost: f32 = [(5.0f32, 1.05f32), (5.0, -1.05), (-4.7, 1.05), (-4.7, -1.05)].into_iter().map(|(x, z)| {
                let q = p + d * x + d.perp() * z;
                if !self.map.inside(q) { return 3.0; }
                let c = self.map.cell(q);
                (if self.map.depth(c) > 0.05 { 1.3 } else { 0.0 }) + (if self.map.occ[c] != 0 { 0.9 } else { 0.0 }) + ((ground(q) - here).abs() - 0.3).clamp(0.0, 3.0) * 0.7
            }).sum();
            // The hull hangs lower than most roofs.
            let under = below(p, d).filter(|&q| !self.map.inside(q) || { let c = self.map.cell(q); self.map.occ[c] != 0 || self.map.rail[c] != 0 || ground(q) > here + 1.2 }).count();
            let wet = below(p, d).filter(|&q| self.map.inside(q) && self.map.depth(self.map.cell(q)) > 0.05).count();
            (cost + under as f32 * 0.8 + wet as f32 * 0.12, d)
        }).fold((f32::MAX, Vec2::X), |a, b| if b.0 < a.0 - 1e-4 { b } else { a })
    }
    /// Whether trestles can stand here for a new ship: the whole ground below it is dry, free and nearly level.
    fn site(&self, p: Vec2) -> bool {
        let ground = |q: Vec2| self.map.surface(self.map.cell(q));
        below(p, self.lie(p).1).all(|q| self.map.inside(q) && { let c = self.map.cell(q); self.map.depth(c) < 0.03 && self.map.occ[c] == 0 && self.map.rail[c] == 0 && (ground(q) - ground(p)).abs() < 1.0 })
    }
    /// The people of a town make room for a ship: no trees below it, and firm ground where it is loaded.
    fn clear_mooring(&mut self, town: Id, berth: Vec2) {
        let d = self.lie(berth).1;
        for (c, _) in self.map.disc(berth, HULL + 0.8) {
            let v = self.map.center(c) - berth;
            let (along, aside) = (v.dot(d).abs(), v.dot(d.perp()).abs());
            if aside > 1.5 || self.map.is_water(c) { continue; }
            if self.map.tree[c] != 0 {
                (self.map.tree[c], self.map.tree_size[c]) = (0, 0);
                self.map.mark(c, DIRTY_TREES);
                if let Some(t) = self.towns.get_mut(town) { t.stock[Good::Wood as usize] += 1.0; }
            }
            if along < 2.4 && self.map.occ[c] == 0 && self.map.crop[c] == 0 && self.map.road[c] == 0 && self.map.wear[c] < 130 { self.map.wear[c] = 130; self.map.mark(c, DIRTY_GROUND); }
        }
    }
    /// An open place in a town where an airship can hang low: away from towers, great works and other ships. One that is `new`
    /// needs firm ground below it.
    fn mooring(&self, town: Id, new: bool) -> Option<Vec2> {
        let t = self.towns.get(town)?;
        let tall = |k: Kind| match k { Kind::Wonder => 9.0, Kind::Hall | Kind::Tower | Kind::Mill | Kind::Factory | Kind::Shrine | Kind::Monument => 2.4, Kind::Gate | Kind::Granary => 1.2, _ => 0.3 };
        let houses: Vec<(Vec2, f32)> = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).map(|b| (b.pos, tall(b.kind))).collect();
        let cost = |p: Vec2| houses.iter().map(|h| h.1 * smooth(5.5, 1.0, h.0.distance(p))).sum::<f32>() + self.fleet.ships.iter().filter(|(_, a)| a.berth.distance(p) < 9.0).count() as f32 * 5.0 + p.distance(t.pos) * 0.03
            + self.lie(p).0 + self.map.disc(p, 2.6).into_iter().map(|(c, _)| if self.map.fire[c] != 0 { 1.0 } else if self.map.tree[c] != 0 { 0.06 } else if self.map.crop[c] != 0 { 0.05 } else { 0.0 }).sum::<f32>();
        // Nobody rows out to it, or climbs over a mountain.
        let land = self.land[self.map.cell(t.pos)];
        let open = |p: Vec2| p.x > 6.0 && p.y > 6.0 && p.x < self.map.w as f32 - 6.0 && p.y < self.map.h as f32 - 6.0 && { let c = self.map.cell(p); !self.map.is_water(c) && self.map.occ[c] == 0 && self.map.rail[c] == 0 && self.land[c] == land };
        (0..96).map(|k| { let a = (town.slot() + k) as f32 * 2.399; t.pos + vec2(m::cos(a), m::sin(a)) * t.radius.max(4.0) * (0.22 + 0.0145 * k as f32) }).filter(|&p| open(p) && (!new || self.site(p)))
            .map(|p| (cost(p), p)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    // ---- flying ------------------------------------------------------------------------------------------

    fn fly(&mut self, id: Id) {
        let now = self.tick;
        let a = &mut self.fleet.ships[id];
        a.was = Some((a.pos, a.dir, a.high));
        if let Some((p, _)) = a.drop.filter(|d| now >= d.1) {
            a.drop = None;
            self.burst(id, p);
            if self.fleet.ships[id].bombs == 0 { self.raid_over(id); }
        }
        let a = &self.fleet.ships[id];
        if a.down.is_some() { self.sink_down(id); return; }
        // A state may fall, or lose the town where the ship hangs. It belongs to the new masters then.
        let taken = a.to.none() && self.towns.get(a.from).is_some_and(|t| t.state != a.state && self.at_war(t.state, a.state));
        if taken || !self.states.has(a.state) {
            let (home, pos) = (if taken { a.from } else { a.home }, a.pos);
            let heir = self.towns.get(home).map(|t| t.state).filter(|&s| self.states.has(s)).or_else(|| self.nearest_town(pos, 1e9).map(|t| self.towns[t].state));
            let Some(heir) = heir else { return };
            self.fleet.ships[id].state = heir;
        }
        let a = &self.fleet.ships[id];
        if a.to.none() {
            // A new one lies on its trestles until it is nearly full, then it rises to the end of its ropes. The land below it may
            // rise and sink as well.
            let full = a.full(now);
            let want = self.map.surface(self.map.cell(a.pos)) + lerp(STOCKS, LOW, smooth(0.90, 1.0, full));
            // It is turned on its ropes until every peg stands well.
            let lie = self.lie(a.pos).1;
            let low = a.high < want + 1.5;
            let a = &mut self.fleet.ships[id];
            a.high += (want - a.high).clamp(-0.03, 0.05);
            if full >= 1.0 { a.dir = turned(a.dir, angle(a.dir, if a.dir.dot(lie) < 0.0 { -lie } else { lie }).clamp(-0.014, 0.014)); }
            // Gas burns well. A fire in the houses beside it is enough.
            if low && now % 10 == id.slot() as u64 % 10 {
                let p = a.pos;
                if self.map.disc(p, 2.4).into_iter().any(|(c, _)| self.map.fire[c] != 0) && self.rng.chance(0.2) { self.set_alight(id, Peril::Fire); return; }
            }
            if now == a.until.saturating_sub(STAY - 20) { self.call_aboard(id); }
            if now >= self.fleet.ships[id].until { self.set_out(id); }
            return;
        }
        if !self.towns.has(a.to) { self.turn_back(id); if self.fleet.ships[id].to.none() { return; } }
        if self.fleet.ships[id].armed() { self.bomb_on(id); if self.fleet.ships[id].down.is_some() || self.fleet.ships[id].to.none() { return; } }
        // While it was on its way, a wall may have been begun where it was to moor, or a river may have come there.
        let (to, c) = { let a = &self.fleet.ships[id]; (a.to, self.map.cell(a.berth)) };
        if !self.fleet.ships[id].armed() && (self.map.occ[c] != 0 || self.map.rail[c] != 0 || self.map.is_water(c)) && let Some(p) = self.mooring(to, false) {
            self.clear_mooring(to, p);
            self.fleet.ships[id].berth = p;
        }
        let a = &self.fleet.ships[id];
        let raids = a.armed();
        let aim = a.berth - a.pos;
        let far = aim.length();
        if far < 0.3 { self.moor(id); return; }
        let want = aim / far;
        // Low over its goal, high over everything else, and in good time over whatever stands in the way.
        let over = if raids { CRUISE - 1.2 } else { lerp(LOW, CRUISE + if want.x < 0.0 { LANE } else { 0.0 }, smooth(2.0, 24.0, far)) };
        let clear = |p: Vec2| {
            let c = self.map.cell(p);
            let built = if self.map.occ[c] == 0 { None } else { self.buildings.at(self.map.occ[c] as usize) };
            self.map.surface(c) + built.map_or(0.0, |b| roof(b.kind) + KEEL + 0.4).max(over.min(4.6))
        };
        let here = self.map.surface(self.map.cell(a.pos));
        // The hull is long and wide.
        let near = (-2..=5).flat_map(|x| [-1.1f32, 0.0, 1.1].map(|z| (x, z))).map(|(x, z)| clear(a.pos + a.dir * x as f32 * 1.5 + a.dir.perp() * z)).fold(f32::MIN, f32::max);
        let mut need = near.max(here + over);
        for k in 1..=(far.min(SIGHT) / 2.0) as usize { let s = k as f32 * 2.0; need = need.max(clear(a.pos + want * s) - s * CLIMB); }
        // Close by it looks out over its whole width and at every cell, or it would see the corner of a hall too late.
        for s in 1..=far.min(28.0) as usize { for z in [-1.1f32, 1.1] { let s = s as f32; need = need.max(clear(a.pos + want * s + want.perp() * z) - s * CLIMB); } }
        // Land that has just been raised below it, or a mountain that began to grow, is left behind faster.
        let high = a.high + (need - a.high).clamp(-0.032, if a.high < here + 1.9 { 0.20 } else { 0.055 });
        // It does not move before it is clear of the roofs beside it, and waits until it is high enough for what lies ahead.
        let free = smooth(LOW - 0.5, LOW + 1.6, high - here).max(if far < 26.0 { 1.0 } else { 0.10 }) * smooth(2.6, 0.4, need - high).max(0.06) * smooth(0.8, 0.1, near - high);
        let dir = turned(a.dir, angle(a.dir, want).clamp(-0.024, 0.024));
        let top = SPEED * smooth(-3.0, 15.0, far).max(0.10) * smooth(-0.4, 0.95, dir.dot(want)).max(0.12) * free;
        let speed = a.speed + (top - a.speed).clamp(-PUSH * 2.0, PUSH);
        // At the end it is pulled in by its ropes.
        let way = if far < 5.0 { want } else { dir };
        let a = &mut self.fleet.ships[id];
        (a.high, a.dir, a.speed) = (high, dir, speed);
        a.pos += way * speed.min(far);
        // Whoever is aboard is where the ship is.
        let (p, riders) = (a.pos, std::mem::take(&mut a.riders));
        for &r in &riders { if self.rides(r) { let q = &mut self.people[r]; (q.pos, q.prev) = (p, p); } }
        self.fleet.ships[id].riders = riders;
    }
    /// Bad weather on the way out or at the other end: better to wait.
    fn stormy(&self, p: Vec2) -> bool { self.clouds.iter().any(|c| c.kind == Sky::Storm && c.pos.distance(p) < c.r + 14.0) || self.hazards.iter().any(|h| matches!(h, Hazard::Tornado { pos, .. } if pos.distance(p) < 40.0)) }
    fn set_out(&mut self, id: Id) {
        let now = self.tick;
        let a = &self.fleet.ships[id];
        if self.stormy(a.pos) { self.fleet.ships[id].until = now + 80; return; }
        if let Some((town, over)) = self.target_of(id) {
            let a = &mut self.fleet.ships[id];
            (a.to, a.berth, a.bombs, a.drop, a.toll, a.until, a.rest) = (town, over, BOMBS, None, (0, 0), now, now + YEAR * 2);
        } else {
            let Some(to) = self.course_of(id) else { self.fleet.ships[id].until = now + 300; return };
            let Some(berth) = self.mooring(to, false).filter(|&p| !self.stormy(p)) else { self.fleet.ships[id].until = now + 120; return };
            self.load(id, to);
            self.clear_mooring(to, berth);
            let a = &mut self.fleet.ships[id];
            (a.to, a.berth, a.bombs) = (to, berth, 0);
        }
        let a = &mut self.fleet.ships[id];
        a.trips += 1;
        if a.trips > 1 { return; }
        let (pos, state, from, to, name) = (a.pos, a.state, a.from, a.to, a.name.clone());
        let first = self.fleet.flown == 0;
        self.fleet.flown += 1;
        let (of, from, to) = (self.state_name(state), self.town_name(from), self.town_name(to));
        self.fx.push(Fx::Cheer(pos));
        self.note(pos, if first { 4 } else { 2 }, state, Fact::AirshipFlew { state: of, name, from, to, first });
    }
    /// Where it pays to fly: goods that are dear there, and far shores rather than the next village.
    fn course_of(&self, id: Id) -> Option<Id> {
        let a = &self.fleet.ships[id];
        let Some(t) = self.towns.get(a.from) else { return self.nearest_own(id) };
        let s = self.states.get(a.state)?;
        let friend = |x: Id| x == a.state || s.relations.iter().any(|r| r.with == x && matches!(r.pact, Pact::Trade | Pact::Ally));
        let land = self.land[self.map.cell(t.pos)];
        self.towns.iter().filter(|(i, u)| *i != a.from && !u.moving && u.people.len() >= 14 && friend(u.state)).filter_map(|(i, u)| {
            let d = u.pos.distance(t.pos);
            if !(NEAR..FAR).contains(&d) { return None; }
            let gain = (0..GOODS).map(|g| (self.price(u, g) - self.price(t, g)) * (t.stock[g] - t.people.len() as f32 * KEEP[g] * 1.05).clamp(0.0, HOLD)).fold(0.0, f32::max);
            let luck = hash01(i.slot() as i32, a.trips as i32, id.0);
            Some(((gain / 30.0).min(2.0) + if self.land[self.map.cell(u.pos)] != land { 1.0 } else { 0.0 } + smooth(30.0, 160.0, d) + luck * 1.8, i))
        }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
    }
    fn nearest_own(&self, id: Id) -> Option<Id> {
        let a = &self.fleet.ships[id];
        let of = |own: bool| self.towns.iter().filter(|(_, t)| !t.moving && t.people.len() > 5 && (!own || t.state == a.state)).min_by(|x, y| x.1.pos.distance_squared(a.pos).total_cmp(&y.1.pos.distance_squared(a.pos)).then(x.0.cmp(&y.0))).map(|x| x.0);
        of(true).or_else(|| of(false))
    }
    /// The town it was bound for is gone, or its errand is done: to the nearest town of its own people.
    fn turn_back(&mut self, id: Id) {
        let to = self.nearest_own(id);
        let berth = to.and_then(|t| self.mooring(t, false));
        if let (Some(t), Some(p)) = (to, berth) { self.clear_mooring(t, p); }
        let a = &mut self.fleet.ships[id];
        (a.bombs, a.drop) = (0, None);
        match (to, berth) { (Some(to), Some(berth)) => (a.to, a.berth) = (to, berth), _ => { a.to = Id::NONE; a.speed = 0.0; a.until = self.tick + 400; } }
    }
    fn load(&mut self, id: Id, to: Id) {
        let from = self.fleet.ships[id].from;
        let mut full: Vec<Freight> = vec![];
        if self.towns.has(from) {
            for _ in 0..2 {
                let (t, u) = (&self.towns[from], &self.towns[to]);
                let best = (0..GOODS).filter(|&g| full.iter().all(|f| f.good as usize != g)).filter_map(|g| {
                    let spare = (t.stock[g] - t.people.len() as f32 * KEEP[g] * 1.05).min(if g == 0 { HOLD * 1.6 } else { HOLD });
                    let gain = (self.price(u, g) - self.price(t, g)) * spare;
                    (spare > 5.0 && gain > 1.0).then_some((gain, g, spare))
                }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
                let Some((_, g, n)) = best else { break };
                self.towns[from].stock[g] -= n;
                full.push(Freight { good: Good::ALL[g], n, from });
            }
        }
        let berth = self.fleet.ships[id].pos;
        let mut riders = std::mem::take(&mut self.fleet.ships[id].riders);
        let rooms = self.free_rooms(to).max(0) as usize;
        for (s, _) in self.crowd.near(berth, 3.0) {
            if riders.len() >= SEATS.min(rooms) { break; }
            let Some(who) = self.people.id_at(s as usize) else { continue };
            let p = &mut self.people[who];
            if p.plan != Plan::Ride || p.stage != ride::WAIT_AIR || p.party.some() || p.inside { continue; }
            (p.stage, p.inside, p.goal, p.until, p.pos, p.prev) = (ride::ABOARD, true, Id::NONE, self.tick + YEAR, berth, berth);
            p.path.clear();
            riders.push(who);
        }
        let a = &mut self.fleet.ships[id];
        (a.freight, a.riders) = (full, riders);
    }
    /// Whoever has neither a roof nor a family here may try their luck elsewhere, and a few of the young come along.
    fn call_aboard(&mut self, id: Id) {
        let a = &self.fleet.ships[id];
        let (town, berth) = (a.from, a.berth);
        let Some(t) = self.towns.get(town) else { return };
        let now = self.tick;
        let free = |p: &Person| p.party.none() && p.spouse.none() && !p.favourite && (16.0..46.0).contains(&p.age(now)) && !matches!(p.job, Job::Leader | Job::Soldier) && matches!(p.plan, Plan::None | Plan::Stroll | Plan::Work | Plan::Meet | Plan::Pray) && p.sick == 0;
        let list: Vec<(Id, bool)> = t.people.iter().filter_map(|&i| self.people.get(i).filter(|p| free(p)).map(|p| (i, p.home.none()))).collect();
        let young = 1 + self.rng.below(3);
        let going: Vec<Id> = list.iter().filter(|x| x.1).take(SEATS).chain(list.iter().filter(|x| !x.1).skip(self.trips_of(id) % 5).take(young)).map(|x| x.0).take(SEATS).collect();
        for who in going {
            let q = berth + self.in_disc(1.8);
            let c = self.dry(q, berth);
            self.go(who, c, Plan::Ride, ride::AIR);
        }
    }
    fn trips_of(&self, id: Id) -> usize { self.fleet.ships[id].trips as usize }
    fn moor(&mut self, id: Id) {
        let a = &mut self.fleet.ships[id];
        (a.pos, a.from, a.to, a.speed, a.until) = (a.berth, a.to, Id::NONE, 0.0, self.tick + STAY);
        let (here, pos, state) = (a.from, a.pos, a.state);
        let (freight, riders) = (std::mem::take(&mut a.freight), std::mem::take(&mut a.riders));
        for f in freight {
            let g = f.good as usize;
            let pay = self.price(&self.towns[here], g) * f.n * 0.5;
            let u = &mut self.towns[here];
            u.stock[g] += f.n;
            if g == 0 { u.food_in[0] += f.n; }
            if f.from == here { continue; }
            u.wealth -= pay * 0.5;
            let other = u.state;
            if let Some(o) = self.towns.get_mut(f.from) { o.wealth += pay; }
            self.tally.trades += 1;
            if state != other { self.traded(state, other, pay); }
            self.fx.push(Fx::Coin(pos));
        }
        for (i, who) in riders.into_iter().enumerate() {
            if !self.rides(who) { continue; }
            let q = pos + self.in_disc(1.2);
            let c = self.dry(q, pos);
            let q = self.map.center(c);
            self.step_down(who, q);
            self.move_in(who, here);
            self.people[who].until = self.tick + 8 + i as u64 * 6;
            self.fleet.settled += 1;
        }
    }

    // ---- war ---------------------------------------------------------------------------------------------

    /// A state at war sends its ship over the greatest town of the enemy within reach, now and then.
    fn target_of(&mut self, id: Id) -> Option<(Id, Vec2)> {
        let a = &self.fleet.ships[id];
        let (state, pos) = (a.state, a.pos);
        let s = self.states.get(state)?;
        if a.trips == 0 || self.tick < a.rest || s.weariness > 0.55 || self.towns.get(a.from).is_none_or(|t| t.state != state) { return None; }
        let fierce = s.culture.traits().aggression * 0.45;
        let foe = |x: Id| self.wars.iter().any(|w| w.a == state && w.b == x || w.b == state && w.a == x);
        let (i, at, r) = self.towns.iter().filter(|(_, t)| foe(t.state) && t.people.len() > 24 && t.pos.distance(pos) < 260.0).max_by_key(|(i, t)| (t.people.len(), std::cmp::Reverse(*i))).map(|(i, t)| (i, t.pos, t.radius))?;
        if self.stormy(at) || !self.rng.chance(fierce) { return None; }
        // Straight across the middle of the town and out on the other side, but not out of the world.
        let end = at + (at - pos).normalize_or(Vec2::X) * (r * 0.8 + 6.0);
        Some((i, end.clamp(Vec2::splat(5.0), vec2(self.map.w as f32, self.map.h as f32) - 5.0)))
    }
    /// What an armed ship does while it is on its way to a town, above it and past it.
    fn bomb_on(&mut self, id: Id) {
        let now = self.tick;
        let a = &self.fleet.ships[id];
        let (pos, town, state) = (a.pos, a.to, a.state);
        let (at, r, foe) = { let t = &self.towns[town]; (t.pos, t.radius, t.state) };
        let d = pos.distance(at);
        if a.bombs == 0 { return; }
        // Peace has been made, or the town has changed hands on the way; or it has flown past.
        if a.drop.is_none() && (!self.at_war(state, foe) || pos.distance(a.berth) < 0.6) { self.raid_over(id); return; }
        if d > r + 9.0 { return; }
        if now % 8 == 0 && self.states.get(foe).is_some_and(|s| s.arms() >= 3) {
            let guns: Vec<Vec2> = self.crowd.near(pos, 9.0).into_iter().filter_map(|(s, _)| self.people.at(s as usize)).filter(|p| p.job == Job::Soldier && p.age(now) > 14.0).map(|p| p.pos).collect();
            for g in guns.iter().take(3) { self.fx.push(Fx::Shot(*g, *g + (pos - *g) * 0.8)); }
            if self.rng.chance(1.0 - m::pow(1.0 - 0.004, guns.len() as f32)) { self.set_alight(id, Peril::War); return; }
        }
        let a = &self.fleet.ships[id];
        if d > r * 0.75 + 1.0 || now < a.until { return; }
        // It keeps the speed of the ship while it falls.
        let (from, high) = (pos + a.dir * 0.4, a.high);
        let to = from + a.dir * a.speed * FALL as f32 + self.in_disc(1.0);
        if !self.map.inside(to) { return; }
        let a = &mut self.fleet.ships[id];
        a.bombs -= 1;
        a.until = now + APART;
        a.drop = Some((to, now + FALL));
        self.fx.push(Fx::Shell(from, to, high));
    }
    fn burst(&mut self, id: Id, p: Vec2) {
        let was = self.peril.replace(Peril::War);
        let (razed, died) = (self.razed, self.tally.deaths);
        let c = self.map.cell(p);
        // It hits a house, or shakes those beside it.
        let mut hit: Vec<(Id, f32)> = vec![];
        for (c, d) in self.map.disc(p, 1.7) { if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) && hit.iter().all(|h| h.0 != b) { hit.push((b, d)); } }
        for (b, d) in hit { let k = self.rng.range(0.55, 1.15) * smooth(2.2, 0.4, d); self.damage(b, k); }
        for (s, d) in self.crowd.near(p, 1.7) { if let Some(who) = self.people.id_at(s as usize) { self.hurt(who, 95.0 * (1.0 - d.sqrt() / 2.0), Fate::Peril(Peril::War)); } }
        for (s, d) in self.herd.near(p, 1.7) { if let Some(b) = self.beasts.at_mut(s as usize) { b.hp -= 95.0 * (1.0 - d.sqrt() / 2.0); } }
        if self.rng.chance(0.45) { self.ignite(c, 1.1); }
        if self.rng.chance(0.4) { self.tear_rails(c); }
        if !self.map.is_water(c) { self.map.scorch[c] = self.map.scorch[c].max(130); self.map.mark(c, DIRTY_GROUND); }
        self.scare(p, 7.0, 70);
        self.peril = was;
        let a = &mut self.fleet.ships[id];
        a.toll.0 += self.tally.deaths - died;
        a.toll.1 += self.razed - razed;
    }
    fn raid_over(&mut self, id: Id) {
        let a = &self.fleet.ships[id];
        let (town, state, (dead, ruins), dropped, called) = (a.to, a.state, a.toll, BOMBS - a.bombs, a.name.clone());
        self.turn_back(id);
        if dropped == 0 { return; }
        self.fleet.raids += 1;
        let Some((at, foe)) = self.towns.get(town).map(|t| (t.pos, t.state)) else { return };
        let (by, town_) = (self.state_name(state), self.town_name(town));
        self.remember(foe, state, Cause::Raid, -9.0);
        self.fear(town, Peril::War, 0.16);
        if let Some(w) = self.wars.iter_mut().find(|w| w.a == state && w.b == foe || w.a == foe && w.b == state) { let v = ruins as f32 * 0.8 + dead as f32 * 0.2; w.score += if w.a == state { v } else { -v }; w.calm = self.tick; }
        let first = !self.chronicle.since(0, |f| matches!(f, Fact::AirRaid { .. }));
        self.note(at, if first { 4 } else { Self::gravity(dead, ruins).clamp(2, 3) }, state, Fact::AirRaid { by, name: called, town: town_, dead, ruins });
    }

    // ---- fire --------------------------------------------------------------------------------------------

    /// Sets on fire what flies within `r` of a place, each with this chance.
    pub(crate) fn burn_ships(&mut self, p: Vec2, r: f32, chance: f32, why: Peril) {
        if self.fleet.ships.is_empty() { return; }
        let hit: Vec<Id> = self.fleet.ships.iter().filter(|(_, a)| a.down.is_none() && a.pos.distance(p) < r + 1.5).map(|x| x.0).collect();
        for id in hit { if self.rng.chance(chance) { self.set_alight(id, why); } }
    }
    fn set_alight(&mut self, id: Id, why: Peril) {
        let a = &mut self.fleet.ships[id];
        if a.down.is_some() { return; }
        a.down = Some(why);
        a.sink = 0.004;
        let (pos, armed) = (a.pos, a.armed());
        // What it had done before it was hit is told all the same.
        if armed { self.raid_over(id); }
        self.fx.push(Fx::Ignite(pos));
        self.scare(pos, 8.0, 120);
    }
    fn sink_down(&mut self, id: Id) {
        let a = &mut self.fleet.ships[id];
        a.sink = (a.sink + 0.0011).min(0.10);
        a.speed *= 0.993;
        let next = a.pos + a.dir * a.speed;
        if self.map.inside(next) { a.pos = next; }
        a.high -= a.sink;
        let c = self.map.cell(a.pos);
        // Until its gondola strikes the ground, and then the hull that burns above it.
        if a.high > self.map.surface(c) + 0.9 { return; }
        let Some(a) = self.fleet.ships.remove(id) else { return };
        let why = a.down.unwrap_or(Peril::Storm);
        self.fleet.lost += 1;
        let was = self.peril.replace(why);
        let sea = self.map.is_water(c);
        self.fx.push(Fx::Burst(a.pos, 2.4));
        if !sea { self.fleet.wrecks.push(Wreck { pos: a.pos, dir: a.dir, hue: self.states.get(a.state).map_or(255, |s| s.hue), since: self.tick }); }
        let died = self.tally.deaths;
        for p in hull(a.pos, a.dir) {
            if !self.map.inside(p) { continue; }
            let c = self.map.cell(p);
            if self.map.is_water(c) { self.fx.push(Fx::Splash(p, 1.0)); continue; }
            self.fx.push(Fx::Steam(p));
            self.ignite(c, 1.4);
            self.map.scorch[c] = self.map.scorch[c].max(170);
            self.map.mark(c, DIRTY_GROUND);
            if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { self.damage(b, 0.45); }
            for (s, _) in self.crowd.near(p, 1.0) { if let Some(who) = self.people.id_at(s as usize) { self.hurt(who, 55.0, Fate::Peril(why)); } }
        }
        // Burning gas and beams fly among the houses around.
        let mut near: std::collections::BTreeMap<usize, (usize, f32)> = Default::default();
        for (c, d) in self.map.disc(a.pos, 4.6) {
            let o = self.map.occ[c] as usize;
            if o != 0 && near.get(&o).is_none_or(|x| d < x.1) { near.insert(o, (c, d)); }
        }
        for (slot, (c, d)) in near {
            let k = smooth(4.6, 1.6, d);
            if let Some(b) = self.buildings.id_at(slot) { self.damage(b, 0.38 * k); }
            if self.rng.chance(0.25 + 0.5 * k) { self.ignite(c, 1.2); }
        }
        for who in a.riders {
            if !self.rides(who) { continue; }
            let q = a.pos + self.in_disc(2.4);
            self.step_down(who, if self.map.inside(q) && !self.wet(q) { q } else { a.pos });
            let harm = self.rng.range(if sea { 90.0 } else { 35.0 }, 190.0);
            self.hurt(who, harm, Fate::Peril(why));
        }
        self.peril = was;
        let dead = self.tally.deaths - died;
        let (state, near) = (self.state_name(a.state), self.near_name(a.pos));
        self.note(a.pos, 3, a.state, Fact::AirshipLost { state, name: a.name, near, dead, peril: why });
        self.scare(a.pos, 8.0, 100);
    }

    // ---- pictures ----------------------------------------------------------------------------------------

    pub(crate) fn show_wrecks(&self, out: &mut Vec<WreckView>) {
        out.clear();
        out.extend(self.fleet.wrecks.iter().map(|w| { let age = (self.tick - w.since) as f32; WreckView { pos: w.pos, dir: w.dir, hue: w.hue, age, left: 1.0 - smooth(REMAINS as f32 * 0.45, REMAINS as f32, age) } }));
    }
    pub(crate) fn show_fleet(&self, out: &mut Vec<AirView>) {
        out.clear();
        out.extend(self.fleet.ships.iter().map(|(id, a)| {
            let (prev, was, low) = a.was.unwrap_or((a.pos, a.dir, a.high));
            let still = || (a.high - self.map.surface(self.map.cell(a.pos)) - LOW).abs() < 0.45 && a.dir.dot(self.lie(a.pos).1).abs() > 0.9998;
            AirView {
                id, state: a.state, hue: self.states.get(a.state).map_or(255, |s| s.hue), culture: a.culture, from: a.from, to: a.to, pos: a.pos, prev, dir: a.dir, was, high: a.high, low,
                speed: a.speed, full: a.full(self.tick), moored: a.to.none(), tied: a.to.none() && a.down.is_none() && a.full(self.tick) >= 1.0 && still(), down: a.down.is_some(), raids: a.armed(), riders: a.riders.len() as u8,
            }
        }));
    }
}
