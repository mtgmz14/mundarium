//! A* over cells. Prefers roads, avoids water, cliffs, fire and other people's houses.
use crate::bridge::over_water;
use crate::map::*;
use crate::util::m;
use glam::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

const BLOCKED: f32 = f32::INFINITY;
/// What it is worth to get over a town wall: so much farther is the way to a gate that everybody takes. Somebody whom a wall has
/// shut in altogether climbs over it in the end.
const CLIMB: f32 = 34.0;
/// Water shallower than this can be waded through.
pub const FORD: f32 = 0.6;
/// A road through deeper water than this needs a bridge: further up than the knee nobody wades every day.
pub const SHALLOW: f32 = 0.15;
/// Where the ground lies under more water than this nobody stands about, meets others or lies down.
pub const DAMP: f32 = 0.02;
/// Cells of deep water that somebody swims through who has no other way home.
pub const SWUM: usize = 14;
/// Nobody lays a road up anything steeper, in height per cell.
pub const PITCH: f32 = 1.25;
/// Slabs lie where a cart could be drawn up. On steeper ground a road stays a trodden path.
pub const PAVED: f32 = 0.70;

/// What a search knows about a cell; small enough that a neighbour costs one look into memory.
#[derive(Clone, Copy, Default)]
struct Node {
    /// Number of the search, and in the low four bits the direction the cell was reached from.
    mark: u32,
    g: f32,
    cost: f32,
    level: f32,
}
const START: u32 = 14;
const UNREACHED: u32 = 15;

#[derive(Default)]
pub struct Pather { node: Vec<Node>, run: u32, heap: BinaryHeap<Reverse<u64>>, /** For rails: the directions of the first and the last step, in eighths of a turn. */ heading: (i32, i32) }

/// Who looks for a way: people on foot, a ship, builders who plan a road and may put piles into water that is not too deep, or
/// somebody cut off who would rather swim than stay where they are. Rails go where a train can climb and turn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Foot, Sail, Build, Swim, Rail }

/// Cost of entering `c`, before slope.
#[inline]
pub fn enter(map: &Map, c: usize, way: Way) -> f32 {
    if way == Way::Rail { return crate::rail::toll(map, c); }
    let road = map.road[c];
    let deep = map.depth(c);
    if deep > FORD && road == 0 { return match way { Way::Sail => if map.flood[c] > 0.05 { 6.0 } else { 0.62 }, Way::Build if deep < crate::bridge::PILES => 7.0, Way::Swim => 9.0, _ => BLOCKED }; }
    let mut k = match road { 0 => 1.0, 1 => 0.70, 2 => 0.55, _ => 0.42 };
    if road == 0 {
        // Wading is slow and cold: worth it to cross a stream, not to walk along its bed.
        if deep > DAMP { k += if way == Way::Build { 2.2 } else { 14.0 + deep * 24.0 }; }
        k += match map.biome(c) { Biome::Swamp => 0.9, Biome::Snow => 0.7, Biome::Rock => 0.6, Biome::Desert | Biome::Beach => 0.2, _ => 0.0 };
        if map.tree[c] != 0 { k += 0.55; }
        k -= (map.wear[c] as f32 / 255.0) * 0.3;
    }
    if map.solid(c) { k += if map.fence[c] == SHUT { CLIMB } else { 16.0 }; }
    // Across the rails, not along them.
    if map.rail[c] != 0 { k += if way == Way::Build { 3.0 } else { 0.5 }; }
    if map.fire[c] != 0 || map.lava[c] > 0.05 { k += 70.0; }
    if map.rad[c] > 40 { k += 5.0; }
    if map.gas[c] > 0.05 { k += 40.0; }
    k
}

/// Whether planks lead from one of two cells to the other, which touch only at a corner: to the next cell of a bridge, or to
/// its bank.
fn planks_join(map: &Map, a: usize, b: usize) -> bool {
    let leads = |a: usize, b: usize| map.road[a] != 0 && (map.road[b] != 0 || over_water(map, a) && !over_water(map, b));
    leads(a, b) || leads(b, a)
}

