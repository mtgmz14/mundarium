//! Joints between the pieces of a town's wall. The simulation knows where every piece stands. In the picture each one reaches
//! from the joint with the piece before to the joint with the next, so a wall goes round a corner and down a slope in one line.
//! Where a railway crosses it the wall ends on both sides of the rails, and an arch between two pillars leads over them.
use super::mesh::{Mesh, mat, mesh};
use super::models::kit;
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::model::Kind;
use mundarium_sim::rail::{Track, track};
use mundarium_sim::util::lerp;
use mundarium_sim::view::BuildingView;
use std::collections::HashMap;
use std::sync::Arc;

/// Half the length of the model of a piece.
pub const HALF: f32 = 0.52;
/// From the middle of a gate to the middle of its posts, and from the middle of a tower to a place well inside its walls.
const POST: f32 = 0.66;
const CORE: f32 = 0.30;
/// How far the sides of a tower are from its middle.
const TOWER: f32 = 0.46;
/// Ends that are farther apart than this do not belong together: there is a breach, or a street.
const REACH: f32 = 1.25;
/// Across rails they do, up to this. The pillars beside a track stand so far from its middle, and what is left of a piece
/// beyond them has to be longer than that. Where the rails cross very much aslant no arch reaches from one to the other.
const ACROSS: f32 = 4.0;
const CLEAR: f32 = 0.72;
const STUB: f32 = 0.14;
const WIDE: f32 = 2.8;
/// Rails that lie higher than this above the ground pass over the wall. From the second height on they only want a gap in it:
/// no arch could be so high.
const OVER: f32 = 1.15;
const HIGH: f32 = 0.50;

fn is_wall(k: Kind) -> bool { matches!(k, Kind::Wall | Kind::Gate | Kind::Tower) }

/// Where a railway goes through a wall: the feet of the two pillars, or of one if there is nothing on the other side. `of` are
/// the pieces of wall that end at them, `bed` is how high the rails lie.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Portal { pub feet: [Vec2; 2], pub of: [usize; 2], pub bed: f32, pub arch: bool }
/// What is to be seen of every piece: from where to where it reaches, in the order of the buildings in the frame. A railway may
/// leave two parts of one, or none. All is found anew only when a wall or a track has changed.
#[derive(Default)]
pub struct Walls { key: u64, ends: Vec<[Vec2; 2]>, parts: Vec<[Vec2; 2]>, first: Vec<u32>, pub portals: Vec<Portal> }

