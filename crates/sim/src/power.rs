//! What the player can do to the world. Every power is a different mechanism, not a different colour.
use crate::chronicle::{Fact, Peril};
use crate::culture::Culture;
use crate::map::*;
use crate::model::*;
use crate::nature::CRAG;
use crate::util::*;
use crate::world::{TORN, World};
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Land that is raised lies no steeper than this, in height per cell.
const SCREE: f32 = 1.05;
/// While the ground is moving a house comes apart sooner than on a slope that has come to rest.
const SPLIT: f32 = 1.3;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Power {
    Raise, Lower, Smooth, Spring,
    Halmar, Tazgar, Yrven, Skarn, Forest, Herd, Pack,
    Heal, Harvest, Inspire, Reconcile, Cleanse,
    Discord, Barren, Plague,
    Rain, Storm, Lightning, Fire, Flood, Tornado, Quake, Volcano, Meteor,
    Bomb, Atom, Lance, Mist,
    // Saves and tests know the numbers, so newer powers go to the end.
    Drought,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group { Land, Life, Favour, Curse, Element, Weapon }

/// Why nothing happened; the interface tells the player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal { Water, NeedsLand, Crowded, Nobody, NoWay, Enough, /** Fire that will not last in the rain, in the snow, or on bare ground. */ Rain, Snow, Bare }

impl Power {
    pub const ALL: [Power; 33] = [
        Power::Raise, Power::Lower, Power::Smooth, Power::Spring, Power::Halmar, Power::Tazgar, Power::Yrven, Power::Skarn, Power::Forest, Power::Herd, Power::Pack,
        Power::Heal, Power::Harvest, Power::Inspire, Power::Reconcile, Power::Cleanse, Power::Discord, Power::Barren, Power::Plague, Power::Drought,
        Power::Rain, Power::Storm, Power::Lightning, Power::Fire, Power::Flood, Power::Tornado, Power::Quake, Power::Volcano, Power::Meteor, Power::Bomb, Power::Atom, Power::Lance, Power::Mist,
    ];
    pub fn group(self) -> Group {
        match self as u8 { 0..=3 => Group::Land, 4..=10 => Group::Life, 11..=15 => Group::Favour, 16..=18 | 32 => Group::Curse, 19..=27 => Group::Element, _ => Group::Weapon }
    }
    /// Keeps working while the button is held.
    pub fn brush(self) -> bool { matches!(self, Power::Raise | Power::Lower | Power::Smooth | Power::Forest | Power::Cleanse | Power::Barren | Power::Fire | Power::Flood | Power::Mist) }
    /// Aimed by dragging from the start towards a direction.
    pub fn aimed(self) -> bool { matches!(self, Power::Tornado | Power::Quake | Power::Lance) }
    /// Radius shown under the cursor for the three sizes.
    pub fn radius(self, size: u8) -> f32 {
        let r: [f32; 3] = match self {
            Power::Raise | Power::Lower | Power::Smooth => [2.2, 4.2, 8.0],
            Power::Spring => [1.0, 1.4, 1.9],
            Power::Halmar | Power::Tazgar | Power::Yrven | Power::Skarn => [2.5, 3.2, 4.0],
            Power::Forest | Power::Cleanse | Power::Barren => [3.0, 5.5, 10.0],
            Power::Herd | Power::Pack => [2.0, 2.8, 3.6],
            Power::Heal | Power::Harvest | Power::Inspire | Power::Reconcile | Power::Discord | Power::Plague => [6.0, 12.0, 24.0],
            Power::Rain | Power::Storm => [11.0, 18.0, 28.0],
            Power::Drought => [13.0, 19.0, 27.0],
            Power::Lightning => [1.2, 1.2, 1.2],
            Power::Fire => [1.2, 2.4, 4.2],
            Power::Flood => [3.0, 5.5, 9.0],
            Power::Tornado => [2.3, 3.6, 5.4],
            Power::Quake => [22.0, 33.0, 46.0],
            Power::Volcano => [7.6, 11.0, 15.0],
            Power::Meteor => [2.6, 4.6, 8.0],
            Power::Bomb => [4.5, 7.0, 10.0],
            Power::Atom => [15.0, 22.0, 32.0],
            Power::Lance => [2.0, 2.0, 2.0],
            Power::Mist => [3.0, 5.5, 9.0],
        };
        r[size.min(2) as usize]
    }
}

impl World {
    /// The sign of a power that is held down: at once, then about once a second.
    fn sign(&mut self, f: Fx) { if self.signed.is_none_or(|t| self.tick >= t + 9) { self.signed = Some(self.tick); self.fx.push(f); } }

    /// Uses a power at a point. `to` is the end of the drag for aimed powers.
    pub fn cast(&mut self, power: Power, pos: Vec2, to: Vec2, size: u8) -> Result<(), Refusal> {
        if !self.map.inside(pos) { return Err(Refusal::NoWay); }
        let r = power.radius(size);
        let k = size.min(2) as f32 / 2.0;
        let c = self.map.cell(pos);
        let wet = self.map.depth(c) > 0.25;
        match power {
            Power::Raise | Power::Lower | Power::Smooth => self.shape(power, pos, r),
            Power::Spring => {
                if self.map.is_water(c) { return Err(Refusal::NeedsLand); }
                if !self.dig_river(c, 260.0 + 700.0 * k) { return Err(Refusal::NoWay); }
                self.fx.push(Fx::Splash(pos, 1.6));
            }
            Power::Halmar | Power::Tazgar | Power::Yrven | Power::Skarn => {
                if wet { return Err(Refusal::Water); }
                if self.map.owner[c] != 0 || self.towns.iter().any(|(_, t)| t.pos.distance(pos) < 13.0) { return Err(Refusal::Crowded); }
                let culture = Culture::from_u8(power as u8 - Power::Halmar as u8);
                self.found_tribe(culture, pos, 12 + size as usize * 6, true);
                self.gone[culture as usize] = false;
                self.fx.push(Fx::Bless(pos, r, 0));
            }
            Power::Forest => self.plant(pos, r),
            Power::Herd | Power::Pack => {
                if wet { return Err(Refusal::Water); }
                if self.beasts.len() > self.map.len() / 60 { return Err(Refusal::Enough); }
                let kind = match (power, self.map.biome(c)) {
                    (Power::Pack, Biome::Forest | Biome::Taiga | Biome::Rock) if self.rng.chance(0.3) => Beast::Bear,
                    (Power::Pack, _) => Beast::Wolf,
                    (_, Biome::Steppe | Biome::Savanna | Biome::Desert) => Beast::Bison,
                    (_, Biome::Rock | Biome::Tundra | Biome::Snow | Biome::Ash) => Beast::Goat,
                    (_, Biome::Jungle | Biome::Swamp) => Beast::Boar,
                    _ => Beast::Deer,
                };
                let n = if kind.hunter() { 2 + size as usize * 2 } else { 6 + size as usize * 5 };
                self.spawn_herd(kind, pos, n, Id::NONE);
                // A pack called up by a god comes hungry.
                if kind.hunter() { let herd = self.herds; for (_, b) in self.beasts.iter_mut() { if b.herd == herd { b.food = 0.40; } } }
                self.fx.push(Fx::Bless(pos, r, 1));
            }
            Power::Heal => {
                let folk = self.folk(pos, r);
                if folk.is_empty() { return Err(Refusal::Nobody); }
                let until = self.tick + YEAR * 12;
                for id in folk { let p = &mut self.people[id]; p.hp = 100.0; p.hunger = 0.0; p.dose = 0.0; if p.sick > 0 { p.sick = 0; p.story.push(((self.tick / YEAR) as u32, Life::Healed)); } p.immune_until = until; p.mood = (p.mood + 0.3).min(1.0); }
                self.grace(pos, r, 0.30, true);
                self.fx.push(Fx::Bless(pos, r, 2));
            }
            Power::Harvest => {
                let towns = self.towns_in(pos, r);
                if towns.is_empty() { return Err(Refusal::Nobody); }
                for t in towns {
                    self.towns[t].blessed = self.tick + YEAR * 4;
                    let fields = self.towns[t].fields.clone();
                    for f in fields { if let Some(f) = self.fields.get_mut(f) && !f.cells.is_empty() { f.sown = true; f.grown = f.grown.max(0.9); for &c in &f.cells { let v = &mut self.map.fert[c as usize]; *v = v.saturating_add(40); } } }
                    for f in self.towns[t].fields.clone() { self.paint_field(f); }
                }
                self.grace(pos, r, 0.25, true);
                self.fx.push(Fx::Bless(pos, r, 3));
            }
            Power::Inspire => {
                let towns = self.towns_in(pos, r);
                if towns.is_empty() { return Err(Refusal::Nobody); }
                for t in towns { self.towns[t].inspired = self.tick + YEAR * 9; let now = self.tick; let best = self.towns[t].people.iter().copied().filter(|&p| self.people.get(p).is_some_and(|p| (15.0..60.0).contains(&p.age(now)) && p.party.none())).max_by_key(|&p| (self.people[p].is(tr::CLEVER), self.people[p].is(tr::CURIOUS), p)); if let Some(p) = best { self.genius(p); } }
                self.grace(pos, r, 0.10, false);
                self.fx.push(Fx::Bless(pos, r, 4));
            }
            Power::Reconcile => {
                let towns = self.towns_in(pos, r);
                if towns.is_empty() { return Err(Refusal::Nobody); }
                let mut states: Vec<Id> = towns.iter().map(|&t| self.towns[t].state).collect();
                states.sort_unstable(); states.dedup();
                for t in towns { let t = &mut self.towns[t]; t.unrest = 0.0; t.discord = 0; }
                for &s in &states {
                    let over: Vec<War> = self.wars.iter().filter(|w| w.a == s || w.b == s).cloned().collect();
                    self.wars.retain(|w| w.a != s && w.b != s);
                    for w in over { self.make_peace(&w); }
                    let others: Vec<Id> = self.states[s].relations.iter().map(|r| r.with).collect();
                    for o in others { for (a, b) in [(s, o), (o, s)] { if let Some(r) = self.relation(a, b) { r.goodwill = (r.goodwill + 22.0).min(45.0); for m in &mut r.memory { m.1 *= 0.4; } } } }
                    self.states[s].weariness = 0.0;
                }
                self.fx.push(Fx::Bless(pos, r, 5));
            }
            Power::Cleanse => self.cleanse(pos, r),
            Power::Discord => {
                let towns = self.towns_in(pos, r);
                if towns.is_empty() { return Err(Refusal::Nobody); }
                for &t in &towns {
                    self.towns[t].discord = self.tick + YEAR * 5;
                    self.towns[t].unrest = (self.towns[t].unrest + 0.25).min(1.0);
                    let s = self.towns[t].state;
                    let others: Vec<Id> = self.states[s].relations.iter().filter(|r| r.border > 0.0).map(|r| r.with).collect();
                    for o in others { self.remember(s, o, crate::chronicle::Cause::Discord, -20.0); self.remember(o, s, crate::chronicle::Cause::Discord, -16.0); }
                }
                self.fx.push(Fx::Curse(pos, r, 0));
            }
            Power::Barren => {
                for (c, d) in self.map.disc(pos, r) {
                    if self.map.is_water(c) || !self.rng.chance(0.5 * smooth(r, r * 0.5, d)) { continue; }
                    self.map.fert[c] = (self.map.fert[c] as f32 * 0.72) as u8; self.map.grass[c] = (self.map.grass[c] as f32 * 0.5) as u8;
                    if self.map.crop[c] != 0 && self.map.fert[c] < 30 { self.unplough(c); }
                    if self.map.tree[c] != 0 && self.rng.chance(0.06) { self.map.tree[c] = Tree::Dead as u8; }
                    self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
                }
                self.sign(Fx::Curse(pos, r, 1));
            }
            Power::Plague => {
                let folk = self.folk(pos, r);
                if folk.is_empty() { return Err(Refusal::Nobody); }
                self.start_plague(pos, true);
                for id in folk { if self.rng.chance(0.35 + 0.2 * k) { self.people[id].immune_until = 0; self.infect(id); } }
                self.fx.push(Fx::Curse(pos, r, 2));
            }
            Power::Drought => {
                if self.map.is_water(c) { return Err(Refusal::NeedsLand); }
                // Where the sky is closed already it stays closed for longer.
                let there = self.hazards.iter_mut().find_map(|h| match h { Hazard::Drought { pos: p, r: q, left, rained, .. } if p.distance(pos) < *q * 0.75 => Some((left, rained)), _ => None });
                if let Some((left, rained)) = there {
                    if *left > YEAR as f32 * 3.0 { return Err(Refusal::Enough); }
                    *left += YEAR as f32; *rained = 0.0;
                } else {
                    if self.hazards.iter().filter(|h| matches!(h, Hazard::Drought { .. })).count() >= 6 { return Err(Refusal::Enough); }
                    self.start_drought(pos, r, YEAR as f32 * (1.3 + 0.9 * k));
                }
                // The clouds go at once and the grass begins to turn before anybody looks away.
                for q in &mut self.clouds { if q.kind != Sky::Ash && q.pos.distance(pos) < r + q.r * 0.5 { q.life = q.life.min(q.age + 45); } }
                for (c, d) in self.map.disc(pos, r) {
                    if self.map.is_water(c) { continue; }
                    let g = self.map.grass[c];
                    self.map.grass[c] = (g as f32 * (1.0 - 0.55 * smooth(r, r * 0.6, d))) as u8;
                    if g > 26 { self.map.mark(c, DIRTY_GROUND); }
                }
                self.fx.push(Fx::Curse(pos, r, 3));
            }
            Power::Rain | Power::Storm => {
                if self.clouds.iter().filter(|c| c.divine).count() > 24 { return Err(Refusal::Enough); }
                let t = self.celsius_now(c);
                let kind = if power == Power::Storm { Sky::Storm } else if t < -2.0 { Sky::Snow } else { Sky::Rain };
                self.clouds.push(Cloud { kind, pos, vel: self.wind * 0.12, r, power: if power == Power::Storm { 0.9 } else { 1.0 }, age: 0, life: 520 + size as u32 * 160, divine: true });
            }
            Power::Lightning => self.lightning(pos, true),
            Power::Fire => {
                let mut cells = self.map.disc(pos, r);
                if cells.is_empty() { cells.push((c, 0.0)); }
                let mut caught: Vec<Id> = vec![];
                for &(c, _) in &cells { if self.rng.chance(0.6) && self.ignite(c, 1.2) { caught.extend(self.buildings.id_at(self.map.occ[c] as usize)); } }
                caught.sort_unstable();
                caught.dedup();
                // This is no spark from a hearth: a house it falls on stands in flames from wall to wall, and is mostly lost before
                // anybody comes running with a bucket. Whoever holds on does not strike it anew.
                for b in caught {
                    let Some(h) = self.buildings.get(b).filter(|b| b.fire <= 0.0 && b.ruin == 0) else { continue };
                    let cells = self.footprint(h.kind, h.pos);
                    let burns = self.fuel(cells[0]);
                    for c in cells { self.ignite(c, 1.2); }
                    self.buildings[b].fire = 1.0;
                    self.damage(b, 0.70 * burns);
                }
                // It may catch all the same, but whoever lit it should know why it goes out so soon.
                if cells.iter().all(|&(c, _)| self.map.is_water(c)) { return Err(Refusal::Water); }
                if self.rain_at(pos) > 0.12 { return Err(Refusal::Rain); }
                if self.celsius_now(c) < -1.0 { return Err(Refusal::Snow); }
                if cells.iter().all(|&(c, _)| self.map.fire[c] == 0 && self.fuel(c) <= 0.02) { return Err(Refusal::Bare); }
            }
            // One touch brings a wave as high as a door, or a roof if it is a great one; whoever holds on feeds it.
            Power::Flood => {
                let wave = [0.65, 0.92, 1.0][size.min(2) as usize];
                let long = [52, 80, 90][size.min(2) as usize];
                let there = self.hazards.iter_mut().find_map(|h| match h { Hazard::Surge { pos: p, r: q, left } if p.distance(pos) < r * 0.6 && (*q - r).abs() < 0.1 => Some(left), _ => None });
                if let Some(left) = there { *left = long; } else { self.hazards.push(Hazard::Surge { pos, r, left: long }); }
                for (c, d) in self.map.disc(pos, r) { let first = self.map.flood[c] < 0.08; self.add_flood(c, if first { wave } else { 0.10 } * smooth(r, r * 0.4, d)); }
                self.sign(Fx::Splash(pos, 1.0));
            }
            Power::Tornado => self.start_tornado(pos, if to.distance(pos) > 1.0 { to - pos } else { self.wind }, k),
            Power::Quake => { let a = if to.distance(pos) > 1.0 { to - pos } else { self.in_disc(1.0) }; self.start_quake(pos, a, 0.35 + 0.49 * size as f32); }
            Power::Volcano => {
                if self.hazards.iter().filter(|h| matches!(h, Hazard::Volcano { .. })).count() >= 8 { return Err(Refusal::Enough); }
                if self.hazards.iter().any(|h| matches!(h, Hazard::Volcano { pos: p, .. } if p.distance(pos) < 14.0)) { return Err(Refusal::Crowded); }
                self.start_volcano(pos, 0.25 + 0.58 * size as f32);
            }
            Power::Meteor => self.hazards.push(Hazard::Meteor { pos, r, fuse: 26 }),
            Power::Bomb => self.hazards.push(Hazard::Bomb { pos, fuse: 16, atom: false, r }),
            Power::Atom => self.hazards.push(Hazard::Bomb { pos, fuse: 34, atom: true, r }),
            Power::Lance => { let to = if to.distance(pos) > 1.0 { pos + (to - pos).clamp_length_max(46.0) } else { pos + Vec2::new(0.0, 8.0) }; self.hazards.push(Hazard::Beam { pos, to, age: 0, dead: Toll::default() }); }
            // The first puff can be seen by itself; whoever holds on thickens it little by little.
            Power::Mist => for (c, d) in self.map.disc(pos, r) { let first = self.map.gas[c] < 0.1; self.add_gas(c, if first { 1.15 } else { 0.16 } * smooth(r, r * 0.4, d)); },
        }
        Ok(())
    }

    fn folk(&self, pos: Vec2, r: f32) -> Vec<Id> { let mut v: Vec<Id> = self.people.iter().filter(|(_, p)| p.pos.distance_squared(pos) < r * r).map(|x| x.0).collect(); v.sort_unstable(); v }
    fn towns_in(&self, pos: Vec2, r: f32) -> Vec<Id> { self.towns.iter().filter(|(_, t)| t.pos.distance(pos) < r + t.radius * 0.5).map(|x| x.0).collect() }
    /// Gratitude of the towns that saw a miracle.
    fn grace(&mut self, pos: Vec2, r: f32, v: f32, tell: bool) {
        for t in self.towns_in(pos, r) {
            let old = self.towns[t].awe;
            self.towns[t].awe = (old + v).min(1.0);
            self.towns[t].dread *= 0.6;
            if tell && old < 0.08 { let (p, s, town) = (self.towns[t].pos, self.towns[t].state, self.town_name(t)); self.note(p, 1, s, Fact::Miracle { town }); }
        }
    }

    fn shape(&mut self, power: Power, pos: Vec2, r: f32) {
        self.shaped = self.tick;
        let disc = self.map.disc(pos, r);
        let mean = disc.iter().map(|&(c, _)| self.map.height[c]).sum::<f32>() / disc.len().max(1) as f32;
        let mut moved = Vec::with_capacity(disc.len());
        // As high as a mountain can be whose foot is so broad. Whoever wants a higher one begins with a greater one, or moves on.
        let broad = r * 2.0 + 6.0;
        let cone = { let rim: Vec<f32> = self.map.disc(pos, broad + 1.5).iter().filter(|x| x.1 > broad).map(|x| self.map.height[x.0]).collect(); let foot = (rim.iter().sum::<f32>() / rim.len().max(1) as f32).max(-1.5); move |p: Vec2| foot + SCREE * (broad - p.distance(pos)) };
        let mut lift: std::collections::BTreeMap<usize, f32> = Default::default();
        for (c, d) in disc {
            let f = smooth(r, r * 0.15, d);
            let h = self.map.height[c];
            let p = self.map.center(c);
            // A little roughness, so that new land looks grown rather than poured.
            let rough = 1.0 + 0.45 * gnoise(p.x * 0.42, p.y * 0.42, 31);
            let to = match power {
                Power::Raise => (h + 0.34 * f * rough).min(cone(p)).max(h),
                Power::Lower => h - 0.34 * f * rough,
                _ => { let near = self.map.neighbors8(c).map(|n| self.map.height[n]).sum::<f32>() / self.map.neighbors8(c).count().max(1) as f32; h + ((near * 0.6 + mean * 0.4) - h) * 0.22 * f }
            };
            if (to - h).abs() < 0.0005 { continue; }
            self.set_height(c, to);
            lift.insert(c, to - h);
            moved.push(c);
        }
        if power == Power::Raise { self.settle_slopes(&mut lift, cone); moved = lift.into_keys().collect(); }
        self.resettle_water(&moved);
        let mut built: Vec<u32> = moved.iter().map(|&c| self.map.occ[c]).filter(|&o| o != 0).collect();
        built.sort_unstable(); built.dedup();
        for b in built { if let Some(b) = self.buildings.id_at(b as usize) { self.undermine(b, 0.10, if power == Power::Smooth { TORN } else { SPLIT }); } }
        for &c in &moved {
            if !self.map.is_water(c) && self.map.biome[c] != Biome::Ash as u8 { let old = self.map.biome[c]; self.map.classify(c); if old != self.map.biome[c] { self.map.soil[c] = self.map.soil[c].max(70); self.map.fert[c] = self.map.fert[c].max(60); } }
        }
    }
    /// New land slides down where it has become too steep, so that a mountain grows at its foot as well and not into a needle.
    /// What lies below hardly rises by more than what lies above it, so a cliff that was there before gives way only little by
    /// little. `lift` tells how much every cell has been raised, and `most_at` how
    /// high the mountain may be there.
    fn settle_slopes(&mut self, lift: &mut std::collections::BTreeMap<usize, f32>, most_at: impl Fn(Vec2) -> f32) {
        let top = lift.values().copied().fold(0.0, f32::max) * 1.25;
        let mut open: std::collections::VecDeque<usize> = lift.keys().copied().collect();
        while let Some(c) = open.pop_front() {
            let (h, most) = (self.map.height[c], (lift[&c] * 1.5).min(top));
            let near: Vec<usize> = self.map.neighbors8(c).collect();
            for n in near {
                let far = self.map.center(n).distance(self.map.center(c));
                let more = (h - self.map.height[n] - SCREE * far).min(most - lift.get(&n).copied().unwrap_or(0.0)).min(most_at(self.map.center(n)) - self.map.height[n]);
                if more < 0.01 { continue; }
                self.set_height(n, self.map.height[n] + more);
                *lift.entry(n).or_insert(0.0) += more;
                open.push_back(n);
            }
        }
    }
    fn plant(&mut self, pos: Vec2, r: f32) {
        for (c, d) in self.map.disc(pos, r) {
            if self.map.is_water(c) { continue; }
            if self.rng.chance(0.25) { self.map.moist[c] = self.map.moist[c].saturating_add(2).min(190); self.map.grass[c] = self.map.grass[c].saturating_add(12).min(230); self.map.scorch[c] = self.map.scorch[c].saturating_sub(12); self.map.mark(c, DIRTY_GROUND); }
            if self.rng.chance(0.09 * smooth(r, r * 0.4, d)) {
                self.map.classify(c);
                if !self.sprout(c, 3.0) && self.map.tree[c] == 0 && self.map.occ[c] == 0 && self.map.road[c] < 2 && self.map.crop[c] == 0 && self.map.wear[c] < 90 && self.map.scorch[c] < 150 && self.map.depth(c) <= 0.0 && self.map.slope(c) < CRAG {
                    // Where no forest would come by itself, the hardiest local kind takes root.
                    let t = self.map.celsius(c);
                    let k = if t > 24.0 { if self.map.moist[c] > 90 { Tree::Palm } else { Tree::Acacia } } else if t > 7.0 { Tree::Oak } else if t > -7.0 { Tree::Pine } else { continue };
                    self.map.tree[c] = k as u8; self.map.tree_size[c] = 12; self.map.mark(c, DIRTY_TREES);
                }
                if self.map.tree[c] != 0 && self.map.tree[c] != Tree::Dead as u8 { self.map.tree_size[c] = self.map.tree_size[c].max(70); }
            }
        }
        self.sign(Fx::Bless(pos, r, 6));
    }
    fn cleanse(&mut self, pos: Vec2, r: f32) {
        for (c, d) in self.map.disc(pos, r) {
            let k = smooth(r, r * 0.4, d);
            self.map.rad[c] = (self.map.rad[c] as f32 * (1.0 - 0.45 * k)) as u8;
            self.map.gas[c] *= 1.0 - 0.6 * k;
            self.map.flood[c] *= 1.0 - 0.5 * k;
            self.map.scorch[c] = (self.map.scorch[c] as f32 * (1.0 - 0.3 * k)) as u8;
            if self.map.fire[c] > 0 && k > 0.2 { self.burn_out(c, true); }
            if self.map.lava[c] > 0.0 && k > 0.3 { self.map.lava[c] *= 0.6; }
            if self.map.biome[c] == Biome::Ash as u8 && self.map.lava[c] <= 0.0 && k > 0.3 { self.map.fert[c] = self.map.fert[c].max(70); self.map.classify(c); }
            if self.map.tree[c] == Tree::Dead as u8 && self.rng.chance(0.2) { self.map.tree[c] = 0; }
            if !self.map.is_water(c) { self.map.grass[c] = self.map.grass[c].saturating_add((14.0 * k) as u8).min(self.map.natural_grass(c).max(self.map.grass[c])); }
            self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
        }
        for id in self.folk(pos, r) { self.people[id].dose *= 0.7; }
        for t in self.towns_in(pos, r * 0.6) { let t = &mut self.towns[t]; if t.scar == Some(Peril::Radiation) || t.scar == Some(Peril::Atom) { t.dread *= 0.9; } }
        self.sign(Fx::Bless(pos, r, 7));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapCfg;
    use crate::world::WorldCfg;
    fn bare(seed: u64) -> World { World::new(WorldCfg { map: MapCfg { seed, size: 192, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() }) }
    /// However long somebody holds on, a mountain out of the sea has a foot as well as a summit, and a wood can stand on it.
    #[test]
    fn a_new_mountain_is_no_needle() {
        let mut w = bare(3);
        let deep = (0..w.map.len()).filter(|&c| { let p = w.map.center(c); p.x > 40.0 && p.y > 40.0 && p.x < 152.0 && p.y < 152.0 }).max_by(|&a, &b| w.map.depth(a).total_cmp(&w.map.depth(b))).unwrap();
        let p = w.map.center(deep);
        let before = w.map.height.clone();
        for _ in 0..90 { w.cast(Power::Raise, p, p, 1).unwrap(); w.tick(); w.fx.clear(); }
        let made: Vec<usize> = (0..w.map.len()).filter(|&c| w.map.height[c] > before[c] + 1.0).collect();
        let top = made.iter().map(|&c| w.map.surface(c)).fold(f32::MIN, f32::max);
        let steep = made.iter().filter(|&&c| !w.map.is_water(c)).map(|&c| w.map.slope(c)).fold(0.0, f32::max);
        let land = made.iter().filter(|&&c| !w.map.is_water(c)).count();
        println!("{} cells raised, {land} of them land, {top:.1} high, {steep:.2} steep", made.len());
        assert!(top > 6.0 && land > 150, "{top} high, {land} cells of land");
        assert!(steep < 1.25, "{steep} per cell");
        for _ in 0..60 { w.cast(Power::Forest, p, p, 2).unwrap(); w.tick(); w.fx.clear(); }
        let trees = made.iter().filter(|&&c| w.map.tree[c] != 0).count();
        let hanging = made.iter().filter(|&&c| w.map.tree[c] != 0 && w.map.slope(c) > CRAG).count();
        println!("{trees} trees, {hanging} of them on a cliff");
        assert!(trees > 40 && hanging == 0);
    }
    /// A cliff that has always been there does not slide down because somebody raises the land above it.
    #[test]
    fn old_cliffs_stay() {
        let mut w = bare(5);
        for y in 60..130 { for x in 60..130 { let c = w.map.idx(x, y).unwrap(); w.map.height[c] = if x < 95 { 9.0 } else { 3.0 }; w.map.water[c] = NO_WATER; } }
        let p = Vec2::new(91.0, 95.0);
        w.cast(Power::Raise, p, p, 1).unwrap();
        let (up, down) = (w.map.idx(94, 95).unwrap(), w.map.idx(95, 95).unwrap());
        let (a, b) = (w.map.height[up] - 9.0, w.map.height[down] - 3.0);
        assert!(a > 0.02 && b < 0.10 && w.map.height[up] - w.map.height[down] > 5.9, "{a} above, {b} below");
    }
}
