//! Daily life: moving, eating, sleeping, working, falling in love, falling ill, growing old.
use crate::chronicle::{Fact, Fate, Peril};
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::path::{DAMP, FORD, SHALLOW};
use crate::util::*;
use crate::world::{Plague, World};
use glam::{Vec2, vec2};

/// What one wader adds to the wear of the bed.
const WADED: u8 = 14;
/// How much everybody who gets over a town wall adds to what shows that a gate is missed there.
const CLIMBED: u8 = 8;
/// Cells covered per tick by an unhurried adult.
pub const PACE: f32 = 0.145;
/// Food eaten by an adult in a year.
pub const RATION: f32 = 12.0;
/// Nobody lingers on ground with more fallout than this.
pub(crate) const POISONED: u8 = 45;
const CARE: u64 = 20;

impl World {
    pub(crate) fn people_step(&mut self) {
        let now = self.tick;
        let mut think = vec![];
        let mut care = vec![];
        self.watch_trains();
        for slot in 1..self.people.slots() {
            let Some(p) = self.people.at_mut(slot) else { continue };
            p.prev = p.pos;
            if (now + slot as u64) % CARE == 0 { care.push(slot); }
            if matches!(p.plan, Plan::Party | Plan::Fight) { continue; } // moved by their party
            if let Some(&next) = p.path.last() {
                if step(p, &mut self.map, next as usize) { think.push(slot); }
            } else if now >= p.until { think.push(slot); }
        }
        self.clear_the_way();
        crate::lap!(11, for s in think { if let Some(id) = self.people.id_at(s) { self.think(id); } });
        for s in care { if let Some(id) = self.people.id_at(s) { self.care(id); } }
    }

    // ---- body and heart ----------------------------------------------------------------------------------

    fn care(&mut self, id: Id) {
        let now = self.tick;
        let p = &self.people[id];
        let (pos, town, culture, age, female) = (p.pos, p.town, p.culture, p.age(now), p.female);
        let c = self.map.cell(pos);
        let dt = CARE as f32 / YEAR as f32;

        // Food comes from the common store; whoever is far away lives off the land.
        let need = RATION * dt * if age < 14.0 { 0.6 } else { 1.0 } * if self.people[id].plan == Plan::Sleep { 0.8 } else { 1.0 };
        let mut fed = false;
        // When the barn is nearly empty some come away with nothing, and it is always the same ones.
        let last = (self.people[id].seed >> 9 & 0xff) as f32 / 255.0;
        if let Some(t) = self.towns.get_mut(town) && t.stock[0] >= need + t.people.len() as f32 * RATION * 0.03 * last { t.stock[0] -= need; t.food_out[0] += need; fed = true; }
        // Travellers know where to look. In a hungry town everybody digs for roots, and soon there are none left.
        else if self.map.grass[c] > 60 && { let road = self.people[id].party.some(); self.rng.chance(if road { 0.62 } else { 0.30 }) } { self.map.grass[c] -= 20; fed = true; }

        let rad = self.map.rad[c] as f32 / 255.0;
        let house = self.people[id].home.some();
        let cold = (-2.0 - self.celsius_now(c)).max(0.0);
        let night = self.night();
        let known = self.towns.get(town).map(|t| t.state).and_then(|s| self.states.get(s)).map_or(Known::default(), |s| s.known);
        let (tm, tblessed) = self.towns.get(town).map_or((0.5, false), |t| (t.mood, t.blessed > now));
        let p = &mut self.people[id];
        // Half a ration means half hungry, not a slow slide into starvation, so that a lean year weakens a town and only an
        // empty one kills it.
        p.hunger = if fed { p.hunger * 0.90 } else { p.hunger + (1.0 - p.hunger) * 0.075 };
        if p.hunger < 0.01 { p.hunger = 0.0; }
        if p.plan != Plan::Sleep { p.tired = (p.tired + 0.052 * (1.0 + night * 0.8)).min(1.4); }
        p.dose = (p.dose * 0.9985 + rad * 0.040).min(3.0);
        let mut loss = 0.0;
        let mut fate = Fate::Hunger;
        // The very young and the old give way first.
        if p.hunger > 0.55 { loss += (p.hunger - 0.55) * 17.0 * if (6.0..=55.0).contains(&age) { 1.0 } else { 1.9 }; }
        if cold > 0.0 && !house && !p.inside { loss += cold * 0.05; if loss < 1.0 { fate = Fate::Peril(Peril::Frost); } }
        if p.dose > 0.55 { loss += (p.dose - 0.5) * 9.0; fate = Fate::Peril(Peril::Radiation); }
        if loss == 0.0 && p.hp < 100.0 { p.hp = (p.hp + if p.sick > 0 { 0.0 } else if tblessed { 6.0 } else { 2.2 }).min(100.0); }
        let want = 0.30 + 0.32 * tm + if house { 0.12 } else { -0.05 } - p.hunger * 0.5 + if p.spouse.some() { 0.08 } else { 0.0 } + if p.is(tr::CALM) { 0.05 } else { 0.0 } - p.dose * 0.3 - if p.sick > 0 { 0.25 } else { 0.0 };
        // Joy grows slowly, grief comes at once.
        let want = want.clamp(0.0, 1.0);
        p.mood = lerp(p.mood, want, if want < p.mood { 0.12 } else { 0.05 });
        let (sick, plan, spouse) = (p.sick, p.plan, p.spouse);
        if loss > 0.0 && self.hurt(id, loss, fate) { return; }

        if sick > 0 { if self.illness(id, known, tblessed) { return; } }
        let span = culture.traits().lifespan * if known.has(Tech::Vaccines) { 1.12 } else if known.has(Tech::Medicine) { 1.06 } else { 1.0 } + if self.people[id].is(tr::HARDY) { 4.0 } else if self.people[id].is(tr::FRAIL) { -5.0 } else { 0.0 };
        let frail = 0.003 + 0.12 * m::exp((age - span) / (span * 0.10)) + if age < 3.0 { if known.has(Tech::Medicine) { 0.010 } else { 0.028 } } else { 0.0 };
        if self.rng.chance(frail * dt) { self.kill(id, if age < (span * 0.80).max(45.0) { Fate::Sudden } else { Fate::Age }); return; }

        // Swept into deep water: swim for the nearest shore.
        if self.map.depth(c) > 0.75 && !self.map.on_road(pos) && !plan.sails() && !matches!(plan, Plan::Party | Plan::Fight) && !self.people[id].inside {
            // Whoever crosses on purpose knows where to go, and gets cold all the same.
            if plan == Plan::Swim && !self.people[id].path.is_empty() { self.hurt(id, 3.0, Fate::Peril(Peril::Flood)); return; }
            let shore = self.map.disc(pos, 9.0).into_iter().filter(|&(i, _)| self.map.depth(i) < 0.4).min_by(|a, b| a.1.total_cmp(&b.1));
            if self.hurt(id, 13.0, Fate::Peril(Peril::Flood)) { return; }
            if let Some((i, _)) = shore { let p = &mut self.people[id]; p.path = vec![i as u32]; p.plan = Plan::Flee; p.until = now + 60; p.load = None; }
            return;
        }
        // Danger underfoot outranks everything else.
        if self.map.fire[c] > 0 || self.map.gas[c] > 0.05 || self.map.flood[c] > 0.4 || self.map.lava[c] > 0.02 {
            if !matches!(plan, Plan::Flee | Plan::Party | Plan::Fight) && !self.aboard(&self.people[id]) { let q = pos + self.in_disc(1.0); self.flee(id, q, 40); }
        }
        if age > 16.0 && spouse.none() && self.rng.chance(0.055) { self.court(id, age, female); }
        if female && spouse.some() && (17.0..=culture.traits().bears - 1.0).contains(&age) { self.maybe_child(id, age, town, tblessed, dt); }
    }

