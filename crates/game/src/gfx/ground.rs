//! The renderer's own copy of the land, with everything derived from it: smooth heights, water surface, roads and the
//! mixture of materials in every cell. Both renderers draw from these tables and objects stand on the same surface.
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::*;
use mundarium_sim::util::{hash01, lerp, sat, smooth};
use mundarium_sim::view::Chunk;

/// Samples of the smooth surface per cell, along each axis.
pub const FINE: usize = 2;
/// Texels of the road picture per cell.
pub const ROAD: usize = 4;
/// Depth reported where there is no water at all.
pub const DRY: f32 = -8.0;

pub struct Ground {
    pub map: Map,
    /// Water surface per cell, continued a little under the shore so that the coastline is cut by the terrain itself.
    pub level: Vec<f32>,
    /// Size of the fine grid; it has a sample on every border.
    pub fw: usize,
    pub fh: usize,
    /// Elevation of the visible surface.
    pub fine: Vec<f32>,
    /// Water surface, depth below it (negative on land), direction of the current.
    pub wet: Vec<[f32; 4]>,
    /// Normal x and z, openness to the sky, roughness.
    pub norm: Vec<[u8; 4]>,
    /// grass, lushness, sand, rock | forest floor, mud, temperature, scorch | soil, crop stage, radiation, ash
    pub mats: [Vec<[u8; 4]>; 3],
    /// plot number, owner (low byte), ore, unused
    pub cell: Vec<[u8; 4]>,
    /// Road profile (255 in the middle) and how paved it is.
    pub road: Vec<[u8; 2]>,
    pub stamp: Vec<u32>,
    pub stale: Vec<u32>,
    lava: Vec<(u32, u8)>,
    clock: u32,
}

/// Cubic B-spline weights at the two positions the fine grid needs.
const AT: [[f32; 4]; 2] = [[1.0 / 48.0, 23.0 / 48.0, 23.0 / 48.0, 1.0 / 48.0], [1.0 / 6.0, 4.0 / 6.0, 1.0 / 6.0, 0.0]];

fn lattice(x: f32, y: f32, s: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i32, b: i32| hash01(ix as i32 + a, iy as i32 + b, s);
    lerp(lerp(h(0, 0), h(1, 0), u), lerp(h(0, 1), h(1, 1), u), v)
}

impl Ground {
    pub fn new(w: usize, h: usize) -> Ground {
        let n = w * h;
        let chunks = w.div_ceil(CHUNK) * h.div_ceil(CHUNK);
        let (fw, fh) = (w * FINE + 1, h * FINE + 1);
        Ground { map: Map::new(w, h), level: vec![NO_WATER; n], fw, fh, fine: vec![0.0; fw * fh], wet: vec![[0.0, DRY, 0.0, 0.0]; fw * fh], norm: vec![[127, 127, 255, 0]; fw * fh], mats: std::array::from_fn(|_| vec![[0; 4]; n]), cell: vec![[0; 4]; n], road: vec![[0; 2]; n * ROAD * ROAD], stamp: vec![0; chunks], stale: vec![], lava: vec![], clock: 0 }
    }
    pub fn cols(&self) -> usize { self.map.w.div_ceil(CHUNK) }
    pub fn rows(&self) -> usize { self.map.h.div_ceil(CHUNK) }

    /// Takes over changed pieces and refreshes what depends on them. Returns true if the shape of the land changed.
    pub fn update(&mut self, chunks: &[Chunk]) -> bool {
        if chunks.is_empty() { return false; }
        self.clock += 1;
        for k in chunks { self.map.apply(k); }
        let (cols, rows) = (self.cols(), self.rows());
        let mut touched = vec![0u8; cols * rows];
        for k in chunks { touched[k.index as usize] |= k.what; }
        // Neighbours share the border cells used for slopes, shorelines and roads.
        let mut wide = touched.clone();
        for k in chunks {
            let (x, y) = (k.index as i32 % cols as i32, k.index as i32 / cols as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] { let (a, b) = (x + dx, y + dy); if a >= 0 && b >= 0 && (a as usize) < cols && (b as usize) < rows { wide[b as usize * cols + a as usize] |= k.what; } }
        }
        let list: Vec<(usize, u8)> = wide.iter().enumerate().filter(|(_, w)| **w != 0).map(|(i, w)| (i, *w)).collect();
        let span = |i: usize| (i % cols * CHUNK, i / cols * CHUNK);
        let (w, h) = (self.map.w, self.map.h);
        for &(i, _) in &list { let (cx, cy) = span(i); for y in cy..(cy + CHUNK).min(h) { for x in cx..(cx + CHUNK).min(w) { self.derive(x, y); } } }
        for &(i, what) in &list { if what & DIRTY_SHAPE != 0 { let (cx, cy) = span(i); self.raise(cx, cy); } }
        for &(i, what) in &list { if what & DIRTY_SHAPE != 0 { let (cx, cy) = span(i); self.slopes(cx, cy); } }
        for &(i, _) in &list {
            let (cx, cy) = span(i);
            self.pave(cx, cy);
            self.stamp[i] = self.clock;
            self.stale.push(i as u32);
        }
        self.stale.sort_unstable();
        self.stale.dedup();
        list.iter().any(|l| l.1 & DIRTY_SHAPE != 0)
    }

