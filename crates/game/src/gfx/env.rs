//! Light and air for the hour, the season and the weather.
use glam::{Mat4, Vec2, Vec3, vec2, vec3};
use mundarium_sim::util::{lerp, sat, smooth};

#[derive(Clone, Copy, Debug)]
pub struct Env {
    pub time: f32, pub day: f32, pub season: f32, pub heat: f32, pub warm: f32, pub gloom: f32, pub wind: Vec2, pub drift: Vec2,
    /// Direction towards the brighter of sun and moon.
    pub sun: Vec3, pub sun_col: Vec3, pub sky: Vec3, pub low: Vec3, pub fog: Vec3, pub haze: f32,
    /// 0 by day, 1 at night: how much windows and lamps matter.
    pub night: f32, pub clouds: f32, pub flash: f32,
    /// Years that pass in a second while the world runs, 0 while it stands still.
    pub pace: f32,
}
/// So much of a year a picture may be ahead of the world at most.
const AHEAD: f32 = 0.12;
impl Env {
    pub fn new(time: f32, day: f32, season: f32, heat: f32, warm: f32, gloom: f32, wind: Vec2, drift: Vec2, flash: f32) -> Env {
        let a = (day - 0.5) * std::f32::consts::TAU;
        let up = a.cos();
        // The sun shines from the side for most of the day, so that shadows show the shape of things even at noon, and goes
        // down behind the scene, with long shadows towards the viewer. It never climbs very high, a little higher in summer.
        let high = 0.63 + 0.09 * ((season - 0.37) * std::f32::consts::TAU).cos();
        let arc = |t: f32, h: f32| { let e = (t.cos() * h).max(0.0); let az = -1.22 - t * 0.80; vec3(-az.sin() * (1.0 - e * e).sqrt(), e.max(0.17), az.cos() * (1.0 - e * e).sqrt() * 0.86).normalize() };
        let sun = arc(a.clamp(-1.52, 1.52), high);
        let ma = if day < 0.5 { (day) * std::f32::consts::TAU } else { (day - 1.0) * std::f32::consts::TAU };
        let moon = arc(ma.clamp(-1.4, 1.4) * 0.8, 0.76);
        let dayk = smooth(-0.06, 0.26, up);
        // The eye gets used to the fading light: a low sun is redder, not only weaker. After it the sky glows for a while.
        let low_sun = smooth(0.62, 0.02, up);
        let warmth = low_sun * dayk;
        let twilight = smooth(0.32, 0.03, up) * smooth(-0.36, -0.02, up);
        let night = smooth(0.16, -0.14, up);
        let dim = 1.0 - gloom * 0.75;
        let s = vec3(1.0, 0.955, 0.87).lerp(vec3(1.0, 0.55, 0.25), warmth) * 2.92 * (1.0 + 0.62 * low_sun) * dayk * dim;
        let m = vec3(0.42, 0.58, 1.0) * 0.78 * smooth(0.02, -0.16, up);
        let (dir, col) = if s.element_sum() > m.element_sum() { (sun, s) } else { (moon, m) };
        let sky = vec3(0.47, 0.60, 0.80) * 0.90 * dayk * (0.55 + 0.45 * dim) + vec3(0.84, 0.55, 0.52) * 0.80 * warmth + vec3(0.36, 0.31, 0.52) * 0.52 * twilight + vec3(0.100, 0.150, 0.28) * 1.08 * night;
        let low = vec3(0.42, 0.36, 0.27) * 0.42 * dayk + vec3(0.055, 0.065, 0.105) * night + vec3(0.42, 0.25, 0.17) * 0.55 * warmth;
        let fog = vec3(0.62, 0.72, 0.84) * 0.62 * dayk * dim + vec3(0.95, 0.62, 0.46) * 0.95 * warmth + vec3(0.03, 0.045, 0.085) * night;
        let fl = Vec3::splat(flash);
        Env { time, day, season, heat, warm, gloom, wind, drift, sun: dir, sun_col: col + fl * 1.4, sky: sky + fl * vec3(0.7, 0.78, 1.0), low: low + fl * 0.3, fog, haze: 0.10 + gloom * 0.5, night, clouds: 0.36, flash, pace: 0.0 }
    }
    /// The same hour without lightning and explosions: what is painted to last must not remember a flash.
    pub fn calm(&self) -> Env { if self.flash <= 0.0 { *self } else { Env { pace: self.pace, ..Env::new(self.time, self.day, self.season, self.heat, self.warm, self.gloom, self.wind, self.drift, 0.0) } } }
    /// The same air some seconds later, if everything goes on as it does now.
    pub fn later(&self, seconds: f32) -> Env {
        if self.pace <= 0.0 { return *self; }
        let seconds = seconds.min(AHEAD / self.pace);
        // As the world itself does it: nights pass faster, and the warmth follows the season.
        let haste = 0.72 + 1.38 * smooth(0.0, -0.3, -(self.day * std::f32::consts::TAU).cos());
        let day = (self.day + haste * seconds / mundarium_sim::model::DAY_SECONDS).fract();
        let season = (self.season + self.pace * seconds).fract();
        let wave = |s: f32| 9.5 * ((s - 0.40) * std::f32::consts::TAU).cos();
        Env { pace: self.pace, ..Env::new(self.time, day, season, self.heat + wave(season) - wave(self.season), self.warm, self.gloom, self.wind, self.drift, self.flash) }
    }
    /// The same hour, but in no earlier season than a picture that has just been seen. Whoever slows down the time does not want
    /// to see it run backwards: the year stands still until the world has caught up with what was expected of it.
    pub fn not_before(&self, seen: &Env) -> Env {
        let ahead = (seen.season - self.season).rem_euclid(1.0);
        if ahead <= 0.0 || ahead > 2.0 * AHEAD { return *self; }
        let wave = |s: f32| 9.5 * ((s - 0.40) * std::f32::consts::TAU).cos();
        Env { pace: self.pace, ..Env::new(self.time, self.day, seen.season, self.heat + wave(seen.season) - wave(self.season), self.warm, self.gloom, self.wind, self.drift, self.flash) }
    }
    /// Orthographic view from the light, fitted around a sphere, and how deep it reaches.
    pub fn light_view(&self, centre: Vec3, r: f32, texels: f32) -> (Mat4, f32) {
        let up = if self.sun.y > 0.99 { Vec3::X } else { Vec3::Y };
        let right = self.sun.cross(up).normalize();
        let u = right.cross(self.sun);
        // Snap to whole texels, otherwise shadow edges crawl when the camera moves.
        let t = 2.0 * r / texels;
        let c = centre - right * (centre.dot(right).rem_euclid(t)) - u * (centre.dot(u).rem_euclid(t));
        let far = r * 2.0 + 120.0;
        (super::cam::ortho(2.0 * r, 2.0 * r, 0.0, far) * super::cam::look(c + self.sun * (far * 0.5), -self.sun, up), far)
    }
    /// Thickness of the air between the eye and the land. A model looked at from above stays clear.
    pub fn air(&self, zoom: f32) -> f32 { self.haze * 3.0 * lerp(1.0, 0.30, smooth(0.62, 0.98, zoom)) }
    /// Mist of the early morning, thinner for a high eye.
    pub fn dawn(&self, zoom: f32) -> f32 { smooth(0.17, 0.25, self.day) * smooth(0.36, 0.27, self.day) * 0.42 * (1.0 - self.gloom * 0.4) * smooth(1.0, 0.7, zoom) }
    /// Snow on roofs and trees. It comes a little later than on the ground and melts sooner.
    pub fn snow(&self, celsius: f32) -> f32 { smooth(0.2, -3.6, celsius + self.heat) }
    /// Leaves turn in the autumn and keep their colour until they fall; the new ones are green.
    pub fn autumn(&self) -> f32 { smooth(0.46, 0.60, self.season) * smooth(0.985, 0.93, self.season) }
    pub fn bare(&self) -> f32 { let d = ((self.season - 0.88 + 0.5).rem_euclid(1.0) - 0.5).abs(); smooth(0.18, 0.05, d) }
    /// Brightness of open ground, used by simple effects that need one number.
    pub fn level(&self) -> f32 { sat((self.sun_col * 0.30 + self.sky).element_sum() / 3.0) }
}
pub fn heading(a: f32) -> Vec2 { vec2(a.cos(), a.sin()) }

