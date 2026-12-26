//! The model workshop: buildings of four cultures through five ages, people, animals, trees, ships and props.
//! Fronts face +X, up is +Y. One unit is one map cell.
use super::mesh::*;
use glam::{Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::map::Tree;
use mundarium_sim::model::{Beast, Kind};
use mundarium_sim::util::hash01;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(super) const WOOD: u32 = 0x7a5a3a; pub(super) const DARKWOOD: u32 = 0x4f3823; pub(super) const PALEWOOD: u32 = 0xa07d52; pub(super) const STONE: u32 = 0x99917f; pub(super) const DARKSTONE: u32 = 0x5f5d5e; pub(super) const IRON: u32 = 0x4c5056; pub(super) const GLASS: u32 = 0x31414f; pub(super) const DOOR: u32 = 0x4a3222; pub(super) const FLAME: u32 = 0xff9a3c; pub(super) const BANNER: u32 = 0xe8e8e8;

/// Materials a people builds with in a given age.
#[derive(Clone, Copy)]
pub(super) struct Kit { pub wall: (u32, u8), pub wall2: (u32, u8), pub trim: (u32, u8), pub roof: (u32, u8), pub roof2: (u32, u8) }
pub(super) fn kit(c: Culture, e: u8) -> Kit {
    use mat::{PLAIN as P, PLANK as W, STONE as S, THATCH as H, TILE as T, TURF as G};
    // walls, plinths, frames, roofs; each with the pattern of its material
    let k = |m: [u8; 3], wall, wall2, trim, roof, roof2| Kit { wall: (wall, m[0]), wall2: (wall2, m[1]), trim: (trim, P), roof: (roof, m[2]), roof2: (roof2, m[2]) };
    match (c, e) {
        (Culture::Halmar, 0) => k([W, W, H], 0xab9270, 0x94795a, DARKWOOD, 0xa89468, 0x978358),
        (Culture::Halmar, 1) => k([P, P, H], 0xd9ceb2, 0xc4b591, 0x5d4128, 0x9f8656, 0x8d7549),
        (Culture::Halmar, 2) => k([P, S, T], 0xded3b9, 0xa69c8b, 0x6b4a2d, 0xa8573f, 0x964a35),
        (Culture::Halmar, 3) => k([S, S, T], 0xb98566, 0xd4c8ac, 0xe0d7c1, 0x9c4835, 0x863c2c),
        (Culture::Halmar, _) => k([S, S, T], 0xa0614e, 0xcdc2aa, 0xdad2c0, 0x555c65, 0x495058),
        (Culture::Tazgar, 0) => k([P, P, P], 0xddd3bf, 0xc8baa0, 0xa8553a, 0xd3c8ae, 0xbcab8a),
        (Culture::Tazgar, 1) => k([P, P, P], 0xe3dac7, 0xd0c1a2, 0x3a7b80, 0xd9cdb2, 0xc1af8a),
        (Culture::Tazgar, 2) => k([P, S, P], 0xd3b68c, 0xc0a077, 0x347a80, 0xd9c29c, 0x4a9096),
        (Culture::Tazgar, 3) => k([P, S, T], 0xd9bf97, 0xcaaa7e, 0x2c727c, 0x3c8c94, 0x327883),
        (Culture::Tazgar, _) => k([S, S, T], 0xdfcdac, 0xc9af84, 0x286672, 0x3c8c94, 0x86694b),
        (Culture::Yrven, 0) => k([W, W, H], 0x6d5a3e, 0x584731, 0x473723, 0x66733f, 0x556234),
        (Culture::Yrven, 1) => k([W, W, H], 0x7d6545, 0x685238, 0x4b3a25, 0x62733f, 0x506433),
        (Culture::Yrven, 2) => k([W, W, T], 0x8a7252, 0x6f5a3e, 0x503f2a, 0x546b4a, 0x475d3e),
        (Culture::Yrven, 3) => k([W, W, T], 0xb3a486, 0x86704f, 0x5b4933, 0x4d7063, 0x405f54),
        (Culture::Yrven, _) => k([P, W, W], 0xc6bc9f, 0x8e7b5e, 0x5a4c3a, 0x5c9080, 0x4b7a6b),
        (Culture::Skarn, 0) => k([S, S, G], 0x7a746c, 0x66615b, 0x4d3e2f, 0x6b7049, 0x5d623f),
        (Culture::Skarn, 1) => k([S, S, S], 0x837d76, 0x6d6862, 0x534331, 0x63605d, 0x53504e),
        (Culture::Skarn, 2) => k([S, S, T], 0x787472, 0x625f5e, 0x855c38, 0x515052, 0x444347),
        (Culture::Skarn, 3) => k([S, S, T], 0x706d6e, 0x5b595d, 0x986840, 0x4b4c51, 0x3f4046),
        (Culture::Skarn, _) => k([S, S, W], 0x69686d, 0x53535a, 0xa56f43, 0x43454c, 0x36383f),
    }
}

/// How every variant of a house departs from the common colours of its people: walls and how much of them, then the roof.
const PAINTS: [[(u32, f32, u32, f32); VARIANTS]; 4] = [
    [(0, 0.0, 0, 0.0), (0xd6a860, 0.26, 0x7c5a3a, 0.18), (0xe9e4d6, 0.36, 0xb06a48, 0.24), (0xc98a70, 0.28, 0x5a5a5e, 0.30), (0xa9b08c, 0.28, 0x8f4a3a, 0.22), (0xe2c27c, 0.36, 0x6e4a34, 0.28)],
    [(0, 0.0, 0, 0.0), (0xc98c5a, 0.34, 0x5c9a7a, 0.55), (0xf0e8d8, 0.52, 0x3a6a9a, 0.50), (0xd9a184, 0.40, 0xb0623c, 0.62), (0xb98e5e, 0.46, 0xc9a24a, 0.45), (0xe6cf9c, 0.46, 0xe6dcc4, 0.55)],
    [(0, 0.0, 0, 0.0), (0x9a7a50, 0.40, 0x7f8f4a, 0.40), (0x5d4a36, 0.34, 0x4f6f5a, 0.40), (0x8f8a7c, 0.42, 0x8a7a4a, 0.45), (0x7f6a58, 0.35, 0x5f7f6f, 0.45), (0xa58a62, 0.42, 0x6f6240, 0.45)],
    [(0, 0.0, 0, 0.0), (0x6a7486, 0.38, 0x5a4a3c, 0.35), (0x8a7a6c, 0.42, 0x39424e, 0.40), (0x55555c, 0.34, 0x6a5a48, 0.38), (0x8d8a84, 0.42, 0x44484c, 0.40), (0x76685e, 0.42, 0x5e6a58, 0.42)],
];
/// The materials of one of several houses: nobody mixes lime or picks stones in quite the same way as the neighbours.
pub(super) fn painted(c: Culture, e: u8, v: u32) -> Kit {
    let mix = |(a, m): (u32, u8), b: u32, k: f32| { let f = |s: u32| (((a >> s & 255) as f32 * (1.0 - k) + (b >> s & 255) as f32 * k).round() as u32) << s; (f(16) | f(8) | f(0), m) };
    let (wall, much, roof, more) = PAINTS[c as usize][v as usize % VARIANTS];
    let k = kit(c, e);
    // Felt tents all come from the same sheep.
    let more = if c == Culture::Tazgar && e < 2 { 0.0 } else { more };
    Kit { wall: mix(k.wall, wall, much), wall2: mix(k.wall2, wall, much * 0.6), trim: k.trim, roof: mix(k.roof, roof, more), roof2: mix(k.roof2, roof, more) }
}

pub(super) fn window(b: &mut Builder, c: Vec3, yaw: f32, w: f32, h: f32, frame: impl Paint) {
    b.col(frame).pane(c + vec3(yaw.cos(), 0.0, yaw.sin()) * 0.012 - Vec3::Y * 0.02, yaw, w + 0.06, h + 0.05);
    b.col(GLASS).mat(mat::WINDOW).pane(c + vec3(yaw.cos(), 0.0, yaw.sin()) * 0.022, yaw, w, h);
}
pub(super) fn door(b: &mut Builder, c: Vec3, yaw: f32, w: f32, h: f32, frame: impl Paint) {
    let d = vec3(yaw.cos(), 0.0, yaw.sin());
    b.col(frame).pane(c + d * 0.012, yaw, w + 0.09, h + 0.06);
    b.col(DOOR).pane(c + d * 0.024, yaw, w, h);
}
pub(super) fn chimney(b: &mut Builder, c: Vec3, h: f32, w: f32, col: impl Paint) { b.vent(c + Vec3::Y * (h + 0.05)).col(col).boxy(c, vec3(w, h, w)).col(DARKSTONE).boxy(c + Vec3::Y * h, vec3(w * 1.25, 0.05, w * 1.25)); }
pub(super) fn banner(b: &mut Builder, c: Vec3, h: f32, long: f32) {
    b.col(DARKWOOD).beam(c, c + Vec3::Y * h, 0.045);
    b.col(BANNER).mat(mat::BANNER);
    let (y1, y0) = (h - 0.04, h - 0.04 - long);
    for s in [0.0f32, 1.0] { let q = |x: f32, y: f32| c + vec3(0.0, y, 0.03 + x); if s == 0.0 { b.quad(q(0.0, y0), q(0.34, y0 + 0.05), q(0.34, y1), q(0.0, y1)); } else { b.quad(q(0.34, y0 + 0.05), q(0.0, y0), q(0.0, y1), q(0.34, y1)); } }
}
pub(super) fn barrel(b: &mut Builder, c: Vec3) { b.col(0x7b5633).lathe(c, 7, &[(0.075, 0.0), (0.095, 0.09), (0.075, 0.18), (0.0, 0.18)], true); }
pub(super) fn crate_(b: &mut Builder, c: Vec3, s: f32) { b.col(PALEWOOD).boxy(c, Vec3::splat(s)).col(WOOD).boxy(c + Vec3::Y * s, vec3(s * 1.06, 0.015, s * 1.06)); }
pub(super) fn logs(b: &mut Builder, c: Vec3, n: usize) { for i in 0..n { let row = i / 3; let o = vec3(((i % 3) as f32 - 1.0 + (row % 2) as f32 * 0.5) * 0.11, 0.05 + row as f32 * 0.09, 0.0); b.col(if i % 2 == 0 { 0x8a6a45 } else { 0x7a5c3a }).beam(c + o - Vec3::Z * 0.26, c + o + Vec3::Z * 0.26, 0.085); } }
pub(super) fn sheaf(b: &mut Builder, c: Vec3) { b.col(0xd2ae55).cyl(c, 0.10, 0.07, 0.14, 6).cyl(c + Vec3::Y * 0.14, 0.05, 0.12, 0.12, 6); }

/// Width and length of the houses, one pair for every variant.
pub(super) const HOUSES: [(f32, f32); VARIANTS] = [(1.24, 1.50), (1.36, 1.36), (1.18, 1.66), (1.24, 1.44), (1.20, 1.60), (1.26, 1.30)];
/// How high the walls of a people rise in a given age, for a building of nominal height `h`.
pub(super) fn wall_height(c: Culture, e: u8, h: f32) -> f32 {
    h * match c { Culture::Halmar => [0.82, 1.0, 1.12, 1.75, 2.05], Culture::Tazgar => [0.72, 0.72, 0.95, 1.10, 1.70], Culture::Yrven => [1.0, 0.92, 1.0, 1.05, 1.10], Culture::Skarn => [0.72, 0.95, 1.10, 1.30, 1.45] }[e as usize]
}
/// Walls of the Halmar with windows and a door: planks, timber frames, later bricks and more storeys.
pub(super) fn framed(b: &mut Builder, k: &Kit, e: u8, at: Vec3, w: f32, l: f32, h: f32) {
    let base = if e >= 1 { 0.10 } else { 0.03 };
    b.col(if e < 2 { 0x857a68 } else { 0x9b9384 }).boxy(at, vec3(w + 0.07, base, l + 0.07));
    let lower = if e == 2 || e == 3 { h * 0.42 } else { 0.0 };
    if lower > 0.0 { b.col(if e == 2 { k.wall2 } else { k.wall }).boxy(at + Vec3::Y * base, vec3(w + 0.03, lower, l + 0.03)); }
    b.col(k.wall).boxy(at + Vec3::Y * (base + lower), vec3(w, h - base - lower, l));
    // Timber frame.
    if e <= 2 {
        b.col(k.trim);
        let (x, z) = (w * 0.5, l * 0.5);
        for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { b.boxy(at + vec3(sx * x, base + lower, sz * z), vec3(0.075, h - base - lower, 0.075)); }
        b.boxy(at + vec3(x, h - 0.07, 0.0), vec3(0.05, 0.07, l)).boxy(at + vec3(-x, h - 0.07, 0.0), vec3(0.05, 0.07, l));
        if e >= 1 { for sz in [-0.17f32, 0.17] { b.boxy(at + vec3(x, base + lower, sz * l * 1.6), vec3(0.045, h - base - lower, 0.05)); } let y = base + lower + (h - base - lower) * 0.5; b.boxy(at + vec3(x, y, 0.0), vec3(0.045, 0.045, l)); for s in [1.0f32, -1.0] { b.beam(at + vec3(-x * 0.9, base + lower, s * (z + 0.005)), at + vec3(-x * 0.1, h, s * (z + 0.005)), 0.045).beam(at + vec3(x * 0.9, base + lower, s * (z + 0.005)), at + vec3(x * 0.1, h, s * (z + 0.005)), 0.045); } }
    }
    let floors = [1, 1, 1, 2, 3][e as usize];
    let fh = (h - base) / floors as f32;
    for f in 0..floors {
        let y = base + fh * f as f32 + fh * 0.36;
        let n = if l > 1.7 { 3 } else { 2 };
        for i in 0..n { let z = ((i as f32 + 0.5) / n as f32 - 0.5) * l * 0.92; if f == 0 && i == n / 2 && n % 2 == 1 { continue; } if f == 0 && n == 2 && i == 0 { continue; } window(b, at + vec3(w * 0.5 + 0.02, y, z), 0.0, 0.17, fh * 0.36, k.trim); }
        for s in [1.0f32, -1.0] { window(b, at + vec3(w * 0.12, y, s * (l * 0.5 + 0.02)), s * FRAC_PI_2, 0.16, fh * 0.34, k.trim); }
        window(b, at + vec3(-w * 0.5 - 0.02, y, l * 0.18), PI, 0.16, fh * 0.34, k.trim);
    }
    let z = if l > 1.7 { 0.0 } else { -l * 0.23 };
    door(b, at + vec3(w * 0.5 + 0.02, base * 0.5, z), 0.0, 0.24, 0.44, k.trim);
}
/// A roof as steep as a wall below and nearly level above, with dormers. `at` is the middle of the top of the walls.
pub(super) fn mansard(b: &mut Builder, k: &Kit, at: Vec3, w: f32, l: f32, rh: f32) {
    b.col(k.trim).boxy(at, vec3(w + 0.10, 0.06, l + 0.10));
    b.col(k.roof).block(at + Vec3::Y * 0.06, vec3(w + 0.02, rh * 0.75, l + 0.02), vec2(0.62, 0.72)).col(k.roof2).block(at + Vec3::Y * (0.06 + rh * 0.75), vec3(w * 0.62, 0.07, l * 0.72), vec2(0.8, 0.86));
    for s in [-0.22f32, 0.22] { b.col(k.trim).boxy(at + vec3(w * 0.40, 0.10, s * l), vec3(0.16, 0.24, 0.20)); window(b, at + vec3(w * 0.48, 0.14, s * l), 0.0, 0.12, 0.16, k.trim); }
}
/// Walls of the Tazgar under a flat roof, with windows and a door. Returns how high the roof lies.
#[allow(clippy::too_many_arguments)]
pub(super) fn adobe(b: &mut Builder, k: &Kit, e: u8, at: Vec3, w: f32, l: f32, h: f32, turrets: bool) -> f32 {
    b.col(k.wall2).boxy(at, vec3(w + 0.06, 0.09, l + 0.06)).col(k.wall).block(at + Vec3::Y * 0.09, vec3(w, h, l), vec2(0.95, 0.95));
    let y = 0.09 + h;
    b.col(k.trim).boxy(at + Vec3::Y * (y - 0.10), vec3(w * 0.985, 0.07, l * 0.985)).col(k.wall).boxy(at + Vec3::Y * y, vec3(w * 0.98, 0.09, l * 0.98)).col(k.wall2).boxy(at + Vec3::Y * (y + 0.05), vec3(w * 0.86, 0.045, l * 0.86));
    if e >= 3 && turrets { for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { b.col(k.wall2).boxy(at + vec3(sx * w * 0.46, y, sz * l * 0.46), vec3(0.10, 0.20, 0.10)).col(k.roof).dome(at + vec3(sx * w * 0.46, y + 0.20, sz * l * 0.46), 0.07, 0.10, 6); } }
    let floors = if e == 4 { 2 } else { 1 };
    for f in 0..floors { let yy = 0.09 + h * (f as f32 + 0.42) / floors as f32; for s in [-0.30f32, 0.30] { arch(b, at + vec3(w * 0.49, yy, s * l), 0.0, 0.17, 0.26, k.trim); } for s in [1.0f32, -1.0] { arch(b, at + vec3(0.0, yy, s * l * 0.49), s * FRAC_PI_2, 0.17, 0.26, k.trim); } arch(b, at + vec3(-w * 0.49, yy, 0.0), PI, 0.17, 0.26, k.trim); }
    door(b, at + vec3(w * 0.495, 0.05, 0.0), 0.0, 0.26, 0.46, k.trim);
    // The hearth has a pipe of clay, later one of iron.
    let p = at + vec3(-w * 0.38, y + 0.05, l * 0.36);
    if e < 4 { b.col(k.wall2).cyl(p, 0.055, 0.042, 0.17, 6).vent(p + Vec3::Y * 0.17); } else { b.col(IRON).mat(mat::METAL).cyl(p, 0.055, 0.05, 0.62, 7).lathe(p + Vec3::Y * 0.66, 7, &[(0.10, 0.0), (0.0, 0.07)], false).vent(p + Vec3::Y * 0.70); }
    y
}
/// A dome on a drum. Returns its height.
pub(super) fn cupola(b: &mut Builder, k: &Kit, e: u8, at: Vec3, r: f32) -> f32 {
    b.col(k.wall2).cyl(at, r, r, 0.12, 12).col(if e == 2 { k.roof } else { k.roof2 }).lathe(at + Vec3::Y * 0.12, 12, &[(r * 1.03, 0.0), (r * 1.06, r * 0.28), (r * 0.86, r * 0.66), (r * 0.42, r * 0.98), (0.03, r * 1.26)], true);
    b.col(0xd8b04a).mat(mat::METAL).beam(at + Vec3::Y * (0.12 + r * 1.2), at + Vec3::Y * (0.12 + r * 1.2 + 0.18), 0.03);
    0.30 + r * 1.2
}
/// A round house of the Yrven on posts under a steep, flared roof. Returns its height.
#[allow(clippy::too_many_arguments)]
pub(super) fn roundhouse(b: &mut Builder, k: &Kit, e: u8, at: Vec3, r: f32, h: f32, v: u32, grand: bool) -> f32 {
    let n = 8;
    let lift = [0.0, 0.16, 0.26, 0.20, 0.12][e as usize];
    b.col(k.trim); for i in 0..n { let a = (i as f32 + 0.5) / n as f32 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(at + d * r * 0.86 - Vec3::Y * DEEP, at + d * r * 0.86 + Vec3::Y * (lift + h), 0.06); }
    b.col(k.wall2).cyl(at + Vec3::Y * lift, r * 1.02, r * 1.02, 0.06, n);
    b.col(k.wall).lathe(at + Vec3::Y * (lift + 0.06), n, &[(r * 0.82, 0.0), (r * 0.84, h)], false);
    for i in 0..n { let a = (i as f32 + 0.5) / n as f32 * TAU; if i == 0 || i == n - 1 { continue; } if e >= 3 || i % 2 == 0 { let d = vec3(a.cos(), 0.0, a.sin()); window(b, at + d * (r * 0.775) + Vec3::Y * (lift + h * 0.34), a, if e >= 3 { 0.24 } else { 0.16 }, h * if e >= 3 { 0.50 } else { 0.32 }, k.trim); } }
    door(b, at + vec3(r * 0.84, lift + 0.05, 0.0), 0.0, 0.25, h * 0.66, k.trim);
    if lift > 0.1 { b.col(k.wall2); for i in 0..3 { let t = i as f32 / 3.0; b.boxy(at + vec3(r * 0.95 + 0.10 * (3 - i) as f32, lift * t, 0.0), vec3(0.12, lift / 3.0, 0.34)); } }
    let y = lift + h + 0.04;
    let rh = r * [1.0, 1.15, 1.35, 1.20, 1.15][e as usize] * if grand { 1.22 } else { 1.0 };
    let roof = if v % 3 == 0 { k.roof2 } else { k.roof };
    if e >= 3 {
        b.col(roof).lathe(at + Vec3::Y * y, n, &[(r * 1.22, -0.10), (r * 0.80, rh * 0.22), (r * 0.56, rh * 0.36)], false).col(k.wall).lathe(at + Vec3::Y * (y + rh * 0.34), n, &[(r * 0.48, 0.0), (r * 0.48, h * 0.42)], false);
        for i in 0..4 { let a = i as f32 * FRAC_PI_2; window(b, at + vec3(a.cos(), 0.0, a.sin()) * r * 0.445 + Vec3::Y * (y + rh * 0.40), a, 0.18, h * 0.26, k.trim); }
        let y2 = y + rh * 0.34 + h * 0.42;
        b.col(roof).lathe(at + Vec3::Y * y2, n, &[(r * 0.78, -0.07), (r * 0.40, rh * 0.30), (r * 0.12, rh * 0.80), (0.02, rh * 1.05)], false);
        b.col(0xcfe0c8).mat(mat::GLOW).blob(at + Vec3::Y * (y2 + rh * 1.08), Vec3::splat(0.05), 3, 5, 0.0).vent(at + Vec3::Y * (y2 + rh));
        y2 + rh * 1.1
    } else {
        b.col(roof).lathe(at + Vec3::Y * y, n, &[(r * 1.28, -0.14), (r * 0.80, rh * 0.26), (r * 0.36, rh * 0.68), (r * 0.10, rh * 1.02), (0.02, rh * 1.12)], false);
        b.col(k.roof2).lathe(at + Vec3::Y * (y - 0.16), n, &[(r * 0.86, 0.10), (r * 1.28, 0.02)], false).vent(at + Vec3::Y * (y + rh));
        y + rh * 1.12
    }
}
/// Walls of the Skarn: thick, leaning inwards, with heavy corner stones and windows like slits.
pub(super) fn keep(b: &mut Builder, k: &Kit, e: u8, at: Vec3, w: f32, l: f32, h: f32) {
    b.col(k.wall2).block(at, vec3(w + 0.10, 0.16, l + 0.10), vec2(0.97, 0.97));
    b.col(k.wall).block(at + Vec3::Y * 0.16, vec3(w, h - 0.16, l), vec2(0.90, 0.92));
    // Heavy corner stones.
    if e >= 1 { b.col(k.wall2); for (sx, sz) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { b.block(at + vec3(sx * w * 0.46, 0.0, sz * l * 0.46), vec3(0.22, h * 0.92, 0.22), vec2(0.72, 0.72)); } }
    let slit = if e >= 2 { 0.10 } else { 0.13 };
    let wx = w * 0.5 * 0.955;
    for s in [-0.27f32, 0.27] { window(b, at + vec3(wx, h * 0.46, s * l), 0.0, slit, 0.26, k.wall2); }
    for s in [1.0f32, -1.0] { window(b, at + vec3(0.12, h * 0.46, s * l * 0.5 * 0.965), s * FRAC_PI_2, slit, 0.26, k.wall2); }
    window(b, at + vec3(-wx, h * 0.46, 0.0), PI, slit, 0.24, k.wall2);
    door(b, at + vec3(w * 0.5 * 0.985, 0.02, 0.0), 0.0, 0.28, 0.46, if e >= 2 { k.trim } else { k.wall2 });
}
/// A volume in the manner of a culture: `w` along the front axis, `l` across, walls `h` high. Returns the height of the top.
fn body(b: &mut Builder, c: Culture, e: u8, at: Vec3, w: f32, l: f32, h: f32, seed: u32, grand: bool) -> f32 {
    let k = painted(c, e, seed);
    let v = seed;
    match c {
        Culture::Halmar => {
            let h = wall_height(c, e, h);
            framed(b, &k, e, at, w, l, h);
            let rh = w * [0.62, 0.60, 0.58, 0.62, 0.40][e as usize] * if grand { 1.15 } else { 1.0 };
            if e == 4 {
                mansard(b, &k, at + Vec3::Y * h, w, l, rh);
            } else {
                b.gable(at + Vec3::Y * h, w, l, rh, [0.16, 0.14, 0.13, 0.04, 0.05][e as usize], if v % 3 == 0 { k.roof2 } else { k.roof }, if e < 2 { k.wall2 } else { k.wall });
                if e == 0 { b.col(k.roof2).beam(at + vec3(0., h + rh + 0.03, -l * 0.55), at + vec3(0., h + rh + 0.03, l * 0.55), 0.10); }
                else { b.col(k.roof2).beam(at + vec3(0., h + rh + 0.02, -l * 0.5 - 0.1), at + vec3(0., h + rh + 0.02, l * 0.5 + 0.1), 0.055); }
                if e == 3 { for s in [1.0f32, -1.0] { b.col(k.trim); for i in 0..4 { let t = i as f32 / 4.0; let ww = w * (1.0 - t) + 0.10; b.boxy(at + vec3(0.0, h + rh * t, s * (l * 0.5 + 0.01)), vec3(ww, rh * 0.25 + 0.05, 0.07)); } } }
            }
            if e >= 1 { let s = if v % 2 == 0 { 1.0 } else { -1.0 }; chimney(b, at + vec3(-w * 0.2, h + rh * 0.35, s * l * 0.28), rh * 0.55 + 0.22, 0.15, if e >= 3 { k.wall } else { (STONE, 0) }); }
            h + rh
        }
        Culture::Tazgar => {
            if e <= 1 {
                let r = w.min(l) * 0.5;
                let h = wall_height(c, e, h);
                let n = if grand { 16 } else { 12 };
                b.col(k.wall).lathe(at, n, &[(r, 0.0), (r * 1.02, h * 0.5), (r * 0.98, h)], true);
                b.col(k.trim).lathe(at, n, &[(r * 1.015, h * 0.80), (r * 1.01, h * 0.96)], true);
                b.col(if v % 2 == 0 { (0xc9a24a, 0) } else { k.trim }).lathe(at, n, &[(r * 1.02, h * 0.10), (r * 1.03, h * 0.20)], true);
                let rh = r * 0.62;
                b.col(k.roof).lathe(at + Vec3::Y * h, n, &[(r * 1.08, -0.03), (r * 0.62, rh * 0.55), (r * 0.20, rh * 0.94)], true);
                // Ropes over the felt.
                b.col(k.roof2); for i in 0..n / 2 { let a = i as f32 / (n / 2) as f32 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(at + Vec3::Y * (h - 0.02) + d * r * 1.08, at + Vec3::Y * (h + rh * 0.60) + d * r * 0.62, 0.028); }
                b.col(k.trim).cyl(at + Vec3::Y * (h + rh * 0.90), r * 0.24, r * 0.20, 0.07, 8).col(DARKWOOD).mat(mat::PLAIN).cyl(at + Vec3::Y * (h + rh * 0.92), r * 0.15, r * 0.15, 0.075, 8);
                door(b, at + vec3(r * 1.02, 0.0, 0.0), 0.0, 0.26, h * 0.80, k.trim);
                b.col(k.trim).boxy(at + vec3(r * 1.02, h * 0.82, 0.0), vec3(0.10, 0.05, 0.40)).vent(at + Vec3::Y * (h + rh));
                h + rh
            } else {
                let h = wall_height(c, e, h);
                let y = adobe(b, &k, e, at, w, l, h, true);
                let r = w.min(l) * if grand { 0.40 } else { 0.31 };
                if grand || v % 3 != 1 {
                    y + 0.05 + cupola(b, &k, e, at + Vec3::Y * (y + 0.05), r)
                } else { b.col(WOOD).boxy(at + vec3(-w * 0.15, y + 0.09, 0.0), vec3(0.5, 0.03, 0.6)); y + 0.12 }
            }
        }
        Culture::Yrven => {
            if e == 0 {
                // Lodge of poles and leaves reaching to the ground.
                let rh = w * 0.95 + if grand { 0.35 } else { 0.0 };
                let (x, z) = (w * 0.5, l * 0.5);
                b.col(0x6b5a40).boxy(at - Vec3::Y * DEEP, vec3(w * 0.92, DEEP, l * 0.92));
                b.col(k.wall2).tri(at + vec3(-x * 0.86, 0., z * 0.9), at + vec3(x * 0.86, 0., z * 0.9), at + vec3(0., rh * 0.93, z * 0.9)).tri(at + vec3(x * 0.86, 0., -z * 0.9), at + vec3(-x * 0.86, 0., -z * 0.9), at + vec3(0., rh * 0.93, -z * 0.9));
                b.gable(at + Vec3::Y * 0.02, w, l, rh, 0.03, if v % 2 == 0 { k.roof } else { k.roof2 }, k.wall2);
                b.col(k.trim); for s in [1.0f32, -1.0] { for zz in [-1.0f32, 1.0] { b.beam(at + vec3(s * x * 1.04, 0.0, zz * z * 1.05), at + vec3(-s * 0.12, rh * 1.14, zz * z * 1.05), 0.055); } }
                // Entrance on the long side under a small awning.
                b.col(k.trim).beam(at + vec3(x * 0.98, 0.0, 0.2), at + vec3(x * 0.98, 0.5, 0.2), 0.05).beam(at + vec3(x * 0.98, 0.0, -0.2), at + vec3(x * 0.98, 0.5, -0.2), 0.05);
                b.col(k.roof2).quad(at + vec3(x * 1.05, 0.48, 0.28), at + vec3(x * 1.05, 0.48, -0.28), at + vec3(x * 0.35, 0.72, -0.28), at + vec3(x * 0.35, 0.72, 0.28)).col(DOOR).boxy(at + vec3(x * 0.62, 0.0, 0.0), vec3(0.32, 0.48, 0.34)).vent(at + Vec3::Y * rh);
                rh * 1.14
            } else {
                roundhouse(b, &k, e, at, w.min(l) * 0.5, wall_height(c, e, h), v, grand)
            }
        }
        Culture::Skarn => {
            let h = wall_height(c, e, h);
            keep(b, &k, e, at, w, l, h);
            match e {
                0 => { b.col(0x5a4a34).block(at + Vec3::Y * h, vec3(w * 1.02, 0.07, l * 1.04), vec2(0.98, 0.98)).col(if v % 2 == 0 { k.roof } else { k.roof2 }).hip(at + Vec3::Y * (h + 0.07), w * 1.0, l * 1.02, w * 0.26, l * 0.5).vent(at + Vec3::Y * (h + 0.07 + w * 0.26)); h + 0.07 + w * 0.26 }
                1 => { b.col(k.roof).block(at + Vec3::Y * h, vec3(w * 1.0, 0.10, l * 1.0), vec2(0.96, 0.96)).col(k.roof2).hip(at + Vec3::Y * (h + 0.10), w * 0.92, l * 0.94, w * 0.30, l * 0.45); chimney(b, at + vec3(-w * 0.25, h, l * 0.22), 0.52, 0.20, k.wall2); h + 0.52 }
                _ => {
                    b.col(k.roof).block(at + Vec3::Y * h, vec3(w * 0.98, 0.09, l * 1.0), vec2(0.97, 0.97));
                    let (w2, l2, h2) = (w * 0.62, l * 0.66, h * if grand { 0.75 } else { 0.42 });
                    b.col(k.wall).block(at + Vec3::Y * (h + 0.09), vec3(w2, h2, l2), vec2(0.88, 0.90));
                    for s in [-0.20f32, 0.20] { window(b, at + vec3(w2 * 0.475, h + 0.09 + h2 * 0.34, s * l2), 0.0, 0.10, h2 * 0.34, k.wall2); }
                    b.col(k.roof).block(at + Vec3::Y * (h + 0.09 + h2), vec3(w2 * 0.98, 0.07, l2), vec2(0.95, 0.95)).col(k.roof2).hip(at + Vec3::Y * (h + 0.16 + h2), w2 * 0.86, l2 * 0.9, w2 * 0.26, l2 * 0.4);
                    if e >= 3 { b.col(k.trim).mat(mat::METAL); for s in [1.0f32, -1.0] { b.beam(at + vec3(-w * 0.44, h * 0.10, s * l * 0.30), at + vec3(-w * 0.40, h, s * l * 0.30), 0.05); } b.boxy(at + vec3(0.0, h - 0.05, 0.0), vec3(w * 0.955, 0.04, l * 0.97)); }
                    let ch = if e == 4 { 0.95 } else { 0.55 };
                    if e == 4 { b.col(IRON).mat(mat::METAL).cyl(at + vec3(-w * 0.30, h + 0.05, -l * 0.30), 0.09, 0.07, ch, 7).vent(at + vec3(-w * 0.30, h + 0.05 + ch, -l * 0.30)); } else { chimney(b, at + vec3(-w * 0.32, h, -l * 0.30), ch, 0.19, k.wall2); }
                    h + 0.2 + h2 + w2 * 0.26
                }
            }
        }
    }
}
pub(super) fn arch(b: &mut Builder, c: Vec3, yaw: f32, w: f32, h: f32, frame: impl Paint) {
    let d = vec3(yaw.cos(), 0.0, yaw.sin());
    for (g, off, m, col) in [(0.035, 0.012, mat::PLAIN, frame.paint().0), (0.0, 0.024, mat::WINDOW, GLASS)] {
        b.col(col).mat(m).at(c + d * off, yaw, |s| {
            let (z, y) = (w * 0.5 + g, h * 0.62);
            s.quad(vec3(0., -g, z), vec3(0., -g, -z), vec3(0., y, -z), vec3(0., y, z));
            s.tri(vec3(0., y, z), vec3(0., y, -z), vec3(0., h + g * 1.4, 0.0));
            s.tri(vec3(0., y, z), vec3(0., h + g * 1.4, 0.0), vec3(0., y + (h - y) * 0.72 + g, z * 0.62)).tri(vec3(0., y, -z), vec3(0., y + (h - y) * 0.72 + g, -z * 0.62), vec3(0., h + g * 1.4, 0.0));
        });
    }
}

pub fn building(kind: Kind, c: Culture, e: u8, v: u32) -> Mesh {
    if kind == Kind::Wonder { return super::wonders::wonder(c, super::wonders::Look::Whole); }
    if kind == Kind::Station { return super::trains::station(c, super::trains::Look::Whole); }
    let k = kit(c, e);
    mesh(|b| {
        b.seed(v * 977 + kind as u32 * 131 + 7);
        match kind {
            Kind::House => {
                let (w, l) = HOUSES[v as usize % VARIANTS];
                if v < 3 { body(b, c, e, vec3(-0.06, 0.0, 0.0), w, l, 0.74, v, false); } else { super::homes::house(b, c, e, v, vec3(-0.06, 0.0, 0.0), w, l); }
                if e == 4 { super::homes::steam(b, c, v, vec3(-0.06, 0.0, 0.0), w, l); }
                match (c, v) {
                    (Culture::Halmar, 0) => logs(b, vec3(0.05, 0.0, 0.94), 5), (Culture::Halmar, 1) => { barrel(b, vec3(0.76, 0.0, 0.52)); barrel(b, vec3(0.80, 0.0, 0.30)); }
                    (Culture::Halmar, 2) => { b.col(WOOD); for i in 0..5 { b.beam(vec3(0.86, 0.0, -0.8 + i as f32 * 0.18), vec3(0.86, 0.22, -0.8 + i as f32 * 0.18), 0.035); } b.beam(vec3(0.86, 0.16, -0.84), vec3(0.86, 0.16, -0.04), 0.03); }
                    (Culture::Tazgar, 0) => { b.col(k.trim).boxy(vec3(0.80, 0.0, 0.42), vec3(0.24, 0.02, 0.34)); crate_(b, vec3(0.70, 0.0, -0.52), 0.18); }
                    (Culture::Tazgar, 1) => { b.col(DARKWOOD).beam(vec3(0.82, 0.0, 0.45), vec3(0.82, 0.62, 0.45), 0.04).beam(vec3(0.60, 0.0, 0.72), vec3(0.60, 0.62, 0.72), 0.04).beam(vec3(0.82, 0.60, 0.45), vec3(0.60, 0.60, 0.72), 0.03).col(k.trim).quad(vec3(0.80, 0.30, 0.47), vec3(0.63, 0.30, 0.69), vec3(0.63, 0.58, 0.69), vec3(0.80, 0.58, 0.47)); }
                    (Culture::Yrven, 0) => { b.col(DARKWOOD).beam(vec3(0.84, 0.0, 0.46), vec3(0.84, 0.62, 0.46), 0.04).col(0xbfe3d6).mat(mat::GLOW).blob(vec3(0.84, 0.60, 0.46), Vec3::splat(0.055), 3, 5, 0.0); }
                    (Culture::Yrven, 1) => { for i in 0..4 { b.col([0xc46a8a, 0xd9c35c, 0x8f7fc4, 0xd98a5a][i]).blob(vec3(0.70 + (i % 2) as f32 * 0.12, 0.07, -0.72 + i as f32 * 0.13), vec3(0.06, 0.07, 0.06), 3, 5, 0.2); } }
                    (Culture::Skarn, 0) => { b.col(DARKSTONE).boxy(vec3(0.82, 0.0, 0.50), vec3(0.20, 0.16, 0.30)).col(STONE).boxy(vec3(0.80, 0.16, 0.44), vec3(0.14, 0.10, 0.14)); }
                    (Culture::Skarn, 1) => { crate_(b, vec3(0.80, 0.0, -0.52), 0.20); crate_(b, vec3(0.80, 0.0, -0.28), 0.15); }
                    _ => {}
                }
            }
            Kind::Hall => {
                let top = body(b, c, e, vec3(-0.12, 0.0, 0.0), 2.02, 2.30, 1.12, 0, true);
                if c == Culture::Halmar { b.col(k.wall2).boxy(vec3(-0.12, 0.0, -0.78), vec3(0.62, top + 0.10, 0.62)); let y = top + 0.10; b.col(k.roof).hip(vec3(-0.12, y, -0.78), 0.80, 0.80, 0.62, 0.02); window(b, vec3(0.21, y - 0.42, -0.78), 0.0, 0.16, 0.24, k.trim); banner(b, vec3(-0.12, y + 0.55, -0.78), 0.62, 0.30); }
                else if c == Culture::Yrven { for s in [1.0f32, -1.0] { b.col(k.trim).beam(vec3(1.10, 0.0, s * 0.62), vec3(1.10, 1.10, s * 0.62), 0.07).col(0xbfe3d6).mat(mat::GLOW).blob(vec3(1.10, 1.14, s * 0.62), Vec3::splat(0.07), 3, 6, 0.0); } banner(b, vec3(1.18, 0.0, 0.92), 1.7, 0.46); }
                else if c == Culture::Skarn { b.col(k.wall2); for s in [1.0f32, -1.0] { b.block(vec3(1.02, 0.0, s * 0.62), vec3(0.34, 0.92, 0.30), vec2(0.7, 0.7)).col(FLAME).mat(mat::GLOW).blob(vec3(1.02, 0.98, s * 0.62), vec3(0.09, 0.12, 0.09), 3, 5, 0.3).col(k.wall2); } banner(b, vec3(-0.12, top - 0.10, 0.0), 0.80, 0.40); }
                else { for s in [1.0f32, -1.0] { banner(b, vec3(1.16, 0.0, s * 0.86), 1.72, 0.52); } if e < 2 { b.col(DARKSTONE).cyl(vec3(1.28, 0.0, 0.0), 0.17, 0.15, 0.08, 8).col(FLAME).mat(mat::GLOW).blob(vec3(1.28, 0.12, 0.0), vec3(0.10, 0.13, 0.10), 3, 5, 0.4); } }
            }
            Kind::Granary => match c {
                Culture::Halmar if e < 4 => {
                    for (x, z) in [(0.42, 0.52), (0.42, -0.52), (-0.42, 0.52), (-0.42, -0.52)] { b.col(STONE).boxy(vec3(x, -DEEP, z), vec3(0.16, DEEP, 0.16)).block(vec3(x, 0.0, z), vec3(0.16, 0.22, 0.16), vec2(0.6, 0.6)).cyl(vec3(x, 0.22, z), 0.12, 0.12, 0.04, 6); }
                    b.col(k.wall).boxy(vec3(0.0, 0.26, 0.0), vec3(1.15, 0.80, 1.40)); b.col(k.trim); for i in 0..5 { b.boxy(vec3(0.58, 0.26, -0.6 + i as f32 * 0.3), vec3(0.03, 0.80, 0.05)); } for i in 0..3 { b.boxy(vec3(0.0, 0.40 + i as f32 * 0.24, 0.705), vec3(1.15, 0.04, 0.02)).boxy(vec3(0.0, 0.40 + i as f32 * 0.24, -0.705), vec3(1.15, 0.04, 0.02)); }
                    b.gable(vec3(0.0, 1.06, 0.0), 1.15, 1.40, 0.66, 0.16, k.roof, k.wall2); door(b, vec3(0.60, 0.30, 0.0), 0.0, 0.34, 0.52, k.trim); sheaf(b, vec3(0.86, 0.0, 0.46)); sheaf(b, vec3(0.92, 0.0, 0.24));
                }
                Culture::Skarn => { body(b, c, e.min(2), vec3(0.0, 0.0, 0.0), 1.5, 1.5, 0.66, 1, false); b.col(k.trim).boxy(vec3(0.80, 0.0, 0.46), vec3(0.22, 0.18, 0.26)); sheaf(b, vec3(0.88, 0.0, -0.44)); }
                _ => {
                    // Round silos.
                    let (r, h) = if e >= 3 { (0.40, 1.45) } else { (0.46, 0.92) };
                    for (x, z, s) in [(-0.10, -0.46, 1.0), (0.10, 0.48, 0.86)] { b.col(k.wall2).cyl(vec3(x, 0.0, z), r * s * 1.06, r * s * 1.06, 0.12, 10).col(k.wall).cyl(vec3(x, 0.12, z), r * s, r * s * 0.95, h * s, 12).col(k.trim).lathe(vec3(x, 0.12, z), 12, &[(r * s * 1.02, h * s * 0.55), (r * s * 1.01, h * s * 0.63)], true).col(k.roof).lathe(vec3(x, 0.12 + h * s, z), 12, &[(r * s * 1.22, -0.05), (r * s * 0.5, r * s * 0.62), (0.02, r * s * 1.02)], true); door(b, vec3(x + r * s * 0.98, 0.12, z), 0.0, 0.18, 0.30, k.trim); }
                    sheaf(b, vec3(0.80, 0.0, 0.0)); sheaf(b, vec3(0.88, 0.0, -0.22));
                }
            },
            Kind::Smithy => {
                body(b, c, e, vec3(-0.30, 0.0, 0.0), 1.02, 1.50, 0.70, 1, false);
                let r = if c == Culture::Yrven { k.roof } else { k.roof2 };
                for z in [-0.62f32, 0.62] { b.col(k.trim).beam(vec3(0.92, 0.0, z), vec3(0.92, 0.62, z), 0.06); }
                b.col(r).quad(vec3(1.02, 0.62, 0.74), vec3(1.02, 0.62, -0.74), vec3(0.18, 0.86, -0.74), vec3(0.18, 0.86, 0.74)).quad(vec3(1.02, 0.60, -0.74), vec3(1.02, 0.60, 0.74), vec3(0.18, 0.84, 0.74), vec3(0.18, 0.84, -0.74));
                b.col(DARKSTONE).block(vec3(0.42, 0.0, -0.38), vec3(0.38, 0.34, 0.38), vec2(0.85, 0.85)).col(FLAME).mat(mat::GLOW).boxy(vec3(0.42, 0.34, -0.38), vec3(0.24, 0.05, 0.24));
                chimney(b, vec3(0.28, 0.34, -0.38), 1.05, 0.17, DARKSTONE);
                b.col(DARKWOOD).cyl(vec3(0.64, 0.0, 0.26), 0.09, 0.08, 0.16, 6).col(IRON).mat(mat::METAL).boxy(vec3(0.64, 0.16, 0.26), vec3(0.10, 0.08, 0.22)).boxy(vec3(0.64, 0.17, 0.40), vec3(0.05, 0.05, 0.10)); barrel(b, vec3(0.80, 0.0, 0.54));
            }
            Kind::Craft => {
                body(b, c, e, vec3(-0.18, 0.0, 0.0), 1.20, 1.60, 0.76, 2, false);
                b.col(BANNER).mat(mat::BANNER).quad(vec3(0.92, 0.50, 0.58), vec3(0.92, 0.50, -0.10), vec3(0.44, 0.70, -0.10), vec3(0.44, 0.70, 0.58)); b.col(WOOD).beam(vec3(0.90, 0.0, 0.56), vec3(0.90, 0.50, 0.56), 0.035).beam(vec3(0.90, 0.0, -0.08), vec3(0.90, 0.50, -0.08), 0.035);
                b.col(PALEWOOD).boxy(vec3(0.72, 0.18, 0.24), vec3(0.28, 0.03, 0.52)).beam(vec3(0.72, 0.0, 0.44), vec3(0.72, 0.18, 0.44), 0.04).beam(vec3(0.72, 0.0, 0.04), vec3(0.72, 0.18, 0.04), 0.04);
                for i in 0..4 { b.col([0xb5653c, 0x3f7a86, 0xc9a24a, 0x8d5a7a][i]).lathe(vec3(0.72, 0.21, 0.06 + i as f32 * 0.12), 6, &[(0.03, 0.0), (0.045, 0.04), (0.02, 0.09)], true); } logs(b, vec3(0.60, 0.0, -0.62), 6);
            }
            Kind::Market => {
                b.col(if e < 2 { 0x9a845e } else { 0x9c9688 }).cyl(vec3(0.0, 0.0, 0.0), 1.36, 1.34, 0.035, 14);
                for i in 0..6 {
                    let a = i as f32 / 6.0 * TAU + 0.3;
                    let d = vec3(a.cos(), 0.0, a.sin()) * 0.92;
                    b.at(d, a + PI, |s| {
                        s.col(PALEWOOD).boxy(vec3(0.0, 0.03, 0.0), vec3(0.26, 0.20, 0.50));
                        for (x, z) in [(0.16, 0.26), (0.16, -0.26), (-0.14, 0.26), (-0.14, -0.26)] { s.col(DARKWOOD).beam(vec3(x, 0.0, z), vec3(x, if x > 0.0 { 0.50 } else { 0.62 }, z), 0.028); }
                        // Striped awnings, half in the colours of the state.
                        for j in 0..5 { let z0 = -0.30 + j as f32 * 0.12; if j % 2 == 0 { s.col(BANNER).mat(mat::BANNER); } else { s.col(0xece2cc); } s.quad(vec3(0.24, 0.48, z0 + 0.12), vec3(0.24, 0.48, z0), vec3(-0.20, 0.64, z0), vec3(-0.20, 0.64, z0 + 0.12)).quad(vec3(0.24, 0.47, z0), vec3(0.24, 0.47, z0 + 0.12), vec3(-0.20, 0.63, z0 + 0.12), vec3(-0.20, 0.63, z0)); }
                        for j in 0..4 { s.col([0xc7502f, 0xd9a93c, 0x7f9a3c, 0xb98a5a][(i + j) % 4]).blob(vec3(0.0, 0.26, -0.18 + j as f32 * 0.12), vec3(0.08, 0.05, 0.05), 3, 5, 0.2); }
                    });
                }
                match c { Culture::Yrven => { b.col(k.trim).cyl(vec3(0., 0., 0.), 0.10, 0.07, 1.0, 6).col(0x7f9f4e).mat(mat::EVER).blob(vec3(0., 1.22, 0.), vec3(0.34, 0.28, 0.34), 5, 8, 0.32).blob(vec3(0.22, 1.05, 0.12), vec3(0.24, 0.20, 0.24), 4, 7, 0.32).blob(vec3(-0.20, 1.08, -0.14), vec3(0.25, 0.20, 0.25), 4, 7, 0.32); }
                    _ => { b.col(STONE).cyl(Vec3::ZERO, 0.26, 0.24, 0.20, 10).col(0x2c4a5a).cyl(Vec3::Y * 0.17, 0.19, 0.19, 0.035, 10).col(k.trim).beam(vec3(0.0, 0.0, 0.22), vec3(0.0, 0.62, 0.22), 0.045).beam(vec3(0.0, 0.0, -0.22), vec3(0.0, 0.62, -0.22), 0.045); b.gable(vec3(0.0, 0.60, 0.0), 0.44, 0.56, 0.20, 0.05, k.roof, k.trim); } }
            }
            Kind::Barracks => {
                body(b, c, e, vec3(-0.50, 0.0, 0.0), 1.10, 2.40, 0.80, 0, false);
                b.col(if c == Culture::Skarn { k.wall2 } else { (DARKWOOD, 0) });
                for i in 0..13 { let z = -1.20 + i as f32 * 0.2; if (4..=8).contains(&i) { continue; } b.block(vec3(1.18, 0.0, z), vec3(0.10, 0.46, 0.13), vec2(0.3, 0.3)); }
                for i in 0..6 { let x = 0.22 + i as f32 * 0.18; for s in [1.0f32, -1.0] { b.block(vec3(x, 0.0, s * 1.24), vec3(0.13, 0.46, 0.10), vec2(0.3, 0.3)); } }
                // Straw dummy and a rack of spears.
                b.col(DARKWOOD).beam(vec3(0.62, 0.0, -0.55), vec3(0.62, 0.42, -0.55), 0.04).beam(vec3(0.62, 0.30, -0.72), vec3(0.62, 0.30, -0.38), 0.035).col(0xcaa95a).blob(vec3(0.62, 0.26, -0.55), vec3(0.08, 0.12, 0.08), 4, 6, 0.2).blob(vec3(0.62, 0.45, -0.55), Vec3::splat(0.06), 3, 5, 0.1);
                b.col(WOOD).beam(vec3(0.42, 0.34, 0.45), vec3(0.42, 0.34, 0.95), 0.035); for i in 0..4 { b.col(PALEWOOD).beam(vec3(0.54, 0.0, 0.50 + i as f32 * 0.13), vec3(0.40, 0.62, 0.50 + i as f32 * 0.13), 0.02).col(IRON).mat(mat::METAL).beam(vec3(0.40, 0.62, 0.50 + i as f32 * 0.13), vec3(0.385, 0.72, 0.50 + i as f32 * 0.13), 0.03); }
                banner(b, vec3(0.95, 0.0, 0.0), 1.45, 0.50);
            }
            Kind::Shrine => match c {
                Culture::Halmar => { body(b, c, e, vec3(-0.25, 0.0, 0.0), 0.96, 1.30, 0.86, 1, false); b.col(k.wall).boxy(vec3(0.42, 0.0, 0.0), vec3(0.46, 1.62 + e as f32 * 0.12, 0.46)); let y = 1.62 + e as f32 * 0.12; b.col(k.roof).lathe(vec3(0.42, y, 0.0), 4, &[(0.38, 0.0), (0.02, 0.95)], false); window(b, vec3(0.66, y - 0.42, 0.0), 0.0, 0.16, 0.28, k.trim); door(b, vec3(0.66, 0.02, 0.0), 0.0, 0.24, 0.44, k.trim); b.col(0xd9b557).mat(mat::METAL).blob(vec3(0.42, y + 0.98, 0.0), Vec3::splat(0.05), 3, 6, 0.0); }
                Culture::Tazgar => { for i in 0..3 { b.col(if i % 2 == 0 { STONE } else { 0x867d6c }).block(vec3(0., i as f32 * 0.16, 0.), vec3(1.5 - i as f32 * 0.36, 0.16, 1.5 - i as f32 * 0.36), vec2(0.94, 0.94)); } for i in 0..5 { let a = i as f32 / 5.0 * TAU; b.col(DARKWOOD).beam(vec3(a.cos() * 0.22, 0.48, a.sin() * 0.22), vec3(a.cos() * 0.04, 1.75, a.sin() * 0.04), 0.045); } for i in 0..6 { let a = i as f32 / 6.0 * TAU; b.col([0x2f7f86, 0xc9472f, 0xe0b23c][i % 3]).tri(vec3(0.0, 1.70, 0.0), vec3(a.cos() * 0.70, 0.50, a.sin() * 0.70), vec3(a.cos() * 0.62 - a.sin() * 0.12, 0.66, a.sin() * 0.62 + a.cos() * 0.12)).tri(vec3(0.0, 1.70, 0.0), vec3(a.cos() * 0.62 - a.sin() * 0.12, 0.66, a.sin() * 0.62 + a.cos() * 0.12), vec3(a.cos() * 0.70, 0.50, a.sin() * 0.70)); } if e >= 2 { b.col(k.roof2).lathe(vec3(0., 1.74, 0.), 8, &[(0.14, 0.0), (0.16, 0.08), (0.02, 0.30)], true); } }
                Culture::Yrven => { // A living tree inside a ring of stones. It is green all the year.
                    b.col(0x6b5236).lathe(Vec3::ZERO, 7, &[(0.26, 0.0), (0.15, 0.22), (0.12, 0.95)], true); for i in 0..4 { let a = i as f32 * 1.7; b.beam(vec3(0., 0.8, 0.), vec3(a.cos() * 0.42, 1.32, a.sin() * 0.42), 0.06); }
                    for (i, (x, y, z, r)) in [(0.0, 1.86, 0.0, 0.46), (0.46, 1.52, 0.18, 0.36), (-0.42, 1.56, 0.26, 0.37), (0.04, 1.50, -0.48, 0.38), (0.18, 1.62, 0.46, 0.33), (-0.36, 1.46, -0.28, 0.32), (0.40, 1.66, -0.26, 0.31), (0.0, 1.46, 0.0, 0.50)].into_iter().enumerate() { b.col([0x7a9a48, 0x6a8c40, 0x88a552][i % 3]).mat(mat::EVER).blob(vec3(x, y, z), vec3(r, r * 0.74, r), 6, 9, 0.34); }
                    for i in 0..7 { let a = i as f32 / 7.0 * TAU; b.col(0x8d8a80).block(vec3(a.cos() * 0.86, 0.0, a.sin() * 0.86), vec3(0.16, 0.34 + (i % 3) as f32 * 0.09, 0.13), vec2(0.7, 0.7)); } for i in 0..4 { let a = i as f32 * FRAC_PI_2 + 0.5; b.col(0xbfe3d6).mat(mat::GLOW).blob(vec3(a.cos() * 0.52, 1.02, a.sin() * 0.52), Vec3::splat(0.05), 3, 5, 0.0); } }
                Culture::Skarn => { b.col(k.wall2).block(Vec3::ZERO, vec3(1.7, 0.18, 1.7), vec2(0.94, 0.94)).col(k.wall).block(vec3(-0.12, 0.18, 0.0), vec3(1.15, 1.0, 1.25), vec2(0.62, 0.66)).col(k.wall2).block(vec3(-0.12, 1.18, 0.0), vec3(0.74, 0.40, 0.84), vec2(0.5, 0.5)); b.col(0x201c1a).pane(vec3(0.43, 0.18, 0.0), 0.0, 0.34, 0.52).col(FLAME).mat(mat::GLOW).pane(vec3(0.440, 0.20, 0.0), 0.0, 0.20, 0.30); for s in [1.0f32, -1.0] { b.col(k.wall2).block(vec3(0.66, 0.18, s * 0.52), vec3(0.20, 0.70, 0.20), vec2(0.8, 0.8)).col(FLAME).mat(mat::GLOW).blob(vec3(0.66, 0.96, s * 0.52), vec3(0.08, 0.12, 0.08), 3, 5, 0.4); } b.col(k.trim).mat(mat::METAL).boxy(vec3(0.40, 0.78, 0.0), vec3(0.05, 0.10, 0.62)); }
            },
            Kind::School => {
                body(b, c, e, vec3(-0.25, 0.0, 0.0), 1.55, 2.10, 0.92, 1, true);
                let col = if matches!(c, Culture::Skarn | Culture::Yrven) { k.trim } else { (0xe6dcc4, 0) };
                for i in 0..5 { let z = -0.84 + i as f32 * 0.42; b.col(col).cyl(vec3(0.92, 0.06, z), 0.065, 0.055, 0.78, 7).boxy(vec3(0.92, 0.84, z), vec3(0.16, 0.05, 0.16)); }
                b.col(STONE).boxy(vec3(0.86, 0.0, 0.0), vec3(0.50, 0.06, 2.06)); b.col(k.roof2).quad(vec3(1.10, 0.90, 1.05), vec3(1.10, 0.90, -1.05), vec3(0.42, 1.16, -1.05), vec3(0.42, 1.16, 1.05)).quad(vec3(1.10, 0.88, -1.05), vec3(1.10, 0.88, 1.05), vec3(0.42, 1.14, 1.05), vec3(0.42, 1.14, -1.05));
                // A globe in front says what is done here.
                b.col(DARKSTONE).block(vec3(1.22, 0.0, 0.62), vec3(0.18, 0.22, 0.18), vec2(0.7, 0.7)).col(0x4f8fa8).mat(mat::METAL).blob(vec3(1.22, 0.34, 0.62), Vec3::splat(0.11), 5, 8, 0.0);
            }
            Kind::Dock => {
                b.col(PALEWOOD).boxy(vec3(0.55, 0.16, 0.0), vec3(2.1, 0.05, 0.52)); for i in 0..5 { for s in [1.0f32, -1.0] { b.col(DARKWOOD).beam(vec3(-0.35 + i as f32 * 0.46, -0.9, s * 0.26), vec3(-0.35 + i as f32 * 0.46, 0.30, s * 0.26), 0.07); } } for i in 0..9 { b.col(WOOD).boxy(vec3(-0.42 + i as f32 * 0.24, 0.205, 0.0), vec3(0.03, 0.012, 0.52)); }
                // The shore falls away under the house: it stands on a quay of its own.
                b.col(DARKSTONE).mat(mat::STONE).boxy(vec3(-0.62, -0.95, -0.66), vec3(0.90, 0.99, 0.96));
                body(b, c, e, vec3(-0.62, 0.0, -0.66), 0.80, 0.86, 0.58, 1, false); barrel(b, vec3(-0.22, 0.20, 0.16)); crate_(b, vec3(0.14, 0.20, -0.14), 0.17); b.col(DARKWOOD).beam(vec3(0.95, 0.2, 0.16), vec3(0.95, 1.12, 0.16), 0.06).beam(vec3(0.95, 1.08, 0.16), vec3(1.45, 1.30, 0.30), 0.045).col(0xcfc4a8).beam(vec3(1.45, 1.28, 0.30), vec3(1.45, 0.55, 0.30), 0.014);
            }
            Kind::Mine => {
                for (x, z, r, h) in [(-0.45, 0.0, 0.82, 0.95), (-0.20, 0.56, 0.55, 0.62), (-0.25, -0.58, 0.52, 0.66)] { b.col(0x7f776c).blob(vec3(x, h * 0.28, z), vec3(r, h, r), 5, 8, 0.32); }
                b.col(0x17130f).pane(vec3(0.34, 0.0, 0.0), 0.0, 0.52, 0.62).col(WOOD).beam(vec3(0.40, 0.0, 0.30), vec3(0.40, 0.66, 0.27), 0.08).beam(vec3(0.40, 0.0, -0.30), vec3(0.40, 0.66, -0.27), 0.08).beam(vec3(0.40, 0.66, -0.36), vec3(0.40, 0.66, 0.36), 0.09);
                b.col(IRON).mat(mat::METAL).beam(vec3(0.30, 0.02, 0.11), vec3(1.12, 0.02, 0.11), 0.025).beam(vec3(0.30, 0.02, -0.11), vec3(1.12, 0.02, -0.11), 0.025); b.col(DARKWOOD).block(vec3(0.84, 0.07, 0.0), vec3(0.32, 0.17, 0.26), vec2(1.18, 1.15)).col(0xa56a3c).blob(vec3(0.84, 0.25, 0.0), vec3(0.15, 0.09, 0.12), 3, 6, 0.5).col(0xc9853f).mat(mat::GLOW).blob(vec3(0.46, 0.50, 0.22), Vec3::splat(0.035), 3, 5, 0.0);
            }
            Kind::Mill => {
                let r = 0.56;
                b.col(k.wall2).cyl(Vec3::ZERO, r * 1.06, r * 1.04, 0.14, 10).col(k.wall).lathe(Vec3::Y * 0.14, 10, &[(r, 0.0), (r * 0.66, 1.55)], c != Culture::Skarn).col(k.roof).lathe(Vec3::Y * 1.66, 10, &[(r * 0.86, -0.05), (r * 0.60, 0.26), (0.02, 0.52)], true);
                door(b, vec3(r * 0.985, 0.10, 0.0), 0.0, 0.24, 0.42, k.trim); window(b, vec3(r * 0.80, 0.82, 0.0), 0.0, 0.15, 0.18, k.trim); b.col(DARKWOOD).beam(vec3(0.30, 1.58, 0.0), vec3(0.62, 1.58, 0.0), 0.08);
                b.bone(bone::SAILS, vec3(0.64, 1.58, 0.0)); for i in 0..4 { let a = i as f32 * FRAC_PI_2 + 0.4; let d = vec3(0.0, a.cos(), a.sin()); let n = vec3(0.0, -a.sin(), a.cos()); let o = vec3(0.64, 1.58, 0.0); b.col(DARKWOOD).beam(o, o + d * 1.06, 0.035); let q = |u: f32, w: f32| o + d * u + n * w + vec3(0.02, 0.0, 0.0); b.col(0xe9dfc8).quad(q(0.24, 0.02), q(0.24, 0.24), q(1.03, 0.22), q(1.03, 0.02)).quad(q(0.24, 0.24), q(0.24, 0.02), q(1.03, 0.02), q(1.03, 0.22)); } b.rest(); sheaf(b, vec3(0.66, 0.0, 0.52));
            }
            Kind::Tower => {
                let h = 1.55 + e as f32 * 0.10;
                if c == Culture::Yrven || c == Culture::Tazgar && e < 2 { for (x, z) in [(0.3, 0.3), (0.3, -0.3), (-0.3, 0.3), (-0.3, -0.3)] { b.col(DARKWOOD).beam(vec3(x * (1.2 + 0.2 * DEEP / h), -DEEP, z * (1.2 + 0.2 * DEEP / h)), vec3(x, h, z), 0.07); } b.col(PALEWOOD).boxy(vec3(0.0, h * 0.82, 0.0), vec3(0.86, 0.05, 0.86)).boxy(vec3(0.0, h * 0.82, 0.42), vec3(0.86, 0.20, 0.03)).boxy(vec3(0.0, h * 0.82, -0.42), vec3(0.86, 0.20, 0.03)).boxy(vec3(0.42, h * 0.82, 0.0), vec3(0.03, 0.20, 0.86)).col(k.roof).hip(vec3(0.0, h + 0.10, 0.0), 1.05, 1.05, 0.52, 0.02); }
                else { b.col(k.wall2).block(Vec3::ZERO, vec3(1.02, 0.20, 1.02), vec2(0.95, 0.95)).col(k.wall).block(Vec3::Y * 0.20, vec3(0.92, h - 0.20, 0.92), vec2(0.90, 0.90)).col(k.wall2).boxy(Vec3::Y * h, vec3(0.98, 0.10, 0.98)); for i in 0..4 { let a = i as f32 * FRAC_PI_2; for s in [-0.33f32, 0.0, 0.33] { b.at(Vec3::Y * (h + 0.10), a, |q| { q.col(k.wall2).boxy(vec3(0.44, 0.0, s), vec3(0.10, 0.15, 0.17)); }); } window(b, vec3(a.cos() * 0.435, h * 0.60, a.sin() * 0.435), a, 0.08, 0.24, k.wall2); } if c == Culture::Halmar { b.col(k.roof).hip(Vec3::Y * (h + 0.22), 0.80, 0.80, 0.50, 0.02); } }
            }
            // The slimmer core reaches into the next piece where the line bends, and down into the slope.
            Kind::Wall => { b.col(k.wall).boxy(Vec3::Y * -1.2, vec3(1.32, 2.0, 0.42)).col(k.wall2).block(Vec3::ZERO, vec3(1.08, 0.16, 0.56), vec2(1.0, 0.92)).col(k.wall).block(Vec3::Y * 0.16, vec3(1.08, 0.70, 0.48), vec2(1.0, 0.90)).col(k.wall2); for i in 0..3 { b.boxy(vec3(-0.36 + i as f32 * 0.36, 0.86, 0.17), vec3(0.20, 0.15, 0.10)); } b.boxy(vec3(0.0, 0.84, 0.0), vec3(1.08, 0.04, 0.46)); }
            Kind::Gate => { for s in [1.0f32, -1.0] { b.col(k.wall2).block(vec3(s * 0.66, 0.0, 0.0), vec3(0.44, 1.30, 0.64), vec2(0.92, 0.92)); for (dx, dz) in [(0.12, 0.2), (-0.12, 0.2), (0.12, -0.2), (-0.12, -0.2)] { b.boxy(vec3(s * 0.66 + dx, 1.28, dz), vec3(0.13, 0.13, 0.13)); } } b.col(k.wall).boxy(vec3(0.0, 0.86, 0.0), vec3(0.94, 0.26, 0.46)); b.col(BANNER).mat(mat::BANNER).quad(vec3(-0.14, 0.52, 0.245), vec3(0.14, 0.52, 0.245), vec3(0.14, 1.02, 0.245), vec3(-0.14, 1.02, 0.245)).quad(vec3(0.14, 0.52, -0.245), vec3(-0.14, 0.52, -0.245), vec3(-0.14, 1.02, -0.245), vec3(0.14, 1.02, -0.245)); b.col(DARKWOOD).boxy(vec3(-0.42, 0.0, 0.30), vec3(0.05, 0.80, 0.40)).boxy(vec3(0.42, 0.0, 0.30), vec3(0.05, 0.80, 0.40)); }
            Kind::Factory => super::homes::factory(b, &k, c),
            Kind::Monument => {
                for i in 0..3 { b.col(if i == 1 { k.wall2 } else { (STONE, mat::STONE) }).boxy(vec3(0.0, i as f32 * 0.10, 0.0), vec3(1.5 - i as f32 * 0.32, 0.10, 1.5 - i as f32 * 0.32)); }
                match c { Culture::Tazgar => { b.col(k.trim).lathe(Vec3::Y * 0.3, 8, &[(0.20, 0.0), (0.14, 1.2), (0.20, 1.26), (0.0, 1.55)], false).col(0xd9b557).mat(mat::METAL).lathe(Vec3::Y * 1.86, 8, &[(0.02, 0.0), (0.16, 0.10), (0.02, 0.24)], true); }
                    Culture::Yrven => { for i in 0..3 { let a = i as f32 / 3.0 * TAU; b.col(0xa7a08c).beam(vec3(a.cos() * 0.34, 0.28, a.sin() * 0.34), vec3(a.cos() * 0.05, 1.75, a.sin() * 0.05), 0.13); } b.col(0xcfe8dc).mat(mat::GLOW).blob(Vec3::Y * 1.05, Vec3::splat(0.12), 5, 8, 0.0); }
                    Culture::Skarn => { b.col(k.wall).block(Vec3::Y * 0.3, vec3(0.62, 1.15, 0.62), vec2(0.7, 0.7)).col(k.trim).mat(mat::METAL).block(Vec3::Y * 1.45, vec3(0.80, 0.26, 0.34), vec2(1.0, 0.9)).boxy(Vec3::Y * 1.15, vec3(0.12, 0.32, 0.12)); }
                    Culture::Halmar => { b.col(0xd8cfb8).lathe(Vec3::Y * 0.3, 4, &[(0.26, 0.0), (0.17, 1.55), (0.0, 1.80)], false).col(0xd9b557).mat(mat::METAL).lathe(Vec3::Y * 1.86, 4, &[(0.17, 0.0), (0.0, 0.27)], false); } }
                b.col(FLAME).mat(mat::GLOW).blob(vec3(0.62, 0.16, 0.0), vec3(0.05, 0.09, 0.05), 3, 5, 0.3);
            }
            Kind::Wonder | Kind::Station => unreachable!("they have a workshop of their own"),
        }
        root(b, kind, c, e);
    })
}
/// How far the foot of a house reaches into the ground.
pub(super) const DEEP: f32 = 1.1;
/// Gives a building something to stand on where the land falls away under it: masonry, or a mound of earth below a tent.
pub(super) fn root(b: &mut Builder, kind: Kind, c: Culture, e: u8) {
    if matches!(kind, Kind::Mine | Kind::Dock | Kind::Wonder) { return; }
    let tent = c == Culture::Tazgar && e < 2 && !matches!(kind, Kind::Market | Kind::Shrine | Kind::Monument);
    if tent { b.rooted(DEEP, 0.42, Some(0x74643f)); } else { b.rooted(DEEP, 0.04, None); }
}

/// Poles and planks around a construction site.
pub fn scaffold() -> Mesh {
    mesh(|b| {
        for (x, z) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.)] { b.col(0x9b7748).beam(vec3(x, 0.0, z), vec3(x, 1.0, z), 0.045); }
        for y in [0.42f32, 0.86] { for s in [1.0f32, -1.0] { b.col(0xb08a57).boxy(vec3(s, y, 0.0), vec3(0.16, 0.03, 2.0)).boxy(vec3(0.0, y, s), vec3(2.0, 0.03, 0.16)); } }
        b.col(0x9b7748).beam(vec3(1.02, 0.0, -0.9), vec3(1.02, 0.86, 0.2), 0.03);
    })
}

