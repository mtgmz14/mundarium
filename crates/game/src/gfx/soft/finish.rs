//! Last touches on every tile: smooth edges, and off to the picture that goes to the window.
use super::art::blend;
pub use crate::ui::soft::BAND;
use super::loom::{Line, Under};
use super::raster::*;
use crate::pool::Split;
use mundarium_sim::util::smooth;

/// Darker corners, as in the other renderer. Everything that is lit takes this into account by itself.
#[inline(always)]
pub fn corner(x: f32, y: f32) -> f32 {
    let (x, y) = (x - 0.5, (y - 0.5) * 0.85);
    // The other renderer darkens light; this is the same step seen through the film curve, (1 - t) to the power of 0.52.
    let t = 0.42 * smooth(0.18, 0.62, (x * x + y * y) * 1.6);
    1.0 - t * (0.52 + t * (0.1248 + t * (0.0616 + t * 0.048)))
}
/// `exp(-x)` for positive numbers, good enough for mist.
#[inline(always)]
pub fn fade(x: f32) -> f32 { let mut v = (1.0 - x * (1.0 / 256.0)).max(0.0); for _ in 0..8 { v *= v; } v }

/// Copies the inner part of a tile to the frame.
pub fn done(t: &Tile, cx: usize, cy: usize, cw: usize, ch: usize, width: usize, edges: bool, frame: &Split<u32>) {
    for y in 0..ch {
        let src = (y + 2) * PITCH + 2;
        let out = unsafe { frame.range((cy + y) * width + cx, cw) };
        copy(out, &t.col[src..src + cw]);
        if !edges { continue; }
        // Only triangles of things need smoothing; the tile knows how far they reach in every row.
        let (mut a, mut b) = (u16::MAX, 0);
        for k in &t.marks[y + 1..y + 4] { a = a.min(k.0); b = b.max(k.1); }
        if a > b { continue; }
        let (mut x, end) = ((a as usize).saturating_sub(3) & !3, (b as usize + 2).min(cw));
        while x < end {
            let mut e = rough(&t.col, src + x);
            if cw - x < 4 { e &= (1 << (cw - x)) - 1; }
            while e != 0 { let i = x + e.trailing_zeros() as usize; e &= e - 1; out[i] = ease(&t.col, src + i); }
            x += 4;
        }
    }
}

