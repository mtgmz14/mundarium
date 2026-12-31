//! The great works, one for every people. A town builds one in decades and it can be seen from the other end of the land.
//! Each of them exists whole, on its way up and as a ruin; all look towards +X, where the town lies.
use super::mesh::*;
use super::models::*;
use super::shells::*;
use glam::{Affine3A, Quat, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// How a great work is looked at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look { Whole, /** From far away: without the small things. */ Far, Rising, Fallen }

const GOLD: (u32, u8) = (0xd9b04f, mat::METAL);

pub fn wonder(c: Culture, look: Look) -> Mesh {
    mesh(|b| {
        b.seed(c as u32 * 991 + 17);
        match (c, look) {
            (Culture::Halmar, Look::Fallen) => abbey(b),
            (Culture::Tazgar, Look::Fallen) => toppled(b),
            (Culture::Yrven, Look::Fallen) => snag(b),
            (Culture::Skarn, Look::Fallen) => broken_giant(b),
            // What is still being built shows its inside where it ends.
            (Culture::Halmar, Look::Rising) => { b.lined(0.62, |b| cathedral(b, false)); }
            (Culture::Tazgar, Look::Rising) => { b.lined(0.42, |b| steed(b, false)); }
            (Culture::Halmar, _) => cathedral(b, look == Look::Whole),
            (Culture::Tazgar, _) => steed(b, look == Look::Whole),
            (Culture::Yrven, _) => elder(b, look),
            (Culture::Skarn, _) => guardian(b, look),
        }
        if look == Look::Rising { b.rising(); }
    })
}

// ---- Halmar: the harvest cathedral ----------------------------------------------------------------------------

const PALE: (u32, u8) = (0xd6caae, mat::STONE); const PLINTH: (u32, u8) = (0xb3a78f, mat::STONE); const EDGE: (u32, u8) = (0xece2ca, 0);
const TILES: (u32, u8) = (0xa8573f, mat::TILE); const TILES2: (u32, u8) = (0x8f4835, mat::TILE); const COPPER: (u32, u8) = (0x7fa793, mat::PLANK);

/// A round window of many colours.
fn rose(b: &mut Builder, c: Vec3, yaw: f32, r: f32) {
    b.at(c, yaw, |q| {
        let n = 12;
        let p = |i: usize, r: f32, x: f32| { let a = i as f32 / n as f32 * TAU; vec3(x, a.cos() * r, a.sin() * r) };
        for i in 0..n { q.col(EDGE).tri(vec3(0.012, 0., 0.), p(i, r * 1.2, 0.012), p(i + 1, r * 1.2, 0.012)); }
        for i in 0..n { q.col([0x31414f, 0x5a3f4a, 0x3f5a52][i % 3]).mat(mat::WINDOW).quad(p(i + 1, r * 0.30, 0.026), p(i, r * 0.30, 0.026), p(i, r, 0.026), p(i + 1, r, 0.026)); }
        for i in 0..6 { q.col(EDGE).beam(p(i * 2, r * 0.28, 0.03), p(i * 2, r, 0.03), 0.028); }
        for i in 0..n { q.col(GOLD).tri(vec3(0.034, 0., 0.), p(i, r * 0.28, 0.034), p(i + 1, r * 0.28, 0.034)); }
    });
}
/// A portal in three steps.
fn portal(b: &mut Builder, c: Vec3, yaw: f32, w: f32, h: f32, frame: [(u32, u8); 2]) {
    b.at(c, yaw, |q| for (i, col) in [(0, frame[0]), (1, frame[1]), (2, (DOOR, mat::PLANK))] {
        let (z, x, h) = (w * (0.5 - i as f32 * 0.11), 0.014 * (i + 1) as f32, h * (1.0 - i as f32 * 0.09));
        let y = h * 0.60;
        q.col(col).quad(vec3(x, 0., z), vec3(x, 0., -z), vec3(x, y, -z), vec3(x, y, z)).tri(vec3(x, y, z), vec3(x, y, -z), vec3(x, h, 0.0))
            .tri(vec3(x, y, z), vec3(x, h, 0.0), vec3(x, y + (h - y) * 0.70, z * 0.66)).tri(vec3(x, y, -z), vec3(x, y + (h - y) * 0.70, -z * 0.66), vec3(x, h, 0.0));
    });
}
/// Low roof leaning against a wall, along x from `x0` to `x1`; `s` is the side of z it lies on.
fn lean(b: &mut Builder, x: (f32, f32), z: (f32, f32), y: (f32, f32), s: f32, roof: (u32, u8), end: (u32, u8)) {
    let p = |x: f32, y: f32, z: f32| vec3(x, y, z * s);
    let ((x0, x1), (zi, zo), (y0, y1)) = (x, z, y);
    b.col(roof);
    if s > 0.0 { b.quad(p(x0, y0, zo), p(x1, y0, zo), p(x1, y1, zi), p(x0, y1, zi)); } else { b.quad(p(x1, y0, zo), p(x0, y0, zo), p(x0, y1, zi), p(x1, y1, zi)); }
    b.col(end);
    let zw = zo - 0.08;
    if s > 0.0 { b.tri(p(x1, y0, zw), p(x1, y0, zi), p(x1, y1, zi)).tri(p(x0, y0, zi), p(x0, y0, zw), p(x0, y1, zi)); } else { b.tri(p(x1, y0, zi), p(x1, y0, zw), p(x1, y1, zi)).tri(p(x0, y0, zw), p(x0, y0, zi), p(x0, y1, zi)); }
}
/// A gilded ear of corn on top of a tower.
fn finial(b: &mut Builder, c: Vec3, s: f32) { b.col(GOLD).lathe(c, 6, &[(0.03 * s, 0.0), (0.03 * s, 0.16 * s), (0.085 * s, 0.26 * s), (0.075 * s, 0.40 * s), (0.0, 0.72 * s)], true); }

fn cathedral(b: &mut Builder, fine: bool) {
    b.col(PLINTH).boxy(vec3(-0.05, 0.0, 0.0), vec3(4.30, 0.07, 3.30)).boxy(vec3(-0.05, 0.07, 0.0), vec3(4.05, 0.07, 3.05));
    let y0 = 0.14;
    // Nave with its aisles.
    let (nave, x0, x1) = (2.10, -1.60, 1.40);
    b.at(vec3((x0 + x1) * 0.5, y0, 0.0), FRAC_PI_2, |q| { q.col(PALE).boxy(Vec3::ZERO, vec3(1.36, nave, x1 - x0)).gable(Vec3::Y * nave, 1.36, x1 - x0, 1.12, 0.10, TILES, PALE); });
    b.col(TILES2).beam(vec3(x0, y0 + nave + 1.17, 0.0), vec3(x1, y0 + nave + 1.17, 0.0), 0.07);
    for s in [1.0f32, -1.0] {
        b.col(PALE).boxy(vec3(-0.12, y0, s * 0.98), vec3(2.90, 1.02, 0.62));
        lean(b, (-1.60, 1.36), (0.68, 1.40), (y0 + 1.02, y0 + 1.52), s, TILES2, PALE);
        if !fine { continue; }
        for i in 0..5 {
            let x = -1.34 + i as f32 * 0.60;
            arch(b, vec3(x, y0 + 0.30, s * 1.29), s * FRAC_PI_2, 0.24, 0.56, EDGE);
            arch(b, vec3(x, y0 + 1.60, s * 0.68), s * FRAC_PI_2, 0.22, 0.40, EDGE);
        }
        for i in 0..6 {
            // Buttresses hold the high walls.
            let x = -1.62 + i as f32 * 0.60;
            b.col(PLINTH).block(vec3(x, y0, s * 1.42), vec3(0.13, 1.24, 0.26), vec2(0.9, 0.7)).col(EDGE).lathe(vec3(x, y0 + 1.24, s * 1.42), 4, &[(0.10, 0.0), (0.0, 0.30)], false);
            b.col(PLINTH).beam(vec3(x, y0 + 1.16, s * 1.40), vec3(x, y0 + 1.94, s * 0.70), 0.08);
        }
    }
    // Transept, with the lantern over the crossing.
    let cross = -0.52;
    b.col(PALE).boxy(vec3(cross, y0, 0.0), vec3(1.06, nave, 3.20)).gable(vec3(cross, y0 + nave, 0.0), 1.06, 3.20, 0.98, 0.08, TILES, PALE);
    for s in [1.0f32, -1.0] { if fine { rose(b, vec3(cross, y0 + 1.62, s * 1.60), s * FRAC_PI_2, 0.30); portal(b, vec3(cross, y0, s * 1.60), s * FRAC_PI_2, 0.42, 0.80, [EDGE, PLINTH]); } }
    b.col(PALE).lathe(vec3(cross, y0 + nave + 0.30, 0.0), 8, &[(0.56, 0.0), (0.54, 1.25)], false).col(EDGE).lathe(vec3(cross, y0 + nave + 1.55, 0.0), 8, &[(0.62, -0.05), (0.62, 0.05), (0.50, 0.08)], false);
    if fine { for i in 0..8 { let a = (i as f32 + 0.5) / 8.0 * TAU; arch(b, vec3(cross, y0 + nave + 0.92, 0.0) + vec3(a.cos(), 0.0, a.sin()) * 0.507, a, 0.22, 0.50, EDGE); } }
    b.col(COPPER).lathe(vec3(cross, y0 + nave + 1.60, 0.0), 8, &[(0.58, 0.0), (0.52, 0.26), (0.34, 0.52), (0.14, 0.70), (0.09, 1.05), (0.0, 1.25)], false);
    finial(b, vec3(cross, y0 + nave + 2.78, 0.0), 1.15);
    // Apse.
    b.col(PALE).lathe(vec3(x0, y0, 0.0), 12, &[(0.66, 0.0), (0.66, 1.72)], true).col(TILES2).lathe(vec3(x0, y0 + 1.72, 0.0), 12, &[(0.76, -0.04), (0.02, 0.72)], false);
    if fine { for a in [PI - 0.8, PI, PI + 0.8] { arch(b, vec3(x0, y0 + 0.62, 0.0) + vec3(a.cos(), 0.0, a.sin()) * 0.66, a, 0.22, 0.72, EDGE); } }
    // The front between two towers.
    let front = 1.58;
    b.at(vec3(front - 0.14, y0, 0.0), FRAC_PI_2, |q| { q.col(PALE).boxy(Vec3::ZERO, vec3(1.30, 2.34, 0.40)).gable(Vec3::Y * 2.34, 1.30, 0.40, 1.10, 0.06, EDGE, PALE); });
    if fine { portal(b, vec3(front + 0.06, y0, 0.0), 0.0, 0.62, 1.06, [EDGE, PLINTH]); rose(b, vec3(front + 0.06, y0 + 1.72, 0.0), 0.0, 0.42); }
    for s in [1.0f32, -1.0] {
        let at = vec3(front - 0.06, y0, s * 1.00);
        b.col(PALE).boxy(at, vec3(0.80, 3.40, 0.80));
        for y in [1.20f32, 2.24, 3.36] { b.col(EDGE).boxy(at + Vec3::Y * y, vec3(0.88, 0.08, 0.88)); }
        if fine {
            for a in 0..4 { let yaw = a as f32 * FRAC_PI_2; let d = vec3(yaw.cos(), 0.0, yaw.sin()) * 0.40; arch(b, at + d + Vec3::Y * 2.42, yaw, 0.34, 0.74, EDGE); arch(b, at + d + Vec3::Y * 1.42, yaw, 0.20, 0.56, EDGE); }
            portal(b, at + vec3(0.40, 0.0, 0.0), 0.0, 0.40, 0.76, [EDGE, PLINTH]);
            for (x, z) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] { b.col(EDGE).lathe(at + vec3(x * 0.36, 3.44, z * 0.36), 4, &[(0.09, 0.0), (0.0, 0.42)], false); }
        }
        b.col(TILES).lathe(at + Vec3::Y * 3.44, 8, &[(0.42, 0.0), (0.36, 0.20), (0.03, 1.80)], false);
        finial(b, at + Vec3::Y * 5.20, 1.0);
    }
    if fine {
        b.col(PLINTH).boxy(vec3(2.06, 0.0, 0.0), vec3(0.50, 0.05, 1.60)).boxy(vec3(2.00, 0.05, 0.0), vec3(0.36, 0.05, 1.30));
        for (x, z) in [(2.10, 1.02), (2.18, 0.86), (2.10, -1.02), (2.18, -0.86), (2.02, -0.90)] { sheaf(b, vec3(x, 0.05, z)); }
    }
}
/// What time and war leave of it: a row of arches, a round window without glass, half a tower.
fn abbey(b: &mut Builder) {
    let (out, inn) = (dim(PALE, 0.86), dim(PALE, 0.62));
    b.col(dim(PLINTH, 0.8)).boxy(vec3(-0.05, 0.0, 0.0), vec3(4.30, 0.06, 3.30)).col((ASH, 0)).boxy(vec3(-0.10, 0.06, 0.0), vec3(3.60, 0.02, 2.30));
    // High walls between the gaps where windows were.
    for (s, tops) in [(1.0f32, [2.02f32, 1.86, 2.10, 1.40, 0.92, 0.60]), (-1.0, [1.10, 0.52, 0.86, 1.62, 2.06, 1.94])] {
        for (i, h) in tops.into_iter().enumerate() {
            let x = -1.60 + i as f32 * 0.60;
            b.col(if i % 2 == 0 { out } else { dim(PALE, 0.78) }).block(vec3(x, 0.06, s * 0.68), vec3(0.24, h, 0.18), vec2(0.92, 0.9));
            if i < 5 { let low = 0.62f32.min(h).min(tops[i + 1]); b.col(inn).boxy(vec3(x + 0.30, 0.06, s * 0.68), vec3(0.38, low, 0.16)); if h.min(tops[i + 1]) > 1.55 { b.col(out).beam(vec3(x + 0.06, 1.52, s * 0.68), vec3(x + 0.31, 1.86, s * 0.68), 0.13).beam(vec3(x + 0.54, 1.52, s * 0.68), vec3(x + 0.29, 1.86, s * 0.68), 0.13); } }
        }
        for i in 0..5 { let t = [0.52f32, 0.20, 0.66, 0.34, 0.12][(i + (s < 0.0) as usize * 2) % 5]; b.col(inn).block(vec3(-1.30 + i as f32 * 0.60, 0.06, s * 1.30), vec3(0.60, t, 0.14), vec2(0.98, 0.7)); }
    }
    // Half of the ring of the great window still stands in the front wall.
    let mid = vec3(1.52, 1.78, 0.0);
    b.col(out).boxy(vec3(1.52, 0.06, 0.52), vec3(0.24, 1.60, 0.26)).boxy(vec3(1.52, 0.06, -0.52), vec3(0.24, 1.32, 0.26));
    for i in 0..9 { let a = |k: usize| { let a = -2.0 + k as f32 * 0.36; vec3(0.0, -a.cos(), a.sin()) * 0.50 }; b.col(dim(EDGE, 0.86)).beam(mid + a(i), mid + a(i + 1), 0.15); }
    // One tower broken half-way, of the other only the foot.
    for (z, tops, h) in [(1.00f32, [0.98f32, 0.62, 0.84, 0.70], 2.70f32), (-1.00, [0.60, 1.0, 0.42, 0.30], 0.95)] {
        let p = corners(vec3(1.50, 0.06, z), 0.80, 0.80);
        for i in 0..4 { let w = broken(b, 0.80, 3, h * tops[i], h * tops[(i + 1) % 4], 0.18); wall(b, p[i], p[(i + 1) % 4], 0.14, &w, out, inn); }
        heap(b, vec3(1.50, 0.02, z), vec3(0.34, 0.34, 0.34), dim(PALE, 0.66));
    }
    // The foot of the lantern and the apse.
    for (at, r, h) in [(vec3(-1.60, 0.06, 0.0), 0.66f32, 1.10f32)] { let p = round(at, r, 9); let l = (p[1] - p[0]).length(); for i in 2..8 { let t = |i: usize| h * [0.4, 0.9, 1.0, 0.66, 0.86, 0.3][i % 6]; wall(b, p[i], p[(i + 1) % 9], 0.12, &[(0.0, l, t(i), t(i + 1))], out, inn); } }
    slab(b, vec3(0.35, 0.08, 0.30), vec3(-0.30, 0.80, 0.52), 0.90, dim(TILES, 0.72));
    slab(b, vec3(-0.75, 0.08, -0.25), vec3(-1.10, 0.52, -0.40), 0.70, dim(TILES2, 0.72));
    heap(b, vec3(-0.52, 0.0, 0.0), vec3(0.62, 0.42, 0.56), dim(PALE, 0.68)); heap(b, vec3(1.96, 0.0, -0.72), vec3(0.50, 0.30, 0.42), dim(PALE, 0.70)); heap(b, vec3(0.60, 0.0, -1.55), vec3(0.62, 0.24, 0.34), dim(TILES, 0.62));
    rubble(b, vec3(-0.05, 0.05, 0.0), 4.4, 3.4, 26, [dim(PALE, 0.82), dim(TILES, 0.70)]);
}

