//! Turns a snapshot of the simulation into lists of things to draw. Both renderers read the same lists.
use super::cam::View;
use super::env::Env;
use super::ground::Ground;
use super::mesh::{Mesh, bone};
use super::models;
use super::noise::Pic;
use super::shells::{self, Way};
use crate::pool::{Pool, Split};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::culture::{Culture, EPOCHS};
use mundarium_sim::map::*;
use mundarium_sim::path::SHALLOW;
use mundarium_sim::model::*;
use mundarium_sim::party::{Arm, arm_of};
use mundarium_sim::util::{hash01, sat, smooth};
use mundarium_sim::view::*;
use std::sync::Mutex;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Inst {
    pub pos: [f32; 3], pub scale: f32,
    /// cosine and sine of the heading, height above which the model is cut off, animation phase
    pub rot: [f32; 2], pub cut: f32, pub phase: f32,
    /// banner colour, snow cover
    pub tint: [u8; 4],
    /// activity, tool, random seed, flags
    pub anim: [u8; 4],
    /// char, second random number, autumn, for people the epoch and in the fourth bit whether it is a woman
    pub extra: [u8; 4],
}
pub mod fl { pub const LIT: u8 = 1; pub const RUIN: u8 = 2; pub const SICK: u8 = 4; pub const GLOW: u8 = 8; pub const PICKED: u8 = 16; pub const OLD: u8 = 32; }

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Sprite {
    pub pos: [f32; 3], pub size: f32,
    /// linear colour (may exceed 1 for light) and opacity
    pub col: [f32; 4],
    /// direction for stretched sprites, length factor
    pub dir: [f32; 3], pub long: f32,
    pub spin: f32, pub pic: f32,
    /// 0 faces the viewer, 1 lies on the ground, 2 stretched along `dir`, 3 stretched and lying on the ground
    pub mode: f32,
    /// 1 adds light, 0 covers
    pub add: f32,
}
impl Sprite {
    pub fn new(pos: Vec3, size: f32, col: Vec3, a: f32, pic: Pic) -> Sprite { Sprite { pos: pos.to_array(), size, col: [col.x, col.y, col.z, a], dir: [0.0; 3], long: 1.0, spin: 0.0, pic: pic as u8 as f32, mode: 0.0, add: 0.0 } }
    pub fn spin(mut self, s: f32) -> Self { self.spin = s; self }
    pub fn light(mut self) -> Self { self.add = 1.0; self }
    pub fn flat(mut self) -> Self { self.mode = 1.0; self }
    /// Shadow of a small upright thing: `tall` units high, `size` wide, thrown away from the sun down or up the slope.
    pub fn shadow(at: Vec3, sun: Vec3, size: f32, tall: f32, a: f32, ground: &Ground) -> Sprite {
        let flat = vec2(-sun.x, -sun.z);
        let l = flat.length().max(0.02);
        let len = (tall * l / sun.y.max(0.22)).min(tall * 3.0) + size;
        let end = |k: f32| { let p = vec2(at.x, at.z) + flat / l * k; vec3(p.x, ground.surface(p).clamp(at.y - k.abs(), at.y + k.abs()), p.y) };
        let (p, q) = (end(-size * 0.35), end(len - size * 0.35));
        let way = (q - p) * 0.5;
        let mut s = Sprite::new(p + way + Vec3::Y * 0.035, size, Vec3::ZERO, a, Pic::Shadow).along(way.normalize_or(Vec3::X), way.length() / size);
        s.mode = 3.0;
        s
    }
    pub fn along(mut self, d: Vec3, long: f32) -> Self { self.dir = d.to_array(); self.long = long; self.mode = 2.0; self }
}

// ---- library of meshes -------------------------------------------------------------------------------------

