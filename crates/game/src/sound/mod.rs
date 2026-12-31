//! What the world sounds like from where the camera is: surroundings, events, signals and quiet music.
//! The mixer knows nothing about sound cards, so everything can be rendered, measured and tested without one.
pub mod bank;
pub mod look;
pub mod mixer;
pub mod music;
pub mod synth;
use crate::gfx::whales::Swimmer;
use crate::stage::Stage;
use crate::store::Settings;
use crate::ui::Tick;
use bank::{Bank, SOUNDS, Snd};
use glam::{Vec2, vec2};
use mixer::{Air, Chime, Levels, Mixer, Msg};
use mundarium_sim::chronicle::Fact;
use mundarium_sim::map::{Biome, Tree};
use mundarium_sim::model::{Fx, Hazard, Sky, YEAR};
use mundarium_sim::util::{Id, lerp, sat, smooth};
use mundarium_sim::view::Frame;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};

/// Where the listener stands.
#[derive(Clone, Copy, Debug)]
pub struct Ear { pub at: Vec2, pub dist: f32, pub yaw: f32 }
impl Ear {
    /// Loudness, distance as a share of the reach of the sound, and side, of something at `p`.
    fn hear(&self, p: Vec2, reach: f32) -> Option<(f32, f32, f32)> {
        let v = p - self.at;
        // The camera hangs in the air, so from high above only great things are heard.
        let d = (v.length_squared() + (self.dist * 0.42).powi(2)).sqrt();
        let x = d / reach;
        if x > 1.6 { return None; }
        let side = v.x * self.yaw.cos() + v.y * self.yaw.sin();
        Some((1.0 / (1.0 + (x * 2.0).powi(2)), sat(x), (side / (self.dist * 0.55 + 4.0)).clamp(-1.0, 1.0)))
    }
}

/// State of the program that matters for the sound.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> { pub paused: bool, pub silent: bool, pub ticks: &'a [Tick] }