// ---- Tazgar: the bronze steed ---------------------------------------------------------------------------------

const BRONZE: (u32, u8) = (0xb27c3e, mat::METAL); const MANE: (u32, u8) = (0xe0b65a, mat::METAL); const SAND: (u32, u8) = (0xd3b78c, mat::STONE); const TEAL: (u32, u8) = (0x2c8088, 0);
/// Height of the block it stands on.
const STAGE: f32 = 1.30;

/// A horse rising on its hind legs, `q` turned any way it likes. `legs` can be left out where it has broken off.
fn horse(b: &mut Builder, fine: bool, coat: (u32, u8), mane: (u32, u8), legs: bool) {
    let n = if fine { 14 } else { 8 };
    // Rump, barrel and chest, then the arched neck and the head.
    b.col(coat).limb(vec3(-0.62, 1.94, 0.0), vec3(0.46, 2.64, 0.0), 0.50, 0.53, 0.84, n);
    if fine { b.blob(vec3(-0.72, 1.90, 0.0), vec3(0.50, 0.50, 0.44), 8, n, 0.0).blob(vec3(0.56, 2.66, 0.0), vec3(0.50, 0.56, 0.44), 8, n, 0.0); }
    else { b.limb(vec3(-0.80, 1.84, 0.0), vec3(-0.60, 1.96, 0.0), 0.44, 0.50, 0.86, n); }
    b.limb(vec3(0.56, 2.72, 0.0), vec3(0.86, 3.38, 0.0), 0.43, 0.31, 0.62, n).limb(vec3(0.84, 3.32, 0.0), vec3(1.10, 3.84, 0.0), 0.31, 0.20, 0.62, n).limb(vec3(1.06, 3.92, 0.0), vec3(1.60, 3.46, 0.0), 0.20, 0.105, 0.74, n);
    b.blob(vec3(1.16, 3.74, 0.0), vec3(0.21, 0.20, 0.13), if fine { 6 } else { 4 }, n, 0.0).blob(vec3(1.66, 3.42, 0.0), vec3(0.105, 0.095, 0.085), if fine { 5 } else { 3 }, 7, 0.0);
    for s in [1.0f32, -1.0] { b.col(coat).limb(vec3(1.00, 4.02, s * 0.07), vec3(1.01, 4.21, s * 0.095), 0.045, 0.012, 1.0, 5); }
    if fine { for s in [1.0f32, -1.0] { b.col(0x2a211a).blob(vec3(1.26, 3.88, s * 0.125), Vec3::splat(0.030), 3, 5, 0.0).blob(vec3(1.72, 3.47, s * 0.050), Vec3::splat(0.018), 3, 4, 0.0); } }
    // The mane streams back as if in the wind.
    for i in 0..10 {
        let t = i as f32 / 9.0;
        let p = vec3(1.00, 4.02, 0.0).lerp(vec3(0.20, 3.06, 0.0), t) + vec3(-0.10, 0.10, 0.0) * (t * PI).sin();
        let z = if i % 2 == 0 { 0.06 } else { -0.06 };
        b.col(if i % 2 == 0 { mane } else { dim(mane, 0.84) }).limb(p + vec3(0.08, -0.02, z * 0.5), p + vec3(-0.22, -0.02 - 0.06 * t, z), 0.13, 0.12, 0.55, 6).limb(p + vec3(-0.22, -0.02 - 0.06 * t, z), p + vec3(-0.50 - 0.08 * (t * PI).sin(), -0.02 - 0.16 * t, z * 2.4), 0.11, 0.03, 0.55, 6);
    }
    let tail = [vec3(-1.10, 2.06, 0.0), vec3(-1.56, 2.22, 0.03), vec3(-1.92, 1.80, 0.05), vec3(-2.02, 1.10, 0.02), vec3(-1.84, 0.42, 0.0), vec3(-1.62, 0.02, 0.0)];
    for i in 0..5 { b.col(mane).limb(tail[i], tail[i + 1], [0.12, 0.17, 0.18, 0.14, 0.09][i], [0.17, 0.18, 0.14, 0.09, 0.05][i], 0.8, 6); }
    if !legs { return; }
    b.col(coat);
    for s in [1.0f32, -1.0] {
        let z = s * 0.27;
        b.limb(vec3(-0.74, 1.78, z * 0.8), vec3(-0.52, 1.22, z), 0.36, 0.21, 0.8, n).limb(vec3(-0.52, 1.24, z), vec3(-0.96, 0.70, z), 0.18, 0.11, 0.9, 6).limb(vec3(-0.96, 0.70, z), vec3(-0.78, 0.10, z), 0.105, 0.085, 1.0, 6);
        b.col(dim(coat, 0.6)).cyl(vec3(-0.74, 0.0, z), 0.15, 0.10, 0.14, 6).col(coat);
    }
    // One fore leg is higher than the other.
    for (s, knee, foot) in [(1.0f32, vec3(1.16, 2.78, 0.30), vec3(1.44, 2.20, 0.30)), (-1.0, vec3(1.20, 2.36, 0.30), vec3(1.06, 1.76, 0.30))] {
        let f = |p: Vec3| vec3(p.x, p.y, p.z * s);
        b.col(coat).limb(vec3(0.54, 2.44, s * 0.26), f(knee), 0.24, 0.13, 0.9, 6).limb(f(knee), f(foot), 0.115, 0.08, 1.0, 6);
        let d = (foot - knee).normalize_or(Vec3::NEG_Y);
        b.col(dim(coat, 0.6)).limb(f(foot), f(foot + d * 0.10), 0.09, 0.13, 1.0, 5);
    }
}
fn stage(b: &mut Builder, fine: bool, k: f32) {
    b.col(dim((0xb79f78, mat::STONE), k)).boxy(Vec3::ZERO, vec3(4.60, 0.14, 3.20)).boxy(Vec3::Y * 0.14, vec3(4.10, 0.14, 2.60));
    b.col(dim(SAND, k)).block(Vec3::Y * 0.28, vec3(3.40, STAGE - 0.42, 1.76), vec2(0.95, 0.92)).col(dim(TEAL, k)).boxy(Vec3::Y * (STAGE - 0.14), vec3(3.42, 0.07, 1.78)).col(dim(SAND, k)).boxy(Vec3::Y * (STAGE - 0.07), vec3(3.52, 0.07, 1.88));
    if !fine { return; }
    // Pictures of riders in gold along the sides, the name on the front.
    for s in [1.0f32, -1.0] { for i in 0..6 { b.col(if i % 2 == 0 { GOLD } else { (0xb27c3e, mat::METAL) }).pane(vec3(-1.30 + i as f32 * 0.52, 0.50, s * 0.868), s * FRAC_PI_2, 0.34, 0.40); } }
    b.col(GOLD).pane(vec3(1.690, 0.48, 0.0), 0.0, 0.90, 0.44).col(TEAL).pane(vec3(1.700, 0.53, 0.0), 0.0, 0.78, 0.34);
}
fn steed(b: &mut Builder, fine: bool) {
    stage(b, fine, 1.0);
    b.with(Affine3A::from_translation(vec3(0.10, STAGE, 0.0)), |b| {
        horse(b, fine, BRONZE, MANE, true);
        // A cloth in the colours of the state lies over its back.
        b.col(BANNER).mat(mat::BANNER).limb(vec3(-0.36, 2.11, 0.0), vec3(0.08, 2.39, 0.0), 0.575, 0.585, 0.86, if fine { 12 } else { 7 });
        if fine { b.col(GOLD).limb(vec3(-0.40, 2.085, 0.0), vec3(-0.36, 2.11, 0.0), 0.60, 0.60, 0.87, 12).limb(vec3(0.08, 2.39, 0.0), vec3(0.12, 2.415, 0.0), 0.605, 0.605, 0.87, 12); }
    });
    for (i, (x, z)) in [(1.96f32, 1.28f32), (1.96, -1.28), (-1.96, 1.28), (-1.96, -1.28)].into_iter().enumerate() {
        let c = vec3(x, 0.14, z);
        b.col(PLINTH).block(c, vec3(0.26, 0.20, 0.26), vec2(0.8, 0.8));
        if fine || i < 2 { banner(b, c + Vec3::Y * 0.18, 2.70, 1.05); b.col(GOLD).lathe(c + Vec3::Y * 2.86, 5, &[(0.06, 0.0), (0.0, 0.24)], false); }
    }
    if fine { for s in [1.0f32, -1.0] { b.col(IRON).mat(mat::METAL).lathe(vec3(2.02, 0.14, s * 0.55), 7, &[(0.05, 0.0), (0.05, 0.30), (0.17, 0.42)], true).col(FLAME).mat(mat::GLOW).blob(vec3(2.02, 0.54, s * 0.55), vec3(0.13, 0.05, 0.13), 3, 7, 0.4); } }
}
/// It has fallen from its block and lies beside it, green with age.
fn toppled(b: &mut Builder) {
    stage(b, false, 0.74);
    let old = (0x6d8b74, mat::PLAIN);
    // Two broken legs are left standing.
    for (s, h) in [(1.0f32, 0.92f32), (-1.0, 0.46)] { let z = s * 0.27; let top = vec3(-0.96, 0.70, z).lerp(vec3(-0.78, 0.10, z), 1.0 - h.min(1.0)); b.col(old).limb(vec3(-0.68, STAGE + 0.10, z), top + vec3(0.10, STAGE, 0.0), 0.10, 0.12, 1.0, 6).col(dim(old, 0.6)).cyl(vec3(-0.64, STAGE, z), 0.15, 0.10, 0.14, 6); }
    let lie = Affine3A::from_rotation_translation(Quat::from_rotation_y(0.42) * Quat::from_rotation_x(1.42), vec3(-0.10, 0.40, -0.35));
    b.with(lie, |b| horse(b, false, old, dim(old, 0.84), false));
    b.col(dim(old, 0.8)).limb(vec3(1.72, 0.10, -1.36), vec3(2.10, 0.14, -0.88), 0.12, 0.08, 1.0, 6);
    b.col(dim(SAND, 0.7)).at(vec3(1.62, 0.26, 0.62), 0.5, |q| { q.block(Vec3::ZERO, vec3(0.7, 0.46, 0.5), vec2(0.86, 0.7)); });
    for (x, z, h) in [(1.96f32, 1.28f32, 1.7f32), (-1.96, -1.28, 0.6), (-1.96, 1.28, 1.05)] { b.col(CHAR).beam(vec3(x, 0.14, z), vec3(x + 0.05, 0.14 + h, z - 0.04), 0.05); }
    heap(b, vec3(0.2, 0.0, 1.55), vec3(0.70, 0.26, 0.40), dim(SAND, 0.62));
    rubble(b, Vec3::Y * 0.05, 4.6, 3.8, 18, [dim(SAND, 0.78), dim(old, 0.8)]);
}

