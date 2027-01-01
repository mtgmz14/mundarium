//! Forces that act over many ticks: storms of wind, breaking earth, fire from below and from above.
use crate::chronicle::{Fact, Fate, Peril};
use crate::map::*;
use crate::model::*;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};

/// Fragility of buildings by age when shaken, blown at or hit.
const SHAKY: [f32; 5] = [0.7, 1.25, 1.1, 1.0, 0.8];

impl World {
    pub(crate) fn hazard_step(&mut self) {
        if self.cfg.disasters > 0 && self.tick % 100 == 50 { self.nature_strikes(); }
        if self.tick % 20 == 9 { self.reckon(); }
        if self.hazards.is_empty() { return; }
        let list = std::mem::take(&mut self.hazards);
        for mut h in list {
            let before = (self.tally.deaths, self.razed);
            let keep = match &mut h {
                Hazard::Tornado { pos, vel, r, age, life, fire, .. } => { self.peril = Some(Peril::Tornado); self.tornado(pos, vel, r, age, *life, fire) }
                Hazard::Quake { pos, axis, power, age, sea, .. } => { self.peril = Some(Peril::Quake); self.quake(*pos, *axis, *power, age, *sea) }
                Hazard::Volcano { pos, age, r, peak, erupt, next, base, dead } => { self.peril = Some(Peril::Volcano); self.volcano(*pos, age, *r, *peak, erupt, next, *base, dead) }
                Hazard::Meteor { pos, r, fuse } => { self.peril = Some(Peril::Meteor); *fuse = fuse.saturating_sub(1); if *fuse == 0 { self.impact(*pos, *r); false } else { true } }
                Hazard::Bomb { pos, fuse, atom, r } => { self.peril = Some(if *atom { Peril::Atom } else { Peril::Bomb }); *fuse = fuse.saturating_sub(1); if *fuse == 0 { self.explode(*pos, *r, *atom); false } else { true } }
                Hazard::Blast { pos, r, front, atom, .. } => { let p = self.shock_of(*pos, *atom); self.peril = Some(p); self.blast(*pos, *r, front, *atom, p) }
                Hazard::Wave { pos, front, reach, power, .. } => { self.peril = Some(Peril::Tsunami); self.wave(*pos, front, *reach, *power) }
                Hazard::Beam { pos, to, age, .. } => { self.peril = Some(Peril::Beam); self.beam(*pos, *to, age) }
                Hazard::Fallout { pos, vel, r, age, power } => { self.fallout(pos, vel, r, age, *power) }
                Hazard::Surge { pos, r, left } => { *left = left.saturating_sub(1); self.surge(*pos, *r, *left); *left > 0 }
                Hazard::Drought { pos, r, age, left, rained, .. } => { self.peril = None; self.drought(*pos, *r, age, left, rained) }
            };
            let lost = (self.tally.deaths - before.0, self.razed - before.1);
            // Whoever died of the light and in the crater counts among those the blast kills after them.
            if let Hazard::Bomb { pos: at, .. } | Hazard::Meteor { pos: at, .. } = h && let Some(Hazard::Blast { dead, .. }) = self.hazards.iter_mut().rev().find(|b| matches!(b, Hazard::Blast { pos, .. } if *pos == at)) { dead.add(lost.0, lost.1); }
            if let Hazard::Tornado { dead, .. } | Hazard::Quake { dead, .. } | Hazard::Volcano { dead, .. } | Hazard::Blast { dead, .. } | Hazard::Wave { dead, .. } | Hazard::Beam { dead, .. } = &mut h { dead.add(lost.0, lost.1); }
            if keep { self.passed_by(&mut h); self.hazards.push(h); } else { self.epilogue(&h); }
        }
        self.peril = None;
    }

