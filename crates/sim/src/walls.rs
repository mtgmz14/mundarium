//! Walls around towns: where they run, how breaches are closed, and what is taken down because it protects nobody.
//! Seen from the middle of its town, a wall stands in every direction once. So it can neither cross itself nor pile up.
use crate::bridge::{over_water, planked};
use crate::map::SHUT;
use crate::model::*;
use crate::path::DAMP;
use crate::rail::{PLATFORM, YARD};
use crate::util::*;
use crate::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// Between two pieces that are this far apart nobody gets through.
const TOUCH: f32 = 0.35;
/// How far a piece may stand beside the line, to go around a house.
const ASIDE: [f32; 10] = [-2.0, -1.5, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5, 2.0, 2.5];
/// Fewer pieces than this protect nobody.
const SCRAP: usize = 5;
/// Nor do fewer than this with nothing but water around them: two towers and a gate on a spit of land in the river are a riddle
/// and not a wall. `ALOOF` is how far away the next piece is at least.
const LONE: usize = 8;
const ALOOF: f32 = 4.0;
/// Rock as steep as this is a wall by itself, and on a steeper slope a real one would come apart into slabs.
const CLIFF: f32 = 1.0;
/// So far from the middle of a railway the pieces on both sides of it stand, and nearer than this none may stay: a train is
/// broad, and half a piece reaches towards it.
const SIDING: f32 = 1.10;
const BRUSH: f32 = 0.95;
/// Two gates are at least so many pieces apart.
const APART: usize = 8;
/// Nobody opens a gate where the land rises or falls by more than this on the first four steps outside.
const BRINK: f32 = 3.2;
/// Wear on the top of a wall that shows that a gate is missed there.
const MISSED: u32 = 40;
/// What a gate at a bridge is worth: more than one on any street.
const BRIDGE: u32 = 5000;
/// Over a gap wider than this nobody guesses where the wall once ran.
const GAP: f32 = 40.0;

pub fn is_wall(k: Kind) -> bool { matches!(k, Kind::Wall | Kind::Tower | Kind::Gate) }

/// A piece of wall that stands, and where it is seen from the middle of the town.
struct Part { id: Id, at: Vec2, half: f32, kind: Kind, turn: f32, far: f32 }
impl Part { fn gap(&self, o: &Part) -> f32 { self.at.distance(o.at) - self.half - o.half } }
fn between(a: f32, b: f32) -> f32 { (a - b + PI).rem_euclid(TAU) - PI }