// ---- Yrven: the tree of the ancestors -------------------------------------------------------------------------

const BARK: u32 = 0x9c8a6c; const BARK2: u32 = 0x83735a;

fn trunk(b: &mut Builder, top: f32, col: u32) {
    let line = [(1.02f32, 0.0f32), (0.74, 0.30), (0.58, 0.85), (0.52, 1.8), (0.47, 2.8), (0.36, 3.8), (0.22, 4.7)];
    let mut p: Vec<(f32, f32)> = line.iter().copied().filter(|q| q.1 < top).collect();
    let last = *p.last().unwrap();
    if let Some(next) = line.iter().find(|q| q.1 >= top) { p.push((last.0 + (next.0 - last.0) * (top - last.1) / (next.1 - last.1), top)); }
    b.col(col).lathe(Vec3::ZERO, 11, &p, true);
    for i in 0..8 { let a = i as f32 / 8.0 * TAU + 0.35; let (d, far) = (vec3(a.cos(), 0.0, a.sin()), 1.45 + 0.35 * b.rnd()); b.col(if i % 2 == 0 { col } else { BARK2 }).limb(d * 0.46 + Vec3::Y * 0.66, d * far * 0.62 + Vec3::Y * 0.16, 0.25, 0.17, 1.0, 6).limb(d * far * 0.60 + Vec3::Y * 0.17, vec3((a + 0.16).cos(), 0.0, (a + 0.16).sin()) * far - Vec3::Y * 0.06, 0.17, 0.06, 1.0, 6); }
}
fn stones(b: &mut Builder, gaps: bool) { for i in 0..11 { if gaps && i % 4 == 1 { continue; } let a = (i as f32 + 0.5) / 11.0 * TAU; let h = 0.52 + (i * 7 % 5) as f32 * 0.11; b.col((0x8f8c82, mat::STONE)).at(vec3(a.cos(), 0.0, a.sin()) * 2.18, a + if gaps && i % 3 == 0 { 0.5 } else { 0.0 }, |q| { q.block(Vec3::ZERO, vec3(0.17, if gaps && i % 3 == 0 { h * 0.45 } else { h }, 0.28), vec2(0.7, 0.75)); }); } }

