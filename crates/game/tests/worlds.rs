//! The whole way from the simulation to the picture, without a window: worlds of different sizes follow one another on the
//! same table, as when a player goes from one to the next.
use glam::{Vec2, vec2, vec3};
use mundarium::{canvas::{Canvas, Craft}, director::Director, link::{Cmd, Link, Note}, stage::{Layer, Stage}, store::Renderer, ui::paint::Paint};
use mundarium_sim::{map::MapCfg, model::Fx, power::Power, view::Focus, world::WorldCfg};
use std::time::{Duration, Instant};

struct Table { stage: Stage, canvas: Canvas, paint: Paint, link: Link, last: Instant }
impl Table {
    fn new() -> Table { Table::by(Renderer::Processor) }
    fn by(renderer: Renderer) -> Table {
        let stage = Stage::new();
        let canvas = Canvas::open(None, (480, 270), renderer, Craft { quality: 1, sharpness: 1.0, half: false, vsync: false }, &stage, 2).unwrap();
        Table { stage, canvas, paint: Paint::new(), link: Link::start(), last: Instant::now() }
    }
    fn begin(&mut self, seed: u64, size: u16) {
        self.link.send(Cmd::New(Box::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, ..Default::default() }), 0));
        loop { if let Note::Ready { era, w, h, cfg, .. } = self.link.notes.recv_timeout(Duration::from_secs(60)).unwrap() { self.stage.open(era, w, h, *cfg); self.canvas.reset(); return; } }
    }
    /// One picture, made just as the game makes it: the time that has really passed counts, however slow the computer is.
    /// `aim` is the time it may take.
    fn turn(&mut self, at: Vec2, dist: f32, aim: f32) -> bool { self.attempt(at, dist, aim).unwrap() }
    /// The same, when the picture may fail.
    fn attempt(&mut self, at: Vec2, dist: f32, aim: f32) -> Result<bool, String> {
        let dt = self.last.elapsed().as_secs_f32().min(0.1);
        self.last = Instant::now();
        self.stage.follow(&self.link, dt, 1.0);
        if self.stage.parcel.is_none() { std::thread::sleep(Duration::from_millis(2)); return Ok(false); }
        (self.stage.want.at, self.stage.want.dist) = (at, dist);
        self.stage.cam = self.stage.want;
        self.stage.move_camera(0.016);
        self.draw(aim).map(|()| true)
    }
    fn draw(&mut self, aim: f32) -> Result<(), String> { self.show(aim, false) }
    /// The world as it is now. In a `hurry` the last picture may serve again.
    fn show(&mut self, aim: f32, hurry: bool) -> Result<(), String> {
        let (w, h) = self.canvas.size();
        let canvas = &self.canvas;
        self.stage.look(vec2(w as f32, h as f32), canvas.half(), &|v| canvas.grain(v), true);
        let veil = self.stage.lay(0.016);
        self.stage.compose(Focus::None, 0.6, self.canvas.halo(), !self.canvas.card(), self.canvas.pool());
        self.canvas.sync(&mut self.stage, veil);
        self.canvas.draw(&self.stage, true, &mut self.paint, aim, Some(false), hurry).map(|_| ())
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
        // At last where the people are: their houses must stand on ground of many colours, even at night.
        let home = t.stage.frame().unwrap().towns.first().map(|x| x.pos).expect("nobody lives here");
        while !t.turn(home, 18.0, 0.0) {}
        let p = t.picture();
        let (dark, bright) = p.chunks(4).fold((255, 0), |(a, b), c| (a.min(c[1]), b.max(c[1])));
        assert!(bright > dark + 140, "world {i} shows nothing but one colour ({dark} to {bright})");
    }
}