#[cfg(test)]
mod tests {
    use super::*;
    /// Whoever goes from ten times the speed back to the usual one sees the year stand still for a while. It never runs backwards.
    #[test]
    fn the_year_does_not_run_backwards() {
        let at = |season: f32, pace: f32| Env { pace, ..Env::new(0.0, 0.5, season, 15.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0) };
        // Shown is always the season that was expected when the picture was begun.
        let (mut season, mut shown) = (0.10f32, at(0.10, 1.0 / 6.0));
        let (mut stood, mut went) = (0, 0.0);
        for i in 0..400 {
            let pace = if i < 40 { 1.0 / 6.0 } else { 1.0 / 60.0 };
            season = (season + pace * 0.1).fract();
            let now = at(season, pace);
            let next = now.later(1.5).not_before(&shown);
            let step = (next.season - shown.season + 0.5).rem_euclid(1.0) - 0.5;
            assert!(step >= -1e-5, "picture {i}: the year went back by {step}");
            stood += (step.abs() < 1e-6) as u32;
            went += step;
            shown = next;
        }
        let ahead = (shown.season - season + 0.5).rem_euclid(1.0) - 0.5;
        assert!(stood > 5 && went > 0.5 && ahead.abs() < 0.04, "stood still {stood} times, went on by {went}, {ahead} ahead at the end");
        // A new world, or one that was loaded, may have any season.
        assert_eq!(at(0.3, 0.1).not_before(&at(0.9, 0.1)).season, 0.3);
    }
}
