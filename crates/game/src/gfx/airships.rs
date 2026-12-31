//! Airships as they are seen: a hull full of gas, a gondola with its engines below it, the ribs of a new one on their trestles,
//! and the ropes that hold it at its mooring.
//!
//! A model looks towards +x. The origin of a ship is the middle of its hull, that of trestles and ropes the ground below it.
use super::mesh::*;
use super::models::*;
use super::noise::Pic;
use super::scene::{Inst, Part, Shot, Sprite, fl, hue};
use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};
use mundarium_sim::air::{AirView, HULL, KEEL, LOW, STOCKS};
use mundarium_sim::culture::Culture;
use mundarium_sim::util::{hash01, lerp, smooth};
use mundarium_sim::view::Focus;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Largest radius of a hull.
const GIRTH: f32 = 1.0;
/// Between these two numbers the parts of a new ship are added to its frame. No part of it is as high as that, so none is cut.
const SKIN: [f32; 2] = [2.9, 6.1];

/// Models that belong to the airships, in the order in which the library keeps them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flyer { Ship(Culture), /** The frame without its skin. */ Ribs(Culture), /** What it is built on. */ Stocks, Ropes, /** What a fire leaves of one. */ Wreck }
impl Flyer {
    pub const COUNT: usize = 11;
    pub fn all() -> impl Iterator<Item = Flyer> { Culture::ALL.into_iter().map(Flyer::Ship).chain(Culture::ALL.into_iter().map(Flyer::Ribs)).chain([Flyer::Stocks, Flyer::Ropes, Flyer::Wreck]) }
    pub fn place(self) -> usize { match self { Flyer::Ship(c) => c as usize, Flyer::Ribs(c) => 4 + c as usize, Flyer::Stocks => 8, Flyer::Ropes => 9, Flyer::Wreck => 10 } }
    pub fn model(self) -> Mesh { match self { Flyer::Ship(c) => ship(c), Flyer::Ribs(c) => ribs(c), Flyer::Stocks => stocks(), Flyer::Ropes => ropes(), Flyer::Wreck => wreck() } }
}

