//! Draws the interface on the processor, over a finished picture.
use super::paint::{Atlas, Quad, kind};
use crate::pool::{Pool, Split};

/// Rows painted in one go.
pub const BAND: usize = 40;

/// The interface sorted into horizontal bands, each of which can be painted by any thread.
pub struct Bands<'a> { list: &'a [Quad], masks: &'a Atlas, images: &'a Atlas, bins: Vec<Vec<u32>>, w: usize, h: usize }
impl<'a> Bands<'a> {
    pub fn new(list: &'a [Quad], masks: &'a Atlas, images: &'a Atlas, w: usize, h: usize) -> Bands<'a> {
        let mut bins: Vec<Vec<u32>> = vec![vec![]; h.div_ceil(BAND)];
        for (i, q) in list.iter().enumerate() {
            let (y0, y1) = ((q.rect[1] - 1.0).max(q.clip[1]).max(0.0), (q.rect[3] + 1.0).min(q.clip[3]).min(h as f32));
            if y1 <= y0 { continue; }
            for b in &mut bins[y0 as usize / BAND..=((y1.ceil() as usize).max(1) - 1).min(h - 1) / BAND] { b.push(i as u32); }
        }
        Bands { list, masks, images, bins, w, h }
    }
    /// Paints one band; `rows` holds its pixels.
    pub fn band(&self, b: usize, rows: &mut [u32]) {
        let (w, h) = (self.w, self.h);
        let top = b * BAND;
        for &i in &self.bins[b] {
            let q = &self.list[i as usize];
            let y0 = (q.rect[1].floor() - 1.0).max(q.clip[1].round()).max((b * BAND) as f32) as usize;
            let y1 = (q.rect[3].ceil() + 1.0).min(q.clip[3].round()).min(((b + 1) * BAND) as f32).min(h as f32).max(0.0) as usize;
            let x0 = (q.rect[0].floor() - 1.0).max(q.clip[0].round()).max(0.0) as usize;
            let x1 = (q.rect[2].ceil() + 1.0).min(q.clip[2].round()).min(w as f32).max(0.0) as usize;
            if x0 >= x1 { continue; }
            for y in y0..y1 { line(q, self.masks, self.images, &mut rows[(y - top) * w + x0..(y - top) * w + x1], x0, y); }
        }
    }
}
pub fn paint(list: &[Quad], masks: &Atlas, images: &Atlas, out: &mut [u32], w: usize, h: usize, pool: &Pool) {
    if list.is_empty() || w == 0 || h == 0 { return; }
    let bands = Bands::new(list, masks, images, w, h);
    let rows = Split::new(out);
    // Every band belongs to one worker, so rows are never shared.
    pool.run(bands.bins.len(), |_, b| bands.band(b, unsafe { rows.range(b * BAND * w, (h - b * BAND).min(BAND) * w) }));
}

#[inline] fn mix(d: u32, c: u32, a: u32) -> u32 {
    let i = 256 - a;
    (((d & 0xff00ff) * i + (c & 0xff00ff) * a) >> 8 & 0xff00ff) | (((d & 0xff00) * i + (c & 0xff00) * a) >> 8 & 0xff00)
}
#[inline] fn dab(d: &mut u32, c: u32, a: f32, cover: f32) { let k = (a * cover * 256.0 + 0.5) as u32; if k > 0 { *d = mix(*d, c, k.min(256)); } }
/// One colour over a whole stretch.
fn span(row: &mut [u32], c: u32, a: f32) {
    let k = (a * 256.0 + 0.5) as u32;
    if k >= 255 { row.fill(c); return; }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let zero = _mm_setzero_si128();
        let col = _mm_mullo_epi16(_mm_unpacklo_epi8(_mm_set1_epi32(c as i32), zero), _mm_set1_epi16(k as i16));
        let keep = _mm_set1_epi16((256 - k) as i16);
        let mut it = row.chunks_exact_mut(4);
        for p in &mut it {
            let d = _mm_loadu_si128(p.as_ptr() as *const _);
            let lo = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(_mm_unpacklo_epi8(d, zero), keep), col));
            let hi = _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(_mm_unpackhi_epi8(d, zero), keep), col));
            _mm_storeu_si128(p.as_mut_ptr() as *mut _, _mm_packus_epi16(lo, hi));
        }
        for p in it.into_remainder() { *p = mix(*p, c, k); }
    }
    #[cfg(not(target_arch = "x86_64"))]
    for p in row { *p = mix(*p, c, k); }
}
/// One colour through a mask.
fn stencil(row: &mut [u32], mask: &[u8], c: u32, a: f32) {
    assert_eq!(row.len(), mask.len());
    #[cfg_attr(not(target_arch = "x86_64"), allow(unused_mut))]
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let zero = _mm_setzero_si128();
        let col = _mm_unpacklo_epi8(_mm_set1_epi32(c as i32), zero);
        let (solid, strength) = (a > 0.998, _mm_set1_epi16((a.clamp(0.0, 0.998) * 256.0) as i16));
        let full = _mm_set1_epi16(256);
        while i + 4 <= row.len() {
            let m = (mask.as_ptr().add(i) as *const i32).read_unaligned();
            if m != 0 {
                // From 0..255 to 0..256, times the strength of the colour.
                let k = _mm_unpacklo_epi8(_mm_cvtsi32_si128(m), zero);
                let k = _mm_add_epi16(k, _mm_srli_epi16::<7>(k));
                let k = if solid { k } else { _mm_srli_epi16::<8>(_mm_mullo_epi16(k, strength)) };
                let k = _mm_unpacklo_epi16(k, k);
                let (k0, k1) = (_mm_unpacklo_epi32(k, k), _mm_unpackhi_epi32(k, k));
                let d = _mm_loadu_si128(row.as_ptr().add(i) as *const _);
                let go = |d: __m128i, k: __m128i| _mm_srli_epi16::<8>(_mm_add_epi16(_mm_mullo_epi16(d, _mm_sub_epi16(full, k)), _mm_mullo_epi16(col, k)));
                _mm_storeu_si128(row.as_mut_ptr().add(i) as *mut _, _mm_packus_epi16(go(_mm_unpacklo_epi8(d, zero), k0), go(_mm_unpackhi_epi8(d, zero), k1)));
            }
            i += 4;
        }
    }
    for (p, m) in row.iter_mut().zip(mask).skip(i) { if *m > 0 { dab(p, c, a, *m as f32 / 255.0); } }
}
/// Distance to the edge of a rounded box, negative inside.
#[inline] fn boxed(x: f32, y: f32, r: &[f32; 4], rad: f32) -> f32 {
    let (hx, hy) = ((r[2] - r[0]) * 0.5, (r[3] - r[1]) * 0.5);
    let rad = rad.min(hx).min(hy);
    let (qx, qy) = ((x - (r[0] + r[2]) * 0.5).abs() - hx + rad, (y - (r[1] + r[3]) * 0.5).abs() - hy + rad);
    (qx.max(0.0) * qx.max(0.0) + qy.max(0.0) * qy.max(0.0)).sqrt() + qx.max(qy).min(0.0) - rad
}

