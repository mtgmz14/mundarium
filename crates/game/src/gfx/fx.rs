//! Everything that burns, blows, falls and glows. Works out from the snapshot and from a short list of recent happenings which
//! pictures to show; both renderers read the same list. Nearly nothing is remembered between frames: a puff of smoke is a function
//! of its place, its number and the clock, so a pause freezes an explosion in the air.
use super::airships;
use super::cam::View;
use super::ground::Ground;
use super::noise::Pic;
use super::scene::*;
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::air::KEEL;
use mundarium_sim::culture::Culture;
use mundarium_sim::map::Tree;
use mundarium_sim::model::{Cloud, Hazard, Kind, Sky};
use mundarium_sim::model::Fx as Event;
use mundarium_sim::util::{hash01, lerp, sat, smooth};
use mundarium_sim::world::World;
use std::f32::consts::TAU;

/// Side of the shade map of the clouds.
pub const SHADE: usize = 128;
/// Direction from which stones fall from the sky.
const FALL: Vec3 = vec3(-0.520, 0.785, -0.337);

#[derive(Clone, Copy)]
struct Live { what: Event, t0: f32, life: f32, seed: i32 }

#[derive(Default)]
pub struct Fx {
    live: Vec<Live>,
    /// Seconds of effect time; stands still in pause.
    pub clock: f32,
    /// Extra light over the whole picture, dies away quickly.
    pub flash: f32,
    /// How far the wind has carried the clouds.
    pub drift: Vec2,
    /// Trembling of the table, strongest near the source.
    quakes: Vec<(Vec2, f32, f32)>,
    count: i32,
}

fn h(a: i32, b: i32, k: u32) -> f32 { hash01(a, b, k) }
/// Colour of burning gas: 1 white hot, 0 no light.
fn blaze(t: f32) -> Vec3 {
    let t = t.clamp(0.0, 1.0);
    let k = [vec3(0.0, 0.0, 0.0), vec3(1.9, 0.36, 0.04), vec3(5.0, 1.55, 0.18), vec3(8.0, 4.4, 0.95), vec3(12.0, 10.0, 6.4)];
    let x = t * 4.0;
    let i = (x as usize).min(3);
    let f = x - i as f32;
    // The last embers die quickly; a long red afterglow would only tint the smoke pink.
    k[i].lerp(k[i + 1], if i == 0 { f * f } else { f })
}

impl Fx {
    pub fn new(clock: f32, drift: Vec2) -> Fx { Fx { clock, drift, ..Default::default() } }
    /// Takes over what has happened since the last picture.
    pub fn feed(&mut self, list: &[Event]) {
        for e in list {
            let life = match e {
                Event::Hit(_) => 0.35, Event::Arrow(..) => 0.45, Event::Shot(..) => 0.9, Event::Cannon(..) => 2.4, Event::Built(..) => 1.1, Event::Fell(..) => 1.0, Event::Splash(..) => 0.9,
                Event::Lightning(_) => 0.70, Event::Ignite(_) => 0.7, Event::Steam(_) => 1.7, Event::Crash(..) => 1.8, Event::Impact(..) => 12.0, Event::Flash(..) => 8.5, Event::Atom(..) => 36.0,
                Event::Bless(_, _, k) => [2.8, 3.0, 4.4, 4.6, 5.0, 6.5, 3.0, 3.4][*k as usize & 7], Event::Curse(_, _, k) => [5.6, 3.4, 5.6, 5.2][*k as usize & 3], Event::Birth(_) => 1.4, Event::Death(_) => 1.5, Event::Cheer(_) => 1.9, Event::LavaBomb(..) => 2.9, Event::Tremor(..) => 0.9, Event::Coin(_) => 0.7,
                Event::Wed(_) => 2.0, Event::Epoch(..) => 4.0, Event::Rail(_) => 0.9, Event::Shell(..) => 2.4, Event::Burst(..) => 7.0, Event::Whirl(_) => continue,
            };
            match e {
                Event::Tremor(p, k) => self.quakes.push((*p, *k, self.clock)),
                Event::Impact(p, r) => { self.flash = self.flash.max(1.1); self.quakes.push((*p, 0.5 + r * 0.22, self.clock)); }
                Event::Flash(p, r) => { self.flash = self.flash.max(0.55); self.quakes.push((*p, 0.35 + r * 0.05, self.clock)); }
                Event::Burst(p, r) => { self.flash = self.flash.max(0.30); self.quakes.push((*p, 0.25 + r * 0.10, self.clock)); }
                Event::Atom(p, _) => { self.flash = 5.0; self.quakes.push((*p, 2.2, self.clock)); }
                Event::Lightning(_) => self.flash = self.flash.max(0.34),
                _ => {}
            }
            // Small things give way when a lot is going on.
            if self.live.len() > 700 && life < 2.0 { continue; }
            self.count = self.count.wrapping_add(1);
            self.live.push(Live { what: *e, t0: self.clock, life, seed: self.count });
        }
    }
    pub fn step(&mut self, dt: f32, wind: Vec2) {
        self.clock += dt;
        self.drift += wind * dt * 10.0;
        self.flash *= (-dt * if self.flash > 1.5 { 2.2 } else { 6.5 }).exp();
        if self.flash < 0.004 { self.flash = 0.0; }
        let now = self.clock;
        self.live.retain(|l| now - l.t0 < l.life);
        self.quakes.retain(|q| now - q.2 < 1.6);
    }
    pub fn clear(&mut self) { *self = Fx { clock: self.clock, ..Default::default() }; }
    /// Offset of the camera while the ground shakes, in cells per cell of distance.
    pub fn shake(&self, at: Vec2, dist: f32) -> Vec2 {
        let mut k = 0.0f32;
        for (p, power, t0) in &self.quakes {
            let t = self.clock - t0;
            let near = smooth(40.0 + dist * 1.6 + power * 40.0, 8.0, p.distance(at));
            k = k.max(power * near * (-t * 2.6).exp());
        }
        if k < 0.003 { return Vec2::ZERO; }
        let t = self.clock;
        vec2((t * 47.0).sin() + (t * 31.0 + 1.0).sin() * 0.7, (t * 53.0 + 2.0).sin() + (t * 37.0).sin() * 0.7) * k * 0.0030
    }
    /// How overcast the sky is over the place the eye looks at, 0..0.6.
    pub fn overcast(clouds: &[Cloud], at: Vec2, dist: f32) -> f32 {
        let mut k = 0.0f32;
        for c in clouds {
            let on = smooth(0.0, 35.0, c.age as f32) * smooth(c.life as f32, c.life as f32 - 70.0, c.age as f32);
            let dark = match c.kind { Sky::Rain => 0.42, Sky::Storm => 0.60, Sky::Snow => 0.24, Sky::Ash => 0.55 };
            k = k.max(on * dark * smooth(c.r * 1.25, c.r * 0.55, c.pos.distance(at)));
        }
        k * smooth(150.0, 60.0, dist)
    }
    /// Places with loud and bright things right now, for the observer's camera.
    pub fn busy(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ { self.live.iter().filter_map(|l| match l.what { Event::Impact(p, r) | Event::Flash(p, r) | Event::Atom(p, r) => Some((p, r)), _ => None }) }

    /// Adds sprites and things to `part`, short-lived lights to `glows` and the shade of clouds to `cloud`.
    pub fn draw(&self, part: &mut Part, glows: &mut Vec<(Vec2, f32, Vec3)>, glints: &mut Vec<(Vec3, f32, Vec3)>, cloud: &mut Vec<u8>, s: &Shot) {
        let e = s.env;
        let amb = e.sun_col * (0.40 * (1.0 - e.gloom * 0.3)) + e.sky * 0.95;
        glows.clear();
        glints.clear();
        cloud.clear();
        cloud.resize(SHADE * SHADE, 0);
        let mut b = Brush { out: &mut part.sprites, view: s.view, g: s.ground, amb, sun: e.sun, halo: s.halo, wind: e.wind * 10.0, t: self.clock, glows, glints: s.over.then_some(glints), shade: cloud, things: vec![] };
        self.sky(&mut b, s);
        for c in &s.frame.clouds { weather(&mut b, s, c); }
        fires(&mut b, s);
        chimneys(&mut b, s);
        wounded(&mut b, s);
        torches(&mut b, s);
        for z in &s.frame.hazards { hazard(&mut b, s, z); }
        mist(&mut b, s);
        marches(&mut b, s);
        for l in &self.live { event(&mut b, s, l, self.clock - l.t0); }
        ambient(&mut b, s);
        let things = std::mem::take(&mut b.things);
        for (m, k) in things { part.lists[s.lib.misc(m)].push(k); }
    }

    /// Fair weather clouds: slow, sparse, they fade away for a viewer who comes down to the villages.
    fn sky(&self, b: &mut Brush, s: &Shot) {
        let size = vec2(s.ground.map.w as f32, s.ground.map.h as f32);
        let n = (size.x * size.y / 15_000.0) as i32;
        let high = smooth(95.0, 235.0, s.view.eye.y);
        let edge = 34.0;
        let span = size + edge * 2.0;
        for i in 0..n.min(26) {
            let start = vec2(h(i, 1, 501), h(i, 2, 502)) * span;
            let speed = 0.8 + 0.4 * h(i, 3, 503);
            let p = (start + self.drift * speed).rem_euclid(span) - edge;
            // Come and go instead of jumping from one side of the world to the other.
            let rim = p.min(size - p).min_element();
            let turn = (self.clock * 0.010 + h(i, 4, 504)) % 1.0;
            let k = smooth(-edge + 4.0, 6.0, rim) * smooth(0.0, 0.12, turn) * smooth(1.0, 0.88, turn) * (1.0 - s.env.gloom * 0.5);
            if k < 0.02 { continue; }
            let r = 9.0 + 11.0 * h(i, 5, 505);
            b.cloud(i * 31 + 7, p, 27.0 + 7.0 * h(i, 6, 506), r * (0.55 + 0.45 * k), 1.75, k.sqrt() * high, 0.62 * k);
        }
    }
}

struct Brush<'a> { out: &'a mut Vec<Sprite>, view: &'a View, g: &'a Ground, /** Daylight falling on something white. */ amb: Vec3, /** Where the sun stands, or the moon. */ sun: Vec3, halo: f32, /** Cells per second. */ wind: Vec2, t: f32, glows: &'a mut Vec<(Vec2, f32, Vec3)>, /** Where the shortest lights go, if not there. */ glints: Option<&'a mut Vec<(Vec3, f32, Vec3)>>, shade: &'a mut Vec<u8>, things: Vec<(Misc, Inst)> }
impl Brush<'_> {
    fn put(&mut self, s: Sprite) { if s.col[3] > 0.006 && s.size > 0.0 { self.out.push(s); } }
    /// Something soft that is lit by the day: smoke, dust, steam.
    fn puff(&mut self, p: Vec3, size: f32, tone: Vec3, a: f32, seed: i32, spin: f32) {
        if !self.view.sees(p, size * 1.5) || size * self.view.wide_px(p) < 0.6 { return; }
        let col = tone * self.amb;
        let pic = if seed & 1 == 0 { Pic::Smoke } else { Pic::Smoke2 };
        self.put(Sprite::new(p, size, col, a, pic).spin(spin + seed as f32 * 1.7));
    }
    /// The same with light of its own.
    fn hot(&mut self, p: Vec3, size: f32, tone: Vec3, glow: Vec3, a: f32, seed: i32, spin: f32) {
        if !self.view.sees(p, size * 1.5) || size * self.view.wide_px(p) < 0.6 { return; }
        let pic = if seed & 1 == 0 { Pic::Smoke } else { Pic::Smoke2 };
        self.put(Sprite::new(p, size, tone * self.amb + glow, a, pic).spin(spin + seed as f32 * 1.7));
    }
    fn glow(&mut self, p: Vec3, size: f32, col: Vec3, a: f32) {
        if !self.view.sees(p, size * 1.5) { return; }
        self.put(Sprite::new(p, size, col, a * self.halo, Pic::Glow).light());
    }
    /// Line of light or shadow between two points, never thinner than a pixel.
    fn streak(&mut self, a: Vec3, b: Vec3, width: f32, col: Vec3, alpha: f32, light: bool) { self.line(a, b, width, col, alpha, light, 1.12); }
    /// One piece of a longer line. The ends of the picture fade, so neighbours overlap just enough to hide the joints:
    /// lights add up to an even brightness, paint needs a little more because it covers.
    fn link(&mut self, a: Vec3, b: Vec3, width: f32, col: Vec3, alpha: f32, light: bool) { self.line(a, b, width, col, alpha, light, if light { 1.667 } else { 2.0 }); }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, a: Vec3, b: Vec3, width: f32, col: Vec3, alpha: f32, light: bool, over: f32) {
        let mid = (a + b) * 0.5;
        let d = b - a;
        let l = d.length();
        if l < 1e-4 || !self.view.sees(mid, l) { return; }
        // The bright part of the picture is about three quarters of its half width.
        let thin = 0.55 / self.view.wide_px(mid);
        let w = width.max(thin);
        let size = w * 2.6;
        let mut s = Sprite::new(mid, size, col, (alpha * (width / w).max(0.45)).min(1.0), Pic::Spark).along(d / l, l * 0.5 / size * over);
        if light { s = s.light(); }
        self.put(s);
    }
    /// A dark or pale line lying on the ground.
    fn seam(&mut self, a: Vec3, b: Vec3, width: f32, col: Vec3, alpha: f32) {
        let (mid, d) = ((a + b) * 0.5, b - a);
        let l = d.length();
        if l < 1e-4 || !self.view.sees(mid, l) { return; }
        let size = width * 1.6;
        let mut s = Sprite::new(mid, size, col, alpha, Pic::Spark).along(d / l, l * 0.5 / size * 1.25);
        s.mode = 3.0;
        self.put(s);
    }
    /// Circle that follows the lie of the land.
    fn ring(&mut self, c: Vec2, r: f32, width: f32, lift: f32, col: Vec3, alpha: f32, light: bool) {
        if alpha < 0.01 || r < 0.05 { return; }
        let mid = self.g.place(c);
        if !self.view.sees(mid, r + 2.0) { return; }
        let n = ((r * self.view.wide_px(mid)).sqrt() * 1.6).clamp(14.0, 72.0) as i32;
        let at = |i: i32| { let a = i as f32 / n as f32 * TAU; let q = c + vec2(a.cos(), a.sin()) * r; vec3(q.x, self.g.surface(q) + lift, q.y) };
        let pts: Vec<Vec3> = (0..=n).map(at).collect();
        for w in pts.windows(2) { self.link(w[0], w[1], width, col, alpha, light); }
    }
    /// A thick cloud that keeps welling up, of steam, smoke or dust: billow upon billow, each with a dark belly and a side that
    /// catches the sun. It is `wide` at its foot and at its top, `t` seconds old, and grows up to `high` at a pace of `k`.
    #[allow(clippy::too_many_arguments)]
    fn plume(&mut self, foot: Vec3, wide: [f32; 2], high: f32, (t, k): (f32, f32), tone: Vec3, a: f32, n: i32, seed: i32) {
        let tall = high * (1.0 - (-t * k).exp());
        let mut list = vec![];
        for i in 0..n {
            let way = t * 0.75 / high.max(1.0) + (i as f32 + 0.7 * h(seed, i, 641)) / n as f32;
            let (f, turn) = (way.fract(), i + n * (way.floor() as i32 & 255));
            let (e, g) = (h(seed, turn, 642), h(seed, turn, 643));
            let round = turn as f32 * 2.399 + f * 1.4;
            let r = lerp(wide[0], wide[1], f.powf(0.7)) * (0.70 + 0.45 * e);
            // Most of them make the outside, where they can be told apart.
            let off = 0.30 + 0.70 * g.sqrt();
            let q = foot + vec3(round.cos() * off * r, tall * (f + 0.10 * (e - 0.5)), round.sin() * off * r) + vec3(self.wind.x, 0.0, self.wind.y) * f * f * tall * 0.20;
            let size = r * (0.42 + 0.26 * h(seed, turn, 644)) * (0.85 + 0.45 * f);
            list.push(((q - self.view.eye).dot(self.view.fwd), q, size, a * smooth(0.0, 0.08, f) * smooth(1.0, 0.55, f), turn, (e - 0.5) * (2.0 + f * 1.6), 0.88 + 0.24 * g));
        }
        list.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let sun = self.sun * 0.36 + Vec3::Y * 0.10;
        for (_, q, size, a, i, spin, own) in list {
            // What lies in the shade is lit by the sky.
            self.puff(q, size, tone * vec3(0.47, 0.50, 0.56) * own, a, i, spin);
            self.puff(q + sun * size, size * 0.62, tone * 1.16 * own, a * 0.84, i + 1, spin * 1.3);
        }
    }
    /// One cloud: a handful of overlapping balls, brighter on top, with its shade on the ground.
    #[allow(clippy::too_many_arguments)]
    fn cloud(&mut self, seed: i32, p: Vec2, y: f32, r: f32, white: f32, a: f32, shade: f32) {
        let n = 11 + (r * 0.45) as i32;
        let along = 1.35;
        for k in 0..n {
            let ang = k as f32 * 2.399 + h(seed, 0, 511) * TAU;
            let d = ((k as f32 + 0.5) / n as f32).sqrt();
            let o = vec2(ang.cos() * along, ang.sin() * 0.72) * d * r * (0.80 + 0.3 * h(seed, k, 512));
            let size = r * (0.62 - 0.30 * d) * (0.85 + 0.35 * h(seed, k, 513));
            self.dim(p + o, size * 1.05, shade * 0.72);
            if a < 0.02 { continue; }
            let up = (1.0 - d) * r * 0.30 + h(seed, k, 514) * r * 0.10;
            let q = vec3(p.x + o.x, y + up, p.y + o.y);
            if !self.view.sees(q, size * 1.4) { continue; }
            // The crown catches the sun, the belly the sky.
            let lum = lerp(0.70, 1.06, sat(up / (r * 0.34)));
            let tone = vec3(white * lum, white * lum * 1.005, white * lum.sqrt() * 1.02);
            let pic = if k & 1 == 0 { Pic::Cloud } else { Pic::Cloud2 };
            self.put(Sprite::new(q, size, tone * self.amb, a * 0.86, pic).spin(h(seed, k, 515) * 0.9 - 0.45 + if k & 2 == 0 { 0.0 } else { std::f32::consts::PI }));
        }
    }
    /// Shade on the ground.
    fn dim(&mut self, p: Vec2, r: f32, k: f32) {
        let size = vec2(self.g.map.w as f32, self.g.map.h as f32);
        let f = SHADE as f32 / size;
        let (c, rr) = (p * f, (vec2(r, r) * f).max(Vec2::splat(0.8)));
        let (x0, x1) = ((c.x - rr.x).floor().max(0.0) as i32, (c.x + rr.x).ceil().min(SHADE as f32 - 1.0) as i32);
        let (y0, y1) = ((c.y - rr.y).floor().max(0.0) as i32, (c.y + rr.y).ceil().min(SHADE as f32 - 1.0) as i32);
        for y in y0..=y1 { for x in x0..=x1 {
            let d = ((x as f32 + 0.5 - c.x) / rr.x).powi(2) + ((y as f32 + 0.5 - c.y) / rr.y).powi(2);
            if d >= 1.0 { continue; }
            let v = &mut self.shade[y as usize * SHADE + x as usize];
            // Shades overlap like panes of smoked glass.
            let e = 1.0 - d;
            *v = (255.0 - (255.0 - *v as f32) * (1.0 - k * e * (1.28 - 0.28 * e))) as u8;
        } }
    }
    /// Something narrow with rounded ends: `l` long and `w` wide.
    fn blade(&mut self, mid: Vec3, dir: Vec3, l: f32, w: f32, tone: Vec3, a: f32) {
        // The leaf in the sheet fills 0.62 of the width of its picture and 0.31 of the height.
        self.put(Sprite::new(mid, w * 0.8, tone, a, Pic::Leaf).along(dir, 2.0 * l / w));
    }
    /// A bird on the wing: from afar two strokes that beat, from nearby wings with an elbow, a body and a tail.
    fn bird(&mut self, q: Vec3, d: Vec2, beat: f32, span: f32, tone: Vec3, a: f32) {
        let thin = 1.1 / self.view.wide_px(q);
        let near = span > thin * 9.0;
        for z in [1.0f32, -1.0] {
            let wing = |back: f32, up: f32| vec3(-d.y * z - d.x * back, up, d.x * z - d.y * back).normalize();
            if !near { let l = wing(0.35, 0.25 + 0.75 * beat); self.blade(q + l * span * 0.45, l, span, (span * 0.20).max(thin), tone, a); continue; }
            // The arm swings a little, the hand much more.
            let (arm, hand) = (wing(-0.25, 0.20 + 0.55 * beat), wing(0.75, 0.05 + 1.05 * beat));
            self.blade(q + arm * span * 0.22, arm, span * 0.50, span * 0.21, tone * 0.97, a);
            self.blade(q + arm * span * 0.42 + hand * span * 0.27, hand, span * 0.62, span * 0.15, tone, a);
        }
        if near {
            let d = vec3(d.x, 0.08, d.y);
            self.blade(q, d, span * 0.56, span * 0.17, tone * 0.90, a);
            self.blade(q - d * span * 0.38, d, span * 0.34, span * 0.19, tone * 0.84, a);
        }
    }
    fn lamp(&mut self, p: Vec2, r: f32, col: Vec3) { self.glows.push((p, r, col)); }
    /// The same for a light that is gone before anybody has looked twice.
    fn glint(&mut self, p: Vec3, r: f32, col: Vec3) { if let Some(g) = &mut self.glints { g.push((p, r, col)); } else { self.lamp(vec2(p.x, p.z), r, col); } }
    fn land(&self, p: Vec2) -> Vec3 { self.g.place(p) }
    fn wet(&self, p: Vec2) -> bool { let (w, _) = self.g.water(p); w > self.g.height(p) + 0.08 }

    /// Ball of fire that turns into smoke.
    fn fireball(&mut self, p: Vec3, r: f32, t: f32, life: f32, n: i32, seed: i32) {
        let open = 1.0 - (-t * 5.5).exp();
        let k = smooth(life, life * 0.35, t);
        if k <= 0.0 { return; }
        for i in 0..n {
            let a = i as f32 * 2.399 + seed as f32;
            let e = h(seed, i, 521);
            let out = vec3(a.cos(), 0.15 + 0.95 * h(seed, i, 522), a.sin()) * r * open * (0.35 + 0.6 * e);
            let rise = r * 0.55 * t.powf(0.75) * (0.6 + 0.8 * h(seed, i, 523));
            let q = p + out + Vec3::Y * rise + vec3(self.wind.x, 0.0, self.wind.y) * t * t * 0.10;
            let heat = ((1.25 - 0.40 * e) * (-t * (0.95 + 1.0 * e)).exp()).min(1.0);
            let size = r * (0.30 + 0.34 * open + 0.09 * t) * (0.8 + 0.4 * e);
            let soot = 0.10 + 0.16 * smooth(0.5, life * 0.7, t) + 0.05 * e;
            self.hot(q, size, vec3(soot * 1.06, soot, soot * 0.95), blaze(heat) * 0.9, 0.93 * k * smooth(0.0, 0.05, t + 0.02), i, t * 0.35 * (e - 0.5));
        }
        let g = (-t * 3.2).exp();
        self.glow(p + Vec3::Y * r * 0.6, r * 4.2, vec3(4.4, 2.3, 0.8), 0.85 * g);
        self.lamp(vec2(p.x, p.z), r * 5.5 + 3.0, vec3(5.2, 2.9, 1.2) * g);
    }
    /// Stones thrown up by a blow; they fall back and lie for a moment.
    fn debris(&mut self, p: Vec3, r: f32, t: f32, n: i32, seed: i32) {
        for i in 0..n {
            let a = h(seed, i, 531) * TAU;
            let v = r * (1.0 + 2.1 * h(seed, i, 532));
            let up = r * (1.4 + 1.9 * h(seed, i, 533)) + 1.6;
            let g = 7.5;
            let land = 2.0 * up / g;
            let u = t.min(land);
            let q = vec2(p.x, p.z) + vec2(a.cos(), a.sin()) * v * u;
            let y = (p.y + up * u - 0.5 * g * u * u).max(self.g.surface(q));
            let size = (0.05 + 0.10 * h(seed, i, 534)) * r.sqrt().min(1.6) * smooth(land + 1.6, land + 0.7, t);
            if size < 0.01 { continue; }
            let at = vec3(q.x, y, q.y);
            if !self.view.sees(at, 0.5) { continue; }
            let c = t.min(land) * 9.0 + i as f32;
            self.things.push((Misc::Rock, Inst { pos: at.to_array(), scale: size.max(1.1 / self.view.px(at)), rot: [c.cos(), c.sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0, 0, (i * 37) as u8, 0], extra: [60, (i * 53) as u8, 0, 0] }));
            if t < land && i % 2 == 0 { let w = vec3(a.cos() * v, up - g * u, a.sin() * v) * 0.10; self.streak(at - w, at, size * 0.8, vec3(0.32, 0.28, 0.24) * self.amb, 0.35, false); }
        }
    }
    /// What a blow does to open water: a column that shoots up and falls back, drops all around, then steam over white rings.
    fn fountain(&mut self, p: Vec3, r: f32, t: f32, life: f32, seed: i32) {
        let foam = vec3(0.90, 0.95, 1.0);
        let g = 5.2;
        // The crown leans outwards, the column stands in the middle.
        for i in 0..42 {
            let e = h(seed, i, 536);
            let core = i % 3 == 0;
            let a = i as f32 * 2.399 + seed as f32;
            let up = r.sqrt() * if core { 5.0 + 2.4 * e } else { 2.3 + 1.5 * e };
            let end = 2.0 * up / g;
            if t > end + 0.5 { continue; }
            let u = t.min(end);
            let out = r * if core { 0.10 + 0.16 * e } else { 0.42 + (0.26 + 0.22 * e) * u };
            let y = (up * u - 0.5 * g * u * u).max(0.0);
            let q = p + vec3(a.cos() * out, y, a.sin() * out);
            let size = r * (0.17 + 0.13 * e) * (1.0 + 0.55 * u);
            self.puff(q, size, foam * (0.80 + 0.20 * e), 0.88 * smooth(0.0, 0.10, t) * smooth(end + 0.5, end * 0.55, t), i, t * (e - 0.5) * 1.6);
            // Water below the head of each jet, so that the column does not fly off the sea.
            if core { for m in 1..5 { let f = m as f32 / 5.0; self.puff(p + vec3(a.cos() * out * f, y * f, a.sin() * out * f), size * (1.15 - 0.3 * f), foam * 0.82, 0.72 * smooth(end, end * 0.45, t), i * 5 + m, t * 0.5); } }
        }
        for i in 0..70 {
            let (a, e) = (h(seed, i, 537) * TAU, h(seed, i, 538));
            let (v, up) = (r.sqrt() * (0.8 + 2.6 * e), r.sqrt() * (3.0 + 4.0 * h(seed, i, 539)));
            if t > 2.0 * up / g { continue; }
            let at = |t: f32| p + vec3(a.cos() * v * t, up * t - 0.5 * g * t * t, a.sin() * v * t);
            self.streak(at((t - 0.07).max(0.0)), at(t), 0.05, foam * self.amb, 0.75, false);
        }
        // Rings run outwards; what has been stirred up stays white for a while.
        let c = vec2(p.x, p.z);
        for m in 0..3 { let f = t - m as f32 * 0.45; if f > 0.0 { self.ring(c, r * (0.7 + 1.5 * f), 0.22 + 0.16 * f, 0.05, foam * self.amb, 0.50 * smooth(3.4, 0.2, f), false); } }
        for i in 0..22 {
            let e = h(seed, i, 540);
            let a = i as f32 * 2.399;
            let q = c + vec2(a.cos(), a.sin()) * r * (1.0 + 0.9 * (1.0 - (-t).exp())) * ((i as f32 + 0.5) / 22.0).sqrt();
            if !self.g.map.inside(q) || !self.wet(q) { continue; }
            self.put(Sprite::new(vec3(q.x, self.g.water(q).0 + 0.05, q.y), r * (0.30 + 0.25 * e), foam * self.amb, 0.50 * smooth(0.2, 0.9, t) * smooth(life, life * 0.4, t), if i % 2 == 0 { Pic::Mist } else { Pic::Cloud2 }).flat().spin(e * 6.0 + t * 0.1));
        }
        // Steam: what fell was hot.
        let k = smooth(0.7, 2.0, t) * smooth(life, life * 0.35, t);
        if k > 0.0 { self.plume(p, [r * 0.62, r * 0.95], r * 2.3, (t, 0.5), Vec3::splat(0.98), 0.90 * k, 30, seed); }
    }
    fn sparks(&mut self, p: Vec3, r: f32, t: f32, life: f32, n: i32, seed: i32, col: Vec3) {
        for i in 0..n {
            let end = life * (0.45 + 0.55 * h(seed, i, 541));
            if t > end { continue; }
            let a = h(seed, i, 542) * TAU;
            let v = vec3(a.cos() * (0.4 + h(seed, i, 543)), 0.9 + 1.4 * h(seed, i, 544), a.sin() * (0.4 + h(seed, i, 545))) * r;
            let at = |t: f32| p + v * t - Vec3::Y * (2.6 * t * t);
            let (q, w) = (at(t), at((t - 0.05).max(0.0)));
            self.streak(w, q, 0.022, col, 0.9 * (1.0 - t / end), true);
        }
    }
    /// Low cloud of dust that rolls outwards.
    #[allow(clippy::too_many_arguments)]
    fn dust(&mut self, c: Vec2, r: f32, size: f32, tone: Vec3, a: f32, n: i32, seed: i32, lift: f32) {
        for i in 0..n {
            let g = i as f32 / n as f32 * TAU + h(seed, i, 551) * 0.5;
            let q = c + vec2(g.cos(), g.sin()) * r * (0.90 + 0.2 * h(seed, i, 552));
            if !self.g.map.inside(q) { continue; }
            let y = self.g.surface(q);
            let t = if self.wet(q) { vec3(0.82, 0.90, 0.93) } else { tone };
            self.puff(vec3(q.x, y + lift + size * 0.35, q.y), size * (0.75 + 0.5 * h(seed, i, 553)), t, a, i, self.t * 0.2);
        }
    }
}

