//! Bridges: which of them lead over a water, how a broken one is led on to the other bank, and what becomes of planks that
//! lead nowhere.
use crate::map::*;
use crate::model::Good;
use crate::path::Way;
use crate::world::World;
use std::collections::VecDeque;

/// Nobody drives piles into deeper water than this.
pub const PILES: f32 = 1.9;
/// Longest way over the water, in cells.
pub const SPAN: usize = 5;
/// Whatever is deeper than this wets the feet, and a road that ends at it and goes on behind it looks torn.
const BROOK: f32 = 0.02;
/// Dry land with fewer cells than this is a sandbank, and no bridge is worth it.
const LAND: usize = 40;

/// Whether a road wants planks here. The smallest brook counts, and so do the shallows of a lake. A flood passes.
pub fn over_water(map: &Map, c: usize) -> bool { map.water[c] - map.height[c] > BROOK }

/// Whether a road runs on planks here.
pub fn planked(map: &Map, c: usize) -> bool { map.road[c] != 0 && over_water(map, c) }

/// Whether one gets from one place to another dry-shod and without any bridge in so many steps.
pub(crate) fn ashore(map: &Map, a: usize, b: usize, most: usize) -> bool {
    let side = most * 2 + 1;
    let (ax, ay) = map.xy(a);
    let mut seen = vec![false; side * side];
    seen[most * side + most] = true;
    let mut open = VecDeque::from([(a, 0)]);
    while let Some((c, d)) = open.pop_front() {
        if c == b { return true; }
        if d == most { continue; }
        let (cx, cy) = map.xy(c);
        for n in map.neighbors8(c) {
            let (x, y) = map.xy(n);
            // A brook that runs aslant touches itself only at the corners. Stepping across there wets the feet all the same.
            if x != cx && y != cy && [(x, cy), (cx, y)].iter().all(|&(a, b)| map.idx(a, b).is_none_or(|k| over_water(map, k))) { continue; }
            let s = &mut seen[(y - ay + most as i32) as usize * side + (x - ax + most as i32) as usize];
            if !*s && !over_water(map, n) { *s = true; open.push_back((n, d + 1)); }
        }
    }
    false
}

/// Whether this bank is worth a bridge: a piece of land where one can live, or one from which another bridge leads on.
pub(crate) fn solid(map: &Map, c: usize, own: &[usize]) -> bool {
    let mut seen = vec![c];
    let mut k = 0;
    while k < seen.len() {
        for n in map.neighbors8(seen[k]) {
            if over_water(map, n) { if map.road[n] != 0 && !own.contains(&n) { return true; } }
            else if !seen.contains(&n) { seen.push(n); }
        }
        if seen.len() >= LAND { return true; }
        k += 1;
    }
    false
}

/// How far the next bridge has to be away from one that is so many cells long. One over a river serves everybody around, while
/// a brook has one every few steps. Side by side they would grow together into squares of planks.
pub(crate) fn room(map: &Map, mid: usize, long: usize) -> bool {
    let gap = map.disc(map.center(mid), 6.0).iter().filter(|x| planked(map, x.0)).map(|x| x.1).fold(f32::MAX, f32::min);
    gap > [0.0, 2.3, 3.3, 5.9][long.min(3)]
}

/// Whether a road can come to a bridge here: on dry land, and not against a house or a wall.
fn shore(map: &Map, c: usize) -> bool { !over_water(map, c) && map.occ[c] == 0 }