    /// Returns true when the patient dies.
    fn illness(&mut self, id: Id, known: Known, blessed: bool) -> bool {
        let Some(pl) = self.plague.clone() else { self.people[id].sick = 0; return false };
        let healer = self.towns.get(self.people[id].town).is_some_and(|t| t.jobs[Job::Healer as usize] > 0);
        let p = &mut self.people[id];
        let left = p.sick.saturating_sub(CARE as u16 * if blessed { 4 } else { 1 });
        p.sick = left;
        let pos = p.pos;
        // The same illness is a bad week for one and the end for another; the very young and the old bear it worst.
        let luck = hash01(p.seed as i32, (pl.since / 7) as i32, 61);
        let years = p.age(self.tick);
        let mut harm = pl.deadly * (0.5 + 2.6 * luck * luck * luck) * if !(6.0..=55.0).contains(&years) { 1.3 } else { 1.0 } * if healer { 0.75 } else { 1.0 };
        if known.has(Tech::Medicine) { harm *= 0.7; }
        if known.has(Tech::Vaccines) { harm *= 0.35; }
        if blessed { harm = 0.0; }
        if left == 0 { p.immune_until = self.tick + YEAR * 14; p.story.push(((self.tick / YEAR) as u32, Life::Healed)); if let Some(pl) = &mut self.plague { pl.cases = pl.cases.saturating_sub(1); } return false; }
        for (s, _) in self.crowd.near(pos, 2.2) { if self.rng.chance(pl.catch * 0.075) && let Some(v) = self.people.id_at(s as usize) { self.infect(v); } }
        // Sickness also spreads under one roof.
        if self.people[id].inside { let home = self.people[id].home; let town = self.people[id].town; if let Some(t) = self.towns.get(town) && !t.people.is_empty() { let v = t.people[self.rng.below(t.people.len())]; if self.people.get(v).is_some_and(|q| q.home == home) || self.rng.chance(0.12) { self.infect(v); } } }
        self.hurt(id, harm, Fate::Illness)
    }
    pub fn infect(&mut self, id: Id) {
        let now = self.tick;
        let known = self.people.get(id).map(|p| self.state_of(p)).and_then(|s| self.states.get(s)).map_or(Known::default(), |s| s.known);
        if known.has(Tech::Vaccines) && self.rng.chance(0.75) { return; }
        let Some(p) = self.people.get_mut(id) else { return };
        if p.sick > 0 || p.immune_until > now { return; }
        p.sick = 260;
        if let Some(pl) = &mut self.plague { pl.cases += 1; }
    }
    pub fn start_plague(&mut self, at: Vec2, divine: bool) {
        let deadly = self.rng.range(4.2, if divine { 9.0 } else { 7.2 });
        let catch = self.rng.range(0.7, 1.35);
        match &mut self.plague { Some(p) => { p.deadly = p.deadly.max(deadly); p.divine |= divine; } None => { self.plague = Some(Plague { since: self.tick, dead: 0, deadly, catch, cases: 0, divine }); self.tally.plagues += 1; let near = self.near_name(at); let st = self.nearest_town(at, 40.0).and_then(|t| self.towns.get(t)).map_or(Id::NONE, |t| t.state); self.note(at, 4, st, Fact::PlagueBegan { town: near }); } }
    }

    fn court(&mut self, id: Id, age: f32, female: bool) {
        let p = &self.people[id];
        let (mother, father, town) = (p.mother, p.father, p.town);
        let Some(t) = self.towns.get(town) else { return };
        if t.people.len() < 2 { return; }
        // In a small place everyone is a cousin, so the young also look around in the next towns of their people.
        let small = t.people.len() < 60;
        let from = if small && self.rng.chance(0.5) { self.kin_town(town).unwrap_or(town) } else { town };
        for _ in 0..5 {
            let t = &self.towns[from];
            let o = t.people[self.rng.below(t.people.len())];
            let Some(q) = self.people.get(o) else { continue };
            if from != town && (q.party.some() || q.job == Job::Leader || q.sick > 0) { continue; }
            let a = q.age(self.tick);
            if q.female == female || q.spouse.some() || a < 16.0 || (a - age).abs() > 9.0 { continue; }
            if (mother.some() && q.mother == mother) || (father.some() && q.father == father) || q.mother == id || q.father == id || mother == o || father == o { continue; }
            let year = self.year();
            let line = if female { q.line } else { self.people[id].line };
            for (a, b) in [(id, o), (o, id)] { let p = &mut self.people[a]; p.spouse = b; p.mood = (p.mood + 0.3).min(1.0); p.line = line; p.story.push((year, Life::Married)); }
            let pos = self.people[id].pos;
            self.fx.push(Fx::Wed(pos));
            // They settle where there is more room.
            if from != town {
                let stay = self.people[id].job == Job::Leader || self.people[id].party.some() || self.free_rooms(town) >= self.free_rooms(from);
                if stay { self.move_in(o, town); } else { self.move_in(id, from); }
            }
            return;
        }
    }
    /// Another town of the same people that can be reached and is not an enemy's. Riders know each other from afar.
    fn kin_town(&mut self, town: Id) -> Option<Id> {
        let t = &self.towns[town];
        let (pos, culture, state) = (t.pos, t.culture, t.state);
        let here = self.land[self.map.cell(pos)];
        let far = if culture == Culture::Tazgar { 110.0 } else { 55.0 };
        let near: Vec<Id> = self.towns.iter().filter(|(i, u)| *i != town && u.culture == culture && u.people.len() > 2 && !u.moving && u.pos.distance(pos) < far && self.land[self.map.cell(u.pos)] == here && !self.at_war(state, u.state)).map(|x| x.0).collect();
        if near.is_empty() { None } else { Some(near[self.rng.below(near.len())]) }
    }

