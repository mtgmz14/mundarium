//! Bridges: which of them lead over a water, how a broken one is led on to the other bank, and what becomes of planks that
//! lead nowhere.
use crate::map::*;
use crate::path::SHALLOW;
use crate::world::World;
use std::collections::VecDeque;

/// Nobody drives piles into deeper water than this.
pub const PILES: f32 = 1.9;
/// Longest way over the water, in cells.
pub const SPAN: usize = 5;

/// Standing water that is too deep to wade. A flood passes.
pub(crate) fn bridged(map: &Map, c: usize) -> bool { map.water[c] - map.height[c] > SHALLOW }

/// Whether a road wants planks here: over deep water, and over a ford or a shoal that lies between two deeper places. The
/// shallows along a beach do without.
pub fn over_water(map: &Map, c: usize) -> bool {
    let deep = map.water[c] - map.height[c];
    if !(0.02..=SHALLOW).contains(&deep) { return deep > SHALLOW; }
    let (x, y) = map.xy(c);
    let ring = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)].map(|(dx, dy)| map.idx(x + dx, y + dy).map_or(-1.0, |n| map.water[n] - map.height[n]));
    // How often dry ground gives way to water on the way round, and whether there is any.
    let shores = (0..8).filter(|&k| ring[k] > SHALLOW && ring[(k + 7) % 8] <= SHALLOW).count();
    shores > 1 || ring.iter().all(|&d| d > 0.02)
}

/// Whether one gets from one place to another with dry feet and without any bridge in so many steps.
pub(crate) fn ashore(map: &Map, a: usize, b: usize, most: usize) -> bool {
    let side = most * 2 + 1;
    let (ax, ay) = map.xy(a);
    let mut seen = vec![false; side * side];
    seen[most * side + most] = true;
    let mut open = VecDeque::from([(a, 0)]);
    while let Some((c, d)) = open.pop_front() {
        if c == b { return true; }
        if d == most { continue; }
        for n in map.neighbors8(c) {
            let (x, y) = map.xy(n);
            let s = &mut seen[(y - ay + most as i32) as usize * side + (x - ax + most as i32) as usize];
            if !*s && !over_water(map, n) { *s = true; open.push_back((n, d + 1)); }
        }
    }
    false
}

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
        let mut bank: Vec<usize> = cells.iter().flat_map(|&c| map.neighbors8(c)).filter(|&n| !over_water(map, n)).collect();
        bank.sort_unstable();
        bank.dedup();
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
            let mut way = vec![];
            for k in 1..=SPAN as i32 {
                let Some(n) = map.idx(x + (x - fx) * k, y + (y - fy) * k) else { break };
                let there = !over_water(map, n) || map.road[n] != 0;
                if there {
                    let flat = map.surface(n) - map.surface(tip) < 1.2;
                    let new = map.road[n] != 0 && over_water(map, n) || self.ends.is_some_and(|(a, _)| !ashore(map, a, n, way.len() * 2 + self.cells.len() * 2 + 8));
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
    /// Somebody looks after a bridge every few years: one that ends in the water is led on to the other bank, and where that
    /// is too far, or where it leads along the shore instead of over the water, its timber goes into the stoves.
    pub(crate) fn mind_bridge(&mut self, c: usize) {
        let b = Bridge::over(&self.map, c);
        if b.leads(&self.map) { return; }
        let onward = if self.map.owner[c] != 0 { b.onward(&self.map) } else { None };
        let level = self.map.road[c];
        match onward {
            Some(way) => for n in way { self.map.road[n] = level; self.map.wear[n] = self.map.wear[n].max(150); self.map.mark(n, DIRTY_GROUND | DIRTY_TREES); },
            None => for n in b.cells { self.map.road[n] = 0; self.map.wear[n] = 0; self.map.mark(n, DIRTY_GROUND | DIRTY_TREES); },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        // The shallows along the bank are none of its business, but a ford between two deep places is.
        let c = w.map.idx(38, 40).unwrap();
        w.map.height[c] = 0.95;
        assert!(!over_water(&w.map, c));
        for x in 38..41 { let c = w.map.idx(x, 45).unwrap(); w.map.height[c] = 0.95; }
        assert!((38..41).all(|x| over_water(&w.map, w.map.idx(x, 45).unwrap())));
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
    }
}
