//! The eye above the table: a long lens looking down at an angle that flattens as it comes closer.
use super::ground::Ground;
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3, vec4};
use mundarium_sim::util::{lerp, smooth};

pub const FOV: f32 = 0.52;
/// No mountain is higher than this above its surroundings.
const HIGHEST: f32 = 48.0;
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub at: Vec2,
    /// Height of the point looked at, follows the land slowly.
    pub lift: f32,
    /// How far above the ground that point lies: a colossus is looked in the chest, not at its feet.
    pub chest: f32,
    pub dist: f32,
    pub yaw: f32,
    /// Player's own change of the angle, added to the natural one.
    pub tilt: f32,
    /// Extra angle with which the eye looks over a hill that stands too close.
    pub rise: f32,
    /// The same for a hill further away, which would hide the place looked at.
    pub over: f32,
    pub size: Vec2,
}
#[derive(Clone, Copy)]
pub struct View { /** Points of the window for one drawn point, in a row or in a column. */ pub fine: f32, /** The same as far as the ground is concerned, which may be plainer. */ pub land: f32, pub vp: Mat4, pub inv: Mat4, pub eye: Vec3, pub fwd: Vec3, pub right: Vec3, pub up: Vec3, pub size: Vec2, pub near: f32, pub far: f32, pub scale: f32, pub planes: [Vec4; 6] }

/// A view that will be needed in a moment, so that the ground can be painted before the eye gets there.
pub struct Ahead { pub view: View, pub at: Vec2, pub dist: f32, /** Where a flight will be before long, on its way to the view above. */ pub way: Option<(View, Vec2, f32)>, /** The eye is about to arrive: sharp shadows belong there now. */ pub soon: bool, /** The eye rests, and nothing is in a hurry. */ pub still: bool, /** The world rushes past: whatever can wait has to. */ pub rush: bool }

pub fn persp(fov: f32, aspect: f32, n: f32, f: f32) -> Mat4 {
    let k = 1.0 / (fov * 0.5).tan();
    // Depth grows from 0 at the near plane to 1 at the far one.
    Mat4::from_cols(vec3(k / aspect, 0., 0.).extend(0.0), vec3(0., k, 0.).extend(0.0), vec3(0., 0., f / (n - f)).extend(-1.0), vec3(0., 0., n * f / (n - f)).extend(0.0))
}
pub fn look(eye: Vec3, fwd: Vec3, up: Vec3) -> Mat4 {
    let r = fwd.cross(up).normalize();
    let u = r.cross(fwd);
    Mat4::from_cols(vec3(r.x, u.x, -fwd.x).extend(0.0), vec3(r.y, u.y, -fwd.y).extend(0.0), vec3(r.z, u.z, -fwd.z).extend(0.0), vec3(-r.dot(eye), -u.dot(eye), fwd.dot(eye)).extend(1.0))
}
pub fn ortho(w: f32, h: f32, n: f32, f: f32) -> Mat4 { Mat4::from_cols(vec3(2.0 / w, 0., 0.).extend(0.0), vec3(0., 2.0 / h, 0.).extend(0.0), vec3(0., 0., 1.0 / (n - f)).extend(0.0), vec3(0., 0., n / (n - f)).extend(1.0)) }

