//! Draws the interface on the processor, over a finished picture.
use super::paint::{Atlas, Quad, kind};
use crate::pool::{Pool, Split};

/// Rows painted in one go.
pub const BAND: usize = 40;

/// Parts of the interface that have not changed for a while, kept painted. Most of it stays the same for many pictures.
#[derive(Default)]
pub struct Layers { bands: Vec<Layer>, size: (usize, usize), round: (u32, u32) }
#[derive(Default)]
struct Layer { /** What lay on the band in the last picture. */ last: Vec<Quad>, /** The lowest quads, and the topmost ones. */ low: Coat, top: Coat }
impl Layer {
    /// Compares the band with the last picture; tells which coats have to be painted.
    fn check(&mut self, b: usize, now: &[Quad]) -> (bool, bool) {
        let n = now.len();
        let top = now.iter().rev().zip(self.last.iter().rev()).take_while(|(a, b)| a == b).count();
        let low = if top == n && self.last.len() == n { n } else { now.iter().zip(&self.last).take_while(|(a, b)| a == b).count() };
        if top < n || self.last.len() != n { self.last.clear(); self.last.extend_from_slice(now); }
        // Not all bands at once.
        let calm = 8 + b % 8;
        let new = self.top.check(top, calm);
        // What the upper coat holds is not needed in the lower one.
        (self.low.check(low.min(n - self.top.have), calm), new)
    }
}
/// Quads lying one upon the other that have not changed for a while.
#[derive(Default)]
struct Coat {
    /// How many of them are painted here.
    have: usize,
    /// How many have stayed the same over the last `age` pictures.
    same: usize, age: usize,
    /// Colours over black; the top byte tells how much of the background shines through.
    px: Vec<u32>,
    /// Row, first point and number of points of every stretch, and whether it hides everything.
    runs: Vec<(u32, u32, u32, bool)>,
}
impl Coat {
    /// `same` quads are as they were in the last picture. Tells whether to paint the coat because nothing has changed for
    /// `calm` pictures.
    fn check(&mut self, same: usize, calm: usize) -> bool {
        if same < self.have { self.have = 0; self.age = 0; }
        self.same = if self.age == 0 { same } else { self.same.min(same) };
        self.age += 1;
        if self.age < calm { return false; }
        self.age = 0;
        if self.same <= self.have { return false; }
        self.have = self.same;
        true
    }
    /// Takes over what was painted once on black and once on white.
    fn fill(&mut self, dark: &[u32], light: &[u32], w: usize) {
        self.px.clear(); self.runs.clear();
        for (y, (d, l)) in dark.chunks_exact(w).zip(light.chunks_exact(w)).enumerate() {
            let mut x = 0;
            while x < w {
                if d[x] == 0 && l[x] & 0xffffff == 0xffffff { x += 1; continue; }
                let from = x;
                // A stretch goes on over small holes, and a solid one ends where it can be seen through.
                let solid = d[x..].iter().zip(&l[x..]).take(24).filter(|(a, b)| a == b).count() == 24;
                let mut end = x + 1;
                while x < w {
                    let (void, full) = (d[x] == 0 && l[x] & 0xffffff == 0xffffff, d[x] == l[x]);
                    if solid && !full || !solid && void && x - end >= 8 || !solid && full && d[x..].iter().zip(&l[x..]).take(24).filter(|(a, b)| a == b).count() == 24 { break; }
                    x += 1;
                    if !void { end = x; }
                }
                self.runs.push((y as u32, from as u32, (end - from) as u32, solid));
                self.px.extend(d[from..end].iter().zip(&l[from..end]).map(|(d, l)| d & 0xffffff | ((l >> 8 & 255).saturating_sub(d >> 8 & 255)) << 24));
            }
        }
    }
    fn lay(&self, rows: &mut [u32], w: usize) {
        if self.have == 0 { return; }
        let mut o = 0;
        for &(y, x, n, solid) in &self.runs {
            let (n, at) = (n as usize, y as usize * w + x as usize);
            let (to, px) = (&mut rows[at..at + n], &self.px[o..o + n]);
            if solid { to.copy_from_slice(px); } else { glaze(to, px); }
            o += n;
        }
    }
}
/// Lays colours that are partly transparent over others: the top byte tells how much of what lies below stays.
fn glaze(row: &mut [u32], px: &[u32]) {
    let n = row.len().min(px.len());
    #[cfg_attr(not(target_arch = "x86_64"), allow(unused_mut))]
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let (zero, half, rgb) = (_mm_setzero_si128(), _mm_set1_epi16(128), _mm_set1_epi32(0xffffff));
        while i + 4 <= n {
            let (d, p) = (_mm_loadu_si128(row.as_ptr().add(i) as *const _), _mm_loadu_si128(px.as_ptr().add(i) as *const _));
            let go = |d: __m128i, p: __m128i| { let v = _mm_add_epi16(_mm_mullo_epi16(d, _mm_shufflehi_epi16::<0xff>(_mm_shufflelo_epi16::<0xff>(p))), half); _mm_srli_epi16::<8>(_mm_add_epi16(v, _mm_srli_epi16::<8>(v))) };
            let v = _mm_packus_epi16(go(_mm_unpacklo_epi8(d, zero), _mm_unpacklo_epi8(p, zero)), go(_mm_unpackhi_epi8(d, zero), _mm_unpackhi_epi8(p, zero)));
            _mm_storeu_si128(row.as_mut_ptr().add(i) as *mut _, _mm_and_si128(_mm_adds_epu8(v, p), rgb));
            i += 4;
        }
    }
    for (d, p) in row[i..n].iter_mut().zip(&px[i..n]) {
        let k = p >> 24;
        let ch = |s: u32| { let v = (*d >> s & 255) * k + 128; ((v + (v >> 8) >> 8) + (p >> s & 255)).min(255) << s };
        *d = ch(16) | ch(8) | ch(0);
    }
}

