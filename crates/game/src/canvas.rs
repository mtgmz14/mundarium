//! Where pictures end up: a window drawn by the graphics card, a window drawn by the processor, or memory.
use crate::gfx::{cam::View, gpu::{Gpu, Quality}, soft::{Soft, blaze::Blaze, finish::{BAND, double}, loom::Grain}};
use crate::stage::Stage;
use crate::store::Renderer;
use crate::ui::paint::Paint;
use std::num::NonZeroU32;
use std::sync::Arc;
use winit::window::Window;

/// Settings that decide how a picture is made.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Craft { pub quality: u8, pub sharpness: f32, /** The processor puts the world together with half of the rows and columns. */ pub half: bool, pub vsync: bool }
impl Craft {
    fn card(self) -> Quality {
        let q = match self.quality { 0 => Quality { msaa: 1, shadow: 0, bloom: false, detail: 0.0, scale: 1.0 }, 1 => Quality { msaa: 4, shadow: 1024, bloom: true, detail: 0.6, scale: 1.0 }, 2 => Quality { msaa: 4, shadow: 2048, bloom: true, detail: 1.0, scale: 1.0 }, _ => Quality { msaa: 4, shadow: 4096, bloom: true, detail: 1.5, scale: 1.0 } };
        Quality { scale: self.sharpness, ..q }
    }
    /// The processor draws one point out of so many in every row and column of the window; the pictures before supply the rest.
    pub fn grain(self) -> usize { match self.sharpness { s if s > 0.70 => 1, s if s > 0.41 => 2, s if s > 0.29 => 3, _ => 4 } }
    pub fn detail(self) -> f32 { [0.0, 0.6, 1.0, 1.5][self.quality.min(3) as usize] }
}

/// What the processor's window shows its pictures with.
struct Easel { surface: softbuffer::Surface<Arc<Window>, Arc<Window>>, size: (u32, u32) }
enum Back { Card(Box<Gpu>), Mill { soft: Box<Soft>, easel: Option<Easel>, keep: Vec<u32>, /** The picture with half of the rows and columns. */ cloth: Vec<u32>, layers: crate::ui::soft::Layers } }

/// Strength of halos drawn by the processor.
pub const HALO: f32 = 0.55;

pub struct Canvas { back: Back, craft: Craft, size: (u32, u32), pub name: String, /** Why the graphics card is not in use. */ pub why: Option<String>, /** The card failed while it was sent the land. */ broken: Option<String>, /** Last kept picture, RGBA. */ shot: Option<(u32, u32, Vec<u8>)>, /** Milliseconds of the last picture: world, enlarging, interface, handing over. */ pub laps: [f32; 4], /** The last picture was only the one before, moved along with the eye. */ pub glanced: bool }

