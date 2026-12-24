//! The whole way from the simulation to the picture, without a window: worlds of different sizes follow one another on the
//! same table, as when a player goes from one to the next.
use glam::{Vec2, vec2};
use mundarium::{canvas::{Canvas, Craft}, link::{Cmd, Link, Note}, stage::{Layer, Stage}, store::Renderer, ui::paint::Paint};
use mundarium_sim::{map::MapCfg, model::Fx, power::Power, view::Focus, world::WorldCfg};
use std::time::{Duration, Instant};

struct Table { stage: Stage, canvas: Canvas, paint: Paint, link: Link }
impl Table {
    fn new() -> Table {
        let stage = Stage::new();
        let canvas = Canvas::open(None, (480, 270), Renderer::Processor, Craft { quality: 1, sharpness: 1.0, vsync: false }, &stage, 2).unwrap();
        Table { stage, canvas, paint: Paint::new(), link: Link::start() }
    }
    fn begin(&mut self, seed: u64, size: u16) {
        self.link.send(Cmd::New(Box::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, ..Default::default() })));
        loop { if let Note::Ready { era, w, h, cfg, .. } = self.link.notes.recv_timeout(Duration::from_secs(60)).unwrap() { self.stage.open(era, w, h, *cfg); self.canvas.reset(); return; } }
    }
    /// One picture, made just as the game makes it. `aim` is the time it may take.
    fn turn(&mut self, at: Vec2, dist: f32, aim: f32) -> bool {
        self.stage.follow(&self.link, 0.016, 1.0);
        if self.stage.parcel.is_none() { std::thread::sleep(Duration::from_millis(2)); return false; }
        (self.stage.want.at, self.stage.want.dist) = (at, dist);
        self.stage.cam = self.stage.want;
        self.stage.move_camera(0.016);
        let inner = self.canvas.inner();
        self.stage.look(vec2(480.0, 270.0), vec2(inner.0 as f32, inner.1 as f32), true);
        let veil = self.stage.lay(0.016);
        self.stage.compose(Focus::None, 0.6, self.canvas.halo());
        self.canvas.sync(&mut self.stage, veil);
        self.canvas.draw(&self.stage, true, &mut self.paint, aim, Some(false)).unwrap();
        true
    }
    fn picture(&mut self) -> Vec<u8> { self.canvas.shot().unwrap().2 }
}

#[test]
fn another_world_may_be_smaller_or_larger() {
    let mut t = Table::new();
    for (i, size) in [256u16, 128, 192, 128].into_iter().enumerate() {
        t.stage.layer = [Layer::None, Layer::Fertility, Layer::Realms, Layer::None][i];
        t.begin(5 + i as u64, size);
        // Close to the far corner many pictures of the ground are still missing when the next world comes.
        let (mut n, mut side) = (0, 0.2);
        while n < 14 { if t.turn(Vec2::splat(size as f32 * side), 18.0, 16.0) { n += 1; side = 1.1 - side; t.canvas.rest(&t.stage, Instant::now() + Duration::from_millis(4)); } }
        let p = t.picture();
        let (dark, bright) = p.chunks(4).fold((255, 0), |(a, b), c| (a.min(c[1]), b.max(c[1])));
        assert!(bright > dark + 40, "world {i} shows nothing but one colour ({dark} to {bright})");
    }
}

#[test]
fn a_power_shows_within_moments() {
    let mut t = Table::new();
    t.begin(4, 128);
    let place = |t: &Table| t.stage.frame().unwrap().towns.first().map_or(Vec2::splat(64.0), |x| x.pos);
    // A frame that takes very long, as after loading, must not leave the picture seconds behind the world.
    while !t.turn(Vec2::splat(64.0), 40.0, 16.0) {}
    std::thread::sleep(Duration::from_millis(2500));
    let begin = Instant::now();
    while begin.elapsed() < Duration::from_millis(1500) { let p = place(&t); t.turn(p, 40.0, 16.0); }
    let p = place(&t);
    t.link.send(Cmd::Cast { power: Power::Inspire, pos: p, to: p, size: 1 });
    let asked = Instant::now();
    while !t.stage.frame().unwrap().fx.iter().any(|f| matches!(f, Fx::Bless(..))) {
        assert!(asked.elapsed() < Duration::from_secs(1), "the blessing has not shown for a second");
        t.turn(p, 40.0, 16.0);
    }
}
