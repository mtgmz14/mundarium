//! Groups on the road: armies, raiders, settlers, refugees and wandering camps. Also how battles are fought.
use crate::chronicle::{Cause, Fact, Fate};
use crate::culture::*;

use crate::model::*;
use crate::path::{DAMP, FORD, SHALLOW, Way, enter};
use crate::state::WEAPON;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};

const ARMOUR: [f32; EPOCHS] = [1.0, 1.15, 1.40, 1.30, 1.25];

/// What a fighter carries. Decided by age, people and the person's own seed, so the picture always agrees with the fight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arm { Blade, Bow, Gun, Cannon }
/// `arms` is the age their weapons come from, see `State::arms`.
pub fn arm_of(culture: Culture, arms: u8, seed: u32) -> Arm {
    let k = (seed >> 7) % 100;
    if arms >= 3 && (seed >> 16) % 14 == 0 { return Arm::Cannon; }
    match arms { 0..=2 => if (k as f32) < 27.0 * culture.traits().ranged { Arm::Bow } else { Arm::Blade }, 3 => if k < 62 { Arm::Gun } else { Arm::Blade }, _ => if k < 96 { Arm::Gun } else { Arm::Blade } }
}
impl Arm {
    /// Range, ticks between blows, damage and chance to hit.
    fn stats(self, epoch: u8) -> (f32, u64, f32, f32) {
        match self { Arm::Blade => (0.95, 10, 14.0, 0.85), Arm::Bow => (7.5, 27, 17.0, 0.50), Arm::Gun => (8.5, if epoch >= 4 { 22 } else { 38 }, 27.0, 0.48), Arm::Cannon => (14.0, 95, 48.0, 1.0) }
    }
}

/// Closer than this nobody stands beside a comrade or before an enemy.
const ROOM: f32 = 0.34;

fn armed(e: Errand) -> bool { matches!(e, Errand::Conquer | Errand::Raid | Errand::Defend) }
/// How many of so many warriors march side by side.
pub(crate) fn rank(n: usize) -> usize { ((n as f32).sqrt() * 1.35).ceil().clamp(3.0, 10.0) as usize }
/// Place in the column or battle line: forward and sideways.
fn place(errand: Errand, i: usize, n: usize) -> Vec2 {
    if armed(errand) {
        let w = rank(n);
        vec2(-((i / w) as f32) * 0.68, ((i % w) as f32 - (w as f32 - 1.0) * 0.5) * 0.62)
    } else {
        vec2(-((i / 3) as f32) * 0.85 - hash01(i as i32, 1, 5) * 0.4, ((i % 3) as f32 - 1.0) * 0.8 + (hash01(i as i32, 2, 5) - 0.5) * 0.5)
    }
}

/// Place aboard the ships, which are where the head of the party is. Nobody sees who stands where on them.
fn berth(pos: Vec2, dir: Vec2, i: usize, n: usize) -> Vec2 { pos - dir * (0.2 + 1.4 * i as f32 / n.max(1) as f32) + vec2(-dir.y, dir.x) * if i.is_multiple_of(2) { 0.17 } else { -0.17 } }

impl World {
    /// Calls people together for a journey. `None` when there is no way to the goal.
    pub fn start_party(&mut self, errand: Errand, state: Id, from: Id, town: Id, cell: usize, men: Vec<Id>) -> Option<Id> {
        if men.is_empty() { return None; }
        let r = self.towns.get(from)?.radius;
        let base = self.square(from);
        let goal = self.map.center(cell);
        let mut pos = base;
        let mut path = vec![];
        if errand == Errand::Defend { let q = base + (goal - base).normalize_or(Vec2::X) * r * 0.55; let c = self.dry(q, base); pos = self.map.center(c); }
        else {
            let sail = self.knows(state, Tech::Sailing);
            path = self.route(base, cell, false, true).or_else(|| if sail { self.route(base, cell, true, true) } else { None })?;
        }
        let n = men.len() as u32;
        let dir = (goal - base).normalize_or(Vec2::X);
        // They line up behind the first of them. Where the end of the column would stand in the crater or the fire that they are about to
        // leave, they gather a little further on.
        if errand != Errand::Defend {
            let side = vec2(-dir.y, dir.x);
            let good = |at: Vec2| self.map.depth(self.map.cell(at)) < DAMP && (0..men.len()).all(|i| { let o = place(errand, i, men.len()); let q = at + dir * o.x + side * o.y; !self.map.inside(q) || self.bearable(q) });
            let on = |k: usize| self.map.center(path[path.len() - k] as usize);
            if !good(pos) && let Some(k) = (1..=path.len().saturating_sub(1).min(24)).find(|&k| good(on(k))) { pos = on(k); path.truncate(path.len() - k); }
        }
        let pid = self.parties.add(Party { errand, state, from, town, cell: cell as u32, men: men.clone(), start: n, pos, dir, path, since: self.tick, mustered: false, fighting: 0, loot: 0.0, afloat: false, stuck: 0, lost: 0, quiet: 0 });
        let at = self.map.cell(pos);
        let year = self.year();
        for m in men {
            // Who is out on the water brings the boat home first.
            if self.aboard(&self.people[m]) { self.people[m].party = pid; continue; }
            let p = &mut self.people[m];
            p.party = pid; p.load = None; p.inside = false; p.goal = Id::NONE;
            if matches!(errand, Errand::Conquer | Errand::Defend) && !p.story.iter().any(|s| s.0 == year && s.1 == Life::Fought) { p.story.push((year, Life::Fought)); }
            if p.pos.distance(pos) < 4.5 { p.plan = Plan::Party; p.path.clear(); } else { self.go(m, at, Plan::Join, 0); }
        }
        Some(pid)
    }
    pub fn disband(&mut self, id: Id) {
        let Some(p) = self.parties.remove(id) else { return };
        let now = self.tick;
        for m in p.men { if let Some(q) = self.people.get_mut(m) { q.party = Id::NONE; q.goal = Id::NONE; if matches!(q.plan, Plan::Party | Plan::Fight | Plan::Join) { q.plan = Plan::None; q.path.clear(); q.until = now + (q.seed % 11) as u64; } } }
    }
    /// Turns a group around towards the town it came from, or the nearest friendly one.
    pub fn go_home(&mut self, id: Id) {
        let Some(p) = self.parties.get(id) else { return };
        let (pos, from, state) = (p.pos, p.from, p.state);
        let home = if self.towns.get(from).is_some_and(|t| t.state == state && !t.moving) { Some(from) } else { self.towns.iter().filter(|(_, t)| t.state == state && !t.moving).min_by(|a, b| a.1.pos.distance_squared(pos).total_cmp(&b.1.pos.distance_squared(pos))).map(|x| x.0) };
        let Some(home) = home else { self.disband(id); return };
        let cell = self.map.cell(self.towns[home].pos);
        let sail = self.knows(state, Tech::Sailing) || self.parties[id].afloat;
        match self.route(pos, cell, sail, true) {
            Some(path) => { let p = &mut self.parties[id]; p.errand = Errand::Home; p.town = home; p.cell = cell as u32; p.path = path; p.fighting = 0; p.quiet = 0; }
            None => self.disband(id),
        }
        for m in self.parties.get(id).map(|p| p.men.clone()).unwrap_or_default() { if let Some(q) = self.people.get_mut(m) && q.plan == Plan::Fight { q.plan = Plan::Party; } }
    }

