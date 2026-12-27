//! Whales and dolphins. The simulation knows nothing of them: like the birds they are there only to be seen, and where they swim
//! follows from the clock alone.
//!
//! A body is bent along a circle and turns round the middle of this circle, which lies below the surface. So the head comes up
//! first, the back rolls over after it and the flukes go down last, as if the animal swam over a hill.
use super::ground::Ground;
use super::mesh::*;
use super::noise::Pic;
use super::scene::{Fleet, Inst, Misc, Part, Shot, Sprite};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::util::{hash01, smooth};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Swimmer { Whale, Dolphin }
use Swimmer::*;
/// How one of them comes out of the water: only the back, or the flukes as well before it goes down for a while, or all of it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Way { Breath, Dive, Leap }

/// A school and what it is doing.
pub struct Pod { pub what: Swimmer, pub at: Vec2, /** Seconds since it came up, or, below zero, until it will. */ pub up: f32, seed: (i32, i32), round: i32 }

impl Swimmer {
    /// Radius of the circle along which the body is bent, its length and how thick it is above its middle line.
    const fn body(self) -> (f32, f32, f32) { match self { Whale => (1.60, 3.60, 0.34), Dolphin => (0.55, 0.80, 0.085) } }
    /// There may be one school in every square of so many cells.
    const fn square(self) -> f32 { match self { Whale => 74.0, Dolphin => 82.0 } }
    /// Seconds from one breath to the next, how many there are, and how long it takes until the school comes up again.
    const fn rhythm(self) -> (f32, i32, f32) { match self { Whale => (6.4, 4, 50.0), Dolphin => (2.7, 9, 47.0) } }
    /// Seconds from one time that a school comes up to the next.
    pub fn round(self) -> f32 { self.rhythm().2 }
    /// Water that suits them.
    fn home(self, deep: f32) -> bool { match self { Whale => deep > 3.6, Dolphin => (0.9..7.0).contains(&deep) } }
    fn number(self, seed: (i32, i32)) -> i32 { let r = hash01(seed.0, seed.1, 931); match self { Whale => 2 + (r * 2.4) as i32, Dolphin => 4 + (r * 4.0) as i32 } }
    pub fn model(self) -> Mesh { match self { Whale => whale(), Dolphin => dolphin() } }
    fn mesh(self) -> Misc { match self { Whale => Misc::Whale, Dolphin => Misc::Dolphin } }
    /// Angle through which a body turns from the first moment to the last, from where to where, how fast, and how high the middle
    /// of the circle is then: first at the beginning and then at the end.
    fn roll(self, way: Way) -> (f32, f32, f32, [f32; 2]) {
        let (r, long, thick) = self.body();
        let (speed, lift) = match (self, way) {
            (Whale, Way::Breath) => (0.80, [-r; 2]), (Whale, Way::Dive) => (0.80, [-r, 0.72 - r]), (Whale, Way::Leap) => (1.75, [-0.30; 2]),
            (Dolphin, _) => (3.3, [-0.30; 2]),
        };
        // The back touches the surface at this angle from the highest point. The flukes reach out behind the end of the body.
        let rim = |lift: f32| (-lift / (r + thick)).clamp(-1.0, 1.0).acos();
        let tail = match self { Whale => 0.48, Dolphin => 0.10 } / r;
        (-(0.5 * long / r + rim(lift[0])), 0.5 * long / r + rim(lift[1]) + tail, speed, lift)
    }
}