impl Pather {
    /// A way for rails that leaves in one direction and arrives in another, give or take an eighth of a turn.
    pub fn find_rails(&mut self, map: &Map, from: usize, goal: usize, out: Vec2, on: Vec2, limit: usize) -> Option<Vec<u32>> {
        let eighth = |d: Vec2| (m::atan2(d.y, d.x) / std::f32::consts::FRAC_PI_4).round() as i32;
        self.heading = (eighth(out), eighth(on));
        self.find(map, from, goal, Way::Rail, limit)
    }
    /// Cells from start (exclusive) to goal (inclusive), reversed so that the next step is popped from the end.
    /// Searches with a low `limit` are for daily errands: those also give up when the way round gets too long.
    pub fn find(&mut self, map: &Map, from: usize, goal: usize, way: Way, limit: usize) -> Option<Vec<u32>> {
        if from == goal { return Some(vec![]); }
        if self.node.len() != map.len() || self.run >> 27 != 0 { self.node = vec![Node::default(); map.len()]; self.run = 0; }
        self.run += 1;
        self.heap.clear();
        let tag = self.run << 4;
        let errand = limit < 5000;
        let (gx, gy) = map.xy(goal);
        let pull = if errand { 0.90 } else { 0.78 };
        let guess = |c: usize| {
            let (x, y) = map.xy(c);
            let (dx, dy) = ((x - gx).abs() as f32, (y - gy).abs() as f32);
            (dx.max(dy) + 0.414 * dx.min(dy)) * pull
        };
        let most = if errand { ((guess(from) * 3.6 + 42.0) * 32.0) as u64 } else { u64::MAX };
        let w = map.w as isize;
        // East, west, south, north; then the diagonals with the two straight neighbours they squeeze between.
        let off = [1, -1, w, -w, w + 1, w - 1, 1 - w, -1 - w];
        const SIDES: [u32; 8] = [0, 0, 0, 0, 0b0101, 0b0110, 0b1001, 0b1010];
        // The same directions in eighths of a turn.
        const TURN: [i32; 8] = [0, 4, 2, 6, 1, 3, 7, 5];
        self.node[from] = Node { mark: tag | START, g: 0.0, cost: 0.0, level: map.height[from].max(map.water[from]) };
        self.heap.push(Reverse(((guess(from) * 32.0) as u64) << 32 | from as u64));
        let mut seen = 0;
        while let Some(Reverse(q)) = self.heap.pop() {
            let (f, c) = (q >> 32, q as u32 as usize);
            let here = self.node[c];
            if c == goal {
                let (mut path, mut k, mut dir) = (vec![], c, here.mark & 15);
                while dir != START { path.push(k as u32); k = (k as isize - off[dir as usize]) as usize; dir = self.node[k].mark & 15; }
                return Some(path);
            }
            if f > ((here.g + guess(c)) * 32.0) as u64 + 1 { continue; }
            seen += 1;
            if seen > limit || f > most { return None; }
            let (x, y) = map.xy(c);
            if x == 0 || y == 0 || x as usize == map.w - 1 || y as usize == map.h - 1 { continue; }
            let (mut open, mut slow, mut fenced, mut soaked, mut wet) = (0, 0, 0, 0, 0);
            for (k, &o) in off.iter().enumerate() {
                let i = (c as isize + o) as usize;
                // Nobody squeezes through between two cells of deep water, but a bridge leads across the corner.
                if open & SIDES[k] != SIDES[k] && (way == Way::Rail || !planks_join(map, c, i)) { continue; }
                let mut to = self.node[i];
                if to.mark >> 4 != self.run {
                    // Start and goal are always allowed, even inside a building or at the water's edge.
                    let cost = enter(map, i, way);
                    to = Node { mark: tag | UNREACHED, g: f32::INFINITY, cost: if i == goal { cost.min(3.0) } else { cost }, level: map.height[i].max(map.water[i]) };
                    self.node[i] = to;
                }
                if to.cost == BLOCKED { continue; }
                if k < 4 { wet |= ((map.road[i] == 0 && over_water(map, i)) as u32) << k; open |= 1 << k; slow |= ((to.cost > 8.0) as u32) << k; fenced |= ((to.cost >= CLIMB && map.fence[i] == SHUT) as u32) << k; soaked |= ((to.cost > 8.0 && map.road[i] == 0 && map.depth(i) > DAMP) as u32) << k; }
                // A brook that runs aslant touches itself only at the corners. It is a brook all the same: whoever wants to cross it wades
                // through it or looks for planks.
                if k >= 4 && way != Way::Rail && wet & SIDES[k] == SIDES[k] && !planks_join(map, c, i) { continue; }
                let rise = to.level - here.level;
                let steep = rise.abs();
                if way == Way::Rail {
                    let from = here.mark & 15;
                    let turn = |a: i32| { let d = (a - TURN[k]).rem_euclid(8); d.min(8 - d) };
                    let bend = turn(if from == START { self.heading.0 } else { TURN[from as usize] });
                    if bend > 1 || steep > crate::rail::CLIFF || i == goal && turn(self.heading.1) > 1 { continue; }
                    let long = if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 };
                    let g = here.g + (to.cost + (steep / long - crate::rail::GRADE).max(0.0) * 9.0) * long + bend as f32 * 0.5;
                    if g < to.g - 1e-4 {
                        self.node[i].g = g;
                        self.node[i].mark = tag | k as u32;
                        self.heap.push(Reverse((((g + guess(i)) * 32.0) as u64) << 32 | i as u64));
                    }
                    continue;
                }
                if steep > if way == Way::Build { PITCH } else { 2.3 } && map.road[i] == 0 { continue; }
                // A rock face can be climbed, but whoever knows of a way round takes it, and a slope is taken at an angle.
                let long = if k < 4 { 1.0 } else { std::f32::consts::SQRT_2 };
                let mut g = here.g + (to.cost + rise.max(0.0) * 1.6 + steep * 0.4 + (steep / long - 0.65).max(0.0) * 10.0) * long;
                // Between two houses a step over the corner is no better than one through them, and a wall that runs aslant is a wall.
                if k >= 4 && slow & SIDES[k] == SIDES[k] && !planks_join(map, c, i) && (way != Way::Build || fenced & SIDES[k] != 0) { g += if fenced & SIDES[k] == 0 { 9.0 } else if map.gateway(c).is_some() && map.gateway(i).is_some() { 0.0 } else { CLIMB }; }
                // Before a gate and behind it one goes straight on, past the corner of the wall.
                else if k >= 4 && fenced & SIDES[k] != 0 && map.gateway(c).is_some() != map.gateway(i).is_some() { g += CLIMB; }
                // Nobody cuts a corner that lies under water, unless planks lead over it.
                else if k >= 4 && soaked & SIDES[k] != 0 && matches!(way, Way::Foot | Way::Swim) && !(planks_join(map, c, i) && (over_water(map, c) || over_water(map, i))) { g += 5.0; }
                // Nobody loads a boat to get over a river beside a bridge.
                if way == Way::Sail && map.road[i] == 0 && map.depth(i) > FORD && (map.road[c] != 0 || map.depth(c) <= FORD) { g += 10.0; }
                // A bridge is worth a long way round, and it runs straight from one bank to the other.
                if way == Way::Build { g += match (map.road[c] == 0 && over_water(map, c), map.road[i] == 0 && over_water(map, i)) { (false, true) => 14.0, (true, _) if here.mark & 15 != k as u32 => 7.0, _ => 0.0 }; }
                if g < to.g - 1e-4 {
                    self.node[i].g = g;
                    self.node[i].mark = tag | k as u32;
                    self.heap.push(Reverse((((g + guess(i)) * 32.0) as u64) << 32 | i as u64));
                }
            }
        }
        None
    }
}