/// Without time for a new picture the last one is moved along with the eye, and everybody walks on. Of the same moment it shows the
/// same, and a little later almost the same as a new one.
#[test]
fn a_hurried_picture_shows_the_same_world() {
    let mut t = Table::new();
    t.begin(5, 128);
    while !t.turn(Vec2::splat(64.0), 18.0, 0.0) {}
    let home = t.stage.frame().unwrap().towns.first().map(|x| x.pos).expect("nobody lives here");
    for (sharpness, grain) in [(0.5, 2), (0.35, 3), (0.2, 4)] {
        t.canvas.set(Craft { sharpness, ..t.canvas.craft() });
        let mut at = home;
        let (mut hurried, mut moved, mut later) = (0, 0.0f64, 0.0f64);
        let off = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as u64).sum::<u64>() as f64 / a.len() as f64;
        for i in 0..60 {
            at += vec2(0.03, 0.01);
            while !t.turn(at, 18.0, 16.0) {}
            if i < 20 { continue; }
            assert!(!t.canvas.glanced);
            // Somebody who has just turned round is shown by a picture that comes close until the right one is painted.
            for _ in 0..3 { t.show(16.0, false).unwrap(); }
            let new = t.picture();
            // Nothing has happened since.
            t.show(16.0, true).unwrap();
            assert!(t.canvas.glanced, "one of {grain}: there was no need for a new picture");
            // The colours of somebody may be a shade older or newer; all the rest is the same to the last point.
            let again = t.picture();
            let other = again.chunks(4).zip(new.chunks(4)).filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 3)).count();
            assert!(other < 30, "one of {grain}, picture {i}: {other} points of the same moment look different");
            // Never twice in a row.
            t.show(16.0, true).unwrap();
            assert!(!t.canvas.glanced);
            // A moment later.
            at += vec2(0.03, 0.01);
            let old = t.picture();
            t.last = Instant::now() - Duration::from_millis(16);
            t.stage.follow(&t.link, 0.016, 1.0);
            (t.stage.want.at, t.stage.want.dist) = (at, 18.0);
            t.stage.cam = t.stage.want;
            t.stage.move_camera(0.016);
            t.show(16.0, true).unwrap();
            assert!(t.canvas.glanced);
            let glance = t.picture();
            t.show(16.0, false).unwrap();
            let new = t.picture();
            hurried += 1;
            moved += off(&glance, &new);
            later += off(&old, &new);
        }
        let (moved, later) = (moved / hurried as f64, later / hurried as f64);
        assert!(moved < later * 0.25, "one of {grain}: {moved:.2} off, the picture before was {later:.2} off");
    }
}

/// Whoever starts the game sees a great town at once, beside the title and not under it. When the title goes, the town moves
/// to the middle.
#[test]
fn the_title_opens_on_a_great_town() {
    let (mut stage, link) = (Stage::new(), Link::start());
    link.send(Cmd::Open(include_bytes!("../assets/demo.mun")));
    loop { if let Note::Ready { era, w, h, cfg, .. } = link.notes.recv_timeout(Duration::from_secs(60)).unwrap() { stage.open(era, w, h, *cfg); break; } }
    let size = vec2(1920.0, 1080.0);
    let look = |s: &mut Stage| s.look(size, false, &|_| mundarium::gfx::soft::loom::Grain::ALL, false);
    look(&mut stage);
    while !stage.follow(&link, 0.016, 1.0) { std::thread::sleep(Duration::from_millis(2)); }
    let most = stage.frame().unwrap().towns.iter().map(|t| t.people).max().unwrap();
    for seed in 0..12 {
        let mut d = Director::new(seed);
        d.aside = 0.12;
        d.open(&mut stage);
        assert!(stage.flight.is_none(), "the first picture is still on its way");
        // Where in the window the town stands, from 0 to 1.
        let place = |s: &Stage, p: Vec2| { let q = s.view.vp.project_point3(s.ground.place(p)); vec2(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5) };
        look(&mut stage);
        let want = vec2(0.62, 0.5);
        let t = stage.frame().unwrap().towns.iter().min_by(|a, b| place(&stage, a.pos).distance(want).total_cmp(&place(&stage, b.pos).distance(want))).unwrap();
        let (at, people) = (t.pos, t.people);
        assert!(people * 3 > most, "a village of {people} is shown first, though a town has {most}");
        assert!(place(&stage, at).distance(want) < 0.09, "the town stands at {}", place(&stage, at));
        for (aside, want) in [(0.12, want), (0.0, vec2(0.5, 0.5))] {
            d.aside = aside;
            // Two and a half seconds are enough for this. After five the observer may turn to an army on the march.
            for _ in 0..150 { d.step(&mut stage, 0.016, false, 1.0); stage.move_camera(0.016); }
            look(&mut stage);
            assert!(place(&stage, at).distance(want) < 0.10, "later the town stands at {} instead of {want}", place(&stage, at));
        }
    }
}

