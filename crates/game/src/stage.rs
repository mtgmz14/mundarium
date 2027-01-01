//! The world as the window sees it: the newest picture from the simulation, the camera and everything drawn between
//! two pictures.
use crate::gfx::{Overlay, cam::*, env::Env, fx::Fx, ground::Ground, scene::*, soft::loom::Grain, whales::{self, Blow, Swimmer}};
use crate::link::{BEAT, Link, Parcel};
use glam::{Vec2, vec2, vec3};
use std::collections::BTreeMap;
use mundarium_sim::chronicle::Entry;
use mundarium_sim::map::*;
use mundarium_sim::model::*;
use mundarium_sim::power::Power;
use mundarium_sim::rail::along;
use mundarium_sim::util::{Id, lerp, smooth};
use mundarium_sim::view::*;
use mundarium_sim::world::WorldCfg;

/// Maps that can be laid over the land.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layer { #[default] None, Realms, Fertility, Warmth, Wet, Ore, Radiation }
impl Layer {
    pub const ALL: [Layer; 7] = [Layer::None, Layer::Realms, Layer::Fertility, Layer::Warmth, Layer::Wet, Layer::Ore, Layer::Radiation];
    /// Colours from the least to the most, for maps that show an amount.
    pub fn scale(self) -> &'static [[f32; 3]] {
        match self {
            Layer::Fertility => &[[120.0, 70.0, 40.0], [200.0, 170.0, 80.0], [70.0, 170.0, 60.0]],
            Layer::Warmth => &[[70.0, 110.0, 220.0], [120.0, 200.0, 220.0], [140.0, 190.0, 90.0], [235.0, 190.0, 70.0], [210.0, 60.0, 40.0]],
            Layer::Wet => &[[205.0, 170.0, 110.0], [130.0, 180.0, 150.0], [30.0, 90.0, 190.0]],
            Layer::Radiation => &[[120.0, 160.0, 40.0], [220.0, 230.0, 40.0], [255.0, 90.0, 30.0]],
            _ => &[],
        }
    }
}
/// Colour of an amount from 0 to 1.
pub fn ramp(v: f32, k: &[[f32; 3]]) -> [u8; 3] {
    let x = v.clamp(0.0, 1.0) * (k.len() - 1) as f32;
    let i = (x as usize).min(k.len() - 2);
    std::array::from_fn(|j| (lerp(k[i][j], k[i + 1][j], x - i as f32)) as u8)
}
pub fn ore_colour(o: Ore) -> [u8; 3] { match o { Ore::None => [24, 22, 22], Ore::Copper => [235, 125, 70], Ore::Iron => [190, 90, 80], Ore::Coal => [150, 150, 165], Ore::Gold => [255, 215, 70], Ore::Star => [130, 220, 255] } }
/// Colour of a state on the map. White banners become ivory and black ones steel, or they would pass for snow and for land that
/// belongs to nobody. Other dark ones get a little lighter.
fn realm_colour(h: u8) -> [u8; 3] {
    let k = hue(h).map(|v| v as f32);
    let light = k[0] * 0.3 + k[1] * 0.59 + k[2] * 0.11;
    let (by, more) = match light { l if l > 190.0 => (0.90, 0.0), l if l < 45.0 => (0.80, 78.0), l if l < 60.0 => (0.90, 22.0), l if l < 80.0 => (1.12, 10.0), _ => (1.0, 0.0) };
    k.map(|v| (v * by + more) as u8)
}
/// Which country a cell belongs to and how far inside it lies: 1 a few cells from any border, a half on the border itself, 0 far
/// outside. Looking at the neighbours up to two cells away rounds off the corners of the cells.
/// Only rows near one of the `moved` ones are looked at.
fn realms(id: &[u8], w: usize, h: usize, moved: &[bool], mut put: impl FnMut(usize, u8, f32)) {
    const NONE: u8 = 255;
    let mut odd = vec![1u8; w];
    for y in (0..h).filter(|&y| moved[y.saturating_sub(2)..(y + 3).min(h)].contains(&true)) {
        // Most cells have nothing but their own country around them, which is seen for many of them at once.
        let row = |dy: i32| { let r = (y as i32 + dy).clamp(0, h as i32 - 1) as usize; &id[r * w..][..w] };
        let (a, b, d) = (row(-2), row(0), row(2));
        for x in 0..w.saturating_sub(4) { let o = b[x + 2]; odd[x + 2] = (a[x] ^ o) | (a[x + 2] ^ o) | (a[x + 4] ^ o) | (b[x] ^ o) | (b[x + 4] ^ o) | (d[x] ^ o) | (d[x + 2] ^ o) | (d[x + 4] ^ o); }
        for (x, &odd) in odd.iter().enumerate() {
            let at = |dx: i32, dy: i32| id[(y as i32 + dy).clamp(0, h as i32 - 1) as usize * w + (x as i32 + dx).clamp(0, w as i32 - 1) as usize];
            let c = y * w + x;
            let own = id[c];
            if odd == 0 { put(c, own, if own == NONE { 0.0 } else { 1.0 }); continue; }
            let mut found: [(u8, u32); 25] = [(NONE, 0); 25];
            let (mut kinds, mut owned) = (0, 0);
            for dy in -2..=2 { for dx in -2..=2 {
                let o = at(dx, dy);
                if o == NONE { continue; }
                owned += 1;
                match found[..kinds].iter_mut().find(|f| f.0 == o) { Some(f) => f.1 += 1, None => { found[kinds] = (o, 1); kinds += 1; } }
            } }
            let any = owned as f32 / 25.0;
            if own == NONE { let most = found[..kinds].iter().max_by_key(|f| f.1).map_or(NONE, |f| f.0); put(c, most, any); continue; }
            // Where countries meet, the border is a line in both colours and no gap.
            let same = found[..kinds].iter().find(|f| f.0 == own).map_or(0.0, |f| f.1 as f32 / 25.0);
            put(c, own, any.min(same.max(0.56)));
        }
    }
}