impl Camera {
    pub const NEAR: f32 = 9.0;
    pub fn new(map: Vec2) -> Camera { let mut c = Camera { at: map * 0.5, lift: 0.0, chest: 0.0, dist: 100.0, yaw: 0.0, tilt: 0.0, rise: 0.0, over: 0.0, size: map }; c.dist = c.farthest(); c }
    /// Distance from which the whole cabinet fits into the picture.
    pub fn farthest(&self) -> f32 { self.size.max_element() * 2.30 }
    /// 0 close to the ground, 1 above the whole continent.
    pub fn zoom(&self) -> f32 { ((self.dist / Self::NEAR).ln() / (self.farthest() / Self::NEAR).ln()).clamp(0.0, 1.0) }
    pub fn pitch(&self) -> f32 { (lerp(0.56, 1.02, smooth(0.0, 1.0, self.zoom())) + self.tilt + self.rise.max(self.over)).clamp(0.30, 1.45) }
    pub fn view(&self, screen: Vec2) -> View { self.wide(screen, 1.0) }
    /// The same view with a wider rim: what lies just outside the picture belongs to it as well.
    pub fn wide(&self, screen: Vec2, rim: f32) -> View {
        let (p, y) = (self.pitch(), self.yaw);
        let fwd = vec3(y.sin() * p.cos(), -p.sin(), -y.cos() * p.cos());
        let eye = vec3(self.at.x, self.lift, self.at.y) - fwd * self.dist;
        let right = vec3(y.cos(), 0.0, y.sin());
        let up = right.cross(fwd);
        let (near, far) = ((self.dist * 0.045).clamp(0.5, 40.0), self.dist * 2.6 + 160.0);
        let vp = persp(FOV * rim, screen.x / screen.y, near, far) * look(eye, fwd, Vec3::Y);
        View { fine: 1.0, land: 1.0, vp, inv: vp.inverse(), eye, fwd, right, up, size: screen, near, far, scale: screen.y / (2.0 * (FOV * 0.5).tan()), planes: planes(&vp) }
    }
    /// Keeps the point of interest on the map and the eye above the mountains.
    pub fn settle(&mut self, g: &Ground, dt: f32) {
        self.dist = self.dist.clamp(Self::NEAR, self.farthest());
        let slack = lerp(2.0, 0.5 * self.size.min_element(), smooth(0.75, 1.0, self.zoom()));
        self.at = self.at.clamp(Vec2::splat(slack), (self.size - slack).max(Vec2::splat(slack)));
        if self.zoom() > 0.93 { self.at = self.at.lerp(self.size * 0.5, (dt * 2.5).min(1.0) * smooth(0.93, 1.0, self.zoom())); }
        self.lift += (self.level(g) - self.lift) * (1.0 - (-dt * 3.0).exp());
        self.over += (self.hidden(g) - self.over) * (1.0 - (-dt * 1.6).exp());
        self.rise += (self.steep(g) - self.rise) * (1.0 - (-dt * 5.0).exp());
        self.lift += self.short(g).max(0.0);
    }
    /// The view as it will be once everything has come to rest.
    pub fn settled(mut self, g: &Ground) -> Camera { for _ in 0..3 { self.settle(g, 10.0); } self }
    /// Height of the place looked at.
    fn level(&self, g: &Ground) -> f32 { g.mean_level(self.at, (self.dist * 0.08).min(12.0)).max(0.0) * smooth(1.0, 0.6, self.zoom()) + 0.25 + self.chest - self.size.y * 0.055 * smooth(0.86, 1.0, self.zoom()) }
    /// Extra angle needed not to fly through hills, nor so close to one that it would be cut open: the eye looks down more
    /// steeply, and only if that is not enough it goes higher. Land may rise under the hand of the player while they watch.
    fn steep(&self, g: &Ground) -> f32 {
        let mut rise = 0.0;
        while rise < 0.9 && (Camera { rise, over: 0.0, ..*self }).short(g) > 0.0 { rise += 0.06; }
        rise
    }
    /// Extra angle needed so that no hill stands between the eye and the place it looks at with most of its surroundings.
    pub fn hidden(&self, g: &Ground) -> f32 {
        let near = smooth(0.80, 0.62, self.zoom());
        if near <= 0.0 { return 0.0; }
        let plain = Camera { rise: 0.0, over: 0.0, ..*self }.pitch();
        let (back, side) = (vec2(-self.yaw.sin(), self.yaw.cos()), vec2(self.yaw.cos(), self.yaw.sin()));
        // Beyond this even the highest mountain is below the line of sight.
        let far = (HIGHEST / plain.tan()).min(self.dist);
        let needed = |p: Vec2| -> f32 {
            let foot = g.surface(p) + 0.35 + self.chest;
            let (mut slope, mut s) = (0.0f32, 0.9);
            while s < far {
                let q = p + back * s;
                if q.x < 0.0 || q.y < 0.0 || q.x > self.size.x || q.y > self.size.y { break; }
                slope = slope.max((g.height(q) - foot) / s);
                s += 0.45 + s * 0.03;
            }
            slope.atan()
        };
        let r = (self.dist * 0.10).min(9.0);
        let mut round = [side, -side, back, -back].map(|d| needed((self.at + d * r).clamp(Vec2::ZERO, self.size)));
        round.sort_by(f32::total_cmp);
        (needed(self.at).max(round[2]) + 0.08 - plain).clamp(0.0, 0.85) * near
    }
    /// How much too low the eye is for the land in front of it, which has to stay beyond the nearest plane.
    fn short(&self, g: &Ground) -> f32 {
        let v = self.view(vec2(16.0, 9.0));
        let (sp, cp) = self.pitch().sin_cos();
        let (eye, ahead, side) = (vec2(v.eye.x, v.eye.z), vec2(self.yaw.sin(), -self.yaw.cos()), vec2(self.yaw.cos(), self.yaw.sin()));
        let room = v.near * 1.1 + 0.6;
        let look = |along: i32, across: i32| {
            let mut worst = f32::MIN;
            for i in 0..=along {
                let s = room * (i as f32 / along as f32 * (1.0 / cp.max(0.3) + 0.3) - 0.3);
                for j in -across..=across {
                    let q = eye + ahead * s + side * (j as f32 / across as f32 * 0.6 * room);
                    if q.x < 0.0 || q.y < 0.0 || q.x > self.size.x || q.y > self.size.y { continue; }
                    worst = worst.max(g.height(q) + ((room - s * cp) / sp).max(0.0) - v.eye.y);
                }
            }
            worst
        };
        // Between a few places a steep peak would be missed, so where the land is close, there are many.
        let rough = look(8, 1);
        if rough < -4.0 * room { rough } else { look(24, 8) }
    }
}
/// The six sides of what a view sees, facing in.
fn planes(vp: &Mat4) -> [Vec4; 6] {
    let m = vp.transpose();
    let (r0, r1, r2, r3) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| p / p.truncate().length())
}
impl View {
    /// The same picture with only every `n`th point of every `n`th row, starting from the point `at`. Drawn again from all
    /// other starts, it gives every point of the full picture.
    pub fn every(&self, n: usize, at: Vec2) -> View {
        let k = n as f32;
        let size = (self.size / k).ceil();
        let part = self.size / (size * k);
        let off = (0.5 - (at + 0.5) / k) / size * 2.0;
        let bend = Mat4::from_cols(vec4(part.x, 0.0, 0.0, 0.0), vec4(0.0, part.y, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(part.x + off.x - 1.0, 1.0 - part.y - off.y, 0.0, 1.0));
        let vp = bend * self.vp;
        View { fine: k, land: k, vp, inv: vp.inverse(), size, scale: self.scale / k, planes: planes(&vp), ..*self }
    }
    /// Size in pixels of the window of one unit at a point.
    pub fn wide_px(&self, p: Vec3) -> f32 { self.px(p) * self.fine }
    /// Pixel position and distance along the view direction.
    pub fn project(&self, p: Vec3) -> Option<(Vec2, f32)> {
        let q = self.vp * p.extend(1.0);
        if q.w < self.near { return None; }
        Some((vec2((q.x / q.w * 0.5 + 0.5) * self.size.x, (0.5 - q.y / q.w * 0.5) * self.size.y), q.w))
    }
    pub fn ray(&self, px: Vec2) -> Vec3 { let n = vec2(px.x / self.size.x * 2.0 - 1.0, 1.0 - px.y / self.size.y * 2.0); let a = self.inv * vec3(n.x, n.y, 1.0).extend(1.0); (a.truncate() / a.w - self.eye).normalize() }
    pub fn sees(&self, c: Vec3, r: f32) -> bool { self.planes.iter().all(|p| p.truncate().dot(c) + p.w > -r) }
    /// Size in pixels of one unit at a point.
    pub fn px(&self, p: Vec3) -> f32 { self.scale / (p - self.eye).dot(self.fwd).max(self.near) }
}