    fn maybe_child(&mut self, id: Id, age: f32, town: Id, blessed: bool, dt: f32) {
        let Some(t) = self.towns.get(town) else { return };
        let p = &self.people[id];
        if p.born_kids >= 8 || p.party.some() { return; }
        let n = t.people.len() as f32;
        let store = t.stock[0] / (n * RATION).max(1.0);
        let known = self.states.get(t.state).map_or(Known::default(), |s| s.known);
        // Families grow with full granaries and free rooms; later ages choose smaller ones.
        let food = smooth(0.02, 0.45, store) * (1.0 - t.hunger);
        let room = self.free_rooms(town);
        let roof = if room > 0 { 1.0 } else { 0.35 };
        let modern = [1.0, 1.0, 0.95, 0.80, 0.58][known.epoch() as usize];
        let settled = if self.map.rad[self.map.cell(p.pos)] > 40 { 0.15 } else { 1.0 };
        let kin = p.culture.traits();
        let chance = 0.40 * kin.fertility * food * roof * modern * settled * smooth(kin.bears, kin.bears - 10.0, age) * (0.6 + p.mood * 0.6) * if blessed { 1.7 } else { 1.0 };
        if !self.rng.chance(chance * dt) { return; }
        // Narrow streets and a crowded country make small families. Towns stop growing long before they swallow the woods between them.
        let crowd = (n / self.ease(town)).max(self.press(t.pos)).powi(4);
        if !self.rng.chance(1.0 / (1.0 + crowd * 0.41)) { return; }
        let p = &self.people[id];
        let (culture, father, pos, home, line, mt) = (p.culture, p.spouse, p.pos, p.home, p.line, p.traits);
        let ft = self.people.get(father).map_or(0, |f| f.traits);
        let female = self.rng.chance(0.5);
        let mut k = self.person(culture, pos, 0.0, female);
        k.traits = 0;
        for bit in 0..16 { let b = 1u16 << bit; if (mt | ft) & b != 0 && self.rng.chance(if mt & ft & b != 0 { 0.55 } else { 0.28 }) && !tr::OPPOSED.iter().any(|&(x, y)| (b == x && k.traits & y != 0) || (b == y && k.traits & x != 0)) { k.traits |= b; } }
        if self.rng.chance(0.6) { let mut t = k.traits; self.add_trait(&mut t); k.traits = t; }
        k.mother = id; k.father = father; k.line = line; k.town = town;
        if self.buildings.get(home).is_some_and(|b| b.tenants < b.room()) { k.home = home; self.buildings[home].tenants += 1; }
        let kid = self.people.add(k);
        self.towns[town].people.push(kid);
        self.tally.births += 1;
        self.first_child(kid, town);
        let year = self.year();
        for q in [id, father] { if let Some(q) = self.people.get_mut(q) { q.born_kids += 1; q.kids.push(kid); q.story.push((year, Life::Child)); } }
        self.fx.push(Fx::Birth(pos));
    }
    pub fn free_rooms(&self, town: Id) -> i32 {
        let Some(t) = self.towns.get(town) else { return 0 };
        t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| b.ready()).map(|b| b.room() as i32).sum::<i32>() - t.people.len() as i32
    }

    // ---- choosing what to do -----------------------------------------------------------------------------

    /// Sets off towards a cell; gives up for a moment when there is no way.
    pub fn go(&mut self, id: Id, cell: usize, plan: Plan, stage: u8) -> bool {
        let pos = self.people[id].pos;
        // Whoever has no business in the water stops on the bank. Trees and rocks are worked where they stand.
        let wades = plan.sails() || matches!(plan, Plan::Swim | Plan::Ride | Plan::Douse) || plan == Plan::Work && matches!(stage & 0x3f, 5 | 6);
        let cell = if wades || self.map.depth(cell) <= DAMP || self.map.road[cell] != 0 { cell } else { let at = self.map.center(cell); self.dry(at, at) };
        let near = self.map.cell(pos) == cell;
        let path = if near { Some(vec![]) } else { self.route(pos, cell, false, false) };
        let ok = path.is_some();
        let now = self.tick;
        let p = &mut self.people[id];
        p.inside = false;
        p.cell = cell as u32;
        match path {
            Some(path) => { p.path = path; p.plan = plan; p.stage = stage; p.until = now + 1; }
            // With the plan gone the stage counts how often in a row there was no way.
            None => { p.stage = if p.plan == Plan::None { p.stage.saturating_add(1) } else { 1 }; p.path.clear(); p.plan = Plan::None; p.load = None; p.until = now + 25 + (id.0 % 13) as u64; p.act = Act::Stand; }
        }
        ok
    }
    fn go_to_building(&mut self, id: Id, b: Id, plan: Plan, stage: u8) -> bool {
        let Some(d) = self.door(b) else { return false };
        self.people[id].goal = b;
        let c = self.map.cell(d);
        self.go(id, c, plan, stage)
    }
    fn wait(&mut self, id: Id, ticks: u64, act: Act) { let now = self.tick; let p = &mut self.people[id]; p.until = now + ticks; p.act = act; p.path.clear(); }
    fn done(&mut self, id: Id) { let now = self.tick; let p = &mut self.people[id]; p.plan = Plan::None; p.stage = 0; p.goal = Id::NONE; p.path.clear(); p.until = now + 3 + (p.seed % 9) as u64; p.act = Act::Stand; }

    fn think(&mut self, id: Id) {
        let p = &self.people[id];
        if !self.towns.has(p.town) && p.party.none() { self.homeless(id); return; }
        // A path that ends short of its goal was cut by water or a wall: think again.
        let p = &self.people[id];
        let here = self.map.cell(p.pos) == p.cell as usize;
        match p.plan {
            Plan::None | Plan::Party | Plan::Fight => self.choose(id),
            Plan::Sleep if p.stage == 0 => {
                let long = 70 + self.rng.below(60) as u64 + (self.night() * 90.0) as u64;
                let has = self.buildings.get(p.goal).is_some_and(|b| b.ready());
                self.wait(id, long, Act::Lie);
                let p = &mut self.people[id];
                p.stage = 1;
                p.inside = has && here;
            }
            Plan::Sleep => { let p = &mut self.people[id]; p.inside = false; p.tired = 0.0; self.done(id); }
            Plan::Work => self.work_on(id, here),
            Plan::Haul => self.unload(id),
            // A crowd on the square has more to talk about than two neighbours.
            Plan::Meet if p.stage == 2 => { let n = 200 + self.rng.below(140) as u64; self.wait(id, n, Act::Talk); self.people[id].stage = 1; }
            Plan::Stroll | Plan::Meet | Plan::Pray => {
                if p.stage == 0 {
                    let act = match p.plan { Plan::Pray => Act::Pray, Plan::Meet => Act::Talk, _ => Act::Stand };
                    let n = self.rng.int(18, 60) as u64;
                    self.wait(id, n, act);
                    self.people[id].stage = 1;
                } else { self.done(id); }
            }
            Plan::Flee => { if self.tick >= p.until || p.path.is_empty() { self.done(id); } }
            Plan::Swim | Plan::Raft => self.done(id),
            Plan::Douse => self.douse(id, here),
            Plan::Join => { let c = p.cell as usize; if !here && p.stage < 3 { let s = p.stage + 1; self.go(id, c, Plan::Join, s); } else { self.done(id); } }
            Plan::Trade => self.trade_on(id, here),
            Plan::Net => self.net_on(id),
            Plan::Ride => self.ride_on(id, here),
        }
    }
    /// Puts what was carried into the store of the town.
    fn unload(&mut self, id: Id) {
        if let Some((g, n)) = self.people[id].load.take() {
            let t = self.people[id].town;
            if let Some(t) = self.towns.get_mut(t) { t.stock[g as usize] += n; if g == Good::Food { t.food_in[0] += n; } }
            self.people[id].purse += 0.05;
        }
        self.done(id);
    }
    /// In a boat on the water: neither fear nor duty reaches anybody there before they are ashore again.
    pub(crate) fn aboard(&self, p: &Person) -> bool {
        if p.plan == Plan::Ride { return p.inside; }
        p.plan.sails() && { let c = self.map.cell(p.pos); self.map.water[c] - self.map.height[c] > FORD && !self.map.on_road(p.pos) }
    }
    /// Puts out to where the water is wide and deep. Rivers and ponds are fished from the bank.
    fn put_out(&mut self, id: Id, town: Id, pos: Vec2) -> bool {
        let n = self.towns[town].shore.len();
        let from = self.map.center(self.towns[town].shore[self.rng.below(n)] as usize);
        let heart = self.towns[town].pos;
        for _ in 0..5 {
            let q = from + self.in_disc(9.0) + (from - heart).normalize_or_zero() * 6.0;
            if !self.map.inside(q) { continue; }
            let c = self.map.cell(q);
            let open = |c: usize, least: f32| self.map.water[c] - self.map.height[c] > least && self.map.flow[c] == [0, 0];
            if !open(c, 0.9) || self.map.neighbors8(c).any(|n| !open(n, FORD)) { continue; }
            // The way there leads over water all along, or somebody would search for it in vain.
            let far = from.distance(q);
            if !(1..far as usize).all(|k| k < 2 || open(self.map.cell(from.lerp(q, k as f32 / far)), 0.2)) { continue; }
            let Some(path) = self.route(pos, c, true, false) else { continue };
            let now = self.tick;
            let p = &mut self.people[id];
            (p.path, p.plan, p.stage, p.cell, p.until, p.inside) = (path, Plan::Net, 0, c as u32, now + 1, false);
            return true;
        }
        false
    }
    /// The nets go down, come up again and the boat turns home.
    fn net_on(&mut self, id: Id) {
        let (stage, town, pos) = { let p = &self.people[id]; (p.stage, p.town, p.pos) };
        match stage {
            0 if self.aboard(&self.people[id]) => { let n = 90 + self.rng.below(50) as u64; self.wait(id, n, Act::Fish); self.people[id].stage = 1; }
            1 => {
                let known = self.towns.get(town).and_then(|t| self.states.get(t.state)).map_or(Known::default(), |s| s.known);
                self.people[id].load = Some((Good::Food, known.catch() * 1.7 * self.rng.range(0.6, 1.3)));
                self.fx.push(Fx::Splash(pos, 0.3));
                let store = self.store(town, pos, true).and_then(|b| self.door(b)).unwrap_or(self.towns[town].pos);
                let c = self.map.cell(store);
                let now = self.tick;
                // Round a headland it can be far, and nobody leaves the boat out there.
                let path = self.route(pos, c, true, false).or_else(|| self.route(pos, c, true, true));
                let p = &mut self.people[id];
                match path {
                    Some(path) => { p.path = path; p.stage = 2; p.cell = c as u32; p.until = now + 1; }
                    // The way home is cut off. Half of the catch still gets there, as with everybody else who carries something.
                    None => { let n = p.load.take().map_or(0.0, |l| l.1 * 0.5); let t = &mut self.towns[town]; t.stock[0] += n; t.food_in[0] += n; self.head_home(id); }
                }
            }
            2 => self.unload(id),
            _ => self.done(id),
        }
    }

    /// Left behind far away, after a lost battle or a broken caravan, or cut off by water: nothing matters more than the way
    /// home. Who finds none stays with whoever lives nearby.
    fn head_home(&mut self, id: Id) {
        let heart = self.square(self.people[id].town);
        let c = self.dry(heart, heart);
        if !self.go_round(id, c) { self.people[id].stage = 0; self.homeless(id); }
    }
    /// Sets off for a place that matters, by a long way round if need be, through a river if there is none, or over the sea.
    fn go_round(&mut self, id: Id, c: usize) -> bool {
        let pos = self.people[id].pos;
        let (path, plan) = match self.way_home(pos, c) {
            Some((path, swim)) => (path, if swim { Plan::Swim } else { Plan::Join }),
            // Too far to swim. On dry land they will start anew, but from a shoal in the sea only a boat gets anybody away.
            None if self.map.depth(self.map.cell(pos)) <= DAMP => return false,
            None => { let Some(path) = self.route(pos, c, true, true) else { return false }; (path, Plan::Raft) }
        };
        let now = self.tick;
        let p = &mut self.people[id];
        (p.path, p.plan, p.stage, p.cell, p.until, p.inside) = (path, plan, 0, c as u32, now + 1, false);
        true
    }
    /// Someone without a town looks for the nearest one that would take them and can be reached.
    fn homeless(&mut self, id: Id) {
        let (pos, culture) = (self.people[id].pos, self.people[id].culture);
        let land = |p: Vec2| self.land[self.map.cell(p)];
        let here = land(pos);
        // A town on another shore counts as well if it is not far across.
        let mut near: Vec<(f32, Id)> = self.towns.iter().filter_map(|(i, t)| { let (l, d) = (land(t.pos), t.pos.distance(pos)); (d < 45.0 || l == here || l == 0 || here == 0).then_some((d + if t.culture == culture { 0.0 } else { 35.0 }, i)) }).filter(|x| x.0 < 160.0).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, t) in near.iter().take(3) {
            let c = self.map.cell(self.towns[t].pos);
            if self.go_round(id, c) { self.move_in(id, t); return; }
        }
        // Nobody left to join: start over where they stand, if anyone can. Who has a town somewhere waits a little longer.
        let c = self.map.cell(pos);
        let own = self.towns.get(self.people[id].town).map(|t| t.state);
        if (near.is_empty() && own.is_none() || self.rng.chance(0.1)) && self.map.depth(c) < 0.2 && self.map.owner[c] == 0 && self.people[id].age(self.tick) > 14.0 {
            let st = own.unwrap_or_else(|| self.new_state(culture, id));
            self.new_town(culture, st, pos, vec![id], false);
            return;
        }
        let q = pos + self.in_disc(6.0);
        let c = self.map.cell(q);
        self.go(id, c, Plan::Stroll, 0);
        self.people[id].until = self.tick + 40;
    }
    /// Changes the home town of a person.
    pub fn move_in(&mut self, id: Id, town: Id) {
        let old = self.people[id].town;
        if old == town { return; }
        if let Some(t) = self.towns.get_mut(old) { t.people.retain(|&x| x != id); }
        let home = self.people[id].home;
        if let Some(b) = self.buildings.get_mut(home) { b.tenants = b.tenants.saturating_sub(1); }
        let year = self.year();
        let p = &mut self.people[id];
        p.town = town; p.home = Id::NONE; p.job = Job::None; p.inside = false; p.goal = Id::NONE;
        if old.some() { p.story.push((year, Life::Moved)); }
        if let Some(t) = self.towns.get_mut(town) { t.people.push(id); }
    }

    fn choose(&mut self, id: Id) {
        // Whoever stands in the water and has found no way wades ashore first, and from a shoal in deep water they swim.
        let (pos, lost) = { let p = &self.people[id]; (p.pos, p.plan == Plan::None && p.stage > 0) };
        if lost && self.map.depth(self.map.cell(pos)) > DAMP && !self.map.on_road(pos) && let Some((c, d)) = self.map.disc(pos, 14.0).into_iter().filter(|&(c, _)| self.map.depth(c) < DAMP && self.map.occ[c] == 0).min_by(|a, b| a.1.total_cmp(&b.1)) {
            let (now, shore) = (self.tick, self.map.center(c));
            let deep = (0..=(d * 2.0) as usize).any(|k| self.map.depth(self.map.cell(pos + (shore - pos) * (k as f32 * 0.5 / d.max(0.5)).min(1.0))) > FORD);
            let p = &mut self.people[id];
            (p.path, p.plan, p.stage, p.load, p.until) = (vec![c as u32], if deep { Plan::Swim } else { Plan::Flee }, 0, None, now + 90);
            return;
        }
        let band = self.people[id].party;
        if band.some() {
            // Called up: head for the others.
            match self.parties.get(band).map(|b| b.pos) {
                Some(q) if q.distance(self.people[id].pos) < 4.5 => { let p = &mut self.people[id]; p.plan = Plan::Party; p.path.clear(); }
                Some(q) => {
                    let c = self.map.cell(q);
                    // Left behind on another shore: the others go on without them.
                    if !self.go(id, c, Plan::Join, 0) && self.people[id].stage > 3 {
                        self.people[id].party = Id::NONE;
                        if let Some(p) = self.parties.get_mut(band) { p.men.retain(|&m| m != id); }
                    }
                }
                None => self.people[id].party = Id::NONE,
            }
            return;
        }
        let night = self.night();
        let p = &self.people[id];
        let (age, town, home, job, tired, pos) = (p.age(self.tick), p.town, p.home, p.job, p.tired, p.pos);
        let t = &self.towns[town];
        let (tpos, radius) = (t.pos, t.radius);
        let heart = self.square(town);
        if pos.distance(tpos) > radius + 45.0 || p.plan == Plan::None && p.stage > 2 { self.head_home(id); return; }
        if p.load.is_some() { self.haul(id); return; }
        if tired > lerp(1.0, 0.5, night) {
            let bed = if self.buildings.get(home).is_some_and(|b| b.ready()) { Some(home) } else { self.lodging(town, id) };
            if bed.is_none_or(|b| !self.go_to_building(id, b, Plan::Sleep, 0)) {
                let c = self.dry(heart + self.in_disc_of(id, 3.0), heart);
                self.people[id].goal = Id::NONE;
                self.go(id, c, Plan::Sleep, 0);
            }
            return;
        }
        if age < 14.0 {
            // Children play near home.
            let from = self.buildings.get(home).map_or(heart, |b| b.pos);
            let q = from + self.in_disc(4.5);
            let c = self.dry(q, heart);
            let plan = if self.rng.chance(0.5) { Plan::Meet } else { Plan::Stroll };
            self.go(id, c, plan, 0);
            return;
        }
        // Life is more than work.
        let lazy = if p.is(tr::LAZY) { 0.30 } else if p.is(tr::DILIGENT) { 0.05 } else { 0.14 };
        if self.rng.chance(lazy) {
            if self.people[id].is(tr::DEVOUT) || self.rng.chance(0.25) {
                let holy: Vec<Id> = self.towns[town].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && matches!(b.kind, Kind::Shrine | Kind::Monument | Kind::Wonder))).collect();
                if !holy.is_empty() { let b = holy[self.rng.below(holy.len())]; self.go_to_building(id, b, Plan::Pray, 0); return; }
            }
            if age > 16.0 && !matches!(job, Job::Leader | Job::Soldier) && self.rng.chance(if home.none() { 0.25 } else { 0.08 }) && self.go_by_rail(id, town) { return; }
            let q = heart + self.in_disc(4.0);
            let c = self.dry(q, heart);
            self.go(id, c, Plan::Meet, 0);
            return;
        }
        if job != Job::None && self.find_work(id, job, pos, town, tpos, radius) { return; }
        let q = heart + self.in_disc(radius * 0.6);
        let c = self.dry(q, heart);
        self.go(id, c, Plan::Stroll, 0);
    }
    /// Whoever has no house of their own finds a bed with others, always under the same roof. Only a new camp sleeps on the ground.
    fn lodging(&self, town: Id, who: Id) -> Option<Id> {
        let roofs: Vec<Id> = self.towns[town].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && matches!(b.kind, Kind::House | Kind::Hall | Kind::Shrine | Kind::Barracks))).collect();
        if roofs.is_empty() { None } else { Some(roofs[who.slot() % roofs.len()]) }
    }
    fn in_disc_of(&self, id: Id, r: f32) -> Vec2 { let a = (id.0 % 628) as f32 * 0.01; vec2(m::cos(a), m::sin(a)) * r }
    /// Whether one can stay at a place for a while: it is neither poisoned nor burning nor under water.
    pub(crate) fn bearable(&self, p: Vec2) -> bool { let c = self.map.cell(p); self.map.rad[c] < POISONED && self.map.lava[c] <= 0.0 && self.map.fire[c] == 0 && !self.wet(p) }
    /// Whether one stands in the water here, higher than the ankles.
    pub(crate) fn wet(&self, p: Vec2) -> bool { self.map.depth(self.map.cell(p)) > SHALLOW && !self.map.on_road(p) }
    /// Whether one gets from here to there in a straight line with dry feet.
    pub(crate) fn dry_shod(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / 0.45).ceil().max(1.0) as usize;
        (1..=n).all(|k| { let p = a.lerp(b, k as f32 / n as f32); self.map.inside(p) && !self.wet(p) })
    }
    /// Where a town comes together: in its middle, or, while that is poisoned, burning or under water, by the nearest house
    /// where one can stand in safety, or, if there is no such house left, on the nearest good ground outside.
    pub fn square(&self, town: Id) -> Vec2 {
        let t = &self.towns[town];
        // A brook over the ankles can be crossed, but nobody holds a market in it.
        let safe = |p: Vec2| self.bearable(p) && self.map.depth(self.map.cell(p)) < DAMP;
        if safe(t.pos) { return t.pos; }
        let homely = |b: &&Building| b.ready() && !matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate | Kind::Dock | Kind::Mine) && safe(b.pos);
        let house = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(homely).map(|b| b.pos).min_by(|a, b| a.distance_squared(t.pos).total_cmp(&b.distance_squared(t.pos)));
        let land = self.land[self.map.cell(t.pos)];
        let outside = || (2..24).flat_map(|k| (0..12).map(move |i| (k as f32 * 2.0, (i as f32 + 0.5 * (k % 2) as f32) * std::f32::consts::TAU / 12.0))).map(|(d, a)| t.pos + vec2(m::cos(a), m::sin(a)) * d)
            .find(|&p| self.map.inside(p) && safe(p) && { let c = self.map.cell(p); self.land[c] == land && self.map.occ[c] == 0 && self.map.depth(c) < 0.08 });
        house.or_else(outside).unwrap_or(t.pos)
    }
    /// Something has happened that brings people out into the streets, and out of their beds: they come to the square.
    pub(crate) fn rally(&mut self, town: Id) {
        if !self.towns.has(town) { return; }
        let (at, now) = (self.square(town), self.tick);
        let free = |p: &Person| p.party.none() && p.sick == 0 && p.age(now) >= 12.0 && p.pos.distance(at) < 26.0 && !matches!(p.plan, Plan::Flee | Plan::Party | Plan::Fight | Plan::Trade | Plan::Net | Plan::Ride | Plan::Join | Plan::Douse);
        let folk: Vec<Id> = self.towns[town].people.iter().copied().filter(|&p| free(&self.people[p])).take(40).collect();
        for id in folk { let to = at + self.in_disc(3.2); let c = self.dry(to, at); self.people[id].goal = Id::NONE; self.go(id, c, Plan::Meet, 2); }
        self.fx.push(Fx::Cheer(at));
    }
    /// The closest place to `p` where one can stand without wet feet or falling ill, on the same side of a river as `or`. Far out
    /// in the water there is none: then `or`.
    pub fn dry(&self, p: Vec2, or: Vec2) -> usize {
        let side = self.land.get(self.map.cell(or)).copied().unwrap_or(0);
        let good = |c: usize| self.map.occ[c] == 0 && self.map.rail[c] == 0 && self.map.rad[c] < POISONED && (self.map.depth(c) < DAMP || self.map.road[c] != 0) && (side == 0 || self.land[c] == side);
        if !self.map.inside(p) { return self.map.cell(or); }
        let c = self.map.cell(p);
        if good(c) { return c; }
        self.map.disc(p, 2.6).into_iter().filter(|x| good(x.0)).min_by(|a, b| a.1.total_cmp(&b.1)).map_or_else(|| self.map.cell(or), |x| x.0)
    }

    /// The nearest place of the town where goods are kept.
    fn store(&self, town: Id, pos: Vec2, food: bool) -> Option<Id> {
        self.towns[town].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && (b.kind == Kind::Hall || (food && b.kind == Kind::Granary) || (!food && b.kind == Kind::Market))))
            .min_by(|&a, &b| self.buildings[a].pos.distance_squared(pos).total_cmp(&self.buildings[b].pos.distance_squared(pos)))
    }
    pub fn haul(&mut self, id: Id) {
        let p = &self.people[id];
        let (pos, town) = (p.pos, p.town);
        let food = p.load.is_some_and(|l| l.0 == Good::Food);
        let load = self.people[id].load;
        let ok = match self.store(town, pos, food) { Some(b) => self.go_to_building(id, b, Plan::Haul, 0), None => { let c = self.map.cell(self.towns[town].pos); self.go(id, c, Plan::Haul, 0) } };
        // If the way back is blocked the goods still count; only the walk is lost.
        if !ok && let Some((g, n)) = load { let t = &mut self.towns[town]; t.stock[g as usize] += n * 0.5; if g == Good::Food { t.food_in[0] += n * 0.5; } }
    }

    // ---- work --------------------------------------------------------------------------------------------

    /// Picks a concrete task for the job. Returns false when there is nothing to do.
    fn find_work(&mut self, id: Id, job: Job, pos: Vec2, town: Id, tpos: Vec2, radius: f32) -> bool {
        // When the grain stands ripe, every other pair of hands leaves its own trade for the fields.
        let spare = matches!(job, Job::Woodcutter | Job::Miner | Job::Builder | Job::Artisan | Job::Trader | Job::Hunter | Job::Fisher);
        if spare && (0.50..0.94).contains(&self.season()) && self.rng.chance(0.5) && let Some(f) = self.field_to_work(town, pos, false) { return self.go_to_field(id, f); }
        match job {
            Job::Farmer => {
                if let Some(f) = self.field_to_work(town, pos, true) { return self.go_to_field(id, f); }
                // Out of season farmers gather, build and fell wood like everyone else.
                let other = match self.rng.below(6) { 0 | 1 => Job::Woodcutter, 2 => Job::Builder, _ => Job::Forager };
                self.find_work(id, other, pos, town, tpos, radius)
            }
            Job::Forager => {
                // Grain does not wait: when it stands ripe, whoever gathers for a living brings in the harvest first.
                if let Some(f) = self.field_to_work(town, pos, false) { return self.go_to_field(id, f); }
                let mut best = (0.0, 0usize);
                let yrven = self.towns[town].culture == Culture::Yrven;
                for _ in 0..16 {
                    let q = tpos + self.in_disc(radius + 7.0);
                    if !self.map.inside(q) { continue; }
                    let c = self.map.cell(q);
                    let v = self.forage(c) * if yrven && self.map.tree[c] != 0 { 1.8 } else { 1.0 } / (q.distance(pos) * 0.35 + 6.0);
                    if v > best.0 { best = (v, c); }
                }
                if best.0 <= 0.0 { return false; }
                self.people[id].goal = Id::NONE;
                self.go(id, best.1, Plan::Work, 1)
            }
            Job::Hunter => {
                let prey = self.herd.near(tpos, radius + 26.0).into_iter().filter(|&(s, _)| self.beasts.at(s as usize).is_some_and(|b| b.town.none() && b.hp > 0.0)).map(|(s, _)| (s, self.beasts.at(s as usize).unwrap().pos.distance_squared(pos))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                let Some((s, _)) = prey else { return self.rng.chance(0.7) && self.find_work(id, Job::Forager, pos, town, tpos, radius) };
                let a = self.beasts.id_at(s as usize).unwrap();
                self.people[id].goal = a;
                let c = self.dry(self.beasts[a].pos, tpos);
                self.go(id, c, Plan::Work, 2)
            }
            Job::Fisher => {
                let n = self.towns[town].shore.len();
                if n == 0 { return self.find_work(id, Job::Forager, pos, town, tpos, radius); }
                if self.knows(self.towns[town].state, Tech::Sailing) && self.rng.chance(0.65) && self.put_out(id, town, pos) { return true; }
                // Rather from the bank than up to the waist in the water.
                let c = (0..4).map(|_| self.towns[town].shore[self.rng.below(n)] as usize).min_by(|&a, &b| self.map.depth(a).total_cmp(&self.map.depth(b))).unwrap();
                self.go(id, c, Plan::Work, 3)
            }
            Job::Herder => {
                if self.towns[town].milk < 3.0 { return self.find_work(id, Job::Forager, pos, town, tpos, radius); }
                let own = self.herd.near(tpos, radius + 12.0).into_iter().filter(|&(s, _)| self.beasts.at(s as usize).is_some_and(|b| b.town == town)).map(|x| x.0).collect::<Vec<_>>();
                if own.is_empty() { return false; }
                let a = self.beasts.id_at(own[self.rng.below(own.len())] as usize).unwrap();
                self.people[id].goal = a;
                let c = self.dry(self.beasts[a].pos, tpos);
                self.go(id, c, Plan::Work, 4)
            }
            Job::Woodcutter => {
                let mut best = (0.0, 0usize);
                let gather = self.people[id].culture == Culture::Yrven;
                for k in 0..20 {
                    let q = tpos + self.in_disc(radius + 3.0 + k as f32 * 0.6);
                    if !self.map.inside(q) { continue; }
                    let c = self.map.cell(q);
                    if self.map.tree[c] == 0 || self.map.tree[c] != Tree::Dead as u8 && (self.map.tree_size[c] < 100 || !gather && !self.map.thick(c)) { continue; }
                    let v = self.map.tree_size[c] as f32 / (q.distance(pos) + 8.0) * if self.map.tree[c] == Tree::Dead as u8 { 1.6 } else { 1.0 };
                    if v > best.0 { best = (v, c); }
                }
                // Where the axe has been everywhere, foresters plant a new wood. Before their time people gather what is left.
                if best.0 <= 0.0 {
                    if self.towns[town].epoch >= 1 && self.rng.chance(0.6) && let Some(c) = self.clearing(town) && self.go(id, c, Plan::Work, 5) { return true; }
                    return self.find_work(id, Job::Forager, pos, town, tpos, radius);
                }
                self.go(id, best.1, Plan::Work, 5)
            }
            Job::Miner => {
                let n = self.towns[town].quarry.len();
                if n == 0 { return self.find_work(id, Job::Woodcutter, pos, town, tpos, radius); }
                let need_ore = { let t = &self.towns[town]; t.stock[Good::Ore as usize] < t.stock[Good::Stone as usize] * 0.8 + 6.0 };
                let mut pick = self.towns[town].quarry[self.rng.below(n)] as usize;
                for _ in 0..6 { if (self.map.ore[pick] != 0 && self.map.ore_left[pick] > 0) == need_ore { break; } pick = self.towns[town].quarry[self.rng.below(n)] as usize; }
                // Where the way to the rocks is cut off, there is still something to pick on this side.
                self.go(id, pick, Plan::Work, 6) || self.find_work(id, Job::Forager, pos, town, tpos, radius)
            }
            Job::Builder => {
                let t = &self.towns[town];
                // Every other builder has the great work for a trade; the rest see to whatever is nearest, but no site waits for ever.
                let great = if id.slot().is_multiple_of(2) { t.buildings.iter().copied().find(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::Wonder && b.done < 1.0)) } else { None };
                let mut sites: Vec<(f32, Id)> = t.buildings.iter().filter_map(|&b| self.buildings.get(b).map(|x| (b, x))).filter(|(_, b)| b.done < 1.0 || b.hp < 0.8)
                    .map(|(i, b)| (if great == Some(i) { f32::MIN } else { b.pos.distance(pos) - (self.tick - b.since.min(self.tick)) as f32 / YEAR as f32 * if b.done < 1.0 { 4.0 } else { 0.0 } }, i)).collect();
                sites.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                // A site cut off by water or fire must not keep everybody from the others.
                for &(_, b) in sites.iter().take(3) { if self.go_to_building(id, b, Plan::Work, 7) { return true; } }
                if !sites.is_empty() { return false; }
                let j = if self.rng.chance(0.5) { Job::Woodcutter } else { Job::Forager };
                self.find_work(id, j, pos, town, tpos, radius)
            }
            Job::Smith | Job::Artisan | Job::Scholar | Job::Healer => {
                let ok = |k: Kind| match job { Job::Smith => matches!(k, Kind::Smithy | Kind::Factory), Job::Artisan => matches!(k, Kind::Craft | Kind::Factory), Job::Scholar => k == Kind::School, _ => k == Kind::Shrine };
                let shops: Vec<Id> = self.towns[town].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && ok(b.kind))).collect();
                if job == Job::Healer && let Some(v) = { let t = &self.towns[town]; if t.sick > 0 { t.people.iter().copied().find(|&v| self.people.get(v).is_some_and(|q| q.sick > 0 && q.home.some())) } else { None } } {
                    let home = self.people[v].home;
                    if self.go_to_building(id, home, Plan::Work, 8) { return true; }
                }
                let b = if shops.is_empty() { if job == Job::Healer || job == Job::Scholar { self.towns[town].buildings.first().copied() } else { None } } else { Some(shops[self.rng.below(shops.len())]) };
                match b { Some(b) => self.go_to_building(id, b, Plan::Work, 8), None => false }
            }
            Job::Trader => { if self.start_trade(id, town) { true } else { self.find_work(id, Job::Artisan, pos, town, tpos, radius) || self.find_work(id, Job::Forager, pos, town, tpos, radius) } }
            Job::Soldier => {
                let q = if self.rng.chance(0.5) { let a = self.rng.f() * std::f32::consts::TAU; tpos + vec2(m::cos(a), m::sin(a)) * radius * 0.8 } else { tpos + self.in_disc(5.0) };
                let c = self.dry(q, tpos);
                self.go(id, c, Plan::Work, 9)
            }
            Job::Leader | Job::None => false,
        }
    }
    /// Wild food a single trip would bring from this cell.
    /// The nearest field that waits for hands: ripe grain first, then, for those who sow, land that lies bare in spring or autumn.
    fn field_to_work(&self, town: Id, pos: Vec2, sow: bool) -> Option<Id> {
        let (season, now) = (self.season(), self.tick);
        // What the first frosts have caught will not grow any more and is saved as it stands.
        let ripe = |f: &Field| f.sown && (f.grown > 0.92 || f.grown > 0.3 && season > 0.5 && (season > 0.72 || self.celsius_now(f.cells[0] as usize) < 3.5));
        let far = |f: &Field| f.pos.distance(pos) - if ripe(f) { 30.0 } else { 0.0 };
        self.towns[town].fields.iter().filter_map(|&i| self.fields.get(i).map(|f| (i, f)))
            .filter(|(_, f)| f.worked <= now && !f.cells.is_empty() && (ripe(f) || sow && !f.sown && !(0.36..0.60).contains(&season) && season < 0.90))
            .min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|x| x.0)
    }
    fn go_to_field(&mut self, id: Id, field: Id) -> bool {
        let c = { let f = &self.fields[field]; f.cells[self.rng.below(f.cells.len())] as usize };
        self.people[id].goal = field;
        let on = self.go(id, c, Plan::Work, 0);
        // Nobody else sets out for it for a while. Whoever found no way there leaves it to somebody on the other side.
        self.fields[field].worked = self.tick + if on { 160 } else { 12 };
        on
    }
    pub fn forage(&self, c: usize) -> f32 {
        if self.map.occ[c] != 0 || self.map.crop[c] != 0 || self.map.fire[c] != 0 || self.map.rad[c] > 50 || self.map.depth(c) > 0.3 { return 0.0; }
        let base = match self.map.biome(c) { Biome::Forest => 22.0, Biome::Jungle => 23.0, Biome::Swamp => 16.0, Biome::Taiga => 17.0, Biome::Meadow => 16.0, Biome::Savanna => 14.0, Biome::Steppe => 10.5, Biome::Beach => 9.0, Biome::Tundra => 7.0, Biome::Desert => 3.0, _ => 2.0 };
        base * (0.25 + self.map.grass[c] as f32 / 200.0).min(1.15) * if self.map.tree[c] != 0 { 1.15 } else { 1.0 }
    }

    fn work_on(&mut self, id: Id, here: bool) {
        let p = &self.people[id];
        let (stage, cell, goal, town, pos, culture) = (p.stage, p.cell as usize, p.goal, p.town, p.pos, p.culture);
        let started = stage & 0x40 != 0;
        let kind = stage & 0x3f;
        let quick = if p.is(tr::DILIGENT) { 0.82 } else if p.is(tr::LAZY) { 1.2 } else { 1.0 };
        let state = self.towns[town].state;
        let known = self.states.get(state).map_or(Known::default(), |s| s.known);
        let tools = { let t = &self.towns[town]; sat(t.stock[Good::Tools as usize] / (t.people.len() as f32 * 0.35 + 1.0)) };
        let speed = quick / (1.0 + tools * 0.35);
        if !started {
            if !here && kind != 2 && kind != 4 { self.done(id); return; }
            let (n, act) = match kind { 0 => (46.0, Act::Hoe), 1 => (52.0, Act::Hoe), 2 => (8.0, Act::Shoot), 3 => (66.0, Act::Fish), 4 => (42.0, Act::Hoe), 5 => (58.0, Act::Chop), 6 => (74.0, Act::Dig), 7 => (54.0, Act::Hammer), 8 => (92.0, if self.people[id].job == Job::Smith { Act::Hammer } else { Act::Stand }), _ => (60.0, Act::Stand) };
            if kind == 2 {
                // Close in on the animal before shooting.
                let Some(a) = self.beasts.get(goal) else { self.done(id); return };
                if a.pos.distance(pos) > 5.5 {
                    let tries = self.people[id].until; let _ = tries;
                    let c = self.dry(a.pos, pos);
                    if self.rng.chance(0.18) || !self.go(id, c, Plan::Work, 2) { self.done(id); }
                    return;
                }
            }
            let n = (n * speed) as u64 + self.rng.below(12) as u64;
            self.wait(id, n, act);
            let q = &mut self.people[id];
            q.stage = kind | 0x40;
            // Who fishes looks at the water.
            if kind == 3 && let Some((c, _)) = self.map.disc(pos, 3.6).into_iter().filter(|x| self.map.depth(x.0) > SHALLOW).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))) {
                self.people[id].dir = (self.map.center(c) - pos).normalize_or(Vec2::X);
            }
            let q = &mut self.people[id];
            // Indoor crafts disappear through the door; smiths work in the yard.
            if kind == 8 && q.job != Job::Smith && self.buildings.get(goal).is_some_and(|b| b.ready()) { q.inside = true; }
            return;
        }
        self.people[id].inside = false;
        let mut load = None;
        match kind {
            0 => {
                let season = self.season();
                let better = known.farm() + tools * 0.30 + match culture { Culture::Halmar => 0.20, Culture::Skarn => 0.20, _ => 0.0 };
                // Clover gives back what grain takes away, up to a point.
                let (rest, least_soil) = if known.has(Tech::Rotation) { (1, 105) } else { (2, 0) };
                let year = self.yield_of_the_year();
                let mut first = false;
                if let Some(f) = self.fields.get_mut(goal) {
                    f.worked = self.tick + 30;
                    if !f.sown && !(0.44..0.55).contains(&season) { f.sown = true; f.grown = 0.04; }
                    else if f.sown && f.grown > 0.25 {
                        let mut sum = 0.0;
                        // Whoever lives among rocks carries soil up to the terraces by the basket.
                        let least = if culture == Culture::Skarn { 0.46 } else { 0.0 };
                        for &c in &f.cells { let c = c as usize; sum += 0.35 + (self.map.fert[c] as f32 / 255.0).max(least) * 0.95; if self.map.fert[c] > least_soil { self.map.fert[c] = self.map.fert[c].saturating_sub(rest); } }
                        load = Some((Good::Food, sum * 4.5 * f.grown.min(1.05) * better * year));
                        first = true;
                        // The same hands put the winter seed into the ground; it sleeps under the snow until spring.
                        f.sown = season > 0.5; f.grown = if f.sown { 0.04 } else { 0.0 }; f.idle = 0;
                    }
                }
                self.paint_field(goal);
                if first { self.first_harvest(pos, town, state); }
            }
            1 => {
                // Nobody knows the forest like those who never cut it.
                let garden = culture == Culture::Yrven && self.map.tree[cell] != 0;
                let v = self.forage(cell) * if garden { 1.35 * known.garden() } else if culture == Culture::Yrven { 1.0 } else { known.orchard() };
                // They sow what they eat, and so the woods around their towns grow thicker with the years.
                if culture == Culture::Yrven && self.rng.chance(0.4) { let q = pos + self.in_disc(5.0); if self.map.inside(q) { let c = self.map.cell(q); self.sprout(c, 6.0); } }
                self.map.grass[cell] = self.map.grass[cell].saturating_sub(if garden { 30 } else { 55 }); self.map.mark(cell, DIRTY_GROUND); load = Some((Good::Food, v * (1.0 + tools * 0.2))); }
            2 => {
                if let Some(a) = self.beasts.get(goal) {
                    let (q, meat, hide) = (a.pos, a.kind.meat(), a.kind);
                    self.fx.push(Fx::Arrow(pos, q));
                    let skill = 0.42 + if culture == Culture::Yrven { 0.25 } else { 0.0 } + if known.has(Tech::Powder) { 0.2 } else { 0.0 };
                    if self.rng.chance(skill) {
                        self.beasts.remove(goal);
                        load = Some((Good::Food, meat));
                        let _ = hide;
                    } else {
                        let to = self.flight(q, q + (q - pos).normalize_or(Vec2::X) * 9.0);
                        let a = &mut self.beasts[goal];
                        a.goal = to; a.run = true; a.until = self.tick + 30;
                        if a.kind.hunter() && self.rng.chance(0.25) { self.hurt(id, 22.0, Fate::Beast); if !self.people.has(id) { return; } }
                    }
                }
            }
            3 => { load = Some((Good::Food, known.catch() * self.rng.range(0.6, 1.3))); self.fx.push(Fx::Splash(pos, 0.3)); }
            4 => { let t = &mut self.towns[town]; let n = t.milk.min(if culture == Culture::Skarn { 29.0 } else { 23.0 }); t.milk -= n; if n > 1.0 { load = Some((Good::Food, n)); if n > 15.0 { t.stock[Good::Wares as usize] += 0.12; } } }
            5 => {
                let t = self.map.tree[cell];
                if t != 0 {
                    let dead = t == Tree::Dead as u8;
                    if culture == Culture::Yrven && !dead {
                        // The forest folk take fallen branches and leave the tree.
                        load = Some((Good::Wood, 2.6));
                        if self.rng.chance(0.5) { let q = pos + self.in_disc(4.0); if self.map.inside(q) { let c = self.map.cell(q); self.sprout(c, 2.0); } }
                    } else {
                        load = Some((Good::Wood, if dead { 2.5 } else { 2.0 + self.map.tree_size[cell] as f32 / 255.0 * 4.0 }));
                        self.map.tree[cell] = 0; self.map.tree_size[cell] = 0;
                        self.map.mark(cell, DIRTY_TREES);
                        self.fx.push(Fx::Fell(self.map.center(cell), t));
                        self.anger_forest(cell, state);
                        // From the second age on, foresters put a sapling where the old tree stood.
                        if known.epoch() >= 1 && self.rng.chance(0.25 + 0.15 * known.epoch() as f32) { self.sprout(cell, 2.0); }
                    }
                } else if known.epoch() >= 1 { self.plant_wood(cell); }
            }
            6 => {
                let deep = if known.has(Tech::Steam) { 2.2 } else if known.has(Tech::Iron) { 1.5 } else { 1.0 } * if culture == Culture::Skarn { 1.35 } else { 1.0 };
                if self.map.ore[cell] != 0 && self.map.ore_left[cell] > 0 {
                    let n = 2.6 * deep;
                    let ore = Ore::from_u8(self.map.ore[cell]);
                    self.map.ore_left[cell] = self.map.ore_left[cell].saturating_sub(3);
                    if ore == Ore::Gold { self.towns[town].wealth += n * 3.0; self.fx.push(Fx::Coin(pos)); }
                    load = Some((Good::Ore, n * if ore == Ore::Star { 3.0 } else { 1.0 }));
                } else { load = Some((Good::Stone, 3.4 * deep)); }
            }
            7 => {
                let k = 1.0 + tools * 0.4 + if known.has(Tech::Carpentry) { 0.3 } else { 0.0 } + if known.has(Tech::Steam) { 0.5 } else { 0.0 };
                if let Some(b) = self.buildings.get_mut(goal) {
                    let (p, half) = (b.pos, b.kind.half());
                    if b.done < 1.0 {
                        let labour = b.kind.cost(b.epoch).2;
                        b.done = (b.done + 54.0 * k / labour).min(1.0);
                        if b.done >= 1.0 { let begun = std::mem::replace(&mut b.since, self.tick); self.fx.push(Fx::Built(p, half)); self.completed(goal, begun); }
                    } else { b.hp = (b.hp + 0.2).min(1.0); }
                }
            }
            8 => self.craft(id, town, state, known),
            _ => {}
        }
        if load.is_some_and(|l| l.1 > 0.01) { self.people[id].load = load; self.haul(id); return; }
        // A sower goes on to the next bare field while there is strength left.
        if kind == 0 && self.people[id].tired < 1.1 && let Some(f) = self.field_to_work(town, pos, true) && self.go_to_field(id, f) { return; }
        self.done(id);
    }

    fn craft(&mut self, id: Id, town: Id, state: Id, known: Known) {
        let clever = if self.people[id].is(tr::CLEVER) { 1.4 } else { 1.0 };
        let skarn = if self.people[id].culture == Culture::Skarn { 1.4 } else { 1.0 };
        let factory = { let g = self.people[id].goal; self.buildings.get(g).is_some_and(|b| b.kind == Kind::Factory) };
        // With lamps and motors in the workshops the day has more hours.
        let k = if factory { 2.6 } else { 1.0 } * if known.has(Tech::Electricity) { 1.4 } else { 1.0 };
        match self.people[id].job {
            Job::Smith => { let t = &mut self.towns[town]; if t.stock[Good::Ore as usize] >= 1.2 * k { t.stock[Good::Ore as usize] -= 1.2 * k; t.stock[Good::Tools as usize] += 1.0 * k * skarn * clever; self.people[id].purse += 0.5 * skarn; } }
            Job::Artisan => { let t = &mut self.towns[town]; if t.stock[Good::Wood as usize] >= 0.4 * k { t.stock[Good::Wood as usize] -= 0.4 * k; t.stock[Good::Wares as usize] += 1.1 * k * clever * (1.0 + 0.2 * known.epoch() as f32); self.people[id].purse += 0.4; } }
            Job::Scholar => {
                let inspired = if self.towns[town].inspired > self.tick { 2.5 } else { 1.0 };
                if let Some(s) = self.states.get_mut(state) { s.study += 1.0 * clever * inspired * if known.has(Tech::Printing) { 1.5 } else { 1.0 } * if known.has(Tech::Electricity) { 1.25 } else { 1.0 }; }
                // Once in a generation a mind outshines its age.
                if self.people[id].is(tr::CLEVER) && self.people[id].renown < 30 && self.rng.chance(0.0006 * inspired) { self.genius(id); }
            }
            Job::Healer => {
                let g = self.people[id].goal;
                let folk: Vec<Id> = self.towns[town].people.iter().copied().filter(|&v| self.people.get(v).is_some_and(|q| q.home == g && (q.sick > 0 || q.hp < 80.0))).collect();
                for v in folk { let q = &mut self.people[v]; let ill = q.sick > 0; q.hp = (q.hp + if ill { 9.0 } else { 22.0 }).min(100.0); q.sick = q.sick.saturating_sub(40).max(ill as u16); }
            }
            _ => {}
        }
    }
    pub fn genius(&mut self, id: Id) {
        let year = self.year();
        let p = &mut self.people[id];
        p.renown += 40;
        p.traits |= tr::CLEVER;
        p.story.push((year, Life::Genius));
        let (name, female, pos, town) = (p.name(), p.female, p.pos, p.town);
        let state = self.towns.get(town).map_or(Id::NONE, |t| t.state);
        if let Some(s) = self.states.get_mut(state) { s.study += 60.0 * (1.0 + s.epoch as f32); }
        let town = self.town_name(town);
        self.note(pos, 2, state, Fact::Genius { name, female, town });
    }

    // ---- fighting fires ----------------------------------------------------------------------------------

    /// Sends the nearest free adult to a burning cell.
    pub fn call_buckets(&mut self, c: usize) {
        let p = self.map.center(c);
        let now = self.tick;
        let who = self.crowd.near(p, 13.0).into_iter().filter(|&(s, d)| d > 1.0 && self.people.at(s as usize).is_some_and(|q| q.party.none() && !matches!(q.plan, Plan::Douse | Plan::Fight | Plan::Flee | Plan::Party) && !self.aboard(q) && q.age(now) > 13.0 && !q.is(tr::TIMID))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let Some(id) = who.and_then(|w| self.people.id_at(w.0 as usize)) else { return };
        let from = self.people[id].pos;
        let spot = p + (from - p).normalize_or(Vec2::X) * 1.6;
        let s = self.dry(spot, from);
        self.people[id].goal = Id(c as u32);
        self.people[id].load = None;
        self.go(id, s, Plan::Douse, 0);
    }
    fn douse(&mut self, id: Id, here: bool) {
        let (stage, pos, c) = { let p = &self.people[id]; (p.stage, p.pos, p.goal.0 as usize) };
        if stage & 1 == 0 {
            if !here { self.done(id); return; }
            self.wait(id, 10, Act::Hoe);
            self.people[id].stage = stage + 1;
            return;
        }
        self.fx.push(Fx::Splash(pos, 0.25));
        for n in self.map.neighbors8(c.min(self.map.len() - 1)).chain([c]).collect::<Vec<_>>() {
            let f = self.map.fire[n];
            if f > 0 { let k = f.saturating_sub(95); self.map.fire[n] = k.max(1); if k == 0 { self.burn_out(n, true); } }
        }
        let more = self.map.neighbors8(c).find(|&n| self.map.fire[n] > 1);
        if stage < 9 && let Some(n) = more { let p = self.map.center(n); let s = self.dry(p + (pos - p).normalize_or(Vec2::X) * 1.6, pos); self.people[id].goal = Id(n as u32); self.go(id, s, Plan::Douse, stage + 1); }
        else { self.done(id); }
    }
}

