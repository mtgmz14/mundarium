//! Rivers follow the land. Each of them leads to the sea, to the edge of the world or into another river; where the ground has
//! risen in its way or sunk beside it, the water gathers, step by step, until it finds the lowest way out, and whatever lies
//! below the break runs dry.
use crate::chronicle::Fact;
use crate::map::*;
use crate::model::*;
use crate::util::Id;
use crate::world::World;
use crate::worldgen::{carve, girth};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// How deep a lake becomes behind a dam before the water cuts through whatever holds it.
const DEEP: f32 = 9.0;
/// A lake with more cells than this is no lake but a leak.
const LAKE: usize = 3600;
/// Every river is looked at once in this many steps.
const ROUND: usize = 16;

impl World {
    /// Looks after the rivers, a few with every step of the world.
    pub(crate) fn river_step(&mut self) {
        // The land has to be at rest first.
        let shaking = |h: &Hazard| match h { Hazard::Quake { .. } | Hazard::Blast { .. } | Hazard::Meteor { .. } => true, Hazard::Volcano { erupt, .. } => *erupt > 0, _ => false };
        if self.tick < self.shaped + 12 || self.hazards.iter().any(shaking) { return; }
        if self.tick % 64 == 32 { self.drain_strays(); }
        let mut r = self.tick as usize % ROUND;
        while r < self.map.rivers.len() {
            if let Some(i) = self.river_breaks(r) { self.turn_river(r, i); }
            r += ROUND;
        }
    }

