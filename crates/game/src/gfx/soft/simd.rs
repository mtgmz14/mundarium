//! Four numbers at a time: SSE where the processor has it, plain arrays elsewhere.
use std::ops::{Add, Div, Mul, Neg, Sub};

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;
    #[derive(Clone, Copy)]
    #[repr(transparent)]
    pub struct F4(pub __m128);
    impl F4 {
        #[inline(always)] pub fn all(v: f32) -> F4 { unsafe { F4(_mm_set1_ps(v)) } }
        #[inline(always)] pub fn new(a: f32, b: f32, c: f32, d: f32) -> F4 { unsafe { F4(_mm_set_ps(d, c, b, a)) } }
        #[inline(always)] pub fn read(s: &[f32]) -> F4 { let s: &[f32; 4] = s[..4].try_into().unwrap(); unsafe { F4(_mm_loadu_ps(s.as_ptr())) } }
        #[inline(always)] pub fn write(self, s: &mut [f32]) { let s: &mut [f32; 4] = (&mut s[..4]).try_into().unwrap(); unsafe { _mm_storeu_ps(s.as_mut_ptr(), self.0) } }
        #[inline(always)] pub fn arr(self) -> [f32; 4] { let mut a = [0.0; 4]; self.write(&mut a); a }
        #[inline(always)] pub fn first(self) -> f32 { unsafe { _mm_cvtss_f32(self.0) } }
        /// Whole parts, rounded towards zero.
        #[inline(always)] pub fn ints(self) -> [i32; 4] { let mut a = [0i32; 4]; unsafe { _mm_storeu_si128(a.as_mut_ptr() as *mut _, _mm_cvttps_epi32(self.0)) } a }
        #[inline(always)] pub fn min(self, o: F4) -> F4 { unsafe { F4(_mm_min_ps(self.0, o.0)) } }
        #[inline(always)] pub fn max(self, o: F4) -> F4 { unsafe { F4(_mm_max_ps(self.0, o.0)) } }
        #[inline(always)] pub fn sqrt(self) -> F4 { unsafe { F4(_mm_sqrt_ps(self.0)) } }
        #[inline(always)] pub fn floor(self) -> F4 { unsafe { F4(_mm_floor_ps(self.0)) } }
        #[inline(always)] pub fn abs(self) -> F4 { unsafe { F4(_mm_andnot_ps(_mm_set1_ps(-0.0), self.0)) } }
        /// All bits set where `self < o`.
        #[inline(always)] pub fn lt(self, o: F4) -> F4 { unsafe { F4(_mm_cmplt_ps(self.0, o.0)) } }
        /// What both masks have in common.
        #[inline(always)] pub fn and(self, o: F4) -> F4 { unsafe { F4(_mm_and_ps(self.0, o.0)) } }
        /// `a` where the mask is set, `b` elsewhere.
        #[inline(always)] pub fn pick(mask: F4, a: F4, b: F4) -> F4 { unsafe { F4(_mm_blendv_ps(b.0, a.0, mask.0)) } }
        #[inline(always)] pub fn bits(self) -> i32 { unsafe { _mm_movemask_ps(self.0) } }
        /// Four packed pixels taken apart into channels `0..=1`.
        #[inline(always)] pub fn channels(k: [u32; 4]) -> [F4; 4] {
            unsafe {
                let v = _mm_loadu_si128(k.as_ptr() as *const _);
                let m = _mm_set1_epi32(255);
                let s = _mm_set1_ps(1.0 / 255.0);
                let f = |x| F4(_mm_mul_ps(_mm_cvtepi32_ps(x), s));
                [f(_mm_and_si128(v, m)), f(_mm_and_si128(_mm_srli_epi32::<8>(v), m)), f(_mm_and_si128(_mm_srli_epi32::<16>(v), m)), f(_mm_srli_epi32::<24>(v))]
            }
        }
        #[inline(always)] pub fn add_(self, o: F4) -> F4 { unsafe { F4(_mm_add_ps(self.0, o.0)) } }
        #[inline(always)] pub fn sub_(self, o: F4) -> F4 { unsafe { F4(_mm_sub_ps(self.0, o.0)) } }
        #[inline(always)] pub fn mul_(self, o: F4) -> F4 { unsafe { F4(_mm_mul_ps(self.0, o.0)) } }
        #[inline(always)] pub fn div_(self, o: F4) -> F4 { unsafe { F4(_mm_div_ps(self.0, o.0)) } }
    }
}
#[cfg(not(target_arch = "x86_64"))]
mod imp {
    #[derive(Clone, Copy)]
    pub struct F4(pub [f32; 4]);
    impl F4 {
        #[inline(always)] fn on(self, o: F4, f: impl Fn(f32, f32) -> f32) -> F4 { F4(std::array::from_fn(|i| f(self.0[i], o.0[i]))) }
        #[inline(always)] pub fn all(v: f32) -> F4 { F4([v; 4]) }
        #[inline(always)] pub fn new(a: f32, b: f32, c: f32, d: f32) -> F4 { F4([a, b, c, d]) }
        #[inline(always)] pub fn read(s: &[f32]) -> F4 { F4([s[0], s[1], s[2], s[3]]) }
        #[inline(always)] pub fn write(self, s: &mut [f32]) { s[..4].copy_from_slice(&self.0) }
        #[inline(always)] pub fn arr(self) -> [f32; 4] { self.0 }
        #[inline(always)] pub fn first(self) -> f32 { self.0[0] }
        #[inline(always)] pub fn ints(self) -> [i32; 4] { self.0.map(|v| v as i32) }
        #[inline(always)] pub fn min(self, o: F4) -> F4 { self.on(o, f32::min) }
        #[inline(always)] pub fn max(self, o: F4) -> F4 { self.on(o, f32::max) }
        #[inline(always)] pub fn sqrt(self) -> F4 { F4(self.0.map(f32::sqrt)) }
        #[inline(always)] pub fn floor(self) -> F4 { F4(self.0.map(f32::floor)) }
        #[inline(always)] pub fn abs(self) -> F4 { F4(self.0.map(f32::abs)) }
        #[inline(always)] pub fn lt(self, o: F4) -> F4 { self.on(o, |a, b| f32::from_bits(if a < b { u32::MAX } else { 0 })) }
        #[inline(always)] pub fn and(self, o: F4) -> F4 { self.on(o, |a, b| f32::from_bits(a.to_bits() & b.to_bits())) }
        #[inline(always)] pub fn pick(mask: F4, a: F4, b: F4) -> F4 { F4(std::array::from_fn(|i| if mask.0[i].to_bits() >> 31 != 0 { a.0[i] } else { b.0[i] })) }
        #[inline(always)] pub fn bits(self) -> i32 { (0..4).map(|i| ((self.0[i].to_bits() >> 31) as i32) << i).sum() }
        #[inline(always)] pub fn channels(k: [u32; 4]) -> [F4; 4] { std::array::from_fn(|c| F4(k.map(|v| (v >> (c * 8) & 255) as f32 / 255.0))) }
        #[inline(always)] pub fn add_(self, o: F4) -> F4 { self.on(o, |a, b| a + b) }
        #[inline(always)] pub fn sub_(self, o: F4) -> F4 { self.on(o, |a, b| a - b) }
        #[inline(always)] pub fn mul_(self, o: F4) -> F4 { self.on(o, |a, b| a * b) }
        #[inline(always)] pub fn div_(self, o: F4) -> F4 { self.on(o, |a, b| a / b) }
    }
}
pub use imp::F4;
impl Add for F4 { type Output = F4; #[inline(always)] fn add(self, o: F4) -> F4 { self.add_(o) } }
impl Sub for F4 { type Output = F4; #[inline(always)] fn sub(self, o: F4) -> F4 { self.sub_(o) } }
impl Mul for F4 { type Output = F4; #[inline(always)] fn mul(self, o: F4) -> F4 { self.mul_(o) } }
impl Div for F4 { type Output = F4; #[inline(always)] fn div(self, o: F4) -> F4 { self.div_(o) } }
impl Add<f32> for F4 { type Output = F4; #[inline(always)] fn add(self, o: f32) -> F4 { self.add_(F4::all(o)) } }
impl Sub<f32> for F4 { type Output = F4; #[inline(always)] fn sub(self, o: f32) -> F4 { self.sub_(F4::all(o)) } }
impl Mul<f32> for F4 { type Output = F4; #[inline(always)] fn mul(self, o: f32) -> F4 { self.mul_(F4::all(o)) } }
impl Neg for F4 { type Output = F4; #[inline(always)] fn neg(self) -> F4 { F4::all(0.0).sub_(self) } }

#[inline(always)] pub fn sat(x: F4) -> F4 { x.max(F4::all(0.0)).min(F4::all(1.0)) }
/// Smooth step between two constants; `a` may be greater than `b`.
#[inline(always)] pub fn sm(a: f32, b: f32, x: F4) -> F4 { let t = sat((x - a) * (1.0 / (b - a))); t * t * (F4::all(3.0) - t * 2.0) }
#[inline(always)] pub fn mix(a: F4, b: F4, t: F4) -> F4 { a + (b - a) * t }
/// `1 - x`
#[inline(always)] pub fn not(x: F4) -> F4 { F4::all(1.0) - x }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lanes() {
        let a = F4::new(1.0, -2.5, 3.25, 9.0);
        assert_eq!((a * 2.0 + 1.0).arr(), [3.0, -4.0, 7.5, 19.0]);
        assert_eq!(a.floor().arr(), [1.0, -3.0, 3.0, 9.0]);
        assert_eq!(a.ints(), [1, -2, 3, 9]);
        assert_eq!(a.abs().arr(), [1.0, 2.5, 3.25, 9.0]);
        assert_eq!(F4::pick(a.lt(F4::all(2.0)), F4::all(1.0), F4::all(0.0)).arr(), [1.0, 1.0, 0.0, 0.0]);
        assert_eq!(a.lt(F4::all(2.0)).bits(), 0b0011);
        assert_eq!(a.lt(F4::all(2.0)).and(F4::all(-1.0).lt(a)).bits(), 0b0001);
        let c = F4::channels([0x04030201, 0, 0xff, 0x80000000]);
        assert_eq!(c.map(|v| (v * 255.0 + 0.5).ints()), [[1, 0, 255, 0], [2, 0, 0, 0], [3, 0, 0, 0], [4, 0, 0, 128]]);
        assert!((sm(1.0, 0.0, F4::all(0.25)).arr()[0] - 0.84375).abs() < 1e-6);
    }
}
