//! Triangles, textured ground and sprites painted into a small tile that fits into the processor's cache.
use super::super::noise;
use super::art::{LACE, SWAY};
use super::simd::F4;
use mundarium_sim::util::smooth;

/// Size of a tile. Rows are a little longer than the visible part, so that four pixels can be written at once.
pub const TW: usize = 256;
pub const TH: usize = 120;
/// Height of the tiles of a coarse picture. There are few of them, and small ones are easier to share out evenly.
pub const TL: usize = 60;
pub const PITCH: usize = TW + 8;

pub struct Tile { pub col: Vec<u32>, pub dep: Vec<f32>, /** First and last pixel of every row touched by surfaces that need smooth edges. */ pub marks: Vec<(u16, u16)>, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Tile {
    pub fn new() -> Tile { let n = PITCH * (TH + 6); Tile { col: vec![0; n], dep: vec![0.0; n], marks: vec![(u16::MAX, 0); TH + 6], x: 0, y: 0, w: 0, h: 0 } }
    pub fn start(&mut self, x: i32, y: i32, w: i32, h: i32, back: u32) { (self.x, self.y, self.w, self.h) = (x, y, w, h); let n = PITCH * h as usize; self.col[..n].fill(back); self.dep[..n].fill(0.0); self.marks.fill((u16::MAX, 0)); }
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
/// Change of a value per pixel in x and in y. Slivers, where rounding would make it explode, count as flat.
#[inline(always)]
pub fn slope(p: &[P; 3], v: [f32; 3], inv: f32) -> (f32, f32) {
    let inv = if inv.abs() > 4.0 { 0.0 } else { inv };
    let (d1, d2) = (v[1] - v[0], v[2] - v[0]);
    ((d1 * (p[2].y - p[0].y) - d2 * (p[1].y - p[0].y)) * inv, (d2 * (p[1].x - p[0].x) - d1 * (p[2].x - p[0].x)) * inv)
}
#[inline(always)]
pub fn area(p: &[P; 3]) -> f32 { (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[1].y - p[0].y) * (p[2].x - p[0].x) }

/// Triangle prepared for walking its rows. Every edge is walked from its upper end, so neighbours meet exactly.
struct Rows { y0: i32, y1: i32, y2: i32, a: P, b: P, long: f32, k0: f32, k1: f32, right: bool }
impl Rows {
    #[inline(always)]
    fn new(p: &[P; 3], clip: &[i32; 4]) -> Option<Rows> {
        let [mut a, mut b, mut c] = *p;
        order(&mut a, &mut b); order(&mut b, &mut c); order(&mut a, &mut b);
        let (y0, y2) = (((a.y - 0.5).ceil() as i32).max(clip[1]), ((c.y - 0.5).ceil() as i32).min(clip[3]));
        if y0 >= y2 { return None; }
        let y1 = ((b.y - 0.5).ceil() as i32).clamp(y0, y2);
        let long = (c.x - a.x) / (c.y - a.y);
        Some(Rows { y0, y1, y2, a, b, long, k0: (b.x - a.x) / (b.y - a.y), k1: (c.x - b.x) / (c.y - b.y), right: b.x > a.x + (b.y - a.y) * long })
    }
    #[inline(always)]
    fn at(&self, y: i32, clip: &[i32; 4]) -> (i32, i32) {
        let yc = y as f32 + 0.5;
        let l = self.a.x + (yc - self.a.y) * self.long;
        let s = if y < self.y1 { self.a.x + (yc - self.a.y) * self.k0 } else { self.b.x + (yc - self.b.y) * self.k1 };
        let (l, r) = if self.right { (l, s) } else { (s, l) };
        (((l - 0.5).ceil() as i32).max(clip[0]), ((r - 0.5).ceil() as i32).min(clip[2]))
    }
}

/// Triangles up to this wide are filled in blocks shared by all of their rows, which takes less preparation. On things seen
/// from above that is nearly all of them.
#[cfg(target_arch = "x86_64")]
const SLIM: i32 = 12;
/// First and last column of a triangle, if it is that narrow.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn slim(p: &[P; 3], clip: &[i32; 4]) -> Option<(i32, i32)> {
    let (l, r) = (p[0].x.min(p[1].x).min(p[2].x), p[0].x.max(p[1].x).max(p[2].x));
    if r - l > SLIM as f32 { return None; }
    Some((((l - 0.5).ceil() as i32).max(clip[0]), ((r - 0.5).ceil() as i32).min(clip[2])))
}
/// Fills a narrow triangle. `q` holds distance and pattern, `c` the colour: at the first pixel and their change in x and y.
/// # Safety
/// `e` must have been made for this tile, `x0..x1` must lie inside it, and a pattern must have its full size.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn tiny<const PLAIN: bool>(t: &mut Tile, e: &Rows, (x0, x1): (i32, i32), q: [F4; 3], c: [F4; 3], colour: u32, tex: Option<(&[u8], usize)>) {
    use std::arch::x86_64::*;
    if x0 >= x1 { return; }
    let blocks = ((x1 - x0) as usize).div_ceil(4);
    let end = (t.x + t.w) as f32;
    let (ox, oy) = ((x0 - t.x) as usize, t.y);
    if colour >> 24 != 0 { for y in e.y0..e.y2 { let m = &mut t.marks[(y - oy) as usize]; *m = (m.0.min(ox as u16), m.1.max((x1 - t.x) as u16)); } }
    // Three spare pixels lie behind every row, so blocks of four may reach over its end.
    assert!(ox + blocks * 4 <= PITCH && e.y0 >= oy && (e.y2 - oy) as usize * PITCH <= t.col.len().min(t.dep.len()));
    unsafe {
        let steps = _mm_set_ps(3.0, 2.0, 1.0, 0.0);
        let four = _mm_set1_ps(4.0);
        let first = _mm_add_ps(_mm_set1_ps(x0 as f32 + 0.5), steps);
        let (zx, zy) = (_mm_shuffle_ps::<0>(q[1].0, q[1].0), _mm_shuffle_ps::<0>(q[2].0, q[2].0));
        let dz = _mm_mul_ps(zx, four);
        let mut line = _mm_add_ps(_mm_shuffle_ps::<0>(q[0].0, q[0].0), _mm_mul_ps(zx, steps));
        let whole = _mm_set1_epi32(colour as i32);
        let mark = _mm_srli_epi32::<24>(whole);
        let across = |v: __m128| (_mm_mul_ps(_mm_shuffle_ps::<0>(v, v), steps), _mm_mul_ps(_mm_shuffle_ps::<0x55>(v, v), steps), _mm_mul_ps(_mm_shuffle_ps::<0xaa>(v, v), steps));
        let (db, dg, dr) = across(c[1].0);
        let (_, du, dv) = across(q[1].0);
        let order = _mm_setr_epi8(0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15);
        for y in e.y0..e.y2 {
            let yc = y as f32 + 0.5;
            let l = e.a.x + (yc - e.a.y) * e.long;
            let s = if y < e.y1 { e.a.x + (yc - e.a.y) * e.k0 } else { e.b.x + (yc - e.b.y) * e.k1 };
            let (l, r) = if e.right { (l, s) } else { (s, l) };
            let (l, r) = (_mm_set1_ps(l), _mm_set1_ps(r.min(end)));
            let (mut x4, mut z4) = (first, line);
            let o = (y - oy) as usize * PITCH + ox;
            for k in 0..blocks {
                let dp = t.dep.as_mut_ptr().add(o + 4 * k);
                let old = _mm_loadu_ps(dp);
                let near = _mm_and_ps(_mm_and_ps(_mm_cmple_ps(l, x4), _mm_cmplt_ps(x4, r)), _mm_cmpgt_ps(z4, old));
                if _mm_movemask_ps(near) != 0 {
                    _mm_storeu_ps(dp, _mm_blendv_ps(old, z4, near));
                    let px = if PLAIN { whole } else {
                        let (down, side) = (_mm_set1_ps((y - e.y0) as f32), _mm_set1_ps((4 * k) as f32));
                        let v = _mm_add_ps(_mm_add_ps(c[0].0, _mm_mul_ps(c[2].0, down)), _mm_mul_ps(c[1].0, side));
                        let (mut b, mut g, mut r) = (_mm_add_ps(_mm_shuffle_ps::<0>(v, v), db), _mm_add_ps(_mm_shuffle_ps::<0x55>(v, v), dg), _mm_add_ps(_mm_shuffle_ps::<0xaa>(v, v), dr));
                        if let Some((tex, side_)) = tex {
                            let v = _mm_add_ps(_mm_add_ps(q[0].0, _mm_mul_ps(q[2].0, down)), _mm_mul_ps(q[1].0, side));
                            let at = |v: __m128, d: __m128| -> [i32; 4] { std::mem::transmute(_mm_srai_epi32::<16>(_mm_cvtps_epi32(_mm_add_ps(v, d)))) };
                            let (u, v) = (at(_mm_shuffle_ps::<0x55>(v, v), du), at(_mm_shuffle_ps::<0xaa>(v, v), dv));
                            let g4 = |i: usize| *tex.get_unchecked((v[i] as usize & (side_ - 1)) * side_ + (u[i] as usize & (side_ - 1))) as i32;
                            // One number of the pattern for all colours of a pixel; 128 leaves them as they are.
                            let w = _mm_mul_ps(_mm_cvtepi32_ps(_mm_set_epi32(g4(3), g4(2), g4(1), g4(0))), _mm_set1_ps(1.0 / 128.0));
                            (b, g, r) = (_mm_mul_ps(b, w), _mm_mul_ps(g, w), _mm_mul_ps(r, w));
                        }
                        let (bg, rm) = (_mm_packs_epi32(_mm_cvttps_epi32(b), _mm_cvttps_epi32(g)), _mm_packs_epi32(_mm_cvttps_epi32(r), mark));
                        _mm_shuffle_epi8(_mm_packus_epi16(bg, rm), order)
                    };
                    let cp = t.col.as_mut_ptr().add(o + 4 * k);
                    _mm_storeu_si128(cp as *mut _, _mm_blendv_epi8(_mm_loadu_si128(cp as *const _), px, _mm_castps_si128(near)));
                }
                x4 = _mm_add_ps(x4, four);
                z4 = _mm_add_ps(z4, dz);
            }
            line = _mm_add_ps(line, zy);
        }
    }
}

/// Solid colour.
pub fn flat(t: &mut Tile, p: &[P; 3], colour: u32) {
    let a = area(p);
    if a.abs() < 1e-6 { return; }
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let Some(e) = Rows::new(p, &clip) else { return };
    let (zx, zy) = slope(p, [p[0].z, p[1].z, p[2].z], 1.0 / a);
    #[cfg(target_arch = "x86_64")]
    if let Some(x) = slim(p, &clip) {
        let z = p[0].z + (x.0 as f32 + 0.5 - p[0].x) * zx + (e.y0 as f32 + 0.5 - p[0].y) * zy;
        let none = F4::all(0.0);
        return unsafe { tiny::<true>(t, &e, x, [F4::all(z), F4::all(zx), F4::all(zy)], [none; 3], colour, None) };
    }
    flat_wide(t, p, colour, &e, (zx, zy));
}
fn flat_wide(t: &mut Tile, p: &[P; 3], colour: u32, e: &Rows, (zx, zy): (f32, f32)) {
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let (tx, ty) = (t.x, t.y);
    let (col, dep, marks) = (&mut t.col[..], &mut t.dep[..], &mut t.marks[..]);
    for y in e.y0..e.y2 {
        let (x0, x1) = e.at(y, &clip);
        if x0 >= x1 { continue; }
        let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
        let n = (x1 - x0) as usize;
        let z = p[0].z + (x0 as f32 + 0.5 - p[0].x) * zx + (y as f32 + 0.5 - p[0].y) * zy;
        if colour >> 24 != 0 { let m = &mut marks[(y - ty) as usize]; *m = (m.0.min((x0 - tx) as u16), m.1.max((x1 - tx) as u16)); }
        // Three spare pixels lie behind every row, so blocks of four may reach over its end.
        unsafe { plain(&mut col[o..o + n + 3], &mut dep[o..o + n + 3], n, z, zx, colour); }
    }
}
/// # Safety
/// Both rows must have at least `n + 3` elements.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn plain(cr: &mut [u32], dr: &mut [f32], n: usize, z: f32, zx: f32, colour: u32) {
    use std::arch::x86_64::*;
    unsafe {
        let mut z4 = _mm_add_ps(_mm_set1_ps(z), _mm_mul_ps(_mm_set1_ps(zx), _mm_set_ps(3.0, 2.0, 1.0, 0.0)));
        let dz = _mm_set1_ps(zx * 4.0);
        let c = _mm_castsi128_ps(_mm_set1_epi32(colour as i32));
        let mut i = 0;
        while i < n {
            let (cp, dp) = (cr.as_mut_ptr().add(i) as *mut f32, dr.as_mut_ptr().add(i));
            let old = _mm_loadu_ps(dp);
            let mut near = _mm_cmpgt_ps(z4, old);
            if n - i < 4 { near = _mm_and_ps(near, _mm_castsi128_ps(_mm_cmpgt_epi32(_mm_set1_epi32((n - i) as i32), _mm_set_epi32(3, 2, 1, 0)))); }
            _mm_storeu_ps(dp, _mm_blendv_ps(old, z4, near));
            _mm_storeu_ps(cp, _mm_blendv_ps(_mm_loadu_ps(cp), c, near));
            z4 = _mm_add_ps(z4, dz);
            i += 4;
        }
    }
}
/// # Safety
/// Both rows must have at least `n` elements.
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
unsafe fn plain(cr: &mut [u32], dr: &mut [f32], n: usize, mut z: f32, zx: f32, colour: u32) { for (c, d) in cr[..n].iter_mut().zip(dr) { if z > *d { *d = z; *c = colour; } z += zx; } }

