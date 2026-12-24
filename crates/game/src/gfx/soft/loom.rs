//! Weaves a fine picture out of coarse ones. The processor draws only every second (or third, or fourth) point of every
//! second row, each time starting from another one. What the pictures before have shown stays where it was, or moves
//! along with the camera, until something else is seen in its place. So whatever stands still becomes as sharp as the
//! window after a few pictures. What moves by itself is not woven: it is drawn over the result, point by point.
use super::super::cam::View;
use crate::pool::{Pool, Split};
use crate::ui::soft::BAND;
use glam::{Mat4, vec4};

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

/// The order in which the points of a square take turns. Points drawn one after the other lie far apart.
fn turn(n: usize, i: usize) -> (usize, usize) {
    const TWO: [(u8, u8); 4] = [(0, 0), (1, 1), (1, 0), (0, 1)];
    const THREE: [(u8, u8); 9] = [(0, 0), (1, 1), (2, 2), (1, 0), (2, 1), (0, 2), (2, 0), (0, 1), (1, 2)];
    const FOUR: [(u8, u8); 16] = [(0, 0), (2, 2), (2, 0), (0, 2), (1, 1), (3, 3), (3, 1), (1, 3), (1, 0), (3, 2), (3, 0), (1, 2), (0, 1), (2, 3), (2, 1), (0, 3)];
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
pub struct Under<'a> { /** Colours; the top byte tells how much floats above the ground there. */ pub low: &'a [u32], /** Inverse distances. */ pub deep: &'a [f32], pub grain: Grain, pub size: (usize, usize) }
/// Longest stretch of a row that can be asked for at once.
const REACH: usize = 272;
/// Room for a stretch of a row.
pub struct Line { deep: [f32; REACH], veil: [u8; REACH] }
impl Default for Line { fn default() -> Self { Line { deep: [0.0; REACH], veil: [0; REACH] } } }
impl Under<'_> {
    /// Distances under `n` points of row `y` of the window from `x` on, as far as the nearest coarse points know them, and
    /// how much of them is hidden by what floats above, if it is worth mentioning. They count as a little farther away than
    /// they are: the ground slopes, and feet should not sink into it.
    #[inline]
    pub fn line<'l>(&self, x: i32, y: i32, n: usize, room: &'l mut Line) -> (&'l mut [f32], Option<&'l [u8]>) {
        const BACK: f32 = 1.0 - 0.0009;
        let (g, (lw, lh)) = (self.grain.n as i32, self.size);
        let near = |x: i32, at: usize| {
            let q = x - at as i32 + g / 2;
            // Dividing is slow, and most pictures have a grain of two.
            if g == 2 { (q >> 1, (q & 1) as usize) } else { (q.div_euclid(g), q.rem_euclid(g) as usize) }
        };
        let r = near(y, self.grain.at.1).0.clamp(0, lh as i32 - 1) as usize;
        let (deep, low) = (&self.deep[r * lw..(r + 1) * lw], &self.low[r * lw..(r + 1) * lw]);
        // The first point may be the second or third one of its group.
        let (mut c, skip) = near(x, self.grain.at.0);
        let end = skip + n;
        assert!(end + 8 <= REACH);
        let mut i = 0;
        let mut any = 0u32;
        #[cfg(target_arch = "x86_64")]
        if g == 2 && c >= 0 {
            use std::arch::x86_64::*;
            unsafe {
                let back = _mm_set1_ps(BACK);
                let mut most = _mm_setzero_si128();
                while i < end && c as usize + 4 <= lw {
                    let z = _mm_mul_ps(_mm_loadu_ps(deep.as_ptr().add(c as usize)), back);
                    _mm_storeu_ps(room.deep.as_mut_ptr().add(i), _mm_unpacklo_ps(z, z));
                    _mm_storeu_ps(room.deep.as_mut_ptr().add(i + 4), _mm_unpackhi_ps(z, z));
                    let v = _mm_srli_epi32::<24>(_mm_loadu_si128(low.as_ptr().add(c as usize) as *const _));
                    most = _mm_or_si128(most, v);
                    let v = _mm_packs_epi32(v, v);
                    let v = _mm_packus_epi16(v, v);
                    _mm_storel_epi64(room.veil.as_mut_ptr().add(i) as *mut _, _mm_unpacklo_epi8(v, v));
                    i += 8; c += 4;
                }
                let most = _mm_or_si128(most, _mm_srli_si128::<8>(most));
                any = _mm_cvtsi128_si32(_mm_or_si128(most, _mm_srli_si128::<4>(most))) as u32;
            }
        }
        while i < end {
            let k = c.clamp(0, lw as i32 - 1) as usize;
            let (z, v) = (deep[k] * BACK, (low[k] >> 24) as u8);
            any |= v as u32;
            for j in i..i + g as usize { room.deep[j] = z; room.veil[j] = v; }
            i += g as usize; c += 1;
        }
        (&mut room.deep[skip..end], (any > 3).then_some(&room.veil[skip..end]))
    }
}
/// A part of a finished band on which living things are put. Distances are known only as far as the coarse picture goes.
pub struct Ledge<'a> { rows: &'a mut [u32], w: usize, ends: [i32; 4], under: &'a Under<'a>, room: Line }
impl<'a> Ledge<'a> {
    /// `rows` are whole rows of a window `w` points wide, the first of which is `y`; only the columns `a..b` may change.
    pub fn new(rows: &'a mut [u32], w: usize, (a, b): (usize, usize), y: usize, under: &'a Under<'a>) -> Ledge<'a> {
        let n = rows.len() / w;
        Ledge { rows, w, ends: [a as i32, y as i32, b as i32, (y + n) as i32], under, room: Line::default() }
    }
}
impl super::raster::Floor for Ledge<'_> {
    fn ends(&self) -> [i32; 4] { self.ends }
    #[inline]
    fn row(&mut self, x: i32, y: i32, n: usize) -> (&mut [u32], &mut [f32], Option<&[u8]>) {
        // Distances written here are forgotten: things come in order, the nearest last.
        let (deep, veil) = self.under.line(x, y, n, &mut self.room);
        let o = (y - self.ends[1]) as usize * self.w + x as usize;
        (&mut self.rows[o..o + n], deep, veil)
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
    /// How the last picture was looked at; nothing if there is none that fits.
    view: Option<View>,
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

impl Loom {
    /// Points to be drawn next.
    pub fn grain(&self, n: usize) -> Grain { if n < 2 { Grain::ALL } else { Grain { n, at: turn(n, self.count) } } }
    /// Forgets everything: another world, another window.
    pub fn forget(&mut self) { self.view = None; }
    /// Pictures that it takes until everything standing still is as sharp as it gets.
    pub fn whole(n: usize) -> usize { if n < 2 { 0 } else { n * n * 3 } }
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
        let grain = self.grain(n);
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
        let under = Under { low, deep, grain, size: (lw, lh) };
        let (out, next, last) = (Split::new(out), Split::new(&mut self.next), Split::new(&mut self.last));
        let mut clocks = vec![[0.0f32; 5]; pool.size()];
        let clock = Split::new(&mut clocks);
        pool.run(bands, |id, b| ROOM.with_borrow_mut(|r| {
            let spent = unsafe { clock.at(id) };
            let mut before = std::time::Instant::now();
            let mut mark = |i: usize| { let n = std::time::Instant::now(); spent[i] += (n - before).as_secs_f32() * 1000.0; before = n; };
            let q = Reach::new(b, h, lh, n, at.1);
            let Reach { y0, y1, first, end, a, z } = q;
            // Rows of the old picture where they are now, the first of which is `base`.
            let (old, base): (&mut [u32], usize) = if still { (unsafe { last.range(y0 * w, (y1 - y0) * w) }, y0) } else {
                let (h0, h1) = (a * n, (z * n).min(h));
                r.old.resize((h1 - h0) * w, 0);
                match &drift {
                    // Nobody writes to the old picture now.
                    Drift::Moved(m) => slide(unsafe { last.range(0, w * h) }, (w, h), (h0, h1), m, &under, &mut r.old, &mut r.part, &mut r.way),
                    _ => r.old.fill(BLANK),
                }
                (&mut r.old, h0)
            };
            mark(0);
            // How much every coarse point has changed.
            let lp = lw + 2 * EDGE;
            r.stir.clear(); r.stir.resize((z - a) * lp, 0);
            for y in a..z {
                let row = |y: usize| &low[y * lw..(y + 1) * lw];
                let t = y * n + at.1;
                if t >= h { continue; }
                let o = (y - a) * lp + EDGE;
                let to = &mut r.stir[o..o + lw];
                let rows = [row(y), row(y.max(1) - 1), row((y + 1).min(lh - 1))];
                match q.seam(y, n, at.1) {
                    Some(k) if still => stir(rows, &seam[(b * 4 + k) * lw..][..(w - at.0).div_ceil(n)], 1, 0, to),
                    _ => stir(rows, &old[(t - base) * w..][..w], n, at.0, to),
                }
            }
            // Distrust spreads to the neighbours. A group of coarse points is busy if any of them or the next one has any.
            r.doubt.resize((end - first) * lp, 0);
            let groups = ((w - at.0).div_ceil(n) + 1).div_ceil(GROUP);
            r.busy.resize((end - first) * groups, false);
            for y in first..end {
                let s = |y: usize| { let o = (y.clamp(a, z - 1) - a) * lp; &r.stir[o..o + lp] };
                let doubt = &mut r.doubt[(y - first) * lp..][..lp];
                spill([s(y.max(1) - 1), s(y), s(y + 1)], lw, doubt);
                for (g, b) in r.busy[(y - first) * groups..][..groups].iter_mut().enumerate() {
                    let d = &doubt[EDGE - 1 + g * GROUP..][..GROUP + 1];
                    *b = u64::from_ne_bytes(d[..8].try_into().unwrap()) != 0 || d[8] != 0;
                }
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
            let done = &mut old[(y0 - base) * w..][..(y1 - y0) * w];
            let to = unsafe { out.range(y0 * w, (y1 - y0) * w) };
            if still {
                r.band.resize(BAND * w, 0);
                let band = &mut r.band[..(y1 - y0) * w];
                band.copy_from_slice(done);
                mark(3);
                then(id, b, band, &under);
                mark(4);
                super::finish::copy(to, band);
            } else {
                super::finish::copy(unsafe { next.range(y0 * w, (y1 - y0) * w) }, done);
                mark(3);
                then(id, b, done, &under);
                mark(4);
                super::finish::copy(to, done);
            }
            mark(3);
        }));
        self.spent = std::array::from_fn(|i| clocks.iter().map(|c| c[i]).sum());
        if !still { std::mem::swap(&mut self.last, &mut self.next); }
        self.view = Some(*view);
        self.count += 1;
    }
    /// The woven picture without anything laid over it.
    pub fn picture(&self) -> &[u32] { &self.last }
}

#[derive(Default)]
struct Room { old: Vec<u32>, part: Vec<u32>, way: Vec<Way>, stir: Vec<u8>, doubt: Vec<u8>, busy: Vec<bool>, band: Vec<u32> }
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
/// Movement of the piece around a point of the window.
fn way(m: &Mat4, (w, h): (usize, usize), x: f32, y: f32, z: f32) -> Way {
    let (hw, hh) = (w as f32 * 0.5, h as f32 * 0.5);
    let q = *m * vec4(x / hw - 1.0, 1.0 - y / hh, 1.0, z);
    if q.w <= 1e-4 { return None; }
    let (px, py) = ((q.x / q.w + 1.0) * hw, (1.0 - q.y / q.w) * hh);
    let out = PIECE as f32 * 0.5;
    if !(px > -out && py > -out && px < w as f32 + out && py < h as f32 + out) { return None; }
    Some((((px - x) * FINE as f32).round() as i32, ((py - y) * FINE as f32).round() as i32))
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

/// Moves rows `h0..h1` of the last picture to where they are now.
#[allow(clippy::too_many_arguments)]
fn slide(last: &[u32], (w, h): (usize, usize), (h0, h1): (usize, usize), m: &Mat4, u: &Under, out: &mut [u32], part: &mut Vec<u32>, ways: &mut Vec<Way>) {
    let cols = w.div_ceil(PIECE);
    let n = u.grain.n;
    let (b0, b1) = (h0 / PIECE, h1.div_ceil(PIECE));
    ways.clear();
    for b in b0..b1 { for a in 0..cols {
        let (x, y) = (a * PIECE + PIECE / 2, b * PIECE + PIECE / 2);
        let z = u.deep[(y / n).min(u.size.1 - 1) * u.size.0 + (x / n).min(u.size.0 - 1)];
        ways.push(way(m, (w, h), x as f32, y as f32, z));
    } }
    let mut b = b0;
    while b < b1 {
        // Rows of pieces that all move alike are moved together, and so are neighbours in a row.
        let row = &ways[(b - b0) * cols..][..cols];
        let mut tall = 1;
        while b + tall < b1 && *row == ways[(b + tall - b0) * cols..][..cols] { tall += 1; }
        let (ya, yb) = ((b * PIECE).max(h0), ((b + tall) * PIECE).min(h1));
        let mut a = 0;
        while a < cols {
            let k = row[a];
            let mut long = 1;
            while a + long < cols && row[a + long] == k { long += 1; }
            let x = a * PIECE;
            shift(last, (w, h), k, (x, ya), ((long * PIECE).min(w - x), yb - ya), &mut out[(ya - h0) * w + x..], w, part);
            a += long;
        }
        b += tall;
    }
}
/// Fetches a rectangle of the last picture that has moved by `k`.
#[allow(clippy::too_many_arguments)]
fn shift(last: &[u32], (w, h): (usize, usize), k: Way, (x, y): (usize, usize), (cols, rows): (usize, usize), to: &mut [u32], step: usize, part: &mut Vec<u32>) {
    let Some((mx, my)) = k else { for y in 0..rows { to[y * step..y * step + cols].fill(BLANK); } return };
    let (sx, sy) = (x as i32 + mx.div_euclid(FINE), y as i32 + my.div_euclid(FINE));
    let (kx, ky) = (mx.rem_euclid(FINE) as usize, my.rem_euclid(FINE) as usize);
    if kx == 0 && ky == 0 && sx >= 0 && sy >= 0 && sx as usize + cols <= w && sy as usize + rows <= h {
        for y in 0..rows { to[y * step..y * step + cols].copy_from_slice(&last[(sy as usize + y) * w + sx as usize..][..cols]); }
        return;
    }
    // First sideways, then down. Rows are needed from one above to two below.
    let (r0, r1) = if ky == 0 { (0, rows as i32) } else { (-1, rows as i32 + 2) };
    if part.len() < (rows + 3) * cols { part.resize((rows + 3) * cols, 0); }
    let mut rim = vec![];
    for j in r0..r1 {
        let from = &last[(sy + j).clamp(0, h as i32 - 1) as usize * w..][..w];
        let o = &mut part[(j - r0) as usize * cols..][..cols];
        let line = if sx >= 1 && sx as usize + cols + 2 <= w { &from[sx as usize - 1..] } else {
            // Beyond the edge the picture goes on as it ends.
            rim.clear();
            rim.extend((sx - 1..sx + cols as i32 + 2).map(|x| from[x.clamp(0, w as i32 - 1) as usize]));
            &rim[..]
        };
        if kx == 0 { o.copy_from_slice(&line[1..1 + cols]); } else { cubic([line, &line[1..], &line[2..], &line[3..]], TAPS[kx], o); }
    }
    for y in 0..rows {
        let o = &mut to[y * step..y * step + cols];
        let r = |i: usize| &part[(y + i) * cols..(y + i + 1) * cols];
        if ky == 0 { o.copy_from_slice(r(0)); } else { cubic([r(0), r(1), r(2), r(3)], TAPS[ky], o); }
    }
}
/// Weighs four rows of points together.
fn cubic(r: [&[u32]; 4], k: [i8; 4], out: &mut [u32]) {
    let n = out.len();
    let mut i = 0;
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::*;
        assert!(r.iter().all(|r| r.len() >= n));
        unsafe {
            let pair = |a: i8, b: i8| _mm_set1_epi16(i16::from_le_bytes([a as u8, b as u8]));
            let (ka, kb, half) = (pair(k[0], k[1]), pair(k[2], k[3]), _mm_set1_epi16(32));
            while i + 4 <= n {
                let at = |j: usize| _mm_loadu_si128(r[j].as_ptr().add(i) as *const _);
                let (a, b, c, d) = (at(0), at(1), at(2), at(3));
                let lo = _mm_add_epi16(_mm_maddubs_epi16(_mm_unpacklo_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpacklo_epi8(c, d), kb));
                let hi = _mm_add_epi16(_mm_maddubs_epi16(_mm_unpackhi_epi8(a, b), ka), _mm_maddubs_epi16(_mm_unpackhi_epi8(c, d), kb));
                _mm_storeu_si128(out.as_mut_ptr().add(i) as *mut _, _mm_packus_epi16(_mm_srai_epi16::<6>(_mm_add_epi16(lo, half)), _mm_srai_epi16::<6>(_mm_add_epi16(hi, half))));
                i += 4;
            }
        }
    }
    for i in i..n { out[i] = cubic_plain(std::array::from_fn(|j| r[j][i]), k); }
}
fn cubic_plain(p: [u32; 4], k: [i8; 4]) -> u32 { let mut o = 0; for s in [0, 8, 16, 24] { let v: i32 = (0..4).map(|i| (p[i] >> s & 255) as i32 * k[i] as i32).sum(); o |= ((v + 32 >> 6).clamp(0, 255) as u32) << s; } o }

/// Every `n`th point of a row, as many as there are.
fn pick(row: &[u32], n: usize, at: usize, out: &mut [u32]) { for (o, c) in out.iter_mut().zip(row[at..].iter().step_by(n)) { *o = *c; } }

/// Tells for every coarse point how much it has changed: nothing at all, or up to 255. The rows of the coarse picture are
/// the one in question, the one above and the one below. `seen` is what is known in their places: every `n`th point from `at` on.
fn stir(rows: [&[u32]; 3], seen: &[u32], n: usize, at: usize, out: &mut [u8]) {
    let w = rows[0].len().min((seen.len() - at).div_ceil(n));
    let mut from = 0;
    #[cfg(target_arch = "x86_64")]
    if w > 8 {
        stir_plain(rows, seen, n, at, out, 0, 1);
        from = match n { 1 => stir_fast::<1>(rows, seen, at, out, w), 2 => stir_fast::<2>(rows, seen, at, out, w), 3 => stir_fast::<3>(rows, seen, at, out, w), _ => stir_fast::<4>(rows, seen, at, out, w) };
    }
    stir_plain(rows, seen, n, at, out, from, w);
}
fn stir_plain([now, up, down]: [&[u32]; 3], seen: &[u32], n: usize, at: usize, out: &mut [u8], a: usize, b: usize) {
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
        out[x] = if s & BLANK != 0 { 255 } else { (most as u32 * 8).min(255) as u8 };
    }
}
/// The same for four points at once, from the second one to somewhere before the end; tells how far it got.
#[cfg(target_arch = "x86_64")]
fn stir_fast<const N: usize>([now, up, down]: [&[u32]; 3], seen: &[u32], at: usize, out: &mut [u8], w: usize) -> usize {
    use std::arch::x86_64::*;
    assert!(now.len() >= w && up.len() >= w && down.len() >= w && seen.len() > (w - 1) * N + at && out.len() >= w);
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
                (out.as_mut_ptr().add(x) as *mut i32).write_unaligned(_mm_cvtsi128_si32(v));
            } else { (out.as_mut_ptr().add(x) as *mut i32).write_unaligned(0); }
            x += 4;
        }
    }
    x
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
