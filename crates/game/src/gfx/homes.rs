//! What sets one house apart from the next. A people builds in one manner, but no two neighbours in quite the same way: the
//! walls keep to the sizes in `HOUSES`, so that scaffolds and ruins fit them, while roofs, annexes and whatever leans against
//! a wall differ from house to house.
use super::mesh::*;
use super::models::*;
use super::shells::dim;
use glam::{Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const DARK: u32 = 0x241d18;

/// A house of one of the later variants; the first three are plain bodies, see `models::building`.
pub(super) fn house(b: &mut Builder, c: Culture, e: u8, v: u32, at: Vec3, w: f32, l: f32) {
    let k = painted(c, e, v);
    let h = wall_height(c, e, 0.74);
    match c {
        Culture::Halmar => halmar(b, &k, e, v, at, w, l, h),
        Culture::Tazgar if e < 2 => tents(b, &k, v, at, w.min(l) * 0.5, h),
        Culture::Tazgar => tazgar(b, &k, e, v, at, w, l, h),
        Culture::Yrven if e == 0 => lodges(b, &k, v, at, w, l),
        Culture::Yrven => yrven(b, &k, e, v, at, w.min(l) * 0.5, h),
        Culture::Skarn => skarn(b, &k, e, v, at, w, l, h),
    }
}

// ---- pieces ---------------------------------------------------------------------------------------------------

/// A board or a slab between four corners, seen from above against the clock from the far left one.
fn sheet(b: &mut Builder, q: [Vec3; 4], thick: f32) {
    let up = Vec3::Y * thick;
    b.quad(q[0] + up, q[1] + up, q[2] + up, q[3] + up).quad(q[3], q[2], q[1], q[0]);
    for i in 0..4 { let (p, r) = (q[i], q[(i + 1) % 4]); b.quad(p, r, r + up, p + up); }
}
/// Cloth hung between four corners, thin and seen from both sides.
fn cloth(b: &mut Builder, q: [Vec3; 4]) { let up = Vec3::Y * 0.008; b.quad(q[0] + up, q[1] + up, q[2] + up, q[3] + up).quad(q[3], q[2], q[1], q[0]); }
/// A barrel vault along x, `r` wide on each side and `h` high, with closed ends.
#[allow(clippy::too_many_arguments)]
fn vault(b: &mut Builder, c: Vec3, long: f32, r: f32, h: f32, roof: impl Paint, wall: impl Paint) {
    const N: usize = 7;
    let x = long * 0.5;
    let p = |i: usize, x: f32| { let a = i as f32 / N as f32 * PI; c + vec3(x, h * a.sin(), r * a.cos()) };
    b.col(roof);
    for i in 0..N { b.quad(p(i, -x), p(i, x), p(i + 1, x), p(i + 1, -x)); }
    b.col(wall);
    for i in 0..N { b.tri(c + Vec3::X * (x - 0.03), p(i + 1, x - 0.03), p(i, x - 0.03)).tri(c - Vec3::X * (x - 0.03), p(i, 0.03 - x), p(i + 1, 0.03 - x)); }
}
/// A railing around a ring of `n` posts, from the post `from` to the one before `to`.
fn railing(b: &mut Builder, at: Vec3, r: f32, n: usize, from: usize, to: usize, h: f32) {
    let p = |i: usize| { let a = (i as f32 + 0.5) / n as f32 * TAU; at + vec3(a.cos(), 0.0, a.sin()) * r };
    for i in from..to { b.beam(p(i), p(i) + Vec3::Y * h, 0.035); if i + 1 < to { b.beam(p(i) + Vec3::Y * h * 0.94, p(i + 1) + Vec3::Y * h * 0.94, 0.028).beam(p(i) + Vec3::Y * h * 0.5, p(i + 1) + Vec3::Y * h * 0.5, 0.02); } }
}
/// Washing on a line between two poles.
fn washing(b: &mut Builder, a: Vec3, c: Vec3) {
    b.col(DARKWOOD).beam(a, a + Vec3::Y * 0.36, 0.03).beam(c, c + Vec3::Y * 0.36, 0.03).col(0xcfc4a8).beam(a + Vec3::Y * 0.34, c + Vec3::Y * 0.34, 0.012);
    let d = (c - a) / 7.0;
    for (i, col) in [(1.0f32, 0xe9e2d2), (2.6, 0xb8543c), (4.2, 0x3f7a86), (5.4, 0xe0c47c)] {
        let (p, q, y0, y1) = (a + d * i, a + d * (i + 1.0), 0.12 + 0.03 * i, 0.335);
        b.col(col).quad(p + Vec3::Y * y0, q + Vec3::Y * y0, q + Vec3::Y * y1, p + Vec3::Y * y1).quad(q + Vec3::Y * y0, p + Vec3::Y * y0, p + Vec3::Y * y1, q + Vec3::Y * y1);
    }
}

// ---- Halmar: gables, thatch, tiles, bricks ----------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn halmar(b: &mut Builder, k: &Kit, e: u8, v: u32, at: Vec3, w: f32, l: f32, h: f32) {
    framed(b, k, e, at, w, l, h);
    let eave = at + Vec3::Y * h;
    let stack = if e >= 3 { k.wall } else { (STONE, mat::PLAIN) };
    let over = [0.16, 0.14, 0.13, 0.04, 0.05][e as usize];
    let gablet = if e < 2 { k.wall2 } else { k.wall };
    if e == 4 {
        let rh = w * 0.40;
        match v {
            3 => {
                // A stepped gable towards the street, the ridge runs back from it.
                let rise = l * 0.46;
                b.at(eave, FRAC_PI_2, |s| { s.gable(Vec3::ZERO, l, w - 0.04, rise, 0.05, k.roof, k.wall); });
                for i in 0..5 { let t = i as f32 / 5.0; b.col(if i == 4 { k.trim } else { k.wall }).boxy(eave + vec3(w * 0.5 - 0.02, rise * t, 0.0), vec3(0.11, rise * 0.2 + 0.09, l * (1.0 - t) + 0.02)).col(k.trim).boxy(eave + vec3(w * 0.5 - 0.02, rise * (t + 0.2) + 0.085, 0.0), vec3(0.15, 0.03, l * (1.0 - t) + 0.05)); }
                for s in [-0.16f32, 0.16] { window(b, eave + vec3(w * 0.5 + 0.045, rise * 0.24, s * l), 0.0, 0.17, 0.26, k.trim); }
                b.col(0xd8c89a).mat(mat::GLOW).at(eave + vec3(w * 0.5 + 0.045, rise * 0.70, 0.0), 0.0, |s| { s.pane(Vec3::ZERO, 0.0, 0.13, 0.13); });
                chimney(b, eave + vec3(-w * 0.24, rise * 0.30, l * 0.26), rise * 0.72, 0.17, stack);
            }
            4 => {
                // A round turret stands at the corner.
                mansard(b, k, eave, w, l, rh);
                let t = at + vec3(w * 0.44, h * 0.32, l * 0.42);
                let up = h * 0.68 + 0.26;
                b.col(k.trim).lathe(t - Vec3::Y * 0.16, 10, &[(0.10, 0.0), (0.26, 0.16)], true).col(k.wall).cyl(t, 0.25, 0.25, up, 10).col(k.trim).lathe(t + Vec3::Y * (up - 0.05), 10, &[(0.27, 0.0), (0.30, 0.06), (0.0, 0.06)], true);
                b.col(k.roof).lathe(t + Vec3::Y * up, 10, &[(0.31, 0.0), (0.20, 0.24), (0.07, 0.56), (0.015, 0.74)], true).col(0xd8b04a).mat(mat::METAL).beam(t + Vec3::Y * (up + 0.70), t + Vec3::Y * (up + 0.92), 0.022);
                for f in 0..2 { for a in [-0.35f32, 0.75, 1.85] { window(b, t + vec3(a.cos(), 0.0, a.sin()) * 0.245 + Vec3::Y * (0.12 + f as f32 * up * 0.50), a, 0.13, up * 0.24, k.trim); } }
                chimney(b, eave + vec3(-w * 0.2, rh * 0.35, -l * 0.28), rh * 0.55 + 0.26, 0.16, stack);
            }
            _ => {
                // A shop below, with a striped awning, and a glasshouse on the flat roof.
                b.col(k.trim).boxy(eave, vec3(w + 0.10, 0.07, l + 0.10)).col(k.roof2).boxy(eave + Vec3::Y * 0.07, vec3(w - 0.08, 0.03, l - 0.08));
                for s in [1.0f32, -1.0] { b.col(k.trim).boxy(eave + vec3(0.0, 0.07, s * (l * 0.5)), vec3(w + 0.06, 0.13, 0.06)).boxy(eave + vec3(s * w * 0.5, 0.07, 0.0), vec3(0.06, 0.13, l + 0.06)); }
                let (g, gw, gl) = (eave + vec3(-w * 0.10, 0.10, -l * 0.06), w * 0.52, l * 0.58);
                b.col(k.trim).boxy(g, vec3(gw + 0.05, 0.08, gl + 0.05)).col(GLASS).mat(mat::WINDOW).boxy(g + Vec3::Y * 0.08, vec3(gw, 0.22, gl)).hip(g + Vec3::Y * 0.30, gw, gl, 0.16, gl * 0.6);
                b.col(k.trim); for i in 0..5 { let z = (i as f32 / 4.0 - 0.5) * gl; for s in [1.0f32, -1.0] { b.beam(g + vec3(s * gw * 0.5, 0.08, z), g + vec3(s * gw * 0.5, 0.30, z), 0.025).beam(g + vec3(s * gw * 0.5, 0.30, z), g + vec3(0.0, 0.47, z.clamp(-gl * 0.3, gl * 0.3)), 0.02); } }
                b.col(GLASS).mat(mat::WINDOW).pane(at + vec3(w * 0.5 + 0.045, 0.16, l * 0.17), 0.0, l * 0.52, 0.30);
                for i in 0..6 { let z = at.z - l * 0.10 + i as f32 * l * 0.092; b.col(if i % 2 == 0 { 0x8f3b30 } else { 0xe9e0cc }); let x = at.x + w * 0.5; cloth(b, [vec3(x, 0.66, z + l * 0.092), vec3(x + 0.28, 0.50, z + l * 0.092), vec3(x + 0.28, 0.50, z), vec3(x, 0.66, z)]); }
                chimney(b, eave + vec3(-w * 0.34, 0.05, l * 0.34), 0.42, 0.16, stack);
            }
        }
        return;
    }
    let ridge = |b: &mut Builder, rh: f32, l: f32| { b.col(k.roof2).beam(eave + vec3(0.0, rh + 0.02, -l * 0.5 - 0.1), eave + vec3(0.0, rh + 0.02, l * 0.5 + 0.1), if e == 0 { 0.10 } else { 0.055 }); };
    match v {
        3 => {
            // A second gable looks out over the street.
            let rh = w * [0.62, 0.60, 0.58, 0.62][e as usize];
            b.gable(eave, w, l, rh, over, k.roof, gablet);
            ridge(b, rh, l);
            let (bw, out, z, y0, ry) = (l * 0.46, 0.18, l * 0.17, if e >= 1 { h * 0.46 } else { 0.0 }, rh * 0.80);
            b.col(k.wall).boxy(at + vec3(w * 0.5 + out * 0.5 - 0.02, y0, z), vec3(out + 0.04, h - y0, bw));
            if y0 > 0.0 { b.col(k.trim).boxy(at + vec3(w * 0.5 + out * 0.5, y0 - 0.03, z), vec3(out + 0.06, 0.05, bw + 0.05)); for s in [1.0f32, -1.0] { b.beam(at + vec3(w * 0.5, y0 - 0.24, z + s * bw * 0.40), at + vec3(w * 0.5 + out, y0 - 0.02, z + s * bw * 0.40), 0.045); } }
            let (x0, x1) = (w * 0.5 * (1.0 - ry / rh) - 0.05, w * 0.5 + out);
            b.at(eave + vec3((x0 + x1) * 0.5, 0.0, z), FRAC_PI_2, |s| { s.gable(Vec3::ZERO, bw, x1 - x0, ry, over * 0.7, k.roof2, gablet); });
            if e <= 2 { b.col(k.trim); for s in [1.0f32, -1.0] { b.boxy(at + vec3(x1, y0, z + s * bw * 0.5), vec3(0.06, h - y0, 0.06)).beam(eave + vec3(x1 + 0.012, 0.0, z + s * bw * 0.48), eave + vec3(x1 + 0.012, ry * 0.94, z), 0.045); } b.boxy(eave + vec3(x1, -0.05, z), vec3(0.05, 0.06, bw)); }
            window(b, at + vec3(x1 + 0.012, y0 + (h - y0) * 0.24, z), 0.0, 0.24, (h - y0) * 0.42, k.trim);
            if e >= 2 { window(b, eave + vec3(x1 + 0.012, ry * 0.24, z), 0.0, 0.14, 0.16, k.trim); }
            if e >= 1 { chimney(b, eave + vec3(-w * 0.2, rh * 0.35, -l * 0.28), rh * 0.55 + 0.24, 0.16, stack); }
            b.col(WOOD).boxy(vec3(0.80, 0.14, -0.62), vec3(0.14, 0.03, 0.40)).boxy(vec3(0.80, 0.0, -0.76), vec3(0.10, 0.14, 0.04)).boxy(vec3(0.80, 0.0, -0.48), vec3(0.10, 0.14, 0.04));
        }
        4 => {
            // A roof that comes down on all four sides, with eyes in it.
            let (rh, o) = (w * [0.70, 0.68, 0.60, 0.56][e as usize], over * 1.5);
            b.col(k.roof).hip(eave - Vec3::Y * 0.06, w + o * 2.0, l + o * 2.0, rh + 0.06, l * 0.36).col(k.roof2).beam(eave + vec3(0.0, rh + 0.01, -l * 0.19), eave + vec3(0.0, rh + 0.01, l * 0.19), if e < 2 { 0.11 } else { 0.06 });
            for z in if e >= 2 { vec![-0.21f32, 0.21] } else { vec![0.0f32] } {
                let d = eave + vec3(w * 0.36, rh * 0.10, z * l);
                b.col(k.wall).boxy(d, vec3(0.24, 0.20, 0.26));
                b.at(d + vec3(-0.06, 0.20, 0.0), FRAC_PI_2, |s| { s.gable(Vec3::ZERO, 0.26, 0.38, 0.15, 0.05, k.roof2, k.wall); });
                window(b, d + vec3(0.125, 0.02, 0.0), 0.0, 0.14, 0.15, k.trim);
            }
            chimney(b, eave + vec3(-0.10, rh * 0.62, if e >= 2 { 0.0 } else { l * 0.12 }), rh * 0.38 + 0.26, 0.19, stack);
            // Roses or beans climb beside the door.
            for i in 0..5 { let y = 0.12 + i as f32 * 0.15; if y > h - 0.05 { break; } b.col(0x5f7f3a).mat(mat::LEAF).blob(at + vec3(w * 0.5 + 0.05, y, -l * 0.42 + 0.03 * (i % 2) as f32), vec3(0.06, 0.09, 0.08), 3, 5, 0.3); }
        }
        _ => {
            // A lean-to at one end: a byre in early times, a kitchen later.
            let rh = w * [0.62, 0.60, 0.58, 0.62][e as usize];
            b.gable(eave, w, l, rh, over, k.roof2, gablet);
            ridge(b, rh, l);
            let (z0, z1, lw) = (l * 0.5, l * 0.5 + 0.33, w * 0.84);
            let (y0, y1) = (h * 0.52, h * 0.52 + 0.24);
            let x = at.x - w * 0.05;
            b.col(k.wall2).boxy(vec3(x, 0.0, (z0 + z1) * 0.5 - 0.02), vec3(lw, y0, z1 - z0 + 0.02));
            for s in [1.0f32, -1.0] { let q = |y: f32, z: f32| vec3(x + s * lw * 0.5, y, z); if s > 0.0 { b.tri(q(y0, z1 - 0.01), q(y0, z0), q(y1, z0)); } else { b.tri(q(y0, z0), q(y0, z1 - 0.01), q(y1, z0)); } }
            b.col(k.roof);
            sheet(b, [vec3(x - lw * 0.5 - 0.06, y0 - 0.06, z1 + 0.09), vec3(x + lw * 0.5 + 0.06, y0 - 0.06, z1 + 0.09), vec3(x + lw * 0.5 + 0.06, y1, z0), vec3(x - lw * 0.5 - 0.06, y1, z0)], 0.05);
            if e < 2 { b.col(DARK).pane(vec3(x + lw * 0.5 + 0.012, 0.0, (z0 + z1) * 0.5), 0.0, 0.24, y0 * 0.86); sheaf(b, vec3(0.80, 0.0, 0.92)); sheaf(b, vec3(0.70, 0.0, 0.74)); }
            else { window(b, vec3(x + lw * 0.5 + 0.01, y0 * 0.42, (z0 + z1) * 0.5), 0.0, 0.15, y0 * 0.36, k.trim); barrel(b, vec3(0.78, 0.0, 0.86)); }
            // A roof over the step.
            let d = at + vec3(w * 0.5, 0.0, -l * 0.23);
            b.col(k.trim).beam(d + vec3(0.26, 0.0, 0.19), d + vec3(0.26, 0.54, 0.19), 0.04).beam(d + vec3(0.26, 0.0, -0.19), d + vec3(0.26, 0.54, -0.19), 0.04).col(k.roof);
            sheet(b, [d + vec3(0.02, 0.66, 0.27), d + vec3(0.33, 0.52, 0.27), d + vec3(0.33, 0.52, -0.27), d + vec3(0.02, 0.66, -0.27)], 0.03);
            if e >= 1 { chimney(b, eave + vec3(-w * 0.2, rh * 0.35, -l * 0.26), rh * 0.55 + 0.22, 0.16, stack); }
        }
    }
}