    pub(crate) fn party_step(&mut self) {
        for s in 1..self.parties.slots() { if let Some(id) = self.parties.id_at(s) { self.party_tick(id); } }
        if self.tick % 10 == 4 { self.alarm(); }
    }

    fn hostile(&self, a: &Party, b: &Party) -> bool {
        a.state != b.state && armed(a.errand) && armed(b.errand) && (self.at_war(a.state, b.state) || (a.town == b.town && (a.errand == Errand::Raid && b.errand == Errand::Defend || b.errand == Errand::Raid && a.errand == Errand::Defend)))
    }

    fn party_tick(&mut self, id: Id) {
        let now = self.tick;
        let me = self.parties[id].clone();
        if me.men.is_empty() { if armed(me.errand) { self.beaten(id); } self.parties.remove(id); return; }
        if !self.states.has(me.state) && me.errand != Errand::Settle { self.disband(id); return; }

        if !me.mustered {
            // Where they were to meet nobody can stay any longer. Warriors have other worries now, the others meet elsewhere.
            if me.errand != Errand::Defend && (now + id.slot() as u64).is_multiple_of(8) && !self.bearable(me.pos) {
                let at = if armed(me.errand) || !self.towns.has(me.from) { me.pos } else { self.square(me.from) };
                let way = if self.bearable(at) { self.route(at, me.cell as usize, false, true).or_else(|| if self.knows(me.state, Tech::Sailing) { self.route(at, me.cell as usize, true, true) } else { None }) } else { None };
                let Some(path) = way else { self.disband(id); return };
                let p = &mut self.parties[id];
                (p.pos, p.path, p.since) = (at, path, now);
                let c = self.map.cell(at);
                for &m in &me.men { self.go(m, c, Plan::Join, 0); }
                return;
            }
            let mut ready = 0;
            for &m in &me.men { if let Some(q) = self.people.get_mut(m) { if q.plan != Plan::Party && q.pos.distance(me.pos) < 4.5 { q.plan = Plan::Party; q.path.clear(); q.inside = false; } ready += (q.plan == Plan::Party) as usize; } }
            let late = now - me.since > if me.errand == Errand::Defend { 90 } else { 400 };
            if ready * 10 >= me.men.len() * 9 || late {
                // Whoever has not come by now stays at home.
                let gone: Vec<Id> = me.men.iter().copied().filter(|&m| self.people.get(m).is_some_and(|q| q.plan != Plan::Party && q.pos.distance(me.pos) > 14.0)).collect();
                for &m in &gone { let q = &mut self.people[m]; q.party = Id::NONE; }
                let p = &mut self.parties[id];
                p.men.retain(|m| !gone.contains(m));
                p.mustered = true;
                p.start = p.men.len() as u32;
                if p.men.is_empty() { self.parties.remove(id); return; }
            }
        }

        // Enemies in reach stop the march.
        let mut foes: Vec<Id> = vec![];
        if armed(me.errand) { for (o, q) in self.parties.iter() { if o != id && q.pos.distance(me.pos) < 12.0 && self.hostile(&me, q) { foes.push(o); } } }
        if !foes.is_empty() {
            self.parties[id].fighting = 25;
            self.parties[id].quiet = 0;
            self.battle(id, &me, &foes);
            if self.parties.has(id) { self.morale(id, &foes); }
            return;
        }
        if me.fighting > 0 { let p = &mut self.parties[id]; p.fighting -= 1; if p.fighting == 0 { p.lost = 0; for m in me.men.clone() { if let Some(q) = self.people.get_mut(m) && q.plan == Plan::Fight { q.plan = Plan::Party; } } } }
        self.march(id, &me);
        self.keep_ranks(id);
        if me.mustered && self.parties.has(id) { self.purpose(id); }
    }

