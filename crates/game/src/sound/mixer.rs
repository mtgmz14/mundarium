//! Puts all sounds together: single sounds from the bank, the air around the camera and the music.
use super::bank::{Bank, Snd};
use super::music::{Mood, Music, Note};
use super::synth::*;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, OnceLock};

/// Loudness of everything, music, surroundings and effects, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels { pub all: f32, pub music: f32, pub air: f32, pub fx: f32 }
/// What can be heard around the camera, each 0 to 1.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Air { pub wind: f32, pub sea: f32, pub river: f32, pub rain: f32, pub fire: f32, pub rumble: f32, pub howl: f32, pub town: f32, pub fight: f32, pub woods: f32, pub meadow: f32, pub night: f32, pub cold: f32, pub tense: f32, pub work: f32 }
#[derive(Clone, Copy, Debug)]
pub enum Msg { /** `far` 0 beside the listener, 1 at the edge of hearing. */ Play { snd: Snd, loud: f32, pan: f32, far: f32, rate: f32, wait: f32 }, Air(Air), Levels(Levels), Chime(Chime) }
/// Short signals for great news, played in the key of the music.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chime { War, Peace, Loss, Rise }

struct Voice { snd: Snd, take: usize, at: f64, step: f64, gain: [f32; 2], wait: usize, hold: usize, fade: f32, fall: f32, dull: f32, low: f32, room: f32, music: bool }
const VOICES: usize = 72;
/// Sounds are mixed in short pieces; between them loudness changes smoothly.
const PIECE: usize = 64;
/// Weight of the surroundings and of the music against single sounds.
const AIR: f32 = 6.5;
const MUSIC: f32 = 2.4;

