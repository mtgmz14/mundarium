//! Weaves a fine picture out of coarse ones. The processor draws only every second (or third, or fourth) point of every
//! second row, each time starting from another one. What the pictures before have shown stays where it was, or moves
//! along with the camera, until something else is seen in its place. So whatever stands still becomes as sharp as the
//! window after a few pictures. What moves by itself is not woven: it is drawn over the result, point by point.
// Quick ways exist for one kind of processor; on others a loop starts where they would have ended.
#![cfg_attr(not(target_arch = "x86_64"), allow(unused_mut))]
use super::super::cam::View;
use crate::pool::{Pool, Split};
use std::sync::Mutex;
use crate::ui::soft::BAND;
use super::finish::corners;
use super::simd::F4;
use glam::{Mat4, Vec2, vec2};

/// Side of a square of the window that moves as one piece when the camera does.
const PIECE: usize = 8;
/// Steps of movement within a point.
const FINE: i32 = 16;
/// How far a point may be from what was seen before, in 1/255, and still count as the same.
const EASE: u8 = 7;
/// Share of the old colour that stays where a point is drawn again, in 1/128.
const STAY: i32 = 32;
/// Marks a point about which nothing is known from before.
const BLANK: u32 = 1 << 31;
/// Coarse points judged together: where none of them has changed, most of the sums can be left out.
const GROUP: usize = 8;
/// Spare points on each side of a row.
const EDGE: usize = 16;
/// Rows of cells in a band. Slow changes of light are averaged over such cells, each as wide as a group.
const CELLS: usize = 3;
/// Where points were drawn at different times, edges look dotted. The dots are taken off in cells of so many columns and rows,
/// and for as many pictures after the last change there.
const WARM: (usize, usize) = (32, 8);
const HOT: u8 = 12;
/// A change by the whole brightness as a number: a sudden one around a point, and a slow one of a whole cell.
const UNIT: f32 = 8192.0;
const SLOW: f32 = 131072.0;

/// The order in which the points of a square take turns. Points drawn one after the other lie far apart, and few are left out
/// for long even where the picture glides by a whole point or two every time.
fn turn(n: usize, i: usize) -> (usize, usize) {
    const TWO: [(u8, u8); 4] = [(0, 0), (1, 1), (1, 0), (0, 1)];
    const THREE: [(u8, u8); 9] = [(0, 0), (1, 1), (2, 2), (1, 0), (2, 1), (0, 2), (2, 0), (1, 2), (0, 1)];
    const FOUR: [(u8, u8); 16] = [(0, 0), (2, 2), (2, 0), (0, 2), (1, 1), (3, 3), (3, 1), (1, 3), (1, 0), (3, 2), (1, 2), (3, 0), (0, 1), (2, 1), (2, 3), (0, 3)];
    let k = match n { 2 => TWO[i % 4], 3 => THREE[i % 9], 4 => FOUR[i % 16], _ => (0, 0) };
    (k.0 as usize, k.1 as usize)
}

/// Which points of the window the next coarse picture shows.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Grain { /** One point out of so many in every row and column; one when everything is drawn. */ pub n: usize, pub at: (usize, usize) }
impl Grain {
    pub const ALL: Grain = Grain { n: 1, at: (0, 0) };
    pub fn low(self, size: (u32, u32)) -> (u32, u32) { (size.0.div_ceil(self.n as u32), size.1.div_ceil(self.n as u32)) }
}

/// The coarse picture under a finished band.
#[derive(Clone, Copy)]
pub struct Under<'a> {
    /** Colours; the top byte tells how much floats above the ground there. */ low: &'a [u32], /** Inverse distances. */ deep: &'a [f32], size: (usize, usize), n: usize,
    /** Where in the window the first point lies: outside if the picture has moved since. */ at: (i32, i32), /** What the distances have to be multiplied by. */ back: f32,
}
/// Longest stretch of a row that can be asked for at once.
const REACH: usize = 272;
/// Room for a stretch of a row.
pub struct Line { deep: [f32; REACH], veil: [u8; REACH] }
impl Default for Line { fn default() -> Self { Line { deep: [0.0; REACH], veil: [0; REACH] } } }
/// The ground slopes, and feet should not sink into it, so everything counts as a little farther away than it is. If the picture
/// has been moved along with the eye, its distances are less exact.
const BACK: [f32; 2] = [1.0 - 0.0009, 1.0 - 0.003];
impl<'a> Under<'a> {
    pub fn new(low: &'a [u32], deep: &'a [f32], grain: Grain, size: (usize, usize)) -> Under<'a> { Under { low, deep, size, n: grain.n, at: (grain.at.0 as i32, grain.at.1 as i32), back: BACK[0] } }
    /// The same seen by an eye that has moved: around a point of the window, everything was `by` farther right and down before, and
    /// is `nearer` times as near now.
    fn moved(self, by: (i32, i32), nearer: f32) -> Under<'a> { Under { at: (self.at.0 - by.0, self.at.1 - by.1), back: BACK[1] * nearer, ..self } }
    /// Which coarse point is the nearest one to a point of the window, and which point of its group that is.
    #[inline(always)]
    fn near(&self, x: i32, at: i32) -> (i32, usize) {
        let g = self.n as i32;
        let q = x - at + g / 2;
        // Dividing is slow.
        match g { 2 => (q >> 1, (q & 1) as usize), 4 => (q >> 2, (q & 3) as usize), _ => (q.div_euclid(g), q.rem_euclid(g) as usize) }
    }
    /// The coarse row that knows about row `y` of the window.
    #[inline]
    pub fn row(&self, y: i32) -> i32 { self.near(y, self.at.1).0.clamp(0, self.size.1 as i32 - 1) }
    /// Whether everything between two corners of the window is farther than `z`, with nothing above it.
    #[inline]
    pub fn open(&self, [x0, y0, x1, y1]: [i32; 4], z: f32) -> bool {
        let lw = self.size.0;
        let col = |x: i32| self.near(x, self.at.0).0.clamp(0, lw as i32 - 1) as usize;
        let (c0, c1) = (col(x0), col(x1 - 1));
        for r in self.row(y0)..=self.row(y1 - 1) {
            let o = r as usize * lw;
            for (d, l) in self.deep[o + c0..=o + c1].iter().zip(&self.low[o + c0..=o + c1]) { if *d * self.back >= z || *l >> 24 > 3 { return false; } }
        }
        true
    }
    /// Distances under `n` points of row `y` of the window from `x` on, as far as the nearest coarse points know them, and
    /// how much of them is hidden by what floats above, if it is worth mentioning.
    #[inline]
    pub fn line<'l>(&self, x: i32, y: i32, n: usize, room: &'l mut Line) -> (&'l mut [f32], Option<&'l [u8]>) {
        let (skip, veiled) = self.fill(x, self.row(y) as usize, n, room);
        (&mut room.deep[skip..skip + n], veiled.then_some(&room.veil[skip..skip + n]))
    }
    /// The same from the coarse row `r`. Tells where in `room` the first point is and whether anything floats above.
    fn fill(&self, x: i32, r: usize, n: usize, room: &mut Line) -> (usize, bool) {
        let (g, lw) = (self.n, self.size.0);
        let (deep, low) = (&self.deep[r * lw..(r + 1) * lw], &self.low[r * lw..(r + 1) * lw]);
        // The first point may be the second or third one of its group.
        let (mut c, skip) = self.near(x, self.at.0);
        let end = skip + n;
        assert!(end + 8 <= REACH);
        let mut i = 0;
        let mut any = 0u32;
        #[cfg(target_arch = "x86_64")]
        if (g == 2 || g == 4) && c >= 0 {
            use std::arch::x86_64::*;
            unsafe {
                let back = _mm_set1_ps(self.back);
                let mut most = _mm_setzero_si128();
                let step = 4 * g;
                while i < end && c as usize + 4 <= lw && i + step <= REACH {
                    let z = _mm_mul_ps(_mm_loadu_ps(deep.as_ptr().add(c as usize)), back);
                    let v = _mm_srli_epi32::<24>(_mm_loadu_si128(low.as_ptr().add(c as usize) as *const _));
                    most = _mm_or_si128(most, v);
                    let v = _mm_packs_epi32(v, v);
                    let v = _mm_packus_epi16(v, v);
                    let v = _mm_unpacklo_epi8(v, v);
                    let (d, u) = (room.deep.as_mut_ptr().add(i), room.veil.as_mut_ptr().add(i));
                    let (a, b) = (_mm_unpacklo_ps(z, z), _mm_unpackhi_ps(z, z));
                    if g == 2 {
                        _mm_storeu_ps(d, a);
                        _mm_storeu_ps(d.add(4), b);
                        _mm_storel_epi64(u as *mut _, v);
                    } else {
                        _mm_storeu_ps(d, _mm_movelh_ps(a, a));
                        _mm_storeu_ps(d.add(4), _mm_movehl_ps(a, a));
                        _mm_storeu_ps(d.add(8), _mm_movelh_ps(b, b));
                        _mm_storeu_ps(d.add(12), _mm_movehl_ps(b, b));
                        _mm_storeu_si128(u as *mut _, _mm_unpacklo_epi16(v, v));
                    }
                    i += step; c += 4;
                }
                let most = _mm_or_si128(most, _mm_srli_si128::<8>(most));
                any = _mm_cvtsi128_si32(_mm_or_si128(most, _mm_srli_si128::<4>(most))) as u32;
            }
        }
        while i < end {
            let k = c.clamp(0, lw as i32 - 1) as usize;
            let (z, v) = (deep[k] * self.back, (low[k] >> 24) as u8);
            any |= v as u32;
            for j in i..i + g { room.deep[j] = z; room.veil[j] = v; }
            i += g; c += 1;
        }
        (skip, any > 3)
    }
}
/// A part of a finished band on which living things are put. Distances are known only as far as the coarse picture goes.
pub struct Ledge<'a> { rows: &'a mut [u32], w: usize, ends: [i32; 4], under: &'a Under<'a>, room: Line, /** Columns whose distances lie in `room`, where the first of them is, and the coarse row they belong to. */ span: (i32, i32), skip: usize, of: i32, veiled: bool }
impl<'a> Ledge<'a> {
    /// `rows` are whole rows of a window `w` points wide, the first of which is `y`; only the columns `a..b` may change.
    pub fn new(rows: &'a mut [u32], w: usize, (a, b): (usize, usize), y: usize, under: &'a Under<'a>) -> Ledge<'a> {
        let n = rows.len() / w;
        Ledge { rows, w, ends: [a as i32, y as i32, b as i32, (y + n) as i32], under, room: Line::default(), span: (0, 0), skip: 0, of: -1, veiled: false }
    }
}
impl super::raster::Floor for Ledge<'_> {
    /// Things come in order, the nearest last, so nobody needs to know how far away they are.
    const KEEPS: bool = false;
    fn ends(&self) -> [i32; 4] { self.ends }
    #[inline]
    fn expect(&mut self, x0: i32, x1: i32) { self.span = (x0.max(self.ends[0]), x1.min(self.ends[2])); self.of = -1; }
    #[inline]
    fn open(&self, [x0, y0, x1, y1]: [i32; 4], z: f32) -> bool { self.under.open([x0, y0, x1, y1], z) }
    #[inline]
    fn free(&mut self, x: i32, y: i32, n: usize) -> &mut [u32] { let o = (y - self.ends[1]) as usize * self.w + x as usize; &mut self.rows[o..o + n] }
    #[inline]
    fn row(&mut self, x: i32, y: i32, n: usize) -> (&mut [u32], &mut [f32], Option<&[u8]>) {
        if x < self.span.0 || x + n as i32 > self.span.1 { self.expect(x, x + n as i32); }
        // A coarse row serves several fine ones.
        let r = self.under.row(y);
        if r != self.of { self.of = r; (self.skip, self.veiled) = self.under.fill(self.span.0, r as usize, (self.span.1 - self.span.0) as usize, &mut self.room); }
        let i = self.skip + (x - self.span.0) as usize;
        let o = (y - self.ends[1]) as usize * self.w + x as usize;
        (&mut self.rows[o..o + n], &mut self.room.deep[i..i + n], self.veiled.then_some(&self.room.veil[i..i + n]))
    }
}

#[derive(Default)]
pub struct Loom {
    n: usize, size: (usize, usize),
    count: usize,
    /// The woven picture of the last frame, and room for the next one.
    last: Vec<u32>, next: Vec<u32>,
    /// The coarse picture and its inverse distances.
    pub low: Vec<u32>, pub deep: Vec<f32>,
    /// What every band wants to see of its neighbours before these are changed: up to four rows.
    seam: Vec<u32>,
    /// How the light changes in every cell of every band.
    tones: Vec<Tone>,
    /// How lately something has changed in every warm cell of every band.
    heat: Vec<u8>,
    /// How the last picture was looked at; nothing if there is none that fits.
    view: Option<View>,
    /// Which points the last coarse picture has shown.
    shown: Grain,
    /// How far what lies in the middle of the window has glided so far, in points, and its inverse distance.
    slip: Vec2, far: f32,
    /// Rounds in which the camera moved.
    hop: usize,
    /// Something flashes. Light that is gone in a moment has to be followed everywhere in every picture.
    pub flash: bool,
    /// Processor time of the last picture in milliseconds: moving the old one, looking for changes, joining, handing over, living things and interface.
    pub spent: [f32; 5],
}

/// Rows that a band has to do with.
struct Reach { /** Rows of the window. */ y0: usize, y1: usize, /** Coarse rows with a say in them. */ first: usize, end: usize, /** One more on each side for looking around. */ a: usize, z: usize }
impl Reach {
    fn new(b: usize, h: usize, lh: usize, n: usize, at: usize) -> Reach {
        let (y0, y1) = (b * BAND, ((b + 1) * BAND).min(h));
        let first = (y0 as i32 - at as i32).div_euclid(n as i32).max(0) as usize;
        let end = ((y1 - 1).saturating_sub(at) / n + 2).min(lh);
        Reach { y0, y1, first, end, a: first.saturating_sub(1), z: (end + 1).min(lh) }
    }
    /// Which of the four spare rows holds the coarse row `y`, if its place in the window belongs to another band.
    fn seam(&self, y: usize, n: usize, at: usize) -> Option<usize> { let t = y * n + at; if t < self.y0 { Some(y - self.a) } else if t >= self.y1 { Some(2 + (t - self.y1) / n) } else { None } }
}

/// Shares the bands out in runs of neighbours: whoever goes on with the next one already knows the rows between the two.
struct Runs(Mutex<Vec<(usize, usize)>>);
impl Runs {
    fn new(bands: usize, hands: usize, most: usize) -> Runs { Runs(Mutex::new((0..most.max(hands)).map(|i| (i.min(hands) * bands / hands, (i + 1).min(hands) * bands / hands)).collect())) }
    /// What a worker does next. Who has nothing left takes over half of what somebody else has still to do.
    fn next(&self, who: usize) -> Option<usize> {
        let mut runs = self.0.lock().unwrap();
        if runs[who].0 == runs[who].1 {
            let (i, &(a, z)) = runs.iter().enumerate().max_by_key(|(_, r)| r.1 - r.0)?;
            if a == z { return None; }
            let m = (a + z) / 2;
            runs[i].1 = m;
            runs[who] = (m, z);
        }
        runs[who].0 += 1;
        Some(runs[who].0 - 1)
    }
}