/// How many steps lead from one place to every other one around it, over land, planks and fords. A step through the water is as
/// tiresome as a dozen others.
pub struct Strides { x: i32, y: i32, half: i32, steps: Vec<u16> }
impl Strides {
    pub fn from(map: &Map, c: usize, half: usize) -> Strides {
        let ((x, y), half) = (map.xy(c), half as i32);
        let side = (half * 2 + 1) as usize;
        let mut s = Strides { x, y, half, steps: vec![u16::MAX; side * side] };
        let mut open = BinaryHeap::from([Reverse((0u16, c as u32))]);
        let k = s.slot(map, c).unwrap();
        s.steps[k] = 0;
        while let Some(Reverse((n, c))) = open.pop() {
            let c = c as usize;
            if n > s.steps[s.slot(map, c).unwrap()] { continue; }
            for i in map.neighbors4(c) {
                let Some(k) = s.slot(map, i) else { continue };
                if map.road[i] == 0 && (map.depth(i) > FORD || (map.surface(i) - map.surface(c)).abs() > 1.0) { continue; }
                let n = n + if map.fence[i] == SHUT { CLIMB as u16 } else if map.road[i] == 0 && map.depth(i) > DAMP { 12 } else { 1 };
                if n < s.steps[k] { s.steps[k] = n; open.push(Reverse((n, i as u32))); }
            }
        }
        s
    }
    fn slot(&self, map: &Map, c: usize) -> Option<usize> {
        let (x, y) = map.xy(c);
        let (a, b) = (x - self.x + self.half, y - self.y + self.half);
        let side = self.half * 2 + 1;
        (a >= 0 && b >= 0 && a < side && b < side).then(|| (b * side + a) as usize)
    }
    /// Whether the way to a cell is not much longer than it looks.
    pub fn at_hand(&self, map: &Map, c: usize) -> bool {
        let (x, y) = map.xy(c);
        let far = glam::vec2((x - self.x) as f32, (y - self.y) as f32).length();
        self.slot(map, c).is_some_and(|k| self.steps[k] != u16::MAX && self.steps[k] as f32 <= far * 2.2 + 10.0)
    }
}

