//! Weather, fire, water, lava, gas, plants and animals.
use crate::chronicle::{Fate, Peril};
use crate::culture::Culture;
use crate::map::*;
use crate::path::{PAVED, PITCH};
use crate::streets;
use crate::model::*;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};

/// Animals drink and wade no deeper than this.
const KNEE: f32 = 0.22;
/// Nor do they rest where the ground is wetter than this.
const SOLE: f32 = crate::path::DAMP;
/// No tree takes root where the ground rises more than this from one cell to the next.
pub(crate) const CRAG: f32 = 1.2;

impl World {
    // ---- weather -----------------------------------------------------------------------------------------

    pub(crate) fn sky_step(&mut self) {
        let years = self.tick as f32 / YEAR as f32;
        let s = self.cfg.map.seed as u32;
        if self.tick % 10 == 0 {
            self.warm = (gnoise(years / 46.0, 3.37, s ^ 0x11) * 1.25).clamp(-1.0, 1.0);
            self.wet = (gnoise(years / 27.0, 9.13, s ^ 0x22) * 1.25).clamp(-1.0, 1.0);
            self.gloom *= 0.9988;
            let a = 0.35 + gnoise(years / 2.5, 5.5, s ^ 0x33) * 1.5;
            self.wind = vec2(m::cos(a), m::sin(a)) * (0.045 + 0.02 * gnoise(years / 1.3, 1.5, s ^ 0x44));
        }
        if self.tick % 40 == 0 {
            let natural = self.clouds.iter().filter(|c| !c.divine).count() as f32;
            let want = 2.0 + self.map.len() as f32 / 38_000.0 * (1.0 + self.wet * 0.45);
            if natural < want && self.rng.chance(0.5) {
                let p = vec2(self.rng.f() * self.map.w as f32, self.rng.f() * self.map.h as f32);
                let c = self.map.cell(p);
                // Dry country sees less rain.
                if self.rng.f() < 0.25 + self.map.moist[c] as f32 / 255.0 * 0.9 && self.parched(p) < 0.2 {
                    let t = self.celsius_now(c);
                    let kind = if t < 0.5 { Sky::Snow } else if t > 11.0 && self.rng.chance(0.24) { Sky::Storm } else { Sky::Rain };
                    let (r, power, life) = (self.rng.range(13.0, 27.0), self.rng.range(0.35, 0.7), self.rng.int(700, 2100) as u32);
                    self.clouds.push(Cloud { kind, pos: p, vel: self.wind, r, power, age: 0, life, divine: false });
                }
            }
        }
        let wind = self.wind;
        for c in &mut self.clouds {
            c.age += 1;
            c.vel = c.vel.lerp(wind * if c.divine { 0.15 } else { 1.0 }, 0.01);
            c.pos += c.vel;
        }
        let (w, h) = (self.map.w as f32, self.map.h as f32);
        self.clouds.retain(|c| c.age < c.life && c.pos.x > -40.0 && c.pos.y > -40.0 && c.pos.x < w + 40.0 && c.pos.y < h + 40.0);
        if self.tick % 10 == 0 { for i in 0..self.clouds.len() { let c = self.clouds[i].clone(); self.rain(&c); } }
    }

    /// Strength of rain over a point, 0 when dry.
    pub fn rain_at(&self, p: Vec2) -> f32 {
        self.clouds.iter().filter(|c| matches!(c.kind, Sky::Rain | Sky::Storm)).map(|c| {
            let d = c.pos.distance(p) / c.r;
            if d < 1.0 { c.power * smooth(1.0, 0.6, d) * smooth(0.0, 60.0, c.age as f32) } else { 0.0 }
        }).fold(0.0, f32::max)
    }

    fn rain(&mut self, c: &Cloud) {
        if c.age < 30 { return; }
        for _ in 0..(c.r * c.r * 0.30) as usize {
            let p = c.pos + self.in_disc(c.r);
            if !self.map.inside(p) { continue; }
            let i = self.map.cell(p);
            match c.kind {
                Sky::Rain | Sky::Storm => {
                    if self.map.rad[i] > 0 {
                        // Rain washes fallout down the slope.
                        let h = self.map.height[i];
                        if let Some(n) = self.map.neighbors4(i).min_by(|&a, &b| self.map.height[a].total_cmp(&self.map.height[b])).filter(|&n| self.map.height[n] < h) {
                            let k = (self.map.rad[i] / 12).max(1);
                            self.map.rad[i] -= k;
                            if !self.map.is_water(n) { self.map.rad[n] = self.map.rad[n].saturating_add(k / 2); }
                        } else { self.map.rad[i] -= 1; }
                        self.map.mark(i, DIRTY_GROUND);
                    }
                    // On slopes the water runs off at once; puddles stand where the land is flat.
                    if c.divine && self.map.slope(i) < 0.35 { self.add_flood(i, 0.030 * c.power); }
                    if self.map.scorch[i] > 0 && self.rng.chance(0.2) { self.map.scorch[i] = self.map.scorch[i].saturating_sub(3); }
                }
                Sky::Ash => {
                    self.map.grass[i] = self.map.grass[i].saturating_sub(12);
                    if !self.map.is_water(i) { self.map.scorch[i] = self.map.scorch[i].max(60).saturating_add(4); self.map.soil[i] = self.map.soil[i].saturating_add(1); }
                    self.map.mark(i, DIRTY_GROUND);
                }
                Sky::Snow => {}
            }
        }
        if c.kind == Sky::Storm && self.rng.chance(if c.divine { 0.55 } else { 0.13 }) {
            let p = c.pos + self.in_disc(c.r * 0.9);
            if self.map.inside(p) { self.lightning(p, c.divine); }
        }
    }
    /// Random offset evenly spread over a disc.
    pub fn in_disc(&mut self, r: f32) -> Vec2 {
        let (a, k) = (self.rng.f() * std::f32::consts::TAU, self.rng.f().sqrt() * r);
        vec2(m::cos(a), m::sin(a)) * k
    }