impl Loom {
    /// Points to be drawn next for a view of the window.
    pub fn grain(&self, n: usize, view: &View) -> Grain {
        if n < 2 { return Grain::ALL; }
        // Every point of the land should have its turn. If the picture glides by one point every time, a fixed order in the
        // window meets the same columns of the land again and again, and the others stay behind as stripes. So the order goes
        // along with the picture. Things nearer or farther than the middle glide at another pace; for them it starts from
        // another point in every round.
        let (s, m) = (self.slip + self.stride(view), n as i32);
        let ((x, y), (a, b)) = (turn(n, self.count), turn(n, self.hop));
        let at = |k: usize, by: f32| (k as i32 + by.round() as i32).rem_euclid(m) as usize;
        Grain { n, at: (at(x + a, s.x), at(y + b, s.y)) }
    }
    /// How far the middle of the picture glides from the last view to this one.
    fn stride(&self, view: &View) -> Vec2 {
        let Some(was) = self.view.as_ref().filter(|v| v.vp != view.vp && v.size == view.size && self.far > 1e-5) else { return Vec2::ZERO };
        let q = was.vp * (view.eye + view.fwd / self.far).extend(1.0);
        if q.w <= 1e-4 { Vec2::ZERO } else { (vec2(-q.x, q.y) / q.w * view.size * 0.5).clamp_length_max(1e4) }
    }
    /// Forgets everything: another world, another window.
    pub fn forget(&mut self) { self.view = None; }
    /// Pictures that it takes until everything standing still is as sharp as it gets.
    pub fn whole(n: usize) -> usize { if n < 2 { 0 } else { n * n * 5 } }
    /// Makes room for a coarse picture.
    pub fn set(&mut self, size: (u32, u32), n: usize) {
        let size = (size.0 as usize, size.1 as usize);
        // A picture of the same window stays good when only the grain changes.
        if size != self.size { self.view = None; }
        (self.size, self.n) = (size, n);
        let low = size.0.div_ceil(n) * size.1.div_ceil(n);
        self.low.resize(low, 0);
        self.deep.resize(low, 0.0);
        self.last.resize(size.0 * size.1, 0);
        self.next.resize(size.0 * size.1, 0);
    }
    /// Gives the memory back when whole pictures are drawn.
    pub fn clear(&mut self) { if self.n != 0 { *self = Loom::default(); } }

    /// Weaves the coarse picture into the ones before. `view` is how the whole window looks at the world. `then` gets every
    /// finished band of `BAND` rows before it goes to the window, together with the number of the worker and of the band.
    pub fn weave(&mut self, view: &View, out: &mut [u32], pool: &Pool, then: &(dyn Fn(usize, usize, &mut [u32], &Under) + Sync)) {
        let (w, h) = self.size;
        let n = self.n;
        let (lw, lh) = (w.div_ceil(n), h.div_ceil(n));
        let grain = self.grain(n, view);
        let slip = self.slip + self.stride(view);
        let at = grain.at;
        let drift = Drift::new(self.view.as_ref(), view, (w, h));
        let bands = h.div_ceil(BAND);
        assert!(self.low.len() == lw * lh && self.deep.len() == lw * lh && self.last.len() == w * h && out.len() == w * h);
        // With the camera at rest the old picture is changed where it lies.
        let still = matches!(drift, Drift::Still);
        if still {
            self.seam.resize(bands * 4 * lw, 0);
            for b in 0..bands {
                let r = Reach::new(b, h, lh, n, at.1);
                for y in r.a..r.z { if y * n + at.1 < h && let Some(k) = r.seam(y, n, at.1) { pick(&self.last[(y * n + at.1) * w..][..w], n, at.0, &mut self.seam[(b * 4 + k) * lw..][..lw]); } }
            }
        }
        let (low, deep, seam) = (&self.low[..], &self.deep[..], &self.seam[..]);
        let under = Under::new(low, deep, grain, (lw, lh));
        let (out, next, last) = (Split::new(out), Split::new(&mut self.next), Split::new(&mut self.last));
        let mut clocks = vec![[0.0f32; 5]; pool.size()];
        let clock = Split::new(&mut clocks);
        // Cells in which slow changes of light are followed.
        let cols = lw.div_ceil(GROUP);
        if self.tones.len() != bands * CELLS * cols || matches!(drift, Drift::New) { self.tones.clear(); self.tones.resize(bands * CELLS * cols, Tone::default()); }
        let tones = Split::new(&mut self.tones);
        let wide = w.div_ceil(WARM.0);
        if self.heat.len() != h.div_ceil(BAND) * (BAND / WARM.1) * wide { self.heat.clear(); self.heat.resize(bands * (BAND / WARM.1) * wide, HOT); }
        let heats = Split::new(&mut self.heat);
        let runs = Runs::new(bands, pool.hands(), pool.size());
        pool.run(pool.hands(), |id, _| ROOM.with_borrow_mut(|r| {
            let spent = unsafe { clock.at(id) };
            let mut before = std::time::Instant::now();
            let mut mark = |i: usize| { let n = std::time::Instant::now(); spent[i] += (n - before).as_secs_f32() * 1000.0; before = n; };
            // The band before, and what has been found out for it already: rows of the old picture and coarse ones.
            let mut known: Option<(usize, [usize; 2], [usize; 2])> = None;
            while let Some(b) = runs.next(id) {
                let q = Reach::new(b, h, lh, n, at.1);
                let Reach { y0, y1, first, end, a, z } = q;
                let before_it = known.take().filter(|k| k.0 + 1 == b);
                // Rows of the old picture where they are now, the first of which is `base`. Rows above are needed only for looking
                // at them.
                let (old, base): (&mut [u32], usize) = if still { (unsafe { last.range(y0 * w, (y1 - y0) * w) }, y0) } else {
                    let end = (z * n).next_multiple_of(PIECE).min(h);
                    let (base, from) = match before_it {
                        Some((_, [h0, h1], _)) => { r.old.copy_within((y0 - h0) * w..(h1 - h0) * w, 0); (y0, h1) }
                        None => { let base = a * n / PIECE * PIECE; (base, base) }
                    };
                    r.old.resize((BAND + 4 * PIECE) * w, 0);
                    if end > from {
                        let to = &mut r.old[(from - base) * w..(end - base) * w];
                        // Nobody writes to the old picture now.
                        match &drift { Drift::Moved(m) => slide(unsafe { last.range(0, w * h) }, (w, h), (from, end), m, &under, self.count, to, &mut r.part, &mut r.way, false), _ => to.fill(BLANK) }
                    }
                    known = Some((b, [base, end], [a, z]));
                    (&mut r.old, base)
                };
                if still { known = Some((b, [0; 2], [a, z])); }
                mark(0);
                // How much every coarse point has changed. Sums are taken for the cells of this band, those of the next one, and for
                // all the rest together.
                let lp = lw + 2 * EDGE;
                let new = match before_it {
                    Some((_, _, [a0, z0])) => {
                        for r in [&mut r.gain, &mut r.was] { r.copy_within((a - a0) * lp..(z0 - a0) * lp, 0); }
                        r.stir.copy_within((a - a0) * lp..(z0 - a0) * lp, 0);
                        r.loud.copy_within((a - a0) * (cols + 2)..(z0 - a0) * (cols + 2), 0);
                        r.sums.copy_within(CELLS * cols..2 * CELLS * cols, 0);
                        r.sums[CELLS * cols..].fill([0; 16]);
                        z0
                    }
                    None => { r.sums.clear(); r.sums.resize((2 * CELLS + 1) * cols, [0; 16]); a }
                };
                r.stir.resize((z - a) * lp, 0); r.stir[(new - a) * lp..].fill(0);
                r.gain.resize((z - a) * lp, 0); r.gain[(new - a) * lp..].fill(0);
                r.was.resize((z - a) * lp, 0); r.was[(new - a) * lp..].fill(0);
                r.loud.resize((z - a) * (cols + 2), false); r.loud[(new - a) * (cols + 2)..].fill(false);
                for y in new..z {
                    let row = |y: usize| &low[y * lw..(y + 1) * lw];
                    let t = y * n + at.1;
                    let o = (y - a) * lp + EDGE;
                    if t >= h {
                        // Below the window it goes on as in its last row.
                        if y > a {
                            for r in [&mut r.gain, &mut r.was] { r.copy_within(o - EDGE - lp..o - EDGE, o - EDGE); }
                            r.loud.copy_within((y - a - 1) * (cols + 2)..(y - a) * (cols + 2), (y - a) * (cols + 2));
                        }
                        continue;
                    }
                    let mut to = Change { stir: &mut r.stir[o..o + lw], gain: &mut r.gain[o..o + lw], was: &mut r.was[o..o + lw], sums: &mut r.sums[if t < y0 { 2 * CELLS } else if t < y1 { (t - y0) * CELLS / (y1 - y0) } else { CELLS + (t - y1) * CELLS / (h - y1).min(BAND) } * cols..][..cols] };
                    let rows = [row(y), row(y.max(1) - 1), row((y + 1).min(lh - 1))];
                    match q.seam(y, n, at.1) {
                        Some(k) if still => stir::<true>(rows, &seam[(b * 4 + k) * lw..][..(w - at.0).div_ceil(n)], 1, 0, &mut to),
                        _ if still => stir::<true>(rows, &old[(t - base) * w..][..w], n, at.0, &mut to),
                        _ => stir::<true>(rows, &old[(t - base) * w..][..w], n, at.0, &mut to),
                    }
                    smoke(rows[0], Some(&*to.gain), to.stir);
                    // And beside it as at its edges.
                    let last = o + (w - at.0).div_ceil(n) - 1;
                    for r in [&mut r.gain, &mut r.was] { r[o - 1] = r[o]; let v = r[last]; r[last + 1..=o + lw].fill(v); }
                    loud(&r.gain[o..o + lw + EDGE], &mut r.loud[(y - a) * (cols + 2) + 1..][..cols]);
                }
                // While everything moves, every other picture is soon enough for shadows and clouds.
                let relit = still || self.flash || (b + self.count).is_multiple_of(2);
                // Distrust spreads to the neighbours. A group of coarse points is busy if any of them or the next one has any.
                r.doubt.resize((end - first) * lp, 0);
                let groups = ((w - at.0).div_ceil(n) + 1).div_ceil(GROUP);
                r.busy.resize((end - first) * groups, false);
                r.lift.resize((end - first) * lp, 0);
                r.lit.resize((end - first) * (groups + 1), false);
                for y in first..end {
                    let s = |y: usize| { let o = (y.clamp(a, z - 1) - a) * lp; &r.stir[o..o + lp] };
                    let doubt = &mut r.doubt[(y - first) * lp..][..lp];
                    spill([s(y.max(1) - 1), s(y), s(y + 1)], lw, doubt);
                    for (g, b) in r.busy[(y - first) * groups..][..groups].iter_mut().enumerate() {
                        let d = &doubt[EDGE - 1 + g * GROUP..][..GROUP + 1];
                        *b = u64::from_ne_bytes(d[..8].try_into().unwrap()) != 0 || d[8] != 0;
                    }
                    if !relit { continue; }
                    let near = [y.max(1) - 1, y, y + 1].map(|v| v.clamp(a, z - 1) - a);
                    let loud = near.map(|v| &r.loud[v * (cols + 2)..][..cols + 2]);
                    let lit = &mut r.lit[(y - first) * (groups + 1)..][..groups + 1];
                    lift(near.map(|v| &r.gain[v * lp..][..lp]), near.map(|v| &r.was[v * lp..][..lp]), loud, lw, &mut r.lift[(y - first) * lp..][..lp], lit);
                }
                // Morning and evening change the light slowly and everywhere. All points get this at once, or else those drawn just
                // now would stand out from the others in a regular pattern.
                let tone = unsafe { tones.range(b * CELLS * cols, CELLS * cols) };
                for c in 0..CELLS {
                    let tone = &mut tone[c * cols..][..cols];
                    let mut any = false;
                    for (t, s) in tone.iter_mut().zip(&r.sums[c * cols..]) { any |= t.follow(s, (n * n) as f32); }
                    if !any { continue; }
                    r.line.clear();
                    r.line.extend(tone.iter().map(|t| { let [b, g, r] = t.give.map(|v| (v * SLOW).clamp(-32000.0, 32000.0) as i16); [b, g, r, 0] }));
                    let span = r.line.iter().fold((0, 0), |(a, b), k| (a.min(k[0]).min(k[1]).min(k[2]), b.max(k[0]).max(k[1]).max(k[2])));
                    let from = |c: usize| y0 + (c * (y1 - y0)).div_ceil(CELLS);
                    for y in from(c)..from(c + 1) { tint(&mut old[(y - base) * w..][..w], &r.line, span, GROUP * n, at.0 + GROUP * n / 2, y, self.count); }
                }
                mark(1);
                for y in y0..y1 {
                    // Between which two coarse rows this one lies, and how far from the upper one.
                    let q = y as i32 - at.1 as i32;
                    let (t, f) = (q.div_euclid(n as i32), q.rem_euclid(n as i32) as usize);
                    let (ta, tb) = (t.clamp(first as i32, end as i32 - 1) as usize, (t + 1).clamp(first as i32, end as i32 - 1) as usize);
                    let row = &mut old[(y - base) * w..][..w];
                    let (busy, more) = (&r.busy[(ta - first) * groups..][..groups], &r.busy[(tb - first) * groups..][..groups]);
                    let upper = (&low[ta * lw..][..lw], &r.doubt[(ta - first) * lp..][..lp]);
                    let lower = (&low[tb * lw..][..lw], &r.doubt[(tb - first) * lp..][..lp]);
                    // First everything seen before gets the shadows of now.
                    let (lit, also) = (&r.lit[(ta - first) * (groups + 1)..][..groups], &r.lit[(tb - first) * (groups + 1)..][..groups]);
                    let (qa, qb) = (&r.lift[(ta - first) * lp..][..lp], &r.lift[(tb - first) * lp..][..lp]);
                    for g in 0..if relit { groups } else { 0 } {
                        if !(lit[g] || f > 0 && also[g]) { continue; }
                        let from = (g * GROUP) as i32 * n as i32 + at.0 as i32 - n as i32;
                        let (i0, i1) = ((-from).max(0) as usize, (w as i32 - from).min((GROUP * n) as i32) as usize);
                        let o = EDGE - 1 + g * GROUP;
                        let bits = spread((from + 4) as usize, y, self.count);
                        let rows = [qa[o..][..GROUP + 1].try_into().unwrap(), qb[o..][..GROUP + 1].try_into().unwrap()];
                        let p = (from + i0 as i32) as usize;
                        if i1 - i0 == GROUP * n { relight(rows, (f, n), bits, &mut row[p..p + GROUP * n]); } else {
                            let mut edge = [0u32; GROUP * 4];
                            edge[i0..i1].copy_from_slice(&row[p..p + i1 - i0]);
                            relight(rows, (f, n), bits, &mut edge[..GROUP * n]);
                            row[p..p + i1 - i0].copy_from_slice(&edge[i0..i1]);
                        }
                    }
                    let mut g = 0;
                    while g < groups {
                        let from = g;
                        while g < groups && !(busy[g] || f > 0 && more[g]) { g += 1; }
                        // Nothing has changed here. Points drawn just now still make the picture a little better.
                        if g > from && f == 0 { fresh(upper.0, ((from * GROUP).max(1) - 1, (g * GROUP - 1).min(lw)), n, at.0, row); }
                        if g == groups { break; }
                        // Coarse points from `8g - 1` on; the first and the last group reach out of the window.
                        let x = (g * GROUP) as i32 - 1;
                        let from = x * n as i32 + at.0 as i32;
                        let len = GROUP * n;
                        let (i0, i1) = ((-from).max(0) as usize, (w as i32 - from).min(len as i32) as usize);
                        let p = (from + i0 as i32) as usize;
                        let m = i1 - i0;
                        let mut wide = [0u32; GROUP * 4];
                        mingle(upper, lower, x, (f, n), &mut wide);
                        let some = (f == 0).then_some(n);
                        if m == len { blend(&wide[..len], some, &mut row[p..p + m]); } else {
                            let mut edge = [0u32; GROUP * 4];
                            edge[i0..i1].copy_from_slice(&row[p..p + m]);
                            blend(&wide[..len], some, &mut edge[..len]);
                            row[p..p + m].copy_from_slice(&edge[i0..i1]);
                        }
                        g += 1;
                    }
                }
                mark(2);
                let done = &old[(y0 - base) * w..][..(y1 - y0) * w];
                r.band.resize(BAND * w, 0);
                let band = &mut r.band[..(y1 - y0) * w];
                let heat = unsafe { heats.range(b * (BAND / WARM.1) * wide, BAND / WARM.1 * wide) };
                if still {
                    band.copy_from_slice(done);
                    for v in heat.iter_mut() { *v = v.saturating_sub(1); }
                    for y in first..end {
                        for g in (0..groups).filter(|g| r.busy[(y - first) * groups + g]) {
                            // Everything between this group and its neighbours on all sides.
                            let (x, y) = ((g * GROUP * n + at.0).saturating_sub(n), (y * n + at.1).saturating_sub(n).max(y0));
                            let (x1, y1) = ((x + GROUP * n).min(w - 1), (y + 2 * n - 1).min(y1 - 1));
                            for k in (y - y0) / WARM.1..=(y1.max(y) - y0) / WARM.1 { heat[k * wide + x / WARM.0..=k * wide + x1 / WARM.0].fill(HOT); }
                        }
                    }
                } else {
                    super::finish::copy(unsafe { next.range(y0 * w, (y1 - y0) * w) }, done);
                    heat.fill(HOT);
                }
                // The old picture keeps its dots: they are all true, only not of the same moment.
                for (i, to) in band.chunks_exact_mut(w).enumerate() {
                    // The rows beside the band belong to somebody else, so the one on the other side has to do.
                    let row = |i: usize| &done[i * w..][..w];
                    let (above, below) = (if i > 0 { i - 1 } else { 1.min(y1 - y0 - 1) }, if i + 1 < y1 - y0 { i + 1 } else { i.max(1) - 1 });
                    let cells = &heat[i / WARM.1 * wide..][..wide];
                    let mut c = 0;
                    while c < wide {
                        let (from, v) = (c, cells[c]);
                        while c < wide && cells[c] == v { c += 1; }
                        if v > 0 { calm([row(above), row(i), row(below)], to, (from * WARM.0, (c * WARM.0).min(w)), (HOT - v) * 10); }
                    }
                }
                mark(3);
                then(id, b, band, &under);
                mark(4);
                super::finish::copy(unsafe { out.range(y0 * w, (y1 - y0) * w) }, band);
                mark(3);
            }
        }));
        self.spent = std::array::from_fn(|i| clocks.iter().map(|c| c[i]).sum());
        if !still { std::mem::swap(&mut self.last, &mut self.next); }
        (self.view, self.shown) = (Some(*view), grain);
        self.count += 1;
        // Twelve is a multiple of every grain.
        self.slip = slip.rem_euclid(Vec2::splat(12.0));
        self.far = self.deep[lh / 2 * lw + lw / 2];
        if !still && self.count.is_multiple_of(n * n) { self.hop += 1; }
    }
    /// The woven picture without anything laid over it.
    pub fn picture(&self) -> &[u32] { &self.last }
    /// Whether the last picture would do for this view, moved a little: the same window, no other place, and nothing flashes.
    pub fn serves(&self, size: (u32, u32), n: usize, view: &View) -> bool {
        let (w, h) = (size.0 as usize, size.1 as usize);
        if self.flash || (w, h) != self.size || n != self.n || n < 2 || self.shown.n != n { return false; }
        match Drift::new(self.view.as_ref(), view, (w, h)) {
            Drift::New => false, Drift::Still => true,
            Drift::Moved(m) => (0..4).all(|i| {
                let (x, y) = (w * (1 + i % 2 * 2) / 4, h * (1 + i / 2 * 2) / 4);
                let (k, _) = ways4(&m, (w, h), [x as f32; 4], y as f32, [self.deep[y / n * w.div_ceil(n) + x / n]; 4], (0.0, 0.0), 0.0);
                k[0].is_some_and(|(a, b)| a.abs().max(b.abs()) as f32 <= LEAP * FINE as f32)
            }),
        }
    }
    /// Shows the last picture once more, moved along with the eye. Nothing is kept of this one: the next picture starts from the
    /// same as this, so nothing gets softer by it. `then` is called as by [`Loom::weave`].
    pub fn again(&mut self, view: &View, out: &mut [u32], pool: &Pool, then: &(dyn Fn(usize, usize, &mut [u32], &Under) + Sync)) {
        let (w, h) = self.size;
        let n = self.n;
        let (lw, lh) = (w.div_ceil(n), h.div_ceil(n));
        assert!(self.low.len() == lw * lh && self.deep.len() == lw * lh && self.last.len() == w * h && out.len() == w * h);
        let drift = Drift::new(self.view.as_ref(), view, (w, h));
        let under = Under::new(&self.low, &self.deep, self.shown, (lw, lh));
        let (bands, wide) = (h.div_ceil(BAND), w.div_ceil(WARM.0));
        let mut clocks = vec![[0.0f32; 5]; pool.size()];
        let (out, clock) = (Split::new(out), Split::new(&mut clocks));
        let (last, heats, count) = (&self.last[..], &self.heat[..], self.count);
        let runs = Runs::new(bands, pool.hands(), pool.size());
        pool.run(pool.hands(), |id, _| ROOM.with_borrow_mut(|r| {
            let spent = unsafe { clock.at(id) };
            let mut before = std::time::Instant::now();
            let mut mark = |i: usize| { let n = std::time::Instant::now(); spent[i] += (n - before).as_secs_f32() * 1000.0; before = n; };
            while let Some(b) = runs.next(id) {
                let (y0, y1) = (b * BAND, ((b + 1) * BAND).min(h));
                let rows = y1 - y0;
                let (old, under): (&[u32], Under) = if let Drift::Moved(m) = &drift {
                    r.old.resize((BAND + 4 * PIECE) * w, 0);
                    slide(last, (w, h), (y0, y1), m, &under, count, &mut r.old[..rows * w], &mut r.part, &mut r.way, true);
                    // How far the middle of the band has come stands for all of it.
                    let (x, y) = (w / 2, (y0 + y1) / 2);
                    let q = *m * glam::vec4(0.0, 1.0 - y as f32 * 2.0 / h as f32, 1.0, under.deep[y / n * lw + x / n]);
                    let at = if q.w > 1e-4 { ((q.x / q.w * 0.5 * w as f32).round() as i32, ((0.5 - q.y / q.w * 0.5) * h as f32 - y as f32).round() as i32) } else { (0, 0) };
                    (&r.old[..rows * w], under.moved(at, q.w))
                } else { (&last[y0 * w..y1 * w], under) };
                mark(0);
                r.band.resize(BAND * w, 0);
                let band = &mut r.band[..rows * w];
                if matches!(drift, Drift::Still) { band.copy_from_slice(old); }
                for (i, to) in band.chunks_exact_mut(w).enumerate() {
                    let row = |i: usize| &old[i * w..][..w];
                    let near = [row(if i > 0 { i - 1 } else { 1.min(rows - 1) }), row(i), row(if i + 1 < rows { i + 1 } else { i.max(1) - 1 })];
                    if !matches!(drift, Drift::Still) { calm(near, to, (0, w), 0); continue; }
                    let cells = &heats[(b * (BAND / WARM.1) + i / WARM.1) * wide..][..wide];
                    for (c, v) in cells.iter().enumerate().filter(|(_, v)| **v > 0) { calm(near, to, (c * WARM.0, ((c + 1) * WARM.0).min(w)), (HOT - v) * 10); }
                }
                mark(3);
                then(id, b, band, &under);
                mark(4);
                super::finish::copy(unsafe { out.range(y0 * w, rows * w) }, band);
                mark(3);
            }
        }));
        self.spent = std::array::from_fn(|i| clocks.iter().map(|c| c[i]).sum());
    }
}
/// Points by which a picture may move and still be shown again. After a leap everything would be in the wrong place.
const LEAP: f32 = 64.0;

