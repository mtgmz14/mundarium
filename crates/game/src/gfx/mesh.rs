//! Meshes made of code. Everything visible in the world is built here from a handful of solid shapes.
use bytemuck::{Pod, Zeroable};
use glam::{Affine3A, Quat, Vec2, Vec3, vec3};

/// What a surface is made of; decides how it reacts to light, season and night.
pub mod mat {
    pub const PLAIN: u8 = 0;
    /// Takes the colour of the state's banner.
    pub const BANNER: u8 = 1;
    /// Dark glass by day, lit from inside at night.
    pub const WINDOW: u8 = 2;
    /// Leaves: change with the season and sway in the wind.
    pub const LEAF: u8 = 3;
    /// Glows by itself.
    pub const GLOW: u8 = 4;
    pub const METAL: u8 = 5;
    /// Cloth and skin vary from person to person.
    pub const CLOTH: u8 = 6;
    pub const SKIN: u8 = 7;
    /// Needles stay green all year.
    pub const NEEDLE: u8 = 8;
    pub const HAIR: u8 = 9;
    /// Patterns that appear when the eye comes close.
    pub const THATCH: u8 = 10;
    pub const TILE: u8 = 11;
    pub const STONE: u8 = 12;
    /// Boards, and sheets of metal folded together at their edges.
    pub const PLANK: u8 = 13;
    /// Grass growing on a roof.
    pub const TURF: u8 = 14;
    /// Broad leaves that stay on the tree all the year.
    pub const EVER: u8 = 15;
}
/// Moving parts. The same numbers are understood by the shader and by the software renderer.
pub mod bone {
    pub const BODY: u8 = 0; pub const HEAD: u8 = 1; pub const ARM_L: u8 = 2; pub const ARM_R: u8 = 3; pub const LEG_L: u8 = 4; pub const LEG_R: u8 = 5;
    /// Tools live in the right hand; only the one in use is drawn.
    pub const AXE: u8 = 6; pub const HOE: u8 = 7; pub const HAMMER: u8 = 8; pub const BLADE: u8 = 9; pub const BOW: u8 = 10; pub const GUN: u8 = 11; pub const ROD: u8 = 12; pub const SACK: u8 = 13; pub const STAFF: u8 = 14;
    pub const SAILS: u8 = 16;
    pub const FORE_L: u8 = 17; pub const FORE_R: u8 = 18; pub const HIND_L: u8 = 19; pub const HIND_R: u8 = 20; pub const NECK: u8 = 21;
    /// A wheel on an axle along z, and what goes round with its pin without turning. Which way it stands is told instead of a tool.
    pub const WHEEL: u8 = 22; pub const CRANK: u8 = 23;
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, PartialEq)]
pub struct Vertex { pub pos: [f32; 3], pub normal: [i8; 4], pub color: [u8; 4], /** Joint the bone turns around, in 1/60 of a unit. The last number tells how far the building of a thing has to be until this part of it is begun, in 1/16. */ pub joint: [i8; 4] }

#[derive(Clone, Default)]
pub struct Mesh { pub verts: Vec<Vertex>, pub index: Vec<u32>, pub height: f32, pub radius: f32, /** Branches of a tree, from where to where and how thick: they throw a shadow of their own when the leaves are gone. */ pub twigs: Vec<(Vec3, Vec3, f32)>, /** Where smoke comes out: the tops of chimneys. */ pub vents: Vec<Vec3> }

/// A colour, or a colour with the pattern of its material.
pub trait Paint: Copy { fn paint(self) -> (u32, u8); }
impl Paint for u32 { fn paint(self) -> (u32, u8) { (self, mat::PLAIN) } }
impl Paint for (u32, u8) { fn paint(self) -> (u32, u8) { self } }

pub struct Builder { tris: Vec<[Vertex; 3]>, stack: Vec<Affine3A>, now: Affine3A, col: [u8; 3], mat: u8, bone: u8, joint: Vec3, seed: u32, /** Meant for the middle distance: round things get fewer sides, trifles are left out. */ pub simple: bool, /** Beams from here on are branches of a tree. */ pub grown: bool, twigs: Vec<(Vec3, Vec3, f32)>, vents: Vec<Vec3> }

impl Default for Builder { fn default() -> Self { Builder { tris: vec![], stack: vec![], now: Affine3A::IDENTITY, col: [200; 3], mat: 0, bone: 0, joint: Vec3::ZERO, seed: 1, simple: false, grown: false, twigs: vec![], vents: vec![] } } }

