//! Shadows of hills, houses and trees: for every spot of the map, the height up to which it lies in the shade.
//! The table is swept once along the rays of the sun, so its cost does not depend on how many things cast shadows.
use super::super::ground::{FINE, Ground};
use super::raster::{P, spans};
use super::simd::{F4, sat};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::util::{hash01, smooth};

/// Half of the width of the sun in the sky, as the tangent of an angle. A little more than the true one: the edge of a shadow
/// should look soft already at the foot of a mountain that is as high as twenty houses.
const DISC: f32 = 0.016;

/// Blotches of foliage, 0..1.
fn leafy(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i32, b: i32| hash01(ix as i32 + a, iy as i32 + b, 77);
    let (l, r) = (h(0, 0) + (h(1, 0) - h(0, 0)) * u, h(0, 1) + (h(1, 1) - h(0, 1)) * u);
    l + (r - l) * v
}

#[derive(Default)]
pub struct Shade {
    /// First sample, samples per cell, size.
    pub at: Vec2, pub res: f32, pub w: usize, pub h: usize,
    /// Rows run along z instead of x when the sun stands east or west.
    swap: bool,
    /// Where the sun stands.
    pub sun: Vec3,
    /// How many leaves have fallen.
    pub bare: f32,
    top: Vec<f32>,
    /// Up to this height nothing of the sun is seen, and from the other one on all of it. Close to what throws a shadow they
    /// are the same, far from it they part. The lower one may lie below the ground: then a part of the sun is seen there.
    s: Vec<f32>,
    lit: Vec<f32>,
    /// Of the last two rows of the sweep: the height below which all of the sun is gone, and how much of its breadth is covered.
    back: Vec<f32>,
    row: usize,
    /// Rows of bare land, then things, then the sweep, then the shadows of bare trees.
    stage: u8,
}