/// Radius of a hull at `u`, from the tail at −1 to the nose at 1.
fn girth(c: Culture, u: f32) -> f32 {
    // Where it is thickest, how blunt the nose is and how slender the tail.
    let (mid, nose, tail) = match c { Culture::Halmar => (0.12, 0.56, 0.92), Culture::Tazgar => (0.28, 0.62, 1.16), Culture::Yrven => (0.22, 0.50, 1.02), Culture::Skarn => (0.02, 0.46, 0.60) };
    let thick = match c { Culture::Halmar => 0.96, Culture::Tazgar => 0.90, Culture::Yrven => 1.0, Culture::Skarn => 0.94 };
    let v = if u > mid { (1.0 - ((u - mid) / (1.0 - mid)).powf(2.2)).max(0.0).powf(nose) } else { (1.0 - ((mid - u) / (1.0 + mid)).powf(1.9)).max(0.0).powf(tail) };
    GIRTH * thick * v
}
/// A flat piece in the plane of x and `out`, given by its corners `(x, distance from the axis)` in the order against the clock.
fn fin(b: &mut Builder, out: Vec3, thick: f32, pts: &[(f32, f32)]) {
    let side = Vec3::X.cross(out);
    let p = |i: usize, s: f32| { let q = pts[i % pts.len()]; vec3(q.0, 0.0, 0.0) + out * q.1 + side * (s * thick * 0.5) };
    for i in 1..pts.len() - 1 { b.tri(p(0, 1.0), p(i, 1.0), p(i + 1, 1.0)).tri(p(0, -1.0), p(i + 1, -1.0), p(i, -1.0)); }
    for i in 0..pts.len() { b.quad(p(i, 1.0), p(i, -1.0), p(i + 1, -1.0), p(i + 1, 1.0)); }
}
/// An engine in its housing on a strut, with a screw that turns behind it.
fn engine(b: &mut Builder, at: Vec3, from: Vec3, shell: u32, screw: u32, blades: usize) {
    b.col(IRON).beam(from, at + Vec3::X * 0.06, 0.045);
    b.col(shell).with(Affine3A::from_rotation_translation(Quat::from_rotation_z(-FRAC_PI_2), at), |b| { b.lathe(Vec3::ZERO, 9, &[(0.0, -0.23), (0.075, -0.21), (0.115, -0.06), (0.110, 0.12), (0.060, 0.22), (0.0, 0.24)], true); });
    let hub = at - Vec3::X * 0.26;
    b.bone(bone::SAILS, hub);
    b.col(0xb9b4aa).mat(mat::METAL).with(Affine3A::from_rotation_translation(Quat::from_rotation_z(FRAC_PI_2), hub), |b| { b.lathe(Vec3::ZERO, 6, &[(0.036, -0.04), (0.036, 0.02), (0.0, 0.07)], true); });
    b.col(screw);
    for i in 0..blades {
        let a = i as f32 / blades as f32 * TAU;
        let (d, n) = (vec3(0.0, a.cos(), a.sin()), vec3(0.0, -a.sin(), a.cos()));
        // The blades are twisted, so they show from every side.
        let q = |r: f32, w: f32| hub + d * r + (n + Vec3::X * 0.55) * w;
        let [p0, p1, p2, p3] = [q(0.03, -0.022), q(0.03, 0.022), q(0.37, 0.055), q(0.37, -0.055)];
        b.quad(p0, p1, p2, p3).quad(p1, p0, p3, p2);
    }
    b.rest();
}
fn ship(c: Culture) -> Mesh {
    use Culture::*;
    mesh(|b| {
        b.seed(7 + c as u32);
        let state = (BANNER, mat::BANNER);
        let n = if c == Skarn { 14 } else { 20 };
        // Sectors go round from the side of +z upwards: 0 at the side, a quarter at the top.
        let paint = |u: f32, j: usize| -> (u32, u8) {
            let turn = (j as f32 + 0.5) / n as f32;
            let up = (turn * TAU).sin();
            match c {
                Halmar => if u > 0.90 { (0xcaa24a, mat::METAL) } else if (0.30..0.52).contains(&u) { state } else if (0.26..0.30).contains(&u) || (0.52..0.56).contains(&u) { (0x3d5a49, mat::PLAIN) }
                    else if up < -0.55 { (0xb9ab8c, mat::PLAIN) } else { ([0xece2ca, 0xe3d8bd][j % 2], mat::PLAIN) },
                Tazgar => if u > 0.93 { (0xe0b553, mat::METAL) } else if (0.58..0.76).contains(&u) { state } else if u < -0.72 { (0x2c727c, mat::PLAIN) }
                    else { ([0xc9552f, 0xc9552f, 0xe5b765, 0xe5b765][j % 4], mat::PLAIN) },
                Yrven => if (0.40..0.55).contains(&u) { state } else if up < -0.62 { (0xd6d5ab, mat::PLAIN) } else if up < -0.25 { (0x9fb27a, mat::PLAIN) }
                    else { ([0x6f8f57, 0x64844f][j % 2], mat::PLAIN) },
                Skarn => if u > 0.88 { (0xb0713f, mat::METAL) } else if (0.12..0.34).contains(&u) { state } else { ([0x6b7079, 0x626770, 0x5c6169][(j + (u * 7.0 + 9.0) as usize) % 3], mat::METAL) },
            }
        };
        // A new ship gets its gondola first. Then the skin is drawn over the frame, one length after the other from the tail to
        // the nose and each from below, and at last come fins and engines.
        b.when(|p| SKIN[0] + (((p.x / HULL + 1.0) * 5.0).floor() + (p.y / GIRTH * 0.5 + 0.5) * 0.8) * 0.28, |b| { b.skin(HULL, 26, n, |u| girth(c, u), paint); });
        // Rings of its frame that stand out under the skin.
        let ring = match c { Halmar => (0x9a8a66, mat::PLAIN), Tazgar => (0x8f3a25, mat::PLAIN), Yrven => (0x4f6b41, mat::PLAIN), Skarn => (0xb0713f, mat::METAL) };
        let at: &[f32] = match c { Halmar => &[-0.62, -0.34, -0.06, 0.74], Tazgar => &[-0.44, 0.02, 0.42], Yrven => &[-0.60, -0.30, 0.04, 0.72], Skarn => &[-0.74, -0.42, -0.10, 0.42, 0.70] };
        for &u in at { let (r, w) = (girth(c, u), 0.030f32); b.when(|p| SKIN[0] + ((p.x / HULL + 1.0) * 5.0 + 1.0) * 0.28, |b| { b.col(ring).with(Affine3A::from_rotation_translation(Quat::from_rotation_z(-FRAC_PI_2), vec3(u * HULL, 0.0, 0.0)), |b| { b.lathe(Vec3::ZERO, n, &[(r * 0.995, -w), (r + 0.022, -w * 0.6), (r + 0.022, w * 0.6), (r * 0.995, w)], true); }); }); }
        // Fins at the tail. The upright ones carry the colour of the state.
        let near = |x: f32| girth(c, x / HULL) * 0.92;
        let shape = |k: f32| -> Vec<(f32, f32)> { match c {
            Halmar => vec![(-2.35, near(-2.35)), (-2.75, 1.02 * k), (-3.45, 1.16 * k), (-3.80, 1.10 * k), (-3.72, near(-3.72))],
            Tazgar => vec![(-2.10, near(-2.10)), (-3.10, 0.92 * k), (-4.25, 1.34 * k), (-3.72, 0.55 * k), (-3.60, near(-3.60))],
            Yrven => vec![(-2.20, near(-2.20)), (-2.55, 0.86 * k), (-3.10, 1.16 * k), (-3.95, 1.30 * k), (-3.86, 0.66 * k), (-3.62, near(-3.62))],
            Skarn => vec![(-2.75, near(-2.75)), (-2.90, 1.20 * k), (-3.92, 1.20 * k), (-3.86, near(-3.80))],
        } };
        let flat = match c { Halmar => (0xd8cba9, mat::PLAIN), Tazgar => (0x2c727c, mat::PLAIN), Yrven => (0x8fa66b, mat::PLAIN), Skarn => (0x54585f, mat::METAL) };
        b.when(|_| SKIN[1] - 0.10, |b| {
            b.col(state);
            for s in [1.0f32, -0.86] { fin(b, Vec3::Y * s.signum(), 0.055, &if s > 0.0 { shape(1.0) } else { shape(0.92) }); }
            b.col(flat);
            for s in [1.0f32, -1.0] { fin(b, Vec3::Z * s, 0.055, &shape(1.0)); }
        });
        gondola(b, c);
    })
}
fn gondola(b: &mut Builder, c: Culture) {
    use Culture::*;
    // It hangs a little before the middle. Its keel is the lowest part of the ship.
    let x = 0.35;
    let floor = -KEEL + 0.16;
    let wood = match c { Halmar => 0x7a5a3a, Tazgar => 0x8a4a2c, Yrven => 0x6b6242, Skarn => 0x494d54 };
    if c == Skarn {
        b.col((wood, mat::METAL)).block(vec3(x, -KEEL, 0.0), vec3(1.65, 0.10, 0.34), vec2(1.06, 1.45)).boxy(vec3(x, -KEEL + 0.10, 0.0), vec3(1.75, 0.20, 0.50)).col(0xb0713f).mat(mat::METAL).boxy(vec3(x, -KEEL + 0.28, 0.0), vec3(1.78, 0.03, 0.54));
    } else {
        b.at(vec3(x, floor, 0.0), 0.0, |b| hull(b, 2.05, 0.60, 0.26, wood));
        let trim = match c { Halmar => 0xcaa24a, Tazgar => 0xe0b553, _ => 0xc9c08f };
        for s in [1.0f32, -1.0] { b.col(trim).beam(vec3(x - 0.98, floor + 0.32, s * 0.215), vec3(x - 0.5, floor + 0.285, s * 0.30), 0.028).beam(vec3(x - 0.5, floor + 0.285, s * 0.30), vec3(x + 0.2, floor + 0.265, s * 0.30), 0.028).beam(vec3(x + 0.2, floor + 0.265, s * 0.30), vec3(x + 0.66, floor + 0.30, s * 0.215), 0.028); }
    }
    // The cabin with a lit row of windows, and a look-out in front.
    let (wall, roof) = match c { Halmar => ((0xe7dcc2, mat::PLAIN), 0x2f5f45), Tazgar => ((0xd9a862, mat::PLAIN), 0x9b3a28), Yrven => ((0x9b8a5c, mat::PLANK), 0x4d7263), Skarn => ((0x5b6068, mat::METAL), 0x35383e) };
    let (y, h) = (floor + if c == Skarn { 0.15 } else { 0.14 }, 0.36);
    b.col(wall).boxy(vec3(x - 0.18, y, 0.0), vec3(0.98, h, 0.40));
    b.col(roof).block(vec3(x - 0.18, y + h, 0.0), vec3(1.10, 0.06, 0.50), vec2(0.92, 0.70));
    for i in 0..4 { let q = x - 0.53 + i as f32 * 0.235; for s in [1.0f32, -1.0] { b.col(GLASS).mat(mat::WINDOW).pane(vec3(q, y + 0.13, s * 0.203), s * FRAC_PI_2, 0.13, 0.13); } }
    b.col(GLASS).mat(mat::WINDOW).pane(vec3(x + 0.313, y + 0.13, 0.0), 0.0, 0.28, 0.14);
    b.col(IRON).mat(mat::METAL).cyl(vec3(x + 0.80, floor + 0.24, 0.0), 0.05, 0.065, 0.09, 7);
    // Ropes that hold it.
    b.col(0x5d5140);
    for q in [-0.80f32, -0.30, 0.25, 0.72] { for s in [1.0f32, -1.0] {
        let foot = vec3(x + q, floor + 0.27, s * 0.25);
        let top = vec3(x + q * 1.55, -girth(c, (x + q * 1.55) / HULL) * 0.86, s * 0.44);
        b.beam(foot, top, 0.020);
    } }
    let (shell, screw, blades) = match c { Halmar => (0x2f5f45, PALEWOOD, 2), Tazgar => (0x9b3a28, 0xe0b553, 3), Yrven => (0x4d7263, 0xa98f5a, 3), Skarn => (0x3a3d44, 0xb0713f, 4) };
    b.when(|_| SKIN[1] - 0.30, |b| {
        for s in [1.0f32, -1.0] { engine(b, vec3(x - 0.42, floor + 0.16, s * 0.68), vec3(x - 0.36, floor + 0.12, s * 0.26), shell, screw, blades); }
        if c == Skarn { engine(b, vec3(x - 1.06, floor + 0.20, 0.0), vec3(x - 0.84, floor + 0.16, 0.0), shell, screw, blades); }
    });
}
/// The frame of a new ship before it gets its skin: rings and long spars, of wood or, among the Skarn, of iron.
fn ribs(c: Culture) -> Mesh {
    mesh(|b| {
        let at = |u: f32, j: usize, n: usize| { let a = j as f32 / n as f32 * TAU; vec3(u * HULL * 0.985, a.sin() * girth(c, u) * 0.90, a.cos() * girth(c, u) * 0.90) };
        let (hoops, spars, kind) = match c { Culture::Skarn => ([0x7a6a58, 0x6d6157], 0x5c534c, mat::METAL), Culture::Yrven => ([0xb9a76a, 0xa8985e], 0x8d8250, mat::PLAIN), _ => ([0xb08d5c, 0xa07d52], 0x8f6d45, mat::PLAIN) };
        let rings = [-0.90f32, -0.72, -0.50, -0.26, 0.0, 0.26, 0.50, 0.72, 0.90];
        for (i, &u) in rings.iter().enumerate() { b.col((hoops[i % 2], kind)); for j in 0..12 { b.beam(at(u, j, 12), at(u, j + 1, 12), 0.050); } }
        b.col((spars, kind));
        for j in 0..6 { let mut from = at(-0.99, j * 2, 12); for &u in rings.iter().chain(&[0.99]) { let to = at(u, j * 2, 12); b.beam(from, to, 0.038); from = to; } }
        b.rising();
    })
}
/// The bare frame of a ship that has burnt, sunk down on the ground and broken in the middle.
fn wreck() -> Mesh {
    mesh(|b| {
        // Height of the ground at a rib, how far it still stands up and how much it leans.
        let bent = |u: f32| (lerp(0.42, 0.92, smooth(0.10, 0.75, (u + 0.12).abs())), 0.9 * (u + 0.12).signum() * smooth(0.75, 0.05, (u + 0.12).abs()));
        let at = |u: f32, k: f32| {
            let (up, lean) = bent(u);
            let r = girth(Culture::Halmar, u) * 0.95;
            let (s, c) = (k * FRAC_PI_2).sin_cos();
            // `k` runs from −1 on one side over the crown to 1 on the other.
            vec3(u * HULL + lean * c * r * 0.75, (c * r * up * 1.35).max(0.0) - 0.05, s * r * 1.08)
        };
        let rings = [-0.90f32, -0.74, -0.56, -0.38, -0.20, -0.02, 0.18, 0.36, 0.54, 0.72, 0.89];
        for (i, &u) in rings.iter().enumerate() {
            b.col(([0x2c2825, 0x3a3029, 0x4a3727][i % 3], mat::METAL));
            // Some have lost one side.
            let (from, to) = match i { 3 => (-1.0, 0.15), 5 => (-0.45, 1.0), 6 => (-1.0, -0.25), 8 => (-1.0, 0.55), _ => (-1.0, 1.0) };
            for j in 0..8 { let (k, l) = (j as f32 / 4.0 - 1.0, (j + 1) as f32 / 4.0 - 1.0); if k >= from - 0.01 && l <= to + 0.05 { b.beam(at(u, k), at(u, l), 0.052); } }
        }
        b.col((0x332c27, mat::METAL));
        for (j, k) in [-0.78f32, -0.42, 0.0, 0.42, 0.78].into_iter().enumerate() {
            for (i, w) in rings.windows(2).enumerate() { if (i * 7 + j * 3) % 5 != 1 && !(j == 2 && (4..7).contains(&i)) { b.beam(at(w[0], k), at(w[1], k), 0.036); } }
        }
        // The frames of two fins, the crushed gondola with its engines, and beams that lie about.
        for s in [1.0f32, -1.0] { let (p, q, r) = (at(-0.74, 0.55 * s), vec3(-HULL * 1.05, 0.05, 1.25 * s), at(-0.90, 0.8 * s)); b.beam(p, q, 0.036).beam(q, r, 0.036).beam((p + q) * 0.5, r, 0.028); }
        b.col(0x211d1a).at(vec3(0.15, -0.02, 0.12), 0.22, |b| { b.block(vec3(0.0, 0.0, 0.0), vec3(1.25, 0.26, 0.42), vec2(0.86, 0.70)).block(vec3(0.72, 0.0, 0.10), vec3(0.42, 0.40, 0.30), vec2(0.7, 0.8)); });
        b.col((0x3b3a3c, mat::METAL)).at(vec3(-0.35, 0.05, 0.95), 0.9, |b| { b.block(Vec3::ZERO, vec3(0.42, 0.20, 0.20), vec2(0.9, 0.7)); });
        b.col((0x2f2925, mat::METAL)).beam(vec3(1.2, 0.03, 1.35), vec3(2.3, 0.06, 1.62), 0.045).beam(vec3(-1.9, 0.03, -1.30), vec3(-1.1, 0.10, -1.62), 0.045).beam(vec3(0.4, 0.03, -1.25), vec3(0.9, 0.30, -0.92), 0.040);
        // Shreds of the skin with the colour of its state, singed, still hang on the ribs.
        for (u, v, k, l, m) in [(0.54f32, 0.72f32, -0.80f32, -0.35f32, mat::BANNER), (-0.74, -0.56, 0.15, 0.70, mat::CLOTH), (0.72, 0.89, 0.30, 0.75, mat::CLOTH), (-0.56, -0.38, -0.95, -0.60, mat::BANNER)] {
            b.col((if m == mat::BANNER { BANNER } else { 0x4a433a }, m));
            let [p, q, r, s] = [at(u, k), at(v, k), at(v, l), at(u, l)].map(|p| p * vec3(1.0, 1.02, 1.02));
            b.quad(p, q, r, s).quad(p, s, r, q);
        }
        b.rising();
    })
}
/// Trestles so high that people walk through below, a ladder, and what the workers need.
fn stocks() -> Mesh {
    mesh(|b| {
        for q in [-2.2f32, -0.95, 1.65, 2.6] {
            // The hulls of the four peoples differ a little; the beam ends below the slimmest.
            let r = [Culture::Halmar, Culture::Tazgar, Culture::Yrven, Culture::Skarn].into_iter().map(|c| girth(c, q / HULL)).fold(9.0, f32::min);
            let y = STOCKS - r * 0.93;
            for s in [1.0f32, -1.0] { b.col(DARKWOOD).beam(vec3(q, -0.6, s * 1.00), vec3(q, y + 0.12, s * 0.42), 0.075); }
            b.col(WOOD).beam(vec3(q, y, -0.62), vec3(q, y, 0.62), 0.075).beam(vec3(q, 0.75, -0.86), vec3(q, 0.75, 0.86), 0.050);
        }
        for s in [0.10f32, -0.10] { b.col(PALEWOOD).beam(vec3(2.1 + s, -0.4, 1.75), vec3(2.1 + s, STOCKS + 0.30, 0.95), 0.035); }
        for i in 0..11 { let f = i as f32 / 11.0; let (y, z) = (lerp(0.10, STOCKS + 0.2, f), lerp(1.60, 0.98, f)); b.beam(vec3(2.0, y, z), vec3(2.2, y, z), 0.022); }
        for (i, q) in [vec3(-1.5, 0.0, 1.55), vec3(-1.22, 0.0, 1.66), vec3(2.9, 0.0, -1.35)].into_iter().enumerate() { if i == 1 { barrel(b, q); } else { crate_(b, q, 0.24); } }
        // A roll of cloth for the skin.
        b.col(0xe3d8bd).at(vec3(0.2, 0.0, -1.65), 0.3, |b| { b.with(Affine3A::from_rotation_translation(Quat::from_rotation_z(-FRAC_PI_2), vec3(0.0, 0.13, 0.0)), |b| { b.cyl(Vec3::ZERO, 0.13, 0.13, 0.8, 8); }); });
    })
}
/// Ropes from the ends of a moored ship to pegs in the ground, a ladder of ropes, and what is being loaded.
fn ropes() -> Mesh {
    mesh(|b| {
        let nose = girth(Culture::Halmar, 0.90) * 0.6;
        for (from, x, z) in [(vec3(HULL * 0.93, LOW - nose, 0.0), 5.0f32, 1.05f32), (vec3(-HULL * 0.78, LOW - 0.42, 0.0), -4.7, 1.05)] { for s in [1.0f32, -1.0] {
            let peg = vec3(x, 0.10, z * s);
            b.col(0x6f6048).beam(peg + (peg - from) * 0.12, from, 0.024);
            b.col(DARKWOOD).beam(peg - Vec3::Y * 0.8, peg + Vec3::Y * 0.10, 0.075);
        } }
        // From the door of the gondola down to the ground.
        let (top, foot) = (vec3(0.80, LOW - KEEL + 0.36, 0.30), vec3(0.86, -0.35, 0.60));
        for s in [0.085f32, -0.085] { b.col(0x6f6048).beam(foot + Vec3::X * s, top + Vec3::X * s, 0.018); }
        for i in 1..11 { let q = foot.lerp(top, i as f32 / 11.0); b.col(PALEWOOD).beam(q - Vec3::X * 0.095, q + Vec3::X * 0.095, 0.020); }
        for (i, q) in [vec3(0.05, -0.02, 0.62), vec3(-0.24, -0.02, 0.50), vec3(-0.05, 0.20, 0.58), vec3(0.42, -0.02, -0.70)].into_iter().enumerate() { if i == 1 { barrel(b, q); } else { crate_(b, q, 0.22); } }
    })
}