/// It is not built but grown, and lived in: stairs wind around the trunk to three small houses in the boughs.
fn elder(b: &mut Builder, look: Look) {
    let fine = look == Look::Whole;
    trunk(b, 4.7, BARK);
    let boughs: [(f32, f32, f32, f32); 8] = [(0.2, 2.75, 1.55, 4.15), (1.05, 3.05, 1.70, 4.50), (1.85, 2.60, 1.50, 3.95), (2.65, 3.20, 1.60, 4.70), (3.45, 2.80, 1.65, 4.20), (4.25, 3.10, 1.45, 4.60), (5.05, 2.65, 1.60, 4.05), (5.75, 3.35, 1.35, 4.90)];
    for (a, y, r, t) in boughs { let d = vec3(a.cos(), 0.0, a.sin()); b.col(BARK).limb(d * 0.25 + Vec3::Y * y, d * r * 0.6 + Vec3::Y * (y + (t - y) * 0.62), 0.21, 0.13, 1.0, 6).limb(d * r * 0.6 + Vec3::Y * (y + (t - y) * 0.62), d * r + Vec3::Y * t, 0.125, 0.05, 1.0, 5); }
    // Silver leaves in four storeys: how many bunches, how far from the middle, how high and how large they are.
    let storeys: &[(usize, f32, f32, f32)] = if look == Look::Far { &[(8, 1.62, 4.40, 0.86), (6, 1.10, 5.18, 0.88), (4, 0.62, 5.78, 0.80), (1, 0.0, 6.10, 0.86)] } else { &[(11, 1.86, 4.22, 0.62), (11, 1.52, 4.82, 0.66), (9, 1.14, 5.40, 0.64), (6, 0.66, 5.92, 0.60), (1, 0.0, 6.24, 0.62), (6, 0.90, 4.30, 0.62)] };
    for (k, &(n, r, y, s)) in storeys.iter().enumerate() { for i in 0..n {
        let a = (i as f32 + 0.5 * (k % 2) as f32) / n as f32 * TAU + k as f32 * 0.7;
        let (dr, dy, ds) = (b.rnd() - 0.5, b.rnd() - 0.5, 0.88 + 0.26 * b.rnd());
        let at = vec3(a.cos() * (r + dr * 0.34), y + dy * 0.36, a.sin() * (r + dr * 0.34));
        b.col([0x9db56a, 0x88a458, 0xafc27c, 0x93ad62, 0xa4bb72][(i * 3 + k) % 5]).mat(mat::EVER).blob(at, vec3(s, s * 0.72, s) * ds, if look == Look::Far { 4 } else { 5 }, if look == Look::Far { 6 } else { 8 }, 0.30);
    } }
    stones(b, false);
    if look == Look::Rising { return; }
    if fine {
        // Stairs wind up around the trunk, with a rope along their outer side.
        let n = 34;
        let step = |i: usize| { let t = i as f32 / n as f32; let a = t * TAU * 1.45 - 0.30; (vec3(a.cos(), 0.0, a.sin()), a, 0.10 + t * 2.36, 0.94 - 0.26 * t) };
        for i in 0..=n {
            let (d, a, y, r) = step(i);
            b.col(if i % 2 == 0 { PALEWOOD } else { 0x94734a }).at(d * r + Vec3::Y * y, a, |q| { q.boxy(Vec3::ZERO, vec3(0.44, 0.05, 0.215)); });
            if i % 4 == 0 && i < n { let (e, _, y2, r2) = step((i + 4).min(n)); let (p, q) = (d * (r + 0.20) + Vec3::Y * y, e * (r2 + 0.20) + Vec3::Y * y2); b.col(DARKWOOD).beam(p, p + Vec3::Y * 0.32, 0.032).beam(p + Vec3::Y * 0.30, q + Vec3::Y * 0.30, 0.018); }
        }
        portal(b, vec3(0.74, 0.06, 0.0), 0.0, 0.40, 0.70, [(DARKWOOD, 0), (WOOD, 0)]);
    }
    for (a, y, s) in [(0.75f32, 2.46f32, 1.0f32), (2.95, 3.00, 0.9), (5.00, 3.36, 0.82)] {
        let d = vec3(a.cos(), 0.0, a.sin());
        let at = d * 1.02 + Vec3::Y * y;
        b.col(PALEWOOD).cyl(at, 0.56 * s, 0.58 * s, 0.06, 9);
        for k in [-0.35f32, 0.35] { let e = vec3((a + k).cos(), 0.0, (a + k).sin()); b.col(DARKWOOD).beam(d * 0.42 + Vec3::Y * (y - 0.66), e * 1.22 + Vec3::Y * y, 0.06); }
        b.col(0xc6b893).lathe(at + Vec3::Y * 0.06, 8, &[(0.33 * s, 0.0), (0.34 * s, 0.36)], false);
        if fine { for i in 0..3 { let q = a + (i as f32 - 1.0) * 1.1; window(b, at + vec3(q.cos(), 0.0, q.sin()) * 0.32 * s + Vec3::Y * 0.16, q, 0.13, 0.15, DARKWOOD); } }
        b.col((0x4f7a68, mat::TILE)).lathe(at + Vec3::Y * 0.42, 8, &[(0.54 * s, -0.09), (0.30 * s, 0.16), (0.12 * s, 0.44), (0.0, 0.66)], false);
    }
    // Lanterns on long cords.
    for (i, (a, _, r, t)) in boughs.into_iter().enumerate() {
        let long = 0.75 + (i % 3) as f32 * 0.28;
        let top = vec3(a.cos() * r * 0.92, t - 0.10, a.sin() * r * 0.92);
        let lamp = top - Vec3::Y * (long + 0.07);
        if fine { b.col(DARKWOOD).beam(lamp, top, 0.012).lathe(lamp + Vec3::Y * 0.05, 6, &[(0.085, 0.0), (0.0, 0.08)], false).cyl(lamp - Vec3::Y * 0.085, 0.04, 0.05, 0.03, 6); }
        b.col(0xa9d9c6).mat(mat::GLOW).blob(lamp, vec3(0.058, 0.075, 0.058), 3, 6, 0.0);
    }
}
/// A dead tree is a landmark for generations.
fn snag(b: &mut Builder) {
    let dead = 0x6a6055;
    trunk(b, 2.6, dead);
    for i in 0..7 { let a = i as f32 / 7.0 * TAU; let (d, tall) = (vec3(a.cos(), 0.0, a.sin()), 2.75 + 0.5 * b.rnd()); b.col(if i % 2 == 0 { dead } else { CHAR }).limb(d * 0.34 + Vec3::Y * 2.45, d * 0.30 + Vec3::Y * tall, 0.13, 0.03, 0.7, 4); }
    for (a, y, r, t) in [(0.3f32, 1.95f32, 1.35f32, 3.05f32), (2.5, 2.15, 1.15, 3.30), (4.3, 1.70, 1.45, 2.65)] { let d = vec3(a.cos(), 0.0, a.sin()); b.col(dead).limb(d * 0.35 + Vec3::Y * y, d * r * 0.62 + Vec3::Y * (y + (t - y) * 0.45), 0.17, 0.10, 1.0, 6).limb(d * r * 0.62 + Vec3::Y * (y + (t - y) * 0.45), d * r + Vec3::Y * t, 0.10, 0.03, 1.0, 5); }
    // The upper half lies where it fell.
    b.col(0x5c5248).limb(vec3(0.80, 0.34, -0.60), vec3(-1.30, 0.26, -1.95), 0.36, 0.20, 1.0, 9);
    for (p, q) in [(vec3(-0.35, 0.40, -1.35), vec3(-0.75, 1.20, -0.95)), (vec3(-0.70, 0.36, -1.58), vec3(-0.40, 0.95, -2.25)), (vec3(-1.20, 0.30, -1.90), vec3(-2.05, 0.62, -1.75))] { b.limb(p, q, 0.12, 0.03, 1.0, 5); }
    stones(b, true);
    b.col(PALEWOOD).at(vec3(1.25, 0.05, 0.75), 0.7, |q| { q.boxy(Vec3::ZERO, vec3(0.9, 0.05, 0.30)); }).at(vec3(1.45, 0.03, 0.25), -0.4, |q| { q.boxy(Vec3::ZERO, vec3(0.6, 0.05, 0.22)); });
    heap(b, vec3(0.95, 0.0, 1.20), vec3(0.45, 0.22, 0.36), dim((0x4f7a68, mat::TILE), 0.6));
    rubble(b, Vec3::ZERO, 3.8, 3.8, 12, [(0x5c5248, 0), (0x8f8c82, 0)]);
}

