//! Railways as they are seen: rails and viaducts, platforms and stations, engines and waggons, and where all of them are placed.
//!
//! A track runs along x. Its rails lie `RAIL` above the bed, platforms are on the side of +z. Vehicles look towards +x.
use super::ground::Ground;
use super::mesh::*;
use super::models::*;
use super::noise::Pic;
use super::scene::{Inst, Part, Shot, Sprite, fl, hue};
use super::shells::dim;
use super::streets;
use glam::{Affine3A, Quat, Vec2, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::model::Good;
use mundarium_sim::rail::{HALF, Track, TrainView, WAGGONS, YARD, along, track};
use mundarium_sim::util::{hash01, smooth};
use mundarium_sim::view::Focus;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Top of the rails above the bed, half their distance, and the radius of the wheels that run on them.
const RAIL: f32 = 0.080;
const GAUGE: f32 = 0.150;
const WHEEL: f32 = 0.100;
/// A platform reaches from here to here beside the middle of the track, and so high above the bed.
pub const EDGE: [f32; 2] = [0.33, 1.47];
pub const RISE: f32 = 0.13;
/// Vehicles of a train from its front to its end: how long they are. Between two of them there is a gap.
const ENGINE: f32 = 1.25;
const COACH: f32 = 1.30;
const WAGGON: f32 = 0.95;
const GAP: f32 = (HALF * 2.0 - ENGINE * 2.0 - COACH - WAGGON * WAGGONS as f32) / (WAGGONS + 2) as f32;

/// Models that belong to the railway, in the order in which the library keeps them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Piece { Rails, Crossing, Wreck, Buffers, Platform(Floor), Lamp(Floor), Freight(Floor), Viaduct(Culture), Engine(Culture), Coach, Empty, Van, Logs, Stones, Ore, Crates, /** A lamp in a street, and a pole of the telegraph. */ Post, Pole }
/// What a platform is made of: slabs of stone or boards.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Floor { Slabs, Boards }
fn floor(c: Culture) -> Floor { if matches!(c, Culture::Halmar | Culture::Skarn) { Floor::Slabs } else { Floor::Boards } }
impl Piece {
    pub const ALL: [Piece; 27] = {
        use Culture::*;
        use Floor::*;
        [Piece::Rails, Piece::Crossing, Piece::Wreck, Piece::Buffers, Piece::Platform(Slabs), Piece::Platform(Boards), Piece::Lamp(Slabs), Piece::Lamp(Boards), Piece::Freight(Slabs), Piece::Freight(Boards), Piece::Viaduct(Halmar), Piece::Viaduct(Tazgar), Piece::Viaduct(Yrven), Piece::Viaduct(Skarn),
            Piece::Engine(Halmar), Piece::Engine(Tazgar), Piece::Engine(Yrven), Piece::Engine(Skarn), Piece::Coach, Piece::Empty, Piece::Van, Piece::Logs, Piece::Stones, Piece::Ore, Piece::Crates, Piece::Post, Piece::Pole]
    };
    pub fn place(self) -> usize {
        match self {
            Piece::Rails => 0, Piece::Crossing => 1, Piece::Wreck => 2, Piece::Buffers => 3, Piece::Platform(f) => 4 + f as usize, Piece::Lamp(f) => 6 + f as usize, Piece::Freight(f) => 8 + f as usize, Piece::Viaduct(c) => 10 + c as usize,
            Piece::Engine(c) => 14 + c as usize, Piece::Coach => 18, Piece::Empty => 19, Piece::Van => 20, Piece::Logs => 21, Piece::Stones => 22, Piece::Ore => 23, Piece::Crates => 24, Piece::Post => 25, Piece::Pole => 26,
        }
    }
    /// Whether it goes along with a train, or is too thin to be put together from several pictures.
    pub fn fine(self) -> bool { self.place() >= 14 }
    pub fn model(self) -> Mesh {
        match self {
            Piece::Rails => rails(), Piece::Crossing => crossing(), Piece::Wreck => wreck(), Piece::Buffers => buffers(), Piece::Platform(f) | Piece::Lamp(f) | Piece::Freight(f) => platform(self, f), Piece::Viaduct(c) => viaduct(c),
            Piece::Engine(c) => engine(c), Piece::Coach => coach(), Piece::Post => streets::post(), Piece::Pole => streets::pole(), _ => waggon(self),
        }
    }
}
fn cargo(load: u8) -> Piece {
    match Good::ALL.get((load as usize).wrapping_sub(1)) { None => Piece::Empty, Some(Good::Food) => Piece::Van, Some(Good::Wood) => Piece::Logs, Some(Good::Stone) => Piece::Stones, Some(Good::Ore) => Piece::Ore, Some(_) => Piece::Crates }
}

// ---- what lies on the ground -------------------------------------------------------------------------------

const TAR: u32 = 0x4b3b2c;
const STEEL: u32 = 0x8d8478;
fn iron(b: &mut Builder) { b.col(STEEL).mat(mat::METAL); for s in [GAUGE, -GAUGE] { b.boxy(vec3(0.0, 0.034, s), vec3(1.03, RAIL - 0.034, 0.034)); } }
fn sleepers(b: &mut Builder) { for i in 0..6 { b.col([TAR, 0x54432f, 0x453628][i % 3]).boxy(vec3((i as f32 + 0.5) / 6.0 - 0.5, -0.02, 0.0), vec3(0.078, 0.054, 0.56)); } }
/// One length of track on its bed of broken stone, which goes on below the ground where that falls away.
fn rails() -> Mesh {
    mesh(|b| { b.col(0x857e72).block(Vec3::Y * -0.70, vec3(1.03, 0.69, 1.9), vec2(1.0, 0.40)); sleepers(b); iron(b); })
}
/// The same where a road leads over it: planks between the rails and beside them.
fn crossing() -> Mesh {
    mesh(|b| {
        b.col(0x857e72).block(Vec3::Y * -0.70, vec3(1.03, 0.69, 1.9), vec2(1.0, 0.44));
        for (i, z) in [-0.37f32, -0.29, -0.21, -0.08, 0.0, 0.08, 0.21, 0.29, 0.37].into_iter().enumerate() { b.col([0x8d6f4b, 0x7f6342, 0x967850][i % 3]).boxy(vec3(0.0, -0.02, z), vec3(1.02, 0.090, 0.072)); }
        iron(b);
    })
}
/// Torn up: sleepers in a heap, the rails bent into the air.
fn wreck() -> Mesh {
    mesh(|b| {
        b.seed(41);
        for (x, z, a) in [(-0.40f32, 0.02f32, 0.12f32), (-0.18, 0.10, -0.55), (0.05, -0.16, 0.9), (0.30, 0.12, 0.35), (0.20, 0.34, -1.1)] {
            let d = vec3(a.sin(), 0.0, a.cos()) * 0.27;
            b.col(if x > 0.0 { 0x2f2720 } else { TAR }).beam(vec3(x, 0.02, z) - d, vec3(x, 0.05, z) + d, 0.062);
        }
        b.col(0x6d6258).mat(mat::METAL);
        for (s, p) in [(GAUGE, [(-0.5f32, 0.057f32, 0.0f32), (-0.18, 0.07, 0.02), (0.02, 0.20, 0.10), (0.12, 0.36, 0.22)]), (-GAUGE, [(0.5, 0.057, 0.0), (0.24, 0.06, -0.03), (0.02, 0.14, -0.14), (-0.10, 0.25, -0.30)])] {
            for w in p.windows(2) { b.beam(vec3(w[0].0, w[0].1, s + w[0].2), vec3(w[1].0, w[1].1, s + w[1].2), 0.036); }
        }
    })
}
/// Where the track ends. It comes from the side of -x.
fn buffers() -> Mesh {
    mesh(|b| {
        for s in [GAUGE, -GAUGE] { b.col(DARKWOOD).beam(vec3(-0.10, 0.0, s), vec3(-0.02, 0.30, s), 0.06).beam(vec3(0.24, 0.0, s), vec3(0.0, 0.27, s), 0.05); }
        b.col(0xb5402c).boxy(vec3(-0.07, 0.20, 0.0), vec3(0.055, 0.11, 0.50)).col(0xe9e2d0).boxy(vec3(-0.102, 0.225, 0.0), vec3(0.012, 0.055, 0.14));
        b.col(IRON).mat(mat::METAL);
        for s in [0.13f32, -0.13] { along_x(b, vec3(-0.17, 0.255, s), 0.08, 0.035, 8); }
    })
}
/// A disc or a pipe lying along x, from `at` forward.
fn along_x(b: &mut Builder, at: Vec3, long: f32, r: f32, n: usize) { b.with(Affine3A::from_rotation_translation(Quat::from_rotation_z(-FRAC_PI_2), at), |b| { b.cyl(Vec3::ZERO, r, r, long, n).lathe(Vec3::ZERO, n, &[(0.0, 0.0), (r, 0.0)], false); }); }
/// One length of a platform beside the track. `kind` tells what stands on it.
fn platform(kind: Piece, floor: Floor) -> Mesh {
    let (z0, z1) = (EDGE[0], EDGE[1]);
    mesh(|b| {
        let mid = (z0 + z1) * 0.5;
        let top = |b: &mut Builder, x0: f32, x1: f32, a: f32, c: f32| { b.quad(vec3(x0, RISE, c), vec3(x1, RISE, c), vec3(x1, RISE, a), vec3(x0, RISE, a)); };
        match floor {
            Floor::Slabs => {
                b.col((0x8f8778, mat::STONE)).boxy(vec3(0.0, -0.80, mid), vec3(1.005, 0.80 + RISE - 0.006, z1 - z0));
                for (i, tone) in [0x9f9686, 0x938a7b, 0xa59c8b, 0x978f81, 0xa39a8a, 0x8f8778].into_iter().enumerate() {
                    let (x, z) = ((i % 2) as f32 * 0.5 - 0.5, z0 + 0.12 + (i / 2) as f32 * 0.34);
                    let shift = if i / 2 == 1 { 0.12 } else { 0.0 };
                    if shift > 0.0 && i % 2 == 1 { b.col(tone); top(b, x + shift, 0.5, z, z + 0.325); top(b, -0.5, x - 0.5 + shift - 0.015, z, z + 0.325); } else { b.col(tone); top(b, x + shift, x + shift + 0.485, z, z + 0.325); }
                }
                b.col(0xc9c0ab).boxy(vec3(0.0, RISE - 0.045, z0 + 0.045), vec3(1.005, 0.047, 0.11));
            }
            Floor::Boards => {
                b.col(0x4f3f2d).boxy(vec3(0.0, -0.80, mid), vec3(1.005, 0.80 + RISE - 0.03, z1 - z0 - 0.06));
                for (i, tone) in [0x9a7a53, 0x8d6e49, 0xa3835a, 0x91724c, 0x9d7d55, 0x886a46, 0x97784f].into_iter().enumerate() { b.col((tone, mat::PLANK)).boxy(vec3((i as f32 + 0.5) / 7.0 - 0.5, RISE - 0.030, mid), vec3(0.130, 0.030, z1 - z0)); }
                b.col(0xc7b48c).boxy(vec3(0.0, RISE - 0.028, z0 + 0.035), vec3(1.005, 0.032, 0.05));
            }
        }
        match kind {
            Piece::Lamp(_) => {
                let p = vec3(0.0, RISE, 1.18);
                b.col(IRON).mat(mat::METAL).lathe(p, 7, &[(0.050, 0.0), (0.040, 0.05), (0.018, 0.09), (0.015, 0.78)], true).beam(p + Vec3::Y * 0.76, p + vec3(0.0, 0.80, -0.26), 0.022);
                b.col(0xe8d9a8).mat(mat::WINDOW).block(p + vec3(0.0, 0.66, -0.26), vec3(0.075, 0.11, 0.075), vec2(1.35, 1.35)).col(IRON).mat(mat::METAL).lathe(p + vec3(0.0, 0.77, -0.26), 6, &[(0.075, 0.0), (0.0, 0.055)], false);
                // A bench under the lamp.
                b.col(WOOD).boxy(p + vec3(0.30, 0.085, 0.06), vec3(0.34, 0.022, 0.11)).boxy(p + vec3(0.30, 0.13, 0.12), vec3(0.34, 0.075, 0.018)).col(IRON).boxy(p + vec3(0.17, 0.0, 0.06), vec3(0.02, 0.09, 0.10)).boxy(p + vec3(0.43, 0.0, 0.06), vec3(0.02, 0.09, 0.10));
            }
            Piece::Freight(_) => {
                crate_(b, vec3(-0.24, RISE, 1.16), 0.20);
                crate_(b, vec3(0.02, RISE, 1.22), 0.16);
                crate_(b, vec3(-0.22, RISE + 0.20, 1.17), 0.14);
                barrel(b, vec3(0.26, RISE, 1.20));
                barrel(b, vec3(0.38, RISE, 1.05));
                b.col(0xc4b48c).blob(vec3(0.24, RISE + 0.05, 0.94), vec3(0.10, 0.075, 0.075), 4, 7, 0.1);
            }
            _ => {}
        }
    })
}
/// One length of a bridge or viaduct. Its pillar stands at -x and the arch rises towards +x, where the next piece, turned
/// round, comes down again to the next pillar.
fn viaduct(c: Culture) -> Mesh {
    let deep = -8.5;
    mesh(|b| {
        if matches!(c, Culture::Halmar | Culture::Skarn) {
            let (wall, edge) = if c == Culture::Halmar { (0xb9ab8f, 0xd6cbb2) } else { (0x75716f, 0x5b595b) };
            let (pier, spring, crown, w) = (0.15, -1.02, -0.15, 0.36);
            // The curve of the arch from the pillar to the middle.
            let arch: Vec<(f32, f32)> = (0..=7).map(|i| { let a = i as f32 / 7.0 * FRAC_PI_2; (0.5 - (0.5 + 0.5 - pier) * a.cos(), spring + (crown - spring) * a.sin()) }).collect();
            b.col((wall, mat::STONE));
            for q in arch.windows(2) {
                let ((x0, y0), (x1, y1)) = (q[0], q[1]);
                b.quad(vec3(x0, y0, w), vec3(x1, y1, w), vec3(x1, 0.0, w), vec3(x0, 0.0, w)).quad(vec3(x1, y1, -w), vec3(x0, y0, -w), vec3(x0, 0.0, -w), vec3(x1, 0.0, -w));
            }
            for q in arch.windows(2) { let ((x0, y0), (x1, y1)) = (q[0], q[1]); b.col(dim((wall, mat::PLAIN), 0.72)).quad(vec3(x1, y1, w), vec3(x0, y0, w), vec3(x0, y0, -w), vec3(x1, y1, -w)); }
            // The pillar grows wider on its way down.
            let foot = |x: f32, y: f32| x + (spring - y).max(0.0) * 0.018;
            b.col((wall, mat::STONE));
            let (xf, zf) = (foot(pier - 0.5, deep), foot(w, deep));
            b.quad(vec3(-0.5, spring, w), vec3(pier - 0.5, spring, w), vec3(pier - 0.5, 0.0, w), vec3(-0.5, 0.0, w)).quad(vec3(pier - 0.5, spring, -w), vec3(-0.5, spring, -w), vec3(-0.5, 0.0, -w), vec3(pier - 0.5, 0.0, -w));
            b.quad(vec3(-0.5, deep, zf), vec3(xf, deep, zf), vec3(pier - 0.5, spring, w), vec3(-0.5, spring, w)).quad(vec3(xf, deep, -zf), vec3(-0.5, deep, -zf), vec3(-0.5, spring, -w), vec3(pier - 0.5, spring, -w));
            b.quad(vec3(xf, deep, zf), vec3(xf, deep, -zf), vec3(pier - 0.5, spring, -w), vec3(pier - 0.5, spring, w));
            // A ledge below the arch, the deck and its low walls.
            b.col(edge).boxy(vec3(-0.5 + pier * 0.5 + 0.01, spring - 0.05, 0.0), vec3(pier + 0.03, 0.06, w * 2.0 + 0.06)).boxy(vec3(0.0, -0.045, 0.0), vec3(1.005, 0.045, w * 2.0 + 0.08));
            for s in [1.0f32, -1.0] { b.col((wall, mat::PLAIN)).boxy(vec3(0.0, 0.0, s * (w - 0.01)), vec3(1.005, 0.10, 0.07)).col(edge).boxy(vec3(0.0, 0.10, s * (w - 0.01)), vec3(1.005, 0.022, 0.095)); }
        } else {
            // A trestle of timber: raking posts under every second joint, braces between them, a deck of beams.
            let (post, brace, deck) = if c == Culture::Yrven { (0x6a5639, 0x7c6746, 0x86704f) } else { (0x7a4f33, 0x8f6240, 0x9a744c) };
            for s in [1.0f32, -1.0] {
                b.col(post).beam(vec3(-0.46, deep, s * 1.35), vec3(-0.46, -0.12, s * 0.25), 0.085);
                b.col(deck).boxy(vec3(0.0, -0.13, s * 0.25), vec3(1.01, 0.13, 0.085));
                b.col(brace).beam(vec3(-0.46, -0.85, s * 0.34), vec3(0.34, -0.10, s * 0.25), 0.055);
                // A rail for those who walk along to grease the joints.
                b.col(post).beam(vec3(-0.46, -0.02, s * 0.37), vec3(-0.46, 0.20, s * 0.37), 0.030).beam(vec3(0.04, -0.02, s * 0.37), vec3(0.04, 0.20, s * 0.37), 0.026).col(brace).boxy(vec3(0.0, 0.19, s * 0.37), vec3(1.01, 0.024, 0.026));
            }
            b.col(post).boxy(vec3(-0.46, -0.21, 0.0), vec3(0.10, 0.09, 0.78));
            for i in 0..4 { let (y0, y1) = (-0.35 - i as f32 * 1.25, -1.45 - i as f32 * 1.25); let z = |y: f32| 0.25 + (-0.12 - y) * (1.10 / (-0.12 - deep)); b.col(brace).beam(vec3(-0.42, y0, z(y0)), vec3(-0.42, y1, -z(y1)), 0.045).beam(vec3(-0.50, y0, -z(y0)), vec3(-0.50, y1, z(y1)), 0.045).beam(vec3(-0.46, y1, z(y1)), vec3(-0.46, y1, -z(y1)), 0.050); }
            for i in 0..7 { b.col(if i % 2 == 0 { deck } else { brace }).boxy(vec3((i as f32 + 0.5) / 7.0 - 0.5, -0.02, 0.0), vec3(0.115, 0.03, 0.80)); }
        }
        sleepers(b);
        iron(b);
    })
}

// ---- what rolls --------------------------------------------------------------------------------------------

/// The wheels of one axle. They turn together.
fn axle(b: &mut Builder, x: f32, r: f32, spokes: u32) {
    let y = RAIL + r;
    b.bone(bone::WHEEL, vec3(x, y, 0.0));
    for s in [1.0f32, -1.0] {
        let z = s * (GAUGE + 0.012);
        b.with(Affine3A::from_rotation_translation(Quat::from_rotation_x(s * FRAC_PI_2), vec3(x, y, z)), |b| {
            b.col(0x2b2a2c).mat(mat::METAL).lathe(Vec3::ZERO, 10, &[(r, -0.016), (r, 0.016), (r * 0.80, 0.020)], true).col(dim((spokes, 0), 0.62)).lathe(Vec3::ZERO, 10, &[(r * 0.80, 0.012), (0.0, 0.012)], false);
            // Two spokes tell that it turns.
            b.col(spokes).boxy(Vec3::Y * 0.012, vec3(r * 1.62, 0.010, r * 0.20)).boxy(Vec3::Y * 0.012, vec3(r * 0.20, 0.010, r * 1.62));
        });
    }
    b.rest();
}
fn frame(b: &mut Builder, long: f32, colour: u32) {
    b.col(0x2f2d2d).boxy(vec3(0.0, 0.165, 0.0), vec3(long - 0.06, 0.055, 0.32));
    for s in [1.0f32, -1.0] {
        b.col(colour).boxy(vec3(s * (long * 0.5 - 0.02), 0.145, 0.0), vec3(0.035, 0.085, 0.42)).col(0x3a3a3d).mat(mat::METAL);
        for z in [0.13f32, -0.13] { along_x(b, vec3(if s > 0.0 { long * 0.5 - 0.01 } else { -long * 0.5 - 0.03 }, 0.19, z), 0.04, 0.030, 7); }
    }
}
/// An engine that carries its own water and coal, so that it runs both ways. Every people has a taste of its own.
fn engine(c: Culture) -> Mesh {
    // The body, its lining, the roof of the cab, the spokes, and the front of the smoke box.
    let (paint, line, roof, spokes, face) = match c {
        Culture::Halmar => (0x2f5f45, 0xcaa24a, 0x4b5058, 0xa8352a, 0x35373a),
        Culture::Tazgar => (0x9b3a28, 0xe0b553, 0x2c727c, 0xd9a441, 0x3a3433),
        Culture::Yrven => (0x4d7263, 0xc9c08f, 0x5c9080, 0x7d6a45, 0x3c403c),
        Culture::Skarn => (0x3a3d44, 0xb0713f, 0x2f3137, 0x8b5a35, 0x2b2c30),
    };
    let axles = [-0.27f32, 0.02, 0.31];
    mesh(|b| {
        frame(b, ENGINE, if c == Culture::Skarn { 0xb0713f } else { 0xb23a2a });
        for x in axles { axle(b, x, WHEEL + 0.008, spokes); }
        // The rods that join the wheels go round with them without turning.
        b.bone(bone::CRANK, vec3(axles[1], RAIL + WHEEL, 0.0));
        for s in [1.0f32, -1.0] { b.col(0xb9b4aa).mat(mat::METAL).boxy(vec3((axles[0] + axles[2]) * 0.5, RAIL + WHEEL - 0.012, s * 0.198), vec3(axles[2] - axles[0] + 0.05, 0.026, 0.014)); }
        b.rest();
        // Cylinders in front.
        for s in [1.0f32, -1.0] { b.col(paint); along_x(b, vec3(0.42, 0.205, s * 0.185), 0.16, 0.050, 8); }
        b.col(0x36363a).boxy(vec3(0.0, 0.22, 0.0), vec3(ENGINE - 0.08, 0.022, 0.44));
        // The boiler with its bands, the smoke box before it, and the tanks on both sides.
        let y = 0.405;
        b.col(paint);
        along_x(b, vec3(-0.22, y, 0.0), 0.62, 0.140, 12);
        b.col(line).mat(mat::METAL);
        for x in [0.02f32, 0.20, 0.375] { along_x(b, vec3(x, y, 0.0), 0.016, 0.1445, 12); }
        b.col(face);
        along_x(b, vec3(0.395, y, 0.0), 0.165, 0.146, 12);
        b.col(line).mat(mat::METAL);
        along_x(b, vec3(0.560, y, 0.0), 0.008, 0.100, 12);
        b.col(face);
        along_x(b, vec3(0.568, y, 0.0), 0.012, 0.088, 12);
        for s in [1.0f32, -1.0] { b.col(paint).boxy(vec3(-0.01, 0.24, s * 0.175), vec3(0.46, 0.20, 0.085)).col(line).boxy(vec3(-0.01, 0.415, s * 0.176), vec3(0.462, 0.014, 0.088)).mat(mat::BANNER).col(BANNER).boxy(vec3(-0.01, 0.300, s * 0.2185), vec3(0.34, 0.075, 0.004)); }
        // The cab: walls to the elbow, posts, an open window, a roof.
        let (x0, x1) = (-0.50f32, -0.20f32);
        let cab = if c == Culture::Yrven { (0x8a7350, mat::PLANK) } else { (paint, mat::PLAIN) };
        for s in [1.0f32, -1.0] {
            b.col(cab).boxy(vec3((x0 + x1) * 0.5, 0.24, s * 0.205), vec3(x1 - x0, 0.20, 0.022)).boxy(vec3(x0 + 0.02, 0.44, s * 0.205), vec3(0.04, 0.20, 0.022)).boxy(vec3(x1 - 0.03, 0.44, s * 0.205), vec3(0.06, 0.20, 0.022));
        }
        b.col(cab).boxy(vec3(x1 - 0.01, 0.24, 0.0), vec3(0.022, 0.41, 0.42)).boxy(vec3(x0 + 0.01, 0.24, 0.0), vec3(0.022, 0.41, 0.42));
        for (x, yaw) in [(x1 + 0.002, 0.0f32), (x0 - 0.002, PI)] { for s in [0.125f32, -0.125] { b.col(GLASS).mat(mat::WINDOW).pane(vec3(x, 0.545, s), yaw, 0.09, 0.075); } }
        b.col(0x1c1a19).boxy(vec3((x0 + x1) * 0.5, 0.26, 0.0), vec3(x1 - x0 - 0.04, 0.16, 0.38));
        b.col(roof);
        let ribs = [(-0.245f32, 0.625f32), (-0.15, 0.668), (0.0, 0.686), (0.15, 0.668), (0.245, 0.625)];
        for w in ribs.windows(2) { let ((z0, y0), (z1, y1)) = (w[0], w[1]); let (a, d) = (x0 - 0.05, x1 + 0.07); b.quad(vec3(a, y0, z0), vec3(a, y1, z1), vec3(d, y1, z1), vec3(d, y0, z0)).quad(vec3(d, y0 - 0.02, z0), vec3(d, y1 - 0.02, z1), vec3(a, y1 - 0.02, z1), vec3(a, y0 - 0.02, z0)); }
        // Coal behind the cab.
        b.col(paint).boxy(vec3(-0.555, 0.24, 0.0), vec3(0.11, 0.17, 0.40)).col(0x232122).blob(vec3(-0.555, 0.41, 0.0), vec3(0.055, 0.050, 0.17), 4, 8, 0.4);
        // The dome, a whistle and the chimney.
        let brass = if c == Culture::Skarn { 0xb0713f } else { 0xd3a84a };
        b.col(brass).mat(mat::METAL).lathe(vec3(0.12, y + 0.125, 0.0), 9, &[(0.074, 0.0), (0.066, 0.05), (0.046, 0.082), (0.0, 0.096)], true).cyl(vec3(-0.10, y + 0.13, 0.0), 0.014, 0.012, 0.075, 6);
        let p = vec3(0.475, y + 0.12, 0.0);
        let top = match c {
            Culture::Halmar => { b.col(face).lathe(p, 9, &[(0.062, 0.0), (0.046, 0.04), (0.050, 0.25)], true).col(0xb8693a).mat(mat::METAL).lathe(p + Vec3::Y * 0.25, 9, &[(0.052, 0.0), (0.072, 0.022), (0.060, 0.045), (0.036, 0.046)], true); 0.30 }
            Culture::Tazgar => { b.col(face).lathe(p, 9, &[(0.066, 0.0), (0.050, 0.03), (0.062, 0.18)], true).col(brass).mat(mat::METAL).lathe(p + Vec3::Y * 0.18, 9, &[(0.064, 0.0), (0.082, 0.025), (0.050, 0.03)], true); 0.21 }
            Culture::Yrven => { b.col(face).lathe(p, 9, &[(0.056, 0.0), (0.044, 0.06), (0.108, 0.20), (0.100, 0.235), (0.062, 0.29), (0.040, 0.29)], true); 0.30 }
            Culture::Skarn => { b.col(face).block(p, vec3(0.115, 0.17, 0.115), vec2(0.9, 0.9)).col(brass).mat(mat::METAL).boxy(p + Vec3::Y * 0.17, vec3(0.125, 0.035, 0.125)); 0.21 }
        };
        b.vent(p + Vec3::Y * top);
        // What a people puts in front: a lamp, a golden sun, a plough.
        b.col(IRON).mat(mat::METAL).boxy(vec3(0.555, y + 0.135, 0.0), vec3(0.07, 0.085, 0.085)).col(0xffe9b0).mat(mat::WINDOW).pane(vec3(0.592, y + 0.145, 0.0), 0.0, 0.062, 0.062);
        match c {
            Culture::Tazgar => { b.col(brass).mat(mat::METAL); along_x(b, vec3(0.580, y, 0.0), 0.010, 0.040, 10); for i in 0..8 { let a = i as f32 / 8.0 * TAU; let d = vec3(0.0, a.cos(), a.sin()); b.beam(vec3(0.584, y, 0.0) + d * 0.045, vec3(0.584, y, 0.0) + d * 0.076, 0.012); } }
            Culture::Skarn => { b.col(0x4b4c51).mat(mat::METAL); for s in [1.0f32, -1.0] { b.quad(vec3(0.76, 0.03, 0.0), vec3(0.61, 0.03, s * 0.24), vec3(0.60, 0.20, s * 0.24), vec3(0.67, 0.16, 0.0)).quad(vec3(0.61, 0.03, s * 0.24), vec3(0.76, 0.03, 0.0), vec3(0.67, 0.16, 0.0), vec3(0.60, 0.20, s * 0.24)); } }
            Culture::Yrven => { b.col(0xc9c08f).beam(vec3(0.60, 0.235, -0.18), vec3(0.60, 0.235, 0.18), 0.02); }
            Culture::Halmar => { b.col(brass).mat(mat::METAL).lathe(vec3(-0.02, y + 0.13, 0.0), 8, &[(0.040, 0.0), (0.036, 0.06), (0.0, 0.07)], true); }
        }
    })
}
/// People travel in the colours of their state.
fn coach() -> Mesh {
    let l = COACH - 0.06;
    mesh(|b| {
        frame(b, COACH, 0x4a3a30);
        for x in [-0.46f32, -0.27, 0.27, 0.46] { axle(b, x, 0.075, 0x8a7a5a); }
        b.col(dim((BANNER, 0), 0.74)).mat(mat::BANNER).boxy(vec3(0.0, 0.22, 0.0), vec3(l, 0.165, 0.45)).col(0xe6dcc2).boxy(vec3(0.0, 0.385, 0.0), vec3(l, 0.165, 0.44)).col(0xc9a24a).boxy(vec3(0.0, 0.378, 0.0), vec3(l + 0.004, 0.012, 0.456));
        for s in [1.0f32, -1.0] {
            for i in 0..7 { let x = (i as f32 - 3.0) * 0.165; b.col(GLASS).mat(mat::WINDOW).pane(vec3(x, 0.415, s * 0.2225), s * FRAC_PI_2, 0.110, 0.105); }
            for x in [-0.545f32, 0.545] { b.col(0x4a3626).pane(vec3(x, 0.235, s * 0.2275), s * FRAC_PI_2, 0.085, 0.28); }
            b.col(0x5d4a38).boxy(vec3(0.0, 0.165, s * 0.235), vec3(l - 0.1, 0.02, 0.05));
        }
        b.col(0x5b5f63);
        let ribs = [(-0.250f32, 0.545f32), (-0.17, 0.590), (0.0, 0.612), (0.17, 0.590), (0.250, 0.545)];
        let a = l * 0.5 + 0.03;
        for w in ribs.windows(2) { let ((z0, y0), (z1, y1)) = (w[0], w[1]); b.quad(vec3(-a, y0, z0), vec3(-a, y1, z1), vec3(a, y1, z1), vec3(a, y0, z0)); }
        for s in [1.0f32, -1.0] { b.col(0xe6dcc2); for w in ribs.windows(2) { let ((z0, y0), (z1, y1)) = (w[0], w[1]); let x = s * l * 0.5; if s > 0.0 { b.quad(vec3(x, 0.54, z1), vec3(x, 0.54, z0), vec3(x, y0, z0), vec3(x, y1, z1)); } else { b.quad(vec3(x, 0.54, z0), vec3(x, 0.54, z1), vec3(x, y1, z1), vec3(x, y0, z0)); } } }
        // Lamps under the roof have chimneys of their own.
        b.col(0x3d4043); for x in [-0.36f32, 0.0, 0.36] { b.lathe(vec3(x, 0.605, 0.0), 6, &[(0.026, 0.0), (0.022, 0.035), (0.036, 0.040), (0.0, 0.055)], true); }
    })
}
fn waggon(kind: Piece) -> Mesh {
    let (l, w) = (WAGGON - 0.05, 0.42);
    mesh(|b| {
        frame(b, WAGGON, 0x4a3a30);
        for x in [-0.27f32, 0.27] { axle(b, x, 0.080, 0x6f6455); }
        let floor = 0.22;
        // Sides of planks, `h` high, open at the top.
        let sides = |b: &mut Builder, h: f32, colour: u32| {
            b.col(colour);
            for s in [1.0f32, -1.0] {
                b.boxy(vec3(0.0, floor, s * (w * 0.5 - 0.012)), vec3(l, h, 0.024)).boxy(vec3(s * (l * 0.5 - 0.012), floor, 0.0), vec3(0.024, h, w - 0.04));
                b.col(IRON); for x in [-0.36f32, -0.12, 0.12, 0.36] { b.boxy(vec3(x, floor - 0.02, s * (w * 0.5 + 0.006)), vec3(0.028, h + 0.02, 0.014)); }
                b.col(colour);
            }
            b.col(dim((colour, 0), 0.62)).boxy(vec3(0.0, floor - 0.012, 0.0), vec3(l - 0.02, 0.022, w - 0.02));
        };
        match kind {
            Piece::Van => {
                b.col((0x8a5b3c, mat::PLANK)).boxy(vec3(0.0, floor, 0.0), vec3(l, 0.33, w));
                for s in [1.0f32, -1.0] {
                    b.col((0x9d6d49, mat::PLANK)).boxy(vec3(0.0, floor + 0.01, s * w * 0.5), vec3(0.28, 0.29, 0.022)).col(0x3f3a36).boxy(vec3(0.03, floor + 0.30, s * (w * 0.5 + 0.008)), vec3(0.52, 0.018, 0.018));
                    b.col(0x5d3f2b); for x in [-0.415f32, -0.20, 0.20, 0.415] { b.boxy(vec3(x, floor, s * w * 0.5), vec3(0.030, 0.33, 0.018)); }
                }
                let ribs = [(-0.235f32, 0.545f32), (-0.15, 0.590), (0.0, 0.608), (0.15, 0.590), (0.235, 0.545)];
                let a = l * 0.5 + 0.02;
                b.col(0xb9b2a2); for q in ribs.windows(2) { let ((z0, y0), (z1, y1)) = (q[0], q[1]); b.quad(vec3(-a, y0, z0), vec3(-a, y1, z1), vec3(a, y1, z1), vec3(a, y0, z0)); }
                b.col(0x8a5b3c); for s in [1.0f32, -1.0] { let x = s * l * 0.5; for q in ribs.windows(2) { let ((z0, y0), (z1, y1)) = (q[0], q[1]); if s > 0.0 { b.quad(vec3(x, 0.54, z1), vec3(x, 0.54, z0), vec3(x, y0, z0), vec3(x, y1, z1)); } else { b.quad(vec3(x, 0.54, z0), vec3(x, 0.54, z1), vec3(x, y1, z1), vec3(x, y0, z0)); } } }
            }
            Piece::Logs => {
                b.col(0x5d4a38).boxy(vec3(0.0, floor - 0.012, 0.0), vec3(l, 0.03, w));
                b.col(IRON); for x in [-0.34f32, 0.0, 0.34] { for s in [1.0f32, -1.0] { b.boxy(vec3(x, floor, s * (w * 0.5 - 0.015)), vec3(0.026, 0.25, 0.022)); } }
                for (i, (z, y)) in [(-0.135f32, 0.07f32), (0.0, 0.07), (0.135, 0.07), (-0.07, 0.185), (0.07, 0.185), (0.0, 0.295)].into_iter().enumerate() {
                    let off = [0.02f32, -0.03, 0.01, 0.03, -0.02, 0.0][i];
                    b.col([0x7d5c3a, 0x8b6843, 0x6f5133][i % 3]);
                    b.with(Affine3A::from_rotation_translation(Quat::from_rotation_z(-FRAC_PI_2), vec3(off - l * 0.48, floor + y, z)), |b| { b.lathe(Vec3::ZERO, 8, &[(0.066, 0.0), (0.060, l * 0.96)], true).col(0xc9a673).lathe(Vec3::ZERO, 8, &[(0.0, 0.0), (0.066, 0.0)], false).lathe(Vec3::Y * l * 0.96, 8, &[(0.060, 0.0), (0.0, 0.0)], false); });
                }
            }
            Piece::Crates => {
                b.col(0x5d4a38).boxy(vec3(0.0, floor - 0.012, 0.0), vec3(l, 0.03, w));
                crate_(b, vec3(-0.30, floor + 0.018, -0.07), 0.22);
                crate_(b, vec3(-0.30, floor + 0.018, 0.13), 0.14);
                crate_(b, vec3(-0.06, floor + 0.018, 0.08), 0.20);
                crate_(b, vec3(-0.28, floor + 0.24, -0.06), 0.15);
                for (x, z) in [(0.13, -0.11), (0.31, -0.11), (0.13, 0.10), (0.32, 0.09)] { barrel(b, vec3(x, floor + 0.018, z)); }
                // Whatever must not get wet lies under a cloth.
                b.col(0x9a9a80).block(vec3(0.21, floor + 0.20, -0.01), vec3(0.40, 0.075, 0.38), vec2(0.72, 0.62));
            }
            Piece::Stones | Piece::Ore => {
                sides(b, 0.17, if kind == Piece::Stones { 0x6f6a62 } else { 0x5b4a41 });
                let heap = if kind == Piece::Stones { [0xa39d90, 0x8b867a, 0xb7b0a2] } else { [0x7a5243, 0x5e4239, 0xa06a4c] };
                b.seed(if kind == Piece::Stones { 11 } else { 23 }).col(heap[0]).blob(vec3(0.0, floor + 0.10, 0.0), vec3(l * 0.47, 0.155, w * 0.44), 6, 12, 0.22);
                for i in 0..12 { let (x, z) = ((b.rnd() - 0.5) * l * 0.72, (b.rnd() - 0.5) * w * 0.62); let y = floor + 0.10 + 0.150 * (1.0 - (x / (l * 0.47)).powi(2) - (z / (w * 0.44)).powi(2)).max(0.0).sqrt(); b.col(heap[1 + i % 2]).blob(vec3(x, y, z), vec3(0.052, 0.040, 0.046), 3, 6, 0.4); }
            }
            _ => sides(b, 0.17, 0x75614a),
        }
    })
}

// ---- stations ----------------------------------------------------------------------------------------------

/// How much of a station is there.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look { Whole, Far }
/// The house of a station: its front looks at the track, and a roof on posts reaches over the platform.
pub fn station(c: Culture, look: Look) -> Mesh {
    let k = kit(c, 4);
    let near = look == Look::Whole;
    let at = vec3(-0.30, 0.0, 0.0);
    let (w, l) = (1.04, 2.0);
    mesh(|b| {
        let front = at.x + w * 0.5;
        match c {
            Culture::Halmar => {
                let h = 0.70;
                b.col(k.wall2).boxy(at, vec3(w + 0.06, 0.09, l + 0.06)).col(k.wall).boxy(at + Vec3::Y * 0.09, vec3(w, h - 0.09, l));
                if near { b.col(k.wall2); for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { b.boxy(at + vec3(sx * w * 0.5, 0.09, sz * l * 0.5), vec3(0.09, h - 0.09, 0.09)); } }
                b.col(k.trim).boxy(at + Vec3::Y * h, vec3(w + 0.12, 0.06, l + 0.12)).col(k.roof).hip(at + Vec3::Y * (h + 0.06), w + 0.14, l + 0.14, 0.42, l * 0.56);
                // The middle rises above the rest and has a clock on either side.
                b.col(k.wall).boxy(at + Vec3::Y * 0.09, vec3(w + 0.08, h + 0.24, 0.62)).col(k.trim).boxy(at + Vec3::Y * (h + 0.33), vec3(w + 0.14, 0.05, 0.70));
                b.at(at + Vec3::Y * (h + 0.38), FRAC_PI_2, |s| { s.gable(Vec3::ZERO, 0.62, w + 0.08, 0.30, 0.05, k.roof, k.wall); });
                if near {
                    for (x, yaw) in [(w * 0.5 + 0.045, 0.0f32), (-w * 0.5 - 0.045, PI)] { clock(b, at + vec3(x, h + 0.36, 0.0), yaw, k.trim); }
                    for z in [-0.80f32, -0.50, 0.50, 0.80] { arch(b, at + vec3(w * 0.5, 0.24, z), 0.0, 0.17, 0.38, k.trim); arch(b, at + vec3(-w * 0.5, 0.24, z), PI, 0.17, 0.38, k.trim); }
                    for s in [1.0f32, -1.0] { for x in [-0.25f32, 0.25] { arch(b, at + vec3(x, 0.24, s * l * 0.5), s * FRAC_PI_2, 0.17, 0.38, k.trim); } }
                    for (x, yaw) in [(w * 0.5 + 0.045, 0.0f32), (-w * 0.5 - 0.045, PI)] { door(b, at + vec3(x, 0.05, 0.0), yaw, 0.30, 0.46, k.trim); }
                    for z in [-0.66f32, 0.66] { chimney(b, at + vec3(-0.10, h + 0.26, z), 0.42, 0.14, k.wall); }
                } else { b.col(0xf1e6c8).boxy(at + vec3(0.0, h + 0.36, 0.0), vec3(w + 0.12, 0.16, 0.16)); for z in [-0.66f32, 0.66] { b.col(k.wall).boxy(at + vec3(-0.10, h + 0.26, z), vec3(0.14, 0.42, 0.14)); } }
                canopy(b, near, front, 0.60, 1.16, [k.trim.0, 0x6a7179, 0x4c5056]);
            }
            Culture::Tazgar => {
                let h = 0.68;
                b.col(k.wall2).boxy(at, vec3(w + 0.06, 0.09, l + 0.06)).col(k.wall).block(at + Vec3::Y * 0.09, vec3(w, h, l), vec2(0.97, 0.98));
                b.col(k.trim).boxy(at + Vec3::Y * (h - 0.04), vec3(w * 0.99, 0.07, l * 0.99)).col(k.wall).boxy(at + Vec3::Y * (h + 0.09), vec3(w * 0.98, 0.09, l * 0.985)).col(k.wall2).boxy(at + Vec3::Y * (h + 0.135), vec3(w * 0.88, 0.05, l * 0.93));
                let y = h + 0.18;
                if near { cupola(b, &k, 4, at + Vec3::Y * y, 0.36); } else { b.col(k.roof2).lathe(at + Vec3::Y * y, 8, &[(0.37, 0.0), (0.38, 0.20), (0.30, 0.36), (0.02, 0.56)], true); }
                for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { let p = at + vec3(sx * w * 0.44, h + 0.18, sz * l * 0.46); b.col(k.wall2).boxy(p, vec3(0.13, 0.20, 0.13)).col(k.roof); if near { b.dome(p + Vec3::Y * 0.20, 0.09, 0.13, 8); } else { b.boxy(p + Vec3::Y * 0.20, Vec3::splat(0.09)); } }
                if near {
                    for z in [-0.76f32, -0.42, 0.42, 0.76] { arch(b, at + vec3(w * 0.495, 0.20, z), 0.0, 0.20, 0.40, k.trim); arch(b, at + vec3(-w * 0.495, 0.20, z), PI, 0.20, 0.40, k.trim); }
                    for s in [1.0f32, -1.0] { for x in [-0.25f32, 0.25] { arch(b, at + vec3(x, 0.20, s * l * 0.497), s * FRAC_PI_2, 0.20, 0.40, k.trim); } }
                    for (x, yaw) in [(w * 0.5, 0.0f32), (-w * 0.5, PI)] { b.col(k.trim).pane(at + vec3(x + yaw.cos() * 0.006, 0.05, 0.0), yaw, 0.40, 0.56); door(b, at + vec3(x + yaw.cos() * 0.010, 0.05, 0.0), yaw, 0.28, 0.46, k.trim); }
                }
                canopy(b, near, front, 0.62, 1.16, [0x8a5b3c, 0x3c8c94, 0x7a5a3a]);
            }
            Culture::Yrven => {
                let h = 0.58;
                // Two wings of boards on either side of a round hall.
                for s in [1.0f32, -1.0] {
                    b.col(k.wall2).boxy(at + vec3(0.0, 0.0, s * 0.62), vec3(w * 0.86, 0.12, 0.80)).col(k.wall).boxy(at + vec3(0.0, 0.12, s * 0.62), vec3(w * 0.80, h - 0.12, 0.74));
                    b.gable(at + vec3(0.0, h, s * 0.62), w * 0.80, 0.76, 0.44, 0.12, if s > 0.0 { k.roof } else { k.roof2 }, k.wall);
                    if near {
                        for z in [0.52f32, 0.80] { window(b, at + vec3(w * 0.40, 0.26, s * z), 0.0, 0.16, 0.20, k.trim); window(b, at + vec3(-w * 0.40, 0.26, s * z), PI, 0.16, 0.20, k.trim); }
                        window(b, at + vec3(0.0, 0.28, s * 0.99), s * FRAC_PI_2, 0.26, 0.22, k.trim);
                    }
                }
                if near { roundhouse(b, &k, 4, at, 0.52, 0.66, 1, false); }
                else { b.col(k.wall).lathe(at, 8, &[(0.44, 0.0), (0.44, 0.80)], false).col(k.roof).lathe(at + Vec3::Y * 0.80, 8, &[(0.63, -0.10), (0.27, 0.22)], false).col(k.wall).lathe(at + Vec3::Y * 1.0, 8, &[(0.25, 0.0), (0.25, 0.28)], false).col(k.roof).lathe(at + Vec3::Y * 1.28, 8, &[(0.41, -0.07), (0.02, 0.63)], false); }
                canopy(b, near, front, 0.58, 1.14, [k.trim.0, 0x5c9080, 0x5a4c3a]);
            }
            Culture::Skarn => {
                let h = 0.72;
                b.col(k.wall2).block(at, vec3(w + 0.08, 0.16, l + 0.08), vec2(0.97, 0.98)).col(k.wall).block(at + Vec3::Y * 0.16, vec3(w, h - 0.16, l), vec2(0.93, 0.96));
                b.col(k.roof).block(at + Vec3::Y * h, vec3(w * 1.02, 0.08, l * 1.01), vec2(0.98, 0.99)).col(k.roof2).block(at + Vec3::Y * (h + 0.08), vec3(w * 0.92, 0.24, l * 0.95), vec2(0.34, 0.80));
                // A heavy tower stands at one end.
                let t = at + vec3(0.06, 0.0, -0.72);
                b.col(k.wall2).block(t, vec3(0.62, 1.32, 0.60), vec2(0.86, 0.86)).col(k.roof).boxy(t + Vec3::Y * 1.32, vec3(0.62, 0.07, 0.60)).col(k.roof2).hip(t + Vec3::Y * 1.39, 0.56, 0.54, 0.24, 0.20);
                if near {
                    b.col(k.trim).mat(mat::METAL).boxy(at + Vec3::Y * (h - 0.06), vec3(w * 0.96, 0.045, l * 0.98));
                    clock(b, t + vec3(0.285, 1.10, 0.0), 0.0, k.trim);
                    for z in [-0.12f32, 0.42, 0.72] { window(b, at + vec3(w * 0.485, 0.28, z), 0.0, 0.13, 0.27, k.trim); window(b, at + vec3(-w * 0.485, 0.28, z), PI, 0.13, 0.27, k.trim); }
                    window(b, at + vec3(0.0, 0.28, l * 0.488), FRAC_PI_2, 0.13, 0.27, k.trim);
                    window(b, t + vec3(0.29, 0.56, 0.0), 0.0, 0.10, 0.24, k.wall2);
                    door(b, at + vec3(w * 0.492, 0.02, 0.15), 0.0, 0.28, 0.46, k.trim);
                    door(b, at + vec3(-w * 0.492, 0.02, 0.15), PI, 0.28, 0.46, k.trim);
                    b.col(IRON).mat(mat::METAL).cyl(at + vec3(-0.24, h + 0.10, 0.62), 0.075, 0.065, 0.62, 7).vent(at + vec3(-0.24, h + 0.74, 0.62));
                } else { b.col(IRON).boxy(at + vec3(-0.24, h + 0.10, 0.62), vec3(0.13, 0.62, 0.13)); }
                canopy(b, near, front, 0.60, 1.14, [k.trim.0, 0x43454c, 0x3a3c42]);
            }
        }
        b.rooted(DEEP, 0.04, None);
    })
}
fn clock(b: &mut Builder, c: Vec3, yaw: f32, rim: impl Paint) {
    let d = vec3(yaw.cos(), 0.0, yaw.sin());
    b.col(rim).pane(c, yaw, 0.22, 0.22).col(0xf1e6c8).mat(mat::GLOW).pane(c + d * 0.006 + Vec3::Y * 0.02, yaw, 0.18, 0.18);
    b.col(0x2a2624).beam(c + d * 0.014 + Vec3::Y * 0.11, c + d * 0.014 + Vec3::Y * 0.18, 0.014).beam(c + d * 0.014 + Vec3::Y * 0.11, c + d * 0.014 + vec3(-yaw.sin() * 0.05, 0.125, yaw.cos() * 0.05), 0.014);
}
/// A roof over the platform from the wall at `x` on, `y` high and `z` long to either side, on a row of posts.
fn canopy(b: &mut Builder, near: bool, x: f32, y: f32, z: f32, [trim, roof, post]: [u32; 3]) {
    let (y, far) = (y + RISE, x + 1.02);
    b.col(roof).quad(vec3(far, y, z), vec3(far, y, -z), vec3(x - 0.02, y + 0.13, -z), vec3(x - 0.02, y + 0.13, z)).col(dim((roof, 0), 0.6)).quad(vec3(far, y - 0.02, -z), vec3(far, y - 0.02, z), vec3(x - 0.02, y + 0.11, z), vec3(x - 0.02, y + 0.11, -z));
    b.col(trim).boxy(vec3(far, y - 0.055, 0.0), vec3(0.025, 0.065, z * 2.0));
    for s in [1.0f32, -1.0] { b.quad(vec3(if s > 0.0 { x } else { far }, y - if s > 0.0 { -0.06 } else { 0.05 }, s * z), vec3(if s > 0.0 { far } else { x }, y - if s > 0.0 { 0.05 } else { -0.06 }, s * z), vec3(if s > 0.0 { far } else { x }, y + if s > 0.0 { 0.01 } else { 0.13 }, s * z), vec3(if s > 0.0 { x } else { far }, y + if s > 0.0 { 0.13 } else { 0.01 }, s * z)); }
    if !near { return; }
    // Teeth along the edge.
    for i in 0..15 { let q = (i as f32 - 7.0) / 7.0 * (z - 0.04); b.col(trim).block(vec3(far + 0.001, y - 0.095, q), vec3(0.018, 0.045, 0.045), vec2(1.0, 1.9)); }
    for i in 0..4 {
        let q = (i as f32 - 1.5) * z * 0.60;
        let p = vec3(far - 0.14, RISE - 0.02, q);
        b.col(post).mat(mat::METAL).lathe(p, 7, &[(0.042, 0.0), (0.034, 0.05), (0.022, 0.08), (0.020, y - RISE)], true);
        for s in [1.0f32, -1.0] { b.beam(p + vec3(0.0, y - RISE - 0.17, 0.0), p + vec3(0.0, y - RISE + 0.01, s * 0.15), 0.020); }
        b.beam(p + vec3(0.0, y - RISE - 0.17, 0.0), p + vec3(-0.17, y - RISE + 0.02, 0.0), 0.020);
    }
}

// ---- where everything is placed ----------------------------------------------------------------------------

/// Whether a road leads over a length of track, and not along it. One that meets the end of a length belongs to the next.
pub fn crossing_at(t: &Track, g: &Ground, i: usize) -> bool {
    let mid = |i: usize| (t.course[i] + t.course[i + 1]) * 0.5;
    let here = |p: Vec2| g.map.road[g.map.cell(p)] > 0;
    let p = if here(mid(i)) { mid(i) } else if i > 0 && here(t.course[i]) && !here(mid(i - 1)) { t.course[i] } else { return false };
    let d = (t.course[i + 1] - t.course[i]).normalize_or(Vec2::X);
    let road = |q: Vec2| g.map.disc(q, 0.75).iter().any(|c| g.map.road[c.0] > 0);
    [1.0, -1.0].into_iter().all(|s| road(p + d.perp() * s * 1.35)) && !(road(p + d * 1.45) && road(p - d * 1.45))
}
/// Height of the rails, less `RAIL`, at every point of a track as it is drawn: they never sink into the ground they lie on.
pub fn level(t: &Track, g: &Ground, i: usize) -> f32 {
    let kind = |k: usize| t.laid.get(k).copied().unwrap_or(track::NONE);
    let (after, before) = (kind(i), if i > 0 { kind(i - 1) } else { track::NONE });
    // Torn rails hang down to the ground, however deep that has become.
    if after == track::WRECK && before == track::WRECK { return g.height(t.course[i]) + 0.02; }
    if [after, before].iter().any(|&l| l == track::GROUND || l == track::WRECK) { t.bed[i].max(g.height(t.course[i]) + 0.008) } else { t.bed[i] }
}
/// The same at any place of the track.
fn height(t: &Track, g: &Ground, s: f32) -> f32 {
    let i = (s.max(0.0) as usize).min(t.bed.len() - 2);
    let (a, b) = (level(t, g, i), level(t, g, i + 1));
    a + (b - a) * (s - i as f32).clamp(0.0, 1.0)
}
/// One vehicle on its way: what it is, where, the way it looks, how steeply it climbs, and how far its wheels have turned.
#[derive(Clone, Copy, Debug)]
pub struct Rolling { pub what: Piece, pub at: Vec3, pub dir: Vec2, pub rise: f32, pub turn: f32 }
/// The vehicles of a train whose middle is at the place `at` of its track, from the front of the track backwards. From afar
/// they are drawn larger by `grow`, and farther apart.
pub fn rolling(t: &TrainView, on: &Track, g: &Ground, at: f32, grow: f32) -> [Rolling; WAGGONS + 3] {
    let kinds: [Piece; WAGGONS + 3] = std::array::from_fn(|i| match i { 0 => Piece::Engine(t.culture), 1 => Piece::Coach, i if i < WAGGONS + 2 => cargo(t.load[i - 2]), _ => Piece::Engine(t.culture) });
    let mut from = HALF;
    kinds.map(|what| {
        let (long, r) = match what { Piece::Engine(_) => (ENGINE, WHEEL + 0.008), Piece::Coach => (COACH, 0.075), _ => (WAGGON, 0.080) };
        let mid = at + (from - long * 0.5) * grow;
        // It stands on two of its axles, so that it cuts across a bend as it should.
        let b = long * 0.30 * grow;
        let ((p, _), (q, _)) = (along(&on.course, mid + b), along(&on.course, mid - b));
        let (hp, hq) = (height(on, g, mid + b), height(on, g, mid - b));
        let first = from == HALF;
        from -= long + GAP;
        let (d, m) = ((p - q).normalize_or(Vec2::X), (p + q) * 0.5);
        let rise = (hp - hq) / p.distance(q).max(1e-3);
        // The engine at the far end looks the other way.
        let s = if matches!(what, Piece::Engine(_)) && !first { -1.0 } else { 1.0 };
        Rolling { what, at: vec3(m.x, (hp + hq) * 0.5, m.y), dir: d * s, rise: rise * s, turn: (at * s / (r * grow)).rem_euclid(TAU) }
    })
}
impl Part {
    /// Rails, bridges, platforms and what stands at the end of a line.
    pub(super) fn tracks(&mut self, s: &Shot, open: &[u8]) {
        use super::lamps::seen;
        let g = s.ground;
        for t in &s.frame.tracks {
            for i in 0..t.laid.len() {
                let what = t.laid[i];
                if what == track::NONE { continue; }
                let (a, b) = (t.course[i], t.course[i + 1]);
                let mid = (a + b) * 0.5;
                if open[g.chunk_at(mid)] & seen::SOME == 0 { continue; }
                let bridge = what == track::PIERS;
                let px = s.view.wide_px(vec3(mid.x, t.bed[i], mid.y));
                if px < if bridge { 2.2 } else { 11.0 } { continue; }
                let (ha, hb) = (level(t, g, i), level(t, g, i + 1));
                let at = vec3(mid.x, (ha + hb) * 0.5, mid.y);
                if !s.view.sees(at, 1.2) { continue; }
                let c = g.map.cell(mid);
                // What was torn from a bridge has fallen into the depth.
                if what == track::WRECK && (g.map.is_water(c) || (ha - hb).abs() > 1.1 || at.y < (t.bed[i] + t.bed[i + 1]) * 0.5 - 1.6) { continue; }
                let snow = s.soil.snow(g.map.celsius(c)) * 255.0;
                let lit = if s.env.night > 0.05 { fl::LIT } else { 0 };
                let mut put = |p: Piece, at: Vec3, d: Vec2, rise: f32, white: f32| self.lists[s.lib.rail(p)].push(Inst {
                    pos: at.to_array(), scale: 1.0, rot: [d.x, d.y], cut: 1e6, phase: rise, tint: [255, 255, 255, (snow * white) as u8], anim: [0, 0, (hash01(i as i32, t.id.0 as i32, 5) * 255.0) as u8, fl::LEAN | lit], extra: [0, 40, 0, 0],
                });
                // Every second piece of a bridge is turned round, so that two halves of an arch meet.
                let (d, rise) = if bridge && i % 2 == 1 { (a - b, ha - hb) } else { (b - a, hb - ha) };
                put(match what { track::PIERS => Piece::Viaduct(t.culture), track::WRECK => Piece::Wreck, _ if crossing_at(t, g, i) => Piece::Crossing, _ => Piece::Rails }, at, d, rise, 0.35);
                if px < 6.0 { continue; }
                // Nothing goes on beyond the first point and the last.
                for (k, end, d) in [(0, i == 0, a - b), (i + 1, i + 1 == t.laid.len(), b - a)] {
                    if end && what != track::WRECK { let p = t.course[k]; put(Piece::Buffers, vec3(p.x, level(t, g, k), p.y), d, 0.0, 0.6); }
                }
                if let Some(&(stop, side)) = t.stops.iter().find(|q| (i as i32 - q.0 as i32) >= -(YARD as i32) && (i as i32) < q.0 as i32 + YARD as i32) {
                    let k = i as i32 - stop as i32 + YARD as i32;
                    let f = floor(t.culture);
                    put(match k { 1 | 8 => Piece::Lamp(f), 0 => Piece::Freight(f), _ => Piece::Platform(f) }, at, (b - a) * side, (hb - ha) * side, 0.55);
                    if matches!(k, 1 | 8) && s.env.night > 0.08 {
                        let out = (b - a).perp().normalize_or(Vec2::Y) * side * 0.92;
                        self.sprites.push(Sprite::new(at + vec3(out.x, RISE + 0.71, out.y), 0.30, vec3(1.0, 0.86, 0.60) * 1.6, 0.55 * s.env.night * s.halo, Pic::Glow).light());
                    }
                }
            }
        }
    }
    pub(super) fn trains(&mut self, s: &Shot) {
        for t in &s.frame.trains {
            let Some(on) = s.frame.tracks.get(t.track as usize).filter(|x| x.course.len() > 1) else { continue };
            let at = t.prev + (t.at - t.prev) * s.alpha;
            let m = along(&on.course, at).0;
            let mid = vec3(m.x, height(on, s.ground, at), m.y);
            if !s.view.sees(mid, 6.0) { continue; }
            let px = s.view.wide_px(mid);
            // From very far away a train is a line that creeps over the land, and nobody could see it as thin as it is.
            let grow = (6.0 / px).clamp(1.0, 1.7);
            let k = hue(t.hue);
            let snow = (s.soil.snow(s.ground.map.celsius(s.ground.map.cell(m))) * 110.0) as u8;
            let flags = fl::LEAN | if s.env.night > 0.05 { fl::LIT } else { 0 } | if s.focus == Focus::Line(t.line) { fl::PICKED } else { 0 };
            let all = rolling(t, on, s.ground, at, grow);
            for (i, v) in all.iter().enumerate() {
                self.lists[s.lib.rail(v.what)].push(Inst {
                    pos: v.at.to_array(), scale: grow, rot: [v.dir.x, v.dir.y], cut: 1e6, phase: v.rise, tint: [k[0], k[1], k[2], snow],
                    anim: [0, (v.turn / TAU * 256.0) as u8, (t.line.0 * 7 + i as u32 * 31) as u8, flags], extra: [0, 60, 0, 0],
                });
                if px < 5.0 { continue; }
                let flat = vec3(v.dir.x, v.rise, v.dir.y).normalize();
                if s.over { self.sprites.push(Sprite::shadow(v.at + Vec3::Y * 0.02, s.env.sun, 0.42, 0.50, 0.60 * (1.0 - s.env.night * 0.55), s.ground)); }
                let mut under = Sprite::new(v.at + Vec3::Y * 0.03, 0.24 * grow, Vec3::ZERO, 0.55, Pic::Shadow).along(flat, 2.6);
                under.mode = 3.0;
                self.sprites.push(under);
            }
            let lead = if t.back { &all[WAGGONS + 2] } else { &all[0] };
            let (d, n) = (vec3(lead.dir.x, lead.rise, lead.dir.y).normalize(), s.env.night);
            if n > 0.08 && px > 3.0 {
                let lamp = lead.at + (Vec3::Y * 0.57 + d * 0.62) * grow;
                let warm = vec3(1.0, 0.86, 0.60);
                self.sprites.push(Sprite::new(lamp, 0.24 * grow, warm * 3.0, 0.75 * n, Pic::Glow).light());
                let mut beam = Sprite::new(lead.at + (d * 2.5 + Vec3::Y * 0.10) * grow, 0.62 * grow, warm, 0.42 * n * s.halo, Pic::Glow).along(d, 3.0).light();
                beam.mode = 3.0;
                self.sprites.push(beam);
            }
            self.steam(s, t, on, at, lead, px, grow);
        }
    }
    /// The chimney of the engine in front. Its puffs hang in the air where they were made, while the train goes on.
    #[allow(clippy::too_many_arguments)]
    fn steam(&mut self, s: &Shot, t: &TrainView, on: &Track, at: f32, lead: &Rolling, px: f32, grow: f32) {
        if px < 2.5 { return; }
        let light = s.env.sun_col * s.env.sun.y.max(0.15) * 0.45 + s.env.sky;
        let way = if t.back { -1.0 } else { 1.0 };
        let high = |c: Culture| match c { Culture::Halmar | Culture::Yrven => 0.86, _ => 0.76 };
        let (wind, top) = (vec2(s.frame.wind.x, s.frame.wind.y), high(t.culture) * grow);
        let mouth = at + way * (HALF - ENGINE * 0.5 + 0.475) * grow;
        let pull = smooth(0.02, 0.30, t.speed);
        let own = |k: i32, j: u32| hash01(k, t.line.0 as i32 * 13, 700 + j);
        if pull > 0.02 {
            // So far behind the chimney a puff has gone.
            const TRAIL: f32 = 7.5;
            let gap = 0.52;
            let from = (mouth * way / gap).floor() as i32;
            for k in 0..(TRAIL / gap) as i32 {
                let n = from - k;
                let place = n as f32 * gap * way;
                let age = ((mouth - place) * way / TRAIL).clamp(0.0, 1.0);
                let (p, _) = along(&on.course, place);
                let drift = wind * (age * 7.0) + (vec2(own(n, 1), own(n, 2)) - 0.5) * (0.12 + 0.5 * age);
                let y = height(on, s.ground, place) + top + 0.05 + 1.15 * age.powf(0.7);
                let white = 0.30 + 0.42 * age.sqrt() * own(n, 3);
                let q = Sprite::new(vec3(p.x + drift.x, y, p.y + drift.y), grow * (0.085 + 0.40 * age.powf(0.8)) * (0.85 + 0.3 * own(n, 4)), light * white, 0.62 * pull * smooth(0.0, 0.05, age) * (1.0 - age).powf(1.25), if n % 2 == 0 { Pic::Smoke } else { Pic::Smoke2 });
                self.sprites.push(q.spin(own(n, 5) * TAU));
            }
        }
        // While it waits a little steam goes up.
        let idle = 1.0 - pull;
        if idle > 0.05 && px > 6.0 {
            let from = lead.at + vec3(lead.dir.x, 0.0, lead.dir.y) * 0.475 * grow + Vec3::Y * top;
            for k in 0..5 {
                let f = (s.clock * 0.22 + k as f32 / 5.0 + own(k, 6) * 0.1).fract();
                let q = from + vec3(wind.x * f * 3.0 + (own(k, 7) - 0.5) * 0.2 * f, 1.1 * f.powf(0.85), wind.y * f * 3.0 + (own(k, 8) - 0.5) * 0.2 * f);
                self.sprites.push(Sprite::new(q, grow * (0.055 + 0.22 * f), light * 0.75, 0.42 * idle * smooth(0.0, 0.10, f) * (1.0 - f), if k % 2 == 0 { Pic::Smoke } else { Pic::Smoke2 }).spin(own(k, 9) * TAU + f));
            }
        }
    }
}