// ---- weather ------------------------------------------------------------------------------------------------

fn weather(b: &mut Brush, s: &Shot, c: &Cloud) {
    let k = smooth(0.0, 35.0, c.age as f32) * smooth(c.life as f32, c.life as f32 - 70.0, c.age as f32);
    if k < 0.02 { return; }
    let seed = (c.life as i32) * 13 + c.r as i32;
    let p = c.pos - c.vel * (1.0 - s.alpha);
    let (white, dim, base) = match c.kind { Sky::Rain => (0.50, 0.70, 17.0), Sky::Storm => (0.27, 0.92, 18.0), Sky::Snow => (0.80, 0.42, 17.0), Sky::Ash => (0.13, 0.95, 16.0) };
    // From below or within, a cloud would hide everything; then only its rain is seen.
    let seen = smooth(58.0, 165.0, b.view.eye.y);
    let y0 = b.g.mean_level(p, c.r * 0.5).max(0.0) + base;
    let parts = 2 + (c.r / 9.0) as i32;
    for i in 0..parts {
        let a = i as f32 * 2.399 + seed as f32;
        let o = vec2(a.cos(), a.sin()) * c.r * 0.52 * ((i as f32 + 0.35) / parts as f32).sqrt();
        b.cloud(seed + i * 17, p + o, y0 + h(seed, i, 561) * 1.5, c.r * 0.56, white, 0.88 * k * seen, dim * k * 0.75);
    }
    let mid = b.land(p);
    if !b.view.sees(mid, c.r + 6.0) { return; }
    let px = b.view.wide_px(mid);
    let focus = { let v = b.view; let d = if v.fwd.y < -0.02 { (v.eye.y - mid.y) / -v.fwd.y } else { 100.0 }; vec2(v.eye.x + v.fwd.x * d, v.eye.z + v.fwd.z * d) };
    let dist = b.view.eye.distance(mid).max(4.0);
    // Whether it rains or snows is decided by the air over every place, not by where the cloud was born.
    let frost = |q: Vec2| if c.kind == Sky::Ash { 0.0 } else { smooth(1.8, -1.2, b.g.map.celsius(b.g.map.cell(q)) + s.soil.heat) };
    let cold = frost(p.clamp(Vec2::ONE, vec2(b.g.map.w as f32, b.g.map.h as f32) - 2.0));
    // Shafts of rain seen from afar.
    let far = smooth(15.0, 8.0, px) * k * c.power.min(1.0);
    if far > 0.02 && c.kind != Sky::Ash {
        let n = (c.r * 0.8) as i32 + 5;
        for i in 0..n {
            let a = i as f32 * 2.399;
            let q = p + vec2(a.cos(), a.sin()) * c.r * 0.86 * ((i as f32 + 0.5) / n as f32).sqrt();
            if !b.g.map.inside(q) { continue; }
            let g = b.g.surface(q);
            let tall = (y0 - g) * 0.5;
            let pulse = 0.6 + 0.4 * (b.t * (1.1 + h(i, 0, 562)) + i as f32).sin();
            let lean = vec3(b.wind.x, 0.0, b.wind.y) * 0.8;
            let col = vec3(0.42, 0.50, 0.60).lerp(vec3(0.86, 0.90, 0.95), frost(q));
            let sp = Sprite::new(vec3(q.x, g + tall, q.y) - lean, c.r * 0.17, col * b.amb, 0.20 * far * pulse, Pic::Mist).along((Vec3::Y * tall - lean).normalize(), tall / (c.r * 0.17));
            b.put(sp);
        }
    }
    let near = smooth(6.0, 13.0, px) * k;
    if near < 0.02 { return; }
    // Drops, only where the eye is.
    let reach = (dist * 0.62).min(c.r);
    let n = (match c.kind { Sky::Rain | Sky::Snow => lerp(820.0, 760.0, cold), Sky::Storm => lerp(1200.0, 860.0, cold), Sky::Ash => 150.0 } * near * s.detail.clamp(0.4, 1.0)) as i32;
    let tall = (dist * 0.42).clamp(5.0, y0.max(6.0));
    let drift = vec3(b.wind.x, 0.0, b.wind.y);
    for i in 0..n {
        let (a, d) = (h(i, seed, 563) * TAU, h(i, seed, 564).sqrt());
        let o = focus + vec2(a.cos(), a.sin()) * reach * d * 1.25;
        if o.distance(p) > c.r || !b.g.map.inside(o) { continue; }
        let g = b.g.surface(o);
        match c.kind {
            Sky::Rain | Sky::Storm | Sky::Snow if h(i, 5, 569) >= frost(o) => {
                let f = (b.t * (1.5 + 0.5 * h(i, 1, 565)) + h(i, 2, 566)).fract();
                let y = g + tall * (1.0 - f);
                // Fine threads: a few near the eye are plain to see, the rest is a veil.
                let near_by = h(i, 6, 570).powi(3);
                let v = (vec3(drift.x * 0.35, -1.0, drift.z * 0.35)).normalize() * (0.55 + dist * 0.010) * (0.75 + 0.6 * near_by);
                let q = vec3(o.x, y, o.y);
                if b.view.sees(q, 1.0) {
                    // Right before the eye a drop is still a thread and not a stroke of chalk.
                    let px = b.view.wide_px(q);
                    let (wide, long) = (0.0075f32.clamp((0.5 + 0.25 * near_by) / px, 1.25 / px), (62.0 / (px * v.length())).min(1.0));
                    b.streak(q - v * long, q, wide, vec3(1.25, 1.40, 1.60) * (b.amb + 0.10), (0.22 + 0.40 * near_by) * near * smooth(620.0, 260.0, px), false);
                }
                if i % 3 == 0 && px > 16.0 {
                    let f = (b.t * 1.9 + h(i, 3, 567)).fract();
                    b.put(Sprite::new(vec3(o.x, g + 0.03, o.y), 0.03 + 0.13 * f, vec3(0.85, 0.92, 1.0) * b.amb, 0.5 * (1.0 - f) * near, Pic::Ring).flat());
                }
            }
            _ => {
                let ash = c.kind == Sky::Ash;
                let f = (b.t * (0.13 + 0.07 * h(i, 1, 565)) + h(i, 2, 566)).fract();
                let sway = vec2((b.t * 0.9 + i as f32).sin(), (b.t * 0.7 + i as f32 * 1.7).cos()) * 0.35 + b.wind * 1.2 * (f - 0.5);
                let q = vec3(o.x + sway.x, g + tall * (1.0 - f), o.y + sway.y);
                if !b.view.sees(q, 0.2) { continue; }
                // Most flakes are small, some near the eye are large.
                let k = h(i, 4, 568);
                let size = if ash { (0.05 * (0.7 + 0.6 * k)).max(1.0 / b.view.wide_px(q)) } else { (0.045 + 0.055 * k * k * k).max((1.25 + 1.5 * k * k) / b.view.wide_px(q)) };
                let col = if ash { vec3(0.10, 0.095, 0.09) } else { vec3(0.95, 0.97, 1.0) };
                b.put(Sprite::new(q, size, col * b.amb, 0.85 * near * smooth(0.0, 0.08, f), if ash { Pic::Dust } else if size * b.view.wide_px(q) > 3.4 { Pic::Flake } else { Pic::Spark }).spin(b.t * 0.6 + i as f32));
            }
        }
    }
}

// ---- fire and smoke -----------------------------------------------------------------------------------------

