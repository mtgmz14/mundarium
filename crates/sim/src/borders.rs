//! The land of a town. How far it reaches depends on the way there and not on the distance, so it ends at rivers, cliffs and
//! shores, and where two towns meet the border runs along the line that is equally hard to reach for both. Houses and fields
//! belong to the town that made them wherever they are.
use crate::culture::Culture;
use crate::map::*;
use crate::path::SHALLOW;
use crate::util::*;
use crate::world::World;
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// A step over level, open land.
const STEP: f32 = 64.0;
/// Half the side of the square in which land is looked for, in cells. No town reaches as far as that.
const REACH: i32 = 52;
/// How many times farther than its radius a town looks for land where hills and water take it away on one side.
const SPREAD: f32 = 1.4;
/// Water deeper than this belongs to nobody.
const OFFSHORE: f32 = 1.2;

/// How hard it is to come from a town to every cell around it.
struct Ways { x: i32, y: i32, limit: f32, cost: Vec<u32> }

impl Ways {
    const SIDE: i32 = REACH * 2 + 1;
    fn new(map: &Map, from: Vec2, r: f32) -> Ways {
        let most = r * SPREAD * STEP;
        let start = map.cell(from);
        let (cx, cy) = map.xy(start);
        let mut w = Ways { x: cx - REACH, y: cy - REACH, limit: most, cost: vec![u32::MAX; (Self::SIDE * Self::SIDE) as usize] };
        // Looked at from every side at most, so what a cell asks for is remembered.
        let mut toll = vec![0u32; w.cost.len()];
        let mut heap = BinaryHeap::from([Reverse((0u32, start as u32))]);
        if let Some(i) = w.slot(map, start) { w.cost[i] = 0; }
        while let Some(Reverse((g, c))) = heap.pop() {
            let c = c as usize;
            let Some(i) = w.slot(map, c) else { continue };
            if g > w.cost[i] { continue; }
            let (x, y) = map.xy(c);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let Some(n) = map.idx(x + dx, y + dy) else { continue };
                let Some(j) = w.slot(map, n) else { continue };
                if toll[j] == 0 { toll[j] = Self::toll(map, n); }
                let to = g + if dx != 0 && dy != 0 { toll[j] * 181 / 128 } else { toll[j] };
                if to < w.cost[j] && (to as f32) <= most { w.cost[j] = to; heap.push(Reverse((to, n as u32))); }
            }
        }
        // As much good land as lies in a circle around the town belongs to it, wherever that is.
        let good = |c: usize| map.depth(c) <= SHALLOW && map.slope(c) < 0.9;
        let want = map.disc(from, r).iter().filter(|d| good(d.0)).count();
        let mut near: Vec<u32> = (0..w.cost.len()).filter(|&i| w.cost[i] != u32::MAX && map.idx(w.x + i as i32 % Self::SIDE, w.y + i as i32 / Self::SIDE).is_some_and(good)).map(|i| w.cost[i]).collect();
        if near.len() > want { w.limit = (*near.select_nth_unstable(want).1 as f32).max(r * STEP * 0.5); }
        w
    }
    /// Where nothing stands in the way the border still winds: from stone to stone, from tree to tree.
    fn toll(map: &Map, c: usize) -> u32 {
        let (x, y) = map.xy(c);
        let whim = gnoise(x as f32 / 11.0, y as f32 / 11.0, 771) * 0.62 + gnoise(x as f32 / 4.3, y as f32 / 4.3, 772) * 0.22;
        let steep = (map.slope(c) - 0.30).clamp(0.0, 1.4) * 1.5;
        let depth = map.depth(c);
        let wet = if map.road[c] > 0 || depth <= SHALLOW { 0.0 } else if depth <= OFFSHORE { 1.6 } else { 2.8 };
        (((1.0 + whim).max(0.45) + steep + wet) * STEP) as u32
    }
    fn slot(&self, map: &Map, c: usize) -> Option<usize> {
        let (x, y) = map.xy(c);
        let (x, y) = (x - self.x, y - self.y);
        ((0..Self::SIDE).contains(&x) && (0..Self::SIDE).contains(&y)).then_some((y * Self::SIDE + x) as usize)
    }
    /// The way to a cell as a part of what a town of this size goes at most. More than 1 is out of reach.
    fn part(&self, map: &Map, c: usize) -> f32 { self.slot(map, c).map_or(f32::MAX, |i| self.cost[i] as f32 / self.limit) }
}

impl World {
    /// Redraws which cells belong to the town.
    pub fn claim(&mut self, id: Id) {
        let t = &self.towns[id];
        let n = t.people.len() as f32;
        let r = (6.5 + n.sqrt() * match t.culture { Culture::Tazgar => 1.35, Culture::Yrven => 1.30, _ => 1.12 })
            // Carts, and later rails, bring the harvest in from farther away.
            .min(27.0 + 3.0 * t.epoch.saturating_sub(1) as f32);
        let (pos, slot) = (t.pos, id.slot() as u16);
        self.towns[id].radius = r;
        self.towns[id].claimed = self.tick;
        let own = Ways::new(&self.map, pos, r);
        let mut home = vec![false; own.cost.len()];
        let t = &self.towns[id];
        for b in t.buildings.iter().filter_map(|b| self.buildings.get(*b)) { for (c, _) in self.map.disc(b.pos, 2.3) { if let Some(i) = own.slot(&self.map, c) { home[i] = true; } } }
        for f in t.fields.iter().filter_map(|f| self.fields.get(*f)) { for &c in &f.cells { if let Some(i) = own.slot(&self.map, c as usize) { home[i] = true; } } }
        // Whose house stands on a cell.
        let host = |w: &World, c: usize| w.buildings.at(w.map.occ[c] as usize).map_or(0, |b| b.town.slot() as u16);
        let mut others: BTreeMap<u16, Ways> = BTreeMap::new();
        for y in own.y..own.y + Ways::SIDE {
            for x in own.x..own.x + Ways::SIDE {
                let Some(c) = self.map.idx(x, y) else { continue };
                let o = self.map.owner[c];
                let part = own.part(&self.map, c);
                let mine = own.slot(&self.map, c).is_some_and(|i| home[i]);
                if part > 1.0 && !mine { if o == slot { self.map.owner[c] = 0; self.map.mark(c, DIRTY_GROUND); } continue; }
                if o == slot || !mine && self.map.depth(c) > OFFSHORE { continue; }
                if o != 0 && let Some(u) = self.towns.at(o as usize) {
                    let built = if self.map.occ[c] != 0 { host(self, c) } else { 0 };
                    if built == o { continue; }
                    let ways = others.entry(o).or_insert_with(|| Ways::new(&self.map, u.pos, u.radius));
                    if built != slot && ways.part(&self.map, c) <= part { continue; }
                }
                self.map.owner[c] = slot;
                self.map.mark(c, DIRTY_GROUND);
            }
        }
        self.survey(id);
    }
}