/// Takes the dots off a row of the picture, between the rows above and below it. A point that differs from both its neighbours
/// along an edge, or from all four, goes half way towards them. Straight lines and corners stay. The larger `less`, the less happens.
fn calm(rows: [&[u32]; 3], to: &mut [u32], (a, b): (usize, usize), less: u8) {
    let w = to.len();
    assert!(rows.iter().all(|r| r.len() == w) && b <= w);
    let mut x = a;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        if x == 0 && b > 0 { calm_plain(rows, to, (0, 1), less); x = 1; }
        let (ease, colour, none) = (_mm_set1_epi8(GRAINY.saturating_add(less) as i8), _mm_set1_epi32(0xffffff), _mm_setzero_si128());
        let (up, mid, low) = (rows[0].as_ptr(), rows[1].as_ptr(), rows[2].as_ptr());
        while x + 4 < w && x + 4 <= b {
            let get = |r: *const u32| _mm_loadu_si128(r.add(x) as *const __m128i);
            let (p, u, d) = (get(mid), get(up), get(low));
            let (l, r) = (_mm_loadu_si128(mid.add(x - 1) as *const _), _mm_loadu_si128(mid.add(x + 1) as *const _));
            let (v0, v1, h0, h1) = (_mm_min_epu8(u, d), _mm_max_epu8(u, d), _mm_min_epu8(l, r), _mm_max_epu8(l, r));
            let (v, h) = (_mm_subs_epu8(v1, v0), _mm_subs_epu8(h1, h0));
            // By how much the neighbours above and below, or on both sides, are brighter or darker.
            let (vb, vd) = (_mm_subs_epu8(v0, p), _mm_subs_epu8(p, v1));
            let (hb, hd) = (_mm_subs_epu8(h0, p), _mm_subs_epu8(p, h1));
            let push = |vert: __m128i, hor: __m128i| {
                let most = _mm_max_epu8(_mm_max_epu8(_mm_min_epu8(vert, h), _mm_min_epu8(hor, v)), _mm_min_epu8(vert, hor));
                _mm_and_si128(_mm_avg_epu8(_mm_subs_epu8(most, ease), none), colour)
            };
            _mm_storeu_si128(to.as_mut_ptr().add(x) as *mut _, _mm_subs_epu8(_mm_adds_epu8(p, push(vb, hb)), push(vd, hd)));
            x += 4;
        }
    }
    calm_plain(rows, to, (x, b), less);
}
/// So much a point may differ from its neighbours without being changed: ground and roofs keep their grain.
const GRAINY: u8 = 5;
fn calm_plain(rows: [&[u32]; 3], to: &mut [u32], (a, b): (usize, usize), less: u8) {
    for x in a..b {
        let p = rows[1][x];
        if x == 0 || x + 1 >= to.len() { to[x] = p; continue; }
        let mut c = p & 0xff00_0000;
        for s in [0, 8, 16] {
            let of = |v: u32| (v >> s) as u8;
            let (p, u, d, l, r) = (of(p), of(rows[0][x]), of(rows[2][x]), of(rows[1][x - 1]), of(rows[1][x + 1]));
            let push = |vert: u8, hor: u8| vert.min(l.abs_diff(r)).max(hor.min(u.abs_diff(d))).max(vert.min(hor)).saturating_sub(GRAINY.saturating_add(less)).div_ceil(2);
            let brighter = push(u.min(d).saturating_sub(p), l.min(r).saturating_sub(p));
            let darker = push(p.saturating_sub(u.max(d)), p.saturating_sub(l.max(r)));
            c |= (p.saturating_add(brighter).saturating_sub(darker) as u32) << s;
        }
        to[x] = c;
    }
}

#[derive(Default)]
struct Room { old: Vec<u32>, part: Vec<u32>, way: Ways, stir: Vec<u8>, doubt: Vec<u8>, busy: Vec<bool>, band: Vec<u32>, gain: Vec<i16>, was: Vec<i16>, lift: Vec<i16>, loud: Vec<bool>, lit: Vec<bool>, sums: Vec<Sum>, line: Vec<[i16; 4]> }
thread_local! { static ROOM: std::cell::RefCell<Room> = std::cell::RefCell::new(Room::default()); }

/// Where the points of the window were in the last picture.
enum Drift { /** There is none. */ New, Still, /** Takes (x, y, 1, inverse distance) on the screen of now to the old one. */ Moved(Mat4) }
impl Drift {
    fn new(was: Option<&View>, now: &View, (w, h): (usize, usize)) -> Drift {
        let Some(was) = was else { return Drift::New };
        if was.size != now.size || was.size.x as usize != w || was.size.y as usize != h { return Drift::New; }
        if was.vp == now.vp { return Drift::Still; }
        let (tx, ty) = (now.size.x * 0.5 / now.scale, now.size.y * 0.5 / now.scale);
        let ray = Mat4::from_cols((now.right * tx).extend(0.0), (now.up * ty).extend(0.0), now.fwd.extend(0.0), now.eye.extend(1.0));
        Drift::Moved(was.vp * ray)
    }
}
/// Movement of a piece in 1/16 of a point, or nothing if it was not in the last picture.
type Way = Option<(i32, i32)>;
/// What moves by more points than this goes in quarters of a point: nobody sees the difference, and whole points are less work.
const FAST: f32 = 3.0;
/// Where the pieces of some rows come from, and how much brighter each becomes on the way.
#[derive(Default)]
struct Ways { from: Vec<Way>, light: Vec<f32> }
/// Movement of the piece around a point of the window. `nudge` is added before it is rounded. A piece that was farther than `out`
/// beyond the edges counts as not seen.
#[cfg(any(test, not(target_arch = "x86_64")))]
fn way(m: &Mat4, (w, h): (usize, usize), x: f32, y: f32, z: f32, nudge: (f32, f32), out: f32) -> Way {
    let (hw, hh) = (w as f32 * 0.5, h as f32 * 0.5);
    let q = *m * glam::vec4(x / hw - 1.0, 1.0 - y / hh, 1.0, z);
    if q.w <= 1e-4 { return None; }
    let (px, py) = ((q.x / q.w + 1.0) * hw, (1.0 - q.y / q.w) * hh);
    if !(px > -out && py > -out && px < w as f32 + out && py < h as f32 + out) { return None; }
    let k = if (px - x).abs().max((py - y).abs()) > FAST { 4 } else { 1 };
    let fine = (FINE / k) as f32;
    Some((((px - x) * fine + nudge.0).round() as i32 * k, ((py - y) * fine + nudge.1).round() as i32 * k))
}
/// The same for four places beside each other, and how much brighter it is here than where they come from: the corners of the
/// window are darker. With a wide `out` the window counts as seen in a mirror beyond its edges.
fn ways4(m: &Mat4, (w, h): (usize, usize), x: [f32; 4], y: f32, z: [f32; 4], nudge: (f32, f32), out: f32) -> ([Way; 4], [f32; 4]) {
    let (tw, th) = (1.0 / w as f32, 1.0 / h as f32);
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let (hw, hh) = (w as f32 * 0.5, h as f32 * 0.5);
        let (all, one) = (_mm_set1_ps, _mm_set1_ps(1.0));
        let (px, pz) = (_mm_loadu_ps(x.as_ptr()), _mm_loadu_ps(z.as_ptr()));
        let sx = _mm_sub_ps(_mm_div_ps(px, all(hw)), one);
        let sy = 1.0 - y / hh;
        // One row of the matrix: only the place across changes, and the distance.
        let row = |a: f32, b: f32, c: f32, d: f32| _mm_add_ps(_mm_add_ps(_mm_mul_ps(sx, all(a)), all(b * sy + c)), _mm_mul_ps(pz, all(d)));
        let (qx, qy, qw) = (row(m.x_axis.x, m.y_axis.x, m.z_axis.x, m.w_axis.x), row(m.x_axis.y, m.y_axis.y, m.z_axis.y, m.w_axis.y), row(m.x_axis.w, m.y_axis.w, m.z_axis.w, m.w_axis.w));
        let (tx, ty) = (_mm_mul_ps(_mm_add_ps(_mm_div_ps(qx, qw), one), all(hw)), _mm_mul_ps(_mm_sub_ps(one, _mm_div_ps(qy, qw)), all(hh)));
        let within = |v: __m128, most: f32| _mm_and_ps(_mm_cmpgt_ps(v, all(-out)), _mm_cmplt_ps(v, all(most + out)));
        let seen = _mm_movemask_ps(_mm_and_ps(_mm_cmpgt_ps(qw, all(1e-4)), _mm_and_ps(within(tx, w as f32), within(ty, h as f32))));
        let (mut kx, mut ky) = ([0i32; 4], [0i32; 4]);
        let (dx, dy) = (_mm_sub_ps(tx, px), _mm_sub_ps(ty, all(y)));
        let fast = _mm_cmpgt_ps(_mm_max_ps(_mm_andnot_ps(all(-0.0), dx), _mm_andnot_ps(all(-0.0), dy)), all(FAST));
        let fine = _mm_or_ps(_mm_and_ps(fast, all(FINE as f32 / 4.0)), _mm_andnot_ps(fast, all(FINE as f32)));
        let steps = |d: __m128, nudge: f32| {
            let (k, fast) = (_mm_cvtps_epi32(_mm_add_ps(_mm_mul_ps(d, fine), all(nudge))), _mm_castps_si128(fast));
            _mm_or_si128(_mm_and_si128(fast, _mm_slli_epi32::<2>(k)), _mm_andnot_si128(fast, k))
        };
        _mm_storeu_si128(kx.as_mut_ptr() as *mut _, steps(dx, nudge.0));
        _mm_storeu_si128(ky.as_mut_ptr() as *mut _, steps(dy, nudge.1));
        let folded = |v: __m128, size: f32| { if out <= PIECE as f32 { return F4(v); } let v = _mm_andnot_ps(all(-0.0), v); F4(_mm_min_ps(v, _mm_sub_ps(all(size * 2.0), v))) };
        let light = corners(F4(px) * tw, F4::all(y * th)) / corners(folded(tx, w as f32) * tw, folded(ty, h as f32) * th);
        (std::array::from_fn(|i| (seen >> i & 1 == 1).then_some((kx[i], ky[i]))), light.arr())
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        let ways: [Way; 4] = std::array::from_fn(|i| way(m, (w, h), x[i], y, z[i], nudge, out));
        let to = |a: f32, size: f32, k: fn((i32, i32)) -> i32| F4::read(&std::array::from_fn::<f32, 4, _>(|i| { let v = (if a < 0.0 { x[i] } else { a }) + ways[i].map_or(0.0, |w| k(w) as f32 / FINE as f32); if out <= PIECE as f32 { v } else { v.abs().min(size * 2.0 - v.abs()) } }));
        let light = corners(F4::read(&x) * tw, F4::all(y * th)) / corners(to(-1.0, w as f32, |k| k.0) * tw, to(y, h as f32, |k| k.1) * th);
        (ways, light.arr())
    }
}
/// Weights of four neighbours in 1/64 for every step within a point (Catmull and Rom).
const TAPS: [[i8; 4]; FINE as usize] = {
    let mut o = [[0i8; 4]; FINE as usize];
    let mut i = 0;
    while i < FINE as usize {
        let t = i as f32 / FINE as f32;
        let c = [((-0.5 * t + 1.0) * t - 0.5) * t, (1.5 * t - 2.5) * t * t + 1.0, ((-1.5 * t + 2.0) * t + 0.5) * t, (0.5 * t - 0.5) * t * t];
        let mut sum = 0;
        let mut k = 0;
        while k < 4 { let v = c[k] * 64.0; let r = if v < 0.0 { (v - 0.5) as i32 } else { (v + 0.5) as i32 }; o[i][k] = r as i8; sum += r; k += 1; }
        let big = if o[i][1] >= o[i][2] { 1 } else { 2 };
        o[i][big] += (64 - sum) as i8;
        i += 1;
    }
    o
};