pub struct Stage {
    pub lib: Library,
    pub ground: Ground,
    pub scene: Scene,
    pub parcel: Option<Box<Parcel>>,
    pub fx: Fx,
    /// What is shown, and where the hand of the player or the observer wants it.
    pub cam: Camera,
    pub want: Camera,
    pub flight: Option<Flight>,
    pub cfg: WorldCfg,
    pub era: u32,
    /// Share of the way between the last two pictures.
    pub alpha: f32,
    clock: f32,
    /// Seconds that never run faster than real ones. Whales keep their pace when the years fly.
    calm: f32,
    day: f32, day_step: f32, /** Years that pass in a second. */ pub pace: f32,
    pub news: Vec<Entry>,
    /// The land that is shown keeps still while its pictures are being painted. What changes meanwhile waits here.
    pub busy: bool, kept: BTreeMap<u32, Chunk>,
    /// Pictures seen since the world was opened.
    pub fresh: u32,
    pub layer: Layer,
    /// The map that lay over the land before the observer took it off.
    pub layer_before: Layer,
    pub veil: Overlay, veil_for: Layer, veil_age: f32, pub veil_on: f32, /** Whose land every cell was when the map of countries was painted last. */ countries: Vec<u8>,
    /// There is radiation somewhere in the world.
    pub tainted: bool,
    pub env: Env,
    /// The view in points of the window, in points of the picture that is put together, and in points drawn anew each time.
    pub view: View,
    pub cloth: View,
    pub drawn: View,
    /// What will be seen next, for renderers that have to prepare it.
    pub ahead: Ahead,
    /// Light and season that the ground shows, if it does not follow the time at once.
    pub laid: Option<Env>,
    /// Somebody the picture is about, and how far the trees around have stepped aside for them, `0..1`.
    pub glade: Option<(Vec2, f32, f32)>,
    /// The camera of the last picture and its movement: across, along, nearer (as a logarithm) and round, all per second.
    trail: Camera, motion: [f32; 4],
}

/// Steps per second at which the picture walks after the world, which is `behind` steps ahead of it and makes `rate` of
/// them a second. One and a half pictures on the way are enough for an even walk; whatever is over that, after a long
/// frame or a loaded world, is caught up at a run, so that a power never shows late.
pub fn gait(behind: f32, rate: f32) -> f32 {
    let late = behind / rate - BEAT * 1.5;
    rate * (1.0 + (late * 2.0).clamp(-0.3, 5.0))
}

/// Smooth flight that rises on long ways and dives at the end (after van Wijk and Nuij).
#[derive(Clone, Copy, Debug)]
pub struct Flight { a: Camera, b: Camera, t: f32, time: f32, r0: f32, s: f32 }
const RHO: f32 = 1.35;
impl Flight {
    fn new(a: Camera, b: Camera, pace: f32) -> Flight {
        let u = a.at.distance(b.at).max(0.01);
        let (w0, w1) = (a.dist, b.dist);
        let r = |w0: f32, w1: f32, k: f32| { let v = (w1 * w1 - w0 * w0 + k * RHO.powi(4) * u * u) / (2.0 * if k > 0.0 { w0 } else { w1 } * RHO * RHO * u); ((v * v + 1.0).sqrt() - v).max(1e-9).ln() };
        let (r0, r1) = (r(w0, w1, 1.0), r(w0, w1, -1.0));
        let s = if u < 0.5 { (w1 / w0).ln().abs() / RHO } else { (r1 - r0) / RHO };
        let turn = (b.yaw - a.yaw).abs() * 0.8;
        Flight { a, b, t: 0.0, time: ((s * 1.45 + turn).max(0.6) / pace).clamp(0.5, 9.0), r0, s }
    }
    /// The view at the end, and how much of the way is still to go.
    pub fn goal(&self) -> (Camera, f32) { (self.b, 1.0 - (self.t / self.time).clamp(0.0, 1.0)) }
    /// The view so many seconds later, and how it moves there, see `Stage::motion`.
    fn soon(&self, later: f32) -> (Camera, [f32; 4]) {
        let at = |t: f32| Flight { t: self.t + t, ..*self }.at();
        let (c, d, dt) = (at(later), at(later + 0.05), 0.05);
        (c, [(d.at.x - c.at.x) / dt, (d.at.y - c.at.y) / dt, (d.dist / c.dist).ln() / dt, (d.yaw - c.yaw) / dt])
    }
    /// Part of the way still to go.
    pub fn left(&self) -> f32 { self.goal().1 }
    /// Bends the flight towards a goal that moves.
    pub fn follow(&mut self, p: Vec2) { let k = 1.0 - (self.t / self.time).clamp(0.0, 1.0); self.b.at = self.b.at.lerp(p, 0.08 * k.max(0.15)); }
    fn at(&self) -> Camera {
        // Slow at both ends.
        let k = (self.t / self.time).clamp(0.0, 1.0);
        let k = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
        let (a, b) = (self.a, self.b);
        let u = a.at.distance(b.at);
        let s = k * self.s;
        let (go, dist) = if u < 0.5 { (k, a.dist * (b.dist / a.dist).powf(k)) } else {
            let w = a.dist * self.r0.cosh() / (RHO * s + self.r0).cosh();
            ((a.dist / (RHO * RHO) * (self.r0.cosh() * (RHO * s + self.r0).tanh() - self.r0.sinh()) / u).clamp(0.0, 1.0), w)
        };
        Camera { at: a.at.lerp(b.at, go), dist, yaw: lerp(a.yaw, b.yaw, k), tilt: lerp(a.tilt, b.tilt, k), over: lerp(a.over, b.over, k), chest: lerp(a.chest, b.chest, k), ..b }
    }
}