/// Colour that changes smoothly between the corners (blue, green, red), optionally multiplied by a square pattern of the given side.
pub struct Cloth<'a> { pub tex: Option<(&'a [u8], usize)>, pub uv: [[f32; 2]; 3], /** Goes into the top byte: number of the surface, or nothing. */ pub mark: u32 }
pub fn shaded(t: &mut Tile, p: &[P; 3], c: [F4; 3], cloth: &Cloth) { shade(t, p, c, cloth, true); }
#[inline(always)]
fn shade(t: &mut Tile, p: &[P; 3], c: [F4; 3], cloth: &Cloth, #[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))] quick: bool) {
    let a = area(p);
    if a.abs() < 1e-6 { return; }
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let Some(e) = Rows::new(p, &clip) else { return };
    let inv = if a.abs() < 0.25 { 0.0 } else { 1.0 / a };
    // The plane through three corners, for four numbers at a time.
    let (y1, y2, x1, x2) = (F4::all((p[1].y - p[0].y) * inv), F4::all((p[2].y - p[0].y) * inv), F4::all((p[1].x - p[0].x) * inv), F4::all((p[2].x - p[0].x) * inv));
    let plane = |v: &[F4; 3]| { let (d1, d2) = (v[1] - v[0], v[2] - v[0]); (d1 * y2 - d2 * y1, d2 * x1 - d1 * x2) };
    let q: [F4; 3] = std::array::from_fn(|i| F4::new(p[i].z, cloth.uv[i][0] * 65536.0, cloth.uv[i][1] * 65536.0, 0.0));
    let ((cx, cy), (qx, qy)) = (plane(&c), plane(&q));
    if let Some((tex, side)) = cloth.tex { assert!(side.is_power_of_two() && tex.len() >= side * side); }
    #[cfg(target_arch = "x86_64")]
    if quick && let Some(x) = slim(p, &clip) {
        let (dx, dy) = (F4::all(x.0 as f32 + 0.5 - p[0].x), F4::all(e.y0 as f32 + 0.5 - p[0].y));
        return unsafe { tiny::<false>(t, &e, x, [q[0] + qx * dx + qy * dy, qx, qy], [c[0] + cx * dx + cy * dy, cx, cy], cloth.mark, cloth.tex) };
    }
    let (tx, ty) = (t.x, t.y);
    let (col, dep, marks) = (&mut t.col[..], &mut t.dep[..], &mut t.marks[..]);
    for y in e.y0..e.y2 {
        let (x0, x1) = e.at(y, &clip);
        if x0 >= x1 { continue; }
        let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
        let n = (x1 - x0) as usize;
        let (dx, dy) = (F4::all(x0 as f32 + 0.5 - p[0].x), F4::all(y as f32 + 0.5 - p[0].y));
        if cloth.mark != 0 { let m = &mut marks[(y - ty) as usize]; *m = (m.0.min((x0 - tx) as u16), m.1.max((x1 - tx) as u16)); }
        unsafe { weft(&mut col[o..o + n + 3], &mut dep[o..o + n + 3], n, c[0] + cx * dx + cy * dy, cx, q[0] + qx * dx + qy * dy, qx, cloth); }
    }
}
/// # Safety
/// Both rows must have at least `n + 3` elements; the side of the pattern must be a power of two and the pattern full.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn weft(cr: &mut [u32], dr: &mut [f32], n: usize, c: F4, cx: F4, q: F4, qx: F4, cloth: &Cloth) {
    use std::arch::x86_64::*;
    unsafe {
        let steps = _mm_set_ps(3.0, 2.0, 1.0, 0.0);
        let zx = _mm_shuffle_ps::<0>(qx.0, qx.0);
        let mut z4 = _mm_add_ps(_mm_shuffle_ps::<0>(q.0, q.0), _mm_mul_ps(zx, steps));
        let dz = _mm_mul_ps(zx, _mm_set1_ps(4.0));
        // Colours with seven bits below the point, two pixels in a register.
        let k = _mm_set1_ps(128.0);
        let fix = |v: __m128| _mm_cvtps_epi32(_mm_mul_ps(v, k));
        let mut c0 = _mm_packs_epi32(fix(c.0), fix(_mm_add_ps(c.0, cx.0)));
        let two = _mm_mul_ps(cx.0, _mm_set1_ps(2.0));
        let mut c1 = _mm_packs_epi32(fix(_mm_add_ps(c.0, two)), fix(_mm_add_ps(c.0, _mm_add_ps(two, cx.0))));
        let dc = { let d = fix(_mm_mul_ps(cx.0, _mm_set1_ps(4.0))); _mm_packs_epi32(d, d) };
        let (rgb, mark) = (_mm_set1_epi32(0xffffff), _mm_set1_epi32(cloth.mark as i32));
        let (us, vs) = (_mm_shuffle_ps::<0x55>(qx.0, qx.0), _mm_shuffle_ps::<0xaa>(qx.0, qx.0));
        let (mut u4, mut v4, mut du, mut dv) = (_mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128(), _mm_setzero_si128());
        let (mut m, mut shift, mut tab) = (_mm_setzero_si128(), _mm_setzero_si128(), std::ptr::null::<u8>());
        if let Some((tex, side)) = cloth.tex {
            u4 = _mm_cvtps_epi32(_mm_add_ps(_mm_shuffle_ps::<0x55>(q.0, q.0), _mm_mul_ps(us, steps)));
            v4 = _mm_cvtps_epi32(_mm_add_ps(_mm_shuffle_ps::<0xaa>(q.0, q.0), _mm_mul_ps(vs, steps)));
            du = _mm_cvtps_epi32(_mm_mul_ps(us, _mm_set1_ps(4.0)));
            dv = _mm_cvtps_epi32(_mm_mul_ps(vs, _mm_set1_ps(4.0)));
            m = _mm_set1_epi32(side as i32 - 1);
            shift = _mm_cvtsi32_si128(side.trailing_zeros() as i32);
            tab = tex.as_ptr();
        }
        let (p0, p1) = (_mm_set_epi8(-1, -1, 5, 4, 5, 4, 5, 4, -1, -1, 1, 0, 1, 0, 1, 0), _mm_set_epi8(-1, -1, 13, 12, 13, 12, 13, 12, -1, -1, 9, 8, 9, 8, 9, 8));
        let mut i = 0;
        while i < n {
            let (cp, dp) = (cr.as_mut_ptr().add(i), dr.as_mut_ptr().add(i));
            let old = _mm_loadu_ps(dp);
            let mut near = _mm_cmpgt_ps(z4, old);
            if n - i < 4 { near = _mm_and_ps(near, _mm_castsi128_ps(_mm_cmpgt_epi32(_mm_set1_epi32((n - i) as i32), _mm_set_epi32(3, 2, 1, 0)))); }
            if _mm_movemask_ps(near) != 0 {
                let px = if tab.is_null() { _mm_packus_epi16(_mm_srai_epi16::<7>(c0), _mm_srai_epi16::<7>(c1)) } else {
                    let at = _mm_or_si128(_mm_sll_epi32(_mm_and_si128(_mm_srli_epi32::<16>(v4), m), shift), _mm_and_si128(_mm_srli_epi32::<16>(u4), m));
                    let (a, b) = (_mm_cvtsi128_si64(at) as u64, _mm_extract_epi64::<1>(at) as u64);
                    let g = |i: u64| *tab.add(i as usize) as i32;
                    // One number of the pattern for all colours of a pixel; 128 leaves them as they are.
                    let w = _mm_slli_epi32::<7>(_mm_set_epi32(g(b >> 32), g(b & 0xffffffff), g(a >> 32), g(a & 0xffffffff)));
                    let f = |c: __m128i, p: __m128i| _mm_srai_epi16::<5>(_mm_mulhi_epi16(c, _mm_shuffle_epi8(w, p)));
                    _mm_packus_epi16(f(c0, p0), f(c1, p1))
                };
                let px = _mm_or_si128(_mm_and_si128(px, rgb), mark);
                _mm_storeu_si128(cp as *mut _, _mm_blendv_epi8(_mm_loadu_si128(cp as *const _), px, _mm_castps_si128(near)));
                _mm_storeu_ps(dp, _mm_blendv_ps(old, z4, near));
            }
            z4 = _mm_add_ps(z4, dz); c0 = _mm_adds_epi16(c0, dc); c1 = _mm_adds_epi16(c1, dc); u4 = _mm_add_epi32(u4, du); v4 = _mm_add_epi32(v4, dv);
            i += 4;
        }
    }
}
/// # Safety
/// The side of the pattern must be a power of two and the pattern must have its full size.
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
#[allow(clippy::too_many_arguments)]
unsafe fn weft(cr: &mut [u32], dr: &mut [f32], n: usize, c: F4, cx: F4, q: F4, qx: F4, cloth: &Cloth) {
    let (mut c, cx, mut q, qx) = (c.arr(), cx.arr(), q.arr(), qx.arr());
    for (o, d) in cr[..n].iter_mut().zip(dr) {
        if q[0] > *d {
            *d = q[0];
            let m = cloth.tex.map_or(1.0, |(t, s)| t[((q[2] as i32 >> 16) as usize & (s - 1)) * s + ((q[1] as i32 >> 16) as usize & (s - 1))] as f32 / 128.0);
            let f = |v: f32| (v * m).clamp(0.0, 255.0) as u32;
            *o = f(c[2]) << 16 | f(c[1]) << 8 | f(c[0]) | cloth.mark;
        }
        for i in 0..4 { c[i] += cx[i]; q[i] += qx[i]; }
    }
}

/// Water in motion.
pub struct Sea {
    /// Trains of ripples added up, repeating every `RIPPLE` texels, and the same at half and at a quarter of the size for water
    /// far away. All have a little to spare at the end.
    pub ripple: [Vec<i8>; RIPPLES],
    /// For the code of a texel: strength of ripples and, sixteen bits higher, the depth plus one where there is surf. Nothing for land.
    pub code: [u32; 256],
    /// Colour of foam in full light, and of the sky that water mirrors: blue, green, red.
    pub white: [i16; 3], pub sky: [i16; 3],
    /// How far the surf has rolled in, in 1/256 of a wave, and how far the lace of foam has drifted, in 1/256 of a texel.
    pub roll: i32, pub drift: [i32; 2],
    /// See `Art::lace` and `Art::sway`.
    pub lace: Vec<[u8; 2]>, pub sway: Vec<u8>,
    /// A wave of the surf from its front to the next one, how it dies away with the depth, the rim of the water, where foam ends
    /// at the land, and how lace holds together: all of 255.
    line: [u8; 256], hold: [u8; 128], rim: [u8; 136], brink: [u8; 128], torn: [u8; 256],
}
/// Side of the table of ripples, and how many of its texels belong to a cell of land.
pub const RIPPLE: usize = 512;
/// How many tables of ripples there are, each half as wide as the one before.
pub const RIPPLES: usize = 3;
const DENSE: f32 = 28.0;
impl Sea {
    /// Water without a wave.
    pub fn new() -> Sea {
        // Half a veil of foam over dark water gives half the light, and to the eye that is much more than half of white. Colours
        // are mixed here as they are seen, so every share is raised accordingly.
        let of = |v: f32| (v.clamp(0.0, 1.0).powf(0.72) * 255.0) as u8;
        let deep = |c: usize| c as f32 / 50.0;
        Sea {
            ripple: std::array::from_fn(|k| vec![0; (RIPPLE * RIPPLE >> (2 * k)) + 1]), code: [0; 256], white: [255; 3], sky: [0; 3], roll: 0, drift: [0; 2], lace: vec![[0; 2]; LACE * LACE], sway: vec![0; SWAY * SWAY],
            line: std::array::from_fn(|i| { let x = i as f32 / 256.0; of(smooth(0.30, 0.02, x) * smooth(0.02, 0.10, x)) }), hold: std::array::from_fn(|c| of(smooth(1.45, 0.25, deep(c)))),
            rim: std::array::from_fn(|c| of(smooth(0.13, 0.02, deep(c) - 0.08) * 0.80)), brink: std::array::from_fn(|c| of(smooth(0.0, 0.07, deep(c)))), torn: std::array::from_fn(|i| of(smooth(0.45, 0.77, i as f32 / 255.0 * 1.45))),
        }
    }
    /// How much foam there is, of 255, where the water is `c` fiftieths of a cell deep, at a place in 1/256 of the finest ripple texels.
    fn surf(&self, c: usize, x: i32, y: i32) -> i32 {
        // One number out of four neighbours.
        let tap = |get: &dyn Fn(usize) -> i32, side: usize, x: i32, y: i32| {
            let (m, i, j, fx, fy) = (side as i32 - 1, x >> 8, y >> 8, x & 255, y & 255);
            let at = |i: i32, j: i32| get(((j & m) * side as i32 + (i & m)) as usize);
            ((at(i, j) * (256 - fx) + at(i + 1, j) * fx) * (256 - fy) + (at(i, j + 1) * (256 - fx) + at(i + 1, j + 1) * fx) * fy) >> 16
        };
        let c = c.min(127);
        let sway = tap(&|k| self.sway[k] as i32, SWAY, x >> 2, y >> 2);
        let line = self.line[((c as i32 * 1376 >> 8) + self.roll + (sway * 282 >> 8)) as usize & 255] as i32 * self.hold[c] as i32;
        let (lx, ly) = (x + self.drift[0], y + self.drift[1]);
        let line = if line < 256 { 0 } else { line * self.torn[tap(&|k| self.lace[k][0] as i32, LACE, lx, ly).clamp(0, 255) as usize] as i32 >> 16 };
        let rim = if c > 12 { 0 } else { self.rim[(c as i32 + 4 + ((tap(&|k| self.lace[k][1] as i32, LACE, lx, ly) - 128) * 7 >> 8)).clamp(0, 135) as usize] as i32 };
        line.max(rim) * self.brink[c] as i32 >> 8
    }
}
impl Default for Sea { fn default() -> Self { Self::new() } }

/// Side of a ground picture including the shared border.
pub const LAND: usize = 130;
/// Corner of a net of ground, with everything that changes across it.
#[derive(Clone, Copy, Default, Debug)]
#[repr(C, align(16))]
pub struct Knot {
    /// Place across the screen, inverse distance, place in the picture in 1/65536 of a texel.
    pub a: [f32; 4],
    /// Light relative to the light in the picture (blue, green, red) and mist, both in 1/2^20.
    pub b: [f32; 4],
    /// What bright points lack to white, relative to the picture, and how much of all light gets through the mist, both in
    /// 1/2^20. More light moves a picture along the film curve: grey follows it, but snow has nowhere left to go.
    pub c: [f32; 4],
    /// Place down the screen; not a number when the corner lies behind the eye.
    pub y: f32,
    /// How far the light has moved on from the one in the picture: 0.1 for a tenth more or less.
    pub off: f32,
}
/// What the squares of one net have in common.
pub struct Turf<'a> {
    pub tex: &'a [u32],
    /// Colour of mist: blue, green, red.
    pub mist: [i16; 3],
    /// Ripples; none from very far away.
    pub wave: Option<Wave>,
    /// Ripples have the strength `z * far[0] - far[1]`, between nothing and full, for the inverse distance `z`.
    pub far: [f32; 2],
    /// The same for foam, which can be made out from farther away.
    pub shore: [f32; 2],
    /// How high the eye is above the sea.
    pub high: f32,
    pub sea: &'a Sea,
}
/// The same table of ripples is laid over the water twice, the second time larger and turned, so that nothing seems to repeat.
#[derive(Clone, Copy)]
pub struct Wave { /** First ripple texel of both. */ from: [[f32; 2]; 2], /** Ripple texels per ground texel. */ step: f32, /** Which table is fine enough. */ lv: usize }
/// How the second layer lies over the first.
const TURN: (f32, f32) = (0.61 * 0.7986, -0.61 * 0.6018);
impl Wave {
    /// For a picture that starts at a place given in cells, with `fine` texels to a cell. From far away a smaller table will do.
    pub fn new([x, y]: [f32; 2], fine: f32, lv: usize) -> Wave {
        let (k, side) = (DENSE / (1 << lv) as f32, (RIPPLE >> lv) as f32);
        let (x, y, m) = (x * k, y * k, |v: f32| v.rem_euclid(side));
        Wave { from: [[m(x), m(y)], [m(x * TURN.0 - y * TURN.1), m(x * TURN.1 + y * TURN.0)]], step: k / fine, lv }
    }
}
const TOP: i32 = ((LAND - 2) as i32) << 16;
/// Scale of light and mist in a knot.
pub const GAIN: f32 = 1_048_576.0;

