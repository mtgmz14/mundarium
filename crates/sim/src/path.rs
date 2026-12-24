//! A* over cells. Prefers roads, avoids water, cliffs, fire and other people's houses.
use crate::map::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const BLOCKED: f32 = f32::INFINITY;
/// Water shallower than this can be waded through.
pub const FORD: f32 = 0.6;

#[derive(Default)]
pub struct Pather { g: Vec<f32>, from: Vec<u32>, stamp: Vec<u32>, run: u32, heap: BinaryHeap<Reverse<(u32, u32)>> }

/// Cost of entering `c`, before slope.
#[inline]
pub fn enter(map: &Map, c: usize, sail: bool) -> f32 {
    let road = map.road[c];
    let deep = map.depth(c);
    if deep > FORD && road == 0 { return if sail { if map.flood[c] > 0.05 { 6.0 } else { 0.62 } } else { BLOCKED }; }
    let mut k = match road { 0 => 1.0, 1 => 0.70, 2 => 0.55, _ => 0.42 };
    if road == 0 {
        if deep > 0.05 { k += 2.2; }
        k += match map.biome(c) { Biome::Swamp => 0.9, Biome::Snow => 0.7, Biome::Rock => 0.6, Biome::Desert | Biome::Beach => 0.2, _ => 0.0 };
        if map.tree[c] != 0 { k += 0.55; }
        k -= (map.wear[c] as f32 / 255.0) * 0.3;
    }
    if map.occ[c] != 0 { k += 16.0; }
    if map.fire[c] != 0 || map.lava[c] > 0.05 { k += 70.0; }
    if map.rad[c] > 40 { k += 5.0; }
    if map.gas[c] > 0.05 { k += 40.0; }
    k
}

impl Pather {
    /// Cells from start (exclusive) to goal (inclusive), reversed so that the next step is popped from the end.
    pub fn find(&mut self, map: &Map, from: usize, goal: usize, sail: bool, limit: usize) -> Option<Vec<u32>> {
        if from == goal { return Some(vec![]); }
        let n = map.len();
        if self.stamp.len() != n { *self = Pather { g: vec![0.0; n], from: vec![0; n], stamp: vec![0; n], run: 0, heap: BinaryHeap::new() }; }
        self.run += 1;
        self.heap.clear();
        let (gx, gy) = map.xy(goal);
        let guess = |c: usize| {
            let (x, y) = map.xy(c);
            let (dx, dy) = ((x - gx).abs() as f32, (y - gy).abs() as f32);
            (dx.max(dy) + 0.414 * dx.min(dy)) * 0.78
        };
        self.g[from] = 0.0;
        self.stamp[from] = self.run;
        self.from[from] = from as u32;
        self.heap.push(Reverse(((guess(from) * 32.0) as u32, from as u32)));
        // Start and goal are always allowed, even inside a building or at the water's edge.
        let mut seen = 0;
        while let Some(Reverse((f, c))) = self.heap.pop() {
            let c = c as usize;
            if c == goal {
                let mut path = vec![goal as u32];
                let mut k = self.from[goal];
                while k as usize != from { path.push(k); k = self.from[k as usize]; }
                return Some(path);
            }
            let g = self.g[c];
            if f > ((g + guess(c)) * 32.0) as u32 + 1 { continue; }
            seen += 1;
            if seen > limit { return None; }
            let (x, y) = map.xy(c);
            let h = map.height[c];
            for (dx, dy, len) in [(1, 0, 1.0f32), (-1, 0, 1.0), (0, 1, 1.0), (0, -1, 1.0), (1, 1, 1.414), (-1, 1, 1.414), (1, -1, 1.414), (-1, -1, 1.414)] {
                let Some(i) = map.idx(x + dx, y + dy) else { continue };
                let mut k = enter(map, i, sail);
                if i == goal { k = k.min(3.0); }
                if k == BLOCKED { continue; }
                let rise = map.height[i].max(map.water[i]) - h.max(map.water[c]);
                if rise.abs() > 2.3 && map.road[i] == 0 { continue; }
                // Do not squeeze diagonally between two obstacles.
                if len > 1.0 {
                    let (a, b) = (map.idx(x + dx, y).unwrap(), map.idx(x, y + dy).unwrap());
                    if enter(map, a, sail) == BLOCKED || enter(map, b, sail) == BLOCKED { continue; }
                }
                let ng = g + (k + rise.max(0.0) * 1.6 + rise.abs() * 0.4) * len;
                if self.stamp[i] != self.run || ng < self.g[i] - 1e-4 {
                    self.stamp[i] = self.run;
                    self.g[i] = ng;
                    self.from[i] = c as u32;
                    self.heap.push(Reverse((((ng + guess(i)) * 32.0) as u32, i as u32)));
                }
            }
        }
        None
    }
}

/// Labels connected dry land so that impossible journeys are rejected without a search.
pub fn label_land(map: &Map) -> Vec<u16> {
    let mut tag = vec![0u16; map.len()];
    let mut next = 0u16;
    let mut stack = vec![];
    for s in 0..map.len() {
        if tag[s] != 0 || enter(map, s, false) == BLOCKED { continue; }
        next = next.saturating_add(1);
        tag[s] = next;
        stack.push(s);
        while let Some(c) = stack.pop() {
            for i in map.neighbors4(c) {
                if tag[i] == 0 && enter(map, i, false) != BLOCKED && (map.surface(i) - map.surface(c)).abs() <= 2.3 { tag[i] = next; stack.push(i); }
            }
        }
    }
    tag
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flat(w: usize) -> Map { let mut m = Map::new(w, w); m.height.fill(1.0); m.biome.fill(Biome::Meadow as u8); m }
    #[test]
    fn walks_around_water_and_through_the_gap() {
        let mut m = flat(32);
        for y in 0..32 { if y != 20 { let c = y * 32 + 16; m.height[c] = -2.0; m.water[c] = 0.0; } }
        let p = Pather::default().find(&m, 5 * 32 + 5, 5 * 32 + 28, false, 10_000).expect("path");
        assert!(p.iter().any(|&c| c as usize == 20 * 32 + 16), "must use the only crossing");
        assert_eq!(p[0] as usize, 5 * 32 + 28);
    }
    #[test]
    fn sails_when_allowed_and_gives_up_when_not() {
        let mut m = flat(24);
        for y in 0..24 { for x in 10..14 { let c = y * 24 + x; m.height[c] = -2.0; m.water[c] = 0.0; } }
        let mut p = Pather::default();
        assert!(p.find(&m, 24 * 4 + 2, 24 * 4 + 20, false, 10_000).is_none());
        assert!(p.find(&m, 24 * 4 + 2, 24 * 4 + 20, true, 10_000).is_some());
        let l = label_land(&m);
        assert_ne!(l[24 * 4 + 2], l[24 * 4 + 20]);
    }
    #[test]
    fn prefers_roads() {
        let mut m = flat(32);
        for x in 2..30 { m.road[14 * 32 + x] = 2; }
        let p = Pather::default().find(&m, 12 * 32 + 2, 12 * 32 + 29, false, 10_000).unwrap();
        assert!(p.iter().filter(|&&c| m.road[c as usize] == 2).count() > 20);
    }
}