/// How a ship is seen at this moment: where its middle is, its heading, and how large it is drawn.
pub struct Pose { pub at: Vec3, pub dir: Vec2, pub grow: f32, /** How steeply its nose points upwards. */ pub rise: f32 }
pub fn pose(a: &AirView, alpha: f32, clock: f32, px: impl Fn(Vec3) -> f32) -> Pose {
    let p = a.prev + (a.pos - a.prev) * alpha;
    let turn = (a.was + (a.dir - a.was) * alpha).normalize_or(Vec2::X);
    let own = a.id.0 as f32 * 1.7;
    // Even at its mooring it is never quite still.
    let (sway, bob) = if a.full < 1.0 { (0.0, 0.0) } else { (0.022 * (clock * 0.31 + own).sin() + 0.010 * (clock * 0.83 + own).sin(), 0.055 * (clock * 0.47 + own * 2.0).sin()) };
    let at = vec3(p.x, a.low + (a.high - a.low) * alpha + bob, p.y);
    // Whatever burns falls with its nose first.
    let rise = if a.down { -0.42 * smooth(0.004, 0.085, a.low - a.high) } else { 0.0 };
    Pose { at, dir: Vec2::from_angle(sway).rotate(turn), grow: (4.2 / px(at)).clamp(1.0, 1.5), rise }
}
impl Part {
    pub(super) fn airships(&mut self, s: &Shot) {
        for a in &s.frame.airships {
            let Pose { at, dir: d, grow, rise } = pose(a, s.alpha, s.clock, |q| s.view.wide_px(q));
            let g = vec2(at.x, at.z);
            let land = s.ground.surface(g);
            // Its shadow may be seen while the ship itself is not.
            if !s.view.sees(vec3(g.x, (land + at.y) * 0.5, g.y), HULL + (at.y - land) * 0.5 + 3.0) { continue; }
            let px = s.view.wide_px(at);
            let k = hue(a.hue);
            let night = s.env.night;
            let mine = s.focus == Focus::Airship(a.id);
            let flags = if night > 0.05 && a.full >= 1.0 { fl::LIT } else { 0 } | if a.down { fl::LEAN } else { 0 } | /* So large a thing needs a mark only from afar. */ if mine && px < 16.0 { fl::PICKED } else { 0 };
            let snow = (s.soil.snow(s.ground.map.celsius(s.ground.map.cell(g))) * if a.moored { 90.0 } else { 40.0 }) as u8;
            let turning = if a.down { rise } else if a.full < 1.0 { 0.0 } else { s.clock * lerp(1.6, 11.0, smooth(0.0, 0.2, a.speed)) + a.id.0 as f32 };
            let inst = |what: Flyer, at: Vec3, d: Vec2, cut: f32, scale: f32| (s.lib.flyer(what), Inst { pos: at.to_array(), scale, rot: [d.x, d.y], cut, phase: turning, tint: [k[0], k[1], k[2], snow], anim: [0, 0, (a.id.0 * 7) as u8, flags], extra: [0, 60, 0, 0] });
            let mut put = |(id, i): (usize, Inst)| self.lists[id].push(i);
            // The frame grows from below, then the gondola is hung in it and the skin is drawn over it.
            let skin = smooth(0.38, 0.86, a.full);
            if a.full < 0.86 { put(inst(Flyer::Ribs(a.culture), at, d, -1.1 + 2.3 * smooth(0.02, 0.36, a.full), 1.0)); }
            if skin > 0.0 { put(inst(Flyer::Ship(a.culture), at, d, if skin < 1.0 { lerp(SKIN[0], SKIN[1], skin) } else { 1e6 }, if a.full < 1.0 { 1.0 } else { grow })); }
            let tall = at.y - land;
            if a.full < 1.0 { put(inst(Flyer::Stocks, vec3(g.x, land, g.y), a.dir, 1e6, 1.0)); }
            else if a.tied { put(inst(Flyer::Ropes, vec3(g.x, land + (tall - LOW) * 0.4, g.y), a.dir, 1e6, 1.0)); }
            // On a card the shadow comes from the ship itself.
            if s.over { self.shade(s, g, d, tall, grow, a.full); }
            if night > 0.08 && a.full >= 1.0 { self.beacons(s, a, at, d, grow, px, night); }
        }
        for w in &s.frame.wrecks {
            let end = |k: f32| { let p = w.pos + w.dir * (HULL * k); vec3(p.x, s.ground.surface(p), p.y) };
            let (a, b) = (end(-0.8), end(0.8));
            // Its middle hangs between two humps or lies on one.
            let at = vec3(w.pos.x, ((a.y + b.y) * 0.5).max(end(0.0).y - 0.25), w.pos.y);
            if !s.view.sees(at, HULL + 1.0) || s.view.wide_px(at) < 1.6 { continue; }
            let k = hue(w.hue);
            let snow = (s.soil.snow(s.ground.map.celsius(s.ground.map.cell(w.pos))) * 90.0) as u8;
            // People take it apart from the top.
            let cut = if w.left >= 1.0 { 1e6 } else { 1.35 * w.left - 0.05 };
            self.lists[s.lib.flyer(Flyer::Wreck)].push(Inst { pos: at.to_array(), scale: 1.0, rot: [w.dir.x, w.dir.y], cut, phase: ((b.y - a.y) / (HULL * 1.6)).clamp(-0.7, 0.7), tint: [k[0] / 2 + 14, k[1] / 2 + 12, k[2] / 2 + 10, snow], anim: [0, 0, 9, fl::LEAN], extra: [0, 40, 0, 0] });
        }
    }
    /// What the ship throws onto the land, far away from it when the sun is low.
    fn shade(&mut self, s: &Shot, g: Vec2, d: Vec2, tall: f32, grow: f32, full: f32) {
        let sun = s.env.sun;
        let off = vec2(-sun.x, -sun.z) / sun.y.max(0.24) * tall;
        let m = g + off;
        let long = HULL * grow * 0.96;
        let end = |k: f32| { let p = m + d * (long * k); vec3(p.x, s.ground.surface(p), p.y) };
        let way = (end(1.0) - end(-1.0)) * 0.5;
        // The higher it flies, the softer its edge.
        let dark = 0.62 * (1.0 - s.env.night * 0.80) * smooth(0.0, 0.3, full) * lerp(1.0, 0.72, smooth(3.0, 12.0, tall));
        let mid = (end(1.0) + end(-1.0)) * 0.5;
        let rise = (end(0.0).y - mid.y).clamp(-0.4, 0.4) * 0.5;
        let mut q = Sprite::new(mid + Vec3::Y * (0.05 + rise), GIRTH * grow * 1.25, Vec3::ZERO, dark, Pic::Shadow).along(way.normalize_or(Vec3::X), way.length() * 1.08 / (GIRTH * grow * 1.25));
        q.mode = 3.0;
        self.sprites.push(q);
    }
    /// Lights of a ship at night: green and red at its sides, white at the tail, and a lamp that searches the ground before it.
    #[allow(clippy::too_many_arguments)]
    fn beacons(&mut self, s: &Shot, a: &AirView, at: Vec3, d: Vec2, grow: f32, px: f32, night: f32) {
        let (ahead, side) = (vec3(d.x, 0.0, d.y), vec3(-d.y, 0.0, d.x));
        let from = |x: f32, y: f32, z: f32| at + (ahead * x + Vec3::Y * y + side * z) * grow;
        let size = (2.2 / px).max(0.13) * grow;
        for (q, col) in [(from(0.35, -KEEL + 0.36, 0.42), vec3(0.25, 1.0, 0.42)), (from(0.35, -KEEL + 0.36, -0.42), vec3(1.0, 0.22, 0.14)), (from(-HULL * 1.0, 0.0, 0.0), vec3(1.0, 0.92, 0.75))] {
            self.sprites.push(Sprite::new(q, size, col * 3.4, 0.85 * night, Pic::Glow).light());
        }
        if a.down { return; }
        let lamp = from(1.20, -KEEL + 0.34, 0.0);
        self.sprites.push(Sprite::new(lamp, size * 1.7, vec3(1.0, 0.90, 0.68) * 3.0, 0.8 * night, Pic::Glow).light());
        let reach = if a.moored { 1.6 } else { 5.2 };
        let g = vec2(lamp.x, lamp.z) + d * reach;
        let spot = vec3(g.x, s.ground.surface(g) + 0.08, g.y);
        let mut pool = Sprite::new(spot, if a.moored { 1.3 } else { 1.7 }, vec3(1.0, 0.88, 0.62), 0.50 * night * s.halo, Pic::Glow).along(ahead, 1.35).light();
        pool.mode = 3.0;
        self.sprites.push(pool);
    }
}
/// Points along a hull where it burns, for the flames and the smoke.
pub fn burning(p: &Pose, k: u32) -> [Vec3; 6] {
    std::array::from_fn(|i| {
        let u = (i as f32 + 0.5) / 6.0 * 1.7 - 0.85 + (hash01(i as i32, k as i32, 91) - 0.5) * 0.1;
        let a = (hash01(i as i32, k as i32, 92) - 0.5) * 2.0;
        let r = girth(Culture::Halmar, u) * 0.85;
        p.at + (vec3(p.dir.x, p.rise, p.dir.y) * u * HULL + Vec3::Y * a.cos() * r + vec3(-p.dir.y, 0.0, p.dir.x) * a.sin() * r) * p.grow
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::{air::roof, culture::EPOCHS, model::Kind};
    /// The simulation keeps ships clear of whatever has been built, and knows how high that is only from a table.
    #[test]
    fn no_roof_is_higher_than_the_ships_know() {
        let mut wrong = vec![];
        for k in Kind::ALL { for c in Culture::ALL {
            let mut top = 0.0f32;
            for e in 0..EPOCHS as u8 { for v in 0..if k == Kind::House { VARIANTS as u32 } else { 1 } { top = top.max(building(k, c, e, v).height); } }
            if top > roof(k) { wrong.push((k, c, top)); }
        } }
        assert!(wrong.is_empty(), "higher than the ships know: {wrong:?}");
    }
}