/// A square of ground, corners in order around it. Drawn whole when it is convex on the screen, else as two triangles.
pub fn ground(t: &mut Tile, k: [&Knot; 4], f: &Turf) {
    let cross = |a: &Knot, b: &Knot, c: &Knot| (b.a[0] - a.a[0]) * (c.y - a.y) - (b.y - a.y) * (c.a[0] - a.a[0]);
    let (s, r) = (cross(k[0], k[1], k[2]), cross(k[0], k[2], k[3]));
    if s > 0.0 && r > 0.0 && cross(k[1], k[2], k[3]) > 0.0 && cross(k[0], k[1], k[3]) > 0.0 { return web(t, k, f); }
    if s > 0.0 { web(t, [k[0], k[1], k[2]], f); }
    if r > 0.0 { web(t, [k[0], k[2], k[3]], f); }
}

struct Side { a: F4, b: F4, c: F4, ka: F4, kb: F4, kc: F4, y: f32, end: i32 }
impl Side {
    /// An edge from `p` down to `q`.
    #[inline(always)]
    fn new(p: &Knot, q: &Knot) -> Side {
        let k = 1.0 / (q.y - p.y);
        let (a, b, c) = (F4::read(&p.a), F4::read(&p.b), F4::read(&p.c));
        Side { a, b, c, ka: (F4::read(&q.a) - a) * k, kb: (F4::read(&q.b) - b) * k, kc: (F4::read(&q.c) - c) * k, y: p.y, end: (q.y - 0.5).ceil() as i32 }
    }
}
/// Convex shape with corners in clockwise order. Every edge is walked from its upper end, so neighbours meet exactly.
#[inline(always)]
fn web<const N: usize>(t: &mut Tile, k: [&Knot; N], f: &Turf) {
    // Where the light is still the one in the picture, nothing has to be bent.
    if k.iter().any(|k| k.off > 0.008) { fill::<N, true>(t, k, f) } else { fill::<N, false>(t, k, f) }
}
#[inline(always)]
fn fill<const N: usize, const BENT: bool>(t: &mut Tile, k: [&Knot; N], f: &Turf) {
    let (mut top, mut low) = (0, k[0].y);
    for i in 1..N { if k[i].y < k[top].y { top = i; } low = low.max(k[i].y); }
    let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
    let mut y = ((k[top].y - 0.5).ceil() as i32).max(clip[1]);
    let last = ((low - 0.5).ceil() as i32).min(clip[3]);
    if y >= last { return; }
    let (tx, ty) = (t.x, t.y);
    let (col, dep) = (&mut t.col[..], &mut t.dep[..]);
    assert!(f.tex.len() >= LAND * LAND && f.sea.ripple.iter().enumerate().all(|(k, t)| t.len() > RIPPLE * RIPPLE >> (2 * k)) && f.wave.is_none_or(|w| w.lv < RIPPLES));
    let (mut l, mut r) = ((top + N - 1) % N, (top + 1) % N);
    let (mut left, mut right) = (Side::new(k[top], k[l]), Side::new(k[top], k[r]));
    let mut turns = 0;
    while y < last {
        while left.end <= y { let n = (l + N - 1) % N; left = Side::new(k[l], k[n]); l = n; turns += 1; if turns > N { return; } }
        while right.end <= y { let n = (r + 1) % N; right = Side::new(k[r], k[n]); r = n; turns += 1; if turns > N { return; } }
        let stop = left.end.min(right.end).min(last);
        for y in y..stop {
            let yc = y as f32 + 0.5;
            let (dl, dr) = (F4::all(yc - left.y), F4::all(yc - right.y));
            let (la, ra) = (left.a + left.ka * dl, right.a + right.ka * dr);
            let (xl, xr) = (la.first(), ra.first());
            let (x0, x1) = (((xl - 0.5).ceil() as i32).max(clip[0]), ((xr - 0.5).ceil() as i32).min(clip[2]));
            if x0 >= x1 { continue; }
            let (lb, rb) = (left.b + left.kb * dl, right.b + right.kb * dr);
            let k = F4::all(1.0 / (xr - xl));
            let (da, db) = ((ra - la) * k, (rb - lb) * k);
            let off = F4::all(x0 as f32 + 0.5 - xl);
            let (c, dc) = if BENT { let (l, r) = (left.c + left.kc * dl, right.c + right.kc * dr); let d = (r - l) * k; (l + d * off, d) } else { (F4::all(0.0), F4::all(0.0)) };
            let o = (y - ty) as usize * PITCH + (x0 - tx) as usize;
            let n = (x1 - x0) as usize;
            // Three spare pixels lie behind every row, so blocks of four may reach over its end.
            let (cr, dr) = (&mut col[o..o + n + 3], &mut dep[o..o + n + 3]);
            unsafe { turf::<BENT>(cr, dr, n, [la + da * off, lb + db * off, c], [da, db, dc], f); }
        }
        y = stop;
    }
}
/// # Safety
/// The picture and the ripples must have their full size, both rows at least `n + 3` elements.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn turf<const BENT: bool>(cr: &mut [u32], dr: &mut [f32], n: usize, [a, b, c]: [F4; 3], [da, db, dc]: [F4; 3], f: &Turf) {
    use std::arch::x86_64::*;
    unsafe {
        let (a, da) = (a.0, da.0);
        let steps = _mm_set_ps(3.0, 2.0, 1.0, 0.0);
        let one_z = _mm_shuffle_ps::<0x55>(da, da);
        let mut z4 = _mm_add_ps(_mm_shuffle_ps::<0x55>(a, a), _mm_mul_ps(one_z, steps));
        let dz = _mm_mul_ps(one_z, _mm_set1_ps(4.0));
        let (us, vs) = (_mm_shuffle_ps::<0xaa>(da, da), _mm_shuffle_ps::<0xff>(da, da));
        let (uf, vf) = (_mm_add_ps(_mm_shuffle_ps::<0xaa>(a, a), _mm_mul_ps(us, steps)), _mm_add_ps(_mm_shuffle_ps::<0xff>(a, a), _mm_mul_ps(vs, steps)));
        let (mut u4, mut v4) = (_mm_cvtps_epi32(uf), _mm_cvtps_epi32(vf));
        let (du, dv) = (_mm_cvtps_epi32(_mm_mul_ps(us, _mm_set1_ps(4.0))), _mm_cvtps_epi32(_mm_mul_ps(vs, _mm_set1_ps(4.0))));
        // Light changes slowly; one value serves four pixels.
        let begin = |v: F4, d: F4| (_mm_cvtps_epi32(_mm_add_ps(v.0, _mm_mul_ps(d.0, _mm_set1_ps(1.5)))), _mm_cvtps_epi32(_mm_mul_ps(d.0, _mm_set1_ps(4.0))));
        let (mut gain, dg) = begin(b, db);
        let (mut lack, dl) = begin(c, dc);
        // Ripples: place in 1/256 of a texel.
        let mut place = [_mm_setzero_si128(); 4];
        let mut moves = [_mm_setzero_si128(); 4];
        if let Some(w) = f.wave {
            let k = _mm_set1_ps(w.step / 256.0);
            let (u, v, du, dv) = (_mm_mul_ps(uf, k), _mm_mul_ps(vf, k), _mm_mul_ps(us, k), _mm_mul_ps(vs, k));
            let (c, s) = (_mm_set1_ps(TURN.0), _mm_set1_ps(TURN.1));
            let turned = |u: __m128, v: __m128| [u, v, _mm_sub_ps(_mm_mul_ps(u, c), _mm_mul_ps(v, s)), _mm_add_ps(_mm_mul_ps(u, s), _mm_mul_ps(v, c))];
            let (at, by) = (turned(u, v), turned(du, dv));
            for i in 0..4 {
                place[i] = _mm_cvtps_epi32(_mm_add_ps(at[i], _mm_set1_ps(w.from[i / 2][i % 2] * 256.0)));
                moves[i] = _mm_cvtps_epi32(_mm_mul_ps(by[i], _mm_set1_ps(4.0)));
            }
        }
        let mist = _mm_set_epi16(0, f.mist[2] << 3, f.mist[1] << 3, f.mist[0] << 3, 0, f.mist[2] << 3, f.mist[1] << 3, f.mist[0] << 3);
        let (zero, top) = (_mm_setzero_si128(), _mm_set1_epi32(TOP - 1));
        let pitch = _mm_set1_epi32(LAND as i32 | 1 << 16);
        let high = _mm_set1_epi32(0xffff0000u32 as i32);
        let (m63, k64, m15) = (_mm_set1_epi32(63), _mm_set1_epi32(64), _mm_set1_epi32(0x7fff));
        let pick = [_mm_set1_epi16(0x0100), _mm_set1_epi16(0x0504), _mm_set1_epi16(0x0908), _mm_set1_epi16(0x0d0c)];
        let (p01, p23) = (_mm_set_epi64x(0x0504050405040504, 0x0100010001000100), _mm_set_epi64x(0x0d0c0d0c0d0c0d0c, 0x0908090809080908));
        let misty = _mm_set1_epi16(0x0706);
        let shore = _mm_set1_epi16(128 * 64 - 1);
        let rgb = _mm_set1_epi32(0xffffff);
        let tex = f.tex.as_ptr();
        let mut i = 0;
        while i < n {
            let (cp, dp) = (cr.as_mut_ptr().add(i), dr.as_mut_ptr().add(i));
            let old = _mm_loadu_ps(dp);
            let mut near = _mm_cmpgt_ps(z4, old);
            let left = n - i;
            if left < 4 {
                near = _mm_and_ps(near, _mm_castsi128_ps(_mm_cmpgt_epi32(_mm_set1_epi32(left as i32), _mm_set_epi32(3, 2, 1, 0))));
                // The middle of those that are left. That of four would lie outside, on a sliver so far that no light is like that.
                let at = _mm_set1_ps(i as f32 + (left - 1) as f32 * 0.5);
                gain = _mm_cvtps_epi32(_mm_add_ps(b.0, _mm_mul_ps(db.0, at)));
                if BENT { lack = _mm_cvtps_epi32(_mm_add_ps(c.0, _mm_mul_ps(dc.0, at))); }
            }
            let hit = _mm_movemask_ps(near);
            if hit != 0 {
                let (su, sv) = (_mm_min_epi32(_mm_max_epi32(u4, zero), top), _mm_min_epi32(_mm_max_epi32(v4, zero), top));
                let at = _mm_madd_epi16(_mm_or_si128(_mm_srli_epi32::<16>(sv), _mm_and_si128(su, high)), pitch);
                let (a, b) = (_mm_cvtsi128_si64(at) as u64, _mm_extract_epi64::<1>(at) as u64);
                // Weights of the rows are signed bytes, so they are given in 1/64.
                let fv = _mm_and_si128(_mm_srli_epi32::<10>(sv), m63);
                let wv = _mm_add_epi32(k64, _mm_sub_epi32(_mm_slli_epi32::<8>(fv), fv));
                let fu = _mm_and_si128(_mm_srli_epi32::<1>(su), m15);
                let one = |i: u64, k: usize| { let p = tex.add(i as usize); _mm_maddubs_epi16(_mm_unpacklo_epi8(_mm_loadl_epi64(p as *const _), _mm_loadl_epi64(p.add(LAND) as *const _)), _mm_shuffle_epi8(wv, pick[k])) };
                let pair = |a: __m128i, b: __m128i, w: __m128i| { let (l, r) = (_mm_unpacklo_epi64(a, b), _mm_unpackhi_epi64(a, b)); _mm_add_epi16(l, _mm_mulhrs_epi16(_mm_sub_epi16(r, l), w)) };
                let mut c0 = pair(one(a & 0xffffffff, 0), one(a >> 32, 1), _mm_shuffle_epi8(fu, p01));
                let mut c1 = pair(one(b & 0xffffffff, 2), one(b >> 32, 3), _mm_shuffle_epi8(fu, p23));
                if let Some(wave) = &f.wave && _mm_movemask_epi8(_mm_packs_epi16(_mm_cmpgt_epi16(c0, shore), _mm_cmpgt_epi16(c1, shore))) & 0x8888 != 0 {
                    (c0, c1) = swell(c0, c1, &place, z4, f, wave.lv);
                }
                let g = _mm_srai_epi32::<8>(gain);
                let g = _mm_packs_epi32(g, g);
                let m = _mm_mulhrs_epi16(mist, _mm_shuffle_epi8(g, misty));
                let (s0, s1) = (_mm_slli_epi16::<2>(c0), _mm_slli_epi16::<2>(c1));
                (c0, c1) = (_mm_mulhi_epu16(s0, g), _mm_mulhi_epu16(s1, g));
                if BENT {
                    // Two straight lines, one from black and one from white, stand for the curve. Of what they give and the colour as it
                    // is, the one in the middle counts: so nothing jumps where the light goes from more to less. The second line may
                    // end below black, and less than nothing would come out as full light in the shift below.
                    let h = _mm_srai_epi32::<8>(lack);
                    let h = _mm_packs_epi32(h, h);
                    let all = _mm_shuffle_epi8(h, misty);
                    let (white, full) = (_mm_sub_epi16(all, _mm_srli_epi16::<8>(all)), _mm_set1_epi16(0xff00u16 as i16));
                    let bend = |s: __m128i, p: __m128i| {
                        let q = _mm_max_epi16(_mm_sub_epi16(white, _mm_mulhi_epu16(_mm_subs_epu16(full, s), h)), zero);
                        _mm_max_epi16(_mm_min_epi16(p, q), _mm_min_epi16(_mm_max_epi16(p, q), _mm_mulhi_epu16(s, all)))
                    };
                    (c0, c1) = (bend(s0, c0), bend(s1, c1));
                }
                let done = |c: __m128i| _mm_add_epi16(_mm_srli_epi16::<4>(c), m);
                let c = _mm_and_si128(_mm_packus_epi16(done(c0), done(c1)), rgb);
                if hit == 15 { _mm_storeu_si128(cp as *mut _, c); _mm_storeu_ps(dp, z4); }
                else { _mm_storeu_si128(cp as *mut _, _mm_blendv_epi8(_mm_loadu_si128(cp as *const _), c, _mm_castps_si128(near))); _mm_storeu_ps(dp, _mm_blendv_ps(old, z4, near)); }
            }
            u4 = _mm_add_epi32(u4, du); v4 = _mm_add_epi32(v4, dv); z4 = _mm_add_ps(z4, dz); gain = _mm_add_epi32(gain, dg);
            if BENT { lack = _mm_add_epi32(lack, dl); }
            for (p, m) in place.iter_mut().zip(moves) { *p = _mm_add_epi32(*p, m); }
            i += 4;
        }
    }
}
/// The least light foam has of its own.
const DUSK: i16 = 9;
/// Water seen along its face mirrors the sky, and more so on the side of a wave that leans away from the eye. `MIRROR[0]` is how
/// far a wave leans, for the strength it has here. Of what is left to an angle of nothing the cube, `MIRROR[1]` times as large and
/// less `MIRROR[2]`, is the share of the sky. That comes close to Fresnel's law seen through the film; what even water seen from
/// above mirrors is in the picture already.
const MIRROR: [f32; 3] = [4.5e-5, 1.13, 0.04];
/// Ripples and foam on four pixels, colours given in 1/64.
/// # Safety
/// The ripples must have their full size.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn swell(c0: std::arch::x86_64::__m128i, c1: std::arch::x86_64::__m128i, at: &[std::arch::x86_64::__m128i; 4], z: std::arch::x86_64::__m128, f: &Turf, lv: usize) -> (std::arch::x86_64::__m128i, std::arch::x86_64::__m128i) {
    use std::arch::x86_64::*;
    unsafe {
        let s = f.sea;
        let near = |k: [f32; 2]| _mm_min_ps(_mm_max_ps(_mm_sub_ps(_mm_mul_ps(z, _mm_set1_ps(k[0])), _mm_set1_ps(k[1])), _mm_setzero_ps()), _mm_set1_ps(1.0));
        let dim = |v: __m128i, by: __m128| _mm_cvtps_epi32(_mm_mul_ps(_mm_cvtepi32_ps(v), by));
        let fade = near(f.far);
        let (m, side) = (_mm_set1_epi32((RIPPLE as i32 >> lv) - 1), _mm_cvtsi32_si128(RIPPLE.trailing_zeros() as i32 - lv as i32));
        let part = _mm_set1_epi32(255);
        let t = s.ripple[lv].as_ptr();
        // One layer of ripples, times 4096.
        let layer = |ru: __m128i, rv: __m128i| {
            let (x, y) = (_mm_srai_epi32::<8>(ru), _mm_srai_epi32::<8>(rv));
            let x = _mm_and_si128(x, m);
            let o0 = _mm_or_si128(x, _mm_sll_epi32(_mm_and_si128(y, m), side));
            let o1 = _mm_or_si128(x, _mm_sll_epi32(_mm_and_si128(_mm_add_epi32(y, _mm_set1_epi32(1)), m), side));
            let (a, b) = (std::mem::transmute::<__m128i, [u32; 4]>(o0), std::mem::transmute::<__m128i, [u32; 4]>(o1));
            // Two neighbours from each of two rows make one number of 32 bits.
            let four = |i: usize| (t.add(a[i] as usize) as *const u16).read_unaligned() as u32 | ((t.add(b[i] as usize) as *const u16).read_unaligned() as u32) << 16;
            let q = _mm_set_epi32(four(3) as i32, four(2) as i32, four(1) as i32, four(0) as i32);
            let (fx, fy) = (_mm_srli_epi32::<2>(_mm_and_si128(ru, part)), _mm_srli_epi32::<2>(_mm_and_si128(rv, part)));
            let k = _mm_set1_epi32(64);
            let wx = _mm_or_si128(_mm_sub_epi32(k, fx), _mm_slli_epi32::<8>(fx));
            let wx = _mm_or_si128(wx, _mm_slli_epi32::<16>(wx));
            let wy = _mm_or_si128(_mm_sub_epi32(k, fy), _mm_slli_epi32::<16>(fy));
            _mm_madd_epi16(_mm_maddubs_epi16(wx, q), wy)
        };
        let both = _mm_add_epi32(layer(at[0], at[1]), layer(at[2], at[3]));
        let r = _mm_srai_epi32::<14>(_mm_add_epi32(both, _mm_add_epi32(both, both)));
        // Strength for the depth under every pixel; land has none.
        let code = |c: __m128i, hi: bool| *s.code.get_unchecked(if hi { _mm_extract_epi16::<7>(c) as usize >> 6 } else { _mm_extract_epi16::<3>(c) as usize >> 6 } & 255);
        let kd = _mm_set_epi32(code(c1, true) as i32, code(c1, false) as i32, code(c0, true) as i32, code(c0, false) as i32);
        // Everything in 1/32768. Ripples are a share of the light that is there, so they are faint where it is dark.
        let power = _mm_and_si128(kd, _mm_set1_epi32(0xffff));
        let lean = _mm_mul_ps(_mm_cvtepi32_ps(_mm_madd_epi16(r, power)), fade);
        let d = _mm_cvtps_epi32(lean);
        // The sine of the angle under which the water is seen is the height of the eye over the distance.
        let one = _mm_set1_ps(1.0);
        let t = _mm_add_ps(_mm_sub_ps(one, _mm_mul_ps(z, _mm_set1_ps(f.high))), _mm_mul_ps(lean, _mm_set1_ps(MIRROR[0])));
        let t = _mm_min_ps(_mm_max_ps(t, _mm_setzero_ps()), one);
        let m3 = _mm_mul_ps(_mm_mul_ps(t, t), _mm_mul_ps(t, _mm_set1_ps(MIRROR[1])));
        let gleam = _mm_max_ps(_mm_sub_ps(_mm_min_ps(m3, one), _mm_set1_ps(MIRROR[2])), _mm_setzero_ps());
        let gleam = _mm_andnot_si128(_mm_cmpeq_epi32(power, _mm_setzero_si128()), _mm_cvtps_epi32(_mm_mul_ps(gleam, _mm_set1_ps(32767.0))));
        let mut w = _mm_setzero_si128();
        let shore = _mm_srli_epi32::<16>(kd);
        if _mm_testz_si128(shore, shore) == 0 {
            let (c, x, y) = (std::mem::transmute::<__m128i, [i32; 4]>(shore), std::mem::transmute::<__m128i, [i32; 4]>(at[0]), std::mem::transmute::<__m128i, [i32; 4]>(at[1]));
            let foam: [i32; 4] = std::array::from_fn(|i| if c[i] == 0 { 0 } else { s.surf(c[i] as usize - 1, x[i] << lv, y[i] << lv) << 7 });
            w = _mm_min_epi32(dim(std::mem::transmute::<[i32; 4], __m128i>(foam), near(f.shore)), _mm_set1_epi32(230 << 7));
        }
        let (p0, p1) = (_mm_set_epi8(-1, -1, 5, 4, 5, 4, 5, 4, -1, -1, 1, 0, 1, 0, 1, 0), _mm_set_epi8(-1, -1, 13, 12, 13, 12, 13, 12, -1, -1, 9, 8, 9, 8, 9, 8));
        let white = _mm_set_epi16(0, s.white[2] << 6, s.white[1] << 6, s.white[0] << 6, 0, s.white[2] << 6, s.white[1] << 6, s.white[0] << 6);
        let sky = _mm_set_epi16(0, s.sky[2] << 6, s.sky[1] << 6, s.sky[0] << 6, 0, s.sky[2] << 6, s.sky[1] << 6, s.sky[0] << 6);
        let green = _mm_set_epi8(-1, -1, 11, 10, 11, 10, 11, 10, -1, -1, 3, 2, 3, 2, 3, 2);
        let ripple = |c: __m128i, p: __m128i| {
            let c = _mm_adds_epi16(c, _mm_mulhrs_epi16(c, _mm_shuffle_epi8(d, p)));
            // More than white would not fit into sixteen bits later on.
            let c = _mm_min_epi16(_mm_max_epi16(c, _mm_setzero_si128()), _mm_set1_epi16(16383));
            _mm_add_epi16(c, _mm_mulhrs_epi16(_mm_sub_epi16(sky, c), _mm_shuffle_epi8(gleam, p)))
        };
        let (c0, c1) = (ripple(c0, p0), ripple(c1, p1));
        if _mm_testz_si128(w, w) != 0 { return (c0, c1); }
        let foam = |c: __m128i, p: __m128i| {
            // Foam in the shade is no brighter than the shade allows, and greyer than the water.
            let grey = _mm_avg_epu16(c, _mm_shuffle_epi8(c, green));
            let lit = _mm_min_epi16(white, _mm_adds_epi16(_mm_adds_epi16(grey, grey), _mm_add_epi16(_mm_add_epi16(grey, _mm_srli_epi16::<2>(grey)), _mm_set1_epi16(DUSK << 6))));
            _mm_add_epi16(c, _mm_mulhrs_epi16(_mm_sub_epi16(lit, c), _mm_shuffle_epi8(w, p)))
        };
        (foam(c0, p0), foam(c1, p1))
    }
}
/// # Safety
/// The picture and the ripples must have their full size.
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
unsafe fn turf<const BENT: bool>(cr: &mut [u32], dr: &mut [f32], n: usize, at: [F4; 3], by: [F4; 3], f: &Turf) { unsafe { turf_::<BENT>(cr, dr, n, at, by, f) } }
/// The same without the instructions of one kind of processor.
/// # Safety
/// The picture and the ripples must have their full size.
#[cfg(any(test, not(target_arch = "x86_64")))]
#[inline(always)]
unsafe fn turf_<const BENT: bool>(cr: &mut [u32], dr: &mut [f32], n: usize, [a, b, c]: [F4; 3], [da, db, dc]: [F4; 3], f: &Turf) {
    let (mut a, da, mut b, db, mut h, dh) = (a.arr(), da.arr(), b.arr(), db.arr(), c.arr(), dc.arr());
    for (c, d) in cr[..n].iter_mut().zip(dr) {
        if a[1] > *d {
            *d = a[1];
            let (su, sv) = ((a[2] as i32).clamp(0, TOP - 1), (a[3] as i32).clamp(0, TOP - 1));
            let i = (sv >> 16) as usize * LAND + (su >> 16) as usize;
            let k = unsafe { super::art::blend(f.tex.as_ptr().add(i), LAND, (su >> 9 & 127) as u32, (sv >> 9 & 127) as u32) };
            let mut w = [(k & 255) as i32, (k >> 8 & 255) as i32, (k >> 16 & 255) as i32];
            let code = f.sea.code[(k >> 24) as usize];
            if let (true, Some(wave)) = (code != 0, f.wave) {
                let (s, lv) = (f.sea, wave.lv);
                let side = RIPPLE as i32 >> lv;
                let one = |x: i32, y: i32| s.ripple[lv][((y & (side - 1)) * side + (x & (side - 1))) as usize] as i32;
                // One layer of ripples, times 65536.
                let layer = |o: [f32; 2], u: f32, v: f32| {
                    let (x, y) = (((o[0] + u) * 256.0) as i32, ((o[1] + v) * 256.0) as i32);
                    let (i, j, fx, fy) = (x >> 8, y >> 8, x & 255, y & 255);
                    (one(i, j) * (256 - fx) + one(i + 1, j) * fx) * (256 - fy) + (one(i, j + 1) * (256 - fx) + one(i + 1, j + 1) * fx) * fy
                };
                let (u, v) = (a[2] / 65536.0 * wave.step, a[3] / 65536.0 * wave.step);
                let r = (layer(wave.from[0], u, v) + layer(wave.from[1], u * TURN.0 - v * TURN.1, u * TURN.1 + v * TURN.0)) * 3 >> 18;
                let near = |k: [f32; 2]| (a[1] * k[0] - k[1]).clamp(0.0, 1.0);
                let fade = near(f.far);
                let power = (code & 0xffff) as i32;
                let foam = if code >> 16 == 0 { 0 } else { s.surf((code >> 16) as usize - 1, (((wave.from[0][0] + u) * 256.0) as i32) << lv, (((wave.from[0][1] + v) * 256.0) as i32) << lv) << 7 };
                let foam = ((foam as f32 * near(f.shore)) as i32).min(230 << 7);
                let lean = (r * power) as f32 * fade;
                let d = lean as i32;
                let t = (1.0 - a[1] * f.high + lean * MIRROR[0]).clamp(0.0, 1.0);
                let gleam = (((t * t * t * MIRROR[1]).min(1.0) - MIRROR[2]).max(0.0) * 32767.0) as i32;
                for i in 0..3 { let v = (w[i] + (w[i] * d >> 15)).clamp(0, 255); w[i] = v + ((s.sky[i] as i32 - v) * gleam >> 15); }
                let green = w[1];
                for i in 0..3 { w[i] += (((s.white[i] as i32).min((w[i] + green) / 2 * 13 / 4 + DUSK as i32) - w[i]) * foam) >> 15; }
            }
            for i in 0..3 {
                let v = w[i] as f32;
                let mut p = v * b[i];
                if BENT { let q = (255.0 * h[3] - (255.0 - v).max(0.0) * h[i]).max(0.0); p = p.min(q).max(p.max(q).min(v * h[3])); }
                w[i] = ((p + f.mist[i] as f32 * b[3]) / GAIN).clamp(0.0, 255.0) as i32;
            }
            *c = (w[2] << 16 | w[1] << 8 | w[0]) as u32;
        }
        for i in 0..4 { a[i] += da[i]; b[i] += db[i]; h[i] += dh[i]; }
    }
}

