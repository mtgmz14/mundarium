//! The world and its heartbeat. Behaviour lives in the sibling modules as further `impl World` blocks.
use crate::chronicle::*;
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::path::{DAMP, FORD, Pather, SWUM, Way, label_land};
use crate::util::*;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldCfg {
    pub map: MapCfg,
    pub name: String,
    /// Tribes of each people placed at the start.
    pub tribes: [u8; 4],
    /// Natural disasters: 0 never, 1 rare, 2 often.
    pub disasters: u8,
    /// When a people dies out, a boat of strangers may one day land.
    pub newcomers: bool,
}
impl Default for WorldCfg {
    fn default() -> Self { WorldCfg { map: MapCfg::default(), name: "Mundarium".into(), tribes: [2, 2, 2, 2], disasters: 1, newcomers: true } }
}

/// Buckets of nearby creatures, rebuilt every tick.
#[derive(Default)]
pub struct Grid { cols: usize, rows: usize, start: Vec<u32>, items: Vec<(u32, Vec2)>, tmp: Vec<(u32, Vec2)> }
impl Grid {
    const SIDE: f32 = 6.0;
    pub fn build(&mut self, w: usize, h: usize, it: impl Iterator<Item = (u32, Vec2)>) {
        self.cols = (w as f32 / Self::SIDE) as usize + 1;
        self.rows = (h as f32 / Self::SIDE) as usize + 1;
        self.tmp.clear();
        self.tmp.extend(it);
        self.start.clear();
        self.start.resize(self.cols * self.rows + 1, 0);
        let bucket = |p: Vec2| ((p.y / Self::SIDE) as usize).min(self.rows - 1) * self.cols + ((p.x / Self::SIDE) as usize).min(self.cols - 1);
        for &(_, p) in &self.tmp { self.start[bucket(p) + 1] += 1; }
        for i in 1..self.start.len() { self.start[i] += self.start[i - 1]; }
        self.items.clear();
        self.items.resize(self.tmp.len(), (0, Vec2::ZERO));
        let mut at = self.start.clone();
        for &(s, p) in &self.tmp { let b = bucket(p); self.items[at[b] as usize] = (s, p); at[b] += 1; }
    }
    /// Slots within `r` of `p` together with the squared distance.
    pub fn near(&self, p: Vec2, r: f32) -> Vec<(u32, f32)> {
        let mut out = vec![];
        if self.start.is_empty() { return out; }
        let lo = |v: f32| (v / Self::SIDE).max(0.0) as usize;
        for y in lo(p.y - r)..=lo(p.y + r).min(self.rows - 1) {
            for x in lo(p.x - r)..=lo(p.x + r).min(self.cols - 1) {
                let b = y * self.cols + x;
                for &(s, q) in &self.items[self.start[b] as usize..self.start[b + 1] as usize] {
                    let d = q.distance_squared(p);
                    if d <= r * r { out.push((s, d)); }
                }
            }
        }
        out
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct YearStat { pub year: u32, pub people: [u32; 4], pub towns: u16, pub states: u16, pub wars: u16, pub beasts: u16, pub trees: u32, pub epoch: u8, pub births: u32, pub deaths: u32 }

/// Totals since the beginning, for the statistics page and for balancing.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tally {
    pub births: u32, pub deaths: u32, pub by_age: u32, pub by_hunger: u32, pub by_illness: u32, pub by_battle: u32, pub by_peril: u32, pub by_beast: u32,
    pub wars: u32, pub battles: u32, pub raids: u32, pub taken: u32, pub sacked: u32, pub revolts: u32, pub splits: u32, pub fallen: u32, pub dark: u32,
    pub founded: u32, pub lost: u32, pub plagues: u32, pub famines: u32, pub unions: u32, pub alliances: u32, pub trades: u32, pub moves: u32,
    /** By people: wars begun, towns taken, towns lost, fallen in battle. */ pub began: [u32; 4], pub took: [u32; 4], pub gave: [u32; 4], pub slain: [u32; 4],
}

#[derive(Serialize, Deserialize)]
pub struct World {
    pub cfg: WorldCfg,
    pub tick: u64,
    pub rng: Rng,
    pub map: Map,
    pub people: Pool<Person>,
    pub beasts: Pool<Animal>,
    pub buildings: Pool<Building>,
    pub fields: Pool<Field>,
    pub towns: Pool<Town>,
    pub states: Pool<State>,
    pub parties: Pool<Party>,
    pub wars: Vec<War>,
    pub clouds: Vec<Cloud>,
    pub hazards: Vec<Hazard>,
    pub wind: Vec2,
    /// Slow swings of the climate, each about `-1..1`.
    pub warm: f32,
    pub wet: f32,
    /// Ash and soot in the air: dims the sun and chills the world.
    pub gloom: f32,
    /// Time of day, 0 midnight, 0.5 noon. Advances with real time, see [`World::set_pace`].
    pub day: f32,
    pub pace: f32,
    pub chronicle: Chronicle,
    pub years: Vec<YearStat>,
    pub tally: Tally,
    pub plague: Option<Plague>,
    pub plagued_until: u64,
    pub best_epoch: u8,
    pub gone: [bool; 4],
    pub herds: u32,
    pub burning: Vec<u32>,
    pub flooded: Vec<u32>,
    pub molten: Vec<u32>,
    pub gassed: Vec<u32>,
    pub land: Vec<u16>,
    pub land_stale: bool,
    pub routes: BTreeMap<(u32, u32, bool), (u64, Vec<u32>)>,
    pub scars: Vec<(Vec2, f32, u64)>,
    pub lore: crate::lore::Lore,
    pub rails: crate::rail::Rails,
    /// Always the last of the stored fields, see [`crate::save`].
    pub fleet: crate::air::Fleet,
    #[serde(skip)]
    pub pather: Pather,
    #[serde(skip)]
    pub crowd: Grid,
    #[serde(skip)]
    pub herd: Grid,
    #[serde(skip)]
    pub fx: Vec<Fx>,
    /// What is currently destroying things, so that those buried under a roof are counted to the right cause.
    #[serde(skip)]
    pub peril: Option<Peril>,
    /// Houses that have come down, counted while a calamity is at work.
    #[serde(skip)]
    pub razed: u32,
    /// When a power that is held down last showed its sign.
    #[serde(skip)]
    pub signed: Option<u64>,
    /// When the land was last given another shape by hand.
    #[serde(skip)]
    pub shaped: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Plague { pub since: u64, pub dead: u32, pub deadly: f32, pub catch: f32, pub cases: u32, pub divine: bool }

/// Time spent in the parts of a tick, for the lab. Nothing in the world depends on it.
#[cfg(feature = "laps")]
pub mod laps {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    /// How many parts are told apart.
    pub const PARTS: usize = 17;
    pub const NAMES: [&str; PARTS] = ["index", "sky", "hazards", "elements", "ecology", "people", "beasts", "parties", "towns", "states", "rivers", "- think", "- act", "- crowding", "- routes", "railways", "airships"];
    pub static T: [AtomicU64; PARTS] = [const { AtomicU64::new(0) }; PARTS];
    pub fn add(i: usize, t: std::time::Instant) { T[i].fetch_add(t.elapsed().as_nanos() as u64, Relaxed); }
    pub fn take() -> [f64; PARTS] { std::array::from_fn(|i| T[i].swap(0, Relaxed) as f64 / 1e6) }
}
#[macro_export]
macro_rules! lap {
    ($i:expr, $e:expr) => {{ #[cfg(feature = "laps")] let t = std::time::Instant::now(); let r = $e; #[cfg(feature = "laps")] $crate::world::laps::add($i, t); r }};
}

/// A house whose ground rises and falls by more than this cannot stand.
pub(crate) const TORN: f32 = 1.45;
/// Nor can anything but a landing stage and a mine stand in so much water that has come to stay.
const DROWNED: f32 = 0.12;

impl World {
    pub fn new(cfg: WorldCfg) -> World {
        let map = crate::worldgen::generate(&cfg.map);
        let mut w = World {
            rng: Rng::new(cfg.map.seed ^ 0x005e_ed0f_11fe), tick: 0, people: Pool::default(), beasts: Pool::default(), buildings: Pool::default(), fields: Pool::default(),
            towns: Pool::default(), states: Pool::default(), parties: Pool::default(), wars: vec![], clouds: vec![], hazards: vec![], wind: vec2(0.05, 0.015), warm: 0.0, wet: 0.0, gloom: 0.0,
            day: 0.36, pace: 1.0, chronicle: Chronicle::default(), years: vec![], tally: Tally::default(), plague: None, plagued_until: 0, best_epoch: 0, gone: [false; 4], herds: 0,
            burning: vec![], flooded: vec![], molten: vec![], gassed: vec![], land: vec![], land_stale: false, routes: BTreeMap::new(), scars: vec![], lore: Default::default(), rails: Default::default(), fleet: Default::default(),
            pather: Pather::default(), crowd: Grid::default(), herd: Grid::default(), fx: vec![], peril: None, razed: 0, signed: None, shaped: 0, map, cfg,
        };
        w.land = label_land(&w.map);
        w.stock_beasts();
        for (k, n) in w.cfg.tribes.into_iter().enumerate() {
            for _ in 0..n { let c = Culture::from_u8(k as u8); if let Some(cell) = w.birthplace(c, 40.0) { w.found_tribe(c, w.map.center(cell), 30, true); } }
        }
        w.index();
        w.record_year();
        w
    }

    /// Puts back what saves leave out.
    pub fn after_load(&mut self) {
        self.map.after_load();
        // Up to the second beta a field that had been given up left its furrows behind for ever.
        let mut tilled = vec![false; self.map.len()];
        for (_, f) in self.fields.iter() { for &c in &f.cells { tilled[c as usize] = true; } }
        for (crop, tilled) in self.map.crop.iter_mut().zip(tilled) { if !tilled { *crop = 0; } }
        self.claim_strips();
        let walls: Vec<Vec2> = self.buildings.iter().filter(|(_, b)| b.kind.barrier() && b.ruin == 0).map(|(_, b)| b.pos).collect();
        for p in walls { self.fence_off(p); }
        self.index();
    }

    #[inline] pub fn year(&self) -> u32 { (self.tick / YEAR) as u32 }
    /// Position in the year: 0 start of spring, 0.25 summer, 0.5 autumn, 0.75 winter.
    #[inline] pub fn season(&self) -> f32 { (self.tick % YEAR) as f32 / YEAR as f32 }
    /// Warmth of the season relative to the yearly mean, in degrees.
    pub fn season_heat(&self) -> f32 { 9.5 * m::cos((self.season() - 0.40) * std::f32::consts::TAU) + self.warm * 1.6 - self.gloom * 9.0 }
    #[inline] pub fn celsius_now(&self, c: usize) -> f32 { self.map.celsius(c) + self.season_heat() }
    /// 1 at deep night, 0 by day. Fades out at high speeds, when a night would last for years.
    pub fn night(&self) -> f32 { let sun = -m::cos(self.day * std::f32::consts::TAU); smooth(0.05, -0.25, sun) / self.pace.max(1.0) }
    /// Tells the simulation how fast it is being played, so that days keep their length in real time.
    pub fn set_pace(&mut self, pace: f32) { self.pace = pace.max(0.1); }

    pub fn tick(&mut self) {
        self.tick += 1;
        // A night passes three times as fast as a day: it takes about a fifth of the time.
        let sun = -m::cos(self.day * std::f32::consts::TAU);
        let haste = 0.72 + 1.38 * smooth(0.0, -0.3, sun);
        self.day = (self.day + haste / (DAY_SECONDS * TICKS_PER_SEC * self.pace)).fract();
        lap!(0, self.index());
        lap!(1, self.sky_step());
        lap!(2, self.hazard_step());
        lap!(3, self.element_step());
        lap!(10, self.river_step());
        lap!(4, self.ecology_step());
        lap!(5, self.people_step());
        lap!(6, self.beast_step());
        lap!(7, self.party_step());
        lap!(8, self.town_step());
        lap!(9, self.state_step());
        lap!(15, self.rail_step());
        lap!(16, self.air_step());
        if self.land_stale && self.tick % 64 == 0 { self.land = label_land(&self.map); self.land_stale = false; self.routes.clear(); }
        if self.tick % YEAR == 0 { self.record_year(); }
        if self.fx.len() > 4000 { self.fx.drain(..2000); }
    }

    fn index(&mut self) {
        let (w, h) = (self.map.w, self.map.h);
        self.crowd.build(w, h, self.people.iter().filter(|(_, p)| !p.inside).map(|(i, p)| (i.slot() as u32, p.pos)));
        self.herd.build(w, h, self.beasts.iter().map(|(i, a)| (i.slot() as u32, a.pos)));
    }

    fn record_year(&mut self) {
        let mut s = YearStat { year: self.year(), towns: self.towns.len() as u16, states: self.states.len() as u16, wars: self.wars.len() as u16, epoch: self.best_epoch, births: self.tally.births, deaths: self.tally.deaths, ..Default::default() };
        for (_, p) in self.people.iter() { s.people[p.culture as usize] += 1; }
        s.beasts = self.beasts.iter().filter(|(_, b)| b.town.none()).count() as u16;
        s.trees = self.map.tree.iter().filter(|&&t| t != 0 && t != Tree::Dead as u8).count() as u32;
        for k in 0..4 {
            if s.people[k] > 0 { self.gone[k] = false; }
            else if !self.gone[k] && self.years.last().is_some_and(|y| y.people[k] > 0) {
                self.gone[k] = true;
                self.note(vec2(self.map.w as f32, self.map.h as f32) * 0.5, 5, Id::NONE, Fact::PeopleGone { culture: Culture::from_u8(k as u8) });
            }
        }
        self.years.push(s);
        if self.years.len() > 2400 { let mut k = 0; self.years.retain(|_| { k += 1; k % 2 == 0 || k > 2000 }); }
        self.scars.retain(|s| s.2 > self.tick);
        self.clime_step();
        self.count_heads();
        if self.cfg.newcomers { self.newcomers(); }
    }

    /// Writes something into the chronicle. What is worth a line depends on what else is going on: after a quiet year and a half
    /// a skirmish, a bear at the edge of a village or a craft learnt from the neighbours is news as well.
    pub fn note(&mut self, pos: Vec2, weight: u8, state: Id, fact: Fact) {
        // Among a few villages any fight is talked about, and the silence lasts less long before small news are told.
        let young = self.towns.len() < 40;
        let silence = if young && !matches!(fact, Fact::TownFounded { .. }) { YEAR * 7 / 10 } else { YEAR * 3 / 2 };
        let told = weight == 1 && (young && matches!(fact, Fact::Raid { .. } | Fact::Battle { .. } | Fact::Alliance { .. } | Fact::AllianceBroken { .. })
            || !self.chronicle.entries.iter().rev().take_while(|e| e.tick + silence > self.tick).any(|e| e.weight > 1));
        self.chronicle.add(Entry { tick: self.tick, pos, weight: weight + told as u8, fact, state });
    }
    pub fn town_name(&self, id: Id) -> String { self.towns.get(id).map(|t| t.name.clone()).unwrap_or_default() }
    pub fn state_name(&self, id: Id) -> String { self.states.get(id).map(|s| s.name.clone()).unwrap_or_default() }
    #[inline] pub fn state_of(&self, p: &Person) -> Id { self.towns.get(p.town).map_or(Id::NONE, |t| t.state) }
    pub fn at_war(&self, a: Id, b: Id) -> bool { a != b && self.wars.iter().any(|w| (w.a == a && w.b == b) || (w.a == b && w.b == a)) }
    pub fn knows(&self, state: Id, t: Tech) -> bool { self.states.get(state).is_some_and(|s| s.known.has(t)) }

    /// Closest town to a point, optionally within a distance.
    pub fn nearest_town(&self, p: Vec2, max: f32) -> Option<Id> {
        self.towns.iter().map(|(i, t)| (i, t.pos.distance_squared(p))).filter(|x| x.1 <= max * max).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }
    /// The town whose land this is, or the nearest one within reach.
    pub fn host(&self, p: Vec2, max: f32) -> Option<Id> {
        let own = if self.map.inside(p) { self.map.owner[self.map.cell(p)] as usize } else { 0 };
        self.towns.id_at(own).or_else(|| self.nearest_town(p, max))
    }
    pub fn near_name(&self, p: Vec2) -> String { self.host(p, 1e9).map(|t| self.town_name(t)).unwrap_or_default() }

    /// Path between cells, or `None` when the way is blocked. `far` allows long searches.
    pub fn route(&mut self, from: Vec2, to: usize, sail: bool, far: bool) -> Option<Vec<u32>> {
        let a = self.map.cell(from);
        if !sail && self.land[a] != 0 && self.land[to] != 0 && self.land[a] != self.land[to] { return None; }
        lap!(14, self.pather.find(&self.map, a, to, if sail { Way::Sail } else { Way::Foot }, if far { 90_000 } else { 2600 }))
    }
    /// The way home, or to anybody who would take somebody in: on foot, or else through a river that is not too wide. Tells
    /// whether one has to swim. The search goes no farther than makes sense for the distance, as it is often in vain.
    pub fn way_home(&mut self, from: Vec2, to: usize) -> Option<(Vec<u32>, bool)> {
        let a = self.map.cell(from);
        let d = from.distance(self.map.center(to));
        let most = ((d * d * 6.0) as usize + 6000).min(90_000);
        if (self.land[a] == 0 || self.land[to] == 0 || self.land[a] == self.land[to]) && let Some(p) = lap!(14, self.pather.find(&self.map, a, to, Way::Foot, most)) { return Some((p, false)); }
        let p = lap!(14, self.pather.find(&self.map, a, to, Way::Swim, most.min(30_000)))?;
        let deep = p.iter().filter(|&&c| self.map.road[c as usize] == 0 && self.map.depth(c as usize) > FORD).count();
        (deep <= SWUM).then_some((p, true))
    }
    /// Path between two towns, remembered for a few years because caravans reuse it.
    pub fn town_route(&mut self, a: Id, b: Id, sail: bool) -> Option<Vec<u32>> {
        let k = (a.0, b.0, sail);
        if let Some((t, p)) = self.routes.get(&k) && self.tick - t < YEAR * 4 { return if p.is_empty() { None } else { Some(p.clone()) }; }
        let (pa, pb) = (self.towns.get(a)?.pos, self.map.cell(self.towns.get(b)?.pos));
        let p = self.route(pa, pb, sail, true);
        if self.routes.len() > 500 { let old = self.tick.saturating_sub(YEAR * 2); self.routes.retain(|_, v| v.0 > old); }
        self.routes.insert(k, (self.tick, p.clone().unwrap_or_default()));
        p
    }

    // ---- births and deaths -------------------------------------------------------------------------------

    pub fn person(&mut self, culture: Culture, pos: Vec2, age: f32, female: bool) -> Person {
        let seed = self.rng.next() as u32;
        let mut traits = 0u16;
        for _ in 0..self.rng.int(1, 3) { self.add_trait(&mut traits); }
        Person {
            pos, prev: pos, seen: Vec2::ZERO, dir: vec2(0.0, 1.0), born: self.tick as i64 - (age * YEAR as f32) as i64, seed, line: self.rng.next() as u32, female, culture, town: Id::NONE, home: Id::NONE, mother: Id::NONE, father: Id::NONE,
            spouse: Id::NONE, kids: vec![], born_kids: 0, job: Job::None, traits, hp: 100.0, hunger: 0.0, tired: self.rng.f() * 0.6, mood: 0.6, sick: 0, immune_until: 0, dose: 0.0, plan: Plan::None, stage: 0, cell: 0, goal: Id::NONE,
            until: self.tick + self.rng.below(30) as u64, path: vec![], load: None, party: Id::NONE, inside: false, act: Act::Stand, renown: 0, kills: 0, purse: 0.0, story: vec![(self.year(), Life::Born)], favourite: false,
        }
    }
    pub fn add_trait(&mut self, traits: &mut u16) {
        let t = 1u16 << self.rng.below(16);
        if tr::OPPOSED.iter().any(|&(a, b)| (t == a && *traits & b != 0) || (t == b && *traits & a != 0)) { return; }
        *traits |= t;
    }

    pub fn kill(&mut self, id: Id, fate: Fate) {
        let Some(p) = self.people.get(id) else { return };
        let (pos, town, spouse, party, age) = (p.pos, p.town, p.spouse, p.party, p.age(self.tick));
        let (name, female, home, kids) = (p.name(), p.female, p.home, p.kids.clone());
        let year = self.year();
        if let Some(s) = self.people.get_mut(spouse) { s.spouse = Id::NONE; s.mood *= 0.4; s.story.push((year, Life::Widowed)); }
        for k in kids { if let Some(k) = self.people.get_mut(k) { k.mood *= 0.6; } }
        if let Some(b) = self.buildings.get_mut(home) { b.tenants = b.tenants.saturating_sub(1); }
        if let Some(q) = self.parties.get_mut(party) { q.men.retain(|&m| m != id); if fate == Fate::Battle { q.lost += 1; } }
        self.tally.deaths += 1;
        match fate { Fate::Age | Fate::Birth => self.tally.by_age += 1, Fate::Hunger => self.tally.by_hunger += 1, Fate::Illness | Fate::Sudden => self.tally.by_illness += 1, Fate::Battle | Fate::Wound => self.tally.by_battle += 1, Fate::Peril(_) => self.tally.by_peril += 1, Fate::Beast => self.tally.by_beast += 1 }
        if fate == Fate::Illness && let Some(p) = &mut self.plague { p.dead += 1; }
        if fate == Fate::Hunger { self.starved(town); }
        // Where no rain falls, the drought is to blame.
        if fate == Fate::Hunger && let Some(Hazard::Drought { dead, .. }) = self.hazards.iter_mut().find(|h| matches!(h, Hazard::Drought { pos: c, r, .. } if c.distance(pos) < r + 5.0)) { dead.add(1, 0); }
        if let Fate::Peril(p) = fate && self.peril.is_none() { self.lose(p, pos, 1, 0); }
        if let Some(t) = self.towns.get_mut(town) {
            if let Some(i) = t.people.iter().position(|&x| x == id) { t.people.swap_remove(i); }
            t.stats_dead += 1;
            let state = t.state;
            if self.states.get(state).is_some_and(|s| s.leader == id) {
                let st = self.state_name(state);
                // Rulers of small states come and go unnoticed, unless something happens to them.
                let (great, large) = (self.notable(state, 3), self.states[state].towns.len() > 4);
                let weight = if matches!(fate, Fate::Age | Fate::Illness | Fate::Sudden | Fate::Birth) { 1 + great as u8 } else { 1 + (great || self.states[state].towns.len() > 1) as u8 + (great && large) as u8 };
                self.note(pos, weight, state, Fact::LeaderDied { name, female, state: st, age: age as u16, fate });
            }
        }
        self.mourn(town, fate);
        if !matches!(fate, Fate::Age | Fate::Sudden) { self.fx.push(Fx::Death(pos)); }
        if fate == Fate::Beast { self.mauled(pos, town); }
        self.people.remove(id);
    }

    /// Word of the first victim spreads; after that nobody is surprised for a while.
    fn mauled(&mut self, pos: Vec2, town: Id) {
        let Some(t) = self.towns.get(town) else { return };
        let (name, state) = (t.name.clone(), t.state);
        if self.chronicle.since(self.tick.saturating_sub(YEAR * 3), |f| matches!(f, Fact::Mauled { .. })) || self.chronicle.since(self.tick.saturating_sub(YEAR * 15), |f| matches!(f, Fact::Mauled { town, .. } if *town == name)) { return; }
        let bear = self.herd.near(pos, 4.0).iter().filter_map(|&(s, _)| self.beasts.at(s as usize)).any(|b| b.kind == Beast::Bear);
        self.note(pos, 1, state, Fact::Mauled { town: name, bear });
    }

    /// Hurts someone; returns true if they died of it.
    pub fn hurt(&mut self, id: Id, dmg: f32, fate: Fate) -> bool {
        let Some(p) = self.people.get_mut(id) else { return false };
        p.hp -= dmg * if p.is(tr::HARDY) { 0.8 } else if p.is(tr::FRAIL) { 1.25 } else { 1.0 };
        if p.hp <= 0.0 { self.kill(id, fate); return true; }
        false
    }
    /// Makes everyone near a place run away from it.
    pub fn scare(&mut self, from: Vec2, r: f32, ticks: u64) {
        for (s, _) in self.crowd.near(from, r) {
            let Some(id) = self.people.id_at(s as usize) else { continue };
            let p = &self.people[id];
            if p.party.some() || matches!(p.plan, Plan::Fight | Plan::Douse) || (p.plan == Plan::Flee && p.until > self.tick) || self.aboard(p) { continue; }
            self.flee(id, from, ticks);
        }
        for (s, _) in self.herd.near(from, r) {
            let Some(at) = self.beasts.at(s as usize).map(|a| a.pos) else { continue };
            let to = self.flight(at, at + (at - from).normalize_or(Vec2::X) * 12.0);
            if let Some(a) = self.beasts.at_mut(s as usize) { a.goal = to; a.run = true; a.until = self.tick + ticks; }
        }
    }
    pub fn flee(&mut self, id: Id, from: Vec2, ticks: u64) {
        let pos = self.people[id].pos;
        let away = (pos - from).normalize_or(Vec2::X);
        let turn = self.rng.range(-0.7, 0.7);
        let d = vec2(away.x - away.y * turn, away.y + away.x * turn).normalize_or(away);
        let mut goal = None;
        for k in [11.0, 7.0, 4.0] {
            let c = self.map.cell(pos + d * k);
            if self.map.depth(c) < 0.5 && self.map.occ[c] == 0 { goal = Some(c); break; }
        }
        let path = goal.and_then(|g| self.route(pos, g, false, false)).unwrap_or_default();
        let now = self.tick;
        let p = &mut self.people[id];
        p.inside = false; p.load = None; p.plan = Plan::Flee; p.stage = 0; p.path = path; p.until = now + ticks; p.act = Act::Run;
    }

    // ---- land --------------------------------------------------------------------------------------------

    /// Changes the ground height and keeps water, plants, fields and buildings consistent with it.
    pub fn set_height(&mut self, c: usize, h: f32) {
        let h = h.clamp(-16.0, 52.0);
        self.map.height[c] = h;
        self.map.mark_wide(c, DIRTY_SHAPE | DIRTY_GROUND);
        self.land_stale = true;
    }
    /// Lets the sea in or out after the ground moved. `cells` are the cells that changed.
    pub fn resettle_water(&mut self, cells: &[usize]) {
        let mut open = vec![];
        let mut breached = vec![];
        for &c in cells {
            let h = self.map.height[c];
            if self.map.water[c] > NO_WATER && h >= self.map.water[c] - 0.02 { self.map.water[c] = NO_WATER; self.map.flow[c] = [0; 2]; self.after_water(c); }
            if self.map.water[c] == NO_WATER {
                let around: Vec<usize> = self.map.neighbors4(c).collect();
                if h < -0.05 && around.iter().any(|&n| self.map.water[n] == 0.0) { open.push(c); }
                else if let Some(&n) = around.iter().filter(|&&n| self.map.water[n] > 0.0 && self.map.water[n] > h + 0.25).max_by_key(|&&n| self.map.flow[n] == [0, 0]) { breached.push((c, n)); }
            }
        }
        self.let_sea_in(open);
        // One breach may have let the water out for all of them.
        for (c, by) in breached { if self.map.water[c] == NO_WATER && self.map.water[by] > self.map.height[c] + 0.25 { self.break_shore(by); } }
    }
    /// The sea runs into these cells and on from there, over all that lies lower.
    pub(crate) fn let_sea_in(&mut self, mut open: Vec<usize>) {
        while let Some(c) = open.pop() {
            if self.map.water[c] == 0.0 || self.map.height[c] >= -0.02 { continue; }
            self.map.water[c] = 0.0; self.map.flow[c] = [0; 2]; self.map.flood[c] = 0.0;
            self.after_water(c);
            open.extend(self.map.neighbors4(c).filter(|&n| self.map.water[n] != 0.0 && self.map.height[n] < -0.05));
        }
    }
    /// Refreshes everything that depends on whether a cell is wet.
    pub fn after_water(&mut self, c: usize) {
        self.land_stale = true;
        self.map.classify(c);
        if self.map.is_water(c) { self.clear_cell(c); }
        self.map.mark_wide(c, 0xff);
    }
    /// Removes plants, crops and roads, for instance under water or lava.
    pub fn clear_cell(&mut self, c: usize) {
        if self.map.tree[c] != 0 { self.map.tree[c] = 0; self.map.tree_size[c] = 0; }
        self.map.grass[c] = 0; self.map.crop[c] = 0; self.map.wear[c] = 0; self.map.road[c] = 0; self.map.fire[c] = 0;
        self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
    }

    /// Finds the way downhill from a spring, filling hollows on the way, and lets a river run there.
    pub fn dig_river(&mut self, from: usize, flow: f32) -> bool {
        use std::cmp::Reverse;
        let mut heap = std::collections::BinaryHeap::new();
        let mut parent: BTreeMap<usize, usize> = BTreeMap::new();
        let salt = (from as u32).wrapping_mul(7919);
        let key = |m: &Map, c: usize| { let (x, y) = m.xy(c); ((m.height[c] + fbm(x as f32 / 9.0, y as f32 / 9.0, 2, salt) * 0.5) * 1024.0) as i64 };
        heap.push(Reverse((key(&self.map, from), 0u32, from)));
        parent.insert(from, from);
        let (mut end, mut n) = (None, 0u32);
        while let Some(Reverse((_, _, c))) = heap.pop() {
            n += 1;
            if n > 24_000 { return false; }
            let (x, y) = self.map.xy(c);
            if c != from && (self.map.water[c] > NO_WATER || x == 0 || y == 0 || x as usize == self.map.w - 1 || y as usize == self.map.h - 1) { end = Some(c); break; }
            let next: Vec<usize> = self.map.neighbors8(c).filter(|i| !parent.contains_key(i)).collect();
            for i in next { parent.insert(i, c); heap.push(Reverse((key(&self.map, i), n, i))); }
        }
        let Some(end) = end else { return false };
        let mut path = vec![end as u32];
        let mut c = end;
        while c != from { c = parent[&c]; path.push(c as u32); }
        path.reverse();
        // The bed must fall all the way: cut through whatever stands higher downstream.
        let mut bed: Vec<f32> = path.iter().map(|&c| self.map.height[c as usize]).collect();
        for i in 1..bed.len() { bed[i] = bed[i].min(bed[i - 1]); }
        let base: BTreeMap<usize, f32> = path.iter().map(|&c| c as usize).zip(bed).collect();
        let before: Vec<usize> = path.iter().flat_map(|&c| self.map.disc(self.map.center(c as usize), 6.0)).map(|x| x.0).collect();
        crate::worldgen::carve(&mut self.map, &path, 0, |_| flow, |c| base[&c]);
        self.map.rivers.push(River { path, flow });
        let mut cells = before;
        cells.sort_unstable();
        cells.dedup();
        self.wetted(&cells);
        true
    }

    // ---- structures --------------------------------------------------------------------------------------

    pub fn footprint(&self, kind: Kind, pos: Vec2) -> Vec<usize> {
        let h = kind.half();
        if h < 0.7 { return vec![self.map.cell(pos)]; }
        self.map.disc(pos, h + 0.12).into_iter().map(|x| x.0).collect()
    }
    pub fn add_building(&mut self, kind: Kind, town: Id, pos: Vec2, angle: f32, culture: Culture, epoch: u8, done: f32) -> Id {
        let cells = self.footprint(kind, pos);
        // Rubble is cleared away first.
        let rubble: Vec<Id> = self.buildings.iter().filter(|(_, b)| b.ruin > 0 && b.pos.distance(pos) < kind.half() + b.kind.half() * 0.7).map(|x| x.0).collect();
        for r in rubble { self.remove_building(r); }
        // Level the ground so that nothing hovers or sinks.
        if kind.half() > 0.7 && kind != Kind::Dock {
            let avg = cells.iter().map(|&c| self.map.height[c]).sum::<f32>() / cells.len().max(1) as f32;
            for &c in &cells { let h = lerp(self.map.height[c], avg, 0.85); self.map.height[c] = h; self.map.mark_wide(c, DIRTY_SHAPE); }
        }
        for &c in &cells {
            if self.map.crop[c] != 0 { self.unplough(c); }
            if self.map.tree[c] != 0 { self.map.tree[c] = 0; }
            self.map.grass[c] = self.map.grass[c].min(60);
            self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
        }
        // So are the trees around it, whose branches would grow through its walls, and through the scaffolding before.
        let around: Vec<usize> = cells.iter().flat_map(|&c| self.map.neighbors4(c)).chain(self.map.disc(pos, kind.half() + 0.7).into_iter().map(|x| x.0)).filter(|&c| self.map.tree[c] != 0).collect();
        for c in around { (self.map.tree[c], self.map.tree_size[c]) = (0, 0); self.map.mark(c, DIRTY_TREES); }
        let seed = self.rng.next() as u16;
        let id = self.buildings.add(Building { kind, town, pos, angle, culture, epoch, seed, done, hp: 1.0, fire: 0.0, tenants: 0, ruin: 0, since: self.tick });
        if kind != Kind::Gate { for c in cells { self.map.occ[c] = id.slot() as u32; } }
        if let Some(t) = self.towns.get_mut(town) { t.buildings.push(id); }
        if kind.barrier() { self.fence_off(pos); }
        id
    }
    pub fn remove_building(&mut self, id: Id) {
        self.vacate(id);
        if let Some(b) = self.buildings.remove(id) && b.kind.barrier() { self.fence_off(b.pos); }
    }
    /// Leaves a building to itself: a ruin, until somebody needs the ground or clears it.
    pub(crate) fn forsake(&mut self, id: Id) {
        let Some(b) = self.buildings.get_mut(id) else { return };
        (b.ruin, b.town, b.tenants, b.fire) = (1, Id::NONE, 0, 0.0);
        let (pos, wall) = (b.pos, b.kind.barrier());
        if wall { self.fence_off(pos); }
    }
    /// Finds out which cells around a place a wall closes: not only those under the middles of its pieces, which touch at the
    /// corners alone where it runs aslant, but all that it passes. Through a gate there is a way, a step before it and behind it.
    pub(crate) fn fence_off(&mut self, at: Vec2) {
        let near: Vec<(bool, Vec2, Vec2)> = self.buildings.iter().filter(|(_, b)| b.kind.barrier() && b.ruin == 0 && b.pos.distance_squared(at) < 16.0).map(|(_, b)| (b.kind == Kind::Gate, b.pos, vec2(m::cos(b.angle), m::sin(b.angle)))).collect();
        for (c, _) in self.map.disc(at, 1.7) {
            self.map.fence[c] = near.iter().any(|&(gate, q, along)| !gate && (-4..=4).any(|k| self.map.cell(q + along * (k as f32 * 0.13)) == c)) as u8 * SHUT;
            for &(_, q, along) in near.iter().filter(|x| x.0) {
                let (sum, n) = (-6..=6).map(|k| q + along.perp() * (k as f32 * 0.2)).filter(|&s| self.map.cell(s) == c).fold((Vec2::ZERO, 0), |(sum, n), s| (sum + s, n + 1));
                if n > 0 { self.map.open_gate(c, sum / n as f32); }
            }
        }
    }
    /// Turns out whoever lives in a building and frees the ground under it.
    fn vacate(&mut self, id: Id) {
        let Some(b) = self.buildings.get(id) else { return };
        let (cells, town) = (self.footprint(b.kind, b.pos), b.town);
        for c in cells { if self.map.occ[c] == id.slot() as u32 { self.map.occ[c] = 0; self.map.mark(c, DIRTY_GROUND); } }
        if let Some(t) = self.towns.get_mut(town) { t.buildings.retain(|&x| x != id); }
        for s in 1..self.people.slots() { if let Some(p) = self.people.at_mut(s) && p.home == id { p.home = Id::NONE; if p.inside { p.inside = false; p.until = 0; } } }
    }
    /// How much the ground under a building of this kind rises and falls.
    pub fn relief(&self, kind: Kind, p: Vec2) -> f32 {
        let (lo, hi) = self.map.disc(p, kind.half() + 0.2).iter().fold((f32::MAX, f32::MIN), |(lo, hi), &(c, _)| (lo.min(self.map.height[c]), hi.max(self.map.height[c])));
        hi - lo
    }
    /// Whether boats can reach a landing stage: deep water beside it, neither far below nor above it, and no cliff.
    pub fn moors(&self, p: Vec2) -> bool {
        let h = self.map.height[self.map.cell(p)];
        let cliff = self.map.disc(p, 1.3).iter().any(|&(c, _)| self.map.height[c] > h + 1.3);
        !cliff && self.map.disc(p, 2.4).iter().any(|&(c, _)| self.map.water[c] > NO_WATER && self.map.depth(c) > 0.25 && (-0.7..1.2).contains(&(h - self.map.water[c])))
    }
    /// Whether something that is no landing stage stands in water that has come to stay.
    pub(crate) fn drowned(&self, b: &Building) -> bool { let c = self.map.cell(b.pos); !matches!(b.kind, Kind::Dock | Kind::Mine) && self.map.water[c] - self.map.height[c] > DROWNED }
    /// A house whose ground has slipped or been pushed up from below gives way, and so does one that a new lake has closed over, or
    /// a landing stage left high and dry.
    pub(crate) fn undermine(&mut self, id: Id, amount: f32, steep: f32) {
        let Some(b) = self.buildings.get(id) else { return };
        let stands = !self.drowned(b) && match b.kind { Kind::Dock => self.moors(b.pos), Kind::Mine => true, Kind::Wall | Kind::Tower | Kind::Gate => self.map.pitch(self.map.cell(b.pos)) < steep, k => self.relief(k, b.pos) < steep };
        if stands { return; }
        let (pos, razed) = (b.pos, self.razed);
        let was = self.peril.replace(Peril::Quake);
        self.damage(id, amount);
        self.peril = was;
        // No earthquake counts what comes down when it is over, or when a god moves the land.
        if was.is_none() && self.razed > razed { self.lose(Peril::Quake, pos, 0, 1); }
    }
    /// Damages a building; at zero it collapses with dust and debris. Its ruins lie there until somebody needs the ground or
    /// clears it, but what was hit far harder than it could bear is gone without a trace.
    pub fn damage(&mut self, id: Id, amount: f32) {
        let Some(b) = self.buildings.get_mut(id) else { return };
        b.hp -= amount;
        if b.hp > 0.0 { return; }
        let (pos, size, whole, kind, town, culture) = (b.pos, b.kind.half(), b.ruin == 0, b.kind, b.town, b.culture);
        let c = self.map.cell(pos);
        // The calamity at work brought it down, or else what burns or stands around it.
        let fire = b.fire > 0.0;
        let (done, hp) = (b.done, b.hp);
        let why = self.peril.unwrap_or(if fire { Peril::Fire } else if self.map.lava[c] > 0.0 { self.melted_by(pos) } else if self.map.flood[c] > 0.0 || self.map.is_water(c) { Peril::Flood } else { Peril::Quake });
        let burnt = fire || matches!(why, Peril::Volcano | Peril::Meteor | Peril::Bomb | Peril::Atom | Peril::Beam);
        let leaves = whole && done > 0.6 && hp > -2.5;
        let stood = whole && done > 0.3;
        self.fx.push(Fx::Crash(pos, size));
        self.razed += whole as u32;
        if stood && self.peril.is_none() { self.lose(why, pos, 0, 1); }
        for c in self.map.disc(pos, size + 0.6) { let s = &mut self.map.scorch[c.0]; *s = (*s).max(70); self.map.mark(c.0, DIRTY_GROUND); }
        // The roof comes down on whoever is inside.
        let inside: Vec<Id> = self.people.iter().filter(|(_, p)| p.inside && (p.home == id || p.goal == id)).map(|(i, _)| i).collect();
        if leaves {
            self.vacate(id);
            let b = &mut self.buildings[id];
            // Of all its life it remembers only how black it has become.
            (b.done, b.hp) = (1.0, if burnt { 0.08 } else { 0.62 });
            self.forsake(id);
        } else { self.remove_building(id); }
        for p in inside { let d = self.rng.range(10.0, 135.0); self.hurt(p, d, Fate::Peril(why)); }
        if kind == Kind::Wonder && stood { self.wonder_lost(pos, town, culture, Some(why)); }
    }
    pub fn break_building_at(&mut self, c: usize) {
        let s = self.map.occ[c] as usize;
        if s != 0 && let Some(id) = self.buildings.id_at(s) { self.damage(id, 9.0); }
        self.map.occ[c] = 0;
        if self.map.crop[c] != 0 { self.unplough(c); }
    }
    pub fn unplough(&mut self, c: usize) {
        let owner = self.map.owner[c];
        self.map.crop[c] = 0;
        self.map.mark(c, DIRTY_GROUND);
        let lose = |fields: &mut Pool<Field>, f: Id| fields.get_mut(f).is_some_and(|f| f.cells.iter().position(|&x| x as usize == c).map(|i| f.cells.swap_remove(i)).is_some());
        if self.towns.at(owner as usize).is_some_and(|t| t.fields.iter().any(|&f| lose(&mut self.fields, f))) { return; }
        // The land may have passed to another town since it was ploughed.
        let all: Vec<Id> = self.fields.iter().map(|x| x.0).collect();
        for f in all { if lose(&mut self.fields, f) { return; } }
    }
    /// Spot in front of the entrance. Where a neighbour or the water has come too close, people go in at the side.
    pub fn door(&self, id: Id) -> Option<Vec2> {
        use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
        let b = self.buildings.get(id)?;
        // A landing stage faces the water and a station the rails; builders and porters come from behind.
        let (far, front) = (b.kind.half() + 0.75, if matches!(b.kind, Kind::Dock | Kind::Station) { b.angle + PI } else { b.angle });
        let free = |p: &Vec2, most: f32| self.map.inside(*p) && { let c = self.map.cell(*p); (self.map.occ[c] == 0 || self.map.occ[c] == id.slot() as u32) && self.map.rail[c] == 0 && (self.map.depth(c) <= most || self.map.road[c] != 0) };
        let at = |a: f32| b.pos + vec2(m::cos(front + a), m::sin(front + a)) * far;
        const SIDES: [f32; 8] = [0.0, FRAC_PI_2, -FRAC_PI_2, PI, FRAC_PI_4, -FRAC_PI_4, 3.0 * FRAC_PI_4, -3.0 * FRAC_PI_4];
        // A house by a brook is entered from the dry side, even if that is not its front.
        Some(SIDES.into_iter().map(at).find(|p| free(p, DAMP)).or_else(|| SIDES.into_iter().take(4).map(at).find(|p| free(p, 0.3))).unwrap_or(b.pos))
    }

    /// Fingerprint of everything that matters for the future.
    pub fn digest(&self) -> u64 {
        let mut f = Fnv::default();
        f.bytes(&postcard::to_stdvec(self).expect("world is serialisable"));
        f.0
    }
}
