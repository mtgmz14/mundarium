//! The simulation on its own thread. The window sends commands and receives pictures of the world; neither side ever
//! waits for the other.
use glam::Vec2;
use mundarium_sim::model::YEAR;
use mundarium_sim::power::{Power, Refusal};
use mundarium_sim::save::{self, Header};
use mundarium_sim::util::Id;
use mundarium_sim::view::*;
use mundarium_sim::world::{World, WorldCfg};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Time between two published pictures.
pub const BEAT: f32 = 0.1;

pub enum Cmd {
    /// Steps per normal step; 0 stops time.
    Speed(f32),
    Cast { power: Power, pos: Vec2, to: Vec2, size: u8 },
    Focus(Focus),
    Records,
    Save(Box<SaveJob>),
    Load(PathBuf),
    /// A world that comes with the game.
    Open(&'static [u8]),
    /// A new world, and how many years of it pass before anybody looks.
    New(Box<WorldCfg>, u32),
    Favourite(Id, bool),
    Rename(String),
    /// Asks for the fingerprint of the world.
    Print,
    /// Sets the clock: 0 midnight, 0.5 noon. For pictures.
    Day(f32),
    Quit,
}
pub struct SaveJob { pub path: PathBuf, pub name: String, pub auto: bool, pub stamp: u64, pub thumb: (u16, u16, Vec<u8>) }

pub enum Note {
    /// A new world is ready; pictures with the same `era` belong to it.
    Ready { era: u32, w: usize, h: usize, cfg: Box<WorldCfg>, year: u32 },
    Refused(Power, Refusal),
    Saved { path: PathBuf, auto: bool },
    SaveFailed(String),
    LoadFailed(String),
    Records(Box<Records>),
    /// Two worlds with the same step and the same fingerprint are the same in every detail.
    Print { tick: u64, digest: u64 },
}

/// One picture of the world on its way to the window.
#[derive(Default)]
pub struct Parcel { pub era: u32, /** Step shown by the picture before this one. */ pub from: u64, pub frame: Frame, /** Milliseconds of computing per step. */ pub cost: f32, /** Steps per second really made. */ pub rate: f32 }
#[derive(Default)]
struct Slot { full: Mutex<Option<Box<Parcel>>>, spare: Mutex<Option<Box<Parcel>>>, /** The newest step of the world. */ tick: AtomicU64 }

/// The years of a new world that pass behind the curtain.
#[derive(Default)]
pub struct Past { pub years: AtomicU32, pub year: AtomicU32, pub towns: AtomicU32, pub people: AtomicU32, /** The player does not want to wait for the rest. */ pub enough: AtomicBool }
impl Past {
    fn live(&self, w: &mut World, years: u32) {
        for t in 0..years as u64 * YEAR {
            if t % 60 == 0 {
                for (to, n) in [(&self.year, w.year()), (&self.towns, w.towns.len() as u32), (&self.people, w.people.len() as u32)] { to.store(n, Relaxed); }
                if self.enough.load(Relaxed) { return; }
            }
            w.tick();
            w.fx.clear();
        }
    }
}

pub struct Link { tx: Sender<Cmd>, pub notes: Receiver<Note>, slot: Arc<Slot>, pub past: Arc<Past>, thread: Option<std::thread::JoinHandle<()>> }

impl Link {
    pub fn start() -> Link {
        let (tx, rx) = channel();
        let (out, notes) = channel();
        let slot = Arc::new(Slot::default());
        let s = slot.clone();
        let past = Arc::new(Past::default());
        let p = past.clone();
        let thread = std::thread::Builder::new().name("world".into()).stack_size(8 << 20).spawn(move || { crate::pool::give_way(); Mill::new(rx, out, s, p).run() }).expect("cannot start a thread");
        Link { tx, notes, slot, past, thread: Some(thread) }
    }
    pub fn send(&self, c: Cmd) { let _ = self.tx.send(c); }
    /// Takes the newest picture, if there is one, and hands back the one that is no longer needed.
    pub fn take(&self, old: Option<Box<Parcel>>) -> Result<Box<Parcel>, Option<Box<Parcel>>> {
        let Some(p) = self.slot.full.lock().unwrap().take() else { return Err(old) };
        if let Some(o) = old { *self.slot.spare.lock().unwrap() = Some(o); }
        Ok(p)
    }
    pub fn waiting(&self) -> bool { self.slot.full.lock().unwrap().is_some() }
    /// The newest step of the world, which the picture follows.
    pub fn tick(&self) -> u64 { self.slot.tick.load(Relaxed) }
    pub fn alive(&self) -> bool { self.thread.as_ref().is_some_and(|t| !t.is_finished()) }
}
impl Drop for Link { fn drop(&mut self) { let _ = self.tx.send(Cmd::Quit); if let Some(t) = self.thread.take() { let _ = t.join(); } } }

struct Mill {
    rx: Receiver<Cmd>, out: Sender<Note>, slot: Arc<Slot>, past: Arc<Past>,
    world: Option<Box<World>>, era: u32, focus: Focus, speed: f32, seen: u64, from: u64,
    owed: f32, last: Instant, shown: Instant, fresh: bool, cost: f32, rate: f32,
    /// Something the player did waits to be shown.
    hurry: bool,
    /// Worlds being created or read on other threads.
    coming: Option<Receiver<Result<Box<World>, String>>>,
}
impl Mill {
    fn new(rx: Receiver<Cmd>, out: Sender<Note>, slot: Arc<Slot>, past: Arc<Past>) -> Mill { let now = Instant::now(); Mill { rx, out, slot, past, world: None, era: 0, focus: Focus::None, speed: 1.0, seen: 0, from: 0, owed: 0.0, last: now, shown: now, fresh: false, cost: 0.0, rate: 0.0, hurry: false, coming: None } }

