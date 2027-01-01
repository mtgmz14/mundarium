//! Settlements: who does what, what gets built and where, fields, trade, new colonies and wandering camps.
use crate::chronicle::{Fact, Peril};
use crate::culture::*;
use crate::map::*;
use crate::model::*;
use crate::nature::CRAG;
use crate::bridge::over_water;
use crate::path::{PAVED, PITCH, Strides, Way};
use crate::streets::paved_by;
use crate::people::RATION;
use crate::util::*;
use crate::world::{TORN, World};
use glam::{Vec2, vec2};

const PLAN: u64 = 40;
/// Units of each good a person wants the town to keep.
pub(crate) const KEEP: [f32; GOODS] = [9.0, 0.9, 0.6, 0.35, 0.40, 0.45];
const VALUE: [f32; GOODS] = [1.0, 1.4, 1.6, 2.4, 5.0, 5.5];

/// The steepest ground that anybody has ever made a field of.
const TERRACE: f32 = 0.95;

impl World {
    pub(crate) fn town_step(&mut self) {
        for s in 1..self.fields.slots() { if (self.tick + s as u64) % 20 == 0 && let Some(id) = self.fields.id_at(s) { self.grow_field(id); } }
        for s in 1..self.towns.slots() {
            let Some(id) = self.towns.id_at(s) else { continue };
            if self.tick >= self.towns[id].next_plan { self.towns[id].next_plan = self.tick + PLAN; self.plan_town(id); }
        }
        // Ruins crumble year by year and finally vanish under the grass.
        for s in 1..self.buildings.slots() {
            if (self.tick + s as u64 * 7) % YEAR != 0 { continue; }
            let Some(id) = self.buildings.id_at(s) else { continue };
            let b = &mut self.buildings[id];
            if b.ruin == 0 { continue; }
            b.ruin += 1;
            let (c, old) = (self.map.cell(b.pos), b.ruin > b.kind.lasts(b.epoch));
            // What has collapsed frees its ground: fields spread over it, and where people live they clear the rubble away.
            let cleared = self.map.occ[c] != s as u32 && (self.map.crop[c] != 0 || self.map.lava[c] > 0.0 || self.map.depth(c) > 0.6 && self.buildings[id].kind != Kind::Dock || self.map.owner[c] != 0 && self.rng.chance(0.24));
            if old || cleared { self.remove_building(id); }
        }
    }

    // ---- founding ----------------------------------------------------------------------------------------

    /// Best spot for a first village of this people, away from everyone else.
    /// Where everything is settled, a pocket of no man's land at least `room` away from any town has to do.
    pub fn birthplace(&mut self, c: Culture, room: f32) -> Option<usize> {
        let (mut best, mut pocket): (Option<(f32, usize)>, Option<(f32, usize)>) = (None, None);
        for _ in 0..500 {
            let i = self.rng.below(self.map.len());
            let p = self.map.center(i);
            if p.x < 14.0 || p.y < 14.0 || p.x > self.map.w as f32 - 14.0 || p.y > self.map.h as f32 - 14.0 { continue; }
            let crowd = self.towns.iter().map(|(_, t)| t.pos.distance(p)).fold(1e9, f32::min);
            if crowd < room.min(40.0) { continue; }
            let s = self.site_score(c, p) + smooth(40.0, 110.0, crowd) * 0.25;
            if crowd >= 40.0 { if best.is_none_or(|b| s > b.0) { best = Some((s, i)); } }
            else if self.map.owner[i] == 0 && pocket.is_none_or(|b| s > b.0) { pocket = Some((s, i)); }
        }
        best.filter(|b| b.0 > 0.12).or(pocket.filter(|b| b.0 > 0.12)).map(|b| b.1)
    }
    /// How good a place is for a settlement: soil or ore for the people in question, water, level ground.
    pub fn site_score(&self, c: Culture, p: Vec2) -> f32 {
        let i = self.map.cell(p);
        if self.map.depth(i) > 0.05 || self.map.slope(i) > 0.55 || self.map.occ[i] != 0 { return -1.0; }
        let (mut s, mut wet, mut land, mut n) = (0.0, 0.0f32, 0.0, 0.0);
        for k in 0..28 {
            let a = k as f32 * 2.399_963;
            let q = p + vec2(m::cos(a), m::sin(a)) * (1.6 * (k as f32 + 0.5).sqrt() * 1.35);
            if !self.map.inside(q) { continue; }
            let j = self.map.cell(q);
            n += 1.0;
            if self.map.depth(j) > 0.05 { wet += 1.0; continue; }
            land += 1.0;
            s += c.site(&self.map, j) - self.map.rad[j] as f32 / 90.0 - if self.map.lava[j] > 0.0 || self.map.biome[j] == Biome::Ash as u8 { 0.6 } else { 0.0 } - (self.map.slope(j) - 0.5).max(0.0) * 0.3;
        }
        if land < n * 0.62 { return -1.0; }
        let mut v = s / land + (wet / n).min(0.22) * 0.8;
        // Places of great disasters are shunned for generations.
        for &(q, r, _) in &self.scars { if q.distance(p) < r { v -= 0.5; } }
        v
    }
    pub fn found_tribe(&mut self, culture: Culture, pos: Vec2, n: usize, announce: bool) -> Id {
        let mut folk = vec![];
        for i in 0..n {
            let age = if i < n * 2 / 3 { self.rng.range(17.0, 34.0) } else { self.rng.range(2.0, 13.0) };
            let q = pos + self.in_disc(3.0);
            let c = self.dry(q, pos);
            // Whoever had to look for dry ground finds a spot of their own there, or a whole family would stand in one point.
            let at = if c == self.map.cell(q) { q } else { self.map.center(c) + self.in_disc(0.42) };
            let p = self.person(culture, at, age, i % 2 == 0);
            folk.push(self.people.add(p));
        }
        let state = self.new_state(culture, folk[0]);
        let town = self.new_town(culture, state, pos, folk.clone(), false);
        for pair in folk[..n * 2 / 3].chunks(2) { if let [a, b] = pair { let line = self.people[*b].line; self.people[*a].spouse = *b; self.people[*a].line = line; self.people[*b].spouse = *a; } }
        self.towns[town].stock = [n as f32 * RATION * 0.9, 26.0, 8.0, 0.0, 2.0, 0.0];
        if culture == Culture::Tazgar { self.spawn_herd(Beast::Sheep, pos + vec2(4.0, 3.0), 7, town); self.spawn_herd(Beast::Horse, pos + vec2(-4.0, 3.0), 5, town); self.towns[town].herd = 12; }
        if culture == Culture::Skarn { self.spawn_herd(Beast::Goat, pos + vec2(4.0, 2.0), 6, town); self.towns[town].herd = 6; }
        if announce {
            let name = self.town_name(town);
            let first = !self.towns.iter().any(|(i, t)| i != town && t.culture == culture && !t.people.is_empty());
            self.note(pos, if first { 4 } else { 3 }, state, if first { Fact::Arrival { culture, town: name } } else { Fact::Newcomers { culture, town: name } });
        }
        town
    }
    pub fn new_town(&mut self, culture: Culture, state: Id, pos: Vec2, folk: Vec<Id>, colony: bool) -> Id {
        let name = self.new_name(culture, pos, false);
        let angle = self.rng.range(0.0, std::f32::consts::TAU);
        let epoch = self.states.get(state).map_or(0, |s| s.epoch);
        let id = self.towns.add(Town {
            name: name.clone(), culture, state, pos, founded: self.tick, people: vec![], buildings: vec![], fields: vec![], stock: [folk.len() as f32 * RATION * 0.5, 14.0, 4.0, 0.0, 0.0, 0.0], wealth: 0.0,
            jobs: [0; JOBS], want: [0; JOBS], radius: 8.0, angle, epoch, mood: 0.6, unrest: 0.05, dread: 0.0, awe: 0.0, scar: None, hunger: 0.0, next_plan: self.tick + 5, claimed: 0, ruler: Id::NONE,
            food_in: [0.0; 2], food_out: [0.0; 2], near: vec![], near_at: 0, walled: false, shore: vec![], quarry: vec![], sick: 0, famine: false, held: 0, blight: 0.0, blessed: 0, inspired: 0, discord: 0,
            milk: 0.0, herd: 0, alarm: 0, settled: self.tick, ring: vec![], roadwork: vec![], stats_dead: 0, moving: false,
        });
        for f in folk { self.move_in(f, id); }
        if let Some(s) = self.states.get_mut(state) { s.towns.push(id); if s.capital.none() { s.capital = id; } }
        // A hearth to gather around and the first roofs come along with the settlers.
        let (p, a) = self.find_site(id, Kind::Hall).unwrap_or((pos, angle));
        self.add_building(Kind::Hall, id, p, a, culture, epoch, 1.0);
        self.claim(id);
        let n = self.towns[id].people.len();
        for _ in 0..(n / 7).max(1) { if let Some((p, a)) = self.find_site(id, Kind::House) { self.add_building(Kind::House, id, p, a, culture, epoch, 0.55); } }
        self.tally.founded += 1;
        if colony {
            // The first daughter of a town is news, and so is one on a new shore. After that they are counted in fives.
            let (st, seat, many) = (self.state_name(state), self.states.get(state).map(|s| s.capital), self.states.get(state).map_or(0, |s| s.towns.len()));
            let shore = seat.and_then(|c| self.towns.get(c)).is_some_and(|c| self.land[self.map.cell(c.pos)] != self.land[self.map.cell(pos)]) && self.towns.iter().filter(|(i, t)| *i != id && t.state == state && self.land[self.map.cell(t.pos)] == self.land[self.map.cell(pos)]).count() == 0;
            self.note(pos, if many == 2 || many % 5 == 0 || shore { 2 } else { 1 }, state, Fact::TownFounded { town: name, state: st, culture, colony });
        }
        id
    }
    /// Gives up a settlement. Its houses stay behind as ruins.
    pub fn abandon(&mut self, id: Id, peril: Option<Peril>, quiet: bool) {
        let Some(t) = self.towns.get(id) else { return };
        let (pos, name, state, buildings, fields, folk, tents) = (t.pos, t.name.clone(), t.state, t.buildings.clone(), t.fields.clone(), t.people.clone(), t.culture == Culture::Tazgar && t.epoch < 2);
        let wonder = buildings.iter().filter_map(|&b| self.buildings.get(b)).find(|b| b.kind == Kind::Wonder && b.done > 0.3).map(|b| b.culture);
        for b in buildings {
            if tents || self.buildings.get(b).is_some_and(|b| b.done < 1.0) { self.remove_building(b); }
            else { self.forsake(b); }
        }
        for f in fields { if let Some(f) = self.fields.remove(f) { for c in f.cells { self.map.crop[c as usize] = 0; self.map.mark(c as usize, DIRTY_GROUND); } } }
        for o in &mut self.map.owner { if *o == id.slot() as u16 { *o = 0; } }
        for f in folk { if let Some(p) = self.people.get_mut(f) { p.town = Id::NONE; p.home = Id::NONE; p.inside = false; } }
        self.forget_town(id);
        if let Some(c) = wonder { self.wonder_lost(pos, id, c, peril); }
        for (_, a) in self.beasts.iter_mut() { if a.town == id { a.town = Id::NONE; } }
        if let Some(s) = self.states.get_mut(state) { s.towns.retain(|&x| x != id); }
        self.towns.remove(id);
        self.map.dirty.iter_mut().for_each(|d| *d |= DIRTY_GROUND);
        if !quiet { self.tally.lost += 1; self.note(pos, 2, state, Fact::TownLost { town: name, peril }); }
    }