/// The line under a picture of a building site goes on with the work, and a place is not called burnt out while a house there
/// still stands in flames.
#[test]
fn the_observer_tells_what_can_be_seen() {
    let (mut stage, link) = (Stage::new(), Link::start());
    link.send(Cmd::New(Box::new(WorldCfg { map: MapCfg { seed: 9, size: 256, ..Default::default() }, ..Default::default() }), 30));
    loop { if let Note::Ready { era, w, h, cfg, .. } = link.notes.recv_timeout(Duration::from_secs(120)).unwrap() { stage.open(era, w, h, *cfg); break; } }
    let mut d = Director::new(5);
    d.begin(&stage);
    let (mut sites, mut moved, mut wrong, mut fires, mut last) = (0, 0, vec![], 0, String::new());
    // How often a fire has gone out under the eyes of the observer. Every second time the place is set on fire once more.
    let (mut out, mut over) = (0, false);
    let (from, mut frames, mut steps) = (Instant::now(), 0u32, 0u32);
    link.send(Cmd::Speed(10.0));
    // The observer is in a hurry here, or a minute would show no more than a few places. How many they are depends on the machine:
    // a slow one goes on looking until it has seen enough.
    while from.elapsed() < Duration::from_secs(70) || from.elapsed() < Duration::from_secs(400) && !(sites > 100 && moved > 3 && fires > 10) {
        if steps % 24 == 0 { stage.look(vec2(1280.0, 720.0), false, &|_| mundarium::gfx::soft::loom::Grain::ALL, false); while !stage.follow(&link, 1.0, 1.0) { std::thread::sleep(Duration::from_millis(1)); } frames += 1; }
        steps += 1;
        stage.move_camera(0.05);
        d.step(&mut stage, 0.05, true, 5.0);
        // Now and then there is something to burn.
        if steps % (24 * 40) == 24 * 10 { let f = stage.frame().unwrap(); if let Some(t) = f.towns.iter().max_by_key(|t| t.people) { let b = f.buildings.iter().filter(|b| b.pos.distance(t.pos) < t.radius).min_by(|a, b| a.pos.distance(t.pos).total_cmp(&b.pos.distance(t.pos))).map_or(t.pos, |b| b.pos); link.send(Cmd::Cast { power: Power::Fire, pos: b, to: b, size: 2 }); } }
        let (Some(c), Some(f)) = (d.caption().cloned(), stage.frame()) else { continue };
        if let Some(said) = c.text.strip_suffix('%').and_then(|t| t.rsplit([' ', '\u{a0}']).next()).and_then(|n| n.parse::<f32>().ok()) {
            sites += 1;
            if c.text != last { moved += 1; }
            if let Some(b) = f.buildings.iter().find(|b| b.pos == c.place) { if b.done >= 1.0 || (b.done * 100.0 - said).abs() > 1.01 { wrong.push(format!("{} at {:.2}", c.text, b.done)); } }
        }
        let gone = matches!(c.title.as_str(), "Po pożarze" | "After the fire");
        if gone && !over { out += 1; if out % 2 == 1 { link.send(Cmd::Cast { power: Power::Fire, pos: c.place, to: c.place, size: 2 }); } }
        over = gone;
        if gone {
            fires += 1;
            if f.buildings.iter().any(|b| b.burning && b.ruin == 0 && b.pos.distance(c.place) < 8.0) { wrong.push(format!("{} while a house burns", c.title)); }
        }
        last = c.text;
    }
    println!("{frames} pictures, {steps} steps, {sites} over building sites with {moved} changes, {fires} after a fire, {out} fires gone out, {} wrong", wrong.len());
    assert!(sites > 100 && moved > 3 && fires > 10, "too little was shown: {sites} steps over sites, {moved} changes, {fires} after a fire");
    assert!(wrong.len() * 200 <= sites + fires, "{} lines are not true: {:?}", wrong.len(), &wrong[..wrong.len().min(8)]);
}