/// Tongues of flame at one place.
fn flames(b: &mut Brush, p: Vec3, size: f32, k: f32, n: i32, seed: i32, spread: f32) {
    for i in 0..n {
        let f = b.t * (2.6 + 1.3 * h(seed, i, 571)) + h(seed, i, 572) * 9.0;
        let lick = 0.72 + 0.28 * (f * 2.3).sin() + 0.16 * (f * 5.1).sin();
        let o = vec2(h(seed, i, 573) - 0.5, h(seed, i, 574) - 0.5) * spread;
        let sz = size * (0.7 + 0.6 * h(seed, i, 575)) * lick.max(0.3) * (0.55 + 0.45 * k);
        let q = p + vec3(o.x + (f * 1.7).sin() * 0.05 * size, sz * 0.78, o.y);
        if !b.view.sees(q, sz * 1.5) { continue; }
        let up = vec3(b.wind.x * 0.10, 1.0, b.wind.y * 0.10).normalize();
        b.put(Sprite { add: 0.25, ..Sprite::new(q, sz * 0.70, vec3(5.2, 1.25, 0.12) * (0.75 + 0.25 * lick), 0.95 * sat(k * 1.6), Pic::Flame).along(up, 1.5) });
        if i % 2 == 0 { b.put(Sprite { add: 0.45, ..Sprite::new(q - Vec3::Y * sz * 0.30, sz * 0.38, vec3(8.0, 4.2, 0.8), 0.9 * sat(k * 1.6), Pic::Flame).along(up, 1.35) }); }
    }
}
/// Column of smoke: every puff is born, rises, grows, leans with the wind and fades.
#[allow(clippy::too_many_arguments)]
fn smoke(b: &mut Brush, p: Vec3, r0: f32, r1: f32, tall: f32, rate: f32, tone: f32, a: f32, n: i32, seed: i32, heat: f32) {
    for i in 0..n {
        let f = (b.t * rate + (i as f32 + h(seed, i, 581) * 0.6) / n as f32).fract();
        let turn = ((b.t * rate + (i as f32 + h(seed, i, 581) * 0.6) / n as f32).floor() as i32).wrapping_mul(7) + i;
        let e = h(seed, turn, 582);
        let lean = f / rate * (0.35 + 0.65 * f);
        let q = p + vec3((e - 0.5) * r1 * f + b.wind.x * lean, tall * f.powf(0.86), (h(seed, turn, 583) - 0.5) * r1 * f + b.wind.y * lean);
        let lum = tone * (0.85 + 0.3 * e) * (1.0 + f * 0.9);
        let fire = blaze(0.52) * heat * (1.0 - f * 2.6).max(0.0).powi(2);
        b.hot(q, lerp(r0, r1, f.powf(0.7)), vec3(lum * 1.03, lum, lum * 0.98), fire, a * smooth(0.0, 0.10, f) * (1.0 - f).powf(1.1), turn, f * (e - 0.5) * 2.4);
    }
}
/// Coal smoke of a factory: it leaves the stack in thick dark puffs, bends with the wind and thins out over the roofs.
fn stack(b: &mut Brush, p: Vec3, px: f32, seed: i32) {
    let n = if px > 20.0 { 16 } else if px > 9.0 { 10 } else { 5 };
    let rate = 0.115;
    for i in 0..n {
        let t = b.t * rate + (i as f32 + h(seed, i, 584) * 0.7) / n as f32;
        let (f, turn) = (t.fract(), (t.floor() as i32).wrapping_mul(7) + i);
        let (e, g) = (h(seed, turn, 585), h(seed, turn, 586));
        let lean = f / rate * (0.10 + 0.70 * f);
        let q = p + vec3((e - 0.5) * 0.9 * f + b.wind.x * lean, 4.4 * f.powf(0.92) + 0.03, (g - 0.5) * 0.9 * f + b.wind.y * lean);
        let size = lerp(0.25, 1.10, f.powf(0.80)) * (0.88 + 0.24 * e);
        let a = 0.86 * smooth(0.0, 0.012, f) * (1.0 - f).powf(0.9);
        let tone = lerp(0.055, 0.24, f) * (0.85 + 0.3 * g);
        b.puff(q, size, vec3(tone * 1.04, tone, tone * 0.97), a, turn, f * (e - 0.5) * 2.0);
        if px > 9.0 { let tone = tone * 1.9 + 0.05; b.puff(q + b.sun * size * 0.42, size * 0.66, vec3(tone * 1.03, tone, tone * 0.95), a * 0.42, turn + 1, f * (g - 0.5) * 2.0); }
    }
}
/// Airships on fire: flames along the hull, and smoke that stays behind it.
fn torches(b: &mut Brush, s: &Shot) {
    for a in s.frame.airships.iter().filter(|a| a.down) {
        let p = airships::pose(a, s.alpha, s.clock, |q| s.view.wide_px(q));
        if !b.view.sees(p.at, 16.0) { continue; }
        let seed = a.id.0 as i32 * 13;
        for (i, q) in airships::burning(&p, a.id.0).into_iter().enumerate() {
            let k = i as i32;
            if k % 2 == 0 { smoke(b, q + Vec3::Y * 0.5, 0.45, 2.1, 7.0, 0.26, 0.10, 0.80, 8, seed + k, 1.0); }
            flames(b, q, 1.15, 1.0, 4, seed + k, 1.0);
        }
        b.glow(p.at, 5.5, vec3(2.4, 0.95, 0.25), 0.7);
        b.lamp(vec2(p.at.x, p.at.z), 11.0, vec3(1.5, 0.62, 0.18) * (0.85 + 0.15 * (b.t * 9.0).sin()));
    }
    // What has come down burns out, and smokes for a while.
    for w in &s.frame.wrecks {
        let (hot, warm) = (smooth(150.0, 50.0, w.age), smooth(520.0, 140.0, w.age));
        if warm <= 0.0 { continue; }
        let mid = b.land(w.pos);
        if !b.view.sees(mid, 12.0) { continue; }
        let seed = (w.pos.x * 7.0) as i32 * 31 + (w.pos.y * 7.0) as i32;
        for k in 0..5 {
            let p = w.pos + w.dir * ((k as f32 - 2.0) * 1.45 + (h(seed, k, 731) - 0.5) * 0.6);
            let at = b.land(p) + Vec3::Y * 0.25;
            if hot > 0.05 { flames(b, at, 0.95 * hot, hot, 3, seed + k, 1.0); }
            if k % 2 == 0 { smoke(b, at + Vec3::Y * 0.4, 0.34, 1.5, 6.0, 0.13, 0.09, 0.72 * warm, 8, seed + k, 1.0); }
        }
        if hot > 0.05 { b.glow(mid + Vec3::Y * 0.6, 4.2, vec3(2.4, 0.95, 0.25), 0.6 * hot); b.lamp(w.pos, 9.0, vec3(1.4, 0.58, 0.17) * hot * (0.85 + 0.15 * (b.t * 9.0).sin())); }
    }
}
fn fires(b: &mut Brush, s: &Shot) {
    let f = &s.frame.fires;
    let mut seen: Vec<(i32, Vec2, f32)> = vec![];
    for &(c, k) in f { let p = s.ground.map.center(c as usize); if b.view.sees(s.ground.place(p), 5.0) { seen.push((c as i32, p, k as f32 / 255.0)); } }
    if seen.is_empty() { return; }
    // A burning forest is drawn with as many pictures as a burning barn, only larger.
    let share = (260.0 / seen.len() as f32).min(1.0);
    let grow = (1.0 / share).sqrt().min(2.2);
    for (c, p, k) in seen {
        let e = h(c, 0, 591);
        let at = s.ground.place(p);
        let px = b.view.wide_px(at);
        if e < share { smoke(b, at + Vec3::Y * 0.35, 0.34 * grow, 1.25 * grow, 4.4 * (0.7 + 0.6 * k) * grow, 0.26, 0.17, 0.52 * sat(k * 1.4), if px > 9.0 { 5 } else { 3 }, c, 0.55); }
        if e < share * 1.6 {
            let g = grow.min(1.5);
            flames(b, at, 0.52 * g, k, if px > 26.0 { 4 } else if px > 11.0 { 2 } else { 1 }, c, 0.85);
            if e < share { b.glow(at + Vec3::Y * 0.4, 1.25 * g, vec3(2.4, 0.85, 0.18), 0.30 * k * (0.8 + 0.2 * (b.t * 9.0 + c as f32).sin())); }
        }
        if px > 20.0 && e < 0.4 { let f = (b.t * 0.55 + e * 7.0).fract(); let q = at + vec3((b.t * 2.0 + e * 60.0).sin() * 0.2 + b.wind.x * f, 0.4 + 2.6 * f, (b.t * 1.7 + e * 40.0).cos() * 0.2 + b.wind.y * f); b.glow(q, 0.05, vec3(6.0, 2.2, 0.4), (1.0 - f) / b.halo.max(0.3)); }
    }
}
/// Fires that are never allowed to go out in front of a great work.
fn braziers(b: &mut Brush, s: &Shot, k: &mundarium_sim::view::BuildingView) {
    let at = vec3(k.pos.x, s.ground.height(k.pos), k.pos.y);
    let px = b.view.wide_px(at);
    if px < 5.0 || !b.view.sees(at, 4.0) { return; }
    let (x, y, z) = match k.culture { Culture::Tazgar => (2.02, 0.56, 0.55), Culture::Skarn => (1.72, 0.98, 1.30), _ => return };
    let front = vec2(k.angle.cos(), k.angle.sin());
    for side in [1.0f32, -1.0] {
        let q = front * x + vec2(-front.y, front.x) * z * side;
        let p = at + vec3(q.x, y, q.y);
        flames(b, p, 0.26, 1.0, if px > 26.0 { 4 } else { 2 }, (k.id.0 as i32).wrapping_mul(2) + side as i32, 0.62);
        b.glow(p + Vec3::Y * 0.12, 0.75, vec3(2.6, 1.05, 0.25), 0.30 * (0.85 + 0.15 * (b.t * 9.0 + side).sin()));
    }
    b.lamp(k.pos + front * x, 4.5, vec3(1.0, 0.52, 0.18) * 0.7);
}
/// Burning houses and the smoke of hearths and factories.
fn chimneys(b: &mut Brush, s: &Shot) {
    let cold = smooth(12.0, -6.0, s.frame.heat + s.frame.warm + 8.0);
    let hour = s.env.day;
    // People cook in the morning and in the evening.
    let meals = (1.0 - ((hour - 0.31) / 0.07).abs()).max(0.0).max((1.0 - ((hour - 0.74) / 0.09).abs()).max(0.0));
    let hearth = (0.22 + 0.5 * cold + 0.6 * meals).min(1.0);
    for k in &s.frame.buildings {
        let hot = k.burning;
        if k.kind == Kind::Wonder && k.done >= 1.0 && k.ruin == 0 && !hot { braziers(b, s, k); }
        let works = k.kind == Kind::Factory && k.lit;
        if !hot && !k.lit { continue; }
        if k.ruin > 0 && !hot { continue; }
        let at = vec3(k.pos.x, s.ground.height(k.pos), k.pos.y);
        if !b.view.sees(at, 6.0) { continue; }
        let px = b.view.wide_px(at);
        let seed = k.id.0 as i32;
        let r = k.kind.half();
        if hot {
            let up = at + Vec3::Y * r * 0.55;
            smoke(b, up + Vec3::Y * r * 0.5, r * 0.45, r * 1.5, 6.0, 0.24, 0.12, 0.72, if px > 9.0 { 7 } else { 4 }, seed, 0.75);
            flames(b, up, r * 0.75, 1.0, if px > 24.0 { 7 } else { 3 }, seed, r * 1.35);
            b.glow(up, r * 2.4, vec3(2.6, 0.95, 0.20), 0.42 * (0.85 + 0.15 * (b.t * 10.0 + seed as f32).sin()));
            b.lamp(k.pos, 5.5, vec3(1.0, 0.42, 0.12) * 0.9);
            continue;
        }
        // From afar a window is smaller than a point of the picture, but at night its light is all that one sees of a house.
        let shine = s.env.night * smooth(15.0, 7.0, px);
        if shine > 0.01 && !matches!(k.kind, Kind::Wall | Kind::Tower | Kind::Gate | Kind::Monument) {
            let e = h(seed, 4, 593);
            let flicker = 0.93 + 0.07 * (b.t * (1.3 + e) + seed as f32).sin();
            // Before the house and not inside it, or its own walls would hide it.
            let p = at + Vec3::Y * r * 0.5 + (b.view.eye - at).normalize_or_zero() * r * 1.1;
            // Some sleep, some have but one candle, and in some house there is a feast.
            let f = h(seed, 6, 594);
            let lamps = if f < 0.24 { 0.07 } else { 0.22 + 0.42 * f * f } * (1.0 + 0.8 * smooth(8.5, 4.0, px));
            b.put(Sprite::new(p, r * (0.42 + 0.26 * e) + 1.5 / px, vec3(3.9, 2.05, 0.66), lamps * shine * flicker, Pic::Glow).light());
        }
        // Smoke comes out of the chimneys, wherever a house has them.
        let vents = &s.lib.meshes[s.lib.building(k.kind, k.culture, k.epoch, k.seed)].vents;
        let (cs, sn) = (k.angle.cos(), k.angle.sin());
        let top = |v: &Vec3| at + vec3(v.x * cs - v.z * sn, v.y, v.x * sn + v.z * cs);
        if works {
            if px > 3.0 { for (i, v) in vents.iter().enumerate() { stack(b, top(v), px, seed + i as i32 * 17); } }
            continue;
        }
        let (when, dark) = match k.kind { Kind::House | Kind::Hall => (hearth, 0.62), Kind::Smithy => (0.9, 0.30), Kind::Craft => (0.35, 0.5), _ => continue };
        if px < 9.0 || h(seed, 5, 592) > when { continue; }
        let fade = smooth(9.0, 14.0, px);
        // A smithy has a hearth in the house and a forge beside it; the forge smokes.
        let Some(v) = (if k.kind == Kind::Smithy { vents.last() } else { vents.first() }) else { continue };
        smoke(b, top(v), 0.07, 0.36, 2.1, 0.19, dark, if k.kind == Kind::Smithy { 0.55 } else { 0.42 } * fade, if px > 22.0 { 7 } else { 4 }, seed, 0.0);
    }
}
/// Molten rock shimmers and gives off fumes.
fn wounded(b: &mut Brush, s: &Shot) {
    let l = &s.frame.lava;
    if l.is_empty() { return; }
    let share = (90.0 / l.len() as f32).min(1.0);
    for &(c, k) in l {
        let e = h(c as i32, 0, 593);
        if e > share { continue; }
        let p = s.ground.map.center(c as usize);
        let at = s.ground.place(p);
        if !b.view.sees(at, 3.0) { continue; }
        let hot = sat(k * 1.3);
        b.glow(at + Vec3::Y * 0.2, 1.15 + 0.4 * e, vec3(2.8, 0.62, 0.08), 0.42 * hot * (0.85 + 0.15 * (b.t * 2.0 + e * 40.0).sin()));
        if e < share * 0.45 { smoke(b, at, 0.25, 1.1, 2.8, 0.2, 0.22, 0.30 * hot, 3, c as i32, 0.35); }
    }
}
/// The black mist creeps along the ground.
fn mist(b: &mut Brush, s: &Shot) {
    let g = &s.frame.gas;
    if g.is_empty() { return; }
    let seen: Vec<(i32, Vec2, f32)> = g.iter().map(|&(c, k)| (c as i32, s.ground.map.center(c as usize), k)).filter(|x| b.view.sees(s.ground.place(x.1), 1.5)).collect();
    let share = (360.0 / seen.len().max(1) as f32).min(1.0);
    let grow = (1.0 / share).sqrt().min(2.0);
    let some: Vec<(i32, Vec2, f32, f32)> = seen.into_iter().map(|(c, p, k)| (c, p, sat(0.28 * smooth(0.02, 0.07, k) + k * 1.4), h(c, 0, 594))).filter(|x| x.3 <= share).map(|(c, p, a, e)| (c, p, a, e / share)).collect();
    // As long as it kills it can be seen. It creeps along the ground, black below. Its backs, higher up, catch some light, and here and there a wisp rises from it.
    let place = |p: Vec2, e: f32, by: f32, slow: f32| { let q = p + vec2((b.t * 0.35 * slow + e * 30.0).sin(), (b.t * 0.28 * slow + e * 50.0).cos()) * by; vec3(q.x, s.ground.surface(q), q.y) };
    let (low, high): (Vec<_>, Vec<_>) = (some.iter().map(|&(_, p, _, e)| place(p, e, 0.35, 1.0)).collect(), some.iter().map(|&(_, p, _, e)| place(p, e, 0.60, 0.7)).collect());
    for (&(c, _, a, e), &q) in some.iter().zip(&low) { b.puff(q + Vec3::Y * (0.24 + 0.45 * e * a), (1.10 + 0.55 * e) * grow, vec3(0.038, 0.050, 0.042), 0.80 * a, c, b.t * 0.25 * (e - 0.5) + e * 6.0); }
    let sun = b.sun * 0.22;
    for (&(c, _, a, e), &q) in some.iter().zip(&high) {
        let g = h(c, 1, 595);
        if g < 0.30 { continue; }
        let size = (0.70 + 0.60 * h(c, 2, 596)) * grow;
        let at = q + Vec3::Y * (0.50 + 1.15 * g * a);
        b.puff(at, size, vec3(0.055, 0.070, 0.057), 0.70 * a, c, b.t * 0.35 * (e - 0.5) + e * 9.0);
        b.puff(at + sun * size, size * 0.78, vec3(0.108, 0.136, 0.102) * (0.8 + 0.4 * e), 0.46 * a, c + 1, b.t * 0.40 * (e - 0.5) + e * 5.0);
        if g > 0.90 { for m in 0..4 {
            let f = (b.t * 0.16 + e * 7.0 + m as f32 * 0.25).fract();
            let sway = vec2((f * 5.0 + e * 20.0).sin(), (f * 4.0 + e * 33.0).cos()) * 0.30 * f + b.wind * f * 0.5;
            b.puff(at + vec3(sway.x, 0.3 + 1.7 * f, sway.y), 0.16 + 0.30 * f, vec3(0.085, 0.105, 0.080), 0.50 * a * smooth(0.0, 0.15, f) * (1.0 - f), c + m, f * 3.0);
        } }
    }
}

// ---- columns and battles ------------------------------------------------------------------------------------