    /// Moves the head of the column along its path.
    fn march(&mut self, id: Id, me: &Party) {
        if !me.mustered || me.fighting > 0 { return; }
        let Some(&next) = me.path.last() else { return };
        let next = next as usize;
        let sail = self.knows(me.state, Tech::Sailing) || me.afloat;
        if enter(&self.map, next, if sail { Way::Sail } else { Way::Foot }).is_infinite() || self.map.fire[next] != 0 || self.map.lava[next] > 0.05 {
            // The way has changed under our feet: look for another.
            let c = me.cell as usize;
            let path = if me.stuck < 6 { self.route(me.pos, c, sail, true) } else { None };
            let p = &mut self.parties[id];
            p.stuck += 1;
            match path { Some(v) => p.path = v, None => { if me.stuck > 5 { if me.errand == Errand::Home || !armed(me.errand) { self.stranded(id); } else { self.go_home(id); } } } }
            return;
        }
        let here = self.map.cell(me.pos);
        let deep = self.map.depth(here) > FORD && !self.map.on_road(me.pos);
        let culture = self.states.get(me.state).map_or(Culture::Halmar, |s| s.culture);
        let v = if deep { 0.20 } else { 0.112 * culture.traits().walk * match self.map.road[here] { 0 => if self.map.tree[here] != 0 { 0.85 } else { 0.95 }, 1 => 1.1, 2 => 1.25, _ => 1.5 } * if armed(me.errand) || me.errand == Errand::Home { 1.12 } else { 0.95 } };
        // The head waits for those who lag behind, so that a column does not come apart on its way.
        let (n, side) = (me.men.len(), vec2(-me.dir.y, me.dir.x));
        let post = |i: usize| if me.afloat { me.pos } else { let o = place(me.errand, i, n); me.pos + me.dir * o.x + side * o.y };
        let late = me.men.iter().enumerate().filter(|(i, m)| self.people.get(**m).is_some_and(|q| q.pos.distance_squared(post(*i)) > 25.0)).count();
        let v = v * (1.0 - 0.8 * late as f32 / n.max(1) as f32);
        let aim = self.map.center(next);
        let d = aim - me.pos;
        let l = d.length();
        let p = &mut self.parties[id];
        p.afloat = deep;
        if l < 0.7 { p.path.pop(); }
        if l > 0.01 { let dir = d / l; p.dir = p.dir.lerp(dir, 0.10).normalize_or(dir); p.pos += dir * v.min(l); }
        if self.map.depth(here) < 0.05 && self.map.occ[here] == 0 && self.map.crop[here] == 0 { self.map.wear[here] = self.map.wear[here].saturating_add(3); }
    }