// ---- Tazgar: felt tents, then flat roofs to live on ----------------------------------------------------------------

/// A felt tent with walls `h` high.
fn yurt(b: &mut Builder, k: &Kit, at: Vec3, r: f32, h: f32, steep: f32, band: u32) -> f32 {
    let n = 12;
    b.col(k.wall).lathe(at, n, &[(r, 0.0), (r * 1.02, h * 0.5), (r * 0.98, h)], true).col(k.trim).lathe(at, n, &[(r * 1.015, h * 0.80), (r * 1.01, h * 0.96)], true).col(band).lathe(at, n, &[(r * 1.02, h * 0.10), (r * 1.03, h * 0.20)], true);
    let rh = r * steep;
    b.col(k.roof).lathe(at + Vec3::Y * h, n, &[(r * 1.08, -0.03), (r * 0.62, rh * 0.52), (r * 0.18, rh * 0.96)], true);
    b.col(k.roof2); for i in 0..n / 2 { let a = i as f32 / (n / 2) as f32 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(at + Vec3::Y * (h - 0.02) + d * r * 1.08, at + Vec3::Y * (h + rh * 0.56) + d * r * 0.62, 0.028); }
    door(b, at + vec3(r * 1.02, 0.0, 0.0), 0.0, (r * 0.42).min(0.26), h * 0.80, k.trim);
    b.vent(at + Vec3::Y * (h + rh));
    h + rh
}
fn tents(b: &mut Builder, k: &Kit, v: u32, at: Vec3, r: f32, h: f32) {
    let crown = |b: &mut Builder, at: Vec3, top: f32, r: f32| { b.col(k.trim).cyl(at + Vec3::Y * (top - r * 0.07), r * 0.24, r * 0.20, 0.07, 8).col(DARKWOOD).cyl(at + Vec3::Y * (top - r * 0.06), r * 0.15, r * 0.15, 0.075, 8); };
    match v {
        3 => {
            // Shade in front of the door, and a rug under it.
            let top = yurt(b, k, at, r, h, 0.62, 0x3a7b80);
            crown(b, at, top, r);
            let x = at.x + r * 0.95;
            b.col(DARKWOOD).beam(vec3(x + 0.42, 0.0, 0.34), vec3(x + 0.40, 0.56, 0.34), 0.035).beam(vec3(x + 0.42, 0.0, -0.34), vec3(x + 0.40, 0.56, -0.34), 0.035);
            for i in 0..4 { let z = -0.38 + i as f32 * 0.19; b.col(if i % 2 == 0 { 0xa8553a } else { 0xe6dcc4 }); cloth(b, [vec3(x - 0.04, h * 1.02, z + 0.19), vec3(x + 0.44, 0.55, z + 0.19), vec3(x + 0.44, 0.55, z), vec3(x - 0.04, h * 1.02, z)]); }
            b.col(0x8f3b30).boxy(vec3(x + 0.24, 0.0, 0.0), vec3(0.34, 0.015, 0.50)).col(0xd9b557).boxy(vec3(x + 0.24, 0.004, 0.0), vec3(0.26, 0.015, 0.40));
        }
        4 => {
            // Two tents of one family.
            let (big, small) = (at + vec3(0.0, 0.0, -0.20), at + vec3(-0.04, 0.0, 0.60));
            let top = yurt(b, k, big, r * 0.92, h, 0.62, 0xc9a24a);
            crown(b, big, top, r);
            let top = yurt(b, k, small, r * 0.56, h * 0.80, 0.72, 0xa8553a);
            crown(b, small, top, r * 0.6);
            b.col(DARKSTONE).cyl(vec3(0.84, 0.0, 0.40), 0.10, 0.09, 0.05, 7).col(FLAME).mat(mat::GLOW).blob(vec3(0.84, 0.07, 0.40), vec3(0.05, 0.08, 0.05), 3, 5, 0.4);
        }
        _ => {
            // A steep one whose poles cross above the smoke hole.
            let top = yurt(b, k, at, r * 0.96, h * 0.86, 1.05, 0x3a7b80);
            b.col(DARKWOOD); for i in 0..6 { let a = i as f32 / 6.0 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(at + d * r * 0.20 + Vec3::Y * (top - 0.10), at - d * r * 0.16 + Vec3::Y * (top + 0.26), 0.028); }
            b.col(BANNER).mat(mat::BANNER); let p = at + vec3(0.0, top + 0.20, 0.0); b.tri(p, p + vec3(0.0, 0.14, 0.0), p + vec3(0.0, 0.05, 0.30)).tri(p, p + vec3(0.0, 0.05, 0.30), p + vec3(0.0, 0.14, 0.0));
            crate_(b, vec3(0.74, 0.0, -0.58), 0.18); barrel(b, vec3(0.80, 0.0, -0.36));
        }
    }
}
/// A closed balcony of carved wood under the roof.
fn bay(b: &mut Builder, k: &Kit, p: Vec3) {
    b.col(k.trim).boxy(p + vec3(0.08, -0.05, 0.0), vec3(0.20, 0.05, 0.54)).col((DARKWOOD, mat::PLANK)).boxy(p + vec3(0.07, 0.0, 0.0), vec3(0.16, 0.36, 0.48));
    for i in 0..3 { b.col(GLASS).mat(mat::WINDOW).pane(p + vec3(0.155, 0.10, -0.15 + i as f32 * 0.15), 0.0, 0.10, 0.19); }
    for s in [1.0f32, -1.0] { b.col(GLASS).mat(mat::WINDOW).pane(p + vec3(0.07, 0.10, s * 0.245), s * FRAC_PI_2, 0.09, 0.19).col(DARKWOOD).beam(p + vec3(0.0, -0.20, s * 0.20), p + vec3(0.15, -0.04, s * 0.20), 0.04); }
    b.col(k.roof); sheet(b, [p + vec3(-0.01, 0.46, 0.30), p + vec3(0.22, 0.35, 0.30), p + vec3(0.22, 0.35, -0.30), p + vec3(-0.01, 0.46, -0.30)], 0.03);
}
#[allow(clippy::too_many_arguments)]
fn tazgar(b: &mut Builder, k: &Kit, e: u8, v: u32, at: Vec3, w: f32, l: f32, h: f32) {
    let y = adobe(b, k, e, at, w, l, h, false);
    let deck = at + Vec3::Y * (y + 0.09);
    match v {
        3 => {
            // A tower catches the wind and leads it down into the rooms.
            let t = deck + vec3(-w * 0.22, -0.05, -l * 0.24);
            b.col(k.wall).block(t, vec3(0.40, 0.86, 0.40), vec2(0.90, 0.90)).col(k.wall2).boxy(t + Vec3::Y * 0.86, vec3(0.43, 0.06, 0.43)).boxy(t + Vec3::Y * 0.34, vec3(0.41, 0.04, 0.41));
            for i in 0..4 { let a = i as f32 * FRAC_PI_2; let (d, side) = (vec3(a.cos(), 0.0, a.sin()), vec3(-a.sin(), 0.0, a.cos())); for s in [-0.085f32, 0.085] { b.col(DARK).pane(t + d * 0.193 + side * s + Vec3::Y * 0.45, a, 0.085, 0.32); } }
            cupola(b, k, e, deck + vec3(0.02, -0.04, l * 0.20), 0.29);
            for s in [1.0f32, -1.0] { b.col(k.trim).boxy(deck + vec3(w * 0.46, -0.01, s * l * 0.40), vec3(0.07, 0.10, 0.20)); }
        }
        4 => {
            // Three vaults side by side.
            let r = l * 0.155;
            for i in 0..3 { let z = (i as f32 - 1.0) * l * 0.315; vault(b, deck + vec3(0.0, -0.05, z), w * 0.94, r, r * 1.08, if i == 1 { k.roof2 } else { k.wall2 }, k.wall); b.col(DARK).pane(deck + vec3(w * 0.45 + 0.012, 0.02, z), 0.0, 0.11, 0.13); }
        }
        _ => {
            // A room on the roof; the rest is a terrace with shade, washing and pots. Steps lead up outside.
            let (rw, rl, rh) = (w * 0.56, l * 0.56, 0.50);
            let r = deck + vec3(-w * 0.17, -0.05, l * 0.17);
            b.col(k.wall).block(r, vec3(rw, rh, rl), vec2(0.96, 0.96)).col(k.trim).boxy(r + Vec3::Y * (rh - 0.07), vec3(rw * 0.98, 0.05, rl * 0.98)).col(k.wall2).boxy(r + Vec3::Y * rh, vec3(rw * 1.02, 0.06, rl * 1.02));
            if e >= 3 { b.col(k.roof2).dome(r + Vec3::Y * (rh + 0.06), rw.min(rl) * 0.34, rw.min(rl) * 0.36, 10); }
            arch(b, r + vec3(rw * 0.485, 0.14, rl * 0.22), 0.0, 0.14, 0.22, k.trim);
            door(b, r + vec3(rw * 0.49, 0.03, -rl * 0.20), 0.0, 0.20, 0.36, k.trim);
            let (x0, x1) = (r.x + rw * 0.48, at.x + w * 0.46);
            b.col(DARKWOOD).beam(vec3(x1, deck.y - 0.05, l * 0.42), vec3(x1, deck.y + 0.36, l * 0.42), 0.03).beam(vec3(x1, deck.y - 0.05, l * 0.02), vec3(x1, deck.y + 0.36, l * 0.02), 0.03).col(0xb8543c);
            cloth(b, [vec3(x0, deck.y + 0.42, l * 0.44), vec3(x1 + 0.03, deck.y + 0.35, l * 0.44), vec3(x1 + 0.03, deck.y + 0.35, 0.0), vec3(x0, deck.y + 0.42, 0.0)]);
            washing(b, vec3(at.x - w * 0.36, deck.y - 0.05, -l * 0.34), vec3(at.x + w * 0.34, deck.y - 0.05, -l * 0.30));
            for (x, z, c) in [(0.40, -0.44, 0xb5653c), (0.30, -0.46, 0xc9a24a)] { b.col(c).lathe(vec3(at.x + w * x, deck.y - 0.03, l * z), 7, &[(0.04, 0.0), (0.065, 0.06), (0.035, 0.12)], true); }
            for i in 0..6 { let t = (i as f32 + 1.0) / 6.0; b.col(k.wall2).boxy(vec3(at.x + w * 0.42 - i as f32 * w * 0.15, 0.0, -l * 0.5 - 0.12), vec3(w * 0.15, y * t, 0.22)); }
        }
    }
    if e < 3 && v != 4 { b.col(k.trim).boxy(vec3(0.78, 0.0, 0.44), vec3(0.22, 0.02, 0.30)); }
}