/// A bridge: its cells over the water, and the two places on dry land beside it that lie farthest apart.
struct Bridge { cells: Vec<usize>, ends: Option<(usize, usize)> }
impl Bridge {
    fn over(map: &Map, c: usize) -> Bridge {
        let mut cells = vec![c];
        let mut k = 0;
        while k < cells.len() && cells.len() < 40 {
            for n in map.neighbors8(cells[k]) { if map.road[n] != 0 && over_water(map, n) && !cells.contains(&n) { cells.push(n); } }
            k += 1;
        }
        let mut bank: Vec<usize> = cells.iter().flat_map(|&c| map.neighbors8(c)).filter(|&n| shore(map, n)).collect();
        bank.sort_unstable();
        bank.dedup();
        bank.retain(|&n| solid(map, n, &cells));
        let far = |a: usize, b: usize| map.center(a).distance_squared(map.center(b));
        let mut ends: Option<(f32, usize, usize)> = None;
        for (i, &a) in bank.iter().enumerate() { for &b in &bank[i + 1..] { if ends.is_none_or(|e| far(a, b) > e.0) { ends = Some((far(a, b), a, b)); } } }
        Bridge { cells, ends: ends.map(|e| (e.1, e.2)) }
    }
    /// It spares everybody wet feet or a long way round. Planks along a beach do neither.
    fn leads(&self, map: &Map) -> bool {
        let Some((a, b)) = self.ends else { return false };
        let long = map.center(a).distance(map.center(b));
        long >= self.cells.len() as f32 * 0.75 && !ashore(map, a, b, (long * 1.6 + 4.0) as usize)
    }
    /// The road on dry land where people step onto it: one place for each stretch of road that comes to it.
    fn feet(&self, map: &Map) -> Vec<usize> {
        let mut all: Vec<usize> = self.cells.iter().flat_map(|&c| map.neighbors8(c)).filter(|&n| map.road[n] != 0 && shore(map, n)).collect();
        all.sort_unstable();
        all.dedup();
        let mut feet = vec![];
        while let Some(first) = all.pop() {
            let mut group = vec![first];
            let mut k = 0;
            while k < group.len() { let c = group[k]; all.retain(|&n| { let near = map.neighbors8(c).any(|m| m == n); if near { group.push(n); } !near }); k += 1; }
            // The one that touches the most planks lies in the middle of the way.
            feet.push(group.into_iter().min_by_key(|&n| (std::cmp::Reverse(map.neighbors8(n).filter(|m| self.cells.contains(m)).count()), n)).unwrap());
        }
        feet
    }
    /// The cells that are missing on the way to the other bank, straight on from one of its ends.
    fn onward(&self, map: &Map) -> Option<Vec<usize>> {
        let mut best: Option<Vec<usize>> = None;
        for &tip in &self.cells {
            let (x, y) = map.xy(tip);
            let next: Vec<usize> = map.neighbors8(tip).filter(|n| self.cells.contains(n)).collect();
            // A single cell goes on from the bank it touches.
            let from = match next[..] { [] => map.neighbors8(tip).find(|&n| map.road[n] != 0), [n] => Some(n), _ => None };
            let Some(from) = from else { continue };
            let (fx, fy) = map.xy(from);
            let mut way: Vec<usize> = vec![];
            for k in 1..=SPAN as i32 {
                let Some(n) = map.idx(x + (x - fx) * k, y + (y - fy) * k) else { break };
                // Over a sandbank it goes on to the other side.
                let there = planked(map, n) || shore(map, n) && solid(map, n, &self.cells);
                if there {
                    let flat = map.surface(n) - map.surface(tip) < 1.2;
                    let new = planked(map, n) || self.ends.is_some_and(|(a, _)| !ashore(map, a, n, way.len() * 2 + self.cells.len() * 2 + 8));
                    if flat && new && best.as_ref().is_none_or(|b| way.len() < b.len()) { best = Some(way); }
                    break;
                }
                if map.depth(n) > PILES || map.occ[n] != 0 { break; }
                way.push(n);
            }
        }
        best.filter(|b| !b.is_empty())
    }
}