fn home(what: Swimmer, seed: (i32, i32)) -> Vec2 {
    let h = |k: u32| hash01(seed.0, seed.1, 900 + k + what as u32 * 20);
    vec2(seed.0 as f32 + 0.25 + 0.5 * h(0), seed.1 as f32 + 0.25 + 0.5 * h(1)) * what.square()
}
/// Where a school is at a moment. It wanders about its home and never swims straight on.
fn path(what: Swimmer, seed: (i32, i32), t: f32) -> Vec2 {
    let h = |k: u32| hash01(seed.0, seed.1, 900 + k + what as u32 * 20);
    let slow = match what { Whale => 0.021, Dolphin => 0.043 };
    home(what, seed) + vec2((t * slow * (0.8 + 0.4 * h(2)) + h(3) * TAU).sin(), (t * slow * (0.8 + 0.4 * h(4)) + h(5) * TAU).cos()) * what.square() * 0.30
}
/// Every school whose home has the right water, wherever it is.
pub fn pods(g: &Ground, t: f32) -> impl Iterator<Item = Pod> + '_ {
    let size = vec2(g.map.w as f32, g.map.h as f32);
    [Whale, Dolphin].into_iter().flat_map(move |what| {
        let side = what.square();
        let (nx, ny) = ((size.x / side).ceil() as i32, (size.y / side).ceil() as i32);
        (0..nx * ny).filter_map(move |i| {
            let seed = (i % nx, i / nx);
            let (home, at) = (home(what, seed), path(what, seed, t));
            if !g.map.inside(home) || !g.map.inside(at) || !what.home(g.water(home).1) { return None; }
            let round = what.rhythm().2;
            let k = t / round + hash01(seed.0, seed.1, 940 + what as u32);
            let (n, up) = (k.floor(), k.fract() * round);
            let show = what.rhythm().0 * what.rhythm().1 as f32;
            // What is over counts towards the next time.
            Some(if up > show + 4.0 { Pod { what, at, up: up - round, seed, round: n as i32 + 1 } } else { Pod { what, at, up, seed, round: n as i32 } })
        })
    })
}