#[derive(Default)]
pub struct Library { pub meshes: Vec<Mesh>, house: usize, shells: usize, far: usize, ruins_far: usize, people: usize, people_far: usize, beasts: usize, trees: usize, trees_far: usize, tufts: usize, ships: usize, pub misc: usize }
/// What a mesh of the library shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort { House, HouseFar, Person, PersonFar, Beast, Tree(u8, u8), Tuft, Ship, Misc }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Misc { Boat, Cart, Cannon, Standard, Cube, Rock, Bomb, Scaffold, Bridge, BridgeLong, Pier, Plinth, Scaffolding }
/// Great works are kept under this age only.
const GREAT: u8 = 2;
/// Posture of somebody in deep water, beside those that the simulation knows.
pub const SWIM: u8 = 17;
impl Library {
    pub fn new() -> Library {
        // Only houses come in several variants, and great works look the same in every age.
        let made = |kind: Kind, e: u8, v: u32| (kind == Kind::House || v == 0) && (kind != Kind::Wonder || e == GREAT);
        // First the list of what there is, then all threads build it.
        let mut m: Vec<Box<dyn Fn() -> Mesh + Send + Sync>> = vec![];
        let house = m.len();
        for kind in Kind::ALL { for c in Culture::ALL { for e in 0..EPOCHS as u8 { for v in 0..models::VARIANTS as u32 { m.push(Box::new(move || if made(kind, e, v) { models::building(kind, c, e, v) } else { Mesh::default() })); } } } }
        let shells = m.len();
        for way in [Way::Up, Way::Down] { for kind in Kind::ALL { for c in Culture::ALL { for e in 0..EPOCHS as u8 { for v in 0..models::VARIANTS as u32 { m.push(Box::new(move || if made(kind, e, v) { shells::shell(kind, c, e, v, way) } else { Mesh::default() })); } } } } }
        let far = m.len();
        for kind in Kind::ALL { for c in Culture::ALL { for e in 0..EPOCHS as u8 { m.push(Box::new(move || if made(kind, e, 0) { models::building_far(kind, c, e) } else { Mesh::default() })); } } }
        let ruins_far = m.len();
        for c in Culture::ALL { for e in 0..EPOCHS as u8 { m.push(Box::new(move || shells::ruin_far(c, e))); } }
        let people = m.len();
        for simple in [false, true] { for c in Culture::ALL { for female in [false, true] { for k in 0..6u8 { m.push(Box::new(move || models::person(c, female, k > 0, k.saturating_sub(1), simple))); } } } }
        let people_far = m.len();
        for c in Culture::ALL { for f in [false, true] { m.push(Box::new(move || models::person_far(c, f))); } }
        let beasts = m.len();
        for simple in [false, true] { for b in Beast::ALL { m.push(Box::new(move || models::beast(b, simple))); } }
        let trees = m.len();
        for t in 0..10u8 { for v in 0..3 { m.push(Box::new(move || models::tree(Tree::from_u8(t), v, false))); } }
        let trees_far = m.len();
        for t in 0..10u8 { m.push(Box::new(move || models::tree(Tree::from_u8(t), 0, true))); }
        let tufts = m.len();
        for k in 0..5 { m.push(Box::new(move || models::tuft(k))); }
        let ships = m.len();
        for e in 0..EPOCHS as u8 { m.push(Box::new(move || models::ship(e))); }
        let misc = m.len();
        for f in [models::boat, models::cart, models::cannon, models::standard, models::cube, models::rock, models::bomb, models::scaffold, || models::bridge(false), || models::bridge(true), models::pier, Mesh::default, models::scaffolding] { m.push(Box::new(f)); }
        let mut meshes: Vec<Mesh> = (0..m.len()).map(|_| Mesh::default()).collect();
        let pool = Pool::new(std::thread::available_parallelism().map_or(2, |n| n.get()).min(8));
        { let s = Split::new(&mut meshes); pool.run(m.len(), |_, i| unsafe { *s.at(i) = m[i]() }); }
        Library { meshes, house, shells, far, ruins_far, people, people_far, beasts, trees, trees_far, tufts, ships, misc }
    }
    pub fn building(&self, k: Kind, c: Culture, e: u8, v: u16) -> usize { let (e, v) = (if k == Kind::Wonder { GREAT } else { e }, if k == Kind::House { v as usize % models::VARIANTS } else { 0 }); self.house + ((k as usize * 4 + c as usize) * EPOCHS + e as usize) * models::VARIANTS + v }
    /// The same building before it is finished or after its end.
    pub fn shell(&self, k: Kind, c: Culture, e: u8, v: u16, way: Way) -> usize { self.shells - self.house + self.building(k, c, e, v) + if way == Way::Down { Kind::ALL.len() * Culture::ALL.len() * EPOCHS * models::VARIANTS } else { 0 } }
    /// Any ruin from afar, with a half side of one unit.
    pub fn ruin_far(&self, c: Culture, e: u8) -> usize { self.ruins_far + c as usize * EPOCHS + e as usize }
    pub fn building_far(&self, k: Kind, c: Culture, e: u8) -> usize { let e = if k == Kind::Wonder { GREAT } else { e }; self.far + (k as usize * 4 + c as usize) * EPOCHS + e as usize }
    /// From this many points per unit on, people and animals show their boots, hands and round heads.
    const CLOSE: f32 = 118.0;
    pub fn person(&self, c: Culture, female: bool, fighter: bool, e: u8, px: f32) -> usize { self.people + if px < Self::CLOSE { Self::PERSONS } else { 0 } + (c as usize * 2 + female as usize) * 6 + if fighter { e as usize + 1 } else { 0 } }
    pub fn person_far(&self, c: Culture, fighter: bool) -> usize { self.people_far + c as usize * 2 + fighter as usize }
    pub fn beast(&self, b: Beast, px: f32) -> usize { self.beasts + if px < Self::CLOSE { Beast::ALL.len() } else { 0 } + b as usize }
    /// Models of people, and of people and animals together, for those who keep pictures of them.
    pub const PERSONS: usize = 48;
    pub const FOLK: usize = Self::PERSONS + Beast::ALL.len();
    /// Number of a figure among them; `look` tells what the simple model of a person leaves out, see [`Inst::extra`].
    pub fn folk(&self, mesh: usize, look: u8) -> usize {
        if mesh >= self.beasts { return Self::PERSONS + (mesh - self.beasts) % Beast::ALL.len(); }
        if mesh < self.people_far { return (mesh - self.people) % Self::PERSONS; }
        let (c, fighter) = ((mesh - self.people_far) / 2, (mesh - self.people_far) % 2 == 1);
        (c * 2 + (look >> 3 & 1) as usize) * 6 + if fighter { (look & 7) as usize + 1 } else { 0 }
    }
    pub fn folk_mesh(&self, slot: usize) -> usize { if slot < Self::PERSONS { self.people + slot } else { self.beasts + slot - Self::PERSONS } }
    pub fn tree(&self, t: u8, v: usize, far: bool) -> usize { if far { self.trees_far + t as usize } else { self.trees + t as usize * 3 + v % 3 } }
    pub fn tuft(&self, k: usize) -> usize { self.tufts + k % 5 }
    pub fn ship(&self, e: u8) -> usize { self.ships + e as usize }
    pub fn misc(&self, m: Misc) -> usize { self.misc + m as usize }
    pub fn sort(&self, id: usize) -> Sort {
        match id {
            i if i < self.far => Sort::House, i if i < self.people => Sort::HouseFar, i if i < self.people_far => Sort::Person, i if i < self.beasts => Sort::PersonFar, i if i < self.trees => Sort::Beast,
            i if i < self.trees_far => Sort::Tree(((i - self.trees) / 3) as u8, ((i - self.trees) % 3) as u8), i if i < self.tufts => Sort::Tree((i - self.trees_far) as u8, 3), i if i < self.ships => Sort::Tuft, i if i < self.misc => Sort::Ship, _ => Sort::Misc,
        }
    }
}

/// Banner colours: warm, muted, far enough apart to be told from each other on the map.
pub fn hue(h: u8) -> [u8; 3] {
    use mundarium_sim::state::COLOURS;
    if h == 255 { return [150, 146, 138]; }
    let v = COLOURS[h as usize % COLOURS.len()];
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

// ---- the frame being drawn ---------------------------------------------------------------------------------

#[derive(Default)]
pub struct Scene {
    /// Instances per mesh of the library.
    pub lists: Vec<Vec<Inst>>,
    pub sprites: Vec<Sprite>,
    /// Trees per chunk, rebuilt only when the chunk changes.
    trees: Vec<(u32, Vec<(u8, u8, Inst)>)>,
    bridges: Vec<Vec<(Misc, Inst)>>,
    /// What can be seen of every chunk: anything at all, and figures as small as people.
    open: Vec<u8>,
    pub lamps: Lamps,
    /// Shade thrown by clouds over the whole map, `fx::SHADE` texels wide.
    pub cloud: Vec<u8>,
    pub drawn: Stats,
    /// Room for everybody who helps to put the scene together.
    parts: [Part; 4],
}
/// Light on the ground.
#[derive(Default)]
pub struct Lamps {
    /// Glow of lamps, fires and lava, one texel per cell.
    pub light: Vec<[f32; 3]>,
    /// The same without flashes, when there are any.
    still: Vec<[f32; 3]>,
    /// What the light is on its way to, and the cells where it has not got there yet. Lights that jump would leave a pattern
    /// in a picture woven from several ones.
    goal: Vec<[f32; 3]>, going: Vec<u32>, last: f32,
    at: f32,
    /// Something shines in `light`.
    lit: bool,
    pub new: bool,
    /// Short-lived lights: place, reach and colour. Filled by the effects.
    pub glows: Vec<(Vec2, f32, Vec3)>,
    /// Lights that are over in a moment, for a renderer that lays them over the finished picture.
    pub glints: Vec<(Vec3, f32, Vec3)>,
    glowed: bool,
    /// Places and reach of the flashes in the last frame, of which there are `gone`, and in this one.
    struck: Vec<(Vec2, f32)>, gone: usize,
}
/// What one of several workers adds to the scene.
#[derive(Default)]
pub struct Part { /** Instances per mesh of the library. */ pub lists: Vec<Vec<Inst>>, pub sprites: Vec<Sprite>, pub drawn: Stats }
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats { pub people: usize, pub trees: usize, pub buildings: usize, pub beasts: usize, pub sprites: usize }

pub struct Shot<'a> {
    pub frame: &'a Frame, pub ground: &'a Ground, pub lib: &'a Library, pub env: &'a Env, pub view: &'a View,
    /// Position between the last two simulation steps, `0..1`.
    pub alpha: f32,
    /// Clock for movement of bodies; stands still in pause.
    pub clock: f32,
    pub focus: Focus, pub zoom: f32, pub detail: f32,
    /// Lightning is laid over the finished picture and does not light the world itself.
    pub over: bool,
    /// Season that the ground shows. It may lag behind the time by a moment, and what stands on the ground has to agree with it.
    pub soil: &'a Env,
    /// Trees shrink where they would hide this place from the eye; the second number tells how much.
    pub glade: Option<(Vec2, f32, f32)>,
    /// Strength of painted halos around lights; the renderer with real bloom needs less of them.
    pub halo: f32,
}

