//! Snapshots of the world for whoever draws it. Copies only what can be seen or read, so the simulation may run
//! on its own thread and never waits for the picture.
use crate::bridge::planked;
use crate::chronicle::{Cause, Entry, Peril};
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::air::{AirView, WreckView};
use crate::rail::{Track, TrainView};
use crate::util::*;
use crate::world::{Tally, World, YearStat};
use glam::{Vec2, vec2};
use std::sync::Arc;

#[derive(Clone, Copy, Debug)]
pub struct PersonView { pub id: Id, pub pos: Vec2, pub prev: Vec2, pub dir: Vec2, pub seed: u32, pub culture: Culture, pub epoch: u8, /** The age of their weapons: without gunpowder nobody has a gun. */ pub arms: u8, pub hue: u8, pub job: Job, pub act: Act, pub plan: Plan, pub load: u8, pub flags: u16, pub age: u8, pub hp: u8 }
pub mod pf { pub const FEMALE: u16 = 1; pub const CHILD: u16 = 2; pub const SICK: u16 = 4; pub const LEADER: u16 = 8; pub const FAVOURITE: u16 = 16; pub const PARTY: u16 = 32; pub const OLD: u16 = 64; pub const AFLOAT: u16 = 128; pub const GLOW: u16 = 256; pub const FIGHTER: u16 = 512; pub const INSIDE: u16 = 1024; /** Carries the banner of a troop. */ pub const BEARER: u16 = 2048; }

#[derive(Clone, Copy, Debug)]
pub struct BeastView { pub id: Id, pub kind: Beast, pub pos: Vec2, pub prev: Vec2, pub dir: Vec2, pub act: Act, pub seed: u32, pub size: f32, pub owned: bool }
#[derive(Clone, Copy, Debug)]
pub struct BuildingView { pub id: Id, pub kind: Kind, pub pos: Vec2, pub angle: f32, pub culture: Culture, pub epoch: u8, pub seed: u16, pub done: f32, pub hp: f32, pub burning: bool, pub ruin: u8, pub hue: u8, pub lit: bool }
#[derive(Clone, Debug)]
pub struct TownView { pub id: Id, pub name: String, pub pos: Vec2, pub state: Id, pub hue: u8, pub emblem: u16, pub culture: Culture, pub epoch: u8, pub people: u32, pub radius: f32, pub capital: bool, pub famine: bool, pub sick: bool, pub held: bool, pub unrest: f32, pub moving: bool, /** It has electric light. */ pub bright: bool }
#[derive(Clone, Debug)]
pub struct StateView { pub id: Id, pub name: String, pub culture: Culture, pub hue: u8, pub emblem: u16, pub epoch: u8, pub people: u32, pub towns: u16, pub capital: Id, pub leader: String, pub founded: u32, pub wars: u8 }
#[derive(Clone, Debug)]
pub struct PartyView { pub id: Id, pub errand: Errand, /** Head of the column. */ pub pos: Vec2, pub dir: Vec2, pub n: u16, /** Middle of those who are with it, and how many they are. */ pub heart: Vec2, pub close: u16, pub state: Id, pub hue: u8, pub emblem: u16, pub culture: Culture, pub epoch: u8, pub afloat: bool, pub fighting: bool, pub ready: bool, pub loot: bool }