    fn derive(&mut self, x: usize, y: usize) {
        let m = &self.map;
        let c = y * m.w + x;
        let at = |dx: i32, dy: i32| ((y as i32 + dy).clamp(0, m.h as i32 - 1) as usize) * m.w + (x as i32 + dx).clamp(0, m.w as i32 - 1) as usize;
        let h = m.height[c];
        self.level[c] = if m.water[c] > NO_WATER { m.water[c] } else {
            let (mut s, mut n) = (0.0, 0.0);
            let mut near = 9.0f32;
            for dy in -2..=2i32 { for dx in -2..=2i32 { let k = m.water[at(dx, dy)]; if k > NO_WATER { let q = (dx * dx + dy * dy) as f32; s += k / q; n += 1.0 / q; near = near.min(q); } } }
            // Where the bank falls away below the stream, the surface dives just under the ground instead of ending in a step.
            if n > 0.0 { (s / n).min(h - 0.05 - 0.14 * (near.sqrt() - 1.0)) } else { NO_WATER }
        };
        let slope = (m.height[at(1, 0)] - m.height[at(-1, 0)]).hypot(m.height[at(0, 1)] - m.height[at(0, -1)]) * 0.5;
        // Woodland darkens the floor below and around the trees.
        let mut wood = 0.0;
        for dy in -1..=1 { for dx in -1..=1 { let t = m.tree[at(dx, dy)]; if t != 0 && t != Tree::Dead as u8 && t != Tree::Cactus as u8 { wood += m.tree_size[at(dx, dy)] as f32 / 255.0 * if dx == 0 && dy == 0 { 0.30 } else { 0.0875 }; } } }
        let b = m.biome(c);
        let wet = m.moist[c] as f32 / 255.0;
        let sand = match b { Biome::Beach | Biome::Desert => 1.0, Biome::Sea | Biome::Deep => 0.72, Biome::River | Biome::Lake => 0.40, Biome::Savanna => 0.20, Biome::Steppe => 0.08, _ => 0.0 };
        let rock = match b { Biome::Rock => 0.70, Biome::Snow => 0.72, Biome::Ash => 0.35, Biome::Tundra => 0.18, _ => 0.0 } + smooth(0.62, 1.25, slope) * 0.75;
        let lush = match b { Biome::Jungle => 0.95, Biome::Swamp => 0.62, Biome::Forest => 0.80, Biome::Meadow => 0.72, Biome::Taiga => 0.52, Biome::Tundra => 0.22, Biome::Savanna => 0.12, Biome::Steppe => 0.20, _ => 0.15 } * 0.72 + wet * 0.30;
        let mud = match b { Biome::Swamp => 0.75, Biome::River | Biome::Lake => 0.55, _ => 0.0 };
        let q = |v: f32| (sat(v) * 255.0) as u8;
        self.mats[0][c] = [m.grass[c], q(lush), q(sand), q(rock)];
        self.mats[1][c] = [q(wood), q(mud), q((m.celsius(c) + 40.0) / 80.0), m.scorch[c]];
        self.mats[2][c] = [q(smooth(40.0, 215.0, m.wear[c] as f32)), m.crop[c], m.rad[c], if b == Biome::Ash { 200 } else { 0 }];
        self.cell[c] = [m.plot[c], (m.owner[c] & 255) as u8, m.ore[c], self.cell[c][3]];
    }

