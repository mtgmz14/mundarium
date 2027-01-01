//! What stands for a building that is only a few points large: the outline, the roof and the colours of the model used from
//! nearby, made of a handful of faces, so that nothing jumps when the eye comes closer.
use super::mesh::*;
use super::models::*;
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::culture::Culture;
use mundarium_sim::model::Kind;
use std::f32::consts::{FRAC_PI_2, TAU};

/// Main body of a building: where it stands, how large and high it is, which variant of a house it follows, and whether it is
/// a grand one. The numbers are those of `models::building`.
struct Plan { at: Vec3, w: f32, l: f32, h: f32, v: u32, grand: bool }
fn plan(kind: Kind, v: u32) -> Option<Plan> {
    let p = |x: f32, w: f32, l: f32, h: f32, v: u32, grand: bool| Some(Plan { at: vec3(x, 0.0, 0.0), w, l, h, v, grand });
    match kind {
        Kind::House => { let (w, l) = HOUSES[v as usize % VARIANTS]; p(-0.06, w, l, 0.74, v, false) }
        Kind::Hall => p(-0.12, 2.02, 2.30, 1.12, 0, true),
        Kind::Granary => p(0.0, 1.5, 1.5, 0.66, 1, false),
        Kind::Smithy => p(-0.30, 1.02, 1.50, 0.70, 1, false),
        Kind::Craft => p(-0.18, 1.20, 1.60, 0.76, 2, false),
        Kind::Barracks => p(-0.50, 1.10, 2.40, 0.80, 0, false),
        Kind::Shrine => p(-0.25, 0.96, 1.30, 0.86, 1, false),
        Kind::School => p(-0.25, 1.55, 2.10, 0.92, 1, true),
        // Made elsewhere, but it stands where it should.
        Kind::Station => p(-0.30, 1.04, 2.0, 0.70, 0, false),
        Kind::Dock => Some(Plan { at: vec3(-0.62, 0.0, -0.66), w: 0.80, l: 0.86, h: 0.58, v: 1, grand: false }),
        _ => None,
    }
}

