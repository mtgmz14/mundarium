//! Building blocks of the sound: noise, filters, envelopes and an echoing room.
pub const RATE: usize = 48_000;
pub const SR: f32 = RATE as f32;
pub const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone)]
pub struct Rnd(u32);
impl Rnd {
    pub fn new(s: u32) -> Rnd { Rnd(s.wrapping_mul(0x9e37_79b9) | 1) }
    #[inline] pub fn bits(&mut self) -> u32 { let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x; x }
    /// 0 to 1.
    #[inline] pub fn f(&mut self) -> f32 { (self.bits() >> 8) as f32 / 16_777_216.0 }
    /// White noise, -1 to 1.
    #[inline] pub fn n(&mut self) -> f32 { self.f() * 2.0 - 1.0 }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    pub fn below(&mut self, n: usize) -> usize { (self.f() * n as f32) as usize % n.max(1) }
    pub fn chance(&mut self, p: f32) -> bool { self.f() < p }
}

/// State variable filter (Zavalishin): low, band and high pass at once, steady at any frequency.
#[derive(Clone, Copy, Default)]
pub struct Svf { a: f32, b: f32 }
impl Svf {
    /// `g` from [`tune`], `k` is damping: 2 has no resonance, 0.1 rings.
    #[inline]
    pub fn run(&mut self, x: f32, g: f32, k: f32) -> [f32; 3] {
        let hp = (x - (k + g) * self.a - self.b) / (1.0 + g * (g + k));
        let bp = g * hp + self.a;
        let lp = g * bp + self.b;
        self.a = 2.0 * bp - self.a;
        self.b = 2.0 * lp - self.b;
        [lp, bp, hp]
    }
}
#[inline] pub fn tune(hz: f32) -> f32 { (std::f32::consts::PI * hz.clamp(5.0, 20_000.0) / SR).tan() }
/// Share of the way a value goes in one sample to arrive within about `secs`.
#[inline] pub fn ease(secs: f32) -> f32 { 1.0 - (-1.0 / (secs.max(1e-4) * SR)).exp() }

/// A sine that costs four multiplications a sample.
#[derive(Clone, Copy)]
pub struct Osc { c: f32, s: f32, dc: f32, ds: f32 }
impl Osc {
    pub fn new(hz: f32, phase: f32) -> Osc { let w = TAU * hz / SR; Osc { c: (phase * TAU).cos(), s: (phase * TAU).sin(), dc: w.cos(), ds: w.sin() } }
    #[inline] pub fn next(&mut self) -> f32 {
        let (c, s) = (self.c * self.dc - self.s * self.ds, self.s * self.dc + self.c * self.ds);
        // Rounding would let the amplitude wander off.
        let k = 1.5 - 0.5 * (c * c + s * s);
        self.c = c * k; self.s = s * k;
        self.s
    }
}

/// A buffer that sounds are written into.
pub struct Tape(pub Vec<f32>);
impl Tape {
    pub fn new(secs: f32) -> Tape { Tape(vec![0.0; (secs * SR) as usize]) }
    pub fn secs(&self) -> f32 { self.0.len() as f32 / SR }
    /// Adds `f(time)` from `at` for `len` seconds.
    pub fn add(&mut self, at: f32, len: f32, mut f: impl FnMut(f32) -> f32) {
        let a = (at * SR) as usize;
        let n = ((len * SR) as usize).min(self.0.len().saturating_sub(a));
        for i in 0..n { self.0[a + i] += f(i as f32 / SR); }
    }
    /// A struck body: every mode has a frequency, a loudness and a time to fade to a third.
    pub fn strike(&mut self, at: f32, modes: &[(f32, f32, f32)], loud: f32, seed: u32) {
        let mut r = Rnd::new(seed);
        for &(hz, amp, fade) in modes {
            if hz > 18_000.0 { continue; }
            let mut o = Osc::new(hz, r.f() * 0.08);
            let mut e = amp * loud;
            let k = (-1.0 / (fade * SR)).exp();
            self.add(at, fade * 7.0, |t| { e *= k; o.next() * e * (t * 2500.0).min(1.0) });
        }
    }
    pub fn shape(&mut self, mut f: impl FnMut(f32, f32) -> f32) { for (i, v) in self.0.iter_mut().enumerate() { *v = f(i as f32 / SR, *v); } }
    /// Brings the loudest point to `peak` and fades both ends so that nothing clicks.
    pub fn done(mut self, peak: f32, tail: f32) -> Vec<i16> {
        // Steady pressure would only cost loudness.
        let mut m = 0.0;
        let k = ease(0.012);
        for v in &mut self.0 { m += (*v - m) * k * 0.25; *v -= m; }
        let top = self.0.iter().fold(1e-6f32, |a, v| a.max(v.abs()));
        let n = self.0.len();
        let tail = ((tail * SR) as usize).clamp(1, n);
        self.0.iter().enumerate().map(|(i, v)| { let e = ((n - i) as f32 / tail as f32).min(1.0) * (i as f32 / 40.0).min(1.0); (v / top * peak * e * e.sqrt() * 32_767.0) as i16 }).collect()
    }
}
/// Rises within `a`, then fades to a third in `d`.
#[inline] pub fn blow(t: f32, a: f32, d: f32) -> f32 { (t / a).min(1.0) * (-(t - a).max(0.0) / d).exp() }
/// Soft saturation.
#[inline] pub fn squash(x: f32) -> f32 { let x = x.clamp(-3.0, 3.0); x * (27.0 + x * x) / (27.0 + 9.0 * x * x) }