impl Stage {
    pub fn new() -> Stage { Stage { lib: Library::new(), ..Self::bare() } }
    /// Clears the table for another world.
    pub fn open(&mut self, era: u32, w: usize, h: usize, cfg: WorldCfg) {
        let lib = std::mem::take(&mut self.lib);
        *self = Stage { lib, ground: Ground::new(w, h), cfg, era, ..Stage::bare() };
        self.cam = Camera::new(vec2(w as f32, h as f32));
        self.want = self.cam;
    }
    /// An empty table, still without models.
    fn bare() -> Stage {
        let cam = Camera::new(vec2(64.0, 64.0));
        Stage { lib: Library::default(), ground: Ground::new(16, 16), scene: Scene::default(), layer_before: Layer::None, parcel: None, busy: false, kept: BTreeMap::new(), fx: Fx::new(0.0, Vec2::ZERO), cam, want: cam, flight: None, laid: None, glade: None, cfg: WorldCfg::default(), era: 0, alpha: 1.0, clock: 0.0, calm: 0.0, day: 0.4, day_step: 0.0, pace: 0.0, news: vec![], fresh: 0, layer: Layer::None, veil: Overlay::default(), veil_for: Layer::None, veil_age: 0.0, veil_on: 0.0, countries: vec![], tainted: false, env: Env::new(0.0, 0.4, 0.3, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0), view: cam.view(vec2(16.0, 9.0)), cloth: cam.view(vec2(16.0, 9.0)), drawn: cam.view(vec2(16.0, 9.0)), ahead: Ahead { view: cam.view(vec2(16.0, 9.0)), at: cam.at, dist: cam.dist, way: None, soon: false, still: false, rush: false }, trail: cam, motion: [0.0; 4] }
    }
    pub fn frame(&self) -> Option<&Frame> { self.parcel.as_deref().map(|p| &p.frame) }
    pub fn tick(&self) -> u64 { self.frame().map_or(0, |f| f.tick) }
    /// Has it only just happened? The chronicle of a loaded world comes all at once, but it is no news.
    pub fn just_now(&self, e: &Entry) -> bool { self.frame().is_some_and(|f| f.tick.saturating_sub(e.tick) < 150) }
    pub fn year(&self) -> u32 { (self.tick() / YEAR) as u32 }
    /// Year and season that the picture shows.
    pub fn date(&self) -> (u32, f32) { date(self.tick(), self.frame().map_or(0.0, |f| f.season), self.laid.map(|l| l.season), self.news.last().map(|e| e.tick)) }

    /// Moves between pictures and takes the next one when the last has been reached. Returns true when one came.
    pub fn follow(&mut self, link: &Link, dt: f32, speed: f32) -> bool {
        if !self.busy && !self.kept.is_empty() { let all: Vec<Chunk> = std::mem::take(&mut self.kept).into_values().collect(); self.ground.update(&all); }
        self.pace = if speed > 0.0 { self.parcel.as_ref().map_or(0.0, |p| p.rate) / YEAR as f32 } else { 0.0 };
        let waiting = link.waiting();
        if let Some(p) = &self.parcel {
            let span = (p.frame.tick - p.from) as f32;
            if span > 0.0 && speed > 0.0 {
                // Steps really made count, not those asked for: a big world at the highest speed may fall short.
                let rate = p.rate.clamp(1.0 * speed, 10.0 * speed);
                let behind = link.tick().saturating_sub(p.from) as f32 - span * self.alpha;
                self.alpha += dt * gait(behind, rate) / span;
            }
        }
        let time = dt * speed.min(3.0);
        self.clock += time;
        self.calm += dt * speed.min(1.0);
        let wind = self.frame().map_or(Vec2::ZERO, |f| f.wind);
        self.fx.step(time, wind);
        let due = waiting && (self.alpha >= 1.0 || speed == 0.0 || self.parcel.is_none());
        if !due { self.alpha = self.alpha.min(1.0); return false; }
        let left = self.parcel.as_ref().map_or(0.0, |p| (self.alpha - 1.0).max(0.0) * (p.frame.tick - p.from) as f32);
        let mut p = match link.take(self.parcel.take()) { Ok(p) => p, Err(old) => { self.parcel = old; return false; } };
        if p.era != self.era { self.parcel = None; return false; }
        // A picture of the same moment (someone was chosen, say) has no way to go.
        self.alpha = if speed == 0.0 || self.fresh == 0 || p.frame.tick == p.from { 1.0 } else { (left / (p.frame.tick - p.from) as f32).min(0.9) };
        let f = &p.frame;
        self.day_step = (f.day - self.day + 0.5).rem_euclid(1.0) - 0.5;
        if self.fresh == 0 { self.scene.forget(); self.day_step = 0.0; self.clock = f.tick as f32 * 0.1 % 4000.0; self.calm = self.clock; self.fx = Fx::new(self.clock, f.wind * (f.tick % 100_000) as f32); }
        self.day = f.day;
        self.fx.feed(&f.fx);
        self.news.extend_from_slice(&f.news);
        if self.news.len() > 2400 { let n = self.news.len() - 2000; self.news.drain(..n); }
        if self.busy {
            for mut c in p.frame.chunks.drain(..) { if let Some(old) = self.kept.get(&c.index) { c.what |= old.what; } self.kept.insert(c.index, c); }
        } else { self.ground.update(&p.frame.chunks); }
        self.ground.molten(&p.frame.lava);
        self.ground.lay(&p.frame.tracks);
        self.fresh += 1;
        self.parcel = Some(p);
        true
    }