/// Copies a coarse tile, which has no rim, together with its distances.
#[allow(clippy::too_many_arguments)]
pub fn keep(t: &Tile, cx: usize, cy: usize, cw: usize, ch: usize, width: usize, frame: &Split<u32>, deep: &Split<f32>) {
    for y in 0..ch {
        let src = y * PITCH;
        let o = (cy + y) * width + cx;
        unsafe { frame.range(o, cw) }.copy_from_slice(&t.col[src..src + cw]);
        unsafe { deep.range(o, cw) }.copy_from_slice(&t.dep[src..src + cw]);
    }
}
/// The parts of a piece of a band that matter: squares of 16 × 8 points, one bit for each.
#[derive(Default)]
pub struct Patches([u32; BAND / 8]);
impl Patches {
    /// Marks everything between two corners, given in points from the corner of the piece, with some room around them.
    #[inline]
    pub fn touch(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let (a, b) = ((x0 as i32 - 3) >> 4, (x1 as i32 + 4) >> 4);
        let (c, d) = ((y0 as i32 - 3) >> 3, (y1 as i32 + 4) >> 3);
        if b < 0 || a > 15 { return; }
        let m = (0xffffu32 >> (15 - b.min(15))) & (0xffffu32 << a.max(0));
        for r in c.max(0)..=d.min(BAND as i32 / 8 - 1) { self.0[r as usize] |= m; }
    }
    /// Marked stretches of a row, in points; the row may lie a little outside.
    fn row(&self, y: i32) -> u32 { self.0[(y >> 3).clamp(0, BAND as i32 / 8 - 1) as usize] }
    fn runs(mut m: u32, mut f: impl FnMut(i32, i32)) { while m != 0 { let a = m.trailing_zeros(); let n = (m >> a).trailing_ones(); f((a * 16) as i32, ((a + n) * 16) as i32); m &= !(((1u32 << n) - 1) << a); } }
}
/// Turns the marked parts of a piece of a woven band into a tile on which living things can be put. Tells whether something
/// floats above it.
pub fn lay_out(t: &mut Tile, rows: &[u32], w: usize, (cx, cy): (usize, usize), cw: usize, u: &Under, p: &Patches) -> bool {
    let n = rows.len() / w;
    (t.x, t.y, t.w, t.h) = (cx as i32 - 2, cy as i32 - 2, cw as i32 + 4, n as i32 + 4);
    t.marks.fill((u16::MAX, 0));
    let mut buf = Line::default();
    let mut hidden = false;
    for y in -2..n as i32 + 2 {
        let row = &rows[y.clamp(0, n as i32 - 1) as usize * w..][..w];
        Patches::runs(p.row(y - 2) | p.row(y + 2), |a, b| {
            let (a, b) = (a - 2, (b + 2).min(cw as i32 + 2));
            if a >= b { return; }
            let o = ((y + 2) as usize * PITCH) + (a + 2) as usize;
            let (from, to) = ((cx as i32 + a).max(0), (cx as i32 + b).min(w as i32));
            let col = &mut t.col[o..o + (b - a) as usize];
            // Beyond the window the picture goes on as it ends.
            let lead = (from - cx as i32 - a) as usize;
            col[..lead].fill(row[0]);
            col[lead..lead + (to - from) as usize].copy_from_slice(&row[from as usize..to as usize]);
            col[lead + (to - from) as usize..].fill(row[w - 1]);
            let (deep, veil) = u.line(cx as i32 + a, cy as i32 + y, (b - a) as usize, &mut buf);
            hidden |= veil.is_some();
            t.dep[o..o + (b - a) as usize].copy_from_slice(deep);
        });
    }
    hidden
}
/// Brings such a tile back, with smooth edges around things and behind whatever floats above them.
#[allow(clippy::too_many_arguments)]
pub fn take_in(t: &Tile, rows: &mut [u32], w: usize, (cx, cy): (usize, usize), cw: usize, edges: bool, veil: Option<&Under>, p: &Patches) {
    let n = rows.len() / w;
    let mut buf = Line::default();
    for y in 0..n {
        let src = (y + 2) * PITCH + 2;
        let out = &mut rows[y * w + cx..y * w + cx + cw];
        // Things reach from here to there in this row and its neighbours.
        let (mut l, mut r) = (u16::MAX, 0);
        for k in &t.marks[y + 1..y + 4] { l = l.min(k.0); r = r.max(k.1); }
        Patches::runs(p.row(y as i32), |a, b| {
            let (a, b) = (a as usize, (b as usize).min(cw));
            if a >= b { return; }
            if let Some(u) = veil && let (_, Some(v)) = u.line((cx + a) as i32, (cy + y) as i32, b - a, &mut buf) {
                for ((o, s), v) in out[a..b].iter_mut().zip(&t.col[src + a..src + b]).zip(v) { let c = s & 0xffffff; if c != *o { *o = over(c, *o, *v as u32 + (*v >> 7) as u32); } }
                return;
            }
            for (o, s) in out[a..b].iter_mut().zip(&t.col[src + a..src + b]) { *o = s & 0xffffff; }
            if !edges || l > r { return; }
            let (mut x, end) = ((l as usize).saturating_sub(3).max(a) & !3, (r as usize + 2).min(b));
            while x < end {
                let mut e = rough(&t.col, src + x);
                if end - x < 4 { e &= (1 << (end - x)) - 1; }
                while e != 0 { let i = x + e.trailing_zeros() as usize; e &= e - 1; out[i] = ease(&t.col, src + i); }
                x += 4;
            }
        });
    }
}
/// `b` laid over `a` with a strength of up to 256.
fn over(a: u32, b: u32, k: u32) -> u32 { (((a & 0xff00ff) * (256 - k) + (b & 0xff00ff) * k) >> 8 & 0xff00ff) | (((a & 0xff00) * (256 - k) + (b & 0xff00) * k) >> 8 & 0xff00) }

