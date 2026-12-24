//! Triangles, textured ground and sprites painted into a small tile that fits into the processor's cache.
use super::super::noise;

/// Size of a tile. Rows are a little longer than the visible part, so that four pixels can be written at once.
pub const TW: usize = 256;
pub const TH: usize = 120;
pub const PITCH: usize = TW + 8;

pub struct Tile { pub col: Vec<u32>, pub dep: Vec<f32>, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Tile {
    pub fn new() -> Tile { Tile { col: vec![0; PITCH * TH], dep: vec![0.0; PITCH * TH], x: 0, y: 0, w: 0, h: 0 } }
    pub fn start(&mut self, x: i32, y: i32, w: i32, h: i32, back: u32) { (self.x, self.y, self.w, self.h) = (x, y, w, h); let n = PITCH * h as usize; self.col[..n].fill(back); self.dep[..n].fill(0.0); }
}
impl Default for Tile { fn default() -> Self { Tile::new() } }

/// Point on the screen; `z` is the inverse distance, so greater means nearer.
#[derive(Clone, Copy, Default, Debug)]
pub struct P { pub x: f32, pub y: f32, pub z: f32 }

#[inline(always)]
fn order(a: &mut P, b: &mut P) { if b.y < a.y || (b.y == a.y && b.x < a.x) { std::mem::swap(a, b); } }

/// Visits the rows of a triangle. Neighbours share edges exactly: both compute them from the same end.
#[inline(always)]
pub fn spans(p: [P; 3], clip: [i32; 4], mut row: impl FnMut(i32, i32, i32)) {
    let [mut a, mut b, mut c] = p;
    order(&mut a, &mut b); order(&mut b, &mut c); order(&mut a, &mut b);
    let (y0, y2) = (((a.y - 0.5).ceil() as i32).max(clip[1]), ((c.y - 0.5).ceil() as i32).min(clip[3]));
    if y0 >= y2 { return; }
    let y1 = ((b.y - 0.5).ceil() as i32).clamp(y0, y2);
    let long = (c.x - a.x) / (c.y - a.y);
    let right = b.x > a.x + (b.y - a.y) * long;
    let mut part = |from: i32, to: i32, q: P, k: f32| for y in from..to {
        let yc = y as f32 + 0.5;
        let (l, s) = (a.x + (yc - a.y) * long, q.x + (yc - q.y) * k);
        let (l, r) = if right { (l, s) } else { (s, l) };
        let (x0, x1) = (((l - 0.5).ceil() as i32).max(clip[0]), ((r - 0.5).ceil() as i32).min(clip[2]));
        if x0 < x1 { row(y, x0, x1); }
    };
    if y0 < y1 { part(y0, y1, a, (b.x - a.x) / (b.y - a.y)); }
    if y1 < y2 { part(y1, y2, b, (c.x - b.x) / (c.y - b.y)); }
}
/// Change of a value per pixel in x and in y.
#[inline(always)]
pub fn slope(p: &[P; 3], v: [f32; 3], inv: f32) -> (f32, f32) {
    let (d1, d2) = (v[1] - v[0], v[2] - v[0]);
    ((d1 * (p[2].y - p[0].y) - d2 * (p[1].y - p[0].y)) * inv, (d2 * (p[1].x - p[0].x) - d1 * (p[2].x - p[0].x)) * inv)
}
#[inline(always)]
pub fn area(p: &[P; 3]) -> f32 { (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x) }

/// Solid colour.
pub fn flat(t: &mut Tile, p: [P; 3], colour: u32) {
    let a = area(&p);
    if a.abs() < 1e-6 { return; }
    let (zx, zy) = slope(&p, [p[0].z, p[1].z, p[2].z], 1.0 / a);
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let (tx, ty) = (t.x, t.y);
    let (col, dep) = (&mut t.col[..], &mut t.dep[..]);
    spans(p, clip, |y, x0, x1| {
        let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
        let n = (x1 - x0) as usize;
        let mut z = p[0].z + (x0 as f32 + 0.5 - p[0].x) * zx + (y as f32 + 0.5 - p[0].y) * zy;
        // Bounds are checked once per row.
        let (c, d) = (&mut col[o..o + n], &mut dep[o..o + n]);
        for (c, d) in c.iter_mut().zip(d) { if z > *d { *d = z; *c = colour; } z += zx; }
    });
}

/// Colour that changes smoothly between the corners, optionally multiplied by a pattern.
pub struct Cloth<'a> { pub tex: Option<&'a [u8]>, pub uv: [[f32; 2]; 3] }
/// Side of a pattern picture.
pub const PATTERN: usize = 128;
pub fn shaded(t: &mut Tile, p: [P; 3], c: [[f32; 3]; 3], cloth: Cloth) {
    let a = area(&p);
    if a.abs() < 1e-6 { return; }
    let inv = 1.0 / a;
    let (zx, zy) = slope(&p, [p[0].z, p[1].z, p[2].z], inv);
    let k: [(f32, f32); 3] = std::array::from_fn(|i| slope(&p, [c[0][i], c[1][i], c[2][i]], inv));
    let (ux, uy) = slope(&p, [cloth.uv[0][0], cloth.uv[1][0], cloth.uv[2][0]], inv);
    let (vx, vy) = slope(&p, [cloth.uv[0][1], cloth.uv[1][1], cloth.uv[2][1]], inv);
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let (tx, ty) = (t.x, t.y);
    let (col, dep) = (&mut t.col[..], &mut t.dep[..]);
    // Fixed point with 16 fractional bits; values are kept inside 0..255 at the corners, small overshoot is clamped.
    let fx = |v: f32| (v * 65536.0) as i32;
    let step = [fx(k[0].0), fx(k[1].0), fx(k[2].0)];
    let (us, vs) = ((ux * 65536.0) as i32, (vx * 65536.0) as i32);
    spans(p, clip, |y, x0, x1| {
        let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
        let n = (x1 - x0) as usize;
        let (dx, dy) = (x0 as f32 + 0.5 - p[0].x, y as f32 + 0.5 - p[0].y);
        let mut z = p[0].z + dx * zx + dy * zy;
        let mut q: [i32; 3] = std::array::from_fn(|i| fx(c[0][i] + dx * k[i].0 + dy * k[i].1));
        let (cr, dr) = (&mut col[o..o + n], &mut dep[o..o + n]);
        let clamp = |v: i32| (v >> 16).clamp(0, 255) as u32;
        match cloth.tex {
            None => for (c, d) in cr.iter_mut().zip(dr) { if z > *d { *d = z; *c = clamp(q[0]) << 16 | clamp(q[1]) << 8 | clamp(q[2]); } z += zx; for i in 0..3 { q[i] = q[i].wrapping_add(step[i]); } },
            Some(tex) => {
                let (mut u, mut v) = (fx(cloth.uv[0][0] + dx * ux + dy * uy), fx(cloth.uv[0][1] + dx * vx + dy * vy));
                for (c, d) in cr.iter_mut().zip(dr) {
                    if z > *d {
                        *d = z;
                        let m = tex[((v >> 16) as usize & (PATTERN - 1)) * PATTERN + ((u >> 16) as usize & (PATTERN - 1))] as i32;
                        let f = |q: i32| (((q >> 8) * m) >> 15).clamp(0, 255) as u32;
                        *c = f(q[0]) << 16 | f(q[1]) << 8 | f(q[2]);
                    }
                    z += zx; u = u.wrapping_add(us); v = v.wrapping_add(vs);
                    for i in 0..3 { q[i] = q[i].wrapping_add(step[i]); }
                }
            }
        }
    });
}