/// See `Vertex::joint`. A part is there a little late rather than too early, when it would lie flat on what is below it.
fn moment(t: f32) -> i8 { (t * 16.0).ceil().clamp(-128.0, 127.0) as i8 }
fn pack(n: Vec3) -> [i8; 3] { let n = n.normalize_or(Vec3::Y) * 127.0; [n.x as i8, n.y as i8, n.z as i8] }

impl Builder {
    pub fn col(&mut self, k: impl Paint) -> &mut Self { let (hex, m) = k.paint(); self.col = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]; self.mat = m; self }
    pub fn mat(&mut self, m: u8) -> &mut Self { self.mat = m; self }
    /// Following parts belong to a bone that turns around `joint`.
    pub fn bone(&mut self, b: u8, joint: Vec3) -> &mut Self { self.bone = b; self.joint = self.now.transform_point3(joint); self }
    pub fn rest(&mut self) -> &mut Self { self.bone = bone::BODY; self }
    pub fn at(&mut self, t: Vec3, yaw: f32, f: impl FnOnce(&mut Self)) -> &mut Self { self.with(Affine3A::from_rotation_translation(Quat::from_rotation_y(-yaw), t), f) }
    pub fn with(&mut self, m: Affine3A, f: impl FnOnce(&mut Self)) -> &mut Self { self.stack.push(self.now); self.now *= m; f(self); self.now = self.stack.pop().unwrap(); self }
    pub fn scaled(&mut self, s: Vec3, f: impl FnOnce(&mut Self)) -> &mut Self { self.with(Affine3A::from_scale(s), f) }
    pub fn rnd(&mut self) -> f32 { self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223); (self.seed >> 8 & 0xffff) as f32 / 65535.0 }
    pub fn seed(&mut self, s: u32) -> &mut Self { self.seed = s | 1; self }
    /// Smoke comes out here.
    pub fn vent(&mut self, p: Vec3) -> &mut Self { self.vents.push(self.now.transform_point3(p)); self }

    /// Everything that `f` makes is there only from the moment that `at` tells for its place, see `Vertex::joint`.
    pub fn when(&mut self, at: impl Fn(Vec3) -> f32, f: impl FnOnce(&mut Self)) -> &mut Self {
        let from = self.tris.len();
        f(self);
        for t in &mut self.tris[from..] { let k = moment(at(t.iter().map(|v| Vec3::from_array(v.pos)).sum::<Vec3>() / 3.0)); for v in t { v.joint[3] = k; } }
        self
    }
    /// For whatever is built from the ground up: a part is begun when the line of building has come to its foot. A part is all
    /// that hangs together.
    pub fn rising(&mut self) -> &mut Self {
        fn top(up: &mut [usize], mut i: usize) -> usize { while up[i] != i { up[i] = up[up[i]]; i = up[i]; } i }
        let mut up: Vec<usize> = (0..self.tris.len()).collect();
        let mut corner: std::collections::HashMap<[i32; 3], usize> = Default::default();
        for i in 0..self.tris.len() { for v in self.tris[i] {
            let j = *corner.entry(v.pos.map(|x| (x * 1000.0).round() as i32)).or_insert(i);
            let (a, b) = (top(&mut up, i), top(&mut up, j));
            up[a] = b;
        } }
        let mut foot = vec![f32::MAX; self.tris.len()];
        for i in 0..self.tris.len() { let r = top(&mut up, i); for v in self.tris[i] { foot[r] = foot[r].min(v.pos[1]); } }
        for i in 0..self.tris.len() { let k = moment(foot[top(&mut up, i)]); for v in &mut self.tris[i] { v.joint[3] = k; } }
        self
    }

    fn vert(&self, p: Vec3, n: Vec3, shade: f32) -> Vertex {
        let n = pack(self.now.matrix3.inverse().transpose() * n);
        let c = self.col.map(|v| (v as f32 * shade).clamp(0.0, 255.0) as u8);
        Vertex { pos: self.now.transform_point3(p).to_array(), normal: [n[0], n[1], n[2], self.bone as i8], color: [c[0], c[1], c[2], self.mat], joint: { let j = self.joint * 60.0; [j.x as i8, j.y as i8, j.z as i8, 0] } }
    }
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3) -> &mut Self { let n = (b - a).cross(c - a); if n.length_squared() > 1e-10 { let t = [self.vert(a, n, 1.0), self.vert(b, n, 1.0), self.vert(c, n, 1.0)]; self.tris.push(t); } self }
    /// Corners in counter-clockwise order seen from outside.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> &mut Self { self.tri(a, b, c).tri(a, c, d) }
    fn smooth(&mut self, p: [Vec3; 3], n: [Vec3; 3], s: [f32; 3]) { let t = [self.vert(p[0], n[0], s[0]), self.vert(p[1], n[1], s[1]), self.vert(p[2], n[2], s[2])]; self.tris.push(t); }

    /// Box standing on `y`, centred in x and z, with a top scaled by `top`.
    pub fn block(&mut self, c: Vec3, size: Vec3, top: Vec2) -> &mut Self {
        let (x, z) = (size.x * 0.5, size.z * 0.5);
        let b = |sx: f32, sz: f32| c + vec3(sx * x, 0.0, sz * z);
        let t = |sx: f32, sz: f32| c + vec3(sx * x * top.x, size.y, sz * z * top.y);
        self.quad(b(1., 1.), b(1., -1.), t(1., -1.), t(1., 1.)).quad(b(-1., -1.), b(-1., 1.), t(-1., 1.), t(-1., -1.))
            .quad(b(-1., 1.), b(1., 1.), t(1., 1.), t(-1., 1.)).quad(b(1., -1.), b(-1., -1.), t(-1., -1.), t(1., -1.)).quad(t(-1., 1.), t(1., 1.), t(1., -1.), t(-1., -1.))
    }
    pub fn boxy(&mut self, c: Vec3, size: Vec3) -> &mut Self { self.block(c, size, Vec2::ONE) }
    /// Whatever stands on the ground goes on below it, for on a slope the ground falls away under one side of a house. The foot
    /// of a wall spreads by `flare` on the way down; `earth` gives it a colour of its own.
    pub fn rooted(&mut self, deep: f32, flare: f32, earth: Option<u32>) -> &mut Self {
        for i in 0..self.tris.len() {
            let t = self.tris[i];
            let p = t.map(|v| Vec3::from_array(v.pos));
            let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
            if n.y.abs() > 0.6 { continue; }
            for k in 0..3 {
                let (a, b) = (k, (k + 1) % 3);
                // Barrels and fences may do without.
                if p[a].y.abs() > 0.015 || p[b].y.abs() > 0.015 || p[a].distance(p[b]) < 0.19 { continue; }
                let out = vec3(n.x, 0.0, n.z).normalize_or(Vec3::X) * flare - Vec3::Y * deep;
                let mut foot = [t[b], t[a], t[a], t[b]];
                for (v, q) in foot.iter_mut().zip([p[b], p[a], p[a] + out, p[b] + out]) {
                    v.pos = q.to_array();
                    if let Some(c) = earth { v.color = [(c >> 16) as u8, (c >> 8) as u8, c as u8, mat::PLAIN]; }
                }
                self.tris.push([foot[0], foot[1], foot[2]]);
                self.tris.push([foot[0], foot[2], foot[3]]);
            }
        }
        self
    }
    /// Leaves out those surfaces made by `f` that lie above `y` as a whole, because something else covers them.
    pub fn below(&mut self, y: f32, f: impl FnOnce(&mut Self)) -> &mut Self {
        let from = self.tris.len();
        f(self);
        let back = self.now.inverse();
        let mut i = 0;
        self.tris.retain(|t| { i += 1; i <= from || t.iter().any(|v| back.transform_point3(Vec3::from_array(v.pos)).y < y) });
        self
    }
    /// Shows what is made by `f` from the inside as well, darker by `shade`: for walls that are still open at the top.
    pub fn lined(&mut self, shade: f32, f: impl FnOnce(&mut Self)) -> &mut Self {
        let from = self.tris.len();
        f(self);
        for i in from..self.tris.len() {
            let back = |v: Vertex| Vertex { normal: [-v.normal[0], -v.normal[1], -v.normal[2], v.normal[3]], color: [0, 1, 2, 3].map(|k| if k < 3 { (v.color[k] as f32 * shade) as u8 } else { v.color[k] }), ..v };
            let [a, b, c] = self.tris[i];
            // Glass and fire have no other side.
            if matches!(a.color[3], mat::WINDOW | mat::GLOW) { continue; }
            self.tris.push([back(a), back(c), back(b)]);
        }
        self
    }
    /// Beam between two points.
    pub fn beam(&mut self, a: Vec3, b: Vec3, w: f32) -> &mut Self {
        let d = b - a;
        let l = d.length();
        if l < 1e-4 { return self; }
        if self.grown { self.twigs.push((self.now.transform_point3(a), self.now.transform_point3(b), w)); }
        let m = Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, d / l), a);
        self.with(m, |s| { s.boxy(Vec3::ZERO, vec3(w, l, w)); })
    }
    /// Limb between two points that grows thinner from `r0` to `r1`; `flat` is its width sideways compared with its height.
    pub fn limb(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, flat: f32, n: usize) -> &mut Self {
        let d = b - a;
        let l = d.length();
        if l < 1e-4 { return self; }
        let m = Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, d / l), a) * Affine3A::from_scale(vec3(1.0, 1.0, flat));
        self.with(m, |s| { s.lathe(Vec3::ZERO, n, &[(r0 * 0.75, -r0 * 0.35), (r0, 0.0), (r1, l), (r1 * 0.6, l + r1 * 0.45), (0.0, l + r1 * 0.6)], true); })
    }
    /// The same in one straight piece with open ends, for what begins and ends inside something else.
    pub fn pipe(&mut self, a: Vec3, b: Vec3, r0: f32, r1: f32, flat: f32, n: usize) -> &mut Self {
        let d = b - a;
        let l = d.length();
        if l < 1e-4 { return self; }
        let m = Affine3A::from_rotation_translation(Quat::from_rotation_arc(Vec3::Y, d / l), a) * Affine3A::from_scale(vec3(1.0, 1.0, flat));
        self.with(m, |s| { s.lathe(Vec3::ZERO, n, &[(r0, 0.0), (r1, l)], true); })
    }
    /// Roof with a ridge along z. The gable ends are filled with `wall`.
    pub fn gable(&mut self, c: Vec3, w: f32, l: f32, h: f32, eave: f32, roof: impl Paint, wall: impl Paint) -> &mut Self {
        let (x, z) = (w * 0.5, l * 0.5);
        let drop = eave * h / x.max(0.01);
        let (xe, ze) = (x + eave, z + eave * 0.8);
        let p = |x: f32, y: f32, z: f32| c + vec3(x, y, z);
        self.col(wall).tri(p(-x, 0., z), p(x, 0., z), p(0., h, z)).tri(p(x, 0., -z), p(-x, 0., -z), p(0., h, -z));
        let th = 0.05;
        self.col(roof);
        for s in [1.0f32, -1.0] {
            let (a, b, c2, d) = (p(s * xe, -drop, ze), p(s * xe, -drop, -ze), p(0., h, -ze), p(0., h, ze));
            let up = vec3(0.0, th, 0.0);
            if s > 0.0 { self.quad(a + up, b + up, c2 + up, d + up).quad(b, a, d, c2); } else { self.quad(b + up, a + up, d + up, c2 + up).quad(a, b, c2, d); }
            // Thickness along the eave and the gable edges.
            if s > 0.0 { self.quad(a, b, b + up, a + up).quad(d, a, a + up, d + up).quad(b, c2, c2 + up, b + up); } else { self.quad(b, a, a + up, b + up).quad(a, d, d + up, a + up).quad(c2, b, b + up, c2 + up); }
        }
        self
    }
    /// Roof sloping to all four sides; `ridge` is the length of the top edge along z.
    pub fn hip(&mut self, c: Vec3, w: f32, l: f32, h: f32, ridge: f32) -> &mut Self {
        let (x, z, r) = (w * 0.5, l * 0.5, ridge * 0.5);
        let p = |x: f32, y: f32, z: f32| c + vec3(x, y, z);
        self.quad(p(x, 0., z), p(x, 0., -z), p(0., h, -r), p(0., h, r)).quad(p(-x, 0., -z), p(-x, 0., z), p(0., h, r), p(0., h, -r));
        self.tri(p(-x, 0., z), p(x, 0., z), p(0., h, r)).tri(p(x, 0., -z), p(-x, 0., -z), p(0., h, -r)).quad(p(-x, 0., -z), p(x, 0., -z), p(x, 0., z), p(-x, 0., z))
    }
    /// Surface of revolution through `(radius, height)` points.
    pub fn lathe(&mut self, c: Vec3, n: usize, profile: &[(f32, f32)], round: bool) -> &mut Self {
        let n = if self.simple && n > 5 { (n * 2).div_ceil(3) } else { n };
        let dir = |i: usize| { let a = i as f32 / n as f32 * std::f32::consts::TAU; vec3(a.cos(), 0.0, a.sin()) };
        for k in 0..profile.len() - 1 {
            let ((r0, y0), (r1, y1)) = (profile[k], profile[k + 1]);
            let slope = vec3(y1 - y0, r0 - r1, 0.0);
            for i in 0..n {
                let (a, b) = (dir(i), dir(i + 1));
                let q = |d: Vec3, r: f32, y: f32| c + d * r + Vec3::Y * y;
                let nn = |d: Vec3| d * slope.x + Vec3::Y * slope.y;
                let (na, nb) = if round { (nn(a), nn(b)) } else { let m = nn((a + b) * 0.5); (m, m) };
                if r0 > 1e-4 { self.smooth([q(a, r0, y0), q(a, r1, y1), q(b, r0, y0)], [na, na, nb], [1.0; 3]); }
                if r1 > 1e-4 { self.smooth([q(b, r0, y0), q(a, r1, y1), q(b, r1, y1)], [nb, na, nb], [1.0; 3]); }
            }
        }
        self
    }
    /// A body round a bent middle line, from its front to its back. Every ring tells where its middle is, how far it reaches to the
    /// right, up and down. `paint` gets the number of a ring and of one of the `n` strips that run from end to end.
    pub fn loft(&mut self, rings: &[(Vec3, Vec3, Vec3, Vec3)], n: usize, paint: impl Fn(usize, usize) -> (u32, u8)) -> &mut Self {
        let last = rings.len() - 1;
        let at = |k: usize, j: usize| { let (c, side, up, down) = rings[k]; let (s, x) = ((j % n) as f32 / n as f32 * std::f32::consts::TAU).sin_cos(); c + side * x + if s > 0.0 { up } else { down } * s };
        let normal = |k: usize, j: usize| (at((k + 1).min(last), j) - at(k.saturating_sub(1), j)).cross(at(k, j + 1) - at(k, j + n - 1)).normalize_or(rings[k].2);
        for k in 0..last { for j in 0..n {
            self.col(paint(k, j));
            let q = [(k, j), (k + 1, j), (k + 1, j + 1), (k, j + 1)];
            let (p, m) = (q.map(|(k, j)| at(k, j)), q.map(|(k, j)| normal(k, j)));
            self.smooth([p[0], p[1], p[2]], [m[0], m[1], m[2]], [1.0; 3]);
            self.smooth([p[0], p[2], p[3]], [m[0], m[2], m[3]], [1.0; 3]);
        } }
        for (k, turn) in [(0, false), (last, true)] { self.col(paint(k.min(last - 1), n / 4)); for j in 0..n { if turn { self.tri(rings[k].0, at(k, j + 1), at(k, j)); } else { self.tri(rings[k].0, at(k, j), at(k, j + 1)); } } }
        self
    }
    /// A long body of gas along the x axis, from `-half` to `half`. `radius` tells how thick it is at a place between -1 and 1, and
    /// `paint` its colour there, for each of the `n` strips that run from end to end. Its underside is a little darker.
    pub fn skin(&mut self, half: f32, rings: usize, n: usize, radius: impl Fn(f32) -> f32, paint: impl Fn(f32, usize) -> (u32, u8)) -> &mut Self {
        use std::f32::consts::{PI, TAU};
        let at = |k: usize| -(k as f32 / rings as f32 * PI).cos();
        let step = 0.004;
        let slope = |u: f32| { let (a, b) = ((u - step).max(-1.0), (u + step).min(1.0)); (radius(b) - radius(a)) / ((b - a) * half) };
        let point = |k: usize, j: usize| { let (u, a) = (at(k), j as f32 / n as f32 * TAU); let r = radius(u); (vec3(u * half, a.sin() * r, a.cos() * r), vec3(-slope(u).clamp(-6.0, 6.0), a.sin(), a.cos()).normalize(), 0.90 + 0.10 * (a.sin() * 1.6).clamp(-1.0, 1.0)) };
        for k in 0..rings { for j in 0..n {
            self.col(paint((at(k) + at(k + 1)) * 0.5, j));
            let [a, b, c, d] = [point(k, j), point(k + 1, j), point(k + 1, j + 1), point(k, j + 1)];
            if radius(at(k + 1)) > 1e-3 { self.smooth([a.0, b.0, c.0], [a.1, b.1, c.1], [a.2, b.2, c.2]); }
            if radius(at(k)) > 1e-3 { self.smooth([a.0, c.0, d.0], [a.1, c.1, d.1], [a.2, c.2, d.2]); }
        } }
        self
    }
    pub fn cyl(&mut self, c: Vec3, r0: f32, r1: f32, h: f32, n: usize) -> &mut Self { self.lathe(c, n, &[(r0, 0.0), (r1, h)], true); if r1 > 0.01 { self.lathe(c, n, &[(r1, h), (0.0, h)], false); } self }
    pub fn dome(&mut self, c: Vec3, r: f32, h: f32, n: usize) -> &mut Self { let p: Vec<(f32, f32)> = (0..=4).map(|i| { let a = i as f32 / 4.0 * std::f32::consts::FRAC_PI_2; (r * a.cos(), h * a.sin()) }).collect(); self.lathe(c, n, &p, true) }
    /// Soft lump, for foliage and bodies. Lower parts are darker, which reads as depth.
    pub fn blob(&mut self, c: Vec3, r: Vec3, rings: usize, n: usize, rough: f32) -> &mut Self { self.lump(c, r, rings, n, rough, false) }
    /// The same of broken rock: flat faces with sharp edges between them.
    pub fn crag(&mut self, c: Vec3, r: Vec3, rings: usize, n: usize, rough: f32) -> &mut Self { self.lump(c, r, rings, n, rough, true) }
    fn lump(&mut self, c: Vec3, r: Vec3, rings: usize, n: usize, rough: f32, flat: bool) -> &mut Self {
        let (rings, n) = if self.simple { ((rings * 2 / 3).max(3), (n * 2).div_ceil(3)) } else { (rings, n) };
        let mut p = vec![vec![]; rings + 1];
        for (k, row) in p.iter_mut().enumerate() {
            let a = k as f32 / rings as f32 * std::f32::consts::PI;
            for i in 0..n {
                let b = (i as f32 + if k % 2 == 1 { 0.5 } else { 0.0 }) / n as f32 * std::f32::consts::TAU;
                let u = vec3(a.sin() * b.cos(), -a.cos(), a.sin() * b.sin());
                let k = if k == 0 || k == rings { 1.0 } else { 1.0 + (self.rnd() - 0.5) * rough };
                row.push((c + u * r * k, u / r, 0.72 + 0.28 * (u.y * 0.5 + 0.5).powf(0.8)));
            }
        }
        for k in 0..rings { for i in 0..n {
            let j = (i + 1) % n;
            let (a, b) = (&p[k], &p[k + 1]);
            // Rows are twisted by half a step, so the diagonal alternates.
            let quads = if k % 2 == 0 { [[a[i], b[i], a[j]], [a[j], b[i], b[j]]] } else { [[a[i], b[j], a[j]], [a[i], b[i], b[j]]] };
            for t in quads { if flat { self.tri(t[0].0, t[1].0, t[2].0); } else if (t[1].0 - t[0].0).cross(t[2].0 - t[0].0).length_squared() > 1e-9 { self.smooth([t[0].0, t[1].0, t[2].0], [t[0].1, t[1].1, t[2].1], [t[0].2, t[1].2, t[2].2]); } }
        } }
        self
    }
    /// Thin upright rectangle facing `yaw`, for windows, doors and signs.
    pub fn pane(&mut self, c: Vec3, yaw: f32, w: f32, h: f32) -> &mut Self {
        self.at(c, yaw, |s| { let z = w * 0.5; s.quad(vec3(0.0, 0.0, z), vec3(0.0, 0.0, -z), vec3(0.0, h, -z), vec3(0.0, h, z)); })
    }

    pub fn build(self) -> Mesh {
        let mut seen = std::collections::HashMap::<[u8; 24], u32>::new();
        let mut m = Mesh { twigs: self.twigs, vents: self.vents, ..Default::default() };
        for t in &self.tris { for v in t {
            let k: [u8; 24] = bytemuck::cast(*v);
            let i = *seen.entry(k).or_insert_with(|| { m.verts.push(*v); m.verts.len() as u32 - 1 });
            m.index.push(i);
            m.height = m.height.max(v.pos[1]);
            m.radius = m.radius.max(vec3(v.pos[0], 0.0, v.pos[2]).length());
        } }
        m
    }
}

/// `simple` asks for a model for the middle distance.
pub fn mesh_for(simple: bool, f: impl FnOnce(&mut Builder)) -> Mesh { let mut b = Builder { simple, ..Default::default() }; f(&mut b); b.build() }
pub fn mesh(f: impl FnOnce(&mut Builder)) -> Mesh { mesh_for(false, f) }