/// One storey of the scaffold around a great work: poles, boards, braces and a ladder.
pub fn scaffolding() -> Mesh {
    const TALL: f32 = 2.2;
    mesh(|b| {
        let r = 2.42;
        for side in 0..4 {
            b.at(Vec3::ZERO, side as f32 * FRAC_PI_2, |b| {
                for i in 0..5 { let z = -r + i as f32 * r * 0.5; if i < 4 { b.col(0xa98350).beam(vec3(r, 0.0, z), vec3(r, TALL, z), 0.055); } b.col(0x9b7748).beam(vec3(r - 0.30, 0.0, z * 0.88), vec3(r - 0.30, TALL, z * 0.88), 0.045); }
                for y in [0.72f32, 1.45, 2.17] { b.col(0xc09a63).boxy(vec3(r - 0.15, y, 0.0), vec3(0.34, 0.03, r * 2.0)).col(0xa98350).beam(vec3(r + 0.02, y + 0.26, -r), vec3(r + 0.02, y + 0.26, r), 0.030); }
                for (z0, z1) in [(-r, -r * 0.5), (r * 0.5, 0.0)] { b.col(0x93703f).beam(vec3(r + 0.03, 0.0, z0), vec3(r + 0.03, 1.45, z1), 0.035); }
                // The ladder is on one side only, two rails and their rungs.
                if side == 0 { for s in [0.0f32, 0.18] { b.col(0xc7a470).beam(vec3(r + 0.36, 0.0, 0.62 + s), vec3(r + 0.05, TALL, 0.62 + s), 0.030); } for i in 1..8 { let t = i as f32 / 8.0; let x = r + 0.36 - 0.31 * t; b.beam(vec3(x, TALL * t, 0.62), vec3(x, TALL * t, 0.80), 0.024); } }
            });
        }
    })
}