/// Which pieces belong together, by the first piece of each stretch, and the longest stretch.
fn stretches(parts: &[Part]) -> (Vec<usize>, Option<usize>) {
    let n = parts.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &[usize], mut i: usize) -> usize { while g[i] != i { i = g[i]; } i }
    for a in 0..n { for b in a + 1..n { if parts[a].gap(&parts[b]) < 1.0 { let (x, y) = (root(&group, a), root(&group, b)); if x != y { group[x.max(y)] = x.min(y); } } } }
    let of: Vec<usize> = (0..n).map(|i| root(&group, i)).collect();
    let mut size = vec![0; n];
    for &r in &of { size[r] += 1; }
    let largest = (0..n).filter(|&i| of[i] == i).max_by_key(|&r| (size[r], std::cmp::Reverse(r)));
    (of, largest)
}
/// The pieces that make the best wall: the line once around the town with the smallest gaps that has the most room and the most
/// houses inside.
fn outline(parts: &[Part], middle: Vec2, houses: &[Vec2]) -> Vec<bool> {
    let n = parts.len();
    if n < 3 { return vec![true; n]; }
    // What lies inside is worth as much as a wall without a gap on two thirds of the way. So a small ring in the middle of the
    // town does not count for more than the great one that has an opening by the water.
    let mut far: Vec<f32> = parts.iter().map(|p| p.far).collect();
    far.sort_by(|a, b| a.total_cmp(b));
    let worth = 0.65 / far[n * 3 / 4];
    // Houses in the order in which they are seen from the middle, and where to begin among them for every direction.
    let mut list: Vec<(f32, Vec2)> = houses.iter().map(|&p| { let d = p - middle; (m::atan2(d.y, d.x).rem_euclid(TAU), p) }).collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    // What it costs to go from one piece to another, on around the town. Over half of the way around nothing is near.
    let way: Vec<f32> = (0..n * n).map(|k| {
        let (a, b) = (&parts[k / n], &parts[k % n]);
        let turn = (b.turn - a.turn).rem_euclid(TAU);
        let (gap, room) = if turn < PI { (a.gap(b), (a.at - middle).perp_dot(b.at - middle)) } else { (turn * (a.far + b.far) * 0.5, 0.0) };
        // Every house that would be left outside counts as much as an opening of this width.
        let from = a.turn.rem_euclid(TAU);
        let first = list.partition_point(|h| h.0 < from);
        let left = (0..list.len()).map(|k| list[(first + k) % list.len()]).take_while(|h| (h.0 - from).rem_euclid(TAU) < turn).filter(|h| turn >= PI || (b.at - a.at).perp_dot(h.1 - a.at) < 0.0).count();
        (gap - TOUCH).max(0.0) + 0.02 - worth * room + left as f32 * 0.8
    }).collect();
    // The line goes through one of the pieces in the direction in which the fewest stand, unless it has an opening there and
    // nothing but rubble farther in. So the outermost pieces all around are tried as well.
    let there = |a: f32| (0..n).filter(|&i| between(parts[i].turn, a).abs() * parts[i].far < parts[i].half + 0.2).collect::<Vec<_>>();
    let mut starts = (0..72).map(|k| there(k as f32 / 72.0 * TAU)).filter(|v| !v.is_empty()).min_by_key(|v| v.len()).unwrap_or_default();
    starts.truncate(6);
    for k in 0..6 { if let Some(i) = there(k as f32 / 6.0 * TAU).into_iter().max_by(|&i, &j| parts[i].far.total_cmp(&parts[j].far)) && !starts.contains(&i) { starts.push(i); } }
    let mut best: (f32, Vec<usize>) = (f32::MAX, (0..n).collect());
    for s in starts {
        let mut order: Vec<(f32, usize)> = (0..n).filter(|&i| i != s).map(|i| ((parts[i].turn - parts[s].turn).rem_euclid(TAU), i)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        order.insert(0, (0.0, s));
        // The best way to every piece, and the piece before it.
        let mut to = vec![(0.0f32, 0usize); n];
        for j in 1..n { to[j] = (0..j).map(|i| (to[i].0 + way[order[i].1 * n + order[j].1], i)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap(); }
        // Back to the beginning. A piece that stands right behind it has gone nowhere yet: from there it is the whole way around.
        let back = |i: usize| { let turn = TAU - order[i].0; if turn < PI { way[order[i].1 * n + s] } else { turn * (parts[order[i].1].far + parts[s].far) * 0.5 + list.len() as f32 * 0.8 } };
        let (cost, mut j) = (1..n).map(|i| (to[i].0 + back(i), i)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        if cost >= best.0 { continue; }
        let mut line = vec![s];
        while j > 0 { line.push(order[j].1); j = to[j].1; }
        best = (cost, line);
    }
    let line = best.1;
    let mut keep = vec![false; n];
    for &i in &line { keep[i] = true; }
    // Where the line leaps in or out, one or two pieces may join what is seen in the same direction.
    let touch = |a: usize, b: usize| parts[a].gap(&parts[b]) < TOUCH;
    for (k, &a) in line.iter().enumerate() {
        let b = line[(k + 1) % line.len()];
        if touch(a, b) || parts[a].gap(&parts[b]) > 3.0 { continue; }
        let near: Vec<usize> = (0..n).filter(|&i| !keep[i] && parts[i].gap(&parts[a]).max(parts[i].gap(&parts[b])) < 3.0).collect();
        if let Some(&i) = near.iter().find(|&&i| touch(a, i) && touch(i, b)) { keep[i] = true; }
        else if let Some((i, j)) = near.iter().filter(|&&i| touch(a, i)).flat_map(|&i| near.iter().map(move |&j| (i, j))).find(|&(i, j)| i != j && touch(i, j) && touch(j, b)) { (keep[i], keep[j]) = (true, true); }
    }
    keep
}

/// Around a corner one piece does not reach the next: one more stands between them.
fn corner(a: Vec2, b: Vec2) -> Option<(Vec2, f32, Kind)> { (1.3..2.4).contains(&a.distance(b)).then(|| ((a + b) * 0.5, m::atan2(b.y - a.y, b.x - a.x), Kind::Wall)) }

/// A wall on paper: its pieces, and the share of the way around the town on which nothing would stand in the way of strangers.
struct Draft { ring: Vec<(Vec2, f32, Kind)>, open: f32 }
impl Draft { fn shuts(&self) -> bool { self.ring.len() >= SCRAP * 3 && self.open < 0.12 } }

/// What a wall has to keep away from.
struct Limits { town: Id, middle: Vec2, r: f32, doors: Vec<Vec2>, /** Places and sizes of the towns around. */ towns: Vec<(Vec2, f32)>, /** Pieces of their walls. */ walls: Vec<Vec2>, /** What stands around and is no wall. */ houses: Vec<(Vec2, f32)>, /** Platforms: the middle, the way along the track and the way from the track to the house. */ yards: Vec<(Vec2, Vec2, Vec2)>, /** The old wall of the town makes room for the new one. */ anew: bool }
impl Limits {
    /// How much farther inside the land of another town a place lies than in that of this one: over one it is theirs.
    fn foreign(&self, p: Vec2) -> f32 { let own = p.distance(self.middle) / self.r; self.towns.iter().map(|&(q, r)| own / (p.distance(q) / r).max(0.01)).fold(0.0, f32::max) }
    fn beside(&self, p: Vec2, far: f32) -> bool { self.walls.iter().any(|q| q.distance_squared(p) < far * far) }
    /// Whether a place lies on a platform or so near to one.
    fn on_platform(&self, p: Vec2, near: f32) -> bool { self.yards.iter().any(|&(at, on, out)| { let d = p - at; d.dot(on).abs() < YARD as f32 + near && (-0.5 - near..PLATFORM + near).contains(&d.dot(out)) }) }
}

impl World {
    fn parts(&self, id: Id) -> Vec<Part> {
        let t = &self.towns[id];
        t.buildings.iter().filter_map(|&b| self.buildings.get(b).filter(|x| is_wall(x.kind)).map(|x| (b, x))).map(|(b, x)| { let d = x.pos - t.pos; Part { id: b, at: x.pos, half: x.kind.half(), kind: x.kind, turn: m::atan2(d.y, d.x), far: d.length().max(1.0) } }).collect()
    }
    fn limits(&self, id: Id, anew: bool) -> Limits {
        let t = &self.towns[id];
        let near: Vec<&Town> = self.towns.iter().filter(|(i, u)| *i != id && !u.moving && u.pos.distance(t.pos) < (t.radius + u.radius) * 1.3 + 6.0).map(|x| x.1).collect();
        let walls = near.iter().flat_map(|u| u.buildings.iter()).filter_map(|&b| self.buildings.get(b)).filter(|b| is_wall(b.kind)).map(|b| b.pos).chain(near.iter().flat_map(|u| u.ring.iter().map(|p| p.0)));
        // Where people go in and out no wall belongs.
        let doors = t.buildings.iter().copied().filter(|&b| self.buildings.get(b).is_some_and(|b| !is_wall(b.kind))).filter_map(|b| self.door(b)).collect();
        let houses = std::iter::once(t).chain(near.iter().copied()).flat_map(|u| u.buildings.iter()).filter_map(|&b| self.buildings.get(b)).filter(|b| !is_wall(b.kind) && b.pos.distance(t.pos) < t.radius * 1.5 + 8.0).map(|b| (b.pos, b.kind.half()));
        let yards = self.rails.lines.iter().flat_map(|(_, l)| l.stops.iter().map(move |s| { let (at, on) = l.place(s.at as f32); (at, on, on.perp() * s.side) })).filter(|y| y.0.distance(t.pos) < t.radius * 1.5 + 14.0).collect();
        Limits { yards, town: id, middle: t.pos, r: t.radius.max(1.0), doors, walls: walls.collect(), towns: near.iter().map(|u| (u.pos, u.radius.max(1.0))).collect(), houses: houses.collect(), anew }
    }
    /// Dry and free ground on this side of the border, not before a door, not against a house and not beside a wall of the
    /// neighbours. On a spit between two waters there is nothing to protect.
    fn room_for_wall(&self, l: &Limits, p: Vec2) -> bool {
        if !self.map.inside(p) { return false; }
        let c = self.map.cell(p);
        let free = self.map.occ[c] == 0 || l.anew && self.buildings.at(self.map.occ[c] as usize).is_some_and(|b| is_wall(b.kind) && b.town == l.town);
        free && self.map.rail[c] == 0 && self.map.depth(c) < 0.05 && self.map.shores(c) <= 3 && self.map.pitch(c) < CLIFF && l.doors.iter().all(|x| x.distance_squared(p) > 0.8) && l.houses.iter().all(|&(q, h)| q.distance_squared(p) > (h + 0.55).powi(2)) && l.foreign(p) < 1.0 && !l.beside(p, 2.2) && self.clear_of_rails(p) && !l.on_platform(p, 0.8)
    }
    /// Whether a piece of a wall may stand here as far as the railways go.
    pub(crate) fn clear_of_rails(&self, p: Vec2) -> bool { self.off_rails(p, SIDING).is_none() }
    /// Whether one gets anywhere through a gate here: for a few steps outside there is dry land, or a bridge over the water, and
    /// it does not fall away to the sea.
    fn leads_out(&self, middle: Vec2, p: Vec2, along: Vec2) -> bool {
        let out = along.normalize_or(Vec2::X).perp();
        let out = if out.dot(p - middle) < 0.0 { -out } else { out };
        if (self.map.ground(p + out * 4.0) - self.map.ground(p)).abs() > BRINK { return false; }
        [1.0, 1.7, 2.4].into_iter().all(|k| { let q = p + out * k; self.map.inside(q) && (self.map.depth(self.map.cell(q)) <= DAMP || self.map.disc(q, 1.2).iter().any(|&(c, _)| planked(&self.map, c))) })
    }
    /// Whether one walks straight on through a gate here and keeps dry feet. Beside a bridge that runs aslant one has to go
    /// around a corner first, and then the gate seems to open onto the water.
    fn leads_straight(&self, middle: Vec2, p: Vec2, along: Vec2) -> bool {
        let out = along.normalize_or(Vec2::X).perp();
        let out = if out.dot(p - middle) < 0.0 { -out } else { out };
        [1.0, 1.4, 1.8, 2.2].into_iter().all(|k| { let q = p + out * k; self.map.inside(q) && (self.map.depth(self.map.cell(q)) <= DAMP || self.map.disc(q, 0.95).iter().any(|&(c, _)| planked(&self.map, c))) })
    }
    /// How far the planks of a bridge are that comes ashore here.
    fn bridgehead(&self, p: Vec2) -> Option<f32> {
        let c = self.map.cell(p);
        if over_water(&self.map, c) { return None; }
        // Or a few steps further on, if the road from there runs through this place or ends right before it.
        let road = self.map.road[c] != 0;
        let lands = |c: usize| self.map.neighbors8(c).any(|n| self.map.road[n] != 0 && !over_water(&self.map, n) && self.map.center(n).distance(p) < 1.6);
        self.map.disc(p, 2.8).iter().filter(|x| planked(&self.map, x.0)).filter_map(|&(c, d)| if d < 1.3 || d < 2.6 && road { Some(d) } else { lands(c).then_some(d + 1.0) }).min_by(f32::total_cmp)
    }
    /// Where on the line of a wall a gate is wanted: where a street leads out, the busiest first. For the rest of it everybody
    /// goes round, so no two stand close together.
    fn gates(&self, middle: Vec2, way: &[Option<Vec2>]) -> Vec<bool> {
        let n = way.len();
        let busy = |p: Vec2, r: f32| self.map.disc(p, r).iter().map(|&(c, _)| if self.map.occ[c] == 0 && self.map.road[c] != 0 { self.map.road[c] as u32 * 60 + self.map.wear[c] as u32 } else { 0 }).max().unwrap_or(0);
        let mut want: Vec<(u32, usize)> = (0..n).filter_map(|i| {
            let p = way[i]?;
            let (a, b) = (way[(i + n - 1) % n], way[(i + 1) % n]);
            if !self.leads_out(middle, p, b.unwrap_or(p) - a.unwrap_or(p)) { return None; }
            // Whoever comes over a bridge wants to get in just there.
            let straight = self.leads_straight(middle, p, b.unwrap_or(p) - a.unwrap_or(p));
            if let Some(d) = self.bridgehead(p) { return Some((BRIDGE + ((4.0 - d) * 100.0) as u32 + if straight { 400 } else { 0 }, i)); }
            // Not at the end of a stretch.
            if a.is_none() || b.is_none() || !straight { return None; }
            let c = self.map.cell(p);
            let out = (p - middle).normalize_or(Vec2::X);
            let street = if self.map.road[c] != 0 { busy(p, 0.1).min(busy(p + out * 1.5, 0.9)).min(busy(p - out * 1.5, 0.9)) } else { 0 };
            // A path that is not much more than trodden grass is worth a gate where there is no other for a long way.
            let worth = if street > 0 { 1000 + street } else if self.map.road[c] != 0 { 300 } else if self.map.wear[c] > 45 { self.map.wear[c] as u32 } else { return None };
            Some((worth, i))
        }).collect();
        want.sort_by_key(|&(w, i)| (std::cmp::Reverse(w), i));
        let mut gate = vec![false; n];
        for (w, i) in want {
            let apart = if w >= BRIDGE { 5 } else if w > 1000 { APART } else { APART * 2 };
            if (1..apart.min(n)).all(|k| !gate[(i + k) % n] && !gate[(i + n - k) % n]) { gate[i] = true; }
        }
        gate
    }
    /// Whether something of this size would stand in the line of the wall of its town: against a piece of it, where one is
    /// still to be built, or in a breach.
    pub(crate) fn in_wall_line(&self, id: Id, p: Vec2, half: f32) -> bool {
        let t = &self.towns[id];
        if !t.walled { return false; }
        let away = half * 1.15 + 0.70;
        let d = p - t.pos;
        let (turn, far) = (m::atan2(d.y, d.x), d.length().max(1.0));
        // The pieces next to this direction on either side: how far they are turned away and how far out they stand.
        let (mut left, mut right) = ((-TAU, 0.0f32), (TAU, 0.0f32));
        let there = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| is_wall(b.kind)).map(|b| b.pos);
        for q in there.chain(t.ring.iter().map(|r| r.0)) {
            if q.distance_squared(p) < away * away { return true; }
            let e = q - t.pos;
            let (a, r) = (between(m::atan2(e.y, e.x), turn), e.length());
            if a <= 0.0 { if a > left.0 { left = (a, r); } } else if a < right.0 { right = (a, r); }
        }
        let open = right.0 - left.0;
        if open > PI || open * (left.1 + right.1) * 0.5 > GAP { return false; }
        (far - lerp(left.1, right.1, -left.0 / open.max(1e-3))).abs() < away
    }
    /// The planned pieces for which there is no longer any room, because another town has grown or built its own wall there.
    pub(crate) fn strike_walls(&mut self, id: Id) {
        if self.towns[id].ring.is_empty() { return; }
        let l = self.limits(id, false);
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
        let high: Vec<[f32; K]> = (0..n).map(|i| std::array::from_fn(|k| if free[i][k] { self.map.ground(at(i, k)) } else { 0.0 })).collect();
        // A closed line is best cut where nothing can stand anyway.
        let cut = if round { (0..n).find(|&i| !free[i].contains(&true)).or((0..n).find(|&i| free[i][4])).unwrap_or(0) } else { 0 };
        let mut best = vec![[(f32::MAX, 0u8); K]; n];
        for j in 0..n {
            let i = (cut + j) % n;
            for k in (0..K).filter(|&k| free[i][k]) {
                let own = ASIDE[k].abs() * 0.3;
                // The way along the slope is worth a little detour: a wall that climbs in leaps falls apart into blocks.
                let before = (i + n - 1) % n;
                let climb = |q: usize| { let d = (high[i][k] - high[before][q]).abs(); d * d * 0.8 + (d - 0.8).max(0.0) * 6.0 };
                let from = if j == 0 { None } else { (0..K).filter(|&q| best[j - 1][q].0 < f32::MAX).map(|q| (best[j - 1][q].0 + (ASIDE[k] - ASIDE[q]).powi(2) * 2.0 + climb(q), q as u8)).min_by(|a, b| a.0.total_cmp(&b.0)) };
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

    /// Begins a wall once there is stone for the better part of it: half a wall protects nobody, and it looks like it.
    pub(crate) fn plan_walls(&mut self, id: Id) { let plan = self.draw_walls(id); self.begin_walls(id, plan); }
    fn begin_walls(&mut self, id: Id, plan: Draft) {
        let old = self.parts(id);
        let t = &self.towns[id];
        let stone = |k: Kind| k.cost(t.epoch).1;
        let price = plan.ring.iter().map(|r| stone(r.2)).sum::<f32>();
        let back = old.iter().map(|p| stone(p.kind) * 0.5).sum::<f32>();
        if !plan.shuts() || t.stock[Good::Stone as usize] + t.spare_timber() + back < price * 0.55 { return; }
        // What is left of an older one would only be in the way.
        for p in old { self.pull_down(id, p.id); }
        let t = &mut self.towns[id];
        t.ring = plan.ring;
        t.walled = true;
    }
    /// A wall that has more holes than anybody could mend, or that stands in the middle of a town that has long outgrown it,
    /// makes way for a new one.
    pub(crate) fn renew_walls(&mut self, id: Id) {
        const N: usize = 90;
        let t = &self.towns[id];
        // A handful of people who are left in a great town do not begin another one.
        if !t.ring.is_empty() || t.people.len() < 40 { return; }
        // How far out something stands in every direction.
        let around = |parts: &mut dyn Iterator<Item = (Vec2, f32)>| { let mut far = [0.0f32; N]; for (at, half) in parts { let d = at - t.pos; let r = d.length().max(1.0); let (a, wide) = (m::atan2(d.y, d.x).rem_euclid(TAU) / TAU * N as f32, (half + TOUCH) / r / TAU * N as f32); for k in (a - wide).ceil() as i32..=(a + wide).floor() as i32 { let f = &mut far[k.rem_euclid(N as i32) as usize]; *f = f.max(r); } } far };
        let old = self.parts(id);
        let now = around(&mut old.iter().map(|p| (p.at, p.half)));
        let plan = self.draw_walls(id);
        let new = around(&mut plan.ring.iter().map(|r| (r.0, r.2.half())));
        let whole = |f: &[f32; N]| f.iter().filter(|f| **f > 0.0).count();
        let (houses, out) = t.buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| !is_wall(b.kind)).fold((0, 0), |(n, o), b| { let d = b.pos - t.pos; let k = (m::atan2(d.y, d.x).rem_euclid(TAU) / TAU * N as f32) as usize % N; (n + 1, o + (now[k] > 0.0 && d.length() > now[k]) as usize) });
        if !plan.shuts() {
            // Two towns have grown together, or the sea has come nearer: what stands there still shuts nobody out.
            if whole(&now) * 3 < N * 2 { for p in old { self.pull_down(id, p.id); } self.towns[id].walled = false; }
        }
        else if whole(&new) > whole(&now) + N / 9 || out * 2 > houses && whole(&new) + N / 20 > whole(&now) { self.begin_walls(id, plan); }
    }
    /// Where a wall around everything that stands would run, with gates where the paths lead out.
    fn draw_walls(&self, id: Id) -> Draft {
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
        let way = self.trace(&self.limits(id, true), &line, true);
        // A stretch ends in a tower, by the water or against a cliff; scraps of two or three pieces protect nobody.
        let n = way.len();
        let mut ring = vec![];
        let gates = self.gates(c, &way);
        let mut since_gate = 9;
        let mut open = 0;
        for i in 0..n {
            let run = |step: usize| (1..LONE).take_while(|k| way[(i + k * step) % n].is_some()).count();
            let (ahead, behind) = (run(1), run(n - 1));
            let long = ahead + behind + 1;
            let aloof = || (1..=ALOOF as usize).all(|k| way[(i + ahead + k) % n].is_none() && way[(i + (n - 1) * (behind + k)) % n].is_none());
            let Some(at) = way[i].filter(|_| long >= LONE || long >= SCRAP && !aloof()) else {
                // Water and rock keep strangers out as well.
                if self.map.inside(line[i]) && !self.map.disc(line[i], 2.6).iter().any(|&(c, _)| self.map.depth(c) > 0.05 || self.map.pitch(c) > CLIFF) { open += 1; }
                continue;
            };
            since_gate += 1;
            let end = ahead == 0 || behind == 0;
            let (a, b) = (way[(i + n - 1) % n].unwrap_or(at), way[(i + 1) % n].unwrap_or(at));
            let gate = gates[i] || !end && since_gate > 34 && (1..APART).all(|k| !gates[(i + k) % n]) && self.leads_out(c, at, b - a);
            let kind = if gate { since_gate = 0; Kind::Gate } else if end || i % 8 == 0 && ahead > 2 && behind > 2 { Kind::Tower } else { Kind::Wall };
            ring.push((at, m::atan2(b.y - a.y, b.x - a.x), kind));
            ring.extend(corner(at, b));
        }
        Draft { ring, open: open as f32 / n.max(1) as f32 }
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
        let limits = self.limits(id, false);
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
            if !(0.7..GAP).contains(&long) { continue; }
            let count = (long + 0.4).max(1.0) as usize;
            let line: Vec<Vec2> = (0..count).map(|k| { let f = (k as f32 + 0.5) / count as f32; let (a, r) = (turn(f), lerp(ra, rb, f)); c + vec2(m::cos(a), m::sin(a)) * r }).collect();
            let wet = line.iter().any(|&p| self.map.depth(self.map.cell(p)) >= 0.05);
            let way = self.trace(&limits, &line, false);
            for i in 0..count {
                let Some(at) = way[i] else { continue };
                // By the water a wall ends on purpose, and so it does below a cliff. Only a long stretch is worth the stones there.
                let (after, before) = ((i + 1..count).take_while(|&k| way[k].is_some()).count(), (0..i).rev().take_while(|&k| way[k].is_some()).count());
                let joins = |k: usize| way[k].is_some_and(|p| parts.iter().any(|q| q.at.distance(p) < q.half + 1.5));
                let alone = !joins(i - before) && !joins(i + after);
                if (wet || alone) && 1 + after + before < if alone { LONE } else { SCRAP } { continue; }
                let (a, b) = (way[i.max(1) - 1].unwrap_or(at), way[(i + 1).min(count - 1)].unwrap_or(at));
                let d = if a == b { let t = turn((i as f32 + 0.5) / count as f32); vec2(-m::sin(t), m::cos(t)) } else { b - a };
                ring.push((at, m::atan2(d.y, d.x), Kind::Wall));
                ring.extend(corner(at, b));
            }
        }
        self.towns[id].ring = ring;
    }

    /// Takes down what runs through the town next door, stands in a heap or is left over, and turns what remains into line.
    pub(crate) fn tidy_walls(&mut self, id: Id) {
        let mut parts = self.parts(id);
        // A wall that is still being built begins with a single piece.
        let ring = &self.towns[id].ring;
        let begun = |p: &Part| ring.iter().any(|r| r.0.distance_squared(p.at) < 6.0);
        let l = self.limits(id, false);
        let mut gone: Vec<Id> = vec![];
        let drop = |parts: &mut Vec<Part>, gone: &mut Vec<Id>, bad: &dyn Fn(&Part) -> bool| parts.retain(|p| { let b = bad(p); if b { gone.push(p.id); } !b });
        // Borders move a little as towns grow, so there is some leeway. Of two walls side by side the one deeper in the land of the
        // other town goes.
        drop(&mut parts, &mut gone, &|p| { let f = l.foreign(p.at); f > 1.25 || f > 1.0 && l.beside(p.at, 1.6) || self.map.pitch(self.map.cell(p.at)) > CLIFF + 0.3 || self.off_rails(p.at, BRUSH).is_some() || l.on_platform(p.at, 0.45) });
        // Everything that is not part of the line around the town goes.
        let homes: Vec<Vec2> = self.towns[id].buildings.iter().filter_map(|&b| self.buildings.get(b)).filter(|b| !is_wall(b.kind) && b.ruin == 0).map(|b| b.pos).collect();
        let line = outline(&parts, self.towns[id].pos, &homes);
        let mut k = 0;
        parts.retain(|p| { k += 1; if !line[k - 1] { gone.push(p.id); } line[k - 1] });
        // Stretches that are too short, or that stand behind a longer one all the way.
        let n = parts.len();
        let (of, largest) = stretches(&parts);
        let size = |r: usize| of.iter().filter(|x| **x == r).count();
        let mut idle = vec![false; n];
        for r in (0..n).filter(|&i| of[i] == i) {
            let behind = (0..n).filter(|&i| of[i] == r && Some(r) != largest && (0..n).any(|k| of[k] != r && size(of[k]) > size(r) && between(parts[k].turn, parts[i].turn).abs() * parts[k].far < parts[k].half + 0.3)).count();
            let aloof = || (0..n).filter(|&i| of[i] == r).all(|i| (0..n).all(|k| of[k] == r || parts[i].gap(&parts[k]) > ALOOF));
            if (size(r) < SCRAP || size(r) < LONE && aloof()) && !(0..n).any(|i| of[i] == r && begun(&parts[i])) || behind * 10 > size(r) * 8 { for i in 0..n { idle[i] |= of[i] == r; } }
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
            let b = &self.buildings[p.id];
            // Seen from outside or from inside, a wall is the same; a gate opens outwards.
            let a = m::atan2(d.y, d.x);
            let a = if between(a, b.angle).abs() > PI * 0.5 { a + PI } else { a };
            if between(a, b.angle).abs() > 0.05 { self.buildings[p.id].angle = a; self.fence_off(p.at); }
        }
        self.mind_gates(id, &parts);
        self.end_walls(id);
    }
    /// A wall that goes no further, at a rock face or a river, ends in a tower and not in the open.
    fn end_walls(&mut self, id: Id) {
        let parts = self.parts(id);
        let size = Kind::Tower.half();
        let free = |p: &&Part| {
            let near: Vec<Vec2> = parts.iter().filter(|q| q.id != p.id && p.gap(q) < 1.0).map(|q| q.at - p.at).collect();
            let passes = near.iter().enumerate().any(|(i, a)| near[i + 1..].iter().any(|b| a.dot(*b) < 0.0));
            let b = &self.buildings[p.id];
            p.kind == Kind::Wall && !near.is_empty() && !passes && b.ready() && b.fire <= 0.0
                // Nor while there are pieces to come.
                && !self.towns[id].ring.iter().any(|r| r.0.distance_squared(p.at) < 16.0)
                && !over_water(&self.map, self.map.cell(p.at)) && self.off_rails(p.at, SIDING).is_none()
                && !self.buildings.iter().any(|(_, o)| !is_wall(o.kind) && o.ruin == 0 && o.pos.distance(p.at) < o.kind.half() + size)
        };
        let ends: Vec<Id> = parts.iter().filter(free).map(|p| p.id).collect();
        let mut built: Vec<Vec2> = vec![];
        for old in ends {
            let Some(b) = self.buildings.get(old) else { continue };
            let (pos, angle, culture, epoch) = (b.pos, b.angle, b.culture, b.epoch);
            if built.iter().any(|q| q.distance(pos) < 3.4) { continue; }
            built.push(pos);
            self.remove_building(old);
            self.add_building(Kind::Tower, id, pos, angle, culture, epoch, 1.0);
            // Another one a step or two before it was the end that the builders had in mind. Now it is a piece like any other.
            for q in parts.iter().filter(|q| q.kind == Kind::Tower && q.at.distance(pos) < 2.6) {
                let Some(b) = self.buildings.get(q.id).filter(|b| b.ready()) else { continue };
                let (pos, angle, culture, epoch) = (b.pos, b.angle, b.culture, b.epoch);
                self.remove_building(q.id);
                self.add_building(Kind::Wall, id, pos, angle, culture, epoch, 1.0);
            }
        }
    }
    /// How busy the street is that a piece of a wall has cut in two. It leads straight away from the wall on both sides: two streets
    /// along the wall need no gate.
    fn street_cut(&self, p: Vec2, along: Vec2) -> Option<u32> {
        let out = along.normalize_or(Vec2::X).perp();
        let busy = |q: Vec2| self.map.disc(q, 0.95).into_iter().map(|x| x.0).filter(|&c| self.map.road[c] != 0 && !self.map.solid(c) && !self.map.is_water(c)).map(|c| self.map.road[c] as u32 * 256 + self.map.wear[c] as u32).max();
        [1.2, 2.4, -1.2, -2.4].into_iter().map(|k| busy(p + out * k)).min().flatten()
    }
    /// How often people get over a wall here, because the next gate is too far away. Nothing where a house stands right behind it.
    fn climbed(&self, p: Vec2, along: Vec2) -> Option<u32> {
        let out = along.normalize_or(Vec2::X).perp();
        if [1.3, -1.3].into_iter().any(|k| self.map.solid(self.map.cell(p + out * k))) { return None; }
        self.map.disc(p, 0.8).into_iter().filter(|&(c, _)| self.map.fence[c] == SHUT).map(|(c, _)| self.map.wear[c] as u32).max().filter(|&n| n > MISSED)
    }
    /// Where a bridge or a street has come to a wall, or where many climb over it, a gate is broken into it, and one that opens onto
    /// the water is walled up.
    fn mind_gates(&mut self, id: Id, parts: &[Part]) {
        let middle = self.towns[id].pos;
        let ready = |p: &&Part| self.buildings[p.id].ready() && self.buildings[p.id].fire <= 0.0;
        let along = |p: &Part| { let a = self.buildings[p.id].angle; vec2(m::cos(a), m::sin(a)) };
        let mut swap: Vec<(Id, Kind)> = parts.iter().filter(|p| p.kind == Kind::Gate).filter(ready).filter(|p| !self.leads_out(middle, p.at, along(p))).map(|p| (p.id, Kind::Wall)).collect();
        // Near the bridge is good, straight onto it is better, and one that is there already need not be moved for a step.
        let mut heads: Vec<(f32, &Part)> = parts.iter().filter(ready).filter(|p| self.leads_out(middle, p.at, along(p)))
            .filter_map(|p| Some((self.bridgehead(p.at)? + if self.leads_straight(middle, p.at, along(p)) { 0.0 } else { 1.2 } - if p.kind == Kind::Gate { 0.9 } else { 0.0 }, p))).collect();
        heads.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));
        // One that is being built or still on paper counts like one that stands.
        let mut open: Vec<Vec2> = parts.iter().filter(|p| p.kind == Kind::Gate && !ready(p)).map(|p| p.at).chain(self.towns[id].ring.iter().filter(|r| r.2 == Kind::Gate).map(|r| r.0)).collect();
        let mut kept: Vec<Id> = vec![];
        for (_, p) in heads {
            if open.iter().any(|q| q.distance(p.at) < 3.5) { continue; }
            open.push(p.at);
            kept.push(p.id);
            if p.kind != Kind::Gate { swap.push((p.id, Kind::Gate)); }
        }
        // For a few steps nobody breaks through the same wall twice: the other one is walled up.
        let busy = |p: &Part| { let c = self.map.cell(p.at); self.map.road[c] as u32 * 256 + self.map.wear[c] as u32 };
        let mut streets: Vec<(u32, &Part)> = parts.iter().filter(ready).filter(|p| !kept.contains(&p.id) && !swap.iter().any(|s| s.0 == p.id)).filter_map(|p| match p.kind {
            Kind::Gate => Some((busy(p), p)),
            // A street that was there before this piece closed a breach, or that people have trodden since.
            Kind::Wall => self.street_cut(p.at, along(p)).max(self.climbed(p.at, along(p))).filter(|_| self.leads_out(middle, p.at, along(p)) && self.leads_straight(middle, p.at, along(p))).map(|n| (n, p)),
            _ => None,
        }).collect();
        // A gate that is there comes first, or it would move a step to and fro for ever.
        streets.sort_by_key(|&(n, p)| (p.kind != Kind::Gate, std::cmp::Reverse(n), p.id));
        for (_, p) in streets {
            let gate = p.kind == Kind::Gate;
            if !open.iter().any(|q| q.distance(p.at) < if gate { 5.0 } else { APART as f32 }) { open.push(p.at); if !gate { swap.push((p.id, Kind::Gate)); } } else if gate { swap.push((p.id, Kind::Wall)); }
        }
        for (old, kind) in swap {
            let Some(b) = self.buildings.get(old) else { continue };
            let (pos, angle, culture, epoch) = (b.pos, b.angle, b.culture, b.epoch);
            self.remove_building(old);
            self.add_building(kind, id, pos, angle, culture, epoch, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::culture::Culture;
    use crate::map::{MapCfg, NO_WATER};
    use crate::world::WorldCfg;
    /// Flat land with one town, and a river three cells wide to the east of it.
    fn land() -> (World, Id) {
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 7, size: 96, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        for c in 0..w.map.len() {
            let (x, _) = w.map.xy(c);
            let river = (60..63).contains(&x);
            (w.map.height[c], w.map.water[c]) = if river { (0.4, 1.0) } else { (1.1, NO_WATER) };
            (w.map.tree[c], w.map.tree_size[c], w.map.road[c], w.map.occ[c]) = (0, 0, 0, 0);
        }
        let town = w.new_town(Culture::Skarn, Id::NONE, vec2(48.5, 48.5), vec![], false);
        w.towns[town].radius = 14.0;
        w.towns[town].walled = true;
        (w, town)
    }
    /// A wall around the town that comes close to the river in the east, where its only gate is.
    fn raise(w: &mut World, town: Id) {
        for k in 0..64 {
            let a = k as f32 / 64.0 * TAU;
            let p = w.towns[town].pos + vec2(m::cos(a), m::sin(a)) * 10.4;
            w.add_building(if k == 0 { Kind::Gate } else { Kind::Wall }, town, p, a + PI * 0.5, Culture::Skarn, 3, 1.0);
        }
    }
    fn gates(w: &World) -> Vec<f32> { let mut l: Vec<f32> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate).map(|(_, b)| b.pos.y).collect(); l.sort_by(f32::total_cmp); l }

    #[test]
    fn a_gate_moves_to_the_bridge() {
        let (mut w, town) = land();
        raise(&mut w, town);
        let n = w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count();
        for x in 50..70 { let c = w.map.idx(x, 52).unwrap(); w.map.road[c] = 2; }
        w.tidy_walls(town);
        assert!(matches!(gates(&w)[..], [y] if (51.9..53.1).contains(&y)), "one gate, where the bridge comes ashore, and none onto the water: {:?}", gates(&w));
        assert_eq!(w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count(), n);
        // The next time everything is as it should be.
        let ids: Vec<Id> = w.buildings.iter().map(|x| x.0).collect();
        w.tidy_walls(town);
        assert_eq!(ids, w.buildings.iter().map(|x| x.0).collect::<Vec<Id>>());
        // Without the bridge nobody needs it any more.
        for x in 60..63 { let c = w.map.idx(x, 52).unwrap(); w.map.road[c] = 0; }
        w.tidy_walls(town);
        assert!(gates(&w).is_empty());
    }
    /// However many gates have come to stand side by side, one of them stays.
    #[test]
    fn two_gates_side_by_side_become_one() {
        let (mut w, town) = land();
        for k in 0..64 {
            let a = k as f32 / 64.0 * TAU;
            let p = w.towns[town].pos + vec2(m::cos(a), m::sin(a)) * 10.4;
            w.add_building(if matches!(k, 2 | 3 | 30 | 32 | 50) { Kind::Gate } else { Kind::Wall }, town, p, a + PI * 0.5, Culture::Skarn, 3, 1.0);
        }
        for x in 50..70 { let c = w.map.idx(x, 52).unwrap(); w.map.road[c] = 2; }
        let n = w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count();
        w.tidy_walls(town);
        let left: Vec<Vec2> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate).map(|(_, b)| b.pos).collect();
        assert!(left.len() == 3 && left.iter().enumerate().all(|(i, a)| left[i + 1..].iter().all(|b| a.distance(*b) > 5.0)), "{left:?}");
        assert_eq!(w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count(), n);
    }
    /// The bridge ends at a path along the bank, one step before the wall.
    #[test]
    fn a_gate_is_broken_where_the_road_from_the_bridge_ends() {
        let (mut w, town) = land();
        raise(&mut w, town);
        for x in 59..70 { let c = w.map.idx(x, 50).unwrap(); w.map.road[c] = 2; }
        w.tidy_walls(town);
        assert!(matches!(gates(&w)[..], [y] if (49.5..51.6).contains(&y)), "{:?}", gates(&w));
    }
    /// From the middle of a town to anywhere outside one goes through a gate, however the wall runs, and back again. Only
    /// somebody whom it shuts in altogether gets over it.
    #[test]
    fn nobody_goes_through_a_wall() {
        let (mut w, town) = land();
        raise(&mut w, town);
        for c in 0..w.map.len() { (w.map.height[c], w.map.water[c]) = (1.1, NO_WATER); }
        let middle = w.towns[town].pos;
        // A second gate in the west.
        let far = w.buildings.iter().min_by(|a, b| a.1.pos.x.total_cmp(&b.1.pos.x)).map(|(i, b)| (i, b.pos, b.angle)).unwrap();
        w.remove_building(far.0);
        w.add_building(Kind::Gate, town, far.1, far.2, Culture::Skarn, 3, 1.0);
        let over = |w: &World, way: &[u32]| way.iter().any(|&c| w.map.fence[c as usize] == SHUT) || way.windows(2).any(|s| { let ((x, y), (u, v)) = (w.map.xy(s[0] as usize), w.map.xy(s[1] as usize)); (x, y) != (u, v) && w.map.fence[w.map.idx(x, v).unwrap()] == SHUT && w.map.fence[w.map.idx(u, y).unwrap()] == SHUT && !(w.map.gateway(s[0] as usize).is_some() && w.map.gateway(s[1] as usize).is_some()) });
        for k in 0..40 {
            let a = k as f32 / 40.0 * TAU;
            let to = middle + vec2(m::cos(a), m::sin(a)) * 16.0;
            for (from, to) in [(middle, to), (to, middle)] {
                let way = w.route(from, w.map.cell(to), false, true).expect("a way");
                assert!(!over(&w, &way) && way.iter().any(|&c| { let p = w.map.center(c as usize); (p.x - middle.x).abs() > 9.5 && (p.y - middle.y).abs() < 1.3 }), "over the wall at {a:.2}");
            }
        }
        // The same wall read from a save closes the same cells.
        let before = w.map.fence.clone();
        w.after_load();
        assert!(before == w.map.fence && before.iter().filter(|x| **x == SHUT).count() > 64);
        let shut: Vec<(Id, Vec2, f32)> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate).map(|(i, b)| (i, b.pos, b.angle)).collect();
        assert_eq!(shut.len(), 2);
        for shut in shut { w.remove_building(shut.0); for s in [-0.5, 0.5] { let p = shut.1 + vec2(m::cos(shut.2), m::sin(shut.2)) * s; w.add_building(Kind::Wall, town, p, shut.2, Culture::Skarn, 3, 1.0); } }
        let way = w.route(middle, w.map.cell(middle + Vec2::X * 16.0), false, true).expect("a way");
        assert!(over(&w, &way));
        // And where the wall has fallen everybody goes through.
        let gone: Vec<Id> = w.buildings.iter().filter(|(_, b)| b.pos.x < 39.5).map(|x| x.0).collect();
        for b in gone { w.damage(b, 1.0); }
        let way = w.route(middle, w.map.cell(middle - Vec2::X * 16.0), false, true).expect("a way");
        assert!(!over(&w, &way) && way.iter().all(|&c| w.map.xy(c as usize).0 < 49));
    }
    /// The same busy street leads to a gate on even ground, but not where the land falls away behind the wall.
    #[test]
    fn no_gate_opens_above_a_cliff() {
        for (steep, open) in [(0.5, true), (1.0, false)] {
            let (mut w, town) = land();
            raise(&mut w, town);
            for x in 30..46 { let c = w.map.idx(x, 48).unwrap(); w.map.road[c] = 2; }
            for c in 0..w.map.len() { let x = w.map.xy(c).0; if x < 38 { w.map.height[c] = 12.0 - (38 - x) as f32 * steep; } else if x < 60 { w.map.height[c] = 12.0; } }
            w.tidy_walls(town);
            let list: Vec<(Vec2, f32)> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate && b.pos.x < 40.0).map(|(_, b)| (b.pos, b.angle)).collect();
            assert_eq!(list.len(), open as usize, "{steep} a step: {list:?}");
        }
    }
    /// Where people get over the wall every day, the town opens it in the end.
    #[test]
    fn a_gate_is_broken_where_people_climb() {
        let (mut w, town) = land();
        raise(&mut w, town);
        for c in 0..w.map.len() { (w.map.height[c], w.map.water[c]) = (1.1, NO_WATER); }
        let middle = w.towns[town].pos;
        let (c, twice) = (w.map.cell(middle - Vec2::X * 10.4), w.map.cell(middle - vec2(9.6, 4.0)));
        for (wear, more) in [(MISSED as u8, 0), (MISSED as u8 + 30, 1)] {
            (w.map.wear[c], w.map.wear[twice]) = (wear, wear - 5);
            w.tidy_walls(town);
            let list: Vec<Vec2> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate).map(|(_, b)| b.pos).collect();
            assert!(list.len() == 1 + more && list.iter().all(|p| (p.y - middle.y).abs() < 1.1), "{list:?}");
        }
    }
    /// A street that the wall has cut gets a gate, and a path along the wall on either side does not.
    #[test]
    fn a_gate_is_broken_where_a_street_was_cut() {
        let (mut w, town) = land();
        raise(&mut w, town);
        for y in 41..57 { for x in [36, 40] { let c = w.map.idx(x, y).unwrap(); w.map.road[c] = 1; } }
        w.tidy_walls(town);
        assert_eq!(gates(&w).len(), 0, "the only gate was on the river");
        for k in 0..14 { let c = w.map.idx(41 - k.min(7), 42 + k).unwrap(); w.map.road[c] = 0; let c = w.map.idx(46 - k, 46 - k).unwrap(); w.map.road[c] = 2; }
        w.tidy_walls(town);
        let list: Vec<Vec2> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Gate).map(|(_, b)| b.pos).collect();
        assert!(matches!(list[..], [p] if p.distance(w.towns[town].pos - Vec2::splat(7.35)) < 1.6), "{list:?}");
        let ids: Vec<Id> = w.buildings.iter().map(|x| x.0).collect();
        w.tidy_walls(town);
        assert_eq!(ids, w.buildings.iter().map(|x| x.0).collect::<Vec<Id>>());
    }
    #[test]
    fn a_wall_ends_in_a_tower() {
        let (mut w, town) = land();
        raise(&mut w, town);
        // A breach in the west, as at a rock face.
        let gone: Vec<Id> = w.buildings.iter().filter(|(_, b)| b.pos.x < 42.0).map(|x| x.0).collect();
        for b in gone { w.remove_building(b); }
        let n = w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count();
        w.tidy_walls(town);
        let towers = |w: &World| w.buildings.iter().filter(|(_, b)| b.kind == Kind::Tower).map(|(i, b)| (i, b.pos.x)).collect::<Vec<_>>();
        let first = towers(&w);
        assert!(first.len() == 2 && first.iter().all(|t| t.1 < 43.2), "{first:?}");
        assert_eq!(w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count(), n);
        w.tidy_walls(town);
        assert_eq!(first, towers(&w));
    }
    /// Six pieces with nothing around them go. The same six stay where the wall goes on three steps away, as between two houses.
    #[test]
    fn only_a_lonely_scrap_of_wall_is_taken_down() {
        for (from, stays) in [(43, true), (48, false)] {
            let (mut w, town) = land();
            raise(&mut w, town);
            let wall: Vec<Id> = w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).map(|x| x.0).collect();
            let scrap = from..from + 6;
            for (k, &b) in wall.iter().enumerate() { if k >= 40 && !scrap.contains(&k) { w.remove_building(b); } }
            let places: Vec<Vec2> = scrap.clone().map(|k| w.buildings[wall[k]].pos).collect();
            w.tidy_walls(town);
            let stand = |w: &World, p: Vec2| w.buildings.iter().any(|(_, b)| is_wall(b.kind) && b.pos.distance(p) < 0.1);
            assert!(places.len() == 6 && places.iter().all(|&p| stand(&w, p) == stays), "from {from}: {:?}", places.iter().map(|&p| stand(&w, p)).collect::<Vec<_>>());
            assert!(w.buildings.iter().filter(|(_, b)| is_wall(b.kind)).count() >= 40);
        }
    }
    #[test]
    fn a_new_wall_has_its_gate_at_the_bridge() {
        let (mut w, town) = land();
        for x in 50..70 { let c = w.map.idx(x, 52).unwrap(); w.map.road[c] = 2; }
        let way: Vec<Option<Vec2>> = (38..60).map(|y| Some(vec2(58.9, y as f32 + 0.5))).collect();
        let gates: Vec<usize> = w.gates(w.towns[town].pos, &way).iter().enumerate().filter(|x| *x.1).map(|x| x.0).collect();
        assert_eq!(gates, [14]);
    }
    #[test]
    fn a_wall_keeps_off_the_platform() {
        let (w, town) = land();
        let mut l = w.limits(town, false);
        let free = |l: &Limits, x: f32, y: f32| w.room_for_wall(l, vec2(x, y));
        assert!(free(&l, 50.5, 36.5) && free(&l, 46.5, 36.5));
        l.yards.push((vec2(50.5, 34.5), Vec2::X, Vec2::Y));
        assert!(!free(&l, 50.5, 36.5) && !free(&l, 46.5, 36.5) && free(&l, 50.5, 37.5) && free(&l, 57.5, 36.5));
    }
}