impl Pod {
    /// Something that tells this school from all others.
    pub fn key(&self) -> u64 { (self.seed.0 as u64) << 20 | (self.seed.1 as u64) << 2 | self.what as u64 }
    /// The middle of the place where it will be seen this time, if there is open water all the way.
    pub fn place(&self, g: &Ground, now: f32, warm: f32) -> Option<Vec2> {
        let (gap, times, _) = self.what.rhythm();
        let at = |k: i32| path(self.what, self.seed, now - self.up + (k as f32 + 0.5) * gap);
        (0..times).all(|k| { let p = at(k); g.map.inside(p) && g.water(p).1 > self.what.body().0 && !shut(g, warm, p) }).then(|| (at(0) + at(times - 1)) * 0.5)
    }
    /// Everybody who is just coming out of the water, was a moment ago or will be in a moment. `grow` makes them larger.
    fn rolls(&self, g: &Ground, now: f32, warm: f32, grow: f32, mut each: impl FnMut(Roll)) {
        let what = self.what;
        let (gap, times, _) = what.rhythm();
        let h = |i: i32, k: u32| hash01(self.seed.0 * 31 + i, self.seed.1 * 17 + self.round, 950 + k);
        for i in 0..what.number(self.seed) {
            // The third whale is a calf that keeps close to its mother.
            let calf = what == Whale && i == 2;
            let size = grow * if calf { 0.56 } else { 0.90 + 0.16 * hash01(self.seed.0 + i, self.seed.1, 960) };
            let (row, right) = (((i + 1) / 2) as f32, if i % 2 == 0 { 1.0 } else { -1.0 });
            let berth = if what == Whale { vec2(-2.3 * row, 1.9 * row * right) } else { vec2(-0.75 * row - 0.9 * h(i, 1), 0.62 * row * right + 0.4 * h(i, 2)) } * grow;
            let late = if what == Whale { 1.15 * i as f32 + 0.8 * h(i, 3) } else { 1.9 * h(i, 3) };
            for k in 0..times {
                let way = match what { Dolphin => Way::Leap, Whale if k + 1 < times => Way::Breath, Whale if !calf && h(i, 4) < 0.22 => Way::Leap, Whale => Way::Dive };
                let since = self.up - k as f32 * gap - late;
                let (from, to, speed, _) = what.roll(way);
                let all = (to - from) / speed;
                if !(-1.6..all + 3.2).contains(&since) { continue; }
                // It stays above one place of the sea while it rolls.
                let mid = now - since + all * 0.5;
                let d = (path(what, self.seed, mid + 0.2) - path(what, self.seed, mid - 0.2)).normalize_or(Vec2::X);
                let q = path(what, self.seed, mid) + d * berth.x + d.perp() * berth.y;
                let r = what.body().0;
                let room = |k: f32| { let p = q + d * (k * r * size); g.map.inside(p) && g.water(p).1 > r * 0.8 };
                if [-1.3, 0.0, 1.3].iter().all(|k| room(*k)) && !shut(g, warm, q) { each(Roll { what, way, at: q, d, size, seed: h(i, 5 + k as u32), since, all }); }
            }
        }
    }
}
/// One of a school at one of its breaths, `since` seconds after it touched the surface from below; `all` is how long it takes.
#[derive(Clone, Copy)]
struct Roll { what: Swimmer, way: Way, at: Vec2, d: Vec2, size: f32, seed: f32, since: f32, all: f32 }
impl Roll {
    /// Seconds since it breathed out: as soon as its head is above the water.
    fn breath(&self) -> f32 { let ((r, long, _), (from, _, speed, _)) = (self.what.body(), self.what.roll(self.way)); self.since - (-0.36 * long / r - 0.16 - from) / speed }
    /// Seconds since most of it has fallen back into the water after a leap.
    fn fall(&self) -> f32 {
        let ((r, long, thick), (from, _, speed, lift)) = (self.what.body(), self.what.roll(self.way));
        self.since - ((-lift[1] / (r + thick)).clamp(-1.0, 1.0).acos() - 0.25 * long / r - from) / speed
    }
}
/// Something to be heard: the breath of a whale, or a body that falls back into the water.
#[derive(Clone, Copy, Debug)]
pub struct Blow { pub what: Swimmer, pub at: Vec2, pub size: f32, pub leap: bool }
/// Everything of that kind between two moments, not farther from `ear` than `reach`.
pub fn blows(g: &Ground, warm: f32, was: f32, now: f32, ear: Vec2, reach: f32) -> Vec<Blow> {
    let mut all = vec![];
    for pod in pods(g, now).filter(|p| p.at.distance(ear) < reach) {
        pod.rolls(g, now, warm, 1.0, |b| {
            let leap = b.way == Way::Leap;
            if (0.0..now - was).contains(&if leap { b.fall() } else { b.breath() }) { all.push(Blow { what: b.what, at: b.at, size: b.size, leap }); }
        });
    }
    all
}
impl Part {
    pub(super) fn whales(&mut self, s: &Shot, fleets: &[Fleet]) {
        let light = (s.env.sun_col * s.env.sun.y.max(0.15) * 0.45 + s.env.sky) * 0.9;
        for pod in pods(s.ground, s.clock) {
            let what = pod.what;
            let at = vec3(pod.at.x, 0.0, pod.at.y);
            let px = s.view.wide_px(at);
            let least = if what == Whale { 2.6 } else { 8.0 };
            if px < least || !s.view.sees(at, 9.0) { continue; }
            // They shrink more slowly than the sea, so that something is left of them from far above.
            let grow = (if what == Whale { 8.0 } else { 26.0 } / px).clamp(1.0, 1.7) * smooth(least, least * 1.4, px);
            pod.rolls(s.ground, s.clock, s.env.warm, grow, |b| if fleets.iter().all(|f| f.pos.distance_squared(b.at) > 30.0) { self.swimmer(s, b, light); });
        }
    }
    fn swimmer(&mut self, s: &Shot, b: Roll, light: Vec3) {
        let Roll { what, way, at: q, d, size, seed, since, all } = b;
        let (r, long, thick) = what.body();
        let (from, _, speed, lift) = what.roll(way);
        let y = s.ground.water(q).0;
        let half = 0.5 * long / r;
        let turn = from + since * speed;
        let lift = lift[0] + (lift[1] - lift[0]) * smooth(0.30, 0.62, since / all);
        let rim = (-lift / (r + thick)).clamp(-1.0, 1.0).acos();
        let along = |x: f32| q + d * (x * size);
        let flat = |p: Vec2, size: f32, a: f32, pic: Pic, spin: f32| Sprite::new(vec3(p.x, y + 0.03, p.y), size, light, a, pic).flat().spin(spin);
        // A dark back below the surface before it breaks it, and once more when it sinks.
        let under = smooth(-1.6, -0.4, since) * smooth(0.9, 0.1, since) + smooth(all - 0.7, all, since) * smooth(all + 1.8, all + 0.4, since) * 0.8;
        if under > 0.02 && way != Way::Leap {
            let p = along((turn * r).clamp(-1.35 * r, 1.35 * r));
            let mut f = Sprite::new(vec3(p.x, y + 0.02, p.y), thick * 1.25 * size, Vec3::ZERO, 0.42 * under, Pic::Shadow).along(vec3(d.x, 0.0, d.y), long * 0.36 / thick);
            f.mode = 3.0;
            self.sprites.push(f);
        }
        if since > 0.0 && since < all {
            // The wheel turns round x, so the model swims towards +z.
            let c = vec2(d.y, -d.x);
            self.lists[s.lib.misc(what.mesh())].push(Inst { pos: [q.x, y + lift * size, q.y], scale: size, rot: [c.x, c.y], cut: 1e6, phase: turn, tint: [255, 255, 255, 0], anim: [0; 4], extra: [0; 4] });
            // White water where the body comes out and where it goes in again.
            for side in [-1.0f32, 1.0] {
                let a = side * rim;
                let there = smooth(0.0, 0.25, half - (a - turn).abs());
                if there > 0.02 {
                    let p = along(a.sin() * (r + thick * 0.3));
                    // Torn by the flanks, not a ring laid on the water.
                    for j in 0..5 {
                        let e = hash01(j, (seed * 1000.0) as i32, 964);
                        let o = Vec2::from_angle(j as f32 * 1.3 + seed * 7.0) * thick * (0.75 + 0.65 * e) * size;
                        self.sprites.push(flat(p + o, thick * (0.62 + 0.75 * e) * size, (0.40 + 0.35 * e) * there, Pic::Foam, e * 9.0 + since * (0.5 - e)));
                    }
                }
            }
        }
        // It breathes out as soon as its head is above the water.
        let breath = b.breath();
        if what == Whale && way != Way::Leap && breath > 0.0 && breath < 2.9 {
            let p = along(-0.16 * r);
            for j in 0..9 {
                let e = hash01(j, (seed * 1000.0) as i32, 961);
                let age = breath - j as f32 * 0.055;
                if age <= 0.0 { continue; }
                let up = (0.22 + 1.30 * (0.35 + 0.65 * (j as f32 / 8.0)) * (1.0 - (-age * 2.6).exp()) - 0.10 * age * age).max(0.05);
                let o = s.env.wind * age * 0.35 + vec2(e - 0.5, hash01(j, (seed * 1000.0) as i32, 962) - 0.5) * (0.10 + 0.20 * age);
                let a = 0.62 * smooth(0.0, 0.12, age) * smooth(2.4, 0.7, age);
                self.sprites.push(Sprite::new(vec3(p.x + o.x * size, y + up * size, p.y + o.y * size), (0.10 + 0.17 * age) * size, light * 1.12, a, if j % 2 == 0 { Pic::Mist } else { Pic::Smoke }).spin(e * 6.0 + age * 0.4));
            }
        }
        // What falls back throws up water, most of all when half of it is in again.
        let fall = b.fall();
        if way == Way::Leap && fall > 0.0 && fall < 2.4 {
            let (p, big) = (along(rim.sin() * r), thick * size);
            let n = if what == Whale { 14 } else { 5 };
            for j in 0..n {
                let e = hash01(j, (seed * 1000.0) as i32, 963);
                let a = j as f32 / n as f32 * TAU + seed * 7.0;
                let t = fall * if what == Whale { 1.0 } else { 1.9 };
                let (out, up) = ((0.9 + 2.0 * e) * t * (1.0 - 0.18 * t).max(0.4), (3.4 + 3.0 * e) * t - 4.4 * t * t);
                if up < 0.0 && t > 0.2 { continue; }
                self.sprites.push(Sprite::new(vec3(p.x + a.cos() * out * big, y + up.max(0.0) * big, p.y + a.sin() * out * big), big * (0.55 + 0.5 * t), light * 1.1, 0.75 * smooth(1.6, 0.4, t), if j % 3 == 0 { Pic::Smoke2 } else { Pic::Mist }).spin(e * 6.0));
            }
        }
        // Foam that is left behind spreads and fades.
        let rest = if way == Way::Leap { fall } else { since - all * 0.8 };
        if rest > 0.0 {
            let (p, k) = (along(rim.sin() * r * if way == Way::Leap { 1.0 } else { 0.7 }), if way == Way::Breath { 0.6 } else { 1.0 });
            let slow = if what == Whale { 1.0 } else { 1.5 };
            let a = smooth(0.0, 0.3, rest) * smooth(3.4 / slow, 0.5, rest) * 0.62 * k;
            if a > 0.02 { for j in 0..if what == Whale { 7 } else { 4 } {
                let (e, f) = (hash01(j, (seed * 1000.0) as i32, 965), hash01(j, (seed * 1000.0) as i32, 966));
                let o = Vec2::from_angle(j as f32 * 2.4 + seed * 9.0) * thick * (0.5 + 1.1 * e + (0.45 + 0.5 * f) * rest) * size * k;
                self.sprites.push(flat(p + o, thick * (0.70 + 0.8 * f + 0.45 * rest) * size * k, a * (0.45 + 0.55 * e), Pic::Foam, f * 9.0 + rest * 0.3 * (e - 0.5)));
            } }
            if way != Way::Breath && what == Whale { self.sprites.push(flat(p, thick * (2.0 + 2.6 * rest) * size, a * 0.13, Pic::Ring, 0.0)); }
        }
    }
}

