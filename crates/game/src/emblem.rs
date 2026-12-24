//! The sign of the game: a small land with a mountain inside a brass ring, sun above.
use crate::ui::*;
use glam::{Vec2, vec2};

pub fn draw(u: &mut Ui, c: Vec2, r: f32) {
    u.p.disc(c + vec2(0.0, r * 0.06), r * 1.03, [0, 0, 0, 120]);
    face(u, c, r);
}
fn face(u: &mut Ui, c: Vec2, r: f32) {
    let p = &mut u.p;
    p.disc(c, r, rgb(0xb18d4d));
    p.disc(c, r * 0.965, rgb(0xe4ca8c));
    p.disc(c, r * 0.90, rgb(0x5d4522));
    p.disc(c, r * 0.875, rgb(0x20405c));
    // Rows of the sea, land and mountains, cut to the circle by drawing them as thin lines.
    let k = r * 0.875;
    // Whole rows of pixels: half covered ones would let the colours behind shine through.
    let top = (c.y - k).floor();
    for i in 0..(k * 2.0).ceil() as i32 + 1 {
        let row = top + i as f32;
        let y = (row + 0.5 - c.y) / k;
        if y.abs() >= 1.0 { continue; }
        let w = (1.0 - y * y).max(0.0).sqrt();
        let line = |p: &mut Paint, x0: f32, x1: f32, col: Col| { let (x0, x1) = (x0.max(-w), x1.min(w)); if x1 > x0 { p.fill(rect(c.x + x0 * k, row, (x1 - x0) * k, 1.0), 0.0, col); } };
        // Sky
        if y < 0.20 { line(p, -1.0, 1.0, blend(rgb(0x2d5f83), rgb(0xa9cfd6), (y + 1.0) / 1.2)); }
        else { line(p, -1.0, 1.0, blend(rgb(0x3f8fa3), rgb(0x173a55), (y - 0.2) / 0.8)); }
        // Far and near peak
        let peak = |x: f32, top: f32, slope: f32| (y - top).max(0.0) * slope + x * 0.0;
        if y > -0.18 && y < 0.24 { let h = peak(0.0, -0.18, 0.78); line(p, 0.36 - h, 0.36, rgb(0x6f7f86)); line(p, 0.36, 0.36 + h, rgb(0x4e5b63)); }
        if y > -0.56 && y < 0.26 { let h = peak(0.0, -0.56, 0.62); line(p, -0.16 - h, -0.16, rgb(0x9a9284)); line(p, -0.16, -0.16 + h, rgb(0x5f594f)); if y < -0.26 { let z = 0.035 * ((y * 42.0).sin()); line(p, -0.16 - h, -0.16 + z, rgb(0xf4f1e8)); line(p, -0.16 + z, -0.16 + h, rgb(0xc3cbd2)); } }
        // Land
        let shore = 0.80 * (1.0 - ((y - 0.24) / 0.30).powi(2)).max(0.0).sqrt();
        if y > 0.02 && y < 0.24 { let h = 0.62 * (1.0 - ((y - 0.24) / 0.24).powi(2)).max(0.0).sqrt(); line(p, -h - 0.10, h + 0.10, rgb(0x5f8a4a)); }
        if (0.24..0.54).contains(&y) { line(p, -shore - 0.05, shore + 0.05, rgb(0xd9c48e)); line(p, -shore, shore, blend(rgb(0x7ba355), rgb(0x54803f), (y - 0.24) / 0.3)); }
    }
    p.disc(c + vec2(0.42, -0.52) * k, k * 0.135, rgb(0xffdf8a));
    p.ring(c, r * 0.885, (r * 0.03).max(1.0), rgb(0x7b5c2c));
}

/// The sign alone as RGBA with a clear background. Drawn over black and over white; the difference tells how much shows through.
pub fn pixels(n: usize) -> Vec<u8> {
    let big = n * 4;
    let pool = crate::pool::Pool::new(1);
    let sheet = |back: u32| {
        let mut u = Ui::new();
        u.start(vec2(big as f32, big as f32), 1.0, 0.0);
        face(&mut u, Vec2::splat(big as f32 * 0.5), big as f32 * 0.49);
        let mut out = vec![back; big * big];
        crate::ui::soft::paint(&u.p.list, &u.p.masks, &u.p.images, &mut out, big, big, &pool);
        out
    };
    let (black, white) = (sheet(0), sheet(0xffffff));
    let mut o = Vec::with_capacity(n * n * 4);
    for y in 0..n { for x in 0..n {
        let mut s = [0.0f32; 4];
        for j in 0..4 { for i in 0..4 {
            let q = (y * 4 + j) * big + x * 4 + i;
            let c = |v: u32, k: u32| (v >> k & 255) as f32;
            s[3] += 255.0 - (c(white[q], 8) - c(black[q], 8));
            for (k, sh) in [16, 8, 0].into_iter().enumerate() { s[k] += c(black[q], sh); }
        } }
        let a = s[3] / 16.0;
        for k in 0..3 { o.push(if a > 0.5 { (s[k] / 16.0 * 255.0 / a).min(255.0) as u8 } else { 0 }); }
        o.push(a as u8);
    } }
    o
}
#[cfg(test)]
mod tests { #[test] fn corners_are_clear_and_the_middle_is_full() { let p = super::pixels(32); assert_eq!((p[3], p[(16 * 32 + 16) * 4 + 3]), (0, 255)); } }
