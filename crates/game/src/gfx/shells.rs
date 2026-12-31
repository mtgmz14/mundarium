//! Buildings that are not whole: walls rising under their first rafters, and what is left of a house when it has come down
//! or nobody mends it. Both follow the same plan: a floor, walls as thick as they really are, and whatever already or still
//! stands on them. A building under construction is cut off at the height it has reached, and what stands higher is not there yet.
use super::mesh::*;
use super::models::*;
use glam::{Affine3A, Quat, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::model::Kind;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// On its way up or down.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Up, Down }
use Way::*;

pub(super) const CHAR: u32 = 0x2f2823; pub(super) const ASH: u32 = 0x4a4137; pub(super) const HOLE: u32 = 0x2a231c;
const FLOOR: (u32, u8) = (0x94785a, mat::PLANK);

pub(super) fn dim((hex, m): (u32, u8), k: f32) -> (u32, u8) { let f = |s: u32| (((hex >> s & 255) as f32 * k) as u32).min(255) << s; (f(16) | f(8) | f(0), m) }

/// Part of a wall: where it begins and ends along the wall, and how high it is there.
pub(super) type Piece = (f32, f32, f32, f32);
/// Pieces of a wall from `a` towards `c`; seen from outside they run from right to left.
pub(super) fn wall(b: &mut Builder, a: Vec3, c: Vec3, thick: f32, pieces: &[Piece], out: (u32, u8), inn: (u32, u8)) {
    let d = (c - a).normalize_or(Vec3::Z);
    let inward = vec3(-d.z, 0.0, d.x) * thick;
    for &(t0, t1, h0, h1) in pieces {
        if h0.max(h1) < 0.03 || t1 - t0 < 0.01 { continue; }
        let (p, q) = (a + d * t0, a + d * t1);
        let (p1, q1) = (p + Vec3::Y * h0, q + Vec3::Y * h1);
        b.col(out).quad(q, p, p1, q1).col(inn).quad(p + inward, q + inward, q1 + inward, p1 + inward);
        b.col(dim(out, 0.9)).quad(q1 + inward, q1, p1, p1 + inward);
        // An end shows where no neighbour is as high.
        if !pieces.iter().any(|x| (x.1 - t0).abs() < 0.01 && x.3 > h0 - 0.02) { b.quad(p, p + inward, p1 + inward, p1); }
        if !pieces.iter().any(|x| (x.0 - t1).abs() < 0.01 && x.2 > h1 - 0.02) { b.quad(q + inward, q, q1, q1 + inward); }
    }
}
/// A broken wall `l` long between corners `h0` and `h1` high, in `n` pieces: it sags in the middle and has steps.
pub(super) fn broken(b: &mut Builder, l: f32, n: usize, h0: f32, h1: f32, sag: f32) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    let mut last = h0;
    for i in 0..n {
        let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let mut at = |t: f32| (h0 + (h1 - h0) * t) * (1.0 - sag * (t * PI).sin()) * (0.76 + 0.48 * b.rnd());
        let from = if i == 0 { h0 } else { let new = at(t0); if (new * 53.0) as i32 % 5 < 2 { last } else { new } };
        let to = if i + 1 == n { h1 } else { at(t1) };
        out.push((t0 * l, t1 * l, from, to));
        last = to;
    }
    out
}
/// Corners of a house, the front wall first.
pub(super) fn corners(at: Vec3, w: f32, l: f32) -> [Vec3; 4] { let (x, z) = (w * 0.5, l * 0.5); [vec3(x, 0., -z), vec3(x, 0., z), vec3(-x, 0., z), vec3(-x, 0., -z)].map(|p| at + p) }
pub(super) fn round(at: Vec3, r: f32, n: usize) -> Vec<Vec3> { (0..n).map(|i| { let a = (i as f32 - 0.5) / n as f32 * TAU; at + vec3(a.cos(), 0.0, a.sin()) * r }).collect() }

/// Stones, tiles and splinters on the floor.
pub(super) fn rubble(b: &mut Builder, at: Vec3, w: f32, l: f32, n: usize, cols: [(u32, u8); 2]) {
    for i in 0..n {
        let (x, z, s, yaw, flat) = ((b.rnd() - 0.5) * w, (b.rnd() - 0.5) * l, 0.07 + 0.10 * b.rnd(), b.rnd() * PI, 0.45 + 0.5 * b.rnd());
        b.col(cols[i % 2]).at(at + vec3(x, 0.0, z), yaw, |q| { q.block(Vec3::ZERO, vec3(s * 1.5, s * flat, s), vec2(0.82, 0.74)); });
    }
}
pub(super) fn heap(b: &mut Builder, at: Vec3, r: Vec3, col: (u32, u8)) { b.col(col).blob(at, r, 3, 7, 0.5); }
/// Slab of a roof that has come down in one piece, leaning from `a` to `c`.
pub(super) fn slab(b: &mut Builder, a: Vec3, c: Vec3, wide: f32, col: (u32, u8)) {
    let d = c - a;
    let l = d.length();
    let flat = vec3(-d.z, 0.0, d.x).normalize_or(Vec3::Z);
    let up = flat.cross(d / l);
    b.col(col).with(Affine3A::from_mat3_translation(glam::Mat3::from_cols(up, d / l, -flat), a), |q| { q.boxy(Vec3::ZERO, vec3(0.05, l, wide)); });
}
/// A shaft with a broken top.
fn stump(b: &mut Builder, at: Vec3, w: f32, h: f32, col: (u32, u8)) {
    b.col(col).boxy(at, vec3(w, h * 0.82, w)).col(dim(col, 0.92)).boxy(at + vec3(w * 0.14, h * 0.82, -w * 0.10), vec3(w * 0.70, h * 0.18, w * 0.78));
}
/// Dark opening on both sides of a wall.
fn hole(b: &mut Builder, c: Vec3, yaw: f32, w: f32, h: f32, thick: f32) {
    let d = vec3(yaw.cos(), 0.0, yaw.sin());
    b.col(HOLE).pane(c + d * 0.012, yaw, w, h).pane(c - d * (thick + 0.012), yaw + PI, w, h);
}

/// Measures of a body in the manner of `models::body`.
#[derive(Clone, Copy)]
struct Body { at: Vec3, w: f32, l: f32, h: f32, grand: bool, v: u32 }

