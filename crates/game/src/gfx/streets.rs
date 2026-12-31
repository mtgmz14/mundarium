//! What late inventions leave in the streets and along the railways: electric lamps, and poles with the wires of the telegraph.
use super::ground::Ground;
use super::lamps::seen;
use super::mesh::{Mesh, mat, mesh};
use super::models::{DARKWOOD, IRON, PALEWOOD};
use super::noise::Pic;
use super::scene::{Inst, Part, Shot, Sprite, fl};
use super::trains::{Piece, level};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::CHUNK;
use mundarium_sim::rail::{Track, track};
use mundarium_sim::util::{hash01, smooth};
use mundarium_sim::view::Frame;

/// How high the light of a street lamp hangs, and how far from its post.
const HEAD: f32 = 0.86;
const ARM: f32 = 0.15;
/// How high the wires hang on their poles, and how far to each side.
const WIRE: f32 = 1.27;
const SPREAD: f32 = 0.11;
/// A pole stands at every third point of a line.
const APART: usize = 3;

/// A place for a lamp beside a paved street, whether the town has any or not.
#[derive(Clone, Copy, Debug)]
pub struct Post { pub pos: Vec2, /** Towards the middle of the street. */ pub out: Vec2, pub town: u16 }

/// All such places, chunk by chunk, and the towns that have electricity.
#[derive(Default)]
pub struct Posts { list: Vec<(u32, Vec<Post>)>, /** Middle and size of a town by its number. */ bright: Vec<Option<(Vec2, f32)>> }
impl Posts {
    /// Looks at what has changed on the land and in the towns.
    pub fn renew(&mut self, g: &Ground, f: &Frame) {
        self.bright.clear();
        for t in f.towns.iter().filter(|t| t.bright && !t.moving) {
            let i = t.id.slot();
            if self.bright.len() <= i { self.bright.resize(i + 1, None); }
            self.bright[i] = Some((t.pos, t.radius + 1.5));
        }
        self.list.resize_with(g.stamp.len(), || (u32::MAX, vec![]));
        for (i, (stamp, l)) in self.list.iter_mut().enumerate() { if *stamp != g.stamp[i] { *stamp = g.stamp[i]; Self::plan(i, g, l); } }
    }
    /// One place for every five cells of a street, on the side where nothing else is.
    fn plan(i: usize, g: &Ground, l: &mut Vec<Post>) {
        l.clear();
        let (m, cols) = (&g.map, g.cols());
        let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
        for y in cy..(cy + CHUNK).min(m.h) { for x in cx..(cx + CHUNK).min(m.w) {
            let c = y * m.w + x;
            if m.road[c] < 2 || m.owner[c] == 0 || (x + 2 * y) % 5 != 0 || g.planks(c) { continue; }
            // People walk in the middle of the street.
            let side = [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().filter(|&(dx, dy)| m.idx(x as i32 + dx, y as i32 + dy).is_some_and(|n| m.road[n] == 0 && m.crop[n] == 0 && !m.is_water(n) && !g.railed(n)));
            let Some((dx, dy)) = side.min_by_key(|&(dx, dy)| m.idx(x as i32 + dx, y as i32 + dy).is_some_and(|n| m.tree[n] != 0)) else { continue };
            let d = vec2(dx as f32, dy as f32);
            l.push(Post { pos: vec2(x as f32 + 0.5, y as f32 + 0.5) + d * 0.41, out: -d, town: m.owner[c] });
        } }
    }
    /// The lamps that stand in a chunk.
    pub fn of(&self, chunk: usize) -> impl Iterator<Item = &Post> { self.list.get(chunk).into_iter().flat_map(|l| &l.1).filter(|p| self.shines(p)) }
    fn shines(&self, p: &Post) -> bool { self.bright.get(p.town as usize).copied().flatten().is_some_and(|(at, r)| at.distance_squared(p.pos) < r * r) }
    pub fn any(&self) -> bool { self.bright.iter().any(|b| b.is_some()) }
    /// Not all of them are switched on at the same moment.
    pub fn lit(p: &Post, night: f32) -> f32 { let late = hash01(p.pos.x as i32, p.pos.y as i32, 61) * 0.22; smooth(0.12 + late, 0.20 + late, night) }
}
/// Colour of their light. It is whiter than that of a flame.
pub const LIGHT: Vec3 = vec3(1.0, 0.90, 0.68);

pub fn post() -> Mesh {
    mesh(|b| {
        b.col(IRON).mat(mat::METAL).lathe(Vec3::ZERO, 7, &[(0.062, -0.10), (0.058, 0.03), (0.036, 0.10), (0.021, 0.16), (0.016, HEAD + 0.04), (0.0, HEAD + 0.07)], true);
        // An arm over the street, and a bowl of milk glass under a hat of tin.
        b.beam(vec3(0.0, HEAD + 0.02, 0.0), vec3(ARM, HEAD + 0.075, 0.0), 0.020).beam(vec3(0.0, HEAD - 0.12, 0.0), vec3(ARM * 0.72, HEAD + 0.055, 0.0), 0.014);
        b.col(0xf1ead2).mat(mat::WINDOW).lathe(vec3(ARM, HEAD - 0.055, 0.0), 7, &[(0.0, -0.045), (0.036, -0.030), (0.050, 0.010), (0.048, 0.045)], true);
        b.col(IRON).mat(mat::METAL).lathe(vec3(ARM, HEAD - 0.010, 0.0), 7, &[(0.082, 0.0), (0.030, 0.050), (0.0, 0.085)], false);
    })
}
pub fn pole() -> Mesh {
    mesh(|b| {
        b.col((0x6b543c, mat::PLANK)).beam(vec3(0.0, -0.5, 0.0), vec3(0.0, WIRE + 0.10, 0.0), 0.052);
        b.col(DARKWOOD).beam(vec3(0.0, WIRE - 0.035, -SPREAD - 0.045), vec3(0.0, WIRE - 0.035, SPREAD + 0.045), 0.036);
        b.col(PALEWOOD).beam(vec3(0.0, WIRE - 0.19, 0.0), vec3(0.0, WIRE - 0.045, SPREAD * 0.8), 0.016).beam(vec3(0.0, WIRE - 0.19, 0.0), vec3(0.0, WIRE - 0.045, -SPREAD * 0.8), 0.016);
        // Bells of porcelain.
        for s in [SPREAD, -SPREAD] { b.col(0xdfe3dc).lathe(vec3(0.0, WIRE - 0.018, s), 6, &[(0.026, 0.0), (0.022, 0.022), (0.010, 0.040), (0.0, 0.046)], true); }
    })
}

/// Where the pole at one point of a line stands and which way the line goes there; none where nothing lies.
fn foot(t: &Track, g: &Ground, i: usize) -> Option<(Vec3, Vec2)> {
    let last = t.laid.len();
    let (a, b) = (t.laid[i.saturating_sub(1)], t.laid[i.min(last - 1)]);
    if [a, b].iter().any(|&k| k == track::NONE || k == track::WRECK) { return None; }
    let d = (t.course[(i + 1).min(last)] - t.course[i.saturating_sub(1)]).normalize_or(Vec2::X);
    // Away from the platforms.
    let side = -t.stops.iter().min_by_key(|s| s.0.abs_diff(i as u32)).map_or(1.0, |s| s.1);
    // On a bridge, or where the water comes up to the bank of the railway, they stand on its edge.
    let beside = t.course[i] + d.perp() * side * 0.62;
    if !g.map.inside(beside) { return None; }
    let bridge = a == track::PIERS || b == track::PIERS || g.water(beside).1 > -0.04;
    let p = if bridge { t.course[i] + d.perp() * side * 0.38 } else { beside };
    Some((vec3(p.x, if bridge { level(t, g, i) } else { g.height(p) }, p.y), d))
}
impl Part {
    /// Lamps along the streets of towns that have electricity.
    pub(super) fn lanterns(&mut self, s: &Shot, posts: &Posts, open: &[u8]) {
        if !posts.any() { return; }
        let night = s.env.night;
        for (i, o) in open.iter().enumerate() {
            if o & seen::SOME == 0 { continue; }
            for p in posts.of(i) {
                let at = vec3(p.pos.x, s.ground.height(p.pos), p.pos.y);
                let px = s.view.wide_px(at);
                if px < 5.0 || !s.view.sees(at, 1.4) { continue; }
                let on = Posts::lit(p, night);
                if px > 11.0 {
                    let flags = if on > 0.5 { fl::LIT } else { 0 };
                    let snow = (s.soil.snow(s.ground.map.celsius(s.ground.map.cell(p.pos))) * 120.0) as u8;
                    self.lists[s.lib.rail(Piece::Post)].push(Inst { pos: at.to_array(), scale: 1.0, rot: [p.out.x, p.out.y], cut: 1e6, phase: 0.0, tint: [255, 255, 255, snow], anim: [0, 0, 0, flags], extra: [0, 40, 0, 0] });
                }
                if on > 0.0 { self.sprites.push(Sprite::new(at + vec3(p.out.x * ARM, HEAD - 0.06, p.out.y * ARM), (3.4 / px).max(0.34), LIGHT * 3.0, 0.80 * on * s.halo, Pic::Glow).light()); }
            }
        }
    }
    /// The telegraph follows the rails.
    pub(super) fn wires(&mut self, s: &Shot, open: &[u8]) {
        let g = s.ground;
        for t in s.frame.tracks.iter().filter(|t| t.wired && t.laid.len() > 1) {
            for i in (1..t.course.len()).step_by(APART) {
                let mid = t.course[i];
                if open[g.chunk_at(mid)] & seen::SOME == 0 { continue; }
                let px = s.view.wide_px(vec3(mid.x, t.bed[i], mid.y));
                if px < 8.0 { continue; }
                let Some((at, d)) = foot(t, g, i) else { continue };
                if !s.view.sees(at, 5.0) { continue; }
                let snow = (s.soil.snow(g.map.celsius(g.map.cell(mid))) * 110.0) as u8;
                self.lists[s.lib.rail(Piece::Pole)].push(Inst { pos: at.to_array(), scale: 1.0, rot: [d.x, d.y], cut: 1e6, phase: 0.0, tint: [255, 255, 255, snow], anim: [0, 0, 0, 0], extra: [0, 60, 0, 0] });
                let Some((next, e)) = (i + APART < t.course.len()).then(|| foot(t, g, i + APART)).flatten() else { continue };
                // From afar both wires are one.
                let (faint, sides): (f32, &[f32]) = if px > 26.0 { (0.85, &[SPREAD, -SPREAD]) } else { (0.85 * smooth(8.0, 14.0, px), &[0.0]) };
                for &w in sides {
                    let hang = |p: Vec3, d: Vec2| p + vec3(-d.y * w, WIRE + 0.02, d.x * w);
                    let (a, b) = (hang(at, d), hang(next, e));
                    // It sags a little between two poles.
                    let low = (a + b) * 0.5 - Vec3::Y * (0.030 * a.distance(b));
                    let day = 1.0 - s.env.night * 0.7;
                    for (p, q) in [(a, low), (low, b)] { self.sprites.push(Sprite::line(p, q, (0.6 / px).max(0.007), vec3(0.050, 0.044, 0.038) * day, faint)); }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::culture::Culture;
    use mundarium_sim::util::Id;
    use mundarium_sim::view::TownView;

    /// Lamps stand beside a street and not on it, on dry land, and only in towns that have electricity.
    #[test]
    fn lamps_stand_beside_the_street() {
        let mut g = Ground::new(48, 48);
        g.map.height.fill(2.0);
        for x in 4..44 { let c = 20 * 48 + x; g.map.road[c] = 2; g.map.owner[c] = if x < 24 { 1 } else { 2 }; }
        // Water on one side, and rails between.
        for x in 4..44 { g.map.water[19 * 48 + x] = 2.6; }
        let mut f = Frame::default();
        let mut p = Posts::default();
        p.renew(&g, &f);
        assert!(!p.any() && (0..g.stamp.len()).all(|i| p.of(i).next().is_none()), "no town has any light");
        for (i, x) in [(1, 14.0), (2, 34.0)] {
            f.towns.push(TownView { id: Id(i), name: String::new(), pos: vec2(x, 20.5), state: Id(1), hue: 0, emblem: 0, culture: Culture::Halmar, epoch: 4, people: 90, radius: 9.0, capital: i == 1, famine: false, sick: false, held: false, unrest: 0.0, moving: false, bright: i == 1 });
        }
        p.renew(&g, &f);
        let all: Vec<Post> = (0..g.stamp.len()).flat_map(|i| p.of(i)).copied().collect();
        assert_eq!(all.len(), 4, "one for every five cells of twenty");
        for q in &all { assert!(q.town == 1 && (q.pos.y - 20.91).abs() < 1e-4 && q.out == vec2(0.0, -1.0), "{q:?}"); }
        // They come on one after the other when it gets dark, and all of them burn at night.
        assert!(all.iter().all(|q| Posts::lit(q, 0.05) == 0.0 && Posts::lit(q, 0.6) == 1.0));
    }
}