// ---- Yrven: round houses in the woods ---------------------------------------------------------------------------

fn lodges(b: &mut Builder, k: &Kit, v: u32, at: Vec3, w: f32, l: f32) {
    let one = |b: &mut Builder, w: f32, l: f32, roof: (u32, u8)| {
        let (x, z, rh) = (w * 0.5, l * 0.5, w * 0.95);
        b.col(0x6b5a40).boxy(-Vec3::Y * DEEP, vec3(w * 0.92, DEEP, l * 0.92)).col(k.wall2).tri(vec3(-x * 0.86, 0., z * 0.9), vec3(x * 0.86, 0., z * 0.9), vec3(0., rh * 0.93, z * 0.9)).tri(vec3(x * 0.86, 0., -z * 0.9), vec3(-x * 0.86, 0., -z * 0.9), vec3(0., rh * 0.93, -z * 0.9));
        b.gable(Vec3::Y * 0.02, w, l, rh, 0.03, roof, k.wall2).vent(Vec3::Y * rh);
        b.col(k.trim); for s in [1.0f32, -1.0] { for zz in [-1.0f32, 1.0] { b.beam(vec3(s * x * 1.04, 0.0, zz * z * 1.05), vec3(-s * 0.12, rh * 1.14, zz * z * 1.05), 0.05); } }
        rh
    };
    match v {
        3 => {
            // A cross of two roofs.
            b.at(at, 0.0, |s| { one(s, w * 0.92, l, k.roof); });
            b.at(at + vec3(0.30, 0.0, 0.0), FRAC_PI_2, |s| { one(s, w * 0.66, w * 0.88, k.roof2); });
            b.col(DOOR).pane(at + vec3(0.30 + w * 0.44 * 0.9 + 0.012, 0.0, 0.0), 0.0, 0.26, 0.44);
        }
        4 => {
            // The gable looks to the street, with a door in it; hides dry beside it.
            b.at(at, FRAC_PI_2, |s| { one(s, l * 0.74, w * 1.02, k.roof); });
            b.col(k.trim).pane(at + vec3(w * 0.51 * 0.9 + 0.010, 0.0, 0.0), 0.0, 0.36, 0.54).col(DOOR).pane(at + vec3(w * 0.51 * 0.9 + 0.022, 0.0, 0.0), 0.0, 0.27, 0.47);
            let (p, q) = (vec3(0.52, 0.0, 0.88), vec3(-0.24, 0.0, 0.90));
            b.col(DARKWOOD).beam(p, p + Vec3::Y * 0.52, 0.04).beam(q, q + Vec3::Y * 0.52, 0.04).beam(p + Vec3::Y * 0.48, q + Vec3::Y * 0.48, 0.03);
            for (i, c) in [0x9a7450, 0xb08a60, 0x86603f].into_iter().enumerate() { let a = q.lerp(p, 0.16 + i as f32 * 0.27); let d = (p - q) * 0.19; b.col(c).quad(a + Vec3::Y * 0.14, a + d + Vec3::Y * 0.18, a + d + Vec3::Y * 0.48, a + Vec3::Y * 0.48).quad(a + d + Vec3::Y * 0.18, a + Vec3::Y * 0.14, a + Vec3::Y * 0.48, a + d + Vec3::Y * 0.48); }
        }
        _ => {
            // Low and long, under living moss, with a painted post at the door.
            b.at(at, 0.0, |s| { one(s, w * 0.96, l * 1.12, (0x66803c, mat::TURF)); });
            b.col(DOOR).boxy(at + vec3(w * 0.31, 0.0, 0.0), vec3(0.30, 0.48, 0.32));
            for (i, c) in [0xb8543c, 0xe0d2a8, 0x3f7a6a, 0xd0a040].into_iter().enumerate() { b.col(c).cyl(vec3(0.82, i as f32 * 0.17, 0.36), 0.055, 0.050, 0.17, 7); }
            b.col(k.trim).block(vec3(0.82, 0.68, 0.36), vec3(0.07, 0.10, 0.34), vec2(0.6, 0.5));
        }
    }
}
fn yrven(b: &mut Builder, k: &Kit, e: u8, v: u32, at: Vec3, r: f32, h: f32) {
    match v {
        3 => {
            // A large round and a small one, joined by a covered step.
            let (big, small) = (at + vec3(0.0, 0.0, -0.20), at + vec3(-0.06, 0.0, 0.58));
            roundhouse(b, k, e, big, r * 0.92, h, 1, false);
            roundhouse(b, k, e.min(2), small, r * 0.52, h * 0.82, 0, false);
        }
        4 => {
            // A gallery all around, with lanterns under the eaves.
            let lift = [0.0, 0.16, 0.26, 0.20, 0.12][e as usize] + 0.10;
            let p = at + Vec3::Y * 0.10;
            b.col(k.wall2).cyl(at + Vec3::Y * (lift - 0.05), r * 1.34, r * 1.34, 0.05, 8).col(k.trim);
            for i in 0..8 { let a = (i as f32 + 0.5) / 8.0 * TAU; let d = vec3(a.cos(), 0.0, a.sin()); b.beam(at + d * r * 1.26 - Vec3::Y * DEEP, at + d * r * 1.26 + Vec3::Y * lift, 0.055); }
            railing(b, at + Vec3::Y * lift, r * 1.28, 8, 0, 8, 0.24);
            roundhouse(b, k, e, p, r * 0.88, h, 0, false);
            for i in 0..3 { let a = 0.9 + i as f32 * 2.1; b.col(0xbfe3d6).mat(mat::GLOW).blob(at + vec3(a.cos() * r * 1.02, lift + h * 0.80, a.sin() * r * 1.02), Vec3::splat(0.05), 3, 5, 0.0); }
        }
        _ => {
            // The house stands around a living tree, whose crown is its second roof.
            let top = roundhouse(b, k, e.min(2), at, r * 0.96, h, 1, false);
            let mut c = at + Vec3::Y * (top - 0.42);
            b.col(0x6b5236).lathe(c, 7, &[(0.13, 0.0), (0.095, 0.50)], true);
            c.y += 0.48;
            for i in 0..5 { let a = i as f32 * 1.26 + 0.4; b.beam(c - Vec3::Y * 0.12, c + vec3(a.cos() * 0.50, 0.12, a.sin() * 0.50), 0.05); }
            for (i, (x, y, z, q)) in [(0.02, 0.42, 0.02, 0.50), (0.48, 0.10, 0.10, 0.38), (-0.40, 0.14, 0.30, 0.40), (0.04, 0.12, -0.50, 0.40), (0.14, 0.16, 0.52, 0.36), (-0.42, 0.08, -0.24, 0.37), (0.30, 0.30, -0.26, 0.34)].into_iter().enumerate() { b.col([0x6f9440, 0x5f8638, 0x7f9f4c][i % 3]).mat(mat::LEAF).blob(c + vec3(x, y, z), vec3(q, q * 0.72, q), 5, 8, 0.36); }
        }
    }
    if v != 4 { b.col(DARKWOOD).beam(vec3(0.86, 0.0, -0.46), vec3(0.86, 0.58, -0.46), 0.035).beam(vec3(0.86, 0.56, -0.46), vec3(0.74, 0.60, -0.46), 0.025).col(0xbfe3d6).mat(mat::GLOW).blob(vec3(0.74, 0.52, -0.46), Vec3::splat(0.05), 3, 5, 0.0); }
}