fn marches(b: &mut Brush, s: &Shot) {
    for p in &s.frame.parties {
        let at = b.land(p.pos);
        if !b.view.sees(at, 6.0) { continue; }
        let px = b.view.wide_px(at);
        let seed = p.id.0 as i32;
        if p.afloat { continue; }
        let r = 0.6 + (p.n as f32).sqrt() * 0.22;
        if p.fighting {
            for i in 0..8 {
                let f = (b.t * 0.7 + h(seed, i, 601)).fract();
                let a = h(seed, i + (b.t * 0.7 + h(seed, i, 601)).floor() as i32 * 9, 602) * TAU;
                let q = p.pos + vec2(a.cos(), a.sin()) * r * 0.8;
                b.puff(vec3(q.x, b.g.surface(q) + 0.15 + 0.5 * f, q.y), 0.30 + 0.55 * f, vec3(0.62, 0.53, 0.41), 0.30 * smooth(0.0, 0.2, f) * (1.0 - f), i, f);
            }
            // The clash is seen from the other end of the map.
            if px < 12.0 { let f = (b.t * 1.6 + h(seed, 0, 603)).fract(); b.put(Sprite::new(at + Vec3::Y * 1.2, (13.0 / px) * (0.5 + 0.5 * f), vec3(3.2, 1.9, 0.8), 0.9 * (1.0 - f), Pic::Star).light()); }
        } else if px > 5.0 && !s.frame.gloom.is_nan() && p.n > 3 {
            for i in 0..4 { let f = (b.t * 0.45 + h(seed, i, 604)).fract(); let d = p.dir.normalize_or(Vec2::X); let q = p.pos - d * (0.4 + f * 1.2) + vec2(-d.y, d.x) * (h(seed, i, 605) - 0.5) * r; if b.wet(q) { continue; } b.puff(vec3(q.x, b.g.surface(q) + 0.10 + 0.25 * f, q.y), 0.18 + 0.35 * f, vec3(0.66, 0.57, 0.44), 0.20 * (1.0 - f), i, f); }
        }
    }
}

// ---- catastrophes -------------------------------------------------------------------------------------------

fn hazard(b: &mut Brush, s: &Shot, z: &Hazard) {
    let al = s.alpha;
    match z {
        Hazard::Tornado { pos, vel, r, age, life, fire, .. } => tornado(b, s.env.sun, *pos - *vel * (1.0 - al), *r * smooth(0.0, 50.0, *age as f32) * smooth(*life as f32, *life as f32 - 60.0, *age as f32), *fire),
        // An earthquake shakes the whole picture; a drought is told by yellow fields and dust, see `parched`.
        Hazard::Quake { .. } => {}
        // Water wells up: foam turns on it and spray stands over the middle.
        Hazard::Surge { pos, r, left } => {
            let k = smooth(0.0, 25.0, *left as f32 - al);
            let foam = vec3(0.80, 0.88, 0.90) * b.amb;
            for i in 0..(r * 5.0) as i32 {
                let (turn, out) = (h(i, 0, 671), h(i, 1, 671).sqrt());
                let life = (b.t * 0.45 + h(i, 2, 671)).fract();
                let a = turn * TAU + b.t * 0.10;
                let q = *pos + vec2(a.cos(), a.sin()) * r * (0.25 + 0.75 * out) * (0.80 + 0.25 * life);
                if !b.g.map.inside(q) || !b.wet(q) { continue; }
                let at = b.g.place(q);
                if !b.view.sees(at, 2.0) { continue; }
                let fade = (life * TAU * 0.5).sin() * k;
                b.put(Sprite::new(at + Vec3::Y * 0.04, 0.5 + 0.9 * life, foam, 0.55 * fade, Pic::Foam).flat().spin(turn * 9.0));
                if out < 0.6 { b.put(Sprite::new(at + Vec3::Y * (0.25 + 0.5 * life), 0.5 + 0.7 * life, foam, 0.35 * fade, Pic::Mist)); }
            }
        }
        Hazard::Drought { pos, r, age, left, rained, .. } => parched(b, *pos, *r, smooth(0.0, 60.0, *age as f32) * smooth(0.0, 40.0, *left) * (1.0 - *rained / 120.0).clamp(0.0, 1.0)),
        Hazard::Volcano { pos, age, r, peak, erupt, .. } => volcano(b, s, *pos, *age, *r, *peak, *erupt),
        Hazard::Meteor { pos, r, fuse } => {
            let left = (*fuse as f32 - al).max(0.0) * 0.1;
            let foot = b.land(*pos);
            let at = foot + FALL * left * 24.0;
            falling(b, at, *r, 1.0, left);
            b.lamp(*pos, 8.0 + r * 3.0, vec3(1.0, 0.62, 0.30) * 2.4 * smooth(2.6, 0.0, left));
        }
        Hazard::Bomb { pos, fuse, atom, r } => {
            let left = (*fuse as f32 - al).max(0.0) * 0.1;
            let foot = b.land(*pos);
            // The big one comes down slowly under a parachute of its own smoke, the small one simply falls.
            let at = foot + if *atom { vec3(0.0, left * 7.0, 0.0) } else { vec3(-0.35, 1.0, -0.1) * left * 9.0 };
            let size = (0.55 + r * 0.02).max(9.0 / b.view.wide_px(at));
            b.things.push((Misc::Bomb, Inst { pos: (at + Vec3::Y * size * 0.9).to_array(), scale: size, rot: [1.0, 0.0], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0; 4], extra: [0; 4] }));
            for i in 1..8 { let f = i as f32 / 8.0; let q = at + if *atom { vec3(0.0, f * 2.4, 0.0) } else { vec3(-0.35, 1.0, -0.1) * f * 2.2 }; b.puff(q, size * (0.18 + 0.3 * f), vec3(0.80, 0.80, 0.82), 0.45 * (1.0 - f), i, f); }
            // A shrinking circle marks where it will fall.
            let k = sat(1.0 - left / if *atom { 3.4 } else { 1.6 });
            b.ring(*pos, r * (1.0 - 0.72 * k), 0.05, 0.12, vec3(3.0, 0.55, 0.30), 0.55, true);
        }
        Hazard::Blast { pos, r, front, atom, .. } => {
            let f = *front + al * if *atom { 1.15 } else { 0.95 };
            let k = sat(1.0 - f / r);
            if k <= 0.0 || f < 0.4 { return; }
            let n = (f * 3.4).clamp(14.0, 58.0) as i32;
            b.dust(*pos, f, 0.55 + f * 0.085, vec3(0.70, 0.60, 0.47), 0.62 * k.sqrt(), n, 11, 0.0);
            b.ring(*pos, f * 1.05, 0.10 + 0.16 * k, 0.35, vec3(3.2, 2.7, 2.1), 0.55 * k * k, true);
        }
        Hazard::Wave { pos, front, reach, power, .. } => wave(b, *pos, *front, *reach, *power),
        Hazard::Beam { pos, to, age, .. } => beam(b, *pos, *to, *age as f32 + al),
        Hazard::Fallout { pos, vel, r, age, power } => {
            let c = *pos - *vel * (1.0 - al);
            let k = power * (1.0 - *age as f32 / 1000.0) * smooth(0.0, 90.0, *age as f32);
            for i in 0..22 {
                let a = i as f32 * 2.399 + b.t * 0.03;
                let q = c + vec2(a.cos(), a.sin()) * r * ((i as f32 + 0.5) / 22.0).sqrt();
                if !b.g.map.inside(q) { continue; }
                let y = b.g.surface(q) + 1.2 + 2.4 * h(i, 1, 611);
                b.puff(vec3(q.x, y, q.y), r * (0.26 + 0.10 * h(i, 2, 612)), vec3(0.50, 0.52, 0.30), 0.30 * k, i, b.t * 0.05 * (h(i, 3, 613) - 0.5));
            }
            b.dim(c, *r, 0.35 * k);
            // Flakes of hot ash.
            let mid = b.land(c);
            let px = b.view.wide_px(mid);
            if px > 9.0 && b.view.sees(mid, *r) { for i in 0..90 { let f = (b.t * 0.12 + h(i, 4, 614)).fract(); let a = h(i, 5, 615) * TAU; let q = c + vec2(a.cos(), a.sin()) * r * h(i, 6, 616).sqrt() + b.wind * f; if !b.g.map.inside(q) { continue; } let at = vec3(q.x, b.g.surface(q) + 6.0 * (1.0 - f), q.y); let sz = 0.04f32.max(0.9 / b.view.wide_px(at)); b.put(Sprite::new(at, sz, vec3(0.75, 0.78, 0.55) * b.amb, 0.7 * k, Pic::Dust).spin(i as f32)); } }
        }
    }
}
/// Land without rain: a pale haze from afar, whirls of dust wandering over the fields and large birds that wait above.
fn parched(b: &mut Brush, pos: Vec2, r: f32, k: f32) {
    let mid = b.land(pos);
    if k < 0.03 || !b.view.sees(mid, r) { return; }
    let px = b.view.wide_px(mid);
    let dust = vec3(0.86, 0.73, 0.50);
    let haze = 0.13 * k * smooth(20.0, 9.0, px);
    if haze > 0.005 { for i in 0..12 {
        let a = i as f32 * 2.399 + b.t * 0.012;
        let q = pos + vec2(a.cos(), a.sin()) * r * ((i as f32 + 0.5) / 12.0).sqrt() * 0.86;
        if !b.g.map.inside(q) || b.wet(q) { continue; }
        b.puff(vec3(q.x, b.g.surface(q) + 0.8, q.y), r * (0.24 + 0.10 * h(i, 1, 621)), dust, haze, i, b.t * 0.02);
    } }
    if px < 7.0 { return; }
    let near = k * smooth(7.0, 11.0, px);
    let wind = b.wind.normalize_or(Vec2::X);
    for i in 0..7 {
        let turn = b.t / 15.0 + h(i, 2, 622);
        let (n, f) = (turn.floor() as i32, turn.fract());
        let a = h(i, n, 623) * TAU;
        let q = pos + vec2(a.cos(), a.sin()) * r * 0.85 * h(i, n, 624).sqrt() + wind * (f - 0.5) * 7.0 + vec2((b.t * 0.5 + i as f32).sin(), (b.t * 0.4 + i as f32 * 2.0).cos()) * 0.7;
        if !b.g.map.inside(q) || b.wet(q) { continue; }
        let foot = b.land(q);
        if !b.view.sees(foot, 2.5) { continue; }
        let (tall, grown) = (1.1 + 1.5 * h(i, n, 625), (f * TAU * 0.5).sin());
        for j in 0..9 {
            let y = j as f32 / 8.0;
            let w = b.t * 6.0 - y * 5.0 + i as f32;
            let lean = wind * y * y * 0.6;
            b.puff(foot + vec3(w.cos() * 0.10 * (0.6 + y) + lean.x, 0.06 + y * tall, w.sin() * 0.10 * (0.6 + y) + lean.y), 0.11 + 0.26 * y * y + if j == 0 { 0.14 } else { 0.0 }, dust, 0.34 * near * grown * (1.0 - 0.62 * y), j + i, w);
        }
    }
    for i in 0..6 {
        let a = b.t * (0.24 + 0.03 * i as f32) + i as f32 * 1.7;
        let (turn, wide) = (vec2(a.cos(), a.sin()), 2.0 + 0.8 * (i % 3) as f32);
        let q = pos + vec2(if i < 3 { -0.32 } else { 0.38 }, if i < 3 { 0.22 } else { -0.18 }) * r + turn * wide;
        if !b.g.map.inside(q) { continue; }
        let at = vec3(q.x, b.g.surface(q) + 4.6 + 0.9 * h(i, 3, 626), q.y);
        if b.view.sees(at, 1.0) { let beat = 0.16 + 0.10 * (b.t * 0.9 + i as f32).sin() + 0.5 * smooth(0.86, 1.0, (b.t * 0.21 + h(i, 4, 627) * 9.0).sin()) * (b.t * 13.0).sin(); b.bird(at, vec2(-turn.y, turn.x), beat, 0.62, vec3(0.085, 0.070, 0.060) * (0.4 + 0.6 * b.amb), near); }
    }
}
/// A stone from the stars with its tail.
fn falling(b: &mut Brush, at: Vec3, r: f32, k: f32, left: f32) {
    let size = r * 0.42;
    let n = 30;
    for i in (0..n).rev() {
        let f = i as f32 / n as f32;
        let q = at + FALL * (f * f * 1.0 + f * 0.6) * (15.0 + r * 3.0) + vec3((b.t * 5.0 + i as f32).sin(), 0.0, (b.t * 4.0 + i as f32 * 2.0).cos()) * f * 0.5;
        let heat = (1.0 - f * 1.5).max(0.0);
        let soot = 0.24 + 0.2 * f;
        b.hot(q, size * (0.62 + 1.5 * f), Vec3::splat(soot), blaze(heat) * 0.8, k * 0.80 * (1.0 - f).powf(0.8), i, i as f32 + b.t * 0.7);
    }
    b.glow(at, size * 4.6, vec3(4.5, 2.4, 0.9), 0.9 * k);
    b.put(Sprite::new(at, size * 0.95, vec3(12.0, 10.0, 7.0), k, Pic::Glow).light());
    b.things.push((Misc::Rock, Inst { pos: at.to_array(), scale: size * 0.8, rot: [(b.t * 5.0).cos(), (b.t * 5.0).sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0; 4], extra: [120, 0, 0, 0] }));
    b.sparks(at, r * 1.2, left.fract() * 0.4, 0.5, 6, (left * 2.0) as i32, vec3(6.0, 3.0, 0.8));
}
/// A rope of dark air between the ground and a slowly turning cloud, bright on the side of the sun.
fn tornado(b: &mut Brush, sun: Vec3, p: Vec2, r: f32, fire: f32) {
    if r < 0.1 { return; }
    let foot = b.land(p);
    let top = 7.0 + r * 1.8;
    let wet = b.wet(p);
    // On bare rock it finds grit and little else.
    let rock = b.g.mats[0][b.g.map.cell(p)][3] as f32 / 255.0;
    let soil = if wet { vec3(0.66, 0.74, 0.78) } else { vec3(0.52, 0.41, 0.29).lerp(vec3(0.34, 0.32, 0.30), rock) };
    let slate = vec3(0.33, 0.34, 0.37);
    let (t, wind) = (b.t, b.wind);
    let sway = |y: f32| { let k = y / top; vec2((t * 0.9 - k * 3.2).sin(), (t * 0.7 - k * 2.7 + 1.0).cos()) * k.powf(1.3) * (0.5 + r * 0.24) + wind * k * 0.7 };
    // Broad where it tears at the ground, slender above, open like a flower where the cloud begins.
    let wide = |k: f32| r * (0.22 + 0.20 * (1.0 - k).powi(6) + 0.56 * k.powi(3));
    let toward = vec2(-b.view.fwd.x, -b.view.fwd.z).normalize_or(Vec2::Y);
    let shine = vec2(sun.x, sun.z).normalize_or(Vec2::X);
    let body = |k: f32| soil.lerp(slate, smooth(0.02, 0.5, k));
    let blazing = |k: f32, i: i32| blaze(0.52) * fire * (1.0 - k * 1.1).max(0.0) * (0.6 + 0.4 * (t * 13.0 + i as f32).sin());
    for i in 0..22 { let k = (i as f32 + 0.5) / 22.0; let y = top * k; let c = p + sway(y); b.hot(vec3(c.x, foot.y + y, c.y), wide(k) * 1.1, body(k) * 0.40, blazing(k, i) * 0.4, 0.85 - 0.35 * k, i, -t * 4.0); }
    // Its skin, only where it can be seen. All of it turns at one speed, so the winding bands stay whole.
    for i in 0..28 {
        let k = (i as f32 + 0.5) / 28.0;
        let (y, w) = (top * k, wide(k));
        let c = p + sway(y);
        for j in 0..9 {
            let a = j as f32 * TAU / 9.0 + k * 9.0 - t * 6.5;
            let d = vec2(a.cos(), a.sin());
            let face = d.dot(toward);
            if face < -0.25 { continue; }
            let lit = 0.5 + 0.5 * d.dot(shine);
            let tone = body(k) * (0.42 + 1.05 * lit * lit) * [0.45, 1.0, 0.78][j % 3];
            let n = i * 9 + j as i32;
            b.hot(vec3(c.x + d.x * w * 0.74, foot.y + y, c.y + d.y * w * 0.74), w * 0.40 + 0.08, tone, blazing(k, n), 0.82 * smooth(-0.25, 0.35, face) * (1.0 - 0.35 * k * k), n, -a);
        }
    }
    // The cloud above it winds up in three arms around an eye. The near side is thin and leaves the rope in sight.
    let c = p + sway(top);
    for i in 0..33 {
        let s = (i / 3) as f32 / 11.0;
        let a = (i % 3) as f32 * TAU / 3.0 + s * 2.6 - t * 1.3;
        let d = vec2(a.cos(), a.sin());
        let q = c + d * r * (0.80 + 1.05 * s);
        let veil = 0.22 + 0.78 * smooth(0.75, -0.45, d.dot(toward));
        b.puff(vec3(q.x, foot.y + top + 0.4 * s, q.y), r * (0.44 - 0.12 * s), vec3(0.50, 0.51, 0.55) * (0.62 + 0.55 * (0.5 + 0.5 * d.dot(shine))), 0.62 * (1.0 - 0.75 * s) * veil, i, -a);
    }
    if r > 3.0 {
        let (n, f) = ((t * 1.1).floor(), (t * 1.1).fract());
        if h(n as i32, 1, 633) > 0.5 { b.glow(vec3(c.x, foot.y + top, c.y), r * 2.4, vec3(0.72, 0.84, 1.25) * 3.0, 0.75 * smooth(0.0, 0.03, f) * smooth(0.24, 0.05, f)); }
    }
    b.dim(p, r * 3.2, 0.78);
    // Dust it drives before it: a wide veil close to the ground, and in it the billows that are thrown up. On a slope they stay
    // around its foot instead of running down like beads on a string.
    let low = |q: Vec2| { let y = b.g.surface(q); foot.y + (y - foot.y).clamp(-0.5 - r * 0.22, 0.6 + r * 0.30) };
    let mut raised = vec![];
    for i in 0..60 {
        let (veil, a) = (i < 24, i as f32 * 2.399 - t * (3.6 + 1.6 * h(i, 2, 623)) * if i < 24 { 0.6 } else { 1.0 });
        let far = if veil { 0.75 + 0.95 * h(i, 3, 624) } else { 0.34 + 0.72 * h(i, 3, 624) };
        let q = p + vec2(a.cos(), a.sin()) * r * far;
        let up = if veil { 0.10 } else { 0.2 + (0.6 + r * 0.22) * h(i, 4, 625) * (1.25 - far) };
        let y = low(q).max(if veil { b.g.surface(q) - 0.4 } else { b.g.surface(q) });
        raised.push((vec3(q.x, y + up, q.y), (0.42 + r * 0.23) * if veil { 1.55 } else { 0.70 + 0.55 * h(i, 6, 636) }, soil * (0.74 + 0.5 * h(i, 5, 629)), if veil { 0.20 * smooth(1.75, 1.0, far) } else { 0.44 }, i, -a));
    }
    for (q, size, tone, k, i, a) in raised { b.puff(q, size, tone, k, i, a); }
    // What it has torn off.
    for i in 0..64 {
        let up = (h(i, 5, 626) + t * (0.07 + 0.08 * h(i, 7, 634))).fract();
        let y = 0.3 + top * 0.8 * up;
        let a = i as f32 * 2.1 - t * (5.5 - 2.0 * up);
        let q = p + sway(y) + vec2(a.cos(), a.sin()) * (r * (0.5 + 0.75 * up + 0.35 * h(i, 8, 635)) + 0.2);
        let q = vec3(q.x, foot.y + y, q.y);
        if !b.view.sees(q, 0.5) { continue; }
        let sz = (0.08 + 0.15 * h(i, 6, 627)).max(1.3 / b.view.wide_px(q));
        let tone = if wet { vec3(0.8, 0.88, 0.92) } else { [vec3(0.42, 0.28, 0.15), vec3(0.16, 0.20, 0.08), vec3(0.70, 0.57, 0.31), vec3(0.24, 0.17, 0.11)][i as usize % 4] };
        b.put(Sprite::new(q, sz, tone * b.amb + blaze(0.5) * fire * 0.5, 0.95 * smooth(1.0, 0.85, up), Pic::Leaf).spin(t * 9.0 + i as f32));
    }
    if fire > 0.1 { b.glow(foot + Vec3::Y * 2.0, r * 3.5, vec3(2.6, 0.9, 0.2), 0.5 * fire); b.lamp(p, r * 3.0 + 4.0, vec3(1.0, 0.45, 0.14) * fire); }
}
fn volcano(b: &mut Brush, s: &Shot, p: Vec2, age: u32, r: f32, peak: f32, erupt: u32) {
    let top = b.land(p);
    let _ = s;
    if age <= 80 {
        // The mountain is being born: dust pours down its sides.
        let k = smooth(0.0, 12.0, age as f32) * smooth(80.0, 60.0, age as f32);
        for i in 0..26 { let f = (b.t * 0.6 + h(i, 0, 631)).fract(); let a = i as f32 * 2.399; let d = r * (0.25 + 0.85 * f); let q = p + vec2(a.cos(), a.sin()) * d; if !b.g.map.inside(q) { continue; } b.puff(vec3(q.x, b.g.surface(q) + 0.4, q.y), 0.8 + 1.4 * f, vec3(0.40, 0.35, 0.30), 0.55 * k * (1.0 - f), i, f); }
    }
    if erupt == 0 {
        if age > 120 { smoke(b, top + Vec3::Y * 0.2, 0.35, 1.5, 6.0, 0.07, 0.62, 0.30, 6, 77, 0.0); }
        return;
    }
    let k = smooth(0.0, 60.0, erupt as f32).max(0.25);
    let n = 40;
    for i in 0..n {
        let f = (b.t * 0.085 + i as f32 / n as f32).fract();
        let e = h(i, 1, 632);
        let a = i as f32 * 2.399 + f * 1.4;
        let wide = 0.35 + 3.6 * f.powf(0.8) * (0.6 + 0.6 * e);
        let lean = b.wind * f * f * 26.0;
        let q = top + vec3(a.cos() * wide * 0.6 + lean.x, 0.2 + (peak * 0.35 + 13.0) * f.powf(0.80), a.sin() * wide * 0.6 + lean.y);
        let tone = 0.085 + 0.16 * f + 0.06 * e;
        b.hot(q, 1.0 + 3.6 * f.powf(0.85), vec3(tone * 1.06, tone, tone * 0.97), blaze(0.55) * (1.0 - f * 5.0).max(0.0) * 1.4, 0.92 * k * smooth(0.0, 0.012, f) * smooth(1.0, 0.55, f), i, f * 1.5 * (e - 0.5));
    }
    b.dim(p + b.wind * 5.0, r * 1.2, 0.55 * k);
    // Fountain of molten drops.
    for i in 0..34 {
        let life = 1.1 + 0.9 * h(i, 2, 633);
        let turn = (b.t / life + h(i, 3, 634)).floor() as i32;
        let t = (b.t / life + h(i, 3, 634)).fract() * life;
        let a = h(i, turn, 635) * TAU;
        let v = vec3(a.cos(), 0.0, a.sin()) * (0.6 + 2.4 * h(i, turn, 636)) + Vec3::Y * (3.8 + 3.6 * h(i, turn, 637));
        let at = |t: f32| top + v * t - Vec3::Y * 3.4 * t * t;
        b.streak(at((t - 0.09).max(0.0)), at(t), 0.055, vec3(7.0, 2.0, 0.28), k * smooth(life, life * 0.6, t), true);
    }
    let beat = 0.8 + 0.2 * (b.t * 7.0).sin() * (b.t * 2.3).sin();
    b.glow(top + Vec3::Y * 0.1, r * 0.46, vec3(4.2, 1.2, 0.18), 0.80 * k * beat);
    b.lamp(p, r * 1.3 + 3.0, vec3(1.0, 0.36, 0.08) * 1.5 * k * beat);
    // Dry lightning in the ash.
    let f = (b.t * 0.7).floor() as i32;
    if h(f, 4, 638) < 0.35 && (b.t * 0.7).fract() < 0.16 { let o = vec3(h(f, 5, 639) - 0.5, 0.0, h(f, 6, 640) - 0.5) * 4.0; bolt(b, top + o + Vec3::Y * 11.0, top + o * 0.6 + Vec3::Y * 4.5, f, 0.8); }
}
/// A wave that runs over the sea: a wall of water with an unbroken crest of foam, and froth on its back.
fn wave(b: &mut Brush, p: Vec2, front: f32, reach: f32, power: f32) {
    let k = sat(1.0 - front / reach);
    let crest = (0.40 + power * 0.46) * k.powf(0.6);
    if crest < 0.05 || front < 0.5 { return; }
    let px = b.view.wide_px(b.g.place(p));
    // Close by the pieces are short enough to follow every bay, from afar there is no need for so many.
    let step = (9.0 / px.max(0.5)).clamp(0.55, 2.4).max(front * TAU / 420.0);
    let n = (front * TAU / step).ceil().max(16.0) as i32;
    let step = front * TAU / n as f32;
    let (sea, foam) = (vec3(0.10, 0.27, 0.32) * b.amb, vec3(0.93, 0.97, 1.0) * b.amb);
    for i in 0..n {
        let a = i as f32 / n as f32 * TAU;
        let d = vec2(a.cos(), a.sin());
        // The pattern belongs to the place on the circle, not to the number of the piece.
        let u = a * 9.0;
        let swell = 1.0 + 0.16 * (u * 1.0 + 0.7).sin() + 0.10 * (u * 2.7 + b.t * 0.9).sin();
        let q = p + d * (front + 0.22 * (u * 1.9 + b.t * 0.7).sin());
        if !b.g.map.inside(q) || !b.wet(q) { continue; }
        let y = b.g.water(q).0;
        let at = vec3(q.x, y, q.y);
        if !b.view.sees(at, 3.0) { continue; }
        let along = vec3(-d.y, 0.0, d.x);
        let e = h(i, 0, 641);
        let hgt = crest * swell;
        let line = |size: f32| (step * 1.05 / size).max(1.0);
        // The wall, then the light that shines through its top, then the foam.
        let sz = hgt * 0.80;
        b.put(Sprite::new(at + Vec3::Y * hgt * 0.40, sz, sea, 0.90, Pic::Mist).along(along, line(sz)));
        let sz = hgt * 0.42;
        b.put(Sprite::new(at + Vec3::Y * hgt * 0.80, sz, vec3(0.30, 0.66, 0.66) * b.amb, 0.62, Pic::Mist).along(along, line(sz)));
        let sz = (hgt * (0.26 + 0.10 * e)).max(1.3 / px);
        b.put(Sprite::new(at + Vec3::Y * hgt * 1.02, sz, foam, 0.80, Pic::Mist).along(along, line(sz)));
        b.put(Sprite::new(at + Vec3::Y * hgt * (0.90 + 0.12 * e) - vec3(d.x, 0.0, d.y) * hgt * 0.12, hgt * (0.24 + 0.18 * e), foam, 0.62, if i % 2 == 0 { Pic::Cloud } else { Pic::Cloud2 }).spin(e * 6.0 + b.t * (e - 0.5)));
        // Froth left behind, in streaks that thin out.
        for m in 0..3 {
            let g = h(i, m, 642);
            let back = p + d * (front - hgt * 0.7 - (0.5 + m as f32 * 1.15 + g * 0.9) * (1.0 + step * 0.25));
            if !b.g.map.inside(back) || !b.wet(back) { continue; }
            b.put(Sprite::new(vec3(back.x, b.g.water(back).0 + 0.04, back.y), (step * 0.75 + 0.35) * (0.8 + 0.6 * g), foam, (0.42 - 0.13 * m as f32) * (0.45 + 0.75 * h(i, m, 643)) * k.sqrt(), if (i + m) % 2 == 0 { Pic::Mist } else { Pic::Cloud2 }).flat().spin(g * 6.0));
        }
        // Spray torn off the crest.
        if px > 5.0 || i % 2 == 0 { let f = (b.t * (1.1 + 0.6 * e) + e * 7.0).fract(); b.puff(at + vec3(d.x * f * 0.9, hgt * (1.0 + 0.7 * f * (1.4 - f)), d.y * f * 0.9), hgt * (0.12 + 0.30 * f), vec3(0.92, 0.96, 1.0), 0.42 * (1.0 - f), i, f); }
    }
}
fn beam(b: &mut Brush, from: Vec2, to: Vec2, age: f32) {
    let l = from.distance(to).max(0.1);
    let s = (age - 14.0) * World::LANCE;
    let q = from.lerp(to, sat(s / l));
    let at = b.land(q);
    let warm = sat(age / 14.0);
    let sky = at + vec3(1.5, 46.0, -4.0);
    let up = (sky - at).normalize();
    let mid = at + up * 23.0;
    let flick = 0.92 + 0.08 * (b.t * 31.0).sin();
    if s < 0.0 {
        // Light gathers before it strikes.
        let w = 0.03 + 0.05 * warm;
        b.put(Sprite::new(mid, w, vec3(6.0, 5.0, 3.0), 0.55 * warm, Pic::Spark).along(up, 24.0 / w).light());
        b.ring(q, 2.6 * (1.0 - warm) + 0.35, 0.05, 0.10, vec3(5.0, 4.0, 2.0), 0.8, true);
        b.glow(at, 1.2 * warm, vec3(5.0, 3.6, 1.6), 0.7 * warm);
        return;
    }
    let end = smooth(l + 0.2, l - 0.8, s).max(0.35);
    for (w, col, a) in [(1.15, vec3(2.4, 1.5, 0.55), 0.40), (0.50, vec3(5.0, 3.6, 1.7), 0.80), (0.20, vec3(12.0, 11.0, 9.0), 1.0)] { b.put(Sprite::new(mid, w * flick, col, a * end, Pic::Spark).along(up, 24.0 / (w * flick)).light()); }
    b.glow(at + Vec3::Y * 0.2, 3.4, vec3(6.0, 4.2, 1.9), 0.9 * end);
    b.lamp(q, 13.0, vec3(1.0, 0.92, 0.70) * 3.0 * end);
    b.put(Sprite::new(at + Vec3::Y * 0.15, 0.9, vec3(12.0, 10.0, 7.0), end, Pic::Glow).light());
    for i in 0..14 { let f = (b.t * 1.7 + h(i, 0, 651)).fract(); let a = h(i, (b.t * 1.7 + h(i, 0, 651)).floor() as i32, 652) * TAU; let v = vec3(a.cos() * 2.0, 3.4, a.sin() * 2.0); let p = |f: f32| at + v * f * 0.7 - Vec3::Y * 3.0 * f * f; b.streak(p((f - 0.08).max(0.0)), p(f), 0.035, vec3(8.0, 4.6, 1.2), 1.0 - f, true); }
    // Smoke rises from the furrow behind it.
    let d = (to - from) / l;
    for i in 0..14 { let back = i as f32 * 0.85 + 0.3; if back > s { break; } let p = q - d * back; let a = b.land(p); smoke(b, a, 0.35, 1.3, 3.4, 0.30, 0.20, 0.55 * smooth(12.0, 1.0, back), 3, i, 0.6 * smooth(5.0, 0.0, back)); }
}
/// A crooked path: the middle of every piece is pushed aside, again and again.
fn crooked(seed: i32, a: Vec3, b: Vec3, times: i32, sway: f32) -> Vec<Vec3> {
    let mut pts = vec![a, b];
    for k in 0..times {
        pts = pts.windows(2).enumerate().flat_map(|(i, w)| {
            let (i, l) = (i as i32 + (k << 8), w[0].distance(w[1]));
            [w[0], (w[0] + w[1]) * 0.5 + vec3(h(seed, i, 661) - 0.5, (h(seed, i, 662) - 0.5) * 0.5, h(seed, i, 663) - 0.5) * l * sway]
        }).chain([b]).collect();
    }
    pts
}
fn bolt(b: &mut Brush, from: Vec3, to: Vec3, seed: i32, k: f32) {
    let l = from.distance(to);
    let path = crooked(seed, from, to, 5, 0.46);
    // The glow follows the rough course, the white core every crook of it.
    let rough: Vec<Vec3> = path.iter().copied().step_by(4).collect();
    for w in rough.windows(2) { b.link(w[0], w[1], 0.36, vec3(1.8, 2.4, 5.0), 0.55 * k * b.halo.max(0.4), true); }
    for w in path.windows(2) { b.link(w[0], w[1], 0.075, vec3(10.0, 11.0, 15.0), k, true); }
    // Arms reach out sideways and down and die away before the ground.
    for i in 0..4 {
        let root = path[5 + (h(seed, i, 664) * 19.0) as usize];
        let out = vec3(h(seed, i, 665) - 0.5, -0.30 - 0.35 * h(seed, i, 667), h(seed, i, 666) - 0.5).normalize_or(-Vec3::Y);
        let arm = crooked(seed + 31 * i + 7, root, root + out * l * (0.12 + 0.17 * h(seed, i, 668)), 3, 0.55);
        for (m, w) in arm.windows(2).enumerate() { let u = 1.0 - m as f32 / 8.5; b.link(w[0], w[1], 0.018 + 0.040 * u, vec3(6.0, 7.0, 11.0), 0.75 * k * u, true); }
    }
}