fn line(q: &Quad, masks: &Atlas, images: &Atlas, row: &mut [u32], x0: usize, y: usize) {
    let r = &q.rect;
    let yc = y as f32 + 0.5;
    let t = ((yc - r[1]) / (r[3] - r[1]).max(1.0)).clamp(0.0, 1.0);
    let ch = |i: usize| q.col[i] as f32 + (q.col2[i] as f32 - q.col[i] as f32) * t;
    let c = (ch(0) as u32) << 16 | (ch(1) as u32) << 8 | ch(2) as u32;
    let a = ch(3) / 255.0;
    let n = row.len();
    let pos = |i: usize| (x0 + i) as f32 + 0.5;
    // Turns a horizontal stretch in pixels into indices of this row.
    let cut = |a: f32, b: f32| ((a - x0 as f32).floor().clamp(0.0, n as f32) as usize, (b - x0 as f32).ceil().clamp(0.0, n as f32) as usize);
    if q.kind == kind::FILL || q.kind == kind::SHADOW || q.kind == kind::LINE {
        let (rad, second) = (q.par[0], q.par[1]);
        let soft = if q.kind == kind::SHADOW { second } else { 0.0 };
        let b = if soft > 0.0 { [r[0] + soft, r[1] + soft, r[2] - soft, r[3] - soft] } else { *r };
        let edge = rad.max(if q.kind == kind::LINE { second } else { 0.0 }) + soft + 1.0;
        // Away from its ends a row has one value.
        let (l, e) = cut(b[0] + edge + 1.0, b[2] - edge - 1.0);
        let (l, e) = if e <= l { (n, n) } else { (l, e) };
        // A shadow is not needed below the box that lies on it.
        let hole = if q.kind == kind::SHADOW && yc > q.uv[1] && yc < q.uv[3] { cut(q.uv[0].ceil(), q.uv[2].floor()) } else { (n, n) };
        let cover = |i: usize| -> f32 {
            let d = boxed(pos(i), yc, &b, rad);
            if q.kind == kind::SHADOW { let k = (0.5 - d / (2.0 * soft)).clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) } else if q.kind == kind::LINE { (0.5 - ((d + second * 0.5).abs() - second * 0.5)).clamp(0.0, 1.0) } else { (0.5 - d).clamp(0.0, 1.0) }
        };
        for (from, to) in [(0, hole.0), (hole.1.max(hole.0), n)] {
            for i in from..to.min(l) { dab(&mut row[i], c, a, cover(i)); }
            let (u, v) = (from.max(l), to.min(e));
            if u < v { let k = cover((l + e) / 2); if k > 0.0 { span(&mut row[u..v], c, a * k); } }
            for i in from.max(e)..to { dab(&mut row[i], c, a, cover(i)); }
        }
    } else if q.kind == kind::MASK {
        let (i0, i1) = cut(r[0], r[2]);
        let v = (yc - r[1]).floor() + q.uv[1];
        if v < q.uv[1] || v >= q.uv[3] { return; }
        // Letters lie on whole pixels: column of the first pixel in the picture of the letter.
        let shift = (pos(0) - r[0]).floor() as isize;
        let i0 = i0.max((-shift).max(0) as usize);
        let i1 = i1.min(((q.uv[2] - q.uv[0]).ceil() as isize - shift).max(0) as usize);
        if i0 >= i1 { return; }
        let o = v as usize * masks.side + q.uv[0] as usize + (i0 as isize + shift) as usize;
        stencil(&mut row[i0..i1], &masks.px[o..o + i1 - i0], c, a);
    } else if q.kind == kind::IMAGE {
        let (i0, i1) = cut(r[0], r[2]);
        let (kx, ky) = ((q.uv[2] - q.uv[0]) / (r[2] - r[0]), (q.uv[3] - q.uv[1]) / (r[3] - r[1]));
        let v = ((yc - r[1]) * ky - 0.5).clamp(0.0, q.uv[3] - q.uv[1] - 1.001) + q.uv[1];
        let (v0, fv) = (v as usize, v.fract());
        let tint = [q.col[0] as f32 / 255.0, q.col[1] as f32 / 255.0, q.col[2] as f32 / 255.0];
        for (i, p) in row.iter_mut().enumerate().take(i1).skip(i0) {
            let u = ((pos(i) - r[0]) * kx - 0.5).clamp(0.0, q.uv[2] - q.uv[0] - 1.001) + q.uv[0];
            let (u0, fu) = (u as usize, u.fract());
            let at = |x: usize, y: usize, k: usize| images.px[(y * images.side + x) * 4 + k] as f32;
            let s: [f32; 4] = std::array::from_fn(|k| (at(u0, v0, k) * (1.0 - fu) + at(u0 + 1, v0, k) * fu) * (1.0 - fv) + (at(u0, v0 + 1, k) * (1.0 - fu) + at(u0 + 1, v0 + 1, k) * fu) * fv);
            let c = ((s[0] * tint[0]) as u32) << 16 | ((s[1] * tint[1]) as u32) << 8 | (s[2] * tint[2]) as u32;
            dab(p, c, a * s[3] / 255.0, (0.5 - boxed(pos(i), yc, r, q.par[0])).clamp(0.0, 1.0));
        }
    } else if q.kind == kind::STROKE {
        let ([ax, ay, bx, by], hw) = (q.uv, q.par[0]);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        let (i0, i1) = if dy.abs() > 0.01 { let m = ax + (yc - ay) / dy * dx; let s = (hw + 1.0) * len2.sqrt() / dy.abs(); cut((m - s).max(r[0]), (m + s).min(r[2])) } else { cut(r[0], r[2]) };
        // Along a stroke colours run from its start to its end.
        let along = q.col != q.col2;
        for (i, p) in row.iter_mut().enumerate().take(i1).skip(i0) {
            let (px, py) = (pos(i) - ax, yc - ay);
            let t = ((px * dx + py * dy) / len2).clamp(0.0, 1.0);
            let d = ((px - dx * t).powi(2) + (py - dy * t).powi(2)).sqrt();
            let cover = (hw - d + 0.5).clamp(0.0, 1.0).min(hw * 2.0);
            if cover <= 0.0 { continue; }
            let (c, a) = if along { let ch = |i: usize| q.col[i] as f32 + (q.col2[i] as f32 - q.col[i] as f32) * t; ((ch(0) as u32) << 16 | (ch(1) as u32) << 8 | ch(2) as u32, ch(3) / 255.0) } else { ((q.col[0] as u32) << 16 | (q.col[1] as u32) << 8 | q.col[2] as u32, q.col[3] as f32 / 255.0) };
            dab(p, c, a, cover);
        }
    } else if q.kind == kind::ARC {
        let (cx, cy, rad, hw) = (q.uv[0], q.uv[1], q.par[0], q.par[1]);
        let py = yc - cy;
        let half = |r: f32| (r * r - py * py).max(0.0).sqrt();
        let (o, inner) = (half(rad + hw + 1.0), half(rad - hw - 1.0));
        for (a0, a1) in [(cx - o, cx - inner), (cx + inner, cx + o)] {
            let (i0, i1) = cut(a0, a1);
            for (i, p) in row.iter_mut().enumerate().take(i1).skip(i0) {
                let px = pos(i) - cx;
                let d = ((px * px + py * py).sqrt() - rad).abs() - hw;
                let mut cover = (0.5 - d).clamp(0.0, 1.0);
                if cover <= 0.0 { continue; }
                if q.uv[3] < 1.0 {
                    // Turns from the start of the arc; both ends fade over one pixel.
                    let turn = (px.atan2(-py) / std::f32::consts::TAU - q.uv[2]).rem_euclid(1.0);
                    let per = rad * std::f32::consts::TAU;
                    let e = if turn <= q.uv[3] { (turn.min(q.uv[3] - turn)) * per } else { -((turn - q.uv[3]).min(1.0 - turn)) * per };
                    cover *= (e + 0.5).clamp(0.0, 1.0);
                }
                dab(p, c, a, cover);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The quick way through a mask gives the same colours as the plain one.
    #[test]
    fn letters() {
        let mask: Vec<u8> = (0..259u32).map(|i| if i % 9 < 4 { 0 } else { (i * 37 % 256) as u8 }).chain([255, 255, 255, 255, 1, 254, 128, 127]).collect();
        for a in [0.0, 0.2, 0.73, 1.0] {
            let back: Vec<u32> = (0..mask.len() as u32).map(|i| i.wrapping_mul(0x9e3779b9) >> 8).collect();
            let mut quick = back.clone();
            stencil(&mut quick, &mask, 0xf0c832, a);
            for (i, p) in quick.iter().enumerate() {
                let mut plain = back[i];
                dab(&mut plain, 0xf0c832, a, mask[i] as f32 / 255.0);
                for s in [0, 8, 16] { assert!(((p >> s & 255) as i32 - (plain >> s & 255) as i32).abs() <= 3, "{i} {a}: {p:06x} {plain:06x}"); }
            }
        }
    }
    /// Shadows leave out what the box above them hides, and rims are drawn on all four sides.
    #[test]
    fn boxes() {
        let quad = |kind: f32, rect: [f32; 4], par: [f32; 2], uv: [f32; 4]| Quad { rect, uv, col: [255, 0, 0, 255], col2: [255, 0, 0, 255], par, kind, pad: 0.0, clip: [0.0, 0.0, 200.0, 100.0] };
        let atlas = Atlas::new(16, 1);
        let pool = Pool::new(2);
        let mut out = vec![0u32; 200 * 100];
        paint(&[quad(kind::SHADOW, [10.0, 10.0, 190.0, 90.0], [4.0, 20.0], [40.0, 40.0, 160.0, 60.0])], &atlas, &atlas, &mut out, 200, 100, &pool);
        let at = |o: &[u32], x: usize, y: usize| o[y * 200 + x] >> 16;
        assert!(at(&out, 100, 50) == 0 && at(&out, 100, 33) > 100 && at(&out, 33, 50) > 60 && at(&out, 166, 50) > 60 && at(&out, 100, 66) > 100 && at(&out, 11, 11) < 5);
        let mut out = vec![0u32; 200 * 100];
        paint(&[quad(kind::LINE, [20.0, 20.0, 180.0, 80.0], [6.0, 2.0], [0.0; 4])], &atlas, &atlas, &mut out, 200, 100, &pool);
        assert!(at(&out, 100, 20) == 255 && at(&out, 100, 79) == 255 && at(&out, 20, 50) == 255 && at(&out, 179, 50) == 255 && at(&out, 100, 50) == 0 && at(&out, 100, 23) == 0 && at(&out, 20, 20) < 60);
    }
}