    /// A whirlwind walks on for minutes. Its toll is told as soon as it leaves the land of a town, under the name of that town.
    fn passed_by(&mut self, h: &mut Hazard) {
        let Hazard::Tornado { pos, vel, r, dead, .. } = h else { return };
        if dead.dead() + dead.ruins() < 3 { return; }
        let host = |p: Vec2| if self.map.inside(p) { self.map.owner[self.map.cell(p)] as usize } else { 0 };
        let (from, to) = (host(*pos - *vel), host(*pos));
        if from == to { return; }
        let Some(at) = self.towns.at(from).map(|t| t.pos) else { return };
        let told = Hazard::Tornado { pos: at, vel: Vec2::ZERO, r: *r, age: 0, life: 0, fire: 0.0, dead: std::mem::take(dead) };
        self.epilogue(&told);
    }
    /// A flood that falls once is gone at once, so it keeps coming for a while.
    fn surge(&mut self, pos: Vec2, r: f32, left: u32) {
        self.peril = None;
        let more = 0.17 * smooth(0.0, 40.0, left as f32);
        for (c, d) in self.map.disc(pos, r) { self.add_flood(c, more * smooth(r, r * 0.3, d)); }
        if left % 9 == 4 { let p = pos + self.in_disc(r * 0.7); if self.map.inside(p) { self.fx.push(Fx::Splash(p, 1.0)); } }
    }
    /// A meteorite and a bomb share the shock wave; the crater tells them apart.
    fn shock_of(&self, pos: Vec2, atom: bool) -> Peril { if atom { Peril::Atom } else if self.scars.iter().any(|s| s.0 == pos && s.1 < 0.0) { Peril::Meteor } else { Peril::Bomb } }
    /// Lava comes from a mountain, or else from where the lance has melted the ground.
    pub(crate) fn melted_by(&self, p: Vec2) -> Peril { if self.hazards.iter().any(|h| matches!(h, Hazard::Volcano { pos, .. } if pos.distance(p) < 60.0)) { Peril::Volcano } else { Peril::Beam } }
    /// Writes the outcome into the chronicle once a calamity has passed.
    fn epilogue(&mut self, h: &Hazard) {
        if let Hazard::Drought { pos, r, rained, dead, .. } = h { self.drought_ends(*pos, *r, *rained, dead.dead()); return; }
        let (pos, peril, dead, r) = match h {
            Hazard::Tornado { pos, dead, .. } => (*pos, Peril::Tornado, *dead, 22.0),
            Hazard::Quake { pos, power, dead, .. } => (*pos, Peril::Quake, *dead, 18.0 + 22.0 * power),
            Hazard::Blast { pos, dead, atom, r, .. } => (*pos, self.shock_of(*pos, *atom), *dead, *r),
            Hazard::Wave { pos, dead, reach, .. } => (*pos, Peril::Tsunami, *dead, *reach),
            Hazard::Beam { to, dead, .. } => (*to, Peril::Beam, *dead, 14.0),
            _ => return,
        };
        let (dead, ruins) = (dead.dead(), dead.ruins());
        if dead + ruins == 0 && !matches!(peril, Peril::Atom | Peril::Meteor | Peril::Tsunami) && self.nearest_town(pos, 40.0).is_none() { return; }
        // What little a whirlwind did after its toll was told is not worth another line.
        if peril == Peril::Tornado && dead + ruins < 3 && self.chronicle.since(self.tick.saturating_sub(900), |f| matches!(f, Fact::Havoc { peril: Peril::Tornado, .. })) { return; }
        let near = self.near_name(pos);
        // A weapon that strikes in the middle of a town's land is news even if everybody was lucky.
        let from = if let Hazard::Beam { pos, .. } = h { *pos } else { pos };
        let way = |p: Vec2| { let d = pos - from; p.distance(from + d * ((p - from).dot(d) / d.length_squared().max(0.01)).clamp(0.0, 1.0)) };
        let aimed = matches!(peril, Peril::Bomb | Peril::Beam) && self.towns.iter().any(|(_, t)| way(t.pos) < t.radius);
        let w = Self::gravity(dead, ruins).max(match peril { Peril::Atom => 5, Peril::Meteor => 3, _ if aimed => 2, _ => 1 });
        let st = self.host(pos, r.max(30.0)).and_then(|t| self.towns.get(t)).map_or(Id::NONE, |t| t.state);
        self.note(pos, w, st, Self::outcome(peril, near, dead, ruins));
        self.frighten(pos, r, peril, 0.20 + ((dead as f32 + ruins as f32 * 0.7) / 60.0).min(0.6));
    }
    /// How much a calamity with this toll means to the world.
    pub(crate) fn gravity(dead: u32, ruins: u32) -> u8 { (match dead { 0..=2 => 1u8, 3..=14 => 2, 15..=69 => 3, 70..=249 => 4, _ => 5 }).max(match ruins { 0..=2 => 1, 3..=11 => 2, 12..=44 => 3, _ => 4 }) }
    pub(crate) fn outcome(peril: Peril, near: String, dead: u32, ruins: u32) -> Fact { if ruins > 0 { Fact::Havoc { peril, near, dead, ruins } } else { Fact::Disaster { peril, near, dead } } }
    /// Towns within reach will remember this for years: they build shrines, raise memorials or leave.
    pub fn frighten(&mut self, pos: Vec2, r: f32, peril: Peril, amount: f32) {
        let near: Vec<(Id, f32)> = self.towns.iter().map(|(i, t)| (i, t.pos.distance(pos))).filter(|x| x.1 < r + 14.0).collect();
        for (t, d) in near { self.fear(t, peril, amount * smooth(r + 14.0, r * 0.4, d)); }
    }

