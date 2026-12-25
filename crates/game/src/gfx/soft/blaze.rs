//! Light that is over in a moment: lightning, the flash of an explosion. It flickers faster than a picture can be woven from
//! the ones before, and points drawn just now would stand out from the rest in a grid. So nothing in the world is lit by it.
//! It is laid over the finished picture instead, over everything alike.
use super::super::{cam::View, env::Env};
use crate::pool::{Pool, Split};
use crate::ui::soft::BAND;
use glam::{Vec2, Vec3, vec2, vec3};

/// How much brighter a picture becomes, everywhere and around some places. The numbers are for blue, green and red.
pub struct Blaze { view: View, all: Vec3, /** Middle, reach across and down, and the gain in the middle. */ spots: Vec<(Vec2, Vec2, Vec3)> }
/// Points that share one gain: so many in a row, in so many rows.
const PIECE: (usize, usize) = (8, 4);

impl Blaze {
    /// `glints` are lights close to the ground: place, reach and colour. Nothing comes back if there is nothing to add.
    pub fn new(env: &Env, view: &View, glints: &[(Vec3, f32, Vec3)]) -> Option<Blaze> {
        if env.flash <= 0.0 && glints.is_empty() { return None; }
        // Light on open ground, with and without the flash.
        let light = |e: &Env| e.sun_col * 0.45 + e.sky;
        let base = light(&env.calm());
        // What the film makes of more light, for colours that are neither dark nor bright.
        let gain = |more: Vec3| { let g = (((base + more) / base).powf(0.42) - 1.0) / 0.6; vec3(g.z, g.y, g.x).clamp(Vec3::ZERO, Vec3::splat(4.0)) };
        let spots = glints.iter().filter_map(|&(p, r, col)| {
            let c = view.vp * p.extend(1.0);
            if c.w < view.near { return None; }
            let at = vec2((c.x / c.w * 0.5 + 0.5) * view.size.x, (0.5 - c.y / c.w * 0.5) * view.size.y);
            let wide = r * view.px(p);
            // The ground is seen at an angle, and what stands on it is lit as well.
            let reach = vec2(wide, wide * (-view.fwd.y).clamp(0.35, 1.0));
            let out = (at - at.clamp(Vec2::ZERO, view.size)).abs();
            (out.x < reach.x && out.y < reach.y).then(|| (at, reach, gain(col)))
        }).collect::<Vec<_>>();
        let all = gain(light(env) - base);
        (all.max_element() > 0.004 || !spots.is_empty()).then_some(Blaze { view: *view, all, spots })
    }
    /// How much brighter a place of the picture becomes.
    fn at(&self, p: Vec2) -> Vec3 {
        let mut k = self.all;
        for (at, reach, gain) in &self.spots { let f = 1.0 - ((p - *at) / *reach).length_squared(); if f > 0.0 { k += *gain * (f * f); } }
        k
    }
    /// The bolt itself is in the picture already when its light is laid over everything. This much of its own light is right
    /// beforehand, in red, green and blue, so that it does not count twice.
    pub fn spare(&self, p: Vec3) -> Vec3 {
        let Some((at, _)) = self.view.project(p) else { return Vec3::ONE };
        let k = self.at(at);
        let times = turns(k);
        let left = (1.0 + k / times).powf(-times);
        vec3(left.z, left.y, left.x)
    }
    /// Lights rows of a picture `w` points wide, the first of which is row `y`.
    pub fn over(&self, rows: &mut [u32], w: usize, y: usize) {
        for (j, part) in rows.chunks_mut(w * PIECE.1).enumerate() {
            let cy = (y + j * PIECE.1) as f32 + PIECE.1 as f32 * 0.5;
            if self.spots.is_empty() { lift(part, self.all); continue; }
            for x in (0..w).step_by(PIECE.0) {
                let cx = x as f32 + PIECE.0 as f32 * 0.5;
                let k = self.at(vec2(cx, cy));
                for row in part.chunks_mut(w) { let end = (x + PIECE.0).min(w); lift(&mut row[x..end], k); }
            }
        }
    }
    /// Lights a whole picture.
    pub fn whole(&self, px: &mut [u32], (w, h): (usize, usize), pool: &Pool) {
        let px = Split::new(px);
        pool.run(h.div_ceil(BAND), |_, b| { let (a, z) = (b * BAND, ((b + 1) * BAND).min(h)); self.over(unsafe { px.range(a * w, (z - a) * w) }, w, a) });
    }
}