pub struct Mixer {
    bank: Arc<OnceLock<Bank>>, inbox: Receiver<Msg>,
    voices: Vec<Voice>, music: Music, notes: Vec<Note>,
    room: Room,
    want: Air, air: Air,
    level: Levels, now: Levels,
    r: Rnd,
    filters: [[Svf; 2]; 24], drift: [f32; 8], clock: f32,
    /// Everything else falls silent for a while around the greatest sounds: how much, and how fast that passes.
    hush: f32, hush_fall: f32,
    pub top: f32,
}
impl Mixer {
    pub fn new(bank: Arc<OnceLock<Bank>>, inbox: Receiver<Msg>, seed: u32) -> Mixer {
        let zero = Levels { all: 0.0, music: 0.0, air: 0.0, fx: 0.0 };
        Mixer { bank, inbox, voices: Vec::with_capacity(VOICES), music: Music::new(seed), notes: Vec::with_capacity(64), room: Room::new(2.6), want: Air::default(), air: Air::default(), level: zero, now: zero, r: Rnd::new(seed ^ 0x77), filters: [[Svf::default(); 2]; 24], drift: [0.0; 8], clock: 0.0, hush: 0.0, hush_fall: 1.0, top: 0.0 }
    }
    /// Fills a stereo buffer, left and right in turn, at 48 kHz.
    pub fn render(&mut self, out: &mut [f32]) {
        for part in out.chunks_mut(PIECE * 2) { self.piece(part); }
    }
    fn start(&mut self, snd: Snd, take: usize, rate: f32, loud: f32, pan: f32, far: f32, wait: usize, hold: usize, room: f32, music: bool) {
        if self.voices.len() >= VOICES {
            // The oldest quiet sound makes room.
            let Some(i) = (0..self.voices.len()).filter(|&i| !self.voices[i].music).min_by(|&a, &b| { let q = |v: &Voice| v.gain[0] + v.gain[1] - (v.at as f32) * 1e-7; q(&self.voices[a]).total_cmp(&q(&self.voices[b])) }) else { return };
            self.voices.swap_remove(i);
        }
        // Equal power between left and right.
        let a = (pan.clamp(-1.0, 1.0) * 0.8 + 1.0) * std::f32::consts::FRAC_PI_4;
        self.voices.push(Voice { snd, take, at: 0.0, step: rate as f64, gain: [a.cos() * loud * 1.3, a.sin() * loud * 1.3], wait, hold, fade: 1.0, fall: 1.0 - ease(if snd == Snd::Strings { 0.55 } else { 0.10 }), dull: 1.0 - (far.clamp(0.0, 1.0) * 0.93).powf(0.6), low: 0.0, room, music });
    }
    fn piece(&mut self, out: &mut [f32]) {
        while let Ok(m) = self.inbox.try_recv() {
            match m {
                Msg::Air(a) => self.want = a,
                Msg::Levels(l) => self.level = l,
                Msg::Chime(c) => { let mut notes = vec![]; self.music.chime(c, &mut notes); for k in notes { let (take, rate) = k.snd.key(k.note); self.start(k.snd, take, rate, k.loud, k.pan, 0.0, (k.at * SR) as usize, (k.hold * SR) as usize, k.room, false); } }
                Msg::Play { snd, loud, pan, far, rate, wait } => { let (deep, secs) = match snd { Snd::Atom => (1.0, 7.0), Snd::Blast => (0.9, 3.0), Snd::Boom => (0.55, 1.4), _ => (0.0, 1.0) }; if deep * loud > self.hush { self.hush = deep * loud.min(1.0); self.hush_fall = 1.0 / (secs + wait); }
                    let take = self.r.below(snd.takes()); let rate = rate * self.r.range(0.96, 1.04); self.start(snd, take, rate, loud, pan, far, (wait * SR) as usize, usize::MAX, 0.12 + far * 0.35, false); }
            }
        }
        let n = out.len() / 2;
        let secs = n as f32 / SR;
        let was = self.now;
        let go = |a: &mut f32, b: f32, t: f32| *a += (b - *a) * (secs / t).min(1.0);
        go(&mut self.now.all, self.level.all, 0.25); go(&mut self.now.music, self.level.music, 0.4); go(&mut self.now.air, self.level.air, 0.4); go(&mut self.now.fx, self.level.fx, 0.1);
        out.fill(0.0);
        // Silence costs nothing.
        if was.all < 1e-4 && self.level.all <= 0.0 { self.voices.retain(|v| v.music && v.wait > 0); self.top = 0.0; return; }
        self.clock += secs;
        self.chance(secs);
        if self.level.music > 0.0 {
            let mood = Mood { night: self.want.night, tense: self.want.tense, cold: self.want.cold };
            let mut notes = std::mem::take(&mut self.notes);
            self.music.step(secs, mood, &mut notes);
            for k in notes.drain(..) { let (take, rate) = k.snd.key(k.note); self.start(k.snd, take, rate, k.loud, k.pan, 0.0, (k.at * SR) as usize, (k.hold * SR) as usize, k.room, true); }
            self.notes = notes;
        }

        self.hush = (self.hush - secs * self.hush_fall).max(0.0);
        let quiet = 1.0 - 0.85 * self.hush.min(1.0).sqrt();
        let mut dry = [[0.0f32; 2]; PIECE];
        let mut wet = [[0.0f32; 2]; PIECE];
        self.surroundings(&mut dry[..n], secs, quiet);
        let bank = self.bank.clone();
        if let Some(bank) = bank.get() {
            let (gm, gf, full) = (self.now.music * MUSIC * quiet, self.now.fx * quiet, self.now.fx);
            self.voices.retain_mut(|v| {
                let t = bank.get(v.snd, v.take);
                let bus = if v.music { gm } else if matches!(v.snd, Snd::Atom | Snd::Blast | Snd::Boom) { full } else { gf };
                for i in 0..n {
                    if v.wait > 0 { v.wait -= 1; continue; }
                    let k = v.at as usize;
                    if k + 1 >= t.len() { return false; }
                    let f = (v.at - k as f64) as f32;
                    let x = (t[k] as f32 + (t[k + 1] as f32 - t[k] as f32) * f) * (1.0 / 32_768.0);
                    v.low += (x - v.low) * v.dull;
                    if v.hold == 0 { v.fade *= v.fall; } else { v.hold -= 1; }
                    let x = v.low * v.fade * bus;
                    let (l, r) = (x * v.gain[0], x * v.gain[1]);
                    dry[i][0] += l; dry[i][1] += r;
                    wet[i][0] += l * v.room; wet[i][1] += r * v.room;
                    v.at += v.step;
                }
                v.fade > 0.001
            });
        }
        let mut top = 0.0f32;
        for i in 0..n {
            let (l, r) = self.room.run(wet[i][0], wet[i][1]);
            let g = was.all + (self.now.all - was.all) * (i as f32 / n as f32);
            let (l, r) = (squash((dry[i][0] + l * 0.30) * g), squash((dry[i][1] + r * 0.30) * g));
            top = top.max(l.abs()).max(r.abs());
            out[i * 2] = l; out[i * 2 + 1] = r;
        }
        self.top = top;
    }