/// Moves rows `h0..h1` of the last picture to where they are now. `count` numbers the pictures. What comes in at the edges is marked
/// as unknown; if the picture `must_do` as it is, it goes on there as in a mirror.
#[allow(clippy::too_many_arguments)]
fn slide(last: &[u32], (w, h): (usize, usize), (h0, h1): (usize, usize), m: &Mat4, u: &Under, count: usize, out: &mut [u32], part: &mut Vec<u32>, Ways { from: ways, light }: &mut Ways, must_do: bool) {
    let cols = w.div_ceil(PIECE);
    let n = u.n;
    let (b0, b1) = (h0 / PIECE, h1.div_ceil(PIECE));
    ways.clear();
    light.clear();
    // Steps are rounded sometimes up and sometimes down. In a steady flight the same small error would add up otherwise.
    let nudge = (((count & 1023) as f32 * 0.754_878).fract() - 0.5, ((count & 1023) as f32 * 0.569_84).fract() - 0.5);
    for b in b0..b1 {
        let y = b * PIECE + PIECE / 2;
        let deep = &u.deep[(y / n).min(u.size.1 - 1) * u.size.0..][..u.size.0];
        let mut a = 0;
        while a < cols {
            // Four at a time; at the end some are reckoned that nobody needs.
            let x: [usize; 4] = std::array::from_fn(|i| (a + i) * PIECE + PIECE / 2);
            let (k, l) = ways4(m, (w, h), x.map(|x| x as f32), y as f32, x.map(|x| deep[(x / n).min(u.size.0 - 1)]), nudge, if must_do { 4.0 * LEAP } else { PIECE as f32 * 0.5 });
            ways.extend_from_slice(&k[..(cols - a).min(4)]);
            light.extend_from_slice(&l[..(cols - a).min(4)]);
            a += 4;
        }
    }
    // Not even near the window, or behind the eye: then it stays where it was.
    if must_do { for (k, l) in ways.iter_mut().zip(&mut *light) { if k.is_none() { (*k, *l) = (Some((0, 0)), 1.0); } } }
    for b in b0..b1 {
        let row = &ways[(b - b0) * cols..][..cols];
        let (ya, yb) = ((b * PIECE).max(h0), ((b + 1) * PIECE).min(h1));
        let mut a = 0;
        while a < cols {
            let k = row[a];
            // Neighbours that move alike are moved together.
            let mut long = 1;
            while a + long < cols && long < 8 && row[a + long] == k { long += 1; }
            let x = a * PIECE;
            let wide = (long * PIECE).min(w - x);
            // The brightness of the piece in the middle does for all. What is lost by rounding is spread over places and pictures.
            let share = light[(b - b0) * cols + a + long / 2];
            let share = (share.clamp(0.8, 1.25) * EVEN as f32 + ((a * 5 + b * 11 + count * 10) & 15) as f32 / 16.0) as i16;
            shift(last, (w, h), (k, share), (x, ya), (wide, yb - ya), &mut out[(ya - h0) * w + x..], w, part, must_do);
            a += long;
        }
    }
}
/// Brightness is left as it is.
pub const EVEN: i16 = 512;
/// Fetches a rectangle of the last picture that has moved by `k` and becomes brighter by `share` / `EVEN`.
#[allow(clippy::too_many_arguments)]
fn shift(last: &[u32], (w, h): (usize, usize), (k, share): (Way, i16), (x, y): (usize, usize), (cols, rows): (usize, usize), to: &mut [u32], step: usize, part: &mut Vec<u32>, must_do: bool) {
    let Some((mx, my)) = k else { for y in 0..rows { to[y * step..y * step + cols].fill(BLANK); } return };
    let (sx, sy) = (x as i32 + mx.div_euclid(FINE), y as i32 + my.div_euclid(FINE));
    let (kx, ky) = (mx.rem_euclid(FINE) as usize, my.rem_euclid(FINE) as usize);
    if kx == 0 && ky == 0 && share == EVEN && sx >= 0 && sy >= 0 && sx as usize + cols <= w && sy as usize + rows <= h {
        for y in 0..rows { to[y * step..y * step + cols].copy_from_slice(&last[(sy as usize + y) * w + sx as usize..][..cols]); }
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if cols.is_multiple_of(4) && sx >= 1 && sy >= 1 && sx as usize + cols + 2 <= w && sy as usize + rows + 2 <= h {
        let from = &last[(sy as usize - 1) * w + sx as usize - 1..];
        // Whole points need no weighing in their direction.
        let how = if ky == 0 { glide::<true, false> } else if kx == 0 { glide::<false, true> } else { glide::<true, true> };
        how(from, w, (TAPS[kx], TAPS[ky], share), (cols, rows), to, step);
        return;
    }
    // First sideways, then down. Rows are needed from one above to two below.
    let (r0, r1) = (-1, rows as i32 + 2);
    if part.len() < (rows + 3) * cols { part.resize((rows + 3) * cols, 0); }
    let mut rim = vec![];
    // Beyond the edge the picture goes on as it ends, or back again.
    let inside = |v: i32, size: usize| { let top = size as i32 - 1; (if !must_do { v } else if v < 0 { -v } else if v > top { 2 * top - v } else { v }).clamp(0, top) as usize };
    for j in r0..r1 {
        let from = &last[inside(sy + j, h) * w..][..w];
        let o = &mut part[(j - r0) as usize * cols..][..cols];
        let line = if sx >= 1 && sx as usize + cols + 2 <= w { &from[sx as usize - 1..] } else {
            rim.clear();
            rim.extend((sx - 1..sx + cols as i32 + 2).map(|x| from[inside(x, w)]));
            &rim[..]
        };
        if kx == 0 { o.copy_from_slice(&line[1..1 + cols]); } else { cubic([line, &line[1..], &line[2..], &line[3..]], TAPS[kx], EVEN, o); }
    }
    for y in 0..rows {
        let o = &mut to[y * step..y * step + cols];
        let r = |i: usize| &part[(y + i) * cols..(y + i + 1) * cols];
        cubic([r(0), r(1), r(2), r(3)], TAPS[ky], share, o);
    }
    if must_do { return; }
    // What came from beyond the edge is a guess, good only until something is seen there. Taken for known, it would be drawn
    // out into streaks while the camera glides on.
    let beyond = |s: i32, k: usize, size: usize| move |i: usize| { let p = (s + i as i32) * FINE + k as i32; p < -FINE / 2 || p > (size as i32 - 1) * FINE + FINE / 2 };
    let (off_x, off_y) = (beyond(sx, kx, w), beyond(sy, ky, h));
    for y in 0..rows {
        let all = off_y(y);
        for (x, o) in to[y * step..y * step + cols].iter_mut().enumerate() { if all || off_x(x) { *o |= BLANK; } }
    }
}
/// The same for a rectangle that lies well inside, four points wide at a time and from the top down: sideways and
/// downwards in one go, so that pairs of neighbours put together once serve twice. `from` starts one point above and to the left.
#[cfg(target_arch = "x86_64")]
fn glide<const ACROSS: bool, const DOWN: bool>(from: &[u32], w: usize, (across, down, share): ([i8; 4], [i8; 4], i16), (cols, rows): (usize, usize), to: &mut [u32], step: usize) {
    use std::arch::x86_64::*;
    if cols == 0 || rows == 0 { return; }
    assert!(cols.is_multiple_of(4) && from.len() >= (rows + 2) * w + cols + 3 && to.len() >= (rows - 1) * step + cols);
    unsafe {
        let pair = |a: i8, b: i8| _mm_set1_epi16(i16::from_le_bytes([a as u8, b as u8]));
        let (xa, xb, ya, yb) = (pair(across[0], across[1]), pair(across[2], across[3]), pair(down[0], down[1]), pair(down[2], down[3]));
        // Dividing by 64 and rounding to the nearest.
        let (part, share) = (_mm_set1_epi16(EVEN), _mm_set1_epi16(share));
        // Points 0 and 1, then 1 and 2, channel beside channel.
        let mates = _mm_set_epi8(11, 7, 10, 6, 9, 5, 8, 4, 7, 3, 6, 2, 5, 1, 4, 0);
        for x in (0..cols).step_by(4) {
            let line = |y: usize, part: __m128i| {
                let p = from.as_ptr().add(y * w + x);
                let two = |i: usize| _mm_shuffle_epi8(_mm_loadu_si128(p.add(i) as *const _), mates);
                let (a, b, c) = (two(0), two(2), _mm_shuffle_epi8(_mm_loadu_si128(p.add(3) as *const _), _mm_set_epi8(15, 11, 14, 10, 13, 9, 12, 8, 11, 7, 10, 6, 9, 5, 8, 4)));
                let sum = |a: __m128i, b: __m128i| _mm_mulhrs_epi16(_mm_add_epi16(_mm_maddubs_epi16(a, xa), _mm_maddubs_epi16(b, xb)), part);
                _mm_packus_epi16(sum(a, b), sum(b, c))
            };
            if !DOWN {
                for y in 0..rows { _mm_storeu_si128(to.as_mut_ptr().add(y * step + x) as *mut _, line(y + 1, share)); }
                continue;
            }
            let row = |y: usize| if ACROSS { line(y, part) } else { _mm_loadu_si128(from.as_ptr().add(y * w + x + 1) as *const _) };
            let (r0, r1, r2) = (row(0), row(1), row(2));
            let mut last = r2;
            let (mut a, mut b) = ((_mm_unpacklo_epi8(r0, r1), _mm_unpackhi_epi8(r0, r1)), (_mm_unpacklo_epi8(r1, r2), _mm_unpackhi_epi8(r1, r2)));
            for y in 0..rows {
                let new = row(y + 3);
                let c = (_mm_unpacklo_epi8(last, new), _mm_unpackhi_epi8(last, new));
                let sum = |a: __m128i, c: __m128i| _mm_mulhrs_epi16(_mm_add_epi16(_mm_maddubs_epi16(a, ya), _mm_maddubs_epi16(c, yb)), share);
                _mm_storeu_si128(to.as_mut_ptr().add(y * step + x) as *mut _, _mm_packus_epi16(sum(a.0, c.0), sum(a.1, c.1)));
                (a, b, last) = (b, c, new);
            }
        }
    }
}
/// Weighs four rows of points together and makes the sum brighter by `share` / `EVEN`.
pub fn cubic(r: [&[u32]; 4], k: [i8; 4], share: i16, out: &mut [u32]) {
    let n = out.len();
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        assert!(r.iter().all(|r| r.len() >= n));
        unsafe {
            let pair = |a: i8, b: i8| _mm_set1_epi16(i16::from_le_bytes([a as u8, b as u8]));
            let (ka, kb, part) = (pair(k[0], k[1]), pair(k[2], k[3]), _mm_set1_epi16(share));
            while i + 4 <= n {
                let at = |j: usize| _mm_loadu_si128(r[j].as_ptr().add(i) as *const _);
                let (a, b, c, d) = (at(0), at(1), at(2), at(3));
                let lo = _mm_add_epi16(_mm_maddubs_epi16(_mm_unpacklo_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpacklo_epi8(c, d), kb));
                let hi = _mm_add_epi16(_mm_maddubs_epi16(_mm_unpackhi_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpackhi_epi8(c, d), kb));
                _mm_storeu_si128(out.as_mut_ptr().add(i) as *mut _, _mm_packus_epi16(_mm_mulhrs_epi16(lo, part), _mm_mulhrs_epi16(hi, part)));
                i += 4;
            }
        }
    }
    for i in i..n { out[i] = cubic_plain(std::array::from_fn(|j| r[j][i]), k, share); }
}
fn cubic_plain(p: [u32; 4], k: [i8; 4], share: i16) -> u32 { let mut o = 0; for s in [0, 8, 16, 24] { let v: i32 = (0..4).map(|i| (p[i] >> s & 255) as i32 * k[i] as i32).sum(); o |= ((v * share as i32 + 0x4000 >> 15).clamp(0, 255) as u32) << s; } o }

/// Every `n`th point of a row, as many as there are.
fn pick(row: &[u32], n: usize, at: usize, out: &mut [u32]) { for (o, c) in out.iter_mut().zip(row[at..].iter().step_by(n)) { *o = *c; } }