// ---- people ------------------------------------------------------------------------------------------------

/// Clothing by culture; `fighter` adds armour of the age.
/// A person of a people, sex, trade and age. `simple` is for those who are not looked at from close by.
pub fn person(c: Culture, female: bool, fighter: bool, e: u8, simple: bool) -> Mesh {
    mesh_for(simple, |b| {
        let (cloth, trim, hair) = match c { Culture::Halmar => (0xb08a5e, 0x6d4d30, 0x6b4a2c), Culture::Tazgar => (0xb56a3a, 0xd9b04a, 0x241a14), Culture::Yrven => (0x6f8a52, 0x9c8a5c, 0xc9a86a), Culture::Skarn => (0x6a6470, 0xa2673a, 0x8a4a2a) };
        let broad = if c == Culture::Skarn { 1.18 } else if c == Culture::Yrven { 0.90 } else { 1.0 };
        let tall = match c { Culture::Skarn => 0.90, Culture::Yrven => 1.10, _ => 1.0 };
        b.scaled(vec3(broad * 0.42, tall * 0.42, broad * 0.42), |b| {
            for (s, bn) in [(1.0f32, bone::LEG_L), (-1.0, bone::LEG_R)] { b.bone(bn, vec3(0.0, 0.46, s * 0.085)).col(if fighter { 0x4a4038 } else { trim }).below(0.43, |b| { b.block(vec3(0.0, 0.0, s * 0.085), vec3(0.13, 0.44, 0.13), vec2(1.1, 1.1)); }); if !simple { b.col(0x2f241b).boxy(vec3(0.03, 0.0, s * 0.085), vec3(0.19, 0.07, 0.13)); } }
            b.rest();
            let mail = fighter && e >= 1;
            b.col(if mail { [0x9a7a4a, 0xa98450, 0x8f959c, 0x4d5566, 0x59604c][e as usize & 7] } else { cloth }).mat(if mail && e < 3 { mat::METAL } else if mail { mat::PLAIN } else { mat::CLOTH });
            if female && !fighter { b.lathe(vec3(0., 0.16, 0.), 8, &[(0.25, 0.0), (0.17, 0.30), (0.19, 0.55), (0.10, 0.66)], true); } else if simple && (!fighter || e < 3) { b.block(vec3(0.0, 0.28, 0.0), vec3(0.265, 0.54, 0.355), vec2(0.84, 1.01)); } else { b.block(vec3(0.0, 0.40, 0.0), vec3(0.24, 0.42, 0.34), vec2(0.92, 1.06)); if !fighter || e < 3 { b.below(0.43, |b| { b.block(vec3(0.0, 0.28, 0.0), vec3(0.27, 0.16, 0.36), vec2(0.88, 0.94)); }); } }
            b.col(BANNER).mat(mat::BANNER).below(0.49, |b| { b.boxy(vec3(0.0, 0.42, 0.0), vec3(0.26, 0.075, 0.36)); });
            if fighter { b.quad(vec3(0.135, 0.44, 0.09), vec3(0.135, 0.44, -0.09), vec3(0.135, 0.80, -0.11), vec3(0.135, 0.80, 0.11)).quad(vec3(-0.135, 0.44, -0.09), vec3(-0.135, 0.44, 0.09), vec3(-0.135, 0.80, 0.11), vec3(-0.135, 0.80, -0.11)); }
            for (s, bn) in [(1.0f32, bone::ARM_L), (-1.0, bone::ARM_R)] { b.bone(bn, vec3(0.0, 0.79, s * 0.20)).col(if mail && e < 3 { 0x8f8a80 } else { cloth }).mat(if fighter { mat::PLAIN } else { mat::CLOTH }).block(vec3(0.0, 0.46, s * 0.225), vec3(0.11, 0.35, 0.10), vec2(1.15, 1.15)); if !simple { b.col(0xe0b48c).mat(mat::SKIN).below(0.465, |b| { b.boxy(vec3(0.0, 0.38, s * 0.225), vec3(0.09, 0.09, 0.09)); }); } }
            b.bone(bone::HEAD, vec3(0.0, 0.84, 0.0)).col(0xe0b48c).mat(mat::SKIN).below(1.0, |b| { if simple { b.lathe(vec3(0.015, 0.965, 0.0), 8, &[(0.055, -0.145), (0.125, -0.02), (0.125, 0.03)], true); } else { b.blob(vec3(0.015, 0.965, 0.0), vec3(0.125, 0.145, 0.12), 5, 8, 0.0); } });
            if fighter && e < 4 && e > 0 { b.col([0, 0xb08a4a, 0x9aa0a6, 0x7f868e][e as usize & 3]).mat(mat::METAL).lathe(vec3(0., 0.98, 0.), 8, if simple { &[(0.155, 0.0), (0.14, 0.10), (0.0, 0.21)] } else { &[(0.155, 0.0), (0.15, 0.08), (0.10, 0.17), (0.0, 0.21)] }, true); if c == Culture::Tazgar || e == 3 { b.col(BANNER).mat(mat::BANNER).beam(vec3(0., 1.18, 0.), vec3(-0.06, 1.36, 0.), 0.05); } }
            else if fighter && e == 4 { b.col(0x4d5348).lathe(vec3(0., 0.99, 0.), 8, &[(0.20, 0.0), (0.15, 0.05), (0.12, 0.13), (0.0, 0.16)], true); }
            else {
                // A hood hides all of the hair.
                if c != Culture::Yrven { b.col(hair).mat(mat::HAIR).lathe(vec3(-0.015, 0.955, 0.), 8, if simple { &[(0.142, -0.02), (0.148, 0.07), (0.0, 0.18)] } else { &[(0.142, -0.02), (0.148, 0.07), (0.09, 0.16), (0.0, 0.18)] }, true); }
                b.col(hair).mat(mat::HAIR); if female { b.block(vec3(-0.10, 0.74, 0.0), vec3(0.08, 0.26, 0.20), vec2(1.0, 1.1)); }
                match c { Culture::Halmar if !female => { b.col(0xcfae62).cyl(vec3(0., 1.06, 0.), 0.25, 0.22, 0.02, 9).cyl(vec3(0., 1.07, 0.), 0.13, 0.10, 0.10, 8); } Culture::Tazgar => { b.col(0x5b3a26).cyl(vec3(0., 1.02, 0.), 0.16, 0.15, 0.08, 8).col(trim).cyl(vec3(0., 1.10, 0.), 0.12, 0.02, 0.16, 7); } Culture::Yrven => { b.col(0x55703c).lathe(vec3(-0.03, 0.93, 0.), 7, &[(0.17, -0.10), (0.16, 0.10), (0.05, 0.24), (0.0, 0.28)], true); } Culture::Skarn if !female => { b.col(hair).mat(mat::HAIR).block(vec3(0.10, 0.70, 0.0), vec3(0.09, 0.22, 0.17), vec2(1.1, 1.1)); } _ => {} }
            }
            let hand = vec3(0.05, 0.42, -0.225);
            let grip = |b: &mut Builder, bn: u8| { b.bone(bn, hand); };
            grip(b, bone::AXE); b.col(PALEWOOD).beam(hand - Vec3::Y * 0.10, hand + vec3(0.0, 0.42, 0.0), 0.035).col(0xaab0b5).mat(mat::METAL).block(hand + vec3(0.07, 0.30, 0.0), vec3(0.15, 0.12, 0.03), vec2(0.5, 1.0));
            grip(b, bone::HOE); b.col(PALEWOOD).beam(hand - Vec3::Y * 0.22, hand + vec3(0.0, 0.58, 0.0), 0.03).col(0x8f959a).mat(mat::METAL).boxy(hand + vec3(0.08, 0.54, 0.0), vec3(0.17, 0.03, 0.10));
            grip(b, bone::HAMMER); b.col(PALEWOOD).beam(hand - Vec3::Y * 0.05, hand + vec3(0.0, 0.32, 0.0), 0.035).col(0x6d7278).mat(mat::METAL).boxy(hand + vec3(0.0, 0.28, 0.0), vec3(0.18, 0.10, 0.10));
            grip(b, bone::BLADE); if e == 0 || c == Culture::Tazgar || e == 3 { b.col(PALEWOOD).beam(hand - Vec3::Y * 0.35, hand + vec3(0.0, 0.95, 0.0), 0.03).col(0xc2c8cc).mat(mat::METAL).block(hand + vec3(0.0, 0.95, 0.0), vec3(0.05, 0.18, 0.05), vec2(0.1, 0.1)); } else { b.col(DARKWOOD).boxy(hand - Vec3::Y * 0.05, vec3(0.04, 0.12, 0.04)).col(0xc2c8cc).mat(mat::METAL).boxy(hand + vec3(0.0, 0.06, 0.0), vec3(0.05, 0.03, 0.15)).block(hand + vec3(0.0, 0.08, 0.0), vec3(0.035, 0.52, 0.065), vec2(0.6, 0.4)); }
            grip(b, bone::BOW); b.col(DARKWOOD).beam(hand + vec3(0.06, 0.05, 0.0), hand + vec3(0.02, 0.38, 0.0), 0.03).beam(hand + vec3(0.06, 0.05, 0.0), hand + vec3(0.02, -0.28, 0.0), 0.03).col(0xe8e2d0).beam(hand + vec3(0.02, 0.38, 0.0), hand + vec3(0.02, -0.28, 0.0), 0.008);
            grip(b, bone::GUN); b.col(0x5a3a24).beam(hand + vec3(-0.10, 0.02, 0.0), hand + vec3(0.18, 0.10, 0.0), 0.05).col(0x3c4046).mat(mat::METAL).beam(hand + vec3(0.12, 0.10, 0.0), hand + vec3(0.72, 0.17, 0.0), 0.028);
            grip(b, bone::ROD); b.col(PALEWOOD).beam(hand, hand + vec3(0.95, 0.62, 0.0), 0.022).col(0xe8e8e8).beam(hand + vec3(0.95, 0.62, 0.0), hand + vec3(1.15, -0.36, 0.0), 0.006);
            grip(b, bone::SACK); b.col(0xb99a66).blob(vec3(-0.20, 0.66, 0.0), vec3(0.15, 0.20, 0.17), 4, 7, 0.15);
            grip(b, bone::STAFF); b.col(DARKWOOD).beam(hand - Vec3::Y * 0.40, hand + vec3(0.0, 0.85, 0.0), 0.035).col(0xe0b64e).mat(mat::METAL).blob(hand + vec3(0.0, 0.92, 0.0), Vec3::splat(0.07), 4, 6, 0.0);
            if fighter && e < 3 { b.bone(bone::ARM_L, vec3(0.0, 0.79, 0.20)).col(BANNER).mat(mat::BANNER); let r = if c == Culture::Tazgar || c == Culture::Yrven { 0.17 } else { 0.21 }; b.with(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_z(-FRAC_PI_2), vec3(0.08, 0.58, 0.27)), |b| { b.cyl(Vec3::ZERO, r, r * 0.92, 0.03, if c == Culture::Skarn { 4 } else { 9 }); if !simple { b.col(0xc9a24a).mat(mat::METAL).dome(Vec3::Y * 0.03, r * 0.35, 0.05, 6); } }); }
        });
    })
}
/// Minimal figure for the middle distance.
pub fn person_far(c: Culture, fighter: bool) -> Mesh {
    mesh(|b| {
        let (cloth, legs, hat) = match c { Culture::Halmar => (0x9c7f5c, 0x5a4634, 0xb49a5e), Culture::Tazgar => (0x9c6640, 0x6b4a30, 0x5b3a26), Culture::Yrven => (0x68794f, 0x4c4a34, 0x8a744c), Culture::Skarn => (0x645f69, 0x45403f, 0x6e4530) };
        b.col(legs).block(vec3(0., 0., 0.), vec3(0.085, 0.17, 0.125), vec2(0.95, 0.85));
        if fighter { b.col(BANNER).mat(mat::BANNER); } else { b.col(cloth).mat(mat::CLOTH); }
        b.block(vec3(0., 0.16, 0.), vec3(0.090, 0.18, 0.155), vec2(0.78, 0.70));
        b.col(0xd0a680).mat(mat::SKIN).lathe(vec3(0., 0.33, 0.), 6, &[(0.030, 0.0), (0.050, 0.03), (0.050, 0.07)], true);
        if fighter { b.col(0x8d9298).mat(mat::METAL); } else { b.col(hat).mat(mat::PLAIN); }
        b.lathe(vec3(0., 0.385, 0.), 6, &[(0.060, 0.0), (0.046, 0.035), (0.0, 0.065)], true);
    })
}