/// Moves one tick along the path. Returns true on arrival or when the way is blocked.
fn step(p: &mut Person, map: &mut Map, next: usize) -> bool {
    let here = map.cell(p.pos);
    let last = p.path.len() == 1;
    // Everyone keeps to a slightly different line, so that crowds do not merge into one figure. A bridge is narrow, though.
    // Through a gate all go in the middle.
    let off = |c: usize| map.center(c) + map.gateway(c).unwrap_or_default() + vec2((p.seed & 63) as f32 / 63.0 - 0.5, (p.seed >> 6 & 63) as f32 / 63.0 - 0.5) * if crate::bridge::planked(map, c) || map.gateway(c).is_some() { 0.24 } else { 0.55 };
    let aim = off(next);
    let d = aim - p.pos;
    let l = d.length();
    let bridge = map.on_road(p.pos);
    let wet = if bridge { 0.0 } else { map.depth(here) };
    // Boats of traders and fishers wait on rivers and seas, and they pass below bridges; everybody else has to swim.
    let sails = p.plan.sails() && map.water[here] - map.height[here] > FORD && (!bridge || p.act == Act::Sail && map.road[next] == 0);
    let mut v = PACE * p.culture.traits().walk;
    v *= match map.road[here] { 0 => if map.tree[here] != 0 { 0.82 } else { 0.95 }, 1 => 1.12, 2 => 1.28, _ => 1.5 };
    if sails { v *= 1.35; } else if wet > FORD { v *= 0.42; } else if wet > 0.1 { v *= 0.6; }
    if p.load.is_some() { v *= 0.88; }
    if matches!(p.plan, Plan::Flee | Plan::Douse) { v *= 1.6; }
    if p.hp < 40.0 { v *= 0.75; }
    // A train is coming.
    if map.train_at(here).is_some_and(|b| b.off(p.pos).abs() < APART) { v *= 2.0; }
    // Corners are cut, but not through water, nor at a gate or through a town wall.
    let turn = l <= 0.55 && !last && map.gateway(next).is_none() && {
        let (from, to) = (p.pos, off(p.path[p.path.len() - 2] as usize));
        let n = (from.distance(to) / 0.35) as usize;
        !map.walled_off(from, to) && (1..=n).all(|k| { let q = from + (to - from) * (k as f32 / (n + 1) as f32); map.depth(map.cell(q)) <= DAMP || map.on_road(q) })
    };
    if l <= v.max(if last { 0.05 } else if turn { 0.55 } else { 0.12 }) {
        p.path.pop();
        if last { p.pos = aim; return true; }
        return false;
    }
    p.dir = d / l;
    p.pos += p.dir * v;
    p.act = if sails { Act::Sail } else if matches!(p.plan, Plan::Flee | Plan::Douse) { Act::Run } else if p.load.is_some() || p.plan == Plan::Trade { Act::Carry } else { Act::Walk };
    // Whoever fishes gets into the boat where it floats, and does not wade beside it.
    if matches!(p.plan, Plan::Net | Plan::Raft) && { let c = map.cell(p.pos); map.depth(c) > SHALLOW && map.road[c] == 0 && map.flow[c] == [0, 0] } { p.act = Act::Sail; }
    if map.train_comes(p.prev, p.pos) { (p.pos, p.act) = (p.prev, Act::Stand); return false; }
    let c = map.cell(p.pos);
    if c != here {
        if map.depth(c) > FORD + 0.35 && !p.plan.sails() && p.plan != Plan::Swim && map.depth(here) <= FORD && !map.on_road(p.pos) { p.pos = p.prev; p.path.clear(); return true; }
        if map.depth(c) <= 0.05 && map.occ[c] == 0 && map.crop[c] == 0 {
            let w = map.wear[c];
            map.wear[c] = w.saturating_add(if w > 120 { 1 } else { 2 });
            if w / 24 != map.wear[c] / 24 { map.mark(c, DIRTY_GROUND); }
        }
        // Where many get wet feet, the town lays planks one day. Who only cuts a corner on the way does not count. As most go a long
        // way round before they wade, everyone who does shows how much a bridge is missed.
        else if !map.on_road(p.pos) && map.is_water(c) && map.depth(c) <= FORD { map.wear[c] = map.wear[c].saturating_add(WADED); }
        else if map.fence[c] == SHUT && map.fence[here] != SHUT { map.wear[c] = map.wear[c].saturating_add(CLIMBED); }
    }
    false
}