#[cfg(target_arch = "x86_64")]
pub(super) fn copy(out: &mut [u32], src: &[u32]) {
    use std::arch::x86_64::*;
    let n = out.len().min(src.len());
    // The picture will not be read again soon, so it goes past the cache.
    let head = ((16 - (out.as_ptr() as usize & 15)) / 4 % 4).min(n);
    for i in 0..head { out[i] = src[i] & 0xffffff; }
    let m = head + (n - head & !3);
    unsafe { for i in (head..m).step_by(4) { _mm_stream_si128(out.as_mut_ptr().add(i) as *mut _, _mm_and_si128(_mm_loadu_si128(src.as_ptr().add(i) as *const _), _mm_set1_epi32(0xffffff))); } }
    for i in m..n { out[i] = src[i] & 0xffffff; }
}
#[cfg(not(target_arch = "x86_64"))]
pub(super) fn copy(out: &mut [u32], src: &[u32]) { for (o, s) in out.iter_mut().zip(src) { *o = s & 0xffffff; } }

/// Which of four pixels in a row lie where two surfaces meet. The top byte tells surfaces apart; the ground and pictures
/// of trees have none and are smooth by themselves. Green stands for brightness.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn rough(c: &[u32], o: usize) -> i32 {
    use std::arch::x86_64::*;
    assert!(o > PITCH && o + PITCH + 5 <= c.len());
    unsafe {
        let at = |i: usize| _mm_loadu_si128(c.as_ptr().add(i) as *const _);
        let (m, l, r, u, d) = (at(o), at(o - 1), at(o + 1), at(o - PITCH), at(o + PITCH));
        let x = |v| _mm_xor_si128(m, v);
        let other = _mm_srli_epi32::<24>(_mm_or_si128(_mm_or_si128(x(l), x(r)), _mm_or_si128(x(u), x(d))));
        let meets = _mm_cmpgt_epi32(other, _mm_setzero_si128());
        let bits = _mm_movemask_ps(_mm_castsi128_ps(meets));
        if bits == 0 { return 0; }
        let g = |v| _mm_and_si128(_mm_srli_epi32::<8>(v), _mm_set1_epi32(255));
        let (m, l, r, u, d) = (g(m), g(l), g(r), g(u), g(d));
        let hi = _mm_max_epi16(_mm_max_epi16(m, _mm_max_epi16(l, r)), _mm_max_epi16(u, d));
        let lo = _mm_min_epi16(_mm_min_epi16(m, _mm_min_epi16(l, r)), _mm_min_epi16(u, d));
        bits & _mm_movemask_ps(_mm_castsi128_ps(_mm_cmpgt_epi32(_mm_sub_epi32(hi, lo), _mm_max_epi16(_mm_srli_epi32::<3>(hi), _mm_set1_epi32(12)))))
    }
}
#[cfg(not(target_arch = "x86_64"))]
#[inline(always)]
fn rough(c: &[u32], o: usize) -> i32 {
    (0..4).map(|i| {
        let q = [c[o + i], c[o + i - 1], c[o + i + 1], c[o + i - PITCH], c[o + i + PITCH]];
        if q.iter().all(|v| (v ^ q[0]) >> 24 == 0) { return 0; }
        let g = q.map(|v| (v >> 8 & 255) as i32);
        let (hi, lo) = (*g.iter().max().unwrap(), *g.iter().min().unwrap());
        ((hi - lo > (hi >> 3).max(12)) as i32) << i
    }).sum()
}
/// Blends a pixel along the edge that runs through it.
#[inline(always)]
fn ease(px: &[u32], o: usize) -> u32 {
    let l = |i: usize| (px[i] >> 8 & 255) as i32;
    let (nw, ne, sw, se) = (l(o - PITCH - 1), l(o - PITCH + 1), l(o + PITCH - 1), l(o + PITCH + 1));
    let (dx, dy) = ((sw + se - nw - ne) as f32, (nw + sw - ne - se) as f32);
    let k = 1.0 / (dx.abs().min(dy.abs()) + (nw + ne + sw + se) as f32 / 32.0 + 1.0);
    // Half of the way in 1/128 of a pixel, at most two pixels.
    let (u, v) = (((dx * k).clamp(-3.8, 3.8) * 64.0) as i32, ((dy * k).clamp(-3.8, 3.8) * 64.0) as i32);
    let at = |u: i32, v: i32| {
        let i = o as isize + (v >> 7) as isize * PITCH as isize + (u >> 7) as isize;
        debug_assert!(i >= 0 && (i as usize) + PITCH + 1 < px.len());
        unsafe { blend(px.as_ptr().offset(i), PITCH, (u & 127) as u32, (v & 127) as u32) }
    };
    let half = |a: u32, b: u32| ((a ^ b) & 0xfefefefe) / 2 + (a & b);
    // Three eighths from each side, a quarter from the middle.
    let (s, m) = (half(at(u, v), at(-u, -v)), px[o]);
    half(half(s, m), s) & 0xffffff
}

