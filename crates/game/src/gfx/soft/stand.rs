//! The cabinet for the software renderer: cut sides of the world, walnut plinth, brass and the table top.
use super::super::cabinet::FLOOR;
use super::super::cam::View;
use super::super::env::Env;
use super::super::ground::{FINE, Ground, palette};
use super::art::*;
use super::raster::P;
use super::things::{Grid, Out, Tri};
use glam::{Vec2, Vec3, Vec3A, vec2, vec3, vec3a};
use mundarium_sim::util::smooth;

struct Face { p: [Vec3; 4], n: Vec3, c: [Vec3A; 4], uv: [[f32; 2]; 4], tex: u8, own: f32, smooth: bool }
#[derive(Default)]
pub struct Stand { faces: Vec<Face>, pub stale: bool, built: f32 }

impl Stand {
    pub fn clear(&mut self) { self.faces.clear(); }
    fn build(&mut self, g: &Ground, art: &Art) {
        self.faces.clear();
        let (w, h) = (g.map.w as f32, g.map.h as f32);
        let pal = palette(0.35, 0.0);
        let noise = &art.noise[0];
        // Water behind glass: a bright line on top, then darker with depth and never quite even.
        let water = |u: f32, d: f32| { let (a, b) = (Vec3A::from_slice(&pal[17]) * 0.85, Vec3A::from_slice(&pal[18]) * 0.75); a.lerp(b, smooth(0.0, 5.5, d)) + vec3a(0.20, 0.30, 0.30) * smooth(0.14, 0.0, d) + vec3a(0.02, 0.05, 0.05) * ((noise.at(u * 11.0, d * 36.0) >> 8 & 255) as f32 / 255.0) };
        const SHELVES: [f32; 9] = [0.0, 0.14, 1.2, 2.4, 3.8, 5.5, 8.0, 11.0, 1e3];
        let wob = |a: f32, k: f32| (noise.at(a * k, 31.0) >> 8 & 255) as f32 / 255.0 - 0.5;
        let layers: [(f32, Vec3A); 6] = [(0.0, vec3a(0.115, 0.075, 0.040)), (0.95, vec3a(0.235, 0.140, 0.070)), (2.8, vec3a(0.330, 0.245, 0.150)), (4.8, vec3a(0.180, 0.160, 0.145)), (7.45, vec3a(0.105, 0.100, 0.105)), (60.0, Vec3A::ZERO)];
        let step = FINE * 2;
        let mut side = |n: usize, at: &dyn Fn(usize) -> (usize, Vec3), nrm: Vec3, run: f32| {
            let mut i = 0;
            while i < n {
                let e = (i + step).min(n);
                let ((a, pa), (b, pb)) = (at(i), at(e));
                let (ha, hb) = (g.fine[a], g.fine[b]);
                let (da, db) = (g.wet[a][1].max(0.0), g.wet[b][1].max(0.0));
                let (ua, ub) = (i as f32 / FINE as f32 + run, e as f32 / FINE as f32 + run);
                let dim = if da + db > 0.0 { 0.72 } else { 1.0 };
                for k in 0..5 {
                    let top = |u: f32, h: f32| if k == 0 { h } else { (h - layers[k].0 - wob(u, 2.8) * 2.4 - wob(u, 11.0) * 0.5).max(FLOOR) };
                    let low = |u: f32, h: f32| if k == 4 { FLOOR } else { (h - layers[k + 1].0 - wob(u, 2.8) * 2.4 - wob(u, 11.0) * 0.5).max(FLOOR) };
                    let (ta, tb, la, lb) = (top(ua, ha), top(ub, hb), low(ua, ha), low(ub, hb));
                    if ta <= la && tb <= lb { continue; }
                    let c = layers[k].1 * dim;
                    let uv = |u: f32, y: f32| [u * DENSITY[6][0], -y * DENSITY[6][1]];
                    self.faces.push(Face { p: [pa.with_y(la), pb.with_y(lb), pb.with_y(tb), pa.with_y(ta)], n: nrm, c: [c * 0.92, c * 0.92, c * 1.06, c * 1.06], uv: [uv(ua, la), uv(ub, lb), uv(ub, tb), uv(ua, ta)], tex: Pattern::Strata as u8, own: 0.0, smooth: k == 0 });
                }
                for z in SHELVES.windows(2) {
                    let (ta, tb, la, lb) = (z[0].min(da), z[0].min(db), z[1].min(da), z[1].min(db));
                    if la <= ta && lb <= tb { break; }
                    self.faces.push(Face { p: [pa.with_y(ha + da - la), pb.with_y(hb + db - lb), pb.with_y(hb + db - tb), pa.with_y(ha + da - ta)], n: nrm, c: [water(ua, la), water(ub, lb), water(ub, tb), water(ua, ta)], uv: [[0.0; 2]; 4], tex: 255, own: 0.35, smooth: true });
                }
                i = e;
            }
        };
        let (fw, fh) = (g.fw, g.fh);
        side(fw - 1, &|i| ((fh - 1) * fw + i, vec3(i as f32 * 0.5, 0.0, h)), Vec3::Z, 0.0);
        side(fw - 1, &|i| (fw - 1 - i, vec3((fw - 1 - i) as f32 * 0.5, 0.0, 0.0)), -Vec3::Z, 311.0);
        side(fh - 1, &|i| ((fh - 1 - i) * fw + fw - 1, vec3(w, 0.0, (fh - 1 - i) as f32 * 0.5)), Vec3::X, 97.0);
        side(fh - 1, &|i| (i * fw, vec3(0.0, 0.0, i as f32 * 0.5)), -Vec3::X, 173.0);

        const RIM: f32 = 7.0;
        const BASE: f32 = 15.0;
        let walnut = vec3a(0.105, 0.055, 0.029);
        let brass = vec3a(0.60, 0.42, 0.16);
        let mut ring = |r0: f32, y0: f32, r1: f32, y1: f32, metal: bool| {
            let c = |r: f32, y: f32| [vec3(-r, y, h + r), vec3(w + r, y, h + r), vec3(w + r, y, -r), vec3(-r, y, -r)];
            let (a, b) = (c(r0, y0), c(r1, y1));
            for i in 0..4 {
                let j = (i + 1) % 4;
                let n = (a[j] - a[i]).cross(b[i] - a[i]).normalize();
                let l = (a[j] - a[i]).length();
                let q = (r0 - r1).hypot(y0 - y1);
                const N: usize = 12;
                for s in 0..N {
                    let (t0, t1) = (s as f32 / N as f32, (s + 1) as f32 / N as f32);
                    let col = if metal { brass } else { walnut };
                    let uv = |t: f32, v: f32| [t * l * DENSITY[7][0] + i as f32 * 40.0, v * DENSITY[7][1] + r0 * 9.0];
                    self.faces.push(Face { p: [a[i].lerp(a[j], t0), a[i].lerp(a[j], t1), b[i].lerp(b[j], t1), b[i].lerp(b[j], t0)], n, c: [col; 4], uv: [uv(t0, 0.0), uv(t1, 0.0), uv(t1, q), uv(t0, q)], tex: if metal { 255 } else { Pattern::Wood as u8 }, own: 0.0, smooth: true });
                }
            }
        };
        let top = FLOOR + 5.0;
        ring(0.4, top, 0.4, FLOOR, false);
        ring(RIM * 0.45, top + 0.6, 0.4, top, false);
        ring(RIM * 0.62, top + 0.6, RIM * 0.45, top + 0.6, true);
        ring(RIM, top, RIM * 0.62, top + 0.6, false);
        ring(RIM, FLOOR - BASE * 0.35, RIM, top, false);
        ring(RIM + 1.2, FLOOR - BASE * 0.45, RIM, FLOOR - BASE * 0.35, true);
        ring(RIM + 4.5, FLOOR - BASE * 0.55, RIM + 1.2, FLOOR - BASE * 0.45, false);
        ring(RIM + 4.5, FLOOR - BASE, RIM + 4.5, FLOOR - BASE * 0.55, false);
        // The table, darker with the distance.
        let (y, m) = (FLOOR - BASE, w.max(h) * 3.0);
        let mid = vec2(w, h) * 0.5;
        const T: usize = 36;
        let pos = |i: usize, half: f32| { let t = i as f32 / T as f32 * 2.0 - 1.0; t.signum() * t.abs().powf(1.9) * (m + half) };
        let col = |c: Vec2| {
            let far = (c / vec2(w, h)).length();
            let e = c.abs() - vec2(w, h) * 0.5 - 14.0;
            vec3a(0.050, 0.031, 0.020) * (0.30 + 0.70 * smooth(0.0, 60.0, e.x.max(e.y))) * (-far * far * 1.15).exp()
        };
        for j in 0..T { for i in 0..T {
            let (x0, x1, z0, z1) = (pos(i, mid.x), pos(i + 1, mid.x), pos(j, mid.y), pos(j + 1, mid.y));
            if x0 > -w * 0.5 && x1 < w * 0.5 && z0 > -h * 0.5 && z1 < h * 0.5 { continue; }
            let q = [vec2(x0, z1), vec2(x1, z1), vec2(x1, z0), vec2(x0, z0)];
            self.faces.push(Face { p: q.map(|c| vec3(c.x + mid.x, y, c.y + mid.y)), n: Vec3::Y, c: q.map(col), uv: q.map(|c| [c.x * 0.5, c.y * 2.4]), tex: Pattern::Wood as u8, own: 0.0, smooth: false });
        } }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, g: &Ground, env: &Env, view: &View, art: &Art, day: &[Vec3; 2], grid: &Grid, out: &mut Out) {
        // Close to the land the cabinet cannot be seen at all.
        let (w, h) = (g.map.w as f32, g.map.h as f32);
        let beyond = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.0)].iter().any(|(x, y)| { let d = view.ray(vec2(*x, *y) * view.size); if d.y > -0.03 { return true; } let p = view.eye - d * (view.eye.y / d.y); p.x < 2.0 || p.z < 2.0 || p.x > w - 2.0 || p.z > h - 2.0 });
        if !beyond { return; }
        if self.faces.is_empty() || (self.stale && (env.time - self.built).abs() > 3.0) { self.build(g, art); self.stale = false; self.built = env.time; }
        let lamp = vec3(-0.35, 0.80, 0.55).normalize();
        let room = vec3a(1.0, 0.86, 0.68);
        for f in &self.faces {
            if (f.p[0] - view.eye).dot(f.n) >= 0.0 { continue; }
            let mut p = [P::default(); 4];
            let mut ok = true;
            for i in 0..4 { match view.project(f.p[i]) { Some((v, w)) => p[i] = P { x: v.x, y: v.y, z: 1.0 / w }, None => ok = false } }
            if !ok { continue; }
            let (x0, x1) = (p[0].x.min(p[1].x).min(p[2].x).min(p[3].x), p[0].x.max(p[1].x).max(p[2].x).max(p[3].x));
            let (y0, y1) = (p[0].y.min(p[1].y).min(p[2].y).min(p[3].y), p[0].y.max(p[1].y).max(p[2].y).max(p[3].y));
            if x1 < 0.0 || y1 < 0.0 || x0 > view.size.x || y0 > view.size.y { continue; }
            // At night the lamp of the room is turned down, most of all over the cut sides, or the sea would glow under a dark world.
            let dim = 1.0 - env.night * if f.own > 0.0 { 0.80 } else if f.tex == Pattern::Strata as u8 { 0.62 } else { 0.35 };
            let light = room * dim * (0.30 + 0.95 * f.n.dot(lamp).max(0.0)) + Vec3A::from(day[0]) * f.n.dot(env.sun).max(0.0) + Vec3A::from(day[1]);
            let c: [[u8; 3]; 4] = std::array::from_fn(|i| { let k = super::finish::corner(p[i].x / view.size.x, p[i].y / view.size.y); art.show(Vec3::from(f.c[i] * light + f.c[i] * f.own * dim)).map(|v| (v as f32 * k) as u8) });
            for t in [[0usize, 1, 2], [0, 2, 3]] {
                let id = out.tris.len() as u32;
                out.tris.push(Tri { p: t.map(|i| p[i]), c: t.map(|i| c[i]), uv: t.map(|i| f.uv[i]), tex: f.tex, mip: 0, mark: if f.smooth { 128 | (f.own.to_bits() >> 16) as u8 | f.tex & 1 } else { 0 } });
                let bins = &mut out.bins;
                grid.touch(x0, y0, x1, y1, |b| bins[b].push(id));
            }
        }
    }
}