/// A length of rails close to a wall, and how high its ends lie.
#[derive(Clone, Copy)]
struct Rail { a: Vec2, b: Vec2, bed: [f32; 2], low: bool }
impl Rail {
    /// How far away the rails are, and how high there.
    fn off(&self, p: Vec2) -> (f32, f32) {
        let d = self.b - self.a;
        let t = ((p - self.a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
        (p.distance(self.a + d * t), lerp(self.bed[0], self.bed[1], t))
    }
    fn between(&self, p: Vec2, q: Vec2) -> bool {
        let side = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
        side(self.a, self.b, p) * side(self.a, self.b, q) < 0.0 && side(p, q, self.a) * side(p, q, self.b) <= 0.0
    }
}
/// Where a wall has been cut off beside a track.
struct Cut { at: Vec2, of: usize, bed: f32, low: bool }

/// An end that looks for its neighbour: whose it is, which of the two, where it is and where the piece leads.
struct End { of: usize, side: usize, at: Vec2, out: Vec2 }

impl Walls {
    /// Where the piece at this place in the frame begins and ends, once or twice, or not at all.
    pub fn parts(&self, i: usize) -> &[[Vec2; 2]] { &self.parts[self.first[i] as usize..self.first[i + 1] as usize] }

    /// `ground` tells how high the land lies.
    pub fn follow(&mut self, all: &[BuildingView], tracks: &[Arc<Track>], ground: impl Fn(Vec2) -> f32) {
        let mut key = all.len() as u64;
        for (i, b) in all.iter().enumerate().filter(|(_, b)| is_wall(b.kind)) {
            for v in [i as u32, b.id.0, b.pos.x.to_bits(), b.pos.y.to_bits(), b.angle.to_bits(), b.kind as u32 * 2 + (b.ruin > 0) as u32] { key = (key.rotate_left(23) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15); }
        }
        for t in tracks { for v in [t.id.0, t.serial as u32] { key = (key.rotate_left(23) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15); } }
        if key == self.key && self.ends.len() == all.len() { return; }
        self.key = key;
        self.ends.clear();
        self.ends.extend(all.iter().map(|b| { let d = vec2(b.angle.cos(), b.angle.sin()) * HALF; [b.pos - d, b.pos + d] }));
        let mut pieces: Vec<usize> = (0..all.len()).filter(|&i| is_wall(all[i].kind)).collect();
        pieces.sort_by(|&a, &b| all[a].pos.x.total_cmp(&all[b].pos.x));
        // Of a ruin nobody knows what it was joined to.
        let list: Vec<usize> = pieces.iter().copied().filter(|&i| all[i].ruin == 0).collect();
        let ends = |i: usize| -> Vec<End> {
            let b = &all[i];
            let d = vec2(b.angle.cos(), b.angle.sin());
            let far = match b.kind { Kind::Wall => HALF, Kind::Gate => POST, _ => return vec![] };
            vec![End { of: i, side: 0, at: b.pos - d * far, out: -d }, End { of: i, side: 1, at: b.pos + d * far, out: d }]
        };
        // Rails near every piece.
        let mut rails: HashMap<usize, Vec<Rail>> = HashMap::new();
        for t in tracks {
            for i in (0..t.laid.len()).filter(|&i| t.laid[i] != track::NONE) {
                let (a, b, bed) = (t.course[i], t.course[i + 1], [t.bed[i], t.bed[i + 1]]);
                let rise = (bed[0] - ground(a)).min(bed[1] - ground(b));
                if rise > OVER { continue; }
                let near = pieces.partition_point(|&k| all[k].pos.x < a.x.min(b.x) - ACROSS);
                for &k in pieces[near..].iter().take_while(|&&k| all[k].pos.x < a.x.max(b.x) + ACROSS) {
                    let r = Rail { a, b, bed, low: rise < HIGH };
                    if r.off(all[k].pos).0 < ACROSS { rails.entry(k).or_default().push(r); }
                }
            }
        }
        let crossed = |i: usize, j: usize| rails.get(&i).is_some_and(|r| r.iter().any(|r| r.between(all[i].pos, all[j].pos)));
        // Everything that could be joined, the closest first.
        let mut pairs: Vec<(f32, End, Option<End>, usize)> = vec![];
        for (k, &i) in list.iter().enumerate() {
            for &j in list[k + 1..].iter().take_while(|&&j| all[j].pos.x - all[i].pos.x < 3.0 + ACROSS - REACH) {
                let way = all[j].pos - all[i].pos;
                let reach = if way.length_squared() < 9.0 && !crossed(i, j) { REACH } else if way.length() < 3.0 + ACROSS - REACH && crossed(i, j) { ACROSS } else { continue };
                match (all[i].kind, all[j].kind) {
                    (Kind::Tower, Kind::Tower) => {}
                    (Kind::Tower, _) | (_, Kind::Tower) => {
                        let (tower, piece) = if all[i].kind == Kind::Tower { (i, j) } else { (j, i) };
                        for e in ends(piece) { if e.out.dot(all[tower].pos - all[piece].pos) > 0.0 { let gap = (e.at.distance(all[tower].pos) - TOWER).max(0.0); if gap < reach { pairs.push((gap, e, None, tower)); } } }
                    }
                    _ => for a in ends(i) { for b in ends(j) { if a.out.dot(way) > 0.0 && b.out.dot(way) < 0.0 { let gap = a.at.distance(b.at); if gap < reach { pairs.push((gap, End { ..a }, Some(b), j)); } } } }
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut joint: Vec<[Option<Vec2>; 2]> = vec![[None; 2]; all.len()];
        for (_, a, b, other) in &pairs {
            if joint[a.of][a.side].is_some() || b.as_ref().is_some_and(|b| joint[b.of][b.side].is_some()) { continue; }
            // A gate stands as it is, and so does a tower: what is beside it comes to them.
            let (p, q) = (&all[a.of], &all[*other]);
            let at = match b {
                None => q.pos - (q.pos - p.pos).normalize_or(a.out) * CORE,
                Some(b) if q.kind == Kind::Gate => b.at,
                _ if p.kind == Kind::Gate => a.at,
                _ => (p.pos + q.pos) * 0.5,
            };
            joint[a.of][a.side] = Some(at);
            if let Some(b) = b { joint[b.of][b.side] = Some(at); }
        }
        for &i in list.iter().filter(|&&i| all[i].kind == Kind::Wall) {
            let p = all[i].pos;
            // Where nothing follows, a piece goes on in the direction it comes from.
            self.ends[i] = match joint[i] {
                [Some(a), Some(b)] => [a, b],
                [Some(a), None] => [a, p + (p - a).normalize_or(Vec2::X) * HALF],
                [None, Some(b)] => [p + (p - b).normalize_or(Vec2::X) * HALF, b],
                _ => continue,
            };
        }
        // What the railways leave of them.
        let mut cuts: Vec<Cut> = vec![];
        self.parts.clear();
        self.first.clear();
        for (i, b) in all.iter().enumerate() {
            self.first.push(self.parts.len() as u32);
            if b.kind != Kind::Wall { continue; }
            let [e0, e1] = self.ends[i];
            let Some(near) = rails.get(&i) else { self.parts.push([e0, e1]); continue };
            let closest = |t: f32| near.iter().map(|r| (r.off(e0.lerp(e1, t)), r.low)).min_by(|a, b| a.0.0.total_cmp(&b.0.0)).unwrap();
            let clear = |t: f32| closest(t).0.0 >= CLEAR;
            let n = (e0.distance(e1) / 0.05).ceil().max(1.0) as usize;
            let mut begin = clear(0.0).then_some(0.0);
            for k in 1..=n {
                let (mut u, mut v) = ((k - 1) as f32 / n as f32, k as f32 / n as f32);
                if clear(v) != begin.is_some() {
                    for _ in 0..8 { let m = (u + v) * 0.5; if clear(m) == begin.is_some() { u = m; } else { v = m; } }
                    let ((_, bed), low) = closest(u);
                    if b.ruin == 0 { cuts.push(Cut { at: e0.lerp(e1, u), of: i, bed, low }); }
                    match begin.take() { Some(t) => self.part([e0.lerp(e1, t), e0.lerp(e1, u)]), None => begin = Some(u) }
                }
            }
            if let Some(t) = begin { self.part([e0.lerp(e1, t), e1]); }
        }
        self.first.push(self.parts.len() as u32);
        self.portals.clear();
        // Two pillars with rails between them make a portal, those that are closest to each other first.
        let mut both: Vec<(f32, usize, usize)> = vec![];
        for i in 0..cuts.len() { for j in i + 1..cuts.len() {
            let (p, q) = (&cuts[i], &cuts[j]);
            let gap = p.at.distance(q.at);
            if gap < ACROSS && rails[&p.of].iter().any(|r| r.between(p.at, q.at)) { both.push((gap, i, j)); }
        } }
        both.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut free = vec![true; cuts.len()];
        for (_, i, j) in both {
            if !free[i] || !free[j] { continue; }
            (free[i], free[j]) = (false, false);
            let (p, q) = (&cuts[i], &cuts[j]);
            self.portals.push(Portal { feet: [p.at, q.at], of: [p.of, q.of], bed: p.bed.max(q.bed), arch: p.low && q.low && p.at.distance(q.at) < WIDE });
        }
        for c in (0..cuts.len()).filter(|&i| free[i]).map(|i| &cuts[i]) { self.portals.push(Portal { feet: [c.at; 2], of: [c.of; 2], bed: c.bed, arch: false }); }
    }
    fn part(&mut self, p: [Vec2; 2]) { if p[0].distance(p[1]) > STUB { self.parts.push(p); } }
}

/// A pillar beside a track, as high as the arch and deep in the ground.
pub fn pillar(c: Culture, e: u8) -> Mesh {
    let k = kit(c, e);
    mesh(|b| {
        b.col(k.wall2).boxy(Vec3::Y * -1.2, vec3(0.46, 1.34, 0.68)).col(k.wall).block(Vec3::Y * 0.14, vec3(0.40, 1.14, 0.62), vec2(0.94, 0.94));
        b.col(k.wall2).boxy(Vec3::Y * 1.28, vec3(0.46, 0.07, 0.66)).block(Vec3::Y * 1.35, vec3(0.40, 0.14, 0.60), vec2(0.25, 0.40));
    })
}
/// The arch from the middle of one pillar to the middle of the other, one unit apart along x.
pub fn arch(c: Culture, e: u8) -> Mesh {
    const N: usize = 10;
    let k = kit(c, e);
    let (wide, foot, crown, top, z) = (0.40f32, 0.66f32, 1.05f32, 1.20f32, 0.22f32);
    mesh(|b| {
        let at = |i: usize| { let a = i as f32 / N as f32 * std::f32::consts::PI; vec2(-a.cos() * wide, foot + a.sin() * (crown - foot)) };
        for i in 0..N {
            let (p, q) = (at(i), at(i + 1));
            b.col(k.wall);
            b.quad(vec3(p.x, p.y, z), vec3(q.x, q.y, z), vec3(q.x, top, z), vec3(p.x, top, z)).quad(vec3(q.x, q.y, -z), vec3(p.x, p.y, -z), vec3(p.x, top, -z), vec3(q.x, top, -z));
            b.col(k.wall2).quad(vec3(p.x, p.y, -z), vec3(q.x, q.y, -z), vec3(q.x, q.y, z), vec3(p.x, p.y, z));
            // Wedges of cut stone round the opening.
            let (u, v) = (vec2(p.x * 1.0, p.y + 0.055), vec2(q.x * 1.0, q.y + 0.055));
            let f = z + 0.012;
            b.quad(vec3(p.x, p.y, f), vec3(q.x, q.y, f), vec3(v.x, v.y, f), vec3(u.x, u.y, f)).quad(vec3(q.x, q.y, -f), vec3(p.x, p.y, -f), vec3(u.x, u.y, -f), vec3(v.x, v.y, -f));
        }
        for s in [1.0f32, -1.0] { b.col(k.wall).boxy(vec3(s * 0.45, foot, 0.0), vec3(0.10, top - foot, z * 2.0)); }
        b.col(k.wall2).boxy(Vec3::Y * top, vec3(1.0, 0.045, 0.52));
        for i in 0..3 { b.boxy(vec3((i as f32 - 1.0) * 0.26, top + 0.045, 0.17), vec3(0.13, 0.12, 0.10)); }
        // A signal beside the keystone.
        b.col(0xe9e2d0).mat(mat::PLAIN).boxy(vec3(0.0, crown + 0.035, z + 0.02), vec3(0.09, 0.07, 0.012));
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::culture::Culture;
    use mundarium_sim::util::Id;
    fn piece(id: u32, kind: Kind, x: f32, y: f32, angle: f32) -> BuildingView { BuildingView { id: Id(id), kind, pos: vec2(x, y), angle, culture: Culture::Halmar, epoch: 3, seed: 1, done: 1.0, hp: 1.0, burning: false, ruin: 0, hue: 0, lit: false } }
    /// The ends of all pieces of wall, each pair in the order in which the pieces are given.
    fn joints(all: &[BuildingView]) -> Vec<[Vec2; 2]> { let mut w = Walls::default(); w.follow(all, &[], |_| 0.0); (0..all.len()).map(|i| w.ends[i]).collect() }
    fn meet(a: [Vec2; 2], b: [Vec2; 2]) -> bool { a.iter().any(|p| b.iter().any(|q| p.distance(*q) < 1e-4)) }

    #[test]
    fn pieces_meet_however_they_stand() {
        // A bend, a step aside, and a gap that is a little too wide, with headings that are somewhat off.
        let line = [(0.0f32, 0.0f32, 0.1f32), (1.0, 0.0, 0.3), (1.9, 0.5, 0.6), (2.6, 1.3, 1.2), (3.6, 1.6, -0.2), (4.6, 1.2, 0.0), (6.3, 1.2, 0.1)];
        let all: Vec<BuildingView> = line.iter().enumerate().map(|(i, &(x, y, a))| piece(i as u32, Kind::Wall, x, y, a)).collect();
        let e = joints(&all);
        for i in 1..all.len() { assert!(meet(e[i - 1], e[i]), "pieces {} and {i} are apart: {:?} {:?}", i - 1, e[i - 1], e[i]); }
        for (i, e) in e.iter().enumerate() { let l = e[0].distance(e[1]); assert!((0.7..1.6).contains(&l), "piece {i} is {l} long"); }
        // The first and the last end where they always did.
        assert!((e[0][0].distance(all[0].pos) - HALF).abs() < 1e-4 && (e[6][1].distance(all[6].pos) - HALF).abs() < 1e-4);
        // In whatever order they come, it is the same wall.
        let mut back = all.clone();
        back.reverse();
        let mut f = joints(&back);
        f.reverse();
        for (a, b) in e.iter().zip(&f) { assert!(a[0].distance(b[0]) + a[1].distance(b[1]) < 1e-4); }
    }
    #[test]
    fn towers_and_gates_stay_and_breaches_stay_open() {
        let all = [piece(0, Kind::Wall, 0.0, 0.0, 0.0), piece(1, Kind::Tower, 1.0, 0.0, 0.0), piece(2, Kind::Wall, 1.6, 0.8, 0.9), piece(3, Kind::Gate, 2.4, 1.7, 0.8), piece(4, Kind::Wall, 3.2, 2.5, 0.8),
            // On the other side of a street.
            piece(5, Kind::Wall, 6.2, 5.4, 0.8), piece(6, Kind::Wall, 6.9, 6.1, 0.8), { let mut p = piece(7, Kind::Wall, 7.6, 6.8, 0.8); p.ruin = 3; p }];
        let e = joints(&all);
        let inside = |p: Vec2| (p - all[1].pos).abs().max_element() < TOWER;
        assert!(inside(e[0][1]) && inside(e[2][0]), "{e:?}");
        let post = |s: f32| all[3].pos + vec2(0.8f32.cos(), 0.8f32.sin()) * POST * s;
        assert!(e[2][1].distance(post(-1.0)) < 1e-4 && e[4][0].distance(post(1.0)) < 1e-4, "{e:?}");
        assert!(e[4][1].distance(e[5][0]) > 2.0 && meet(e[5], e[6]) && !meet(e[6], e[7]));
    }
    #[test]
    fn joints_follow_a_change_and_rest_otherwise() {
        let mut all = vec![piece(0, Kind::Wall, 0.0, 0.0, 0.0), piece(1, Kind::Wall, 1.0, 0.2, 0.0)];
        let mut w = Walls::default();
        w.follow(&all, &[], |_| 0.0);
        let (key, was) = (w.key, w.ends[1]);
        all[0].hp = 0.5;
        w.follow(&all, &[], |_| 0.0);
        assert!(w.key == key && w.ends[1] == was && w.parts(1) == [was]);
        // A house next to it moves the wall to another place in the list.
        all.insert(0, piece(9, Kind::House, 0.5, 3.0, 0.0));
        w.follow(&all, &[], |_| 0.0);
        assert!(w.key != key && w.ends[2] == was && w.parts(0).is_empty());
        all.remove(1);
        w.follow(&all, &[], |_| 0.0);
        assert!(w.ends[1][0].distance(vec2(1.0 - HALF, 0.2)) < 1e-4);
        // Rails are laid through it, and nothing else has changed.
        w.follow(&all, &[rails(vec2(1.0, -4.0), vec2(1.0, 4.0), 0.0)], |_| 0.0);
        assert!(w.ends[1][0].distance(vec2(1.0 - HALF, 0.2)) < 1e-4 && w.parts(1).is_empty());
    }
    /// Straight rails from one place to another, so high above the ground.
    fn rails(a: Vec2, b: Vec2, bed: f32) -> Arc<Track> {
        let n = a.distance(b).round() as usize;
        Arc::new(Track { id: Id(1), serial: 7, culture: Culture::Halmar, hue: 0, course: (0..=n).map(|i| a.lerp(b, i as f32 / n as f32)).collect(), bed: vec![bed; n + 1], laid: vec![track::GROUND; n], stops: vec![], wired: false })
    }
    /// How far the rails are from a point of a wall.
    fn off(t: &Track, p: Vec2) -> f32 { t.course.windows(2).map(|w| Rail { a: w[0], b: w[1], bed: [0.0; 2], low: true }.off(p).0).fold(f32::MAX, f32::min) }
    #[test]
    fn a_railway_goes_through_a_wall_and_not_into_it() {
        for turn in [0.0f32, 0.3, -0.6, 0.9] {
            for shift in [0.0f32, 0.2, 0.45, 0.7] {
                for old in [false, true] {
                    let d = Vec2::from_angle(turn + std::f32::consts::FRAC_PI_2);
                    let t = rails(vec2(shift, 0.0) - d * 9.0, vec2(shift, 0.0) + d * 9.0, 0.05);
                    // Whoever built the wall kept away from the rails, or did not know of them yet.
                    let all: Vec<BuildingView> = (-7..=7).map(|i| piece((i + 8) as u32, Kind::Wall, i as f32 * 0.98, 0.0, 0.0)).filter(|b| old || off(&t, b.pos) > 0.95).collect();
                    let mut w = Walls::default();
                    w.follow(&all, std::slice::from_ref(&t), |_| 0.0);
                    let parts: Vec<[Vec2; 2]> = (0..all.len()).flat_map(|i| w.parts(i).to_vec()).collect();
                    for p in &parts { for k in 0..=10 { let q = p[0].lerp(p[1], k as f32 / 10.0); assert!(off(&t, q) > CLEAR - 0.01, "turn {turn} shift {shift}: a wall {} from the rails", off(&t, q)); } }
                    assert_eq!(w.portals.len(), 1, "turn {turn} shift {shift} old {old}: {:?}", w.portals);
                    let q = w.portals[0];
                    assert!(q.arch && q.feet.iter().all(|f| (off(&t, *f) - CLEAR).abs() < 0.02), "{q:?}");
                    // The wall reaches the pillars, except for a stub that is hidden in one of them.
                    for f in q.feet { assert!(parts.iter().flatten().any(|e| e.distance(f) <= STUB + 0.01), "turn {turn} shift {shift}: nothing at {f}"); }
                }
            }
        }
    }
    #[test]
    fn a_viaduct_leads_over_a_wall() {
        let all: Vec<BuildingView> = (-3..=3).map(|i| piece((i + 8) as u32, Kind::Wall, i as f32, 0.0, 0.0)).collect();
        let see = |high: f32| { let mut w = Walls::default(); w.follow(&all, &[rails(vec2(0.3, -5.0), vec2(0.3, 5.0), high)], |_| 0.0); (w.portals.len(), w.portals.iter().filter(|p| p.arch).count(), (0..all.len()).map(|i| w.parts(i).len()).sum::<usize>()) };
        assert_eq!(see(1.6), (0, 0, 7));
        // Too low to pass below it, too high for an arch: there is a gap with a pillar on both sides.
        assert_eq!((see(0.8).0, see(0.8).1), (1, 0));
        assert_eq!((see(0.1).0, see(0.1).1), (1, 1));
        // Along the rails nothing of a wall is left that stood too close to them.
        let mut w = Walls::default();
        w.follow(&all, &[rails(vec2(-6.0, 0.4), vec2(6.0, 0.4), 0.0)], |_| 0.0);
        assert!((0..all.len()).all(|i| w.parts(i).is_empty()) && w.portals.iter().all(|p| !p.arch));
    }
}
