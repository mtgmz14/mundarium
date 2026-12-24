//! Deterministic building blocks: maths, random numbers, noise and an id-stable pool.
use serde::{Deserialize, Serialize};

/// Maths with bit-identical results on every platform.
pub mod m {
    #[inline] pub fn sin(x: f32) -> f32 { libm::sinf(x) }
    #[inline] pub fn cos(x: f32) -> f32 { libm::cosf(x) }
    #[inline] pub fn exp(x: f32) -> f32 { libm::expf(x) }
    #[inline] pub fn ln(x: f32) -> f32 { libm::logf(x) }
    #[inline] pub fn pow(x: f32, y: f32) -> f32 { libm::powf(x, y) }
    #[inline] pub fn atan2(y: f32, x: f32) -> f32 { libm::atan2f(y, x) }
}

#[inline] pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
#[inline] pub fn sat(x: f32) -> f32 { x.clamp(0.0, 1.0) }
/// Smooth step between `a` and `b`; `a` may be larger than `b` for a falling edge.
#[inline]
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = sat((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// Small, fast generator (wyrand). The whole simulation draws from one instance.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng { s: u64 }

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng { s: seed ^ 0x9e37_79b9_7f4a_7c15 };
        r.next(); r.next();
        r
    }
    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> u64 {
        self.s = self.s.wrapping_add(0x60be_e2be_e120_fc15);
        let t = (self.s as u128).wrapping_mul((self.s ^ 0xa3b1_9535_4a39_b70d) as u128);
        ((t >> 64) ^ t) as u64
    }
    /// Uniform in `0..1`.
    #[inline] pub fn f(&mut self) -> f32 { (self.next() >> 40) as f32 / (1u64 << 24) as f32 }
    #[inline] pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
    /// Uniform in `0..n`; returns 0 for `n == 0`.
    #[inline] pub fn below(&mut self, n: usize) -> usize { ((self.next() >> 32).wrapping_mul(n as u64) >> 32) as usize }
    #[inline] pub fn int(&mut self, a: i32, b: i32) -> i32 { a + self.below((b - a + 1).max(1) as usize) as i32 }
    #[inline] pub fn chance(&mut self, p: f32) -> bool { self.f() < p }
    /// Roughly normal, mean 0, deviation 1.
    pub fn gauss(&mut self) -> f32 { (0..6).map(|_| self.f()).sum::<f32>() * std::f32::consts::SQRT_2 - 3.0 * std::f32::consts::SQRT_2 }
    /// Rounds to a neighbouring integer so that the average is preserved.
    pub fn round(&mut self, x: f32) -> i32 { let b = x.floor(); b as i32 + (self.f() < x - b) as i32 }
}

#[inline]
pub fn hash2(x: i32, y: i32, s: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ s.wrapping_mul(0xcb1a_b31f);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}
#[inline] pub fn hash01(x: i32, y: i32, s: u32) -> f32 { (hash2(x, y, s) >> 8) as f32 / (1u32 << 24) as f32 }

/// Gradient noise, roughly `-1..1`.
pub fn gnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (xi, yi) = (xf as i32, yf as i32);
    let (fx, fy) = (x - xf, y - yf);
    let g = |ix: i32, iy: i32, dx: f32, dy: f32| {
        const D: f32 = 0.923_879_5; const E: f32 = 0.382_683_43;
        match hash2(ix, iy, s) & 7 {
            0 => D * dx + E * dy, 1 => E * dx + D * dy, 2 => -E * dx + D * dy, 3 => -D * dx + E * dy,
            4 => -D * dx - E * dy, 5 => -E * dx - D * dy, 6 => E * dx - D * dy, _ => D * dx - E * dy,
        }
    };
    let q = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (u, v) = (q(fx), q(fy));
    lerp(lerp(g(xi, yi, fx, fy), g(xi + 1, yi, fx - 1.0, fy), u),
         lerp(g(xi, yi + 1, fx, fy - 1.0), g(xi + 1, yi + 1, fx - 1.0, fy - 1.0), u), v) * 1.5
}

pub fn fbm(mut x: f32, mut y: f32, oct: u32, s: u32) -> f32 {
    let (mut sum, mut a) = (0.0, 0.5);
    for i in 0..oct {
        sum += a * gnoise(x, y, s.wrapping_add(i * 131));
        // Rotating each octave hides the lattice.
        (x, y) = (x * 1.616 - y * 1.212 + 17.3, x * 1.212 + y * 1.616 - 9.1);
        a *= 0.5;
    }
    sum
}