/// Copy of one 16x16 piece of the map.
#[derive(Clone)]
pub struct Chunk { pub index: u32, pub what: u8, pub shape: Vec<[f32; 2]>, pub flow: Vec<[i8; 2]>, pub owner: Vec<u16>, pub bytes: Vec<[u8; 15]> }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Focus { #[default] None, Person(Id), Town(Id), State(Id), Building(Id), Beast(Id), /** A railway and its train. */ Line(Id), Airship(Id) }

#[derive(Clone, Debug)]
pub struct Kin { pub id: Id, pub name: String, pub alive: bool }
#[derive(Clone, Debug)]
pub struct PersonDetail {
    pub id: Id, pub name: String, pub family: String, pub female: bool, pub culture: Culture, pub age: f32, pub job: Job, pub plan: Plan, pub act: Act,
    /// What the work is while `plan` is `Work`: 0 field, 1 gathering, 2 hunt, 3 fishing, 4 herd, 5 wood, 6 rock, 7 building site, 8 workshop, 9 guard.
    pub task: u8, pub town: Option<(Id, String)>, /** With the colours, the emblem and the people that rules it. */ pub state: Option<(Id, String, u8, u16, Culture)>, pub traits: u16, pub hp: f32,
    pub hunger: f32, pub mood: f32, pub tired: f32, pub sick: bool, pub dose: f32, pub spouse: Option<Kin>, pub parents: Vec<Kin>, pub kids: Vec<Kin>, pub born_kids: u8, pub story: Vec<(u32, Life)>, pub kills: u16, pub renown: u16, pub leader: bool, pub favourite: bool, pub load: Option<(Good, f32)>, pub errand: Option<Errand>, pub seed: u32,
    /// The town keeps orchards and bees, so those who pick there do not live off the wild any more.
    pub orchards: bool,
}
#[derive(Clone, Debug)]
pub struct TownDetail {
    pub id: Id, pub name: String, pub culture: Culture, pub state: Id, pub state_name: String, /** The people that rules here; its own may be another. */ pub state_culture: Culture, pub hue: u8, pub emblem: u16, pub epoch: u8, pub founded: u32, pub capital: bool, pub people: u32, pub children: u32, pub mix: [u32; 4], pub jobs: [u16; JOBS], pub stock: [f32; GOODS], pub years_of_food: f32,
    pub food_in: f32, pub food_out: f32, pub mood: f32, pub unrest: f32, pub hunger: f32, pub dread: f32, pub awe: f32, pub scar: Option<Peril>, pub sick: u16, pub walled: bool, pub herd: u16, pub houses: u32, pub rooms: i32, /** Finished buildings of each kind, people and epoch, and how many there are. */ pub buildings: Vec<(Kind, Culture, u8, u16)>, pub blessed: bool, pub inspired: bool, pub discord: bool, pub siege: bool, pub wealth: f32, pub famine: bool, /** See `PersonDetail`. */ pub orchards: bool, /** Railways that stop here. */ pub lines: Vec<(Id, String)>, /** Airships at their moorings here. */ pub ships: Vec<(Id, String)>,
}
#[derive(Clone, Debug)]
pub struct Tie { pub id: Id, pub name: String, pub hue: u8, pub emblem: u16, pub culture: Culture, pub opinion: f32, pub pact: Pact, pub war: bool, pub cause: Option<(Cause, f32)>, pub trade: bool }
#[derive(Clone, Debug)]
pub struct StateDetail {
    pub id: Id, pub name: String, pub culture: Culture, pub hue: u8, pub emblem: u16, pub epoch: u8, pub founded: u32, pub people: u32, pub leader: Option<(Id, String, u16, u16, bool)>, pub reign: u32, pub towns: Vec<(Id, String, u32, bool)>, pub known: Known, pub learning: Option<(Tech, f32)>, pub ties: Vec<Tie>, pub weariness: f32, pub stability: f32, pub horror: f32, /** Its airships, with their names. */ pub ships: Vec<(Id, String)>,
}
#[derive(Clone, Debug)]
pub struct BuildingDetail { pub id: Id, pub kind: Kind, pub culture: Culture, pub epoch: u8, pub town: Option<(Id, String)>, pub hp: f32, pub done: f32, pub ruin: u8, pub tenants: Vec<Kin>, /** Railways that stop here. */ pub lines: Vec<(Id, String)>, pub since: u32, pub room: u8 }
#[derive(Clone, Debug)]
pub struct BeastDetail { pub id: Id, pub kind: Beast, pub age: f32, pub food: f32, pub hp: f32, pub owner: Option<(Id, String)>, pub herd: u32 }
/// A railway line: its towns in turn, and whether a train has ever been there; how long it is and how much of it is missing.
#[derive(Clone, Debug)]
pub struct LineDetail {
    pub id: Id, pub culture: Culture, /** With the colours, the emblem and the people that rules it. */ pub state: Option<(Id, String, u8, u16, Culture)>, pub stops: Vec<(Id, String, bool)>,
    pub long: u32, pub missing: u32, pub since: u32, pub train: Option<TrainDetail>,
}
#[derive(Clone, Debug)]
pub struct TrainDetail { /** Its next stop among those of the line, or the one where it stands. */ pub next: usize, pub stands: bool, pub load: Vec<(Good, f32)>, /** Who sits in it, and where they want to go. */ pub riders: Vec<(Kin, String)>, pub trips: u32 }
/// An airship: whose it is, where it hangs or comes from, and where it is going.
#[derive(Clone, Debug)]
pub struct AirDetail {
    pub id: Id, pub name: String, pub culture: Culture, /** With the colours, the emblem and the people that rules it. */ pub state: Option<(Id, String, u8, u16, Culture)>, pub from: Option<(Id, String)>, pub to: Option<(Id, String)>,
    /** How far it has been built. */ pub full: f32, pub load: Vec<(Good, f32)>, pub riders: Vec<Kin>, pub trips: u32, pub since: u32, /** Bombs it still carries, if it is on its way to an enemy. */ pub bombs: Option<u8>, pub down: bool,
}
#[derive(Clone, Debug, Default)]
pub enum Detail { #[default] None, Person(Box<PersonDetail>), Town(Box<TownDetail>), State(Box<StateDetail>), Building(Box<BuildingDetail>), Beast(Box<BeastDetail>), Line(Box<LineDetail>), Airship(Box<AirDetail>), Gone }

#[derive(Clone, Default)]
pub struct Frame {
    pub tick: u64, pub day: f32, pub season: f32, pub heat: f32, pub night: f32, pub wind: Vec2, pub warm: f32, pub wet: f32, pub gloom: f32,
    pub people: Vec<PersonView>, pub beasts: Vec<BeastView>, pub buildings: Vec<BuildingView>, pub towns: Vec<TownView>, pub states: Vec<StateView>, pub parties: Vec<PartyView>,
    pub tracks: Vec<Arc<Track>>, pub trains: Vec<TrainView>, pub airships: Vec<AirView>, pub wrecks: Vec<WreckView>,
    pub clouds: Vec<Cloud>, pub hazards: Vec<Hazard>, pub fx: Vec<Fx>, pub fires: Vec<(u32, u8)>, pub gas: Vec<(u32, f32)>, pub lava: Vec<(u32, f32)>, pub chunks: Vec<Chunk>,
    pub news: Vec<Entry>, pub news_count: u64, pub detail: Detail, pub total: u32, pub inside: u32, pub wars: Vec<(Id, Id)>, pub plague: bool, pub epoch: u8,
}

/// Numbers for the statistics page.
#[derive(Clone, Debug, Default)]
pub struct Records { pub years: Vec<YearStat>, pub tally: Tally }

/// Neighbours in the world become neighbours in the list. Whoever draws them asks the same corners of large tables again and
/// again, and that is much quicker one after the other.
fn near<T>(list: &mut [T], at: impl Fn(&T) -> Vec2) { list.sort_by_cached_key(|x| { let p = at(x); (p.y as u32 / 8) << 16 | p.x as u32 / 8 }); }

/// How far the middle of somebody stays away from a wall.
const SHOULDER: f32 = 0.13;

impl World {
    /// Where somebody at `p` is seen: beside the walls that the way there cuts through. The world itself knows houses only by the
    /// cells they take, and their corners reach beyond those. Who is about to go in at `into` is not kept away from there.
    fn beside_walls(&self, p: Vec2, broad: f32, into: u32) -> Vec2 {
        let c = self.map.cell(p);
        if self.map.owner[c] == 0 { return p; }
        let mut q = p;
        let mut last = 0;
        for n in std::iter::once(c).chain(self.map.neighbors8(c)) {
            let o = self.map.occ[n];
            if o == 0 || o == last || o == into { continue; }
            last = o;
            let Some(b) = self.buildings.at(o as usize).filter(|b| b.ready()) else { continue };
            let Some((ahead, half)) = b.kind.walls() else { continue };
            let front = vec2(m::cos(b.angle), m::sin(b.angle));
            let d = q - b.pos;
            let at = vec2(d.dot(front) - ahead, d.dot(front.perp()));
            let deep = half + broad - at.abs();
            if deep.x <= 0.0 || deep.y <= 0.0 { continue; }
            q += if deep.x < deep.y { front * deep.x * at.x.signum() } else { front.perp() * deep.y * at.y.signum() };
        }
        q
    }
    /// Whoever crosses a bridge stays between its railings, however wide the herd or the troop is.
    pub(crate) fn between_rails(&self, p: Vec2) -> Vec2 {
        /// Half of the way that is left for them.
        const HALF: f32 = 0.24;
        let c = self.map.cell(p);
        if self.map.road[c] == 0 || self.map.water[c] <= self.map.height[c] || !planked(&self.map, c) { return p; }
        let mid = self.map.center(c);
        // Of the decks that lead from here the one that is nearest.
        let on = self.map.neighbors8(c).filter(|&n| self.map.road[n] != 0).map(|n| { let d = self.map.center(n) - mid; mid + d * ((p - mid).dot(d) / d.length_squared()).clamp(0.0, 0.5) });
        let on = on.fold(mid, |a, b| if b.distance_squared(p) < a.distance_squared(p) { b } else { a });
        let off = p - on;
        if off.length_squared() > HALF * HALF { on + off * (HALF / off.length()) } else { p }
    }
    /// Who carries the banners of the troops: one for every fourteen men, the first in the middle of the front rank. When one
    /// of them falls, the next takes it up.
    fn bearers(&self) -> Vec<usize> {
        let mut all = vec![];
        for (_, p) in self.parties.iter().filter(|(_, p)| !p.afloat && !matches!(p.errand, Errand::Settle | Errand::Move | Errand::Refuge)) {
            let n = p.men.len();
            let there = |i: usize| self.people.get(p.men[i]).is_some_and(|q| !q.inside && matches!(q.plan, Plan::Party | Plan::Fight) && q.pos.distance_squared(p.pos) < 144.0);
            let count = (n / 14).clamp(1, 4);
            for k in 0..count {
                let first = (k * n / count + crate::party::rank(n) / 2).min(n.max(1) - 1);
                if let Some(i) = (0..n).map(|j| (first + j) % n).find(|&i| there(i) && !all.contains(&p.men[i].slot())) { all.push(p.men[i].slot()); }
            }
        }
        all.sort_unstable();
        all
    }
    /// Fills `out` with the current picture of the world. `seen` is the number of chronicle entries already delivered.
    pub fn frame(&mut self, focus: Focus, seen: u64, out: &mut Frame) {
        out.tick = self.tick; out.day = self.day; out.season = self.season(); out.heat = self.season_heat(); out.night = self.night();
        out.wind = self.wind; out.warm = self.warm; out.wet = self.wet; out.gloom = self.gloom; out.epoch = self.best_epoch;
        let now = self.tick;
        let look = |t: Id| self.towns.get(t).and_then(|t| self.states.get(t.state)).map_or((0, 0, 0), |s| (s.hue, s.epoch, s.arms()));
        // Resolve colours per town once; most people live in a few dozen towns.
        let looks: Vec<(u8, u8, u8)> = (0..self.towns.slots()).map(|s| self.towns.id_at(s).map_or((255, 0, 0), look)).collect();
        let bearers = self.bearers();
        out.people.clear();
        out.inside = 0;
        for s in 1..self.people.slots() {
            let Some(p) = self.people.at(s) else { continue };
            if p.inside { self.people.at_mut(s).unwrap().seen = Vec2::ZERO; out.inside += 1; continue; }
            let pos = self.between_rails(self.beside_walls(p.pos, SHOULDER, p.path.first().map_or(0, |&goal| self.map.occ[goal as usize])));
            let (id, p) = (self.people.id_at(s).unwrap(), self.people.at_mut(s).unwrap());
            // A person who was out of sight appears on the spot; nobody slides across half the map.
            let prev = if p.seen == Vec2::ZERO || p.seen.distance_squared(pos) > 64.0 { pos } else { p.seen };
            p.seen = pos;
            let (mut hue, mut epoch, mut arms) = if self.towns.has(p.town) { looks[p.town.slot()] } else { (255, 0, 0) };
            let age = p.age(now);
            let mut f = 0u16;
            if p.female { f |= pf::FEMALE; }
            if age < 14.0 { f |= pf::CHILD; }
            if age > 60.0 { f |= pf::OLD; }
            if p.sick > 0 { f |= pf::SICK; }
            if p.job == Job::Leader { f |= pf::LEADER; }
            if p.favourite { f |= pf::FAVOURITE; }
            if p.dose > 0.5 { f |= pf::GLOW; }
            if let Some(q) = self.parties.get(p.party) {
                f |= pf::PARTY;
                if q.afloat && matches!(p.plan, Plan::Party | Plan::Fight) && self.map.depth(self.map.cell(p.pos)) > crate::path::SHALLOW { f |= pf::AFLOAT; }
                if matches!(q.errand, Errand::Conquer | Errand::Raid | Errand::Defend) || (q.errand == Errand::Home && p.job == Job::Soldier) { f |= pf::FIGHTER; }
                if let Some(s) = self.states.get(q.state) { (hue, epoch, arms) = (s.hue, s.epoch, s.arms()); }
                if bearers.binary_search(&id.slot()).is_ok() { f |= pf::BEARER; }
            }
            if p.job == Job::Soldier { f |= pf::FIGHTER; }
            out.people.push(PersonView { id, pos, prev, dir: p.dir, seed: p.seed, culture: p.culture, epoch, arms, hue, job: p.job, act: p.act, plan: p.plan, load: p.load.map_or(0, |l| l.0 as u8 + 1), flags: f, age: age.min(255.0) as u8, hp: p.hp.max(0.0) as u8 });
        }
        out.total = self.people.len() as u32;
        out.beasts.clear();
        for s in 1..self.beasts.slots() {
            let Some(a) = self.beasts.at(s) else { continue };
            let pos = self.between_rails(self.beside_walls(a.pos, SHOULDER * 1.9, 0));
            let (id, a) = (self.beasts.id_at(s).unwrap(), self.beasts.at_mut(s).unwrap());
            let prev = if a.seen == Vec2::ZERO || a.seen.distance_squared(pos) > 64.0 { pos } else { a.seen };
            a.seen = pos;
            out.beasts.push(BeastView { id, kind: a.kind, pos, prev, dir: a.dir, act: a.act, seed: a.seed, size: 0.55 + 0.45 * smooth(0.0, 1.6, (now as i64 - a.born) as f32 / YEAR as f32), owned: a.town.some() });
        }
        out.buildings.clear();
        out.buildings.extend(self.buildings.iter().map(|(id, b)| BuildingView { id, kind: b.kind, pos: b.pos, angle: b.angle, culture: b.culture, epoch: b.epoch, seed: b.seed, done: b.done, hp: b.hp, burning: b.fire > 0.0, ruin: b.ruin, hue: if self.towns.has(b.town) { looks[b.town.slot()].0 } else { 255 }, lit: b.ready() && (b.kind != Kind::House || b.tenants > 0) }));
        out.towns.clear();
        out.towns.extend(self.towns.iter().map(|(id, t)| { let s = self.states.get(t.state); TownView { id, name: t.name.clone(), pos: t.pos, state: t.state, hue: s.map_or(255, |s| s.hue), emblem: s.map_or(0, |s| s.emblem), culture: t.culture, epoch: t.epoch, people: t.people.len() as u32, radius: t.radius, capital: s.is_some_and(|s| s.capital == id), famine: t.famine, sick: t.sick as usize * 8 > t.people.len(), held: t.held > 0 || t.alarm > now, unrest: t.unrest, moving: t.moving, bright: t.people.len() >= 25 && s.is_some_and(|s| s.known.has(Tech::Electricity)) } }));
        out.states.clear();
        out.states.extend(self.states.iter().map(|(id, s)| StateView { id, name: s.name.clone(), culture: s.culture, hue: s.hue, emblem: s.emblem, epoch: s.epoch, people: s.people, towns: s.towns.len() as u16, capital: s.capital, leader: self.people.get(s.leader).map(|p| p.name()).unwrap_or_default(), founded: (s.founded / YEAR) as u32, wars: self.wars.iter().filter(|w| w.a == id || w.b == id).count() as u8 }));
        out.parties.clear();
        out.parties.extend(self.parties.iter().map(|(id, p)| {
            // Where most of them walk side by side; stragglers do not count.
            let men: Vec<Vec2> = p.men.iter().filter_map(|m| self.people.get(*m)).filter(|q| !q.inside && q.pos.distance_squared(p.pos) < 144.0).map(|q| q.pos).collect();
            let around = |c: Vec2| men.iter().filter(|q| q.distance_squared(c) < 16.0).fold((Vec2::ZERO, 0u16), |a, q| (a.0 + *q, a.1 + 1));
            let (sum, near) = men.iter().step_by(men.len() / 12 + 1).map(|q| around(*q)).max_by_key(|a| a.1).unwrap_or((p.pos, 1));
            let heart = sum / near as f32;
            let close = men.iter().filter(|q| q.distance_squared(heart) < 64.0).count() as u16;
            let s = self.states.get(p.state);
            PartyView { id, errand: p.errand, pos: p.pos, dir: p.dir, n: p.men.len() as u16, heart, close, state: p.state, hue: s.map_or(255, |s| s.hue), emblem: s.map_or(0, |s| s.emblem), culture: s.map_or(Culture::Halmar, |s| s.culture), epoch: s.map_or(0, |s| s.epoch), afloat: p.afloat, fighting: p.fighting > 0, ready: p.mustered, loot: p.loot > 1.0 } }));
        self.show_rails(&mut out.tracks, &mut out.trains);
        self.show_fleet(&mut out.airships);
        self.show_wrecks(&mut out.wrecks);
        out.clouds.clone_from(&self.clouds);
        out.hazards.clone_from(&self.hazards);
        out.fx.append(&mut self.fx);
        let (fire, gas, lava) = (&self.map.fire, &self.map.gas, &self.map.lava);
        near(&mut out.people, |p| p.pos);
        near(&mut out.beasts, |b| b.pos);
        near(&mut out.buildings, |b| b.pos);
        out.fires.clear(); out.fires.extend(self.burning.iter().filter(|&&c| fire[c as usize] > 0).map(|&c| (c, fire[c as usize])));
        out.gas.clear(); out.gas.extend(self.gassed.iter().map(|&c| (c, gas[c as usize])));
        out.lava.clear(); out.lava.extend(self.molten.iter().map(|&c| (c, lava[c as usize])));
        out.wars.clear(); out.wars.extend(self.wars.iter().map(|w| (w.a, w.b)));
        out.plague = self.plague.is_some();
        for i in 0..self.map.dirty.len() { let d = self.map.dirty[i]; if d != 0 { self.map.dirty[i] = 0; out.chunks.push(self.map.chunk(i as u32, d)); } }
        let fresh = (self.chronicle.count.saturating_sub(seen) as usize).min(self.chronicle.entries.len());
        out.news.extend_from_slice(&self.chronicle.entries[self.chronicle.entries.len() - fresh..]);
        out.news_count = self.chronicle.count;
        out.detail = self.detail(focus);
    }

