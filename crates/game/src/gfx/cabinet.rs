//! What holds the world: the cut sides of the slab, the walnut plinth with its brass line and the table below.
use super::ground::Ground;
use bytemuck::{Pod, Zeroable};
use glam::{Vec3, vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Solid { pub pos: [f32; 3], pub n: [f32; 3], /** 0 strata, 1 water, 2 wood, 3 brass, 4 table; then depth or grain coordinates */ pub kind: [f32; 4] }

/// Bottom of the slab.
pub const FLOOR: f32 = -15.0;
const RIM: f32 = 7.0;
const BASE: f32 = 15.0;

pub fn build(g: &Ground) -> Vec<Solid> {
    let mut o: Vec<Solid> = Vec::with_capacity(60_000);
    let (w, h) = (g.map.w as f32, g.map.h as f32);
    let mut quad = |p: [Vec3; 4], n: Vec3, k: [[f32; 4]; 4]| { for i in [0, 1, 2, 0, 2, 3] { o.push(Solid { pos: p[i].to_array(), n: n.to_array(), kind: k[i] }); } };
    let mut side = |n: usize, at: &dyn Fn(usize) -> (usize, Vec3), nrm: Vec3| {
        for i in 0..n {
            let ((a, pa), (b, pb)) = (at(i), at(i + 1));
            let (ha, hb) = (g.fine[a], g.fine[b]);
            let (la, lb) = (g.wet[a], g.wet[b]);
            // Strata follow the surface above them; water is cut open like glass.
            quad([pa.with_y(FLOOR), pb.with_y(FLOOR), pb.with_y(hb), pa.with_y(ha)], nrm, [[0., ha - FLOOR, (la[1] > 0.0) as u8 as f32, 0.], [0., hb - FLOOR, (lb[1] > 0.0) as u8 as f32, 0.], [0., 0., (lb[1] > 0.0) as u8 as f32, 0.], [0., 0., (la[1] > 0.0) as u8 as f32, 0.]]);
            if la[1] > 0.0 || lb[1] > 0.0 { let (da, db) = (la[1].max(0.0), lb[1].max(0.0)); quad([pa.with_y(ha), pb.with_y(hb), pb.with_y(hb + db), pa.with_y(ha + da)], nrm, [[1., da, 0., 0.], [1., db, 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.]]); }
        }
    };
    let (fw, fh) = (g.fw, g.fh);
    side(fw - 1, &|i| ((fh - 1) * fw + i, vec3(i as f32 * 0.5, 0.0, h)), Vec3::Z);
    side(fw - 1, &|i| (fw - 1 - i, vec3((fw - 1 - i) as f32 * 0.5, 0.0, 0.0)), -Vec3::Z);
    side(fh - 1, &|i| ((fh - 1 - i) * fw + fw - 1, vec3(w, 0.0, (fh - 1 - i) as f32 * 0.5)), Vec3::X);
    side(fh - 1, &|i| (i * fw, vec3(0.0, 0.0, i as f32 * 0.5)), -Vec3::X);

    // The plinth: a stepped frame around the slab.
    let mut ring = |r0: f32, y0: f32, r1: f32, y1: f32, kind: f32| {
        let c = |r: f32, y: f32| [vec3(-r, y, h + r), vec3(w + r, y, h + r), vec3(w + r, y, -r), vec3(-r, y, -r)];
        let (a, b) = (c(r0, y0), c(r1, y1));
        for i in 0..4 {
            let j = (i + 1) % 4;
            let n = (a[j] - a[i]).cross(b[i] - a[i]).normalize();
            let l = (a[j] - a[i]).length();
            let q = (r0 - r1).hypot(y0 - y1);
            quad([a[i], a[j], b[j], b[i]], n, [[kind, 0., 0., 0.], [kind, l, 0., 0.], [kind, l, q, 0.], [kind, 0., q, 0.]]);
        }
    };
    let top = FLOOR + 5.0;
    ring(0.4, top, 0.4, FLOOR, 2.0);
    ring(RIM * 0.45, top + 0.6, 0.4, top, 2.0);
    ring(RIM * 0.62, top + 0.6, RIM * 0.45, top + 0.6, 3.0);
    ring(RIM, top, RIM * 0.62, top + 0.6, 2.0);
    ring(RIM, FLOOR - BASE * 0.35, RIM, top, 2.0);
    ring(RIM + 1.2, FLOOR - BASE * 0.45, RIM, FLOOR - BASE * 0.35, 3.0);
    ring(RIM + 4.5, FLOOR - BASE * 0.55, RIM + 1.2, FLOOR - BASE * 0.45, 2.0);
    ring(RIM + 4.5, FLOOR - BASE, RIM + 4.5, FLOOR - BASE * 0.55, 2.0);
    let (y, m) = (FLOOR - BASE, w.max(h) * 3.0);
    quad([vec3(-m, y, h + m), vec3(w + m, y, h + m), vec3(w + m, y, -m), vec3(-m, y, -m)], Vec3::Y, [[4., 0., 0., 0.]; 4]);
    o
}