/// Labels connected dry land so that impossible journeys are rejected without a search.
pub fn label_land(map: &Map) -> Vec<u16> {
    let mut tag = vec![0u16; map.len()];
    let mut next = 0u16;
    let mut stack = vec![];
    for s in 0..map.len() {
        if tag[s] != 0 || enter(map, s, Way::Foot) == BLOCKED { continue; }
        next = next.saturating_add(1);
        tag[s] = next;
        stack.push(s);
        while let Some(c) = stack.pop() {
            let mut join = |i: usize| if tag[i] == 0 && enter(map, i, Way::Foot) != BLOCKED && (map.surface(i) - map.surface(c)).abs() <= 2.3 { tag[i] = next; stack.push(i); };
            for i in map.neighbors4(c) { join(i); }
            for i in map.neighbors8(c).filter(|&i| planks_join(map, c, i)) { join(i); }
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
        let p = Pather::default().find(&m, 5 * 32 + 5, 5 * 32 + 28, Way::Foot, 10_000).expect("path");
        assert!(p.iter().any(|&c| c as usize == 20 * 32 + 16), "must use the only crossing");
        assert_eq!(p[0] as usize, 5 * 32 + 28);
    }
    #[test]
    fn sails_when_allowed_and_gives_up_when_not() {
        let mut m = flat(24);
        for y in 0..24 { for x in 10..14 { let c = y * 24 + x; m.height[c] = -2.0; m.water[c] = 0.0; } }
        let mut p = Pather::default();
        assert!(p.find(&m, 24 * 4 + 2, 24 * 4 + 20, Way::Foot, 10_000).is_none());
        assert!(p.find(&m, 24 * 4 + 2, 24 * 4 + 20, Way::Sail, 10_000).is_some());
        let l = label_land(&m);
        assert_ne!(l[24 * 4 + 2], l[24 * 4 + 20]);
    }
    /// Two dry cells that touch at a corner, with a pond in the third: the way leads round by the fourth, whether there is a road
    /// or not.
    #[test]
    fn nobody_cuts_a_wet_corner() {
        for road in [0, 3] {
            let mut m = flat(16);
            let (a, b, pond, dry) = (5 * 16 + 5, 6 * 16 + 6, 5 * 16 + 6, 6 * 16 + 5);
            (m.height[pond], m.water[pond]) = (0.7, 1.0);
            (m.road[a], m.road[b]) = (road, road);
            let p = Pather::default().find(&m, a, b, Way::Foot, 1000).expect("path");
            assert!(p.iter().any(|&c| c as usize == dry) && !p.iter().any(|&c| c as usize == pond), "road {road}: {p:?}");
        }
    }
    /// A bridge that runs aslant over a deep river touches itself only at the corners. It bears people all the same, and joins
    /// what lies on both sides.
    #[test]
    fn a_bridge_leads_across_corners() {
        let mut m = flat(32);
        for y in 0..32 { for x in 14..18 { let c = y * 32 + x; m.height[c] = -2.0; m.water[c] = 0.0; } }
        let (a, b) = (10 * 32 + 8, 14 * 32 + 24);
        assert!(Pather::default().find(&m, a, b, Way::Foot, 10_000).is_none());
        // On one side the road goes on, on the other the planks end at the bank.
        for k in 0..5 { m.road[(10 + k) * 32 + 13 + k] = 1; }
        let p = Pather::default().find(&m, a, b, Way::Foot, 10_000).expect("a way over the bridge");
        assert!(p.iter().all(|&c| c as usize == b || m.depth(c as usize) == 0.0 || m.road[c as usize] != 0));
        assert_eq!(p.iter().filter(|&&c| m.depth(c as usize) > 0.0).count(), 4);
        let l = label_land(&m);
        assert_eq!(l[a], l[b]);
    }
    /// A brook that runs aslant cannot be stepped over at the corners: it is waded through, and only where no planks are close by.
    #[test]
    fn nobody_hops_over_a_brook_beside_a_bridge() {
        let mut m = flat(32);
        for k in 0..32 { let c = k * 32 + 31 - k; m.height[c] = 0.7; m.water[c] = 1.0; }
        let (a, b) = (13 * 32 + 13, 18 * 32 + 18);
        // Whether every step has dry land or planks under it, or at least on one side.
        let dry = |m: &Map, p: &[u32]| {
            let bare = |x: i32, y: i32| { let c = m.idx(x, y).unwrap(); m.depth(c) > 0.0 && m.road[c] == 0 };
            let mut at = a;
            p.iter().rev().all(|&c| { let ((x, y), (u, v)) = (m.xy(at), m.xy(c as usize)); at = c as usize; !bare(u, v) && !(x != u && y != v && bare(x, v) && bare(u, y)) })
        };
        let p = Pather::default().find(&m, a, b, Way::Foot, 10_000).unwrap();
        assert!(!dry(&m, &p) && p.iter().filter(|&&c| m.depth(c as usize) > 0.0).count() == 1, "{p:?}");
        assert!(!crate::bridge::ashore(&m, 15 * 32 + 15, 16 * 32 + 16, 12));
        for x in 18..21 { m.road[12 * 32 + x] = 1; }
        let p = Pather::default().find(&m, a, b, Way::Foot, 10_000).unwrap();
        assert!(dry(&m, &p), "{:?}", p.iter().map(|&c| m.xy(c as usize)).collect::<Vec<_>>());
    }
    /// The far bank is at hand once there is a bridge, and a brook that can be waded through does not count for much.
    #[test]
    fn the_far_bank_of_a_river_is_far_away() {
        let mut m = flat(48);
        for y in 0..48 { for x in 24..27 { let c = y * 48 + x; m.height[c] = -2.0; m.water[c] = 0.0; } }
        let (town, near, over) = (24 * 48 + 20, 30 * 48 + 14, 24 * 48 + 29);
        let at = |m: &Map, c: usize| Strides::from(m, town, 16).at_hand(m, c);
        assert!(at(&m, near) && !at(&m, over) && !at(&m, 24 * 48 + 25) && !at(&m, 2 * 48 + 20));
        for x in 24..27 { m.road[25 * 48 + x] = 1; }
        assert!(at(&m, over));
        for x in 24..27 { m.road[25 * 48 + x] = 0; }
        // One can wade through a brook, but not every day through a whole river.
        for y in 0..48 { for x in 24..27 { m.height[y * 48 + x] = -0.3; } }
        assert!(!at(&m, over));
        for y in 0..48 { for x in 25..27 { m.height[y * 48 + x] = 1.0; } }
        assert!(at(&m, over));
    }
    /// Every step leads to a neighbour, no step enters deep water, and nobody walks far round for a small errand.
    #[test]
    fn paths_are_connected_and_dry() {
        let mut rng = crate::util::Rng::new(9);
        let mut p = Pather::default();
        let (mut found, mut lost) = (0, 0);
        for _ in 0..60 {
            let mut m = flat(48);
            for _ in 0..75 { let (x, y) = (rng.below(48), rng.below(48)); for k in 0..rng.below(16) { let c = if rng.chance(0.5) { y * 48 + (x + k).min(47) } else { (y + k).min(47) * 48 + x }; m.height[c] = -2.0; m.water[c] = 0.0; } }
            let (a, b) = ((6 + rng.below(36)) * 48 + 6 + rng.below(36), (6 + rng.below(36)) * 48 + 6 + rng.below(36));
            let Some(path) = p.find(&m, a, b, Way::Foot, 2600) else { lost += 1; continue };
            found += 1;
            let mut at = a;
            for &c in path.iter().rev() {
                let ((x, y), (u, v)) = (m.xy(at), m.xy(c as usize));
                assert!((x - u).abs() <= 1 && (y - v).abs() <= 1 && c as usize != at, "a jump from {x} {y} to {u} {v}");
                assert!(m.depth(c as usize) <= FORD || c as usize == b);
                at = c as usize;
            }
            assert_eq!(at, b);
        }
        assert!(found > 40 && lost > 0, "{found} found, {lost} lost");
        // A long wall with one gap far away: soldiers go round it, berry pickers do not.
        let mut m = flat(96);
        for y in 0..90 { let c = y * 96 + 48; m.height[c] = -2.0; m.water[c] = 0.0; }
        assert!(p.find(&m, 8 * 96 + 45, 8 * 96 + 51, Way::Foot, 2600).is_none());
        assert!(p.find(&m, 8 * 96 + 45, 8 * 96 + 51, Way::Foot, 90_000).is_some());
    }
    /// Builders bridge a narrow river, go round a deep one, and never lay planks along the water.
    #[test]
    fn roads_cross_rivers_where_piles_hold() {
        let mut m = flat(48);
        for y in 0..48 { for x in 20..23 { let c = y * 48 + x; m.height[c] = if y < 30 { -3.0 } else { -1.0 }; m.water[c] = 0.0; } }
        let p = Pather::default().find(&m, 10 * 48 + 8, 10 * 48 + 38, Way::Build, 60_000).expect("a road");
        let wet: Vec<_> = p.iter().filter(|&&c| m.depth(c as usize) > SHALLOW).map(|&c| m.xy(c as usize)).collect();
        assert_eq!(wet.len(), 3, "{wet:?}");
        assert!(wet.iter().all(|c| c.1 >= 30), "{wet:?}");
    }
    #[test]
    fn prefers_roads() {
        let mut m = flat(32);
        for x in 2..30 { m.road[14 * 32 + x] = 2; }
        let p = Pather::default().find(&m, 12 * 32 + 2, 12 * 32 + 29, Way::Foot, 10_000).unwrap();
        assert!(p.iter().filter(|&&c| m.road[c as usize] == 2).count() > 20);
    }
}