fn body(b: &mut Builder, c: Culture, e: u8, q: Body, way: Way) {
    match c {
        Culture::Tazgar if e < 2 => tent(b, c, e, q, way),
        Culture::Yrven if e == 0 => lodge(b, q, way),
        Culture::Yrven => rotunda(b, e, q, way),
        _ => walls(b, c, e, q, way),
    }
}
/// A house of four walls.
fn walls(b: &mut Builder, c: Culture, e: u8, q: Body, way: Way) {
    let k = painted(c, e, q.v);
    let Body { at, w, l, v, grand, .. } = q;
    let h = wall_height(c, e, q.h);
    let (thick, base) = match c { Culture::Skarn => (0.13, 0.12), Culture::Tazgar => (0.10, 0.09), _ => (0.09, if e >= 1 { 0.10 } else { 0.03 }) };
    let timber = c == Culture::Halmar && e < 2;
    let foot = match c { Culture::Halmar => (if e < 2 { 0x857a68 } else { 0x9b9384 }, mat::PLAIN), _ => k.wall2 };
    b.col(foot).boxy(at, vec3(w + 0.07, base, l + 0.07));
    let up = at + Vec3::Y * base;
    let h = h - base;
    let p = corners(up, w, l);
    let lens = [l, w, l, w];
    let door = if l > 1.7 || c != Culture::Halmar { 0.0 } else { -l * 0.23 } + l * 0.5;
    if way == Up {
        b.col(FLOOR).boxy(up, vec3(w - thick * 2.0, 0.02, l - thick * 2.0));
        for i in 0..4 {
            let s = if i == 0 { vec![(0.0, door - 0.15, h, h), (door + 0.15, l, h, h)] } else { vec![(0.0, lens[i], h, h)] };
            wall(b, p[i], p[(i + 1) % 4], thick, &s, k.wall, dim(k.wall, 0.88));
        }
        let hd = 0.46f32.min(h - 0.08);
        b.col(dim(k.wall, 0.9)).boxy(up + vec3((w - thick) * 0.5, hd, door - l * 0.5), vec3(thick * 0.98, h - hd, 0.30));
        let floors = if h > 1.7 { 3 } else if h > 1.1 { 2 } else { 1 };
        for f in 0..floors {
            let (y, hw) = (h * (f as f32 + 0.38) / floors as f32, (h / floors as f32 * 0.36).min(0.34));
            for s in [-0.30f32, 0.30] { if f == 0 && (s * l + l * 0.5 - door).abs() < 0.34 { continue; } hole(b, up + vec3(w * 0.5, y, s * l), 0.0, 0.17, hw, thick); }
            for s in [1.0f32, -1.0] { hole(b, up + vec3(0.05, y, s * l * 0.5), s * FRAC_PI_2, 0.16, hw, thick); }
            hole(b, up + vec3(-w * 0.5, y, l * 0.18), PI, 0.16, hw, thick);
        }
        if c == Culture::Halmar && e <= 2 { b.col(k.trim); for q in p { b.boxy(q - (q - up) * 0.05, vec3(0.09, h + 0.05, 0.09)); } }
        let top = up + Vec3::Y * h;
        b.col(PALEWOOD);
        if c == Culture::Halmar && e < 4 {
            let rh = w * [0.62, 0.60, 0.58, 0.62][e as usize] * if grand { 1.15 } else { 1.0 };
            for i in 0..5 { let z = (i as f32 / 4.0 - 0.5) * (l - 0.14); for s in [1.0f32, -1.0] { b.beam(top + vec3(s * (w * 0.5 - thick), 0.0, z), top + vec3(0.0, rh, z), 0.045); } }
            b.beam(top + vec3(0.0, rh, -l * 0.5), top + vec3(0.0, rh, l * 0.5), 0.05);
            for s in [1.0f32, -1.0] { b.beam(top + vec3(s * w * 0.24, rh * 0.48, -l * 0.48), top + vec3(s * w * 0.24, rh * 0.48, l * 0.48), 0.03); }
        } else if c == Culture::Halmar {
            let rh = w * 0.32;
            for sz in [1.0f32, -1.0] { for sx in [1.0f32, -1.0] { b.beam(top + vec3(sx * (w * 0.5 - thick), 0.0, sz * (l * 0.5 - thick)), top + vec3(sx * w * 0.30, rh, sz * l * 0.36), 0.05); } }
            for s in [1.0f32, -1.0] { b.beam(top + vec3(s * w * 0.30, rh, -l * 0.36), top + vec3(s * w * 0.30, rh, l * 0.36), 0.05).beam(top + vec3(-w * 0.30, rh, s * l * 0.36), top + vec3(w * 0.30, rh, s * l * 0.36), 0.05); for i in 0..2 { let z = (i as f32 - 0.5) * l * 0.3; b.beam(top + vec3(s * (w * 0.5 - thick), 0.0, z), top + vec3(s * w * 0.30, rh, z), 0.04); } }
        } else {
            // Joists of a flat roof.
            for i in 0..6 { let z = (i as f32 / 5.0 - 0.5) * (l - 0.4); b.beam(top + vec3(-w * 0.5 + thick, -0.05, z), top + vec3(w * 0.5 - thick, -0.05, z), 0.055); }
        }
        return;
    }
    // Two corners still stand high, one is gone.
    let tall = h.min(0.92 + w * 0.26) * if timber { 0.42 } else { 1.0 };
    let turn = (v / 2 + 1) as usize;
    let hc: [f32; 4] = std::array::from_fn(|i| tall * [1.0, 0.58, 0.84, 0.16][(i + turn) % 4]);
    b.col(ASH).boxy(up, vec3(w - thick * 2.0, 0.02, l - thick * 2.0));
    let (out, inn) = (k.wall, dim(k.wall, 0.62));
    for i in 0..4 {
        let n = if lens[i] > 1.9 { 6 } else if lens[i] > 1.3 { 4 } else { 3 };
        let mut s = broken(b, lens[i], n, hc[i], hc[(i + 1) % 4], 0.55);
        // Nobody closes the door any more.
        if i == 0 { s.retain(|x| x.1 < door - 0.05 || x.0 > door + 0.05); }
        wall(b, p[i], p[(i + 1) % 4], thick, &s, out, inn);
    }
    let low = up + (p[(3 + 4 - turn % 4) % 4] - up) * 0.62;
    heap(b, low, vec3(w * 0.26, 0.16, l * 0.20), dim(k.wall2, 0.72));
    heap(b, up + vec3(-w * 0.10, 0.0, l * 0.12), vec3(w * 0.22, 0.09, l * 0.17), dim(k.wall, 0.58));
    rubble(b, at + Vec3::Y * 0.02, w * 1.45, l * 1.4, if grand { 12 } else { 8 }, [dim(k.wall, 0.85), dim(k.roof, 0.80)]);
    // Charred beams, and a piece of the roof that shows what it was covered with.
    let high = up + (p[(4 - turn % 4) % 4] - up) * 0.90 + Vec3::Y * tall * if timber { 1.6 } else { 0.86 };
    b.col(CHAR).beam(up + (p[(5 - turn % 4) % 4] - up) * 0.72, high, 0.06).beam(up + vec3(w * 0.18, 0.02, -l * 0.34), up + vec3(-w * 0.34, tall * 0.55, l * 0.10), 0.055).beam(up + vec3(-w * 0.36, 0.05, -l * 0.28), up + vec3(w * 0.20, 0.10, l * 0.36), 0.055);
    if timber { for (i, q) in p.iter().enumerate() { let t = [1.0, 0.5, 0.75, 0.3][(i + turn) % 4] * h * 0.95; b.beam(*q, *q + vec3(0.03, t, -0.02), 0.085); } }
    let side = if (turn / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
    slab(b, up + vec3(-w * 0.02, 0.03, side * l * 0.10), up + vec3(-w * 0.42, tall.min(1.1) * 0.62, side * l * 0.12), l * 0.36, dim(k.roof, 0.72));
    if e >= 1 && matches!(c, Culture::Halmar | Culture::Skarn) {
        let s = if v.is_multiple_of(2) { 1.0 } else { -1.0 };
        stump(b, up + vec3(-w * 0.2, 0.0, s * l * 0.28), if c == Culture::Skarn { 0.22 } else { 0.17 }, h.min(1.25) + 0.30, dim(if c == Culture::Skarn { k.wall2 } else if e >= 3 { k.wall } else { (STONE, mat::STONE) }, 0.9));
    }
    if c == Culture::Tazgar { // The dome has burst like an egg.
        let r = w.min(l) * 0.26;
        for i in 0..5 { let a = i as f32 * 1.2 + v as f32; let d = vec3(a.cos(), 0.0, a.sin()); if i < 3 { slab(b, up + d * r * 1.05, up + d * r * 0.72 + Vec3::Y * r * (0.9 - i as f32 * 0.2), r * 0.95, dim(k.roof2, 0.8)); } }
    }
}
/// A felt tent on a frame of poles.
fn tent(b: &mut Builder, c: Culture, e: u8, q: Body, way: Way) {
    let k = painted(c, e, q.v);
    let Body { at, w, l, v, grand, .. } = q;
    let (r, h, n) = (w.min(l) * 0.5, wall_height(c, e, q.h), if grand { 16 } else { 12 });
    let rh = r * 0.62;
    let dir = |i: usize| { let a = (i as f32 - 0.5) / n as f32 * TAU; vec3(a.cos(), 0.0, a.sin()) };
    if way == Up {
        b.col(k.trim).cyl(at, r * 0.96, r * 0.96, 0.025, n).col(PALEWOOD);
        for i in 0..n {
            let (p, q) = (at + dir(i) * r, at + dir(i + 1) * r);
            b.beam(p, p + Vec3::Y * h, 0.034);
            if i != 0 { b.beam(p + Vec3::Y * 0.05, q + Vec3::Y * h * 0.95, 0.02).beam(q + Vec3::Y * 0.05, p + Vec3::Y * h * 0.95, 0.02); }
            b.beam(p + Vec3::Y * h, at + dir(i) * r * 0.2 + Vec3::Y * (h + rh * 0.94), 0.026);
        }
        b.col(k.trim).lathe(at + Vec3::Y * (h + rh * 0.90), 8, &[(r * 0.24, 0.0), (r * 0.22, 0.06), (r * 0.15, 0.06), (r * 0.15, 0.0)], false);
        // The felt lies ready in rolls.
        for i in 0..2 { b.col(if i == 0 { k.wall } else { k.roof }).limb(at + vec3(r * 1.12 + i as f32 * 0.16, 0.07, -r * 0.9), at + vec3(r * 1.12 + i as f32 * 0.16, 0.07, -r * 0.15), 0.075, 0.075, 1.0, 7); }
        return;
    }
    b.col(ASH).cyl(at, r * 0.98, r * 0.96, 0.02, n);
    let standing = |i: usize| (i * 7 + v as usize * 3) % 5 < 3;
    for i in 0..n {
        let (p, t) = (at + dir(i) * r, b.rnd());
        if standing(i) { b.col(CHAR).beam(p, p + dir(i) * (t - 0.6) * 0.24 + Vec3::Y * h * (0.45 + 0.6 * t), 0.036); }
        if standing(i) && standing(i + 1) && i != 0 { let len = (dir(i + 1) - dir(i)).length() * r; wall(b, p, at + dir(i + 1) * r, 0.03, &[(0.0, len, h * (0.35 + 0.5 * t), h * (0.75 - 0.5 * t))], dim(k.wall, 0.86), dim(k.wall, 0.6)); }
    }
    // The roof has come down over the hearth.
    heap(b, at + vec3(-r * 0.12, 0.0, r * 0.08), vec3(r * 0.72, 0.20, r * 0.62), dim(k.roof, 0.84));
    heap(b, at + vec3(r * 0.34, 0.0, -r * 0.38), vec3(r * 0.36, 0.13, r * 0.42), dim(k.roof2, 0.80));
    b.col(CHAR).beam(at + vec3(-r * 0.8, 0.02, -r * 0.3), at + vec3(r * 0.2, 0.34, r * 0.2), 0.034).beam(at + vec3(r * 0.5, 0.02, r * 0.75), at + vec3(-r * 0.15, 0.30, -r * 0.1), 0.034).beam(at + vec3(-r * 0.2, 0.05, r * 0.95), at + vec3(0.05, 0.28, 0.0), 0.03);
    b.col(k.trim).with(Affine3A::from_rotation_translation(Quat::from_rotation_z(0.5), at + vec3(-r * 0.1, 0.22, r * 0.1)), |s| { s.lathe(Vec3::ZERO, 8, &[(r * 0.24, 0.0), (r * 0.22, 0.05), (r * 0.15, 0.05), (r * 0.15, 0.0)], false); });
}
/// A lodge of poles whose roof reaches down to the ground.
fn lodge(b: &mut Builder, q: Body, way: Way) {
    let k = painted(Culture::Yrven, 0, q.v);
    let Body { at, w, l, v, grand, .. } = q;
    let (x, z, rh) = (w * 0.5, l * 0.5, w * 0.95 + if grand { 0.35 } else { 0.0 });
    b.col(if way == Up { (0x6b5a40, 0) } else { (ASH, 0) }).boxy(at, vec3(w * 0.9, 0.03, l * 0.9));
    if way == Up {
        b.col(k.trim);
        for i in 0..5 { let zz = (i as f32 / 4.0 - 0.5) * l; for s in [1.0f32, -1.0] { b.beam(at + vec3(s * x, 0.0, zz), at + vec3(-s * 0.10, rh * 1.1, zz), 0.05); } }
        b.beam(at + vec3(0.0, rh, -z), at + vec3(0.0, rh, z), 0.05);
        for s in [1.0f32, -1.0] { for t in [0.3f32, 0.62] { b.beam(at + vec3(s * x * (1.0 - t), rh * t, -z), at + vec3(s * x * (1.0 - t), rh * t, z), 0.03); } }
        for i in 0..3 { sheaf(b, at + vec3(x + 0.22, 0.0, -z * 0.7 + i as f32 * 0.22)); }
        return;
    }
    let s = if v.is_multiple_of(2) { 1.0 } else { -1.0 };
    b.col(dim(k.roof, 0.78)).block(at + vec3(-s * x * 0.15, 0.02, s * z * 0.18), vec3(w * 0.86, 0.24, l * 0.62), vec2(0.45, 0.66)).col(dim(k.roof2, 0.70)).block(at + vec3(s * x * 0.35, 0.02, -s * z * 0.45), vec3(w * 0.52, 0.15, l * 0.40), vec2(0.5, 0.5));
    b.col(CHAR);
    for (i, zz) in [(0, s * z), (1, s * z * 0.45), (2, -s * z)] { let t = [1.0, 0.72, 0.5][i]; b.beam(at + vec3(x, 0.0, zz), at + vec3(x - (x + 0.1) * t, rh * 1.1 * t, zz), 0.05); if i != 1 { b.beam(at + vec3(-x, 0.0, zz), at + vec3(-x + (x + 0.1) * t * 0.8, rh * 0.88 * t, zz + 0.05), 0.05); } }
    b.beam(at + vec3(0.0, rh * 0.98, s * z), at + vec3(0.12, 0.18, -s * z * 0.3), 0.05).beam(at + vec3(-x * 0.9, 0.06, 0.2), at + vec3(x * 0.6, 0.26, -0.3), 0.04);
}
/// A round house on posts.
fn rotunda(b: &mut Builder, e: u8, q: Body, way: Way) {
    let k = painted(Culture::Yrven, e, q.v);
    let Body { at, w, l, v, grand, .. } = q;
    let (n, r, lift, h) = (8, w.min(l) * 0.5, [0.0, 0.16, 0.26, 0.20, 0.12][e as usize], wall_height(Culture::Yrven, e, q.h));
    let rh = r * [1.0, 1.15, 1.35, 1.20, 1.15][e as usize] * if grand { 1.22 } else { 1.0 };
    let (feet, ring) = (round(at, r * 0.90, n), round(at, r * 0.84, n));
    let len = (ring[1] - ring[0]).length();
    if way == Up {
        b.col(k.trim); for p in &feet { b.beam(*p - Vec3::Y * DEEP, *p + Vec3::Y * (lift + h), 0.06); }
        b.col(k.wall2).cyl(at + Vec3::Y * lift, r * 1.02, r * 1.02, 0.05, n);
        let y = Vec3::Y * (lift + 0.05);
        for i in 0..n { let s = if i == 0 { vec![(0.0, len * 0.5 - 0.13, h, h), (len * 0.5 + 0.13, len, h, h)] } else { vec![(0.0, len, h, h)] }; wall(b, ring[i] + y, ring[(i + 1) % n] + y, 0.06, &s, k.wall, dim(k.wall, 0.86)); if i % 2 == 0 && i != 0 { let a = i as f32 / n as f32 * TAU; hole(b, at + vec3(a.cos(), 0.0, a.sin()) * r * 0.84 * (PI / n as f32).cos() + Vec3::Y * (lift + h * 0.36), a, 0.18, h * 0.34, 0.06); } }
        b.col(PALEWOOD);
        for p in &feet { b.beam(*p + (*p - at) * 0.14 + Vec3::Y * (lift + h - 0.04), at + (*p - at) * 0.08 + Vec3::Y * (lift + h + rh), 0.045); }
        for (t, w) in [(0.42f32, 0.03), (0.74, 0.03)] { let q = round(at + Vec3::Y * (lift + h + rh * t), r * 0.98 * (1.0 - t), n); for i in 0..n { b.beam(q[i], q[(i + 1) % n], w); } }
        return;
    }
    b.col(ASH).cyl(at, r * 0.98, r * 0.94, 0.04 + lift * 0.4, n);
    let up = at + Vec3::Y * (0.04 + lift * 0.4);
    for i in 0..n {
        let t = b.rnd();
        let p = round(up, r * 0.84, n);
        b.col(CHAR).beam(feet[i], feet[i] + (feet[i] - at) * (t - 0.4) * 0.25 + Vec3::Y * (lift + h) * [1.0, 0.45, 0.8, 0.3, 0.62][(i * 3 + v as usize) % 5], 0.062);
        if (i * 5 + v as usize) % 8 < 5 && i != 0 { let s = broken(b, len, 2, h * (0.25 + 0.5 * t), h * (0.62 - 0.45 * t), 0.35); wall(b, p[i], p[(i + 1) % n], 0.06, &s, dim(k.wall, 0.82), dim(k.wall, 0.55)); }
    }
    // The steep roof lies where the hearth was, still in its own colour.
    b.col(dim(k.roof, 0.78)).with(Affine3A::from_rotation_translation(Quat::from_rotation_z(0.22) * Quat::from_rotation_x(-0.16), up + vec3(-r * 0.10, 0.02, r * 0.08)), |s| { s.lathe(Vec3::ZERO, n, &[(r * 0.80, 0.0), (r * 0.50, 0.17), (r * 0.16, 0.34), (0.02, 0.38)], false); });
    b.col(CHAR);
    for i in 0..3 { let a = i as f32 * 2.2 + v as f32; b.beam(up + vec3(a.cos(), 0.0, a.sin()) * r * 0.85, up + vec3((a + 2.4).cos() * r * 0.25, 0.46, (a + 2.4).sin() * r * 0.25), 0.045); }
    rubble(b, at, r * 2.6, r * 2.6, 6, [dim(k.wall, 0.8), dim(k.roof2, 0.8)]);
}
/// Hollow tower, silo or mill: a ring of walls growing narrower from `r0` to `r1`.
fn shaft(b: &mut Builder, at: Vec3, r0: f32, r1: f32, h: f32, n: usize, thick: f32, col: (u32, u8), way: Way, v: u32) {
    if way == Up { b.col(FLOOR).cyl(at, r0 - thick, r0 - thick, 0.03, n).col(col).lathe(at, n, &[(r0, 0.0), (r1, h), (r1 - thick, h)], false).col(dim(col, 0.86)).lathe(at, n, &[(r1 - thick, h), (r0 - thick, 0.0)], false); return; }
    b.col(ASH).cyl(at, r0 - thick * 0.6, r0 - thick * 0.6, 0.03, n);
    let p = round(at, r0, n);
    let len = (p[1] - p[0]).length();
    let at_corner = |i: usize| { let a = (i % n) as f32 / n as f32 * TAU + v as f32; h * (0.52 + 0.40 * a.sin() + if (i % n).is_multiple_of(3) { 0.10 } else { -0.05 }).clamp(0.10, 1.0) };
    for i in 0..n { let s = [(0.0, len, at_corner(i), at_corner(i + 1))]; wall(b, p[i], p[(i + 1) % n], thick, &s, col, dim(col, 0.6)); }
    heap(b, at + vec3(r0 * 0.7, 0.0, -r0 * 0.5), vec3(r0 * 0.62, 0.15, r0 * 0.52), dim(col, 0.72));
    rubble(b, at, r0 * 3.2, r0 * 3.2, 7, [dim(col, 0.85), dim(col, 0.7)]);
}

/// A building of this kind before it is finished, or after its end.
pub fn shell(kind: Kind, c: Culture, e: u8, v: u32, way: Way) -> Mesh {
    if kind == Kind::Wonder { return super::wonders::wonder(c, if way == Up { super::wonders::Look::Rising } else { super::wonders::Look::Fallen }); }
    let k = kit(c, e);
    let stone = !matches!((c, e), (Culture::Yrven, _) | (Culture::Tazgar | Culture::Halmar, 0 | 1));
    mesh(|b| {
        b.seed(v * 977 + kind as u32 * 131 + c as u32 * 37 + e as u32 * 11 + 5);
        let main = |b: &mut Builder, at: Vec3, w: f32, l: f32, h: f32, grand: bool, v: u32| body(b, c, e, Body { at, w, l, h, grand, v }, way);
        match kind {
            Kind::House => { let (w, l) = HOUSES[v as usize % VARIANTS]; main(b, vec3(-0.06, 0.0, 0.0), w, l, 0.74, false, v); if way == Up { if stone { rubble(b, vec3(0.90, 0.0, -0.45), 0.22, 0.5, 5, [k.wall, k.wall2]); } else { logs(b, vec3(0.92, 0.0, -0.45), 5); } } }
            Kind::Hall => {
                main(b, vec3(-0.12, 0.0, 0.0), 2.02, 2.30, 1.12, true, 1);
                if way == Up { logs(b, vec3(1.22, 0.0, 0.7), 6); if stone { rubble(b, vec3(1.22, 0.0, -0.6), 0.3, 0.8, 7, [k.wall, k.wall2]); } }
            }
            Kind::Granary => match c {
                Culture::Skarn => main(b, Vec3::ZERO, 1.5, 1.5, 0.66, false, 1),
                Culture::Halmar if e < 4 => {
                    for (x, z) in [(0.42, 0.52), (0.42, -0.52), (-0.42, 0.52), (-0.42, -0.52)] { b.col(STONE).block(vec3(x, 0.0, z), vec3(0.16, 0.22, 0.16), vec2(0.7, 0.7)); }
                    walls(b, c, e.min(2), Body { at: vec3(0.0, if way == Up { 0.20 } else { 0.0 }, 0.0), w: 1.15, l: 1.40, h: 0.80, grand: false, v: 2 }, way);
                }
                _ => { let (r, h) = if e >= 3 { (0.40, 1.45) } else { (0.46, 0.92) }; for (i, (x, z, s)) in [(-0.10, -0.46, 1.0), (0.10, 0.48, 0.86)].into_iter().enumerate() { shaft(b, vec3(x, 0.0, z), r * s, r * s * 0.95, h * s, 10, 0.06, k.wall, way, i as u32 * 2 + 1); } }
            },
            Kind::Smithy => {
                main(b, vec3(-0.30, 0.0, 0.0), 1.02, 1.50, 0.70, false, 1);
                b.col(DARKSTONE).block(vec3(0.42, 0.0, -0.38), vec3(0.38, 0.34, 0.38), vec2(0.85, 0.85));
                if way == Down { stump(b, vec3(0.28, 0.30, -0.38), 0.17, 0.62, (DARKSTONE, 0)); b.col(CHAR).beam(vec3(0.92, 0.0, 0.62), vec3(0.96, 0.5, 0.60), 0.06).beam(vec3(0.92, 0.02, -0.55), vec3(0.30, 0.16, 0.5), 0.05); }
                else { for z in [-0.62f32, 0.62] { b.col(k.trim).beam(vec3(0.92, 0.0, z), vec3(0.92, 0.62, z), 0.06); } }
            }
            Kind::Craft => { main(b, vec3(-0.18, 0.0, 0.0), 1.20, 1.60, 0.76, false, 2); if way == Up { logs(b, vec3(0.70, 0.0, -0.62), 6); } }
            Kind::Market => {
                b.col(dim((if e < 2 { 0x9a845e } else { 0x9c9688 }, 0), if way == Down { 0.66 } else { 1.0 })).cyl(Vec3::ZERO, 1.36, 1.34, 0.035, 14);
                for i in 0..6 {
                    let a = i as f32 / 6.0 * TAU + 0.3;
                    // Of some stalls nothing is left at all.
                    if way == Down && matches!(i, 1 | 4) { continue; }
                    let (t, fallen) = (b.rnd(), way == Down && i % 3 != 0);
                    b.at(vec3(a.cos(), 0.0, a.sin()) * 0.92, a + PI, |s| {
                        if way == Up || !fallen { s.col(if way == Up { PALEWOOD } else { CHAR }); for (x, z) in [(0.16, 0.26), (0.16, -0.26), (-0.14, 0.26), (-0.14, -0.26)] { let h = if x > 0.0 { 0.50 } else { 0.62 } * if way == Up { 1.0 } else { 0.5 + 0.5 * t }; s.beam(vec3(x, 0.0, z), vec3(x, h, z), 0.030); } }
                        if way == Up { s.col(PALEWOOD).boxy(vec3(0.0, 0.03, 0.0), vec3(0.22, 0.20, 0.46)); }
                        else { s.col(dim((0xb9ab8c, 0), 0.7)).block(vec3(0.02, 0.03, 0.0), vec3(0.46, 0.09, 0.50), vec2(0.6, 0.7)).col(CHAR).beam(vec3(0.2, 0.04, -0.3), vec3(-0.2, 0.16, 0.2), 0.035); }
                    });
                }
                shaft(b, Vec3::ZERO, 0.26, 0.26, 0.20, 8, 0.07, (STONE, mat::STONE), way, 3);
            }
            Kind::Barracks => {
                main(b, vec3(-0.50, 0.0, 0.0), 1.10, 2.40, 0.80, false, 0);
                b.col(if way == Down { (CHAR, 0) } else if c == Culture::Skarn { k.wall2 } else { (DARKWOOD, 0) });
                for i in 0..13 { let z = -1.20 + i as f32 * 0.2; if (4..=8).contains(&i) || way == Down && i % 3 == 1 { continue; } let h = if way == Up { 0.46 } else { 0.16 + 0.30 * b.rnd() }; b.block(vec3(1.18, 0.0, z), vec3(0.10, h, 0.13), vec2(0.8, 0.8)); }
                for i in 0..6 { let x = 0.22 + i as f32 * 0.18; for s in [1.0f32, -1.0] { if way == Down && (i + (s > 0.0) as usize).is_multiple_of(2) { continue; } let h = if way == Up { 0.46 } else { 0.14 + 0.32 * b.rnd() }; b.block(vec3(x, 0.0, s * 1.24), vec3(0.13, h, 0.10), vec2(0.8, 0.8)); } }
            }
            Kind::Shrine => match c {
                Culture::Halmar => {
                    main(b, vec3(-0.25, 0.0, 0.0), 0.96, 1.30, 0.86, false, 1);
                    let (at, h) = (vec3(0.42, 0.0, 0.0), 1.62 + e as f32 * 0.12);
                    let p = corners(at, 0.46, 0.46);
                    for i in 0..4 { let s = if way == Up { vec![(0.0, 0.46, h, h)] } else { let t = |i: usize| h * [0.42, 0.70, 0.52, 0.30][i % 4]; vec![(0.0, 0.23, t(i), t(i) * 0.9), (0.23, 0.46, t(i + 1) * 1.05, t(i + 1))] }; wall(b, p[i], p[(i + 1) % 4], 0.09, &s, k.wall, dim(k.wall, 0.7)); }
                }
                Culture::Tazgar => {
                    for i in 0..3 { b.col(if i % 2 == 0 { STONE } else { 0x867d6c }).boxy(vec3(0.0, i as f32 * 0.16, 0.0), vec3(1.5 - i as f32 * 0.36, if way == Up { 0.16 } else { 0.16 - i as f32 * 0.03 }, 1.5 - i as f32 * 0.36)); }
                    for i in 0..5 { let a = i as f32 / 5.0 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); let t = if way == Up { 1.0 } else { [1.0, 0.35, 0.7, 0.2, 0.5][i] }; b.col(if way == Up { DARKWOOD } else { CHAR }).beam(d * 0.62, d * (0.62 - 0.40 * t) + Vec3::Y * 1.5 * t, 0.05); }
                    if way == Down { rubble(b, Vec3::ZERO, 2.0, 2.0, 9, [(STONE, 0), (0x867d6c, 0)]); }
                }
                Culture::Yrven => { // The tree is dead, the ring of stones has gaps.
                    b.col(if way == Up { 0x6b5236 } else { 0x4a3f33 }).lathe(Vec3::ZERO, 7, &[(0.26, 0.0), (0.15, 0.22), (0.12, 0.95)], true);
                    for i in 0..5 { let a = i as f32 * 1.7; b.beam(vec3(0., 0.72 + i as f32 * 0.05, 0.), vec3(a.cos() * 0.44, 1.18 + (i % 2) as f32 * 0.30, a.sin() * 0.44), 0.055); }
                    for i in 0..7 { if way == Down && i % 3 == 1 { continue; } let a = i as f32 / 7.0 * TAU; b.col(0x8d8a80).at(vec3(a.cos() * 0.86, 0.0, a.sin() * 0.86), a, |s| { s.block(Vec3::ZERO, vec3(0.13, (0.34 + (i % 3) as f32 * 0.09) * if way == Down && i % 2 == 0 { 0.45 } else { 1.0 }, 0.16), vec2(0.7, 0.7)); }); }
                }
                Culture::Skarn => {
                    b.col(k.wall2).boxy(Vec3::ZERO, vec3(1.7, 0.16, 1.7));
                    let (at, w, l) = (vec3(-0.12, 0.16, 0.0), 1.10, 1.20);
                    let p = corners(at, w, l);
                    for i in 0..4 { let len = [l, w, l, w][i]; let s = if way == Up { vec![(0.0, len, 0.95, 0.95)] } else { let t = |i: usize| [0.95, 0.40, 0.75, 0.55][i % 4]; broken(b, len, 3, t(i), t(i + 1), 0.4) }; wall(b, p[i], p[(i + 1) % 4], 0.16, &s, k.wall, dim(k.wall, 0.65)); }
                    b.col(if way == Up { FLOOR } else { (ASH, 0) }).boxy(at, vec3(w - 0.3, 0.02, l - 0.3));
                    if way == Down { heap(b, at + vec3(0.1, 0.0, -0.1), vec3(0.42, 0.22, 0.36), dim(k.wall2, 0.8)); rubble(b, Vec3::Y * 0.1, 1.9, 1.9, 10, [k.wall, k.wall2]); }
                }
            },
            Kind::School => {
                main(b, vec3(-0.25, 0.0, 0.0), 1.55, 2.10, 0.92, true, 3);
                let col = if matches!(c, Culture::Skarn | Culture::Yrven) { k.trim } else { (0xe6dcc4, 0) };
                b.col(STONE).boxy(vec3(0.86, 0.0, 0.0), vec3(0.50, 0.06, 2.06));
                for i in 0..5 { let z = -0.84 + i as f32 * 0.42; let h = if way == Up { 0.78 } else { [0.70, 0.22, 0.46, 0.12, 0.62][i] }; b.col(col).cyl(vec3(0.92, 0.06, z), 0.065, 0.058, h, 7); if way == Down && i % 2 == 1 { b.col(col).beam(vec3(1.16, 0.06, z - 0.18), vec3(1.30, 0.06, z + 0.22), 0.11); } }
            }
            Kind::Dock => {
                for i in 0..5 { for s in [1.0f32, -1.0] { let up = if way == Up { 0.30 } else { [0.30, 0.10, 0.34, -0.05, 0.22][(i + (s > 0.0) as usize * 2) % 5] }; b.col(if way == Up { DARKWOOD } else { CHAR }).beam(vec3(-0.35 + i as f32 * 0.46, -0.9, s * 0.26), vec3(-0.35 + i as f32 * 0.46, up, s * 0.26), 0.07); } }
                b.col(PALEWOOD);
                for i in 0..8 { if way == Down && [2, 3, 5, 7].contains(&i) { continue; } b.boxy(vec3(-0.36 + i as f32 * 0.26, 0.16 - if way == Down { i as f32 * 0.02 } else { 0.0 }, 0.0), vec3(0.20, 0.04, 0.52)); }
                main(b, vec3(-0.62, 0.0, -0.66), 0.80, 0.86, 0.58, false, 1);
            }
            Kind::Mine => {
                for (x, z, r, h) in [(-0.45, 0.0, 0.82, 0.95), (-0.20, 0.56, 0.55, 0.62), (-0.25, -0.58, 0.52, 0.66)] { b.col(0x7f776c).blob(vec3(x, h * 0.28, z), vec3(r, h, r), 5, 8, 0.32); }
                let col = if way == Up { WOOD } else { CHAR };
                b.col(0x17130f).pane(vec3(0.34, 0.0, 0.0), 0.0, 0.52, if way == Up { 0.62 } else { 0.40 }).col(col).beam(vec3(0.40, 0.0, 0.30), vec3(0.40, if way == Up { 0.66 } else { 0.44 }, 0.27), 0.08).beam(vec3(0.40, 0.0, -0.30), vec3(0.40, 0.62, -0.27), 0.08);
                if way == Down { b.beam(vec3(0.42, 0.62, -0.30), vec3(0.50, 0.10, 0.34), 0.08); heap(b, vec3(0.50, 0.0, 0.10), vec3(0.30, 0.26, 0.34), (0x6f675c, 0)); rubble(b, vec3(0.7, 0.0, 0.0), 0.9, 1.1, 7, [(0x7f776c, 0), (0x6a6257, 0)]); }
            }
            Kind::Mill => {
                shaft(b, Vec3::ZERO, 0.56, 0.42, if way == Up { 1.62 } else { 1.05 }, 10, 0.09, k.wall, way, 4);
                if way == Down { // The sails lie beside it.
                    for i in 0..3 { let a = i as f32 * 1.45 + 0.3; let (o, d) = (vec3(0.72, 0.06 + i as f32 * 0.03, 0.30), vec3(a.cos(), 0.03, a.sin())); let n = vec3(-d.z, 0.0, d.x); b.col(CHAR).beam(o - d * 0.1, o + d * 0.80, 0.035); let (p, q) = (o + d * 0.2, o + d * 0.74); b.col(dim((0xd8cdb2, 0), 0.7)).quad(p, p + n * 0.17, q + n * 0.17, q); }
                } else { b.col(PALEWOOD); for i in 0..5 { let a = i as f32 / 5.0 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(d * 0.36 + Vec3::Y * 1.62, d * 0.03 + Vec3::Y * 2.08, 0.04); } }
            }
            Kind::Tower => {
                let h = 1.55 + e as f32 * 0.10;
                if c == Culture::Yrven || c == Culture::Tazgar && e < 2 {
                    for (i, (x, z)) in [(0.3f32, 0.3f32), (0.3, -0.3), (-0.3, 0.3), (-0.3, -0.3)].into_iter().enumerate() { let t = if way == Up { 1.0 } else { [0.85, 0.30, 0.55, 0.12][i] }; b.col(if way == Up { DARKWOOD } else { CHAR }).beam(vec3(x * 1.2, 0.0, z * 1.2), vec3(x * (1.2 - 0.2 * t), h * t, z * (1.2 - 0.2 * t)), 0.07); }
                    b.col(if way == Up { DARKWOOD } else { CHAR }).beam(vec3(0.35, 0.10, 0.35), vec3(0.33, h * 0.42, -0.33), 0.04).beam(vec3(-0.35, 0.10, 0.35), vec3(0.33, if way == Up { h * 0.42 } else { 0.05 }, 0.33), 0.04);
                    if way == Down { b.beam(vec3(-0.5, 0.05, -0.5), vec3(0.5, 0.12, 0.1), 0.06); rubble(b, Vec3::ZERO, 1.3, 1.3, 5, [(DARKWOOD, 0), (CHAR, 0)]); }
                } else {
                    b.col(k.wall2).boxy(Vec3::ZERO, vec3(1.02, 0.18, 1.02));
                    let p = corners(Vec3::Y * 0.18, 0.88, 0.88);
                    for i in 0..4 { let s = if way == Up { vec![(0.0, 0.88, h - 0.18, h - 0.18)] } else { let t = |i: usize| h * [0.66, 0.30, 0.42, 0.52][i % 4]; broken(b, 0.88, 3, t(i), t(i + 1), 0.25) }; wall(b, p[i], p[(i + 1) % 4], 0.15, &s, k.wall, dim(k.wall, 0.65)); }
                    b.col(if way == Up { FLOOR } else { (ASH, 0) }).boxy(Vec3::Y * 0.18, vec3(0.58, 0.03, 0.58));
                    if way == Down { heap(b, vec3(0.34, 0.0, -0.40), vec3(0.42, 0.24, 0.36), dim(k.wall, 0.78)); rubble(b, Vec3::ZERO, 1.7, 1.7, 9, [k.wall, k.wall2]); }
                }
            }
            Kind::Wall => {
                if way == Up {
                    // Courses of stone that end in steps, a plank between two poles, and the blocks for the next course.
                    b.col(k.wall2).boxy(Vec3::ZERO, vec3(1.08, 0.14, 0.54));
                    for (i, h) in [0.76f32, 0.57, 0.76, 0.38, 0.57].into_iter().enumerate() { b.col(dim(k.wall, 1.0 - (i % 2) as f32 * 0.07)).boxy(vec3(-0.432 + i as f32 * 0.216, 0.14, 0.0), vec3(0.216, h, 0.46)); }
                    b.col(DARKWOOD);
                    for x in [-0.42f32, 0.42] { b.beam(vec3(x, 0.0, 0.46), vec3(x, 0.98, 0.40), 0.045); }
                    b.col(PALEWOOD).boxy(vec3(0.0, 0.48, 0.34), vec3(1.0, 0.03, 0.20));
                    for (x, y, z) in [(-0.26f32, 0.0f32, 0.66f32), (-0.02, 0.0, 0.70), (-0.14, 0.11, 0.68)] { b.col(k.wall2).at(vec3(x, y, z), x * 0.6, |q| { q.boxy(Vec3::ZERO, vec3(0.21, 0.11, 0.15)); }); }
                }
                else {
                    b.col(k.wall2).boxy(Vec3::ZERO, vec3(1.08, 0.12, 0.54));
                    for (i, h) in [0.52f32, 0.24, 0.66].into_iter().enumerate() { b.col(if i == 1 { dim(k.wall, 0.9) } else { k.wall }).block(vec3(-0.36 + i as f32 * 0.36, 0.12, 0.0), vec3(0.36, h, 0.46), vec2(0.94, 0.86)); }
                    rubble(b, Vec3::ZERO, 1.1, 1.3, 7, [dim(k.wall, 0.9), k.wall2]);
                }
            }
            Kind::Gate => for s in [1.0f32, -1.0] {
                let h = if way == Up { if s > 0.0 { 1.30 } else { 1.06 } } else if s > 0.0 { 0.92 } else { 0.40 };
                b.col(k.wall2).boxy(vec3(s * 0.66, 0.0, 0.0), vec3(0.44, h, 0.62));
                if way == Up {
                    // One side is a course ahead. Timber holds the arch until it closes.
                    b.boxy(vec3(s * 0.74, h, 0.0), vec3(0.26, 0.20, 0.62)).col(DARKWOOD).beam(vec3(s * 0.38, 0.0, 0.0), vec3(s * 0.38, 0.88, 0.0), 0.06).beam(vec3(s * 0.38, 0.88, 0.0), vec3(0.0, 1.06, 0.0), 0.05);
                    b.col(PALEWOOD).beam(vec3(s * 0.66, 0.0, 0.62), vec3(s * 0.66, 1.0, 0.36), 0.045);
                } else { b.col(dim(k.wall2, 0.9)).boxy(vec3(s * 0.70, h, 0.06), vec3(0.26, 0.14, 0.40)); rubble(b, vec3(s * 0.5, 0.0, 0.0), 0.9, 1.2, 5, [k.wall, k.wall2]); }
            },
            Kind::Factory => {
                b.col(k.wall2).boxy(vec3(-0.15, 0.0, 0.0), vec3(2.0, 0.12, 2.5));
                let (at, w, l, t) = (vec3(-0.15, 0.12, 0.0), 1.9, 2.4, 0.11);
                b.col(if way == Up { FLOOR } else { (ASH, 0) }).boxy(at, vec3(w - t * 2.0, 0.02, l - t * 2.0));
                let p = corners(at, w, l);
                for i in 0..4 { let len = [l, w, l, w][i]; let s = if way == Up { if i == 0 { vec![(0.0, l * 0.5 - 0.23, 1.0, 1.0), (l * 0.5 + 0.23, l, 1.0, 1.0)] } else { vec![(0.0, len, 1.0, 1.0)] } } else { let t = |i: usize| [1.0, 0.62, 0.90, 0.30][i % 4]; let mut s = broken(b, len, 6, t(i), t(i + 1), 0.55); if i == 0 { s.retain(|x| x.1 < 0.9 || x.0 > 1.5); } s }; wall(b, p[i], p[(i + 1) % 4], t, &s, k.wall, dim(k.wall, 0.65)); }
                let brick = if c == Culture::Skarn { (DARKSTONE, mat::STONE) } else { (0x96503c, mat::STONE) };
                for (i, (x, z, h)) in [(-0.72, -0.80, 2.7f32), (-0.72, 0.30, 2.35)].into_iter().enumerate() {
                    let h = if way == Up { h } else { [1.75, 0.80][i] };
                    b.col(dim(brick, if way == Up { 1.0 } else { 0.8 })).lathe(vec3(x, 0.12, z), 9, &[(0.22, 0.0), (0.16, h), (0.10, h), (0.10, h - 0.2)], false);
                }
                if way == Up { b.col(PALEWOOD); for i in 0..5 { let z = -1.0 + i as f32 * 0.5; b.beam(at + vec3(-w * 0.5 + t, 0.96, z), at + vec3(w * 0.5 - t, 0.96, z), 0.06); } for i in 0..5 { hole(b, vec3(0.80, 0.42, -0.96 + i as f32 * 0.48), 0.0, 0.24, 0.40, t); } }
                else {
                    b.col(dim((IRON, mat::METAL), 0.8)).cyl(vec3(0.20, 0.12, 0.60), 0.24, 0.24, 0.34, 9).boxy(vec3(0.25, 0.12, -0.55), vec3(0.5, 0.24, 0.36));
                    b.col(IRON).beam(vec3(-0.9, 0.9, 0.9), vec3(0.5, 0.16, 0.2), 0.06).beam(vec3(0.6, 0.5, -1.0), vec3(-0.6, 0.16, -0.2), 0.06).beam(vec3(-0.3, 0.16, 1.0), vec3(0.3, 0.75, 1.1), 0.06);
                    slab(b, vec3(-0.3, 0.15, 0.1), vec3(-0.95, 0.72, 0.0), 0.62, dim(k.roof2, 0.7));
                    heap(b, vec3(0.55, 0.1, -0.95), vec3(0.42, 0.24, 0.34), dim(k.wall, 0.75)); rubble(b, vec3(-0.15, 0.05, 0.0), 2.4, 2.8, 16, [dim(k.wall, 0.85), dim(brick, 0.8)]);
                }
            }
            Kind::Monument => {
                for i in 0..3 { b.col(if i == 1 { k.wall2 } else { (STONE, mat::STONE) }).boxy(vec3(0.0, i as f32 * 0.10, 0.0), vec3(1.5 - i as f32 * 0.32, 0.10, 1.5 - i as f32 * 0.32)); }
                b.col(if c == Culture::Skarn { k.wall } else { (0xc9c0aa, mat::STONE) });
                if way == Up { b.boxy(Vec3::Y * 0.3, vec3(0.36, 1.2, 0.36)); }
                else { b.boxy(Vec3::Y * 0.3, vec3(0.34, 0.46, 0.34)).boxy(vec3(0.06, 0.76, 0.03), vec3(0.18, 0.12, 0.22)).beam(vec3(0.42, 0.10, -0.55), vec3(0.74, 0.10, 0.28), 0.27); rubble(b, Vec3::ZERO, 1.9, 1.9, 6, [(STONE, 0), (0xc9c0aa, 0)]); }
            }
            Kind::Station => {
                walls(b, c, 4, Body { at: vec3(-0.30, 0.0, 0.0), w: 1.04, l: 2.0, h: 0.72 / wall_height(c, 4, 1.0), grand: false, v: 1 }, way);
                // Posts for the roof over the platform.
                for i in 0..4 {
                    let z = (i as f32 - 1.5) * 0.70;
                    if way == Up { b.col(DARKWOOD).beam(vec3(1.10, 0.0, z), vec3(1.10, 0.74, z), 0.045); if i > 0 { b.beam(vec3(1.10, 0.72, z - 0.70), vec3(1.10, 0.72, z), 0.04); } b.col(PALEWOOD).beam(vec3(0.24, 0.84, z), vec3(1.24, 0.72, z), 0.035); }
                    else if i != 1 { b.col(CHAR).beam(vec3(1.10, 0.0, z), vec3(1.10 + (i as f32 - 1.0) * 0.12, [0.62, 0.0, 0.30, 0.48][i], z + 0.06), 0.045); }
                }
                if way == Down { b.col(CHAR).beam(vec3(0.40, 0.10, -0.80), vec3(1.22, 0.16, 0.12), 0.05); slab(b, vec3(0.34, 0.12, 0.45), vec3(1.10, 0.34, 0.62), 0.55, dim(k.roof2, 0.7)); }
            }
            Kind::Wonder => unreachable!("great works have a workshop of their own"),
        }
        root(b, kind, c, e);
        if way == Up { b.rising(); }
    })
}
/// A ruin seen from afar, one unit from its middle to its side.
pub fn ruin_far(c: Culture, e: u8) -> Mesh {
    let k = kit(c, e);
    let (out, inn) = (k.wall, dim(k.wall, 0.62));
    mesh(|b| {
        b.col(ASH).boxy(Vec3::ZERO, vec3(1.5, 0.05, 1.7));
        let p = corners(Vec3::ZERO, 1.35, 1.55);
        let t = [0.86, 0.40, 0.66, 0.12];
        for i in 0..4 { let len = [1.55, 1.35, 1.55, 1.35][i]; wall(b, p[i], p[(i + 1) % 4], 0.13, &[(0.0, len * 0.5, t[i], t[i] * 0.5), (len * 0.5, len, t[(i + 1) % 4] * 0.4, t[(i + 1) % 4])], out, inn); }
        b.col(dim(k.roof, 0.72)).block(vec3(-0.2, 0.05, 0.2), vec3(0.62, 0.20, 0.70), vec2(0.5, 0.5));
        b.rooted(DEEP, 0.04, None);
    })
}