pub fn building(kind: Kind, c: Culture, e: u8, v: u32) -> Mesh {
    if kind == Kind::Wonder { return super::wonders::wonder(c, super::wonders::Look::Far); }
    if kind == Kind::Station { return super::trains::station(c, super::trains::Look::Far); }
    let k = kit(c, e);
    mesh(|b| {
        match kind {
            // From above mostly the walk along the top is seen, and it has another colour than the sides.
            Kind::Wall => { b.col(k.wall).boxy(Vec3::Y * -1.2, vec3(1.32, 2.06, 0.5)).col(k.wall2).boxy(Vec3::Y * 0.86, vec3(1.32, 0.10, 0.5)); }
            Kind::Gate => { for s in [1.0f32, -1.0] { b.col(k.wall2).boxy(vec3(s * 0.66, 0.0, 0.0), vec3(0.42, 1.36, 0.62)); } b.col(k.wall).boxy(vec3(0.0, 0.86, 0.0), vec3(0.94, 0.26, 0.46)).col(BANNER).mat(mat::BANNER).boxy(vec3(0.0, 0.52, 0.0), vec3(0.28, 0.34, 0.49)); }
            Kind::Tower => {
                let h = 1.55 + e as f32 * 0.10;
                if c == Culture::Yrven || c == Culture::Tazgar && e < 2 { b.col(DARKWOOD).block(Vec3::ZERO, vec3(0.66, h, 0.66), vec2(0.80, 0.80)).col(PALEWOOD).boxy(Vec3::Y * h * 0.82, vec3(0.86, 0.20, 0.86)).col(k.roof).hip(Vec3::Y * (h + 0.10), 1.05, 1.05, 0.52, 0.02); }
                else { b.col(k.wall).block(Vec3::ZERO, vec3(0.95, h, 0.95), vec2(0.88, 0.88)).col(k.wall2).boxy(Vec3::Y * h, vec3(0.98, 0.20, 0.98)); if c == Culture::Halmar { b.col(k.roof).hip(Vec3::Y * (h + 0.21), 0.80, 0.80, 0.50, 0.02); } }
            }
            Kind::Market => {
                b.col(if e < 2 { 0x9a845e } else { 0x9c9688 }).cyl(Vec3::ZERO, 1.34, 1.32, 0.04, 10);
                for i in 0..6 { let a = i as f32 / 6.0 * TAU + 0.3; let p = vec3(a.cos() * 0.92, 0.0, a.sin() * 0.92); b.col(DARKWOOD).boxy(p + Vec3::Y * 0.05, vec3(0.30, 0.17, 0.30)).col(0xece2cc).boxy(p + Vec3::Y * 0.50, vec3(0.50, 0.05, 0.50)).col(BANNER).mat(mat::BANNER).boxy(p + Vec3::Y * 0.55, vec3(0.50, 0.02, 0.24)); }
                if c == Culture::Yrven { b.col(0x7f9f4e).mat(mat::EVER).blob(Vec3::Y * 1.12, vec3(0.42, 0.32, 0.42), 3, 6, 0.3); } else { b.col(k.roof).hip(Vec3::Y * 0.60, 0.50, 0.62, 0.20, 0.5); }
            }
            Kind::Mine => { for (x, z, r, h) in [(-0.45, 0.0, 0.82, 0.95), (-0.20, 0.56, 0.55, 0.62), (-0.25, -0.58, 0.52, 0.66)] { b.col(0x7f776c).crag(vec3(x, h * 0.28, z), vec3(r, h, r), 3, 6, 0.40); } b.col(0x17130f).boxy(vec3(0.34, 0.0, 0.0), vec3(0.16, 0.60, 0.52)); }
            Kind::Mill => {
                let r = 0.56;
                b.col(k.wall).lathe(Vec3::ZERO, 8, &[(r, 0.0), (r * 0.66, 1.69)], true).col(k.roof).lathe(Vec3::Y * 1.66, 8, &[(r * 0.86, -0.05), (r * 0.60, 0.26), (0.02, 0.52)], true);
                b.bone(bone::SAILS, vec3(0.64, 1.58, 0.0));
                for i in 0..4 { let a = i as f32 * FRAC_PI_2 + 0.4; let d = vec3(0.0, a.cos(), a.sin()); b.col(0xe9dfc8).beam(vec3(0.64, 1.58, 0.0) + d * 0.2, vec3(0.64, 1.58, 0.0) + d * 1.04, 0.15); }
                b.rest();
            }
            Kind::Monument => {
                b.col(STONE).boxy(Vec3::ZERO, vec3(1.45, 0.12, 1.45)).boxy(Vec3::Y * 0.12, vec3(1.05, 0.18, 1.05));
                match c { Culture::Tazgar => { b.col(k.trim).cyl(Vec3::Y * 0.3, 0.19, 0.12, 1.5, 6).col(0xd9b557).boxy(Vec3::Y * 1.88, Vec3::splat(0.18)); } Culture::Yrven => { b.col(0xa7a08c).block(Vec3::Y * 0.3, vec3(0.62, 1.45, 0.62), vec2(0.25, 0.25)); } Culture::Skarn => { b.col(k.wall).block(Vec3::Y * 0.3, vec3(0.62, 1.15, 0.62), vec2(0.7, 0.7)).col(k.trim).boxy(Vec3::Y * 1.45, vec3(0.78, 0.26, 0.32)); } Culture::Halmar => { b.col(0xd8cfb8).block(Vec3::Y * 0.3, vec3(0.38, 1.60, 0.38), vec2(0.6, 0.6)); } }
            }
            Kind::Factory => {
                b.col(k.wall).boxy(vec3(-0.15, 0.0, 0.0), vec3(1.95, 1.12, 2.45));
                for i in 0..4 { let z = -1.2 + i as f32 * 0.6; let (x0, x1) = (-1.12, 0.82); b.col(if c == Culture::Yrven { 0x4f7a68 } else { 0x59626b }).quad(vec3(x0, 1.12, z + 0.6), vec3(x1, 1.12, z + 0.6), vec3(x1, 1.54, z), vec3(x0, 1.54, z)).col(0x3d4a58).quad(vec3(x1, 1.12, z), vec3(x0, 1.12, z), vec3(x0, 1.54, z), vec3(x1, 1.54, z)); }
                b.col(k.wall2).boxy(vec3(-0.62, 0.0, 1.40), vec3(0.94, 0.52, 0.36)).col(if c == Culture::Skarn { DARKSTONE } else { 0x96503c }).block(vec3(-0.72, 1.12, -0.8), vec3(0.32, 1.58, 0.32), vec2(0.8, 0.8)).block(vec3(-0.72, 1.12, 0.3), vec3(0.32, 1.23, 0.32), vec2(0.8, 0.8));
            }
            Kind::Granary if c == Culture::Halmar && e < 4 => { b.col(k.wall).boxy(vec3(0.0, 0.20, 0.0), vec3(1.15, 0.86, 1.40)); ridge(b, vec3(0.0, 1.06, 0.0), vec2(1.15, 1.40), 0.66, 0.16, k.roof, k.wall2); }
            Kind::Granary if c != Culture::Skarn => {
                let (r, h) = if e >= 3 { (0.40, 1.45) } else { (0.46, 0.92) };
                for (x, z, s) in [(-0.10, -0.46, 1.0), (0.10, 0.48, 0.86)] { let (r, h) = (r * s, h * s); b.col(k.wall).cyl(vec3(x, 0.0, z), r, r * 0.95, h + 0.12, 8).col(k.trim).lathe(vec3(x, 0.12, z), 8, &[(r * 1.03, h * 0.52), (r * 1.02, h * 0.66)], true).col(k.roof).lathe(vec3(x, 0.12 + h, z), 8, &[(r * 1.22, -0.05), (r * 0.5, r * 0.62), (0.02, r * 1.02)], true); }
            }
            Kind::Shrine if c != Culture::Halmar => shrine(b, &k, c),
            _ => {
                let p = plan(kind, v).expect("everything else is a house of some sort");
                let q = painted(c, e, p.v);
                body(b, &q, c, e, &p, kind == Kind::House);
                match kind {
                    Kind::Hall if c == Culture::Halmar => { let top = wall_height(c, e, p.h) + 2.02 * [0.62, 0.60, 0.58, 0.62, 0.40][e as usize] * 1.15 + 0.10; b.col(k.wall2).boxy(vec3(-0.12, 0.0, -0.78), vec3(0.62, top, 0.62)).col(k.roof).hip(vec3(-0.12, top, -0.78), 0.80, 0.80, 0.62, 0.02); }
                    Kind::Shrine => { let y = 1.62 + e as f32 * 0.12; b.col(k.wall).boxy(vec3(0.42, 0.0, 0.0), vec3(0.46, y, 0.46)).col(k.roof).lathe(vec3(0.42, y, 0.0), 4, &[(0.38, 0.0), (0.02, 0.95)], false); }
                    Kind::Smithy => { b.col(if c == Culture::Yrven { k.roof } else { k.roof2 }).block(vec3(0.60, 0.60, 0.0), vec3(0.84, 0.18, 1.48), vec2(1.0, 0.96)).col(DARKSTONE).boxy(vec3(0.28, 0.34, -0.38), vec3(0.18, 1.08, 0.18)); }
                    Kind::Craft => { b.col(BANNER).mat(mat::BANNER).boxy(vec3(0.68, 0.56, 0.24), vec3(0.48, 0.06, 0.68)); }
                    Kind::School => { b.col(k.roof2).block(vec3(0.76, 0.88, 0.0), vec3(0.68, 0.22, 2.10), vec2(0.7, 1.0)).col(super::shells::dim(if matches!(c, Culture::Skarn | Culture::Yrven) { k.trim } else { (0xe6dcc4, 0) }, 0.62)).boxy(vec3(0.92, 0.0, 0.0), vec3(0.10, 0.88, 1.75)); }
                    Kind::Dock => { b.col(PALEWOOD).boxy(vec3(0.55, 0.10, 0.0), vec3(2.1, 0.11, 0.52)); }
                    _ => {}
                }
            }
        }
        root(b, kind, c, e);
    })
}
/// Two slopes and the gables between them. The ridge runs along z.
#[allow(clippy::too_many_arguments)]
fn ridge(b: &mut Builder, at: Vec3, size: Vec2, h: f32, over: f32, roof: impl Paint, wall: impl Paint) {
    let (x, z) = (size.x * 0.5, size.y * 0.5);
    let (xe, ze, drop) = (x + over, z + over * 0.8, over * h / x);
    let p = |x: f32, y: f32, z: f32| at + vec3(x, y, z);
    b.col(wall).tri(p(-x, 0., z), p(x, 0., z), p(0., h, z)).tri(p(x, 0., -z), p(-x, 0., -z), p(0., h, -z));
    b.col(roof).quad(p(xe, -drop, ze), p(xe, -drop, -ze), p(0., h + 0.05, -ze), p(0., h + 0.05, ze)).quad(p(-xe, -drop, -ze), p(-xe, -drop, ze), p(0., h + 0.05, ze), p(0., h + 0.05, -ze));
}
fn body(b: &mut Builder, k: &Kit, c: Culture, e: u8, p: &Plan, home: bool) {
    let Plan { at, w, l, v, grand, .. } = *p;
    let h = wall_height(c, e, p.h);
    let top = at + Vec3::Y * h;
    // Only houses come in more than three variants; the later ones have roofs of their own, see `homes`.
    let own = if home && v > 2 { v } else { 0 };
    match c {
        Culture::Halmar => {
            b.col(k.wall).boxy(at, vec3(w, h, l));
            let rh = w * [0.62, 0.60, 0.58, 0.62, 0.40][e as usize] * if grand { 1.15 } else { 1.0 };
            let over = [0.16, 0.14, 0.13, 0.04, 0.05][e as usize];
            match (e, own) {
                (4, 3) => { b.at(top, FRAC_PI_2, |s| ridge(s, Vec3::ZERO, vec2(l, w), l * 0.46, 0.05, k.roof, k.wall)); b.col(k.trim).boxy(top + Vec3::X * w * 0.5, vec3(0.11, 0.10, l * 1.02)); }
                (4, 5) => { b.col(k.trim).boxy(top, vec3(w + 0.10, 0.20, l + 0.10)).col(k.roof2).boxy(top + Vec3::Y * 0.20, vec3(w - 0.08, 0.01, l - 0.08)).col(0x7f9db4).boxy(top + vec3(-w * 0.10, 0.21, -l * 0.06), vec3(w * 0.52, 0.28, l * 0.58)); }
                (4, _) => {
                    b.col(k.trim).boxy(top, vec3(w + 0.10, 0.06, l + 0.10)).col(k.roof).block(top + Vec3::Y * 0.06, vec3(w + 0.02, rh * 0.75, l + 0.02), vec2(0.62, 0.72)).col(k.roof2).boxy(top + Vec3::Y * (0.06 + rh * 0.75), vec3(w * 0.58, 0.06, l * 0.68));
                    if own == 4 { let t = at + vec3(w * 0.44, h * 0.32, l * 0.42); b.col(k.wall).boxy(t, vec3(0.44, h * 0.68 + 0.26, 0.44)).col(k.roof).lathe(t + Vec3::Y * (h * 0.68 + 0.26), 6, &[(0.31, 0.0), (0.02, 0.74)], true); }
                }
                (_, 4) => { let rh = w * [0.70, 0.68, 0.60, 0.56][e as usize]; let o = over * 1.5; b.col(k.roof).hip(top - Vec3::Y * 0.06, w + o * 2.0, l + o * 2.0, rh + 0.06, l * 0.36); }
                _ => {
                    ridge(b, top, vec2(w, l), rh, over, if own == 5 || own == 0 && v.is_multiple_of(3) { k.roof2 } else { k.roof }, if e < 2 { k.wall2 } else { k.wall });
                    if own == 3 { let (d, y) = (w * 0.5 + 0.18, h * 0.46); b.col(k.wall).boxy(at + vec3(w * 0.5 + 0.08, y, l * 0.17), vec3(0.20, h - y, l * 0.46)); b.at(top + vec3(d * 0.5, 0.0, l * 0.17), FRAC_PI_2, |s| ridge(s, Vec3::ZERO, vec2(l * 0.46, d), rh * 0.80, over * 0.7, k.roof2, k.wall)); }
                    if own == 5 { let y = h * 0.52; b.col(k.wall2).boxy(at + vec3(-w * 0.05, 0.0, l * 0.5 + 0.15), vec3(w * 0.84, y, 0.32)).col(k.roof).block(at + vec3(-w * 0.05, y - 0.02, l * 0.5 + 0.10), vec3(w * 0.90, 0.24, 0.52), vec2(1.0, 0.4)); }
                }
            }
        }
        Culture::Tazgar if e < 2 => {
            let tent = |b: &mut Builder, at: Vec3, r: f32, h: f32, steep: f32| { let rh = r * steep; b.col(k.wall).lathe(at, 8, &[(r, 0.0), (r, h)], true).col(k.trim).lathe(at, 8, &[(r * 1.03, h * 0.72), (r * 1.03, h * 0.98)], true).col(k.roof).lathe(at + Vec3::Y * h, 8, &[(r * 1.08, -0.03), (r * 0.62, rh * 0.55), (r * 0.18, rh * 0.95)], true).col(k.trim).boxy(at + Vec3::Y * (h + rh * 0.90), vec3(r * 0.40, 0.07, r * 0.40)); };
            let r = w.min(l) * 0.5;
            match own { 4 => { tent(b, at - Vec3::Z * 0.20, r * 0.92, h, 0.62); tent(b, at + vec3(-0.04, 0.0, 0.60), r * 0.56, h * 0.80, 0.72); } 5 => tent(b, at, r * 0.96, h * 0.86, 1.05), _ => tent(b, at, r, h, 0.62) }
        }
        Culture::Tazgar => {
            let y = 0.09 + h;
            b.col(k.wall).block(at, vec3(w, y + 0.09, l), vec2(0.96, 0.96)).col(k.trim).boxy(at + Vec3::Y * (y - 0.11), vec3(w * 0.985, 0.08, l * 0.985)).col(k.wall2).boxy(at + Vec3::Y * (y + 0.06), vec3(w * 0.86, 0.045, l * 0.86));
            let deck = at + Vec3::Y * (y + 0.09);
            let dome = |b: &mut Builder, p: Vec3, r: f32| { b.col(if e == 2 { k.roof } else { k.roof2 }).lathe(p, 8, &[(r * 1.03, 0.0), (r * 1.04, r * 0.40), (r * 0.80, r * 0.90), (r * 0.42, r * 1.20), (0.03, r * 1.48)], true); };
            match own {
                3 => { b.col(k.wall).boxy(deck + vec3(-w * 0.22, 0.0, -l * 0.24), vec3(0.37, 0.86, 0.37)); dome(b, deck + vec3(0.02, 0.0, l * 0.20), 0.29); }
                4 => { for i in 0..3 { b.col(if i == 1 { k.roof2 } else { k.wall2 }).block(deck + vec3(0.0, -0.03, (i as f32 - 1.0) * l * 0.315), vec3(w * 0.94, l * 0.155, l * 0.30), vec2(1.0, 0.55)); } }
                5 => { b.col(k.wall).boxy(deck + vec3(-w * 0.17, 0.0, l * 0.17), vec3(w * 0.55, 0.48, l * 0.55)).col(0xb8543c).boxy(vec3(at.x + w * 0.28, deck.y + 0.36, l * 0.22), vec3(w * 0.34, 0.02, l * 0.44)); if e >= 3 { b.col(k.roof2).block(deck + vec3(-w * 0.17, 0.48, l * 0.17), vec3(0.38, 0.22, 0.38), vec2(0.5, 0.5)); } }
                _ if grand || v % 3 != 1 => dome(b, deck - Vec3::Y * 0.04, w.min(l) * if grand { 0.40 } else { 0.31 }),
                _ => { b.col(WOOD).boxy(deck + vec3(-w * 0.15, 0.0, 0.0), vec3(0.5, 0.03, 0.6)); }
            }
        }
        Culture::Yrven if e == 0 => {
            let lodge = |b: &mut Builder, w: f32, l: f32, more: f32, roof: (u32, u8)| ridge(b, Vec3::ZERO, vec2(w, l * 0.94), w * 0.95 + more, 0.02, roof, k.wall2);
            match own {
                3 => { b.at(at, 0.0, |s| lodge(s, w * 0.92, l, 0.0, k.roof)); b.at(at + Vec3::X * 0.30, FRAC_PI_2, |s| lodge(s, w * 0.66, w * 0.88, 0.0, k.roof2)); }
                4 => { b.at(at, FRAC_PI_2, |s| lodge(s, l * 0.74, w * 1.02, 0.0, k.roof)); }
                5 => { b.at(at, 0.0, |s| lodge(s, w * 0.96, l * 1.12, 0.0, (0x66803c, mat::TURF))); }
                _ => { b.at(at, 0.0, |s| lodge(s, w, l, if grand { 0.35 } else { 0.0 }, if v.is_multiple_of(2) { k.roof } else { k.roof2 })); }
            }
        }
        Culture::Yrven => {
            let round = |b: &mut Builder, e: u8, at: Vec3, r: f32, h: f32, roof: (u32, u8)| {
                let y = [0.0, 0.16, 0.26, 0.20, 0.12][e as usize] + h + 0.04;
                let rh = r * [1.0, 1.15, 1.35, 1.20, 1.15][e as usize] * if grand { 1.22 } else { 1.0 };
                b.col(k.wall).lathe(at, 8, &[(r * 0.84, 0.0), (r * 0.84, y)], false).col(roof);
                if e >= 3 { b.lathe(at + Vec3::Y * y, 8, &[(r * 1.22, -0.10), (r * 0.52, rh * 0.36)], false).col(k.wall).lathe(at + Vec3::Y * (y + rh * 0.34), 8, &[(r * 0.48, 0.0), (r * 0.48, h * 0.42)], false).col(roof).lathe(at + Vec3::Y * (y + rh * 0.34 + h * 0.42), 8, &[(r * 0.78, -0.07), (r * 0.36, rh * 0.34), (0.02, rh * 1.05)], false); y + rh * 1.39 + h * 0.42 }
                else { b.lathe(at + Vec3::Y * y, 8, &[(r * 1.28, -0.14), (r * 0.68, rh * 0.36), (r * 0.10, rh * 1.02)], false); y + rh * 1.12 }
            };
            let r = w.min(l) * 0.5;
            match own {
                3 => { round(b, e, at - Vec3::Z * 0.20, r * 0.92, h, k.roof); round(b, e.min(2), at + vec3(-0.06, 0.0, 0.58), r * 0.52, h * 0.82, k.roof2); }
                4 => { b.col(k.wall2).cyl(at, r * 1.34, r * 1.34, [0.0, 0.16, 0.26, 0.20, 0.12][e as usize] + 0.12, 8); round(b, e, at + Vec3::Y * 0.10, r * 0.88, h, k.roof2); }
                5 => { let top = round(b, e.min(2), at, r * 0.96, h, k.roof); b.col(0x6f9440).mat(mat::LEAF).blob(at + Vec3::Y * (top + 0.28), vec3(0.84, 0.48, 0.84), 4, 7, 0.34); }
                _ => { round(b, e, at, r, h, if v.is_multiple_of(3) { k.roof2 } else { k.roof }); }
            }
        }
        Culture::Skarn => {
            b.col(k.wall).block(at, vec3(w + 0.06, h, l + 0.06), vec2(0.90, 0.92));
            let hearth = |b: &mut Builder, x: f32, z: f32, up: f32| { b.col(k.wall2).boxy(top + vec3(x, 0.0, z), vec3(0.20, up, 0.20)); };
            match (own, e) {
                (3, _) => {
                    b.col(k.roof2).hip(top, w * 0.96, l * 0.98, w * 0.27 + 0.09, l * 0.42);
                    let t = at + vec3(w * 0.30, 0.0, l * 0.36);
                    b.col(k.wall).lathe(t, 7, &[(0.31, 0.0), (0.27, h + 0.62)], true).col(k.roof2).lathe(t + Vec3::Y * (h + 0.62), 7, &[(0.32, 0.0), (0.015, 0.46)], true);
                    hearth(b, -w * 0.28, -l * 0.28, 0.56);
                }
                (4, _) => { let rh = w * 0.46; ridge(b, top, vec2(w * 0.92, l * 0.92), rh, 0.07, k.roof, k.wall2); for s in [1.0f32, -1.0] { b.col(k.wall2).block(top + Vec3::Z * s * l * 0.485, vec3(w * 0.96, rh + 0.10, 0.12), vec2(0.25, 1.0)).boxy(top + vec3(0.0, rh * 0.7, s * l * 0.455), vec3(0.26, 0.50, 0.22)); } }
                (5, _) => { let (h1, h2) = (h * 0.46, h * 0.36); b.col(k.roof).boxy(top, vec3(w * 0.97, 0.08, l * 0.98)).col(k.wall).block(top + Vec3::Y * 0.08, vec3(w * 0.74, h1, l * 0.74), vec2(0.90, 0.90)).col(k.roof).boxy(top + Vec3::Y * (0.08 + h1), vec3(w * 0.71, 0.07, l * 0.71)).col(k.wall2).block(top + Vec3::Y * (0.15 + h1), vec3(w * 0.48, h2, l * 0.48), vec2(0.88, 0.88)).col(k.roof2).boxy(top + Vec3::Y * (0.15 + h1 + h2), vec3(w * 0.49, 0.07, l * 0.49)); }
                (_, 0) => { b.col(if v.is_multiple_of(2) { k.roof } else { k.roof2 }).hip(top, w * 1.0, l * 1.02, w * 0.26 + 0.07, l * 0.5); }
                (_, 1) => { b.col(k.roof2).hip(top, w * 0.96, l * 0.98, w * 0.30 + 0.10, l * 0.45); hearth(b, -w * 0.25, l * 0.22, 0.52); }
                _ => {
                    let (w2, l2, h2) = (w * 0.62, l * 0.66, h * if grand { 0.75 } else { 0.42 });
                    b.col(k.roof).boxy(top, vec3(w * 0.96, 0.09, l * 0.98)).col(k.wall).block(top + Vec3::Y * 0.09, vec3(w2, h2, l2), vec2(0.88, 0.90)).col(k.roof2).hip(top + Vec3::Y * (0.09 + h2), w2 * 0.96, l2 * 0.98, w2 * 0.26 + 0.07, l2 * 0.4);
                    hearth(b, -w * 0.32, -l * 0.30, if e == 4 { 0.95 } else { 0.55 });
                }
            }
        }
    }
}
/// Holy places of those who do not build houses for them.
fn shrine(b: &mut Builder, k: &Kit, c: Culture) {
    match c {
        Culture::Tazgar => {
            for i in 0..3 { let s = 1.5 - i as f32 * 0.36; b.col(if i % 2 == 0 { STONE } else { 0x867d6c }).boxy(Vec3::Y * i as f32 * 0.16, vec3(s, 0.16, s)); }
            for i in 0..6 { let (a, q) = (i as f32 / 6.0 * TAU, (i + 1) as f32 / 6.0 * TAU); b.col([0x2f7f86, 0xc9472f, 0xe0b23c][i % 3]).tri(vec3(0.0, 1.75, 0.0), vec3(q.cos() * 0.46, 0.50, q.sin() * 0.46), vec3(a.cos() * 0.46, 0.50, a.sin() * 0.46)); }
        }
        Culture::Yrven => {
            b.col(0x6b5236).cyl(Vec3::ZERO, 0.20, 0.13, 1.3, 6).col(0x7a9a48).mat(mat::EVER).blob(Vec3::Y * 1.62, vec3(0.80, 0.52, 0.80), 5, 8, 0.34);
            for i in 0..5 { let a = i as f32 / 5.0 * TAU; b.col(0x8d8a80).boxy(vec3(a.cos() * 0.86, 0.0, a.sin() * 0.86), vec3(0.17, 0.40, 0.17)); }
        }
        _ => { b.col(k.wall2).boxy(Vec3::ZERO, vec3(1.7, 0.18, 1.7)).col(k.wall).block(vec3(-0.12, 0.18, 0.0), vec3(1.15, 1.0, 1.25), vec2(0.62, 0.66)).col(k.wall2).block(vec3(-0.12, 1.18, 0.0), vec3(0.74, 0.40, 0.84), vec2(0.5, 0.5)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// People keep clear of the walls the world knows of, so these have to be where the walls are drawn.
    #[test]
    fn walls_stand_where_people_walk_round_them() {
        for kind in Kind::ALL {
            for v in 0..VARIANTS as u32 {
                let Some(p) = plan(kind, v).filter(|_| kind != Kind::Dock) else { continue };
                let (ahead, half) = kind.walls().unwrap_or_else(|| panic!("one may walk through {kind:?}"));
                assert!((p.at.x - ahead).abs() < 0.02, "{kind:?} stands {} ahead, not {ahead}", p.at.x);
                assert!((p.w * 0.5 - half.x).abs() < 0.10 && (p.l * 0.5 - half.y).abs() < 0.13, "{kind:?} {v}: {} by {}, not {half}", p.w * 0.5, p.l * 0.5);
            }
        }
    }
}