pub struct Sound {
    tx: SyncSender<Msg>,
    /// Someone is listening: a device is open or the sound is being recorded.
    on: Arc<AtomicBool>,
    was_on: bool,
    mixer: Arc<Mutex<Mixer>>,
    #[cfg(feature = "sound")]
    device: Option<device::Device>,
    levels: Levels, air: Air, since: f32,
    /// Seconds until a sound may be heard again.
    rest: [f32; SOUNDS], news_rest: f32,
    era: u32, fresh: u32, beams: usize,
    /// Trains that stood still in the last picture, and how far the pistons of the nearest one have got.
    stood: Vec<Id>, puff: f32,
    /// Seconds until the screws of the nearest airship are heard anew.
    hum: f32,
    /// Until when whales and dolphins have been listened to.
    swam: f32,
    tape: Option<look::Wav>, owed: f64,
}
impl Sound {
    /// Opens the sound device in the background; the game never waits for it and goes on without one.
    pub fn start(seed: u32) -> Sound {
        #[allow(unused_mut)]
        let mut s = Sound::with(seed, false);
        #[cfg(feature = "sound")]
        { s.device = Some(device::Device::open(s.mixer.clone(), s.on.clone())); }
        s
    }
    /// Without a device; everything goes to a file instead, exactly in step with the game.
    pub fn record(seed: u32, path: &std::path::Path) -> std::io::Result<Sound> { let mut s = Sound::with(seed, true); s.tape = Some(look::Wav::create(path)?); s.on.store(true, Ordering::Relaxed); Ok(s) }
    pub fn none() -> Sound { Sound::with(1, true) }
    fn with(seed: u32, quiet: bool) -> Sound {
        let (tx, rx) = sync_channel(1024);
        let bank = Arc::new(OnceLock::new());
        if !quiet { let b = bank.clone(); std::thread::Builder::new().name("sounds".into()).spawn(move || { let _ = b.set(Bank::new()); }).ok(); } else { let _ = bank.set(Bank::new()); }
        let zero = Levels { all: -1.0, music: 0.0, air: 0.0, fx: 0.0 };
        Sound { tx, on: Arc::new(AtomicBool::new(false)), was_on: false, mixer: Arc::new(Mutex::new(Mixer::new(bank, rx, seed))), #[cfg(feature = "sound")] device: None, levels: zero, air: Air::default(), since: 0.0, rest: [0.0; SOUNDS], news_rest: 0.0, stood: vec![], puff: 0.0, hum: 0.0, swam: 0.0, era: 0, fresh: 0, beams: 0, tape: None, owed: 0.0 }
    }
    /// True when something would be heard.
    pub fn alive(&self) -> bool { self.on.load(Ordering::Relaxed) }
    fn send(&self, m: Msg) { if let Err(TrySendError::Disconnected(_)) = self.tx.try_send(m) { self.on.store(false, Ordering::Relaxed); } }
    fn play(&mut self, snd: Snd, loud: f32, pan: f32, far: f32, rate: f32, wait: f32, rest: f32) {
        if self.rest[snd as usize] > 0.0 || loud < 0.008 { return; }
        self.rest[snd as usize] = rest;
        self.send(Msg::Play { snd, loud, pan, far, rate, wait });
    }
    /// A sound from a place in the world.
    fn from(&mut self, ear: &Ear, p: Vec2, reach: f32, snd: Snd, loud: f32, rate: f32, wait: f32, rest: f32) { if let Some((near, far, pan)) = ear.hear(p, reach) { self.play(snd, loud * near, pan, far, rate, wait, rest); } }

    /// One round of the game.
    pub fn turn(&mut self, stage: &Stage, set: &Settings, now: Now, dt: f32) {
        let on = self.alive();
        for r in &mut self.rest { *r -= dt; }
        self.news_rest -= dt;
        if !on { self.was_on = false; self.fresh = stage.fresh; self.era = stage.era; return; }
        let l = Levels { all: if now.silent { 0.0 } else { set.volume * set.volume }, music: set.music, air: set.ambience, fx: set.effects };
        if l != self.levels || !self.was_on { self.levels = l; self.send(Msg::Levels(l)); self.since = 1.0; #[cfg(feature = "sound")] if let Some(d) = &self.device { d.rest(l.all <= 0.0); } }
        self.was_on = true;
        if l.all > 0.0 {
            for t in now.ticks { match t { Tick::Hover => self.play(Snd::Tick, 0.35, 0.0, 0.0, 1.0, 0.0, 0.03), Tick::Press => self.play(Snd::Press, 0.5, 0.0, 0.0, 1.0, 0.0, 0.03), Tick::Toggle => self.play(Snd::Press, 0.5, 0.0, 0.0, 1.35, 0.0, 0.03), Tick::Refuse => self.play(Snd::Refuse, 0.6, 0.0, 0.0, 1.0, 0.0, 0.2) } }
            let ear = Ear { at: stage.cam.at, dist: stage.cam.dist, yaw: stage.cam.yaw };
            if let Some(f) = stage.frame() {
                if stage.era != self.era || stage.fresh != self.fresh {
                    // The first picture tells old news.
                    if stage.era == self.era && stage.fresh > 1 { self.events(&ear, f); self.news(f); }
                    self.era = stage.era; self.fresh = stage.fresh;
                }
                if !now.paused { self.engines(&ear, stage, f, dt); }
                self.since += dt;
                if self.since > 0.15 { self.since = 0.0; let a = surroundings(&ear, stage, f, now.paused); if a != self.air { self.air = a; self.send(Msg::Air(a)); } }
            }
        }
        if self.tape.is_some() { self.owed += dt as f64 * synth::RATE as f64; let n = self.owed as usize; self.owed -= n as f64; let mut b = vec![0.0; n * 2]; self.mixer.lock().unwrap().render(&mut b); if let Some(t) = &mut self.tape { t.add(&b); } }
    }

    /// Engines at work: the nearest one puffs with every stroke, and each whistles when it sets off. Whales breathe.
    fn engines(&mut self, ear: &Ear, stage: &Stage, f: &Frame, dt: f32) {
        for t in &f.trains { if !t.stands && self.stood.contains(&t.line) { self.from(ear, t.pos, 85.0, Snd::Whistle, 0.24, 0.94 + 0.05 * (t.culture as u8 as f32), 0.0, 5.0); } }
        self.stood.clear();
        self.stood.extend(f.trains.iter().filter(|t| t.stands).map(|t| t.line));
        self.hum -= dt;
        if self.hum <= 0.0 && let Some(a) = f.airships.iter().filter(|a| !a.moored && !a.down).min_by(|a, b| a.pos.distance_squared(ear.at).total_cmp(&b.pos.distance_squared(ear.at))) {
            let rate = [1.0, 1.10, 0.94, 0.84][a.culture as usize];
            self.hum = 1.8 / rate;
            self.from(ear, a.pos, 44.0, Snd::Drone, 0.13 + 0.12 * smooth(0.0, 0.25, a.speed), rate, 0.0, 0.0);
        }
        for b in stage.blows(&mut self.swam, ear.at, 60.0) {
            let whale = b.what == Swimmer::Whale;
            if whale && !b.leap { self.from(ear, b.at, 46.0, Snd::Spout, 0.24 * b.size, 1.0 / b.size.powf(0.45), 0.0, 0.1); }
            if b.leap { self.from(ear, b.at, if whale { 60.0 } else { 20.0 }, Snd::Splash, if whale { 0.55 } else { 0.12 }, if whale { 0.62 } else { 1.35 }, 0.0, 0.08); }
        }
        let Some(t) = f.trains.iter().filter(|t| t.speed > 0.01).min_by(|a, b| a.pos.distance_squared(ear.at).total_cmp(&b.pos.distance_squared(ear.at))) else { return };
        // In fast time the strokes would run into one another.
        self.puff += (t.speed * stage.pace * YEAR as f32 * 0.9).min(6.5) * dt;
        if self.puff >= 1.0 { self.puff %= 1.0; self.from(ear, t.pos, 30.0, Snd::Chuff, 0.20 + 0.10 * smooth(0.42, 0.05, t.speed), 0.88 + 0.5 * t.speed, 0.0, 0.0); }
    }
    fn events(&mut self, ear: &Ear, f: &Frame) {
        let mut spread = 0.0f32;
        // Many things of one picture must not fall on the same instant.
        let mut next = || { spread = (spread + 0.061_8) % 0.17; spread };
        for x in &f.fx {
            match *x {
                Fx::Hit(p) => self.from(ear, p, 26.0, Snd::Clash, 0.30, 1.0, next(), 0.09),
                Fx::Arrow(p, _) => self.from(ear, p, 22.0, Snd::Arrow, 0.22, 1.0, next(), 0.08),
                Fx::Shot(p, _) => self.from(ear, p, 60.0, Snd::Shot, 0.42, 1.0, next(), 0.06),
                Fx::Cannon(p, _) => self.from(ear, p, 130.0, Snd::Cannon, 0.62, 1.0, next(), 0.10),
                Fx::Built(p, s) => { let w = next(); for i in 0..3 { if i > 0 { self.rest[Snd::Hammer as usize] = 0.0; } self.from(ear, p, 30.0, Snd::Hammer, 0.20 + 0.05 * s, 1.0, w + i as f32 * 0.19, 0.6); } }
                Fx::Fell(p, _) => self.from(ear, p, 34.0, Snd::Fall, 0.26, 1.0, next(), 0.5),
                Fx::Rail(p) => self.from(ear, p, 46.0, Snd::Hammer, 0.24, 1.35, next(), 0.3),
                Fx::Splash(p, s) => self.from(ear, p, 24.0 + 20.0 * s, Snd::Splash, (0.12 + 0.25 * s).min(0.6), (1.15 - 0.2 * s).max(0.7), next(), 0.22),
                Fx::Lightning(p) => if let Some((near, far, pan)) = ear.hear(p, 260.0) { let d = p.distance(ear.at).max(ear.dist * 0.5); self.play(Snd::Thunder, 0.46 * near, pan * 0.6, far * 0.9, 1.0, (d * 0.013).min(2.8), 1.5); },
                Fx::Steam(p) => self.from(ear, p, 34.0, Snd::Steam, 0.22, 1.0, next(), 0.35),
                Fx::Crash(p, s) => self.from(ear, p, 40.0 + 30.0 * s, Snd::Crash, 0.30 + 0.25 * s, (1.2 - 0.2 * s).max(0.75), next(), 0.16),
                Fx::Impact(p, r) => self.from(ear, p, 200.0 + 60.0 * r, Snd::Blast, 1.35, (1.15 - r * 0.04).max(0.7), 0.0, 0.2),
                Fx::Flash(p, r) => self.from(ear, p, 120.0 + 25.0 * r, Snd::Boom, 1.05, (1.15 - r * 0.04).max(0.75), 0.0, 0.08),
                Fx::Atom(p, _) => if let Some((near, far, pan)) = ear.hear(p, 1500.0) { let d = p.distance(ear.at).max(ear.dist * 0.5); self.play(Snd::Atom, 1.6 * near.max(0.3), pan * 0.4, far, 1.0, 0.25 + (d * 0.012).min(2.5), 0.5); },
                Fx::Bless(p, _, k) => {
                    let mut also = |snd, loud, rate, wait, rest| self.from(ear, p, 150.0, snd, loud, rate, wait, rest);
                    also(Snd::Bless, 0.30, [1.0, 1.0, 1.122, 0.891, 1.335, 1.189, 1.26, 0.944][k.min(7) as usize], 0.0, 0.7);
                    match k {
                        0 | 7 => also(Snd::Splash, 0.30, 1.2, 0.05, 0.4),
                        3 => also(Snd::Shower, 0.34, 1.0, 0.1, 2.0),
                        4 => { also(Snd::Gust, 0.30, 1.7, 0.0, 1.0); also(Snd::Bell, 0.16, 1.5, 0.75, 3.0); }
                        5 => also(Snd::Wings, 0.40, 1.0, 0.1, 1.5),
                        6 => also(Snd::Gust, 0.20, 1.3, 0.0, 0.8),
                        _ => {}
                    }
                }
                Fx::Curse(p, _, k) => {
                    let mut also = |snd, loud, rate, wait, rest| self.from(ear, p, 150.0, snd, loud, rate, wait, rest);
                    also(Snd::Curse, 0.36, [1.0, 0.84, 1.12, 0.94][k.min(3) as usize], 0.0, 1.3);
                    match k { 0 => { also(Snd::Crow, 0.34, 1.0, 0.4, 0.0); also(Snd::Crow, 0.24, 0.9, 1.7, 2.5); } 1 => also(Snd::Crash, 0.24, 0.62, 0.05, 0.5), 3 => { also(Snd::Steam, 0.40, 0.62, 0.05, 1.0); also(Snd::Gust, 0.24, 0.62, 0.8, 2.5); } _ => also(Snd::Flies, 0.36, 1.0, 0.3, 2.5) }
                }
                Fx::Cheer(p) => self.from(ear, p, 40.0, Snd::Cheer, 0.26, 1.0, next(), 1.2),
                Fx::Shell(_, p, _) => self.from(ear, p, 170.0, Snd::Boom, 0.60, 1.12, 0.5 + next() * 0.4, 0.05),
                Fx::Burst(p, _) => { self.from(ear, p, 200.0, Snd::Boom, 0.75, 0.82, next(), 0.02); self.from(ear, p, 90.0, Snd::Crash, 0.70, 0.80, next(), 0.25); }
                Fx::LavaBomb(p, _) => self.from(ear, p, 150.0, Snd::Boom, 0.32, 0.8, next(), 0.22),
                Fx::Wed(p) => self.from(ear, p, 34.0, Snd::Bell, 0.10, 1.5, next(), 9.0),
                Fx::Epoch(p, _) => self.from(ear, p, 420.0, Snd::Bell, 0.30, 1.0, 0.0, 6.0),
                Fx::Whirl(p) => self.from(ear, p, 70.0, Snd::Gust, 0.35, 0.8, next(), 0.8),
                // Heard as part of the surroundings, or too small to be heard at all.
                Fx::Tremor(..) | Fx::Ignite(_) | Fx::Birth(_) | Fx::Death(_) | Fx::Coin(_) => {}
            }
        }
        let beams = f.hazards.iter().filter(|h| matches!(h, Hazard::Beam { .. })).count();
        if beams > self.beams && let Some(Hazard::Beam { pos, .. }) = f.hazards.iter().find(|h| matches!(h, Hazard::Beam { age, .. } if *age < 20)) { self.from(ear, *pos, 400.0, Snd::Beam, 0.8, 1.0, 0.0, 0.4); }
        self.beams = beams;
    }
    /// Great news has a signal of its own, short and never twice in a row.
    fn news(&mut self, f: &Frame) {
        if self.news_rest > 0.0 { return; }
        let best = f.news.iter().filter(|e| e.weight >= 3).max_by_key(|e| e.weight);
        let Some(e) = best else { return };
        let c = match &e.fact {
            Fact::War { .. } | Fact::AirRaid { .. } => Chime::War,
            Fact::Peace { .. } | Fact::Alliance { .. } | Fact::United { .. } | Fact::Miracle { .. } => Chime::Peace,
            Fact::StateFell { .. } | Fact::PeopleGone { .. } | Fact::DarkAge { .. } | Fact::PlagueBegan { .. } | Fact::TrainLost { .. } | Fact::AirshipLost { .. } => Chime::Loss,
            Fact::Epoch { .. } | Fact::Genius { .. } | Fact::Arrival { .. } | Fact::TownFounded { .. } | Fact::RailOpened { .. } | Fact::AirshipFlew { .. } => Chime::Rise,
            _ => return,
        };
        self.news_rest = 9.0;
        self.send(Msg::Chime(c));
    }
    /// Sounds that answer the hand of the player at once, before the world itself has moved.
    pub fn touch(&mut self, what: Touch) {
        match what {
            Touch::Earth => self.play(Snd::Raise, 0.34, 0.0, 0.0, 1.0, 0.0, 0.42),
            Touch::Life => self.play(Snd::Life, 0.36, 0.0, 0.0, 1.0, 0.0, 0.25),
            Touch::Rain => self.play(Snd::Gust, 0.30, 0.0, 0.0, 1.1, 0.0, 0.8),
            Touch::Fire => self.play(Snd::Gust, 0.26, 0.0, 0.0, 1.7, 0.0, 0.4),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch { Earth, Life, Rain, Fire }
impl Drop for Sound { fn drop(&mut self) { if let Some(t) = self.tape.take() { let _ = t.close(); } } }

/// Listens around the camera.
pub fn surroundings(ear: &Ear, stage: &Stage, f: &Frame, paused: bool) -> Air {
    let map = &stage.ground.map;
    let close = smooth(190.0, 24.0, ear.dist);
    let r = (ear.dist * 0.5).clamp(6.0, 60.0);
    let (mut sea, mut river, mut wood, mut meadow, mut high, mut cold, mut n) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for i in 0..56 {
        let (a, d) = (i as f32 * 2.399_963, ((i as f32 + 0.5) / 56.0).sqrt() * r);
        let p = ear.at + vec2(a.cos(), a.sin()) * d;
        if !map.inside(p) { continue; }
        let c = map.cell(p);
        n += 1.0;
        let k = map.biome(c);
        if map.is_water(c) { match k { Biome::River => river += 1.0, Biome::Lake => sea += 0.35, _ => sea += 1.0 } } else {
            if map.tree[c] != 0 && !matches!(Tree::from_u8(map.tree[c]), Tree::Dead | Tree::Cactus) { wood += 1.0; }
            if matches!(k, Biome::Meadow | Biome::Steppe | Biome::Savanna | Biome::Forest | Biome::Swamp) { meadow += 1.0; }
            high += smooth(9.0, 20.0, map.height[c]);
        }
        cold += smooth(7.0, -6.0, map.celsius(c) + (f.heat - 0.5) * 14.0);
    }
    let n = n.max(1.0);
    let part = |v: f32, full: f32| sat(v / n / full);
    let mut a = Air { sea: part(sea, 0.42) * lerp(0.30, 1.0, close), river: part(river, 0.10) * close * close, woods: part(wood, 0.35) * close, meadow: part(meadow, 0.6) * close, night: f.night, cold: cold / n, ..Default::default() };
    let gale = f.wind.length();
    a.wind = sat(0.16 + 0.10 * gale + 0.30 * (1.0 - close) + 0.34 * high / n + 0.12 * a.cold);
    for c in &f.clouds {
        let on = smooth(0.0, 35.0, c.age as f32) * smooth(c.life as f32, c.life as f32 - 70.0, c.age as f32) * smooth(c.r * 1.2, c.r * 0.6, c.pos.distance(ear.at)) * lerp(0.25, 1.0, close);
        match c.kind { Sky::Rain => a.rain = a.rain.max(on * (0.45 + 0.4 * c.power)), Sky::Storm => { a.rain = a.rain.max(on); a.wind = a.wind.max(on * 0.8); } Sky::Snow | Sky::Ash => a.wind = a.wind.max(on * 0.55) }
    }
    a.rain = sat(a.rain);
    let mut burn = 0.0;
    for &(c, s) in &f.fires { let d = map.center(c as usize).distance(ear.at); burn += s as f32 / 255.0 * smooth(r * 1.3 + 4.0, r * 0.2, d); }
    a.fire = sat((burn / 9.0).sqrt()) * lerp(0.2, 1.0, close);
    let near = |p: Vec2, reach: f32| ear.hear(p, reach).map_or(0.0, |h| h.0);
    for h in &f.hazards {
        match h {
            Hazard::Tornado { pos, .. } => a.howl = a.howl.max(sat(near(*pos, 90.0) * 1.5)),
            Hazard::Quake { pos, power, .. } => a.rumble = a.rumble.max(sat(near(*pos, 60.0 + 60.0 * power) * 1.5)),
            Hazard::Volcano { pos, .. } => a.rumble = a.rumble.max(sat(near(*pos, 130.0) * 0.9)),
            Hazard::Wave { pos, front, .. } => { let d = (pos.distance(ear.at) - front).abs(); a.sea = a.sea.max(smooth(r + 30.0, 4.0, d)); a.rumble = a.rumble.max(0.6 * smooth(r + 20.0, 2.0, d)); }
            Hazard::Blast { pos, .. } => a.rumble = a.rumble.max(sat(near(*pos, 160.0))),
            Hazard::Surge { pos, r, .. } => a.sea = a.sea.max(sat(near(*pos, 30.0 + r * 4.0) * 1.2)),
            Hazard::Beam { pos, .. } => a.rumble = a.rumble.max(sat(near(*pos, 90.0) * 0.6)),
            _ => {}
        }
    }
    let day = 1.0 - f.night;
    for t in &f.towns {
        let k = smooth(t.radius * 1.6 + ear.dist * 0.45 + 4.0, t.radius * 0.5, t.pos.distance(ear.at)) * close;
        if k <= 0.0 { continue; }
        let folk = sat((t.people as f32 / 260.0).sqrt());
        a.town = a.town.max(k * folk * lerp(0.16, 1.0, day));
        a.work = a.work.max(k * sat(folk * 1.4) * day);
    }
    for p in f.parties.iter().filter(|p| p.fighting) { a.fight = a.fight.max(sat(near(p.pos, 46.0) * (p.n as f32 / 24.0).sqrt() * 1.4)); }
    if paused { for v in [&mut a.sea, &mut a.river, &mut a.rain, &mut a.fire, &mut a.rumble, &mut a.howl, &mut a.town, &mut a.fight, &mut a.woods, &mut a.meadow, &mut a.work] { *v *= 0.22; } }
    a.tense = sat(0.10 * f.wars.len().min(3) as f32 + 0.7 * a.fight + 0.5 * a.rumble.max(a.howl) + 0.4 * a.fire + if f.plague { 0.12 } else { 0.0 });
    // Small steps would only keep the line busy.
    for v in [&mut a.wind, &mut a.sea, &mut a.river, &mut a.rain, &mut a.fire, &mut a.rumble, &mut a.howl, &mut a.town, &mut a.fight, &mut a.woods, &mut a.meadow, &mut a.night, &mut a.cold, &mut a.tense, &mut a.work] { *v = (*v * 64.0).round() / 64.0; }
    a
}

#[cfg(feature = "sound")]
mod device {
    //! The sound card. A thread of its own opens it, watches it and lets it rest while nothing is to be heard.
    use super::mixer::Mixer;
    use super::synth::SR;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Error, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    enum Order { Rest(bool) }
    pub struct Device { orders: Sender<Order> }
    impl Device {
        pub fn open(mixer: Arc<Mutex<Mixer>>, on: Arc<AtomicBool>) -> Device {
            let (tx, rx) = channel();
            let _ = std::thread::Builder::new().name("sound".into()).spawn(move || {
                let lost = Arc::new(AtomicBool::new(false));
                let mut stream: Option<Stream> = None;
                let (mut rest, mut wait) = (false, 1u64);
                loop {
                    if stream.is_none() {
                        // A driver may panic; the game goes on in silence.
                        stream = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| connect(&mixer, &lost))).ok().flatten();
                        lost.store(false, Ordering::Relaxed);
                        on.store(stream.is_some(), Ordering::Relaxed);
                        // Someone may plug in headphones later.
                        wait = if stream.is_some() { 1 } else { (wait * 2).min(20) };
                        if rest && let Some(s) = &stream { let _ = s.pause(); }
                    }
                    match rx.recv_timeout(Duration::from_secs(wait)) {
                        Ok(Order::Rest(r)) => { if r && !rest { std::thread::sleep(Duration::from_millis(700)); } rest = r; if let Some(s) = &stream { let _ = if r { s.pause() } else { s.play() }; } }
                        Err(RecvTimeoutError::Timeout) => if lost.load(Ordering::Relaxed) { stream = None; on.store(false, Ordering::Relaxed); wait = 1; },
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
            Device { orders: tx }
        }
        /// A device that plays silence keeps parts of the computer awake.
        pub fn rest(&self, yes: bool) { let _ = self.orders.send(Order::Rest(yes)); }
    }

    fn connect(mixer: &Arc<Mutex<Mixer>>, lost: &Arc<AtomicBool>) -> Option<Stream> {
        let device = cpal::default_host().default_output_device()?;
        let c = device.default_output_config().ok()?;
        let (format, config) = (c.sample_format(), c.config());
        let s = match format {
            SampleFormat::F32 => build::<f32>(&device, config, mixer, lost),
            SampleFormat::I16 => build::<i16>(&device, config, mixer, lost),
            SampleFormat::U16 => build::<u16>(&device, config, mixer, lost),
            SampleFormat::I32 => build::<i32>(&device, config, mixer, lost),
            SampleFormat::I24 => build::<cpal::I24>(&device, config, mixer, lost),
            SampleFormat::U8 => build::<u8>(&device, config, mixer, lost),
            SampleFormat::F64 => build::<f64>(&device, config, mixer, lost),
            _ => return None,
        }.ok()?;
        s.play().ok()?;
        Some(s)
    }
    fn build<T: SizedSample + FromSample<f32>>(device: &cpal::Device, config: StreamConfig, mixer: &Arc<Mutex<Mixer>>, lost: &Arc<AtomicBool>) -> Result<Stream, Error> {
        let (mixer, lost) = (mixer.clone(), lost.clone());
        let n = config.channels as usize;
        // The mixer always works at 48 kHz; other devices get the wave read a little faster or slower.
        let step = SR as f64 / config.sample_rate as f64;
        let mut buffer = [0.0f32; 512];
        let (mut have, mut pos, mut a, mut b) = (0usize, 0.0f64, [0.0f32; 2], [0.0f32; 2]);
        let mut at = 0usize;
        device.build_output_stream(config, move |out: &mut [T], _| {
            let mut m = match mixer.lock() { Ok(m) => m, Err(e) => e.into_inner() };
            for f in out.chunks_mut(n) {
                pos += step;
                while pos >= 1.0 {
                    pos -= 1.0;
                    if at >= have { m.render(&mut buffer); have = buffer.len() / 2; at = 0; }
                    a = b; b = [buffer[at * 2], buffer[at * 2 + 1]]; at += 1;
                }
                let k = pos as f32;
                let v = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k];
                match f { [one] => *one = T::from_sample((v[0] + v[1]) * 0.5), [l, r, more @ ..] => { *l = T::from_sample(v[0]); *r = T::from_sample(v[1]); for x in more { *x = T::from_sample(0.0f32); } } [] => {} }
            }
        }, move |e: Error| if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) { lost.store(true, Ordering::Relaxed); }, None)
    }
}