/// Water in motion: brightness of ripples and strength of foam for every distance from the shore.
pub struct Sea { pub ripple: Vec<i8>, pub foam: [u8; 128], pub gain: [u8; 128], pub du: i32, pub dv: i32, pub white: [i16; 3], pub flash: u16 }
pub const RIPPLE: usize = 128;

/// Side of a ground picture including the shared border.
pub const LAND: usize = 130;
/// Ground: a picture sampled smoothly. Alpha above 127 marks water and tells how far the shore is.
/// `scale` turns picture coordinates into ripple coordinates.
pub fn ground(t: &mut Tile, p: [P; 3], uv: [[f32; 2]; 3], tex: &[u32], origin: [f32; 2], scale: f32, sea: &Sea) {
    let a = area(&p);
    if a.abs() < 1e-6 { return; }
    let inv = 1.0 / a;
    let (zx, zy) = slope(&p, [p[0].z, p[1].z, p[2].z], inv);
    let (ux, uy) = slope(&p, [uv[0][0], uv[1][0], uv[2][0]], inv);
    let (vx, vy) = slope(&p, [uv[0][1], uv[1][1], uv[2][1]], inv);
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let (tx, ty) = (t.x, t.y);
    let (col, dep) = (&mut t.col[..], &mut t.dep[..]);
    let fx = |v: f32| (v * 65536.0) as i32;
    let (us, vs) = (fx(ux), fx(vx));
    assert!(tex.len() >= LAND * LAND);
    const TOP: i32 = ((LAND - 2) as i32) << 16;
    spans(p, clip, |y, x0, x1| {
        let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
        let n = (x1 - x0) as usize;
        let (dx, dy) = (x0 as f32 + 0.5 - p[0].x, y as f32 + 0.5 - p[0].y);
        let z0 = p[0].z + dx * zx + dy * zy;
        let (u0, v0) = (uv[0][0] + dx * ux + dy * uy, uv[0][1] + dx * vx + dy * vy);
        let (cr, dr) = (&mut col[o..o + n], &mut dep[o..o + n]);
        // Coordinates may leave the picture by a rounding error at most.
        let (mut u, mut v) = (fx(u0), fx(v0));
        let safe = |v: i32| v.clamp(0, TOP - 1);
        let mut z = z0;
        for (c, d) in cr.iter_mut().zip(dr) {
            if z > *d {
                *d = z;
                let (su, sv) = (safe(u), safe(v));
                let i = (sv >> 16) as usize * LAND + (su >> 16) as usize;
                let k = unsafe { bilinear(tex, i, su, sv) };
                *c = if k >> 31 != 0 { water(k, origin[0] + su as f32 * scale, origin[1] + sv as f32 * scale, sea) } else { k };
            }
            z += zx; u = u.wrapping_add(us); v = v.wrapping_add(vs);
        }
    });
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn bilinear(tex: &[u32], i: usize, u: i32, v: i32) -> u32 {
    use std::arch::x86_64::*;
    unsafe {
        let p = tex.as_ptr().add(i);
        let (r0, r1) = (_mm_loadl_epi64(p as *const _), _mm_loadl_epi64(p.add(LAND) as *const _));
        let (fu, fv) = ((u >> 9) & 127, (v >> 9) & 127);
        // Rows first, eight bytes at a time, then the two columns.
        let m = _mm_maddubs_epi16(_mm_unpacklo_epi8(r0, r1), _mm_set1_epi16((128 - fv | fv << 8) as i16));
        let q = _mm_madd_epi16(_mm_unpacklo_epi16(m, _mm_unpackhi_epi64(m, m)), _mm_set1_epi32(128 - fu | fu << 16));
        let w = _mm_packs_epi32(_mm_srli_epi32::<14>(q), _mm_setzero_si128());
        _mm_cvtsi128_si32(_mm_packus_epi16(w, w)) as u32
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
unsafe fn bilinear(tex: &[u32], i: usize, u: i32, v: i32) -> u32 {
    let (fu, fv) = ((u >> 9 & 127) as u32, (v >> 9 & 127) as u32);
    let (a, b, c, d) = (tex[i], tex[i + 1], tex[i + LAND], tex[i + LAND + 1]);
    let mut o = 0;
    for s in [0, 8, 16, 24] { let k = |x: u32| x >> s & 255; o |= (((k(a) * (128 - fu) + k(b) * fu) * (128 - fv) + (k(c) * (128 - fu) + k(d) * fu) * fv) >> 14) << s; }
    o
}
#[inline(always)]
fn water(k: u32, x: f32, y: f32, s: &Sea) -> u32 {
    let code = (k >> 24 & 127) as usize;
    let (a, b) = (((x as i32).wrapping_add(s.du >> 8)), ((y as i32).wrapping_add(s.dv >> 8)));
    let m = RIPPLE as i32 - 1;
    let r0 = s.ripple[((b & m) as usize) * RIPPLE + (a & m) as usize] as i32;
    let r1 = s.ripple[(((b >> 1).wrapping_sub(s.dv >> 9) & m) as usize) * RIPPLE + ((a >> 1).wrapping_sub(s.du >> 8) & m) as usize] as i32;
    let r = ((r0 + r1) * s.gain[code] as i32) >> 7;
    // Broken foam: ripples decide where the lines tear.
    let f = ((s.foam[code] as i32 * (150 + r0 * 2 + r1)) >> 8).clamp(0, 230);
    let ch = |sh: u32, w: i16| { let v = (k >> sh & 255) as i32 + r; (v + (((w as i32 - v) * f) >> 8)).clamp(0, 255) as u32 };
    ch(16, s.white[0]) << 16 | ch(8, s.white[1]) << 8 | ch(0, s.white[2])
}

/// Picture with transparency, already scaled close to its final size. Writes depth where it is solid.
pub struct Stamp<'a> { pub tex: &'a [u32], pub w: usize, pub h: usize }
/// Upright picture between two corners of the screen, multiplied by a colour (256 = unchanged).
pub fn stamp(t: &mut Tile, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, s: &Stamp, tint: [u16; 3]) {
    let (ix0, iy0) = (((x0 - 0.5).ceil() as i32).max(t.x), ((y0 - 0.5).ceil() as i32).max(t.y));
    let (ix1, iy1) = (((x1 - 0.5).ceil() as i32).min(t.x + t.w), ((y1 - 0.5).ceil() as i32).min(t.y + t.h));
    if ix0 >= ix1 || iy0 >= iy1 { return; }
    let (du, dv) = (s.w as f32 / (x1 - x0), s.h as f32 / (y1 - y0));
    let us = (du * 65536.0) as i32;
    for y in iy0..iy1 {
        let v = (((y as f32 + 0.5 - y0) * dv) as usize).min(s.h - 1);
        let line = &s.tex[v * s.w..(v + 1) * s.w];
        let mut u = ((ix0 as f32 + 0.5 - x0) * du * 65536.0) as i32;
        let o = (y - t.y) as usize * PITCH + (ix0 - t.x) as usize;
        let n = (ix1 - ix0) as usize;
        for (c, d) in t.col[o..o + n].iter_mut().zip(&mut t.dep[o..o + n]) {
            let k = line[((u >> 16) as usize).min(s.w - 1)];
            u += us;
            let a = k >> 24;
            if a < 8 || z <= *d { continue; }
            let ch = |sh: u32, i: usize| { let v = ((k >> sh & 255) * tint[i] as u32 >> 8).min(255); if a > 247 { v } else { let b = *c >> sh & 255; (v * a + b * (255 - a) + 127) / 255 } };
            let out = ch(16, 0) << 16 | ch(8, 1) << 8 | ch(0, 2);
            *c = out;
            if a > 127 { *d = z; }
        }
    }
}

/// Soft particle. `col` in display values 0..255, `a` opacity, `add` 1 for light.
pub fn puff(t: &mut Tile, q: [P; 4], pic: usize, col: [f32; 3], a: f32, add: f32, sheet: &[u8]) {
    const HALF: usize = noise::CELL / 2;
    let (cx, cy) = ((pic % 4 * HALF) as f32, (pic / 4 * HALF) as f32);
    let uv = [[0.6, HALF as f32 - 0.6], [HALF as f32 - 0.6, HALF as f32 - 0.6], [HALF as f32 - 0.6, 0.6], [0.6, 0.6]];
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let (tx, ty) = (t.x, t.y);
    let keep = 1.0 - add;
    let side = noise::SHEET / 2;
    for tri in [[0usize, 1, 2], [0, 2, 3]] {
        let p = tri.map(|i| q[i]);
        let ar = area(&p);
        if ar.abs() < 1e-6 { continue; }
        let inv = 1.0 / ar;
        let (zx, zy) = slope(&p, [p[0].z, p[1].z, p[2].z], inv);
        let (ux, uy) = slope(&p, tri.map(|i| uv[i][0]), inv);
        let (vx, vy) = slope(&p, tri.map(|i| uv[i][1]), inv);
        let (col_, dep) = (&mut t.col[..], &t.dep[..]);
        let (us, vs) = ((ux * 65536.0) as i32, (vx * 65536.0) as i32);
        let ka = (a * 256.0) as i32;
        let kb = (a * keep * 256.0) as i32;
        let c8 = col.map(|v| v.min(1020.0) as i32);
        spans(p, clip, |y, x0, x1| {
            let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
            let n = (x1 - x0) as usize;
            let (dx, dy) = (x0 as f32 + 0.5 - p[0].x, y as f32 + 0.5 - p[0].y);
            let mut z = p[0].z + dx * zx + dy * zy;
            let mut u = ((uv[tri[0]][0] + dx * ux + dy * uy + cx) * 65536.0) as i32;
            let mut v = ((uv[tri[0]][1] + dx * vx + dy * vy + cy) * 65536.0) as i32;
            for (c, d) in col_[o..o + n].iter_mut().zip(&dep[o..o + n]) {
                if z > *d {
                    let i = ((v >> 16) as usize & (side - 1)) * side + ((u >> 16) as usize & (side - 1));
                    let (lum, al) = (sheet[i * 2] as i32, sheet[i * 2 + 1] as i32);
                    if al > 2 {
                        let (fa, fb) = ((al * ka) >> 8, 256 - ((al * kb) >> 8).min(256));
                        let ch = |sh: u32, k: i32| { let b = (*c >> sh & 255) as i32; ((((k * lum) >> 8) * fa + b * fb) >> 8).min(255) as u32 };
                        *c = ch(16, c8[0]) << 16 | ch(8, c8[1]) << 8 | ch(0, c8[2]);
                    }
                }
                z += zx; u = u.wrapping_add(us); v = v.wrapping_add(vs);
            }
        });
    }
}