impl Canvas {
    /// Opens the wanted renderer; without a usable graphics card the processor takes over.
    pub fn open(window: Option<Arc<Window>>, size: (u32, u32), want: Renderer, craft: Craft, stage: &Stage, threads: usize) -> Result<Canvas, String> {
        let mut why = None;
        if want != Renderer::Processor {
            let target = window.clone().map(wgpu::SurfaceTarget::from);
            // A broken driver may also panic; that must not take the game down with it.
            let made = guarded(|| Gpu::new(target, size, craft.card(), &stage.lib, want == Renderer::Card));
            match made {
                Ok(mut g) => { g.vsync(craft.vsync); return Ok(Canvas { name: g.name.clone(), back: Back::Card(Box::new(g)), craft, size, why: None, broken: None, shot: None, laps: [0.0; 4], glanced: false }); }
                Err(e) => why = Some(e),
            }
        }
        let easel = window.map(|w| -> Result<Easel, String> { let c = softbuffer::Context::new(w.clone()).map_err(|e| e.to_string())?; Ok(Easel { surface: softbuffer::Surface::new(&c, w).map_err(|e| e.to_string())?, size: (0, 0) }) }).transpose()?;
        let soft = Soft::new(&stage.lib, threads);
        Ok(Canvas { name: format!("CPU ×{}", soft.pool().size()), back: Back::Mill { soft: Box::new(soft), easel, keep: vec![], cloth: vec![], layers: Default::default() }, craft, size, why, broken: None, shot: None, laps: [0.0; 4], glanced: false })
    }
    /// Threads that can help with other work between two pictures.
    pub fn pool(&self) -> Option<&crate::pool::Pool> { if let Back::Mill { soft, .. } = &self.back { Some(soft.pool()) } else { None } }
    pub fn card(&self) -> bool { matches!(self.back, Back::Card(_)) }
    /// Brightness of drawn halos: the card adds a glow of its own.
    pub fn halo(&self) -> f32 { if self.card() { 0.45 } else { HALO } }
    pub fn craft(&self) -> Craft { self.craft }
    pub fn size(&self) -> (u32, u32) { self.size }
    pub fn set(&mut self, c: Craft) { if c == self.craft { return; } let v = c.vsync != self.craft.vsync; self.craft = c; if let Back::Card(g) = &mut self.back { g.set_quality(c.card()); if v { g.vsync(c.vsync); } } }
    pub fn resize(&mut self, w: u32, h: u32) { self.size = (w.max(1), h.max(1)); if let Back::Card(g) = &mut self.back { g.resize(w, h); } }
    /// Whether the world is put together with half of the rows and columns of the window.
    pub fn half(&self) -> bool { self.craft.half && !self.card() }
    /// Which points come next for a view of the window.
    pub fn grain(&self, view: &View) -> Grain { match &self.back { Back::Mill { soft, .. } if self.step() > 1 => soft.loom.grain(self.step(), view), _ => Grain::ALL } }
    /// One point out of so many in every row and column is drawn for a picture.
    fn step(&self) -> usize { if matches!(self.back, Back::Mill { .. }) && self.size.0 >= 128 && self.size.1 >= 128 { self.craft.grain() } else { 1 } }
    /// Pictures that a view at rest needs until it is as sharp as it can be.
    pub fn whole(&self) -> usize { crate::gfx::soft::loom::Loom::whole(self.step()) }
    /// Forgets the pictures of the old world.
    pub fn reset(&mut self) { if let Back::Mill { soft, .. } = &mut self.back { soft.reset(); } }
    /// How many pictures of the ground the view still lacks; a card needs none.
    /// The last changes of the land are not on the screen yet, and it should keep still until they are.
    pub fn busy(&self) -> bool { matches!(&self.back, Back::Mill { soft, .. } if soft.land.busy()) }
    pub fn waves(&self) -> [usize; 3] { if let Back::Mill { soft, .. } = &self.back { soft.land.waves } else { [0; 3] } }
    pub fn missing(&self) -> usize { if let Back::Mill { soft, .. } = &self.back { soft.land.stats.missing } else { 0 } }
    /// Whether the ground in view shows everything that has happened to it.
    pub fn settled(&self) -> bool { if let Back::Mill { soft, .. } = &self.back { soft.land.settled() } else { true } }
    pub fn weaving(&self) -> Option<[f32; 5]> { if let Back::Mill { soft, .. } = &self.back { Some(soft.loom.spent) } else { None } }
    /// Megabytes kept for the next pictures: ground, tables of shadows, trees, people from afar, colours of things.
    pub fn kept(&self) -> [f32; 5] {
        if let Back::Mill { soft, .. } = &self.back { soft.weight().map(|v| v as f32 / 1048576.0) } else { [0.0; 5] }
    }
    pub fn times(&self) -> Option<&crate::gfx::soft::Times> { if let Back::Mill { soft, .. } = &self.back { Some(&soft.times) } else { None } }