// ---- moments ------------------------------------------------------------------------------------------------

const BLESS: [Vec3; 8] = [vec3(1.0, 0.86, 0.58), vec3(0.86, 0.90, 0.62), vec3(0.52, 1.0, 0.66), vec3(1.0, 0.78, 0.26), vec3(0.50, 0.78, 1.0), vec3(1.0, 0.62, 0.70), vec3(0.56, 0.95, 0.42), vec3(0.56, 0.96, 1.0)];

/// Every blessing has a picture of its own, so that it can be told from afar which one it was.
#[allow(clippy::too_many_arguments)]
fn bless(b: &mut Brush, s: &Shot, p: Vec2, r: f32, kind: u8, t: f32, life: f32, seed: i32) {
    let at = b.land(p);
    if !b.view.sees(at, r + 8.0) { return; }
    let f = sat(t / life);
    let c = BLESS[kind as usize & 7];
    let px = b.view.wide_px(at);
    let fade = smooth(0.0, 0.08, f) * smooth(1.0, 0.55, f);
    // Places spread evenly over the ground.
    let spot = |i: i32, n: i32| { let a = i as f32 * 2.399 + seed as f32; p + vec2(a.cos(), a.sin()) * r * 0.95 * ((i as f32 + 0.5) / n as f32).sqrt() };
    let on = |b: &Brush, q: Vec2, y: f32| vec3(q.x, b.g.surface(q) + y, q.y);
    let mint = vec3(0.22, 1.0, 0.46);
    match kind {
        // A spring bubbles up.
        0 => {
            let foam = vec3(0.90, 0.96, 1.0) * b.amb;
            for i in 0..54 {
                let (a, e) = (h(seed, i, 761) * TAU, h(seed, i, 762));
                let (t, up, v) = (t - (life - 1.6) * h(seed, i, 763), 2.6 + 1.7 * e, 0.30 + 0.9 * h(seed, i, 764));
                if t <= 0.0 || t > 2.0 * up / 5.2 { continue; }
                let q = |t: f32| at + vec3(a.cos() * v * t, up * t - 2.6 * t * t, a.sin() * v * t);
                b.streak(q((t - 0.07).max(0.0)), q(t), 0.045, foam, 0.9, false);
            }
            for m in 0..5 { let u = t - 0.38 * m as f32; if u > 0.0 { b.ring(p, 0.3 + 1.4 * u, 0.05 + 0.5 / px, 0.06, foam, 0.55 * smooth(1.7, 0.1, u), false); } }
            for i in 0..6 { let e = h(seed, i, 765); let a = i as f32 * 2.399; b.puff(at + vec3(a.cos() * 0.4, 0.3 + 0.9 * f * e, a.sin() * 0.4), 0.42 + 0.5 * f, Vec3::splat(0.92), 0.30 * fade, i, t * 0.4); }
        }
        // Light climbs around everybody who is made well, first in the middle, then further out.
        2 => {
            let (mut n, turns) = (0, if px > 14.0 { 8 } else { 4 });
            for (i, q) in s.frame.people.iter().enumerate() {
                let o = q.prev.lerp(q.pos, s.alpha);
                let d = o.distance(p);
                let u = sat((t - d / r * 1.1) / 2.6);
                if d > r || u <= 0.0 || u >= 1.0 { continue; }
                n += 1;
                if n > 110 { break; }
                let foot = on(b, o, 0.0);
                for m in 0..turns {
                    let w = u - m as f32 * 0.045;
                    if w <= 0.0 { break; }
                    let a = w * 14.0 + i as f32 * 1.9;
                    let k = (1.0 - m as f32 / turns as f32) * smooth(0.0, 0.06, w) * smooth(1.0, 0.65, u);
                    b.put(Sprite::new(foot + vec3(a.cos() * 0.27, 0.06 + 1.45 * w, a.sin() * 0.27), (0.095 - 0.006 * m as f32).max(1.3 / px), if m == 0 { mint * 4.0 + 1.0 } else { mint * 2.8 }, k, Pic::Glow).light());
                }
                b.glow(foot + Vec3::Y * 0.35, 0.50, mint * 0.9, 0.42 * smooth(0.0, 0.25, u) * smooth(1.0, 0.55, u));
            }
            for i in 0..(10.0 + r * 1.6).min(40.0) as i32 {
                let e = h(seed, i, 766);
                let u = sat((t - 1.6 * e) / 2.4);
                if u <= 0.0 || u >= 1.0 { continue; }
                let q = spot(i, (10.0 + r * 1.6).min(40.0) as i32) + vec2((t * 1.3 + e * 20.0).sin(), (t * 1.1 + e * 30.0).cos()) * 0.2;
                if !b.g.map.inside(q) { continue; }
                let o = on(b, q, 0.1 + 2.2 * u);
                b.put(Sprite::new(o, 0.08f32.max(1.4 / px), mint * 2.6 + 0.2, 0.9 * smooth(0.0, 0.15, u) * (1.0 - u), Pic::Glow).light());
            }
            let u = sat(t / 1.3);
            b.ring(p, r * u.max(0.05), 0.34 + 0.8 / px, 0.12, mint * 1.5, 0.45 * (1.0 - u), true);
            b.lamp(p, r * 1.2 + 1.0, mint * 0.50 * fade);
        }
        // Gold falls from the sky like rain and glints where it lands.
        3 => {
            let n = (110.0 + r * 34.0).min(620.0) as i32;
            let lean = vec3(-b.wind.x, 0.0, -b.wind.y) * 0.25;
            for i in 0..n {
                let q = spot(i, n);
                let u = (t - (life - 1.4) * h(seed, i, 771)) / 0.72;
                if u <= 0.0 || u >= 1.9 || !b.g.map.inside(q) { continue; }
                let g = on(b, q, 0.06);
                if u < 1.0 {
                    let y = 8.5 * (1.0 - u);
                    b.streak(g + Vec3::Y * (y + 1.0) + lean * (y + 1.0), g + Vec3::Y * y + lean * y, 0.045, c * 3.4, 0.9 * smooth(0.0, 0.2, u), true);
                } else {
                    let w = (u - 1.0) / 0.9;
                    if i % 2 == 0 { b.put(Sprite::new(g + Vec3::Y * (0.10 + 0.25 * w), (0.24 * (1.0 - w)).max(1.5 / px), c * 5.0 + 0.3, 1.0 - w, Pic::Star).spin(i as f32 + w).light()); }
                }
            }
            b.glow(at + Vec3::Y * 0.4, r * 1.15, c * 0.8, 0.26 * fade);
            b.lamp(p, r * 1.2 + 1.0, c * 0.75 * fade);
        }
        // A star comes down, and its sparks fly to those who will have the ideas.
        4 => {
            let fall = 0.75;
            let heart = at + Vec3::Y * 1.5;
            if t < fall {
                let u = (t / fall).powi(2);
                let sky = heart + vec3(3.5, 15.0, -4.0);
                let z = sky.lerp(heart, u);
                b.streak(sky.lerp(heart, (u - 0.28).max(0.0)), z, 0.10, c * 4.0, 0.8, true);
                b.put(Sprite::new(z, 0.62f32.max(4.0 / px), c * 6.0 + 1.0, 1.0, Pic::Star).spin(t * 5.0).light());
                b.glow(z, 1.8, c * 2.4, 0.7);
                b.lamp(p, r * 0.6 + 1.0, c * 0.9 * u);
                return;
            }
            let (t, life) = (t - fall, life - fall);
            let f = t / life;
            if t < 0.45 { b.glow(heart, 2.5 + r * 0.8 * t / 0.45, c * 3.0 + 0.6, 1.0 - t / 0.45); }
            let w = 0.16 * (1.0 - f) + 0.4 / px;
            b.put(Sprite::new(heart + Vec3::Y * 8.0, w, c * 2.6, 0.45 * smooth(1.0, 0.2, f), Pic::Spark).along(Vec3::Y, 9.0 / w).light());
            let n = (14.0 + r * 1.7).min(52.0) as i32;
            for i in 0..n {
                let (q, e) = (spot(i, n), h(seed, i, 781));
                if !b.g.map.inside(q) { continue; }
                let goal = on(b, q, 1.15 + 0.4 * e);
                let fly = 0.8 + 0.7 * e;
                let u = (t - 0.22 * h(seed, i, 782)) / fly;
                if u <= 0.0 { continue; }
                let arc = |u: f32| heart.lerp(goal, u) + Vec3::Y * 4.0 * u * (1.0 - u) * (1.1 + 0.22 * heart.distance(goal));
                if u < 1.0 {
                    b.streak(arc((u - 0.09).max(0.0)), arc(u), 0.055, c * 3.6, 0.85, true);
                    b.put(Sprite::new(arc(u), 0.20f32.max(1.8 / px), c * 5.0 + 0.8, 1.0, Pic::Star).spin(t * 4.0 + e * 9.0).light());
                } else {
                    let k = smooth(1.0, 0.70, f + 0.12 * e) * (0.72 + 0.28 * (t * 8.0 + e * 40.0).sin());
                    b.put(Sprite::new(goal + Vec3::Y * 0.10 * (t * 2.2 + e * 20.0).sin(), 0.24f32.max(1.9 / px), c * 4.6 + 1.0, k, Pic::Star).spin(t * 0.7 + e * 9.0).light());
                }
            }
            b.lamp(p, r * 1.1 + 1.0, c * 0.6 * smooth(1.0, 0.4, f));
        }
        // White birds rise and leave in all directions, and petals come down.
        5 => {
            let white = vec3(1.0, 0.985, 0.96) * b.amb;
            for i in 0..(12.0 + r * 0.9).min(30.0) as i32 {
                let (a, e) = (i as f32 * 2.399 + seed as f32, h(seed, i, 791));
                let u = t - 0.9 * h(seed, i, 792);
                if u <= 0.0 { continue; }
                let path = |u: f32| { let d = 0.4 + (0.7 + 0.5 * e) * u + 0.30 * u * u; let w = a + 1.5 * u / (1.0 + 0.35 * u); at + vec3(w.cos() * d, 0.5 + (2.3 + 0.8 * e) * u * (1.0 - 0.07 * u), w.sin() * d) };
                let (q, next) = (path(u), path(u + 0.08));
                let beat = (u * 17.0 + e * 20.0).sin() * smooth(-0.9, 0.1, (u * 1.7 + e * 9.0).sin());
                let (span, k) = (0.62f32.max(4.2 / px), smooth(0.0, 0.2, u) * smooth(1.0, 0.82, f));
                // Its shade on the ground tells how high it is.
                let sun = s.env.sun;
                let o = vec2(q.x, q.z) - vec2(sun.x, sun.z) / sun.y.max(0.2) * (q.y - b.g.surface(vec2(q.x, q.z))).max(0.0);
                if b.g.map.inside(o) { b.put(Sprite::new(on(b, o, 0.05), span * 0.42, Vec3::ZERO, 0.30 * k * (1.0 - s.env.night), Pic::Shadow).laid(b.g)); }
                b.bird(q, vec2(next.x - q.x, next.z - q.z).normalize_or(Vec2::X), beat, span, white * 1.12, k);
            }
            let n = (60.0 + r * 13.0).min(320.0) as i32;
            for i in 0..n {
                let (q, e) = (spot(i, n), h(seed, i, 793));
                if !b.g.map.inside(q) { continue; }
                let u = (t - 1.4 * h(seed, i, 794)) / (life - 1.8);
                if u <= 0.0 || u >= 1.0 { continue; }
                let y = (3.6 + 1.6 * e) * (1.0 - u / 0.8).max(0.0);
                let o = vec2((t * 1.9 + e * 30.0).sin(), (t * 1.5 + e * 50.0).cos()) * 0.28 * smooth(0.0, 0.8, y) + b.wind * y * 0.3;
                let tone = vec3(1.05, 0.26 + 0.42 * h(seed, i, 795), 0.42 + 0.34 * h(seed, i, 795));
                b.put(Sprite::new(on(b, q + o, 0.05 + y), 0.10f32.max(1.5 / px), tone * b.amb, 0.95 * smooth(0.0, 0.08, u) * smooth(1.0, 0.86, u), Pic::Leaf).spin(t * (2.0 + 2.0 * e) * smooth(0.0, 0.5, y) + e * 9.0));
            }
            b.lamp(p, r * 1.1 + 1.0, c * 0.30 * fade);
        }
        // Leaves whirl up where a wood takes root.
        6 => {
            let n = (18.0 + r * 5.0).min(70.0) as i32;
            for i in 0..n {
                let e = h(seed, i, 796);
                let u = sat((t - 0.9 * e) / 2.0);
                if u <= 0.0 || u >= 1.0 { continue; }
                let a = u * 7.0 + e * 20.0;
                let q = spot(i, n) + vec2(a.cos(), a.sin()) * (0.15 + 0.45 * u);
                if !b.g.map.inside(q) { continue; }
                let tone = vec3(0.20, 0.52, 0.07).lerp(vec3(0.62, 0.74, 0.16), h(seed, i, 797)) * b.amb;
                b.put(Sprite::new(on(b, q, 0.1 + 1.9 * u), 0.07f32.max(1.1 / px), tone, 0.95 * smooth(0.0, 0.1, u) * smooth(1.0, 0.6, u), Pic::Leaf).spin(t * 4.0 + e * 9.0));
                if i % 4 == 0 { b.put(Sprite::new(on(b, q, 0.2 + 1.2 * u), 0.06f32.max(1.2 / px), c * 3.0, 0.7 * (1.0 - u), Pic::Glow).light()); }
            }
            b.lamp(p, r * 1.1 + 0.5, c * 0.22 * fade);
        }
        // Clear water runs outwards, and what was foul goes up in steam.
        7 => {
            let clear = vec3(0.30, 0.72, 0.95) * b.amb;
            for m in 0..3 {
                let u = f * 1.6 - 0.24 * m as f32;
                if u <= 0.0 || u >= 1.0 { continue; }
                let (d, k) = (r * (0.08 + 0.95 * u), smooth(1.0, 0.45, u));
                // A low swell of blue with a crest of foam.
                b.ring(p, d - 0.24, 0.42, 0.10, clear, 0.55 * k, false);
                b.ring(p, d, 0.10 + 0.7 / px, 0.18, Vec3::splat(1.1) * b.amb, 0.95 * k, false);
            }
            let n = (22.0 + r * 9.0).min(110.0) as i32;
            for i in 0..n {
                let e = h(seed, i, 798);
                let u = sat((t - 1.2 * e) / 0.9);
                let q = spot(i, n);
                if u <= 0.0 || u >= 1.0 || !b.g.map.inside(q) { continue; }
                let y = 2.4 * u * (1.0 - 0.35 * u);
                b.streak(on(b, q, y), on(b, q, y + 0.34), 0.05, vec3(0.80, 1.0, 1.15) * b.amb * 1.1, 0.95 * (1.0 - u), false);
                let cell = b.g.map.cell(q);
                if i % 3 == 0 && (b.g.map.rad[cell] > 12 || b.g.map.scorch[cell] > 40) { let foul = if b.g.map.rad[cell] > 12 { vec3(0.66, 0.92, 0.52) } else { Vec3::splat(0.62) }; b.puff(on(b, q, 0.2 + 1.5 * u), 0.35 + 0.6 * u, foul.lerp(Vec3::splat(0.95), u), 0.5 * smooth(0.0, 0.2, u) * (1.0 - u), i, t * 0.5); }
            }
            b.lamp(p, r * 1.1 + 0.5, c * 0.25 * fade);
        }
        // Life: a circle of light, and motes that rise from it.
        _ => {
            for i in 0..2 { let g = sat(f * 1.5 - 0.22 * i as f32); if g > 0.0 && g < 1.0 { b.ring(p, r * (0.12 + 0.88 * (1.0 - (1.0 - g).powi(2))), 0.05 + 0.6 / px, 0.12, c * 3.0, 0.85 * (1.0 - g) * fade, true); } }
            let n = (18.0 + r * 3.0).min(60.0) as i32;
            for i in 0..n {
                let e = h(seed, i, 701);
                let g = sat(f * 1.35 - e * 0.35);
                if g <= 0.0 || g >= 1.0 { continue; }
                let q = spot(i, n) + vec2((t * 2.0 + e * 20.0).sin(), (t * 1.7 + e * 30.0).cos()) * 0.18;
                if !b.g.map.inside(q) { continue; }
                let o = on(b, q, 0.15 + (1.6 + 2.4 * e) * g);
                let sz = (0.05 + 0.05 * e).max(1.7 / px);
                let k = smooth(0.0, 0.12, g) * (1.0 - g);
                b.put(Sprite::new(o, sz * 2.4, c * 2.2, 0.55 * k, Pic::Glow).light());
                b.put(Sprite::new(o, sz * 1.3, c * 5.0 + 0.6, k, if i % 3 == 0 { Pic::Star } else { Pic::Glow }).light());
            }
            b.glow(at + Vec3::Y * 0.4, r * 1.25, c * 1.1, 0.40 * fade);
            b.lamp(p, r * 1.25 + 1.0, c * 0.9 * fade);
        }
    }
}
/// Curses are the dark mirror of the blessings: crows for doves, cracks for golden rain, foul mist for healing light.
#[allow(clippy::too_many_arguments)]
fn curse(b: &mut Brush, s: &Shot, p: Vec2, r: f32, kind: u8, t: f32, life: f32, seed: i32) {
    let at = b.land(p);
    if !b.view.sees(at, r + 8.0) { return; }
    let f = sat(t / life);
    let px = b.view.wide_px(at);
    let fade = smooth(0.0, 0.10, f) * smooth(1.0, 0.65, f);
    let on = |b: &Brush, q: Vec2, y: f32| vec3(q.x, b.g.surface(q) + y, q.y);
    let spot = |i: i32, n: i32| { let a = i as f32 * 2.399 + seed as f32; p + vec2(a.cos(), a.sin()) * r * 0.95 * ((i as f32 + 0.5) / n as f32).sqrt() };
    let folk: Vec<Vec2> = if kind == 1 || kind == 3 { Vec::new() } else { s.frame.people.iter().map(|q| q.prev.lerp(q.pos, s.alpha)).filter(|q| q.distance(p) < r).take(90).collect() };
    match kind {
        // Crows gather over the roofs, and sparks fly between neighbours.
        0 => {
            for i in 0..(12.0 + r * 0.8).min(30.0) as i32 {
                let (a, e) = (i as f32 * 2.399 + seed as f32, h(seed, i, 711));
                let way = if i % 5 == 0 { -1.0 } else { 1.0 };
                // They come from outside, wheel lower and lower and are gone over the edge again.
                let path = |t: f32| {
                    let (come, go) = (smooth(0.0, 0.42, t / life), smooth(0.72, 1.0, t / life));
                    let d = lerp(r * 1.25 + 7.0, (0.18 + 0.52 * e) * r.min(13.0) + 0.8, come) + go * go * (r + 9.0);
                    let w = a + way * t * (1.1 + 0.5 * e);
                    at + vec3(w.cos() * d, lerp(8.0, 2.3 + 1.7 * e, come) + go * 6.0 + 0.2 * (t * 1.7 + e * 9.0).sin(), w.sin() * d)
                };
                let (q, next) = (path(t), path(t + 0.08));
                let beat = (t * 11.0 + e * 20.0).sin() * smooth(-0.5, 0.3, (t * 1.3 + e * 9.0).sin());
                let (span, k) = (0.66f32.max(4.2 / px), smooth(0.0, 0.10, f) * smooth(1.0, 0.90, f));
                let sun = s.env.sun;
                let o = vec2(q.x, q.z) - vec2(sun.x, sun.z) / sun.y.max(0.2) * (q.y - b.g.surface(vec2(q.x, q.z))).max(0.0);
                if b.g.map.inside(o) { b.put(Sprite::new(on(b, o, 0.05), span * 0.42, Vec3::ZERO, 0.30 * k * (1.0 - s.env.night), Pic::Shadow).laid(b.g)); }
                b.bird(q, vec2(next.x - q.x, next.z - q.z).normalize_or(Vec2::X), beat, span, vec3(0.035, 0.032, 0.042) * (0.5 + 0.5 * b.amb), k);
            }
            // Covering the ground, not only adding light to it: on a bright square red would turn white.
            let red = vec3(1.9, 0.10, 0.05);
            let mut n = 0;
            // The flashes jump about: a new set of quarrels every eighth of a second.
            let beat = (t * 8.0) as i32;
            for i in 0..folk.len() { for j in i + 1..folk.len() {
                if n >= 14 || folk[i].distance_squared(folk[j]) > 5.0 || h(seed + beat, i as i32, 712 + j as u32) > 0.10 { continue; }
                n += 1;
                let (from, to) = (on(b, folk[i], 0.62), on(b, folk[j], 0.62));
                let mut last = from;
                for m in 1..=4 {
                    let u = m as f32 / 4.0;
                    let off = if m == 4 { Vec3::ZERO } else { vec3(h(beat, i as i32 + m, 713) - 0.5, h(beat, j as i32 + m, 714) * 0.8, h(beat, i as i32 - m, 715) - 0.5) * 0.45 };
                    let next = from.lerp(to, u) + off;
                    b.link(last, next, 0.045, red, 0.95 * fade, false);
                    b.link(last, next, 0.12, red * 0.6, 0.35 * fade, true);
                    last = next;
                }
            } }
            for (i, q) in folk.iter().enumerate() {
                let e = h(seed, i as i32, 716);
                let u = (t * (0.8 + 0.5 * e) + e * 7.0).fract();
                b.put(Sprite::new(on(b, *q, 0.66 + 0.45 * u), 0.085f32.max(1.7 / px), red, fade * smooth(0.0, 0.15, u) * (1.0 - u * u), Pic::Glow));
            }
            b.dim(p, r * 1.25, 0.52 * fade);
        }
        // The ground dries out and splits, and what was alive blows away as dust.
        1 => {
            let dark = vec3(0.045, 0.030, 0.018) * (0.4 + 0.6 * b.amb);
            let k = smooth(1.0, 0.55, f);
            let grown = sat(t / 1.1) * 7.0;
            for i in 0..8 {
                let mut a = (i as f32 + 0.7 * h(seed, i, 721)) / 8.0 * TAU;
                let mut q = p + vec2(a.cos(), a.sin()) * 0.15;
                for m in 0..7 {
                    let u = sat(grown - m as f32);
                    if u <= 0.0 { break; }
                    a += (h(seed, i * 9 + m, 722) - 0.5) * 1.5;
                    let next = q + vec2(a.cos(), a.sin()) * r * 0.15 * (0.7 + 0.6 * h(seed, i * 9 + m, 723));
                    if !b.g.map.inside(next) || b.wet(next) { break; }
                    let w = (0.17 * (1.0 - m as f32 / 9.0) * (0.6 + 0.1 * r.min(6.0))).max(1.3 / px);
                    let (from, to) = (on(b, q, 0.06), on(b, q.lerp(next, u), 0.06));
                    let lip = vec3(s.env.sun.x, 0.0, s.env.sun.z).normalize_or(Vec3::X) * -w * 0.9;
                    b.seam(from + lip, to + lip, w, vec3(0.74, 0.60, 0.42) * b.amb, 0.60 * k);
                    b.seam(from, to, w, dark, 0.95 * k);
                    // A shorter one leaves to the side.
                    if h(seed, i * 9 + m, 724) < 0.55 { let c = a + if h(seed, i * 9 + m, 725) < 0.5 { 0.9 } else { -0.9 }; let side = next + vec2(c.cos(), c.sin()) * r * 0.11 * u; if b.g.map.inside(side) && !b.wet(side) { b.seam(on(b, next, 0.06), on(b, side, 0.06), w * 0.7, dark, 0.90 * k * u); } }
                    if m % 2 == 0 { let g = sat((t - m as f32 * 0.16) / 2.2); if g > 0.0 && g < 1.0 { b.puff(on(b, q, 0.15 + 1.7 * g) + vec3(b.wind.x, 0.0, b.wind.y) * g, 0.28 + 0.75 * g, vec3(0.62, 0.49, 0.32), 0.42 * smooth(0.0, 0.15, g) * (1.0 - g), i * 7 + m, g); } }
                    q = next;
                }
            }
            let n = (14.0 + r * 5.0).min(64.0) as i32;
            for i in 0..n {
                let e = h(seed, i, 726);
                let u = sat((t - 1.0 * e) / 1.9);
                let q = spot(i, n) + b.wind * u * 1.6 + vec2((t * 3.0 + e * 20.0).sin(), (t * 2.6 + e * 30.0).cos()) * 0.2 * u;
                if u <= 0.0 || u >= 1.0 || !b.g.map.inside(q) { continue; }
                b.put(Sprite::new(on(b, q, 0.05 + 1.4 * u), 0.065f32.max(1.0 / px), vec3(0.60, 0.44, 0.16).lerp(vec3(0.34, 0.24, 0.12), h(seed, i, 727)) * b.amb, 0.95 * smooth(0.0, 0.1, u) * smooth(1.0, 0.6, u), Pic::Leaf).spin(t * 6.0 + e * 9.0));
            }
        }
        // Water leaves the land: drops rise where rain should fall, and the heat runs outwards over the grass.
        3 => {
            let n = (70.0 + r * 15.0).min(420.0) as i32;
            for i in 0..n {
                let e = h(seed, i, 741);
                let u = (t - 2.8 * e) / (1.2 + 0.8 * h(seed, i, 742));
                if u <= 0.0 || u >= 1.0 { continue; }
                let q = spot(i * 7 % n, n);
                if !b.g.map.inside(q) { continue; }
                let foot = on(b, q, 0.08 + (0.45 * u + 0.55 * u * u) * 10.0);
                if !b.view.sees(foot, 1.5) { continue; }
                let k = smooth(0.0, 0.10, u) * smooth(1.0, 0.60, u);
                let wide = (0.050 + 0.03 * e).max(1.7 / px);
                b.streak(foot, foot + Vec3::Y * (0.35 + 1.5 * u), wide, vec3(0.62, 0.86, 1.0) * (0.40 + 0.85 * b.amb), 0.95 * k, false);
                if u < 0.45 { b.puff(on(b, q, 0.10 + 1.6 * u), 0.30 + 1.3 * u, vec3(0.93, 0.95, 0.95) * (0.3 + 0.7 * b.amb), 0.50 * smooth(0.0, 0.08, u) * smooth(0.45, 0.12, u), i, u); }
            }
            // The front of the heat: a thin glowing edge that pushes dust before it.
            let g = 1.0 - (1.0 - sat(t / 2.7)).powi(2);
            if g > 0.02 && g < 1.0 {
                let k = smooth(1.0, 0.72, g);
                b.ring(p, r * g, 0.24f32.max(2.0 / px), 0.07, vec3(2.4, 1.15, 0.30), 0.50 * k, true);
                let m = (r * g * 3.0).clamp(12.0, 90.0) as i32;
                for i in 0..m {
                    let a = (i as f32 + h(seed, i, 743)) / m as f32 * TAU;
                    let q = p + vec2(a.cos(), a.sin()) * r * (g - 0.06 * h(seed, i, 744));
                    if b.g.map.inside(q) && !b.wet(q) { b.puff(on(b, q, 0.22), 0.45 + 0.045 * r, vec3(0.93, 0.72, 0.42) * (0.3 + 0.7 * b.amb), 0.34 * k, i, t * (h(seed, i, 745) - 0.5)); }
                }
            }
            b.lamp(p, r * 1.2, vec3(1.3, 0.72, 0.22) * fade);
        }
        // A foul mist creeps between the houses, low over the ground, and flies come with it.
        _ => {
            let n = (26.0 + r * 3.4).min(90.0) as i32;
            let spread = 1.0 - (-t * 0.85).exp();
            for i in 0..n {
                let (a, e) = (i as f32 * 2.399 + seed as f32, h(seed, i, 731));
                let d = r * 0.95 * ((i as f32 + 0.5) / n as f32).sqrt() * spread;
                let w = a + 0.22 * (t * 0.6 + e * 9.0).sin();
                let q = p + vec2(w.cos(), w.sin()) * d;
                if !b.g.map.inside(q) { continue; }
                let size = (0.55 + 0.55 * e) * (0.6 + 0.07 * r.min(12.0)) * (0.6 + 0.4 * spread);
                b.puff(on(b, q, 0.10 + 0.22 * e), size, vec3(0.44, 0.52, 0.12).lerp(vec3(0.24, 0.34, 0.08), h(seed, i, 732)), 0.40 * fade, i, t * (e - 0.5) * 0.5);
            }
            for i in 0..(5.0 + r * 0.6).min(16.0) as i32 {
                let e = h(seed, i, 733);
                let home = if folk.is_empty() { spot(i, 16) } else { folk[(e * folk.len() as f32) as usize % folk.len()] };
                if !b.g.map.inside(home) { continue; }
                let mid = on(b, home, 0.75);
                for m in 0..11 {
                    let (x, y, z) = (h(seed + i, m, 734), h(seed + i, m, 735), h(seed + i, m, 736));
                    let q = mid + vec3((t * (5.0 + 4.0 * x) + 9.0 * y).sin(), 0.7 * (t * (6.0 + 3.0 * z) + 9.0 * x).sin(), (t * (4.6 + 4.0 * y) + 9.0 * z).cos()) * (0.22 + 0.25 * z);
                    b.put(Sprite::new(q, 0.022f32.max(0.85 / px), Vec3::splat(0.02), 0.90 * fade, Pic::Glow));
                }
            }
            for (i, q) in folk.iter().enumerate() {
                let e = h(seed, i as i32, 737);
                let u = (t * 0.45 + e).fract();
                b.puff(on(b, *q, 0.45 + 0.9 * u), 0.10 + 0.20 * u, vec3(0.50, 0.62, 0.14), 0.60 * fade * smooth(0.0, 0.2, u) * (1.0 - u), i as i32, u);
            }
            b.dim(p, r * 1.2, 0.30 * fade);
        }
    }
}
fn event(b: &mut Brush, s: &Shot, l: &Live, t: f32) {
    let f = sat(t / l.life);
    let seed = l.seed;
    let near = |b: &Brush, p: Vec2, px: f32| { let at = b.land(p); (b.view.sees(at, 3.0) && b.view.wide_px(at) > px).then_some(at) };
    match l.what {
        Event::Hit(p) => if let Some(at) = near(b, p, 13.0) {
            let q = at + vec3(h(seed, 0, 671) - 0.5, 0.75, h(seed, 1, 672) - 0.5) * 0.4;
            b.put(Sprite::new(q, 0.05 + 0.16 * f, vec3(4.5, 3.6, 2.2), 0.8 * (1.0 - f), Pic::Star).spin(seed as f32).light());
        },
        Event::Arrow(p, q) => if near(b, p, 8.0).is_some() {
            let (a, c) = (b.land(p) + Vec3::Y * 0.4, b.land(q) + Vec3::Y * 0.3);
            let arc = a.distance(c) * 0.16;
            let at = |f: f32| a.lerp(c, f) + Vec3::Y * arc * 4.0 * f * (1.0 - f);
            let u = (t / 0.42).min(1.0);
            b.streak(at((u - 0.13).max(0.0)), at(u), 0.014, vec3(0.20, 0.15, 0.10) * b.amb, 0.95, false);
        },
        Event::Shot(p, q) => if let Some(at) = near(b, p, 8.0) {
            let d = (q - p).normalize_or(Vec2::X);
            let m = at + vec3(d.x * 0.35, 0.42, d.y * 0.35);
            if t < 0.09 { b.put(Sprite::new(m, 0.16, vec3(9.0, 6.0, 2.4), 1.0, Pic::Star).spin(seed as f32).light()); b.streak(m, b.land(q) + Vec3::Y * 0.35, 0.010, vec3(4.0, 3.2, 1.8), 0.5, true); }
            for i in 0..2 { b.puff(m + vec3(d.x, 0.35, d.y) * (0.12 + 0.35 * f + 0.1 * i as f32), 0.07 + 0.24 * f, Vec3::splat(0.84), 0.55 * (1.0 - f), seed + i, f); }
        },
        Event::Cannon(p, q) => {
            let (a, c) = (b.land(p), b.land(q));
            if !b.view.sees(a.lerp(c, 0.5), a.distance(c) + 2.0) || b.view.wide_px(a) < 4.0 { return; }
            let d = (q - p).normalize_or(Vec2::X);
            let m = a + vec3(d.x * 0.6, 0.45, d.y * 0.6);
            if t < 0.12 { b.glow(m, 0.7, vec3(7.0, 4.4, 1.6), 1.0); }
            if t < 1.6 { for i in 0..5 { let g = t / 1.6; b.puff(m + vec3(d.x, 0.25, d.y) * (0.15 + 0.7 * g * (i as f32 * 0.35 + 0.3)), 0.14 + 0.5 * g, Vec3::splat(0.80), 0.62 * (1.0 - g), seed + i, g); } }
            let u = t / 0.6;
            let at = |f: f32| m.lerp(c, f) + Vec3::Y * p.distance(q) * 0.5 * f * (1.0 - f);
            if u < 1.0 { b.streak(at((u - 0.06).max(0.0)), at(u), 0.05, vec3(0.10, 0.09, 0.09), 0.95, false); }
            else { let t = t - 0.6; b.fireball(c + Vec3::Y * 0.1, 0.45, t, 1.7, 5, seed); b.debris(c, 0.7, t, 6, seed); }
        }
        Event::Shell(p, q, high) => {
            /// Seconds until it strikes, as long as in the simulation at its own pace.
            const DROP: f32 = 0.5;
            let c = b.land(q);
            let from = vec3(p.x, high - KEEL + 0.1, p.y);
            if !b.view.sees(from.lerp(c, 0.5), from.distance(c) * 0.5 + 2.5) || b.view.wide_px(c) < 3.0 { return; }
            if t < DROP {
                // It goes on ahead and falls faster and faster.
                let at = |f: f32| vec3(lerp(from.x, c.x, f), lerp(from.y, c.y, f * f), lerp(from.z, c.z, f));
                b.streak(at((t / DROP - 0.10).max(0.0)), at(t / DROP), 0.075, vec3(0.05, 0.05, 0.06), 0.95, false);
                return;
            }
            let t = t - DROP;
            if t < 0.16 { b.put(Sprite::new(c + Vec3::Y * 0.3, 2.2 * (1.0 - t * 2.5), vec3(9.0, 6.5, 3.2), 1.0 - t / 0.16, Pic::Glow).light()); b.glint(c + Vec3::Y * 0.4, 7.0, vec3(3.4, 2.2, 1.0) * (1.0 - t / 0.16)); }
            if b.wet(q) { b.fountain(c, 0.55, t, 1.7, seed); return; }
            b.fireball(c + Vec3::Y * 0.15, 0.70, t, 1.8, 8, seed);
            b.debris(c, 0.95, t, 9, seed);
            b.sparks(c + Vec3::Y * 0.2, 1.6, t, 0.9, 10, seed, vec3(6.0, 3.0, 0.9));
            b.dust(q, 0.6 + 1.5 * (t / 1.9).sqrt(), 0.35 + 0.5 * t, vec3(0.50, 0.44, 0.37), 0.42 * (1.0 - t / 1.9).max(0.0), 9, seed, 0.1);
        }
        Event::Built(p, r) => if near(b, p, 7.0).is_some() {
            b.dust(p, r * (0.7 + 0.7 * f), 0.22 + 0.40 * f, vec3(0.74, 0.66, 0.54), 0.42 * (1.0 - f), 9, seed, 0.0);
            for i in 0..7 { let a = h(seed, i, 681) * TAU; let q = b.land(p + vec2(a.cos(), a.sin()) * r * 0.9) + Vec3::Y * (0.4 + 1.6 * f); b.put(Sprite::new(q, 0.07, vec3(4.0, 3.0, 1.3), 0.8 * smooth(0.0, 0.2, f) * (1.0 - f), Pic::Star).light()); }
        },
        // Hammers on iron, and gravel that is shovelled between the sleepers.
        Event::Rail(p) => if let Some(at) = near(b, p, 10.0) {
            b.puff(at + Vec3::Y * 0.12, 0.22 + 0.42 * f, vec3(0.70, 0.64, 0.55), 0.36 * (1.0 - f), seed, f);
            b.sparks(at + Vec3::Y * 0.10, 0.45, t, 0.4, 5, seed, vec3(6.0, 4.2, 1.8));
        },
        Event::Fell(p, kind) => if let Some(at) = near(b, p, 10.0) {
            let leaf = match Tree::from_u8(kind) { Tree::Pine => vec3(0.12, 0.20, 0.10), Tree::Dead => vec3(0.30, 0.24, 0.18), _ => vec3(0.24, 0.32, 0.10) };
            for i in 0..6 { let a = h(seed, i, 682) * TAU; let q = at + vec3(a.cos() * (0.2 + 0.7 * f), 1.1 * (1.0 - f) + 0.08, a.sin() * (0.2 + 0.7 * f)); b.put(Sprite::new(q, 0.055, leaf * b.amb, 1.0 - f, Pic::Leaf).spin(t * 6.0 + i as f32)); }
            b.puff(at + Vec3::Y * 0.2, 0.25 + 0.5 * f, vec3(0.62, 0.55, 0.45), 0.35 * (1.0 - f), seed, f);
        },
        Event::Splash(p, r) => if let Some(at) = near(b, p, 9.0 / r.max(0.2)) {
            for i in 0..2 { let g = sat(f * 1.25 - 0.22 * i as f32); b.put(Sprite::new(at + Vec3::Y * 0.04, r * (0.25 + 1.1 * g), vec3(0.88, 0.94, 0.97) * b.amb, 0.75 * (1.0 - g), Pic::Splash).flat().spin(seed as f32 + i as f32)); }
            for i in 0..6 { let a = h(seed, i, 683) * TAU; let q = at + vec3(a.cos() * r * f, r * 3.2 * f * (1.0 - f), a.sin() * r * f); b.puff(q, r * 0.16, vec3(0.88, 0.94, 0.98), 0.8 * (1.0 - f), i, 0.0); }
        },
        Event::Lightning(p) => {
            let at = b.land(p);
            let k = (1.0 - f).powf(1.2) * if (t * 22.0) as i32 % 3 == 1 { 0.45 } else { 1.0 };
            bolt(b, at + vec3((h(seed, 0, 684) - 0.5) * 7.0, 16.0, (h(seed, 1, 685) - 0.5) * 7.0), at, seed, k);
            // It flickers. A woven picture could not keep up with a veil of light, so there it is laid over everything like the rest.
            if b.glints.is_some() {
                b.glint(at + Vec3::Y * 0.6, 4.2, vec3(3.6, 4.4, 7.4) * k);
                b.glint(at + Vec3::Y * 15.0, 9.0, vec3(1.8, 2.2, 3.8) * k);
            } else {
                b.glow(at + Vec3::Y * 0.3, 3.6, vec3(3.0, 3.6, 6.0), 0.8 * k);
                b.glow(at + Vec3::Y * 16.0, 7.0, vec3(1.6, 2.0, 3.6), 0.55 * k);
            }
            b.sparks(at + Vec3::Y * 0.1, 1.6, t, 0.55, 12, seed, vec3(7.0, 6.0, 4.0));
            b.glint(at, 15.0, vec3(1.6, 2.0, 3.4) * k);
        }
        Event::Ignite(p) => if let Some(at) = near(b, p, 9.0) { flames(b, at, 0.35 * (1.0 - f), 1.0 - f, 1, seed, 0.3); },
        Event::Steam(p) => if let Some(at) = near(b, p, 5.0) { for i in 0..3 { let e = h(seed, i, 686); b.puff(at + vec3((e - 0.5) * 0.8 + b.wind.x * t, 0.2 + (1.2 + e) * f * 1.8, b.wind.y * t), 0.25 + 0.75 * f, vec3(0.92, 0.95, 0.98), 0.50 * smooth(0.0, 0.1, f) * (1.0 - f), seed + i, f); } },
        Event::Crash(p, r) => if let Some(at) = near(b, p, 4.0) {
            for i in 0..5 { let a = h(seed, i, 687) * TAU; let d = r * (0.25 + 0.95 * f.sqrt()); let e = h(seed, i, 688); b.puff(at + vec3(a.cos() * d, 0.25 * r + r * (0.5 + 0.7 * e) * f, a.sin() * d), r * (0.35 + 0.65 * f), vec3(0.62, 0.55, 0.46), 0.55 * (1.0 - f), seed + i, f * (e - 0.5)); }
            if r > 0.45 && t < 1.5 { b.debris(at, r * 0.9, t * 1.3, 5, seed); }
        },
        Event::Impact(p, r) => {
            let at = b.land(p);
            // What is left of the tail in the sky.
            if t < 3.5 { let k = smooth(3.5, 0.3, t); for i in 0..18 { let g = i as f32 / 18.0; b.puff(at + FALL * (2.0 + g * 26.0) + vec3(b.wind.x, 0.0, b.wind.y) * t * 0.5, r * (0.45 + 0.6 * g) * (1.0 + t * 0.22), Vec3::splat(0.40), 0.42 * k * (1.0 - g), i, t * 0.1); } }
            if t < 0.5 { b.put(Sprite::new(at + Vec3::Y * r * 0.4, r * 5.0 * (1.0 - t * 1.4), vec3(12.0, 10.0, 8.0), (1.0 - t / 0.5).powi(2), Pic::Glow).light()); }
            if b.wet(p) { b.fireball(at + Vec3::Y * 0.2, r * 0.60, t, 1.3, 9, seed); b.fountain(at, r, t, l.life, seed); return; }
            b.fireball(at + Vec3::Y * 0.2, r * 0.95, t, 4.2, 14, seed);
            b.debris(at, r * 1.15, t, 30, seed);
            b.sparks(at + Vec3::Y * 0.4, r * 1.6, t, 1.4, 30, seed, vec3(8.0, 4.4, 1.2));
            // A crown of earth, then a slow column of dust.
            let crown = smooth(3.2, 0.7, t);
            if crown > 0.0 { let d = r * (0.6 + 1.3 * (1.0 - (-t * 2.6).exp())); let up = r * 1.7 * t.min(1.6) * (1.0 - t.min(1.6) * 0.31); for i in 0..16 { let a = i as f32 / 16.0 * TAU; b.puff(at + vec3(a.cos() * d, up * (0.7 + 0.5 * h(seed, i, 691)), a.sin() * d), r * (0.28 + 0.16 * t.min(2.0)), vec3(0.34, 0.27, 0.21), 0.82 * crown, i, t * 0.4); } }
            let k = smooth(0.4, 1.8, t) * smooth(l.life, l.life * 0.45, t);
            if k > 0.0 { b.plume(at, [r * 0.50, r * 0.95], r * 2.6, (t, 0.5), vec3(0.44, 0.40, 0.36), 0.90 * k, 30, seed); }
        }
        Event::Flash(p, r) => {
            let at = b.land(p);
            let q = r * 0.30;
            if t < 0.35 { b.put(Sprite::new(at + Vec3::Y * q * 0.5, q * 5.5 * (1.0 - t), vec3(12.0, 10.0, 7.0), (1.0 - t / 0.35).powi(2), Pic::Glow).light()); }
            if b.wet(p) { b.fireball(at + Vec3::Y * 0.1, q * 0.65, t, 1.1, 8, seed); b.fountain(at, q, t, l.life, seed); return; }
            b.fireball(at + Vec3::Y * 0.1, q, t, 3.4, 13, seed);
            b.debris(at, q * 1.1, t, 20, seed);
            b.sparks(at + Vec3::Y * 0.3, q * 2.0, t, 1.0, 24, seed, vec3(8.0, 4.0, 1.0));
            let k = smooth(0.3, 1.4, t) * smooth(l.life, l.life * 0.4, t);
            if k > 0.0 { b.plume(at, [q * 0.50, q * 1.00], q * 3.8, (t, 0.6), vec3(0.30, 0.285, 0.275), 0.92 * k, 24, seed); }
        }
        // The gas goes up at once and rises as a ball of fire, the hull smokes on.
        Event::Burst(p, r) => {
            let at = b.land(p);
            if t < 0.4 { b.put(Sprite::new(at + Vec3::Y * r * 0.5, r * 2.8 * (1.0 - t), vec3(10.0, 6.8, 3.6), (1.0 - t / 0.4).powi(2), Pic::Glow).light()); }
            b.fireball(at + Vec3::Y * (0.5 + 1.1 * t.min(2.6)), r * 0.62, t, 2.8, 12, seed);
            b.sparks(at + Vec3::Y * 0.5, r * 1.3, t, 1.2, 20, seed, vec3(8.0, 4.4, 1.2));
            b.debris(at, r * 0.8, t, 12, seed);
            let k = smooth(0.3, 1.4, t) * smooth(l.life, l.life * 0.45, t);
            if k > 0.0 { b.plume(at, [r * 0.24, r * 0.62], r * 3.2, (t, 0.8), vec3(0.11, 0.10, 0.10), 0.88 * k, 20, seed); }
        }
        Event::Atom(p, r) => mushroom(b, p, r, t, l.life, seed),
        Event::Bless(p, r, kind) => bless(b, s, p, r, kind, t, l.life, seed),
        Event::Curse(p, r, kind) => curse(b, s, p, r, kind, t, l.life, seed),
        Event::Birth(p) => if let Some(at) = near(b, p, 14.0) { for i in 0..5 { let e = h(seed, i, 721); let q = at + vec3((e - 0.5) * 0.7, 0.4 + 1.2 * f + 0.2 * e, (h(seed, i, 722) - 0.5) * 0.7); b.put(Sprite::new(q, 0.045 + 0.03 * e, vec3(3.4, 2.7, 1.6), 0.9 * smooth(0.0, 0.2, f) * (1.0 - f), Pic::Glow).light()); } },
        Event::Death(p) => if let Some(at) = near(b, p, 13.0) { for i in 0..3 { let e = h(seed, i, 723); b.puff(at + vec3((e - 0.5) * 0.25, 0.25 + 1.3 * f, (t * 2.0 + e * 9.0).sin() * 0.08), 0.10 + 0.20 * f, vec3(0.88, 0.90, 0.98), 0.42 * smooth(0.0, 0.15, f) * (1.0 - f), seed + i, f); } },
        Event::Cheer(p) => if let Some(at) = near(b, p, 7.0) {
            for i in 0..22 { let a = h(seed, i, 724) * TAU; let e = h(seed, i, 725); let v = vec3(a.cos() * (0.5 + e), 2.6 + 1.6 * e, a.sin() * (0.5 + e)); let u = t * 0.9; let q = at + vec3(0.0, 0.5, 0.0) + v * u - Vec3::Y * 1.7 * u * u; let k = hue(((seed + i) % 24) as u8); let c = vec3(k[0] as f32, k[1] as f32, k[2] as f32) / 255.0; b.put(Sprite::new(q, 0.045f32.max(1.0 / b.view.wide_px(q)), c * c * b.amb, 1.0 - f * f, Pic::Leaf).spin(t * 8.0 + i as f32)); }
        },
        Event::LavaBomb(p, q) => {
            let (a, c) = (b.land(p) + Vec3::Y * 0.4, b.land(q));
            let fly = 1.5;
            let at = |f: f32| a.lerp(c, f) + Vec3::Y * (4.0 + a.distance(c) * 0.45) * 4.0 * f * (1.0 - f) * 0.5;
            if t < fly {
                let u = t / fly;
                let m = at(u);
                for i in 0..9 { let g = u - i as f32 * 0.035; if g < 0.0 { break; } b.hot(at(g), 0.16 + 0.055 * i as f32, Vec3::splat(0.14), blaze(0.7 - i as f32 * 0.09), 0.75 * (1.0 - i as f32 / 9.0), i, t); }
                b.glow(m, 0.9, vec3(5.0, 1.8, 0.3), 0.9);
                b.put(Sprite::new(m, 0.24, vec3(10.0, 5.0, 1.4), 1.0, Pic::Glow).light());
            } else { let t = t - fly; b.fireball(c + Vec3::Y * 0.05, 0.55, t, 1.4, 6, seed); b.sparks(c + Vec3::Y * 0.1, 1.5, t, 0.9, 12, seed, vec3(8.0, 3.0, 0.5)); b.debris(c, 0.6, t, 5, seed); }
        }
        Event::Tremor(p, k) => {
            let r = 14.0 + 24.0 * k.min(1.0);
            for i in 0..(3.0 + 8.0 * k) as i32 { let a = h(seed, i, 731) * TAU; let q = p + vec2(a.cos(), a.sin()) * r * h(seed, i, 732).sqrt() * 0.8; if !b.g.map.inside(q) || b.wet(q) { continue; } let at = b.land(q); if !b.view.sees(at, 2.0) { continue; } b.puff(at + Vec3::Y * (0.2 + 0.7 * f), 0.4 + 0.9 * f, vec3(0.62, 0.55, 0.45), 0.34 * (1.0 - f), seed + i, f); }
        }
        Event::Coin(p) => if let Some(at) = near(b, p, 17.0) { b.put(Sprite::new(at + Vec3::Y * (0.7 + 0.5 * f), 0.10 * (1.0 - f) + 0.02, vec3(6.0, 4.4, 1.4), 1.0 - f, Pic::Star).spin(t * 3.0).light()); },
        Event::Wed(p) => if let Some(at) = near(b, p, 13.0) { for i in 0..14 { let a = h(seed, i, 741) * TAU; let e = h(seed, i, 742); let q = at + vec3(a.cos() * 0.6 * e, 1.4 * (1.0 - f) + 0.2 * e, a.sin() * 0.6 * e) + vec3((t * 3.0 + i as f32).sin(), 0.0, (t * 2.6 + i as f32).cos()) * 0.08; let c = if i % 2 == 0 { vec3(0.95, 0.62, 0.68) } else { vec3(0.96, 0.92, 0.86) }; b.put(Sprite::new(q, 0.045, c * b.amb, 1.0 - f * f, Pic::Leaf).spin(t * 4.0 + i as f32)); } },
        Event::Epoch(p, _) => {
            let at = b.land(p);
            if !b.view.sees(at, 16.0) { return; }
            let px = b.view.wide_px(at);
            let k = smooth(0.0, 0.08, f) * smooth(1.0, 0.4, f);
            let c = vec3(1.0, 0.82, 0.45);
            for i in 0..3 { let g = sat(f * 1.6 - 0.2 * i as f32); if g > 0.0 && g < 1.0 { b.ring(p, 1.0 + 11.0 * g, 0.05 + 0.7 / px, 0.15, c * 3.2, 0.9 * (1.0 - g), true); } }
            let w = 0.22 * (1.0 - 0.5 * f);
            b.put(Sprite::new(at + Vec3::Y * 9.0, w, c * 2.6, 0.40 * k, Pic::Spark).along(Vec3::Y, 9.5 / w).light());
            for i in 0..40 { let e = h(seed, i, 751); let a = i as f32 * 2.399 + t * 0.7; let g = sat(f * 1.3 - 0.3 * e); if g <= 0.0 || g >= 1.0 { continue; } let q = at + vec3(a.cos() * (0.6 + 3.4 * e), 0.3 + 7.5 * g, a.sin() * (0.6 + 3.4 * e)); let sz = 0.07f32.max(1.6 / b.view.wide_px(q)); b.put(Sprite::new(q, sz, c * 5.0, 1.0 - g, Pic::Star).spin(e * 6.0).light()); }
            b.lamp(p, 9.0, c * 1.1 * k);
        }
        Event::Whirl(_) => {}
    }
    let _ = s;
}
/// The cloud everybody remembers: a boiling cap on a stem, dust running out along the ground, a ring of vapour.
fn mushroom(b: &mut Brush, p: Vec2, r: f32, t: f32, life: f32, seed: i32) {
    let foot = b.land(p);
    let s = r * 0.40;
    let k = smooth(life, life * 0.55, t);
    if t < 1.6 {
        b.put(Sprite::new(foot + Vec3::Y * s * 0.5, s * (3.0 + 5.0 * t), vec3(12.0, 11.0, 9.5), (1.0 - t / 1.6).powf(1.5), Pic::Glow).light());
    }
    let glow = (-t * 0.26).exp();
    b.lamp(p, r * 2.0, vec3(5.0, 3.6, 2.0) * (-t * 0.9).exp() + vec3(1.0, 0.42, 0.12) * glow);
    // Seen from above, only a tall stem makes the shape readable.
    let rise = s * 3.0 * (1.0 - (-t * 0.27).exp()) + t * 0.08;
    let cap = s * (0.24 + 0.74 * (1.0 - (-t * 0.42).exp())) + t * 0.05;
    let lean = b.wind * (t - 6.0).max(0.0) * 0.55;
    let mid = foot + vec3(lean.x, rise, lean.y);
    let roll = 4.2 * (1.0 - (-t * 0.26).exp());
    // Glowing smoke is dark smoke with fire showing through; it pales as it cools.
    let body = vec3(0.50, 0.43, 0.36) * (1.0 - 0.85 * glow.sqrt());
    let n = 24;
    for i in 0..n {
        let g = (i as f32 + 0.5) / n as f32;
        let w = s * (0.12 + 0.20 * (1.0 - g).powi(4) + 0.05 * g * g);
        let a = i as f32 * 2.399 + t * 0.5;
        let e = h(seed, i, 761);
        let q = foot + vec3(a.cos() * w * 0.5 + lean.x * g * g, rise * g, a.sin() * w * 0.5 + lean.y * g * g);
        b.hot(q, w * 1.35, body * (0.70 + 0.25 * e), blaze(glow * (0.25 + 0.5 * g) * (0.7 + 0.5 * e)) * 0.7, 0.90 * k, i, a * 0.2);
    }
    // Cap: a ring that rolls inside out, with a dome over it.
    let n = 34;
    for i in 0..n {
        let a = i as f32 * 2.399;
        let e = h(seed, i, 762);
        let turn = e * TAU + roll;
        let (major, minor) = (cap * 0.60, cap * 0.36);
        let q = mid + vec3(a.cos() * (major + minor * turn.cos()), minor * 0.80 * turn.sin(), a.sin() * (major + minor * turn.cos()));
        let top = turn.sin() * 0.5 + 0.5;
        // The fire shows from below and around the stem. A single puff of it on the outside would look like a cloud of its own.
        let inner = 0.5 - 0.5 * turn.cos();
        let heat = (glow * (1.15 - 0.85 * top)).min(1.0) * (0.62 + 0.46 * inner) * (0.82 + 0.34 * h(seed, i, 763));
        b.hot(q, cap * (0.34 + 0.10 * e), body * (0.72 + 0.50 * top), blaze(heat * 0.85), 0.92 * k, i, roll * (e - 0.5));
    }
    for i in 0..13 {
        let a = i as f32 * 2.399 + 1.0;
        let d = cap * 0.52 * ((i as f32 + 0.3) / 13.0).sqrt();
        let e = h(seed, i, 764);
        b.hot(mid + vec3(a.cos() * d, cap * (0.36 - 0.16 * (d / cap)), a.sin() * d), cap * (0.30 + 0.09 * e), body * (1.12 + 0.18 * e), blaze(glow * 0.5 * (0.3 + e)) * 0.8, 0.90 * k, i, roll * 0.4 * (e - 0.5));
    }
    // Dust that runs along the ground.
    let run = r * 0.74 * (1.0 - (-t * 0.55).exp());
    let low = smooth(16.0, 4.0, t) * k;
    if low > 0.0 { b.dust(p, run, s * (0.15 + 0.018 * t), vec3(0.72, 0.63, 0.51), 0.66 * low, 34, seed, 0.0); b.dust(p, run * 0.62, s * 0.16, vec3(0.60, 0.52, 0.43), 0.58 * low, 20, seed + 5, 0.1); }
    // A ring of vapour slips over the stem.
    let v = smooth(0.8, 1.8, t) * smooth(7.0, 3.0, t);
    if v > 0.0 {
        let rr = cap * (0.62 + 0.20 * t);
        let c = foot + Vec3::Y * rise * 0.74;
        for i in 0..40 { let a = i as f32 / 40.0 * TAU; let w = s * 0.13; b.put(Sprite::new(c + vec3(a.cos() * rr, 0.0, a.sin() * rr), w, Vec3::splat(1.3) * b.amb, 0.30 * v, Pic::Mist).along(vec3(-a.sin(), 0.0, a.cos()), (rr * TAU / 40.0 / w).max(1.0))); }
    }
    b.glow(mid, cap * 2.3, vec3(3.4, 1.5, 0.4), 0.55 * glow);
}