    /// Birds, crickets, wolves, gulls and hammers: single voices that come by chance.
    fn chance(&mut self, secs: f32) {
        let a = self.air;
        let day = 1.0 - a.night;
        let warm = 1.0 - a.cold;
        let dry = 1.0 - a.rain * 0.85;
        for (snd, rate, loud) in [
            (Snd::Bird, (a.woods * 0.75 + a.meadow * 0.22) * day * (0.25 + 0.75 * warm) * dry, 0.075),
            (Snd::Owl, a.woods * a.night * 0.045, 0.10),
            (Snd::Cricket, (a.meadow * 1.3 + a.woods * 0.4) * a.night * warm * dry, 0.035),
            (Snd::Wolf, (a.woods + a.meadow) * a.night * (0.006 + 0.016 * a.cold), 0.09),
            (Snd::Gull, a.sea * day * 0.10 * dry, 0.055),
            (Snd::Hammer, a.work * day * 0.55, 0.075), (Snd::Anvil, a.work * day * 0.16, 0.045), (Snd::Chop, a.work * day * 0.20, 0.06),
            (Snd::Gust, a.wind * 0.10, 0.10 * a.wind),
        ] {
            if rate <= 0.0 || !self.r.chance(rate * secs) { continue; }
            let (take, far, pan, k) = (self.r.below(snd.takes()), self.r.range(0.05, 0.65), self.r.range(-0.95, 0.95), self.r.range(0.88, 1.12));
            // Work comes in short series of blows.
            let times = match snd { Snd::Hammer | Snd::Anvil => 2 + self.r.below(4), Snd::Chop => 2 + self.r.below(3), _ => 1 };
            let beat = self.r.range(0.32, 0.55);
            let loud = loud * 2.6 * (1.15 - far) * self.now.air / self.now.fx.max(0.05);
            for i in 0..times { let (wait, l) = (((i as f32 * beat + self.r.range(0.0, 0.03)) * SR) as usize, loud * self.r.range(0.8, 1.0)); self.start(snd, take, k, l, pan, far, wait, usize::MAX, 0.25, false); }
        }
    }