    /// Brings changes of the land and of the map laid over it.
    pub fn sync(&mut self, s: &mut Stage, over: Option<bool>) {
        let Stage { ground, scene, veil, .. } = s;
        match &mut self.back { Back::Card(g) => if let Err(e) = guarded(|| { g.sync(ground, scene, over.map(|_| &*veil)); Ok(()) }) { self.broken = Some(e); }, Back::Mill { soft, .. } => soft.sync(ground, over.map(|other| (&*veil, other))) }
    }
    /// Waits until there is a reason to begin another picture.
    pub fn ready(&mut self) { if let Back::Card(g) = &mut self.back { g.ready(); } }
    /// Takes the graphics card away, as a driver does that starts anew.
    pub fn lose(&self) { if let Back::Card(g) = &self.back { g.lose(); } }
    /// Lets the next picture of the card get lost without a word, as a busy one may do.
    pub fn waste(&mut self) { if let Back::Card(g) = &mut self.back { g.waste(); } }
    /// Draws the world and the interface over it, and tells whether there was room for a picture. `aim` is the time one frame may take, in milliseconds. `snap` keeps a
    /// copy of the picture for [`Canvas::shot`], with or without the interface. `world` is false while there is nothing to show.
    /// In a `hurry` the processor may move the last picture along with the eye and draw only what lives anew, but never twice in a row.
    pub fn draw(&mut self, s: &Stage, world: bool, ui: &mut Paint, aim: f32, snap: Option<bool>, hurry: bool) -> Result<bool, String> {
        let (w, h) = self.size;
        let zoom = s.cam.zoom();
        let half = self.half();
        let hurry = !std::mem::take(&mut self.glanced) && hurry;
        let mut last = std::time::Instant::now();
        let mut lap = || { let n = std::time::Instant::now(); let d = (n - last).as_secs_f32() * 1000.0; last = n; d };
        match &mut self.back {
            Back::Card(g) => {
                if let Some(e) = self.broken.take() { return Err(e); }
                if !guarded(|| g.draw((w, h), &s.ground, &s.scene, &s.lib, &s.env, &s.drawn, zoom, s.veil_on, world, Some(ui), snap))? { return Ok(false); }
                if snap.is_some() { self.shot = Some((w, h, g.pixels()?)); }
            }
            Back::Mill { soft, easel, keep, cloth, layers } => {
                let n = (w * h) as usize;
                let mut buffer = match easel {
                    Some(e) => {
                        if e.size != (w, h) { let (Some(a), Some(b)) = (NonZeroU32::new(w), NonZeroU32::new(h)) else { return Ok(false) }; e.surface.resize(a, b).map_err(|e| e.to_string())?; e.size = (w, h); }
                        Some(e.surface.buffer_mut().map_err(|e| e.to_string())?)
                    }
                    None => { keep.resize(n, 0); None }
                };
                let out: &mut [u32] = match &mut buffer { Some(b) => b, None => keep };
                let bands = crate::ui::soft::Bands::new(&ui.list, &ui.masks, &ui.images, w as usize, h as usize, Some(layers));
                let mut done = false;
                self.laps[3] = lap();
                if !world { out.fill(0x0a0706); }
                else {
                    let mesh = (s.cloth.size.x as u32, s.cloth.size.y as u32);
                    cloth.resize(if half { (mesh.0 * mesh.1) as usize } else { 0 }, 0);
                    // The interface goes over every band as soon as it is ready, unless a picture without it is wanted.
                    let over = snap != Some(false);
                    let to: &mut [u32] = if half { cloth } else { &mut *out };
                    let inner = (s.drawn.size.x as u32, s.drawn.size.y as u32);
                    // Lightning is no light of the world here, it comes over the finished picture.
                    let (calm, blaze) = (s.env.calm(), Blaze::new(&s.env, &s.view, &s.scene.lamps.glints).map(std::sync::Arc::new));
                    soft.glare = blaze.clone();
                    soft.loom.flash = blaze.is_some();
                    let flash = |b: usize, rows: &mut [u32]| if let Some(z) = &blaze { z.over(rows, w as usize, b * BAND); };
                    if s.drawn.fine <= 1.0 {
                        soft.loom.clear();
                        soft.draw(to, inner, &s.ground, &s.scene, &s.lib, &calm, &s.drawn, None, Some(&s.ahead), zoom, aim, s.veil_goal());
                        if let (Some(z), false) = (&blaze, half) { z.whole(to, (w as usize, h as usize), soft.pool()); }
                        self.laps[0] = lap();
                    } else {
                        let n = s.drawn.fine as usize;
                        self.glanced = hurry && soft.loom.serves(mesh, n, &s.cloth);
                        if self.glanced { soft.glance(inner, &s.ground, &s.scene, &s.lib, &calm, &s.drawn, &s.cloth, zoom); } else {
                            soft.loom.set(mesh, n);
                            let mut low = std::mem::take(&mut soft.loom.low);
                            soft.draw(&mut low, inner, &s.ground, &s.scene, &s.lib, &calm, &s.drawn, Some(&s.cloth), Some(&s.ahead), zoom, aim, s.veil_goal());
                            soft.loom.low = low;
                        }
                        self.laps[0] = lap();
                        done = over && !half;
                        soft.weave(&s.cloth, to, self.glanced, &|b, rows| { if !half { flash(b, rows); } if done { bands.band(b, rows); } });
                    }
                    if half { done = over; double(cloth, out, (w as usize, h as usize), soft.pool(), &|b, rows| { flash(b, rows); if done { bands.band(b, rows); } }); }
                }
                self.laps[1] = lap();
                if snap == Some(false) { self.shot = Some((w, h, bytes(out))); }
                if !done { bands.all(out, soft.pool()); }
                drop(bands);
                self.laps[2] = lap();
                if snap == Some(true) { self.shot = Some((w, h, bytes(out))); }
                ui.masks.dirty = None; ui.images.dirty = None;
                if let Some(b) = buffer { b.present().map_err(|e| e.to_string())?; }
                self.laps[3] += lap();
            }
        }
        Ok(true)
    }
    /// Half of the threads rest while nobody works with the window.
    pub fn save(&self, on: bool) { if let Back::Mill { soft, .. } = &self.back { let n = soft.pool().size(); soft.pool().only(if on { n.div_ceil(2) } else { n }); } }
    /// Uses the time until the next picture for work that can be done at any time.
    pub fn rest(&mut self, s: &Stage, until: std::time::Instant) {
        if s.parcel.is_none() { return; }
        if let Back::Mill { soft, .. } = &mut self.back { soft.rest(&s.ground, &s.scene, &s.lib, &s.env, &s.drawn, Some(&s.ahead), s.veil_goal(), until); }
    }
    pub fn shot(&mut self) -> Option<(u32, u32, Vec<u8>)> { self.shot.take() }
    /// Light and season of the ground in the last picture, if they may lag behind the time.
    pub fn laid(&self) -> Option<crate::gfx::env::Env> { match &self.back { Back::Mill { soft, .. } => soft.land.lit_for().copied(), _ => None } }
}
/// The library for graphics cards ends the program over some troubles of a driver. The processor can draw as well, so the game
/// goes on.
fn guarded<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("the graphics driver failed".into())) }
fn bytes(p: &[u32]) -> Vec<u8> {
    let mut o = vec![0; p.len() * 4];
    for (q, c) in o.chunks_exact_mut(4).zip(p) { q.copy_from_slice(&((c >> 16 & 0xff) | (c & 0xff00) | (c & 0xff) << 16 | 0xff00_0000).to_le_bytes()); }
    o
}