    /// The world is not always gentle by itself.
    fn nature_strikes(&mut self) {
        // Six chances a year. The first settlers get a few quiet years, and longer ones before the worst can come: a handful of
        // huts would not survive a volcano.
        let often = self.cfg.disasters > 1;
        let age = self.tick as f32 / YEAR as f32;
        let (soft, hard) = if often { (smooth(1.5, 7.0, age), smooth(5.0, 16.0, age)) } else { (smooth(3.0, 13.0, age), smooth(6.0, 24.0, age)) };
        let all = if often { 3.2 } else { 1.0 } / 6.0 * (self.map.len() as f32 / 147_000.0).clamp(0.65, 1.6);
        let (k, worst) = (all * soft, all * hard);
        // Whatever strikes empty country is seen by nobody. Those who want calamities often want them where people live.
        let spot = |w: &mut World| {
            let mut c = w.rng.below(w.map.len());
            if !w.towns.is_empty() && w.rng.chance(if often { 0.55 } else { 0.25 }) {
                let all: Vec<Vec2> = w.towns.iter().map(|x| x.1.pos).collect();
                let p = all[w.rng.below(all.len())] + w.in_disc(26.0);
                if w.map.inside(p) { c = w.map.cell(p); }
            }
            (c, w.map.center(c))
        };
        if self.season() < 0.55 && self.rng.chance(0.050 * k) {
            let (c, p) = spot(self);
            if matches!(self.map.biome(c), Biome::Steppe | Biome::Meadow | Biome::Savanna | Biome::Beach) { let dir = self.wind.normalize_or(Vec2::X); self.start_tornado(p, dir, 0.6); }
        }
        if self.rng.chance(0.022 * k) { let (_, p) = spot(self); let (a, power) = (self.rng.f() * std::f32::consts::TAU, self.rng.range(0.35, 0.6 + 0.4 * hard)); self.start_quake(p, vec2(m::cos(a), m::sin(a)), power); }
        // A thing seen once in a hundred years should not be lost in the middle of the sea.
        if self.rng.chance(0.0030 * worst) { let (mut c, mut p) = spot(self); for _ in 0..5 { if self.map.is_water(c) { (c, p) = spot(self); } } let r = self.rng.range(2.4, 4.6); self.hazards.push(Hazard::Meteor { pos: p, r, fuse: 40 }); }
        if self.rng.chance(0.0034 * worst) { let (c, p) = spot(self); if self.map.height[c] > 6.0 || (self.map.biome(c).water() && self.map.height[c] > -5.0) { self.start_volcano(p, 0.75); } }
        // The sky closes in spring, and mostly in a dry age.
        if self.season() < 0.30 && self.wet < 0.4 && !self.towns.is_empty() && !self.hazards.iter().any(|h| matches!(h, Hazard::Drought { .. })) && self.rng.chance(0.075 * k * (1.0 + 2.4 * smooth(0.0, 0.8, -self.wet))) {
            let all: Vec<Vec2> = self.towns.iter().map(|x| x.1.pos).collect();
            let p = all[self.rng.below(all.len())] + self.in_disc(10.0);
            let (r, left) = (self.rng.range(17.0, 29.0), self.rng.range(0.7, 1.9) * YEAR as f32);
            self.start_drought(p, r, left);
        }
        if self.wet > 0.35 && self.rng.chance(0.06 * k) {
            // Days of rain over a river valley.
            if let Some(i) = (!self.map.rivers.is_empty()).then(|| self.rng.below(self.map.rivers.len())) {
                let path = &self.map.rivers[i].path;
                let c = path[path.len() / 2] as usize;
                let (p, vel) = (self.map.center(c), self.wind * 0.1);
                self.clouds.push(Cloud { kind: Sky::Rain, pos: p, vel, r: 20.0, power: 1.2, age: 0, life: 900, divine: true });
            }
        }
    }

    // ---- drought -----------------------------------------------------------------------------------------

    pub fn start_drought(&mut self, pos: Vec2, r: f32, left: f32) {
        let near = self.near_name(pos);
        let state = self.host(pos, 40.0).and_then(|t| self.towns.get(t)).map_or(Id::NONE, |t| t.state);
        self.hazards.push(Hazard::Drought { pos, r, age: 0, left, rained: 0.0, dead: Toll::default() });
        self.note(pos, 2, state, Fact::DroughtBegan { near });
    }
    /// Clouds dissolve before they reach the region, grass turns to straw and grain withers. Rain sent from above breaks it.
    fn drought(&mut self, pos: Vec2, r: f32, age: &mut u32, left: &mut f32, rained: &mut f32) -> bool {
        const EVERY: u32 = 20;
        *age += 1;
        *left -= 1.0;
        if *left <= 0.0 { return false; }
        if *age % EVERY != 0 { return true; }
        let mut wet = 0.0;
        for c in &mut self.clouds {
            if c.kind == Sky::Ash { continue; }
            let d = c.pos.distance(pos);
            if c.divine { wet += (c.r / r).powi(2) * smooth(r + c.r, r * 0.6, d) * c.power * smooth(20.0, 90.0, c.age as f32); }
            else if d < r + c.r * 0.6 { c.power *= 0.86; if c.power < 0.1 { c.life = c.life.min(c.age + 30); } }
        }
        let fell = wet * 13.0 * EVERY as f32;
        *left -= fell; *rained += fell;
        if wet > 0.05 { return true; }
        for _ in 0..(r * r * 0.9) as usize {
            let q = pos + self.in_disc(r);
            if !self.map.inside(q) { continue; }
            let c = self.map.cell(q);
            if self.map.is_water(c) { continue; }
            let g = self.map.grass[c];
            if g > 26 { self.map.grass[c] = g - 12; self.map.mark(c, DIRTY_GROUND); }
        }
        if *age % YEAR as u32 == YEAR as u32 / 2 { self.frighten(pos, r * 0.7, Peril::Drought, 0.12); }
        true
    }
    fn drought_ends(&mut self, pos: Vec2, r: f32, rained: f32, dead: u32) {
        let near = self.near_name(pos);
        let state = self.host(pos, 40.0).and_then(|t| self.towns.get(t)).map_or(Id::NONE, |t| t.state);
        // Rain that comes when everybody prays for it is not forgotten.
        let rain = rained > 90.0;
        if rain { let thankful: Vec<Id> = self.towns.iter().filter(|(_, t)| t.pos.distance(pos) < r + 4.0).map(|x| x.0).collect(); for t in thankful { let t = &mut self.towns[t]; t.awe = (t.awe + 0.35).min(1.0); } }
        self.note(pos, if rain { 2 } else { 1 }.max(Self::gravity(dead, 0)), state, Fact::DroughtEnded { near, dead, rain });
    }

    // ---- wind --------------------------------------------------------------------------------------------