    /// Everyone walks towards their place in the column.
    fn keep_ranks(&mut self, id: Id) {
        let Some(p) = self.parties.get(id) else { return };
        let (pos, dir, errand, afloat, moving) = (p.pos, p.dir, p.errand, p.afloat, !p.path.is_empty() && p.mustered);
        let men = p.men.clone();
        let n = men.len();
        let side = vec2(-dir.y, dir.x);
        let ford = self.wet(pos);
        for (i, m) in men.into_iter().enumerate() {
            let Some(q) = self.people.get(m) else { continue };
            if !matches!(q.plan, Plan::Party | Plan::Fight) { continue; }
            if afloat {
                // Aboard, or on the way there. All sail and land together, and ways over the land they have left mean nothing any more.
                self.people[m].path.clear();
                self.sail_with(m, berth(pos, dir, i, n));
                continue;
            }
            let o = place(errand, i, n);
            // Only in a ford they get wet.
            let to = self.foothold(pos, dir, i, pos + dir * o.x + side * o.y, if ford { FORD + 0.15 } else { SHALLOW }, ford);
            let far = q.pos.distance(to);
            let to = self.around(m, to);
            let v = if far > 5.0 { 0.24 } else { 0.165 };
            let heavy = matches!(errand, Errand::Settle | Errand::Refuge | Errand::Move);
            self.shift(m, to, v, if heavy { Act::Carry } else { Act::Walk });
            if far < 0.12 && !moving { let q = &mut self.people[m]; q.dir = dir; q.act = Act::Stand; }
            self.elbow(m);
        }
    }
    /// A place in the ranks. Bridges, gates and fords squeeze them together: then all go two abreast, one pair behind the other.
    /// Nobody stands in water deeper than `most`, nor behind a town wall, unless there is nothing else.
    fn foothold(&self, base: Vec2, dir: Vec2, i: usize, to: Vec2, most: f32, narrow: bool) -> Vec2 {
        let free = |p: Vec2, most: f32| self.map.inside(p) && { let c = self.map.cell(p); !self.map.solid(c) && (self.map.depth(c) <= most || self.map.on_road(p)) } && !self.map.walled_off(base, p);
        if free(to, if narrow { SHALLOW } else { most }) { return to; }
        let pair = base + vec2(-dir.y, dir.x) * if i.is_multiple_of(2) { 0.17 } else { -0.17 };
        (0..3).map(|k| pair - dir * ((i / 2) as f32 * 0.42 / (1 + k) as f32)).find(|&p| free(p, most)).unwrap_or(base)
    }
    /// One step with the ships, or on the beach towards them.
    fn sail_with(&mut self, id: Id, to: Vec2) {
        self.shift(id, to, 0.26, Act::Sail);
        let q = &mut self.people[id];
        if self.map.depth(self.map.cell(q.pos)) <= SHALLOW { q.act = Act::Walk; }
    }
    /// Where to go first in order to get somewhere. Mostly that is the place itself; but nobody swims through a river after
    /// those who have taken the bridge, and whoever is cut off by water or by a town wall walks round it.
    fn around(&mut self, id: Id, to: Vec2) -> Vec2 {
        let from = self.people[id].pos;
        if self.dry_shod(from, to) && !self.map.walled_off(from, to) { self.people[id].path.clear(); return to; }
        // A way that was to lead to another place, before a march or a crossing, is of no use here.
        if self.people[id].path.first().is_some_and(|&end| self.map.center(end as usize).distance_squared(to) > 144.0) { self.people[id].path.clear(); }
        if self.people[id].path.is_empty() {
            // Whoever is in the water already leaves it by the shortest way; the others wait on the bank for a while.
            let stay = if self.wet(from) { to } else { from };
            let (c, wide) = (self.map.cell(to), (self.tick + id.slot() as u64).is_multiple_of(48));
            // One search for each place: if there is no way, there will be none in the next moment either.
            if std::mem::replace(&mut self.people[id].cell, c as u32) == c as u32 && !wide { return stay; }
            let way = self.route(from, c, false, wide);
            let Some(way) = way else { return if wide { to } else { stay } };
            self.people[id].path = way;
        }
        let way = &mut self.people[id].path;
        while let Some(&next) = way.last() { let p = self.map.center(next as usize); if p.distance_squared(from) > 0.09 { return p; } way.pop(); }
        to
    }
    /// One step in a straight line, sliding around houses and staying out of deep water.
    fn shift(&mut self, id: Id, to: Vec2, v: f32, act: Act) {
        let q = &self.people[id];
        let d = to - q.pos;
        let l = d.length();
        if l < 0.04 { return; }
        // Nobody takes a place between the rails while a train comes; whoever stands there is on the way out of it.
        if self.map.train_at(self.map.cell(to)).is_some_and(|b| b.off(to).abs() < crate::map::APART) { self.people[id].act = Act::Stand; return; }
        let q = &self.people[id];
        let dir = d / l;
        let from = q.pos;
        let here = self.map.cell(from);
        for turn in [0.0f32, 0.9, -0.9, 1.7, -1.7] {
            let (s, c) = (m::sin(turn), m::cos(turn));
            let k = vec2(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
            let p = from + k * v.min(l);
            if !self.map.inside(p) { continue; }
            let i = self.map.cell(p);
            if self.map.train_comes(from, p) { self.people[id].act = Act::Stand; return; }
            // On the way past a house nobody steps into a river.
            let most = if turn == 0.0 { FORD + 0.5 } else { SHALLOW };
            if i != here && act != Act::Sail && (self.map.solid(i) && !self.map.solid(here) || self.map.depth(i) > most && self.map.depth(here) <= most && !self.map.on_road(p)) { continue; }
            let q = &mut self.people[id];
            q.pos = p; q.dir = q.dir.lerp(k, 0.4).normalize_or(k); q.act = act;
            return;
        }
        // Boxed in: walk straight through rather than stand there forever.
        let q = &mut self.people[id];
        q.pos = from + dir * v.min(l) * 0.5; q.act = act;
    }

    /// Two in one place make room for one another, each of them half of the way.
    fn elbow(&mut self, id: Id) {
        let from = self.people[id].pos;
        let mut push = Vec2::ZERO;
        for (s, _) in self.crowd.near(from, ROOM + 0.2) {
            if s as usize == id.slot() { continue; }
            // Those outside a troop go about their work and give way by themselves.
            let Some(q) = self.people.at(s as usize).filter(|q| matches!(q.plan, Plan::Party | Plan::Fight)) else { continue };
            let d = from - q.pos;
            let l = d.length();
            if l >= ROOM { continue; }
            let away = if l > 0.01 { d / l } else { let a = hash01(id.slot() as i32, s as i32, 17) * std::f32::consts::TAU; vec2(m::cos(a), m::sin(a)) };
            push += away * (ROOM - l) * 0.5;
        }
        if push == Vec2::ZERO { return; }
        let to = from + push.clamp_length_max(0.18);
        if !self.map.inside(to) { return; }
        let (here, there) = (self.map.cell(from), self.map.cell(to));
        if there != here && (self.map.solid(there) && !self.map.solid(here) || self.wet(to) && !self.wet(from)) { return; }
        self.people[id].pos = to;
    }

    // ---- battle ------------------------------------------------------------------------------------------

    fn battle(&mut self, id: Id, me: &Party, foes: &[Id]) {
        let now = self.tick;
        let state = &self.states[me.state];
        let (epoch, arms, culture) = (state.epoch, state.arms(), state.culture);
        let t = culture.traits();
        let enemy = foes.iter().map(|&f| self.parties[f].pos).min_by(|a, b| a.distance_squared(me.pos).total_cmp(&b.distance_squared(me.pos))).unwrap();
        let dir = me.dir.lerp((enemy - me.pos).normalize_or(me.dir), 0.08).normalize_or(Vec2::X);
        let on = me.pos + dir * 0.07;
        // Whoever has come on foot is not led into a river. The fight goes on over the bridge, or from one bank to the other.
        let closer = me.errand != Errand::Defend && me.pos.distance(enemy) > 5.0 && (me.afloat || !self.wet(on) || self.wet(me.pos));
        { let p = &mut self.parties[id]; p.dir = dir; if closer { p.pos = on; p.afloat &= self.map.depth(self.map.cell(on)) > FORD; } }
        let (dir, base) = { let p = &self.parties[id]; (p.dir, p.pos) };
        let side = vec2(-dir.y, dir.x);
        let n = me.men.len();
        for (i, &m) in me.men.iter().enumerate() {
            let Some(q) = self.people.get(m) else { continue };
            if !matches!(q.plan, Plan::Party | Plan::Fight) { if q.pos.distance(enemy) < 11.0 && q.plan == Plan::Join { let q = &mut self.people[m]; q.plan = Plan::Fight; q.path.clear(); } else { continue; } }
            let (pos, mut foe, until, seed, traits, own) = { let q = &mut self.people[m]; if q.plan == Plan::Party { q.plan = Plan::Fight; q.path.clear(); } (q.pos, q.goal, q.until, q.seed, q.traits, q.culture) };
            let arm = arm_of(own, arms, seed);
            let (range, pause, base_dmg, aim) = arm.stats(arms);
            let valid = |w: &World, f: Id| w.people.get(f).is_some_and(|x| foes.contains(&x.party) && x.pos.distance_squared(pos) < 225.0);
            if !valid(self, foe) || (now + m.slot() as u64) % 40 == 0 {
                foe = Id::NONE;
                if (now + m.slot() as u64) % 4 == 0 {
                    let near = self.crowd.near(pos, 10.5).into_iter().filter(|&(s, _)| self.people.at(s as usize).is_some_and(|x| foes.contains(&x.party))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
                    if let Some((s, _)) = near { foe = self.people.id_at(s as usize).unwrap(); }
                }
                self.people[m].goal = foe;
            }
            let target = self.people.get(foe).map(|f| f.pos);
            // One can shoot from a ship, but nobody jumps into the deep to get at somebody on the beach.
            if me.afloat && self.map.depth(self.map.cell(pos)) > FORD && target.is_none_or(|t| t.distance(pos) > range * 0.95) { self.sail_with(m, berth(base, dir, i, n)); continue; }
            self.elbow(m);
            let Some(target) = target else {
                let o = place(me.errand, i, n);
                let to = self.foothold(base, dir, i, base + dir * (o.x + 1.0) + side * o.y, SHALLOW, false);
                let to = self.around(m, to);
                self.shift(m, to, 0.13, Act::Walk);
                continue;
            };
            let d = target.distance(pos);
            if d > range * 0.95 { let to = self.around(m, target); self.shift(m, to, if arm == Arm::Cannon { 0.05 } else { 0.155 }, Act::Run); continue; }
            let dir = (target - pos).normalize_or(dir);
            { let q = &mut self.people[m]; q.dir = dir; q.act = if arm == Arm::Blade { Act::Fight } else { Act::Shoot }; }
            if now < until { continue; }
            let wait = pause + self.rng.below(5) as u64;
            self.people[m].until = now + wait;
            match arm { Arm::Blade => self.fx.push(Fx::Hit(pos.lerp(target, 0.6))), Arm::Bow => self.fx.push(Fx::Arrow(pos, target)), Arm::Gun => self.fx.push(Fx::Shot(pos, target)), Arm::Cannon => self.fx.push(Fx::Cannon(pos, target)) }
            let skill = if arm == Arm::Blade { t.melee } else { t.ranged } * WEAPON[epoch as usize].sqrt() * if traits & tr::BRAVE != 0 { 1.18 } else if traits & tr::TIMID != 0 { 0.82 } else { 1.0 };
            if arm == Arm::Cannon {
                let c = self.map.cell(target);
                if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { self.damage(b, 0.30); }
                for (s, d) in self.crowd.near(target, 1.5) { if let Some(v) = self.people.id_at(s as usize) && foes.contains(&self.people[v].party) { let hit = base_dmg * (1.0 - d.sqrt() / 2.4); self.strike(m, v, hit); } }
                continue;
            }
            if self.rng.chance(aim) { let hit = base_dmg * skill * self.rng.range(0.6, 1.4); self.strike(m, foe, hit); }
        }
    }
    fn strike(&mut self, by: Id, victim: Id, dmg: f32) {
        let Some(v) = self.people.get(victim) else { return };
        let (party, pos, vs) = (v.party, v.pos, self.state_of(v));
        let e = self.states.get(vs).map_or(0, |s| s.epoch);
        let behind_walls = self.parties.get(party).is_some_and(|p| p.errand == Errand::Defend && self.towns.get(p.town).is_some_and(|t| t.walled && t.ring.is_empty()));
        // Nobody comes near a bastion without being shot at from two sides.
        let wall = if !behind_walls { 1.0 } else if self.knows(vs, Tech::Bastions) { 0.46 } else { 0.62 };
        // The forest hides its own people, and in the mountains every rock is a wall to those who live there.
        let c = self.map.cell(pos);
        let hidden = match v.culture { Culture::Yrven => self.map.tree[c] != 0, Culture::Skarn => self.map.height[c] > 4.5, _ => false };
        let folk = v.culture;
        if !self.hurt(victim, dmg / ARMOUR[e as usize] * wall * if hidden { 0.70 } else { 1.0 }, Fate::Battle) { return; }
        self.tally.slain[folk as usize] += 1;
        let year = self.year();
        let killer = self.people.get(by).map_or(Id::NONE, |p| self.state_of(p));
        if let Some(p) = self.people.get_mut(by) { p.kills += 1; p.renown = p.renown.saturating_add(4); if p.kills == 1 || p.kills == 5 || p.kills == 15 { p.story.push((year, Life::Slew)); } }
        let now = self.tick;
        if let Some(w) = self.wars.iter_mut().find(|w| (w.a == killer && w.b == vs) || (w.b == killer && w.a == vs)) { w.dead[if w.a == vs { 0 } else { 1 }] += 1; w.calm = now; w.score += if w.a == killer { 0.35 } else { -0.35 }; }
        if let Some(s) = self.states.get_mut(vs) { s.weariness = (s.weariness + 1.7 / (s.people as f32 + 25.0)).min(1.0); }
    }
    /// Decides whether a group still stands its ground.
    fn morale(&mut self, id: Id, foes: &[Id]) {
        let p = &self.parties[id];
        let left = p.men.len() as f32 / p.start.max(1) as f32;
        let odds = foes.iter().filter_map(|&f| self.parties.get(f)).map(|f| f.men.len()).sum::<usize>() as f32 / p.men.len().max(1) as f32;
        // Riders came for grain and not for glory: once the village stands to arms they turn their horses.
        let riders = p.errand == Errand::Raid && self.states.get(p.state).is_some_and(|s| s.culture == Culture::Tazgar);
        let limit = match p.errand { Errand::Defend => 0.24, Errand::Raid if riders => 0.80, Errand::Raid => 0.58, _ => 0.36 } + ((odds - 2.0) * 0.06).clamp(0.0, 0.15);
        if left >= limit { return; }
        self.beaten(id);
        let Some(p) = self.parties.get(id) else { return };
        if p.errand == Errand::Defend {
            let (pos, men) = (p.pos, p.men.clone());
            self.disband(id);
            for m in men { if self.people.has(m) { self.flee(m, pos, 160); } }
        } else { self.go_home(id); }
    }
    /// Writes down the end of a battle and settles its consequences.
    fn beaten(&mut self, id: Id) {
        let Some(p) = self.parties.get(id) else { return };
        let (pos, loser, lost, start) = (p.pos, p.state, p.lost, p.start);
        let near = self.parties.iter().filter(|(o, q)| *o != id && q.pos.distance(pos) < 16.0 && self.hostile(p, q)).map(|(o, q)| (o, q.state, q.lost)).next();
        let Some((o, winner, theirs)) = near else { return };
        let dead = lost + theirs;
        if dead < 4 { return; }
        self.tally.battles += 1;
        self.score(winner, loser, 4.0 + start as f32 * 0.25);
        let (w, l, n) = (self.state_name(winner), self.state_name(loser), self.near_name(pos));
        self.note(pos, if dead >= 34 { 3 } else if dead >= 14 { 2 } else { 1 }, winner, Fact::Battle { near: n, winner: w, loser: l, dead });
        self.parties[o].lost = 0;
        if let Some(p) = self.parties.get_mut(id) { p.lost = 0; }
        self.remember(loser, winner, Cause::Slain, -(dead as f32 * 0.12).min(7.0));
        self.fx.push(Fx::Cheer(pos));
    }

    /// Towns under threat call their people to arms.
    fn alarm(&mut self) {
        let now = self.tick;
        let threats: Vec<(Vec2, Id, Id, bool)> = self.parties.iter().filter(|(_, p)| p.mustered && matches!(p.errand, Errand::Conquer | Errand::Raid)).map(|(_, p)| (p.pos, p.town, p.state, p.errand == Errand::Raid)).collect();
        for (pos, town, by, raid) in threats {
            let Some(t) = self.towns.get(town) else { continue };
            let d = t.pos.distance(pos);
            if t.state == by || d > t.radius + 15.0 { continue; }
            if d < t.radius + 2.0 { self.scare(pos, 6.5, 60); }
            let t = &self.towns[town];
            if t.alarm > now || self.parties.iter().any(|(_, q)| q.errand == Errand::Defend && q.town == town) { continue; }
            let (state, centre, r) = (t.state, t.pos, t.radius);
            let men: Vec<Id> = self.levy(town, if raid { 0.22 } else { 0.40 }, 64).into_iter().filter(|&m| self.people[m].pos.distance(centre) < r + 9.0).collect();
            self.towns[town].alarm = now + 330;
            if men.len() < 3 { continue; }
            let c = self.map.cell(pos);
            self.start_party(Errand::Defend, state, town, town, c, men);
        }
    }

    // ---- reaching the goal -------------------------------------------------------------------------------

    fn purpose(&mut self, id: Id) {
        let p = self.parties[id].clone();
        let there = p.path.is_empty();
        match p.errand {
            Errand::Conquer => {
                let Some(t) = self.towns.get(p.town) else { self.go_home(id); return };
                if !self.at_war(p.state, t.state) { self.go_home(id); return; }
                let d = t.pos.distance(p.pos);
                if d < 4.5 {
                    let culture = self.states[p.state].culture;
                    self.towns[p.town].held += 1;
                    let burn = if culture == Culture::Tazgar { 0.030 } else { 0.004 };
                    if self.rng.chance(burn) { self.torch(p.town); }
                    if self.towns[p.town].held > 85 { self.capture(id, p.town); }
                } else if there { self.follow(id, p.town); }
            }
            Errand::Raid => {
                let Some(t) = self.towns.get(p.town) else { self.go_home(id); return };
                if t.pos.distance(p.pos) < t.radius * 0.5 + 1.5 {
                    let victim = t.state;
                    let q = p.quiet + 1;
                    self.parties[id].quiet = q;
                    if q == 1 { self.remember(victim, p.state, Cause::Raid, -15.0); }
                    if q % 10 == 0 {
                        let n = (p.men.len() as f32 * 2.1).min(self.towns[p.town].stock[0]);
                        self.towns[p.town].stock[0] -= n;
                        self.parties[id].loot += n;
                        if self.rng.chance(0.30) { self.torch(p.town); }
                    }
                    if q >= 80 {
                        let food = self.parties[id].loot as u32;
                        let (by, town) = (self.state_name(p.state), self.town_name(p.town));
                        self.tally.raids += 1;
                        let pos = self.towns[p.town].pos;
                        self.note(pos, if food > 180 { 2 } else { 1 }, p.state, Fact::Raid { by, town, food });
                        self.fear(p.town, crate::chronicle::Peril::War, 0.12);
                        self.lore.looted.insert(p.town, self.tick);
                        self.go_home(id);
                    }
                } else if there { self.follow(id, p.town); }
            }
            Errand::Defend => {
                let threat = self.parties.iter().filter(|(o, q)| *o != id && self.hostile(&p, q)).map(|(_, q)| q.pos).filter(|q| self.towns.get(p.town).is_some_and(|t| t.pos.distance(*q) < t.radius + 22.0)).min_by(|a, b| a.distance_squared(p.pos).total_cmp(&b.distance_squared(p.pos)));
                match threat {
                    Some(e) => {
                        self.parties[id].quiet = 0;
                        let Some(t) = self.towns.get(p.town) else { self.disband(id); return };
                        // Stand between the enemy and the hearth, not beyond the last houses.
                        let to = t.pos + (e - t.pos).clamp_length_max(t.radius * 0.72);
                        let d = to - p.pos;
                        let q = &mut self.parties[id];
                        q.dir = q.dir.lerp((e - p.pos).normalize_or(q.dir), 0.1).normalize_or(Vec2::X);
                        if d.length() > 0.8 { q.pos += d.normalize() * 0.10; }
                    }
                    None => { let q = &mut self.parties[id]; q.quiet += 1; if q.quiet > 110 { self.disband(id); } }
                }
            }
            Errand::Home => if there {
                let loot = p.loot;
                if let Some(t) = self.towns.get_mut(p.town) { t.stock[0] += loot; t.food_in[0] += loot; }
                if loot > 0.0 { self.fx.push(Fx::Cheer(p.pos)); }
                self.disband(id);
            },
            Errand::Move => {
                let Some(t) = self.towns.get_mut(p.town) else { self.disband(id); return };
                t.pos = p.pos;
                if there { self.disband(id); self.pitch_camp(p.town); }
            }
            Errand::Refuge => if there {
                let to = if self.towns.has(p.town) { Some(p.town) } else { self.nearest_town(p.pos, 90.0) };
                self.disband(id);
                if let Some(to) = to { for m in p.men { if self.people.has(m) { self.move_in(m, to); } } }
            },
            Errand::Settle => if there { self.settle(id, &p); },
            Errand::Scout => {
                let Some(t) = self.towns.get(p.town) else { self.go_home(id); return };
                let (host, at) = (t.state, t.pos);
                if at.distance(p.pos) < t.radius * 0.7 + 1.5 {
                    let q = p.quiet + 1;
                    self.parties[id].quiet = q;
                    if q == 25 {
                        let warm = self.greet(p.state, host);
                        self.meet(p.state, host, at, warm);
                        if warm {
                            // Guests are fed, and nobody comes home empty-handed.
                            let gift = (self.towns[p.town].stock[0] * 0.04).min(10.0);
                            self.towns[p.town].stock[0] -= gift;
                            self.parties[id].loot += gift;
                            self.fx.push(Fx::Cheer(p.pos));
                        }
                        if !warm { self.go_home(id); return; }
                    }
                    if q > 120 { self.go_home(id); }
                } else if there { self.follow(id, p.town); }
            }
        }
    }
    /// The target moved or the path ended early: go on from here.
    fn follow(&mut self, id: Id, town: Id) {
        let (pos, state, stuck) = { let p = &self.parties[id]; (p.pos, p.state, p.stuck) };
        let c = self.map.cell(self.towns[town].pos);
        let sail = self.knows(state, Tech::Sailing);
        match if stuck < 6 { self.route(pos, c, sail, true) } else { None } { Some(v) if !v.is_empty() => { let p = &mut self.parties[id]; p.path = v; p.cell = c as u32; p.stuck += 1; } _ => self.go_home(id) }
    }
    pub(crate) fn torch(&mut self, town: Id) {
        let list = &self.towns[town].buildings;
        if list.is_empty() { return; }
        let b = list[self.rng.below(list.len())];
        if let Some(p) = self.buildings.get(b).map(|b| b.pos) { let c = self.map.cell(p); self.ignite(c, 1.2); }
    }
    /// Travellers with nowhere to go settle where they are or join whoever is near.
    fn stranded(&mut self, id: Id) {
        let p = self.parties[id].clone();
        self.disband(id);
        if p.errand == Errand::Move && self.towns.has(p.town) { self.pitch_camp(p.town); return; }
        if let Some(t) = self.nearest_town(p.pos, 60.0) { for m in p.men { if self.people.has(m) && p.errand != Errand::Home { self.move_in(m, t); } } }
    }

    fn settle(&mut self, id: Id, p: &Party) {
        let men: Vec<Id> = p.men.iter().copied().filter(|&m| self.people.has(m)).collect();
        let c = self.map.cell(p.pos);
        let culture = men.first().map_or(Culture::Halmar, |&m| self.people[m].culture);
        let space = culture.traits().spacing * 0.75;
        let taken = self.map.owner[c] != 0 || self.map.depth(c) > 0.05 || self.towns.iter().any(|(_, t)| t.pos.distance(p.pos) < space);
        if taken {
            // Someone was faster. Look around once more before giving up.
            if p.stuck < 3 && let Some(to) = self.find_home(culture, p.pos, 8.0, 48.0, false, None) && let Some(path) = self.route(p.pos, to, false, true) { let q = &mut self.parties[id]; q.path = path; q.cell = to as u32; q.stuck += 1; return; }
            self.disband(id);
            if let Some(t) = self.nearest_town(p.pos, 120.0) { for m in men { self.move_in(m, t); } }
            return;
        }
        self.disband(id);
        let state = if self.states.has(p.state) { p.state } else { self.new_state(culture, men[0]) };
        let n = men.len();
        let town = self.new_town(culture, state, p.pos, men, true);
        self.towns[town].stock[0] += n as f32 * 7.0;
        if culture == Culture::Tazgar || self.knows(state, Tech::Herding) { let (k, kind) = match culture { Culture::Tazgar => (7, Beast::Horse), Culture::Skarn => (4, Beast::Goat), _ => (3, Beast::Cattle) }; self.spawn_herd(kind, p.pos + vec2(3.0, 2.0), k, town); self.towns[town].herd = k as u16; }
        if let Some(chief) = self.chief(town) { let year = self.year(); let q = &mut self.people[chief]; q.renown = q.renown.saturating_add(12); q.story.push((year, Life::Founded)); }
        self.part_ways(town);
    }

    /// A town has fallen to an army.
    fn capture(&mut self, party: Id, town: Id) {
        let p = self.parties[party].clone();
        let t = &self.towns[town];
        let (from, pos, name, culture, pop) = (t.state, t.pos, t.name.clone(), t.culture, t.people.len());
        let by = p.state;
        let (mine, lead) = { let s = &self.states[by]; (s.culture, self.people.get(s.leader).map_or(0, |p| p.traits)) };
        // Riders burn and leave; others stay and rule. Whoever came only for loot turns back at barns that were emptied this year.
        let leave = mine == Culture::Tazgar && culture != Culture::Tazgar && self.rng.chance(0.62) || self.states[by].towns.len() as f32 > mine.traits().reach * 1.9;
        self.towns[town].held = 0;
        if leave && self.lore.looted.get(&town).is_some_and(|&x| self.tick - x < YEAR) { self.go_home(party); return; }
        let (nb, nf) = (self.state_name(by), self.state_name(from));
        let was_capital = self.states.get(from).is_some_and(|s| s.capital == town);
        self.score(by, from, 18.0 + pop as f32 * 0.12 + if was_capital { 16.0 } else { 0.0 });
        self.remember(from, by, Cause::Conquest, -30.0);
        self.fear(town, crate::chronicle::Peril::War, 0.25);
        self.lore.looted.insert(town, self.tick);
        let food = self.towns[town].stock[0] * 0.45;
        self.towns[town].stock[0] -= food;
        self.parties[party].loot += food;
        self.fx.push(Fx::Cheer(pos));
        let cruel = lead & tr::CRUEL != 0;
        if leave || cruel {
            for _ in 0..3 + pop / 16 { self.torch(town); }
            let folk = self.towns[town].people.clone();
            for v in folk { if self.people.get(v).is_some_and(|q| q.party.none()) && self.rng.chance(if cruel { 0.16 } else { 0.07 }) { self.kill(v, Fate::Battle); } }
        }
        if leave {
            self.tally.sacked += 1;
            self.note(pos, if was_capital || pop > 90 { 4 } else { 3 }, by, Fact::TownSacked { town: name, by: nb });
            if let Some(s) = self.states.get_mut(from) { s.weariness = (s.weariness + 0.2).min(1.0); }
            if self.towns.has(town) && self.towns[town].people.len() > 12 { self.exodus(town, crate::chronicle::Peril::War, 0.2); }
            self.go_home(party);
            return;
        }
        // The old ruler rarely survives the loss of the capital.
        if was_capital && let Some(l) = self.states.get(from).map(|s| s.leader) && self.people.get(l).is_some_and(|q| q.town == town) && self.rng.chance(0.55) { self.kill(l, Fate::Battle); }
        self.hand_over(town, by);
        self.tally.taken += 1;
        self.tally.took[mine as usize] += 1;
        if let Some(s) = self.states.get(from) { self.tally.gave[s.culture as usize] += 1; }
        // Nobody forgets at once who came over the wall.
        self.towns[town].unrest = if culture == mine { 0.36 } else { 0.55 };
        self.towns[town].alarm = 0;
        let freed = culture == mine && self.states.get(from).is_some_and(|s| s.culture != mine);
        if freed { self.rally(town); self.note(pos, 3, by, Fact::TownFreed { town: name, state: nb, from: nf }); }
        else { self.note(pos, if was_capital || pop > 110 { 4 } else { 3 }, by, Fact::TownTaken { town: name, by: nb, from: nf }); }
        // A garrison stays behind; many towns end up with two peoples in their streets.
        let stay: Vec<Id> = self.parties[party].men.iter().copied().take(p.men.len() / 3).collect();
        for m in stay {
            if !self.people.has(m) { continue; }
            if let Some(q) = self.parties.get_mut(party) { q.men.retain(|&x| x != m); }
            self.move_in(m, town);
            let q = &mut self.people[m];
            q.party = Id::NONE; q.plan = Plan::None; q.job = Job::Soldier; q.goal = Id::NONE; q.until = self.tick + 20;
        }
        self.go_home(party);
        if self.states.get(from).is_some_and(|s| s.towns.is_empty()) { self.states[from].next_plan = self.tick; }
    }
}