/// What is found out about the coarse points of a row.
struct Change<'a> { /** How different they look, up to 255. */ stir: &'a mut [u8], /** How much brighter they are, in quarters of a step. */ gain: &'a mut [i16], /** How bright their places were before. */ was: &'a mut [i16], /** Those that look the same, added up in cells. */ sums: &'a mut [Sum] }
/// Tells for every coarse point how much it has changed: nothing at all, or up to 255. The rows of the coarse picture are
/// the one in question, the one above and the one below. `seen` is what is known in their places: every `n`th point from `at` on.
fn stir<const LIGHT: bool>(rows: [&[u32]; 3], seen: &[u32], n: usize, at: usize, out: &mut Change) {
    let w = rows[0].len().min((seen.len() - at).div_ceil(n));
    let mut from = 0;
    #[cfg(target_arch = "x86_64")]
    if w > 8 {
        stir_plain(rows, seen, n, at, out, 0, 1);
        from = match n { 1 => stir_fast::<1, LIGHT>(rows, seen, at, out, w), 2 => stir_fast::<2, LIGHT>(rows, seen, at, out, w), 3 => stir_fast::<3, LIGHT>(rows, seen, at, out, w), _ => stir_fast::<4, LIGHT>(rows, seen, at, out, w) };
    }
    stir_plain(rows, seen, n, at, out, from, w);
}
/// Drifting smoke changes all the time and a little everywhere, so that points of now would stand out from those before in a
/// regular pattern. It is soft by itself: where it is thick, the coarse picture is all there is to see. Where most of the
/// ground shines through, the light is spread to all points as anywhere else, and the ground stays sharp. `gain` tells where
/// the smoke stands still, if that is known.
fn smoke(now: &[u32], gain: Option<&[i16]>, stir: &mut [u8]) {
    const THIN: u8 = 150;
    let w = now.len().min(stir.len());
    let mut x = 0;
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        assert!(gain.is_none_or(|g| g.len() >= w));
        while x + 8 <= w {
            let get = |i: usize| _mm_srli_epi32::<24>(_mm_loadu_si128(now.as_ptr().add(x + i) as *const _));
            let v = _mm_packs_epi32(get(0), get(4));
            if _mm_movemask_epi8(_mm_cmpgt_epi16(v, _mm_set1_epi16(THIN as i16))) != 0 {
                let moves = match gain { Some(g) => _mm_cmpgt_epi16(_mm_abs_epi16(_mm_loadu_si128(g.as_ptr().add(x) as *const _)), _mm_set1_epi16(CALM)), None => _mm_set1_epi16(-1) };
                let v = _mm_and_si128(_mm_slli_epi16::<2>(_mm_subs_epu16(v, _mm_set1_epi16(THIN as i16))), moves);
                let to = stir.as_mut_ptr().add(x) as *mut __m128i;
                _mm_storel_epi64(to, _mm_max_epu8(_mm_loadl_epi64(to), _mm_packus_epi16(v, v)));
            }
            x += 8;
        }
    }
    for x in x..w { if gain.is_none_or(|g| g[x].abs() > CALM) { stir[x] = stir[x].max(((now[x] >> 24) as u8).saturating_sub(THIN).saturating_mul(4)); } }
}
/// Brightness of a point that has changed by less than this, in quarters of a step, has not changed.
const CALM: i16 = 5;
/// Brightness of a point, four times over.
fn bright(c: u32) -> i16 { ((c & 255) + (c >> 8 & 255) * 2 + (c >> 16 & 255)) as i16 }
fn stir_plain([now, up, down]: [&[u32]; 3], seen: &[u32], n: usize, at: usize, out: &mut Change, a: usize, b: usize) {
    let w = now.len();
    for x in a..b {
        let (c, s) = (now[x], seen[x * n + at]);
        let near = [c, now[x.max(1) - 1], now[(x + 1).min(w - 1)], up[x], down[x]];
        let mut most = 0;
        for k in [0, 8, 16] {
            let v = near.map(|c| (c >> k) as u8);
            let (hi, lo) = (v.into_iter().max().unwrap(), v.into_iter().min().unwrap());
            most = most.max(v[0].abs_diff((s >> k) as u8).saturating_sub(EASE).saturating_sub(hi - lo));
        }
        out.stir[x] = if s & BLANK != 0 { 255 } else { (most as u32 * 8).min(255) as u8 };
        let off = [0, 8, 16].map(|k| (c >> k & 255) as i16 - (s >> k & 255) as i16);
        if s & BLANK == 0 && off.iter().all(|d| d.unsigned_abs() <= EASE as u16) { let t = &mut out.sums[x / GROUP]; for i in 0..3 { t[i] += off[i]; t[i + 8] += (s >> (i * 8) & 255) as i16; } t[3] += 1; }
        out.gain[x] = if s & BLANK != 0 { 0 } else { bright(c) - bright(s) };
        out.was[x] = bright(s);
    }
}
/// The same for four points at once, from the second one to somewhere before the end; tells how far it got.
#[cfg(target_arch = "x86_64")]
fn stir_fast<const N: usize, const LIGHT: bool>([now, up, down]: [&[u32]; 3], seen: &[u32], at: usize, out: &mut Change, w: usize) -> usize {
    use std::arch::x86_64::*;
    assert!(now.len() >= w && up.len() >= w && down.len() >= w && seen.len() > (w - 1) * N + at && out.stir.len() >= w && out.gain.len() >= w && out.was.len() >= w && out.sums.len() * GROUP >= w);
    let mut x = 1;
    unsafe {
        let get = |s: &[u32], i: usize| _mm_loadu_si128(s.as_ptr().add(i) as *const _);
        let ease = _mm_set1_epi32(u32::from_ne_bytes([EASE, EASE, EASE, 255]) as i32);
        // Reading in pairs may go one point beyond the last one.
        while x + 5 <= w && (N != 2 || (x + 4) * 2 + at <= seen.len()) {
            let c = get(now, x);
            let s = match N {
                1 => get(seen, x + at),
                2 => _mm_castps_si128(_mm_shuffle_ps::<0b10_00_10_00>(_mm_castsi128_ps(get(seen, x * 2 + at)), _mm_castsi128_ps(get(seen, x * 2 + at + 4)))),
                _ => { let p = |i: usize| *seen.get_unchecked((x + i) * N + at) as i32; _mm_set_epi32(p(3), p(2), p(1), p(0)) }
            };
            let off = _mm_subs_epu8(_mm_or_si128(_mm_subs_epu8(c, s), _mm_subs_epu8(s, c)), ease);
            let blank = _mm_srai_epi32::<31>(s);
            // Mostly nothing has changed, and then no neighbours have to be asked.
            let any = _mm_or_si128(off, blank);
            // Points that look the same tell how the light changes.
            let calm = _mm_cmpeq_epi32(any, _mm_setzero_si128());
            let (p, q) = (_mm_and_si128(_mm_or_si128(_mm_and_si128(c, _mm_set1_epi32(0xffffff)), _mm_set1_epi32(1 << 24)), calm), _mm_and_si128(s, calm));
            let less = _mm_set1_epi16(i16::from_le_bytes([1, 255]));
            let sum = out.sums.as_mut_ptr().add(x / GROUP) as *mut __m128i;
            _mm_storeu_si128(sum, _mm_add_epi16(_mm_loadu_si128(sum), _mm_add_epi16(_mm_maddubs_epi16(_mm_unpacklo_epi8(p, q), less), _mm_maddubs_epi16(_mm_unpackhi_epi8(p, q), less))));
            let was = _mm_add_epi16(_mm_unpacklo_epi8(q, _mm_setzero_si128()), _mm_unpackhi_epi8(q, _mm_setzero_si128()));
            _mm_storeu_si128(sum.add(1), _mm_add_epi16(_mm_loadu_si128(sum.add(1)), was));
            // How bright it is matters only for shadows.
            if LIGHT {
            let light = |v: __m128i| _mm_madd_epi16(_mm_maddubs_epi16(v, _mm_set1_epi32(0x00010201)), _mm_set1_epi16(1));
            let was = light(s);
            let both = _mm_packs_epi32(_mm_andnot_si128(blank, _mm_sub_epi32(light(c), was)), was);
            _mm_storel_epi64(out.gain.as_mut_ptr().add(x) as *mut _, both);
            _mm_storel_epi64(out.was.as_mut_ptr().add(x) as *mut _, _mm_srli_si128::<8>(both));
            }
            if _mm_testz_si128(any, any) == 0 {
                let (l, r, u, d) = (get(now, x - 1), get(now, x + 1), get(up, x), get(down, x));
                let hi = _mm_max_epu8(_mm_max_epu8(c, _mm_max_epu8(l, r)), _mm_max_epu8(u, d));
                let lo = _mm_min_epu8(_mm_min_epu8(c, _mm_min_epu8(l, r)), _mm_min_epu8(u, d));
                let v = _mm_subs_epu8(off, _mm_sub_epi8(hi, lo));
                let m = _mm_set1_epi32(255);
                let v = _mm_max_epu8(_mm_max_epu8(v, _mm_srli_epi32::<8>(v)), _mm_srli_epi32::<16>(v));
                let v = _mm_min_epi32(_mm_slli_epi32::<3>(_mm_and_si128(v, m)), m);
                let v = _mm_or_si128(v, _mm_and_si128(blank, m));
                let v = _mm_packus_epi16(_mm_packs_epi32(v, v), v);
                (out.stir.as_mut_ptr().add(x) as *mut i32).write_unaligned(_mm_cvtsi128_si32(v));
            } else { (out.stir.as_mut_ptr().add(x) as *mut i32).write_unaligned(0); }
            x += 4;
        }
    }
    x
}

/// How much brighter the points of a cell have become that look the same as before, twice blue, green, red and how many
/// there are; and in the same order how bright they were.
type Sum = [i16; 16];
/// How the light changes in a cell, as a share of what there was (blue, green, red).
#[derive(Clone, Copy, Default)]
struct Tone { /** Change with every picture. */ rate: [f32; 3], /** The same on average since those points were drawn that are measured now. */ mean: [f32; 3], /** What the points of the cell have not got yet. */ owed: [f32; 3], /** What they get now. */ give: [f32; 3] }
impl Tone {
    /// Learns from the points drawn just now what was missing since they were drawn before, `age` pictures ago. Tells
    /// whether there is anything to give: that takes time, so it is put off until it amounts to something.
    fn follow(&mut self, s: &Sum, age: f32) -> bool {
        let (count, share) = ((s[3] + s[7]) as f32, 2.0 / (age + 1.0));
        let mut most = 0.0f32;
        for i in 0..3 {
            let was = (s[i + 8] as f32 + s[i + 12] as f32).max(count * 6.0);
            // Less than half a step may as well be chance, on water for example.
            let more = (s[i] + s[i + 4]) as f32;
            let more = more.signum() * (more.abs() - count * 0.4).max(0.0);
            self.rate[i] = if count < 6.0 { self.mean[i] * 0.9 } else { self.mean[i] + (more / was - self.owed[i]) / age };
            self.mean[i] += (self.rate[i] - self.mean[i]) * share;
            self.owed[i] += self.rate[i];
            most = most.max(self.owed[i].abs() * was);
        }
        let any = count >= 6.0 && most > 0.6 * count;
        self.give = if any { std::mem::take(&mut self.owed) } else { [0.0; 3] };
        any
    }
}
/// Makes row `y` brighter or darker. `by` holds the change, in shares of 1/`SLOW`, at places `wide` points apart, the first
/// of which is `from`; between them it changes evenly. All of them lie within `span`. Parts of a step are spread over the
/// points and, with `count`, over the pictures.
fn tint(row: &mut [u32], by: &[[i16; 4]], span: (i16, i16), wide: usize, from: usize, y: usize, count: usize) {
    const SPREAD: [[u8; 4]; 2] = [[16, 144, 48, 176], [208, 80, 240, 112]];
    let spread = SPREAD[y & 1].map(|s| s.wrapping_add((count * 159) as u8) as i16);
    // The change is often so small that no point of this row gets any of it this time.
    let most = |v: i16| (v as i32 >> 1) as i16;
    if spread.iter().all(|s| s + most(span.0) > 0 && s + most(span.1) < 255) { return; }
    let w = row.len();
    // The last stretch and the one before the first place are even.
    let mut go = |x0: usize, x1: usize, a: [i16; 4], b: [i16; 4]| {
        if a == [0; 4] && b == [0; 4] || x0 >= x1 { return; }
        let (x1, step): (usize, [i16; 4]) = (x1.min(w), std::array::from_fn(|i| ((b[i] as i32 - a[i] as i32) / wide as i32) as i16));
        let mut x = x0;
        #[cfg(target_arch = "x86_64")]
        unsafe {
            use std::arch::x86_64::*;
            let two = |a: [i16; 4], b: [i16; 4]| _mm_set_epi16(b[3], b[2], b[1], b[0], a[3], a[2], a[1], a[0]);
            let at = |k: usize| -> [i16; 4] { std::array::from_fn(|i| a[i] + step[i] * k as i16) };
            let (mut lo, mut hi) = (two(at(0), at(1)), two(at(2), at(3)));
            let bit = |k: usize| { let s = spread[x0 + k & 3]; [s, s, s, 0] };
            let (bits_lo, bits_hi) = (two(bit(0), bit(1)), two(bit(2), bit(3)));
            let on = { let s = step.map(|s| s * 4); two(s, s) };
            let zero = _mm_setzero_si128();
            while x + 4 <= x1 {
                let p = row.as_mut_ptr().add(x) as *mut __m128i;
                let v = _mm_loadu_si128(p);
                let part = |v: __m128i, by: __m128i, bits: __m128i| _mm_add_epi16(v, _mm_srai_epi16::<8>(_mm_add_epi16(_mm_mulhi_epi16(_mm_slli_epi16::<7>(v), by), bits)));
                _mm_storeu_si128(p, _mm_packus_epi16(part(_mm_unpacklo_epi8(v, zero), lo, bits_lo), part(_mm_unpackhi_epi8(v, zero), hi, bits_hi)));
                (lo, hi) = (_mm_add_epi16(lo, on), _mm_add_epi16(hi, on));
                x += 4;
            }
        }
        for x in x..x1 {
            let mut o = row[x] & 0xff000000;
            for i in 0..3 {
                let v = (row[x] >> (i * 8) & 255) as i32;
                let by = a[i] as i32 + step[i] as i32 * (x - x0) as i32;
                o |= ((v + ((v * 128 * by >> 16) + spread[x & 3] as i32 >> 8)).clamp(0, 255) as u32) << (i * 8);
            }
            row[x] = o;
        }
    };
    let Some((first, last)) = by.first().zip(by.last()) else { return };
    go(0, from.min(w), *first, *first);
    for (g, k) in by.windows(2).enumerate() { go(from + g * wide, from + (g + 1) * wide, k[0], k[1]); }
    go(from + (by.len() - 1) * wide, w, *last, *last);
}

