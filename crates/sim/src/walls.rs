//! Walls around towns: where they run, how breaches are closed, and what is taken down because it protects nobody.
//! Seen from the middle of its town, a wall stands in every direction once. So it can neither cross itself nor pile up.
use crate::model::*;
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// Between two pieces that are this far apart nobody gets through.
const TOUCH: f32 = 0.35;
/// How far a piece may stand beside the line, to go around a house.
const ASIDE: [f32; 10] = [-2.0, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, 2.0, 2.5];
/// Fewer pieces than this protect nobody.
const SCRAP: usize = 4;
/// Rock as steep as this is a wall by itself.
const CLIFF: f32 = 1.9;

pub fn is_wall(k: Kind) -> bool { matches!(k, Kind::Wall | Kind::Tower | Kind::Gate) }

/// A piece of wall that stands, and where it is seen from the middle of the town.
struct Part { id: Id, at: Vec2, half: f32, kind: Kind, turn: f32, far: f32 }
impl Part { fn gap(&self, o: &Part) -> f32 { self.at.distance(o.at) - self.half - o.half } }
fn between(a: f32, b: f32) -> f32 { (a - b + PI).rem_euclid(TAU) - PI }

/// Around a corner one piece does not reach the next: one more stands between them.
fn corner(a: Vec2, b: Vec2) -> Option<(Vec2, f32, Kind)> { (1.3..2.4).contains(&a.distance(b)).then(|| ((a + b) * 0.5, m::atan2(b.y - a.y, b.x - a.x), Kind::Wall)) }

/// What a wall has to keep away from.
struct Limits { middle: Vec2, r: f32, doors: Vec<Vec2>, /** Places and sizes of the towns around. */ towns: Vec<(Vec2, f32)>, /** Pieces of their walls. */ walls: Vec<Vec2> }
impl Limits {
    /// How much farther inside the land of another town a place lies than in that of this one: over one it is theirs.
    fn foreign(&self, p: Vec2) -> f32 { let own = p.distance(self.middle) / self.r; self.towns.iter().map(|&(q, r)| own / (p.distance(q) / r).max(0.01)).fold(0.0, f32::max) }
    fn beside(&self, p: Vec2, far: f32) -> bool { self.walls.iter().any(|q| q.distance_squared(p) < far * far) }
}