/// Shrinks a picture to a small one for the list of saved worlds, keeping the middle.
pub fn thumbnail((w, h, px): &(u32, u32, Vec<u8>), tw: usize, th: usize) -> (u16, u16, Vec<u8>) {
    let (w, h) = (*w as usize, *h as usize);
    let k = (w as f32 / tw as f32).min(h as f32 / th as f32);
    let (ox, oy) = ((w as f32 - tw as f32 * k) * 0.5, (h as f32 - th as f32 * k) * 0.5);
    let mut o = Vec::with_capacity(tw * th * 3);
    for y in 0..th { for x in 0..tw {
        let (x0, y0) = ((ox + x as f32 * k) as usize, (oy + y as f32 * k) as usize);
        let (x1, y1) = (((ox + (x + 1) as f32 * k) as usize).clamp(x0 + 1, w.max(x0 + 1)), ((oy + (y + 1) as f32 * k) as usize).clamp(y0 + 1, h.max(y0 + 1)));
        let (mut s, mut n) = ([0u32; 3], 0);
        for j in y0..y1.min(h) { for i in x0..x1.min(w) { let q = (j * w + i) * 4; for c in 0..3 { s[c] += px[q + c] as u32; } n += 1; } }
        o.extend(s.map(|v| (v / n.max(1)) as u8));
    } }
    (tw as u16, th as u16, o)
}
pub fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().and_then(|mut wr| wr.write_image_data(rgba)).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    #[test]
    fn colours_change_places_for_a_file() { assert_eq!(super::bytes(&[0x0012_3456, 0xff_ab_cd_ef]), [0x12, 0x34, 0x56, 255, 0xab, 0xcd, 0xef, 255]); }
    #[test]
    fn small_picture_keeps_the_middle() {
        // Left half red, right half blue, in a wide picture.
        let (w, h) = (400u32, 100u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| if i % w < 200 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        let (tw, th, o) = super::thumbnail(&(w, h, px), 64, 36);
        assert_eq!((tw, th, o.len()), (64, 36, 64 * 36 * 3));
        assert_eq!((&o[0..3], &o[63 * 3..64 * 3]), (&[255u8, 0, 0][..], &[0u8, 0, 255][..]));
    }
}