    pub fn lightning(&mut self, p: Vec2, divine: bool) {
        self.fx.push(Fx::Lightning(p));
        let c = self.map.cell(p);
        for (s, _) in self.crowd.near(p, 1.3) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 85.0, Fate::Peril(Peril::Storm)); } }
        for (s, _) in self.herd.near(p, 1.3) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 90.0; } }
        if let Some(b) = self.buildings.id_at(self.map.occ[c] as usize) { self.damage(b, 0.25); }
        if divine || self.rng.chance(0.4) { self.ignite(c, 1.0); }
        self.burn_ships(p, 1.5, if divine { 1.0 } else { 0.5 }, Peril::Storm);
        if !self.map.is_water(c) { self.map.scorch[c] = self.map.scorch[c].max(120); self.map.mark(c, DIRTY_GROUND); }
    }

    // ---- fire --------------------------------------------------------------------------------------------

    /// How eagerly the cell burns, 0 when it cannot.
    pub fn fuel(&self, c: usize) -> f32 {
        if self.map.depth(c) > 0.05 || self.map.lava[c] > 0.05 { return 0.0; }
        let mut f: f32 = match Tree::from_u8(self.map.tree[c]) { Tree::None => 0.0, Tree::Pine | Tree::Dead => 1.25, Tree::Cactus => 0.15, Tree::Jungle => 0.65, _ => 0.95 };
        if self.map.crop[c] > 60 { f = f.max(0.8); }
        let o = self.map.occ[c] as usize;
        if o != 0 && let Some(b) = self.buildings.at(o) { f = f.max(if b.kind == Kind::Monument { 0.0 } else { [1.1, 0.85, 0.55, 0.45, 0.4][b.epoch as usize & 7] * if b.culture == crate::culture::Culture::Skarn { 0.6 } else { 1.0 } }); }
        f.max(self.map.grass[c] as f32 / 255.0 * if matches!(self.map.biome(c), Biome::Steppe | Biome::Savanna) { 0.72 } else { 0.42 })
    }
    pub fn dryness(&self, c: usize) -> f32 {
        let t = self.celsius_now(c);
        if t < -1.0 { return 0.10; }
        (1.02 - self.map.moist[c] as f32 / 255.0 * 0.92 + (t - 15.0) * 0.014 - self.wet * 0.14 + self.parched(self.map.center(c)) * 0.34).clamp(0.05, 1.35)
    }
    pub fn ignite(&mut self, c: usize, heat: f32) -> bool {
        if self.map.fire[c] != 0 || self.map.scorch[c] > 190 || self.burning.len() > 9000 { return false; }
        let f = self.fuel(c);
        if f <= 0.02 { return false; }
        self.map.fire[c] = (70.0 + 185.0 * (f * heat).min(1.0)) as u8;
        self.burning.push(c as u32);
        let p = self.map.center(c);
        self.fx.push(Fx::Ignite(p));
        if self.rng.chance(0.4) { self.scare(p, 3.5, 40); }
        true
    }

    pub(crate) fn element_step(&mut self) {
        if self.tick % 4 == 0 && !self.burning.is_empty() { self.fire_step(); }
        if !self.flooded.is_empty() {
            // Two short steps a tick: with one the water would stand like a dome before it runs off.
            for _ in 0..2 { self.flood_flow(); }
            if self.tick % 2 == 0 { self.flood_wear(); }
        }
        if self.tick % 3 == 0 && !self.molten.is_empty() { self.lava_step(); }
        if self.tick % 3 == 1 && !self.gassed.is_empty() { self.gas_step(); }
    }

    fn fire_step(&mut self) {
        let list = std::mem::take(&mut self.burning);
        // A great blaze lifts so much hot air that it brings its own rain.
        if self.tick % 40 == 0 && list.len() > 180 && self.rng.chance((list.len() - 180) as f32 / 1500.0) {
            let p = self.map.center(list[self.rng.below(list.len())] as usize);
            if self.rain_at(p) < 0.1 && self.clouds.iter().all(|c| c.pos.distance(p) > c.r) {
                let (r, power, life) = (self.rng.range(12.0, 19.0), self.rng.range(0.45, 0.75), self.rng.int(420, 900) as u32);
                self.clouds.push(Cloud { kind: Sky::Rain, pos: p, vel: self.wind * 0.5, r, power, age: 0, life, divine: false });
            }
        }
        let wind = self.wind.normalize_or_zero() * (self.wind.length() / 0.045).min(1.5);
        let call = self.tick % 20 == 0;
        for c in list {
            let c = c as usize;
            let f = self.map.fire[c];
            if f == 0 { continue; }
            let p = self.map.center(c);
            let rain = self.rain_at(p);
            // Beams burn for longer than grass.
            let o = self.map.occ[c] as usize;
            let pace = if o != 0 { 0.55 } else { 1.0 };
            for n in self.map.neighbors8(c).collect::<Vec<_>>() {
                if self.map.fire[n] != 0 || self.map.scorch[n] > 190 { continue; }
                let dir = (self.map.center(n) - p).normalize();
                // Damp country puts a fire out by itself, dry country feeds it.
                let dry = self.dryness(n);
                let k = 0.135 * pace * self.fuel(n) * dry * dry * (1.0 + 0.85 * wind.dot(dir)).max(0.1) * (0.35 + f as f32 / 255.0) * (1.0 - rain * 1.4).max(0.02);
                if self.rng.chance(k) { self.ignite(n, 1.0); }
            }
            if o != 0 && let Some(b) = self.buildings.id_at(o) {
                self.buildings[b].fire = 1.0;
                self.damage(b, 0.011 * self.fuel(c));
            }
            if self.tick % 8 == 0 {
                for (s, _) in self.crowd.near(p, 0.8) { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 9.0, Fate::Peril(Peril::Fire)); } }
                for (s, _) in self.herd.near(p, 0.8) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 12.0; } }
            }
            if call && self.map.owner[c] != 0 && self.rng.chance(0.30) { self.call_buckets(c); }
            let burn = 6.0 * pace + rain * 90.0 + if self.map.depth(c) > 0.05 { 255.0 } else { 0.0 };
            let left = f as i32 - self.rng.round(burn);
            if left > 0 { self.map.fire[c] = left as u8; self.burning.push(c as u32); } else { self.burn_out(c, rain > 0.05); }
        }
    }
    /// The fire on this cell ends; what it consumed depends on whether it was put out early.
    pub fn burn_out(&mut self, c: usize, doused: bool) {
        self.map.fire[c] = 0;
        let o = self.map.occ[c] as usize;
        if o != 0 && let Some(b) = self.buildings.at_mut(o) { b.fire = 0.0; }
        if doused { self.map.scorch[c] = self.map.scorch[c].max(90); }
        else {
            if self.map.tree[c] != 0 && self.map.tree[c] != Tree::Dead as u8 { if self.map.tree_size[c] > 90 { self.map.tree[c] = Tree::Dead as u8; } else { self.map.tree[c] = 0; } }
            else if self.map.tree[c] == Tree::Dead as u8 { self.map.tree[c] = 0; }
            if self.map.crop[c] != 0 { self.unplough(c); }
            self.map.grass[c] = 0;
            self.map.scorch[c] = self.map.scorch[c].max(210);
            self.map.fert[c] = self.map.fert[c].saturating_add(10);
        }
        self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
    }

    // ---- flood water -------------------------------------------------------------------------------------

    pub fn add_flood(&mut self, c: usize, d: f32) {
        if self.map.is_water(c) || d <= 0.0 { return; }
        if self.map.flood[c] == 0.0 { self.flooded.push(c as u32); }
        self.map.flood[c] += d;
    }
    fn flood_flow(&mut self) {
        let list = std::mem::take(&mut self.flooded);
        let mut moves: Vec<(u32, f32)> = Vec::with_capacity(list.len() * 2);
        for &c in &list {
            let c = c as usize;
            let w = self.map.flood[c];
            if self.map.is_water(c) { self.map.flood[c] = 0.0; continue; }
            let s = self.map.height[c] + w;
            let mut low = [(0usize, 0.0f32); 4];
            let (mut n, mut sum) = (0, 0.0);
            for i in self.map.neighbors4(c) {
                let d = s - self.map.surface(i);
                if d > 0.004 { low[n] = (i, d); n += 1; sum += d; }
            }
            if n > 0 {
                let out = (sum * 0.24).min(w * 0.92);
                for &(i, d) in &low[..n] { moves.push((i as u32, out * d / sum)); }
                moves.push((c as u32, -out));
            }
        }
        let mark = World::flood_mark;
        for (c, d) in moves {
            let c = c as usize;
            let was = mark(self.map.flood[c]);
            if d > 0.0 { self.add_flood(c, d); } else { self.map.flood[c] = (self.map.flood[c] + d).max(0.0); }
            if mark(self.map.flood[c]) != was { self.map.mark(c, DIRTY_SHAPE); }
        }
        for &c in &list { if self.map.flood[c as usize] > 0.0 { self.flooded.push(c); } }
        self.flooded.sort_unstable();
        self.flooded.dedup();
    }
    /// The picture follows in small steps of depth; redrawing the land for every drop would cost more than the flood itself.
    fn flood_mark(v: f32) -> i32 { (v * 25.0) as i32 }
    /// What the water does to the land, and how it dries up.
    fn flood_wear(&mut self) {
        let mark = World::flood_mark;
        let effects = self.tick % 10 == 0;
        let mut keep = std::mem::take(&mut self.flooded);
        keep.retain(|&c| {
            let c = c as usize;
            let deep = self.map.flood[c];
            if deep > 0.42 && self.rng.chance(0.0025) && !self.map.neighbors4(c).any(|i| self.map.surface(i) < self.map.height[c] + deep - 0.004) { self.pool(c); }
            let w = self.map.flood[c] - 0.0011 - self.map.flood[c] * 0.0012;
            if w < 0.012 || self.map.is_water(c) { self.map.flood[c] = 0.0; self.map.mark(c, DIRTY_SHAPE); return false; }
            if mark(w) != mark(self.map.flood[c]) { self.map.mark(c, DIRTY_SHAPE); }
            self.map.flood[c] = w;
            if self.map.fire[c] != 0 && w > 0.05 { self.burn_out(c, true); }
            if effects && w > 0.12 {
                if self.map.crop[c] != 0 { self.unplough(c); }
                if self.map.fert[c] < 235 { self.map.fert[c] += 1; }
                let o = self.map.occ[c] as usize;
                if w > 0.3 && o != 0 && let Some(b) = self.buildings.id_at(o) { let soft = [2.2, 1.3, 0.8, 0.6, 0.5][self.buildings[b].epoch as usize & 7]; if self.buildings[b].kind != Kind::Dock { self.damage(b, 0.030 * w.min(2.0) * soft); } }
                if w > 0.45 {
                    let p = self.map.center(c);
                    for (s, _) in self.crowd.near(p, 0.7) { if let Some(id) = self.people.id_at(s as usize) { if !self.hurt(id, 11.0 * w.min(2.0), Fate::Peril(Peril::Flood)) && self.rng.chance(0.3) { self.flee(id, p, 50); } } }
                    for (s, _) in self.herd.near(p, 0.7) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 9.0 * w.min(2.0); } }
                }
            }
            true
        });
        keep.append(&mut self.flooded);
        self.flooded = keep;
    }
    /// Turns a settled puddle into a lasting lake.
    fn pool(&mut self, c: usize) {
        let level = self.map.height[c] + self.map.flood[c];
        let (mut stack, mut cells) = (vec![c], vec![]);
        let mut seen = std::collections::BTreeSet::new();
        seen.insert(c);
        while let Some(k) = stack.pop() {
            cells.push(k);
            if cells.len() > 1500 { return; }
            let next: Vec<usize> = self.map.neighbors4(k).filter(|&n| self.map.flood[n] > 0.02 && (self.map.height[n] + self.map.flood[n] - level).abs() < 0.07 && !seen.contains(&n)).collect();
            for n in next { seen.insert(n); stack.push(n); }
        }
        if cells.len() < 7 { return; }
        for k in cells {
            self.map.flood[k] = 0.0;
            self.break_building_at(k);
            self.map.height[k] = self.map.height[k].min(level - 0.06);
            self.map.water[k] = level;
            self.map.flow[k] = [0; 2];
            self.after_water(k);
        }
    }

    // ---- lava and gas ------------------------------------------------------------------------------------

    pub fn add_lava(&mut self, c: usize, d: f32) {
        if self.map.lava[c] <= 0.0 { self.molten.push(c as u32); }
        self.map.lava[c] = self.map.lava[c].max(0.0) + d;
    }
    fn lava_step(&mut self) {
        let list = std::mem::take(&mut self.molten);
        let mut changed = vec![];
        for &c in &list {
            let c = c as usize;
            let mut l = self.map.lava[c];
            if l <= 0.0 { continue; }
            let p = self.map.center(c);
            if self.map.depth(c) > 0.04 {
                // Water turns it to stone at once; enough of it makes new land.
                self.map.lava[c] = 0.0;
                self.map.flood[c] = 0.0;
                self.set_height(c, self.map.height[c] + l * 1.1);
                changed.push(c);
                if self.rng.chance(0.5) { self.fx.push(Fx::Steam(p)); }
                continue;
            }
            let s = self.map.height[c] + l;
            for n in self.map.neighbors4(c).collect::<Vec<_>>() {
                let d = s - (self.map.height[n].max(self.map.water[n]) + self.map.lava[n]);
                if d > 0.05 && l > 0.06 { let k = (d * 0.13).min(l * 0.22); l -= k; self.add_lava(n, k); }
                if self.rng.chance(0.10) { self.ignite(n, 1.0); }
            }
            let hard = (0.0035 + l * 0.0035).min(l);
            l -= hard;
            self.map.height[c] = (self.map.height[c] + hard * 0.9).min(52.0);
            self.map.mark_wide(c, DIRTY_SHAPE | DIRTY_GROUND);
            if self.map.tree[c] != 0 || self.map.grass[c] != 0 || self.map.crop[c] != 0 || self.map.road[c] != 0 { if self.map.crop[c] != 0 { self.unplough(c); } self.clear_cell(c); }
            let o = self.map.occ[c] as usize;
            if o != 0 && let Some(b) = self.buildings.id_at(o) { self.damage(b, 0.12); }
            let near = self.crowd.near(p, 0.8);
            let from = if near.is_empty() { Peril::Volcano } else { self.melted_by(p) };
            for (s, _) in near { if let Some(id) = self.people.id_at(s as usize) { self.hurt(id, 34.0, Fate::Peril(from)); } }
            for (s, _) in self.herd.near(p, 0.8) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 40.0; } }
            if l < 0.035 {
                self.map.lava[c] = 0.0;
                self.map.scorch[c] = 230;
                self.map.fert[c] = 20;
                self.map.soil[c] = 235;
                self.map.biome[c] = Biome::Ash as u8;
                changed.push(c);
            } else { self.map.lava[c] = l; self.molten.push(c as u32); }
        }
        self.molten.sort_unstable();
        self.molten.dedup();
        if !changed.is_empty() { self.land_stale = true; self.resettle_water(&changed); }
    }

    pub fn add_gas(&mut self, c: usize, d: f32) {
        if self.map.gas[c] <= 0.0 { self.gassed.push(c as u32); }
        self.map.gas[c] = (self.map.gas[c].max(0.0) + d).min(3.0);
    }
    fn gas_step(&mut self) {
        let list = std::mem::take(&mut self.gassed);
        let mut moves: Vec<(u32, f32)> = Vec::with_capacity(list.len() * 3);
        let wind = self.wind / 0.045;
        for &c in &list {
            let c = c as usize;
            let g = self.map.gas[c];
            let p = self.map.center(c);
            // Heavier than air: it runs into valleys and lies there.
            let top = self.map.surface(c) + g;
            let mut out = 0.0;
            for n in self.map.neighbors4(c) {
                let d = top - (self.map.surface(n) + self.map.gas[n].max(0.0)) + wind.dot(self.map.center(n) - p) * 0.22;
                if d > 0.0 { let k = (d * 0.10).min(g * 0.17); moves.push((n as u32, k)); out += k; }
            }
            moves.push((c as u32, -(out + g * (0.007 + self.rain_at(p) * 0.09) + 0.0008)));
            if g > 0.06 {
                if self.tick % 9 == 1 {
                    for (s, _) in self.crowd.near(p, 0.75) { if let Some(id) = self.people.id_at(s as usize) { if !self.hurt(id, 7.0 + 16.0 * g.min(1.0), Fate::Peril(Peril::Gas)) && self.rng.chance(0.25) { self.flee(id, p, 60); } } }
                    for (s, _) in self.herd.near(p, 0.75) { if let Some(a) = self.beasts.at_mut(s as usize) { a.hp -= 18.0; } }
                }
                if self.rng.chance(0.03) {
                    self.map.grass[c] = self.map.grass[c].saturating_sub(60);
                    if self.map.tree[c] != 0 && self.rng.chance(0.2) { self.map.tree[c] = Tree::Dead as u8; }
                    if self.map.crop[c] != 0 && self.rng.chance(0.3) { self.unplough(c); }
                    self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
                }
            }
        }
        for (c, d) in moves { let c = c as usize; if d > 0.0 { self.add_gas(c, d); } else { self.map.gas[c] = (self.map.gas[c] + d).max(0.0); } }
        self.gassed.extend(&list);
        self.gassed.sort_unstable();
        self.gassed.dedup();
        let gas = &mut self.map.gas;
        self.gassed.retain(|&c| { if gas[c as usize] < 0.012 { gas[c as usize] = 0.0; false } else { true } });
    }

    // ---- plants and soil ---------------------------------------------------------------------------------

    /// Whether a road goes no farther than this.
    fn road_ends(&self, c: usize) -> bool { self.map.neighbors8(c).filter(|&n| self.map.road[n] != 0).count() < 2 }
    /// Visits every cell four times a year, one strip per tick.
    pub(crate) fn ecology_step(&mut self) {
        const PARTS: usize = 150;
        let n = self.map.len();
        let i = self.tick as usize % PARTS;
        let thirst = self.hazards.iter().any(|h| matches!(h, Hazard::Drought { .. }));
        for c in i * n / PARTS..(i + 1) * n / PARTS {
            let mut dirty = 0u8;
            if self.map.rad[c] > 0 {
                let k = self.rng.round(0.05 + self.map.rad[c] as f32 * 0.0125);
                self.map.rad[c] = self.map.rad[c].saturating_sub(k as u8);
                dirty |= DIRTY_GROUND;
            }
            if self.map.is_water(c) {
                if dirty != 0 { self.map.mark(c, dirty); }
                // Fords are forgotten when nobody wades there any more.
                let wear = self.map.wear[c];
                if wear > 0 && self.map.road[c] == 0 { self.map.wear[c] = wear.saturating_sub(self.rng.round(0.6 + wear as f32 * 0.045) as u8); }
                if self.map.road[c] != 0 && crate::bridge::over_water(&self.map, c) && self.rng.chance(0.10) { self.mind_bridge(c); }
                continue;
            }
            let wear = self.map.wear[c];
            if wear > 0 {
                let k = self.rng.round(0.6 + wear as f32 * 0.045) as u8;
                self.map.wear[c] = wear.saturating_sub(k);
                // Paths are lines, not fields of mud: beside a path the grass is trodden, but no second one comes into being.
                if wear > 105 && self.map.road[c] == 0 && self.map.occ[c] == 0 && self.map.rail[c] == 0 && self.map.crop[c] == 0 && self.map.pitch(c) < PITCH && !streets::beaten(&self.map, c) { self.map.road[c] = 1; dirty |= DIRTY_GROUND; }
                if self.map.road[c] == 1 && self.map.wear[c] < 18 && self.rng.chance(0.20) { self.map.road[c] = 0; dirty |= DIRTY_GROUND; }
                if (wear / 16) != (self.map.wear[c] / 16) { dirty |= DIRTY_GROUND; }
            }
            // A road that nobody uses any more breaks somewhere, and grass creeps over it from the break and from its ends. So it
            // goes as a whole instead of lying about in scraps for decades.
            if self.map.road[c] != 0 && wear < 12 {
                let k = if self.road_ends(c) { if wear == 0 { 0.9 } else { 0.3 } } else if wear == 0 { 0.002 } else { 0.0 };
                if k > 0.0 && self.rng.chance(k) { self.map.road[c] = 0; dirty |= DIRTY_GROUND; }
            }
            if self.map.road[c] != 0 && wear > 30 && self.map.neighbors8(c).any(|n| self.map.road[n] == 0 && crate::bridge::over_water(&self.map, n)) && self.rng.chance(0.08) { self.join_banks(c); }
            // Of ways side by side the least used one goes. Slabs that lie alone are carried off.
            if self.map.road[c] != 0 && self.rng.chance(0.4) {
                if streets::needless(&self.map, c) { self.map.road[c] = 0; dirty |= DIRTY_GROUND; }
                else if self.map.road[c] > 1 && !streets::paved_by(&self.map, c, 2) { self.map.road[c] = 1; dirty |= DIRTY_GROUND; }
            }
            // Slabs do not stay on a steep slope, and nothing at all on a rock face.
            if self.map.road[c] != 0 && self.map.depth(c) <= 0.0 && self.map.pitch(c) > if self.map.road[c] > 1 { PAVED + 0.12 } else { PITCH + 0.5 } && self.rng.chance(0.25) { self.map.road[c] -= 1; dirty |= DIRTY_GROUND; }
            if self.map.scorch[c] > 0 {
                let k = if self.map.biome[c] == Biome::Ash as u8 { 1 } else { 5 };
                self.map.scorch[c] = self.map.scorch[c].saturating_sub(k);
                dirty |= DIRTY_GROUND;
            }
            if self.map.biome[c] == Biome::Ash as u8 {
                if self.map.lava[c] <= 0.0 { self.map.fert[c] = self.map.fert[c].saturating_add(2); if self.map.fert[c] >= 60 { self.map.classify(c); dirty |= DIRTY_GROUND; } }
            } else if self.map.crop[c] == 0 && self.map.fert[c] < self.map.soil[c] { self.map.fert[c] += 1; }
            // A river that has moved leaves strips of old fields between its arms. Nobody goes there to plough.
            if self.map.crop[c] != 0 && self.map.shores(c) >= 5 { self.unplough(c); }
            else if self.map.fert[c] > self.map.soil[c] && self.rng.chance(0.3) { self.map.fert[c] -= 1; }
            let t = self.celsius_now(c);
            let blight = self.map.scorch[c] as f32 * 0.8 + self.map.rad[c] as f32;
            if t > 3.0 && self.map.crop[c] == 0 && self.map.occ[c] == 0 {
                let want = (self.map.natural_grass(c) as f32 * (1.0 - blight / 255.0).max(0.0) * (1.0 - self.map.wear[c] as f32 / 300.0) * if thirst { 1.0 - 0.72 * self.parched(self.map.center(c)) } else { 1.0 }) as i32;
                let g = self.map.grass[c] as i32;
                let v = g + ((want - g) as f32 * 0.22) as i32 + (want > g) as i32;
                if (v - g).abs() > 5 { dirty |= DIRTY_GROUND; }
                self.map.grass[c] = v.clamp(0, 255) as u8;
            }
            self.grow_tree(c, t, blight, &mut dirty);
            if dirty != 0 { self.map.mark(c, dirty); }
        }
    }
    fn grow_tree(&mut self, c: usize, t: f32, blight: f32, dirty: &mut u8) {
        let kind = self.map.tree[c];
        if kind == Tree::Dead as u8 {
            let s = self.map.tree_size[c];
            if s < 16 { self.map.tree[c] = 0; self.map.tree_size[c] = 0; *dirty |= DIRTY_TREES; } else { self.map.tree_size[c] = s - 4; }
        } else if kind != 0 {
            if self.map.rad[c] > 90 && self.rng.chance(0.16) || self.rng.chance(0.0011) { self.map.tree[c] = Tree::Dead as u8; *dirty |= DIRTY_TREES; return; }
            // Whoever lives there does not wait until its branches come through the wall.
            if self.map.by_house(c) && self.rng.chance(0.10) { (self.map.tree[c], self.map.tree_size[c]) = (0, 0); *dirty |= DIRTY_TREES; return; }
            // And where the ground has risen into a cliff the roots find no hold.
            if self.map.slope(c) > CRAG + 0.25 && self.rng.chance(0.06) { (self.map.tree[c], self.map.tree_size[c]) = (0, 0); *dirty |= DIRTY_TREES; return; }
            if t < 2.0 { return; }
            let s = self.map.tree_size[c];
            let v = s.saturating_add(self.rng.int(2, 6) as u8);
            if v / 32 != s / 32 { *dirty |= DIRTY_TREES; }
            self.map.tree_size[c] = v;
            // Seeds fall close by and take root where the species belongs.
            if s > 140 && self.rng.chance(0.042) {
                let p = self.map.center(c) + self.in_disc(3.4);
                if self.map.inside(p) { let n = self.map.cell(p); self.sprout(n, 1.0); }
            }
        } else if t > 5.0 && blight < 120.0 && self.rng.chance(0.0009) { self.sprout(c, 1.0); }
    }
    /// Whether a sapling can take root there.
    fn soil(&self, c: usize) -> bool {
        self.map.tree[c] == 0 && self.map.occ[c] == 0 && !self.map.by_house(c) && self.map.road[c] == 0 && self.map.rail[c] == 0 && self.map.crop[c] == 0 && self.map.wear[c] <= 60 && !self.map.is_water(c) && self.map.scorch[c] <= 150 && self.map.flood[c] <= 0.1 && self.map.slope(c) < CRAG
    }
    /// Plants a sapling if the place suits it. `luck` above 1 overrides the natural density.
    pub fn sprout(&mut self, c: usize, luck: f32) -> bool {
        if !self.soil(c) { return false; }
        let (kind, cover) = self.map.natural_tree(c);
        if kind == Tree::None || !self.rng.chance(cover * luck) { return false; }
        self.map.tree[c] = kind as u8;
        self.map.tree_size[c] = 12;
        self.map.mark(c, DIRTY_TREES);
        true
    }
    /// Where a forester of this town would plant: open ground around it, best beside a young wood.
    pub(crate) fn clearing(&mut self, town: Id) -> Option<usize> {
        let (pos, radius) = { let t = &self.towns[town]; (t.pos, t.radius) };
        let mut best: Option<(f32, usize)> = None;
        for _ in 0..18 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let p = pos + vec2(m::cos(a), m::sin(a)) * (radius * self.rng.range(0.75, 1.0) + self.rng.range(0.0, 13.0));
            if !self.map.inside(p) { continue; }
            let c = self.map.cell(p);
            if !self.soil(c) || self.map.rad[c] > 60 || self.map.owner[c] != 0 && self.map.owner[c] as usize != town.slot() || self.map.natural_tree(c).0 == Tree::None || self.map.slope(c) > 0.8 { continue; }
            let near = self.map.disc(p, 3.0).into_iter().filter(|&(n, _)| self.map.tree[n] != 0 && self.map.tree[n] != Tree::Dead as u8).count();
            let v = near.min(9) as f32 - p.distance(pos) * 0.05;
            if best.is_none_or(|b| v > b.0) { best = Some((v, c)); }
        }
        best.map(|b| b.1)
    }
    /// Sets a few saplings around a place, denser than they would come by themselves.
    pub(crate) fn plant_wood(&mut self, at: usize) {
        for (c, _) in self.map.disc(self.map.center(at), 1.8) {
            if !self.soil(c) || !self.rng.chance(0.45) { continue; }
            let kind = self.map.natural_tree(c).0;
            if kind == Tree::None { continue; }
            self.map.tree[c] = kind as u8; self.map.tree_size[c] = 12;
            self.map.mark(c, DIRTY_TREES);
        }
    }

    // ---- animals -----------------------------------------------------------------------------------------

    /// Species at home in a biome.
    fn fauna(b: Biome, k: f32) -> Option<Beast> {
        Some(match b {
            Biome::Forest => if k < 0.62 { Beast::Deer } else if k < 0.86 { Beast::Boar } else if k < 0.95 { Beast::Wolf } else { Beast::Bear },
            Biome::Taiga => if k < 0.68 { Beast::Deer } else if k < 0.88 { Beast::Wolf } else { Beast::Bear },
            Biome::Meadow => if k < 0.55 { Beast::Deer } else if k < 0.9 { Beast::Bison } else { Beast::Wolf },
            Biome::Steppe | Biome::Savanna => if k < 0.66 { Beast::Bison } else if k < 0.88 { Beast::Deer } else { Beast::Wolf },
            Biome::Rock | Biome::Tundra => if k < 0.9 { Beast::Goat } else { Beast::Wolf },
            Biome::Jungle | Biome::Swamp => if k < 0.85 { Beast::Boar } else { Beast::Deer },
            _ => return None,
        })
    }
    pub fn spawn_beast(&mut self, kind: Beast, pos: Vec2, herd: u32, town: Id, young: bool) -> Id {
        let age = if young { 0.0 } else { self.rng.range(1.0, 7.0) };
        let seed = self.rng.next() as u32;
        self.beasts.add(Animal { kind, pos, prev: pos, seen: Vec2::ZERO, dir: Vec2::X, goal: pos, born: self.tick as i64 - (age * YEAR as f32) as i64, food: self.rng.range(0.5, 1.0), hp: 100.0, seed, town, herd, until: self.tick + self.rng.below(60) as u64, run: false, act: Act::Stand })
    }
    pub fn spawn_herd(&mut self, kind: Beast, pos: Vec2, n: usize, town: Id) {
        self.herds += 1;
        for _ in 0..n {
            let p = pos + self.in_disc(2.8);
            let c = self.map.cell(p);
            if self.map.inside(p) && self.map.depth(c) < 0.3 { let h = self.herds; self.spawn_beast(kind, p, h, town, false); }
        }
    }
    pub(crate) fn stock_beasts(&mut self) {
        for _ in 0..self.map.len() / 1500 {
            let c = self.rng.below(self.map.len());
            let k = self.rng.f();
            if let Some(kind) = Self::fauna(self.map.biome(c), k) { let n = if kind.hunter() { self.rng.int(1, 3) } else { self.rng.int(3, 7) }; self.spawn_herd(kind, self.map.center(c), n as usize, Id::NONE); }
        }
    }

    pub(crate) fn beast_step(&mut self) {
        let now = self.tick;
        let mut think = vec![];
        for slot in 1..self.beasts.slots() {
            let Some(a) = self.beasts.at_mut(slot) else { continue };
            a.prev = a.pos;
            if a.hp <= 0.0 { think.push(slot); continue; }
            let d = a.goal - a.pos;
            let l = d.length();
            if l > if self.map.rail[self.map.cell(a.pos)] != 0 { 0.04 } else { 0.25 } {
                let v = a.kind.speed() * if a.run { 1.0 } else { 0.34 };
                let dir = d / l;
                // Dry-shod or over a bridge, and deeper only when they flee. What stands in the water wades out, and whatever is in
                // the deep already swims.
                let wet = |c: usize| if self.map.road[c] != 0 { 0.0 } else { self.map.depth(c) };
                let here = wet(self.map.cell(a.pos));
                let wade = if a.run { 0.55 } else if here > SOLE { KNEE } else { SOLE };
                let most = if here > wade { f32::INFINITY } else { wade };
                let mut way = None;
                // Along the wall of a house, if one stands in the way.
                for turn in [0.0f32, 0.8, -0.8, 1.6, -1.6] {
                    let k = if turn == 0.0 { dir } else { let (s, c) = (m::sin(turn), m::cos(turn)); vec2(dir.x * c - dir.y * s, dir.x * s + dir.y * c) };
                    let p = a.pos + k * v.min(l);
                    let c = self.map.cell(p);
                    if !self.map.inside(p) || wet(c) > most { break; }
                    if self.map.occ[c] == 0 { way = Some((p, k)); break; }
                }
                match way {
                    // On a railway nobody waits long for a better idea.
                    None => { a.goal = a.pos; if self.map.rail[self.map.cell(a.pos)] != 0 { a.until = a.until.min(now + 5); } }
                    Some((p, _)) if self.map.train_comes(a.pos, p) => a.act = Act::Stand,
                    Some((p, k)) => { a.pos = p; a.dir = k; a.act = if a.run { Act::Run } else { Act::Walk }; }
                }
            } else if a.act != Act::Graze { a.act = if a.food < 0.95 && !a.kind.hunter() { Act::Graze } else { Act::Stand }; }
            if now >= a.until { think.push(slot); }
        }
        for s in think {
            self.beast_think(s);
            // Hunger and healing follow the time until the next decision, so a chase costs no more than it lasts.
            if let Some(a) = self.beasts.at_mut(s) {
                let t = a.until.saturating_sub(now).min(90) as f32;
                a.food -= t * if a.kind.hunter() { 0.0011 } else { 0.0030 } * if a.run { 1.5 } else { 1.0 };
                a.hp = (a.hp + t * 0.15).min(100.0);
                if a.food <= 0.0 { a.food = 0.0; a.hp -= t * if a.kind.hunter() { 0.30 } else { 0.62 }; }
            }
        }
        if now % YEAR == 300 {
            let wild = self.beasts.iter().filter(|(_, a)| a.town.none()).count();
            if wild < self.map.len() / 1400 {
                // Wildlife wanders back in from beyond the map.
                for _ in 0..3 { let c = self.rng.below(self.map.len()); let k = self.rng.f() * 0.8; if self.map.owner[c] == 0 && let Some(kind) = Self::fauna(self.map.biome(c), k) { self.spawn_herd(kind, self.map.center(c), 4, Id::NONE); } }
            }
            // Hunters come out of the deep woods where game is plentiful and nobody hunts it.
            let hunters = self.beasts.iter().filter(|(_, a)| a.kind.hunter()).count();
            if hunters < self.map.len() / 12000 && wild > 20 + hunters * 12 && self.rng.chance(0.3) {
                let far = |w: &World, p: Vec2| w.towns.iter().all(|(_, t)| t.pos.distance(p) > 18.0);
                let spot = (0..40).find_map(|_| { let c = self.rng.below(self.map.len()); let p = self.map.center(c); (self.map.tree[c] != 0 && !self.map.is_water(c) && far(self, p) && self.herd.near(p, 24.0).len() > 4).then_some(p) });
                if let Some(p) = spot { let kind = if self.rng.chance(0.25) { Beast::Bear } else { Beast::Wolf }; self.spawn_herd(kind, p, if kind == Beast::Bear { 1 } else { 2 }, Id::NONE); }
            }
        }
    }
    fn beast_think(&mut self, slot: usize) {
        let id = self.beasts.id_at(slot).unwrap();
        let a = &self.beasts[id];
        if a.hp <= 0.0 { self.beasts.remove(id); return; }
        let (kind, pos, town, herd) = (a.kind, a.pos, a.town, a.herd);
        let age = (self.tick as i64 - a.born) as f32 / YEAR as f32;
        let wait = self.rng.int(35, 75) as u64;
        let old = age > 13.0 && self.rng.chance(0.035);
        let c = self.map.cell(pos);
        let a = &mut self.beasts[id];
        a.until = self.tick + wait;
        a.run = false;
        if old { self.beasts.remove(id); return; }
        if kind.hunter() { self.hunter_think(id, pos, herd, age); return; }

        if let Some(&(w, _)) = self.herd.near(pos, 6.5).iter().find(|&&(s, _)| self.beasts.at(s as usize).is_some_and(|b| b.kind.hunter() && b.food < 0.6)) {
            let away = (pos - self.beasts.at(w as usize).unwrap().pos).normalize_or(Vec2::X);
            let away = away + vec2(-away.y, away.x) * self.rng.range(-0.6, 0.6);
            // Along the bank rather than into the river, as long as there is a choice.
            let run = [0.0f32, 0.8, -0.8, 1.5, -1.5, 2.1, -2.1].into_iter().map(|t| { let (s, c) = (m::sin(t), m::cos(t)); vec2(away.x * c - away.y * s, away.x * s + away.y * c) }).find(|&k| self.open_way(pos, pos + k * 4.0)).unwrap_or(away);
            let to = self.flight(pos, pos + run * 11.0);
            let a = &mut self.beasts[id];
            a.goal = to; a.run = true; a.until = self.tick + 28;
            return;
        }
        let g = self.map.grass[c];
        if g > 22 {
            let bite = g.min(if town.some() { 7 } else { 9 });
            self.map.grass[c] -= bite;
            self.beasts[id].food = (self.beasts[id].food + bite as f32 * 0.028).min(1.0);
            if g / 32 != (g - bite) / 32 { self.map.mark(c, DIRTY_GROUND); }
        } else if kind == Beast::Goat && town.some() {
            // Goats of the mountain people live on moss, bark and thistles where nothing else would.
            self.beasts[id].food = (self.beasts[id].food + 0.14).min(1.0);
        }
        // Owned herds stay on the town's pasture and yield milk and wool.
        let home = if town.some() {
            match self.towns.get_mut(town) {
                Some(t) => { let fed = if g > 30 || kind == Beast::Goat { 1.0 } else { 0.35 }; t.milk = (t.milk + 0.030 * wait as f32 * fed).min(400.0); Some((t.pos, t.radius)) }
                None => { self.beasts[id].town = Id::NONE; None }
            }
        } else { None };
        let mut goal = pos;
        if let Some((tp, r)) = home {
            let d = tp.distance(pos);
            goal = if d > r * 0.95 + 3.0 { tp.lerp(pos, 0.6) } else if d < r * 0.45 { pos + (pos - tp).normalize_or(Vec2::X) * 4.0 } else { pos + self.in_disc(4.0) };
        } else {
            let mates: Vec<Vec2> = self.herd.near(pos, 16.0).iter().filter_map(|&(s, _)| self.beasts.at(s as usize)).filter(|b| b.herd == herd).map(|b| b.pos).collect();
            let mid = mates.iter().sum::<Vec2>() / mates.len().max(1) as f32;
            // A herd that has grown too large parts, and the young ones look for a pasture of their own.
            if mates.len() > 8 && age > 1.0 && self.rng.chance(0.10) && self.part_herd(pos, herd) { return; }
            if pos.distance(mid) > 4.5 { goal = mid + self.in_disc(2.0); } else if self.rng.chance(0.75) { goal = pos + self.in_disc(5.0); }
            // Keep a distance from villages.
            if self.map.owner[c] != 0 && let Some(t) = self.towns.at(self.map.owner[c] as usize) { goal = pos + (pos - t.pos).normalize_or(Vec2::X) * 6.0; }
        }
        if g < 45 { let mut best = 0; for _ in 0..7 { let p = pos + self.in_disc(8.0); if self.map.inside(p) { let v = self.map.grass[self.map.cell(p)]; if v > best { best = v; goal = p; } } } }
        self.beasts[id].goal = self.pasture(pos, goal);
        if self.beasts[id].food > 0.7 && age > 1.4 {
            let crowd = self.herd.near(pos, 11.0).len() as f32;
            let (rate, cap) = if town.some() { (0.34, 60.0) } else { (0.62, 15.0) };
            let full = if let Some(t) = self.towns.get(town) { let want = self.herd_goal(town); t.herd as f32 >= want || t.people.is_empty() } else { self.beasts.len() > self.map.len() / 120 };
            if !full && self.rng.chance(rate * wait as f32 / YEAR as f32 * (1.0 - crowd / cap).max(0.0)) { let p = pos + self.in_disc(0.8); let p = if self.open_way(pos, p) { p } else { pos }; self.spawn_beast(kind, p, herd, town, true); if let Some(t) = self.towns.get_mut(town) { t.herd += 1; } }
        }
    }
    /// The place itself, or one near it that is neither on rails or a platform nor in the water: no animal stays there, and one
    /// that does looks for a way out that is not barred by a house. In front of water too deep for them they stop, and whatever
    /// has got into it swims to the nearest shore.
    fn pasture(&self, from: Vec2, p: Vec2) -> Vec2 {
        let on = |p: Vec2| self.map.inside(p) && { let c = self.map.cell(p); self.map.rail[c] != 0 || self.map.road[c] == 0 && self.map.depth(c) > SOLE };
        let near = |at: Vec2, r: f32, swims: bool| {
            let free = |c: usize| self.map.rail[c] == 0 && self.map.occ[c] == 0 && self.map.depth(c) <= SOLE;
            self.map.disc(at, r).into_iter().filter(|x| free(x.0) && (swims || self.open_way(from, self.map.center(x.0)))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))).map(|x| self.map.center(x.0))
        };
        if self.map.depth(self.map.cell(from)) > KNEE { return near(from, 4.6, false).or_else(|| near(from, 16.0, true)).unwrap_or(p); }
        if on(from) { return if !on(p) && self.open_way(from, p) { p } else { near(from, 4.6, false).unwrap_or(p) }; }
        let p = if on(p) { near(p, 4.6, false).unwrap_or(from) } else { p };
        let n = (from.distance(p) / 0.5).ceil().max(1.0) as i32;
        let mut bank = from;
        for i in 1..=n {
            let q = from.lerp(p, i as f32 / n as f32);
            if !self.map.inside(q) || { let c = self.map.cell(q); self.map.road[c] == 0 && self.map.depth(c) > SOLE } { return bank; }
            if !on(q) { bank = q; }
        }
        p
    }
    /// Where a frightened animal ends up that runs there: at the bank, if it gets any distance before it, and otherwise it
    /// splashes through.
    pub(crate) fn flight(&self, from: Vec2, to: Vec2) -> Vec2 {
        let bank = self.pasture(from, to);
        if bank.distance(from) > 2.5 { bank } else { to }
    }
    /// Whether an animal can walk there in a straight line.
    fn open_way(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / 0.5).ceil().max(1.0) as i32;
        let wet = |c: usize| if self.map.road[c] != 0 { 0.0 } else { self.map.depth(c) };
        let most = if wet(self.map.cell(a)) > SOLE { KNEE } else { SOLE };
        (1..=n).all(|i| { let p = a.lerp(b, i as f32 / n as f32); self.map.inside(p) && { let c = self.map.cell(p); wet(c) <= most && self.map.occ[c] == 0 } })
    }
    fn part_herd(&mut self, pos: Vec2, herd: u32) -> bool {
        let mut best = (90.0, Vec2::ZERO);
        for _ in 0..12 {
            let p = pos + self.in_disc(34.0);
            if !self.map.inside(p) || p.distance(pos) < 14.0 { continue; }
            let c = self.map.cell(p);
            let v = self.map.grass[c] as f32 - self.herd.near(p, 11.0).len() as f32 * 30.0;
            if v > best.0 && self.map.owner[c] == 0 && self.open_way(pos, p) { best = (v, p); }
        }
        if best.0 <= 90.0 { return false; }
        self.herds += 1;
        let mut near = self.herd.near(pos, 9.0);
        near.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        let mut gone = 0;
        for (s, _) in near {
            let to = best.1 + self.in_disc(1.8);
            let Some(b) = self.beasts.at_mut(s as usize) else { continue };
            if b.herd != herd || b.kind.hunter() || b.town.some() { continue; }
            (b.herd, b.goal, b.run) = (self.herds, to, false);
            b.until = self.tick + (to.distance(b.pos) / (b.kind.speed() * 0.34)) as u64;
            gone += 1;
            if gone == 4 { break; }
        }
        true
    }
    /// Predators keep away from crowds. They go for whoever is alone when they are hungry, and for whoever stumbles upon them.
    fn stalk(&mut self, id: Id, pos: Vec2, food: f32) -> bool {
        let bear = self.beasts[id].kind == Beast::Bear;
        let hungry = food < if self.season_heat() < -2.0 { 0.30 } else { 0.20 };
        let near = self.crowd.near(pos, if hungry { 8.0 } else { 1.6 });
        if near.is_empty() || (!hungry && !self.rng.chance(if bear { 0.045 } else { 0.02 })) { return false; }
        let Some(&(s, d)) = near.iter().min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0))) else { return false };
        let Some(v) = self.people.id_at(s as usize) else { return false };
        let q = self.people[v].pos;
        if self.crowd.near(q, 3.0).len() > 4 { return false; }
        let a = &mut self.beasts[id];
        a.goal = q; a.run = true; a.until = self.tick + 9; a.act = Act::Run;
        if d > 1.2 { return true; }
        a.act = Act::Fight;
        // Who grows up among herds learns early what to do about wolves.
        let (job, age, herder) = { let p = &self.people[v]; let a = p.age(self.tick); (p.job, a, p.culture == Culture::Tazgar && a > 9.0) };
        // Sated or not, after an encounter like that both sides want to be elsewhere.
        let away = pos + (pos - q).normalize_or(Vec2::X) * 9.0 + self.in_disc(4.0);
        if self.hurt(v, if bear { 58.0 } else if herder { 20.0 } else { 34.0 }, Fate::Beast) { let a = &mut self.beasts[id]; a.food = 0.95; a.goal = away; a.until = self.tick + 90; return true; }
        let fights = match job { Job::Soldier | Job::Hunter => 0.60, _ if herder => 0.55, _ if age > 14.0 => 0.28, _ => 0.0 };
        if self.rng.chance(fights) { let a = &mut self.beasts[id]; a.hp -= if bear { 34.0 } else { 52.0 }; a.goal = away; a.until = self.tick + 60; } else { self.flee(v, pos, 45); }
        true
    }
    fn hunter_think(&mut self, id: Id, pos: Vec2, herd: u32, age: f32) {
        // Bears find roots, berries and fish as well.
        let c = self.map.cell(pos);
        if self.beasts[id].kind == Beast::Bear && self.season_heat() > -5.0 && self.map.neighbors8(c).any(|n| self.map.tree[n] != 0 || self.map.is_water(n)) { let a = &mut self.beasts[id]; a.food = (a.food + 0.05).min(0.8); }
        let food = self.beasts[id].food;
        if self.stalk(id, pos, food) { return; }
        if food < 0.62 {
            let mut prey: Vec<(u32, f32)> = self.herd.near(pos, 17.0).into_iter().filter(|&(s, _)| self.beasts.at(s as usize).is_some_and(|b| !b.kind.hunter() && b.hp > 0.0)).collect();
            prey.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            // What grazes beyond a river is out of reach.
            let dry = |q: Vec2| { let n = (pos.distance(q) / 0.8).ceil().max(1.0) as i32; (1..=n).all(|i| self.map.depth(self.map.cell(pos.lerp(q, i as f32 / n as f32))) <= 0.55) };
            let prey = prey.into_iter().find(|&(s, _)| self.beasts.at(s as usize).is_some_and(|b| dry(b.pos)));
            if let Some((s, d)) = prey {
                let q = self.beasts.at(s as usize).unwrap().pos;
                let seed = self.beasts[id].seed;
                // Prey is dragged off a railway before it is eaten.
                let den = if d < 1.2 { self.pasture(pos, q) } else { q };
                let a = &mut self.beasts[id];
                a.goal = den; a.run = true; a.until = self.tick + 7;
                if d < 1.2 {
                    a.until = self.tick + 60;
                    a.act = Act::Fight;
                    let meat = { let b = self.beasts.at_mut(s as usize).unwrap(); b.hp -= 38.0 + (seed % 30) as f32; b.hp <= 0.0 };
                    if meat {
                        // The pack eats together.
                        self.beasts[id].food = 1.0;
                        for (s, _) in self.herd.near(pos, 8.0) { if let Some(b) = self.beasts.at_mut(s as usize) && b.kind.hunter() && b.herd == herd { b.food = (b.food + 0.45).min(1.0); } }
                        self.fx.push(Fx::Death(q));
                    }
                }
                return;
            }
        }
        // Nothing in sight: follow the nearest tracks, or roam.
        let mut goal = pos + self.in_disc(9.0);
        if food < 0.5 {
            let trail = self.beasts.iter().filter(|(_, b)| !b.kind.hunter() && b.pos.distance_squared(pos) < 70.0 * 70.0).map(|(i, b)| (b.pos.distance_squared(pos), i, b.pos)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if let Some((_, _, q)) = trail { let step = pos + (q - pos).clamp_length_max(8.0); goal = if self.open_way(pos, step) { step } else { pos + self.in_disc(12.0) }; self.beasts[id].run = food < 0.3; }
        }
        self.beasts[id].goal = self.pasture(pos, goal);
        let around = self.herd.near(pos, 26.0);
        let hunters = around.iter().filter(|&&(s, _)| self.beasts.at(s as usize).is_some_and(|b| b.kind.hunter())).count();
        let prey = around.len() - hunters;
        if food > 0.6 && age > 1.6 && hunters < 7 && prey > hunters * 5 && self.rng.chance(0.055) { let k = self.beasts[id].kind; self.spawn_beast(k, pos, herd, Id::NONE, true); }
    }
    /// Livestock belonging to a town.
    pub fn owned(&self, town: Id) -> usize { self.beasts.iter().filter(|(_, a)| a.town == town).count() }
}