// ---- Skarn: stone upon stone ---------------------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
fn skarn(b: &mut Builder, k: &Kit, e: u8, v: u32, at: Vec3, w: f32, l: f32, h: f32) {
    keep(b, k, e, at, w, l, h);
    let top = at + Vec3::Y * h;
    let seams = |b: &mut Builder, y: f32, w: f32, l: f32| if e >= 3 { b.col(k.trim).mat(mat::METAL).boxy(at + Vec3::Y * y, vec3(w, 0.04, l)); };
    match v {
        3 => {
            // A round tower at the corner keeps watch.
            b.col(k.roof).block(top, vec3(w * 0.98, 0.09, l * 1.0), vec2(0.97, 0.97)).col(k.roof2).hip(top + Vec3::Y * 0.09, w * 0.90, l * 0.92, w * 0.27, l * 0.42);
            seams(b, h - 0.05, w * 0.955, l * 0.97);
            let t = at + vec3(w * 0.30, 0.0, l * 0.36);
            let th = h + 0.52;
            b.col(k.wall2).cyl(t, 0.31, 0.30, 0.14, 9).col(k.wall).lathe(t + Vec3::Y * 0.14, 9, &[(0.285, 0.0), (0.235, th - 0.14)], true).col(k.wall2).lathe(t + Vec3::Y * th, 9, &[(0.25, -0.03), (0.30, 0.03), (0.30, 0.10), (0.0, 0.10)], true);
            b.col(k.roof2).lathe(t + Vec3::Y * (th + 0.10), 9, &[(0.32, 0.0), (0.12, 0.26), (0.015, 0.46)], true);
            for (a, y) in [(0.25f32, 0.40), (-0.35, 0.72), (1.55, 0.62), (2.6, 0.78)] { window(b, t + vec3(a.cos(), 0.0, a.sin()) * 0.262 + Vec3::Y * th * y, a, 0.075, 0.20, k.wall2); }
            chimney(b, top + vec3(-w * 0.28, 0.0, -l * 0.28), 0.56, 0.19, k.wall2);
        }
        4 => {
            // A long house under one heavy roof, with a hearth at each end.
            let rh = w * 0.46;
            b.gable(top, w * 0.92, l * 0.96, rh, 0.09, k.roof, k.wall2);
            b.col(k.wall2); for s in [1.0f32, -1.0] { for i in 0..4 { let t = i as f32 / 4.0; b.boxy(top + vec3(0.0, rh * t - 0.02, s * l * 0.485), vec3(w * 0.94 * (1.0 - t) + 0.12, rh * 0.25 + 0.07, 0.10)); } }
            for s in [1.0f32, -1.0] { b.vent(top + vec3(0.0, rh * 0.8 + 0.47, s * l * 0.455)).boxy(top + vec3(0.0, rh * 0.8, s * l * 0.455), vec3(0.24, 0.42, 0.20)).col(DARKSTONE).boxy(top + vec3(0.0, rh * 0.8 + 0.42, s * l * 0.455), vec3(0.29, 0.05, 0.25)).col(k.wall2); }
            if e >= 3 { for i in 0..3 { let z = (i as f32 - 1.0) * l * 0.24; b.col(k.trim).mat(mat::METAL).beam(top + vec3(w * 0.48, 0.045, z), top + vec3(0.0, rh + 0.06, z), 0.035).beam(top + vec3(-w * 0.48, 0.045, z), top + vec3(0.0, rh + 0.06, z), 0.035); } }
        }
        _ => {
            // Storey upon storey, each a step narrower, and a fire basket on top.
            let (h1, h2) = (h * 0.46, h * 0.36);
            b.col(k.roof).block(top, vec3(w * 0.98, 0.08, l), vec2(0.97, 0.97)).col(k.wall).block(top + Vec3::Y * 0.08, vec3(w * 0.74, h1, l * 0.74), vec2(0.90, 0.90)).col(k.roof).block(top + Vec3::Y * (0.08 + h1), vec3(w * 0.72, 0.07, l * 0.72), vec2(0.96, 0.96));
            b.col(k.wall2).block(top + Vec3::Y * (0.15 + h1), vec3(w * 0.48, h2, l * 0.48), vec2(0.88, 0.88)).col(k.roof2).block(top + Vec3::Y * (0.15 + h1 + h2), vec3(w * 0.50, 0.07, l * 0.50), vec2(0.96, 0.96));
            seams(b, h - 0.05, w * 0.955, l * 0.97);
            for s in [-0.17f32, 0.17] { window(b, top + vec3(w * 0.355, 0.08 + h1 * 0.34, s * l), 0.0, 0.09, h1 * 0.40, k.wall2); }
            for s in [1.0f32, -1.0] { window(b, top + vec3(0.0, 0.08 + h1 * 0.34, s * l * 0.355), s * FRAC_PI_2, 0.09, h1 * 0.40, k.wall2); }
            let f = top + Vec3::Y * (0.22 + h1 + h2);
            b.col(IRON).mat(mat::METAL).lathe(f, 6, &[(0.05, 0.0), (0.10, 0.10)], false).col(FLAME).mat(mat::GLOW).blob(f + Vec3::Y * 0.11, vec3(0.07, 0.09, 0.07), 3, 5, 0.4);
            // Buttresses hold the foot.
            b.col(k.wall2); for s in [-0.30f32, 0.30] { b.block(at + vec3(-w * 0.52, 0.0, s * l), vec3(0.20, h * 0.74, 0.18), vec2(0.35, 0.8)); }
            chimney(b, top + vec3(-w * 0.36, 0.0, l * 0.36), h1 + 0.22, 0.16, k.wall2);
        }
    }
}