    fn kin(&self, id: Id) -> Option<Kin> { self.people.get(id).map(|p| Kin { id, name: p.name(), alive: true }) }

    pub fn detail(&self, focus: Focus) -> Detail {
        let now = self.tick;
        let year = |t: u64| (t / YEAR) as u32;
        match focus {
            Focus::None => Detail::None,
            Focus::Person(id) => {
                let Some(p) = self.people.get(id) else { return Detail::Gone };
                let t = self.towns.get(p.town);
                let s = t.and_then(|t| self.states.get(t.state).map(|s| (t.state, s)));
                Detail::Person(Box::new(PersonDetail {
                    id, name: p.name(), family: p.culture.family_name(p.line), female: p.female, culture: p.culture, age: p.age(now), job: p.job, plan: p.plan, task: p.stage & 0x3f, act: p.act, town: t.map(|t| (p.town, t.name.clone())), state: s.map(|(i, s)| (i, s.name.clone(), s.hue, s.emblem, s.culture)), traits: p.traits, hp: p.hp, hunger: p.hunger, mood: p.mood,
                    tired: p.tired, sick: p.sick > 0, dose: p.dose, spouse: self.kin(p.spouse), parents: [p.mother, p.father].into_iter().filter_map(|k| self.kin(k)).collect(), kids: p.kids.iter().filter_map(|&k| self.kin(k)).collect(), born_kids: p.born_kids, story: p.story.clone(), kills: p.kills, renown: p.renown, leader: s.is_some_and(|(_, s)| s.leader == id),
                    favourite: p.favourite, load: p.load, errand: self.parties.get(p.party).map(|q| q.errand), seed: p.seed, orchards: s.is_some_and(|(_, s)| s.known.orchard() > 1.0),
                }))
            }
            Focus::Town(id) => {
                let Some(t) = self.towns.get(id) else { return Detail::Gone };
                let s = self.states.get(t.state);
                let mut mix = [0; 4];
                let mut children = 0;
                for p in t.people.iter().filter_map(|&p| self.people.get(p)) { mix[p.culture as usize] += 1; children += (p.age(now) < 14.0) as u32; }
                let mut kinds: Vec<(Kind, Culture, u8, u16)> = vec![];
                for b in t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| b.ready()) { match kinds.iter_mut().find(|k| (k.0, k.1, k.2) == (b.kind, b.culture, b.epoch)) { Some(k) => k.3 += 1, None => kinds.push((b.kind, b.culture, b.epoch, 1)) } }
                Detail::Town(Box::new(TownDetail {
                    id, name: t.name.clone(), culture: t.culture, state: t.state, state_name: s.map(|s| s.name.clone()).unwrap_or_default(), state_culture: s.map_or(t.culture, |s| s.culture), hue: s.map_or(255, |s| s.hue), emblem: s.map_or(0, |s| s.emblem), epoch: t.epoch, founded: year(t.founded), capital: s.is_some_and(|s| s.capital == id), people: t.people.len() as u32, children, mix, jobs: t.jobs, stock: t.stock,
                    years_of_food: t.stock[0] / (t.people.len().max(1) as f32 * crate::people::RATION), food_in: t.food_in[1], food_out: t.food_out[1], mood: t.mood, unrest: t.unrest, hunger: t.hunger, dread: t.dread, awe: t.awe, scar: t.scar, sick: t.sick, walled: t.walled, herd: t.herd, houses: kinds.iter().filter(|k| k.0 == Kind::House).map(|k| k.3 as u32).sum(), rooms: self.free_rooms(id),
                    buildings: kinds, blessed: t.blessed > now, inspired: t.inspired > now, discord: t.discord > now, siege: t.held > 0, wealth: t.wealth, famine: t.famine, orchards: s.is_some_and(|s| s.known.orchard() > 1.0), lines: self.lines_at(|s| s.town == id), ships: self.ships_of(|a| a.to.none() && a.from == id),
                }))
            }
            Focus::State(id) => {
                let Some(s) = self.states.get(id) else { return Detail::Gone };
                let mut ties: Vec<Tie> = s.relations.iter().filter(|r| r.border > 0.0 || r.pact != Pact::None || r.opinion.abs() > 6.0).filter_map(|r| self.states.get(r.with).map(|o| Tie { id: r.with, name: o.name.clone(), hue: o.hue, emblem: o.emblem, culture: o.culture, opinion: r.opinion, pact: r.pact, war: self.at_war(id, r.with), cause: r.memory.iter().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).copied(), trade: r.trade > 1.5 })).collect();
                ties.sort_by(|a, b| b.war.cmp(&a.war).then(b.opinion.abs().total_cmp(&a.opinion.abs())));
                let mut towns: Vec<(Id, String, u32, bool)> = s.towns.iter().filter_map(|&t| self.towns.get(t).map(|u| (t, u.name.clone(), u.people.len() as u32, s.capital == t))).collect();
                towns.sort_by(|a, b| b.3.cmp(&a.3).then(b.2.cmp(&a.2)));
                Detail::State(Box::new(StateDetail {
                    id, name: s.name.clone(), culture: s.culture, hue: s.hue, emblem: s.emblem, epoch: s.epoch, founded: year(s.founded), people: s.people, leader: self.people.get(s.leader).map(|p| (s.leader, p.name(), p.age(now) as u16, p.traits, p.female)), reign: year(now.saturating_sub(s.reign)), towns, known: s.known,
                    learning: s.learning.map(|t| (t, sat(s.study / self.price_of(id, &TECHS[t as usize])))), ties, weariness: s.weariness, stability: s.stability, horror: s.horror, ships: self.ships_of(|a| a.state == id),
                }))
            }
            Focus::Building(id) => {
                let Some(b) = self.buildings.get(id) else { return Detail::Gone };
                let t = self.towns.get(b.town);
                let tenants = t.map(|t| t.people.iter().filter(|&&p| self.people.get(p).is_some_and(|p| p.home == id)).filter_map(|&p| self.kin(p)).collect()).unwrap_or_default();
                Detail::Building(Box::new(BuildingDetail { id, kind: b.kind, culture: b.culture, epoch: b.epoch, town: t.map(|t| (b.town, t.name.clone())), hp: b.hp, done: b.done, ruin: b.ruin, tenants, lines: self.lines_at(|s| s.house == id), since: year(b.since), room: b.room() }))
            }
            Focus::Beast(id) => {
                let Some(a) = self.beasts.get(id) else { return Detail::Gone };
                Detail::Beast(Box::new(BeastDetail { id, kind: a.kind, age: (now as i64 - a.born) as f32 / YEAR as f32, food: a.food, hp: a.hp, owner: self.towns.get(a.town).map(|t| (a.town, t.name.clone())), herd: a.herd }))
            }
            Focus::Line(id) => {
                let Some(l) = self.rails.lines.get(id).filter(|l| !l.stops.is_empty()) else { return Detail::Gone };
                Detail::Line(Box::new(LineDetail {
                    id, culture: l.culture, state: self.states.get(l.state).map(|s| (l.state, s.name.clone(), s.hue, s.emblem, s.culture)), stops: l.stops.iter().map(|s| (s.town, self.town_name(s.town), s.reached)).collect(),
                    long: l.laid.len() as u32, missing: l.missing() as u32, since: year(l.since),
                    train: l.train.as_ref().map(|t| TrainDetail {
                        next: t.next as usize, stands: now < t.until, trips: t.trips,
                        load: Good::ALL.iter().filter_map(|&g| { let n: f32 = t.freight.iter().filter(|f| f.good == g).map(|f| f.n).sum(); (n > 0.0).then_some((g, n)) }).collect(),
                        riders: t.riders.iter().filter_map(|r| Some((self.kin(r.who)?, self.town_name(r.to)))).collect(),
                    }),
                }))
            }
            Focus::Airship(id) => {
                let Some(a) = self.fleet.ships.get(id) else { return Detail::Gone };
                let town = |t: Id| self.towns.get(t).map(|x| (t, x.name.clone()));
                Detail::Airship(Box::new(AirDetail {
                    id, name: a.name.clone(), culture: a.culture, state: self.states.get(a.state).map(|s| (a.state, s.name.clone(), s.hue, s.emblem, s.culture)), from: town(a.from), to: town(a.to), full: a.full(now),
                    load: Good::ALL.iter().filter_map(|&g| { let n: f32 = a.freight.iter().filter(|f| f.good == g).map(|f| f.n).sum(); (n > 0.0).then_some((g, n)) }).collect(),
                    riders: a.riders.iter().filter_map(|&r| self.kin(r)).collect(), trips: a.trips, since: year(a.since), bombs: a.armed().then_some(a.bombs), down: a.down.is_some(),
                }))
            }
        }
    }
    /// The airships of which this is true, and what they are called.
    fn ships_of(&self, which: impl Fn(&crate::air::Airship) -> bool) -> Vec<(Id, String)> { self.fleet.ships.iter().filter(|(_, a)| which(a)).map(|(i, a)| (i, a.name.clone())).collect() }
    /// The lines with a stop like this, and what they are called.
    fn lines_at(&self, here: impl Fn(&crate::rail::Stop) -> bool) -> Vec<(Id, String)> {
        self.rails.lines.iter().filter(|(_, l)| l.stops.iter().any(&here)).map(|(i, l)| (i, format!("{} – {}", self.town_name(l.stops[0].town), self.town_name(l.stops[l.stops.len() - 1].town)))).collect()
    }
    pub fn records(&self) -> Records { Records { years: self.years.clone(), tally: self.tally.clone() } }
}