impl World {
    fn parts(&self, id: Id) -> Vec<Part> {
        let t = &self.towns[id];
        t.buildings.iter().filter_map(|&b| self.buildings.get(b).filter(|x| is_wall(x.kind)).map(|x| (b, x))).map(|(b, x)| { let d = x.pos - t.pos; Part { id: b, at: x.pos, half: x.kind.half(), kind: x.kind, turn: m::atan2(d.y, d.x), far: d.length().max(1.0) } }).collect()
    }
    fn limits(&self, id: Id) -> Limits {
        let t = &self.towns[id];
        let near: Vec<&Town> = self.towns.iter().filter(|(i, u)| *i != id && !u.moving && u.pos.distance(t.pos) < (t.radius + u.radius) * 1.3 + 6.0).map(|x| x.1).collect();
        let walls = near.iter().flat_map(|u| u.buildings.iter()).filter_map(|&b| self.buildings.get(b)).filter(|b| is_wall(b.kind)).map(|b| b.pos).chain(near.iter().flat_map(|u| u.ring.iter().map(|p| p.0)));
        // Where people go in and out no wall belongs.
        let doors = t.buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| !is_wall(b.kind))).filter_map(|b| self.door(b)).collect();
        Limits { middle: t.pos, r: t.radius.max(1.0), doors, walls: walls.collect(), towns: near.iter().map(|u| (u.pos, u.radius.max(1.0))).collect() }
    }
    /// Dry and free ground on this side of the border, not before a door and not beside a wall of the neighbours.
    fn room_for_wall(&self, l: &Limits, p: Vec2) -> bool {
        if !self.map.inside(p) { return false; }
        let c = self.map.cell(p);
        self.map.depth(c) < 0.05 && self.map.occ[c] == 0 && self.map.pitch(c) < CLIFF && l.doors.iter().all(|x| x.distance_squared(p) > 0.8) && l.foreign(p) < 1.0 && !l.beside(p, 2.2)
    }
    /// The planned pieces for which there is no longer any room, because another town has grown or built its own wall there.
    pub(crate) fn strike_walls(&mut self, id: Id) {
        if self.towns[id].ring.is_empty() { return; }
        let l = self.limits(id);
        self.towns[id].ring.retain(|p| l.foreign(p.0) < 1.12 && !l.beside(p.0, 1.6));
    }
    /// Places for pieces along a line of points a step apart. Where a house is in the way they turn aside in good time instead of
    /// jumping there and back. Nothing where there is no room.
    fn trace(&self, l: &Limits, line: &[Vec2], round: bool) -> Vec<Option<Vec2>> {
        const K: usize = ASIDE.len();
        let n = line.len();
        let at = |i: usize, k: usize| {
            let (a, b) = if round { (line[(i + n - 1) % n], line[(i + 1) % n]) } else { (line[i.max(1) - 1], line[(i + 1).min(n - 1)]) };
            let d = (b - a).normalize_or(Vec2::X);
            // Outwards, seen from a line that runs around the town.
            line[i] + vec2(d.y, -d.x) * ASIDE[k]
        };
        let free: Vec<[bool; K]> = (0..n).map(|i| std::array::from_fn(|k| self.room_for_wall(l, at(i, k)))).collect();
        // A closed line is best cut where nothing can stand anyway.
        let cut = if round { (0..n).find(|&i| !free[i].contains(&true)).or((0..n).find(|&i| free[i][4])).unwrap_or(0) } else { 0 };
        let mut best = vec![[(f32::MAX, 0u8); K]; n];
        for j in 0..n {
            let i = (cut + j) % n;
            for k in (0..K).filter(|&k| free[i][k]) {
                let own = ASIDE[k].abs() * 0.3;
                let from = if j == 0 { None } else { (0..K).filter(|&q| best[j - 1][q].0 < f32::MAX).map(|q| (best[j - 1][q].0 + (ASIDE[k] - ASIDE[q]).powi(2) * 2.0, q as u8)).min_by(|a, b| a.0.total_cmp(&b.0)) };
                best[j][k] = from.map_or((own, k as u8), |(c, q)| (c + own, q));
            }
        }
        let mut out = vec![None; n];
        let mut want: Option<usize> = None;
        for j in (0..n).rev() {
            let k = want.or_else(|| (0..K).filter(|&k| best[j][k].0 < f32::MAX).min_by(|&a, &b| best[j][a].0.total_cmp(&best[j][b].0)));
            let Some(k) = k else { continue };
            let i = (cut + j) % n;
            out[i] = Some(at(i, k));
            want = (j > 0 && best[j - 1].iter().any(|b| b.0 < f32::MAX)).then_some(best[j][k].1 as usize);
        }
        out
    }

    /// Draws a wall around everything that stands, with gates where the paths lead out.
    pub(crate) fn plan_walls(&mut self, id: Id) {
        // What is left of an older one would only be in the way.
        for p in self.parts(id) { self.pull_down(id, p.id); }
        let t = &self.towns[id];
        let c = t.pos;
        const N: usize = 48;
        let mut reach = [5.0f32; N];
        for b in t.buildings.iter().filter_map(|&b| self.buildings.get(b)) {
            let d = b.pos - c;
            let l = d.length();
            if l < 0.5 || l > t.radius * 0.95 { continue; }
            let a = m::atan2(d.y, d.x).rem_euclid(TAU) / TAU * N as f32;
            for k in -3i32..=3 { let i = (a as i32 + k).rem_euclid(N as i32) as usize; reach[i] = reach[i].max(l + b.kind.half() + 1.7 - (k * k) as f32 * 0.12); }
        }
        for _ in 0..5 { let o = reach; for i in 0..N { reach[i] = reach[i].max((o[(i + 1) % N] + o[(i + N - 1) % N]) * 0.5 - 0.05).max(o[i] * 0.5 + (o[(i + 1) % N] + o[(i + N - 1) % N]) * 0.25); } }
        let at = |x: f32| { let f = x.rem_euclid(N as f32); let i = f as usize % N; let r = lerp(reach[i], reach[(i + 1) % N], f.fract()); let a = x / N as f32 * TAU; c + vec2(m::cos(a), m::sin(a)) * r };
        let mut line = vec![];
        let mut x = 0.0f32;
        while x < N as f32 {
            let p = at(x);
            line.push(p);
            // Advance by one unit of length along the curve.
            let mut dx = 0.05; while at(x + dx).distance(p) < 1.0 && dx < 3.0 { dx += 0.02; }
            x += dx;
        }
        // The last point may lie on the first one.
        if line.len() > 2 && line[0].distance(line[line.len() - 1]) < 0.6 { line.pop(); }
        let way = self.trace(&self.limits(id), &line, true);
        // A stretch ends in a tower, by the water or against a cliff; scraps of two or three pieces protect nobody.
        let n = way.len();
        let mut ring = vec![];
        let mut since_gate = 9;
        for i in 0..n {
            let Some(at) = way[i] else { continue };
            let run = |step: usize| (1..SCRAP).take_while(|k| way[(i + k * step) % n].is_some()).count();
            let (ahead, behind) = (run(1), run(n - 1));
            if ahead + behind + 1 < SCRAP { continue; }
            let c = self.map.cell(at);
            since_gate += 1;
            let end = ahead == 0 || behind == 0;
            let gate = !end && (since_gate > 14 && (self.map.road[c] != 0 || self.map.wear[c] > 45) || since_gate > 34);
            let kind = if gate { since_gate = 0; Kind::Gate } else if end || i % 8 == 0 { Kind::Tower } else { Kind::Wall };
            let (a, b) = (way[(i + n - 1) % n].unwrap_or(at), way[(i + 1) % n].unwrap_or(at));
            ring.push((at, m::atan2(b.y - a.y, b.x - a.x), kind));
            ring.extend(corner(at, b));
        }
        let t = &mut self.towns[id];
        t.ring = ring;
        t.walled = true;
    }
    /// Half of the stone of a piece that is taken down can be used again.
    fn pull_down(&mut self, town: Id, piece: Id) {
        let Some(b) = self.buildings.get(piece) else { return };
        let stone = b.kind.cost(b.epoch).1 * b.done * 0.5;
        self.towns[town].stock[Good::Stone as usize] += stone;
        self.remove_building(piece);
    }

    /// Closes the breaches that wars and disasters have left. Of a wall that is mostly gone nothing is kept in mind.
    pub(crate) fn mend_walls(&mut self, id: Id) {
        self.tidy_walls(id);
        if !self.towns[id].ring.is_empty() { return; }
        let parts = self.parts(id);
        if parts.len() < 14 { self.towns[id].walled = false; return; }
        if self.towns[id].stock[Good::Stone as usize] < 40.0 { return; }
        let c = self.towns[id].pos;
        let mean = parts.iter().map(|p| p.far).sum::<f32>() / parts.len() as f32;
        // How far away the wall is in every direction; nothing where it is missing.
        let n = ((mean * TAU / 0.35) as usize).max(48);
        let mut far = vec![0.0f32; n];
        for p in &parts {
            let wide = (p.half + TOUCH) / p.far;
            let (a, b) = (((p.turn - wide) / TAU * n as f32).ceil() as i32, ((p.turn + wide) / TAU * n as f32).floor() as i32);
            for k in a..=b { let f = &mut far[k.rem_euclid(n as i32) as usize]; *f = f.max(p.far); }
        }
        let Some(first) = far.iter().position(|f| *f > 0.0) else { return };
        let limits = self.limits(id);
        let mut ring: Vec<(Vec2, f32, Kind)> = vec![];
        let mut j = 0;
        while j < n {
            let hole = (j..n).take_while(|j| far[(first + j) % n] == 0.0).count();
            if hole == 0 { j += 1; continue; }
            let (ra, rb) = (far[(first + j - 1) % n], far[(first + j + hole) % n]);
            let from = (first + j) as f32 - 0.5;
            let turn = |k: f32| (from + k * hole as f32) / n as f32 * TAU;
            // What is open between the last pieces on both sides, whose edges count as covered.
            let long = vec2(hole as f32 / n as f32 * TAU * (ra + rb) * 0.5, ra - rb).length() + TOUCH * 2.0;
            j += hole;
            if !(0.7..12.0).contains(&long) { continue; }
            let count = (long + 0.4).max(1.0) as usize;
            let line: Vec<Vec2> = (0..count).map(|k| { let f = (k as f32 + 0.5) / count as f32; let (a, r) = (turn(f), lerp(ra, rb, f)); c + vec2(m::cos(a), m::sin(a)) * r }).collect();
            let wet = line.iter().any(|&p| self.map.depth(self.map.cell(p)) >= 0.05);
            let way = self.trace(&limits, &line, false);
            for i in 0..count {
                let Some(at) = way[i] else { continue };
                // By the water a wall ends on purpose. Only a long stretch is worth the stones there.
                let run = 1 + (i + 1..count).take_while(|&k| way[k].is_some()).count() + (0..i).rev().take_while(|&k| way[k].is_some()).count();
                if wet && run < SCRAP { continue; }
                let (a, b) = (way[i.max(1) - 1].unwrap_or(at), way[(i + 1).min(count - 1)].unwrap_or(at));
                let d = if a == b { let t = turn((i as f32 + 0.5) / count as f32); vec2(-m::sin(t), m::cos(t)) } else { b - a };
                ring.push((at, m::atan2(d.y, d.x), Kind::Wall));
                ring.extend(corner(at, b));
            }
        }
        self.towns[id].ring = ring;
    }

    /// Takes down what runs through the town next door, stands in a heap or is left over, and turns what remains into line.
    fn tidy_walls(&mut self, id: Id) {
        let mut parts = self.parts(id);
        let building = !self.towns[id].ring.is_empty();
        let l = self.limits(id);
        let mut gone: Vec<Id> = vec![];
        let drop = |parts: &mut Vec<Part>, gone: &mut Vec<Id>, bad: &dyn Fn(&Part) -> bool| parts.retain(|p| { let b = bad(p); if b { gone.push(p.id); } !b });
        // Borders move a little as towns grow, so there is some leeway. Of two walls side by side the one deeper in the land of the
        // other town goes.
        drop(&mut parts, &mut gone, &|p| { let f = l.foreign(p.at); f > 1.25 || f > 1.0 && l.beside(p.at, 1.6) || self.map.pitch(self.map.cell(p.at)) > CLIFF + 0.3 });
        // The usual distance from the middle around here. Farthest from it stands what goes first.
        let usual: Vec<f32> = parts.iter().map(|p| { let mut v: Vec<f32> = parts.iter().filter(|q| between(q.turn, p.turn).abs() * p.far < 6.0).map(|q| q.far).collect(); v.sort_by(|a, b| a.total_cmp(b)); (p.far - v[v.len() / 2]).abs() }).collect();
        let mut order: Vec<usize> = (0..parts.len()).collect();
        order.sort_by(|&a, &b| (parts[a].kind != Kind::Wall).cmp(&(parts[b].kind != Kind::Wall)).then(usual[b].total_cmp(&usual[a])).then(parts[a].id.cmp(&parts[b].id)));
        let next: Vec<Vec<usize>> = parts.iter().map(|p| (0..parts.len()).filter(|&k| parts[k].id != p.id && p.gap(&parts[k]) < TOUCH).collect()).collect();
        let mut there = vec![true; parts.len()];
        // Where two lines run side by side, the first piece opens the loop, and one of them comes apart from there.
        loop {
            let mut any = false;
            for &i in &order {
                if !there[i] { continue; }
                // Nobody could walk in where it stood...
                let p = &parts[i];
                let shut = |turn: f32| (0..parts.len()).any(|k| k != i && there[k] && between(parts[k].turn, turn).abs() * parts[k].far < parts[k].half + 0.2);
                let edge = p.half * 0.8 / p.far;
                if !shut(p.turn - edge) || !shut(p.turn + edge) { continue; }
                // ...and the pieces beside it hold together without it.
                let beside: Vec<usize> = next[i].iter().copied().filter(|&k| there[k]).collect();
                if beside.len() > 1 {
                    let mut seen = vec![false; parts.len()];
                    (seen[i], seen[beside[0]]) = (true, true);
                    let mut open = vec![beside[0]];
                    while let Some(a) = open.pop() { for &b in &next[a] { if there[b] && !seen[b] { seen[b] = true; open.push(b); } } }
                    if beside.iter().any(|&k| !seen[k]) { continue; }
                }
                (there[i], any) = (false, true);
            }
            if !any { break; }
        }
        let mut k = 0;
        parts.retain(|p| { k += 1; if !there[k - 1] { gone.push(p.id); } there[k - 1] });
        // Stretches that are too short, or that stand behind a longer one all the way.
        let n = parts.len();
        let mut group: Vec<usize> = (0..n).collect();
        fn root(g: &[usize], mut i: usize) -> usize { while g[i] != i { i = g[i]; } i }
        for a in 0..n { for b in a + 1..n { if parts[a].gap(&parts[b]) < 1.0 { let (x, y) = (root(&group, a), root(&group, b)); if x != y { group[x.max(y)] = x.min(y); } } } }
        let of: Vec<usize> = (0..n).map(|i| root(&group, i)).collect();
        let size = |r: usize| of.iter().filter(|x| **x == r).count();
        let largest = (0..n).filter(|&i| of[i] == i).max_by_key(|&r| (size(r), std::cmp::Reverse(r)));
        let mut idle = vec![false; n];
        for r in (0..n).filter(|&i| of[i] == i) {
            let behind = (0..n).filter(|&i| of[i] == r && Some(r) != largest && (0..n).any(|k| of[k] != r && size(of[k]) > size(r) && between(parts[k].turn, parts[i].turn).abs() * parts[k].far < parts[k].half + 0.3)).count();
            // A wall that is still being built begins with a single piece.
            if size(r) < SCRAP && !building || behind * 10 > size(r) * 8 { for i in 0..n { idle[i] |= of[i] == r; } }
        }
        let mut k = 0;
        parts.retain(|p| { k += 1; if idle[k - 1] { gone.push(p.id); } !idle[k - 1] });
        for b in gone { self.pull_down(id, b); }
        // Every piece looks along the line from one neighbour to the other.
        for p in parts.iter().filter(|p| p.kind != Kind::Tower) {
            let near: Vec<Vec2> = parts.iter().filter(|q| q.id != p.id && p.gap(q) < 1.0).map(|q| q.at).collect();
            let mut best: Option<(f32, Vec2)> = None;
            for (i, a) in near.iter().enumerate() { for b in &near[i + 1..] { let d = *b - *a; if best.is_none_or(|x| d.length_squared() > x.0) { best = Some((d.length_squared(), d)); } } }
            if best.is_none() { best = near.first().map(|a| (0.0, *a - p.at)); }
            let Some((_, d)) = best else { continue };
            let b = &mut self.buildings[p.id];
            // Seen from outside or from inside, a wall is the same; a gate opens outwards.
            let a = m::atan2(d.y, d.x);
            let a = if between(a, b.angle).abs() > PI * 0.5 { a + PI } else { a };
            if between(a, b.angle).abs() > 0.05 { b.angle = a; }
        }
    }
}