/// Picture with transparency, already scaled close to its final size, and the first and the last visible point of every row.
pub struct Stamp<'a> { pub tex: &'a [u32], pub w: usize, pub h: usize, pub rim: &'a [(u16, u16)] }
/// First and last point of every row of a picture that is worth drawing.
pub fn rims(tex: &[u32], w: usize) -> Vec<(u16, u16)> {
    tex.chunks_exact(w).map(|r| match r.iter().position(|c| c >> 24 >= FAINT) { Some(a) => (a as u16, r.iter().rposition(|c| c >> 24 >= FAINT).unwrap() as u16), None => (u16::MAX, 0) }).collect()
}
/// Points more transparent than this are left out.
const FAINT: u32 = 10;
/// Where a picture stands: corners on the screen, inverse distance at the bottom and its growth per row upwards, how far
/// the top bends in the wind, and light (256 leaves the picture as it is).
#[derive(Clone, Copy)]
pub struct Put { pub x0: f32, pub y0: f32, pub x1: f32, pub y1: f32, pub z: f32, pub up: f32, pub bend: f32, pub tint: [u16; 3] }
pub fn stamp(t: &mut Tile, p: &Put, s: &Stamp) {
    let (iy0, iy1) = (((p.y0 - 0.5).ceil() as i32).max(t.y), ((p.y1 - 0.5).ceil() as i32).min(t.y + t.h));
    if iy0 >= iy1 || p.x1 <= p.x0 { return; }
    let (du, dv) = (s.w as f32 / (p.x1 - p.x0), s.h as f32 / (p.y1 - p.y0));
    // A picture that is too small, because the right one is still being painted, must not show its squares.
    if dv < 0.72 { return stamp_smooth(t, p, s, du, dv); }
    let us = (du * 65536.0) as i32;
    let (tall, wide) = (1.0 / (p.y1 - p.y0), 1.0 / du);
    for y in iy0..iy1 {
        let k = (p.y1 - y as f32 - 0.5) * tall;
        let left = p.x0 + p.bend * k * k;
        let v = (((y as f32 + 0.5 - p.y0) * dv) as usize).min(s.h - 1);
        let (a, b) = s.rim[v];
        if a > b { continue; }
        let (ix0, ix1) = (((left + a as f32 * wide - 0.5).ceil() as i32).max(t.x), ((left + (b as f32 + 1.0) * wide - 0.5).ceil() as i32).min(t.x + t.w));
        if ix0 >= ix1 { continue; }
        let line = &s.tex[v * s.w..(v + 1) * s.w];
        let u = ((ix0 as f32 + 0.5 - left) * du * 65536.0) as i32;
        let z = p.z + (p.y1 - y as f32 - 0.5) * p.up;
        let o = (y - t.y) as usize * PITCH + (ix0 - t.x) as usize;
        let n = (ix1 - ix0) as usize;
        leaves(&mut t.col[o..o + n], &mut t.dep[o..o + n], line, (u, us), z, p.tint);
    }
}
/// One row of a tree. `u` holds the first place in `line` and the step, both in 1/65536 of a point.
fn leaves(col: &mut [u32], dep: &mut [f32], line: &[u32], (mut u, us): (i32, i32), z: f32, tint: [u16; 3]) {
    let last = line.len() as i32 - 1;
    #[cfg_attr(not(target_arch = "x86_64"), allow(unused_mut))]
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let n = col.len();
        assert!(dep.len() == n && last >= 0);
        let (zero, z4, faint) = (_mm_setzero_si128(), _mm_set1_ps(z), _mm_set1_epi32(FAINT as i32 - 1));
        let light = _mm_set_epi16(0, (tint[0] << 4) as i16, (tint[1] << 4) as i16, (tint[2] << 4) as i16, 0, (tint[0] << 4) as i16, (tint[1] << 4) as i16, (tint[2] << 4) as i16);
        let (full, most) = (_mm_set1_epi16(256), _mm_set1_epi16(255));
        while i + 4 <= n {
            let at = |k: i32| *line.get_unchecked((u + us * k >> 16).clamp(0, last) as usize) as i32;
            let c = _mm_set_epi32(at(3), at(2), at(1), at(0));
            u += us * 4;
            let old = _mm_loadu_ps(dep.as_ptr().add(i));
            let a = _mm_srli_epi32::<24>(c);
            let show = _mm_and_si128(_mm_castps_si128(_mm_cmpgt_ps(z4, old)), _mm_cmpgt_epi32(a, faint));
            if _mm_movemask_epi8(show) != 0 {
                let d = _mm_loadu_si128(col.as_ptr().add(i) as *const _);
                // Nearly solid points count as solid.
                let a = _mm_add_epi32(a, _mm_srli_epi32::<7>(a));
                let a = _mm_blendv_epi8(a, _mm_set1_epi32(256), _mm_cmpgt_epi32(a, _mm_set1_epi32(248)));
                let a = _mm_or_si128(a, _mm_slli_epi32::<16>(a));
                let go = |c: __m128i, d: __m128i, a: __m128i| {
                    let lit = _mm_min_epi16(_mm_mulhi_epu16(_mm_slli_epi16::<4>(c), light), most);
                    _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(lit, a), _mm_mullo_epi16(d, _mm_sub_epi16(full, a))))
                };
                let o = _mm_packus_epi16(go(_mm_unpacklo_epi8(c, zero), _mm_unpacklo_epi8(d, zero), _mm_unpacklo_epi32(a, a)), go(_mm_unpackhi_epi8(c, zero), _mm_unpackhi_epi8(d, zero), _mm_unpackhi_epi32(a, a)));
                _mm_storeu_si128(col.as_mut_ptr().add(i) as *mut _, _mm_blendv_epi8(d, _mm_and_si128(o, _mm_set1_epi32(0xffffff)), show));
                // Half transparent points hide nothing that comes later; the highest bit tells more than half.
                let solid = _mm_and_si128(_mm_srai_epi32::<31>(c), show);
                _mm_storeu_ps(dep.as_mut_ptr().add(i), _mm_blendv_ps(old, z4, _mm_castsi128_ps(solid)));
            }
            i += 4;
        }
    }
    for (c, d) in col[i..].iter_mut().zip(&mut dep[i..]) {
        let k = line[(u >> 16).clamp(0, last) as usize];
        u += us;
        let a = k >> 24;
        if a < FAINT || z <= *d { continue; }
        let a = a + (a >> 7);
        let a = if a > 248 { 256 } else { a };
        let ch = |sh: u32, i: usize| { let v = ((k >> sh & 255) * tint[i] as u32 >> 8).min(255); (v * a + (*c >> sh & 255) * (256 - a)) >> 8 };
        *c = ch(16, 0) << 16 | ch(8, 1) << 8 | ch(0, 2);
        if a > 128 { *d = z; }
    }
}