/// One step of 255 for nine points, each of them counted four times.
const STEP: i16 = 36;
/// A change around a point that is left out.
const REST: i16 = STEP * 4;
/// Tells for every group whether any of its points has changed enough for its surroundings to have.
fn loud(gain: &[i16], out: &mut [bool]) {
    for (g, o) in out.iter_mut().enumerate() { *o = gain[g * GROUP..][..GROUP].iter().fold(0, |m, v| m.max(v.unsigned_abs())) > REST as u16 / 9; }
}
/// How much brighter or darker the surroundings of every coarse point have become, as shares of 1/`UNIT` of what they
/// were. A shadow or a cloud changes everything around by about the same share; what is only noise goes up here
/// and down there, and counts for nothing. The last bit of a change is left out: so there is no border between places
/// with more and with less of it. All rows have `EDGE` spare points on each side. `loud` tells in which groups anything
/// is worth looking at, from the one before the first on; `lit` gets the groups to which there is something to give.
fn lift(gain: [&[i16]; 3], was: [&[i16]; 3], loud: [&[bool]; 3], w: usize, out: &mut [i16], lit: &mut [bool]) {
    let groups = w.div_ceil(GROUP);
    assert!(gain.iter().chain(&was).all(|r| r.len() >= w + 2 * EDGE) && out.len() >= w + 2 * EDGE && loud.iter().all(|l| l.len() == groups + 2));
    lit.fill(false);
    for g in 0..groups {
        let x = EDGE + g * GROUP;
        if !loud.iter().any(|l| l[g] | l[g + 1] | l[g + 2]) { out[x..x + GROUP].fill(0); continue; }
        #[cfg(target_arch = "x86_64")]
        unsafe {
            use std::arch::x86_64::*;
            let get = |r: &[i16], x: usize| _mm_loadu_si128(r.as_ptr().add(x) as *const _);
            let nine = |r: [&[i16]; 3], f: &dyn Fn(__m128i) -> __m128i| {
                let mut sum = _mm_setzero_si128();
                for r in r { for x in [x - 1, x, x + 1] { sum = _mm_add_epi16(sum, f(get(r, x))); } }
                sum
            };
            let to = out.as_mut_ptr().add(x) as *mut __m128i;
            let more = nine(gain, &|v| v);
            let size = _mm_abs_epi16(more);
            if _mm_movemask_epi8(_mm_cmpgt_epi16(size, _mm_set1_epi16(REST))) == 0 { _mm_storeu_si128(to, _mm_setzero_si128()); continue; }
            let all = nine(gain, &|v| _mm_abs_epi16(v));
            // Half of what goes this way and that is taken off, so all of it if there is as much of both.
            let firm = _mm_subs_epu16(size, _mm_add_epi16(_mm_srli_epi16::<1>(all), _mm_set1_epi16(REST / 2)));
            let more = _mm_sign_epi16(_mm_add_epi16(firm, firm), more);
            let base = _mm_max_epi16(nine(was, &|v| v), _mm_set1_epi16(STEP * 4));
            let share = |a: __m128i, b: __m128i| {
                let q = _mm_mul_ps(_mm_div_ps(_mm_cvtepi32_ps(_mm_cvtepi16_epi32(a)), _mm_cvtepi32_ps(_mm_cvtepi16_epi32(b))), _mm_set1_ps(UNIT));
                _mm_cvttps_epi32(_mm_max_ps(_mm_min_ps(q, _mm_set1_ps(1.9 * UNIT)), _mm_set1_ps(-0.9 * UNIT)))
            };
            let q = _mm_packs_epi32(share(more, base), share(_mm_srli_si128::<8>(more), _mm_srli_si128::<8>(base)));
            _mm_storeu_si128(to, q);
            if _mm_testz_si128(q, q) != 0 { continue; }
        }
        #[cfg(not(target_arch = "x86_64"))]
        lift_plain(gain, was, x, out);
        // The last point of a group has a say in the next one.
        for l in lit[g..].iter_mut().take(2) { *l = true; }
    }
    out[EDGE + w..].fill(0);
    // The edges of the picture go on outwards.
    out[EDGE - 1] = out[EDGE];
    out[EDGE + w] = out[EDGE + w - 1];
}
#[cfg(any(test, not(target_arch = "x86_64")))]
fn lift_plain(gain: [&[i16]; 3], was: [&[i16]; 3], x: usize, out: &mut [i16]) {
    let nine = |r: [&[i16]; 3], x: usize, f: &dyn Fn(i16) -> i16| -> i16 { r.iter().map(|r| f(r[x - 1]) + f(r[x]) + f(r[x + 1])).sum() };
    let more: [i16; GROUP] = std::array::from_fn(|i| nine(gain, x + i, &|v| v));
    let any = more.iter().any(|m| m.abs() > REST);
    for i in 0..GROUP {
        let all = nine(gain, x + i, &i16::abs);
        let firm = (more[i].abs() - (all >> 1) - REST / 2).max(0) * 2 * more[i].signum();
        out[x + i] = if any { (firm as f32 / nine(was, x + i, &|v| v).max(144) as f32 * UNIT).clamp(-0.9 * UNIT, 1.9 * UNIT) as i16 } else { 0 };
    }
}
/// Parts of a step, in sixteenths, that are added before the rest is cut off: another one for every point and picture.
fn spread(x: usize, y: usize, count: usize) -> [i16; 4] {
    const BASE: [[usize; 4]; 2] = [[1, 9, 3, 11], [13, 5, 15, 7]];
    std::array::from_fn(|i| ((BASE[y & 1][x + i & 3] + count * 10) & 15) as i16)
}
/// Brings a group of points into the light of now: `q` holds the change around the coarse points of the rows above and
/// below, `f` of `n` the way from the first down.
fn relight(q: [&[i16; GROUP + 1]; 2], (f, n): (usize, usize), bits: [i16; 4], out: &mut [u32]) {
    assert!(out.len() == GROUP * n && n <= 4);
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let get = |r: &[i16; GROUP + 1], i: usize| _mm_loadu_si128(r.as_ptr().add(i) as *const _);
        let part = |a: __m128i, b: __m128i, k: usize| if k == 0 { a } else { _mm_add_epi16(a, _mm_mulhrs_epi16(_mm_sub_epi16(b, a), _mm_set1_epi16((k * 32768 / n) as i16))) };
        let (a, b) = (part(get(q[0], 0), get(q[1], 0), f), part(get(q[0], 1), get(q[1], 1), f));
        // What each point of the group gets.
        let mut by = [0i16; GROUP * 4];
        let mut put = |i: usize, v: __m128i| _mm_storeu_si128(by.as_mut_ptr().add(i * 8) as *mut _, v);
        match n {
            2 => { let m = part(a, b, 1); put(0, _mm_unpacklo_epi16(a, m)); put(1, _mm_unpackhi_epi16(a, m)); }
            4 => {
                let (p, m, r) = (part(a, b, 1), part(a, b, 2), part(a, b, 3));
                let (l0, h0, l1, h1) = (_mm_unpacklo_epi16(a, p), _mm_unpackhi_epi16(a, p), _mm_unpacklo_epi16(m, r), _mm_unpackhi_epi16(m, r));
                put(0, _mm_unpacklo_epi32(l0, l1)); put(1, _mm_unpackhi_epi32(l0, l1)); put(2, _mm_unpacklo_epi32(h0, h1)); put(3, _mm_unpackhi_epi32(h0, h1));
            }
            _ => {
                let mut of = [[0i16; 8]; 4];
                for (k, o) in of.iter_mut().enumerate().take(n) { _mm_storeu_si128(o.as_mut_ptr() as *mut _, part(a, b, k)); }
                for i in 0..GROUP { for k in 0..n { by[i * n + k] = of[k][i]; } }
            }
        }
        let bits = { let b = |i: usize| bits[i] as i64 * 0x0000_0001_0001_0001; [_mm_set_epi64x(b(1), b(0)), _mm_set_epi64x(b(3), b(2))] };
        let (zero, first, second) = (_mm_setzero_si128(), _mm_set_epi8(-1, -1, 3, 2, 3, 2, 3, 2, -1, -1, 1, 0, 1, 0, 1, 0), _mm_set_epi8(-1, -1, 7, 6, 7, 6, 7, 6, -1, -1, 5, 4, 5, 4, 5, 4));
        for x in (0..GROUP * n).step_by(4) {
            let p = out.as_mut_ptr().add(x) as *mut __m128i;
            let (v, by) = (_mm_loadu_si128(p), _mm_loadl_epi64(by.as_ptr().add(x) as *const _));
            let go = |v: __m128i, by: __m128i, bits: __m128i| _mm_add_epi16(v, _mm_srai_epi16::<4>(_mm_add_epi16(_mm_mulhi_epi16(_mm_slli_epi16::<7>(v), by), bits)));
            let (l, h) = (go(_mm_unpacklo_epi8(v, zero), _mm_shuffle_epi8(by, first), bits[0]), go(_mm_unpackhi_epi8(v, zero), _mm_shuffle_epi8(by, second), bits[1]));
            _mm_storeu_si128(p, _mm_packus_epi16(l, h));
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    relight_plain(q, (f, n), bits, out);
}
#[cfg(any(test, not(target_arch = "x86_64")))]
fn relight_plain(q: [&[i16; GROUP + 1]; 2], (f, n): (usize, usize), bits: [i16; 4], out: &mut [u32]) {
    let part = |a: i32, b: i32, k: usize| a + (((b - a) * (k * 32768 / n) as i32 + 0x4000) >> 15);
    for (x, o) in out.iter_mut().enumerate() {
        let at = |i: usize| part(q[0][i] as i32, q[1][i] as i32, f);
        let by = part(at(x / n), at(x / n + 1), x % n);
        let mut c = *o & 0xff000000;
        for s in [0, 8, 16] { let v = (*o >> s & 255) as i32; c |= ((v + ((v * 128 * by >> 16) + bits[x & 3] as i32 >> 4)).clamp(0, 255) as u32) << s; }
        *o = c;
    }
}

/// The greatest change of a coarse point and its eight neighbours. All rows have `EDGE` spare points on each side.
fn spill(stir: [&[u8]; 3], w: usize, out: &mut [u8]) {
    let mut x = EDGE;
    let end = EDGE + w;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        assert!(stir.iter().all(|s| s.len() >= w + 2 * EDGE) && out.len() >= w + 2 * EDGE);
        unsafe {
            while x + 16 < end + EDGE && x < end {
                let mut m = _mm_setzero_si128();
                for s in stir { for d in [x - 1, x, x + 1] { m = _mm_max_epu8(m, _mm_loadu_si128(s.as_ptr().add(d) as *const _)); } }
                _mm_storeu_si128(out.as_mut_ptr().add(x) as *mut _, m);
                x += 16;
            }
        }
    }
    for x in x..end { out[x] = stir.iter().map(|s| s[x - 1].max(s[x]).max(s[x + 1])).max().unwrap(); }
    out[end..].fill(0);
    // The edges of the picture go on outwards.
    out[EDGE - 1] = out[EDGE];
    (out[end], out[end + 1]) = (out[end - 1], out[end - 1]);
}

/// Colours between two coarse rows and their trust in what was seen before, stretched to the grain of the window. Each row
/// comes with its doubts; `x` is the first coarse point (there may be none), `f` of `n` the way from the first row down.
fn mingle(a: (&[u32], &[u8]), b: (&[u32], &[u8]), x: i32, (f, n): (usize, usize), out: &mut [u32]) {
    let w = a.0.len();
    let get = |r: (&[u32], &[u8]), i: i32| { let c = i.clamp(0, w as i32 - 1) as usize; r.0[c] & 0xffffff | ((255 - r.1[c + EDGE]) as u32) << 24 };
    let mut line = [0u32; GROUP + 4];
    for (i, o) in line.iter_mut().enumerate().take(GROUP + 1) { let i = x + i as i32; *o = get(a, i); if f > 0 { *o = lerp1(*o, get(b, i), f, n); } }
    let mut x = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        assert!(out.len() >= GROUP * n);
        unsafe {
            let k = |f: usize| { let k = (f * 64 + n / 2) / n; _mm_set1_epi16(i16::from_le_bytes([64 - k as u8, k as u8])) };
            let get = |i: usize| _mm_loadu_si128(line.as_ptr().add(i) as *const _);
            while x + 4 <= GROUP {
                let (a, b) = (get(x), get(x + 1));
                let put = |i: usize, v: __m128i, to: &mut [u32]| _mm_storeu_si128(to.as_mut_ptr().add(x * n + i * 4) as *mut _, v);
                match n {
                    2 => { let m = _mm_avg_epu8(a, b); put(0, _mm_unpacklo_epi32(a, m), out); put(1, _mm_unpackhi_epi32(a, m), out); }
                    3 => {
                        let (p, q) = (lerp(a, b, k(1)), lerp(a, b, k(2)));
                        // a0 p0 q0 a1 | p1 q1 a2 p2 | q2 a3 p3 q3
                        put(0, _mm_unpacklo_epi64(_mm_unpacklo_epi32(a, p), _mm_unpacklo_epi32(q, _mm_shuffle_epi32::<1>(a))), out);
                        put(1, _mm_unpacklo_epi64(_mm_unpacklo_epi32(_mm_shuffle_epi32::<1>(p), _mm_shuffle_epi32::<1>(q)), _mm_unpackhi_epi32(a, p)), out);
                        put(2, _mm_unpacklo_epi64(_mm_unpackhi_epi32(q, _mm_srli_si128::<4>(a)), _mm_srli_si128::<8>(_mm_unpackhi_epi32(p, q))), out);
                    }
                    _ => {
                        let m = _mm_avg_epu8(a, b);
                        let (p, q) = (lerp(a, b, k(1)), lerp(a, b, k(3)));
                        let (ap, mq, bp, nq) = (_mm_unpacklo_epi32(a, p), _mm_unpacklo_epi32(m, q), _mm_unpackhi_epi32(a, p), _mm_unpackhi_epi32(m, q));
                        put(0, _mm_unpacklo_epi64(ap, mq), out); put(1, _mm_unpackhi_epi64(ap, mq), out); put(2, _mm_unpacklo_epi64(bp, nq), out); put(3, _mm_unpackhi_epi64(bp, nq), out);
                    }
                }
                x += 4;
            }
        }
    }
    for x in x..GROUP { for i in 0..n { out[x * n + i] = lerp1(line[x], line[x + 1], i, n); } }
}
fn lerp1(a: u32, b: u32, f: usize, n: usize) -> u32 { let k = ((f * 64 + n / 2) / n) as u32; let mut o = 0; for s in [0, 8, 16, 24] { o |= (((a >> s & 255) * (64 - k) + (b >> s & 255) * k + 32) >> 6) << s; } o }
/// Mixes four points; the weights are pairs of bytes in 1/64.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn lerp(a: std::arch::x86_64::__m128i, b: std::arch::x86_64::__m128i, k: std::arch::x86_64::__m128i) -> std::arch::x86_64::__m128i {
    use std::arch::x86_64::*;
    unsafe {
        let half = _mm_set1_epi16(32);
        let f = |v: __m128i| _mm_srli_epi16::<6>(_mm_add_epi16(_mm_maddubs_epi16(v, k), half));
        _mm_packus_epi16(f(_mm_unpacklo_epi8(a, b)), f(_mm_unpackhi_epi8(a, b)))
    }
}