    // Camera
    /// Lets the picture glide towards the wanted view.
    pub fn move_camera(&mut self, dt: f32) {
        let mut over = None;
        if let Some(f) = &mut self.flight {
            f.t += dt;
            let c = f.at();
            let done = f.t >= f.time;
            let (lift, rise) = (self.cam.lift, self.cam.rise);
            self.cam = Camera { lift, rise, ..c };
            self.want = Camera { lift, rise, ..if done { f.b } else { c } };
            over = Some(c.over);
            if done { self.flight = None; }
        } else {
            let k = 1.0 - (-dt * 11.0).exp();
            let (c, w) = (&mut self.cam, &self.want);
            c.at = c.at.lerp(w.at, k);
            c.dist *= (w.dist / c.dist).powf(k);
            c.yaw += (w.yaw - c.yaw) * k;
            c.tilt += (w.tilt - c.tilt) * k;
            c.chest += (w.chest - c.chest) * k;
        }
        self.want.tilt = self.want.tilt.clamp(-0.45, 0.5);
        self.want.settle(&self.ground, dt);
        self.cam.settle(&self.ground, dt);
        // Hills that pass by on the way do not matter, only those at the end of it.
        if let Some(o) = over { (self.cam.over, self.want.over) = (o, o); }
        // How the eye moves within a second, evened out.
        let (c, k) = (&self.cam, 1.0 - (-dt * 9.0).exp());
        let old = std::mem::replace(&mut self.trail, *c);
        if dt > 1e-4 { let v = [(c.at.x - old.at.x) / dt, (c.at.y - old.at.y) / dt, (c.dist / old.dist).ln() / dt, (c.yaw - old.yaw) / dt]; for (m, v) in self.motion.iter_mut().zip(v) { *m += (v - *m) * k; } }
    }
    pub fn fly(&mut self, at: Vec2, dist: f32, yaw: f32, pace: f32) { self.fly_over(at, dist, yaw, 0.0, 0.0, pace); }
    /// The same, looking down more steeply at the end, and at something as high above the ground as `chest`.
    pub fn fly_over(&mut self, at: Vec2, dist: f32, yaw: f32, tilt: f32, chest: f32, pace: f32) {
        let mut b = Camera { at, dist: dist.clamp(Camera::NEAR, self.cam.farthest()), yaw, tilt, chest, ..self.cam };
        // The shorter way round.
        b.yaw = self.cam.yaw + ((yaw - self.cam.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI);
        let b = Camera { at: b.at, ..b.settled(&self.ground) };
        self.flight = Some(Flight::new(self.cam, b, pace));
    }
    /// Pans by a distance on the screen.
    pub fn pan(&mut self, by: Vec2) {
        self.flight = None;
        let (s, c) = self.want.yaw.sin_cos();
        let k = self.want.dist * 2.0 * (FOV * 0.5).tan() / self.view.size.y;
        let d = vec2(by.x, by.y / self.want.pitch().sin()) * k;
        self.want.chest = 0.0;
        self.want.at += vec2(d.x * c - d.y * s, d.x * s + d.y * c);
    }
    /// Zooms so that the place under the pointer stays where it is.
    pub fn zoom(&mut self, steps: f32, under: Option<Vec2>) {
        self.flight = None;
        let old = self.want.dist;
        // Whoever follows something in the air keeps looking up at it.
        if under.is_some() { self.want.chest = 0.0; }
        self.want.dist = (old * (-steps * 0.18).exp()).clamp(Camera::NEAR, self.want.farthest());
        if let Some(p) = under { let k = 1.0 - self.want.dist / old; self.want.at += (p - self.want.at) * k; }
    }
    pub fn turn(&mut self, yaw: f32, tilt: f32) { self.flight = None; self.want.yaw += yaw; self.want.tilt += tilt; }
    /// Where a power would work that is used on a pixel. Lightning aimed at an airship strikes the ship, not what lies behind it.
    pub fn struck(&self, p: Power, px: Vec2, k: f32) -> Option<Vec2> {
        if p == Power::Lightning && let what @ Focus::Airship(_) = self.pick(px, k) { return self.place(what); }
        self.under(px)
    }
    /// Place on the ground under a pixel.
    pub fn under(&self, px: Vec2) -> Option<Vec2> { self.ground.hit(self.view.eye, self.view.ray(px)).map(|p| vec2(p.x, p.z)) }

    /// Light, air and the final position of the camera for this picture.
    /// With `half` the world is put together with half as many rows and columns as the window has. `grain` tells which points of
    /// it are drawn.
    pub fn look(&mut self, size: Vec2, half: bool, grain: &dyn Fn(&View) -> Grain, shake: bool) {
        let mut cam = self.cam;
        if shake { cam.at += self.fx.shake(cam.at, cam.dist); }
        self.view = cam.view(size);
        // Every point stands for the middle of four.
        self.cloth = if half { View { fine: 1.0, land: 1.0, ..self.view.every(2, Vec2::splat(0.5)) } } else { self.view };
        let grain = grain(&self.cloth);
        self.drawn = if grain.n > 1 { self.cloth.every(grain.n, vec2(grain.at.0 as f32, grain.at.1 as f32)) } else { self.cloth };
        let (inner, fine) = (self.drawn.size, self.drawn.fine);
        // Nobody sees the grain of the ground while it rushes past. Until it stops, there is less of it to paint.
        let scale = self.view.scale;
        let rushing = |m: [f32; 4], dist: f32| vec2(m[0], m[1]).length() * scale / dist + m[2].abs() * size.y * 0.5 + m[3].abs() * size.x * 0.5;
        // Pictures of a sharpness that is over in half a second are not worth painting either: the time is better spent on
        // those at the end of the way. More than half of it is missed, though: fields lose their furrows.
        let plain = |m: [f32; 4], dist: f32| fine * 0.5f32.powf(smooth(350.0, 1400.0, rushing(m, dist)).max(smooth(0.4, 1.3, m[2].abs())));
        let rush = rushing(self.motion, cam.dist);
        self.drawn.land = plain(self.motion, cam.dist);
        let land = self.drawn.land;
        // What will be seen next: the end of a flight, or else the way things are moving now, with a rim around the picture.
        self.ahead = match &self.flight {
            Some(f) => {
                let ((goal, left), (next, m)) = (f.goal(), f.soon(0.45));
                let next = Camera { lift: self.cam.lift, rise: self.cam.rise, ..next };
                let way = Some((View { fine, land: plain(m, next.dist), ..next.view(inner) }, next.at, next.dist));
                Ahead { view: View { fine, land: fine, ..goal.view(inner) }, at: goal.at, dist: goal.dist, way, soon: left < 0.7, still: false, rush: true }
            }
            None => {
                let (c, m, s) = (self.cam, self.motion, 0.55);
                let by = (vec2(m[0], m[1]) * s).clamp_length_max(c.dist * 0.8);
                let to = Camera { at: c.at + by, dist: (c.dist * (m[2] * s).clamp(-0.7, 0.7).exp()).clamp(Camera::NEAR, c.farthest()), yaw: c.yaw + (m[3] * s).clamp(-0.5, 0.5), ..c };
                let still = by.length() < c.dist * 0.004 && m[2].abs().max(m[3].abs()) < 0.01;
                Ahead { view: View { fine, land, ..to.wide(inner, 1.12) }, at: to.at, dist: to.dist, way: None, soon: false, still, rush: rush > 350.0 }
            }
        };
        let Some(p) = &self.parcel else { return };
        let f = &p.frame;
        let day = (self.day - self.day_step * (1.0 - self.alpha.min(1.0))).rem_euclid(1.0);
        let gloom = (f.gloom + Fx::overcast(&f.clouds, cam.at, cam.dist)).min(0.8);
        self.env = Env { pace: self.pace, ..Env::new(self.clock, day, f.season, f.heat, f.warm, gloom, f.wind, self.fx.drift, self.fx.flash) };
    }
    /// Trees slowly make room for whoever the picture is about, and close the gap again when nobody is.
    pub fn clear_view(&mut self, of: Option<(Vec2, f32)>, dt: f32) {
        let k = 1.0 - (-dt * 2.2).exp();
        self.glade = match (self.glade, of) {
            (Some((p, a, r)), Some((q, wide))) if p.distance(q) < 3.0 => Some((q, a + (1.0 - a) * k, r + (wide - r) * k)),
            // The old gap closes before another one opens.
            (Some((p, a, r)), _) if a > 0.03 => Some((p, a * (1.0 - k * 1.6).max(0.0), r)),
            (_, Some((q, wide))) => Some((q, 0.0, wide)),
            _ => None,
        };
    }
    /// How much more steeply an eye at `c` would have to look down so that no roof hides whoever stands where it looks.
    pub fn behind(&self, c: &Camera) -> f32 {
        let (Some(f), g) = (self.frame(), &self.ground) else { return 0.0 };
        let foot = g.surface(c.at) + 0.25;
        // Stalls and landing stages hide nobody.
        let near = f.buildings.iter().filter(|b| b.ruin == 0 && b.pos.distance_squared(c.at) < 144.0 && !matches!(b.kind, Kind::Market | Kind::Dock));
        behind(c, near.map(|b| (b.pos, b.kind.half(), g.height(b.pos) - foot + self.lib.meshes[self.lib.building(b.kind, b.culture, b.epoch, b.seed)].height * b.done.min(1.0))))
    }
    /// With `over` flashes are laid over the finished picture, see [`crate::gfx::soft::blaze`].
    pub fn compose(&mut self, focus: Focus, detail: f32, halo: f32, over: bool, pool: Option<&crate::pool::Pool>) {
        self.scene.clear(&self.lib);
        let Some(p) = &self.parcel else { return };
        let env = if over { self.env.calm() } else { self.env };
        let soil = self.laid.map_or(env, |l| Env { season: l.season, heat: l.heat, ..env });
        let shot = Shot { frame: &p.frame, ground: &self.ground, lib: &self.lib, env: &env, over, soil: &soil, view: &self.drawn, alpha: self.alpha.min(1.0), clock: self.clock, calm: self.calm, focus, zoom: self.cam.zoom(), detail, halo, glade: self.glade };
        self.scene.build(&shot, &self.fx, pool);
    }

    // Maps over the land
    /// How strongly the map covers the land in the end.
    pub fn veil_goal(&self) -> f32 { if self.layer == Layer::None { 0.0 } else { 0.72 } }
    /// Repaints the chosen map now and then. When `veil` holds new colours, says whether it is another map than before.
    pub fn lay(&mut self, dt: f32) -> Option<bool> {
        let to = self.veil_goal();
        self.veil_on += (to - self.veil_on) * (1.0 - (-dt * 7.0).exp());
        if (self.veil_on - to).abs() < 0.004 { self.veil_on = to; }
        if self.layer == Layer::None { self.veil_for = Layer::None; return None; }
        self.veil_age += dt;
        if self.veil_for == self.layer && self.veil_age < 1.6 { return None; }
        let Some(p) = &self.parcel else { return None };
        let other = self.veil_for != self.layer;
        self.veil_for = self.layer; self.veil_age = 0.0;
        let m = &self.ground.map;
        let f = &p.frame;
        let mut hues = vec![255u8; 4096];
        for t in &f.towns { if t.id.slot() < hues.len() { hues[t.id.slot()] = t.hue; } }
        let realm = |c: usize| hues.get(m.owner[c] as usize).copied().filter(|_| m.owner[c] != 0).unwrap_or(255);
        let scale = self.layer.scale();
        self.tainted = m.rad.iter().any(|&v| v >= 3);
        if self.layer == Layer::Realms {
            let id: Vec<u8> = (0..m.len()).map(realm).collect();
            // Borders stay as they are for years.
            if !other && self.countries == id { return None; }
            let hues: Vec<[u8; 3]> = (0..=255).map(realm_colour).collect();
            let whole = other || self.countries.len() != id.len() || self.veil.px.len() != id.len();
            let moved: Vec<bool> = (0..m.h).map(|y| whole || id[y * m.w..][..m.w] != self.countries[y * m.w..][..m.w]).collect();
            self.veil.lines = true;
            self.veil.px.resize(m.len(), [0; 4]);
            let px = &mut self.veil.px;
            realms(&id, m.w, m.h, &moved, |c, h, inside| { let k = hues[h as usize]; px[c] = [k[0], k[1], k[2], (inside * 255.0) as u8]; });
            self.countries = id;
            return Some(other);
        }
        self.veil.lines = false;
        self.veil.px = (0..m.len()).map(|c| {
            let wet = m.is_water(c);
            match self.layer {
                Layer::None | Layer::Realms => [0; 4],
                Layer::Fertility => { if wet { return [0; 4]; } let k = ramp(m.fert[c] as f32 / 220.0, scale); [k[0], k[1], k[2], 215] }
                Layer::Warmth => { let k = ramp((m.celsius(c) + 14.0) / 48.0, scale); [k[0], k[1], k[2], if wet { 60 } else { 205 }] }
                Layer::Wet => { if wet { return [0; 4]; } let k = ramp(m.moist[c] as f32 / 230.0, scale); [k[0], k[1], k[2], 215] }
                Layer::Ore => { let o = Ore::from_u8(m.ore[c]); let k = ore_colour(o); [k[0], k[1], k[2], if o != Ore::None { 255 } else if wet { 60 } else { 150 }] }
                Layer::Radiation => { let v = m.rad[c]; if v < 3 { return [20, 20, 22, if wet { 50 } else { 130 }]; } let k = ramp(v as f32 / 200.0, scale); [k[0], k[1], k[2], 235] }
            }
        }).collect();
        Some(other)
    }

    // Finding things
    /// The person, animal or building closest to a pixel.
    pub fn pick(&self, px: Vec2, k: f32) -> Focus {
        let Some(f) = self.frame() else { return Focus::None };
        let a = self.alpha.min(1.0);
        let mut best = (f32::MAX, Focus::None);
        let mut test = |p: Vec2, tall: f32, reach: f32, least: f32, bias: f32, what: Focus| {
            let w = vec3(p.x, self.ground.surface(p) + tall * 0.5, p.y);
            let Some((q, _)) = self.view.project(w) else { return };
            let r = (self.view.px(w) * reach).max(least * k);
            let d = q.distance(px) / r;
            if d < 1.0 && d * bias < best.0 { best = (d * bias, what); }
        };
        if self.cam.dist < 130.0 {
            for p in &f.people { test(p.prev.lerp(p.pos, a), 0.6, 0.5, 13.0, 0.6, Focus::Person(p.id)); }
            for b in &f.beasts { test(b.prev.lerp(b.pos, a), 0.5, 0.5, 12.0, 0.8, Focus::Beast(b.id)); }
        }
        // A train is long, and every part of it will do.
        if self.cam.dist < 420.0 { for (t, on) in f.trains.iter().filter_map(|t| Some((t, f.tracks.get(t.track as usize)?))) { for k in -3..=3 { test(along(&on.course, t.prev + (t.at - t.prev) * a + k as f32 * 1.2).0, 0.6, 0.7, 10.0, 0.7, Focus::Line(t.line)); } } }
        if self.cam.dist < 170.0 { for b in &f.buildings { if !matches!(b.kind, Kind::Wall) { test(b.pos, 1.0, b.kind.half() * 1.15, 9.0, 1.0, Focus::Building(b.id)); } } }
        // An airship hangs in the air, and that is where it is looked for.
        for s in &f.airships {
            let (p, d, y) = (s.prev.lerp(s.pos, a), s.was.lerp(s.dir, a), s.low + (s.high - s.low) * a);
            for j in -3..=3 {
                let q = p + d * j as f32 * 1.1;
                let w = vec3(q.x, y - if j == 0 { 0.5 } else { 0.0 }, q.y);
                let Some((q, _)) = self.view.project(w) else { continue };
                let d = q.distance(px) / (self.view.px(w) * 1.05).max(9.0 * k) * 0.5;
                if d < 0.5 && d < best.0 { best = (d, Focus::Airship(s.id)); }
            }
        }
        best.1
    }
    /// Where a chosen thing is now.
    pub fn place(&self, what: Focus) -> Option<Vec2> {
        let f = self.frame()?;
        let a = self.alpha.min(1.0);
        match what {
            Focus::None => None,
            Focus::Person(i) => f.people.iter().find(|p| p.id == i).map(|p| p.prev.lerp(p.pos, a)),
            Focus::Beast(i) => f.beasts.iter().find(|p| p.id == i).map(|p| p.prev.lerp(p.pos, a)),
            Focus::Building(i) => f.buildings.iter().find(|p| p.id == i).map(|p| p.pos),
            Focus::Town(i) => f.towns.iter().find(|p| p.id == i).map(|p| p.pos),
            // Where the train is, or if there is none, the middle of the line.
            Focus::Line(i) => {
                let on = f.tracks.iter().find(|t| t.id == i)?;
                Some(along(&on.course, f.trains.iter().find(|t| t.line == i).map_or(on.course.len() as f32 * 0.5, |t| t.prev + (t.at - t.prev) * a)).0)
            }
            Focus::Airship(i) => f.airships.iter().find(|s| s.id == i).map(|s| s.prev.lerp(s.pos, a)),
            Focus::State(i) => f.states.iter().find(|s| s.id == i).and_then(|s| f.towns.iter().find(|t| t.id == s.capital)).map(|t| t.pos),
        }
    }
    /// The same for what the eye can follow: a line without a train lies still.
    pub fn goes(&self, what: Focus) -> Option<Vec2> { if let Focus::Line(i) = what && !self.frame()?.trains.iter().any(|t| t.line == i) { None } else { self.place(what) } }
    /// How high above the ground the eye has to look to see it: only airships do not stand on it.
    pub fn lofty(&self, what: Focus) -> f32 {
        let (Focus::Airship(i), Some(f)) = (what, self.frame()) else { return 0.0 };
        f.airships.iter().find(|s| s.id == i).map_or(0.0, |s| (s.high - self.ground.surface(s.pos)).max(0.0))
    }
    /// Schools of whales and dolphins that are about to come up: which it is and where they will be seen.
    pub fn schools(&self) -> Vec<(Swimmer, u64, Vec2)> {
        let soon = whales::pods(&self.ground, self.calm).filter(|p| (-7.0..2.0).contains(&p.up));
        soon.filter_map(|p| p.place(&self.ground, self.calm, self.env.warm).map(|at| (p.what, p.key(), at))).collect()
    }
    /// Breaths of whales and leaps that can be heard at `ear` and have happened since the last question. `last` keeps its moment.
    pub fn blows(&self, last: &mut f32, ear: Vec2, reach: f32) -> Vec<Blow> {
        let was = std::mem::replace(last, self.calm);
        // The clock starts anew from time to time, and nothing of a long silence is made up for.
        if (0.0..0.5).contains(&(self.calm - was)) { whales::blows(&self.ground, self.env.warm, was, self.calm, ear, reach) } else { vec![] }
    }
    /// Where the school with this number swims now.
    pub fn school(&self, key: u64) -> Option<Vec2> { whales::pods(&self.ground, self.calm).find(|p| p.key() == key).map(|p| p.at) }
    pub fn town(&self, id: Id) -> Option<&TownView> { self.frame()?.towns.iter().find(|t| t.id == id) }
    pub fn state(&self, id: Id) -> Option<&StateView> { self.frame()?.states.iter().find(|t| t.id == id) }
    /// The town whose land this is, or the closest one within `r`.
    pub fn town_at(&self, p: Vec2, r: f32) -> Option<&TownView> {
        // Borders run where both towns are equally far away for their size.
        let far = |t: &TownView| { let d = t.pos.distance(p); if d < t.radius { d / t.radius - 1.0 } else { d } };
        self.frame()?.towns.iter().filter(|t| t.pos.distance(p) < r).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// How close the eye is, 1 near the ground, 0 above the continent.
    pub fn nearness(&self) -> f32 { smooth(140.0, 14.0, self.cam.dist) }
}
impl Default for Stage { fn default() -> Self { Self::new() } }

/// See [`Stage::behind`]. Of each roof its middle, half of its side and the height of its ridge over the place looked at.
fn behind(c: &Camera, roofs: impl Iterator<Item = (Vec2, f32, f32)>) -> f32 {
    let (back, side) = (vec2(-c.yaw.sin(), c.yaw.cos()), vec2(c.yaw.cos(), c.yaw.sin()));
    let steep = roofs.fold(0.0f32, |most, (p, r, top)| {
        let (s, off) = ((p - c.at).dot(back), (p - c.at).dot(side).abs());
        // What stands beside the line of sight or behind the person does no harm.
        if s < r * 0.3 || off > r + 0.1 { return most; }
        // The eaves are lower than the ridge, but nearer.
        most.max(top / s).max(top * 0.55 / (s - r * 0.9).max(0.3))
    });
    (steep.atan() - c.pitch()).max(0.0)
}

/// Year and season to be read over a picture of the world at a step, when the ground has been lit for the season `laid`. When
/// years fly by it keeps up only in steps, and nobody should read "summer" over snow. What the chronicle has `told` of does not
/// wait for the ground, and the clock must not stay behind it.
fn date(step: u64, now: f32, laid: Option<f32>, told: Option<u64>) -> (u32, f32) {
    let year = (step / YEAR) as u32;
    let Some(l) = laid else { return (year, now) };
    let ahead = l - now;
    let shown = if ahead > 0.5 { year.saturating_sub(1) } else if ahead < -0.5 { year + 1 } else { year };
    if told.is_some_and(|t| t <= step && (t / YEAR) as u32 > shown) { (year, now) } else { (shown, l) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_clock_goes_with_the_ground_but_not_behind_the_chronicle() {
        let new_year = 139 * YEAR + 12;
        assert_eq!(date(new_year, 0.02, Some(0.02), None), (139, 0.02));
        assert_eq!(date(new_year, 0.02, None, None), (139, 0.02));
        assert_eq!(date(new_year, 0.02, Some(0.96), None), (138, 0.96), "there is still snow of the last year");
        assert_eq!(date(new_year, 0.02, Some(0.96), Some(138 * YEAR + 500)), (138, 0.96), "nothing has been told of the new one yet");
        assert_eq!(date(new_year, 0.02, Some(0.96), Some(139 * YEAR + 3)), (139, 0.02), "the chronicle writes the new year");
        assert_eq!(date(138 * YEAR + 590, 0.98, Some(0.05), None), (139, 0.05), "the light is made for a moment to come");
    }
    #[test]
    fn a_house_hides_only_what_is_behind_it() {
        // The eye stands in the south and looks north.
        let c = Camera { at: vec2(100.0, 100.0), dist: 12.0, ..Camera::new(vec2(256.0, 256.0)) };
        let one = |c: &Camera, x: f32, y: f32| behind(c, [(vec2(100.0 + x, 100.0 + y), 1.0, 2.0)].into_iter());
        assert!(one(&c, 0.0, 1.6) > 0.2, "a house just before the person hides it");
        assert_eq!(one(&c, 0.0, -1.6), 0.0, "a house behind the person does not");
        assert_eq!(one(&c, 2.0, 1.6), 0.0, "nor does one beside the line of sight");
        assert_eq!(one(&c, 0.0, 6.0), 0.0, "and over a distant one the eye sees well");
        let round = Camera { yaw: 1.2, ..c };
        assert_eq!(one(&round, 0.0, 1.6), 0.0, "from its side the person is to be seen");
        assert!(one(&Camera { tilt: 0.5, ..c }, 0.0, 1.6) < one(&c, 0.0, 1.6) - 0.4, "a steeper look needs less");
    }
    /// Where borders have moved, looking only at the rows near them gives the same map as painting all of it.
    #[test]
    fn borders_are_painted_only_where_they_moved() {
        let (w, h) = (61, 47);
        let mut k = 5u32;
        let mut dice = |n: u32| { k = k.wrapping_mul(0x9E37_79B1).rotate_left(11) ^ 0x2D; k % n };
        let mut id = vec![255u8; w * h];
        let mut kept = vec![(0u8, 0.0f32); w * h];
        realms(&id, w, h, &vec![true; h], |c, o, v| kept[c] = (o, v));
        for _ in 0..200 {
            let old = id.clone();
            let (x, y, r, o) = (dice(w as u32) as i32, dice(h as u32) as i32, dice(9) as i32, [255, 3, 7, 12][dice(4) as usize]);
            for v in (y - r).max(0)..(y + r + 1).min(h as i32) { for u in (x - r).max(0)..(x + r + 1).min(w as i32) { if (u - x).pow(2) + (v - y).pow(2) <= r * r { id[v as usize * w + u as usize] = o; } } }
            let moved: Vec<bool> = (0..h).map(|y| id[y * w..][..w] != old[y * w..][..w]).collect();
            realms(&id, w, h, &moved, |c, o, v| kept[c] = (o, v));
            let mut all = vec![(0u8, 0.0f32); w * h];
            realms(&id, w, h, &vec![true; h], |c, o, v| all[c] = (o, v));
            assert!(kept == all, "the map differs from one painted at once");
        }
        assert!(kept.iter().any(|k| k.1 > 0.3 && k.1 < 0.7) && kept.iter().any(|k| k.1 == 1.0), "no borders to be seen");
    }
    /// The world and the picture side by side, without threads: how far behind the picture is and how evenly it walks.
    fn race(asked: f32, made: f32, ahead: u64, secs: f32) -> (f32, f32) {
        let (mut t, mut world, mut sent, mut published) = (0.0f32, ahead, 0u64, 0.0f32);
        let (mut slot, mut now, mut alpha): (Option<(u64, u64)>, (u64, u64), f32) = (None, (0, 0), 1.0);
        let (mut frame, mut owed, mut last, mut slowest) = (0.0f32, 0.0f32, 0.0f32, f32::MAX);
        while t < secs {
            t += 0.001; owed += 0.001 * made; frame += 0.001;
            while owed >= 1.0 { owed -= 1.0; world += 1; }
            if slot.is_none() && t - published >= BEAT && world > sent { slot = Some((sent, world)); sent = world; published = t; }
            if frame < 1.0 / 60.0 { continue; }
            let span = (now.1 - now.0) as f32;
            if span > 0.0 { alpha += frame * gait(world as f32 - now.0 as f32 - span * alpha, made.clamp(asked * 0.1, asked)) / span; }
            if alpha >= 1.0 { match slot.take() { Some(n) => { let left = (alpha - 1.0) * span; now = n; alpha = (left / (n.1 - n.0) as f32).min(0.9); } None => alpha = 1.0 } }
            let shown = now.0 as f32 + (now.1 - now.0) as f32 * alpha;
            if t > secs * 0.6 { slowest = slowest.min((shown - last) / frame); }
            (last, frame) = (shown, 0.0);
        }
        ((world as f32 - last) / made, slowest / made)
    }
    #[test]
    fn the_picture_catches_up_and_walks_evenly() {
        for (asked, made, ahead) in [(10.0, 10.0, 0), (10.0, 10.0, 36), (20.0, 20.0, 60), (50.0, 50.0, 0), (100.0, 100.0, 300), (100.0, 57.0, 40)] {
            let (behind, slowest) = race(asked, made, ahead, 5.0);
            assert!(behind < 0.32, "{made} steps a second, {ahead} ahead: the picture is {behind} s late");
            assert!(slowest > 0.6, "{made} steps a second, {ahead} ahead: the picture nearly stands still ({slowest})");
        }
    }
    #[test]
    fn flights_start_and_end_where_they_should() {
        let a = Camera { at: vec2(20.0, 30.0), dist: 40.0, yaw: 0.1, ..Camera::new(vec2(256.0, 256.0)) };
        for (at, dist) in [(vec2(220.0, 200.0), 25.0), (vec2(20.1, 30.0), 300.0), (vec2(60.0, 31.0), 40.0), (vec2(21.0, 200.0), 12.0)] {
            let b = Camera { at, dist, yaw: -0.4, ..a };
            let mut f = Flight::new(a, b, 1.0);
            let s = f.at();
            assert!(s.at.distance(a.at) < 0.05 && (s.dist / a.dist - 1.0).abs() < 0.01, "start {s:?}");
            let mut top: f32 = 0.0;
            let mut last = s;
            for i in 1..=100 { f.t = f.time * i as f32 / 100.0; let c = f.at(); assert!(c.dist.is_finite() && c.dist > 1.0); assert!(c.at.distance(last.at) / last.dist < 0.4, "jump at {i}"); top = top.max(c.dist); last = c; }
            assert!(last.at.distance(b.at) < 0.3 && (last.dist / b.dist - 1.0).abs() < 0.02, "end {last:?} wanted {b:?}");
            if at.distance(a.at) > 150.0 { assert!(top > 60.0, "long ways should rise, {top}"); }
        }
    }
}