    /// Notes the banks and rocks that the people of a town work at.
    pub(crate) fn survey(&mut self, id: Id) {
        let t = &self.towns[id];
        let (pos, r) = (t.pos, t.radius);
        // Nobody goes to the far end of the land for what lies at the door: the nearest banks and rocks come first.
        let mut cells = self.map.disc(pos, r + 12.0);
        cells.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let (mut shore, mut stone, mut ore, mut crag) = (vec![], vec![], vec![], vec![]);
        let home = self.land[self.map.cell(pos)];
        for (c, _) in cells {
            if self.map.depth(c) > 0.4 || self.land[c] != home { continue; }
            if shore.len() < 80 && self.map.neighbors4(c).any(|n| self.map.depth(n) > 0.35 && self.map.biome(n).water()) { shore.push(c as u32); }
            if self.map.occ[c] != 0 { continue; }
            if self.map.ore[c] != 0 && self.map.ore_left[c] > 0 { if ore.len() < 24 { ore.push(c as u32); } } else if self.map.biome(c) == Biome::Rock {
                let l = if self.map.slope(c) < CRAG { &mut stone } else { &mut crag };
                if l.len() < 24 { l.push(c as u32); }
            }
        }
        // Stone is broken at the foot of a cliff. Nobody hangs in its face, unless there is nothing else.
        if stone.is_empty() { stone = crag; }
        let t = &mut self.towns[id];
        t.shore = { let k = if shore.len() > 40 { 2 } else { 1 }; shore.into_iter().step_by(k).collect() };
        t.quarry = stone.into_iter().chain(ore).collect();
    }

    // ---- the regular council -----------------------------------------------------------------------------

    fn plan_town(&mut self, id: Id) {
        let now = self.tick;
        if self.towns[id].people.is_empty() { let p = self.towns[id].scar; self.abandon(id, p, false); return; }
        if self.towns[id].moving {
            // On the road nobody plans houses. If the caravan is gone the camp stays where it is.
            if !self.parties.iter().any(|(_, p)| p.errand == Errand::Move && p.town == id) { self.pitch_camp(id); }
            return;
        }
        let t = &self.towns[id];
        let folk = t.people.clone();
        let (state, culture, pos) = (t.state, t.culture, t.pos);
        let pop = folk.len() as f32;
        let known = self.states.get(state).map_or(Known::default(), |s| s.known);

        let (mut jobs, mut hunger, mut mood, mut sick, mut own) = ([0u16; JOBS], 0.0, 0.0, 0u16, 0usize);
        for &p in &folk { let q = &self.people[p]; jobs[q.job as usize] += 1; hunger += q.hunger; mood += q.mood; sick += (q.sick > 0) as u16; own += (q.culture == culture) as usize; }
        let herd = if now % (PLAN * 4) < PLAN { self.owned(id) as u16 } else { self.towns[id].herd };
        let ready: Vec<Kind> = self.towns[id].buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| b.ready()).map(|b| b.kind).collect();
        let has = |k: Kind| ready.contains(&k);
        let store = 260.0 + ready.iter().filter(|&&k| k == Kind::Granary).count() as f32 * if culture == Culture::Halmar { 1300.0 } else { 900.0 };
        let weary = self.states.get(state).map_or(0.0, |s| s.weariness);
        let rooms = self.free_rooms(id);
        let rolled = now / YEAR != (now - PLAN.min(now)) / YEAR;
        let cold = smooth(6.0, -6.0, self.celsius_now(self.map.cell(pos)));

        let t = &mut self.towns[id];
        t.jobs = jobs; t.hunger = hunger / pop; t.sick = sick; t.herd = herd;
        if rolled { t.food_in = [0.0, t.food_in[0]]; t.food_out = [0.0, t.food_out[0]]; }
        // Grain rots above what the barns can hold; tools wear out; hearths burn wood in the cold.
        if t.stock[0] > store { t.stock[0] = lerp(t.stock[0], store, 0.12); }
        t.stock[0] *= if has(Kind::Granary) { 0.9965 } else { 0.990 };
        t.stock[Good::Tools as usize] *= 0.9935;
        // Coal takes the place of firewood in the age of steam.
        t.stock[Good::Wood as usize] = (t.stock[Good::Wood as usize] - pop * if t.epoch >= 3 { 0.012 } else { 0.035 } * cold).max(0.0);
        let wares = t.stock[Good::Wares as usize] / (pop * 0.4 + 1.0);
        t.stock[Good::Wares as usize] = (t.stock[Good::Wares as usize] * 0.98 - pop * 0.004).max(0.0);
        t.awe *= 0.9955;
        self.heal(id, 0.9955);
        let t = &mut self.towns[id];
        let years = t.stock[0] / (pop * RATION);
        t.mood = (0.42 + if known.has(Tech::Electricity) { 0.06 } else { 0.0 } + 0.30 * smooth(0.0, 0.5, years) - 0.4 * t.hunger + 0.12 * wares.min(1.0) - if rooms < 0 { (0.10 + -rooms as f32 / pop * 0.3).min(0.3) } else { 0.0 } - 0.42 * t.dread + 0.18 * t.awe - 0.22 * weary
            + if has(Kind::Shrine) { 0.07 } else { 0.0 } + if has(Kind::Monument) { 0.05 } else { 0.0 } + if has(Kind::Wonder) { 0.08 } else { 0.0 } + if t.blessed > now { 0.2 } else { 0.0 } - (sick as f32 / pop * 0.55).min(0.4)).clamp(0.0, 1.0);
        let starving = t.hunger > 0.42 && years < 0.05;
        let tame = t.herd == 0 && pop > 16.0;
        let famine = t.famine;
        if starving && !famine { self.famine_begins(id); } else if famine && years > 0.25 { self.famine_ends(id); }
        // Whoever has learnt to keep animals catches the first few in the wild.
        if tame && self.herd_goal(id) > 3.0 && self.rng.chance(0.012) { self.spawn_herd(if culture == Culture::Skarn { Beast::Goat } else { Beast::Cattle }, pos + vec2(3.5, 2.5), 3, id); self.towns[id].herd = 3; }
        let foreign = 1.0 - own as f32 / pop;
        self.stir(id, mood / pop, foreign, weary);
        if !self.towns.has(id) { return; }
        // Unrest may have cost lives.
        let folk = self.towns[id].people.clone();
        if folk.is_empty() { return; }