impl Shade {
    /// Starts a new table over a rectangle of the map.
    pub fn begin(&mut self, at: Vec2, size: Vec2, res: f32, sun: Vec3, bare: f32) {
        self.swap = sun.x.abs() > sun.z.abs();
        let (at, size) = if self.swap { (vec2(at.y, at.x), vec2(size.y, size.x)) } else { (at, size) };
        (self.at, self.res, self.sun, self.bare) = (at, res, sun, bare);
        // The last sample may lie a little beyond the rectangle, but never short of its end.
        (self.w, self.h) = ((size.x * res).ceil() as usize + 1, (size.y * res).ceil() as usize + 1);
        self.top.resize(self.w * self.h, 0.0);
        self.s.resize(self.w * self.h, 0.0);
        self.lit.resize(self.w * self.h, 0.0);
        (self.row, self.stage) = (0, 0);
    }
    pub fn done(&self) -> bool { self.stage > 3 }
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { [&self.top, &self.s, &self.lit, &self.back].iter().map(|v| v.capacity() * 4).sum() }
    /// Only what lets light through is still missing.
    pub fn last(&self) -> bool { self.stage == 3 }
    /// Length of the shadow of a thing one unit high.
    pub fn reach(&self) -> f32 { vec2(self.sun.x, self.sun.z).length() / self.sun.y.max(0.05) }
    /// Whether the finished table knows the shade everywhere in a rectangle of the map.
    pub fn holds(&self, a: Vec2, b: Vec2) -> bool {
        if self.w < 2 || self.h < 2 || !self.done() { return false; }
        let (a, b) = if self.swap { (vec2(a.y, a.x), vec2(b.y, b.x)) } else { (a, b) };
        let (p, q) = ((a - self.at) * self.res, (b - self.at) * self.res);
        p.x > -0.01 && p.y > -0.01 && q.x <= self.w as f32 - 0.99 && q.y <= self.h as f32 - 0.99
    }
    /// Works on the table for some milliseconds. `outer` is a finished table that knows what stands beyond the edge of this one.
    pub fn advance(&mut self, g: &Ground, casters: &(dyn Fn(&mut Shade) + Sync), outer: Option<&Shade>, most: f32) {
        let t = std::time::Instant::now();
        while t.elapsed().as_secs_f32() * 1000.0 < most {
            match self.stage {
                0 => { let a = self.row; self.land(g, a, a + 16); self.row += 16; if self.row >= self.h { (self.row, self.stage) = (0, 1); } }
                1 => { casters(self); self.stage = 2; }
                2 => if self.sweep(32, outer) { self.stage = 3; },
                3 => { casters(self); self.stage = 4; }
                _ => return,
            }
        }
    }
    /// Bare ground of a range of rows.
    pub fn land(&mut self, g: &Ground, from: usize, to: usize) {
        let k = FINE as f32 / self.res;
        let (limx, limz) = (g.fw as f32 - 1.001, g.fh as f32 - 1.001);
        for j in from..to.min(self.h) {
            let v = self.at.y * FINE as f32 + j as f32 * k;
            let line = &mut self.top[j * self.w..(j + 1) * self.w];
            for (i, o) in line.iter_mut().enumerate() {
                let u = self.at.x * FINE as f32 + i as f32 * k;
                let (x, z) = if self.swap { (v, u) } else { (u, v) };
                let (x, z) = (x.clamp(0.0, limx), z.clamp(0.0, limz));
                let (ix, iz) = (x as usize, z as usize);
                let (fx, fz) = (x - ix as f32, z - iz as f32);
                let q = iz * g.fw + ix;
                let (a, b, c, d) = (g.fine[q], g.fine[q + 1], g.fine[q + g.fw], g.fine[q + g.fw + 1]);
                let (l, r) = (a + (b - a) * fx, c + (d - c) * fx);
                *o = l + (r - l) * fz;
            }
        }
    }
    /// The land has moved since the table was made: open ground stays open, whether it has sunk or risen. Where it has moved
    /// a lot, nothing is left of what threw a shadow there.
    pub fn mend(&mut self, g: &Ground, x: usize, z: usize, side: usize) {
        if !self.done() || self.w < 2 { return; }
        let (u, v) = if self.swap { (z, x) } else { (x, z) };
        let lim = |v: f32, n: usize| (v.max(0.0) as usize).min(n);
        let (x0, x1) = (lim((u as f32 - self.at.x) * self.res, self.w), lim((u as f32 + side as f32 - self.at.x) * self.res + 1.0, self.w));
        let (y0, y1) = (lim((v as f32 - self.at.y) * self.res, self.h), lim((v as f32 + side as f32 - self.at.y) * self.res + 1.0, self.h));
        for j in y0..y1 { for i in x0..x1 {
            let o = j * self.w + i;
            let (a, b) = (self.at.x + i as f32 / self.res, self.at.y + j as f32 / self.res);
            let y = g.height(if self.swap { vec2(b, a) } else { vec2(a, b) });
            if self.s[o] > self.top[o] + 0.02 && (y - self.top[o]).abs() < 0.25 { continue; }
            (self.s[o], self.lit[o], self.top[o]) = (y, y, y);
        } }
    }
    fn to(&self, p: Vec3) -> P { let (u, v) = if self.swap { (p.z, p.x) } else { (p.x, p.z) }; P { x: (u - self.at.x) * self.res + 0.5, y: (v - self.at.y) * self.res + 0.5, z: p.y } }
    pub fn covers(&self, p: Vec2, r: f32) -> bool { let q = self.to(vec3(p.x, 0.0, p.y)); let r = r * self.res; q.x > -r && q.y > -r && q.x < self.w as f32 + r && q.y < self.h as f32 + r }
    /// A solid triangle seen from above.
    pub fn solid(&mut self, t: [Vec3; 3]) {
        let p = t.map(|v| self.to(v));
        let a = super::raster::area(&p);
        if a.abs() < 1e-5 { return; }
        let (zx, zy) = super::raster::slope(&p, [p[0].z, p[1].z, p[2].z], 1.0 / a);
        let (w, h) = (self.w, self.h);
        let top = &mut self.top;
        spans(p, [0, 0, w as i32, h as i32], |y, x0, x1| {
            let mut z = p[0].z + (x0 as f32 + 0.5 - p[0].x) * zx + (y as f32 + 0.5 - p[0].y) * zy;
            for o in &mut top[y as usize * w + x0 as usize..y as usize * w + x1 as usize] { *o = o.max(z); z += zx; }
        });
    }
    /// A round crown: `sharp` 1 for cones, 0 for balls, `bare` 1 when all the leaves are gone.
    pub fn crown(&mut self, p: Vec3, r: f32, tall: f32, sharp: f32, bare: f32) {
        if bare >= 1.0 { return; }
        let c = self.to(p);
        let r = (r * self.res).max(0.8);
        let (x0, x1) = (((c.x - r).max(0.0)) as usize, ((c.x + r).min(self.w as f32 - 1.0)).max(0.0) as usize);
        let (y0, y1) = (((c.y - r).max(0.0)) as usize, ((c.y + r).min(self.h as f32 - 1.0)).max(0.0) as usize);
        for y in y0..=y1 { for x in x0..=x1 {
            let (dx, dy) = (x as f32 + 0.5 - c.x, y as f32 + 0.5 - c.y);
            let d = (dx * dx + dy * dy) / (r * r);
            // Leaves let some of the light through, most of all at the edge.
            let ragged = if self.res > 6.0 { leafy((self.at.x + x as f32 / self.res) * 5.0, (self.at.y + y as f32 / self.res) * 5.0) } else { 0.45 };
            let d = d * (0.72 + 0.62 * ragged);
            // Leaves fall in clusters.
            if bare > 0.0 && bare * 1.04 > smooth(0.18, 0.82, leafy((self.at.x + x as f32 / self.res) * 3.1 + 40.0, (self.at.y + y as f32 / self.res) * 3.1)) { continue; }
            if d < 1.0 { let k = (1.0 - d).sqrt(); let f = k + ((1.0 - d.sqrt()) - k) * sharp; let o = &mut self.top[y * self.w + x]; *o = o.max(p.y + tall * (0.30 + 0.70 * f)); }
        } }
    }
    /// A tree without leaves, laid over the finished table where its shadow falls: a thin veil of twigs and, if the table is
    /// fine enough, every branch. Swept along with the rest it would be a wall down to the ground, as dark as a full crown.
    pub fn branches(&mut self, p: Vec3, turn: [f32; 2], size: f32, [r, tall]: [f32; 2], twigs: &[(Vec3, Vec3, f32)], bare: f32) {
        let fall = vec2(self.sun.x, self.sun.z) / self.sun.y.max(0.05);
        let (w, h, res, at, swap) = (self.w, self.h, self.res, self.at, self.swap);
        // Sample under a place on the map, `None` outside.
        let spot = |g: Vec2| { let (u, v) = if swap { (g.y, g.x) } else { (g.x, g.y) }; let (x, y) = ((u - at.x) * res + 0.5, (v - at.y) * res + 0.5); (x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32).then(|| y as usize * w + x as usize) };
        // Where the shadow of a point lands: the ground there may lie higher or lower than at the foot of the tree.
        let top = &self.top;
        let land = |q: Vec3| { let mut g = vec2(q.x, q.z) - fall * (q.y - p.y); for _ in 0..2 { if let Some(o) = spot(g) { g = vec2(q.x, q.z) - fall * (q.y - top[o]).max(0.0); } } g };
        // The higher the shade reaches over the ground, up to 0.4, the darker it is.
        let (lit, dark) = (&mut self.lit, &mut self.s);
        let mut lay = |o: usize, much: f32| { let y = top[o] + much; if lit[o] < y { (lit[o], dark[o]) = (y, y); } };
        let mid = land(p + Vec3::Y * tall * 0.70);
        let way = fall.normalize_or(Vec2::X);
        let (long, wide) = ((r * r + (tall * 0.30 * fall.length()).powi(2)).sqrt(), r);
        let fine = res > 6.0;
        let n = (long * res) as i32 + 1;
        for j in -n..=n { for i in -n..=n {
            let g = mid + vec2(i as f32, j as f32) / res;
            let q = g - mid;
            let d = (q.dot(way) / long).powi(2) + (q.perp_dot(way) / wide).powi(2);
            if d >= 1.0 { continue; }
            let Some(o) = spot(g) else { continue };
            lay(o, bare * smooth(1.0, 0.35, d) * if fine { 0.11 + 0.11 * leafy(g.x * 7.0, g.y * 7.0) } else { 0.21 });
        } }
        if !fine { return; }
        for (a, b, thick) in std::iter::once(&(Vec3::ZERO, Vec3::Y * 0.72, 0.10)).chain(twigs) {
            let q = |v: Vec3| { let v = v * size; land(p + vec3(v.x * turn[0] - v.z * turn[1], v.y, v.x * turn[1] + v.z * turn[0])) };
            let (a, b) = (q(*a), q(*b));
            let broad = thick * size * res;
            let much = bare * 0.36 * broad.clamp(0.45, 1.0);
            let side = (b - a).perp().normalize_or(Vec2::X) / res;
            let (n, m) = (((b - a).length() * res) as usize + 1, (broad as usize).clamp(1, 5));
            for i in 0..=n { for k in 0..m { if let Some(o) = spot(a.lerp(b, i as f32 / n as f32) + side * (k as f32 - (m - 1) as f32 * 0.5)) { lay(o, much); } } }
        }
    }
    /// Heights of the shade over a point given in the order of the table.
    fn over(&self, u: f32, v: f32) -> [f32; 2] {
        let (x, y) = (((u - self.at.x) * self.res).clamp(0.0, self.w as f32 - 1.001), ((v - self.at.y) * self.res).clamp(0.0, self.h as f32 - 1.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let o = iy * self.w + ix;
        [&self.s, &self.lit].map(|s| { let (l, r) = (s[o] + (s[o + 1] - s[o]) * fx, s[o + self.w] + (s[o + self.w + 1] - s[o + self.w]) * fx); l + (r - l) * fy })
    }
    /// Carries the shade on by some rows. Returns true when the table is complete.
    pub fn sweep(&mut self, rows: usize, outer: Option<&Shade>) -> bool {
        let (sx, sz) = if self.swap { (self.sun.z, self.sun.x) } else { (self.sun.x, self.sun.z) };
        let flat = (sx * sx + sz * sz).sqrt().max(1e-4);
        let w = self.w;
        let step = 1.0 / sz.abs().max(1e-4);
        let dx = sx * step;
        // Fall of a ray over one row: one from the upper rim of the sun and one from the lower.
        let long = flat * step / self.res;
        let tall = self.sun.y / flat;
        let (drop, less) = ((tall + DISC) * long, (tall - DISC).max(0.004) * long);
        // The sun is as wide as it is high: at its sides a shadow spreads over as many texels for every unit between those rays.
        let wide = self.res * (1.0 + dx * dx).sqrt() * (1.0 + tall * tall).sqrt();
        // A mountain outside throws its shadow into the table over the edge that faces the sun.
        let (at, res) = (self.at, self.res);
        let edge = |y: usize, i: usize, top: f32| -> [f32; 3] {
            let [d, l] = outer.map_or([top; 2], |t| t.over(at.x + i as f32 / res, at.y + y as f32 / res));
            if l <= top { [top, top, 1.0] } else if d >= top { [d, l, 1.0] } else { [top, l, (l - top) / (l - d)] }
        };
        for _ in 0..rows {
            if self.row >= self.h { break; }
            // Work away from the sun.
            let (y, up) = if sz > 0.0 { let y = self.h - 1 - self.row; (y, y + 1) } else { (self.row, self.row.wrapping_sub(1)) };
            let first = self.row == 0;
            self.row += 1;
            // Swaying a little from row to row, the rays spread even when they run along the table.
            let way = dx + if y & 1 == 0 { 0.03 } else { -0.03 };
            let (k, f) = (way.floor() as isize, way - way.floor());
            let (top, above) = (&self.top[y * w..(y + 1) * w], if first { &[][..] } else { &self.top[up * w..(up + 1) * w] });
            let (lit, before) = if first { (&mut self.lit[y * w..(y + 1) * w], &[][..]) } else {
                let (a, b) = self.lit.split_at_mut(y.max(up) * w);
                if y > up { (&mut b[..w], &a[up * w..]) } else { (&mut a[y * w..], &b[..w]) }
            };
            let dark = &mut self.s[y * w..(y + 1) * w];
            self.back.resize(w * 4, 0.0);
            let (new, old) = self.back.split_at_mut(w * 2);
            let (new, old) = if y & 1 == 0 { (new, &*old) } else { (old, &*new) };
            let ((low, much), (low_, much_)) = (new.split_at_mut(w), old.split_at(w));
            let lo = if first { w } else { ((-k).max(0) as usize).min(w) };
            let hi = ((w as isize - 1 - k.max(0)).clamp(0, w as isize) as usize).max(lo);
            let (lo, hi) = if hi - lo < 4 { (w, w) } else { (lo, hi) };
            for i in (0..lo).chain(hi..w) {
                let [d, l, c] = edge(y, i, top[i]);
                (low[i], lit[i], much[i]) = (d, l, c);
                dark[i] = if c > 0.985 { d } else { l - (l - top[i]) / c.max(1e-3) };
            }
            if lo >= hi { continue; }
            let n = hi - lo;
            let p = (lo as isize + k) as usize;
            let (dark, lit, low, much, t) = (&mut dark[lo..hi], &mut lit[lo..hi], &mut low[lo..hi], &mut much[lo..hi], &top[lo..hi]);
            let old: [[&[f32]; 4]; 2] = [p, p + 1].map(|p| [&low_[p..p + n], &before[p..p + n], &much_[p..p + n], &above[p..p + n]]);
            let one = F4::all(1.0);
            let mut i = 0;
            while i < n {
                let at = i.min(n - 4);
                i += 4;
                let y = F4::read(&t[at..]);
                let mut put = |d: F4, l: F4, c: F4, seen: F4| { d.write(&mut low[at..]); l.write(&mut lit[at..]); c.write(&mut much[at..]); seen.write(&mut dark[at..]); };
                // What hides the sun from here, seen from one of two places in the row before: the height below which all of the
                // sun is gone, the one above which nothing is, and how much of its breadth is covered. Ground that is no higher
                // than this spot hides nothing.
                let from = |r: &[&[f32]; 4]| {
                    let (d, l, c, t) = (F4::read(&r[0][at..]) - drop, F4::read(&r[1][at..]) - less, F4::read(&r[2][at..]), F4::read(&r[3][at..]) - drop);
                    let near = y.lt(t);
                    (F4::pick(near, d.max(t), d), l, F4::pick(near, one, c.and(y.lt(l))))
                };
                let ((d0, l0, c0), (d1, l1, c1)) = (from(&old[0]), from(&old[1]));
                if y.lt(l0.max(l1)).bits() == 0 { put(y, y, one, y); continue; }
                if c0.min(c1).lt(one).bits() == 0 && d0.min(d1).lt(y).bits() == 0 { let d = d0 + (d1 - d0) * f; put(d, l0 + (l1 - l0) * f, one, d); continue; }
                let (a, b) = (c0 * (1.0 - f), c1 * f);
                let c = a + b;
                let m = one / c.max(F4::all(1e-6));
                let (d, l) = ((a * d0 + b * d1) * m, (a * l0 + b * l1) * m);
                // Carried on from row to row the edge would blur by itself. It is kept as sharp as it should be so far away.
                let sharp = c * (one - c) * 4.0 / (((l - d) * wide + 1.2) * (c1 - c0).abs().max(F4::all(1e-4)));
                let c = sat((c - 0.5) * sharp.max(one).min(F4::all(1.5)) + 0.5);
                let shut = F4::all(0.004).lt(c).and(y.lt(l));
                let (d, l, c) = (F4::pick(shut, d, y), F4::pick(shut, l, y), F4::pick(shut, c, one));
                // Where only a part of the sun is hidden, the lower height tells how much.
                let part = c * sat((l - y) / (l - d).max(F4::all(1e-3)));
                let seen = F4::pick(F4::all(0.985).lt(part), d, l - (l - y) / part.max(F4::all(1e-3)));
                put(d, l, c, F4::pick(shut, seen, y));
            }
        }
        self.row >= self.h
    }
    /// Both heights of the shade along a row of ground texels. Returns false if the row leaves the table.
    pub fn line(&self, x: f32, z: f32, step: f32, out: [&mut [f32]; 2]) -> bool {
        let n = out[0].len();
        if self.w < 2 || self.h < 2 { return false; }
        let (fx, fz) = ((x - if self.swap { self.at.y } else { self.at.x }) * self.res, (z - if self.swap { self.at.x } else { self.at.y }) * self.res);
        let k = step * self.res;
        let (wx, wz) = if self.swap { (self.h, self.w) } else { (self.w, self.h) };
        if fx < -0.01 || fz < -0.01 || fx + k * (n - 1) as f32 > wx as f32 - 0.99 || fz > wz as f32 - 0.99 { return false; }
        let fz = fz.clamp(0.0, wz as f32 - 1.001);
        let (iz, dz) = (fz as usize, fz.fract());
        let top = wx as f32 - 1.001;
        for (s, out) in [&self.s, &self.lit].into_iter().zip(out) {
            if self.swap { for (i, o) in out.iter_mut().enumerate() { let u = (fx + k * i as f32).clamp(0.0, top); let ix = u as usize; let f = u - ix as f32; let q = ix * self.w + iz; let (a, b, c, d) = (s[q], s[q + 1], s[q + self.w], s[q + self.w + 1]); let (l, r) = (a + (b - a) * dz, c + (d - c) * dz); *o = l + (r - l) * f; } }
            else { let (r0, r1) = (&s[iz * self.w..(iz + 1) * self.w], &s[(iz + 1) * self.w..(iz + 2) * self.w]); for (i, o) in out.iter_mut().enumerate() { let u = (fx + k * i as f32).clamp(0.0, top); let ix = u as usize; let f = u - ix as f32; let (l, r) = (r0[ix] + (r1[ix] - r0[ix]) * dz, r0[ix + 1] + (r1[ix + 1] - r0[ix + 1]) * dz); *o = l + (r - l) * f; } }
        }
        true
    }
    /// How much of the sun reaches a point, `None` outside the table.
    pub fn sun(&self, p: Vec3) -> Option<f32> {
        let q = self.to(p);
        let (x, y) = (q.x - 0.5, q.y - 0.5);
        if self.w < 2 || x < 0.0 || y < 0.0 || x >= self.w as f32 - 1.0 || y >= self.h as f32 - 1.0 { return None; }
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let o = iy * self.w + ix;
        let [dark, lit] = [&self.s, &self.lit].map(|s| { let (l, r) = (s[o] + (s[o + 1] - s[o]) * fx, s[o + self.w] + (s[o + self.w + 1] - s[o + self.w]) * fx); l + (r - l) * fy });
        Some(1.0 - smooth(0.05, 0.40 + lit - dark, lit - p.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A wall on a plain throws a shadow of the right length, away from the sun, whichever way the sun stands.
    #[test]
    fn wall() {
        let g = Ground::new(64, 64);
        for sun in [vec3(0.0, 0.5, 1.0), vec3(0.0, 0.5, -1.0), vec3(1.0, 0.5, 0.0), vec3(-1.0, 0.5, 0.2), vec3(0.6, 0.5, 0.7)] {
            let sun = sun.normalize();
            let mut s = Shade::default();
            s.begin(Vec2::ZERO, vec2(64.0, 64.0), 4.0, sun, 0.0);
            s.land(&g, 0, s.h);
            s.crown(vec3(32.0, 0.0, 32.0), 2.0, 4.0, 0.0, 0.0);
            while !s.sweep(50, None) {}
            let away = -vec2(sun.x, sun.z).normalize();
            let len = 4.0 * vec2(sun.x, sun.z).length() / sun.y;
            let lit = |d: f32| s.sun(vec3(32.0 + away.x * d, 0.0, 32.0 + away.y * d)).unwrap();
            assert!(lit(len * 0.6) < 0.1, "{sun} {}", lit(len * 0.6));
            assert!(lit(len + 4.0) > 0.95, "{sun}");
            assert!(lit(-4.0) > 0.95, "{sun}");
            let mut row = [[0.0; 9]; 2];
            let [dark, lit] = &mut row;
            assert!(s.line(20.0, 32.0, 1.0, [dark, lit]));
            let one = |y: f32| s.sun(vec3(24.0, y, 32.0)).unwrap();
            assert!(one(row[1][4] - 0.05) > 0.9, "{sun} {}", one(row[1][4] - 0.05));
            assert!(one(row[0][4] - 0.40) < 0.1, "{sun} {}", one(row[0][4] - 0.40));
        }
    }
    /// The shadow of a tall thing has a sharp edge at its foot and a wide one far away.
    #[test]
    fn far_shadows_are_soft() {
        let g = Ground::new(256, 64);
        let sun = vec3(-1.0, 0.25, 0.0).normalize();
        let mut s = Shade::default();
        s.begin(Vec2::ZERO, vec2(256.0, 64.0), 2.0, sun, 0.0);
        s.land(&g, 0, s.h);
        // Two walls, one twenty times as high as the other.
        let mut wall = |x: f32, tall: f32| { let q = [vec3(x, tall, 20.0), vec3(x + 1.0, tall, 20.0), vec3(x + 1.0, tall, 44.0), vec3(x, tall, 44.0)]; s.solid([q[0], q[1], q[2]]); s.solid([q[0], q[2], q[3]]); };
        wall(20.0, 1.5);
        wall(60.0, 30.0);
        while !s.sweep(50, None) {}
        let edge = |from: f32, to: f32| { let n = 800; (0..n).filter(|i| { let v = s.sun(vec3(from + (to - from) * *i as f32 / n as f32, 0.0, 32.0)).unwrap(); v > 0.05 && v < 0.95 }).count() as f32 * (to - from) / n as f32 };
        let (near, far) = (edge(21.5, 40.0), edge(61.5, 250.0));
        assert!(near < 2.2 && far > near * 4.0, "near {near}, far {far}");
    }
    /// The sides of a shadow part with the distance as well, not only its end.
    #[test]
    fn far_shadows_are_soft_at_their_sides() {
        let g = Ground::new(256, 160);
        for sun in [vec3(-1.0, 0.25, 0.0), vec3(-1.0, 0.25, 0.23), vec3(-1.0, 0.25, -0.23)] {
            let sun = sun.normalize();
            let mut s = Shade::default();
            s.begin(Vec2::ZERO, vec2(256.0, 160.0), 2.0, sun, 0.0);
            s.land(&g, 0, s.h);
            let q = [vec3(20.0, 60.0, 68.0), vec3(24.0, 60.0, 68.0), vec3(24.0, 60.0, 92.0), vec3(20.0, 60.0, 92.0)];
            s.solid([q[0], q[1], q[2]]);
            s.solid([q[0], q[2], q[3]]);
            while !s.sweep(50, None) {}
            // Width of the twilight across the shadow at some distance.
            let away = -vec2(sun.x, sun.z).normalize();
            let edge = |d: f32| {
                let p = vec2(22.0, 80.0) + away * d;
                let at = |k: f32| s.sun(vec3(p.x, 0.0, p.y + k)).unwrap();
                assert!(at(0.0) < 0.05, "{sun}: no shadow after {d}");
                (0..400).filter(|i| { let v = at(-20.0 + *i as f32 * 0.1); v > 0.05 && v < 0.95 }).count() as f32 * 0.1 / 2.0
            };
            let (near, far) = (edge(8.0), edge(150.0));
            assert!(near < 1.0 && far > 2.0 && far < 6.0, "{sun}: near {near}, far {far}");
        }
    }
    /// A tree without leaves throws the thin shadow of its branches, at the place where that of its crown would be.
    #[test]
    fn bare_trees_let_the_light_through() {
        let g = Ground::new(64, 64);
        let twigs: Vec<(Vec3, Vec3, f32)> = (0..9).map(|i| { let a = i as f32 * 0.7; (Vec3::Y * (0.5 + i as f32 * 0.05), vec3(a.cos() * 0.4, 1.0 + i as f32 * 0.05, a.sin() * 0.4), 0.03) }).collect();
        for sun in [vec3(0.0, 0.5, 1.0), vec3(1.0, 0.5, 0.2), vec3(-0.6, 0.6, 0.7)] { for res in [2.0, 12.0] {
            let sun = sun.normalize();
            let foot = vec3(32.0, 0.0, 32.0);
            let shadow = vec2(32.0, 32.0) - vec2(sun.x, sun.z) / sun.y * 2.0;
            // Mean light around the middle of the shadow, and the darkest point there.
            let light = |bare: f32| {
                let mut s = Shade::default();
                s.begin(vec2(20.0, 20.0), Vec2::splat(24.0), res, sun, bare);
                let tree = |s: &mut Shade| if s.last() { s.branches(foot, [1.0, 0.0], 2.0, [1.0, 2.9], &twigs, bare) } else { s.crown(foot, 1.0, 2.9, 0.0, bare) };
                s.advance(&g, &tree, None, 1e6);
                assert!(s.done());
                let all: Vec<f32> = (0..400).map(|i| s.sun(vec3(shadow.x + (i % 20) as f32 * 0.05 - 0.475, 0.0, shadow.y + (i / 20) as f32 * 0.05 - 0.475)).unwrap()).collect();
                (all.iter().sum::<f32>() / 400.0, all.iter().fold(1.0f32, |a, b| a.min(*b)))
            };
            let (full, bare) = (light(0.0), light(1.0));
            assert!(full.0 < 0.15, "{sun} {res}: {full:?} below leaves");
            assert!(bare.0 > 0.45 && bare.0 < 0.92, "{sun} {res}: {bare:?} below branches");
            assert!(res < 6.0 || bare.1 < 0.45, "{sun} {res}: {bare:?}, no branch throws a shadow");
        } }
    }
    /// A small table knows about a tower that stands outside of it.
    #[test]
    fn shadows_from_outside() {
        let g = Ground::new(64, 64);
        for sun in [vec3(0.0, 0.3, 1.0), vec3(0.1, 0.3, -1.0), vec3(1.0, 0.3, 0.0), vec3(-1.0, 0.3, 0.2), vec3(0.6, 0.3, 0.7), vec3(-0.6, 0.3, 0.7)] {
            let sun = sun.normalize();
            let away = -vec2(sun.x, sun.z).normalize();
            let tower = vec2(32.0, 32.0) - away * 12.0;
            let table = |at: Vec2, size: f32, res: f32, outer: Option<&Shade>| {
                let mut s = Shade::default();
                s.begin(at, Vec2::splat(size), res, sun, 0.0);
                s.land(&g, 0, s.h);
                s.crown(vec3(tower.x, 0.0, tower.y), 2.5, 8.0, 0.0, 0.0);
                while !s.sweep(7, outer) {}
                s
            };
            let wide = table(Vec2::ZERO, 64.0, 2.0, None);
            let near = table(vec2(26.0, 26.0), 12.0, 8.0, Some(&wide));
            let alone = table(vec2(26.0, 26.0), 12.0, 8.0, None);
            let p = vec3(32.0, 0.0, 32.0);
            assert!(near.sun(p).unwrap() < 0.1, "{sun} {:?}", near.sun(p));
            assert!(alone.sun(p).unwrap() > 0.9, "the tower should be outside, {sun}");
            let beside = vec2(32.0, 32.0) + away.perp() * 5.0;
            assert!(near.sun(vec3(beside.x, 0.0, beside.y)).unwrap() > 0.9, "{sun}");
        }
    }
    /// The sharp table and the one of the whole map must agree with each other and with rays sent out one by one.
    #[test]
    fn tables_agree() {
        use mundarium_sim::{view::{Focus, Frame}, world::{World, WorldCfg}};
        let mut cfg = WorldCfg::default();
        (cfg.map.seed, cfg.map.size) = (4, 128);
        let mut w = World::new(cfg);
        let mut f = Frame::default();
        w.frame(Focus::None, 0, &mut f);
        let mut g = Ground::new(w.map.w, w.map.h);
        g.update(&f.chunks);
        for sun in [vec3(0.5, 0.35, 0.8), vec3(0.8, 0.3, 0.5), vec3(-0.8, 0.3, 0.5), vec3(-0.5, 0.35, -0.8)] {
            let sun = sun.normalize();
            let mut wide = Shade::default();
            wide.begin(Vec2::ZERO, Vec2::splat(128.0), 2.0, sun, 0.0);
            wide.land(&g, 0, wide.h);
            while !wide.sweep(50, None) {}
            let mut near = Shade::default();
            near.begin(vec2(40.0, 40.0), Vec2::splat(48.0), 12.0, sun, 0.0);
            near.land(&g, 0, near.h);
            while !near.sweep(50, Some(&wide)) {}
            let (mut off, mut n, mut sum, mut err) = (0, 0, [0.0f32; 3], [0.0f32; 2]);
            // The truth: how many of some rays from the disc of the sun get through.
            let flat = vec2(sun.x, sun.z);
            let side = flat.perp().normalize();
            let rays = |p: Vec2, y: f32| (0..9).filter(|i| {
                let (a, b) = ((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0);
                let way = (flat.normalize() + side * a * DISC * 0.7 * (1.0 + (sun.y / flat.length()).powi(2)).sqrt()).normalize();
                let rise = sun.y / flat.length() + b * DISC * 0.7;
                !(1..700).any(|k| { let d = k as f32 * 0.1; let q = p + way * d; q.x > 0.0 && q.y > 0.0 && q.x < 127.0 && q.y < 127.0 && g.height(q) > y + 0.10 + rise * d })
            }).count() as f32 / 9.0;
            for z in 42..86 { for x in 42..86 {
                let p = vec2(x as f32 + 0.3, z as f32 + 0.6);
                let y = g.height(p) + g.water(p).1.max(0.0);
                let (a, b) = (wide.sun(vec3(p.x, y, p.y)).unwrap(), near.sun(vec3(p.x, y, p.y)).unwrap());
                n += 1; sum[0] += a; sum[1] += b;
                let t = rays(p, y); sum[2] += t; err[0] += (a - t).powi(2); err[1] += (b - t).powi(2);
                if (a - b).abs() > 0.5 { off += 1; }
            } }
            let k = 1.0 / n as f32;
            for (name, light, err) in [("wide", sum[0] * k, err[0] * k), ("near", sum[1] * k, err[1] * k)] {
                assert!((light - sum[2] * k).abs() < 0.016 && err.sqrt() < 0.14, "{sun}, {name}: light {light}, by rays {}, off by {}", sum[2] * k, err.sqrt());
            }
            assert!(off * 100 < n * 2, "{sun}: {off} of {n} places differ");
        }
    }
}