impl Scene {
    pub fn clear(&mut self, lib: &Library) { self.lists.resize_with(lib.meshes.len(), Vec::new); for l in &mut self.lists { l.clear(); } self.sprites.clear(); self.drawn = Stats::default(); }

    /// Puts together everything that can be seen. With a `pool` several threads share the work.
    pub fn build(&mut self, s: &Shot, fx: &super::fx::Fx, pool: Option<&Pool>) {
        self.survey(s);
        let Scene { lists, sprites, trees, bridges, open, lamps, cloud, drawn, parts } = self;
        for p in parts.iter_mut() { p.lists.resize_with(s.lib.meshes.len(), Vec::new); p.sprites.clear(); p.drawn = Stats::default(); }
        // The first part has most of the things, so they stay where it puts them.
        std::mem::swap(lists, &mut parts[0].lists);
        std::mem::swap(sprites, &mut parts[0].sprites);
        let [a, b, c, d] = parts;
        let (a, b, c, d) = (Mutex::new((&mut *a, trees, bridges)), Mutex::new(&mut *b), Mutex::new(&mut *c), Mutex::new((&mut *d, lamps, cloud)));
        let open = &open[..];
        let people = &s.frame.people[..];
        // Animals are quicker to place than people.
        let half = people.len() / 2 + s.frame.beasts.len().min(people.len()) / 8;
        let job = |k: usize| match k {
            0 => { let (part, trees, bridges) = &mut *a.lock().unwrap(); part.nature(s, trees, bridges); part.houses(s, open); }
            1 => b.lock().unwrap().people(s, open, &people[..half]),
            2 => { let part = &mut *c.lock().unwrap(); part.people(s, open, &people[half..]); part.beasts(s, open); part.parties(s); }
            _ => { let (part, lamps, cloud) = &mut *d.lock().unwrap(); let Lamps { glows, glints, .. } = &mut **lamps; fx.draw(part, glows, glints, cloud, s); lamps.paint(s); }
        };
        if let Some(pool) = pool { pool.run(4, |_, k| job(k)); } else { for k in 0..4 { job(k); } }
        std::mem::swap(lists, &mut self.parts[0].lists);
        std::mem::swap(sprites, &mut self.parts[0].sprites);
        *drawn = self.parts[0].drawn;
        for p in &mut self.parts[1..] {
            for (all, l) in lists.iter_mut().zip(&mut p.lists) { if !l.is_empty() { all.append(l); } }
            sprites.append(&mut p.sprites);
            for (a, b) in [(&mut drawn.people, p.drawn.people), (&mut drawn.trees, p.drawn.trees), (&mut drawn.buildings, p.drawn.buildings), (&mut drawn.beasts, p.drawn.beasts)] { *a += b; }
        }
        drawn.sprites = sprites.len();
    }

    /// Most of a large world lies outside the picture. Whole chunks are ruled out first, everything in them after that
    /// without another look.
    fn survey(&mut self, s: &Shot) {
        let (g, v) = (s.ground, s.view);
        let cols = g.cols();
        self.open.clear();
        self.open.extend((0..g.stamp.len()).map(|i| {
            let (cx, cy) = ((i % cols * CHUNK) as f32 + 8.0, (i / cols * CHUNK) as f32 + 8.0);
            let mid = vec3(cx, g.height(vec2(cx, cy)), cy);
            v.sees(mid, 24.0) as u8 | ((v.wide_px(mid) > 2.2) as u8) << 1
        }));
    }
}