// ---- small life ---------------------------------------------------------------------------------------------

/// Birds, falling leaves and fireflies: nothing that matters, everything that makes the model breathe.
fn ambient(b: &mut Brush, s: &Shot) {
    let size = vec2(s.ground.map.w as f32, s.ground.map.h as f32);
    let day = 1.0 - smooth(0.15, 0.6, s.env.night);
    let n = (size.x * size.y / 13_000.0) as i32;
    if day > 0.05 { for i in 0..n.min(30) {
        // Every flock wanders around its own patch of land.
        let home = vec2(h(i, 1, 801), h(i, 2, 802)) * size * 0.9 + size * 0.05;
        let (w1, w2) = (0.055 + 0.04 * h(i, 3, 803), 0.047 + 0.04 * h(i, 4, 804));
        let range = 16.0 + 22.0 * h(i, 5, 805);
        let path = |t: f32| home + vec2((t * w1 + i as f32).sin(), (t * w2 + i as f32 * 2.0).cos()) * range;
        let p = path(b.t);
        if !b.g.map.inside(p) { continue; }
        let y = b.g.surface(p).max(0.0) + 5.5 + 3.0 * h(i, 6, 806);
        let at = vec3(p.x, y, p.y);
        if !b.view.sees(at, 5.0) { continue; }
        let px = b.view.wide_px(at);
        if px < 7.0 { continue; }
        let k = smooth(7.0, 11.0, px) * day;
        let d = (path(b.t + 0.2) - p).normalize_or(Vec2::X);
        let side = vec2(-d.y, d.x);
        let sea = b.wet(p);
        let tone = if sea { vec3(0.92, 0.93, 0.95) } else { vec3(0.10, 0.09, 0.09) } * b.amb;
        let flock = 5 + (h(i, 7, 807) * 7.0) as i32;
        for j in 0..flock {
            let row = (j + 1) / 2;
            let o = -d * row as f32 * 0.62 + side * row as f32 * 0.55 * if j % 2 == 0 { 1.0 } else { -1.0 } + vec2((b.t * 0.9 + j as f32).sin(), (b.t * 0.7 + j as f32 * 2.0).cos()) * 0.13;
            let q = vec3(at.x + o.x, at.y + (b.t * 1.1 + j as f32 * 1.7).sin() * 0.12, at.z + o.y);
            // Beats of the wings with a glide in between.
            let beat = (b.t * 9.0 + j as f32 * 1.3).sin() * smooth(-0.5, 0.3, (b.t * 0.6 + j as f32 * 0.4 + i as f32).sin());
            b.bird(q, d, beat, 0.20, tone, k);
        }
    } }
    let focus = { let v = b.view; let d = if v.fwd.y < -0.02 { v.eye.y.max(1.0) / -v.fwd.y } else { 60.0 }; vec2(v.eye.x + v.fwd.x * d, v.eye.z + v.fwd.z * d) };
    let dist = b.view.eye.distance(b.g.place(focus.clamp(Vec2::ONE, size - 1.0)));
    let close = smooth(62.0, 34.0, dist);
    if close < 0.02 || !b.g.map.inside(focus) { return; }
    let reach = dist * 0.55;
    let fall = s.env.autumn() * close;
    let glow = smooth(0.4, 0.9, s.env.night) * close * smooth(9.0, 15.0, s.frame.warm + s.frame.heat + 10.0);
    // Slots are tied to the land, so that they do not slide along with the camera.
    let step = 1.9;
    let (x0, x1) = (((focus.x - reach) / step).floor() as i32, ((focus.x + reach) / step).ceil() as i32);
    let (y0, y1) = (((focus.y - reach) / step).floor() as i32, ((focus.y + reach) / step).ceil() as i32);
    if fall < 0.03 && glow < 0.03 { return; }
    for y in y0..=y1 { for x in x0..=x1 {
        let p = vec2((x as f32 + h(x, y, 811)) * step, (y as f32 + h(x, y, 812)) * step);
        if !b.g.map.inside(p) { continue; }
        let c = b.g.map.cell(p);
        if fall > 0.03 && matches!(Tree::from_u8(b.g.map.tree[c]), Tree::Oak | Tree::Birch | Tree::Willow) {
            let f = (b.t * 0.22 + h(x, y, 813)).fract();
            let o = vec2((b.t * 1.4 + x as f32).sin() * 0.35, (b.t * 1.1 + y as f32).cos() * 0.35) + b.wind * f * 3.0;
            let q = vec3(p.x + o.x, b.g.surface(p) + 1.5 * (1.0 - f), p.y + o.y);
            let k = h(x, y, 814);
            b.put(Sprite::new(q, 0.045, vec3(0.62, 0.30 + 0.22 * k, 0.07) * b.amb, 0.95 * fall * smooth(0.0, 0.1, f) * smooth(1.0, 0.9, f), Pic::Leaf).spin(b.t * 3.0 + k * 9.0));
        }
        if glow > 0.03 && h(x, y, 815) < 0.45 && b.g.map.grass[c] > 90 && !b.wet(p) {
            let k = h(x, y, 816);
            let o = vec2((b.t * 0.5 + k * 40.0).sin(), (b.t * 0.43 + k * 70.0).cos()) * 0.8;
            let q = p + o;
            let on = smooth(0.2, 0.9, (b.t * (1.1 + k) + k * 50.0).sin());
            let at = vec3(q.x, b.g.surface(q) + 0.35 + 0.3 * (b.t * 0.8 + k * 20.0).sin(), q.y);
            b.put(Sprite::new(at, 0.14, vec3(1.7, 2.4, 0.5), 0.55 * glow * on, Pic::Glow).light());
            b.put(Sprite::new(at, 0.028, vec3(6.0, 7.0, 2.0), glow * on, Pic::Glow).light());
        }
    } }
}