// ---- animals -----------------------------------------------------------------------------------------------

/// Colour of the coat of an animal. No herd looks as if all of it had come out of one mould.
pub fn coat(k: Beast, seed: u32) -> [u8; 3] {
    let all: &[u32] = match k {
        Beast::Horse => &[0x7a4f30, 0x8a5a34, 0x5a3a26, 0x9c6236, 0x33281f, 0xb3aa9c, 0xddd4c4, 0xa98a5c],
        Beast::Cattle => &[0x8d5a3a, 0x7b4b30, 0x3d312a, 0xc4b295, 0xa36f42],
        Beast::Sheep => &[0xe6dfcf, 0xded5c2, 0xece7da, 0xe6dfcf, 0xd8ccb4, 0xe6dfcf, 0x5e5046],
        Beast::Goat => &[0xc9bda6, 0xb09c7c, 0x8c7558, 0xdad2c2],
        Beast::Deer => &[0x9a6b3f, 0x8d5f37, 0xa87a4a],
        Beast::Bison => &[0x74543a, 0x674830, 0x826044],
        Beast::Boar => &[0x5c4a3e, 0x4f3f34, 0x6e5848],
        Beast::Wolf => &[0x7f7c78, 0x8e8678, 0x64615f, 0xa39a8b],
        Beast::Bear => &[0x553c2a, 0x463223, 0x6b4e36],
    };
    let c = all[(seed as usize >> 3) % all.len()];
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// An animal; `simple` as with people. The neck grows out of the chest and narrows towards a long head: that outline, more
/// than anything else, tells from afar what it is.
pub fn beast(k: Beast, simple: bool) -> Mesh {
    // length, height at the shoulder, girth, thickness of a hoof and of a thigh, colour of belly or mane
    let (l, h, g, hoof, thigh, second): (f32, f32, f32, f32, f32, u32) = match k {
        Beast::Deer => (0.46, 0.44, 0.15, 0.032, 0.080, 0xe2d2b4), Beast::Bison => (0.64, 0.50, 0.27, 0.056, 0.115, 0x452f20), Beast::Goat => (0.36, 0.32, 0.14, 0.038, 0.080, 0x8d7f6a),
        Beast::Boar => (0.42, 0.28, 0.17, 0.038, 0.090, 0x33281f), Beast::Wolf => (0.42, 0.30, 0.12, 0.036, 0.078, 0xb8b2a8), Beast::Bear => (0.60, 0.42, 0.25, 0.085, 0.140, 0x3a281c),
        Beast::Sheep => (0.36, 0.28, 0.18, 0.040, 0.060, 0x3b332c), Beast::Cattle => (0.58, 0.44, 0.22, 0.052, 0.110, 0xe6d9c4), Beast::Horse => (0.56, 0.50, 0.17, 0.042, 0.105, 0x2b1d14),
    };
    // where the neck ends, seen from the chest; its thickness there and here; the muzzle, seen from the end of the neck; thickness of the head
    let (neck, n0r, n1r, nose, head): (Vec3, f32, f32, Vec3, f32) = match k {
        Beast::Deer => (vec3(0.10, 0.17, 0.0), 0.062, 0.036, vec3(0.12, -0.045, 0.0), 0.042), Beast::Horse => (vec3(0.15, 0.20, 0.0), 0.100, 0.054, vec3(0.15, -0.115, 0.0), 0.054),
        Beast::Bison => (vec3(0.15, -0.05, 0.0), 0.165, 0.110, vec3(0.055, -0.085, 0.0), 0.092), Beast::Cattle => (vec3(0.14, 0.05, 0.0), 0.105, 0.072, vec3(0.13, -0.075, 0.0), 0.066),
        Beast::Goat => (vec3(0.08, 0.11, 0.0), 0.055, 0.036, vec3(0.09, -0.040, 0.0), 0.040), Beast::Sheep => (vec3(0.07, 0.05, 0.0), 0.070, 0.045, vec3(0.09, -0.055, 0.0), 0.044),
        Beast::Boar => (vec3(0.08, -0.02, 0.0), 0.125, 0.085, vec3(0.15, -0.070, 0.0), 0.074), Beast::Wolf => (vec3(0.10, 0.07, 0.0), 0.070, 0.048, vec3(0.12, -0.030, 0.0), 0.048),
        Beast::Bear => (vec3(0.12, 0.03, 0.0), 0.150, 0.100, vec3(0.14, -0.045, 0.0), 0.088),
    };
    // The coat takes the colour of the single animal, see `coat`.
    let (coat, second) = ((BANNER, mat::BANNER), (second, mat::PLAIN));
    mesh_for(simple, |b| {
        let leg = h * 0.62;
        let dark = 0x2a211b;
        let back = l * if matches!(k, Beast::Bison | Beast::Bear) { 0.29 } else { 0.35 };
        for (x, z, bn) in [(l * 0.34, 1.0f32, bone::FORE_L), (l * 0.34, -1.0, bone::FORE_R), (-back, 1.0, bone::HIND_L), (-back, -1.0, bone::HIND_R)] {
            let (t, z0) = (thigh * if x < 0.0 { 0.66 } else { 0.55 }, z * g * 0.46);
            // A leg bends in the middle: forwards a little at the knee, and far back at the hock.
            let (foot, joint, top) = (vec3(x, 0.0, z0), vec3(x + if x < 0.0 { -0.115 * leg } else { 0.03 * leg }, leg * 0.50, z0), vec3(x + if x < 0.0 { 0.12 * leg } else { -0.03 * leg }, leg + g * 0.60, z0 * 0.66));
            b.bone(bn, vec3(x, leg + g * 0.25, z0)).col(if k == Beast::Sheep { second } else { coat }).pipe(foot, joint, hoof * 0.50, hoof * 0.48, 0.92, 5).pipe(joint, top, hoof * 0.56, t, 0.78, 5);
            if matches!(k, Beast::Horse | Beast::Deer | Beast::Cattle | Beast::Goat) && !simple { b.col(dark).block(vec3(x, -0.002, z * g * 0.46), vec3(hoof * 1.18, 0.035, hoof * 1.18), vec2(0.96, 0.96)); }
        }
        b.rest().col(coat);
        match k {
            // Wool hides every shape.
            Beast::Sheep => { b.blob(vec3(0.0, leg + g * 0.62, 0.0), vec3(l * 0.55, g * 0.80, g * 0.74), 6, 9, 0.16); }
            // The mass of a bison sits over its shoulders, a boar and a bear are round.
            Beast::Bison => { b.blob(vec3(-l * 0.10, leg + g * 0.58, 0.0), vec3(l * 0.46, g * 0.68, g * 0.60), 6, 9, 0.04).col(second).blob(vec3(l * 0.20, leg + g * 0.86, 0.0), vec3(l * 0.33, g * 0.92, g * 0.68), 6, 9, 0.12); }
            Beast::Boar | Beast::Bear => { b.blob(vec3(0.0, leg + g * 0.62, 0.0), vec3(l * 0.55, g * 0.80, g * 0.72), 6, 9, 0.05); }
            // Others have a chest, a slimmer belly and a rump.
            _ => { b.limb(vec3(-l * 0.30, leg + g * 0.72, 0.0), vec3(l * 0.28, leg + g * 0.70, 0.0), g * 0.67, g * 0.69, 0.84, 8).blob(vec3(-l * 0.32, leg + g * 0.70, 0.0), vec3(l * 0.21, g * 0.70, g * 0.60), 5, 8, 0.0).blob(vec3(l * 0.28, leg + g * 0.66, 0.0), vec3(l * 0.20, g * 0.74, g * 0.60), 5, 8, 0.0); }
        }
        // Markings: a pale belly and rump, a patch, bristles.
        match k {
            Beast::Deer => { b.col(second).blob(vec3(-l * 0.02, leg + g * 0.34, 0.0), vec3(l * 0.34, g * 0.36, g * 0.44), 4, 7, 0.0).blob(vec3(-l * 0.50, leg + g * 0.80, 0.0), vec3(0.030, 0.055, 0.055), 4, 6, 0.0); }
            Beast::Cattle => { b.col(second).blob(vec3(-0.02, leg + g * 0.36, 0.0), vec3(l * 0.38, g * 0.44, g * 0.50), 4, 7, 0.0).blob(vec3(-l * 0.10, leg + g * 0.74, 0.0), vec3(l * 0.17, g * 0.73, g * 0.63), 5, 8, 0.0); }
            Beast::Boar => { b.col(second).limb(vec3(-l * 0.36, leg + g * 1.10, 0.0), vec3(l * 0.40, leg + g * 1.24, 0.0), 0.030, 0.060, 0.50, 6); }
            Beast::Wolf => { b.col(second).blob(vec3(0.0, leg + g * 0.36, 0.0), vec3(l * 0.36, g * 0.40, g * 0.42), 4, 7, 0.0); }
            _ => {}
        }
        let rump = vec3(-l * 0.50, leg + g * 0.92, 0.0);
        match k {
            Beast::Horse => { b.col(second).limb(rump, rump + vec3(-0.075, -0.09, 0.0), 0.026, 0.040, 0.8, 5).limb(rump + vec3(-0.075, -0.09, 0.0), rump + vec3(-0.090, -leg * 0.80, 0.0), 0.040, 0.014, 0.8, 5); }
            Beast::Wolf => { b.col(coat).limb(rump, rump + vec3(-0.17, -0.10, 0.0), 0.024, 0.034, 0.9, 5); }
            Beast::Cattle | Beast::Bison => { b.col(coat).beam(rump, rump + vec3(-0.05, -leg * 0.62, 0.0), 0.018).col(second).limb(rump + vec3(-0.05, -leg * 0.58, 0.0), rump + vec3(-0.055, -leg * 0.80, 0.0), 0.022, 0.012, 1.0, 5); }
            Beast::Boar => { b.col(second).beam(rump, rump + vec3(-0.05, -0.07, 0.0), 0.014); }
            _ => { b.col(if k == Beast::Deer { second } else { coat }).limb(rump, rump + vec3(-0.045, -0.02, 0.0), 0.024, 0.016, 0.9, 5); }
        }
        let (coat, face) = (if k == Beast::Bison { second } else { coat }, if matches!(k, Beast::Sheep | Beast::Bison) { second } else { coat });
        b.bone(bone::NECK, vec3(l * 0.38, leg + g * 0.75, 0.0));
        let n0 = vec3(l * 0.34, leg + g * 0.82, 0.0);
        let n1 = n0 + neck;
        b.col(coat).limb(n0, n1, n0r, n1r, 0.72, 8);
        // The mane of a horse stands on the crest of its neck.
        if k == Beast::Horse { let up = vec3(-neck.y, neck.x, 0.0).normalize(); b.col(second).limb(n0 + up * n0r * 0.70 - neck * 0.05, n1 + up * n1r * 0.95, 0.052, 0.040, 0.36, 6).limb(n1 + up * 0.050, n1 + nose * 0.38 + up * 0.030, 0.030, 0.012, 0.6, 5); }
        b.col(face).limb(n1, n1 + nose, head, head * if k == Beast::Bison { 0.80 } else { 0.58 }, 0.80, 7).blob(n1, Vec3::new(head * 1.02, head * 1.04, head * 0.86), 4, 7, 0.0);
        let tip = n1 + nose;
        b.col(dark).blob(tip + nose * 0.06, vec3(head * 0.42, head * 0.44, head * 0.44), 4, 6, 0.0);
        if k == Beast::Bison { b.col(0x2c1d14).limb(n1 + vec3(-0.01, -0.07, 0.0), n1 + vec3(-0.01, -0.21, 0.0), 0.055, 0.016, 0.8, 5).blob(n1 + vec3(-0.035, head * 0.75, 0.0), vec3(0.075, 0.060, 0.080), 4, 7, 0.2); }
        let top = n1 + vec3(0.0, head * 0.80, 0.0);
        for s in [1.0f32, -1.0] {
            // Ears of those that listen for danger stand up, the others hang to the side.
            let (from, ear) = (top + vec3(-head * 0.20, -head * 0.10, s * head * 0.45), match k { Beast::Horse | Beast::Wolf => vec3(0.0, 0.055, s * 0.012), Beast::Deer => vec3(-0.012, 0.050, s * 0.050), Beast::Bear => vec3(0.0, 0.030, s * 0.022), Beast::Boar => vec3(-0.01, 0.050, s * 0.022), _ => vec3(-0.01, 0.004, s * 0.060) });
            b.col(face).limb(from, from + ear, if k == Beast::Bear { 0.026 } else { 0.019 }, 0.006, 0.8, 4);
            match k {
                Beast::Deer => { let p = top + vec3(-0.004, 0.0, s * 0.018); let (m, e) = (p + vec3(-0.075, 0.115, s * 0.080), p + vec3(-0.030, 0.235, s * 0.110)); b.col(0xb59a70).beam(p, m, 0.019).beam(m, e, 0.016).beam(p + vec3(-0.02, 0.035, s * 0.024), p + vec3(0.075, 0.105, s * 0.050), 0.014).beam(m, m + vec3(0.075, 0.070, s * 0.010), 0.013); }
                Beast::Bison | Beast::Cattle => { let p = top + vec3(-0.01, -head * 0.25, s * head * 0.55); let m = p + vec3(0.015, 0.020, s * 0.070); b.col(0xd8cdb4).beam(p, m, 0.026).beam(m, m + vec3(0.020, 0.065, s * 0.004), 0.018); }
                Beast::Goat => { let p = top + vec3(-0.005, -0.004, s * 0.018); let m = p + vec3(-0.055, 0.105, s * 0.018); b.col(0x6d6252).beam(p, m, 0.024).beam(m, m + vec3(-0.080, 0.000, s * 0.022), 0.017); }
                Beast::Boar => { b.col(0xe8dfc8).beam(tip + vec3(-0.03, -0.012, s * 0.030), tip + vec3(-0.012, 0.040, s * 0.044), 0.015); }
                _ => {}
            }
        }
        if k == Beast::Goat { b.col(second).limb(tip + vec3(-0.045, -0.02, 0.0), tip + vec3(-0.055, -0.085, 0.0), 0.018, 0.004, 0.7, 4); }
    })
}

// ---- plants ------------------------------------------------------------------------------------------------

pub fn tree(t: Tree, v: u32, far: bool) -> Mesh {
    mesh(|b| {
        b.seed(v * 7919 + t as u32 * 101 + 3);
        b.grown = true;
        let (rings, n) = if far { (3, 5) } else { (5, 8) };
        let trunk = |b: &mut Builder, r: f32, h: f32, col: u32| { b.col(col).lathe(Vec3::ZERO, if far { 3 } else { 6 }, &[(r * 1.5, 0.0), (r, h * 0.25), (r * 0.7, h)], true); };
        match t {
            Tree::Pine => {
                trunk(b, 0.05, 0.5, 0x5b432c);
                let tiers = if far { 2 } else { 4 };
                for i in 0..tiers { let f = i as f32 / tiers as f32; let r = 0.46 * (1.0 - f * 0.78); let y = 0.26 + f * 1.22; let hh = 1.55 / tiers as f32 * 1.35; b.col([0x3f5f38, 0x446540, 0x4a6d42, 0x527748][i % 4]).mat(mat::NEEDLE).lathe(Vec3::Y * y, if far { 5 } else { 8 }, &[(r * 0.35, 0.02), (r, -0.03), (r * 0.45, hh * 0.52), (0.0, hh)], true); }
            }
            Tree::Oak | Tree::Birch => {
                let birch = t == Tree::Birch;
                trunk(b, if birch { 0.04 } else { 0.065 }, 0.75, if birch { 0xd9d4c6 } else { 0x5f4830 });
                let col = if birch { 0x86a04a } else { [0x5f7f36, 0x688a3c, 0x587733][v as usize % 3] };
                if far { b.col(col).mat(mat::LEAF).blob(vec3(0.0, 1.0, 0.0), if birch { vec3(0.34, 0.60, 0.34) } else { vec3(0.55, 0.52, 0.55) }, rings, n, 0.2); return; }
                // The crown is made of a few lumps: middle and size.
                let crown: Vec<(Vec3, Vec3)> = if birch {
                    vec![(vec3(0.0, 1.12, 0.0), vec3(0.32, 0.55, 0.32)), (vec3(0.12, 0.82, 0.10), vec3(0.24, 0.32, 0.24)), (vec3(-0.12, 0.90, -0.08), vec3(0.22, 0.30, 0.22))]
                } else {
                    (0..5).map(|i| { let a = i as f32 * 2.4 + v as f32; let (r, s) = if i == 0 { (0.0, 0.46) } else { (0.27, 0.32) }; (vec3(a.cos() * r, if i == 0 { 1.18 } else { 0.92 + (i % 3) as f32 * 0.09 }, a.sin() * r), vec3(s, s * 0.80, s)) }).collect()
                };
                // Branches carry it and stay when the leaves are gone. Each ends inside a lump, so that none sticks out of the leaves.
                let bark = if birch { 0x8a8274 } else { 0x5f4a35 };
                let limbs = if birch { 10 } else { 11 };
                for i in 0..limbs {
                    let (c, r) = crown[if i < crown.len() * 2 - 2 { 1 + i % (crown.len() - 1) } else { 0 }];
                    let r = r * 0.80;
                    let within = |p: Vec3| { let d = (p - c) / r; let l = d.length(); if l > 1.0 { c + (p - c) / l } else { p } };
                    let (a, f) = (i as f32 * 2.4 + v as f32 * 0.7, i as f32 / limbs as f32);
                    let from = Vec3::Y * (0.46 + f * 0.40);
                    let q = within(c + vec3(a.cos() * r.x * 0.62, r.y * (f - 0.35) * 0.9, a.sin() * r.z * 0.62));
                    b.col(bark).beam(from, q, 0.030);
                    for (turn, up, l, w) in [(0.7f32, 0.22, 0.17f32, 0.017), (-0.8, 0.13, 0.19, 0.015)] {
                        b.beam(q, within(q + vec3((a + turn).cos() * l, up, (a + turn).sin() * l)), w);
                    }
                }
                for (i, (c, r)) in crown.into_iter().enumerate() { b.col(col).mat(mat::LEAF); if birch && i > 0 { b.blob(c, r, 4, 7, 0.25); } else { b.blob(c, r, rings, n, 0.24); } }
            }
            Tree::Palm => { for i in 0..4 { let f = i as f32 * 0.25; b.col(0x8a6c48).beam(vec3(f * f * 0.28, f * 1.15, 0.0), vec3((f + 0.25).powi(2) * 0.28, (f + 0.25) * 1.15, 0.0), 0.085 - f * 0.03); } let top = vec3(0.28, 1.15, 0.0); let k = if far { 5 } else { 9 }; for i in 0..k { let a = i as f32 / k as f32 * TAU + v as f32; let d = vec3(a.cos(), 0.0, a.sin()); let s = vec3(-a.sin(), 0.0, a.cos()) * 0.09; let (m, e) = (top + d * 0.30 + Vec3::Y * 0.12, top + d * 0.58 - Vec3::Y * 0.12); b.col(if i % 2 == 0 { 0x6d8f3c } else { 0x5e8034 }).mat(mat::NEEDLE).tri(top, m + s, m - s).tri(top, m - s, m + s).tri(m + s, e, m - s).tri(m - s, e, m + s); } }
            Tree::Acacia => { trunk(b, 0.05, 0.75, 0x6d5238); for i in 0..3 { let a = i as f32 * 2.1 + v as f32; b.col(0x6d5238).beam(vec3(0., 0.55, 0.), vec3(a.cos() * 0.30, 0.96, a.sin() * 0.30), 0.04); } b.col(0x7f8f42).mat(mat::EVER).blob(vec3(0.0, 1.04, 0.0), vec3(0.66, 0.17, 0.66), if far { 3 } else { 4 }, if far { 6 } else { 9 }, 0.22); if !far { b.col(0x879848).mat(mat::EVER).blob(vec3(0.12, 1.18, 0.05), vec3(0.42, 0.13, 0.40), 4, 8, 0.22); } }
            Tree::Jungle => { trunk(b, 0.07, 1.15, 0x66503a); let k = if far { 1 } else { 4 }; for i in 0..k { let a = i as f32 * 2.0 + v as f32; let r = if i == 0 { 0.0 } else { 0.30 }; b.col([0x3f7434, 0x47803a, 0x386a30, 0x528a3e][i % 4]).mat(mat::EVER).blob(vec3(a.cos() * r, 1.42 - (i % 2) as f32 * 0.22, a.sin() * r), vec3(0.46, 0.36, 0.46) * if i == 0 { 1.15 } else { 0.85 }, rings, n, 0.26); } }
            Tree::Willow => {
                trunk(b, 0.07, 0.72, 0x5d4a33);
                let side = |a: f32| (vec3(a.cos(), 0.0, a.sin()), vec3(-a.sin(), 0.0, a.cos()));
                // Rods hang down all round, each to a height of its own, and close up into a curtain.
                let k = if far { 7 } else { 19 };
                let rod = |i: usize| { let r = hash01(i as i32, v as i32, 77); let (a, out) = ((i as f32 + 0.5 * r) / k as f32 * TAU, 0.49 + 0.05 * (i % 3) as f32); let d = side(a); (d.0, d.1, out, 0.26 + 0.34 * r) };
                if !far { for i in 0..7 { let d = side(i as f32 * 0.9 + v as f32).0; let q = d * 0.32 + Vec3::Y * 1.08; b.col(0x5d4a33).beam(vec3(0.0, 0.62, 0.0), q, 0.030); }
                    // Many thin ones in soft arcs: a few thick ones with one bend look like the wires of an umbrella.
                    for i in 0..k * 2 {
                        let r = hash01(i as i32, v as i32, 78);
                        let (d, _, out, low) = rod(i / 2);
                        let d = (d + side(i as f32 * 2.7).0 * 0.16 * r).normalize();
                        let out = out * (0.72 + 0.28 * r);
                        let (from, top, turn, end) = (d * 0.16 + Vec3::Y * (0.98 + 0.12 * r), d * (out * 0.72) + Vec3::Y * (1.13 + 0.06 * r), d * out + Vec3::Y * (0.90 + 0.05 * r), d * (out + 0.02) + Vec3::Y * (low + 0.10 * r));
                        b.col(if i % 3 == 0 { 0x8a7a44 } else { 0x6d6238 }).beam(from, top, 0.010).beam(top, turn, 0.0075).beam(turn, end, 0.0055);
                    } }
                b.col(0x7f9a48).mat(mat::LEAF).blob(vec3(0.0, 1.02, 0.0), vec3(0.52, 0.37, 0.52), rings, n, 0.18);
                for i in 0..k {
                    let (d, s, out, low) = rod(i);
                    let wide = if far { 0.24 } else { 0.088 };
                    let (t, m, e) = (d * 0.40 + Vec3::Y * 1.12, d * out + Vec3::Y * 0.80, d * (out + 0.015) + Vec3::Y * low);
                    let (s0, s1, s2) = (s * wide, s * wide * 0.92, s * wide * 0.42);
                    b.col([0x86a24c, 0x769040, 0x7f9a46][i % 3]).mat(mat::LEAF).quad(m + s1, m - s1, t - s0, t + s0).quad(m - s1, m + s1, t + s0, t - s0).quad(e + s2, e - s2, m - s1, m + s1).quad(e - s2, e + s2, m + s1, m - s1);
                }
            }
            Tree::Cactus => { b.col(0x5f8a4c).mat(mat::PLAIN).lathe(Vec3::ZERO, 7, &[(0.085, 0.0), (0.095, 0.55), (0.06, 0.70), (0.0, 0.74)], true); if !far { for s in [1.0f32, -1.0] { let y = 0.32 + (v % 3) as f32 * 0.05 * s; b.beam(vec3(0., y, 0.), vec3(0., y, s * 0.19), 0.075).lathe(vec3(0., y - 0.02, s * 0.20), 6, &[(0.05, 0.0), (0.05, 0.22), (0.0, 0.28)], true); } } }
            Tree::Dead | Tree::None => { trunk(b, 0.05, 0.85, 0x4b4038); let k = if far { 2 } else { 5 }; for i in 0..k { let a = i as f32 * 2.2 + v as f32; let y = 0.36 + i as f32 * 0.10; b.col(0x4b4038).beam(vec3(0., y, 0.), vec3(a.cos() * 0.30, y + 0.24, a.sin() * 0.30), 0.032); } }
        }
    })
}

/// Small things scattered on the ground, only seen up close.
pub fn tuft(k: u32) -> Mesh {
    mesh(|b| match k {
        0 | 1 => { for i in 0..7 { let a = i as f32 * 0.9 + k as f32; let (d, s) = (vec3(a.cos(), 0.0, a.sin()), vec3(-a.sin(), 0.0, a.cos()) * 0.022); let h = 0.12 + (i % 3) as f32 * 0.035; let (p, t) = (d * 0.03, d * (0.08 + (i % 2) as f32 * 0.04) + Vec3::Y * h); b.col(0x7f9a48).mat(mat::LEAF).tri(p - s, p + s, t).tri(p + s, p - s, t); } }
        2 => { b.col(0x8f887c).blob(vec3(0., 0.03, 0.), vec3(0.10, 0.07, 0.08), 3, 6, 0.35).col(0x9b9487).blob(vec3(0.12, 0.02, 0.05), vec3(0.05, 0.04, 0.05), 3, 5, 0.3); }
        3 => { for i in 0..4 { let a = i as f32 * 1.6; let p = vec3(a.cos() * 0.07, 0.0, a.sin() * 0.07); b.col(0x6d8f3f).mat(mat::NEEDLE).beam(p, p + Vec3::Y * 0.10, 0.010).col([0xe6d96a, 0xd97a9a, 0xe8e4d8, 0x9a86d0][i]).mat(mat::PLAIN).blob(p + Vec3::Y * 0.11, vec3(0.025, 0.018, 0.025), 3, 5, 0.0); } }
        _ => { b.col(0x5f7a3a).mat(mat::LEAF).blob(vec3(0., 0.09, 0.), vec3(0.17, 0.13, 0.16), 4, 6, 0.35); }
    })
}

// ---- vehicles and signs ------------------------------------------------------------------------------------

pub fn boat() -> Mesh {
    mesh(|b| {
        hull(b, 0.62, 0.24, 0.13, 0x7a5636);
        b.col(PALEWOOD).boxy(vec3(-0.08, 0.10, 0.0), vec3(0.08, 0.02, 0.22)).col(DARKWOOD).beam(vec3(0.06, 0.05, 0.0), vec3(0.06, 0.62, 0.0), 0.028);
        b.col(0xe9dfc8).tri(vec3(0.05, 0.60, 0.0), vec3(0.05, 0.16, 0.0), vec3(-0.26, 0.18, 0.04)).tri(vec3(0.05, 0.60, 0.0), vec3(-0.26, 0.18, 0.04), vec3(0.05, 0.16, 0.0));
    })
}
pub(super) fn hull(b: &mut Builder, l: f32, w: f32, h: f32, col: u32) {
    let (x, z) = (l * 0.5, w * 0.5);
    let deck = |i: usize| -> (f32, f32) { [(-1.0, 0.72), (-0.5, 1.0), (0.2, 1.0), (0.65, 0.72), (1.0, 0.0)][i] };
    for i in 0..4 { let (a, c) = (deck(i), deck(i + 1)); for s in [1.0f32, -1.0] {
        let top = |d: (f32, f32)| vec3(d.0 * x, h * (0.9 + d.0.abs() * 0.35), s * d.1 * z); let low = |d: (f32, f32)| vec3(d.0 * x * 0.86, -h * 0.55, s * d.1 * z * 0.45);
        if s > 0.0 { b.col(col).quad(low(a), low(c), top(c), top(a)).quad(top(a), top(c), low(c), low(a)); } else { b.col(col).quad(low(c), low(a), top(a), top(c)).quad(top(c), top(a), low(a), low(c)); }
        let y = h * 0.55; let d = |q: (f32, f32)| vec3(q.0 * x * 0.95, y, s * q.1 * z * 0.92); if s > 0.0 { b.col(0x9a744a).quad(vec3(a.0 * x * 0.95, y, 0.0), d(a), d(c), vec3(c.0 * x * 0.95, y, 0.0)); } else { b.col(0x9a744a).quad(d(a), vec3(a.0 * x * 0.95, y, 0.0), vec3(c.0 * x * 0.95, y, 0.0), d(c)); }
    } }
    let (a, y0, y1) = (deck(0), -h * 0.55, h * 1.25);
    b.col(col).quad(vec3(-x * 0.86, y0, -a.1 * z * 0.45), vec3(-x * 0.86, y0, a.1 * z * 0.45), vec3(-x, y1, a.1 * z), vec3(-x, y1, -a.1 * z));
}
/// Large ship for armies and colonists; steam replaces sails in the last age.
pub fn ship(e: u8) -> Mesh {
    mesh(|b| {
        let l = 1.7 + e as f32 * 0.12;
        hull(b, l, 0.58, 0.30, if e == 4 { 0x3f444b } else { 0x6d4b2f });
        b.col(WOOD).boxy(vec3(-l * 0.38, 0.18, 0.0), vec3(l * 0.18, 0.22, 0.40));
        if e == 4 { b.col(0xd9d2c0).boxy(vec3(-0.10, 0.17, 0.0), vec3(0.62, 0.24, 0.30)).col(0x2f3136).cyl(vec3(-0.12, 0.40, 0.0), 0.09, 0.08, 0.48, 8).col(BANNER).mat(mat::BANNER).lathe(vec3(-0.12, 0.40, 0.0), 8, &[(0.092, 0.26), (0.088, 0.38)], true); }
        let masts: &[(f32, f32)] = if e >= 3 { &[(0.34, 1.35), (-0.28, 1.15)] } else if e == 2 { &[(0.10, 1.30)] } else { &[(0.05, 1.10)] };
        if e < 4 { for &(x, h) in masts {
            b.col(DARKWOOD).beam(vec3(x, 0.10, 0.0), vec3(x, h + 0.14, 0.0), 0.045);
            // The yards are braced round, so that some sail shows from every side.
            b.with(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_y(0.62), vec3(x, 0.0, 0.0)), |b| {
                let rows = if e >= 3 { 2 } else { 1 };
                for r in 0..rows {
                    let (y0, y1) = (0.34 + r as f32 * (h - 0.34) / rows as f32, 0.30 + (r + 1) as f32 * (h - 0.34) / rows as f32);
                    let w = 0.42 - r as f32 * 0.08;
                    for j in 0..4 {
                        let (a, c) = (-w + j as f32 * w * 0.5, -w + (j + 1) as f32 * w * 0.5);
                        if j % 2 == 0 { b.col(BANNER).mat(mat::BANNER); } else { b.col(0xeee5d0); }
                        let bulge = |z: f32| 0.03 + 0.13 * (1.0 - (z / w).powi(2));
                        let [p, q, u, v] = [vec3(bulge(a), y0, a), vec3(bulge(c), y0, c), vec3(0.03, y1, c), vec3(0.03, y1, a)];
                        b.quad(p, q, u, v).quad(q, p, v, u);
                    }
                    b.col(DARKWOOD).beam(vec3(0.02, y1, -w * 1.05), vec3(0.02, y1, w * 1.05), 0.03);
                }
            });
        } }
        banner(b, vec3(-l * 0.44, 0.30, 0.0), 0.55, 0.20);
    })
}
pub fn cart() -> Mesh {
    mesh(|b| {
        b.col(WOOD).block(vec3(0.0, 0.16, 0.0), vec3(0.44, 0.13, 0.26), vec2(1.06, 1.12)).col(0xded2b6).lathe(vec3(0.0, 0.28, 0.0), 8, &[(0.0, 0.17), (0.0, 0.17)], true);
        b.col(0xdfd4ba); for i in 0..4 { let (a, c) = (i as f32 / 4.0 * PI, (i + 1) as f32 / 4.0 * PI); let p = |t: f32, x: f32| vec3(x, 0.28 + t.sin() * 0.17, t.cos() * 0.15); b.quad(p(a, 0.21), p(a, -0.21), p(c, -0.21), p(c, 0.21)); }
        for s in [1.0f32, -1.0] { for x in [0.13f32, -0.13] { b.with(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(FRAC_PI_2), vec3(x, 0.09, s * 0.17)), |b| { b.col(DARKWOOD).cyl(Vec3::ZERO, 0.09, 0.09, 0.03, 9); }); } }
        b.col(WOOD).beam(vec3(0.22, 0.16, 0.06), vec3(0.50, 0.14, 0.03), 0.02).beam(vec3(0.22, 0.16, -0.06), vec3(0.50, 0.14, -0.03), 0.02);
    })
}
pub fn cannon() -> Mesh {
    mesh(|b| {
        for s in [1.0f32, -1.0] { b.with(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_x(FRAC_PI_2), vec3(0.0, 0.12, s * 0.11)), |b| { b.col(DARKWOOD).cyl(Vec3::ZERO, 0.12, 0.12, 0.03, 10); }); }
        b.col(WOOD).beam(vec3(0.0, 0.14, 0.0), vec3(-0.36, 0.03, 0.0), 0.07).col(0x7d6a44).mat(mat::METAL); b.with(glam::Affine3A::from_rotation_translation(glam::Quat::from_rotation_z(-1.35), vec3(-0.10, 0.17, 0.0)), |b| { b.lathe(Vec3::ZERO, 8, &[(0.0, -0.03), (0.075, 0.0), (0.06, 0.20), (0.05, 0.42), (0.062, 0.46), (0.03, 0.46)], true); });
    })
}
/// Standard carried by armies: readable from far away.
pub fn standard() -> Mesh {
    mesh(|b| {
        b.col(DARKWOOD).beam(Vec3::ZERO, Vec3::Y * 1.0, 0.035).col(0xd9b557).mat(mat::METAL).blob(Vec3::Y * 1.02, Vec3::splat(0.035), 3, 6, 0.0);
        b.col(BANNER).mat(mat::BANNER);
        for i in 0..4 { let (a, c) = (i as f32 * 0.14, (i + 1) as f32 * 0.14); let w = |t: f32| (t * 9.0).sin() * 0.03 * (t * 3.0); let e = |t: f32| if t > 0.5 { 0.10 } else { 0.0 }; let p = |t: f32, y: f32| vec3(w(t), y, 0.02 + t); b.quad(p(a, 0.58), p(c, 0.58 + e(c)), p(c, 0.97 - e(c)), p(a, 0.97)).quad(p(c, 0.58 + e(c)), p(a, 0.58), p(a, 0.97), p(c, 0.97 - e(c))); }
    })
}
/// Unit cube and ball used for debris, bombs and meteors.
pub fn cube() -> Mesh { mesh(|b| { b.col(0xffffff).boxy(vec3(0., -0.5, 0.), Vec3::ONE); }) }
pub fn rock() -> Mesh { mesh(|b| { b.seed(5).col(0x5a4a40).blob(Vec3::ZERO, Vec3::ONE, 6, 9, 0.35); }) }
/// A stone in a river, worn round, dark where the water wets it, with a smaller one beside it.
pub fn boulder() -> Mesh {
    mesh(|b| {
        b.seed(9).col(0x5d584f).blob(vec3(0.0, -0.022, 0.0), vec3(0.116, 0.052, 0.092), 5, 11, 0.16).col(0x8d877b).blob(vec3(0.004, -0.004, 0.002), vec3(0.104, 0.074, 0.080), 7, 11, 0.20);
        b.col(0x5d584f).blob(vec3(0.125, -0.022, 0.056), vec3(0.055, 0.036, 0.046), 4, 8, 0.18).col(0x958f83).blob(vec3(0.126, -0.012, 0.056), vec3(0.047, 0.044, 0.040), 5, 8, 0.22);
    })
}
pub fn bomb() -> Mesh { mesh(|b| { b.col(0x4b5240).mat(mat::METAL).lathe(vec3(0., -0.9, 0.), 10, &[(0.0, 0.0), (0.26, 0.14), (0.34, 0.55), (0.26, 1.2), (0.12, 1.6)], true).col(0xc9a63c).lathe(vec3(0., -0.9, 0.), 10, &[(0.345, 0.55), (0.335, 0.70)], true).col(0x3a4033); for i in 0..4 { let a = i as f32 * FRAC_PI_2; b.at(Vec3::Y * 0.45, a, |b| { b.boxy(vec3(0.20, 0.0, 0.0), vec3(0.28, 0.42, 0.03)); }); } }) }
/// Deck of a wooden bridge from one pier to the next, running along x; the long one goes from corner to corner of a cell.
pub fn bridge(long: bool) -> Mesh {
    let (l, n) = if long { (std::f32::consts::SQRT_2, 7) } else { (1.0, 5) };
    let (w, e) = (l / n as f32, l * 0.5 - 0.17);
    mesh(|b| {
        for i in 0..n { b.col(if i % 2 == 0 { 0xa3825a } else { 0x957550 }).boxy(vec3((i as f32 + 0.5) * w - l * 0.5, 0.07, 0.0), vec3(w * 0.9, 0.035, 0.86)); }
        for s in [1.0f32, -1.0] {
            b.col(0x8a6a45).boxy(vec3(0., 0.0, s * 0.32), vec3(l, 0.07, 0.08));
            b.col(0x7a5c3a).beam(vec3(-e, 0.0, s * 0.38), vec3(-e, 0.34, s * 0.38), 0.05).beam(vec3(e, 0.0, s * 0.38), vec3(e, 0.34, s * 0.38), 0.05).beam(vec3(-e - 0.06, 0.32, s * 0.38), vec3(e + 0.06, 0.32, s * 0.38), 0.035);
        }
    })
}
/// What carries the decks: piles in the water and a platform on which they may meet at any angle.
pub fn pier() -> Mesh {
    mesh(|b| {
        b.col(0x7a5c3a);
        for (x, z) in [(0.27f32, 0.27f32), (-0.27, 0.27), (0.27, -0.27), (-0.27, -0.27)] { b.beam(vec3(x * 1.25, -1.3, z * 1.25), vec3(x, 0.05, z), 0.09); }
        // It lies under the planks and only shows where two decks meet at an angle.
        b.col(0x86683f).lathe(vec3(0., 0.05, 0.), 8, &[(0.0, 0.0), (0.44, 0.0), (0.44, 0.036), (0.0, 0.036)], false);
    })
}
pub const VARIANTS: usize = 6;