/// Coarse points `a..b` put into a row that has not changed otherwise, mixed with what was there.
fn fresh(low: &[u32], (a, b): (usize, usize), n: usize, at: usize, row: &mut [u32]) {
    let b = b.min((row.len() - at).div_ceil(n));
    let mut x = a;
    #[cfg(target_arch = "x86_64")]
    if n == 2 {
        use std::arch::x86_64::*;
        assert!(low.len() >= b);
        unsafe {
            let k = _mm_set1_epi16(i16::from_le_bytes([(128 - STAY) as u8, STAY as u8]));
            let half = _mm_set1_epi16(64);
            while x + 4 <= b && (x + 4) * 2 + at <= row.len() {
                let p = row.as_mut_ptr().add(x * 2 + at) as *mut f32;
                let (h0, h1) = (_mm_loadu_ps(p), _mm_loadu_ps(p.add(4)));
                let h = _mm_castps_si128(_mm_shuffle_ps::<0b10_00_10_00>(h0, h1));
                let other = _mm_shuffle_ps::<0b11_01_11_01>(h0, h1);
                let c = _mm_loadu_si128(low.as_ptr().add(x) as *const _);
                let go = |v: __m128i| _mm_srli_epi16::<7>(_mm_add_epi16(_mm_maddubs_epi16(v, k), half));
                let m = _mm_castsi128_ps(_mm_and_si128(_mm_packus_epi16(go(_mm_unpacklo_epi8(c, h)), go(_mm_unpackhi_epi8(c, h))), _mm_set1_epi32(0xffffff)));
                _mm_storeu_ps(p, _mm_unpacklo_ps(m, other));
                _mm_storeu_ps(p.add(4), _mm_unpackhi_ps(m, other));
                x += 4;
            }
        }
    }
    for x in x..b {
        let (c, h) = (low[x], row[x * n + at]);
        // Two channels at a time.
        let k = STAY as u32;
        let rb = ((c & 0xff00ff) * (128 - k) + (h & 0xff00ff) * k + 0x400040) >> 7 & 0xff00ff;
        let g = ((c & 0x00ff00) * (128 - k) + (h & 0x00ff00) * k + 0x4000) >> 7 & 0x00ff00;
        row[x * n + at] = rb | g;
    }
}
/// Puts the new over the old: `new` carries trust in the old in its top byte. Of points drawn just now, every `fresh`th one
/// from the first on, most is taken from the new picture in any case.
fn blend(new: &[u32], fresh: Option<usize>, out: &mut [u32]) {
    let w = out.len();
    let mut x = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        assert!(new.len() >= w);
        // The pattern of fresh points repeats after twelve points for any grain.
        let mut keep = [[128i16; 8]; 6];
        if let Some(n) = fresh { for i in (0..12).step_by(n) { for c in 0..4 { keep[i / 2][i % 2 * 4 + c] = STAY as i16; } } }
        unsafe {
            let zero = _mm_setzero_si128();
            let (all_lo, all_hi) = (_mm_set_epi8(-1, 7, -1, 7, -1, 7, -1, 7, -1, 3, -1, 3, -1, 3, -1, 3), _mm_set_epi8(-1, 15, -1, 15, -1, 15, -1, 15, -1, 11, -1, 11, -1, 11, -1, 11));
            let (one, half) = (_mm_set1_epi16(1), _mm_set1_epi16(64));
            let k: [__m128i; 6] = std::array::from_fn(|i| _mm_loadu_si128(keep[i].as_ptr() as *const _));
            let mut g = 0;
            while x + 4 <= w {
                let (u, h) = (_mm_loadu_si128(new.as_ptr().add(x) as *const _), _mm_loadu_si128(out.as_ptr().add(x) as *const _));
                let part = |u8_: __m128i, h8: __m128i, all: __m128i, k: __m128i| {
                    let t = _mm_srli_epi16::<1>(_mm_add_epi16(_mm_shuffle_epi8(u, all), one));
                    let t = if fresh.is_some() { _mm_srli_epi16::<7>(_mm_mullo_epi16(t, k)) } else { t };
                    _mm_add_epi16(u8_, _mm_srai_epi16::<7>(_mm_add_epi16(_mm_mullo_epi16(_mm_sub_epi16(h8, u8_), t), half)))
                };
                let lo = part(_mm_unpacklo_epi8(u, zero), _mm_unpacklo_epi8(h, zero), all_lo, k[g * 2]);
                let hi = part(_mm_unpackhi_epi8(u, zero), _mm_unpackhi_epi8(h, zero), all_hi, k[g * 2 + 1]);
                _mm_storeu_si128(out.as_mut_ptr().add(x) as *mut _, _mm_and_si128(_mm_packus_epi16(lo, hi), _mm_set1_epi32(0xffffff)));
                x += 4;
                g = if g == 2 { 0 } else { g + 1 };
            }
        }
    }
    for x in x..w {
        let mut t = ((new[x] >> 24) as i32 + 1) >> 1;
        if fresh.is_some_and(|n| x % n == 0) { t = t * STAY >> 7; }
        let mut o = 0;
        for s in [0, 8, 16] { let (u, h) = ((new[x] >> s & 255) as i32, (out[x] >> s & 255) as i32); o |= ((u + ((h - u) * t + 64 >> 7)) as u32 & 255) << s; }
        out[x] = o;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::finish::corner;
    use super::super::super::cam::Camera;
    use super::super::super::ground::Ground;
    use glam::Vec3;
    use mundarium_sim::util::Rng;

    /// Draws the points of a coarse picture whose colour and inverse distance `f` tells for a point of the window.
    fn draw(l: &mut Loom, v: &View, (w, h): (usize, usize), n: usize, f: impl Fn(f32, f32) -> ([f32; 3], f32)) -> Grain {
        l.set((w as u32, h as u32), n);
        let g = l.grain(n, v);
        let lw = w.div_ceil(n);
        for (i, (c, z)) in l.low.iter_mut().zip(&mut l.deep).enumerate() {
            let (v, far) = f((i % lw * n + g.at.0) as f32 + 0.5, (i / lw * n + g.at.1) as f32 + 0.5);
            *c = pack(v); *z = far;
        }
        g
    }
    fn pack(v: [f32; 3]) -> u32 { let q = v.map(|v| (v + 0.5).clamp(0.0, 255.0) as u32); q[0] | q[1] << 8 | q[2] << 16 }
    fn off(a: u32, b: u32) -> i32 { [0, 8, 16].into_iter().map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs()).max().unwrap() }
    fn view((w, h): (usize, usize), at: Vec2, dist: f32) -> View {
        let g = Ground::new(256, 256);
        let mut c = Camera::new(vec2(256.0, 256.0));
        (c.at, c.dist) = (at, dist);
        c.settle(&g, 10.0);
        c.view(vec2(w as f32, h as f32))
    }
    /// A picture full of small detail, none of which a coarse one can show.
    fn stones(x: f32, y: f32) -> [f32; 3] { let k = ((x * 0.9).sin() * (y * 1.1).cos() + (x * 0.31 + y * 0.17).sin()) * 45.0; [90.0 + k, 120.0 + k * 1.2, 100.0 - k * 0.8] }

    #[test]
    fn a_still_picture_becomes_as_sharp_as_the_window() {
        let size = (203, 131);
        let pool = Pool::new(3);
        for n in 2..=4 {
            let v = view(size, vec2(128.0, 128.0), 60.0);
            let (mut l, mut out) = (Loom::default(), vec![0u32; size.0 * size.1]);
            for _ in 0..Loom::whole(n) { draw(&mut l, &v, size, n, |x, y| (stones(x, y), 0.02)); l.weave(&v, &mut out, &pool, &|_, _, _, _| {}); }
            let bad = out.iter().enumerate().filter(|(i, c)| off(**c, pack(stones((i % size.0) as f32 + 0.5, (i / size.0) as f32 + 0.5))) > 3).count();
            assert!(bad == 0, "{bad} points are wrong with one of {n}");
        }
    }
    /// Evening falls slowly: nowhere may the points drawn just now stand out from those drawn before.
    /// What the edge of a wall looks like in a picture whose points were drawn at different times, and what must not change.
    #[test]
    fn dots_go_and_lines_stay() {
        let (dark, light) = (0x14283c_u32, 0xc8b4a0_u32);
        let half = |s: u32| ((dark >> s & 255) + (light >> s & 255)) as i32 / 2;
        let show = |f: &dyn Fn(usize, usize) -> bool| {
            let rows: Vec<Vec<u32>> = (0..5).map(|y| (0..24).map(|x| if f(x, y) { light } else { dark } | 0x7f00_0000).collect()).collect();
            let mut to = vec![0; 24];
            calm([&rows[1], &rows[2], &rows[3]], &mut to, (0, 24), 0);
            (rows[2].clone(), to)
        };
        let middling = |c: u32| [0, 8, 16].iter().all(|s| ((c >> s & 255) as i32 - half(*s)).abs() < 8);
        // Every other row of the edge shows the wall, or every point of a cloud belongs to another moment.
        for y in [0, 1] {
            let (_, to) = show(&|x, r| x > 12 || x == 12 && (r + y) % 2 == 0);
            assert!(middling(to[12]) && to[11] == dark | 0x7f00_0000 && to[13] == light | 0x7f00_0000, "an edge stays dotted: {:06x} {:06x} {:06x}", to[11], to[12], to[13]);
            let (_, to) = show(&|x, r| (x + r + y) % 2 == 0);
            assert!(to[1..23].iter().all(|c| middling(*c)), "a chessboard stays: {:06x} {:06x}", to[7], to[8]);
        }
        for (name, f) in [("a level line", (&|_: usize, y: usize| y == 2) as &dyn Fn(usize, usize) -> bool), ("an upright one", &|x, _| x == 9), ("an edge", &|x, _| x > 9), ("a step", &|x, y| x > 9 + 5 * (y / 3)), ("a corner", &|x, y| x > 9 && y >= 2)] {
            let (was, to) = show(f);
            assert!(was == to, "{name} has changed");
        }
        // A line that climbs by one point at a time gets weaker, but it is still there.
        let (_, to) = show(&|x, y| x == y + 8);
        assert!(middling(to[10]) && to[9] == dark | 0x7f00_0000, "a slanted line is gone: {:06x}", to[10]);
    }

    #[test]
    fn slow_changes_of_light_leave_no_pattern() {
        let size = (256, 160);
        let pool = Pool::new(2);
        for n in 2..=4 {
            let v = view(size, vec2(128.0, 128.0), 60.0);
            let (mut l, mut out) = (Loom::default(), vec![0u32; size.0 * size.1]);
            let mut g = Grain::ALL;
            // The fastest dusk takes 140 steps within ten seconds, in the middle of it a third of a step a picture.
            let at = |t: i32, x: f32| 180.0 - 0.4 * t as f32 + x * 0.05;
            for t in 0..240 { g = draw(&mut l, &v, size, n, |x, _| ([at(t, x), at(t, x) * 0.8, at(t, x) * 0.5], 0.02)); l.weave(&v, &mut out, &pool, &|_, _, _, _| {}); }
            let (mut fresh, mut other) = ((0.0, 0.0), (0.0, 0.0));
            for y in 0..size.1 { for x in 0..size.0 {
                let e = (out[y * size.0 + x] & 255) as f32 - at(239, x as f32 + 0.5);
                assert!(e.abs() < 5.0, "one of {n}: {x} {y} is wrong by {e}");
                let s = if x % n == g.at.0 && y % n == g.at.1 { &mut fresh } else { &mut other };
                *s = (s.0 + e, s.1 + 1.0);
            } }
            let step: f32 = other.0 / other.1 - fresh.0 / fresh.1;
            assert!(step.abs() < 1.6, "one of {n}: new points stand out by {step}");
        }
    }
    /// When the camera glides over the land, what is on it moves along and stays sharper than one coarse picture.
    #[test]
    fn the_picture_follows_the_camera() {
        let size = (320, 200);
        let pool = Pool::new(3);
        let land = |v: &View, x: f32, y: f32| -> ([f32; 3], f32) {
            let d = v.ray(vec2(x, y));
            let p: Vec3 = v.eye + d * (-v.eye.y / d.y);
            let k = ((p.x * 5.1).sin() + (p.z * 4.3).cos()) * 30.0;
            ([100.0 + k, 110.0 + k, 90.0 + k * 0.7], 1.0 / (p - v.eye).dot(v.fwd))
        };
        for n in 2..=4 {
            let (mut l, mut out) = (Loom::default(), vec![0u32; size.0 * size.1]);
            let mut err = (0.0f64, 0.0f64);
            for t in 0..60 {
                let v = view(size, vec2(100.0 + t as f32 * 0.11, 120.0 - t as f32 * 0.05), 40.0);
                draw(&mut l, &v, size, n, |x, y| land(&v, x, y));
                l.weave(&v, &mut out, &pool, &|_, _, _, _| {});
                if t < 40 { continue; }
                let g = Grain { n, at: turn(n, t) };
                let lw = size.0.div_ceil(n);
                for y in (4..size.1 - 8).step_by(3) { for x in (4..size.0 - 8).step_by(3) {
                    let c = pack(land(&v, x as f32 + 0.5, y as f32 + 0.5).0);
                    let near = l.low[((y - g.at.1.min(y)) / n) * lw + (x - g.at.0.min(x)) / n];
                    err.0 += off(out[y * size.0 + x], c) as f64; err.1 += off(near, c) as f64;
                } }
            }
            assert!(err.0 < err.1 * 0.62, "one of {n}: {:.0} instead of {:.0}", err.0, err.1);
        }
    }
    /// Bands are shared out as it happens, and what is known of one serves the next. The picture must not show any of it.
    #[test]
    fn the_picture_is_the_same_whoever_weaves_it() {
        let pools = [Pool::new(1), Pool::new(4), Pool::new(7)];
        for (size, n) in [((330, 421), 2), ((331, 422), 3), ((325, 240), 4), ((640, 363), 4)] {
            let mut looms: [Loom; 3] = Default::default();
            let mut out = [(); 3].map(|_| vec![0u32; size.0 * size.1]);
            let mut at = vec2(100.0, 120.0);
            for t in 0..48 {
                // At first slowly, then at rest, then in a rush. The light changes all the time, and something runs through.
                at += [vec2(0.02, 0.01), Vec2::ZERO, vec2(0.7, -0.4)][t / 16];
                let v = view(size, at, 40.0);
                let shine = 1.0 + (t as f32 * 0.21).sin() * 0.2;
                let land = |x: f32, y: f32| -> ([f32; 3], f32) {
                    let d = v.ray(vec2(x, y));
                    let p: Vec3 = v.eye + d * (-v.eye.y / d.y);
                    let k = ((p.x * 5.1).sin() + (p.z * 4.3).cos()) * 30.0 + if (p.x - 100.0 - t as f32 * 0.6).abs() < 1.0 { 70.0 } else { 0.0 };
                    ([(100.0 + k) * shine, (110.0 + k) * shine, (90.0 + k * 0.7) * shine], 1.0 / (p - v.eye).dot(v.fwd))
                };
                for ((l, out), pool) in looms.iter_mut().zip(&mut out).zip(&pools) {
                    draw(l, &v, size, n, land);
                    l.weave(&v, out, pool, &|_, _, _, _| {});
                }
                for i in 1..3 {
                    let wrong = out[0].iter().zip(&out[i]).filter(|(a, b)| a != b).count();
                    assert!(wrong == 0, "{wrong} points of {size:?}, one of {n}, picture {t}, differ with {} workers", pools[i].size());
                }
            }
        }
    }
    /// A picture for which there was no time shows the last one where it belongs now. Whether there was one or not, the pictures
    /// after it are the same, and so is itself, whoever makes it.
    #[test]
    fn a_picture_may_be_shown_again() {
        let pools = [Pool::new(1), Pool::new(4)];
        for (size, n) in [((330, 421), 2), ((331, 422), 3), ((640, 363), 4)] {
            let (mut plain, mut looms): (Loom, [Loom; 2]) = Default::default();
            let mut out = [(); 3].map(|_| vec![0u32; size.0 * size.1]);
            let (mut at, mut dist) = (vec2(100.0, 120.0), 40.0);
            let mut errs = [(0.0f64, 0usize); 3];
            for t in 0..60 {
                // At rest, slowly, in a rush, and nearer.
                let pace = [(Vec2::ZERO, 0.0), (vec2(0.05, 0.02), 0.0), (vec2(1.1, -0.7), 0.0), (vec2(-0.1, 0.0), -0.2)][t / 15];
                at += pace.0; dist += pace.1;
                let v = view(size, at, dist);
                let land = |v: &View, x: f32, y: f32| -> ([f32; 3], f32) {
                    let d = v.ray(vec2(x, y));
                    let p: Vec3 = v.eye + d * (-v.eye.y / d.y);
                    let k = ((p.x * 1.7).sin() + (p.z * 1.4).cos()) * 40.0;
                    ([100.0 + k, 110.0 + k, 90.0 + k * 0.7], 1.0 / (p - v.eye).dot(v.fwd))
                };
                draw(&mut plain, &v, size, n, |x, y| land(&v, x, y));
                plain.weave(&v, &mut out[2], &pools[1], &|_, _, _, _| {});
                for (i, l) in looms.iter_mut().enumerate() {
                    draw(l, &v, size, n, |x, y| land(&v, x, y));
                    l.weave(&v, &mut out[i], &pools[i], &|_, _, _, _| {});
                    let wrong = out[i].iter().zip(&out[2]).filter(|(a, b)| a != b).count();
                    assert!(wrong == 0, "{wrong} points of {size:?}, one of {n}, picture {t}: something is left of the one shown again");
                }
                // Half a step later nothing new has been drawn.
                let then = view(size, at + pace.0 * 0.5, dist + pace.1 * 0.5);
                assert!(looms.iter().all(|l| l.serves((size.0 as u32, size.1 as u32), n, &then)));
                for (i, l) in looms.iter_mut().enumerate() { l.again(&then, &mut out[i], &pools[i], &|_, _, _, _| {}); }
                assert!(out[0] == out[1], "{size:?}, one of {n}, picture {t} depends on the workers");
                if t < 15 { assert!(out[0] == out[2], "{size:?}, one of {n}, picture {t}: at rest it is not the same"); }
                // The first pictures have not seen much yet.
                if t % 15 < 8 && t < 45 { continue; }
                for y in 0..size.1 { for x in 0..size.0 {
                    let truth = pack(land(&then, x as f32 + 0.5, y as f32 + 0.5).0);
                    let rim = x < 16 || y < 16 || x + 16 >= size.0 || y + 16 >= size.1;
                    let sort = if rim { 0 } else { 1 + (t >= 30) as usize };
                    errs[sort].0 += off(out[0][y * size.0 + x], truth) as f64; errs[sort].1 += 1;
                    assert!(out[0][y * size.0 + x] & 0xffffff > 0x101010, "{size:?}, one of {n}, picture {t}: a hole at {x} {y}");
                } }
            }
            let mean = errs.map(|e| e.0 / e.1 as f64);
            assert!(mean[0] < 5.0 && mean[1] < 1.6 && mean[2] < 3.6, "{size:?}, one of {n}: off by {:.2} at the edges, {:.2} slowly, {:.2} quickly", mean[0], mean[1], mean[2]);
            // Another window or grain, or a place far away: none of them.
            let far = view(size, at + 30.0, dist);
            assert!(!looms[0].serves((size.0 as u32, size.1 as u32), n, &far) && !looms[0].serves((size.0 as u32 + 1, size.1 as u32), n, &far) && !looms[0].serves((size.0 as u32, size.1 as u32), n + 1, &view(size, at, dist)));
        }
    }
    /// The corners of the window are darker. While the camera glides, an even land stays even all over the window.
    #[test]
    fn darker_corners_stay_where_they_are() {
        let size = (640, 360);
        let pool = Pool::new(3);
        let land = |v: &View, x: f32, y: f32| -> ([f32; 3], f32) {
            let d = v.ray(vec2(x, y));
            let k = corner(x / size.0 as f32, y / size.1 as f32) * 200.0;
            ([k, k * 0.8, k * 0.6], 1.0 / ((-v.eye.y / d.y) * d.dot(v.fwd)))
        };
        for n in 2..=4 {
            let (mut l, mut out) = (Loom::default(), vec![0u32; size.0 * size.1]);
            let (mut far, mut sum) = (0, 0i64);
            for t in 0..50 {
                let v = view(size, vec2(100.0 + t as f32 * 0.4, 120.0 - t as f32 * 0.2), 40.0);
                draw(&mut l, &v, size, n, |x, y| land(&v, x, y));
                l.weave(&v, &mut out, &pool, &|_, _, _, _| {});
                if t < 40 { continue; }
                for y in 0..size.1 { for x in 0..size.0 { let e = off(out[y * size.0 + x], pack(land(&v, x as f32 + 0.5, y as f32 + 0.5).0)); far += (e > 5) as usize; sum += e as i64; } }
            }
            // Where land comes into view it is known only roughly at first.
            let (mean, far) = (sum as f32 / (10 * size.0 * size.1) as f32, far as f32 / (10 * size.0 * size.1) as f32);
            assert!(far < 0.03 && mean < 1.3, "one of {n}: {:.1} % far off, {mean:.2} on average", far * 100.0);
        }
    }
    /// Four points at a time must give the same as one by one.
    #[test]
    fn quick_ways_match_the_plain_ones() {
        let mut rng = Rng::new(9);
        let mut some = |n: usize| -> Vec<u32> { (0..n).map(|_| rng.below(1 << 24) as u32).collect() };
        for round in 0..60 {
            let n = 1 + round % 4;
            let w = 23 + round * 3;
            let rows = [some(w), some(w), some(w)];
            // Half of the rounds with small changes only, so that both sides of every limit are met.
            let mut seen = some(w * n);
            if round % 2 == 0 { for (x, s) in seen.iter_mut().enumerate() { let c = rows[0][(x / n).min(w - 1)]; *s = c ^ (*s & 0x070707); } }
            if round % 5 == 0 { for s in seen.iter_mut().step_by(7) { *s |= BLANK; } }
            let at = round % n;
            let r = [&rows[0][..], &rows[1][..], &rows[2][..]];
            let mut a = (vec![0u8; w], vec![0i16; w], vec![0i16; w]);
            let (mut p, mut q) = (vec![[0i16; 16]; w.div_ceil(GROUP)], vec![[0i16; 16]; w.div_ceil(GROUP)]);
            let mut b = a.clone();
            stir::<true>(r, &seen, n, at, &mut Change { stir: &mut a.0, gain: &mut a.1, was: &mut a.2, sums: &mut p });
            stir_plain(r, &seen, n, at, &mut Change { stir: &mut b.0, gain: &mut b.1, was: &mut b.2, sums: &mut q }, 0, w.min((seen.len() - at).div_ceil(n)));
            assert_eq!(a, b, "change, one of {n}");
            // Four points at a time belong to the cell of the first one, so only the whole row can be compared.
            let all = |s: &[Sum]| -> [i32; 8] { std::array::from_fn(|i| { let k = i % 4 + i / 4 * 8; s.iter().map(|s| s[k] as i32 + s[k + 4] as i32).sum() }) };
            assert_eq!(all(&p), all(&q), "light, one of {n}");
            if round % 10 == 2 { assert!(all(&p)[3] > w as i32 / 2, "hardly any point counts: {:?} of {w}", all(&p)); }
            // Dots taken off a part of a row, in half of the rounds from rows that differ little.
            let near = [0, 2].map(|i| if round % 2 == 0 { rows[1].iter().zip(&rows[i]).map(|(a, b)| a ^ b & 0x1f1f1f).collect::<Vec<_>>() } else { rows[i].clone() });
            let (part, less) = ((round % 5, w - round % 3), (round % 13) as u8 * 10);
            let (mut p, mut q) = (rows[0].clone(), rows[0].clone());
            calm([&near[0], &rows[1], &near[1]], &mut p, part, less);
            calm_plain([&near[0], &rows[1], &near[1]], &mut q, part, less);
            assert_eq!(p, q, "dots, round {round}");
            // Light given to a row: from an odd place on, and once in a row so short that nothing goes four at a time.
            let by: Vec<[i16; 4]> = some(6).iter().map(|c| [(c & 4095) as i16 - 2048, (c >> 12) as i16 - 2048, 300, 0]).collect();
            let start = seen.iter().take(90).map(|c| c & 0xffffff).collect::<Vec<_>>();
            let mut line = start.clone();
            tint(&mut line, &by, (-2048, 2048), 16, 5 + n, round, round);
            for x in 0..line.len() {
                let u = ((x as i32 - 5 - n as i32).clamp(0, 80) as usize, 0);
                let (g, f) = ((u.0 / 16).min(4), u.0 - (u.0 / 16).min(4) * 16);
                for i in 0..3 {
                    let k = by[g][i] as f32 + (by[g + 1][i] - by[g][i]) as f32 * f as f32 / 16.0;
                    let v = (start[x] >> (i * 8) & 255) as f32;
                    let to = (line[x] >> (i * 8) & 255) as f32;
                    assert!((to - (v * (1.0 + k / SLOW)).min(255.0)).abs() <= 1.1, "light, round {round}, point {x}: {v} became {to}");
                }
            }
            // Change of light around coarse points, and what comes of it for the points of the window.
            let calm = [9, 60, 300][round % 3];
            let mut pad = |most: u32, up: i16| -> Vec<i16> { let v = some(w); let mut o = vec![0i16; w + 2 * EDGE]; for (o, v) in o[EDGE..].iter_mut().zip(v) { *o = (v % most) as i16 + up; } o };
            let gain = [pad(calm, -4), pad(calm, -4), pad(calm, -4)];
            let was = [pad(900, 1), pad(900, 1), pad(900, 1)];
            let (gain, was) = ([&gain[0][..], &gain[1][..], &gain[2][..]], [&was[0][..], &was[1][..], &was[2][..]]);
            let (mut p, mut q) = (vec![0i16; w + 2 * EDGE], vec![0i16; w + 2 * EDGE]);
            let cells = w.div_ceil(GROUP);
            let heard = gain.map(|r| { let mut l = vec![false; cells + 2]; loud(&r[EDGE..], &mut l[1..=cells]); l });
            let mut lit = vec![false; cells + 1];
            lift(gain, was, [&heard[0], &heard[1], &heard[2]], w, &mut p, &mut lit);
            for g in 0..cells { lift_plain(gain, was, EDGE + g * GROUP, &mut q); }
            for x in 0..w { assert!(q[EDGE + x] == 0 || lit[x / GROUP] && lit[(x + 1) / GROUP]); }
            for x in EDGE..EDGE + w { assert!((p[x] - q[x]).abs() <= 1, "light, round {round}, point {x}: {} or {}", p[x], q[x]); }
            if round % 3 == 2 { assert!(p.iter().filter(|q| **q != 0).count() > w / 4); }
            let by: Vec<i16> = some(2 * GROUP + 2).iter().map(|c| (c % 22000) as i16 - 7000).collect();
            let by: [&[i16; GROUP + 1]; 2] = [by[..GROUP + 1].try_into().unwrap(), by[GROUP + 1..].try_into().unwrap()];
            for f in 0..n {
                let mut p = some(GROUP * n);
                let mut q = p.clone();
                let bits = spread(round, f, round);
                relight(by, (f, n), bits, &mut p);
                relight_plain(by, (f, n), bits, &mut q);
                for x in 0..GROUP * n { assert!(off(p[x], q[x]) <= 1, "light given, one of {n}, row {f}, point {x}"); }
            }
            // A rectangle moved in one go, and the same reckoned point by point.
            #[cfg(target_arch = "x86_64")]
            {
                let (wide, tall) = (31, 14);
                let from = some(wide * tall);
                let (kx, ky) = (TAPS[round % 16], TAPS[round * 7 % 16]);
                let share = EVEN + round as i16 - 30;
                // Both ways, only across, only down.
                for way in 0..3 {
                    let mut to = vec![0u32; 20 * 11];
                    let how = [glide::<true, true>, glide::<true, false>, glide::<false, true>][way];
                    how(&from, wide, (kx, ky, share), (16, 11), &mut to, 20);
                    for y in 0..11 { for x in 0..20 {
                        let line = |j: usize, share: i16| cubic_plain(std::array::from_fn(|i| from[(y + j) * wide + x + i]), kx, share);
                        let v = match way {
                            _ if x >= 16 => 0,
                            0 => cubic_plain(std::array::from_fn(|j| line(j, EVEN)), ky, share),
                            1 => line(1, share),
                            _ => cubic_plain(std::array::from_fn(|j| from[(y + j) * wide + x + 1]), ky, share),
                        };
                        assert!(to[y * 20 + x] == v, "moved, way {way}, round {round}, point {x} {y}: {:x} or {v:x}", to[y * 20 + x]);
                    } }
                }
            }
            let mut o = vec![0u32; w];
            let four = [&seen[..w], &rows[0][..], &rows[1][..], &rows[2][..]];
            for k in TAPS { cubic(four, k, 498, &mut o); for i in 0..w { assert!(o[i] == cubic_plain(std::array::from_fn(|j| four[j][i]), k, 498)); } }
            if n < 2 { continue; }
            // Points put into a row, and rows laid over each other: once with room for four at a time, once point by point.
            let mut line = seen.iter().map(|c| c & 0xffffff).collect::<Vec<_>>();
            let mut plain = line.clone();
            fresh(&rows[0], (0, w), n, at, &mut line);
            for x in 0..(plain.len() - at).div_ceil(n).min(w) { fresh(&rows[0], (x, x + 1), n, at, &mut plain); }
            assert_eq!(line, plain, "points put in, one of {n}");
            let new: Vec<u32> = some(GROUP * n);
            let new: Vec<u32> = new.iter().enumerate().map(|(i, c)| c | (i as u32 * 37 & 255) << 24).collect();
            let old = some(GROUP * n);
            for start in [None, Some(n)] {
                let mut fast = old.clone();
                blend(&new, start, &mut fast);
                for i in 0..GROUP * n {
                    let mut one = [old[i]];
                    blend(&new[i..=i], start.filter(|n| i % n == 0), &mut one);
                    assert!(off(fast[i], one[0]) <= 1, "laid over, one of {n}, point {i}");
                }
            }
        }
    }
    #[test]
    fn four_ways_match_single_ones() {
        let size = (1280, 720);
        let mut rng = Rng::new(5);
        let (mut seen, mut lost, mut slow) = (0, 0, 0);
        for round in 0..200 {
            let a = view(size, vec2(100.0, 120.0), 60.0);
            let step = 0.002 * (round * round) as f32 / 4.0;
            let b = view(size, vec2(100.0 + step, 120.0 - step * 0.4), 60.0 - step);
            let Drift::Moved(m) = Drift::new(Some(&a), &b, size) else { continue };
            let x: [f32; 4] = std::array::from_fn(|i| rng.range(0.0, 1270.0).floor() + i as f32);
            let y = rng.range(0.0, 719.0).floor();
            let z: [f32; 4] = std::array::from_fn(|_| rng.range(0.004, 0.03));
            let (four, light) = ways4(&m, size, x, y, z, (0.2, -0.3), PIECE as f32 * 0.5);
            for i in 0..4 {
                match (four[i], way(&m, size, x[i], y, z[i], (0.2, -0.3), PIECE as f32 * 0.5)) {
                    // Halves may be rounded either way. What is fast goes in larger steps.
                    (Some(p), Some(q)) => {
                        seen += 1;
                        let most = p.0.abs().max(p.1.abs());
                        slow += (most < 40) as usize;
                        assert!(most < 56 || p.0 % 4 == 0 && p.1 % 4 == 0, "{p:?} is too fine");
                        let step = if most < 40 { 1 } else { 4 };
                        assert!((p.0 - q.0).abs() <= step && (p.1 - q.1).abs() <= step, "{p:?} or {q:?}");
                        // The corners of the window are darker: here, and where the piece comes from.
                        let (fx, fy) = (x[i] + p.0 as f32 / FINE as f32, y + p.1 as f32 / FINE as f32);
                        let share = corner(x[i] / 1280.0, y / 720.0) / corner(fx / 1280.0, fy / 720.0);
                        assert!((light[i] - share).abs() < 1e-3, "{} or {share}", light[i]);
                    }
                    (None, None) => lost += 1,
                    // Exactly at the edge one may see it and the other not.
                    (p, q) => { let k = p.or(q).unwrap(); let at = (x[i] + k.0 as f32 / 16.0, y + k.1 as f32 / 16.0); assert!(at.0 < -3.0 || at.1 < -3.0 || at.0 > 1283.0 || at.1 > 723.0, "{p:?} or {q:?}"); }
                }
            }
        }
        assert!(seen > 400 && lost > 10 && slow > 50 && slow < seen - 200, "{seen} seen, {slow} of them slow, {lost} not");
    }
    /// Every band is somebody's, once, and who goes on does so with the next one.
    #[test]
    fn bands_are_shared_out() {
        let mut rng = Rng::new(3);
        for round in 0..400 {
            let (bands, hands) = (1 + round % 55, 1 + round % 6);
            let runs = Runs::new(bands, hands, 8);
            let (mut whose, mut last, mut jumps) = (vec![usize::MAX; bands], [usize::MAX; 8], 0);
            // Some work much faster than others, and some never come.
            let pace: Vec<usize> = (0..hands).map(|i| if i > 0 && rng.chance(0.3) { 0 } else { 1 + rng.below(9) }).collect();
            let mut left = pace.iter().map(|p| *p > 0).collect::<Vec<_>>();
            while left.iter().any(|l| *l) {
                for who in 0..hands { for _ in 0..pace[who] { if left[who] {
                    let Some(b) = runs.next(who) else { left[who] = false; continue };
                    assert!(whose[b] == usize::MAX, "band {b} twice");
                    whose[b] = who;
                    jumps += (last[who].wrapping_add(1) != b) as usize;
                    last[who] = b;
                } } }
            }
            assert!(whose.iter().all(|w| *w != usize::MAX), "somebody's work was left: {whose:?}");
            if hands == 1 { assert!(jumps <= 1); }
            assert!(jumps <= hands * 8, "{jumps} jumps, {bands} bands, {hands} hands");
        }
    }
    /// How long it takes to move a picture of full HD. Run with `cargo test --profile fast -p mundarium --lib speed_of_sliding -- --ignored --nocapture`.
    #[test]
    #[ignore = "measures time"]
    fn speed_of_calming() {
        let (w, h) = (1920, BAND);
        let mut rng = Rng::new(3);
        let rows: Vec<u32> = (0..w * h).map(|_| rng.below(1 << 24) as u32).collect();
        let mut out = vec![0u32; w * h];
        let mut best = f64::MAX;
        for _ in 0..200 {
            let t = std::time::Instant::now();
            for (y, to) in out.chunks_exact_mut(w).enumerate() { let row = |y: usize| &rows[y * w..][..w]; calm([row(y.max(1) - 1), row(y), row((y + 1).min(h - 1))], to, (0, w), 0); }
            best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("{:.2} ms for 1920 x 1080", best * 1080.0 / BAND as f64);
    }

    #[test]
    #[ignore]
    fn speed_of_sliding() {
        let (w, h) = (1920, 1080);
        for n in [2, 4] {
            let (a, b) = (view((w, h), vec2(100.0, 120.0), 60.0), view((w, h), vec2(100.12, 119.95), 59.9));
            let Drift::Moved(m) = Drift::new(Some(&a), &b, (w, h)) else { panic!() };
            let (lw, lh) = (w.div_ceil(n), h.div_ceil(n));
            let deep: Vec<f32> = (0..lw * lh).map(|i| { let d = b.ray(vec2((i % lw * n) as f32, (i / lw * n) as f32)); let p = b.eye + d * ((8.0 - b.eye.y) / d.y); 1.0 / (p - b.eye).dot(b.fwd) }).collect();
            let mut rng = Rng::new(3);
            let last: Vec<u32> = (0..w * h).map(|_| rng.below(1 << 24) as u32).collect();
            let low = vec![0u32; lw * lh];
            let u = Under::new(&low, &deep, Grain { n, at: (0, 0) }, (lw, lh));
            let (mut out, mut part, mut ways) = (vec![0u32; w * 60], vec![], Ways::default());
            let (mut all, mut find) = (f64::MAX, f64::MAX);
            for _ in 0..12 {
                let t = std::time::Instant::now();
                for y in (0..h).step_by(BAND) { slide(&last, (w, h), (y, (y + BAND).min(h)), &m, &u, y, &mut out, &mut part, &mut ways, false); }
                all = all.min(t.elapsed().as_secs_f64() * 1000.0);
                let t = std::time::Instant::now();
                let mut sum = 0;
                for y in (4..h).step_by(PIECE) { for x in (4..w).step_by(PIECE) { if let Some(k) = way(&m, (w, h), x as f32, y as f32, deep[(y / n).min(lh - 1) * lw + x / n], (0.0, 0.0), PIECE as f32 * 0.5) { sum += k.0; } } }
                std::hint::black_box(sum);
                find = find.min(t.elapsed().as_secs_f64() * 1000.0);
            }
            // How many neighbours move alike.
            let mut runs = 0;
            for y in (4..h).step_by(PIECE) { let mut was = None; for x in (4..w).step_by(PIECE) { let k = way(&m, (w, h), x as f32, y as f32, deep[(y / n).min(lh - 1) * lw + x / n], (0.0, 0.0), PIECE as f32 * 0.5); if k != was { runs += 1; was = k; } } }
            println!("one of {n}: {all:.2} ms, {find:.2} of it for finding the way; {} pieces in {runs} runs", w.div_ceil(PIECE) * h.div_ceil(PIECE));
        }
    }
}