/// Enlarges a picture smoothly, with a slight gain at edges (Catmull and Rom), for screens with more points than the
/// processor can draw in time. `then` may add something to every finished band of `BAND` rows before it leaves: it gets
/// the number of the band and its pixels.
pub fn enlarge(src: &[u32], (sw, sh): (u32, u32), out: &mut [u32], (w, h): (u32, u32), pool: &crate::pool::Pool, then: &(dyn Fn(usize, &mut [u32]) + Sync)) {
    let (sw, sh, w, h) = (sw as usize, sh as usize, w as usize, h as usize);
    // Four neighbours and their weights in 1/64 for every column and row.
    let plan = |n: usize, m: usize| -> Vec<(i32, [i8; 4])> {
        (0..n).map(|i| {
            let x = (i as f32 + 0.5) * m as f32 / n as f32 - 0.5;
            let (f, t) = (x.floor(), x - x.floor());
            let c = [((-0.5 * t + 1.0) * t - 0.5) * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t];
            let mut k = c.map(|v| (v * 64.0).round() as i32);
            let big = if k[1] >= k[2] { 1 } else { 2 };
            k[big] += 64 - k.iter().sum::<i32>();
            (f as i32 - 1, k.map(|v| v as i8))
        }).collect()
    };
    let (cols, rows) = (plan(w, sw), plan(h, sh));
    let out = Split::new(out);
    pool.run(h.div_ceil(BAND), |_, b| {
        let (y0, y1) = (b * BAND, ((b + 1) * BAND).min(h));
        ROOM.with_borrow_mut(|room| {
        room.resize(BAND * w, 0);
        // Rows already stretched sideways; neighbouring rows of the result use the same ones.
        let mut ready: [(i32, Vec<u32>); 4] = std::array::from_fn(|_| (i32::MIN, vec![0u32; w]));
        let mut line = vec![0u32; sw + 8];
        for y in y0..y1 {
            let (first, ky) = rows[y];
            for r in first..first + 4 {
                let slot = r.rem_euclid(4) as usize;
                if ready[slot].0 == r { continue; }
                let s = r.clamp(0, sh as i32 - 1) as usize * sw;
                line[4..4 + sw].copy_from_slice(&src[s..s + sw]);
                for i in 0..4 { line[i] = src[s]; line[4 + sw + i] = src[s + sw - 1]; }
                ready[slot].0 = r;
                across(&line, &cols, &mut ready[slot].1);
            }
            let at = |i: i32| ready[(first + i).rem_euclid(4) as usize].1.as_slice();
            down([at(0), at(1), at(2), at(3)], ky, &mut room[(y - y0) * w..(y - y0 + 1) * w]);
        }
        // Put together close at hand and sent off in one go: memory is slower than all of the sums above.
        then(b, &mut room[..(y1 - y0) * w]);
        copy(unsafe { out.range(y0 * w, (y1 - y0) * w) }, &room[..(y1 - y0) * w]);
        });
    });
}
thread_local! { static ROOM: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(vec![]) }; }
fn mix4(p: [u32; 4], k: [i8; 4]) -> u32 { let mut o = 0; for s in [0, 8, 16] { let v: i32 = (0..4).map(|i| (p[i] >> s & 255) as i32 * k[i] as i32).sum(); o |= ((v + 32 >> 6).clamp(0, 255) as u32) << s; } o }
#[cfg(target_arch = "x86_64")]
fn across(line: &[u32], cols: &[(i32, [i8; 4])], out: &mut [u32]) {
    use std::arch::x86_64::*;
    unsafe {
        let order = _mm_setr_epi8(0, 4, 8, 12, 1, 5, 9, 13, 2, 6, 10, 14, 3, 7, 11, 15);
        let half = _mm_set1_epi16(32);
        // Four points at a time: products of neighbours are added sideways, two points per register.
        let one = |c: &(i32, [i8; 4])| {
            let at = ((c.0 + 4).max(0) as usize).min(line.len() - 4);
            let p = _mm_shuffle_epi8(_mm_loadu_si128(line.as_ptr().add(at) as *const _), order);
            _mm_maddubs_epi16(p, _mm_set1_epi32(i32::from_le_bytes(c.1.map(|v| v as u8))))
        };
        let two = |a: &(i32, [i8; 4]), b: &(i32, [i8; 4])| _mm_srai_epi16::<6>(_mm_add_epi16(_mm_hadd_epi16(one(a), one(b)), half));
        let n = cols.len().min(out.len());
        for (c, o) in cols[..n].chunks_exact(4).zip(out.chunks_exact_mut(4)) { _mm_storeu_si128(o.as_mut_ptr() as *mut _, _mm_packus_epi16(two(&c[0], &c[1]), two(&c[2], &c[3]))); }
        for i in n & !3..n { let v = two(&cols[i], &cols[i]); out[i] = _mm_cvtsi128_si32(_mm_packus_epi16(v, v)) as u32; }
    }
}
#[cfg(not(target_arch = "x86_64"))]
fn across(line: &[u32], cols: &[(i32, [i8; 4])], out: &mut [u32]) { for ((x, k), o) in cols.iter().zip(out) { let at = (x + 4).max(0) as usize; let p = std::array::from_fn(|i| line[(at + i).min(line.len() - 1)]); *o = mix4(p, *k); } }
#[cfg(target_arch = "x86_64")]
fn down(r: [&[u32]; 4], k: [i8; 4], out: &mut [u32]) {
    use std::arch::x86_64::*;
    let n = out.len();
    assert!(r.iter().all(|r| r.len() >= n));
    unsafe {
        let pair = |a: i8, b: i8| _mm_set1_epi16(i16::from_le_bytes([a as u8, b as u8]));
        let (ka, kb, half) = (pair(k[0], k[1]), pair(k[2], k[3]), _mm_set1_epi16(32));
        for i in 0..n / 4 {
            let at = |j: usize| _mm_loadu_si128(r[j].as_ptr().add(i * 4) as *const _);
            let (a, b, c, d) = (at(0), at(1), at(2), at(3));
            let lo = _mm_adds_epi16(_mm_maddubs_epi16(_mm_unpacklo_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpacklo_epi8(c, d), kb));
            let hi = _mm_adds_epi16(_mm_maddubs_epi16(_mm_unpackhi_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpackhi_epi8(c, d), kb));
            let v = _mm_packus_epi16(_mm_srai_epi16::<6>(_mm_adds_epi16(lo, half)), _mm_srai_epi16::<6>(_mm_adds_epi16(hi, half)));
            _mm_storeu_si128(out.as_mut_ptr().add(i * 4) as *mut _, _mm_and_si128(v, _mm_set1_epi32(0xffffff)));
        }
    }
    for i in n & !3..n { out[i] = mix4(std::array::from_fn(|j| r[j][i]), k); }
}
#[cfg(not(target_arch = "x86_64"))]
fn down(r: [&[u32]; 4], k: [i8; 4], out: &mut [u32]) { for (i, o) in out.iter_mut().enumerate() { *o = mix4(std::array::from_fn(|j| r[j][i]), k); } }