/// Ridged multifractal in `0..1`; crests are sharp, valleys wide.
pub fn ridged(mut x: f32, mut y: f32, oct: u32, s: u32) -> f32 {
    let (mut sum, mut a, mut w) = (0.0, 0.5, 1.0);
    for i in 0..oct {
        let n = 1.0 - gnoise(x, y, s.wrapping_add(i * 131)).abs();
        let n = n * n * w;
        w = sat(n * 1.6);
        sum += n * a;
        (x, y) = (x * 1.616 - y * 1.212 + 17.3, x * 1.212 + y * 1.616 - 9.1);
        a *= 0.5;
    }
    sat(sum)
}

/// Stable handle to a slot in a [`Pool`]. Slot in the low 20 bits, generation above.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub struct Id(pub u32);
impl Id {
    pub const NONE: Id = Id(0);
    #[inline] pub fn slot(self) -> usize { (self.0 & 0xf_ffff) as usize }
    #[inline] pub fn some(self) -> bool { self.0 != 0 }
    #[inline] pub fn none(self) -> bool { self.0 == 0 }
}
impl std::fmt::Debug for Id {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "#{}.{}", self.0 & 0xf_ffff, self.0 >> 20) }
}

/// Slot storage with generation-checked handles. Iteration follows slot order, so it is deterministic.
#[derive(Clone, Serialize, Deserialize)]
pub struct Pool<T> { items: Vec<Option<T>>, gens: Vec<u16>, free: Vec<u32>, len: usize }

impl<T> Default for Pool<T> {
    fn default() -> Self { Pool { items: vec![None], gens: vec![0], free: vec![], len: 0 } } // slot 0 is Id::NONE
}

impl<T> Pool<T> {
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    /// Number of slots, including empty ones. Useful for staggered loops.
    pub fn slots(&self) -> usize { self.items.len() }
    pub fn add(&mut self, t: T) -> Id {
        self.len += 1;
        if let Some(s) = self.free.pop() {
            self.items[s as usize] = Some(t);
            return Id(s | (self.gens[s as usize] as u32) << 20);
        }
        self.items.push(Some(t));
        self.gens.push(1);
        Id((self.items.len() - 1) as u32 | 1 << 20)
    }
    pub fn remove(&mut self, id: Id) -> Option<T> {
        let s = id.slot();
        if !self.has(id) { return None; }
        let t = self.items[s].take();
        self.gens[s] = if self.gens[s] >= 0xfff { 1 } else { self.gens[s] + 1 };
        self.free.push(s as u32);
        self.len -= 1;
        t
    }
    #[inline] pub fn has(&self, id: Id) -> bool {
        let s = id.slot();
        id.some() && s < self.items.len() && self.gens[s] as u32 == id.0 >> 20 && self.items[s].is_some()
    }
    #[inline] pub fn get(&self, id: Id) -> Option<&T> { if self.has(id) { self.items[id.slot()].as_ref() } else { None } }
    #[inline] pub fn get_mut(&mut self, id: Id) -> Option<&mut T> { if self.has(id) { self.items[id.slot()].as_mut() } else { None } }
    /// Current handle of an occupied slot.
    #[inline] pub fn id_at(&self, slot: usize) -> Option<Id> {
        self.items.get(slot)?.as_ref().map(|_| Id(slot as u32 | (self.gens[slot] as u32) << 20))
    }
    #[inline] pub fn at(&self, slot: usize) -> Option<&T> { self.items.get(slot)?.as_ref() }
    #[inline] pub fn at_mut(&mut self, slot: usize) -> Option<&mut T> { self.items.get_mut(slot)?.as_mut() }
    pub fn iter(&self) -> impl Iterator<Item = (Id, &T)> {
        self.items.iter().enumerate().filter_map(|(s, t)| t.as_ref().map(|t| (Id(s as u32 | (self.gens[s] as u32) << 20), t)))
    }
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Id, &mut T)> {
        let g = &self.gens;
        self.items.iter_mut().enumerate().filter_map(move |(s, t)| t.as_mut().map(|t| (Id(s as u32 | (g[s] as u32) << 20), t)))
    }
    pub fn ids(&self) -> Vec<Id> { self.iter().map(|(i, _)| i).collect() }
}
impl<T> std::ops::Index<Id> for Pool<T> {
    type Output = T;
    #[inline] fn index(&self, id: Id) -> &T { self.get(id).expect("stale id") }
}
impl<T> std::ops::IndexMut<Id> for Pool<T> {
    #[inline] fn index_mut(&mut self, id: Id) -> &mut T { self.get_mut(id).expect("stale id") }
}

/// FNV-1a, used to fingerprint the world state in determinism tests.
pub struct Fnv(pub u64);
impl Default for Fnv { fn default() -> Self { Fnv(0xcbf2_9ce4_8422_2325) } }
impl Fnv {
    pub fn bytes(&mut self, b: &[u8]) { for &x in b { self.0 = (self.0 ^ x as u64).wrapping_mul(0x100_0000_01b3); } }
}