// ---- the age of steam ----------------------------------------------------------------------------------------------

/// What the age of steam adds to every house: iron, glass and gas light.
pub(super) fn steam(b: &mut Builder, c: Culture, v: u32, at: Vec3, w: f32, l: f32) {
    let k = painted(c, 4, v);
    let h = wall_height(c, 4, 0.74);
    if c == Culture::Tazgar {
        if v != 0 && v != 4 { bay(b, &k, at + vec3(w * 0.485, 0.09 + h * 0.52, if v == 2 { l * 0.24 } else { 0.0 })); }
        // A tank on the roof gives water under pressure.
        if v == 1 || v == 4 { let t = at + vec3(-w * 0.26, h + 0.16, -l * 0.28); b.col(IRON).mat(mat::METAL); for (x, z) in [(0.1, 0.1), (0.1, -0.1), (-0.1, 0.1), (-0.1, -0.1)] { b.beam(t + vec3(x, 0.0, z), t + vec3(x, if v == 4 { 0.42 } else { 0.22 }, z), 0.03); } let t = t + Vec3::Y * if v == 4 { 0.40 } else { 0.20 }; b.col((0x8a4f36, mat::METAL)).cyl(t, 0.17, 0.17, 0.26, 10).col(IRON).mat(mat::METAL).lathe(t, 10, &[(0.178, 0.05), (0.178, 0.08)], true).lathe(t, 10, &[(0.178, 0.18), (0.178, 0.21)], true).lathe(t + Vec3::Y * 0.26, 10, &[(0.18, 0.0), (0.0, 0.08)], false); }
    }
    // Gas light beside every other door.
    if v.is_multiple_of(2) {
        let p = vec3(0.90, 0.0, if v == 2 { 0.62 } else { -0.60 });
        b.col(IRON).mat(mat::METAL).lathe(p, 7, &[(0.055, 0.0), (0.045, 0.06), (0.020, 0.10), (0.016, 0.74)], true).beam(p + vec3(0.0, 0.66, -0.07), p + vec3(0.0, 0.66, 0.07), 0.016);
        b.col(0xffe2a0).mat(mat::GLOW).lathe(p + Vec3::Y * 0.74, 6, &[(0.035, 0.0), (0.055, 0.11)], false).col(IRON).mat(mat::METAL).lathe(p + Vec3::Y * 0.85, 6, &[(0.07, 0.0), (0.0, 0.07)], false);
    }
}
/// A factory: a hall of pillars and tall windows under a saw-tooth roof, with a boiler house, stacks and a yard.
pub(super) fn factory(b: &mut Builder, k: &Kit, c: Culture) {
    let o = vec3(-0.15, 0.0, 0.0);
    let (w, l, h) = (1.9, 2.4, 1.0);
    let brick = if c == Culture::Skarn { DARKSTONE } else { 0x96503c };
    b.col(k.wall2).boxy(o, vec3(w + 0.1, 0.12, l + 0.1)).col(k.wall).boxy(o + Vec3::Y * 0.12, vec3(w, h, l)).col(k.wall2);
    for s in [1.0f32, -1.0] {
        for i in 0..6 { b.boxy(o + vec3(s * w * 0.5, 0.12, (i as f32 / 5.0 - 0.5) * (l - 0.08)), vec3(0.09, h, 0.10)); }
        for i in 0..5 { b.boxy(o + vec3((i as f32 / 4.0 - 0.5) * (w - 0.08), 0.12, s * l * 0.5), vec3(0.10, h, 0.09)); }
    }
    b.col(k.trim).boxy(o + Vec3::Y * (h + 0.05), vec3(w + 0.15, 0.08, l + 0.15));
    for i in 0..5 { let z = (i as f32 - 2.0) * 0.464; if i != 2 { arch(b, o + vec3(w * 0.5, 0.34, z), 0.0, 0.23, 0.54, k.trim); } arch(b, o + vec3(-w * 0.5, 0.34, z), PI, 0.23, 0.54, k.trim); }
    for i in 0..4 { let x = (i as f32 - 1.5) * 0.455; for s in [1.0f32, -1.0] { if s > 0.0 && i < 2 { continue; } arch(b, o + vec3(x, 0.34, s * l * 0.5), s * FRAC_PI_2, 0.23, 0.54, k.trim); } }
    // The gate under a clock, and the colours of the state above it.
    let g = o + vec3(w * 0.5, 0.0, 0.0);
    b.col(k.wall2).boxy(g + vec3(0.03, 0.0, 0.0), vec3(0.10, 0.98, 0.62)).col(k.wall).boxy(g + vec3(0.0, h + 0.10, 0.0), vec3(0.16, 0.30, 0.62));
    b.at(g + vec3(0.0, h + 0.40, 0.0), FRAC_PI_2, |s| { s.gable(Vec3::ZERO, 0.62, 0.16, 0.20, 0.03, k.roof, k.wall); });
    b.col(k.trim).pane(g + vec3(0.086, h + 0.16, 0.0), 0.0, 0.21, 0.21).col(0xf1e6c8).mat(mat::GLOW).pane(g + vec3(0.092, h + 0.18, 0.0), 0.0, 0.17, 0.17).col(DARK).beam(g + vec3(0.10, h + 0.265, 0.0), g + vec3(0.10, h + 0.33, 0.0), 0.014).beam(g + vec3(0.10, h + 0.265, 0.0), g + vec3(0.10, h + 0.28, 0.05), 0.014);
    b.col(k.trim).pane(g + vec3(0.085, 0.04, 0.0), 0.0, 0.50, 0.66).col((DOOR, mat::PLANK)).pane(g + vec3(0.095, 0.04, 0.0), 0.0, 0.42, 0.60).col(BANNER).mat(mat::BANNER).pane(g + vec3(0.088, 0.78, 0.0), 0.0, 0.54, 0.14);
    // Saw-tooth roof: seamed iron to the south, glass to the north.
    let (x0, x1, y0, y1) = (o.x - w * 0.5 - 0.03, o.x + w * 0.5 + 0.03, h + 0.13, h + 0.54);
    let iron = if c == Culture::Yrven { 0x4f7a68 } else { 0x59626b };
    for i in 0..4 {
        let z = -1.2 + i as f32 * 0.6;
        b.col((iron, mat::PLAIN)).quad(vec3(x0, y0, z + 0.6), vec3(x1, y0, z + 0.6), vec3(x1, y1, z), vec3(x0, y1, z)).col(dim((iron, mat::PLAIN), 0.80));
        for j in 0..7 { let x = x0 + (j as f32 + 0.5) / 7.0 * (x1 - x0); b.beam(vec3(x, y0 + 0.010, z + 0.6), vec3(x, y1 + 0.010, z), 0.022); }
        b.beam(vec3(x0, y1, z), vec3(x1, y1, z), 0.05);
        b.col(GLASS).mat(mat::WINDOW).quad(vec3(x1, y0, z), vec3(x0, y0, z), vec3(x0, y1, z), vec3(x1, y1, z)).col(k.trim);
        for j in 0..8 { let x = x0 + j as f32 / 7.0 * (x1 - x0); b.beam(vec3(x, y0, z - 0.012), vec3(x, y1, z - 0.012), 0.024); }
        b.col(k.wall).tri(vec3(x1 - 0.03, y0, z + 0.6), vec3(x1 - 0.03, y0, z), vec3(x1 - 0.03, y1, z)).tri(vec3(x0 + 0.03, y0, z), vec3(x0 + 0.03, y0, z + 0.6), vec3(x0 + 0.03, y1, z));
    }
    for (x, z, h) in [(-0.72, -0.80, 2.7), (-0.72, 0.30, 2.35)] {
        b.col(brick).lathe(vec3(x, 0.8, z), 9, &[(0.19, 0.0), (0.12, h - 0.8), (0.15, h - 0.74), (0.15, h - 0.68), (0.0, h - 0.68)], true).col(0xded5c2).lathe(vec3(x, 0.8, z), 9, &[(0.142, h - 1.15), (0.136, h - 1.03)], true);
        b.vent(vec3(x, h + 0.14, z)).col(IRON).mat(mat::METAL); for t in [0.45f32, 0.66] { let r = 0.19 - 0.07 * t + 0.008; b.lathe(vec3(x, 0.8 + (h - 0.8) * t, z), 9, &[(r, 0.0), (r - 0.003, 0.035)], true); }
    }
    // The boiler lies in a shed of its own and feeds the stacks.
    let s = vec3(-0.62, 0.0, l * 0.5 + 0.20);
    b.col(k.wall2).boxy(s, vec3(0.94, 0.42, 0.36)).col((iron, mat::PLAIN));
    sheet(b, [s + vec3(-0.52, 0.42, 0.22), s + vec3(0.52, 0.42, 0.22), s + vec3(0.52, 0.62, -0.16), s + vec3(-0.52, 0.62, -0.16)], 0.03);
    b.col((0x8a4f36, mat::METAL)).limb(s + vec3(0.40, 0.22, 0.02), s + vec3(0.92, 0.22, 0.02), 0.15, 0.15, 1.0, 9).col(IRON).mat(mat::METAL).pipe(s + vec3(0.78, 0.34, 0.02), s + vec3(0.78, 0.86, 0.02), 0.035, 0.035, 1.0, 6).pipe(s + vec3(0.78, 0.86, 0.02), s + vec3(0.78, 0.86, -0.22), 0.035, 0.035, 1.0, 6);
    b.col(IRON).mat(mat::METAL).cyl(vec3(0.42, h + 0.20, 0.30), 0.10, 0.10, 0.52, 9).lathe(vec3(0.42, h + 0.76, 0.30), 9, &[(0.17, 0.0), (0.0, 0.09)], false);
    // Coal behind the hall, goods in front of it.
    b.col(0x3b383b).blob(vec3(-1.30, 0.02, -0.46), vec3(0.22, 0.20, 0.36), 5, 9, 0.35).blob(vec3(-1.27, 0.0, 0.02), vec3(0.16, 0.12, 0.22), 4, 8, 0.35);
    // Single lumps catch the light, or the heap would be a hole in the ground.
    for (i, (x, y, z)) in [(-1.40, 0.15, -0.60), (-1.26, 0.20, -0.42), (-1.36, 0.14, -0.28), (-1.20, 0.13, -0.62), (-1.24, 0.11, 0.06), (-1.14, 0.03, -0.24)].into_iter().enumerate() { b.col([0x5a565a, 0x4b484c][i % 2]).blob(vec3(x, y, z), vec3(0.055, 0.040, 0.050), 3, 6, 0.4); }
    crate_(b, vec3(1.08, 0.0, 0.66), 0.24); crate_(b, vec3(1.12, 0.0, 0.95), 0.19); crate_(b, vec3(1.06, 0.24, 0.68), 0.17); barrel(b, vec3(1.10, 0.0, -0.62)); barrel(b, vec3(1.16, 0.0, -0.82)); barrel(b, vec3(0.98, 0.0, -0.80));
    for z in [-0.46f32, 0.42] { let p = vec3(1.30, 0.0, z); b.col(IRON).mat(mat::METAL).lathe(p, 7, &[(0.055, 0.0), (0.045, 0.06), (0.020, 0.10), (0.016, 0.74)], true).col(0xffe2a0).mat(mat::GLOW).lathe(p + Vec3::Y * 0.74, 6, &[(0.035, 0.0), (0.055, 0.11)], false).col(IRON).mat(mat::METAL).lathe(p + Vec3::Y * 0.85, 6, &[(0.07, 0.0), (0.0, 0.07)], false); }
}