/// Nobody comes up through the ice, nor where the water is poisoned.
fn shut(g: &Ground, warm: f32, p: Vec2) -> bool { let c = g.map.cell(p); g.map.rad[c] > 12 || g.mats[1][c][2] as f32 / 255.0 * 80.0 - 40.0 + warm < -6.0 }

// ---- models ------------------------------------------------------------------------------------------------

/// A body bent along its circle. `shape` tells for a place from the snout at 0 to the tail at 1 how far it reaches to the side, up
/// and down; `paint` gets this place and how far up on the body it is, from -1 to 1.
fn bent(b: &mut Builder, what: Swimmer, n: usize, shape: &[[f32; 4]], paint: impl Fn(f32, f32, usize) -> u32) {
    let rings: Vec<_> = shape.iter().map(|&[u, side, above, below]| { let (c, up, _) = spine(what, u); (c, Vec3::X * side, up * above, up * below) }).collect();
    b.loft(&rings, n, |k, j| { let turn = (j as f32 + 0.5) / n as f32 * TAU; (paint((shape[k][0] + shape[k + 1][0]) * 0.5, turn.sin(), j), mat::PLAIN) });
}
/// The middle line at a place, what is up there and which way is forward.
fn spine(what: Swimmer, u: f32) -> (Vec3, Vec3, Vec3) {
    let (r, long, _) = what.body();
    let (s, c) = ((0.5 - u) * long / r).sin_cos();
    (vec3(0.0, c, s) * r, vec3(0.0, c, s), vec3(0.0, -s, c))
}
/// A thin plate with its corners given along `u` and `v`; its tips bend upwards a little.
fn plate(b: &mut Builder, at: Vec3, u: Vec3, v: Vec3, thick: f32, [top, under]: [u32; 2], pts: &[(f32, f32)]) {
    let n = u.cross(v).normalize();
    let p = |i: usize, s: f32| { let q = pts[i % pts.len()]; at + u * q.0 + v * q.1 + n * (s * thick * 0.5) };
    b.col(top);
    for i in 1..pts.len() - 1 { b.tri(p(0, 1.0), p(i, 1.0), p(i + 1, 1.0)); }
    for i in 0..pts.len() { b.quad(p(i, 1.0), p(i, -1.0), p(i + 1, -1.0), p(i + 1, 1.0)); }
    b.col(under);
    for i in 1..pts.len() - 1 { b.tri(p(0, -1.0), p(i + 1, -1.0), p(i, -1.0)); }
}
/// The tail: two blades that lie flat, `wide` from the middle to a tip.
fn flukes(b: &mut Builder, what: Swimmer, wide: f32, thick: f32, tones: [u32; 2]) {
    let (c, up, fore) = spine(what, 0.985);
    for side in [1.0f32, -1.0] {
        let u = (Vec3::X * side + up * 0.12).normalize() * wide;
        let v = -fore * wide;
        let mut pts = [(0.0, -0.22), (0.25, -0.10), (0.62, 0.16), (1.0, 0.62), (0.94, 0.72), (0.52, 0.46), (0.20, 0.36), (0.0, 0.26)];
        if side > 0.0 { plate(b, c, u, v, thick, tones, &pts); continue; }
        // Seen from above the corners of the other side run with the clock.
        pts[1..].reverse();
        plate(b, c, v, u, thick, tones, &pts.map(|p| (p.1, p.0)));
    }
}
fn whale() -> Mesh {
    mesh(|b| {
        b.seed(41);
        b.bone(bone::SAILS, Vec3::ZERO);
        let shape = [
            [0.000, 0.05, 0.03, 0.04], [0.025, 0.13, 0.08, 0.10], [0.070, 0.20, 0.13, 0.17], [0.140, 0.27, 0.20, 0.25], [0.230, 0.33, 0.27, 0.32], [0.330, 0.36, 0.32, 0.34], [0.430, 0.35, 0.33, 0.32],
            [0.540, 0.30, 0.30, 0.27], [0.650, 0.23, 0.24, 0.21], [0.760, 0.150, 0.17, 0.15], [0.860, 0.090, 0.115, 0.10], [0.940, 0.055, 0.070, 0.06], [1.000, 0.040, 0.040, 0.04],
        ];
        bent(b, Whale, 16, &shape, |u, up, j| {
            // The throat has pleats; its light skin ends behind the flippers.
            if up < -0.35 && u < 0.52 { [0xaab4b8, 0x8c989f][j % 2] } else if up < -0.10 && u < 0.46 { 0x5a6872 } else if u < 0.10 { 0x36424d } else { [0x2b3742, 0x2f3c48][(j / 2) % 2] }
        });
        // A low fin far back, on a hump.
        let (c, up, fore) = spine(Whale, 0.655);
        plate(b, c + up * 0.21, fore, up, 0.05, [0x2a3540; 2], &[(-0.20, 0.0), (0.24, 0.0), (-0.02, 0.13), (-0.13, 0.16)]);
        // Long flippers, white below.
        let (c, up, fore) = spine(Whale, 0.275);
        for side in [1.0f32, -1.0] {
            let out = (Vec3::X * side * 0.80 - fore * 0.52 - up * 0.34).normalize();
            let v = out.cross(up * side).normalize();
            plate(b, c + Vec3::X * side * 0.27 - up * 0.14, out, v, 0.045, if side > 0.0 { [0xc4cccf, 0x44515c] } else { [0x44515c, 0xc4cccf] }, &[(0.0, -0.12), (0.45, -0.13), (0.92, -0.05), (1.02, 0.03), (0.60, 0.09), (0.0, 0.12)]);
            // An eye low on the side of the head.
            let (e, up, _) = spine(Whale, 0.165);
            b.col(0x0c0f12).blob(e + Vec3::X * side * 0.283 - up * 0.045, Vec3::splat(0.022), 4, 6, 0.0);
        }
        flukes(b, Whale, 0.66, 0.05, [0x2b3742, 0x8f9aa0]);
        // Barnacles on the snout and the two holes through which it breathes.
        for i in 0..11 {
            let (u, a, big) = (0.02 + 0.10 * b.rnd(), 0.5 + 2.1 * b.rnd(), 0.012 + 0.012 * b.rnd());
            let (c, up, _) = spine(Whale, u);
            let (side, tall) = (0.10 + 1.9 * (u - 0.02).clamp(0.0, 0.07), 0.06 + 1.5 * (u - 0.02).clamp(0.0, 0.07));
            b.col([0xb9b5a2, 0x9d9b8c][i % 2]).blob(c + Vec3::X * a.cos() * side + up * a.sin() * tall, Vec3::splat(big), 3, 5, 0.2);
        }
        let (c, up, _) = spine(Whale, 0.14);
        for side in [1.0f32, -1.0] { b.col(0x11161b).blob(c + up * 0.200 + Vec3::X * side * 0.026, vec3(0.014, 0.012, 0.030), 3, 5, 0.0); }
    })
}
fn dolphin() -> Mesh {
    mesh(|b| {
        b.bone(bone::SAILS, Vec3::ZERO);
        let shape = [
            [0.00, 0.008, 0.006, 0.006], [0.03, 0.015, 0.010, 0.011], [0.095, 0.021, 0.015, 0.015], [0.125, 0.042, 0.042, 0.026], [0.19, 0.063, 0.064, 0.050], [0.30, 0.076, 0.080, 0.070], [0.44, 0.077, 0.085, 0.074],
            [0.58, 0.063, 0.074, 0.062], [0.72, 0.040, 0.054, 0.044], [0.85, 0.020, 0.032, 0.026], [0.94, 0.012, 0.018, 0.015], [1.00, 0.010, 0.010, 0.010],
        ];
        bent(b, Dolphin, 12, &shape, |_, up, _| if up > 0.45 { 0x445666 } else if up > -0.20 { 0x758996 } else { 0xd8dedd });
        let (c, up, fore) = spine(Dolphin, 0.50);
        plate(b, c + up * 0.075, fore, up, 0.012, [0x3f5060; 2], &[(-0.075, 0.0), (0.070, 0.0), (-0.030, 0.085), (-0.085, 0.100)]);
        let (c, up, fore) = spine(Dolphin, 0.27);
        for side in [1.0f32, -1.0] {
            let out = (Vec3::X * side * 0.75 - fore * 0.60 - up * 0.42).normalize();
            let v = out.cross(up * side).normalize();
            plate(b, c + Vec3::X * side * 0.060 - up * 0.030, out, v, 0.012, [0x445666; 2], &[(0.0, -0.032), (0.10, -0.022), (0.14, 0.008), (0.08, 0.020), (0.0, 0.026)]);
            let (e, up, _) = spine(Dolphin, 0.150);
            b.col(0x0c0f12).blob(e + Vec3::X * side * 0.050 + up * 0.006, Vec3::splat(0.007), 3, 5, 0.0);
        }
        flukes(b, Dolphin, 0.135, 0.012, [0x445666, 0x93a4ae]);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::{map::{MapCfg, Shape}, view::{Focus, Frame}, world::{World, WorldCfg}};

    fn islands() -> Ground {
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 5, size: 384, shape: Shape::Archipelago, ..Default::default() }, ..Default::default() });
        let (mut g, mut f) = (Ground::new(w.map.w, w.map.h), Frame::default());
        w.frame(Focus::None, 0, &mut f);
        g.update(&f.chunks);
        g
    }
    #[test]
    fn schools_come_up_again_and_again_in_their_own_water() {
        let g = islands();
        for what in [Whale, Dolphin] {
            let count = |t: f32| pods(&g, t).filter(|p| p.what == what).count();
            assert!(count(10.0) >= 3 && count(10.0) == count(900.0), "{what:?}: {} schools, later {}", count(10.0), count(900.0));
            let (mut shown, mut last) = (std::collections::BTreeSet::new(), std::collections::BTreeMap::<u64, (f32, Vec2)>::new());
            for i in 0..1200 {
                let t = 50.0 + i as f32 * 0.5;
                for p in pods(&g, t).filter(|p| p.what == what) {
                    if let Some((up, at)) = last.insert(p.key(), (p.up, p.at)) {
                        // Time goes on for them, and nobody jumps from one place to another.
                        assert!((p.up - up - 0.5).abs() < 0.01 || p.up < 0.0 && up > 0.0, "{what:?} was at {up} and is at {} half a second later", p.up);
                        assert!(p.at.distance(at) < 1.2, "{what:?} swam {} in half a second", p.at.distance(at));
                    }
                    let Some(place) = p.place(&g, t, 0.0) else { continue };
                    assert!(g.water(place).1 > 0.3, "{what:?} on dry land at {place}");
                    if (0.0..0.5).contains(&p.up) { shown.insert(p.key()); }
                }
            }
            assert!(shown.len() >= 3, "only {} schools of {what:?} were ever seen", shown.len());
        }
    }
    /// Every breath and every leap is heard once, however the time is cut into pictures.
    #[test]
    fn every_breath_is_heard_once() {
        let g = islands();
        let hear = |step: f32| {
            let (mut t, mut n) = (100.0, [0; 2]);
            while t < 200.0 { for b in blows(&g, 0.0, t, t + step, Vec2::splat(192.0), 1e3) { n[(b.what == Dolphin) as usize] += 1; } t += step; }
            n
        };
        let (fine, rough) = (hear(1.0 / 64.0), hear(0.25));
        assert!(fine[0] > 20 && fine[1] > 40, "only {fine:?} in a hundred seconds");
        assert_eq!(fine, rough);
    }
    /// Before the first moment and after the last one all of a body is below the surface.
    #[test]
    fn nobody_appears_out_of_nothing() {
        for (what, way) in [(Whale, Way::Breath), (Whale, Way::Dive), (Whale, Way::Leap), (Dolphin, Way::Leap)] {
            let (from, to, speed, lift) = what.roll(way);
            assert!((0.8..8.0).contains(&((to - from) / speed)), "{what:?} {way:?} takes {} s", (to - from) / speed);
            for (turn, lift) in [(from, lift[0]), (to, lift[1])] {
                let top = |turn: f32| what.model().verts.iter().map(|v| v.pos[1] * turn.cos() - v.pos[2] * turn.sin() + lift).fold(-1e9f32, f32::max);
                let slack = what.body().2 * 0.8;
                assert!(top(turn) < slack, "{what:?} {way:?}: {} above the water at {turn}", top(turn));
                assert!(top((from + to) * 0.5) > what.body().2 * 0.7, "{what:?} {way:?} is never seen");
            }
        }
    }
}