/// The interface sorted into horizontal bands, each of which can be painted by any thread.
pub struct Bands<'a> { list: &'a [Quad], masks: &'a Atlas, images: &'a Atlas, bins: Vec<Vec<u32>>, w: usize, h: usize, layers: Option<Split<Layer>> }
impl<'a> Bands<'a> {
    /// With `layers` from the picture before, only what has changed is painted anew.
    pub fn new(list: &'a [Quad], masks: &'a Atlas, images: &'a Atlas, w: usize, h: usize, layers: Option<&'a mut Layers>) -> Bands<'a> {
        let mut bins: Vec<Vec<u32>> = vec![vec![]; h.div_ceil(BAND)];
        for (i, q) in list.iter().enumerate() {
            let (y0, y1) = ((q.rect[1] - 1.0).max(q.clip[1]).max(0.0), (q.rect[3] + 1.0).min(q.clip[3]).min(h as f32));
            if y1 <= y0 { continue; }
            for b in &mut bins[y0 as usize / BAND..=((y1.ceil() as usize).max(1) - 1).min(h - 1) / BAND] { b.push(i as u32); }
        }
        let layers = layers.map(|l| {
            // Letters thrown away may have made room for others, so nothing is known about the old ones.
            if l.size != (w, h) || l.round != (masks.round, images.round) { l.bands.clear(); l.size = (w, h); l.round = (masks.round, images.round); }
            l.bands.resize_with(bins.len(), Layer::default);
            Split::new(&mut l.bands)
        });
        Bands { list, masks, images, bins, w, h, layers }
    }
    /// Paints one band; `rows` holds its pixels. Every band may be asked for once.
    pub fn band(&self, b: usize, rows: &mut [u32]) {
        thread_local! { static ROOM: std::cell::RefCell<(Vec<Quad>, Vec<u32>, Vec<u32>)> = const { std::cell::RefCell::new((vec![], vec![], vec![])) }; }
        let bin = &self.bins[b];
        let Some(layers) = &self.layers else { return self.quads(b, bin, rows) };
        ROOM.with_borrow_mut(|(now, dark, light)| {
            now.clear(); now.extend(bin.iter().map(|i| self.list[*i as usize]));
            let layer = unsafe { layers.at(b) };
            let new = layer.check(b, now);
            let (below, above) = (layer.low.have, bin.len() - layer.top.have);
            for (coat, new, part) in [(&mut layer.low, new.0, &bin[..below]), (&mut layer.top, new.1, &bin[above..])] {
                if !new { continue; }
                for (p, c) in [(&mut *dark, 0), (&mut *light, 0xffffff)] { p.clear(); p.resize(rows.len(), c); self.quads(b, part, p); }
                coat.fill(dark, light, self.w);
            }
            layer.low.lay(rows, self.w);
            self.quads(b, &bin[below..above], rows);
            layer.top.lay(rows, self.w);
        });
    }
    fn quads(&self, b: usize, which: &[u32], rows: &mut [u32]) {
        let (w, h) = (self.w, self.h);
        let top = b * BAND;
        for &i in which {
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
impl Bands<'_> {
    /// Paints all bands over a finished picture.
    pub fn all(&self, out: &mut [u32], pool: &Pool) {
        if self.list.is_empty() || self.w == 0 || self.h == 0 { return; }
        let rows = Split::new(out);
        // Every band belongs to one worker, so rows are never shared.
        pool.run(self.bins.len(), |_, b| self.band(b, unsafe { rows.range(b * BAND * self.w, (self.h - b * BAND).min(BAND) * self.w) }));
    }
}
pub fn paint(list: &[Quad], masks: &Atlas, images: &Atlas, out: &mut [u32], w: usize, h: usize, pool: &Pool) { Bands::new(list, masks, images, w, h, None).all(out, pool); }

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
    /// What has been kept looks like what is painted anew, and changes are seen at once.
    #[test]
    fn layers_keep_the_picture() {
        let quad = |kind: f32, rect: [f32; 4], col: [u8; 4], par: [f32; 2], uv: [f32; 4]| Quad { rect, uv, col, col2: [col[0] / 2, col[1], col[2], col[3]], par, kind, pad: 0.0, clip: [0.0, 0.0, 200.0, 130.0] };
        let mut atlas = Atlas::new(16, 1);
        for (i, p) in atlas.px.iter_mut().enumerate() { *p = (i * 53 % 256) as u8; }
        let mut list = vec![quad(kind::FILL, [3.0, 5.0, 60.0, 90.0], [30, 160, 90, 130], [6.0, 0.0], [0.0; 4]), quad(kind::SHADOW, [20.0, 10.0, 190.0, 120.0], [0, 0, 0, 120], [4.0, 20.0], [0.0; 4]), quad(kind::FILL, [40.0, 30.0, 170.0, 100.0], [20, 22, 28, 255], [8.0, 0.0], [0.0; 4]), quad(kind::FILL, [60.0, 40.0, 120.0, 90.0], [220, 180, 60, 90], [3.0, 0.0], [0.0; 4]), quad(kind::MASK, [70.0, 50.0, 84.0, 64.0], [250, 250, 240, 255], [0.0; 2], [1.0, 1.0, 15.0, 15.0]), quad(kind::ARC, [150.0, 20.0, 190.0, 60.0], [250, 200, 90, 230], [14.0, 2.0], [170.0, 40.0, 0.1, 0.6])];
        let pool = Pool::new(2);
        let mut layers = Layers::default();
        let mut kept = 0;
        for turn in 0..80u32 {
            // A box in the middle moves all the time, or the lowest one, and the arc on top now and then.
            if turn < 60 { list[3].rect[0] = 60.0 + (turn % 7) as f32; } else { list[0].rect[0] = 3.0 + (turn % 7) as f32; }
            if turn == 40 { list[5].uv[3] = 0.8; }
            let back: Vec<u32> = (0..200 * 130u32).map(|i| (i + turn).wrapping_mul(0x9e3779b9) >> 8).collect();
            let (mut a, mut b) = (back.clone(), back);
            paint(&list, &atlas, &atlas, &mut a, 200, 130, &pool);
            Bands::new(&list, &atlas, &atlas, 200, 130, Some(&mut layers)).all(&mut b, &pool);
            for (i, (a, b)) in a.iter().zip(&b).enumerate() { for s in [0, 8, 16] { assert!(((a >> s & 255) as i32 - (b >> s & 255) as i32).abs() <= 5, "{turn} {} {}: {a:06x} {b:06x}", i % 200, i / 200); } }
            kept += layers.bands.iter().map(|l| l.low.have + l.top.have).sum::<usize>();
        }
        assert!(kept > 600, "{kept}");
    }
    /// A name plate that leaves a part of the screen is gone from there, even if everything that lay above it stays the same.
    #[test]
    fn nothing_stays_behind() {
        let quad = |x: f32, y: f32, col: [u8; 4]| Quad { rect: [x, y, x + 30.0, y + 20.0], uv: [0.0; 4], col, col2: col, par: [3.0, 0.0], kind: kind::FILL, pad: 0.0, clip: [0.0, 0.0, 200.0, 130.0] };
        let atlas = Atlas::new(16, 1);
        let all = [quad(10.0, 8.0, [200, 40, 40, 255]), quad(60.0, 10.0, [40, 200, 40, 200]), quad(100.0, 12.0, [40, 40, 200, 255]), quad(140.0, 6.0, [200, 200, 40, 180]), quad(30.0, 14.0, [90, 200, 200, 160])];
        let pool = Pool::new(1);
        // Every choice of them for a while, then another one: some go, some come, some stay. Until then the topmost one moves, so
        // that only what lies below it is kept.
        for (a, b) in (0..32u32).flat_map(|a| (0..32u32).map(move |b| (a, b))) {
            let mut layers = Layers::default();
            for turn in 0..44 {
                let which = if turn < 21 { a } else { b };
                let list: Vec<Quad> = (0..5).filter(|i| which >> i & 1 != 0).map(|i| all[i]).collect();
                let list: Vec<Quad> = list.into_iter().map(|mut q| { if q.rect[1] == 14.0 { let d = (turn.min(20) % 3) as f32; q.rect[0] += d; q.rect[2] += d; } q }).collect();
                let (mut plain, mut kept) = (vec![0x506070u32; 200 * 130], vec![0x506070u32; 200 * 130]);
                paint(&list, &atlas, &atlas, &mut plain, 200, 130, &pool);
                Bands::new(&list, &atlas, &atlas, 200, 130, Some(&mut layers)).all(&mut kept, &pool);
                let off = plain.iter().zip(&kept).position(|(a, b)| [0, 8, 16].iter().any(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs() > 5));
                assert!(off.is_none(), "{a:05b} then {b:05b}, picture {turn}: wrong at {}, {}", off.unwrap() % 200, off.unwrap() / 200);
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