/// A gain is shared out between so many turns.
fn turns(k: Vec3) -> f32 { k.max_element().ceil().clamp(1.0, 4.0) }
/// Makes points brighter: what is neither black nor white gains most. With a gain above one it happens several times.
fn lift(px: &mut [u32], k: Vec3) {
    let times = turns(k);
    let part = (k / times * 64.25).round().as_ivec3().to_array().map(|v| v as i16);
    if part == [0; 3] { return; }
    let times = times as usize;
    // Four points at once where that is known how, and one by one from there on.
    #[cfg(not(target_arch = "x86_64"))]
    let i = 0;
    #[cfg(target_arch = "x86_64")]
    let i = unsafe {
        use std::arch::x86_64::*;
        let mut i = 0;
        let (zero, full) = (_mm_setzero_si128(), _mm_set1_epi16(255));
        let part = _mm_set_epi16(0, part[2], part[1], part[0], 0, part[2], part[1], part[0]);
        while i + 4 <= px.len() {
            let p = px.as_mut_ptr().add(i) as *mut __m128i;
            let c = _mm_loadu_si128(p);
            let (mut a, mut b) = (_mm_unpacklo_epi8(c, zero), _mm_unpackhi_epi8(c, zero));
            for _ in 0..times {
                let more = |v: __m128i| _mm_add_epi16(v, _mm_mulhrs_epi16(_mm_slli_epi16::<1>(_mm_mullo_epi16(v, _mm_sub_epi16(full, v))), part));
                (a, b) = (more(a), more(b));
            }
            _mm_storeu_si128(p, _mm_packus_epi16(a, b));
            i += 4;
        }
        i
    };
    for c in &mut px[i..] {
        let mut v = c.to_le_bytes();
        for _ in 0..times { for (v, k) in v.iter_mut().zip(part) { let c = *v as i32; *v = (c + ((c * (255 - c) * 2 * k as i32 + 0x4000) >> 15)).min(255) as u8; } }
        *c = u32::from_le_bytes(v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Everything gets brighter and nothing overtakes anything else, whatever the gain; both ways of reckoning agree.
    #[test]
    fn brighter_in_the_same_order() {
        for k in [vec3(0.05, 0.1, 0.15), vec3(0.6, 0.8, 1.0), vec3(3.9, 2.0, 0.4)] {
            let ramp: Vec<u32> = (0..256u32).map(|v| v * 0x010101).collect();
            let mut fast = ramp.clone();
            lift(&mut fast, k);
            let mut plain = ramp.clone();
            for c in plain.chunks_mut(1) { lift(c, k); }
            assert_eq!(fast, plain, "{k}");
            for (was, now) in ramp.iter().zip(&fast) { for s in [0, 8, 16] { assert!(now >> s & 255 >= was >> s & 255, "{k}: {was:06x} became {now:06x}"); } }
            for w in fast.windows(2) { for s in [0, 8, 16] { assert!(w[1] >> s & 255 >= w[0] >> s & 255, "{k}: {:06x} after {:06x}", w[1], w[0]); } }
            assert_eq!((fast[0], fast[255]), (0, 0xffffff));
        }
    }
    /// What was dimmed before the flash looks nearly as if the flash had never been laid over it. Under the strongest ones,
    /// a moment after a bomb, lights of middle strength come out somewhat brighter.
    #[test]
    fn a_bolt_is_not_lit_by_itself() {
        let view = crate::gfx::cam::Camera::new(vec2(64.0, 64.0)).view(vec2(160.0, 90.0));
        let place = vec3(32.0, 0.0, 32.0);
        let at = view.project(place).unwrap().0;
        for (k, off) in [(vec3(0.2, 0.1, 0.0), 8), (vec3(0.9, 0.5, 0.3), 24), (vec3(3.9, 2.5, 1.2), 42)] {
            let b = Blaze { view, all: k * 0.4, spots: vec![(at, vec2(50.0, 30.0), k * 0.6)] };
            for light in [0.02f32, 0.2, 1.0, 6.0] {
                let mut px = [crate::gfx::soft::raster::kindle(0, 1.0, (light * b.spare(place)).to_array())];
                lift(&mut px, k);
                let want = crate::gfx::soft::raster::kindle(0, 1.0, [light; 3]);
                for s in [0, 8, 16] { let (got, want) = ((px[0] >> s & 255) as i32, (want >> s & 255) as i32); assert!((got - want).abs() < off, "{light} under {k}: {got} instead of {want}"); }
            }
        }
    }
    /// A strike lights its surroundings and leaves the far corner alone.
    #[test]
    fn a_light_ends_at_its_reach() {
        let (w, h) = (160usize, 90usize);
        let view = crate::gfx::cam::Camera::new(vec2(64.0, 64.0)).view(vec2(w as f32, h as f32));
        let b = Blaze { view, all: Vec3::ZERO, spots: vec![(vec2(40.0, 40.0), vec2(50.0, 30.0), Vec3::splat(1.0))] };
        let mut px = vec![0x404040u32; w * h];
        b.whole(&mut px, (w, h), &Pool::new(2));
        assert!(px[40 * w + 40] & 255 > 100, "{:06x}", px[40 * w + 40]);
        assert_eq!((px[40 * w + 140], px[80 * w + 40]), (0x404040, 0x404040));
        // From the middle outwards it only gets darker.
        for x in 41..w { assert!(px[40 * w + x] <= px[40 * w + x - 1], "point {x}"); }
    }
}