impl World {
    /// Somebody looks after a bridge every few years. Where it runs along the water instead of over it, the road finds a shorter
    /// way across, or one on dry land. One that ends in the water is led on to the other bank, and where that is too far its
    /// timber goes into the stoves.
    pub(crate) fn mind_bridge(&mut self, c: usize) {
        let mut b = Bridge::over(&self.map, c);
        // Where two have grown together one is enough: a bridge is as wide as one cell. The oldest planks go first.
        b.cells.sort_by_key(|&n| (self.map.wear[n], n));
        for &n in &b.cells { if crate::streets::beaten(&self.map, n) { self.tread(n, 0); } }
        b.cells.retain(|&n| self.map.road[n] != 0);
        // Planks to which no road comes any more, neither here nor there, are firewood.
        if b.feet(&self.map).is_empty() { for n in b.cells { self.tread(n, 0); } return; }
        let good = b.leads(&self.map);
        if good && b.cells.len() < 3 { return; }
        let level = b.cells.iter().map(|&n| self.map.road[n]).max().unwrap_or(1);
        if let Some(ways) = self.better_ways(&b, good) {
            for &n in &b.cells { self.tread(n, 0); }
            for n in ways { if self.map.road[n] == 0 { self.tread(n, level); } }
            return;
        }
        if good { return; }
        let onward = if self.map.owner[c] != 0 { b.onward(&self.map) } else { None };
        match onward {
            Some(way) => for n in way { self.tread(n, level); },
            None => for n in b.cells { self.tread(n, 0); },
        }
    }
    /// Lays a road on a cell, or takes it away.
    fn tread(&mut self, c: usize, level: u8) {
        if level > 0 {
            if self.map.crop[c] != 0 { self.unplough(c); }
            (self.map.tree[c], self.map.tree_size[c]) = (0, 0);
            self.map.wear[c] = self.map.wear[c].max(150);
        } else { self.map.wear[c] = 0; }
        self.map.road[c] = level;
        self.map.mark(c, DIRTY_GROUND | DIRTY_TREES);
    }
    /// How somebody who begins afresh would join the roads that come to a bridge, if that spares a good part of the planks. A
    /// bridge that leads nowhere is glad of any way.
    fn better_ways(&mut self, b: &Bridge, good: bool) -> Option<Vec<usize>> {
        // The roads that come to it on each bank. More than two banks meet where rivers do, and that bridge stays as it is.
        let mut banks: Vec<Vec<usize>> = vec![];
        for f in b.feet(&self.map) { match banks.iter_mut().find(|k| ashore(&self.map, k[0], f, 12)) { Some(k) => k.push(f), None => banks.push(vec![f]) } }
        if banks.len() > 2 || banks.iter().map(|k| k.len()).sum::<usize>() < 2 { return None; }
        let old: Vec<u8> = b.cells.iter().map(|&n| std::mem::take(&mut self.map.road[n])).collect();
        let ways = self.join_roads(&banks);
        for (&n, r) in b.cells.iter().zip(old) { self.map.road[n] = r; }
        let ways = ways?;
        let wet = ways.iter().filter(|&&n| over_water(&self.map, n)).count();
        (wet == 0 || !good || wet + 1 < b.cells.len()).then_some(ways)
    }
    /// Dry ways between the roads on each bank, and one way over the water.
    fn join_roads(&mut self, banks: &[Vec<usize>]) -> Option<Vec<usize>> {
        let far = |map: &Map, a: usize, b: usize| map.center(a).distance(map.center(b));
        let mut all = vec![];
        for k in banks { for &f in &k[1..] { let way = self.plain_way(k[0], f)?; if way.iter().any(|&n| over_water(&self.map, n)) { return None; } all.extend(way); } }
        if let [these, those] = banks {
            let (a, b) = these.iter().flat_map(|&a| those.iter().map(move |&b| (a, b))).min_by(|x, y| far(&self.map, x.0, x.1).total_cmp(&far(&self.map, y.0, y.1)))?;
            let way = self.plain_way(a, b)?;
            if way.split(|&n| !over_water(&self.map, n)).any(|s| s.len() > SPAN) { return None; }
            all.extend(way);
        }
        Some(all)
    }
    /// The way that builders would choose between two places close to each other, if no house and no railway stands on it.
    fn plain_way(&mut self, from: usize, to: usize) -> Option<Vec<usize>> {
        let way = self.pather.find(&self.map, from, to, Way::Build, 700)?;
        let far = self.map.center(from).distance(self.map.center(to));
        let way: Vec<usize> = way.into_iter().map(|c| c as usize).collect();
        (way.len() as f32 <= far * 2.0 + 6.0 && way.iter().all(|&n| self.map.occ[n] == 0 && self.map.rail[n] == 0)).then_some(way)
    }
    /// Where a street ends at a stream and goes on behind it, the town lays planks across.
    pub(crate) fn join_banks(&mut self, a: usize) {
        let map = &self.map;
        let (x, y) = map.xy(a);
        let mut best: Option<(f32, Vec<usize>)> = None;
        for (dx, dy) in [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)] {
            let mut way = vec![];
            let step = if dx != 0 && dy != 0 { 1.414 } else { 1.0 };
            for k in 1..=SPAN as i32 + 1 {
                let Some(n) = map.idx(x + dx * k, y + dy * k) else { break };
                if over_water(map, n) {
                    if map.road[n] != 0 || map.occ[n] != 0 || map.depth(n) > PILES { break; }
                    way.push(n);
                    continue;
                }
                let long = k as f32 * step;
                if !way.is_empty() && way.len() <= SPAN && map.road[n] != 0 && shore(map, n) && (map.height[n] - map.height[a]).abs() < 1.2 && best.as_ref().is_none_or(|b| long < b.0)
                    && !ashore(map, a, n, (long * 1.6 + 4.0) as usize) && solid(map, a, &way) && solid(map, n, &way) { best = Some((long, way)); }
                break;
            }
        }
        let Some((long, way)) = best else { return };
        if !room(map, way[way.len() / 2], way.len()) { return; }
        let level = map.road[a];
        let Some(t) = self.towns.id_at(map.owner[a] as usize) else { return };
        let t = &mut self.towns[t];
        let Some(stuff) = [Good::Wood, Good::Stone].into_iter().find(|&g| t.stock[g as usize] > 12.0) else { return };
        t.stock[stuff as usize] -= long * 1.2;
        for n in way { self.tread(n, level); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::vec2;
    use crate::model::GOODS;
    use crate::world::{World, WorldCfg};
    /// Flat land with a river three cells wide from north to south and the sea along the south.
    fn land() -> World {
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 1, size: 128, ..Default::default() }, ..Default::default() });
        for y in 20..60 { for x in 20..60 {
            let c = w.map.idx(x, y).unwrap();
            let deep = if (38..41).contains(&x) || y >= 50 { 1.0 } else { 0.0 };
            w.map.height[c] = 1.0 - deep; w.map.water[c] = if deep > 0.0 { 1.0 } else { NO_WATER };
            w.map.road[c] = 0; w.map.occ[c] = 0; w.map.owner[c] = 1; w.map.flood[c] = 0.0;
        } }
        w
    }
    fn lay(w: &mut World, cells: &[(i32, i32)]) -> usize { for &(x, y) in cells { let c = w.map.idx(x, y).unwrap(); w.map.road[c] = 2; } let (x, y) = cells[0]; w.map.idx(x, y).unwrap() }
    fn there(w: &World, x: i32, y: i32) -> bool { w.map.road[w.map.idx(x, y).unwrap()] != 0 }

    #[test]
    fn a_bridge_leads_across() {
        let mut w = land();
        let c = lay(&mut w, &[(38, 30), (39, 30), (40, 30), (37, 30), (41, 30)]);
        assert!(Bridge::over(&w.map, c).leads(&w.map));
        w.mind_bridge(c);
        assert!((37..42).all(|x| there(&w, x, 30)));
    }
    #[test]
    fn a_broken_one_is_led_on_to_the_other_bank() {
        let mut w = land();
        let c = lay(&mut w, &[(38, 30), (37, 30)]);
        w.mind_bridge(c);
        assert!((37..41).all(|x| there(&w, x, 30)) && !there(&w, 41, 30));
        // From corner to corner as well.
        let c = lay(&mut w, &[(38, 40), (39, 41), (37, 39)]);
        w.mind_bridge(c);
        assert!(there(&w, 40, 42) && there(&w, 39, 41));
    }
    #[test]
    fn a_shoal_is_no_bank() {
        let mut w = land();
        // The first pier stands in the shallows, with deep water all round it.
        let c = w.map.idx(39, 30).unwrap();
        w.map.height[c] = 0.95;
        assert!(over_water(&w.map, c));
        let c = lay(&mut w, &[(38, 30), (39, 30), (37, 30)]);
        w.mind_bridge(c);
        assert!((37..41).all(|x| there(&w, x, 30)));
        // Planks lie over the shallows along the bank as well: a bridge begins where the ground is dry.
        for x in [38, 40] { let c = w.map.idx(x, 40).unwrap(); w.map.height[c] = 0.95; }
        let c = lay(&mut w, &[(39, 40), (37, 40)]);
        w.mind_bridge(c);
        assert!(!there(&w, 38, 40) && !there(&w, 39, 40), "a pier in the middle of the river was kept");
        let c = lay(&mut w, &[(39, 40), (38, 40), (37, 40)]);
        w.mind_bridge(c);
        assert!((37..41).all(|x| there(&w, x, 40)));
    }
    /// Water of a depth in one more place.
    fn pool(w: &mut World, x: i32, y: i32, deep: f32) { let c = w.map.idx(x, y).unwrap(); w.map.height[c] = 1.0 - deep; w.map.water[c] = 1.0; }
    #[test]
    fn the_smallest_brook_gets_its_plank() {
        let mut w = land();
        for y in 20..50 { pool(&mut w, 30, y, 0.05); }
        let town = w.towns.iter().next().map(|x| x.0).unwrap();
        for y in 20..60 { for x in 20..60 { let c = w.map.idx(x, y).unwrap(); w.map.owner[c] = town.slot() as u16; } }
        w.towns[town].stock = [100.0; GOODS];
        lay(&mut w, &[(27, 40), (28, 40), (29, 40), (31, 40), (32, 40), (33, 40)]);
        let c = w.map.idx(29, 40).unwrap();
        w.join_banks(c);
        assert!(there(&w, 30, 40) && planked(&w.map, w.map.idx(30, 40).unwrap()));
        let c = w.map.idx(30, 40).unwrap();
        w.mind_bridge(c);
        assert!(there(&w, 30, 40), "it leads to dry land on both sides");
    }
    #[test]
    fn a_road_does_not_run_along_a_stream() {
        let wet = |w: &World| { let mut n: Vec<(i32, i32)> = (0..w.map.len()).filter(|&c| planked(&w.map, c)).map(|c| w.map.xy(c)).filter(|&(x, y)| (20..60).contains(&x) && (20..50).contains(&y)).collect(); n.sort_by_key(|p| p.1); n };
        // It goes over the river, but takes six steps for three.
        let mut w = land();
        let c = lay(&mut w, &[(38, 30), (39, 31), (39, 32), (39, 33), (39, 34), (40, 35), (37, 29), (41, 36)]);
        w.mind_bridge(c);
        assert_eq!(wet(&w).len(), 3, "{:?}", wet(&w));
        let c = w.map.idx(wet(&w)[0].0, wet(&w)[0].1).unwrap();
        let b = Bridge::over(&w.map, c);
        assert!(b.leads(&w.map) && b.feet(&w.map).len() == 2, "{:?}", b.feet(&w.map));
        assert!(there(&w, 37, 29) && there(&w, 41, 36));
        // It wets its feet and comes back to the same bank: it goes along the bank instead.
        let mut w = land();
        let c = lay(&mut w, &[(38, 31), (37, 30), (37, 32), (36, 29), (36, 33)]);
        w.mind_bridge(c);
        assert!(wet(&w).is_empty() && !there(&w, 38, 31), "{:?}", wet(&w));
        assert!((29..34).all(|y| (35..38).any(|x| there(&w, x, y))), "the road along the bank has been cut");
        // A third road comes to it on the way. All three are joined afterwards, and the river is crossed once.
        let mut w = land();
        let c = lay(&mut w, &[(38, 30), (38, 31), (38, 32), (38, 33), (39, 34), (40, 34), (37, 29), (41, 34), (37, 32), (36, 32), (35, 32)]);
        w.mind_bridge(c);
        assert_eq!(wet(&w).len(), 3, "{:?}", wet(&w));
        let mut seen = vec![w.map.idx(37, 29).unwrap()];
        let mut k = 0;
        while k < seen.len() { for n in w.map.neighbors8(seen[k]) { if w.map.road[n] != 0 && !seen.contains(&n) { seen.push(n); } } k += 1; }
        assert!([(41, 34), (35, 32)].iter().all(|&(x, y)| seen.contains(&w.map.idx(x, y).unwrap())), "a road has been cut off");
    }
    #[test]
    fn nobody_builds_a_bridge_against_a_wall() {
        let mut w = land();
        for y in 26..35 { let c = w.map.idx(41, y).unwrap(); w.map.occ[c] = 1; }
        let c = lay(&mut w, &[(38, 30), (39, 30), (40, 30), (37, 30), (41, 30)]);
        w.mind_bridge(c);
        assert!((38..41).all(|x| !there(&w, x, 30)) && there(&w, 37, 30));
    }
    #[test]
    fn planks_are_left_over_from_a_road_only_for_a_while() {
        let mut w = land();
        // It reaches both banks, but grass has long covered the road on this side and on that.
        let c = lay(&mut w, &[(38, 30), (39, 30), (40, 30)]);
        w.mind_bridge(c);
        assert!((38..41).all(|x| !there(&w, x, 30)));
        // As long as somebody comes from one side it stays.
        let c = lay(&mut w, &[(38, 30), (39, 30), (40, 30), (37, 30)]);
        w.mind_bridge(c);
        assert!((37..41).all(|x| there(&w, x, 30)));
    }
    #[test]
    fn planks_along_a_beach_are_burnt() {
        let mut w = land();
        // The shore turns here, so that dry land lies at both ends.
        for (x, y) in [(24, 50), (28, 50)] { let c = w.map.idx(x, y).unwrap(); w.map.height[c] = 1.0; w.map.water[c] = NO_WATER; }
        let c = lay(&mut w, &[(25, 50), (26, 50), (27, 50)]);
        w.mind_bridge(c);
        assert!((25..28).all(|x| !there(&w, x, 50)));
        // And so is a pier into the open sea that nobody can finish.
        let c = lay(&mut w, &[(30, 50), (30, 51), (30, 49)]);
        w.mind_bridge(c);
        assert!(!there(&w, 30, 50) && !there(&w, 30, 51) && there(&w, 30, 49));
        // Whoever can wade along the beach needs no planks either, whatever puddles there are in between.
        for x in 44..52 { let c = w.map.idx(x, 50).unwrap(); w.map.height[c] = if x % 2 == 0 { 0.80 } else { 0.97 }; }
        let c = lay(&mut w, &[(46, 50), (47, 50), (48, 50)]);
        assert!(!Bridge::over(&w.map, c).leads(&w.map));
    }
    #[test]
    fn a_sandbank_is_no_other_side() {
        let mut w = land();
        let sand = |w: &mut World, x: i32, y: i32| { let c = w.map.idx(x, y).unwrap(); w.map.height[c] = 1.05; };
        // Two dry cells in the sea.
        sand(&mut w, 30, 53); sand(&mut w, 31, 53);
        let c = lay(&mut w, &[(30, 50), (30, 51), (30, 52), (30, 49)]);
        w.mind_bridge(c);
        assert!((50..53).all(|y| !there(&w, 30, y)), "a bridge to a sandbank was kept");
        // One in the river, with the other bank behind it: the bridge goes on over it.
        sand(&mut w, 39, 30);
        let c = lay(&mut w, &[(38, 30), (37, 30)]);
        w.mind_bridge(c);
        assert!((37..41).all(|x| there(&w, x, 30)), "the bridge ends on a sandbank");
        assert!(Bridge::over(&w.map, c).leads(&w.map));
    }
    #[test]
    fn a_bridge_is_one_cell_wide() {
        let mut w = land();
        for y in 30..33 { for x in 37..42 { lay(&mut w, &[(x, y)]); } }
        for x in (30..37).chain(42..50) { lay(&mut w, &[(x, 31)]); }
        let c = w.map.idx(39, 31).unwrap();
        w.mind_bridge(c);
        let left: Vec<(i32, i32)> = (30..33).flat_map(|y| (38..41).map(move |x| (x, y))).filter(|&(x, y)| there(&w, x, y)).collect();
        assert_eq!(left.len(), 3, "{left:?}");
        let n = left.iter().map(|&(x, y)| w.map.idx(x, y).unwrap()).next().unwrap();
        assert!(Bridge::over(&w.map, n).leads(&w.map), "the bridge has been cut: {left:?}");
        // Once is enough.
        w.mind_bridge(n);
        assert!(left.iter().all(|&(x, y)| there(&w, x, y)));
    }
    #[test]
    fn whoever_crosses_a_bridge_stays_on_it() {
        let mut w = land();
        for x in 30..50 { lay(&mut w, &[(x, 31)]); }
        let deck = |w: &World, x: f32, y: f32| w.between_rails(vec2(x, y));
        // In the middle of the water everybody is drawn close to the middle of the planks, and as far along them as before.
        for k in 0..20 {
            let (x, y) = (38.02 + k as f32 * 0.15, 31.03 + (k * 7 % 19) as f32 * 0.05);
            let q = deck(&w, x, y);
            assert!((q.y - 31.5).abs() < 0.25 && (q.x - x).abs() < 1e-4, "{x},{y} went to {q}");
        }
        // On the bank there are no railings.
        assert_eq!(deck(&w, 33.1, 31.05), vec2(33.1, 31.05));
        // And beside the bridge nobody is lifted out of the water.
        assert_eq!(deck(&w, 39.4, 32.2), vec2(39.4, 32.2));
    }
    #[test]
    fn a_street_goes_on_behind_a_stream() {
        let mut w = land();
        let town = w.towns.iter().next().map(|x| x.0).unwrap();
        for y in 20..60 { for x in 20..60 { let c = w.map.idx(x, y).unwrap(); w.map.owner[c] = town.slot() as u16; } }
        w.towns[town].stock = [100.0; GOODS];
        // Three streets reach the river and go on behind it, two of them close together, and a fourth has nothing on the other side.
        for y in [25, 27, 40] { for x in (30..38).chain(41..48) { let c = w.map.idx(x, y).unwrap(); w.map.road[c] = 2; } }
        for x in 30..38 { let c = w.map.idx(x, 33).unwrap(); w.map.road[c] = 2; }
        for y in [25, 27, 33, 40] { let c = w.map.idx(37, y).unwrap(); w.join_banks(c); }
        let whole = |y: i32| (38..41).all(|x| there(&w, x, y));
        assert!(whole(25) && whole(40), "a street still ends in the river");
        assert!((38..41).all(|x| !there(&w, x, 27) && !there(&w, x, 33)), "planks where they are not needed");
        assert!(w.towns[town].stock[Good::Wood as usize] < 100.0);
    }
}