impl Map {
    pub fn chunk(&self, index: u32, what: u8) -> Chunk {
        let cols = self.w.div_ceil(CHUNK);
        let (cx, cy) = (index as usize % cols * CHUNK, index as usize / cols * CHUNK);
        let mut o = Chunk { index, what, shape: Vec::with_capacity(CHUNK * CHUNK), flow: Vec::with_capacity(CHUNK * CHUNK), owner: Vec::with_capacity(CHUNK * CHUNK), bytes: Vec::with_capacity(CHUNK * CHUNK) };
        for y in cy..(cy + CHUNK).min(self.h) { for x in cx..(cx + CHUNK).min(self.w) {
            let c = y * self.w + x;
            // Flood water is folded into the water level; the picture does not care where water came from.
            let over = self.flood[c] > 0.03;
            let wet = if over { self.water[c].max(self.height[c] + self.flood[c] - 0.03) } else { self.water[c] };
            o.shape.push([self.height[c], wet]);
            // Flood water is on the move: dark and murky like a river, not clear like a lake.
            o.flow.push(if over && self.flow[c] == [0, 0] && self.water[c] < self.height[c] { [6, 5] } else { self.flow[c] });
            o.owner.push(self.owner[c]);
            // A road under flood water is out of sight; only real rivers get bridges.
            let road = if self.flood[c] > 0.03 && self.water[c] - self.height[c] < crate::path::SHALLOW { 0 } else { self.road[c] };
            o.bytes.push([self.biome[c], self.temp[c], self.moist[c], self.fert[c], self.grass[c], self.tree[c], self.tree_size[c], self.ore[c] * (self.ore_left[c] > 0) as u8, self.wear[c], road, self.scorch[c], self.rad[c], self.crop[c], self.plot[c], (self.occ[c] != 0 || self.rail[c] != 0 || self.road[c] != 0) as u8]);
        } }
        o
    }
}
