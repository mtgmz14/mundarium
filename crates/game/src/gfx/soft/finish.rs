//! Last touches on every tile: smooth edges, and off to the picture that goes to the window.
use super::art::blend;
use super::raster::*;
use crate::pool::Split;
use mundarium_sim::util::smooth;

/// Darker corners, as in the other renderer. Everything that is lit takes this into account by itself.
#[inline(always)]
pub fn corner(x: f32, y: f32) -> f32 {
    let (x, y) = (x - 0.5, (y - 0.5) * 0.85);
    // The other renderer darkens light; this is the same step seen through the film curve.
    (1.0 - 0.42 * smooth(0.18, 0.62, (x * x + y * y) * 1.6)).powf(0.52)
}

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

#[cfg(target_arch = "x86_64")]
fn copy(out: &mut [u32], src: &[u32]) {
    use std::arch::x86_64::*;
    let n = out.len().min(src.len());
    // The picture will not be read again soon, so it goes past the cache.
    if out.as_ptr() as usize & 15 != 0 { out[..n].copy_from_slice(&src[..n]); return; }
    unsafe { for i in 0..n / 4 { _mm_stream_si128(out.as_mut_ptr().add(i * 4) as *mut _, _mm_and_si128(_mm_loadu_si128(src.as_ptr().add(i * 4) as *const _), _mm_set1_epi32(0xffffff))); } }
    for i in n & !3..n { out[i] = src[i] & 0xffffff; }
}
#[cfg(not(target_arch = "x86_64"))]
fn copy(out: &mut [u32], src: &[u32]) { for (o, s) in out.iter_mut().zip(src) { *o = s & 0xffffff; } }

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

#[cfg(test)]
mod tests {
    use super::*;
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
    fn corners_are_darker() { assert!(corner(0.5, 0.5) == 1.0 && corner(0.0, 0.0) < 0.85 && corner(0.0, 0.0) > 0.5 && corner(0.02, 0.5) > 0.9); }
}