/// Where a small figure stands: the corner of its picture, points of the screen for one of the picture, the row of the
/// feet, inverse distance there and how it grows per row up the body and down the ground, light, colour of the clothes.
#[derive(Clone, Copy)]
pub struct Feet { pub x: f32, pub y: f32, pub f: f32, pub foot: f32, pub z: f32, pub up: f32, pub down: f32, pub tint: [u16; 3], pub cloth: [u16; 3] }
/// Something to draw on row by row, with the distances of what is there already.
pub trait Floor {
    /// Whether distances written to it stay there.
    const KEEPS: bool;
    /// Left, upper, right and lower end.
    fn ends(&self) -> [i32; 4];
    /// All rows asked for until the next call lie between these columns.
    #[inline]
    fn expect(&mut self, _: i32, _: i32) {}
    /// Whether nothing between two corners is nearer than `z` or floats above; then `free` rows will do.
    #[inline]
    fn open(&self, _: [i32; 4], _: f32) -> bool { false }
    /// Only the colours of `n` points.
    fn free(&mut self, x: i32, y: i32, n: usize) -> &mut [u32];
    /// `n` points of row `y` from `x` on: colours, distances and, if anything floats above them, how much of them it hides.
    fn row(&mut self, x: i32, y: i32, n: usize) -> (&mut [u32], &mut [f32], Option<&[u8]>);
}
impl Floor for Tile {
    const KEEPS: bool = true;
    fn ends(&self) -> [i32; 4] { [self.x, self.y, self.x + self.w, self.y + self.h] }
    #[inline]
    fn row(&mut self, x: i32, y: i32, n: usize) -> (&mut [u32], &mut [f32], Option<&[u8]>) { let o = (y - self.y) as usize * PITCH + (x - self.x) as usize; (&mut self.col[o..o + n], &mut self.dep[o..o + n], None) }
    fn free(&mut self, x: i32, y: i32, n: usize) -> &mut [u32] { let o = (y - self.y) as usize * PITCH + (x - self.x) as usize; &mut self.col[o..o + n] }
}
/// No picture of a figure is as wide as this.
pub const WIDE: usize = 256;
/// Picture of a figure. Every point has blue, green, red, cover and the share of dyed cloth, all multiplied by the cover.
/// Every row ends with an empty point that does not count.
#[derive(Default)]
pub struct Cutout { pub w: usize, pub h: usize, body: Vec<[u8; 8]>, /** First and last point of every row that shows anything. */ rim: Vec<(u16, u16)> }
impl Cutout {
    pub fn new(w: usize, h: usize, body: Vec<[u8; 8]>) -> Cutout {
        assert!(w < WIDE && body.len() == w * h);
        let rim = body.chunks_exact(w).map(|r| match r.iter().position(|p| *p != [0; 8]) { Some(a) => (a as u16, r.iter().rposition(|p| *p != [0; 8]).unwrap() as u16), None => (u16::MAX, 0) }).collect();
        Cutout { w, h, body: body.chunks_exact(w).flat_map(|r| r.iter().copied().chain([[0; 8]])).collect(), rim }
    }
    /// Memory in use, in bytes.
    pub fn weight(&self) -> usize { self.body.capacity() * 8 + self.rim.capacity() * 4 }
    /// It will be drawn in a moment.
    #[inline(always)]
    pub fn soon(&self) {
        if let Some(r) = self.rim.first() { super::soon(r); }
        for l in self.body.chunks(8).take(12) { super::soon(&l[0]); }
    }
}
/// Puts a figure on the screen, blending its points so that it glides instead of jumping from pixel to pixel.
pub fn figure<F: Floor>(t: &mut F, p: &Feet, s: &Cutout) {
    let (w, h) = (s.w, s.h);
    if w < 2 || h < 2 { return; }
    // Places are counted in parts of 65536: `at` in the picture, `on` on the screen.
    let [left, top, right, low] = t.ends();
    let part = |v: f32| (v.clamp(-30000.0, 30000.0) * 65536.0) as i32;
    let (k, f) = (part(1.0 / p.f), part(p.f));
    let up = |v: i32| (v + 0xffff) >> 16;
    let (px, py) = (part(p.x - 0.5), part(p.y - 0.5));
    let (y0, y1) = (up(py).max(top), up(py + h as i32 * f).min(low));
    let span = (up(px - f / 2).max(left), up(px + w as i32 * f).min(right));
    if y0 >= y1 || span.0 >= span.1 { return; }
    // Hardly anybody stands behind something.
    let free = t.open([span.0, y0, span.1, y1], p.z);
    if !free { t.expect(span.0, span.1); }
    let start = |on: i32, first: i32| (((on << 16) - first) as f32 * (1.0 / p.f)) as i32 - 0x8000;
    let mut v = start(y0, py);
    for y in y0..y1 {
        let q = v.clamp(0, ((h as i32 - 1) << 16) - 1);
        v += k;
        let (iv, fv) = ((q >> 16) as usize, (q >> 13 & 7) as u8);
        let (a, b) = (s.rim[iv], s.rim[iv + 1]);
        let (l, r) = (a.0.min(b.0) as i32, a.1.max(b.1) as i32);
        if l > r { continue; }
        let (x0, x1) = (up(px + l * f - f / 2).max(left), up(px + r * f + f / 2 + f).min(right));
        if x0 >= x1 { continue; }
        let rows = [&s.body[iv * (w + 1)..][..w + 1], &s.body[(iv + 1) * (w + 1)..][..w + 1]];
        let at = [start(x0, px), k];
        if free { dress::<F, true>(t.free(x0, y, (x1 - x0) as usize), &mut [], None, rows, fv, at, 0.0, p); continue; }
        let m = y as f32 + 0.5;
        let z = p.z + if m < p.foot { (p.foot - m) * p.up } else { (m - p.foot) * p.down };
        let (col, dep, veil) = t.row(x0, y, (x1 - x0) as usize);
        dress::<F, false>(col, dep, veil, rows, fv, at, z, p);
    }
}
/// One row of a figure in the colours of its owner, between two rows of its picture weighed in eighths. `at` holds the
/// first place in them and the step. With `FREE` nothing can hide it.
#[cfg(target_arch = "x86_64")]
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn dress<F: Floor, const FREE: bool>(col: &mut [u32], dep: &mut [f32], veil: Option<&[u8]>, rows: [&[[u8; 8]]; 2], f: u8, at: [i32; 2], z: f32, p: &Feet) {
    use std::arch::x86_64::*;
    const EIGHTHS: [[u16; 8]; 8] = { let mut o = [[0; 8]; 8]; let mut i = 0; while i < 8 { o[i] = [i as u16; 8]; i += 1; } o };
    let [mut u, du] = at;
    let last = rows[0].len() as i32 - 2;
    assert!(last >= 0 && rows[1].len() == rows[0].len() && (FREE || dep.len() == col.len()));
    let (a, b) = (rows[0].as_ptr(), rows[1].as_ptr());
    unsafe {
        let four = |c: [u16; 3]| _mm_set_epi16(0, 0, 0, 0, 0, (c[0] << 2) as i16, (c[1] << 2) as i16, (c[2] << 2) as i16);
        let (tint, cloth, all, down) = (four(p.tint), four(p.cloth), _mm_set1_epi16(16384), _mm_set1_epi16(i16::from_le_bytes([8 - f, f])));
        for (i, c) in col.iter_mut().enumerate() {
            let q = u;
            u += du;
            if !FREE && z <= *dep.get_unchecked(i) { continue; }
            // Two points of either row, one beside the other. The last one is empty, and before the first one it is empty too.
            let k = (q >> 16).clamp(0, last) as usize;
            let (a, b) = (_mm_loadu_si128(a.add(k) as *const _), _mm_loadu_si128(b.add(k) as *const _));
            let (l, r) = (_mm_maddubs_epi16(_mm_unpacklo_epi8(a, b), down), _mm_maddubs_epi16(_mm_unpackhi_epi8(a, b), down));
            let mut s = _mm_add_epi16(_mm_slli_epi16::<3>(l), _mm_mullo_epi16(_mm_sub_epi16(r, l), _mm_loadu_si128(EIGHTHS[(q >> 13 & 7) as usize].as_ptr() as *const _)));
            // The colour here has the veil in it already, and mixing takes a part of that away: under a bright cloud people would
            // look like soot. With the square of what the veil lets through they stand out as much as they should.
            if !FREE && let Some(v) = veil { let t = 256 - v[i] as u32; s = _mm_mulhi_epu16(s, _mm_set1_epi16((t * t - 1) as u16 as i16)); }
            let cover = _mm_shufflelo_epi16::<0xff>(s);
            let keep = _mm_sub_epi16(all, _mm_add_epi16(cover, _mm_srli_epi16::<8>(cover)));
            let old = _mm_mulhi_epu16(_mm_slli_epi16::<2>(_mm_cvtepu8_epi16(_mm_cvtsi32_si128(*c as i32))), keep);
            let dyed = _mm_mulhi_epu16(_mm_shufflelo_epi16::<0>(_mm_unpackhi_epi64(s, s)), cloth);
            let o = _mm_add_epi16(_mm_add_epi16(_mm_mulhi_epu16(s, tint), dyed), old);
            *c = _mm_cvtsi128_si32(_mm_packus_epi16(o, o)) as u32 & 0xffffff;
            if !FREE && F::KEEPS && _mm_extract_epi16::<3>(s) > 140 * 64 { *dep.get_unchecked_mut(i) = z; }
        }
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[allow(clippy::too_many_arguments)]
fn dress<F: Floor, const FREE: bool>(col: &mut [u32], dep: &mut [f32], veil: Option<&[u8]>, rows: [&[[u8; 8]]; 2], down: u8, at: [i32; 2], z: f32, p: &Feet) {
    let [mut u, du] = at;
    let last = rows[0].len() as i32 - 2;
    for (i, c) in col.iter_mut().enumerate() {
        let q = u;
        u += du;
        if !FREE && z <= dep[i] { continue; }
        let (k, f, g) = ((q >> 16).clamp(0, last) as usize, (q >> 13 & 7) as u32, down as u32);
        let thin = veil.map_or(256, |v| { let t = 256 - v[i] as u32; t * t >> 8 });
        let side = |k: usize, j: usize| rows[0][k][j] as u32 * (8 - g) + rows[1][k][j] as u32 * g;
        let s: [u32; 5] = std::array::from_fn(|j| (side(k, j) * (8 - f) + side(k + 1, j) * f) * thin >> 8);
        let keep = 16384 - (s[3] + (s[3] >> 8));
        let ch = |j: usize, sh: u32| ((s[j] * p.tint[2 - j] as u32 >> 14) + (s[4] * p.cloth[2 - j] as u32 >> 14) + ((*c >> sh & 255) * keep >> 14)).min(255) << sh;
        *c = ch(0, 0) | ch(1, 8) | ch(2, 16);
        if !FREE && F::KEEPS && s[3] > 140 * 64 { dep[i] = z; }
    }
}

/// The same with blended texels, for pictures shown larger than they were painted.
fn stamp_smooth(t: &mut Tile, p: &Put, s: &Stamp, du: f32, dv: f32) {
    let tall = 1.0 / (p.y1 - p.y0);
    let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 { 0 } else { s.tex[y as usize * s.w + x as usize] };
    for y in ((p.y0 - 0.5).ceil() as i32).max(t.y)..((p.y1 - 0.5).ceil() as i32).min(t.y + t.h) {
        let k = (p.y1 - y as f32 - 0.5) * tall;
        let shift = p.bend * k * k;
        let v = (y as f32 + 0.5 - p.y0) * dv - 0.5;
        let (iv, fv) = (v.floor(), v - v.floor());
        let z = p.z + (p.y1 - y as f32 - 0.5) * p.up;
        for x in ((p.x0 + shift - 0.5).ceil() as i32).max(t.x)..((p.x1 + shift - 0.5).ceil() as i32).min(t.x + t.w) {
            let o = (y - t.y) as usize * PITCH + (x - t.x) as usize;
            if z <= t.dep[o] { continue; }
            let u = (x as f32 + 0.5 - p.x0 - shift) * du - 0.5;
            let (iu, fu) = (u.floor(), u - u.floor());
            let (mut c, mut a) = ([0.0f32; 3], 0.0f32);
            for (dx, dy, w) in [(0, 0, (1.0 - fu) * (1.0 - fv)), (1, 0, fu * (1.0 - fv)), (0, 1, (1.0 - fu) * fv), (1, 1, fu * fv)] {
                let k = at(iu as i32 + dx, iv as i32 + dy);
                let q = w * (k >> 24) as f32;
                a += q;
                for (i, c) in c.iter_mut().enumerate() { *c += q * (k >> (16 - 8 * i) & 255) as f32; }
            }
            if a < 10.0 { continue; }
            let f = a / 255.0;
            let mut out = 0;
            for i in 0..3 { let sh = 16 - 8 * i as u32; let v = (c[i] / a * p.tint[i] as f32 / 256.0).min(255.0); out |= ((v * f + (t.col[o] >> sh & 255) as f32 * (1.0 - f)) as u32) << sh; }
            t.col[o] = out;
            if a > 127.0 { t.dep[o] = z; }
        }
    }
}

/// Pictures of particles in three sizes. Every texel is kept together with its neighbours to the right and below: four
/// opacities in the low half, four brightnesses in the high half. One look into memory is then enough for a smooth sample.
pub struct Sheet { pub levels: [Vec<u64>; 3] }
impl Sheet {
    pub fn new(full: &[[u8; 4]]) -> Sheet {
        let mut base: Vec<[u8; 2]> = full.iter().map(|p| [p[3], p[0]]).collect();
        let mut side = noise::SHEET;
        let levels = std::array::from_fn(|i| {
            if i > 0 {
                let half = side / 2;
                base = (0..half * half).map(|k| { let (x, y) = (k % half * 2, k / half * 2); let q = [base[y * side + x], base[y * side + x + 1], base[(y + 1) * side + x], base[(y + 1) * side + x + 1]]; let a: u32 = q.iter().map(|p| p[0] as u32).sum(); let l: u32 = q.iter().map(|p| p[1] as u32 * (p[0] as u32 + 1)).sum(); [(a / 4) as u8, (l / (a + 4)) as u8] }).collect();
                side = half;
            }
            (0..side * side).map(|k| { let (x, y) = (k % side, k / side); let q = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| base[(y + dy).min(side - 1) * side + (x + dx).min(side - 1)]); u64::from_le_bytes([q[0][0], q[1][0], q[2][0], q[3][0], q[0][1], q[1][1], q[2][1], q[3][1]]) }).collect()
        });
        Sheet { levels }
    }
}

/// Soft particle on a parallelogram given by its corners. `light` is what comes from it, `a` its opacity, `add` 1 if it hides
/// nothing, `soft` how many units of inverse distance it takes to sink into something solid. All of it is reckoned in light
/// and not in colours of the screen: a thin wisp of a yellow flame is red then, and not a pale yellow.
#[derive(Clone, Copy)]
pub struct Puff { pub q: [P; 4], pub pic: usize, pub light: [f32; 3], pub a: f32, pub add: f32, pub soft: f32, /** It floats above everything alive, or is a light that dazzles: the top byte adds up how much it hides. */ pub veil: bool }
pub fn puff(t: &mut Tile, p: &Puff, sheet: &Sheet) {
    let q = &p.q;
    let tri = [q[0], q[1], q[3]];
    let ar = area(&tri);
    if ar.abs() < 0.02 { return; }
    let inv = 1.0 / ar;
    let grad = |v: [f32; 3]| { let (d1, d2) = (v[1] - v[0], v[2] - v[0]); ((d1 * (tri[2].y - tri[0].y) - d2 * (tri[1].y - tri[0].y)) * inv, (d2 * (tri[1].x - tri[0].x) - d1 * (tri[2].x - tri[0].x)) * inv) };
    let (zx, zy) = grad([tri[0].z, tri[1].z, tri[2].z]);
    // Texels per pixel along the finer side decide which size of the picture is used.
    let (ex, ey) = ((q[1].x - q[0].x).hypot(q[1].y - q[0].y), (q[3].x - q[0].x).hypot(q[3].y - q[0].y));
    let size = ex.max(ey);
    let lv = if size > 84.0 { 0 } else if size > 40.0 { 1 } else { 2 };
    let cell = (noise::CELL >> lv) as f32;
    let side = noise::SHEET >> lv;
    // Pictures stand upright: the first corner is the lower left one.
    let (lo, hi) = (0.75, cell - 0.75);
    let (ux, uy) = grad([lo, hi, lo]);
    let (vx, vy) = grad([hi, hi, lo]);
    let (cx, cy) = ((p.pic % 4) as f32 * cell - 0.5, (p.pic / 4) as f32 * cell - 0.5);
    let (y0, y1) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let (iy0, iy1) = (((y0 - 0.5).ceil() as i32).max(t.y), ((y1 - 0.5).ceil() as i32).min(t.y + t.h));
    let bounds = [((cx + 0.6) * 65536.0) as i32, ((cx + cell - 0.6) * 65536.0) as i32, ((cy + 0.6) * 65536.0) as i32, ((cy + cell - 0.6) * 65536.0) as i32];
    let how = Drop { du: ux * 65536.0, dv: vx * 65536.0, dz: zx, bounds, side, light: p.light, veil: p.veil, glare: if p.add < 0.5 { 0.0 } else { p.light[0].max(p.light[1]).max(p.light[2]) }, a: p.a, keep: 1.0 - p.add, soft: 1.0 / p.soft.max(1e-9) };
    let tex = &sheet.levels[lv];
    for y in iy0..iy1 {
        let yc = y as f32 + 0.5;
        let (mut l, mut r) = (f32::MAX, f32::MIN);
        for k in 0..4 {
            let (a, b) = (q[k], q[(k + 1) & 3]);
            if (a.y <= yc) != (b.y <= yc) { let x = a.x + (yc - a.y) * (b.x - a.x) / (b.y - a.y); l = l.min(x); r = r.max(x); }
        }
        let (x0, x1) = (((l - 0.5).ceil().max(t.x as f32) as i32), ((r - 0.5).ceil().min((t.x + t.w) as f32) as i32));
        if x0 >= x1 { continue; }
        let o = (y - t.y) as usize * PITCH + (x0 - t.x) as usize;
        let n = (x1 - x0) as usize;
        let (dx, dy) = (x0 as f32 + 0.5 - q[0].x, yc - q[0].y);
        let at = [(lo + dx * ux + dy * uy + cx) * 65536.0, (hi + dx * vx + dy * vy + cy) * 65536.0, q[0].z + dx * zx + dy * zy];
        unsafe { waft(&mut t.col[o..o + n + 3], &t.dep[o..o + n + 3], n, at, &how, tex); }
    }
}
struct Drop { du: f32, dv: f32, dz: f32, bounds: [i32; 4], side: usize, veil: bool, /** How bright a light is that hides by dazzling, 0 for what hides by being there. */ glare: f32, light: [f32; 3], a: f32, keep: f32, soft: f32 }
/// A light half as strong again as sunlit ground leaves half of what stands in it to be seen.
const DAZZLE: f32 = 0.9;
/// The film curve is nearly `HEAD * l / (l + KNEE)`. That can be turned round, so that the light behind a point of the picture
/// is known again. New light joins it there, and one division brings both back to the scale of the screen.
const HEAD: f32 = 1.08;
const KNEE: f32 = 0.47;
/// Display values are reckoned in parts of 256.
const FULL: f32 = 255.0 * 256.0;
/// Makes 1 of a full texel after it was mixed with its neighbours in steps of 1/64.
const TEXEL: f32 = 1.0 / (255.0 * 4096.0);
/// A point of the picture when a part `keep` of its own light stays and `more` joins it. The top byte is left empty.
pub fn kindle(old: u32, keep: f32, more: [f32; 3]) -> u32 {
    let one = |sh: u32, k: f32| {
        let d = (old >> sh & 255) as f32 * 256.0;
        let e = HEAD * FULL - d;
        let n = KNEE * keep * d + k * e;
        ((HEAD * FULL * n / (n + KNEE * e) + 128.0).min(65535.0) as u32) >> 8 << sh
    };
    one(16, more[0]) | one(8, more[1]) | one(0, more[2])
}
/// # Safety
/// Both rows must have `n + 3` elements and `bounds` must lie within the picture.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn waft(cr: &mut [u32], dr: &[f32], n: usize, at: [f32; 3], h: &Drop, tex: &[u64]) {
    use std::arch::x86_64::*;
    unsafe {
        let steps = _mm_set_ps(3.0, 2.0, 1.0, 0.0);
        let (mut u, mut v) = (_mm_cvtps_epi32(_mm_add_ps(_mm_set1_ps(at[0]), _mm_mul_ps(_mm_set1_ps(h.du), steps))), _mm_cvtps_epi32(_mm_add_ps(_mm_set1_ps(at[1]), _mm_mul_ps(_mm_set1_ps(h.dv), steps))));
        let (du, dv) = (_mm_set1_epi32((h.du * 4.0) as i32), _mm_set1_epi32((h.dv * 4.0) as i32));
        let (mut z, dz) = (_mm_add_ps(_mm_set1_ps(at[2]), _mm_mul_ps(_mm_set1_ps(h.dz), steps)), _mm_set1_ps(h.dz * 4.0));
        let [u0, u1, v0, v1] = h.bounds.map(|b| _mm_set1_epi32(b));
        let (m63, k64) = (_mm_set1_epi32(63), _mm_set1_epi32(64));
        let pitch = _mm_set1_epi32(h.side as i32);
        let (soft, nil, one, full) = (_mm_set1_ps(h.soft), _mm_setzero_ps(), _mm_set1_ps(1.0), _mm_set1_ps(255.0));
        let (light, a, keep, texel) = (h.light.map(|v| _mm_set1_ps(v)), _mm_set1_ps(h.a * TEXEL), _mm_set1_ps(h.keep), _mm_set1_ps(TEXEL));
        let (head, knee, low) = (_mm_set1_ps(HEAD * FULL), _mm_set1_ps(KNEE), _mm_set1_epi32(255));
        let (half, most) = (_mm_set1_ps(128.0), _mm_set1_ps(65535.0));
        let tp = tex.as_ptr();
        let mut i = 0;
        while i < n {
            let dp = dr.as_ptr().add(i);
            let depth = _mm_mul_ps(_mm_sub_ps(z, _mm_loadu_ps(dp)), soft);
            let mut near = _mm_cmpgt_ps(depth, nil);
            let left = n - i;
            if left < 4 { near = _mm_and_ps(near, _mm_castsi128_ps(_mm_cmpgt_epi32(_mm_set1_epi32(left as i32), _mm_set_epi32(3, 2, 1, 0)))); }
            if _mm_movemask_ps(near) != 0 {
                let (su, sv) = (_mm_min_epi32(_mm_max_epi32(u, u0), u1), _mm_min_epi32(_mm_max_epi32(v, v0), v1));
                let o = _mm_add_epi32(_mm_mullo_epi32(_mm_srli_epi32::<16>(sv), pitch), _mm_srli_epi32::<16>(su));
                let (p, q) = (_mm_cvtsi128_si64(o) as u64, _mm_extract_epi64::<1>(o) as u64);
                let two = |i: u64| _mm_castsi128_ps(_mm_unpacklo_epi64(_mm_loadl_epi64(tp.add((i & 0xffffffff) as usize) as *const _), _mm_loadl_epi64(tp.add((i >> 32) as usize) as *const _)));
                let (p, q) = (two(p), two(q));
                let (fx, fy) = (_mm_and_si128(_mm_srli_epi32::<10>(su), m63), _mm_and_si128(_mm_srli_epi32::<10>(sv), m63));
                let wx = _mm_or_si128(_mm_sub_epi32(k64, fx), _mm_slli_epi32::<8>(fx));
                let wx = _mm_or_si128(wx, _mm_slli_epi32::<16>(wx));
                let wy = _mm_or_si128(_mm_sub_epi32(k64, fy), _mm_slli_epi32::<16>(fy));
                let mix = |t: __m128| _mm_cvtepi32_ps(_mm_madd_epi16(_mm_maddubs_epi16(_mm_castps_si128(t), wx), wy));
                // Opacity, with the part that has sunk into solid things taken away. A strong light shows every step of it in
                // the dark, so nothing is rounded.
                let sunk = _mm_and_ps(_mm_min_ps(depth, one), near);
                let fa = _mm_mul_ps(_mm_mul_ps(mix(_mm_shuffle_ps::<0b10_00_10_00>(p, q)), sunk), a);
                let seen = _mm_cmpgt_ps(fa, nil);
                if _mm_movemask_ps(seen) != 0 {
                    let more = _mm_mul_ps(_mm_mul_ps(fa, mix(_mm_shuffle_ps::<0b11_01_11_01>(p, q))), texel);
                    let left = _mm_sub_ps(one, _mm_mul_ps(fa, keep));
                    let stay = _mm_mul_ps(left, knee);
                    let old = _mm_loadu_si128(cr.as_ptr().add(i) as *const _);
                    let join = |c: __m128i, k: __m128| {
                        let d = _mm_cvtepi32_ps(_mm_slli_epi32::<8>(_mm_and_si128(c, low)));
                        let e = _mm_sub_ps(head, d);
                        let n = _mm_add_ps(_mm_mul_ps(stay, d), _mm_mul_ps(_mm_mul_ps(more, k), e));
                        let v = _mm_div_ps(_mm_mul_ps(head, n), _mm_add_ps(n, _mm_mul_ps(knee, e)));
                        _mm_srli_epi32::<8>(_mm_cvttps_epi32(_mm_min_ps(_mm_add_ps(v, half), most)))
                    };
                    let new = _mm_or_si128(_mm_slli_epi32::<16>(join(_mm_srli_epi32::<16>(old), light[0])), _mm_or_si128(_mm_slli_epi32::<8>(join(_mm_srli_epi32::<8>(old), light[1])), join(old, light[2])));
                    // The top byte stays as it is, or gathers opacity.
                    let top = _mm_srli_epi32::<24>(old);
                    let top = if h.veil {
                        let (stay, hide) = if h.glare > 0.0 { let m = _mm_mul_ps(more, _mm_set1_ps(h.glare)); let k = _mm_div_ps(m, _mm_add_ps(m, _mm_set1_ps(DAZZLE))); (_mm_sub_ps(one, k), k) } else { (left, fa) };
                        _mm_min_epi32(_mm_cvttps_epi32(_mm_add_ps(_mm_mul_ps(_mm_cvtepi32_ps(top), stay), _mm_mul_ps(hide, full))), low)
                    } else { top };
                    _mm_storeu_si128(cr.as_mut_ptr().add(i) as *mut _, _mm_blendv_epi8(old, _mm_or_si128(new, _mm_slli_epi32::<24>(top)), _mm_castps_si128(seen)));
                }
            }
            u = _mm_add_epi32(u, du); v = _mm_add_epi32(v, dv); z = _mm_add_ps(z, dz);
            i += 4;
        }
    }
}
/// # Safety
/// None needed here; the signature follows the fast version.
#[cfg(not(target_arch = "x86_64"))]
unsafe fn waft(cr: &mut [u32], dr: &[f32], n: usize, at: [f32; 3], h: &Drop, tex: &[u64]) { waft_plain(cr, dr, n, at, h, tex); }
/// The same thing pixel by pixel: for other processors and for checking the fast version.
#[cfg(any(test, not(target_arch = "x86_64")))]
fn waft_plain(cr: &mut [u32], dr: &[f32], n: usize, at: [f32; 3], h: &Drop, tex: &[u64]) {
    // Places in the texture are whole numbers that advance by fours, exactly as in the fast version.
    let place = |a: f32, d: f32, i: usize| (a + d * (i % 4) as f32).round_ties_even() as i32 + (d * 4.0) as i32 * (i / 4) as i32;
    let mut z = at[2];
    for (i, (c, d)) in cr[..n].iter_mut().zip(dr).enumerate() {
        let depth = (z - d) * h.soft;
        if depth > 0.0 {
            let (su, sv) = (place(at[0], h.du, i).clamp(h.bounds[0], h.bounds[1]), place(at[1], h.dv, i).clamp(h.bounds[2], h.bounds[3]));
            let t = tex[(sv >> 16) as usize * h.side + (su >> 16) as usize].to_le_bytes().map(|b| b as i32);
            let (fx, fy) = (su >> 10 & 63, sv >> 10 & 63);
            let mix = |o: usize| ((t[o] * (64 - fx) + t[o + 1] * fx) * (64 - fy) + (t[o + 2] * (64 - fx) + t[o + 3] * fx) * fy) as f32 * TEXEL;
            let fa = mix(0) * depth.min(1.0) * h.a;
            if fa > 0.0 {
                let (more, left) = (fa * mix(4), 1.0 - fa * h.keep);
                let top = *c >> 24;
                let (stay, hide) = if h.glare > 0.0 { let m = more * h.glare; (1.0 - m / (m + DAZZLE), m / (m + DAZZLE)) } else { (left, fa) };
                let top = if h.veil { ((top as f32 * stay + hide * 255.0) as u32).min(255) } else { top };
                *c = top << 24 | kindle(*c, left, h.light.map(|k| more * k));
            }
        }
        z += h.dz;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn net(q: f32, slant: f32) -> (Vec<Knot>, usize, usize) {
        let (cols, rows) = ((TW as f32 / q) as usize + 3, (TH as f32 / q) as usize + 3);
        let k = (0..rows * cols).map(|i| { let (x, y) = ((i % cols) as f32 * q - q, (i / cols) as f32 * q - q); Knot { a: [x + y * slant, 0.01 + y * 1e-6, (x * 0.4 + 12.0) * 65536.0, (y * 0.9 + 8.0) * 65536.0], b: [GAIN, GAIN * 0.9, GAIN * 0.8, 0.02 * GAIN], y, ..Knot::default() } }).collect();
        (k, cols, rows)
    }
    fn paint(t: &mut Tile, k: &[Knot], cols: usize, rows: usize, f: &Turf) { for j in 0..rows - 1 { for i in 0..cols - 1 { let o = j * cols + i; ground(t, [&k[o], &k[o + 1], &k[o + cols + 1], &k[o + cols]], f); } } }
    /// Every pixel of the tile is covered exactly once, whatever the shape of the squares.
    #[test]
    fn no_gaps() {
        let sea = Sea::new();
        let tex = vec![0x64808080u32; LAND * LAND];
        for (q, s) in [(7.3, 0.0), (13.7, 0.31), (31.9, -0.7), (64.2, 0.13)] {
            let (mut k, cols, rows) = net(q, s);
            for (i, k) in k.iter_mut().enumerate() { k.a[0] += (i as f32 * 1.7).sin() * q * 0.3; k.y += (i as f32 * 2.3).cos() * q * 0.3; }
            let mut t = Tile::new();
            t.start(20, 10, 100, 60, 0);
            paint(&mut t, &k, cols, rows, &Turf { tex: &tex, mist: [0; 3], wave: None, far: [0.0, -1.0], shore: [0.0, -1.0], high: 0.0, sea: &sea });
            for y in 0..60 { for x in 0..100 { assert!(t.col[y * PITCH + x] != 0, "hole at {x} {y}, squares of {q}"); } }
        }
    }
    /// More light moves a picture along the film curve: what is dark follows it fully, snow stays white without burning out,
    /// and every channel goes its own way.
    #[test]
    fn bright_ground_bends_the_light() {
        let sea = Sea::new();
        let shown = |v: u32, gain: [f32; 3], lack: [f32; 3], all: f32| -> [f32; 3] {
            let tex = vec![0x64000000 | v * 0x010101; LAND * LAND];
            let (mut k, cols, rows) = net(23.0, 0.2);
            for k in &mut k { (k.b, k.c, k.off) = ([gain[0] * all * GAIN, gain[1] * all * GAIN, gain[2] * all * GAIN, 0.0], [lack[0] * all * GAIN, lack[1] * all * GAIN, lack[2] * all * GAIN, all * GAIN], 1.0); }
            let mut t = Tile::new();
            t.start(0, 0, 64, 40, 0);
            paint(&mut t, &k, cols, rows, &Turf { tex: &tex, mist: [0; 3], wave: None, far: [0.0, -1.0], shore: [0.0, -1.0], high: 0.0, sea: &sea });
            let c = t.col[17 * PITCH + 23];
            for y in 0..40 { for x in 0..64 { let d = t.col[y * PITCH + x]; assert!((0..3).all(|i| (d >> (i * 8) & 255).abs_diff(c >> (i * 8) & 255) <= 1), "uneven at {x} {y}"); } }
            std::array::from_fn(|i| (c >> (i * 8) & 255) as f32)
        };
        for (gain, lack, all) in [([1.2, 1.1, 1.0], [0.8, 0.9, 1.0], 1.0), ([1.9, 0.8, 1.3], [0.5, 1.3, 0.8], 0.93), ([5.0, 3.0, 0.4], [0.3, 0.4, 2.4], 0.8), ([0.5, 0.7, 0.9], [1.8, 1.4, 1.1], 0.6)] {
            for v in [0, 20, 60, 100, 140, 180, 220, 245, 255] {
                let got = shown(v, gain, lack, all);
                for i in 0..3 {
                    let (p, q) = (v as f32 * gain[i], 255.0 - (255.0 - v as f32) * lack[i]);
                    let want = (if gain[i] > 1.0 { p.min(q) } else { p.max(q) } * all).clamp(0.0, 255.0);
                    assert!((got[i] - want).abs() < 1.7, "{v} with {gain:?} in channel {i}: {} instead of {want}", got[i]);
                }
            }
        }
    }
    /// Four pixels at a time must give the same picture as one by one, also for grainy textures and short rows.
    #[test]
    fn particles_match_the_plain_version() {
        let mut rng = mundarium_sim::util::Rng::new(5);
        let full: Vec<[u8; 4]> = (0..noise::SHEET * noise::SHEET).map(|_| { let (l, a) = (rng.below(256) as u8, rng.below(256) as u8); [l, l, l, a] }).collect();
        let sheet = Sheet::new(&full);
        for round in 0..400 {
            let lv = round % 3;
            let (side, cell) = (noise::SHEET >> lv, (noise::CELL >> lv) as f32);
            let (cx, cy) = (rng.below(4) as f32 * cell - 0.5, rng.below(4) as f32 * cell - 0.5);
            let bounds = [cx + 0.6, cx + cell - 0.6, cy + 0.6, cy + cell - 0.6].map(|v| (v * 65536.0) as i32);
            let h = Drop { du: rng.range(-2.0, 2.0) * 65536.0, dv: rng.range(-2.0, 2.0) * 65536.0, dz: rng.range(-1e-5, 1e-5), bounds, side, veil: round % 2 == 0, glare: if round % 5 < 2 { rng.range(0.5, 9.0) } else { 0.0 }, light: std::array::from_fn(|_| rng.range(0.0, if round % 3 == 0 { 9.0 } else { 1.0 })), a: rng.f(), keep: rng.f(), soft: 1.0 / 0.004 };
            let n = 1 + rng.below(40);
            let at = [(cx + rng.f() * cell) * 65536.0, (cy + rng.f() * cell) * 65536.0, 0.02];
            let old: Vec<u32> = (0..n + 3).map(|_| (rng.below(1 << 24) | rng.below(256) << 24) as u32).collect();
            let deep: Vec<f32> = (0..n + 3).map(|_| rng.range(0.012, 0.022)).collect();
            let (mut fast, mut plain) = (old.clone(), old.clone());
            unsafe { waft(&mut fast, &deep, n, at, &h, &sheet.levels[lv]); }
            waft_plain(&mut plain, &deep, n, at, &h, &sheet.levels[lv]);
            assert_eq!(fast[n..], old[n..], "the row ends where it should");
            for i in 0..n { for c in 0..4 {
                let (f, p) = ((fast[i] >> (c * 8) & 255) as i32, (plain[i] >> (c * 8) & 255) as i32);
                assert!((f - p).abs() <= 1, "round {round}, pixel {i} of {n}, channel {c}: {f} instead of {p}");
            } }
        }
    }
    /// A flame looks as if its light had been added to that of the land before the film was exposed, on dark and on bright
    /// ground, and where it is so thin that nothing is left of it the ground stays as it was.
    #[test]
    fn flames_add_light_and_not_colour() {
        let full = vec![[255u8, 255, 255, 255]; noise::SHEET * noise::SHEET];
        let sheet = Sheet::new(&full);
        let show = |l: f32| super::super::art::tone(l) * 255.0;
        for ground in [0.0f32, 0.01, 0.06, 0.2, 0.6, 1.4] { for a in [0.0, 0.01, 0.04, 0.15, 0.5, 1.0] { for keep in [0.0, 0.5, 1.0] {
            let light = [5.2, 1.25, 0.12];
            let h = Drop { du: 0.0, dv: 0.0, dz: 0.0, bounds: [4 << 16, 9 << 16, 4 << 16, 9 << 16], side: noise::SHEET, veil: false, glare: 0.0, light, a, keep, soft: 1e9 };
            let old = show(ground) as u32;
            let mut c = [old << 16 | old << 8 | old; 7];
            unsafe { waft(&mut c, &[0.0; 7], 4, [5.0 * 65536.0, 5.0 * 65536.0, 1.0], &h, &sheet.levels[0]); }
            for (i, k) in light.into_iter().enumerate() {
                let (got, want) = ((c[2] >> (16 - 8 * i) & 255) as f32, show(ground * (1.0 - a * keep) + a * k));
                if a == 0.0 { assert_eq!(got as u32, old); } else { assert!((got - want).abs() < 13.0, "{got} instead of {want}: ground {ground}, opacity {a}, channel {i}"); }
            }
        } } }
    }
    /// Narrow triangles look the same whichever way they are filled.
    #[test]
    fn narrow_triangles_match_wide_ones() {
        let mut rng = mundarium_sim::util::Rng::new(11);
        let tex: Vec<u8> = (0..64 * 64).map(|_| 90 + rng.below(80) as u8).collect();
        let (mut points, mut odd) = (0, 0);
        for round in 0..6000 {
            let (mut a, mut b) = (Tile::new(), Tile::new());
            for t in [&mut a, &mut b] { t.start(30, 20, 60, 40, 0x102030); for (i, d) in t.dep.iter_mut().enumerate() { *d = if i % 7 == round % 7 { 0.0205 } else { 0.0 }; } }
            let (x, y, size) = (rng.range(24.0, 94.0), rng.range(14.0, 64.0), rng.range(1.0, 11.5));
            let p: [P; 3] = std::array::from_fn(|_| P { x: x + rng.f() * size, y: y + rng.f() * size, z: rng.range(0.0200, 0.0210) });
            let mark = (round as u32 % 3) * 129 << 24;
            if round % 4 == 0 {
                flat(&mut a, &p, 0x405060 | mark);
                let area = area(&p);
                let clip = [30, 20, 90, 60];
                if area.abs() >= 1e-6 && let Some(e) = Rows::new(&p, &clip) { flat_wide(&mut b, &p, 0x405060 | mark, &e, slope(&p, [p[0].z, p[1].z, p[2].z], 1.0 / area)); }
            } else {
                let c: [F4; 3] = std::array::from_fn(|_| F4::new(rng.range(20.0, 230.0), rng.range(20.0, 230.0), rng.range(20.0, 230.0), 0.0));
                let cloth = Cloth { tex: (round % 4 > 1).then_some((&tex[..], 64)), uv: std::array::from_fn(|_| [rng.range(-20.0, 90.0), rng.range(-20.0, 90.0)]), mark };
                shade(&mut a, &p, c, &cloth, true);
                shade(&mut b, &p, c, &cloth, false);
            }
            for y in 0..40 { for x in 0..60 {
                let o = y * PITCH + x;
                let (u, v) = (a.col[o], b.col[o]);
                points += (v != 0x102030) as usize;
                // Rounding may give a point on an edge or at the very same distance to either side, seldom.
                if (u == 0x102030) != (v == 0x102030) || u >> 24 != v >> 24 { odd += 1; continue; }
                let far = [0, 8, 16].map(|k| ((u >> k & 255) as i32 - (v >> k & 255) as i32).abs()).into_iter().max().unwrap();
                // A grain of the pattern may be missed by rounding as well.
                if far > 3 { odd += 1; }
            } }
            for (m, n) in a.marks.iter().zip(&b.marks) { assert!(n.0 > n.1 || m.0 <= n.0 && m.1 >= n.1, "round {round}: smoothing would miss something"); }
        }
        assert!(points > 10_000 && odd * 400 < points, "{odd} of {points} points differ");
    }
    /// How long small triangles take. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn speed_of_triangles() {
        let mut rng = mundarium_sim::util::Rng::new(3);
        let tex: Vec<u8> = (0..64 * 64).map(|_| 90 + rng.below(80) as u8).collect();
        for size in [3.0f32, 6.0, 11.0, 20.0] {
            let list: Vec<[P; 3]> = (0..4000).map(|_| loop {
                let (x, y) = (rng.range(0.0, 230.0), rng.range(0.0, 100.0));
                let p: [P; 3] = std::array::from_fn(|_| P { x: x + rng.f() * size, y: y + rng.f() * size * 1.4, z: rng.range(0.0200, 0.0210) });
                if area(&p) < -size * size * 0.3 { break p; }
            }).collect();
            let mut t = Tile::new();
            for (name, kind, quick) in [("flat", 0, true), ("shaded", 1, true), ("shaded, wide", 1, false), ("pattern", 2, true), ("pattern, wide", 2, false)] {
                let t0 = std::time::Instant::now();
                const N: usize = 60;
                for _ in 0..N {
                    t.start(0, 0, TW as i32, TH as i32, 0);
                    for (i, p) in list.iter().enumerate() {
                        let c: [F4; 3] = std::array::from_fn(|k| F4::all(60.0 + ((i + k) % 7) as f32 * 20.0));
                        if kind == 0 { flat(&mut t, p, 0x80405060); } else { shade(&mut t, p, c, &Cloth { tex: (kind == 2).then_some((&tex[..], 64)), uv: [[0.0, 3.0], [20.0, 3.0], [9.0, 30.0]], mark: 128 << 24 }, quick); }
                    }
                }
                println!("{size:>4} {name:<14} {:.0} ns", t0.elapsed().as_secs_f64() * 1e9 / (N * list.len()) as f64);
            }
        }
    }
    /// Other processors draw the same ground and the same water.
    #[test]
    fn ground_matches_the_plain_version() {
        let art = super::super::art::Art::new();
        let mut sea = Sea::new();
        (sea.lace, sea.sway, sea.roll, sea.drift, sea.white, sea.sky) = (art.lace.clone(), art.sway.clone(), 77, [900, 5000], [250, 246, 238], [190, 177, 164]);
        for (k, t) in sea.ripple.iter_mut().enumerate() { let n = RIPPLE >> k; for (i, v) in t.iter_mut().enumerate() { let (x, y) = ((i % n) as f32 / n as f32, (i / n) as f32 / n as f32); *v = (((x * 63.0).sin() + (y * 44.0 + x * 19.0).cos()) * 55.0) as i8; } }
        for c in 0..128 { sea.code[255 - c] = 50 | if c < 73 { (c as u32 + 1) << 16 } else { 0 }; }
        // Water of every depth beside land, in many shades.
        let tex: Vec<u32> = (0..LAND * LAND).map(|i| { let (x, y) = (i % LAND, i / LAND); (((x * 2) as u32) << 24) | ((60 + y) as u32) << 16 | ((70 + (x + y) / 2) as u32) << 8 | (90 + x) as u32 }).collect();
        let (mut all, mut sum, mut far, mut foam) = (0, 0, 0, 0);
        for (lv, bent) in [(0, false), (1, false), (2, false), (0, true), (1, true), (2, true)] {
            let f = Turf { tex: &tex, mist: [100, 90, 80], wave: Some(Wave::new([13.0, 57.0], 16.0, lv)), far: [2.0, 0.0], shore: [3.0, 0.0], high: 0.9, sea: &sea };
            for row in 0..60 {
                let n = 200;
                let z = 0.2 + row as f32 * 0.01;
                let at = [F4::new(0.0, z, 0.0, row as f32 * 2.0 * 65536.0), F4::new(GAIN * 0.8, GAIN * 0.85, GAIN * 0.9, GAIN * 0.1), F4::new(GAIN * 0.7, GAIN * 0.7, GAIN * 0.7, GAIN * 0.9)];
                let by = [F4::new(1.0, 0.0001, 0.63 * 65536.0, 0.05 * 65536.0), F4::new(300.0, 200.0, 100.0, 50.0), F4::all(100.0)];
                let mut out = [[0u32; 203]; 2];
                let mut deep = [[0.0f32; 203]; 2];
                unsafe {
                    if bent { turf::<true>(&mut out[0], &mut deep[0], n, at, by, &f); turf_::<true>(&mut out[1], &mut deep[1], n, at, by, &f); }
                    else { turf::<false>(&mut out[0], &mut deep[0], n, at, by, &f); turf_::<false>(&mut out[1], &mut deep[1], n, at, by, &f); }
                }
                for i in 0..n {
                    let (a, b) = (out[0][i], out[1][i]);
                    for s in [0, 8, 16] { let d = ((a >> s & 255) as i32 - (b >> s & 255) as i32).unsigned_abs() as usize; (all, sum, far) = (all + 1, sum + d, far + (d > 6) as usize); }
                    foam += (a & 255 > 170) as usize;
                }
            }
        }
        // Towards the end of a long row the places of the ripples part by a tenth of a texel, which shows at the rim of the foam.
        assert!(sum < all && far * 1000 < all, "off by {} on average, {far} of {all} by a lot", sum as f32 / all as f32);
        assert!(foam > 100, "no foam at all: {foam}");
    }
    /// A slope seen along its face is a sliver on the screen, thinner than a point. Its light must stay between that of its
    /// corners, however fast it changes across it.
    #[test]
    fn slivers_keep_to_the_light_of_their_corners() {
        let sea = Sea::new();
        let tex = vec![0x5a5a5a; LAND * LAND];
        let f = Turf { tex: &tex, mist: [0; 3], wave: None, far: [2.0, 0.0], shore: [2.0, 0.0], high: 1.3, sea: &sea };
        let mut rng = mundarium_sim::util::Rng::new(5);
        let mut t = Tile::new();
        let mut seen = 0;
        for round in 0..40_000 {
            // A long narrow square across the tile, with a corner of the picture at each end.
            let (x, y, turn) = (rng.range(20.0, 230.0), rng.range(10.0, 100.0), rng.range(0.0, std::f32::consts::TAU));
            let (along, thin) = (glam::Vec2::from_angle(turn) * rng.range(1.0, 16.0), glam::Vec2::from_angle(turn + std::f32::consts::FRAC_PI_2) * 0.02f32.powf(rng.f()) * 4.0);
            let bent = round % 2 == 0;
            let light: [f32; 4] = std::array::from_fn(|_| rng.range(0.25, 1.6));
            let k: [Knot; 4] = std::array::from_fn(|i| {
                let at = glam::vec2(x, y) + [glam::Vec2::ZERO, along, along + thin, thin][i];
                let by = light[i] * GAIN;
                Knot { a: [at.x, 0.02, 65536.0 * 40.0, 65536.0 * 40.0], b: [by, by, by, 0.0], c: [(1.7 - light[i]) * GAIN, (1.7 - light[i]) * GAIN, (1.7 - light[i]) * GAIN, GAIN], y: at.y, off: if bent { 1.0 } else { 0.0 } }
            });
            t.start(0, 0, TW as i32, TH as i32, 0);
            ground(&mut t, [&k[0], &k[1], &k[2], &k[3]], &f);
            let (lo, hi) = light.iter().fold((9.0f32, 0.0f32), |(l, h), v| (l.min(*v), h.max(*v)));
            // Bent, a point is never darker than the picture where there is more light, nor brighter where there is less.
            let (lo, hi) = ((90.0 * if bent { lo.min(1.0) } else { lo }) as i32 - 3, (90.0 * if bent { hi.max(1.0) } else { hi }) as i32 + 3);
            for y in 0..TH { for (c, d) in t.col[y * PITCH..][..TW].iter().zip(&t.dep[y * PITCH..]) { if *d > 0.0 {
                seen += 1;
                let v = (c & 255) as i32;
                assert!(v >= lo && v <= hi, "round {round}: {v} is not between {lo} and {hi}, light {light:?}, along {along}, across {thin}");
            } } }
        }
        assert!(seen > 100_000, "only {seen} points");
    }
    /// Where the light over a picture is almost the one it was lit in, the two lines that stand for the curve meet, and one of
    /// them may end just below black. Dark water must stay dark there, in every colour.
    #[test]
    fn dark_water_stays_dark_when_the_light_changes() {
        let mut sea = Sea::new();
        for c in 0..128 { sea.code[255 - c] = 50; }
        let mut rng = mundarium_sim::util::Rng::new(8);
        for turn in 0..4000 {
            // Light over the two ends of a row against the light in the picture, as `Land::weave` works it out for a knot.
            let mut end = || { let v0 = rng.range(0.004, 1.0); let near = rng.range(0.0, 1.0) < 0.7; let v1 = if near { (v0 * rng.range(0.94, 1.06)).min(1.0) } else { rng.range(0.0, 1.0f32).min(v0 * 7.0) }; let (p, q) = (v0 * (1.0 - v1), v1 * (1.0 - v0)); (v1 / v0, (p * 0.9 + q * 0.1) / (p * 0.1 + q * 0.9).max(1e-9)) };
            let ends: [[(f32, f32); 3]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| end()));
            let shade = turn as u32 % 24;
            let tex = vec![160 << 24 | shade * 0x010101; LAND * LAND];
            let f = Turf { tex: &tex, mist: [0; 3], wave: (turn % 2 == 0).then(|| Wave::new([0.0; 2], 8.0, 0)), far: [2.0, 0.0], shore: [2.0, 0.0], high: 1.3, sea: &sea };
            let all = GAIN * [1.0, 0.7, 0.3][turn % 3];
            let of = |k: usize, pale: bool| F4::new(if pale { ends[k][0].1 } else { ends[k][0].0 } * all, if pale { ends[k][1].1 } else { ends[k][1].0 } * all, if pale { ends[k][2].1 } else { ends[k][2].0 } * all, if pale { all } else { 0.0 });
            let n = 64;
            let step = F4::all(1.0 / n as f32);
            let mut out = [[0u32; 67]; 2];
            let mut deep = [[0.0f32; 67]; 2];
            let (at, by) = ([F4::new(0.0, 0.8, 0.0, 65536.0), of(0, false), of(0, true)], [F4::new(1.0, 0.0, 0.31 * 65536.0, 0.0), (of(1, false) - of(0, false)) * step, (of(1, true) - of(0, true)) * step]);
            unsafe { turf::<true>(&mut out[0], &mut deep[0], n, at, by, &f); turf_::<true>(&mut out[1], &mut deep[1], n, at, by, &f); }
            for i in 0..n { for (k, c) in [0, 8, 16].into_iter().enumerate() {
                // The fast version keeps one light for four points, so it may be a little ahead or behind.
                let a = out[0][i] >> c & 255;
                let (lo, hi) = out[1][i.saturating_sub(4)..(i + 5).min(n)].iter().map(|v| v >> c & 255).fold((255, 0), |(l, h), v| (l.min(v), h.max(v)));
                assert!(a + 8 > lo && a < hi + 8, "turn {turn}, point {i}, colour {k}: {a} instead of {lo} to {hi} on ground of {shade} between {:?} and {:?}", ends[0][k], ends[1][k]);
            } }
        }
    }
    /// Foam rolls along the shore and nowhere else, and waves are faint where there is hardly any light.
    #[test]
    fn waves_follow_depth_and_light() {
        let art = super::super::art::Art::new();
        let mut sea = Sea::new();
        (sea.lace, sea.sway) = (art.lace.clone(), art.sway.clone());
        let much = |c: usize| { let mut most = 0; for i in 0..4000 { most = most.max(sea.surf(c, i * 1777, i * 911)); } most };
        assert!(much(2) > 90 && much(20) > 90, "no surf: {} {}", much(2), much(20));
        assert_eq!((much(0), much(74)), (0, 0));
        for (i, v) in sea.ripple[0].iter_mut().enumerate() { *v = if i / 9 % 2 == 0 { 50 } else { -50 }; }
        for c in 0..128 { sea.code[255 - c] = 50; }
        let swing = |shade: u32| {
            let tex = vec![160 << 24 | shade * 0x010101; LAND * LAND];
            let f = Turf { tex: &tex, mist: [0; 3], wave: Some(Wave::new([0.0; 2], 8.0, 0)), far: [2.0, 0.0], shore: [2.0, 0.0], high: 1.3, sea: &sea };
            let (mut out, mut deep) = ([0u32; 203], [0.0f32; 203]);
            unsafe { turf::<false>(&mut out, &mut deep, 200, [F4::new(0.0, 0.8, 0.0, 65536.0), F4::new(GAIN, GAIN, GAIN, 0.0), F4::all(0.0)], [F4::new(1.0, 0.0, 0.31 * 65536.0, 0.0), F4::all(0.0), F4::all(0.0)], &f); }
            let g: Vec<i32> = out[..200].iter().map(|v| (v >> 8 & 255) as i32).collect();
            g.iter().max().unwrap() - g.iter().min().unwrap()
        };
        let (day, night) = (swing(120), swing(20));
        assert!(day >= 12 && night <= day / 3, "waves by day {day}, by night {night}");
    }
    /// How long a pixel of ground takes. Run with `--ignored --nocapture`.
    #[test]
    #[ignore]
    fn speed() {
        let mut sea = Sea::new();
        for t in &mut sea.ripple { for (i, v) in t.iter_mut().enumerate() { *v = (i * 37 % 101) as i8; } }
        for c in 0..128 { sea.code[255 - c] = 50 | if c < 73 { (c as u32 + 1) << 16 } else { 0 }; }
        for (name, alpha, wave, off) in [("land", 100u32, None, 0.0), ("land, light bent", 100, None, 1.0), ("land, ripples on", 100, Some(Wave::new([3.0, 5.0], 18.0, 0)), 0.0), ("water", 160, Some(Wave::new([3.0, 5.0], 18.0, 0)), 0.0), ("surf", 220, Some(Wave::new([3.0, 5.0], 18.0, 0)), 0.0)] {
            let tex: Vec<u32> = (0..LAND * LAND).map(|i| (i as u32).wrapping_mul(2654435761) & 0xffffff | alpha << 24).collect();
            for q in [8.0, 16.0, 32.0, 64.0] {
                let (mut k, cols, rows) = net(q, 0.1);
                for k in &mut k { (k.off, k.c) = (off, [GAIN * 0.95; 4]); }
                let mut t = Tile::new();
                let t0 = std::time::Instant::now();
                const N: usize = 400;
                for _ in 0..N { t.start(0, 0, TW as i32, TH as i32, 0); paint(&mut t, &k, cols, rows, &Turf { tex: &tex, mist: [100; 3], wave, far: [0.0, -1.0], shore: [0.0, -1.0], high: 0.0, sea: &sea }); }
                println!("{name}, squares of {q}: {:.2} ns per pixel", t0.elapsed().as_secs_f64() * 1e9 / (N * TW * TH) as f64);
            }
        }
        let mut t = Tile::new();
        let t0 = std::time::Instant::now();
        for _ in 0..400 { t.start(0, 0, TW as i32, TH as i32, 0); std::hint::black_box(&mut t); }
        println!("clearing: {:.2} ns per pixel", t0.elapsed().as_secs_f64() * 1e9 / (400 * TW * TH) as f64);
        let sheet = Sheet::new(&noise::sheet());
        for size in [8.0f32, 24.0, 60.0] {
            let q = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].map(|(x, y): (f32, f32)| P { x: 1.3 + x * size, y: 1.7 + y * size, z: 1.0 });
            let p = Puff { q, pic: noise::Pic::Smoke as usize, light: [0.4, 0.5, 0.6], a: 0.4, add: 0.0, soft: 0.01, veil: false };
            t.start(0, 0, TW as i32, TH as i32, 0x305030);
            let t0 = std::time::Instant::now();
            for _ in 0..4000 { puff(&mut t, &p, &sheet); }
            println!("a puff of {size}: {:.2} ns per pixel", t0.elapsed().as_secs_f64() * 1e9 / (4000.0 * (size * size) as f64));
        }
    }
}
