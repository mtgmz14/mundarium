//! Joints between the pieces of a town's wall. The simulation knows where every piece stands. In the picture each one reaches
//! from the joint with the piece before to the joint with the next, so a wall goes round a corner and down a slope in one line.
use glam::{Vec2, vec2};
use mundarium_sim::model::Kind;
use mundarium_sim::view::BuildingView;

/// Half the length of the model of a piece.
pub const HALF: f32 = 0.52;
/// From the middle of a gate to the middle of its posts, and from the middle of a tower to a place well inside its walls.
const POST: f32 = 0.66;
const CORE: f32 = 0.30;
/// How far the sides of a tower are from its middle.
const TOWER: f32 = 0.46;
/// Ends that are farther apart than this do not belong together: there is a breach, or a street.
const REACH: f32 = 1.25;

fn is_wall(k: Kind) -> bool { matches!(k, Kind::Wall | Kind::Gate | Kind::Tower) }

/// Both ends of every piece, in the order of the buildings in the frame. They are found anew only when a wall has changed.
#[derive(Default)]
pub struct Walls { key: u64, ends: Vec<[Vec2; 2]> }

/// An end that looks for its neighbour: whose it is, which of the two, where it is and where the piece leads.
struct End { of: usize, side: usize, at: Vec2, out: Vec2 }

impl Walls {
    /// Where the piece at this place in the frame begins and ends.
    pub fn ends(&self, i: usize) -> [Vec2; 2] { self.ends[i] }

    pub fn follow(&mut self, all: &[BuildingView]) {
        let mut key = all.len() as u64;
        for (i, b) in all.iter().enumerate().filter(|(_, b)| is_wall(b.kind)) {
            for v in [i as u32, b.id.0, b.pos.x.to_bits(), b.pos.y.to_bits(), b.angle.to_bits(), b.kind as u32 * 2 + (b.ruin > 0) as u32] { key = (key.rotate_left(23) ^ v as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15); }
        }
        if key == self.key && self.ends.len() == all.len() { return; }
        self.key = key;
        self.ends.clear();
        self.ends.extend(all.iter().map(|b| { let d = vec2(b.angle.cos(), b.angle.sin()) * HALF; [b.pos - d, b.pos + d] }));
        // Of a ruin nobody knows what it was joined to.
        let mut list: Vec<usize> = (0..all.len()).filter(|&i| is_wall(all[i].kind) && all[i].ruin == 0).collect();
        list.sort_by(|&a, &b| all[a].pos.x.total_cmp(&all[b].pos.x));
        let ends = |i: usize| -> Vec<End> {
            let b = &all[i];
            let d = vec2(b.angle.cos(), b.angle.sin());
            let far = match b.kind { Kind::Wall => HALF, Kind::Gate => POST, _ => return vec![] };
            vec![End { of: i, side: 0, at: b.pos - d * far, out: -d }, End { of: i, side: 1, at: b.pos + d * far, out: d }]
        };
        // Everything that could be joined, the closest first.
        let mut pairs: Vec<(f32, End, Option<End>, usize)> = vec![];
        for (k, &i) in list.iter().enumerate() {
            for &j in list[k + 1..].iter().take_while(|&&j| all[j].pos.x - all[i].pos.x < 3.0) {
                let way = all[j].pos - all[i].pos;
                if way.length_squared() > 9.0 { continue; }
                match (all[i].kind, all[j].kind) {
                    (Kind::Tower, Kind::Tower) => {}
                    (Kind::Tower, _) | (_, Kind::Tower) => {
                        let (tower, piece) = if all[i].kind == Kind::Tower { (i, j) } else { (j, i) };
                        for e in ends(piece) { if e.out.dot(all[tower].pos - all[piece].pos) > 0.0 { let gap = (e.at.distance(all[tower].pos) - TOWER).max(0.0); if gap < REACH { pairs.push((gap, e, None, tower)); } } }
                    }
                    _ => for a in ends(i) { for b in ends(j) { if a.out.dot(way) > 0.0 && b.out.dot(way) < 0.0 { let gap = a.at.distance(b.at); if gap < REACH { pairs.push((gap, End { ..a }, Some(b), j)); } } } }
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::culture::Culture;
    use mundarium_sim::util::Id;
    fn piece(id: u32, kind: Kind, x: f32, y: f32, angle: f32) -> BuildingView { BuildingView { id: Id(id), kind, pos: vec2(x, y), angle, culture: Culture::Halmar, epoch: 3, seed: 1, done: 1.0, hp: 1.0, burning: false, ruin: 0, hue: 0, lit: false } }
    /// The ends of all pieces of wall, each pair in the order in which the pieces are given.
    fn joints(all: &[BuildingView]) -> Vec<[Vec2; 2]> { let mut w = Walls::default(); w.follow(all); (0..all.len()).map(|i| w.ends(i)).collect() }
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
        w.follow(&all);
        let (key, was) = (w.key, w.ends(1));
        all[0].hp = 0.5;
        w.follow(&all);
        assert!(w.key == key && w.ends(1) == was);
        // A house next to it moves the wall to another place in the list.
        all.insert(0, piece(9, Kind::House, 0.5, 3.0, 0.0));
        w.follow(&all);
        assert!(w.key != key && w.ends(2) == was);
        all.remove(1);
        w.follow(&all);
        assert!(w.ends(1)[0].distance(vec2(1.0 - HALF, 0.2)) < 1e-4);
    }
}