// ---- Skarn: the stone guardian --------------------------------------------------------------------------------

const GRANITE: (u32, u8) = (0x8d8983, mat::STONE); const BASALT: (u32, u8) = (0x5f5d5e, mat::STONE); const BRAID: (u32, u8) = (0xb3aba0, 0); const RED: (u32, u8) = (0xb87444, mat::METAL);
const RUNE: u32 = 0xffb060;

/// A block of the statue. While it is being built it is laid in courses, so that it has a top wherever the work has stopped.
fn hewn(b: &mut Builder, look: Look, c: Vec3, size: Vec3, top: glam::Vec2) {
    let n = if look == Look::Rising { (size.y / 0.28).ceil() as usize } else { 1 };
    for i in 0..n {
        let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
        let at = |t: f32| glam::Vec2::ONE.lerp(top, t);
        let (k0, k1) = (at(t0), at(t1));
        b.block(c + Vec3::Y * size.y * t0, vec3(size.x * k0.x, size.y * (t1 - t0), size.z * k0.y), k1 / k0);
    }
}
fn guardian(b: &mut Builder, look: Look) {
    let fine = look == Look::Whole;
    b.col(BASALT); hewn(b, look, Vec3::ZERO, vec3(4.40, 0.20, 3.80), vec2(0.97, 0.97)); b.col(GRANITE); hewn(b, look, vec3(-0.10, 0.20, 0.0), vec3(3.70, 0.20, 3.10), vec2(0.97, 0.97));
    let y = 0.40;
    for s in [1.0f32, -1.0] {
        b.col(BASALT); hewn(b, look, vec3(0.05, y, s * 0.62), vec3(1.30, 0.42, 0.94), vec2(0.90, 0.92));
        b.col(GRANITE); hewn(b, look, vec3(-0.12, y + 0.40, s * 0.60), vec3(0.98, 1.20, 0.86), vec2(0.94, 1.0));
        b.col(RED); hewn(b, look, vec3(-0.10, y + 0.98, s * 0.60), vec3(1.02, 0.16, 0.90), vec2(1.0, 1.0));
    }
    // Skirt, belt and breast.
    b.col(BASALT); hewn(b, look, vec3(-0.12, y + 1.50, 0.0), vec3(1.42, 0.56, 2.16), vec2(0.90, 0.92));
    b.col(RED); hewn(b, look, vec3(-0.12, y + 2.02, 0.0), vec3(1.32, 0.18, 2.04), vec2(1.0, 1.0));
    b.col(GRANITE); hewn(b, look, vec3(-0.12, y + 2.18, 0.0), vec3(1.20, 1.22, 1.90), vec2(1.12, 1.16));
    for s in [1.0f32, -1.0] {
        b.col(BASALT); hewn(b, look, vec3(-0.12, y + 2.88, s * 1.34), vec3(1.16, 0.62, 0.86), vec2(0.80, 0.78));
        b.col(RED); hewn(b, look, vec3(-0.12, y + 2.82, s * 1.34), vec3(1.20, 0.12, 0.90), vec2(1.0, 1.0));
        if look == Look::Rising { b.col(GRANITE); hewn(b, look, vec3(0.05, y + 1.90, s * 1.30), vec3(0.62, 0.98, 0.52), vec2(1.0, 1.0)); }
        else { b.col(GRANITE).beam(vec3(-0.08, y + 2.96, s * 1.36), vec3(0.22, y + 1.98, s * 1.24), 0.52).beam(vec3(0.16, y + 2.02, s * 1.26), vec3(0.94, y + 1.84, s * 0.34), 0.42); b.col(BASALT).blob(vec3(1.00, y + 1.86, s * 0.24), vec3(0.28, 0.26, 0.26), 4, 7, 0.1); }
    }
    // Head: brows, eyes that glow, a beard down to the belt.
    let head = y + 3.38;
    b.col(GRANITE); hewn(b, look, vec3(0.04, head, 0.0), vec3(0.86, 0.80, 0.86), vec2(0.96, 0.96));
    b.col(BASALT); hewn(b, look, vec3(0.02, head + 0.56, 0.0), vec3(1.02, 0.34, 1.00), vec2(0.86, 0.86)); hewn(b, look, vec3(0.02, head + 0.88, 0.0), vec3(0.80, 0.22, 0.78), vec2(0.5, 0.5));
    b.col(RED); hewn(b, look, vec3(0.02, head + 0.54, 0.0), vec3(1.06, 0.09, 1.04), vec2(1.0, 1.0)); hewn(b, look, vec3(0.02, head + 0.86, 0.0), vec3(0.86, 0.34, 0.12), vec2(0.7, 1.0));
    b.col(GRANITE).block(vec3(0.50, head + 0.28, 0.0), vec3(0.16, 0.24, 0.16), vec2(0.5, 0.8));
    for (i, (h, w)) in [(0.02f32, 0.84f32), (-0.28, 0.74), (-0.58, 0.60), (-0.88, 0.44), (-1.14, 0.26)].into_iter().enumerate() { b.col(if i % 2 == 0 { BRAID } else { dim(BRAID, 0.9) }).block(vec3(0.52 + 0.03 * i as f32, head + h, 0.0), vec3(0.24, 0.32, w), vec2(0.86, 1.08)); }
    for s in [1.0f32, -1.0] { b.col(RUNE).mat(mat::GLOW).pane(vec3(0.476, head + 0.40, s * 0.20), 0.0, 0.17, 0.08); }
    // The hammer rests on the ground before its feet.
    let at = vec3(1.02, y, 0.0);
    b.col((0x4f3823, mat::PLANK)).boxy(at + Vec3::Y * 0.60, vec3(0.17, 1.62, 0.17)).col(RED).boxy(at + Vec3::Y * 2.14, vec3(0.24, 0.12, 0.24)).boxy(at + Vec3::Y * 0.66, vec3(0.26, 0.10, 0.26));
    b.col(if look == Look::Rising { BASALT } else { RED }).block(at, vec3(0.66, 0.66, 1.36), vec2(0.92, 0.96)).col(BASALT).boxy(at + vec3(0.0, 0.04, 0.70), vec3(0.72, 0.58, 0.10)).boxy(at + vec3(0.0, 0.04, -0.70), vec3(0.72, 0.58, 0.10));
    if !fine { return; }
    for i in 0..4 { let z = -0.42 + i as f32 * 0.28; b.col(RUNE).mat(mat::GLOW).pane(at + vec3(0.330, 0.18, z), 0.0, 0.05, 0.28); let (dy, dz) = [(0.36f32, 0.06f32), (0.24, -0.06), (0.36, -0.06), (0.20, 0.06)][i]; b.pane(at + vec3(0.326, dy, z + dz), 0.0, 0.11, 0.045); }
    // Between the feet a door leads into the hall of names.
    b.col(0x1b1613).pane(vec3(-0.10, y, 0.0), 0.0, 0.36, 0.86).col(FLAME).mat(mat::GLOW).pane(vec3(-0.09, y + 0.04, 0.0), 0.0, 0.16, 0.60);
    for s in [1.0f32, -1.0] {
        b.col(BASALT).block(vec3(1.72, 0.20, s * 1.30), vec3(0.42, 0.62, 0.42), vec2(0.8, 0.8)).col(IRON).mat(mat::METAL).lathe(vec3(1.72, 0.82, s * 1.30), 7, &[(0.10, 0.0), (0.24, 0.14)], true).col(FLAME).mat(mat::GLOW).blob(vec3(1.72, 0.96, s * 1.30), vec3(0.19, 0.06, 0.19), 3, 7, 0.4);
        for i in 0..4 { b.col(BASALT).block(vec3(-1.62, 0.20, s * (0.35 + i as f32 * 0.42)), vec3(0.20, 0.44 + i as f32 * 0.08, 0.26), vec2(0.8, 0.8)); }
    }
}
/// Two vast legs, a head half sunken in the ground.
fn broken_giant(b: &mut Builder) {
    let (g, d) = (dim(GRANITE, 0.86), dim(BASALT, 0.86));
    b.col(d).block(Vec3::ZERO, vec3(4.40, 0.18, 3.80), vec2(0.97, 0.97)).col(g).block(vec3(-0.10, 0.18, 0.0), vec3(3.70, 0.18, 3.10), vec2(0.97, 0.97));
    let y = 0.36;
    for (s, h) in [(1.0f32, 1.22f32), (-1.0, 0.72)] {
        b.col(d).block(vec3(-0.15, y, s * 0.62), vec3(1.30, 0.42, 0.94), vec2(0.90, 0.92)).col(g).block(vec3(-0.32, y + 0.40, s * 0.60), vec3(0.98, h, 0.86), vec2(0.90, 0.92));
        b.block(vec3(-0.44, y + 0.40 + h, s * 0.66), vec3(0.52, 0.24, 0.46), vec2(0.6, 0.6));
    }
    // The breast lies on its side behind the legs.
    b.with(Affine3A::from_rotation_translation(Quat::from_rotation_y(0.3) * Quat::from_rotation_z(1.25), vec3(-0.95, 0.30, 0.55)), |b| { b.col(g).block(Vec3::ZERO, vec3(1.10, 1.10, 1.70), vec2(1.08, 1.05)); });
    b.with(Affine3A::from_rotation_translation(Quat::from_rotation_y(-0.5) * Quat::from_rotation_z(-0.50) * Quat::from_rotation_x(0.42), vec3(1.45, 0.10, 0.95)), |b| {
        b.col(g).block(vec3(0.0, -0.20, 0.0), vec3(0.86, 0.90, 0.86), vec2(0.96, 0.96)).col(d).block(vec3(0.0, 0.46, 0.0), vec3(1.02, 0.34, 1.00), vec2(0.86, 0.86)).block(vec3(0.0, 0.78, 0.0), vec3(0.80, 0.20, 0.78), vec2(0.5, 0.5));
        b.col(g).block(vec3(0.46, 0.18, 0.0), vec3(0.16, 0.24, 0.16), vec2(0.5, 0.8)).col(HOLE); for s in [1.0f32, -1.0] { b.pane(vec3(0.436, 0.30, s * 0.20), 0.0, 0.17, 0.08); }
        for (h, w) in [(-0.10f32, 0.84f32), (-0.40, 0.72)] { b.col(dim(BRAID, 0.8)).block(vec3(0.48, h, 0.0), vec3(0.24, 0.32, w), vec2(0.86, 1.08)); }
    });
    b.with(Affine3A::from_rotation_translation(Quat::from_rotation_y(0.7) * Quat::from_rotation_x(0.35), vec3(1.25, 0.12, -1.05)), |b| { b.col((0x7d7a5a, 0)).block(Vec3::ZERO, vec3(0.66, 0.62, 1.30), vec2(0.92, 0.96)).col(CHAR).beam(vec3(0.0, 0.50, 0.0), vec3(0.05, 1.05, 0.05), 0.16); });
    heap(b, vec3(0.30, 0.10, -0.30), vec3(0.66, 0.36, 0.50), dim(GRANITE, 0.66)); heap(b, vec3(-1.35, 0.10, -0.95), vec3(0.60, 0.40, 0.55), dim(BASALT, 0.8));
    rubble(b, Vec3::Y * 0.10, 4.6, 4.0, 26, [dim(GRANITE, 0.8), dim(BASALT, 0.9)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every great work stands inside the ground it takes, rises far above the houses and falls into something low.
    #[test]
    fn they_tower_over_the_town_and_fit_their_ground() {
        let half = mundarium_sim::model::Kind::Wonder.half();
        for c in Culture::ALL {
            let [whole, far, rising, fallen] = [Look::Whole, Look::Far, Look::Rising, Look::Fallen].map(|l| wonder(c, l));
            assert!(whole.height > 4.5 && whole.height < 7.5, "{c:?} is {} high", whole.height);
            assert!(whole.radius < half * 1.32, "{c:?} reaches {} from its middle", whole.radius);
            assert!((far.height - whole.height).abs() < 0.4 && far.index.len() < whole.index.len(), "{c:?} seen from afar");
            assert!(rising.height > whole.height * 0.85 && fallen.height < whole.height * 0.65, "{c:?}: {} on its way up, {} fallen", rising.height, fallen.height);
            assert!(whole.index.len() / 3 < 6000, "{c:?} has {} faces", whole.index.len() / 3);
            println!("{c:?}: {} faces, {} from afar, {} rising, {} fallen", whole.index.len() / 3, far.index.len() / 3, rising.index.len() / 3, fallen.index.len() / 3);
        }
    }
    /// The inside of a wall that is still open at the top must not be a hole through which one sees the grass. The guardian
    /// is hewn from whole blocks and grows course by course instead.
    #[test]
    fn unfinished_work_has_an_inside() {
        let faces = |m: &Mesh| m.index.len() / 3;
        assert_eq!(faces(&wonder(Culture::Halmar, Look::Rising)), faces(&mesh(|b| { b.seed(17); cathedral(b, false) })) * 2);
        assert!(faces(&wonder(Culture::Skarn, Look::Rising)) > faces(&wonder(Culture::Skarn, Look::Far)));
    }
}