    pub fn start_tornado(&mut self, pos: Vec2, dir: Vec2, k: f32) {
        let life = (self.rng.range(380.0, 700.0) * (0.6 + k * 0.6)) as u32;
        self.hazards.push(Hazard::Tornado { pos, vel: dir.normalize_or(Vec2::X) * 0.085, r: 1.7 + 1.9 * k, age: 0, life, fire: 0.0, dead: Toll::default() });
    }
    fn tornado(&mut self, pos: &mut Vec2, vel: &mut Vec2, r: &mut f32, age: &mut u32, life: u32, fire: &mut f32) -> bool {
        *age += 1;
        let turn = gnoise(*age as f32 / 100.0, pos.x * 0.01, self.cfg.map.seed as u32 ^ 77) * 0.04;
        *vel = vec2(vel.x - vel.y * turn, vel.y + vel.x * turn).normalize_or(Vec2::X) * 0.085;
        // A small one tears off roofs, a great one leaves nothing standing in its path.
        let force = 0.014 + 0.013 * (*r - 1.7).max(0.0);
        *pos += *vel;
        if *age >= life || !self.map.inside(*pos) { return false; }
        let grown = smooth(0.0, 50.0, *age as f32) * smooth(life as f32, life as f32 - 60.0, *age as f32);
        let q = *r * grown;
        if *age % 12 == 0 { self.fx.push(Fx::Whirl(*pos)); }
        *fire *= 0.994;
        if *age % 2 != 0 || q < 0.4 { return true; }
        self.scare(*pos, q + 6.0, 30);
        for (c, d) in self.map.disc(*pos, q + 0.4) {
            let near = smooth(q + 0.6, q * 0.4, d);
            if self.map.fire[c] > 0 { *fire = 1.0; }
            if self.map.gas[c] > 0.0 { self.map.gas[c] *= 0.85; }
            if self.map.rad[c] > 6 && self.rng.chance(0.2) { let k = self.map.rad[c] / 5; self.map.rad[c] -= k; let o = *pos + self.in_disc(9.0); if self.map.inside(o) { let n = self.map.cell(o); self.map.rad[n] = self.map.rad[n].saturating_add(k); self.map.mark(n, DIRTY_GROUND); } }
            if self.map.tree[c] != 0 && self.rng.chance(0.13 * near) { let t = self.map.tree[c]; self.map.tree[c] = 0; self.map.mark(c, DIRTY_TREES); self.fx.push(Fx::Fell(self.map.center(c), t)); }
            if self.map.crop[c] != 0 && self.rng.chance(0.25 * near) { self.unplough(c); }
            if !self.map.is_water(c) && self.map.scorch[c] < 60 && self.rng.chance(0.3 * near) { self.map.scorch[c] = 60; self.map.grass[c] /= 2; self.map.mark(c, DIRTY_GROUND); }
            if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { let e = self.buildings[b].epoch as usize; let soft = [2.0, 1.45, 1.1, 0.95, 0.8][e & 7]; self.damage(b, force * near * soft); }
            if self.map.rail[c] != 0 && self.rng.chance(0.008 * near) { self.tear_rails(c); }
        }
        self.catch_train(*pos, q);
        self.burn_ships(*pos, q, 0.08, Peril::Tornado);
        for (s, d) in self.crowd.near(*pos, q) {
            let Some(id) = self.people.id_at(s as usize) else { continue };
            // Those caught are lifted, spun and dropped.
            let (o, n) = { let p = &self.people[id]; let o = p.pos - *pos; (o, vec2(-o.y, o.x).normalize_or(Vec2::X)) };
            let to = *pos + o * 1.02 + n * 0.4 + *vel * 2.0;
            if self.map.inside(to) { let p = &mut self.people[id]; p.pos = to; p.act = Act::Fall; p.path.clear(); p.until = self.tick + 12; if p.plan != Plan::Party && p.plan != Plan::Fight { p.plan = Plan::Flee; } }
            self.hurt(id, 7.5 * (1.2 - d.sqrt() / q), Fate::Peril(Peril::Tornado));
        }
        for (s, _) in self.herd.near(*pos, q) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 7.0; } }
        if *fire > 0.25 && self.rng.chance(*fire * 0.5) { let o = *pos + self.in_disc(q + 3.0); if self.map.inside(o) { let c = self.map.cell(o); self.ignite(c, 1.0); } }
        true
    }

    // ---- earth -------------------------------------------------------------------------------------------

    pub fn start_quake(&mut self, pos: Vec2, axis: Vec2, power: f32) {
        let sea = self.map.depth(self.map.cell(pos)) > 0.9;
        self.hazards.push(Hazard::Quake { pos, axis: axis.normalize_or(Vec2::X), power, age: 0, dead: Toll::default(), sea });
    }
    fn quake(&mut self, pos: Vec2, axis: Vec2, power: f32, age: &mut u32, sea: bool) -> bool {
        const LAST: u32 = 110;
        *age += 1;
        let t = *age;
        let r = 14.0 + 24.0 * power;
        let ring = smooth(0.0, 25.0, t as f32) * smooth(LAST as f32, 60.0, t as f32);
        if t % 5 == 0 { self.fx.push(Fx::Tremor(pos, power * ring)); }
        if t == 8 {
            self.scare(pos, r, 90);
            for h in &mut self.hazards { if let Hazard::Volcano { pos: v, next, .. } = h && v.distance(pos) < 70.0 { *next = (*next).min(self.tick + 80); } }
        }
        // The rupture runs along the fault: one side rises, the other sinks, and a crack opens between them.
        let side = vec2(-axis.y, axis.x);
        let speed = r * 0.85 / 55.0;
        if (12..=67).contains(&t) {
            let (a, b) = ((t - 12) as f32 * speed, (t - 11) as f32 * speed);
            let mut moved = vec![];
            let bend = |u: f32| gnoise(u * 0.11, pos.x * 0.37, 91) * 3.2;
            for (c, _) in self.map.disc(pos, b * 1.05 + 9.0) {
                let q = self.map.center(c) - pos;
                let u = q.dot(axis);
                if u.abs() < a || u.abs() >= b { continue; }
                let v = q.dot(side) - bend(u);
                let fade = 1.0 - (u.abs() / (r * 0.85)).powi(2);
                let mut dh = v.signum() * power * 0.85 * fade * smooth(8.5, 0.0, v.abs());
                let crack = v.abs() < 0.75;
                if crack { dh = -(0.55 + 1.5 * power) * fade; }
                if dh.abs() < 0.03 { continue; }
                let h = self.map.height[c] + dh;
                self.set_height(c, h);
                moved.push(c);
                if crack && !self.map.is_water(c) {
                    self.tear_rails(c);
                    self.map.scorch[c] = 150; self.map.grass[c] = 0; self.map.road[c] = 0; self.map.wear[c] = 0;
                    if self.map.tree[c] != 0 { self.map.tree[c] = 0; }
                    self.break_building_at(c);
                    let p = self.map.center(c);
                    self.fx.push(Fx::Crash(p, 0.7));
                    for (s, _) in self.crowd.near(p, 0.9) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 80.0, Fate::Peril(Peril::Quake)); } }
                }
            }
            self.resettle_water(&moved);
        }
        if t % 5 == 0 && ring > 0.05 {
            // Some houses are built worse than others, and it shows now.
            let hit: Vec<(Id, f32, f32)> = self.buildings.iter().map(|(i, b)| (i, b.pos.distance(pos) / r, SHAKY[b.epoch as usize & 7] * (0.35 + 1.2 * (b.seed & 255) as f32 / 255.0))).filter(|x| x.1 < 1.0).collect();
            for (b, d, weak) in hit { if self.rng.chance(0.75) { let k = self.rng.range(0.2, 1.6); self.damage(b, 0.098 * power * ring * (1.0 - d * d) * weak * k); } }
            // Steep slopes let go.
            let mut moved = vec![];
            for _ in 0..(r * 2.0) as usize {
                let q = pos + self.in_disc(r);
                if !self.map.inside(q) { continue; }
                let c = self.map.cell(q);
                if self.map.slope(c) < 1.25 || self.map.is_water(c) { continue; }
                let Some(low) = self.map.neighbors8(c).min_by(|&a, &b| self.map.height[a].total_cmp(&self.map.height[b])) else { continue };
                let d = (self.map.height[c] - self.map.height[low]) * 0.33;
                if d < 0.2 { continue; }
                let (h, l) = (self.map.height[c] - d, self.map.height[low] + d * 0.7);
                self.set_height(c, h); self.set_height(low, l);
                for k in [c, low] { self.map.tree[k] = 0; self.map.grass[k] = 0; self.map.scorch[k] = self.map.scorch[k].max(90); self.map.mark(k, DIRTY_GROUND | DIRTY_TREES); moved.push(k); }
                self.fx.push(Fx::Crash(q, 0.6));
                for (s, _) in self.crowd.near(self.map.center(low), 0.8) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 45.0, Fate::Peril(Peril::Quake)); } }
            }
            self.resettle_water(&moved);
        }
        if t == 40 && sea { self.hazards.push(Hazard::Wave { pos, front: 2.0, reach: 34.0 + 46.0 * power, power: 1.3 + 2.4 * power, dead: Toll::default() }); }
        t < LAST
    }

    pub fn start_volcano(&mut self, pos: Vec2, k: f32) {
        let base = self.map.ground(pos);
        self.hazards.push(Hazard::Volcano { pos, age: 0, r: 6.0 + 6.5 * k, peak: 6.0 + 7.5 * k, erupt: 0, next: self.tick + 60, dead: Toll::default(), base });
    }
    #[allow(clippy::too_many_arguments)]
    fn volcano(&mut self, pos: Vec2, age: &mut u32, r: f32, peak: f32, erupt: &mut u32, next: &mut u64, base: f32, dead: &mut Toll) -> bool {
        *age += 1;
        if *age <= 75 {
            // The mountain rises out of the ground.
            let mut moved = vec![];
            for (c, d) in self.map.disc(pos, r) {
                let p = self.map.center(c) - pos;
                let rough = 1.0 + 0.22 * gnoise(p.x * 0.35, p.y * 0.35, 57);
                let k = (1.0 - d / r).max(0.0);
                let want = base.max(-3.0) + peak * m::pow(k, 1.35) * rough - smooth(r * 0.17, 0.0, d) * peak * 0.22;
                let h = self.map.height[c];
                if want > h {
                    let to = h + (want - h) * 0.085;
                    self.set_height(c, to);
                    moved.push(c);
                    if self.map.occ[c] != 0 && *age > 12 { self.break_building_at(c); }
                    if self.map.crop[c] != 0 { self.unplough(c); }
                    if *age > 12 { self.tear_rails(c); }
                    self.map.road[c] = 0; self.map.wear[c] = 0;
                    if *age == 40 { self.map.tree[c] = 0; self.map.grass[c] /= 3; self.map.scorch[c] = self.map.scorch[c].max(140); }
                }
            }
            self.resettle_water(&moved);
            if *age % 6 == 0 { self.fx.push(Fx::Tremor(pos, 0.5)); self.scare(pos, r + 7.0, 70); }
        }
        if *erupt == 0 {
            if self.tick < *next { return true; }
            *erupt = self.rng.int(480, 980) as u32;
            *dead = Toll::default();
            let near = self.near_name(pos);
            self.note(pos, 4, Id::NONE, Fact::Eruption { near });
            self.scars.push((pos, r * 1.5, self.tick + YEAR * 18));
            return true;
        }
        *erupt -= 1;
        let e = *erupt;
        let t = self.tick;
        let top = self.map.disc(pos, (r * 0.15).max(1.0));
        if t % 3 == 0 { let (c, _) = top[self.rng.below(top.len())]; if self.map.lava[c] < 2.2 { let k = self.rng.range(0.35, 0.85); self.add_lava(c, k); } }
        if t % 7 == 0 { self.fx.push(Fx::Tremor(pos, 0.25)); self.burn_ships(pos, r * 0.8, 0.10, Peril::Volcano); }
        if self.rng.chance(0.055) {
            let to = pos + self.in_disc(r * 2.6);
            if self.map.inside(to) {
                self.fx.push(Fx::LavaBomb(pos, to));
                let c = self.map.cell(to);
                for n in self.map.disc(to, 1.2) { if self.rng.chance(0.6) { self.ignite(n.0, 1.0); } }
                if !self.map.is_water(c) { self.map.scorch[c] = 220; }
                if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { self.damage(b, 0.6); }
                self.burn_ships(to, 0.5, 0.7, Peril::Volcano);
                for (s, _) in self.crowd.near(to, 1.3) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 85.0, Fate::Peril(Peril::Volcano)); } }
            }
        }
        if e % 190 == 100 { let (vel, r) = (self.wind, r * 1.1); self.clouds.push(Cloud { kind: Sky::Ash, pos, vel, r, power: 1.0, age: 0, life: 900, divine: true }); }
        self.gloom = (self.gloom + 0.00018).min(0.6);
        if t % 60 == 0 { self.frighten(pos, r * 2.0, Peril::Volcano, 0.10); }
        if e == 0 {
            *next = self.tick + self.rng.int(26, 95) as u64 * YEAR;
            let near = self.near_name(pos);
            let (d, ruins) = (dead.dead(), dead.ruins());
            if d + ruins > 0 { self.note(pos, Self::gravity(d, ruins).max(3), Id::NONE, Self::outcome(Peril::Volcano, near, d, ruins)); }
        }
        true
    }

    // ---- fire from the sky -------------------------------------------------------------------------------

    /// Digs a crater with a raised rim.
    fn crater(&mut self, pos: Vec2, r: f32, deep: f32) {
        let mut moved = vec![];
        for (c, d) in self.map.disc(pos, r * 1.55) {
            let p = self.map.center(c) - pos;
            let x = d / (r * (1.0 + 0.10 * gnoise(p.x * 0.6, p.y * 0.6, 13)));
            let dh = if x < 1.0 { -deep * (1.0 - x * x) + 0.16 * deep * smooth(0.75, 1.0, x) } else { deep * 0.24 * smooth(1.5, 1.0, x) };
            if self.map.occ[c] != 0 { self.break_building_at(c); }
            if self.map.crop[c] != 0 { self.unplough(c); }
            self.tear_rails(c);
            let h = self.map.height[c] + dh;
            self.set_height(c, h);
            // A river that ran here is gone in an instant.
            if self.map.flow[c] != [0, 0] && self.map.water[c] > NO_WATER { self.map.water[c] = NO_WATER; self.map.flow[c] = [0; 2]; self.after_water(c); }
            self.map.tree[c] = 0; self.map.grass[c] = 0; self.map.road[c] = 0; self.map.wear[c] = 0;
            if !self.map.is_water(c) { self.map.scorch[c] = 255; self.map.fert[c] = (self.map.fert[c] as f32 * smooth(0.6, 1.5, x)) as u8; if x < 1.0 { self.map.biome[c] = Biome::Ash as u8; } }
            self.map.mark(c, 0xff);
            moved.push(c);
        }
        self.resettle_water(&moved);
    }
    fn impact(&mut self, pos: Vec2, r: f32) {
        self.fx.push(Fx::Impact(pos, r));
        let c = self.map.cell(pos);
        let deep = self.map.depth(c);
        self.crater(pos, r, r * 0.50);
        if deep > 0.8 { self.hazards.push(Hazard::Wave { pos, front: 1.0, reach: 16.0 + r * 9.0, power: 1.0 + r * 0.42, dead: Toll::default() }); for _ in 0..8 { let p = pos + self.in_disc(r); self.fx.push(Fx::Steam(p)); } }
        else {
            // Metal from the stars is worth a journey, and a war.
            for (c, _) in self.map.disc(pos, r * 0.42) { if !self.map.is_water(c) { self.map.ore[c] = Ore::Star as u8; self.map.ore_left[c] = 110; } }
        }
        self.hazards.push(Hazard::Blast { pos, r: r * 3.4, front: 0.0, atom: false, dead: Toll::default() });
        self.gloom = (self.gloom + r * 0.010).min(0.6);
        // A negative radius marks a natural impact; see `epilogue`.
        self.scars.push((pos, -1.0, self.tick + YEAR));
        self.frighten(pos, r * 5.0, Peril::Meteor, 0.35);
    }
    fn explode(&mut self, pos: Vec2, r: f32, atom: bool) {
        self.fx.push(if atom { Fx::Atom(pos, r) } else { Fx::Flash(pos, r) });
        self.crater(pos, r * if atom { 0.24 } else { 0.30 }, if atom { r * 0.13 } else { r * 0.16 });
        self.hazards.push(Hazard::Blast { pos, r, front: 0.0, atom, dead: Toll::default() });
        self.scars.push((pos, r * if atom { 1.5 } else { 0.8 }, self.tick + YEAR * if atom { 60 } else { 6 }));
        if !atom { return; }
        // First the light, faster than anything can move.
        for (s, d) in self.crowd.near(pos, r) { if let Some(id) = self.people.id_at(s as usize) { let x = d.sqrt() / r; self.hurt(id, 190.0 * m::pow(1.0 - x, 1.4), Fate::Peril(Peril::Atom)); if let Some(p) = self.people.get_mut(id) { p.dose += 1.3 * (1.0 - x); } } }
        for (s, d) in self.herd.near(pos, r) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 190.0 * (1.0 - d.sqrt() / r); } }
        for (c, d) in self.map.disc(pos, r) {
            let x = d / r;
            if self.rng.chance(0.55 * (1.0 - x)) { self.ignite(c, 1.3); }
            let k = 245.0 * (1.0 - x * 0.92).powi(2) * self.rng.range(0.7, 1.1);
            self.map.rad[c] = self.map.rad[c].max(k as u8);
            if !self.map.is_water(c) { let s = (255.0 * smooth(1.0, 0.25, x)) as u8; self.map.scorch[c] = self.map.scorch[c].max(s); }
            self.map.mark(c, DIRTY_GROUND);
        }
        let vel = self.wind * 1.3;
        self.hazards.push(Hazard::Fallout { pos, vel, r: r * 0.55, age: 0, power: 1.0 });
        self.gloom = (self.gloom + 0.10).min(0.7);
        // Those who saw the cloud lose the wish to fight for a generation.
        for s in 1..self.states.slots() { if let Some(s) = self.states.at_mut(s) { s.horror = 1.0; } }
        let all: Vec<(Id, f32)> = self.towns.iter().map(|(i, t)| (i, t.pos.distance(pos))).collect();
        for (t, d) in all { self.fear(t, Peril::Atom, if d < r * 3.0 { 0.75 } else { 0.18 }); }
        self.scare(pos, r * 2.6, 200);
    }
    fn blast(&mut self, pos: Vec2, r: f32, front: &mut f32, atom: bool, peril: Peril) -> bool {
        let old = *front;
        *front += if atom { 1.15 } else { 0.95 };
        let f = *front;
        let r2 = |d: f32| (1.0 - d / r).max(0.0);
        for (c, d) in self.map.disc(pos, f.min(r)) {
            if d < old { continue; }
            let k = r2(d);
            let p = self.map.center(c);
            if self.map.tree[c] != 0 {
                if self.rng.chance(k * 1.5) { let t = self.map.tree[c]; if self.rng.chance(0.4) && t != Tree::Dead as u8 { self.map.tree[c] = Tree::Dead as u8; } else { self.map.tree[c] = 0; if self.rng.chance(0.3) { self.fx.push(Fx::Fell(p, t)); } } self.map.mark(c, DIRTY_TREES); }
                if self.rng.chance(k * 0.22) { self.ignite(c, 1.0); }
            }
            if self.map.crop[c] != 0 && self.rng.chance(k * 1.2) { self.unplough(c); }
            if self.map.gas[c] > 0.0 { self.map.gas[c] *= 0.3; }
            if k > 0.45 { self.tear_rails(c); }
            if k > 0.25 && !self.map.is_water(c) { self.map.scorch[c] = self.map.scorch[c].max((k * 230.0) as u8); self.map.mark(c, DIRTY_GROUND); }
        }
        if f <= r {
            self.burn_ships(pos, f - 1.5, r2(f) * 0.8, peril);
            let hit: Vec<(Id, f32, u8)> = self.buildings.iter().map(|(i, b)| (i, b.pos.distance(pos), b.epoch)).filter(|x| x.1 >= old && x.1 < f).collect();
            for (b, d, e) in hit {
                let k = self.rng.range(0.7, 1.3);
                let c = self.map.cell(self.buildings[b].pos);
                self.damage(b, if atom { 4.4 } else { 1.75 } * r2(d) * SHAKY[e as usize & 7] * k);
                if self.rng.chance(r2(d) * 0.6) { self.ignite(c, 1.2); }
            }
            for (s, d) in self.crowd.near(pos, f) {
                let d = d.sqrt();
                if d < old { continue; }
                let Some(id) = self.people.id_at(s as usize) else { continue };
                let q = self.people[id].pos;
                let push = (q - pos).normalize_or(Vec2::X) * r2(d) * 1.6;
                let to = q + push;
                if self.map.inside(to) && self.map.occ[self.map.cell(to)] == 0 { let p = &mut self.people[id]; p.pos = to; p.act = Act::Fall; }
                if !self.hurt(id, 125.0 * r2(d), Fate::Peril(peril)) && self.people[id].party.none() { self.flee(id, pos, 130); }
            }
            for (s, d) in self.herd.near(pos, f) { let d = d.sqrt(); if d >= old && let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 120.0 * r2(d); a.goal = a.pos + (a.pos - pos).normalize_or(Vec2::X) * 14.0; a.run = true; a.until = self.tick + 60; } }
        }
        f < r
    }

    /// A ring of water that climbs onto the shore as far as its height allows.
    fn wave(&mut self, pos: Vec2, front: &mut f32, reach: f32, power: f32) -> bool {
        let old = *front;
        *front += 0.52;
        let f = *front;
        let crest = power * m::pow((1.0 - f / reach).max(0.0), 0.55);
        for (c, d) in self.map.disc(pos, f) {
            if d < old { continue; }
            let p = self.map.center(c);
            if self.map.is_water(c) { if self.map.depth(c) < 1.2 && self.rng.chance(0.12) { self.fx.push(Fx::Splash(p, crest * 0.5)); } continue; }
            // Only cells with water behind them are reached, so hills give shelter.
            let back = p - (p - pos).normalize_or(Vec2::X) * 1.3;
            let b = self.map.cell(back);
            if !(self.map.is_water(b) || self.map.flood[b] > 0.10) { continue; }
            let behind = if self.map.is_water(b) { self.map.water[b] + crest } else { self.map.height[b] + self.map.flood[b] * 0.93 };
            let w = behind - self.map.height[c];
            if w <= 0.06 { continue; }
            self.add_flood(c, w.min(2.6));
            if self.map.tree[c] != 0 && self.rng.chance(w * 0.35) { self.map.tree[c] = 0; self.map.mark(c, DIRTY_TREES); }
            if let Some(h) = self.buildings.id_at(self.map.occ[c] as usize) { let e = self.buildings[h].epoch as usize; self.damage(h, w * 0.34 * SHAKY[e & 7]); }
            if self.map.rail[c] != 0 && w > 0.4 && self.rng.chance(w * 0.25) { self.tear_rails(c); }
            self.map.soil[c] = self.map.soil[c].saturating_sub(6);
            let push = (p - pos).normalize_or(Vec2::X) * 0.6;
            for (s, _) in self.crowd.near(p, 0.75) { if let Some(id) = self.people.id_at(s as usize) { let to = self.people[id].pos + push; if self.map.inside(to) { self.people[id].pos = to; } self.hurt(id, 34.0 * w.min(2.0), Fate::Peril(Peril::Tsunami)); } }
            for (s, _) in self.herd.near(p, 0.75) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 40.0 * w; } }
        }
        if self.tick % 14 == 0 { self.scare(pos, f + 9.0, 60); }
        f < reach
    }

    /// Path length covered by the lance per tick.
    pub const LANCE: f32 = 0.17;
    fn beam(&mut self, from: Vec2, to: Vec2, age: &mut u32) -> bool {
        const WARM: u32 = 14;
        *age += 1;
        if *age < WARM { return true; }
        let l = from.distance(to).max(0.1);
        let s = (*age - WARM) as f32 * Self::LANCE;
        if s > l + 0.2 { return false; }
        let p = from.lerp(to, (s / l).min(1.0));
        if !self.map.inside(p) { return true; }
        for (c, d) in self.map.disc(p, 2.3) {
            if self.map.is_water(c) || self.map.flood[c] > 0.05 { if self.rng.chance(0.25) { let q = self.map.center(c); self.fx.push(Fx::Steam(q)); } self.map.flood[c] *= 0.2; continue; }
            if d < 1.15 {
                self.map.tree[c] = 0; self.map.grass[c] = 0; self.map.road[c] = 0; self.map.scorch[c] = 255; self.map.fert[c] /= 2;
                if self.map.crop[c] != 0 { self.unplough(c); }
                self.tear_rails(c);
                if self.map.lava[c] < 0.16 { self.add_lava(c, 0.055); }
                let h = self.map.height[c] - 0.014;
                self.set_height(c, h);
                if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { self.damage(b, 0.17); }
                self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
            } else if self.rng.chance(0.18) { self.ignite(c, 1.2); }
        }
        for (s, d) in self.crowd.near(p, 1.9) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 60.0 * (1.2 - d.sqrt() / 1.9), Fate::Peril(Peril::Beam)); } }
        self.burn_ships(p, 1.0, 0.6, Peril::Beam);
        for (s, _) in self.herd.near(p, 1.8) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 60.0; } }
        if *age % 6 == 0 { self.scare(p, 8.0, 60); }
        true
    }

    fn fallout(&mut self, pos: &mut Vec2, vel: &mut Vec2, r: &mut f32, age: &mut u32, power: f32) -> bool {
        *age += 1;
        *vel = vel.lerp(self.wind * 1.2, 0.01);
        *pos += *vel;
        *r += 0.006;
        let k = power * (1.0 - *age as f32 / 1000.0);
        if k <= 0.0 { return false; }
        if *age % 4 == 0 {
            // Rain brings most of it down at once.
            let wet = 1.0 + self.rain_at(*pos) * 5.0;
            for _ in 0..(*r * *r * 0.18 * wet) as usize {
                let q = *pos + self.in_disc(*r);
                if !self.map.inside(q) { continue; }
                let c = self.map.cell(q);
                if !self.map.is_water(c) { let v = &mut self.map.rad[c]; *v = v.saturating_add((k * 9.0) as u8 + 1).min(205); self.map.mark(c, DIRTY_GROUND); }
            }
        }
        true
    }
}
