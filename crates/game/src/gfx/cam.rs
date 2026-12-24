//! The eye above the table: a long lens looking down at an angle that flattens as it comes closer.
use super::ground::Ground;
use glam::{Mat4, Vec2, Vec3, Vec4, vec2, vec3};
use mundarium_sim::util::{lerp, smooth};

pub const FOV: f32 = 0.52;
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub at: Vec2,
    /// Height of the point looked at, follows the land slowly.
    pub lift: f32,
    pub dist: f32,
    pub yaw: f32,
    /// Player's own change of the angle, added to the natural one.
    pub tilt: f32,
    pub size: Vec2,
}
pub struct View { pub vp: Mat4, pub inv: Mat4, pub eye: Vec3, pub fwd: Vec3, pub right: Vec3, pub up: Vec3, pub size: Vec2, pub near: f32, pub far: f32, pub scale: f32, pub planes: [Vec4; 6] }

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
    pub fn new(map: Vec2) -> Camera { let mut c = Camera { at: map * 0.5, lift: 0.0, dist: 100.0, yaw: 0.0, tilt: 0.0, size: map }; c.dist = c.farthest(); c }
    /// Distance from which the whole cabinet fits into the picture.
    pub fn farthest(&self) -> f32 { self.size.max_element() * 2.30 }
    /// 0 close to the ground, 1 above the whole continent.
    pub fn zoom(&self) -> f32 { ((self.dist / Self::NEAR).ln() / (self.farthest() / Self::NEAR).ln()).clamp(0.0, 1.0) }
    pub fn pitch(&self) -> f32 { (lerp(0.56, 1.02, smooth(0.0, 1.0, self.zoom())) + self.tilt).clamp(0.30, 1.45) }
    pub fn view(&self, screen: Vec2) -> View {
        let (p, y) = (self.pitch(), self.yaw);
        let fwd = vec3(y.sin() * p.cos(), -p.sin(), -y.cos() * p.cos());
        let eye = vec3(self.at.x, self.lift, self.at.y) - fwd * self.dist;
        let right = vec3(y.cos(), 0.0, y.sin());
        let up = right.cross(fwd);
        let (near, far) = ((self.dist * 0.12).clamp(0.6, 60.0), self.dist * 2.6 + 160.0);
        let vp = persp(FOV, screen.x / screen.y, near, far) * look(eye, fwd, Vec3::Y);
        let m = vp.transpose();
        let (r0, r1, r2, r3) = (m.x_axis, m.y_axis, m.z_axis, m.w_axis);
        let planes = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| p / p.truncate().length());
        View { vp, inv: vp.inverse(), eye, fwd, right, up, size: screen, near, far, scale: screen.y / (2.0 * (FOV * 0.5).tan()), planes }
    }
    /// Keeps the point of interest on the map and the eye above the mountains.
    pub fn settle(&mut self, g: &Ground, dt: f32) {
        self.dist = self.dist.clamp(Self::NEAR, self.farthest());
        let slack = lerp(2.0, 0.5 * self.size.min_element(), smooth(0.75, 1.0, self.zoom()));
        self.at = self.at.clamp(Vec2::splat(slack), (self.size - slack).max(Vec2::splat(slack)));
        if self.zoom() > 0.93 { self.at = self.at.lerp(self.size * 0.5, (dt * 2.5).min(1.0) * smooth(0.93, 1.0, self.zoom())); }
        let want = g.mean_level(self.at, (self.dist * 0.08).min(12.0)).max(0.0) * smooth(1.0, 0.6, self.zoom()) + 0.25 - self.size.y * 0.055 * smooth(0.86, 1.0, self.zoom());
        self.lift += (want - self.lift) * (1.0 - (-dt * 3.0).exp());
        // Do not fly through hills.
        let v = self.view(vec2(16.0, 9.0));
        let e = vec2(v.eye.x, v.eye.z);
        if e.x > 0.0 && e.y > 0.0 && e.x < self.size.x && e.y < self.size.y { let over = v.eye.y - g.height(e); if over < 2.0 { self.lift += 2.0 - over; } }
    }
}
impl View {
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