    /// Wind, water, rain, fire and the hum of people, all shaped from noise as it is needed.
    fn surroundings(&mut self, dry: &mut [[f32; 2]], secs: f32, quiet: f32) {
        let w = self.want;
        let k = (secs / 0.9).min(1.0);
        let a = &mut self.air;
        for (a, w) in [(&mut a.wind, w.wind), (&mut a.sea, w.sea), (&mut a.river, w.river), (&mut a.rain, w.rain), (&mut a.fire, w.fire), (&mut a.rumble, w.rumble), (&mut a.howl, w.howl), (&mut a.town, w.town), (&mut a.fight, w.fight), (&mut a.woods, w.woods), (&mut a.meadow, w.meadow), (&mut a.night, w.night), (&mut a.cold, w.cold), (&mut a.tense, w.tense), (&mut a.work, w.work)] { *a += (w - *a) * k; }
        let a = self.air;
        // Slow wandering of everything that would sound dead without it.
        for (i, d) in self.drift.iter_mut().enumerate() { let speed = [0.35, 0.5, 2.2, 3.1, 4.6, 5.3, 6.1, 0.8][i]; *d += (self.r.n() * 3.0 - *d) * (secs * speed).min(1.0); }
        let d = self.drift;
        let vol = self.now.air * AIR * quiet;
        if vol <= 0.001 { return; }
        let t = self.clock;
        let swell = |p: f32, o: f32| { let x = ((t / p + o) * TAU).sin() * 0.5 + 0.5; x * x };
        let (f, r) = (&mut self.filters, &mut self.r);
        let mut layer = |on: f32, at: usize, bands: &[(f32, f32, usize, f32)]| {
            if on < 0.003 { return; }
            for (b, &(hz, damp, tap, gain)) in bands.iter().enumerate() {
                let (g, amp) = (tune(hz), gain * on * vol);
                let [fl, fr] = &mut f[at + b];
                for s in dry.iter_mut() { s[0] += fl.run(r.n(), g, damp)[tap] * amp; s[1] += fr.run(r.n(), g, damp)[tap] * amp; }
            }
        };
        layer(a.wind, 0, &[(330.0 + 190.0 * d[0], 0.55, 1, 0.055 * (1.0 + 0.5 * d[1])), (1150.0 + 420.0 * d[1], 0.7, 1, 0.016 * (1.0 + 0.6 * d[0]))]);
        let (s0, s1) = (swell(7.3, 0.0), swell(11.1, 0.4));
        layer(a.sea, 2, &[(420.0, 1.2, 0, 0.055 * (0.35 + 0.65 * s0)), (1500.0 + 900.0 * s1, 1.0, 1, 0.030 * (0.15 + 0.85 * s0 * s1 + 0.3 * s1))]);
        layer(a.river, 4, &[(760.0 + 160.0 * d[3], 0.45, 1, 0.022 * (1.0 + 0.35 * d[4])), (1850.0 + 420.0 * d[5], 0.40, 1, 0.011 * (1.0 + 0.4 * d[6]))]);
        layer(a.rain, 6, &[(2600.0, 1.4, 2, 0.016), (900.0, 1.0, 1, 0.022)]);
        layer(a.fire, 8, &[(170.0 + 40.0 * d[2], 0.9, 0, 0.13 * (1.0 + 0.4 * d[3]))]);
        layer(a.rumble, 9, &[(62.0 + 14.0 * d[2], 0.7, 0, 0.62 * (1.0 + 0.5 * d[3])), (165.0 + 40.0 * d[4], 0.9, 0, 0.16 * (1.0 + 0.5 * d[5]))]);
        layer(a.howl, 11, &[(235.0 + 70.0 * d[2], 0.10, 1, 0.055), (410.0 + 110.0 * d[7], 0.12, 1, 0.038), (120.0, 0.9, 0, 0.16)]);
        // Many voices far away: noise through the mouths' own resonances, in the rhythm of speech.
        layer(a.town.max(a.fight), 14, &[(470.0 + 40.0 * d[4], 0.16, 1, 0.011 * (1.0 + 0.7 * d[4]).max(0.0)), (930.0 + 90.0 * d[5], 0.15, 1, 0.007 * (1.0 + 0.8 * d[5]).max(0.0)), (1750.0 + 130.0 * d[6], 0.14, 1, 0.0028 * (1.0 + 0.8 * d[6]).max(0.0))]);
        // Sparks and drops: short ticks through a small resonance.
        for (on, at, rate, hz, gain) in [(a.fire, 18, 26.0f32, 1900.0, 0.55), (a.rain, 20, 42.0, 3300.0, 0.10)] {
            if on < 0.01 { continue; }
            let g = tune(hz * (1.0 + 0.25 * d[6]));
            let p = rate * on / SR;
            let [fl, fr] = &mut f[at];
            for s in dry.iter_mut() { let (x, y) = (if r.f() < p { r.n() * gain } else { 0.0 }, if r.f() < p { r.n() * gain } else { 0.0 }); s[0] += fl.run(x, g, 0.6)[1] * vol; s[1] += fr.run(y, g, 0.6)[1] * vol; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    fn mixer() -> (Mixer, std::sync::mpsc::Sender<Msg>) { let (tx, rx) = channel(); let b = Arc::new(OnceLock::new()); let _ = b.set(Bank::new()); (Mixer::new(b, rx, 5), tx) }
    #[test]
    fn everything_at_once_neither_clips_nor_breaks() {
        let (mut m, tx) = mixer();
        tx.send(Msg::Levels(Levels { all: 1.0, music: 1.0, air: 1.0, fx: 1.0 })).unwrap();
        tx.send(Msg::Air(Air { wind: 1.0, sea: 1.0, river: 1.0, rain: 1.0, fire: 1.0, rumble: 1.0, howl: 1.0, town: 1.0, fight: 1.0, woods: 1.0, meadow: 1.0, night: 0.5, cold: 0.5, tense: 1.0, work: 1.0 })).unwrap();
        for (i, s) in Snd::ALL.iter().cycle().take(200).enumerate() { tx.send(Msg::Play { snd: *s, loud: 1.0, pan: (i as f32 * 0.7).sin(), far: 0.2, rate: 1.0, wait: i as f32 * 0.05 }).unwrap(); }
        let mut out = vec![0.0f32; RATE * 2];
        for _ in 0..14 { m.render(&mut out); assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 1.0)); }
        assert!(m.top > 0.05);
    }
    #[test]
    fn muted_means_silent_and_sound_comes_back() {
        let (mut m, tx) = mixer();
        let l = Levels { all: 0.8, music: 0.8, air: 0.8, fx: 0.8 };
        let mut out = vec![0.0f32; RATE];
        tx.send(Msg::Levels(l)).unwrap(); tx.send(Msg::Air(Air { wind: 1.0, sea: 1.0, ..Default::default() })).unwrap();
        for _ in 0..6 { m.render(&mut out); }
        assert!(out.iter().any(|v| v.abs() > 0.005));
        tx.send(Msg::Levels(Levels { all: 0.0, ..l })).unwrap();
        for _ in 0..8 { m.render(&mut out); }
        assert!(out.iter().all(|v| v.abs() < 1e-3), "still {}", out.iter().fold(0.0f32, |a, v| a.max(v.abs())));
        tx.send(Msg::Levels(l)).unwrap();
        for _ in 0..4 { m.render(&mut out); }
        assert!(out.iter().any(|v| v.abs() > 0.005));
    }
}