#[cfg(test)]
mod tests {
    use super::*;
    /// Flat colours stay exact, a ramp stays a ramp, and nothing is read outside the picture.
    #[test]
    fn enlarging() {
        let pool = crate::pool::Pool::new(3);
        let (sw, sh) = (131u32, 73u32);
        let src: Vec<u32> = (0..sw * sh).map(|i| { let (x, y) = (i % sw, i / sw); if y < 20 { 0x204060 } else { x | (y << 8) | 0x800000 } }).collect();
        for (w, h) in [(262u32, 146u32), (200, 111), (132, 74), (393, 219)] {
            let mut out = vec![0u32; (w * h) as usize];
            enlarge(&src, (sw, sh), &mut out, (w, h), &pool, &|_, _| {});
            for y in 0..h { for x in 0..w {
                let c = out[(y * w + x) as usize];
                let sy = (y as f32 + 0.5) * sh as f32 / h as f32 - 0.5;
                if sy < 17.0 { assert_eq!(c, 0x204060, "{x} {y}"); }
                if sy > 22.0 && sy < 71.0 {
                    let sx = ((x as f32 + 0.5) * sw as f32 / w as f32 - 0.5).clamp(0.0, 130.0);
                    assert!(((c & 255) as f32 - sx).abs() < 1.6 && ((c >> 8 & 255) as f32 - sy).abs() < 1.6 && c >> 16 == 0x80, "{x} {y}: {c:06x} instead of {sx} {sy}");
                }
            } }
        }
    }
    /// A stair between dark and bright gets steps of grey, flat areas stay untouched.
    #[test]
    fn stairs() {
        let mut t = Tile::new();
        t.start(-2, -2, 68, 36, 0);
        for y in 0..36usize { t.marks[y] = (0, 67); for x in 0..68usize { t.col[y * PITCH + x] = if x > 10 + y * 2 { 0xffffff | 128 << 24 } else { 0x202020 }; } }
        let mut frame = vec![0u32; 64 * 32];
        done(&t, 0, 0, 64, 32, 64, true, &Split::new(&mut frame));
        let greys = frame.iter().filter(|c| { let v = **c & 255; v > 0x30 && v < 0xe0 }).count();
        assert!(greys >= 32, "{greys}");
        assert_eq!(frame[31 * 64], 0x202020);
        assert_eq!(frame[63], 0xffffff);
    }
    #[test]
    fn corners_are_darker() {
        for i in 0..200 { let x = i as f32 / 199.0; let q = (x - 0.5) * (x - 0.5); let k = (1.0f32 - 0.42 * smooth(0.18, 0.62, (q + q * 0.7225) * 1.6)).powf(0.52); assert!((corner(x, x) - k).abs() < 0.002, "{x} {} {k}", corner(x, x)); assert!((fade(x * 5.0) - (-x * 5.0).exp()).abs() < 0.005); }
        assert!(corner(0.5, 0.5) == 1.0 && corner(0.0, 0.0) < 0.85 && corner(0.0, 0.0) > 0.5 && corner(0.02, 0.5) > 0.9);
    }
}