    fn run(mut self) {
        loop {
            let wait = self.pause();
            match self.rx.recv_timeout(wait) {
                Ok(c) => { if !self.obey(c) { return; } while let Ok(c) = self.rx.try_recv() { if !self.obey(c) { return; } } }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            if let Some(r) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) { self.coming = None; match r { Ok(w) => self.adopt(w), Err(e) => { let _ = self.out.send(Note::LoadFailed(e)); } } }
            self.step();
        }
    }
    /// How long nothing will have to be done.
    fn pause(&self) -> Duration {
        if self.world.is_none() || self.speed <= 0.0 { return Duration::from_millis(if self.coming.is_some() || self.fresh { 10 } else { 100 }); }
        let rate = 10.0 * self.speed;
        let due = ((1.0 - self.owed) / rate - self.last.elapsed().as_secs_f32()).max(0.0);
        // With a finished picture waiting to be taken there is no hurry; without one the next should come on time.
        Duration::from_secs_f32(due.min(0.05))
    }
    fn step(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        let Some(w) = &mut self.world else { return };
        if self.speed > 0.0 {
            let rate = 10.0 * self.speed;
            // When nobody has taken the last picture for a second, the world waits: it must not run away from the eye.
            if (w.tick - self.from) as f32 > rate.max(6.0) && self.slot.full.lock().unwrap().is_some() { self.owed = 0.0; return; }
            // Time lost to a slow computer is not made up for; the world simply goes slower.
            self.owed = (self.owed + dt * rate).min((rate * 0.25).max(2.0));
            let mut n = 0;
            while self.owed >= 1.0 { w.tick(); self.owed -= 1.0; n += 1; if now.elapsed().as_secs_f32() > 0.06 { break; } }
            if n > 0 { self.fresh = true; let ms = now.elapsed().as_secs_f32() * 1000.0 / n as f32; self.cost += (ms - self.cost) * 0.05; }
            self.slot.tick.store(w.tick, Relaxed);
            let made = n as f32 / dt.max(1e-4);
            self.rate += (made - self.rate) * (dt * 0.9).min(1.0);
        }
        if self.fresh && (self.hurry || self.shown.elapsed().as_secs_f32() >= BEAT * 0.96) { self.publish(); }
    }
    fn publish(&mut self) {
        let Some(w) = &mut self.world else { return };
        // The last picture has not been looked at yet; the next one will hold everything that happened since.
        if self.slot.full.lock().unwrap().is_some() { return; }
        let mut p = self.slot.spare.lock().unwrap().take().unwrap_or_default();
        if p.era != self.era { *p = Parcel::default(); }
        // Keep the rhythm even when a step took a little longer.
        let late = self.shown.elapsed().as_secs_f32() - BEAT;
        self.shown = Instant::now() - Duration::from_secs_f32(late.clamp(0.0, BEAT * 0.5));
        p.frame.chunks.clear(); p.frame.fx.clear(); p.frame.news.clear();
        w.frame(self.focus, self.seen, &mut p.frame);
        self.seen = p.frame.news_count;
        (p.era, p.from, p.cost, p.rate) = (self.era, self.from, self.cost, self.rate);
        self.from = w.tick;
        (self.fresh, self.hurry) = (false, false);
        *self.slot.full.lock().unwrap() = Some(p);
    }
    fn adopt(&mut self, w: Box<World>) {
        self.era += 1;
        let _ = self.out.send(Note::Ready { era: self.era, w: w.map.w, h: w.map.h, cfg: Box::new(w.cfg.clone()), year: w.year() });
        *self.slot.full.lock().unwrap() = None;
        (self.seen, self.from, self.owed, self.fresh, self.focus, self.rate) = (0, w.tick, 0.0, true, Focus::None, 10.0 * self.speed);
        self.slot.tick.store(w.tick, Relaxed);
        self.world = Some(w);
        self.world.as_mut().unwrap().set_pace(self.speed.max(1.0));
        self.publish();
    }
    fn elsewhere(&mut self, f: impl FnOnce() -> Result<Box<World>, String> + Send + 'static) {
        let (tx, rx) = channel();
        self.coming = Some(rx);
        std::thread::Builder::new().name("new world".into()).stack_size(8 << 20).spawn(move || { let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err("internal error".into())); let _ = tx.send(r); }).expect("cannot start a thread");
    }
    fn obey(&mut self, c: Cmd) -> bool {
        match c {
            Cmd::Quit => return false,
            Cmd::Speed(s) => { self.speed = s; if let Some(w) = &mut self.world { w.set_pace(s.max(1.0)); } if s == 0.0 { self.owed = 0.0; } self.rate = 10.0 * s; self.last = Instant::now(); }
            Cmd::Cast { power, pos, to, size } => if let Some(w) = &mut self.world { if let Err(e) = w.cast(power, pos, to, size) { let _ = self.out.send(Note::Refused(power, e)); } (self.fresh, self.hurry) = (true, true); }
            Cmd::Focus(f) => { self.focus = f; self.fresh = true; }
            Cmd::Records => if let Some(w) = &self.world { let _ = self.out.send(Note::Records(Box::new(w.records()))); }
            Cmd::Favourite(id, on) => if let Some(p) = self.world.as_mut().and_then(|w| w.people.get_mut(id)) { p.favourite = on; self.fresh = true; }
            Cmd::Print => if let Some(w) = &self.world { let _ = self.out.send(Note::Print { tick: w.tick, digest: w.digest() }); }
            Cmd::Day(d) => if let Some(w) = &mut self.world { w.day = d.rem_euclid(1.0); self.fresh = true; }
            Cmd::Rename(n) => if let Some(w) = &mut self.world { w.cfg.name = n; }
            Cmd::New(cfg, years) => {
                let past = self.past.clone();
                past.years.store(years, Relaxed); past.year.store(0, Relaxed); past.enough.store(false, Relaxed);
                self.elsewhere(move || { let mut w = Box::new(World::new(*cfg)); past.live(&mut w, years); Ok(w) });
            }
            Cmd::Open(b) => self.elsewhere(move || save::read(&mut &b[..]).map(|r| Box::new(r.1)).map_err(|e| e.to_string())),
            Cmd::Load(p) => self.elsewhere(move || std::fs::File::open(&p).map_err(|e| e.to_string()).and_then(|f| save::read(&mut std::io::BufReader::new(f)).map(|r| Box::new(r.1)).map_err(|e| e.to_string()))),
            Cmd::Save(j) => if let Some(w) = &mut self.world {
                w.cfg.name = j.name.clone();
                let head = Header { saved_at: j.stamp, auto: j.auto, thumb: j.thumb.clone(), ..save::header_of(w) };
                let mut bytes = vec![];
                let r = save::write(w, &head, &mut bytes).map_err(|e| e.to_string());
                let out = self.out.clone();
                // Writing to a slow disk must not stop the world.
                std::thread::spawn(move || {
                    // First beside, then in place: a crash or a full disk never destroys the previous save.
                    let tmp = j.path.with_extension("part");
                    let r = r.and_then(|_| std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &j.path)).map_err(|e| { let _ = std::fs::remove_file(&tmp); e.to_string() }));
                    let _ = out.send(match r { Ok(()) => Note::Saved { path: j.path, auto: j.auto }, Err(e) => Note::SaveFailed(e) });
                });
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mundarium_sim::map::MapCfg;
    fn cfg() -> WorldCfg { WorldCfg { map: MapCfg { seed: 5, size: 128, ..Default::default() }, ..Default::default() } }
    fn next(l: &Link, old: Option<Box<Parcel>>) -> Box<Parcel> { let mut o = old; for _ in 0..400 { match l.take(o) { Ok(p) => return p, Err(b) => { o = b; std::thread::sleep(Duration::from_millis(10)); } } } panic!("no picture came") }
    fn ready(l: &Link) -> u32 { loop { if let Note::Ready { era, .. } = l.notes.recv_timeout(Duration::from_secs(20)).expect("no answer") { return era; } } }

    #[test]
    fn pictures_follow_each_other_without_gaps() {
        let l = Link::start();
        l.send(Cmd::New(Box::new(cfg()), 0));
        assert_eq!(ready(&l), 1);
        let a = next(&l, None);
        assert_eq!(a.frame.chunks.len(), 64, "the first picture carries the whole map");
        let t = a.frame.tick;
        let b = next(&l, Some(a));
        assert_eq!(b.from, t);
        assert!(b.frame.tick > t);
    }
    #[test]
    fn years_pass_behind_the_curtain() {
        let l = Link::start();
        l.send(Cmd::Speed(0.0));
        l.send(Cmd::New(Box::new(cfg()), 3));
        ready(&l);
        let a = next(&l, None);
        assert_eq!(a.frame.tick, 3 * YEAR);
        // It is the very world that would have come of it before the player's eyes.
        let mut w = World::new(cfg());
        for _ in 0..3 * YEAR { w.tick(); w.fx.clear(); }
        l.send(Cmd::Print);
        loop { if let Note::Print { tick, digest } = l.notes.recv_timeout(Duration::from_secs(20)).unwrap() { assert_eq!((tick, digest), (w.tick, w.digest())); break; } }
        // Whoever does not want to wait gets what there is so far.
        l.send(Cmd::New(Box::new(cfg()), 5000));
        while l.past.year.load(Relaxed) < 2 || l.past.years.load(Relaxed) != 5000 { std::thread::sleep(Duration::from_millis(2)); }
        l.past.enough.store(true, Relaxed);
        ready(&l);
        let b = next(&l, Some(a));
        assert!((2 * YEAR..2000 * YEAR).contains(&b.frame.tick), "{}", b.frame.tick);
    }
    #[test]
    fn saving_and_loading_through_files() {
        let dir = std::env::temp_dir().join(format!("mundarium-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.mun");
        let l = Link::start();
        l.send(Cmd::Speed(0.0));
        l.send(Cmd::New(Box::new(cfg()), 0));
        ready(&l);
        let a = next(&l, None);
        l.send(Cmd::Save(Box::new(SaveJob { path: path.clone(), name: "Próba".into(), auto: false, stamp: 7, thumb: (1, 1, vec![1, 2, 3]) })));
        loop { match l.notes.recv_timeout(Duration::from_secs(20)).unwrap() { Note::Saved { .. } => break, Note::SaveFailed(e) => panic!("{e}"), _ => {} } }
        let h = save::read_header(&mut std::fs::File::open(&path).unwrap()).unwrap();
        assert_eq!((h.name.as_str(), h.saved_at, h.thumb.2.len()), ("Próba", 7, 3));
        l.send(Cmd::Load(path.clone()));
        assert_eq!(ready(&l), 2);
        let b = next(&l, Some(a));
        assert_eq!(b.era, 2);
        std::fs::write(&path, b"nonsense").unwrap();
        l.send(Cmd::Load(path));
        assert!(matches!(l.notes.recv_timeout(Duration::from_secs(20)).unwrap(), Note::LoadFailed(_)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