/// A room: eight echoes that feed each other.
pub struct Room { lines: [Vec<f32>; 8], at: [usize; 8], damp: [f32; 8], low: [f32; 8], feed: [f32; 8] }
impl Room {
    /// `secs` until the echo is gone.
    pub fn new(secs: f32) -> Room {
        let len = [1433usize, 1783, 1979, 2111, 2557, 2963, 3449, 3803];
        Room { lines: len.map(|n| vec![0.0; n]), at: [0; 8], damp: [0.0; 8], low: [0.0; 8], feed: len.map(|n| 10f32.powf(-3.0 * n as f32 / SR / secs)) }
    }
    #[inline]
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut v = [0.0f32; 8];
        for i in 0..8 {
            let x = self.lines[i][self.at[i]];
            // High tones die first, and the very low ones do not pile up.
            self.damp[i] += (x - self.damp[i]) * 0.42;
            self.low[i] += (self.damp[i] - self.low[i]) * 0.004;
            v[i] = (self.damp[i] - self.low[i]) * self.feed[i];
        }
        let out = (v[0] - v[2] + v[4] - v[6], v[1] - v[3] + v[5] - v[7]);
        // Hadamard mixing: everything reaches everything, nothing gets louder.
        for h in [4, 2, 1] { let mut i = 0; while i < 8 { for j in i..i + h { let (a, b) = (v[j], v[j + h]); v[j] = a + b; v[j + h] = a - b; } i += h * 2; } }
        for i in 0..8 {
            let x = v[i] * 0.353_553_4 + if i & 1 == 0 { l } else { r };
            let n = self.lines[i].len();
            self.lines[i][self.at[i]] = x + 1e-20;
            self.at[i] += 1;
            if self.at[i] == n { self.at[i] = 0; }
        }
        out
    }
}
/// Frequency of a note; 69 is the A of the tuning fork.
pub fn pitch(note: f32) -> f32 { 440.0 * 2f32.powf((note - 69.0) / 12.0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn echoes_fade_and_stay_finite() {
        let mut r = Room::new(2.0);
        let mut tail = 0.0f32;
        for i in 0..RATE * 6 { let x = if i < 200 { 1.0 } else { 0.0 }; let (a, b) = r.run(x, x); assert!(a.is_finite() && b.is_finite()); if i > RATE * 5 { tail = tail.max(a.abs().max(b.abs())); } }
        assert!(tail < 0.001, "{tail}");
    }
    #[test]
    fn sines_keep_their_height_and_pitch() {
        let mut o = Osc::new(441.0, 0.0);
        let (mut top, mut cross, mut last) = (0.0f32, 0, 0.0f32);
        for i in 0..RATE * 20 { let v = o.next(); if i > RATE * 19 { top = top.max(v.abs()); } if last < 0.0 && v >= 0.0 { cross += 1; } last = v; }
        assert!((top - 1.0).abs() < 0.01, "{top}");
        assert!((cross as f32 / 20.0 - 441.0).abs() < 1.0, "{cross}");
    }
    #[test]
    fn filters_pass_what_they_should() {
        let gain = |hz: f32, which: usize| { let (mut f, mut o, g) = (Svf::default(), Osc::new(hz, 0.0), tune(1000.0)); let mut top = 0.0f32; for i in 0..RATE { let v = f.run(o.next(), g, 1.41)[which]; if i > RATE / 2 { top = top.max(v.abs()); } } top };
        assert!(gain(100.0, 0) > 0.95 && gain(10_000.0, 0) < 0.05 && gain(10_000.0, 2) > 0.95 && gain(100.0, 2) < 0.05);
    }
}