/// A large window over a large map wants more pictures of the ground than there is room for. They get plainer until all fit,
/// instead of driving each other out for ever.
#[test]
fn a_large_window_gets_all_its_ground() {
    let mut t = Table::new();
    t.begin(16, 512);
    t.canvas.resize(2560, 1440);
    for (at, dist) in [(vec2(275.0, 270.0), 40.0), (vec2(160.0, 200.0), 24.0)] {
        while !t.turn(at, dist, 0.0) {}
        let mut n = 0;
        while { t.draw(0.0).unwrap(); t.canvas.missing() > 0 } { n += 1; assert!(n < 50, "{} pictures still missing at {at}", t.canvas.missing()); }
        println!("complete after {n} more pictures");
    }
}

/// However few points are drawn anew each time, a view at rest ends up as the same picture. Averages of small squares are
/// compared, and how much they may differ is told by the picture itself, moved a little to the side.
#[test]
fn a_still_picture_does_not_depend_on_how_it_is_made() {
    let mut t = Table::new();
    t.begin(7, 128);
    let mut n = 0;
    while n < 6 { n += t.turn(vec2(60.0, 70.0), 46.0, 0.0) as usize; }
    // The camera comes to rest first: while it moves the ground may be plainer. Time has to stand still as well, or the
    // light is laid for the hour that is about to come.
    for _ in 0..600 { t.stage.move_camera(0.016); }
    t.stage.follow(&t.link, 0.0, 0.0);
    // The ground shows its changes a little later. All of them have to be there before two pictures can be compared.
    let since = Instant::now();
    while { t.draw(0.0).unwrap(); !t.canvas.settled() } { assert!(since.elapsed() < Duration::from_secs(60), "the ground never comes to rest"); }
    // Every picture is cut into 79 × 45 squares, the last column is left out.
    let squares = |p: &[u8], w: usize, by: usize| {
        let side = w / 80;
        let mut squares = vec![[0.0f32; 3]; 79 * 45];
        for y in 0..45 * side { for x in 0..79 * side { let q = &mut squares[y / side * 79 + x / side]; for k in 0..3 { q[k] += p[(y * w + x + by) * 4 + k] as f32 / (side * side) as f32; } } }
        squares
    };
    let apart = |a: &[[f32; 3]], b: &[[f32; 3]]| a.iter().zip(b).map(|(a, b)| (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)).sum::<f32>() / a.len() as f32;
    let mut see = |w: u32, sharpness: f32, half: bool| {
        t.canvas.resize(w, w * 9 / 16);
        t.canvas.set(Craft { quality: 1, sharpness, half, vsync: false });
        for _ in 0..t.canvas.whole() + 3 { t.draw(0.0).unwrap(); }
        t.picture()
    };
    let first = see(480, 1.0, false);
    let whole = squares(&first, 480, 0);
    let moved = apart(&whole, &squares(&first, 480, 1));
    for sharpness in [0.5, 0.33, 0.25] {
        let d = apart(&whole, &squares(&see(480, sharpness, false), 480, 0));
        println!("{sharpness}: {d:.2}, moved by a point {moved:.2}");
        assert!(d < moved, "with sharpness {sharpness} the picture differs by {d:.2}, more than one moved by a point ({moved:.2})");
    }
    // Half of the rows and columns, enlarged, must look like a window of half the size.
    let small = squares(&see(480, 1.0, false), 480, 0);
    for sharpness in [1.0, 0.5] {
        let d = apart(&small, &squares(&see(960, sharpness, true), 960, 0));
        println!("{sharpness}, enlarged: {d:.2}");
        assert!(d < moved, "enlarged with sharpness {sharpness} the picture differs by {d:.2}, more than one moved by a point ({moved:.2})");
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

/// Land that rises under the pointer comes ever closer to the eye. It must not be cut open: whatever the eye meets first
/// has to lie beyond the nearest plane, or a hole would show the empty dark behind it.
#[test]
fn a_mountain_raised_before_the_eye_has_no_holes() {
    let mut t = Table::new();
    t.begin(4, 128);
    let p = vec2(76.0, 60.0);
    // A world in a hurry changes in every picture, as it does on a slow computer.
    t.link.send(Cmd::Speed(10.0));
    for (dist, hand) in [(25.0, vec2(330.0, 150.0)), (14.0, vec2(250.0, 200.0)), (60.0, vec2(300.0, 190.0))] {
        while !t.turn(p, dist, 16.0) {}
        let (mut cut, mut worst, mut top) = (0, f32::MAX, 0.0f32);
        for i in 0..330 {
            if i < 260 && let Some(q) = t.stage.under(hand) { t.link.send(Cmd::Cast { power: Power::Raise, pos: q, to: q, size: 2 }); top = top.max(t.stage.ground.height(q)); }
            t.turn(p, dist, 16.0);
            t.canvas.rest(&t.stage, Instant::now() + Duration::from_millis(5));
            let v = &t.stage.view;
            for y in 0..12 { for x in 0..20 {
                let ray = v.ray(vec2(x as f32 / 19.0 * 480.0, y as f32 / 11.0 * 270.0));
                let Some(h) = t.stage.ground.hit(v.eye, ray) else { continue };
                let deep = (h - v.eye).dot(v.fwd);
                worst = f32::min(worst, deep / v.near);
                cut += (deep < v.near) as u32;
            } }
            if i % 10 == 9 && let Ok(d) = std::env::var("SEE") { let s = t.picture(); std::fs::write(format!("{d}/{dist}-{i:03}.raw"), &s).unwrap(); }
        }
        println!("from {dist}: land up to {top}, closest at {worst} of the nearest plane");
        assert!(top > 6.0, "the land did not rise ({top})");
        assert!(cut == 0, "from {dist}: {cut} rays meet land that is cut away, the closest at {worst} of the nearest plane");
    }
}

/// A mountain between the eye and the place looked at makes the eye look down more steeply, and only for as long as it is
/// needed.
#[test]
fn no_mountain_hides_the_place_looked_at() {
    let mut t = Table::new();
    t.begin(4, 128);
    let (p, dist) = (vec2(76.0, 60.0), 40.0);
    let plain = |t: &Table| { let c = t.stage.cam; mundarium::gfx::cam::Camera { over: 0.0, rise: 0.0, ..c }.pitch() };
    // How far before the place the line of sight ends. Where the land falls away behind it the line goes on for a little.
    let miss = |t: &Table| {
        let c = t.stage.cam;
        let v = c.view(vec2(480.0, 270.0));
        let to = vec3(p.x, t.stage.ground.surface(p) + 0.35, p.y);
        let back = (vec2(v.eye.x, v.eye.z) - p).normalize();
        t.stage.ground.hit(v.eye, (to - v.eye).normalize()).map_or(99.0, |h| { let d = (vec2(h.x, h.z) - p).dot(back); if d < 0.0 { -d * 0.25 } else { d } })
    };
    while !t.turn(p, dist, 16.0) {}
    for _ in 0..200 { t.stage.move_camera(0.016); }
    assert!(t.stage.cam.over < 0.02 && miss(&t) < 1.5, "open land needs no other angle ({}, {})", t.stage.cam.over, miss(&t));
    // The eye stands to the south.
    for _ in 0..260 { t.link.send(Cmd::Cast { power: Power::Raise, pos: p + vec2(0.0, 8.0), to: p + vec2(0.0, 8.0), size: 1 }); t.turn(p, dist, 16.0); std::thread::sleep(Duration::from_millis(3)); }
    for _ in 0..300 { t.turn(p, dist, 16.0); }
    let ridge = (0..40).map(|i| t.stage.ground.height(p + vec2(0.0, i as f32 * 0.5))).fold(0.0, f32::max);
    println!("a ridge of {ridge:.1} over {:.1}, {:.2} steeper than {:.2}, missed by {:.2}", t.stage.ground.surface(p), t.stage.cam.over, plain(&t), miss(&t));
    assert!(ridge > t.stage.ground.surface(p) + 7.0, "the ridge did not rise ({ridge})");
    assert!(t.stage.cam.over > 0.1 && miss(&t) < 1.5, "the place is hidden: the line of sight ends {} away", miss(&t));
    // A flight there knows the angle beforehand.
    let over = t.stage.cam.over;
    t.stage.fly(vec2(20.0, 20.0), 60.0, 0.0, 1.0);
    while t.stage.flight.is_some() { t.stage.move_camera(0.016); }
    t.stage.fly(p, dist, 0.0, 1.0);
    while t.stage.flight.is_some() { t.stage.move_camera(0.016); }
    assert!((t.stage.cam.over - over).abs() < 0.05 && miss(&t) < 1.5, "after a flight {} instead of {over}, missed by {}", t.stage.cam.over, miss(&t));
}

/// A driver that starts anew takes the graphics card away from every program. The game has to notice and must not fall over
/// it; then it opens the card again. Where there is no driver for any card, not even a slow one, there is nothing to see.
#[test]
fn a_lost_card_is_noticed_and_opened_again() {
    let mut t = Table::by(Renderer::Card);
    if !t.canvas.card() { println!("no graphics driver here: {:?}", t.canvas.why); return; }
    let craft = t.canvas.craft();
    let again = |t: &mut Table| {
        t.canvas = Canvas::open(None, (480, 270), Renderer::Card, craft, &t.stage, 2).unwrap();
        assert!(t.canvas.card(), "{:?}", t.canvas.why);
        t.stage.ground.renew();
    };
    t.begin(5, 128);
    let mut failed = vec![];
    for round in 0..3 {
        // A virtual card throws a picture away now and then. The game opens it again, and so does this.
        let mut n = 0;
        while n < 4 {
            t.canvas.ready();
            match t.attempt(Vec2::splat(64.0), 40.0, 0.0) {
                Ok(drawn) => n += drawn as i32,
                Err(e) => { failed.push(e); assert!(failed.len() < 4, "the card fails again and again: {failed:?}"); again(&mut t); n = 0; }
            }
        }
        let p = t.picture();
        let (dark, bright) = p.chunks(4).fold((255, 0), |(a, b), c| (a.min(c[1]), b.max(c[1])));
        assert!(bright > dark + 60, "round {round}: the card shows nothing ({dark} to {bright}), {failed:?}");
        // Once the whole card goes, once a single picture gets lost, about which the driver says nothing.
        let told = if round != 1 { t.canvas.lose(); 1 } else { t.canvas.waste(); 4 };
        let e = (0..told).find_map(|_| { t.canvas.ready(); t.canvas.draw(&t.stage, true, &mut t.paint, 0.0, None, false).err() }).unwrap_or_else(|| panic!("round {round}: nobody noticed"));
        println!("round {round}: {e}");
        assert!(!e.is_empty());
        again(&mut t);
    }
    if !failed.is_empty() { println!("the card failed by itself: {failed:?}"); }
}
/// When the game breaks down, the world is saved first, and the next start finds it.
#[test]
fn a_crash_saves_the_world() {
    let dir = std::env::temp_dir().join(format!("mundarium-crash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("script.txt");
    std::fs::write(&script, "wait 1\nnew 5 128\nwait 1\nspeed 4\nuntil 1\ncrash\nwait 60\nquit\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mundarium")).args(["--blind", "--cpu", "--mute", "--size", "480x270", "--threads", "2", "--data"]).arg(&dir).arg("--script").arg(&script).output().unwrap();
    assert!(!out.status.success(), "it goes on as if nothing had happened");
    let told = std::fs::read_to_string(dir.join("crash.txt")).unwrap();
    assert!(told.contains("on purpose"), "{told}");
    let saves: Vec<_> = std::fs::read_dir(dir.join("saves")).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(saves.len(), 1, "{saves:?}");
    let world = mundarium_sim::save::read(&mut &std::fs::read(&saves[0]).unwrap()[..]).unwrap_or_else(|_| panic!("the save is damaged")).1;
    assert_eq!((world.cfg.map.seed, world.year() >= 1), (5, true));
    let _ = std::fs::remove_dir_all(&dir);
}
/// Nobody loses a world by going to another one: neither for a new one nor for one from the list.
#[test]
fn a_world_left_for_another_is_kept() {
    let dir = std::env::temp_dir().join(format!("mundarium-left-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (script, file) = (dir.join("script.txt"), dir.join("other.mun"));
    let lines = format!("wait 0.2\nnew 7 128\nwait 0.5\nspeed 4\nuntil 1\nsave {}\nwait 0.5\nnew 5 128\nwait 0.5\nspeed 4\nuntil 1\nnew 6 128\nwait 0.5\nspeed 4\nuntil 2\nload {}\nwait 1.5\ncrash\nwait 60\nquit\n", file.display(), file.display());
    std::fs::write(&script, lines).unwrap();
    std::process::Command::new(env!("CARGO_BIN_EXE_mundarium")).args(["--blind", "--cpu", "--mute", "--size", "480x270", "--threads", "2", "--data"]).arg(&dir).arg("--script").arg(&script).output().unwrap();
    let mut kept: Vec<(u64, u32)> = std::fs::read_dir(dir.join("saves")).unwrap().map(|e| {
        let w = mundarium_sim::save::read(&mut &std::fs::read(e.unwrap().path()).unwrap()[..]).unwrap_or_else(|_| panic!("a save is damaged")).1;
        (w.cfg.map.seed, w.year())
    }).collect();
    kept.sort_unstable();
    for (seed, year) in [(5, 1), (6, 2), (7, 1)] { assert!(kept.iter().any(|k| k.0 == seed && k.1 >= year), "world {seed} is gone, there are {kept:?}"); }
    // The world of the title was never played.
    assert!(kept.iter().all(|k| (5..=7).contains(&k.0)), "{kept:?}");
    let _ = std::fs::remove_dir_all(&dir);
}
/// Another world may come while anything at all stands on the screen: every map over the land, every panel and every card.
#[test]
fn another_world_comes_whatever_is_open() {
    let dir = std::env::temp_dir().join(format!("mundarium-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (script, file) = (dir.join("script.txt"), dir.join("other.mun"));
    let maps = Layer::ALL.len() - 1;
    let cards = ["town 0", "state 0", "person", "building", "building Hall", ""];
    let panels = ["KeyG", "KeyC", "KeyB", ""];
    let mut lines = format!("wait 0.2\nnew 5 128\nwait 0.5\nspeed 4\nuntil 1\nsave {}\nwait 0.5\n", file.display());
    let mut worlds = 1;
    for i in 1..=maps {
        // By turns a new world, a stored one, and both again while the observer leads, who has laid the map aside.
        for (j, come) in ["new 6 128".to_string(), format!("load {}", file.display())].iter().enumerate() {
            lines += &format!("observe off\nwait 0.3\n{}\nkey {}\n", cards[(i + j) % cards.len()], panels[(i * 2 + j) % panels.len()]);
            lines += &"key KeyL\n".repeat(i);
            lines += "wait 0.5\n";
            if (i + j) % 3 == 0 { lines += "observe on\nwait 0.3\n"; }
            lines += &format!("{come}\nwait 0.6\n");
            worlds += 1;
        }
    }
    std::fs::write(&script, lines + "quit\n").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_mundarium")).args(["--blind", "--cpu", "--mute", "--play", "--size", "960x540", "--threads", "2", "--data"]).arg(&dir).arg("--script").arg(&script).output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let came = said.lines().filter(|l| l.starts_with("> new") || l.starts_with("> load")).count();
    let told = std::fs::read_to_string(dir.join("crash.txt")).unwrap_or_default();
    assert!(out.status.success() && came == worlds, "the game broke down at world {came} of {worlds}: {told}\n{}", said.lines().rev().take(8).collect::<Vec<_>>().join("\n"));
    let _ = std::fs::remove_dir_all(&dir);
}