    /// Smooth surface and water over one chunk.
    fn raise(&mut self, cx: usize, cy: usize) {
        let (w, h) = (self.map.w as i32, self.map.h as i32);
        let idx = |x: i32, y: i32| (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
        for j in cy * FINE..=((cy + CHUNK) * FINE).min(self.fh - 1) { for i in cx * FINE..=((cx + CHUNK) * FINE).min(self.fw - 1) {
            let (ix, iy) = ((i as i32 + 1) / 2 - 1, (j as i32 + 1) / 2 - 1);
            let (wx, wy) = (&AT[i & 1], &AT[j & 1]);
            let (mut s, mut rocky) = (0.0, 0.0);
            let (mut ls, mut ln, mut fx, mut fy, mut top, mut low) = (0.0, 0.0, 0.0, 0.0, -1e9f32, 1e9f32);
            for (b, wy) in wy.iter().enumerate() { for (a, wx) in wx.iter().enumerate() {
                let k = wx * wy;
                if k == 0.0 { continue; }
                let c = idx(ix + a as i32 - 1, iy + b as i32 - 1);
                s += k * self.map.height[c];
                rocky += k * self.mats[0][c][3] as f32;
                if self.level[c] > NO_WATER { ls += k * self.level[c]; ln += k; top = top.max(self.level[c]); low = low.min(self.level[c]); fx += k * self.map.flow[c][0] as f32; fy += k * self.map.flow[c][1] as f32; }
            } }
            // Bare rock is broken up into crags and ledges.
            let r = rocky / 255.0;
            if r > 0.05 {
                let (x, y) = (i as f32 * 0.5, j as f32 * 0.5);
                let ridge = |k: f32, seed: u32| { let v = 1.0 - (lattice(x * k + y * 0.03, y * k, seed) * 2.0 - 1.0).abs(); v * v };
                s += (lattice(x * 0.62, y * 0.62, 5) + lattice(x * 1.3, y * 1.3, 9) * 0.5 - 0.75) * r * 0.62;
                s += (ridge(0.17, 21) * 2.1 + ridge(0.36, 22) * 1.0 - 1.15) * smooth(0.25, 0.95, r);
            }
            let o = j * self.fw + i;
            self.fine[o] = s;
            self.wet[o] = if ln > 0.02 { let l = ls / ln; let speed = (0.30 + (top - low) * 0.9).min(1.25) / ln / 100.0; [l, (l - s).max(DRY), fx * speed, fy * speed] } else { [s - 4.0, DRY, 0.0, 0.0] };
        } }
    }
    fn slopes(&mut self, cx: usize, cy: usize) {
        let (fw, fh) = (self.fw as i32, self.fh as i32);
        let f = &self.fine;
        let at = |x: i32, y: i32| f[(y.clamp(0, fh - 1) * fw + x.clamp(0, fw - 1)) as usize];
        for j in (cy * FINE) as i32..=((cy + CHUNK) * FINE).min(self.fh - 1) as i32 { for i in (cx * FINE) as i32..=((cx + CHUNK) * FINE).min(self.fw - 1) as i32 {
            let h = at(i, j);
            let n = vec3(at(i - 1, j) - at(i + 1, j), 1.0, at(i, j - 1) - at(i, j + 1)).normalize();
            let mut wide = 0.0;
            for (dx, dy) in [(5, 0), (-5, 0), (0, 5), (0, -5), (12, 0), (-12, 0), (0, 12), (0, -12)] { wide += at(i + dx, j + dy).max(-0.5); }
            let near = (at(i + 2, j) + at(i - 2, j) + at(i, j + 2) + at(i, j - 2)) * 0.25 - h;
            let open = (1.0 - (wide / 8.0 - h.max(-0.5)).max(-0.8) * 0.16 - near * 0.55).clamp(0.40, 1.0);
            self.norm[(j * fw + i) as usize] = [((n.x * 0.5 + 0.5) * 255.0) as u8, ((n.z * 0.5 + 0.5) * 255.0) as u8, (open * 255.0) as u8, 0];
        } }
    }

    /// Paints the roads of one chunk as smooth bands instead of squares.
    fn pave(&mut self, cx: usize, cy: usize) {
        let m = &self.map;
        let has = |x: i32, y: i32| m.idx(x, y).is_some_and(|c| m.road[c] > 0);
        // Centre of the way inside a cell, moved off the grid a little.
        let hub = |x: i32, y: i32| { let k = m.idx(x, y).map_or(0, |c| m.road[c]); let j = if k == 1 { 0.34 } else { 0.18 }; vec2(x as f32 + 0.5 + (hash01(x, y, 61) - 0.5) * j, y as f32 + 0.5 + (hash01(x, y, 62) - 0.5) * j) };
        let row = m.w * ROAD;
        for y in cy as i32..(cy + CHUNK).min(m.h) as i32 { for x in cx as i32..(cx + CHUNK).min(m.w) as i32 {
            let mut segs: [(Vec2, Vec2, u8); 40] = [(Vec2::ZERO, Vec2::ZERO, 0); 40];
            let mut n = 0;
            let mut full = [false; 4];
            for b in -1..=1 { for a in -1..=1 {
                let (u, v) = (x + a, y + b);
                if !has(u, v) { continue; }
                let kind = m.road[(v as usize) * m.w + u as usize];
                let p = hub(u, v);
                let mut alone = true;
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1), (-1, 0), (0, -1), (-1, -1), (-1, 1)] {
                    if !has(u + dx, v + dy) || (dx != 0 && dy != 0 && (has(u + dx, v) || has(u, v + dy))) { continue; }
                    alone = false;
                    if n < 40 { segs[n] = (p, (p + hub(u + dx, v + dy)) * 0.5, kind); n += 1; }
                }
                if alone && n < 40 { segs[n] = (p, p, kind); n += 1; }
            } }
            // Squares are filled where four road cells meet.
            for (k, (dx, dy)) in [(-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().enumerate() { full[k] = has(x, y) && has(x + dx, y) && has(x, y + dy) && has(x + dx, y + dy); }
            for j in 0..ROAD { for i in 0..ROAD {
                let p = vec2(x as f32 + (i as f32 + 0.5) / ROAD as f32, y as f32 + (j as f32 + 0.5) / ROAD as f32);
                let (mut best, mut kind) = (9.0f32, 0u8);
                for &(a, b, k) in &segs[..n] {
                    let d = b - a;
                    let t = if d.length_squared() > 1e-6 { sat((p - a).dot(d) / d.length_squared()) } else { 0.0 };
                    let q = p.distance(a + d * t) - [0.0, 0.17, 0.27, 0.35][k as usize & 3];
                    if q < best { best = q; kind = k; }
                }
                if full[(i * 2 / ROAD) + (j * 2 / ROAD) * 2] { best = -0.2; kind = m.road[y as usize * m.w + x as usize]; }
                let c = (y as usize * ROAD + j) * row + x as usize * ROAD + i;
                self.road[c] = [(sat(0.5 - best * 2.6) * 255.0) as u8, [0, 0, 190, 255][kind as usize & 3]];
            } }
        } }
    }

    #[inline]
    fn quad(&self, p: Vec2) -> (usize, usize, f32, f32) {
        let (x, y) = ((p.x * FINE as f32).clamp(0.0, self.fw as f32 - 1.001), (p.y * FINE as f32).clamp(0.0, self.fh as f32 - 1.001));
        (x as usize, y as usize, x.fract(), y.fract())
    }
    /// Elevation of the surface as it is drawn up close: two triangles per fine square.
    #[inline]
    /// Marks where rock is molten. Only pieces that look different afterwards are painted again.
    pub fn molten(&mut self, list: &[(u32, f32)]) {
        let shade = |v: f32| ((v.min(1.0) * 12.0).ceil() * 21.0) as u8;
        let mut now: Vec<(u32, u8)> = list.iter().filter(|l| l.1 > 0.01).map(|l| (l.0, shade(l.1))).collect();
        now.sort_unstable();
        if now == self.lava { return; }
        let cols = self.cols();
        let change = |g: &mut Ground, c: u32, v: u8| {
            let k = &mut g.cell[c as usize][3];
            if *k != v { *k = v; let (x, y) = (c as usize % g.map.w, c as usize / g.map.w); g.stale.push((y / CHUNK * cols + x / CHUNK) as u32); }
        };
        let old = std::mem::take(&mut self.lava);
        for &(c, _) in &old { if now.binary_search_by_key(&c, |n| n.0).is_err() { change(self, c, 0); } }
        for &(c, v) in &now { change(self, c, v); }
        self.stale.sort_unstable();
        self.stale.dedup();
        self.lava = now;
    }
    pub fn height(&self, p: Vec2) -> f32 {
        let (x, y, fx, fy) = self.quad(p);
        let o = y * self.fw + x;
        let (a, b, c, d) = (self.fine[o], self.fine[o + 1], self.fine[o + self.fw], self.fine[o + self.fw + 1]);
        if fx > fy { a + (b - a) * fx + (d - b) * fy } else { a + (c - a) * fy + (d - c) * fx }
    }
    /// Water surface and depth at a point; depth is negative on dry land.
    #[inline]
    pub fn water(&self, p: Vec2) -> (f32, f32) {
        let (x, y, fx, fy) = self.quad(p);
        let o = y * self.fw + x;
        let k = |i: usize| lerp(lerp(self.wet[o][i], self.wet[o + 1][i], fx), lerp(self.wet[o + self.fw][i], self.wet[o + self.fw + 1][i], fx), fy);
        (k(0), k(1))
    }
    /// Where feet or keels rest: ground, water or the deck of a bridge.
    pub fn surface(&self, p: Vec2) -> f32 {
        let g = self.height(p);
        let (l, d) = self.water(p);
        if d <= 0.0 { return g; }
        let c = self.map.cell(p);
        if self.map.road[c] > 0 && self.map.depth(c) > 0.35 { l + 0.24 } else if d < 0.35 { g } else { l }
    }
    pub fn normal(&self, p: Vec2) -> Vec3 { let e = 0.45; vec3(self.height(p - vec2(e, 0.0)) - self.height(p + vec2(e, 0.0)), 2.0 * e, self.height(p - vec2(0.0, e)) - self.height(p + vec2(0.0, e))).normalize() }
    pub fn place(&self, p: Vec2) -> Vec3 { vec3(p.x, self.surface(p), p.y) }
    /// First point where a ray meets the land or the water.
    pub fn hit(&self, from: Vec3, dir: Vec3) -> Option<Vec3> {
        let (w, h) = (self.map.w as f32, self.map.h as f32);
        let mut t = if dir.y < -1e-4 { ((from.y - 60.0) / -dir.y).max(0.0) } else { 0.0 };
        let mut last = t;
        for _ in 0..4000 {
            let p = from + dir * t;
            if p.y < -20.0 || t > 6000.0 { return None; }
            let q = vec2(p.x, p.z);
            let inside = q.x >= 0.0 && q.y >= 0.0 && q.x < w && q.y < h;
            let s = if inside { self.surface(q) } else { -20.0 };
            let gap = p.y - s;
            if gap <= 0.0 && inside {
                let (mut a, mut b) = (last, t);
                for _ in 0..14 { let m = (a + b) * 0.5; let p = from + dir * m; if p.y > self.surface(vec2(p.x, p.z)) { a = m; } else { b = m; } }
                return Some(from + dir * b);
            }
            last = t;
            t += (gap * 0.45).clamp(0.12, 12.0);
        }
        None
    }
    pub fn mean_level(&self, p: Vec2, r: f32) -> f32 { let mut s = 0.0; for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { s += self.surface((p + vec2(dx, dy) * r).clamp(Vec2::splat(0.5), vec2(self.map.w as f32 - 0.5, self.map.h as f32 - 0.5))); } s / 5.0 }
}

pub const PALETTE: usize = 20;
/// Colours of the ground for a moment of the year, in linear light. Index meaning is shared with the shader.
pub fn palette(season: f32, warm: f32) -> [[f32; 4]; PALETTE] {
    let c = |hex: u32| { let f = |s: u32| { let v = (hex >> s & 255) as f32 / 255.0; v.powf(2.2) }; vec3(f(16), f(8), f(0)) };
    // Weights of the four seasons, blended smoothly around the year.
    let w = |at: f32| { let d = ((season - at + 0.5).rem_euclid(1.0) - 0.5).abs(); smooth(0.25, 0.0, d) };
    let (sp, su, au, wi) = (w(0.10), w(0.35), w(0.62), w(0.88));
    let sum = sp + su + au + wi;
    let mix = |a: u32, b: u32, d: u32, e: u32| (c(a) * sp + c(b) * su + c(d) * au + c(e) * wi) / sum;
    let dry = sat(warm * 0.35);
    let lush = mix(0x788f54, 0x6c8449, 0x86854a, 0x74764e).lerp(c(0x959052), dry);
    let faded = mix(0x939a60, 0x9d9a66, 0xa28d5a, 0x918a66);
    // 0 dry soil, 1 wet soil, 2 lush grass, 3 faded grass, 4 forest floor, 5 sand, 6 pale rock, 7 dark rock, 8 snow, 9 scorch,
    // 10 canopy, 11 dirt road, 12 paving, 13 young crop, 14 ripe crop, 15 furrow, 16 stubble, 17 shallow water, 18 deep water, 19 foam
    let all = [c(0x9c8763), c(0x5b4836), lush, faded, mix(0x54552e, 0x4a4f29, 0x6b5230, 0x584b33), c(0xdcc89a), c(0xa19889), c(0x6b655e), c(0xf0f4f8), c(0x37332f), mix(0x57702f, 0x4c672b, 0x8a6a30, 0x5c5a38), c(0xb09870), c(0x9d978b),
        mix(0x86a04a, 0x8fa348, 0xa89a4a, 0x8a7d55), c(0xd3b054), c(0x75593f), c(0xb59a63), c(0x4fb0a8), c(0x0d3a52), c(0xf2f7f6)];
    all.map(|v| [v.x, v.y, v.z, 1.0])
}