        self.allocate(id, &folk, known, &ready);
        self.house_people(id, &folk);
        if now - self.towns[id].claimed > YEAR * 2 { self.claim(id); }
        self.plan_fields(id, known);
        // A landing stage without water is no use to anyone, and houses do not stand on a slope that was not there when they were built.
        let stages: Vec<Id> = self.towns[id].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::Dock)).collect();
        for b in stages { self.undermine(b, 0.36, TORN); }
        // Whatever a new lake has closed over falls within the year, all of it and not one house after another.
        let sunk: Vec<Id> = self.towns[id].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| self.drowned(b))).collect();
        for b in sunk { self.undermine(b, 0.20, TORN); }
        if let Some(&b) = { let n = self.towns[id].buildings.len(); let k = self.rng.below(n.max(1)); self.towns[id].buildings.get(k) } { self.undermine(b, 0.36, TORN); }
        self.give_up_sites(id);
        self.plan_building(id, known, &ready, rooms);
        self.lay_roads(id, known);
        self.lay_planks(id);
        self.modernise(id);
        self.let_go(id, rooms, pop as i32);
        if self.wander(id, years) { return; }
        self.expand(id, years, known);
        self.outbreak(id, sick);
        self.hopeless(id, starving);
    }

    /// Natural epidemics start where people live tightly and badly.
    fn outbreak(&mut self, id: Id, sick: u16) {
        let t = &self.towns[id];
        let pop = t.people.len() as f32;
        if self.plague.is_some() || pop < 70.0 || sick > 0 || self.tick < self.plagued_until { return; }
        let risk = 0.000045 * (pop / 100.0) * (1.0 + t.hunger * 5.0) * (1.4 - t.mood);
        if self.rng.chance(risk) {
            let (pos, folk) = (t.pos, t.people.clone());
            self.start_plague(pos, false);
            for _ in 0..4 { let v = folk[self.rng.below(folk.len())]; self.infect(v); }
        }
    }

    /// Chooses how many hands every trade needs and nudges people towards it.
    fn allocate(&mut self, id: Id, folk: &[Id], known: Known, ready: &[Kind]) {
        let now = self.tick;
        let adults: Vec<Id> = folk.iter().copied().filter(|&p| { let q = &self.people[p]; let a = q.age(now); (14.0..68.0).contains(&a) && q.party.none() && q.job != Job::Leader }).collect();
        if adults.is_empty() { return; }
        let t = &self.towns[id];
        let (n, pop) = (adults.len() as f32, folk.len() as f32);
        let years = t.stock[0] / (pop * RATION);
        let count = |k: Kind| ready.iter().filter(|&&x| x == k).count() as f32;
        let mut want = [0.0f32; JOBS];
        // Barns are kept filled for eight months ahead: emptier ones call more people to the fields and woods, fuller ones let them go.
        let mut need = pop * RATION * (1.05 + ((0.65 - years) * 1.1).clamp(-0.75, 0.85));
        let mut give = |job: Job, most: f32, yields: f32, want: &mut [f32; JOBS]| { let k = most.min((need / yields).max(0.0)); want[job as usize] += k; need -= k * yields; };
        let tools = sat(t.stock[Good::Tools as usize] / (pop * 0.35 + 1.0));
        let good = 1.0 + tools * 0.35;
        give(Job::Herder, t.herd as f32 * 18.0 / 40.0, 40.0 * good, &mut want);
        if t.culture == Culture::Yrven { give(Job::Forager, (n * 0.55).min(self.groves(id) * 0.5), 36.0 * good * known.garden(), &mut want); }
        if known.has(Tech::Farming) && t.culture != Culture::Tazgar || known.epoch() >= 2 {
            // Grain is counted by the land it grows on, not by the hands: at harvest time everybody helps.
            let land: usize = t.fields.iter().filter_map(|&f| self.fields.get(f)).map(|f| f.cells.len()).sum();
            let hands = (t.fields.len() as f32 / 1.30).max(1.0);
            give(Job::Farmer, hands, land as f32 * 3.0 * (known.farm() + tools * 0.3) / hands, &mut want);
        }
        // Boats find more room on the water than people with rods on the bank.
        let boats = 1.0 + [Tech::Sailing, Tech::Navigation, Tech::Steam].iter().filter(|&&k| known.has(k)).count() as f32 * 0.6;
        let nets = (t.shore.len() as f32 / 4.0 * boats).min(n * (0.18 + 0.06 * boats));
        give(Job::Fisher, nets, known.catch() * 1.3 * good, &mut want);
        let game = self.herd.near(t.pos, t.radius + 22.0).iter().filter(|&&(s, _)| self.beasts.at(s as usize).is_some_and(|b| b.town.none())).count() as f32;
        give(Job::Hunter, (game / 5.0).min(n * if t.culture == Culture::Yrven { 0.22 } else { 0.12 }), 26.0, &mut want);
        give(Job::Forager, n, 25.0 * good * if t.culture == Culture::Yrven { 1.0 } else { known.orchard() }, &mut want);

        let threat = self.states.get(t.state).map_or(0.0f32, |s| { let war = self.wars.iter().any(|w| w.a == t.state || w.b == t.state); let foe = s.relations.iter().map(|r| -r.opinion).fold(0.0, f32::max); (if war { 0.7 } else { 0.0 }) + (foe / 160.0).max(0.0) });
        let sites = t.buildings.iter().filter(|&&b| self.buildings.get(b).is_some_and(|b| b.done < 1.0 || b.hp < 0.8)).count() as f32;
        let great = t.buildings.iter().any(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::Wonder && b.done < 1.0));
        want[Job::Builder as usize] = (1.0 + sites * 1.3 + if great { 5.0 } else { 0.0 }).min(1.0 + n * 0.18);
        let wood = t.stock[Good::Wood as usize];
        want[Job::Woodcutter as usize] = if wood < 14.0 + pop * 0.35 { 1.0 + n * 0.13 } else if wood < 40.0 + pop { n * 0.06 } else { 0.0 };
        if !t.quarry.is_empty() {
            let (stone, ore) = (t.stock[Good::Stone as usize], t.stock[Good::Ore as usize]);
            // A wall swallows more stone than all the houses of the town.
            let wall = if !t.ring.is_empty() || !t.walled && matches!(t.culture, Culture::Skarn | Culture::Halmar) && known.has(Tech::Masonry) && pop > 80.0 && threat > 0.15 { pop * 1.2 } else { 0.0 };
            let (short, plenty) = (stone < 12.0 + pop * 0.35 + wall || ore < 5.0 + pop * 0.12, stone > 60.0 + pop * 2.0 && ore > 8.0 + pop * 0.25);
            want[Job::Miner as usize] = n * if t.culture == Culture::Skarn { 0.15 } else { 0.05 } * if short { 1.3 } else if plenty { 0.15 } else { 0.4 };
        }
        if known.has(Tech::Bronze) { want[Job::Smith as usize] = ((count(Kind::Smithy) + count(Kind::Factory)) * 3.0).min(t.stock[Good::Ore as usize] / 2.0).min(n * 0.12); }
        want[Job::Artisan as usize] = ((count(Kind::Craft) + count(Kind::Factory) * 2.0) * 3.0).min(n * (0.07 + 0.02 * known.epoch() as f32)) * if wood < 4.0 { 0.3 } else { 1.0 };
        want[Job::Trader as usize] = if known.has(Tech::Wheel) || count(Kind::Market) > 0.0 { (0.8 + pop / 42.0) * (1.0 + 0.5 * count(Kind::Market)).min(2.0) } else if pop > 45.0 || (t.culture == Culture::Skarn && pop > 20.0) { 1.0 } else { 0.0 };
        want[Job::Scholar as usize] = if count(Kind::School) > 0.0 { (n * 0.05).max(1.0) * if t.culture == Culture::Yrven { 1.3 } else { 1.0 } } else if pop > 26.0 { 1.0 } else { 0.0 };
        if known.has(Tech::Healing) { want[Job::Healer as usize] = pop / 55.0 + if t.sick > 2 { 1.0 } else { 0.0 }; }
        if pop > 18.0 { want[Job::Soldier as usize] = n * (0.025 + 0.10 * threat.min(1.0)) * t.culture.traits().aggression.max(0.8); }

        // Food first; the other trades share what is left.
        let food: f32 = want[1..6].iter().sum();
        let hungry = t.hunger > 0.3 || years < 0.12;
        let cap = n * if hungry { 0.92 } else { 0.80 };
        if food > cap { for w in &mut want[1..6] { *w *= cap / food; } }
        let food = food.min(cap);
        let rest: f32 = want[6..15].iter().sum();
        let room = (n - food).max(0.0);
        if rest > room { for w in &mut want[6..15] { *w *= room / rest; } }
        else {
            // Hands to spare gather what grows wild; the later the age, the more of them find work in the town.
            let spare = room - rest;
            let wild = [0.55, 0.50, 0.36, 0.20, 0.10][known.epoch() as usize];
            let shops = count(Kind::Craft) + count(Kind::Factory) * 2.0;
            let craft = if shops > 0.0 { ((0.70 - wild) * spare).min(shops * 6.0) } else { 0.0 };
            // By the sea half of them would rather fish.
            let idle = spare * 0.70 - craft;
            let afloat = (nets - want[Job::Fisher as usize]).clamp(0.0, idle * if boats > 1.0 { 0.5 } else { 0.2 });
            want[Job::Woodcutter as usize] += spare * 0.12; want[Job::Builder as usize] += spare * 0.13; want[Job::Artisan as usize] += craft; want[Job::Fisher as usize] += afloat; want[Job::Forager as usize] += idle - afloat;
        }

        let mut have = [0i32; JOBS];
        for &p in &adults { have[self.people[p].job as usize] += 1; }
        let goal: Vec<i32> = want.iter().map(|w| (w + 0.35) as i32).collect();
        let mut moves = 3 + adults.len() / 9;
        // Leaning towards a trade by temper.
        let fit = |tr_: u16, j: usize| -> i32 {
            let b = |t: u16| (tr_ & t != 0) as i32;
            match Job::ALL[j] { Job::Soldier => b(tr::BRAVE) * 3 + b(tr::WRATHFUL) * 2 + b(tr::HARDY) - b(tr::TIMID) * 4 - b(tr::KIND), Job::Scholar => b(tr::CLEVER) * 4 + b(tr::CURIOUS) * 2, Job::Healer => b(tr::KIND) * 3 + b(tr::DEVOUT), Job::Trader => b(tr::GREEDY) * 2 + b(tr::CHARMING) * 2 + b(tr::CURIOUS),
                Job::Smith | Job::Builder => b(tr::DILIGENT) * 2 + b(tr::HARDY), Job::Hunter => b(tr::BRAVE) + b(tr::CALM), _ => 0 }
        };
        let order: Vec<Id> = { let k = if adults.is_empty() { 0 } else { self.rng.below(adults.len()) }; adults[k..].iter().chain(&adults[..k]).copied().collect() };
        for p in order {
            if moves == 0 { break; }
            let j = self.people[p].job as usize;
            if j != 0 && have[j] <= goal[j] { continue; }
            let q = self.people[p].traits;
            let Some(best) = (1..15).filter(|&k| have[k] < goal[k]).max_by_key(|&k| ((goal[k] - have[k]) * 10 / goal[k].max(1) + fit(q, k) * 3, 15 - k)) else { break };
            have[j] -= 1; have[best] += 1; moves -= 1;
            self.people[p].job = Job::ALL[best];
        }
        for &p in folk { let a = self.people[p].age(now); if !(14.0..68.0).contains(&a) && self.people[p].job != Job::Leader { self.people[p].job = Job::None; } }
        let t = &mut self.towns[id];
        for (w, g) in t.want.iter_mut().zip(&goal) { *w = (*g).max(0) as u16; }
    }

    /// Families move into free houses, couples under one roof.
    fn house_people(&mut self, id: Id, folk: &[Id]) {
        let houses: Vec<Id> = self.towns[id].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && b.room() > 0)).collect();
        for &h in &houses { let n = folk.iter().filter(|&&p| self.people[p].home == h).count(); self.buildings[h].tenants = n as u8; }
        let mut k = 0;
        for &p in folk {
            let q = &self.people[p];
            if self.buildings.has(q.home) { continue; }
            let near = [q.spouse, q.mother, q.father].into_iter().filter_map(|r| self.people.get(r)).filter(|r| r.town == id).map(|r| r.home).find(|&h| self.buildings.get(h).is_some_and(|b| b.ready() && b.tenants < b.room()));
            let home = near.or_else(|| { while k < houses.len() { let b = &self.buildings[houses[k]]; if b.tenants < b.room() { return Some(houses[k]); } k += 1; } None });
            self.people[p].home = home.unwrap_or(Id::NONE);
            if let Some(h) = home { self.buildings[h].tenants += 1; }
        }
    }

    // ---- fields ------------------------------------------------------------------------------------------

    fn grow_field(&mut self, id: Id) {
        let f = &self.fields[id];
        // Nobody ploughs a slope from which the soil would slide, if the land has risen or sunk since.
        let steep = f.cells.iter().filter(|&&c| self.map.slope(c as usize) > TERRACE + 0.04).count();
        if f.cells.is_empty() || steep * 3 > f.cells.len() || !self.towns.has(f.town) { self.leave_field(id); return; }
        if !f.sown { return; }
        let c = f.cells[0] as usize;
        let t = self.celsius_now(c);
        let dry = self.parched(f.pos);
        let water = smooth(0.06, 0.46, self.map.moist[c] as f32 / 255.0 + self.wet * 0.13 + self.rain_at(f.pos) * 0.35) * (1.0 - 0.8 * dry);
        let blessed = self.towns[f.town].blessed > self.tick;
        let harm = (self.map.rad[c] as f32 / 160.0 + self.gloom * 0.8).min(1.0);
        let grow = 20.0 / (YEAR as f32 * 0.30) * smooth(3.0, 11.0, t) * (0.30 + 0.70 * water) * (1.0 - harm) * (1.0 - 0.55 * dry) * if blessed { 1.5 } else { 1.0 };
        let season = self.season();
        let f = &mut self.fields[id];
        let old = f.grown;
        // Seed sown in autumn sprouts and waits for spring. Grain still standing when the hard frosts come is lost.
        let most = if season > 0.5 && old <= 0.13 { 0.13 } else { 1.05 };
        f.grown = (f.grown + grow - if t < 0.0 { 0.012 } else { 0.0 } - if dry > 0.5 && f.grown > 0.2 { 0.008 } else { 0.0 }).clamp(0.0, most);
        let lost = season > 0.945 && f.grown > 0.2;
        if lost { f.sown = false; f.grown = 0.0; }
        let frozen = season > 0.5 && t < if season > 0.74 { 7.0 } else { 3.0 } && old > 0.2 && self.map.crop[c] != WITHERED;
        if (old * 10.0) as i32 != (f.grown * 10.0) as i32 || lost { self.paint_field(id); }
        if frozen && !lost { self.show_field(id, WITHERED); }
    }
    /// Gives a field back to the grass.
    fn leave_field(&mut self, id: Id) {
        let Some(f) = self.fields.remove(id) else { return };
        for c in f.cells { self.map.crop[c as usize] = 0; self.map.mark(c as usize, DIRTY_GROUND); }
        if let Some(t) = self.towns.get_mut(f.town) { t.fields.retain(|&x| x != id); }
    }
    pub fn paint_field(&mut self, id: Id) {
        let Some(f) = self.fields.get(id) else { return };
        // What has withered does not turn green again.
        let pale = f.sown && f.grown > 0.2 && self.season() > 0.5 && f.cells.first().is_some_and(|&c| self.map.crop[c as usize] == WITHERED);
        self.show_field(id, if pale { WITHERED } else if f.sown { 2 + (f.grown * 240.0) as u8 } else { 1 });
    }
    fn show_field(&mut self, id: Id, v: u8) {
        for c in self.fields[id].cells.clone() { let c = c as usize; self.map.crop[c] = v; self.map.mark(c, DIRTY_GROUND); }
    }
    fn plan_fields(&mut self, id: Id, known: Known) {
        let t = &self.towns[id];
        if !known.has(Tech::Farming) || (t.culture == Culture::Tazgar && known.epoch() < 2) { return; }
        let pop = t.people.len() as f32;
        // Forest folk plough only when there are not enough trees left to live from.
        // The horde takes to the plough late, but its great towns cannot live from herds alone.
        let late = known.epoch().saturating_sub(2) as f32;
        let share = match t.culture { Culture::Halmar => 1.15, Culture::Yrven => lerp(1.05, 0.40, sat(self.groves(id) / (pop * 0.6 + 1.0))), Culture::Skarn => 0.75 + 0.10 * late, Culture::Tazgar => 0.40 + 0.30 * late };
        let want = pop * RATION * share / (30.0 * known.farm());
        let have = t.fields.len() as f32;
        // Worn-out soil is left to the grass for a generation, and a better patch is broken instead.
        if have > 2.0 && self.rng.chance(0.12) {
            let mean = |f: &Field| f.cells.iter().map(|&c| self.map.fert[c as usize] as f32).sum::<f32>() / f.cells.len().max(1) as f32;
            let worn = t.fields.iter().filter_map(|&f| self.fields.get(f).filter(|q| q.grown < 0.2).map(|q| (mean(q), f))).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((v, f)) = worn && v < 80.0 { self.leave_field(f); return; }
        }
        let t = &self.towns[id];
        if have < want && have < t.jobs[Job::Farmer as usize] as f32 * 1.7 + 2.0 { self.new_field(id); }
        else if have > want * 1.25 + 2.0 && self.rng.chance(0.3) { let f = self.towns[id].fields[0]; self.leave_field(f); }
    }
    /// Living trees that the people of a town can reach, judged by a look round.
    fn groves(&self, id: Id) -> f32 {
        const LOOKS: usize = 72;
        let t = &self.towns[id];
        let r = t.radius + 6.0;
        let n = (0..LOOKS).filter(|&i| { let (a, d) = (i as f32 * 2.399_963, r * ((i as f32 + 0.5) / LOOKS as f32).sqrt()); let q = t.pos + vec2(m::cos(a), m::sin(a)) * d; self.map.inside(q) && { let c = self.map.cell(q); self.map.tree[c] != 0 && self.map.tree[c] != Tree::Dead as u8 } }).count();
        n as f32 / LOOKS as f32 * std::f32::consts::PI * r * r
    }
    /// Good for a field: not built over, not too steep, not poisoned, and no sandbank that the next high water takes away.
    fn arable(&self, c: usize, slot: u16, steep: f32) -> bool {
        self.map.owner[c] == slot && self.map.occ[c] == 0 && self.map.crop[c] == 0 && self.map.road[c] == 0 && self.map.rail[c] == 0 && self.map.depth(c) <= 0.02 && self.map.shores(c) <= 3 && self.map.slope(c) < steep && self.map.rad[c] < 40 && self.map.lava[c] <= 0.0 && self.map.scorch[c] < 200
    }
    fn new_field(&mut self, id: Id) {
        let t = &self.towns[id];
        let (pos, r, slot, yrven, epoch) = (t.pos, t.radius, id.slot() as u16, t.culture == Culture::Yrven, t.epoch);
        // Mountain folk lay their fields in terraces. Others learn it when the good land runs out.
        let steep = if t.culture == Culture::Skarn { TERRACE } else { 0.62 + 0.06 * epoch as f32 };
        let hand = Strides::from(&self.map, self.map.cell(pos), r as usize + 4);
        let mut best = (0.10, 0usize);
        for _ in 0..26 {
            let a = self.rng.f() * std::f32::consts::TAU;
            let d = lerp(4.5, r, self.rng.f().sqrt());
            let q = pos + vec2(m::cos(a), m::sin(a)) * d;
            if !self.map.inside(q) { continue; }
            let c = self.map.cell(q);
            if !self.arable(c, slot, steep) || !hand.at_hand(&self.map, c) { continue; }
            let v = self.map.fert[c] as f32 / 255.0 - (d - 6.0).max(0.0) * 0.008 - if d < 5.5 { 0.2 } else { 0.0 } - if self.map.tree[c] != 0 { if yrven { 0.6 } else { 0.20 } } else { 0.0 };
            if v > best.0 { best = (v, c); }
        }
        if best.1 == 0 { return; }
        let size = 8 + self.rng.below(5) + epoch as usize * 2;
        let (mut cells, mut edge) = (vec![best.1 as u32], vec![best.1]);
        while cells.len() < size && !edge.is_empty() {
            let k = self.rng.below(edge.len().min(3));
            let c = edge[k];
            let next: Vec<usize> = self.map.neighbors4(c).filter(|&n| self.arable(n, slot, steep) && !cells.contains(&(n as u32)) && self.map.center(n).distance(pos) > 3.6).collect();
            if next.is_empty() { edge.remove(k); continue; }
            let n = next[self.rng.below(next.len())];
            cells.push(n as u32);
            edge.push(n);
        }
        if cells.len() < 5 { return; }
        let mut mid = Vec2::ZERO;
        // Two strips side by side with the same number would look like one that is ripe on one half only.
        let around: Vec<u8> = cells.iter().flat_map(|&c| self.map.neighbors8(c as usize)).filter(|&n| self.map.crop[n] != 0).map(|n| self.map.plot[n]).collect();
        let mut plot = self.rng.next() as u8;
        while around.contains(&plot) { plot = plot.wrapping_add(37); }
        for &c in &cells {
            let c = c as usize;
            mid += self.map.center(c);
            if self.map.tree[c] != 0 { self.map.tree[c] = 0; self.towns[id].stock[Good::Wood as usize] += 1.5; let st = self.towns[id].state; self.anger_forest(c, st); }
            self.map.crop[c] = 1;
            self.map.plot[c] = plot;
            self.map.grass[c] = 0;
            self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
        }
        let pos = mid / cells.len() as f32;
        let f = self.fields.add(Field { town: id, cells, pos, grown: 0.0, sown: false, worked: 0, idle: 0 });
        self.towns[id].fields.push(f);
    }

    // ---- building ----------------------------------------------------------------------------------------

    /// Timber and stone for a building, of which only a part has to be new. Peoples build with what their land gives them:
    /// without a quarry timber takes the place of stone, and where the woods are gone brick and stone take the place of timber.
    fn bill(&self, id: Id, kind: Kind, epoch: u8, timber: f32, stone: f32) -> (f32, f32) {
        let t = &self.towns[id];
        let (w, s, _) = kind.cost(epoch);
        let (w, s) = (w * timber, s * stone);
        let tent = t.culture == Culture::Tazgar && epoch < 2;
        let (w, s) = match t.culture { Culture::Skarn => (w * 0.55, s * 1.25), Culture::Yrven => (w * 1.1, s * 0.35), Culture::Tazgar if tent => (w * 0.6, 0.0), _ => (w, s) };
        let (no_wood, no_stone) = ((w - t.stock[Good::Wood as usize]).max(0.0), (s - t.stock[Good::Stone as usize]).max(0.0));
        if t.quarry.is_empty() { (w + no_stone * 0.8, s - no_stone) }
        else if no_wood > 0.0 && epoch > 0 && !tent && t.stock[Good::Stone as usize] > s + no_wood * 2.5 + 8.0 { (w - no_wood, s + no_wood * 2.5) }
        else { (w, s) }
    }
    fn plan_building(&mut self, id: Id, known: Known, ready: &[Kind], rooms: i32) {
        let t = &self.towns[id];
        let pop = t.people.len() as f32;
        let open = t.buildings.iter().filter(|&&b| self.buildings.get(b).is_some_and(|b| b.done < 1.0 && !matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate))).count();
        if open as f32 >= 1.0 + pop / 45.0 { return; }
        let all: Vec<Kind> = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).map(|b| b.kind).collect();
        let n = |k: Kind| all.iter().filter(|&&x| x == k).count() as f32;
        let sites = all.iter().filter(|&&k| k == Kind::House).count() as i32 - ready.iter().filter(|&&k| k == Kind::House).count() as i32;
        let cu = t.culture;
        let years = t.stock[0] / (pop * RATION);
        let warlike = self.wars.iter().any(|w| w.a == t.state || w.b == t.state) || cu.traits().aggression > 1.2;
        let threatened = self.states.get(t.state).is_some_and(|s| s.relations.iter().any(|r| r.opinion < -25.0));
        let mut list: Vec<(f32, Kind)> = vec![];
        if n(Kind::Hall) < 1.0 && pop > 12.0 { list.push((2.9, Kind::Hall)); }
        if rooms < 2 + (pop / 14.0) as i32 + sites * -5 { list.push((3.0, Kind::House)); }
        if n(Kind::Granary) < (pop / 85.0).floor() + (pop > 22.0) as i32 as f32 && (known.has(Tech::Pottery) || pop > 40.0) { list.push((if years > 0.6 { 2.8 } else { 1.6 }, Kind::Granary)); }
        if known.has(Tech::Bronze) && n(Kind::Smithy) < (pop / 130.0).ceil() && !t.quarry.is_empty() && pop > 24.0 { list.push((2.2, Kind::Smithy)); }
        if known.has(Tech::Bronze) && n(Kind::Mine) < 1.0 && t.quarry.iter().any(|&c| self.map.ore[c as usize] != 0) && pop > 30.0 { list.push((2.1, Kind::Mine)); }
        if pop > 34.0 && n(Kind::Craft) < (pop / (120.0 - 12.0 * known.epoch() as f32)).ceil() { list.push((1.5, Kind::Craft)); }
        if pop > 46.0 && n(Kind::Market) < (pop / 260.0).ceil() { list.push((1.7, Kind::Market)); }
        if pop > 38.0 + t.dread * -14.0 && n(Kind::Shrine) < (pop / 220.0).ceil() { list.push((1.3 + t.awe + t.dread, Kind::Shrine)); }
        if known.has(Tech::Writing) && pop > 52.0 && n(Kind::School) < (pop / 230.0).ceil() { list.push((1.6, Kind::School)); }
        if pop > 48.0 && (warlike || threatened || pop > 110.0) && n(Kind::Barracks) < (pop / 240.0).ceil() { list.push((1.4, Kind::Barracks)); }
        if known.has(Tech::Sailing) && t.shore.len() > 5 && n(Kind::Dock) < 1.0 && pop > 30.0 { list.push((1.5, Kind::Dock)); }
        if known.has(Tech::Mills) && cu != Culture::Tazgar && t.fields.len() > 9 && n(Kind::Mill) < (t.fields.len() as f32 / 26.0).ceil() { list.push((1.4, Kind::Mill)); }
        if known.has(Tech::Factories) && pop > 130.0 && n(Kind::Factory) < (pop / 230.0).ceil() { list.push((1.9, Kind::Factory)); }
        if t.scar.is_some() && t.dread < 0.55 && t.dread > 0.12 && pop > 24.0 && n(Kind::Monument) < 1.0 { list.push((1.8, Kind::Monument)); }
        if pop > 190.0 && t.mood > 0.6 && t.wealth > 40.0 && n(Kind::Monument) < 1.0 { list.push((1.0, Kind::Monument)); }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, k) in list.into_iter().take(3) {
            let (w, s) = self.bill(id, k, self.towns[id].epoch, 1.0, 1.0);
            let t = &self.towns[id];
            if t.stock[Good::Wood as usize] < w || t.stock[Good::Stone as usize] < s { continue; }
            let (epoch, culture) = (t.epoch, t.culture);
            let Some((p, a)) = self.find_site(id, k) else { continue };
            let t = &mut self.towns[id];
            t.stock[Good::Wood as usize] -= w;
            t.stock[Good::Stone as usize] -= s;
            self.add_building(k, id, p, a, culture, epoch, 0.02);
            break;
        }
        self.great_work(id, years);
        let t = &self.towns[id];
        let fortify = known.has(Tech::Masonry) && !t.walled && t.ring.is_empty() && pop > if cu == Culture::Skarn { 60.0 } else { 95.0 } && matches!(cu, Culture::Skarn | Culture::Halmar) && (threatened || warlike || cu == Culture::Skarn) && t.stock[Good::Stone as usize] + t.spare_timber() > 60.0;
        if fortify && self.rng.chance(0.3) { self.plan_walls(id); }
        let t = &self.towns[id];
        let walled = t.walled;
        if walled && self.rng.chance(0.08) { self.strike_walls(id); self.mend_walls(id); }
        // What wars leave of a wall is cleared away, also where nobody means to have one any more.
        else if self.rng.chance(0.15) && self.towns[id].buildings.iter().any(|&b| self.buildings.get(b).is_some_and(|b| b.kind.barrier())) { self.tidy_walls(id); }
        if self.towns[id].walled && self.rng.chance(0.015) { self.renew_walls(id); }
        for _ in 0..4 {
            let t = &mut self.towns[id];
            let Some(&(p, a, k)) = t.ring.last() else { break };
            let (w, s, _) = k.cost(t.epoch);
            // Beams for the parapet; where the woods are gone, it is built of stone as well.
            let lack = (w - t.stock[Good::Wood as usize]).max(0.0);
            let (w, s) = (w - lack, s + lack * 2.5);
            // Where stone is short, earth and beams fill the core.
            let core = (s + 6.0 - t.stock[Good::Stone as usize]).clamp(0.0, s).min(t.spare_timber());
            let (w, s) = (w + core * 0.8, s - core);
            if t.stock[Good::Stone as usize] < s || t.stock[Good::Stone as usize] < s + 6.0 && core == 0.0 || t.stock[Good::Wood as usize] < w { break; }
            t.ring.pop();
            t.stock[Good::Stone as usize] -= s; t.stock[Good::Wood as usize] -= w;
            let (epoch, culture) = (t.epoch, t.culture);
            // On a slanting line two pieces of a wall may share a cell.
            let c = self.map.cell(p);
            let free = self.map.occ[c] == 0 || self.buildings.id_at(self.map.occ[c] as usize).is_some_and(|b| self.buildings[b].town == id && matches!(self.buildings[b].kind, Kind::Wall | Kind::Tower | Kind::Gate));
            if free && self.clear_of_rails(p) && self.map.depth(c) < 0.05 { self.add_building(k, id, p, a, culture, epoch, 0.02); }
        }
    }

    /// Once in an age a people with full barns and no enemy at the gate begins something that will outlive it.
    fn great_work(&mut self, id: Id, years: f32) {
        let t = &self.towns[id];
        let (culture, state, pos, pop) = (t.culture, t.state, t.pos, t.people.len());
        if t.epoch < 2 || pop < 95 || t.mood < 0.60 || years < 0.3 || t.unrest > 0.35 || t.moving { return; }
        // The first beams and blocks; where the woods are gone everything is made of stone.
        let (wood, stone) = (t.stock[Good::Wood as usize], t.stock[Good::Stone as usize]);
        let (beams, blocks) = if wood >= 12.0 { (10.0, 25.0) } else { (0.0, 60.0) };
        if stone < blocks + 5.0 { return; }
        let Some(s) = self.states.get(state) else { return };
        if s.capital != id || s.culture != culture || s.weariness > 0.35 || self.wars.iter().any(|w| w.a == state || w.b == state) || !self.rng.chance(0.03) { return; }
        // The next one is for the grandchildren to raise, and in another town.
        let recent = |b: &Building| b.done < 1.0 || b.town == id || b.since + YEAR * 80 > self.tick;
        if self.buildings.iter().any(|(_, b)| b.kind == Kind::Wonder && b.culture == culture && b.ruin == 0 && recent(b)) { return; }
        // On high ground if there is any, close enough to be seen from every door.
        let (home, r, slot) = (self.map.ground(pos), t.radius, id.slot() as u16);
        let mut best: Option<(f32, Vec2, f32)> = None;
        for k in 0..260 {
            let (a, d) = (k as f32 * 2.399_963, 5.0 + (k as f32 / 260.0).sqrt() * r * 1.05);
            let p = pos + vec2(m::cos(a), m::sin(a)) * d;
            if !self.map.inside(p) || !self.fits(id, Kind::Wonder, p) { continue; }
            let Some(front) = self.facing(id, Kind::Wonder, p, a + std::f32::consts::PI) else { continue };
            let c = self.map.cell(p);
            let v = (self.map.height[c] - home).clamp(-2.0, 5.0) * 0.5 - d * 0.16 - if self.map.owner[c] != slot { 3.0 } else { 0.0 };
            if best.is_none_or(|b| v > b.0) { best = Some((v, p, front)); }
        }
        let Some((_, p, front)) = best else { return };
        let t = &mut self.towns[id];
        t.stock[Good::Wood as usize] -= beams; t.stock[Good::Stone as usize] -= blocks;
        let (epoch, name) = (t.epoch, t.name.clone());
        self.add_building(Kind::Wonder, id, p, front, culture, epoch, 0.01);
        self.note(p, 3, state, Fact::WonderBegun { town: name, culture });
    }
    pub(crate) fn wonder_lost(&mut self, pos: Vec2, town: Id, culture: Culture, peril: Option<Peril>) {
        let (state, name) = self.towns.get(town).map_or((Id::NONE, self.near_name(pos)), |t| (t.state, t.name.clone()));
        self.note(pos, 4, state, Fact::WonderLost { town: name, culture, peril });
        self.fear(town, peril.unwrap_or(Peril::War), 0.25);
    }

    /// Which way a landing stage at `p` has to run to end in still water that is deep enough for boats, with its house and those
    /// who come to it on dry land. Nothing if there is no such way.
    fn berth(&self, p: Vec2) -> Option<f32> {
        let depth = |q: Vec2| if self.map.inside(q) { self.map.depth(self.map.cell(q)) } else { 0.0 };
        let still = |q: Vec2| self.map.inside(q) && { let c = self.map.cell(q); self.map.flow[c] == [0, 0] && self.map.water[c] >= 0.0 };
        let mut best = (0.0, None);
        for i in 0..16 {
            let a = i as f32 * std::f32::consts::FRAC_PI_8;
            let (d, side) = (vec2(m::cos(a), m::sin(a)), vec2(-m::sin(a), m::cos(a)));
            // The house stands behind the stage and to one side of it.
            let dry = [p - d * 0.62 - side * 0.66, p - d * 1.0, p - d * 1.8].iter().all(|&q| depth(q) < 0.05);
            if !dry || depth(p + d * 1.7) < 0.3 || depth(p + d * 2.6) < 0.35 || !still(p + d * 1.7) { continue; }
            // Water on both sides as well, or it would run along the beach.
            let open: f32 = [(1.1, 0.0), (1.7, 0.0), (2.6, 0.0), (3.4, 0.0), (1.4, 1.0), (1.4, -1.0), (2.4, 1.2), (2.4, -1.2)].iter().map(|&(x, y)| depth(p + d * x + side * y).clamp(0.0, 1.2)).sum();
            if open > best.0 { best = (open, Some(a)); }
        }
        best.1
    }

    /// Is the ground free and level enough for a building?
    pub(crate) fn fits(&self, town: Id, kind: Kind, p: Vec2) -> bool {
        let h = kind.half();
        let edge = h + 2.0;
        if p.x < edge || p.y < edge || p.x > self.map.w as f32 - edge || p.y > self.map.h as f32 - edge { return false; }
        // Nobody builds on a mountain that is spitting fire. Once it sleeps, its slopes are as good as any.
        if self.hazards.iter().any(|h| matches!(h, Hazard::Volcano { pos, age, r, erupt, .. } if (*age <= 75 || *erupt > 0) && pos.distance(p) < r * 1.15)) { return false; }
        // Nor below an airship at its mooring.
        if self.fleet.ships.iter().any(|(_, a)| a.berth.distance(p) < h + 3.3) { return false; }
        let slot = town.slot() as u16;
        let (mut lo, mut hi, mut wet, mut rock) = (f32::MAX, f32::MIN, 0, false);
        for (c, d) in self.map.disc(p, h + 0.95) {
            // No house leans against a wall, whoever built it.
            if d > h + 0.45 { if matches!(self.map.occ[c], o if o != 0 && self.buildings.at(o as usize).is_some_and(|b| b.kind.barrier())) { return false; } continue; }
            // The station of a town may lie on the land of the next one.
            if self.map.occ[c] != 0 || (self.map.owner[c] != slot && self.map.owner[c] != 0 && kind != Kind::Station) || self.map.lava[c] > 0.0 || self.map.fire[c] != 0 || self.map.scorch[c] > 205 || self.map.rad[c] >= crate::people::POISONED { return false; }
            if self.map.road[c] != 0 && d < h { return false; }
            // Nobody lives on the tracks. A station has its platform there.
            if self.map.rail[c] != 0 && kind != Kind::Station { return false; }
            if self.map.depth(c) > 0.04 { wet += 1; if kind != Kind::Dock { return false; } }
            lo = lo.min(self.map.height[c]); hi = hi.max(self.map.height[c]);
            rock |= matches!(self.map.biome(c), Biome::Rock | Biome::Snow) || self.map.slope(c) > 0.7;
        }
        // Bare rock is more rugged than its cells tell: a house needs a ledge.
        if !(if kind == Kind::Dock { wet > 0 && self.moors(p) } else { hi - lo < if rock { 1.05 } else { 1.5 } }) { return false; }
        // Nor does anybody build where the wall runs, even if that piece of it is missing just now.
        !self.in_wall_line(town, p, h)
    }
    /// Which way a building may face so that its door opens into the open, the wish first. Nothing if it would stand before
    /// the door of a neighbour.
    fn facing(&self, town: Id, kind: Kind, p: Vec2, wish: f32) -> Option<f32> {
        use std::f32::consts::{FRAC_PI_2, PI};
        let h = kind.half();
        let near = self.towns[town].buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|x| x.pos.distance_squared(p) < (h + x.kind.half() + 1.7).powi(2) && !matches!(x.kind, Kind::Wall | Kind::Tower | Kind::Gate)));
        for b in near { if self.door(b).is_some_and(|d| d.distance_squared(p) < (h + 0.5).powi(2)) { return None; } }
        let open = |a: &f32| { let q = p + vec2(m::cos(*a), m::sin(*a)) * (h + 0.75); self.map.inside(q) && { let c = self.map.cell(q); self.map.occ[c] == 0 && self.map.rail[c] == 0 && self.map.depth(c) < 0.1 } } && self.footed(kind, p, *a);
        [0.0, FRAC_PI_2, -FRAC_PI_2, PI].into_iter().map(|t| wish + t).find(open)
    }
    /// Whether all four corners of a building stand on dry ground.
    fn footed(&self, kind: Kind, p: Vec2, a: f32) -> bool {
        let Some((ahead, half)) = kind.walls() else { return true };
        let front = vec2(m::cos(a), m::sin(a));
        [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().all(|(x, z)| {
            let q = p + front * (ahead + x * (half.x + 0.2)) + front.perp() * (z * (half.y + 0.2));
            self.map.inside(q) && self.map.depth(self.map.cell(q)) <= 0.04
        })
    }
    /// Finds a place for a building following the habits of the people.
    pub fn find_site(&mut self, id: Id, kind: Kind) -> Option<(Vec2, f32)> {
        let t = &self.towns[id];
        let (c, r, base, culture) = (t.pos, t.radius, t.angle, t.culture);
        let face = |p: Vec2| { let d = c - p; m::atan2(d.y, d.x) };
        if matches!(kind, Kind::Dock) {
            let mut all: Vec<(f32, u32)> = t.shore.iter().map(|&s| (self.map.center(s as usize).distance(c), s)).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut tried = 0;
            for (far, s) in all {
                let p = self.map.center(s as usize);
                let Some(a) = self.berth(p).filter(|_| self.fits(id, kind, p)) else { continue };
                // A reef behind a strait looks near on a map, but nobody carries timber there.
                if self.route(c, s as usize, false, false).is_some_and(|w| (w.len() as f32) < far * 1.7 + 8.0) { return Some((p, a)); }
                tried += 1;
                if tried == 5 { break; }
            }
            return None;
        }
        // The far bank of a river looks near on a map. Nobody carries beams there as long as there is no bridge.
        let hand = Strides::from(&self.map, self.map.cell(c), (r * 1.2) as usize + 8);
        if kind == Kind::Hall {
            // In the very middle, or as near to it as there is level and dry ground.
            let near = ((r / 0.85).powi(2) as usize).clamp(160, 900);
            let spots = || (0..near).map(|k| { let (a, d) = (k as f32 * 2.399_963, (k as f32).sqrt() * 0.85); c + vec2(m::cos(a), m::sin(a)) * d }).filter(|&p| self.fits(id, kind, p));
            let turned = |p: Vec2| self.facing(id, kind, p, base).map(|a| (p, a));
            return spots().filter(|&p| hand.at_hand(&self.map, self.map.cell(p))).find_map(turned).or_else(|| spots().find_map(turned));
        }
        if kind == Kind::Mine {
            let q: Vec<Vec2> = t.quarry.iter().filter(|&&c| self.map.ore[c as usize] != 0).map(|&c| self.map.center(c as usize)).collect();
            for p in q { for k in 0..8 { let a = k as f32 * 0.785; let s = p + vec2(m::cos(a), m::sin(a)) * 1.6; if hand.at_hand(&self.map, self.map.cell(s)) && self.fits(id, kind, s) && let Some(a) = self.facing(id, kind, s, face(s)) { return Some((s, a)); } } }
            return None;
        }
        // Mills stand among the fields, factories and barracks on the outskirts.
        let from = match kind { Kind::Mill => r * 0.45, Kind::Factory | Kind::Barracks => 5.0 + r * 0.2, Kind::Monument | Kind::Market | Kind::Shrine | Kind::Granary => 2.6, _ => 3.0 };
        let mut best: Option<(f32, Vec2, f32)> = None;
        let mut offer = |w: &World, s: f32, p: Vec2, a: f32| { if best.is_none_or(|b| s > b.0) && w.map.inside(p) && hand.at_hand(&w.map, w.map.cell(p)) && w.fits(id, kind, p) && let Some(a) = w.facing(id, kind, p, a) { best = Some((s, p, a)); } };
        match culture.traits().layout {
            Layout::Streets => {
                let rot = |u: f32, v: f32| c + vec2(u * m::cos(base) - v * m::sin(base), u * m::sin(base) + v * m::cos(base));
                let n = (r / 2.3) as i32 + 1;
                for j in -n..=n { for i in -n..=n {
                    // Pairs of plots back to back with a lane between the blocks.
                    let u = i as f32 * 2.35 + (i.div_euclid(4)) as f32 * 1.2;
                    let v = j as f32 * 2.3 + (j.div_euclid(2)) as f32 * 1.7;
                    let p = rot(u, v);
                    let d = p.distance(c);
                    if d < from + kind.half() || d > r { continue; }
                    offer(self, -d - hash01(i, j, id.0) * 1.5, p, base + if j.rem_euclid(2) == 0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 });
                } }
            }
            Layout::Rings => {
                for k in 0..((r - 3.0) / 2.9).max(1.0) as i32 {
                    let q = 4.4 + k as f32 * 2.9;
                    let n = (q * std::f32::consts::TAU / 2.75) as i32;
                    for i in 0..n {
                        let a = base + i as f32 / n as f32 * std::f32::consts::TAU + k as f32 * 0.4;
                        // The southern gap stays open as the way in.
                        if (a - std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU) < 0.42 { continue; }
                        let p = c + vec2(m::cos(a), m::sin(a)) * q;
                        if q < from { continue; }
                        offer(self, -q - hash01(i, k, id.0) * 1.2, p, face(p));
                    }
                }
            }
            Layout::Scattered => {
                for _ in 0..70 {
                    let p = c + self.in_disc(r * 0.85);
                    let d = p.distance(c);
                    if d < from + 1.0 { continue; }
                    let near = self.map.disc(p, 2.6);
                    if near.iter().any(|&(i, k)| k < 2.5 && self.map.occ[i] != 0) { continue; }
                    let trees = near.iter().filter(|x| self.map.tree[x.0] != 0).count() as f32;
                    let s = trees * 0.22 - d * 0.30;
                    let a = self.rng.f() * std::f32::consts::TAU;
                    offer(self, s, p, a);
                }
            }
            Layout::Terraces => {
                let h0 = self.map.ground(c);
                for k in 0..90 {
                    let a = k as f32 * 2.399_963 + base;
                    let d = 3.2 + (k as f32).sqrt() * r * 0.095;
                    let p = c + vec2(m::cos(a), m::sin(a)) * d;
                    if d < from || d > r { continue; }
                    let g = vec2(self.map.ground(p + vec2(1.0, 0.0)) - self.map.ground(p - vec2(1.0, 0.0)), self.map.ground(p + vec2(0.0, 1.0)) - self.map.ground(p - vec2(0.0, 1.0)));
                    // Houses look down the slope.
                    let ang = if g.length() > 0.12 { m::atan2(-g.y, -g.x) } else { face(p) };
                    offer(self, -(self.map.ground(p) - h0).abs() * 0.7 - d * 0.35 - g.length() * 1.2, p, ang);
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    fn lay_roads(&mut self, id: Id, known: Known) {
        let level = if known.has(Tech::Railways) { 3 } else if known.has(Tech::Masonry) { 2 } else { 1 };
        // A bridge is finished in one go, so that nobody finds it broken off above the water.
        let (mut left, mut wet) = (5, false);
        while left > 0 || wet {
            left -= 1;
            let t = &mut self.towns[id];
            let Some((c, l)) = t.roadwork.pop() else { break };
            if t.stock[Good::Stone as usize] < 1.0 && l > 1 && !wet { t.roadwork.push((c, l)); break; }
            if l > 1 { let s = &mut t.stock[Good::Stone as usize]; *s = (*s - 0.12).max(0.0); }
            let c = c as usize;
            wet = over_water(&self.map, c);
            let l = if !wet && self.map.pitch(c) > PAVED { 1 } else { l };
            if self.map.occ[c] == 0 && self.map.crop[c] == 0 && self.map.road[c] < l && self.map.pitch(c) < PITCH + 0.4 {
                self.map.road[c] = l; self.map.wear[c] = self.map.wear[c].max(150);
                if self.map.tree[c] != 0 { self.map.tree[c] = 0; }
                self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
            }
        }
        let t = &self.towns[id];
        let (pos, r) = (t.pos, t.radius);
        if level > 1 && t.stock[Good::Stone as usize] > 14.0 {
            // Slab by slab along the streets, from the middle outwards.
            for _ in 0..30 {
                let q = pos + self.in_disc(r * 0.8);
                if !self.map.inside(q) { continue; }
                let c = self.map.cell(q);
                if self.map.road[c] >= 1 && self.map.road[c] < level && self.map.wear[c] > 70 && self.map.pitch(c) < PAVED && (q.distance_squared(pos) < 25.0 || paved_by(&self.map, c, level)) { self.map.road[c] = level; self.towns[id].stock[Good::Stone as usize] -= 0.25; self.map.mark(c, DIRTY_GROUND); }
            }
        }
        // Towns of one state are joined by proper roads, with bridges over rivers.
        let t = &self.towns[id];
        if known.has(Tech::Wheel) && t.roadwork.is_empty() && t.culture != Culture::Yrven && t.people.len() > 40 && self.rng.chance(0.02) {
            let friends: Vec<Id> = t.near.iter().copied().filter(|&n| self.towns.get(n).is_some_and(|u| u.state == t.state)).take(3).collect();
            if let Some(&o) = friends.get(self.rng.below(friends.len().max(1))) && let Some(p) = self.road_plan(id, o) { self.towns[id].roadwork = p.into_iter().rev().map(|c| (c, level.min(2))).collect(); }
        }
    }
    /// A footbridge where most people of the town wade through a stream.
    fn lay_planks(&mut self, id: Id) {
        let (map, t) = (&mut self.map, &mut self.towns[id]);
        let Some(stuff) = [Good::Wood, Good::Stone].into_iter().find(|&g| t.stock[g as usize] > 30.0) else { return };
        if t.people.len() < 16 { return; }
        let near = map.disc(t.pos, t.radius + 5.0);
        let Some(c) = near.iter().map(|x| x.0).filter(|&c| map.wear[c] > 30 && map.road[c] == 0 && over_water(map, c)).max_by_key(|&c| (map.wear[c], std::cmp::Reverse(c))) else { return };
        let (x, y) = map.xy(c);
        let mut best: Option<(f32, Vec<usize>)> = None;
        for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
            let (mut way, mut banks) = (vec![c], vec![]);
            for side in [1, -1] {
                for k in 1..=5 {
                    let Some(n) = map.idx(x + dx * k * side, y + dy * k * side) else { break };
                    if over_water(map, n) { if map.depth(n) > crate::bridge::PILES { break; } way.push(n); continue; }
                    // The planks may end at the edge of a field, but they do not cover it.
                    if map.occ[n] == 0 && (map.height[n] - map.water[c]).abs() < 1.2 && crate::bridge::solid(map, n, &way) { banks.push(n); if map.crop[n] == 0 { way.push(n); } }
                    break;
                }
            }
            let long = way.len() as f32 * if dx != 0 && dy != 0 { 1.414 } else { 1.0 };
            // Whoever fishes in the surf wants no planks: there is dry sand from one end to the other.
            if banks.len() == 2 && long < 8.0 && best.as_ref().is_none_or(|b| long < b.0) && !crate::bridge::ashore(map, banks[0], banks[1], (map.center(banks[0]).distance(map.center(banks[1])) * 1.6 + 4.0) as usize) { best = Some((long, way)); }
        }
        let room = |way: &[usize]| crate::bridge::room(map, c, way.iter().filter(|&&n| over_water(map, n)).count());
        let way = match best { Some((long, way)) if room(&way) => { t.stock[stuff as usize] -= long * 1.2; way } _ => { map.wear[c] = 0; return } };
        for n in way {
            map.road[n] = map.road[n].max(1);
            map.wear[n] = map.wear[n].max(150);
            map.tree[n] = 0;
            map.mark(n, DIRTY_GROUND | DIRTY_TREES);
        }
    }
    /// Cells for a road to another town. Rivers up to five cells wide are bridged where they are not too deep for piles.
    fn road_plan(&mut self, a: Id, b: Id) -> Option<Vec<u32>> {
        let (pa, pb) = (self.towns[a].pos, self.towns[b].pos);
        if pa.distance(pb) > 75.0 { return None; }
        let path = self.pather.find(&self.map, self.map.cell(pa), self.map.cell(pb), Way::Build, 60_000)?;
        let mut run = 0;
        for &c in &path {
            if over_water(&self.map, c as usize) { run += 1; if run > crate::bridge::SPAN { return None; } } else { run = 0; }
        }
        Some(path)
    }

    /// Pegs in the ground where nobody has laid a hand on the work for years: the place was badly chosen, and half of the
    /// timber can still be used.
    fn give_up_sites(&mut self, id: Id) {
        let old = |b: &Building| b.done < 0.06 && self.tick > b.since + YEAR * 4 && !matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate | Kind::Wonder);
        let Some(b) = self.towns[id].buildings.iter().copied().find(|&b| self.buildings.get(b).is_some_and(old)) else { return };
        let (w, s, _) = self.buildings[b].kind.cost(self.buildings[b].epoch);
        let t = &mut self.towns[id];
        t.stock[Good::Wood as usize] += w * 0.5; t.stock[Good::Stone as usize] += s * 0.5;
        self.remove_building(b);
    }

    /// A town that has shrunk leaves its empty houses to the weather, the oldest first.
    fn let_go(&mut self, id: Id, rooms: i32, pop: i32) {
        if rooms < 8 + pop / 4 || !self.rng.chance(0.30) { return; }
        let t = &self.towns[id];
        let tents = t.culture == Culture::Tazgar && t.epoch < 2;
        let empty = t.buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::House && b.ready() && b.tenants == 0)).min_by_key(|&b| (self.buildings[b].epoch, b));
        let Some(b) = empty else { return };
        if tents { self.remove_building(b); return; }
        self.towns[id].buildings.retain(|&x| x != b);
        self.forsake(b);
    }

    /// Rebuilds old houses in the style of the current age, one at a time. What was built to be remembered stays as it is.
    fn modernise(&mut self, id: Id) {
        let t = &self.towns[id];
        let target = self.states.get(t.state).map_or(0, |s| s.epoch);
        if t.epoch != target && self.rng.chance(0.03) { let t = &mut self.towns[id]; if t.epoch < target { t.epoch += 1; } else { t.epoch -= 1; } }
        let t = &self.towns[id];
        if t.hunger > 0.2 || !self.rng.chance(0.35) { return; }
        // New houses come first, and nobody lives in a house without a roof: only large towns rebuild several at once.
        let open = t.buildings.iter().filter(|&&b| self.buildings.get(b).is_some_and(|b| b.done < 1.0 && !matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate | Kind::Wonder))).count();
        if open > t.people.len() / 100 { return; }
        let e = t.epoch;
        let old = t.buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| b.ready() && b.epoch < e && !matches!(b.kind, Kind::Monument | Kind::Wonder | Kind::Station))).min_by_key(|&b| (self.buildings[b].epoch, self.buildings[b].kind != Kind::Hall, b));
        let Some(b) = old else { return };
        let (w, s) = self.bill(id, self.buildings[b].kind, e, 0.6, 0.4);
        let t = &mut self.towns[id];
        if t.stock[Good::Wood as usize] < w || t.stock[Good::Stone as usize] < s { return; }
        t.stock[Good::Wood as usize] -= w;
        t.stock[Good::Stone as usize] -= s;
        let b = &mut self.buildings[b];
        // The work begins today, not when the house was first built, or it would come before everything else.
        (b.epoch, b.done, b.hp, b.since) = (e, 0.45, 1.0, self.tick);
    }

    // ---- leaving and spreading ---------------------------------------------------------------------------

    /// Camps of the steppe follow the grass. Returns true when the town has packed up.
    fn wander(&mut self, id: Id, years: f32) -> bool {
        let t = &self.towns[id];
        if t.culture != Culture::Tazgar || t.epoch > 1 || t.people.len() > 130 || self.tick - t.settled < YEAR * 5 || self.states.get(t.state).is_some_and(|s| s.towns.len() > 1 && s.capital == id && t.people.len() > 90) { return false; }
        let mut g = 0u32;
        let cells = self.map.disc(t.pos, t.radius + 3.0);
        for &(c, _) in &cells { g += self.map.grass[c] as u32; }
        let lush = g as f32 / cells.len().max(1) as f32;
        if lush > 62.0 && !(years < 0.10 && t.hunger > 0.25) { return false; }
        let (pos, state) = (t.pos, t.state);
        if self.towns[id].people.iter().any(|&p| self.people[p].party.some()) { return false; }
        let Some(to) = self.find_home(Culture::Tazgar, pos, 16.0, 78.0, false, Some(id)) else { return false };
        let folk = self.towns[id].people.clone();
        if self.start_party(Errand::Move, state, id, id, to, folk).is_none() { return false; }
        // Tents are taken down and carried along; the herds follow.
        for b in self.towns[id].buildings.clone() { self.remove_building(b); }
        for o in &mut self.map.owner { if *o == id.slot() as u16 { *o = 0; } }
        self.map.dirty.iter_mut().for_each(|d| *d |= DIRTY_GROUND);
        self.towns[id].moving = true;
        self.tally.moves += 1;
        true
    }

    /// Puts the tents up where the caravan stands.
    pub fn pitch_camp(&mut self, id: Id) {
        let now = self.tick;
        let angle = self.rng.range(0.0, std::f32::consts::TAU);
        let t = &mut self.towns[id];
        t.moving = false; t.settled = now; t.angle = angle; t.near_at = 0; t.ring.clear(); t.roadwork.clear(); t.walled = false;
        let (pos, culture, epoch, n, state, name) = (t.pos, t.culture, t.epoch, t.people.len(), t.state, t.name.clone());
        self.routes.retain(|k, _| k.0 != id.0 && k.1 != id.0);
        if !self.towns[id].buildings.iter().any(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::Hall)) { let (p, a) = self.find_site(id, Kind::Hall).unwrap_or((pos, angle)); self.add_building(Kind::Hall, id, p, a, culture, epoch, 0.6); }
        self.claim(id);
        for _ in 0..(n / 6).max(1) { if let Some((p, a)) = self.find_site(id, Kind::House) { self.add_building(Kind::House, id, p, a, culture, epoch, 0.7); } }
        self.note(pos, 1, state, Fact::TownMoved { town: name });
    }

    /// Looks for unclaimed land worth settling.
    pub fn find_home(&mut self, c: Culture, from: Vec2, near: f32, far: f32, sail: bool, except: Option<Id>) -> Option<usize> {
        let space = c.traits().spacing;
        let here = self.land[self.map.cell(from)];
        let mut best: Option<(f32, usize)> = None;
        for _ in 0..if sail { 150 } else { 90 } {
            let a = self.rng.f() * std::f32::consts::TAU;
            let p = from + vec2(m::cos(a), m::sin(a)) * self.rng.range(near, far);
            if !self.map.inside(p) || p.x < 9.0 || p.y < 9.0 || p.x > self.map.w as f32 - 9.0 || p.y > self.map.h as f32 - 9.0 { continue; }
            let i = self.map.cell(p);
            if self.map.owner[i] != 0 && Some(self.map.owner[i] as usize) != except.map(|e| e.slot()) || self.map.depth(i) > 0.05 { continue; }
            if !sail && self.land[i] != here { continue; }
            if self.towns.iter().any(|(k, t)| Some(k) != except && t.pos.distance_squared(p) < space * space) { continue; }
            let s = self.site_score(c, p) - p.distance(from) * if sail { 0.0012 } else { 0.0030 };
            if best.is_none_or(|b| s > b.0) { best = Some((s, i)); }
        }
        best.filter(|b| b.0 > 0.24).map(|b| b.1)
    }

    /// People who live together at ease. Later ages feed and house more of them in one place, so fewer new towns are needed.
    fn village(c: Culture, epoch: u8) -> f32 {
        let first = match c { Culture::Halmar => 74.0, Culture::Tazgar => 86.0, Culture::Yrven => 60.0, Culture::Skarn => 66.0 };
        first * (1.0 + epoch as f32 * 0.25)
    }
    /// The same for one town: a capital has room and work for many more, and a market or a harbour draws people as well.
    pub fn ease(&self, id: Id) -> f32 {
        let Some(t) = self.towns.get(id) else { return 1.0 };
        let has = |k: Kind| t.buildings.iter().any(|&b| self.buildings.get(b).is_some_and(|b| b.kind == k && b.ready()));
        let seat = self.states.get(t.state).is_some_and(|s| s.capital == id && s.towns.len() > 1);
        Self::village(t.culture, t.epoch) * (1.0 + if seat { 1.0 } else { 0.0 } + if has(Kind::Market) { 0.15 } else { 0.0 } + if has(Kind::Dock) { 0.15 } else { 0.0 })
    }
    /// How full the country around a place is. At 1 its towns still have fields, a wood and open land between them.
    pub fn press(&self, p: Vec2) -> f32 {
        const REACH: f32 = 55.0;
        const SPOTS: usize = 96;
        let weight = |d: f32| smooth(REACH, REACH * 0.4, d);
        let folk: f32 = self.towns.iter().map(|(_, t)| t.people.len() as f32 * weight(t.pos.distance(p))).sum();
        let mut land = 0.0;
        for i in 0..SPOTS {
            let (a, r) = (i as f32 * 2.399_963, REACH * ((i as f32 + 0.5) / SPOTS as f32).sqrt());
            let q = p + vec2(m::cos(a), m::sin(a)) * r;
            // The sea feeds people too, but not many.
            if self.map.inside(q) { land += weight(r) * if self.map.is_water(self.map.cell(q)) { 0.2 } else { 1.0 }; }
        }
        let cells = land * std::f32::consts::PI * REACH * REACH / SPOTS as f32;
        folk * Self::ROOM / cells.max(200.0)
    }
    /// Cells of land for every person in a country that is full.
    const ROOM: f32 = 11.0;
    /// Sends out settlers when the town is full and fed, or so crowded that the land around cannot feed it any more.
    fn expand(&mut self, id: Id, years: f32, known: Known) {
        let t = &self.towns[id];
        let pop = t.people.len();
        // A horde splits as soon as its herds get in each other's way. Those who build in timber and stone stay together longer.
        // The land around a lone town is empty and calls: its second and third are founded sooner.
        let lone = match self.states.get(t.state).map_or(9, |s| s.towns.len()) { 0 | 1 => 0.62, 2 => 0.80, _ => 1.0 };
        let limit = (Self::village(t.culture, known.epoch()) * if t.culture == Culture::Tazgar { 0.55 + (1.0 - lone) * 0.3 } else { 1.0 } * lone) as usize;
        let crowded = pop > limit * 3 / 2;
        if pop < limit || years < 0.38 && !crowded || t.unrest > 0.5 || self.tick - t.settled < YEAR * 7 || !self.rng.chance(0.055) { return; }
        let (state, culture, pos) = (t.state, t.culture, t.pos);
        if self.wars.iter().any(|w| w.a == state || w.b == state) && self.rng.chance(0.7) { return; }
        let sail = known.has(Tech::Sailing) && t.buildings.iter().any(|&b| self.buildings.get(b).is_some_and(|b| b.kind == Kind::Dock && b.ready())) && self.rng.chance(0.5);
        // Riders follow the grass across the whole land; others settle within sight of home.
        let far = if sail { 230.0 } else if culture == Culture::Tazgar { 170.0 } else { 74.0 + 8.0 * known.epoch() as f32 };
        let Some(to) = self.find_home(culture, pos, culture.traits().spacing, far, sail, None) else { return };
        // A country that is filling up keeps its last open land.
        if self.press(self.map.center(to)) > 0.62 { return; }
        // Young families go; children follow their parents.
        let now = self.tick;
        let mut go: Vec<Id> = vec![];
        for &p in &self.towns[id].people {
            let q = &self.people[p];
            if go.len() >= 15 { break; }
            if go.contains(&p) || q.party.some() || q.job == Job::Leader || q.sick > 0 { continue; }
            let a = q.age(now);
            if !(17.0..38.0).contains(&a) { continue; }
            let Some(s) = self.people.get(q.spouse) else { continue };
            if s.party.some() || s.town != id || s.job == Job::Leader { continue; }
            go.push(p); go.push(q.spouse);
            for &k in q.kids.iter().chain(&s.kids) { if !go.contains(&k) && self.people.get(k).is_some_and(|k| k.age(now) < 14.0 && k.town == id && k.party.none()) { go.push(k); } }
        }
        if go.len() < 8 { return; }
        if self.start_party(Errand::Settle, state, id, Id::NONE, to, go).is_some() {
            let t = &mut self.towns[id];
            t.settled = now;
            let food = (t.stock[0] * 0.22).min(150.0);
            t.stock[0] -= food;
        }
    }

    /// Hunger, poison and terror drive families away.
    fn hopeless(&mut self, id: Id, starving: bool) {
        let t = &self.towns[id];
        let c = self.map.cell(t.pos);
        let near = self.map.disc(t.pos, 7.0);
        let rad = near.iter().map(|x| self.map.rad[x.0] as f32).sum::<f32>() / near.len() as f32;
        let wet = near.iter().filter(|x| self.map.depth(x.0) > 0.4).count() as f32 / near.len() as f32;
        let ash = self.map.biome[c] == Biome::Ash as u8;
        let (peril, share) = if rad > 26.0 { (Peril::Radiation, 0.55) } else if wet > 0.45 { (Peril::Flood, 0.6) } else if ash { (self.scorcher(id), 0.8) } else if t.dread > 0.75 && self.rng.chance(0.10) { (t.scar.unwrap_or(Peril::War), 0.30) } else if starving && self.rng.chance(0.25) { (if self.parched(t.pos) > 0.4 { Peril::Drought } else { Peril::Famine }, 0.30) } else { return };
        if !self.rng.chance(0.4) { return; }
        self.exodus(id, peril, share);
    }
    /// What has turned the land of a town into ash: the worst it remembers of all that could have, or what lies around it.
    fn scorcher(&self, id: Id) -> Peril {
        let hot = |g: &&(Peril, f32)| matches!(g.0, Peril::Volcano | Peril::Meteor | Peril::Bomb | Peril::Atom | Peril::Beam);
        self.lore.grief.get(&id).into_iter().flatten().filter(hot).max_by(|a, b| a.1.total_cmp(&b.1)).map_or_else(|| self.melted_by(self.towns[id].pos), |g| g.0)
    }
    /// Part of the population packs up and looks for refuge elsewhere.
    pub fn exodus(&mut self, id: Id, peril: Peril, share: f32) {
        let t = &self.towns[id];
        let (pos, state, culture, name) = (t.pos, t.state, t.culture, t.name.clone());
        let mut go = vec![];
        for &p in &t.people { let q = &self.people[p]; if q.party.none() && go.len() < 40 && self.rng.chance(share) { go.push(p); } }
        if go.len() < 3 { return; }
        let count = go.len() as u32;
        // Kin first, then anyone who is not an enemy.
        let here = self.land[self.map.cell(pos)];
        let best = self.towns.iter().filter(|(i, u)| *i != id && u.scar.is_none_or(|_| u.dread < 0.4) && !u.famine && self.land[self.map.cell(u.pos)] == here && !self.at_war(state, u.state))
            .map(|(i, u)| (i, u.pos.distance(pos) + if u.state == state { 0.0 } else if u.culture == culture { 25.0 } else { 60.0 })).filter(|x| x.1 < 170.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        let ok = if let Some(o) = best { let to = self.map.cell(self.towns[o].pos); self.start_party(Errand::Refuge, state, id, o, to, go).is_some() }
        else if let Some(to) = self.find_home(culture, pos, 22.0, 120.0, false, None) { self.start_party(Errand::Settle, state, id, Id::NONE, to, go).is_some() } else { false };
        // One wave after another leaves for the same reason; the first one tells the story.
        let told = self.chronicle.since(self.tick.saturating_sub(YEAR * 4), |f| matches!(f, Fact::Exodus { town, peril: p, .. } if *town == name && *p == peril));
        if ok && !told { self.note(pos, if count > 20 { 3 } else { 2 }, state, Fact::Exodus { town: name, count, peril }); }
    }

    // ---- trade -------------------------------------------------------------------------------------------

    pub fn price(&self, t: &Town, g: usize) -> f32 {
        let want = t.people.len() as f32 * KEEP[g] + 4.0;
        VALUE[g] * (want / (t.stock[g] + 1.0)).clamp(0.25, 5.0)
    }
    /// Loads a cart with whatever sells best in a neighbouring town.
    /// With a letter of credit from a bank a merchant sets out with more than the purse would buy.
    fn on_credit(&self, state: Id) -> f32 { if self.knows(state, Tech::Banking) { 1.6 } else { 1.0 } }
    pub(crate) fn start_trade(&mut self, id: Id, town: Id) -> bool {
        let t = &self.towns[town];
        if self.tick >= t.near_at {
            let (pos, now) = (t.pos, self.tick);
            // Wherever the telegraph reaches, merchants know what things cost there.
            let (far, most) = if self.knows(t.state, Tech::Telegraph) { (200.0, 14) } else { (130.0, 9) };
            let mut v: Vec<(f32, Id)> = self.towns.iter().filter(|(i, _)| *i != town).map(|(i, u)| (u.pos.distance(pos), i)).filter(|x| x.0 < far).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let t = &mut self.towns[town];
            t.near = v.into_iter().take(most).map(|x| x.1).collect();
            t.near_at = now + YEAR * 3;
        }
        let t = &self.towns[town];
        let most = self.on_credit(t.state);
        let mut best = (1.5, Id::NONE, 0usize, 0.0f32);
        for &o in &t.near {
            let Some(u) = self.towns.get(o) else { continue };
            if self.at_war(t.state, u.state) || u.dread > 0.6 { continue; }
            let d = u.pos.distance(t.pos);
            for g in 0..GOODS {
                let spare = t.stock[g] - t.people.len() as f32 * KEEP[g] * 0.9;
                if spare < 4.0 { continue; }
                let n = spare.min(if g == 0 { 46.0 } else { 16.0 } * most);
                let gain = (self.price(u, g) - self.price(t, g)) * n / (d + 25.0);
                if gain > best.0 { best = (gain, o, g, n); }
            }
        }
        let (_, to, g, n) = best;
        if to.none() { return false; }
        let sail = self.knows(self.towns[town].state, Tech::Sailing);
        let Some(path) = self.town_route(town, to, false).or_else(|| if sail { self.town_route(town, to, true) } else { None }) else { return false };
        self.towns[town].stock[g] -= n;
        let now = self.tick;
        let p = &mut self.people[id];
        // The remembered way starts at the hall; join it from wherever the merchant stands.
        p.path = path; p.plan = Plan::Trade; p.stage = 0; p.goal = to; p.load = Some((Good::ALL[g], n)); p.until = now; p.inside = false;
        p.cell = p.path.first().copied().unwrap_or(0);
        true
    }
    pub(crate) fn trade_on(&mut self, id: Id, here: bool) {
        let (stage, goal, home, load) = { let p = &self.people[id]; (p.stage, p.goal, p.town, p.load) };
        let dest = if stage == 0 { goal } else { home };
        let Some(d) = self.towns.get(dest).map(|t| t.pos) else { let p = &mut self.people[id]; p.plan = Plan::None; p.until = 0; return };
        let near = here || self.people[id].pos.distance(d) < 3.5;
        if !near {
            // The road was cut: try once more from here, then go home empty-handed.
            let c = self.map.cell(d);
            let pos = self.people[id].pos;
            let r = self.route(pos, c, true, true);
            let now = self.tick;
            let p = &mut self.people[id];
            match r { Some(path) if stage < 4 => { p.path = path; p.cell = c as u32; p.stage = if stage == 0 { 0 } else { stage + 1 }; if stage == 0 && self.rng.chance(0.3) { p.stage = 2; } } _ => { p.plan = Plan::None; p.load = None; p.until = now + 30; } }
            return;
        }
        if stage == 0 {
            if let Some((g, n)) = load {
                let g = g as usize;
                let pay = { let u = &self.towns[dest]; self.price(u, g) * n * 0.5 };
                self.towns[dest].stock[g] += n;
                self.towns[dest].wealth -= pay * 0.5;
                if let Some(h) = self.towns.get_mut(home) { h.wealth += pay; }
                self.people[id].purse += pay * 0.12;
                self.tally.trades += 1;
                let pos = self.people[id].pos;
                self.fx.push(Fx::Coin(pos));
                let (a, b) = (self.towns.get(home).map_or(Id::NONE, |t| t.state), self.towns[dest].state);
                self.traded(a, b, pay);
            }
            // Take back what is scarce at home.
            let mut back = None;
            if let (Some(h), Some(u)) = (self.towns.get(home), self.towns.get(dest)) {
                let most = self.on_credit(h.state);
                let mut best = 0.4;
                for g in 0..GOODS { let spare = u.stock[g] - u.people.len() as f32 * KEEP[g]; if spare < 4.0 { continue; } let gain = self.price(h, g) - self.price(u, g); if gain > best { best = gain; back = Some((g, spare.min(if g == 0 { 46.0 } else { 16.0 } * most))); } }
            }
            if let Some((g, n)) = back { self.towns[dest].stock[g] -= n; }
            let sail = self.towns.get(home).is_some_and(|t| self.knows(t.state, Tech::Sailing));
            let path = self.town_route(dest, home, false).or_else(|| if sail { self.town_route(dest, home, true) } else { None });
            let now = self.tick;
            let p = &mut self.people[id];
            p.load = back.map(|(g, n)| (Good::ALL[g], n));
            p.stage = 1;
            p.until = now + 40;
            p.act = Act::Talk;
            match path { Some(path) => { p.cell = path.first().copied().unwrap_or(0); p.path = path; } None => p.path.clear() }
        } else {
            if let Some((g, n)) = load && let Some(t) = self.towns.get_mut(home) { t.stock[g as usize] += n; if g == Good::Food { t.food_in[0] += n; } }
            let now = self.tick;
            let p = &mut self.people[id];
            p.load = None; p.plan = Plan::None; p.until = now + 20;
        }
    }
    /// How much livestock a town wants to keep.
    pub fn herd_goal(&self, id: Id) -> f32 {
        let Some(t) = self.towns.get(id) else { return 0.0 };
        let n = t.people.len() as f32;
        if t.culture == Culture::Tazgar { 9.0 + n * 0.62 } else if self.knows(t.state, Tech::Herding) { if t.culture == Culture::Skarn { 5.0 + n * 0.36 } else { 2.0 + n * 0.10 } } else { 0.0 }
    }
    /// People who came to an end are, with luck, replaced by strangers from beyond the sea.
    pub(crate) fn newcomers(&mut self) {
        let empty = self.people.is_empty();
        for k in 0..4 {
            if !self.gone[k] || !self.rng.chance(if empty { 0.20 } else { 0.030 }) { continue; }
            let c = Culture::from_u8(k as u8);
            if let Some(i) = self.birthplace(c, 20.0) { let p = self.map.center(i); self.found_tribe(c, p, 18, true); self.gone[k] = false; return; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{map::MapCfg, world::WorldCfg};
    /// A people that came to an end comes back from over the sea, however full the land has become, and does not settle in
    /// anybody's fields.
    #[test]
    fn a_lost_people_finds_room_in_a_full_land() {
        // Lands so full that nobody finds forty free cells around them.
        for seed in [1u64, 3, 7, 8] {
            let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: true, ..Default::default() });
            // Towns a good walk apart, wherever one can stand.
            for y in 0..11 { for x in 0..10 {
                let p = vec2(x as f32 * 27.0 + if y % 2 == 0 { 4.0 } else { 17.0 }, y as f32 * 24.0 + 8.0);
                if p.max_element() < 250.0 && w.site_score(Culture::Halmar, p) > -0.9 { let t = w.found_tribe(Culture::Halmar, p, 12, false); w.claim(t); }
            } }
            let full = w.towns.iter().count();
            w.gone[Culture::Skarn as usize] = true;
            for _ in 0..400 { w.newcomers(); }
            let (id, pos) = w.towns.iter().find(|(_, t)| t.culture == Culture::Skarn).map(|(i, t)| (i, t.pos)).unwrap_or_else(|| panic!("seed {seed}: no room among {full} towns"));
            let near = w.towns.iter().filter(|(i, _)| *i != id).map(|(_, t)| t.pos.distance(pos)).fold(1e9, f32::min);
            println!("seed {seed}: {full} towns, the nearest {near:.0} cells away");
            assert!((20.0..40.0).contains(&near) && !w.gone[Culture::Skarn as usize], "seed {seed}: {near}");
        }
    }
}