type Trees = Vec<(u32, Vec<(u8, u8, Inst)>)>;
type Bridges = Vec<Vec<(Misc, Inst)>>;
impl Part {
    fn nature(&mut self, s: &Shot, trees: &mut Trees, bridges: &mut Bridges) {
        let (g, v) = (s.ground, s.view);
        let cols = g.cols();
        trees.resize_with(g.stamp.len(), || (u32::MAX, vec![]));
        bridges.resize_with(g.stamp.len(), Vec::new);
        let far_px = 21.0;
        let glade = s.glade.map(|(p, k, wide)| (p, (vec2(v.eye.x, v.eye.z) - p).normalize_or_zero(), k, wide));
        for i in 0..g.stamp.len() {
            if trees[i].0 != g.stamp[i] { Self::plant(i, g, &mut trees[i].1, &mut bridges[i]); trees[i].0 = g.stamp[i]; }
            let (cx, cy) = ((i % cols * CHUNK) as f32 + 8.0, (i / cols * CHUNK) as f32 + 8.0);
            let mid = vec3(cx, g.height(vec2(cx, cy)), cy);
            if !v.sees(mid, 14.0) { continue; }
            let px = v.wide_px(mid);
            if !trees[i].1.is_empty() {
                let warm = g.map.celsius(g.map.cell(vec2(cx, cy)));
                let snow = (s.soil.snow(warm) * 255.0) as u8;
                let fall = (s.soil.autumn() * 255.0) as u8;
                let far = px < far_px;
                for (t, var, inst) in &trees[i].1 {
                    let mut k = *inst;
                    k.tint[3] = snow; k.extra[2] = fall; k.extra[3] = far as u8 * 255;
                    if let Some((p, d, strong, wide)) = glade && let o = vec2(k.pos[0], k.pos[2]) - p && o.length_squared() < (6.3 + wide) * (6.3 + wide) {
                        // Along the line of sight, from a little behind the place to well in front of it.
                        let u = o.dot(d);
                        let off = (o - d * u.clamp(-0.4, 3.4)).length() - wide;
                        k.scale *= 1.0 - strong * 0.82 * smooth(2.3, 1.0, off);
                    }
                    self.lists[s.lib.tree(*t, *var as usize, far)].push(k);
                }
                self.drawn.trees += trees[i].1.len();
            }
            for (m, b) in &bridges[i] { self.lists[s.lib.misc(*m)].push(*b); }
            if px > 46.0 && s.detail > 0.0 { self.litter(s, i, cols); }
            if px > 17.0 { self.rapids(s, i, cols); }
        }
    }
    fn plant(i: usize, g: &Ground, list: &mut Vec<(u8, u8, Inst)>, bridges: &mut Vec<(Misc, Inst)>) {
        let cols = g.cols();
        let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
        list.clear();
        bridges.clear();
        for y in cy..(cy + CHUNK).min(g.map.h) { for x in cx..(cx + CHUNK).min(g.map.w) {
            let c = y * g.map.w + x;
            let t = g.map.tree[c];
            if t != 0 {
                let r = |k: u32| hash01(x as i32, y as i32, k);
                let p = vec2(x as f32 + 0.5 + (r(1) - 0.5) * 0.62, y as f32 + 0.5 + (r(2) - 0.5) * 0.62);
                let size = (0.30 + 0.78 * (g.map.tree_size[c] as f32 / 255.0).sqrt()) * (0.86 + 0.34 * r(3)) * 1.06;
                let a = r(4) * std::f32::consts::TAU;
                list.push((t, (r(5) * 3.0) as u8, Inst { pos: [p.x, g.height(p) - 0.03, p.y], scale: size, rot: [a.cos(), a.sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0, 0, (r(6) * 255.0) as u8, 0], extra: [0, (r(7) * 255.0) as u8, 0, 0] }));
            }
            if g.map.road[c] > 0 {
                // A deck joins every two neighbouring cells of a road if one of them is too deep to wade through.
                let wet = |c: usize| g.map.depth(c) > SHALLOW;
                let near = |dx: i32, dy: i32| g.map.idx(x as i32 + dx, y as i32 + dy).filter(|&n| g.map.road[n] > 0);
                let high = |c: usize| g.level[c].max(g.map.water[c]) + 0.16;
                let mut put = |m: Misc, dx: f32, dy: f32, y0: f32| bridges.push((m, Inst { pos: [x as f32 + 0.5 + dx * 0.5, y0, y as f32 + 0.5 + dy * 0.5], scale: 1.0, rot: if m == Misc::Pier { [1.0, 0.0] } else { let l = dx.hypot(dy); [dx / l, dy / l] }, cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0, 0, (hash01(x as i32, y as i32, 9) * 255.0) as u8, 0], extra: [0; 4] }));
                if wet(c) {
                    put(Misc::Pier, 0.0, 0.0, high(c));
                    // Where the road on the bank has long been overgrown, the bridge still reaches it.
                    const RING: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
                    let mut ways = (0..8).filter(|&k| near(RING[k].0, RING[k].1).is_some());
                    if let (first, None) = (ways.next(), ways.next()) {
                        let bank = [4, 3, 5, 2, 6].map(|k| RING[(first.unwrap_or(0) + k) % 8]).into_iter().find(|&(dx, dy)| g.map.idx(x as i32 + dx, y as i32 + dy).is_some_and(|n| !wet(n)));
                        if let Some((dx, dy)) = bank { put(if dx != 0 && dy != 0 { Misc::BridgeLong } else { Misc::Bridge }, dx as f32, dy as f32, high(c)); }
                    }
                }
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                    let Some(n) = near(dx, dy) else { continue };
                    let slant = dx != 0 && dy != 0;
                    if !(wet(c) || wet(n)) || slant && (near(dx, 0).is_some() || near(0, dy).is_some()) { continue; }
                    let top = match (wet(c), wet(n)) { (true, true) => (high(c) + high(n)) * 0.5, (true, _) => high(c), _ => high(n) };
                    put(if slant { Misc::BridgeLong } else { Misc::Bridge }, dx as f32, dy as f32, top);
                }
            }
        } }
    }
    /// Where a river falls it runs over boulders, foam goes down with the current, and a mist hangs under the higher steps.
    fn rapids(&mut self, s: &Shot, i: usize, cols: usize) {
        let g = s.ground;
        let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
        let light = (s.env.sun_col * s.env.sun.y.max(0.15) * 0.45 + s.env.sky) * 0.9;
        for y in cy..(cy + CHUNK).min(g.map.h) { for x in cx..(cx + CHUNK).min(g.map.w) {
            let c = y * g.map.w + x;
            let f = g.map.flow[c];
            if f == [0, 0] || !g.map.is_water(c) { continue; }
            let mid = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let d = vec2(f[0] as f32, f[1] as f32).normalize();
            let fall = g.water(mid - d * 0.6).0 - g.water(mid + d * 0.6).0;
            if fall < 0.16 { continue; }
            let at = vec3(mid.x, g.water(mid).0, mid.y);
            let px = s.view.wide_px(at);
            // From farther away the threads of foam painted on the water say enough.
            if px < 19.0 || !s.view.sees(at, 1.5) { continue; }
            let rush = smooth(0.16, 0.80, fall);
            let r = |k: i32, j: u32| hash01(x as i32 * 11 + k, y as i32 * 7 - k, 70 + j);
            let near = smooth(19.0, 30.0, px);
            let side = d.perp();
            let frozen = g.map.celsius(c) + s.soil.heat < -9.0;
            let way = vec3(d.x, -fall / 1.2, d.y).normalize();
            if r(0, 0) < 0.16 + 0.30 * rush && g.map.road[c] == 0 {
                let p = mid + side * (r(0, 1) - 0.5) * 0.9 + d * (r(0, 2) - 0.5) * 0.6;
                let (top, deep) = g.water(p);
                if deep > 0.02 && deep < 0.9 {
                    let size = (2.2 + 2.0 * r(0, 3)) * near;
                    let a = r(0, 4) * std::f32::consts::TAU;
                    let snow = s.soil.snow(g.map.celsius(c));
                    self.lists[s.lib.tuft(2)].push(Inst { pos: [p.x, top - 0.035 * size, p.y], scale: size, rot: [a.cos(), a.sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, (snow * 255.0) as u8], anim: [0, 0, (r(0, 5) * 255.0) as u8, 0], extra: [0; 4] });
                    if !frozen { let mut q = Sprite::new(vec3(p.x + d.x * 0.06 * size, top + 0.03, p.y + d.y * 0.06 * size), 0.11 * size, light, 0.75 * near, Pic::Mist).along(way, 1.9); q.mode = 3.0; self.sprites.push(q); }
                }
            }
            if frozen { continue; }
            for k in 0..3 {
                let t = (s.clock * (0.55 + 0.35 * rush) * (0.8 + 0.4 * r(k, 6)) + r(k, 7)).fract();
                let p = mid + d * (t - 0.5) * 1.5 + side * (r(k, 8) - 0.5) * 0.9;
                let (top, deep) = g.water(p);
                if deep < 0.05 { continue; }
                let mut q = Sprite::new(vec3(p.x, top + 0.035, p.y), 0.10 + 0.09 * r(k, 9), light, (t * std::f32::consts::PI).sin() * (0.35 + 0.40 * rush) * near, Pic::Mist).along(way, 1.9);
                q.mode = 3.0;
                self.sprites.push(q);
            }
            if fall > 0.75 {
                let t = (s.clock * 0.28 + r(3, 6)).fract();
                let p = mid + d * (0.35 + 0.5 * t) + side * (r(3, 8) - 0.5) * 0.6;
                self.sprites.push(Sprite::new(vec3(p.x, g.water(p).0 + 0.12 + 0.45 * t, p.y), 0.30 + 0.45 * t, light, 0.20 * near * smooth(0.75, 1.4, fall) * smooth(0.0, 0.25, t) * (1.0 - t), Pic::Mist).spin(r(3, 9) * 6.0));
            }
        } }
    }
    /// Grass, stones and flowers close to the eye.
    fn litter(&mut self, s: &Shot, i: usize, cols: usize) {
        let g = s.ground;
        let (cx, cy) = (i % cols * CHUNK, i / cols * CHUNK);
        let snow = s.soil;
        for y in cy..(cy + CHUNK).min(g.map.h) { for x in cx..(cx + CHUNK).min(g.map.w) {
            let c = y * g.map.w + x;
            if g.map.is_water(c) || g.map.road[c] > 0 || g.map.crop[c] > 0 || g.map.wear[c] > 90 { continue; }
            let mid = vec3(x as f32 + 0.5, g.map.height[c], y as f32 + 0.5);
            let px = s.view.wide_px(mid);
            if px < 46.0 || !s.view.sees(mid, 1.0) { continue; }
            let fade = smooth(46.0, 66.0, px);
            let lush = g.map.grass[c] as f32 / 255.0;
            let n = (lush * 5.5 * s.detail) as i32 + 1;
            for k in 0..n {
                let r = |j: u32| hash01(x as i32 * 7 + k, y as i32 * 5 - k, 40 + j);
                let kind = if r(1) < 0.06 { 2 } else if r(1) < 0.13 && lush > 0.45 { 3 } else if r(1) < 0.17 && lush > 0.5 { 4 } else { (r(2) * 2.0) as usize };
                if kind != 2 && lush < 0.12 { continue; }
                let p = vec2(x as f32 + r(3), y as f32 + r(4));
                let a = r(5) * std::f32::consts::TAU;
                self.lists[s.lib.tuft(kind)].push(Inst { pos: [p.x, g.height(p) - 0.01, p.y], scale: (0.75 + 0.7 * r(6)) * fade * if kind < 2 { 0.75 + lush * 0.5 } else { 1.0 }, rot: [a.cos(), a.sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, (snow.snow(g.map.celsius(c)) * 255.0) as u8], anim: [0, 0, (r(7) * 255.0) as u8, 0], extra: [0, (r(8) * 255.0) as u8, (snow.autumn() * 120.0) as u8, 0] });
            }
        } }
    }

    fn houses(&mut self, s: &Shot, open: &[u8]) {
        for b in &s.frame.buildings {
            if open[s.ground.chunk_at(b.pos)] & 1 == 0 { continue; }
            let y = s.ground.height(b.pos);
            let p = vec3(b.pos.x, y, b.pos.y);
            if !s.view.sees(p, if b.kind == Kind::Wonder { 7.0 } else { 3.2 }) { continue; }
            let px = s.view.wide_px(p);
            let far = px < 8.5;
            // On the map of the whole continent houses are drawn a little larger, or towns would vanish.
            let scale = 1.0 + 0.45 * smooth(9.0, 3.5, px);
            let (id, scale, cut, sunk) = if b.ruin > 0 {
                // A ruin sinks into the grass year by year.
                let id = if far { s.lib.ruin_far(b.culture, b.epoch) } else { s.lib.shell(b.kind, b.culture, b.epoch, b.seed, Way::Down) };
                let age = b.ruin as f32 / b.kind.lasts(b.epoch) as f32;
                (id, if far { scale * b.kind.half() } else { scale }, 1e6, 0.58 * s.lib.meshes[id].height.min(1.0) * age.min(1.0).powf(1.6))
            } else if b.done < 1.0 {
                // Walls grow first, then the rafters; the roof comes last.
                let id = s.lib.shell(b.kind, b.culture, b.epoch, b.seed, Way::Up);
                // The great tree is not built but grown.
                if b.kind == Kind::Wonder && b.culture == Culture::Yrven { (id, scale * (0.22 + 0.76 * b.done.sqrt()), 1e6, 0.0) }
                else { (id, scale, (0.05 + s.lib.meshes[id].height * (b.done / 0.93).min(1.0)) * scale, 0.0) }
            } else { (if far { s.lib.building_far(b.kind, b.culture, b.epoch) } else { s.lib.building(b.kind, b.culture, b.epoch, b.seed) }, scale, 1e6, 0.0) };
            let c = s.ground.map.cell(b.pos);
            let snow = (s.soil.snow(s.ground.map.celsius(c)) * 255.0) as u8;
            let k = hue(b.hue);
            let mut flags = 0;
            if b.lit { flags |= fl::LIT; }
            // Moss takes its time.
            if b.ruin > 3 { flags |= fl::RUIN; }
            if s.focus == Focus::Building(b.id) { flags |= fl::PICKED; }
            let deck = if b.kind == Kind::Dock { s.ground.water(b.pos).0.max(y) } else { y };
            self.lists[id].push(Inst { pos: [p.x, deck - 0.02 - sunk, p.z], scale, rot: [b.angle.cos(), b.angle.sin()], cut, phase: s.clock * (0.5 + s.frame.wind.length() * 9.0) + b.seed as f32, tint: [k[0], k[1], k[2], snow], anim: [0, 0, b.seed as u8, flags], extra: [((1.0 - b.hp) * 190.0 + if b.ruin > 0 { 30.0 } else { 0.0 }).min(255.0) as u8, (b.seed >> 8) as u8, 0, 0] });
            if b.done < 1.0 && b.ruin == 0 && px > 12.0 && !matches!(b.kind, Kind::Wall | Kind::Gate | Kind::Monument) && (b.kind != Kind::Wonder || b.culture != Culture::Yrven) {
                // Around a great work the scaffold grows storey by storey with the walls.
                let great = b.kind == Kind::Wonder;
                let (r, storeys) = if great { (1.0, (s.lib.meshes[id].height * b.done / 2.2).ceil().clamp(1.0, 3.0) as i32) } else { (b.kind.half(), 1) };
                let scaffold = s.lib.misc(if great { Misc::Scaffolding } else { Misc::Scaffold });
                for i in 0..storeys { self.lists[scaffold].push(Inst { pos: [p.x, y + i as f32 * 2.2, p.z], scale: r, rot: [b.angle.cos(), b.angle.sin()], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0; 4], extra: [0; 4] }); }
            }
            if b.lit && s.halo > 0.6 && s.env.night > 0.05 && px > 3.0 && !matches!(b.kind, Kind::Wall | Kind::Mill | Kind::Granary) {
                let late = hash01(b.seed as i32, 3, 8);
                let on = smooth(late * 0.5, late * 0.5 + 0.12, s.env.night);
                let d = vec2(b.angle.cos(), b.angle.sin()) * b.kind.half() * 0.8;
                self.sprites.push(Sprite::new(p + vec3(d.x, 0.45, d.y), b.kind.half() * 1.15, lamp_of(b) * 1.5, 0.30 * on * s.halo, Pic::Glow).light());
            }
            self.drawn.buildings += 1;
        }
    }

    fn people(&mut self, s: &Shot, open: &[u8], people: &[PersonView]) {
        let clock = s.clock;
        for p in people {
            if p.flags & pf::AFLOAT != 0 || open[s.ground.chunk_at(p.pos)] != 3 { continue; }
            let q = p.prev.lerp(p.pos, s.alpha);
            let here = s.ground.here(q);
            let mut at = vec3(q.x, here.surface(), q.y);
            if !s.view.sees(at, 1.0) { continue; }
            let px = s.view.wide_px(at);
            if px < 3.2 { continue; }
            // Figures shrink more slowly than the land, so that a crowd stays readable from above.
            let grow = (7.5 / (px * 0.42)).clamp(1.0, 2.1) * smooth(3.2, 4.6, px);
            let fighter = p.flags & pf::FIGHTER != 0;
            let child = p.flags & pf::CHILD != 0;
            let far = px < 24.0;
            let seed = p.seed;
            let id = if far { s.lib.person_far(p.culture, fighter) } else { s.lib.person(p.culture, p.flags & pf::FEMALE != 0, fighter && !child, p.epoch, px) };
            let size = grow * if child { 0.45 + 0.04 * p.age as f32 } else { 0.94 + (seed % 13) as f32 * 0.010 };
            let r = (seed >> 9 & 1023) as f32 * 0.0123;
            let mut swims = false;
            if p.act == Act::Sail { at.y = here.afloat(); } else { (at.y, swims) = here.footing(0.27 * size); if swims { at.y = here.afloat() - 0.015 * size; } }
            let moving = p.pos.distance_squared(p.prev) > 1e-6;
            let (act, rate) = match p.act {
                Act::Walk | Act::Carry | Act::Run if !moving => (Act::Stand, 1.4),
                Act::Walk | Act::Carry => (p.act, 9.5), Act::Run => (Act::Run, 14.0), Act::Chop | Act::Dig | Act::Hoe => (p.act, 5.2), Act::Hammer => (p.act, 8.0), Act::Fight => (p.act, 11.0), Act::Talk => (p.act, 3.2), a => (a, 1.4),
            };
            let rate = if swims { if moving { 5.0 } else { 2.4 } } else { rate };
            let tool = match act {
                _ if swims => 0,
                Act::Chop => bone::AXE, Act::Dig | Act::Hoe => bone::HOE, Act::Hammer => bone::HAMMER, Act::Fish => bone::ROD, Act::Carry => bone::SACK,
                _ if fighter && !child => match arm_of(p.culture, p.epoch, seed) { Arm::Blade => bone::BLADE, Arm::Bow => bone::BOW, Arm::Gun | Arm::Cannon => bone::GUN },
                Act::Shoot => if p.epoch >= 3 { bone::GUN } else { bone::BOW }, _ if p.flags & pf::LEADER != 0 => bone::STAFF, _ => 0,
            };
            let k = hue(p.hue);
            let mut flags = 0;
            if p.flags & pf::SICK != 0 { flags |= fl::SICK; }
            if p.flags & pf::GLOW != 0 { flags |= fl::GLOW; }
            if p.flags & pf::OLD != 0 { flags |= fl::OLD; }
            if s.focus == Focus::Person(p.id) { flags |= fl::PICKED; }
            let d = p.dir.normalize_or(Vec2::X);
            if act == Act::Sail { let boat = s.lib.misc(Misc::Boat); self.lists[boat].push(Inst { pos: [at.x, at.y - 0.01, at.z], scale: 1.15 * grow, rot: [d.x, d.y], cut: 1e6, phase: 0.0, tint: [k[0], k[1], k[2], 0], anim: [0, 0, seed as u8, 0], extra: [0; 4] }); }
            self.lists[id].push(Inst { pos: [at.x, at.y + if act == Act::Sail { 0.04 } else { 0.0 }, at.z], scale: size, rot: [d.x, d.y], cut: 1e6, phase: clock * rate * if child { 1.35 } else { 1.0 } + r, tint: [k[0], k[1], k[2], 0], anim: [if swims { SWIM } else { act as u8 }, tool, (seed >> 3) as u8, flags], extra: [0, (seed >> 13) as u8, 0, p.epoch.min(4) | (p.flags & pf::FEMALE != 0) as u8 * 8] });
            if fighter && !child && p.epoch >= 3 && arm_of(p.culture, p.epoch, seed) == Arm::Cannon && p.flags & pf::PARTY != 0 && px > 8.0 { let c = s.lib.misc(Misc::Cannon); let f = q + d * 0.34; self.lists[c].push(Inst { pos: [f.x, s.ground.surface(f), f.y], scale: grow, rot: [d.x, d.y], cut: 1e6, phase: 0.0, tint: [255, 255, 255, 0], anim: [0; 4], extra: [0; 4] }); }
            if s.env.night > 0.1 && px > 5.0 && torch(p) && !swims {
                let up = at + Vec3::Y * (0.56 * size) + vec3(-d.y, 0.0, d.x) * (0.11 * size);
                let k = s.env.night * (0.85 + 0.15 * (clock * 9.0 + r * 40.0).sin());
                if p.epoch < 4 { self.sprites.push(Sprite { add: 0.45, ..Sprite::new(up, 0.085 * size, vec3(8.0, 3.4, 0.6), 0.9 * k, Pic::Flame).along(Vec3::Y, 1.5) }); }
                self.sprites.push(Sprite::new(up, 0.20 * size, torch_light(p.epoch) * 2.6, 0.55 * k, Pic::Glow).light());
            }
            // Soft contact shadow keeps small figures on the ground.
            if swims {
                // Foam around the body and a short wake behind it.
                if px > 7.0 && s.halo > 0.6 {
                    let light = (s.env.sun_col * s.env.sun.y.max(0.15) * 0.45 + s.env.sky) * 0.9;
                    let beat = 0.5 + 0.5 * (clock * 5.0 + r).sin();
                    self.sprites.push(Sprite::new(at + Vec3::new(d.x * 0.10, 0.03, d.y * 0.10) * size, (0.25 + 0.03 * beat) * size, light, 0.55, Pic::Splash).flat().spin(r + clock * 0.6));
                    if moving { for i in 0..3 { let k = 0.26 + i as f32 * 0.20; self.sprites.push(Sprite::new(at + Vec3::new(-d.x * k, 0.02, -d.y * k) * size, (0.13 + 0.05 * i as f32) * size, light, 0.34 - 0.09 * i as f32, Pic::Mist).flat()); } }
                }
            }
            else if px > 9.0 && s.halo > 0.6 && act != Act::Sail { self.sprites.push(Sprite::shadow(at, s.env.sun, 0.17 * size, 0.62 * size, 0.62 * (1.0 - s.env.night * 0.55), s.ground)); }
            else if px > 9.0 && px < 60.0 { self.sprites.push(Sprite::new(at + Vec3::Y * 0.02, 0.17 * size, Vec3::ZERO, 0.34 * (1.0 - s.env.night * 0.6), Pic::Shadow).flat()); }
            self.drawn.people += 1;
        }
    }

    fn beasts(&mut self, s: &Shot, open: &[u8]) {
        for b in &s.frame.beasts {
            if open[s.ground.chunk_at(b.pos)] != 3 { continue; }
            let q = b.prev.lerp(b.pos, s.alpha);
            let here = s.ground.here(q);
            let mut at = vec3(q.x, here.surface(), q.y);
            if !s.view.sees(at, 1.0) { continue; }
            let px = s.view.wide_px(at);
            if px < 4.0 { continue; }
            let grow = (6.5 / (px * 0.5)).clamp(1.0, 1.9) * smooth(4.0, 5.5, px);
            let swims;
            (at.y, swims) = here.footing(0.30 * b.size * grow);
            let moving = b.pos.distance_squared(b.prev) > 1e-6;
            let (act, rate) = match b.act { Act::Run if moving => (Act::Run, 15.0), Act::Walk if moving => (Act::Walk, 8.0), Act::Graze => (Act::Graze, 1.2), Act::Fight => (Act::Run, 12.0), _ => (Act::Stand, 1.0) };
            let d = b.dir.normalize_or(Vec2::X);
            self.lists[s.lib.beast(b.kind, px)].push(Inst { pos: at.to_array(), scale: b.size * grow, rot: [d.x, d.y], cut: 1e6, phase: s.clock * rate + (b.seed & 255) as f32, tint: { let c = models::coat(b.kind, b.seed); [c[0], c[1], c[2], 0] }, anim: [act as u8, 0, b.seed as u8, if s.focus == Focus::Beast(b.id) { fl::PICKED } else { 0 }], extra: [0, (b.seed >> 8) as u8, 0, 0] });
            if swims {}
            else if px > 9.0 && s.halo > 0.6 { self.sprites.push(Sprite::shadow(at, s.env.sun, 0.27 * b.size * grow, 0.55 * b.size * grow, 0.60 * (1.0 - s.env.night * 0.55), s.ground)); }
            else if px > 9.0 && px < 60.0 { self.sprites.push(Sprite::new(at + Vec3::Y * 0.02, 0.26 * b.size * grow, Vec3::ZERO, 0.32 * (1.0 - s.env.night * 0.6), Pic::Shadow).flat()); }
            self.drawn.beasts += 1;
        }
    }

    fn parties(&mut self, s: &Shot) {
        for p in &s.frame.parties {
            let at = s.ground.place(p.pos);
            if !s.view.sees(at, 6.0) { continue; }
            let px = s.view.wide_px(at);
            let k = hue(p.hue);
            let d = p.dir.normalize_or(Vec2::X);
            let side = vec2(-d.y, d.x);
            let inst = |q: Vec2, y: f32, scale: f32| Inst { pos: [q.x, y, q.y], scale, rot: [d.x, d.y], cut: 1e6, phase: s.clock * 2.0 + q.x, tint: [k[0], k[1], k[2], 0], anim: [0, 0, p.id.0 as u8, 0], extra: [0; 4] };
            if p.afloat {
                let n = (p.n as usize).div_ceil(12).clamp(1, 6);
                let grow = (9.0 / px).clamp(1.0, 2.2);
                // Water under the keel, from bow to stern.
                let keel = |q: Vec2| [-0.75, 0.0, 0.75].iter().map(|u| s.ground.water(q + d * (u * grow)).1).fold(f32::MAX, f32::min);
                for i in 0..n {
                    // Side by side where there is room for it, else one behind the other. Whoever has no water yet has not put to sea.
                    let (row, right) = ((i / 2) as f32, (i % 2) as f32);
                    let berth = |f: f32| p.pos - d * (row * 2.3 + right * 1.15 * (1.0 - f)) + side * ((right - 0.5) * 1.7 * f * (n > 1) as u8 as f32);
                    let mut f = 1.0;
                    if keel(berth(f)) < 0.35 { let mut step = 0.5; f = 0.0; for _ in 0..5 { if keel(berth(f + step)) >= 0.35 { f += step; } step *= 0.5; } }
                    let q = berth(f);
                    let size = if i == 0 { 1.0 } else { smooth(0.12, 0.35, keel(q)) };
                    if size > 0.0 { self.lists[s.lib.ship(p.epoch)].push(inst(q, s.ground.water(q).0 + (s.clock * 1.7 + i as f32 * 2.0).sin() * 0.03, grow * size)); }
                }
                continue;
            }
            match p.errand {
                Errand::Settle | Errand::Move | Errand::Refuge => { let n = (p.n as usize / 7).clamp(1, 5); let id = s.lib.misc(Misc::Cart); for i in 0..n { let q = p.pos - d * (0.9 + i as f32 * 1.5) + side * 0.95 * if i % 2 == 0 { 1.0 } else { -1.0 }; self.lists[id].push(inst(q, s.ground.surface(q), (8.0 / px).clamp(1.0, 2.0))); } }
                _ => { let id = s.lib.misc(Misc::Standard); let n = (p.n as usize / 14).clamp(1, 4); for i in 0..n { let q = p.pos + d * 0.3 + side * ((i as f32 - (n as f32 - 1.0) * 0.5) * 1.3); self.lists[id].push(inst(q, s.ground.surface(q), (15.0 / px).clamp(1.0, 3.2))); } }
            }
        }
    }

}