    /// The first cell of a river where the water could not stay or could not have come from the cell before, or the number
    /// of its cells if all is well but it leads nowhere.
    pub fn river_breaks(&self, r: usize) -> Option<usize> {
        let (m, river) = (&self.map, &self.map.rivers[r]);
        let n = river.path.len();
        let level = |i: usize| m.water[river.path[i] as usize];
        let broken = (0..n).find(|&i| {
            let (c, w) = (river.path[i] as usize, level(i));
            if w <= NO_WATER { return true; }
            // Lakes on the way and the sea look after themselves.
            if i == 0 || i + 1 == n || m.flow[c] == [0, 0] { return false; }
            let before = level(i - 1);
            if before > NO_WATER && w > before + 0.15 { return true; }
            // Dry ground beside it must not lie lower than the river does a few steps on.
            if i % 2 == 0 { return false; }
            let ahead = (i..=(i + 6).min(n - 1)).map(level).filter(|w| *w > NO_WATER).fold(w, f32::min);
            let (p, d) = (m.center(c), girth(river.flow, i) + 0.9);
            [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)].iter().any(|&(x, y)| {
                let q = p + glam::vec2(x, y) * d;
                if !m.inside(q) { return false; }
                let q = m.cell(q);
                m.water[q] <= NO_WATER && m.height[q] < ahead - 0.35
            })
        });
        broken.or_else(|| (!self.river_arrives(r)).then_some(n))
    }
    /// Whether a river gets to the sea, to the edge of the world or into another river and does not run in a circle. If the
    /// other one leads nowhere, that is for the other one to mend.
    fn river_arrives(&self, r: usize) -> bool {
        let mut at = r;
        for _ in 0..self.map.rivers.len() {
            let Some(&c) = self.map.rivers[at].path.last() else { return at != r };
            if self.map.water[c as usize] == 0.0 || self.at_edge(c as usize) { return true; }
            let Some(next) = self.flows_into(at) else { return at != r };
            if next == r { return false; }
            at = next;
        }
        true
    }
    /// The river in which another one ends: the lowest that goes on from there.
    fn flows_into(&self, r: usize) -> Option<usize> {
        let m = &self.map;
        let c = *m.rivers[r].path.last()? as usize;
        let (w, p, still) = (m.water[c], m.center(c), m.flow[c] == [0, 0]);
        let mut best: Option<(f32, usize)> = None;
        for (k, v) in m.rivers.iter().enumerate() {
            if k == r { continue; }
            for (i, &q) in v.path[..v.path.len().max(1) - 1].iter().enumerate() {
                let q = q as usize;
                if (still && m.water[q] == w && m.flow[q] == [0, 0] || m.center(q).distance(p) < girth(v.flow, i) + 1.6) && best.is_none_or(|b| m.water[q] < b.0) { best = Some((m.water[q], k)); }
            }
        }
        best.map(|b| b.1)
    }
    fn at_edge(&self, c: usize) -> bool { let (x, y) = self.map.xy(c); x == 0 || y == 0 || x as usize == self.map.w - 1 || y as usize == self.map.h - 1 }

    /// Leads a river that breaks at the `i`th cell of its course into another bed.
    pub fn turn_river(&mut self, r: usize, i: usize) {
        let mut river = self.map.rivers.remove(r);
        // With its spring buried, a river begins where there is still water.
        if i == 0 {
            let first = river.path.iter().position(|&c| self.map.water[c as usize] > NO_WATER && self.map.water[c as usize] != 0.0).unwrap_or(river.path.len());
            let rest = river.path.split_off(first);
            let ran = std::mem::replace(&mut river.path, rest);
            if river.path.len() >= 8 { self.run_dry(&ran, &river); self.map.rivers.insert(r, river); }
            else { let all = [ran, river.path].concat(); self.run_dry(&all, &River { path: vec![], flow: 0.0 }); }
            return;
        }
        let ran = river.path.split_off(i);
        self.run_dry(&ran, &river);
        let from = river.path[i - 1] as usize;
        let (own, held) = self.waters(&river);
        let way = self.way_down(from, &own, &held);
        let lake = self.pour(&mut river, &way, &own);
        self.map.rivers.insert(r, river);
        let pos = self.map.center(from);
        let past = self.tick.saturating_sub(YEAR * 4);
        if let Some(t) = self.nearest_town(pos, 46.0) && !self.chronicle.since(past, |f| matches!(f, Fact::RiverTurned { .. })) {
            let near = self.town_name(t);
            self.note(pos, 2, Id::NONE, Fact::RiverTurned { near, lake });
        }
    }

    /// Marks the water that belongs to a river, with the lakes it runs through.
    fn river_water(&self, v: &River, mine: &mut [bool]) {
        let m = &self.map;
        for (i, &c) in v.path.iter().enumerate() {
            let c = c as usize;
            if m.water[c] == 0.0 || m.water[c] <= NO_WATER { continue; }
            if m.flow[c] != [0, 0] { for (q, _) in m.disc(m.center(c), girth(v.flow, i) + 0.8) { if m.water[q] > NO_WATER && m.flow[q] != [0, 0] { mine[q] = true; } } continue; }
            let mut open = vec![c];
            while let Some(c) = open.pop() {
                if mine[c] { continue; }
                mine[c] = true;
                open.extend(m.neighbors4(c).filter(|&q| !mine[q] && m.flow[q] == [0, 0] && m.water[q] == m.water[c]));
            }
        }
    }
    /// The water above the end of a river, its own and that of everything that flows into it, and the water of all others.
    fn waters(&self, river: &River) -> (Vec<bool>, Vec<bool>) {
        let (mut own, mut held) = (vec![false; self.map.len()], vec![false; self.map.len()]);
        self.river_water(river, &mut own);
        let mut others: Vec<&River> = self.map.rivers.iter().collect();
        while let Some(k) = others.iter().position(|v| v.path.last().is_some_and(|&c| own[c as usize])) { let v = others.remove(k); self.river_water(v, &mut own); }
        for v in others { self.river_water(v, &mut held); }
        (own, held)
    }
    /// Takes the water out of a bed that nothing feeds any more.
    fn run_dry(&mut self, ran: &[u32], left: &River) {
        if ran.is_empty() { return; }
        let mut kept = vec![false; self.map.len()];
        self.river_water(left, &mut kept);
        for v in &self.map.rivers { self.river_water(v, &mut kept); }
        let mut dry: Vec<usize> = ran.iter().flat_map(|&c| self.map.disc(self.map.center(c as usize), 3.6)).map(|x| x.0).filter(|&q| !kept[q] && self.map.flow[q] != [0, 0] && self.map.water[q] > NO_WATER).collect();
        dry.sort_unstable();
        dry.dedup();
        self.drain(&dry);
    }
    /// Running water that belongs to no river is left over from something and seeps away.
    fn drain_strays(&mut self) {
        let m = &self.map;
        let mut near = vec![false; m.len()];
        for v in &m.rivers { for (i, &c) in v.path.iter().enumerate() { for (q, _) in m.disc(m.center(c as usize), girth(v.flow, i) + 2.4) { near[q] = true; } } }
        let dry: Vec<usize> = (0..m.len()).filter(|&c| !near[c] && m.flow[c] != [0, 0] && m.water[c] > NO_WATER).collect();
        self.drain(&dry);
    }
    fn drain(&mut self, cells: &[usize]) {
        for &q in cells { self.map.water[q] = NO_WATER; self.map.flow[q] = [0; 2]; }
        for &q in cells { self.after_water(q); }
        // An empty bed below the level of the sea belongs to the sea.
        self.let_sea_in(cells.iter().copied().filter(|&q| self.map.height[q] < -0.05 && self.map.neighbors4(q).any(|n| self.map.water[n] == 0.0)).collect());
    }

    /// From the end of a river downhill to the sea or to water that leads there, over the lowest pass out of every hollow.
    fn way_down(&self, from: usize, own: &[bool], held: &[bool]) -> Vec<u32> {
        let m = &self.map;
        let key = |c: usize| (m.height[c].max(m.water[c]) * 1024.0) as i64;
        let mut heap = BinaryHeap::from([Reverse((key(from), 0u32, from as u32))]);
        let mut parent = vec![u32::MAX; m.len()];
        parent[from] = from as u32;
        let mut n = 0u32;
        while let Some(Reverse((_, _, c))) = heap.pop() {
            n += 1;
            let mut c = c as usize;
            if c != from && (m.water[c] == 0.0 || held[c] && !own[c] || self.at_edge(c)) {
                let mut way = vec![c as u32];
                while c != from { c = parent[c] as usize; way.push(c as u32); }
                way.reverse();
                return way;
            }
            for i in m.neighbors8(c) { if parent[i] == u32::MAX { parent[i] = c as u32; heap.push(Reverse((key(i), n, i as u32))); } }
        }
        vec![from as u32]
    }

    /// Lets a river run on along `way`, which starts at its last cell, as far as the water gets today: a hollow has to fill up
    /// first. Tells whether there is one.
    fn pour(&mut self, river: &mut River, way: &[u32], own: &[bool]) -> bool {
        if way.len() < 2 { return false; }
        let from = way[0] as usize;
        let mut level = self.map.water[from];
        // The level at which the water gets over everything still ahead of it.
        let mut top = vec![f32::MIN; way.len()];
        let mut most = f32::MIN;
        for i in (1..way.len()).rev() {
            let c = way[i] as usize;
            most = most.max(if self.map.water[c] > NO_WATER { self.map.water[c] } else { self.map.height[c] - 0.16 });
            top[i] = most;
        }
        let brim = top[1].min(level.max(self.map.height[from] + DEEP));
        if brim > level + 0.02 {
            // Dammed up: the lake rises, the slower the larger it is.
            let still = |w: &World, l: f32| w.hollow(from, l);
            if let Some(cells) = still(self, level + 0.04) {
                let to = (level + (river.flow * 0.3 / cells.len() as f32).clamp(0.04, 0.4)).min(brim);
                if let Some(cells) = still(self, to) {
                    self.flood_hollow(&cells, to);
                    if to < top[1] - 0.02 { return true; }
                    level = to;
                }
            }
        }
        // Over the pass, or through it if there is no holding the water.
        let mut base: BTreeMap<usize, f32> = BTreeMap::new();
        let mut end = way.len();
        for i in 1..way.len() {
            let c = way[i] as usize;
            level = level.min(top[i]);
            let (wet, h) = (self.map.water[c] > NO_WATER, self.map.height[c]);
            if !own[c] && i + 1 < way.len() && if wet { self.map.flow[c] == [0, 0] && level > self.map.water[c] + 0.02 } else { level > h + 0.45 } {
                // A hollow ahead: the river runs down to its lowest place and begins to fill it.
                let deep = |k: usize| self.map.surface(way[k] as usize) - self.map.flood[way[k] as usize];
                let last = (i..way.len()).find(|&k| deep(k) > level - 0.1).unwrap_or(way.len());
                let low = (i..last).min_by(|&a, &b| deep(a).total_cmp(&deep(b))).unwrap_or(i);
                for k in i..=low { let c = way[k] as usize; level = level.min(deep(k) - if self.map.water[c] > NO_WATER { 0.0 } else { 0.16 }); base.insert(c, level + 0.16); }
                end = low + 1;
                break;
            }
            base.insert(c, level + 0.16);
        }
        let skip = river.path.len();
        river.path.extend_from_slice(&way[1..end]);
        let mut cells: Vec<usize> = way[..end].iter().flat_map(|&c| self.map.disc(self.map.center(c as usize), 6.0)).map(|x| x.0).collect();
        carve(&mut self.map, &river.path, skip, |_| river.flow, |c| base.get(&c).copied().unwrap_or(f32::MAX));
        cells.sort_unstable();
        cells.dedup();
        self.wetted(&cells);
        end < way.len()
    }
    /// Beside this cell of a lake the shore has sunk. The water spreads over whatever lies lower. Where it can get away, to the
    /// sea, over the edge of the world or into a river further down, the lake falls to the height of the pass, and what was
    /// above it pours out. A river fills what is dug beside it; if that leads anywhere, the river itself will turn.
    pub(crate) fn break_shore(&mut self, by: usize) {
        let level = self.map.water[by];
        if level <= 0.0 { return; }
        let m = &self.map;
        let runs = m.flow[by] != [0, 0];
        let mut seen = vec![false; m.len()];
        seen[by] = true;
        let mut own = vec![by];
        let mut k = 0;
        while k < own.len() && !runs { for q in m.neighbors4(own[k]) { if !seen[q] && m.water[q] == level && m.flow[q] == [0, 0] { seen[q] = true; own.push(q); } } k += 1; }
        // Over dry ground, the lowest way first. The first way out that turns up has the lowest pass.
        let key = |h: f32| (h * 1024.0) as i64;
        let mut heap = BinaryHeap::new();
        for &c in &own { for q in m.neighbors4(c) { if !seen[q] && m.water[q] <= NO_WATER && m.height[q] < level - 0.02 { seen[q] = true; heap.push(Reverse((key(m.height[q]), q as u32))); } } }
        let (mut wet, mut pass) = (vec![], None);
        'out: while let Some(Reverse((high, c))) = heap.pop() {
            let c = c as usize;
            wet.push(c);
            if wet.len() > LAKE { pass = Some(high as f32 / 1024.0); break; }
            for q in m.neighbors4(c) {
                if seen[q] { continue; }
                let w = m.water[q];
                if self.at_edge(q) || w > NO_WATER && w < level - 0.3 { pass = Some((high as f32 / 1024.0).max(w)); break 'out; }
                if w > NO_WATER || m.height[q] >= level - 0.02 { continue; }
                seen[q] = true;
                heap.push(Reverse((high.max(key(m.height[q])), q as u32)));
            }
        }
        if runs {
            if pass.is_none() { for &c in &wet { self.map.water[c] = level; self.map.flow[c] = [0; 2]; self.map.flood[c] = 0.0; } self.wetted(&wet); }
            return;
        }
        let room = |c: usize, l: f32| (l - m.height[c]).max(0.0);
        let to = match pass {
            Some(p) => p.max(0.02),
            // What fills the hollow is missing in the lake. A river that runs through it makes up for that in time.
            None => { let less = wet.iter().map(|&c| room(c, level)).sum::<f32>() / (own.len() + wet.len()) as f32; if less < 0.03 { level } else { (level - less).max(wet.iter().map(|&c| m.height[c]).fold(level, f32::min) + 0.1) } }
        };
        let to = to.min(level);
        let left = own.iter().filter(|&&c| m.height[c] < to - 0.05).count();
        // What was above the pass runs through the breach.
        let mut out = if pass.is_some() { own.iter().map(|&c| room(c, level) - if left >= 7 { room(c, to) } else { 0.0 }).sum::<f32>() } else { 0.0 };
        let mut all = own;
        if pass.is_none() { all.append(&mut wet); }
        for &c in &all {
            let deep = level - self.map.height[c];
            self.map.flow[c] = [0; 2];
            if left >= 7 && self.map.height[c] < to - 0.02 { self.map.water[c] = to; self.map.flood[c] = 0.0; } else if self.map.water[c] > NO_WATER { self.map.water[c] = NO_WATER; self.add_flood(c, deep.max(0.0)); out -= deep.max(0.0); }
        }
        for c in wet { if out <= 0.0 { break; } let d = (level - self.map.height[c]).clamp(0.0, 1.4); self.add_flood(c, d); out -= d; }
        self.wetted(&all);
    }
    /// The cells that still water of a level covers around a place, or `None` if it does not hold.
    fn hollow(&self, from: usize, level: f32) -> Option<Vec<usize>> {
        let m = &self.map;
        let low = |c: usize| m.height[c] < level - 0.02 && m.water[c] < level - 0.001;
        let mut seen = std::collections::BTreeSet::from([from]);
        let mut open = vec![from];
        while let Some(c) = open.pop() {
            if m.water[c] == 0.0 || seen.len() > LAKE || self.at_edge(c) { return None; }
            for i in m.neighbors4(c) { if low(i) && seen.insert(i) { open.push(i); } }
        }
        Some(seen.into_iter().collect())
    }
    fn flood_hollow(&mut self, cells: &[usize], level: f32) {
        for &c in cells { self.map.water[c] = level; self.map.flow[c] = [0; 2]; self.map.flood[c] = 0.0; }
        self.wetted(cells);
    }
    /// After water has found its place: nothing grows or stands in it, and its banks turn green.
    pub(crate) fn wetted(&mut self, cells: &[usize]) {
        for &c in cells {
            self.map.classify(c);
            if self.map.is_water(c) { self.clear_cell(c); self.break_building_at(c); }
            else { self.map.moist[c] = self.map.moist[c].max(150); self.map.fert[c] = self.map.fert[c].saturating_add(25); }
            self.map.mark_wide(c, 0xff);
        }
        self.land_stale = true;
    }
}