impl Lamps {
    /// Lamps and fires that stay long enough to be painted into remembered pictures.
    pub fn steady(&self) -> &[[f32; 3]] { if self.still.is_empty() { &self.light } else { &self.still } }
    /// Whether something in a square of land flashes now or did so in the last frame.
    pub fn flashes(&self, at: Vec2, size: f32) -> bool { self.struck.iter().any(|&(p, r)| p.distance_squared(p.clamp(at, at + size)) < r * r) }
    /// Paints the glow of windows, fires and molten rock into the light map. A few times per second is enough.
    fn paint(&mut self, s: &Shot) {
        let (w, h) = (s.ground.map.w, s.ground.map.h);
        self.new = false;
        let quick = !self.glows.is_empty() || self.glowed;
        self.glowed = !self.glows.is_empty();
        self.struck.drain(..self.gone);
        self.gone = self.struck.len();
        self.struck.extend(self.glows.iter().map(|g| (g.0, g.1 + 1.0)));
        let ease = 1.0 - (-(s.env.time - self.last).abs() * 9.0).exp();
        self.last = s.env.time;
        if !self.going.is_empty() {
            self.new = true;
            let (light, goal) = (&mut self.light, &self.goal);
            self.going.retain(|&c| {
                let (l, g) = (&mut light[c as usize], goal[c as usize]);
                let left = (0..3).fold(0.0f32, |m, i| m.max((g[i] - l[i]).abs()));
                if left < 0.004 { *l = g; return false; }
                for i in 0..3 { l[i] += (g[i] - l[i]) * ease; }
                true
            });
        }
        if self.light.len() == w * h && (s.env.time - self.at).abs() < if quick { 0.03 } else { 0.14 } { return; }
        // By day, with nothing on fire, there is nothing to paint.
        let shines = quick || s.env.night > 0.02 || !s.frame.fires.is_empty() || !s.frame.lava.is_empty();
        if self.light.len() == w * h && !shines && !self.lit { return; }
        self.lit = shines;
        self.at = s.env.time;
        self.new = true;
        self.goal.clear();
        self.goal.resize(w * h, [0.0; 3]);
        let light = &mut self.goal;
        let splat = |light: &mut Vec<[f32; 3]>, p: Vec2, r: f32, k: Vec3| {
            let (x0, x1) = ((p.x - r).max(0.0) as usize, ((p.x + r) as usize).min(w - 1));
            let (y0, y1) = ((p.y - r).max(0.0) as usize, ((p.y + r) as usize).min(h - 1));
            for y in y0..=y1 { for x in x0..=x1 { let d = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(p) / r; if d < 1.0 { let f = (1.0 - d * d).powi(2); let l = &mut light[y * w + x]; l[0] += k.x * f; l[1] += k.y * f; l[2] += k.z * f; } } }
        };
        let night = s.env.night;
        let t = s.env.time;
        if night > 0.02 {
            for b in &s.frame.buildings {
                if !b.lit { continue; }
                // Not everybody goes to bed at the same time.
                let late = hash01(b.seed as i32, 3, 8);
                let on = smooth(late * 0.5, late * 0.5 + 0.12, night);
                let (r, k) = match b.kind { Kind::Hall => (6.5, 1.1), Kind::House => (3.6, 0.62), Kind::Market | Kind::Shrine | Kind::Factory => (5.2, 0.9), Kind::Wall | Kind::Mill | Kind::Granary => continue, _ => (4.0, 0.6) };
                let col = lamp_of(b);
                let d = vec2(b.angle.cos(), b.angle.sin());
                splat(light, b.pos + d * b.kind.half(), r, col * k * on * (0.93 + 0.07 * (t * 2.0 + b.seed as f32).sin()));
            }
        }
        // Armies and wanderers find their way by torches.
        if night > 0.1 {
            for p in &s.frame.people { if torch(p) { splat(light, p.prev.lerp(p.pos, s.alpha), 3.4, torch_light(p.epoch) * 0.62 * night); } }
        }
        // Many small lamps together do not make a floodlight.
        if night > 0.02 { for l in light.iter_mut() { for v in l { *v = *v * 1.12 / (1.0 + *v * 0.62); } } }
        for &(c, f) in &s.frame.fires { let p = s.ground.map.center(c as usize); let k = f as f32 / 255.0; if (c + (t * 9.0) as u32) % 3 != 0 || s.frame.fires.len() < 400 { splat(light, p, 4.6, vec3(1.0, 0.42, 0.12) * k * 0.55 * (0.8 + 0.2 * (t * 11.0 + c as f32).sin())); } }
        for &(c, l) in &s.frame.lava { splat(light, s.ground.map.center(c as usize), 3.4, vec3(1.0, 0.30, 0.06) * sat(l * 1.4) * 0.65); }
        // Whoever fights is lit from many sides at once.
        for p in &s.frame.parties { if night > 0.1 && !p.afloat { let r = 4.2 + if p.fighting { (p.n as f32).sqrt() * 0.55 } else { 0.0 }; splat(light, p.pos, r, torch_light(p.epoch) * if p.fighting { 0.95 } else { 0.55 } * night); } }
        self.still.clear();
        if !self.glows.is_empty() { self.still.extend_from_slice(light); }
        for &(p, r, k) in &self.glows { splat(light, p, r, k); }
        // Flashes come at once, and where every point is drawn each time nothing else has to wait either.
        self.going.clear();
        if quick || s.view.fine <= 1.0 || self.light.len() != w * h { std::mem::swap(&mut self.light, &mut self.goal); return; }
        for (c, (l, g)) in self.light.iter().zip(&self.goal).enumerate() { if l != g { self.going.push(c as u32); } }
    }
}
/// One in five of those who are on the way together carries a light.
fn torch(p: &PersonView) -> bool { p.flags & pf::PARTY != 0 && p.flags & (pf::CHILD | pf::AFLOAT) == 0 && p.seed % 5 == 2 }
fn torch_light(epoch: u8) -> Vec3 { if epoch >= 4 { vec3(1.0, 0.86, 0.58) } else { vec3(1.0, 0.55, 0.22) } }
/// Colour of the lamps people burn: resin, tallow, mushrooms or electricity.
fn lamp_of(b: &BuildingView) -> Vec3 { if b.culture == Culture::Yrven { vec3(0.55, 0.95, 0.72) } else if b.epoch >= 4 { vec3(1.0, 0.86, 0.58) } else if b.culture == Culture::Skarn { vec3(1.0, 0.50, 0.18) } else { vec3(1.0, 0.62, 0.28) } }
