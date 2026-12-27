//! Every sound of the game, made from noise and sines when the program starts. No recordings.
use super::synth::*;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Snd {
    Thunder, Boom, Blast, Atom, Cannon, Shot, Arrow, Clash, Hammer, Anvil, Chop, Fall, Splash, Crash, Bless, Curse, Cheer, Bell, Horn, Drum, Raise, Life, Steam, Beam, Gust,
    Bird, Gull, Owl, Cricket, Wolf, Tick, Press, Refuse, Slide,
    Tine, Glass, Harp, Strings, Flute,
    Crow, Flies, Shower, Wings,
    Chuff, Whistle, Drone, Spout,
}
use Snd::*;
pub const SOUNDS: usize = Spout as usize + 1;
impl Snd {
    pub const ALL: [Snd; SOUNDS] = [Thunder, Boom, Blast, Atom, Cannon, Shot, Arrow, Clash, Hammer, Anvil, Chop, Fall, Splash, Crash, Bless, Curse, Cheer, Bell, Horn, Drum, Raise, Life, Steam, Beam, Gust, Bird, Gull, Owl, Cricket, Wolf, Tick, Press, Refuse, Slide, Tine, Glass, Harp, Strings, Flute, Crow, Flies, Shower, Wings, Chuff, Whistle, Drone, Spout];
    /// How many different versions there are. For instruments: how many notes.
    pub fn takes(self) -> usize { match self { Bird => 9, Clash | Hammer | Arrow => 4, Thunder | Boom | Shot | Gull | Splash | Chop | Crow | Chuff => 3, Cannon | Fall | Crash | Owl | Cricket | Wolf | Cheer | Anvil | Raise | Wings | Whistle | Drone | Spout => 2, Tine => 7, Harp => 9, Glass => 6, Strings => 10, Flute => 6, _ => 1 } }
    /// Lowest note and distance between the notes of an instrument.
    fn zone(self) -> Option<(f32, f32)> { match self { Tine => Some((67.0, 4.0)), Harp => Some((45.0, 5.0)), Glass => Some((60.0, 5.0)), Strings => Some((36.0, 4.0)), Flute => Some((60.0, 5.0)), _ => None } }
    /// Which take plays a note, and how much faster it has to run.
    pub fn key(self, note: f32) -> (usize, f32) { let Some((low, step)) = self.zone() else { return (0, 1.0) }; let i = ((note - low) / step).round().clamp(0.0, self.takes() as f32 - 1.0); (i as usize, 2f32.powf((note - low - i * step) / 12.0)) }
}

/// All sounds, ready to play.
pub struct Bank { list: Vec<Vec<Vec<i16>>> }
impl Bank {
    pub fn new() -> Bank { Bank { list: Snd::ALL.iter().map(|&s| (0..s.takes()).map(|i| make(s, i)).collect()).collect() } }
    #[inline] pub fn get(&self, s: Snd, take: usize) -> &[i16] { let l = &self.list[s as usize]; &l[take % l.len()] }
    pub fn bytes(&self) -> usize { self.list.iter().flatten().map(|t| t.len() * 2).sum() }
}
impl Default for Bank { fn default() -> Self { Bank::new() } }

fn make(s: Snd, take: usize) -> Vec<i16> {
    let seed = s as u32 * 97 + take as u32 * 13 + 5;
    let mut r = Rnd::new(seed);
    let mut n = Rnd::new(seed ^ 0x5bd1);
    let (mut f, mut q) = (Svf::default(), Svf::default());
    match s {
        Thunder => {
            let mut t = Tape::new(6.8);
            // The crack, torn into a few strokes.
            for i in 0..7 { let (at, a, d) = (if i == 0 { 0.0 } else { r.range(0.02, 0.42) }, r.range(0.3, 1.0), r.range(0.012, 0.05)); let mut g = Svf::default(); let k = tune(r.range(1400.0, 3600.0)); t.add(at, 0.4, |x| g.run(n.n(), k, 0.9)[1] * a * blow(x, 0.0008, d) * 1.6); }
            // The roll: far parts of the bolt arrive later and duller.
            let hits: Vec<(f32, f32, f32)> = (0..20).map(|_| (r.f().powf(1.5) * 4.4, r.range(0.25, 1.0), r.range(0.14, 0.62))).collect();
            t.add(0.0, 6.8, |x| { let e: f32 = hits.iter().filter(|h| x > h.0).map(|h| h.1 * blow(x - h.0, 0.03, h.2)).sum(); let c = 850.0 * (-x * 0.85).exp() + 105.0; let v = f.run(n.n(), tune(c), 1.2)[0]; squash(q.run(v, tune(c * 1.4), 1.3)[0] * e * 3.6) });
            t.done(0.95, 1.8)
        }
        Boom => blast(0.25 + 0.12 * take as f32, seed, 1.0),
        Blast => blast(0.95, seed, 1.0),
        Cannon => blast(0.14 + 0.06 * take as f32, seed, 1.6),
        Atom => {
            let mut t = Tape::new(15.0);
            t.add(0.0, 0.5, |x| n.n() * blow(x, 0.0006, 0.07) * 1.2);
            let swells = [(0.0, 1.0, 1.1), (1.1, 0.95, 1.6), (3.2, 0.7, 2.2), (6.0, 0.45, 2.6)];
            let mut wob = 0.0f32;
            t.add(0.0, 15.0, |x| { let e: f32 = swells.iter().filter(|h| x > h.0).map(|h| h.1 * blow(x - h.0, 0.12 + h.0 * 0.12, h.2)).sum(); wob += (n.n() - wob) * 0.0009; let c = 1500.0 * (-x * 1.1).exp() + 88.0 + wob * 900.0; let v = f.run(n.n(), tune(c), 1.1)[0]; squash(q.run(v, tune(c * 1.5), 1.2)[0] * e * 5.0) });
            let mut ph = 0.0f32;
            t.add(0.0, 5.0, |x| { ph += (24.0 + 34.0 * (-x * 1.3).exp()) / SR; (ph * TAU).sin() * blow(x, 0.02, 1.5) * 0.9 });
            t.done(0.97, 5.0)
        }
        Shot => { let mut t = Tape::new(0.8); let k = r.range(0.8, 1.2); t.add(0.0, 0.8, |x| squash((n.n() * blow(x, 0.0004, 0.012) * 2.5 + f.run(n.n(), tune(1500.0 * k * (-x * 9.0).exp() + 190.0), 1.0)[0] * blow(x, 0.001, 0.10) * 4.0) * 1.2)); t.done(0.8, 0.3) }
        Arrow => { let mut t = Tape::new(0.34); let k = r.range(0.85, 1.25); t.add(0.0, 0.34, |x| f.run(n.n(), tune((3800.0 - x * 8200.0).max(700.0) * k), 0.35)[1] * (x * 12.0).min(1.0) * blow(x, 0.05, 0.07)); t.done(0.5, 0.1) }
        Clash => {
            let mut t = Tape::new(0.7);
            let base = r.range(1500.0, 3100.0);
            let modes: Vec<(f32, f32, f32)> = [1.0, 1.47, 2.09, 2.56, 3.39, 4.08, 5.27].iter().map(|k| (base * k * r.range(0.98, 1.02), r.range(0.3, 1.0) / k.sqrt(), r.range(0.03, 0.20) / k.sqrt())).collect();
            t.strike(0.0, &modes, 1.0, seed);
            if r.chance(0.5) { let at = r.range(0.05, 0.12); t.strike(at, &modes[2..], 0.5, seed + 1); }
            t.add(0.0, 0.06, |x| n.n() * blow(x, 0.0003, 0.006) * 1.6);
            t.done(0.6, 0.2)
        }
        Hammer => { let mut t = Tape::new(0.35); let k = r.range(0.85, 1.25); t.strike(0.0, &[(250.0 * k, 0.8, 0.035), (540.0 * k, 1.0, 0.030), (930.0 * k, 0.6, 0.018), (1680.0 * k, 0.35, 0.010)], 1.0, seed); t.add(0.0, 0.04, |x| f.run(n.n(), tune(2600.0), 1.4)[0] * blow(x, 0.0004, 0.004) * 1.4); t.done(0.6, 0.1) }
        Anvil => { let mut t = Tape::new(1.3); let k = 1.0 + take as f32 * 0.12; t.strike(0.0, &[(1730.0 * k, 1.0, 0.20), (2470.0 * k, 0.5, 0.15), (4120.0 * k, 0.6, 0.11), (5900.0 * k, 0.35, 0.06), (8100.0 * k, 0.2, 0.03)], 1.0, seed); t.add(0.0, 0.03, |x| n.n() * blow(x, 0.0003, 0.003)); t.done(0.45, 0.5) }
        Chop => { let mut t = Tape::new(0.4); let k = r.range(0.85, 1.2); t.strike(0.0, &[(170.0 * k, 0.9, 0.045), (390.0 * k, 1.0, 0.025), (720.0 * k, 0.5, 0.014)], 1.0, seed); t.add(0.0, 0.08, |x| f.run(n.n(), tune(1900.0 * k), 0.9)[1] * blow(x, 0.0005, 0.012) * 1.8); t.done(0.6, 0.12) }
        Fall => {
            let mut t = Tape::new(2.3);
            // Fibres give way one after another, faster and faster.
            let mut at = 0.0;
            while at < 0.85 { let g = 0.045 * (1.0 - at * 0.95) * r.range(0.5, 1.5) + 0.004; let a = 0.25 + at * 0.6; let k = r.range(0.9, 1.15); t.strike(at, &[(480.0 * k, a, 0.012), (1150.0 * k, a * 0.7, 0.008), (2300.0 * k, a * 0.4, 0.004)], 0.8, seed + (at * 900.0) as u32); at += g; }
            let mut ph = 0.0f32;
            t.add(0.9, 1.0, |x| { ph += (46.0 + 60.0 * (-x * 14.0).exp()) / SR; (ph * TAU).sin() * blow(x, 0.004, 0.13) * 1.8 });
            t.add(0.82, 1.4, |x| f.run(n.n(), tune(2600.0), 0.8)[1] * blow(x, 0.09, 0.26) * (0.6 + 0.4 * (x * 61.0).sin()) * 0.9);
            t.done(0.75, 0.5)
        }
        Splash => {
            let mut t = Tape::new(1.2);
            t.add(0.0, 1.2, |x| f.run(n.n(), tune(2100.0 * (-x * 2.4).exp() + 420.0), 0.7)[1] * (blow(x, 0.006, 0.12) + if x > 0.14 { 0.5 * blow(x - 0.14, 0.05, 0.22) } else { 0.0 }));
            for _ in 0..11 { let (at, hz, a) = (r.range(0.10, 0.85), r.range(320.0, 900.0), r.range(0.05, 0.25)); let mut ph = 0.0f32; t.add(at, 0.09, |x| { ph += hz * (1.0 + x * 9.0) / SR; (ph * TAU).sin() * a * blow(x, 0.004, 0.02) }); }
            t.done(0.6, 0.3)
        }
        Crash => {
            let mut t = Tape::new(2.4);
            for i in 0..34 { let at = r.f().powf(1.7) * 1.5; let (hz, a) = (r.range(150.0, 760.0), r.range(0.2, 1.0) * (1.0 - at * 0.45)); t.strike(at, &[(hz, a, r.range(0.012, 0.05)), (hz * 2.3, a * 0.6, 0.015), (hz * 4.1, a * 0.3, 0.007)], 0.7, seed + i); }
            t.add(0.0, 2.4, |x| squash(f.run(n.n(), tune(900.0 * (-x * 1.8).exp() + 130.0), 1.1)[0] * blow(x, 0.05, 0.42) * 4.0));
            t.done(0.8, 0.8)
        }
        Bless => {
            let mut t = Tape::new(3.8);
            for (i, note) in [74.0, 78.0, 81.0, 85.0, 88.0, 93.0].into_iter().enumerate() { let hz = pitch(note); t.strike(i as f32 * 0.085, &[(hz, 1.0, 0.85), (hz * 1.003, 0.6, 0.9), (hz * 2.0, 0.32, 0.5), (hz * 3.01, 0.14, 0.28), (hz * 5.4, 0.08, 0.10)], 0.8 - i as f32 * 0.08, seed + i as u32); }
            t.add(0.1, 2.6, |x| f.run(n.n(), tune(6500.0), 0.5)[1] * blow(x, 0.5, 0.6) * 0.10 * (0.6 + 0.4 * (x * 43.0).sin()));
            t.done(0.6, 1.4)
        }
        Curse => {
            let mut t = Tape::new(3.2);
            for note in [38.0f32, 39.0, 44.0, 50.5] { let mut ph = r.f(); t.add(0.0, 3.2, |x| { ph = (ph + pitch(note - x * 0.75) / SR).fract(); (ph * 2.0 - 1.0) * (x * 1.6).min(1.0) * blow(x, 0.8, 0.75) * (0.75 + 0.25 * (x * 41.0).sin()) * 0.35 }); }
            t.shape(|x, v| f.run(v, tune(380.0 + 900.0 * blow(x, 0.8, 0.5)), 0.7)[0]);
            t.add(0.0, 3.0, |x| q.run(n.n(), tune(1500.0 - x * 260.0), 0.35)[1] * blow(x, 0.9, 0.45) * 0.22);
            t.done(0.7, 1.0)
        }
        Cheer => {
            let mut t = Tape::new(1.5);
            for _ in 0..16 {
                let (at, hz, len) = (r.range(0.0, 0.22), r.range(130.0, 330.0), r.range(0.6, 1.0));
                let open = r.range(0.85, 1.2);
                let (mut ph, mut a, mut b, mut c) = (r.f(), Svf::default(), Svf::default(), Svf::default());
                let (ka, kb, kc) = (tune(690.0 * open), tune(1180.0 * open), tune(2600.0 * open));
                t.add(at, len, |x| { let k = x / len; ph = (ph + hz * (1.0 + 0.28 * (k * 3.1).sin()) * (1.0 + 0.01 * (x * 38.0).sin()) / SR).fract(); let g = (ph * 2.0 - 1.0) + n.n() * 0.15; (a.run(g, ka, 0.22)[1] + b.run(g, kb, 0.18)[1] * 0.7 + c.run(g, kc, 0.2)[1] * 0.35) * (k * 9.0).min(1.0) * (1.0 - k).powf(0.7) });
            }
            t.done(0.5, 0.4)
        }
        Bell => { let mut t = Tape::new(7.0); let p = pitch(62.0); let mut m = vec![]; for (k, a, d) in [(0.5, 0.55, 2.6), (1.0, 0.8, 1.9), (1.2, 0.7, 1.4), (1.5, 0.3, 1.0), (2.0, 1.0, 1.1), (2.51, 0.35, 0.6), (2.66, 0.28, 0.5), (3.01, 0.32, 0.45), (4.1, 0.22, 0.3), (5.43, 0.14, 0.18), (6.8, 0.09, 0.11)] { m.push((p * k, a, d)); m.push((p * k + 0.45, a * 0.6, d)); } t.strike(0.0, &m, 1.0, seed); t.add(0.0, 0.05, |x| f.run(n.n(), tune(2600.0), 1.0)[0] * blow(x, 0.001, 0.008) * 1.5); t.done(0.7, 2.5) }
        Horn => {
            let mut t = Tape::new(3.4);
            for (at, len, note) in [(0.0, 0.62, 50.0f32), (0.60, 2.5, 57.0)] {
                let hz = pitch(note);
                let mut ph = 0.0f32;
                t.add(at, len, |x| { ph = (ph + hz * (1.0 - 0.03 * (-x * 22.0).exp()) * (1.0 + 0.004 * (x * 33.0).sin() * (x * 1.5).min(1.0)) / SR).fract(); let e = (x / 0.09).min(1.0) * ((len - x) / 0.28).clamp(0.0, 1.0); let b = 0.42 + 0.30 * e; let (mut v, mut a) = (0.0, 1.0); for h in 1..12 { v += (ph * TAU * h as f32).sin() * a; a *= b; } v * e * e });
            }
            t.shape(|_, v| f.run(squash(v * 0.8), tune(2300.0), 1.3)[0]);
            t.done(0.6, 0.6)
        }
        Drum => { let mut t = Tape::new(1.2); let mut ph = 0.0f32; t.add(0.0, 1.2, |x| { ph += (62.0 + 58.0 * (-x * 26.0).exp()) / SR; (ph * TAU).sin() * blow(x, 0.002, 0.20) }); t.strike(0.0, &[(148.0, 0.25, 0.09), (231.0, 0.16, 0.06)], 1.0, seed); t.add(0.0, 0.05, |x| f.run(n.n(), tune(900.0), 1.2)[0] * blow(x, 0.0006, 0.007) * 0.9); t.done(0.8, 0.4) }
        Raise => {
            let mut t = Tape::new(1.3);
            t.add(0.0, 1.3, |x| squash(f.run(n.n(), tune(150.0 + 60.0 * (x * 5.0).sin()), 0.8)[0] * blow(x, 0.12, 0.30) * 6.0));
            for i in 0..26 { let at = r.range(0.0, 0.9); t.strike(at, &[(r.range(600.0, 2100.0), r.range(0.05, 0.3), 0.006)], blow(at, 0.1, 0.5), seed + i); }
            t.done(0.6, 0.4)
        }
        Life => {
            let mut t = Tape::new(1.8);
            for (i, note) in [81.0, 85.0, 88.0, 92.0].into_iter().enumerate() { let hz = pitch(note); t.strike(i as f32 * 0.07, &[(hz, 1.0, 0.32), (hz * 2.0, 0.25, 0.2), (hz * 5.9, 0.12, 0.05)], 0.9, seed + i as u32); }
            t.add(0.0, 0.9, |x| f.run(n.n(), tune(900.0 + 2600.0 * x), 0.5)[1] * blow(x, 0.25, 0.16) * 0.25);
            t.done(0.45, 0.6)
        }
        Steam => { let mut t = Tape::new(1.8); t.add(0.0, 1.8, |x| f.run(n.n(), tune(3600.0 - x * 900.0), 0.8)[2] * blow(x, 0.05, 0.42)); t.done(0.45, 0.6) }
        Beam => {
            let mut t = Tape::new(3.4);
            let (mut a, mut b) = (0.0f32, 0.0f32);
            t.add(0.0, 3.4, |x| { let hz = 58.0 + 190.0 * (1.0 - (-x * 2.2).exp()); a = (a + hz / SR).fract(); b = (b + hz * 1.503 / SR).fract(); let e = (x * 2.6).min(1.0) * blow(x, 1.1, 0.75); let v = (a * 2.0 - 1.0) * (b * 2.0 - 1.0) + n.n() * 0.35 * (x * 311.0).sin(); f.run(v, tune(700.0 + 2600.0 * e), 0.5)[0] * e });
            t.done(0.7, 1.0)
        }
        Gust => { let mut t = Tape::new(3.0); t.add(0.0, 3.0, |x| f.run(n.n(), tune(260.0 + 620.0 * (x * 1.05).sin().max(0.0)), 0.45)[1] * (x * 1.047).sin().max(0.0).powi(2)); t.done(0.5, 0.6) }
        Bird => bird(take, seed),
        Crow => {
            let mut t = Tape::new(2.0);
            let mut at = 0.0;
            for i in 0..2 + take % 2 {
                let (len, base) = (r.range(0.28, 0.42), r.range(430.0, 520.0));
                let (mut ph, mut a, mut b) = (0.0f32, Svf::default(), Svf::default());
                let (ka, kb) = (tune(r.range(1120.0, 1380.0)), tune(r.range(1900.0, 2300.0)));
                t.add(at, len, |x| {
                    let k = x / len;
                    ph = (ph + base * (1.06 - 0.22 * k) / SR).fract();
                    // The throat rattles.
                    let v = (ph * 2.0 - 1.0 + n.n() * 0.5) * (0.55 + 0.45 * (x * TAU * 78.0).sin());
                    (a.run(v, ka, 0.35)[1] + b.run(v, kb, 0.30)[1] * 0.6) * (k * 14.0).min(1.0) * (1.0 - k).sqrt() * (1.0 - 0.12 * i as f32)
                });
                at += len + r.range(0.10, 0.22);
            }
            t.done(0.5, 0.2)
        }
        Flies => {
            let mut t = Tape::new(4.2);
            for _ in 0..7 {
                let (hz, slow, quick, off) = (r.range(165.0, 245.0), r.range(0.8, 2.4), r.range(15.0, 35.0), r.range(0.0, TAU));
                let mut ph = r.f();
                t.add(0.0, 4.2, |x| { ph = (ph + hz * (1.0 + 0.05 * (x * slow * 3.0 + off).sin() + 0.02 * (x * quick).sin()) / SR).fract(); (ph * 2.0 - 1.0) * (0.5 + 0.5 * (x * slow * 2.2 + off).sin()).powi(3) });
            }
            t.shape(|x, v| f.run(v, tune(750.0), 0.8)[1] * (x * 1.2).min(1.0) * ((4.2 - x) * 0.8).min(1.0));
            t.done(0.4, 0.8)
        }
        Shower => {
            let mut t = Tape::new(4.6);
            const NOTES: [f32; 8] = [86.0, 88.0, 90.0, 93.0, 95.0, 98.0, 100.0, 102.0];
            for i in 0..110 {
                let at = 3.7 * r.f();
                let (hz, a) = (pitch(NOTES[r.below(8)]) * r.range(0.998, 1.002), r.range(0.2, 1.0) * (at * 2.0 + 0.3).min(1.0) * (1.0 - at / 4.6));
                t.strike(at, &[(hz, a, r.range(0.05, 0.16)), (hz * 2.76, a * 0.3, 0.03)], 0.8, seed + i);
            }
            t.done(0.5, 0.8)
        }
        Wings => {
            let mut t = Tape::new(2.6);
            for _ in 0..9 {
                let (at, rate, len, k) = (r.range(0.0, 0.45), r.range(8.5, 12.5), r.range(1.2, 2.0), tune(r.range(700.0, 1300.0)));
                let mut g = Svf::default();
                t.add(at, len, |x| g.run(n.n(), k, 0.9)[1] * blow((x * rate).fract() / rate, 0.012, 0.028) * (1.0 - x / len));
            }
            t.done(0.5, 0.6)
        }
        // One stroke of the pistons: steam is thrown up the chimney, and the engine gives a jerk.
        Chuff => {
            let mut t = Tape::new(0.42);
            let k = r.range(0.90, 1.12);
            t.add(0.0, 0.42, |x| f.run(n.n(), tune(980.0 * k * (1.0 - x * 0.9)), 0.75)[1] * blow(x, 0.012, 0.060) * 1.2 + q.run(n.n(), tune(3300.0), 0.6)[1] * blow(x, 0.016, 0.040) * 0.35);
            let mut ph = 0.0f32;
            t.add(0.0, 0.3, |x| { ph += (74.0 + 40.0 * (-x * 30.0).exp()) * k / SR; (ph * TAU).sin() * blow(x, 0.005, 0.045) * 0.55 });
            t.done(0.55, 0.12)
        }
        // Two screws that never turn quite alike, far below a whole note. It swells and fades, so that one runs into the next.
        Drone => {
            const LONG: f32 = 2.7;
            let mut t = Tape::new(LONG + 0.1);
            let env = |x: f32| (x / 0.85).min(1.0).min(((LONG - x) / 0.85).clamp(0.0, 1.0)).max(0.0);
            for (k, hz) in [57.0f32 + take as f32 * 1.1, 59.3 - take as f32 * 0.7].into_iter().enumerate() {
                let (mut ph, mut g, cut) = (r.f(), Svf::default(), tune(640.0 + 120.0 * k as f32));
                t.add(0.0, LONG, |x| {
                    ph = (ph + hz * (1.0 + 0.004 * (x * 5.3 + k as f32).sin()) / SR).fract();
                    let w = ph * TAU;
                    let tone = w.sin() * 0.62 + (2.0 * w).sin() * 0.40 + (3.0 * w).sin() * 0.24 + (4.0 * w).sin() * 0.13;
                    // Air that the blades throw behind them, in time with their turning.
                    let air = g.run(n.n(), cut, 0.7)[1] * (0.30 + 0.70 * (0.5 + 0.5 * w.sin()).powi(3)) * 0.55;
                    (tone * 0.42 + air) * env(x)
                });
            }
            t.done(0.42, 0.05)
        }
        // A whale breathes out: a blast of wet air from a wide hole, and then the spray comes down.
        Spout => {
            let mut t = Tape::new(2.1);
            let k = r.range(0.90, 1.10);
            let push = |x: f32| mundarium_sim::util::smooth(0.0, 0.11, x) * mundarium_sim::util::smooth(1.10, 0.22, x);
            t.add(0.0, 1.2, |x| { let (v, e) = (n.n(), push(x)); f.run(v, tune((1150.0 * (-x * 2.2).exp() + 330.0) * k), 0.8)[1] * e * 1.3 + q.run(v, tune(235.0 * k), 0.30)[1] * e * 0.50 });
            let mut g = Svf::default();
            t.add(0.25, 1.8, |x| g.run(n.n(), tune(4700.0), 0.6)[1] * blow(x, 0.24, 0.36) * 0.17 * (0.7 + 0.3 * (x * 47.0).sin()));
            t.done(0.5, 0.5)
        }
        // Three pipes in one bell, a little out of tune while the steam rises.
        Whistle => {
            let mut t = Tape::new(2.2);
            let calls: &[(f32, f32)] = if take == 0 { &[(0.0, 1.25)] } else { &[(0.0, 0.26), (0.42, 0.95)] };
            for &(at, len) in calls { for (hz, a) in [(466.2f32, 0.9), (587.3, 0.8), (698.5, 0.7)] {
                let (mut ph, mut g, k) = (r.f(), Svf::default(), tune(hz * 1.01));
                t.add(at, len, |x| {
                    let e = (x / 0.07).min(1.0) * ((len - x) / 0.14).clamp(0.0, 1.0);
                    ph = (ph + hz * (0.965 + 0.035 * (x / 0.10).min(1.0)) * (1.0 + 0.003 * (x * 37.0).sin()) / SR).fract();
                    let w = ph * TAU;
                    ((w.sin() + 0.28 * (2.0 * w).sin() + 0.12 * (3.0 * w).sin()) * a * 0.34 + g.run(n.n(), k, 0.10)[1] * 0.16) * e
                });
            } }
            t.done(0.5, 0.7)
        }
        Gull => {
            let mut t = Tape::new(2.2);
            let (mut at, calls) = (0.0, 2 + take);
            for i in 0..calls {
                let len = r.range(0.24, 0.40);
                let top = r.range(1350.0, 1650.0) * (1.0 - i as f32 * 0.03);
                let mut ph = 0.0f32;
                t.add(at, len, |x| { let k = x / len; let hz = top * (0.62 + 0.38 * (k * 3.3).sin().max(0.0)); ph += hz / SR; let w = ph * TAU; (w.sin() + 0.55 * (2.0 * w).sin() + 0.35 * (3.0 * w).sin() + 0.16 * (4.0 * w).sin()) * (1.0 + 0.45 * (x * 390.0).sin()) * (k * 14.0).min(1.0) * (1.0 - k).powf(0.6) });
                at += len + r.range(0.08, 0.16);
            }
            t.done(0.45, 0.2)
        }
        Owl => {
            let mut t = Tape::new(2.8);
            let calls: &[(f32, f32)] = if take == 0 { &[(0.0, 0.75), (1.2, 0.18), (1.42, 0.16), (1.64, 0.95)] } else { &[(0.0, 0.35), (0.6, 0.35), (1.2, 0.8)] };
            for &(at, len) in calls { let mut ph = 0.0f32; t.add(at, len, |x| { let k = x / len; ph += (372.0 - 30.0 * k + 5.0 * (x * 30.0).sin()) / SR; ((ph * TAU).sin() + 0.14 * (2.0 * ph * TAU).sin() + f.run(n.n(), tune(420.0), 0.4)[1] * 0.10) * (k * 7.0).min(1.0) * ((1.0 - k) * 5.0).min(1.0) }); }
            t.done(0.45, 0.2)
        }
        Cricket => { let mut t = Tape::new(1.1); let hz = 4150.0 + take as f32 * 420.0; for c in 0..2 { for p in 0..(3 + take) { let mut o = Osc::new(hz, 0.0); t.add(0.02 + c as f32 * 0.52 + p as f32 * 0.026, 0.02, |x| o.next() * (x / 0.02 * std::f32::consts::PI).sin().max(0.0)); } } t.done(0.35, 0.05) }
        Wolf => {
            let mut t = Tape::new(3.4);
            let k = 1.0 + take as f32 * 0.14;
            let mut ph = 0.0f32;
            t.add(0.0, 3.3, |x| { let u = x / 3.3; let hz = k * (285.0 + 215.0 * mundarium_sim::util::smooth(0.02, 0.26, u) - 45.0 * mundarium_sim::util::smooth(0.40, 0.70, u) - 150.0 * mundarium_sim::util::smooth(0.80, 1.0, u)) * (1.0 + 0.007 * (x * 31.0).sin()); ph += hz / SR; let w = ph * TAU; (w.sin() + 0.34 * (2.0 * w).sin() + 0.15 * (3.0 * w).sin() + 0.05 * (4.0 * w).sin() + n.n() * 0.012) * (u * 7.0).min(1.0) * ((1.0 - u) * 3.5).min(1.0) });
            t.done(0.45, 0.4)
        }
        Tick => { let mut t = Tape::new(0.05); t.strike(0.0, &[(2150.0, 1.0, 0.004), (3500.0, 0.5, 0.003)], 1.0, seed); t.done(0.22, 0.02) }
        Press => { let mut t = Tape::new(0.16); t.strike(0.0, &[(830.0, 1.0, 0.018), (1690.0, 0.4, 0.011), (2950.0, 0.2, 0.005)], 1.0, seed); t.done(0.42, 0.05) }
        Refuse => { let mut t = Tape::new(0.42); for (at, hz) in [(0.0, 233.0f32), (0.13, 185.0)] { t.strike(at, &[(hz, 1.0, 0.07), (hz * 2.0, 0.22, 0.04), (hz * 3.0, 0.12, 0.03)], 1.0, seed); } t.done(0.42, 0.1) }
        Slide => { let mut t = Tape::new(0.24); t.add(0.0, 0.24, |x| f.run(n.n(), tune(1500.0 + 9000.0 * x), 0.6)[1] * (x / 0.24 * std::f32::consts::PI).sin().max(0.0).powi(2)); t.done(0.18, 0.05) }

        Tine => { let hz = note_of(s, take); let mut t = Tape::new(3.4); let d = 0.62 * (440.0 / hz).powf(0.35); t.strike(0.0, &[(hz, 1.0, d), (hz * 1.0008, 0.35, d * 1.2), (hz * 2.0, 0.22, d * 0.5), (hz * 3.01, 0.10, d * 0.3), (hz * 5.93, 0.09, 0.05), (hz * 9.4, 0.04, 0.02)], 1.0, seed); t.add(0.0, 0.02, |x| f.run(n.n(), tune(4200.0), 1.0)[1] * blow(x, 0.0004, 0.002) * 0.35); t.done(0.7, 1.0) }
        Glass => { let hz = note_of(s, take); let mut t = Tape::new(6.0); let mut o = [Osc::new(hz - 0.4, 0.0), Osc::new(hz + 0.5, 0.3), Osc::new(hz * 2.0, 0.1), Osc::new(hz * 3.0, 0.6)]; t.add(0.0, 6.0, |x| { let v = o[0].next() + o[1].next() * 0.8 + o[2].next() * 0.16 + o[3].next() * 0.05; v * mundarium_sim::util::smooth(0.0, 0.45, x) * (-(x - 0.45).max(0.0) / 1.5).exp() * (1.0 - 0.10 * (1.0 + (x * 29.0).sin()) * (x * 1.2).min(1.0)) }); t.done(0.6, 1.5) }
        Harp => {
            // A plucked string: a burst of noise runs round a loop and loses its edge (Karplus and Strong).
            let hz = note_of(s, take);
            let mut t = Tape::new(3.6);
            let period = SR / hz - 0.5;
            let whole = period.floor();
            let part = period - whole;
            let n0 = whole as usize;
            let mut line: Vec<f32> = (0..n0).map(|_| f.run(n.n(), tune((hz * 7.0).min(7000.0)), 1.2)[0]).collect();
            // Plucked near one end: some overtones are missing.
            let bite = n0 / 7;
            let raw = line.clone();
            for i in 0..n0 { line[i] -= raw[(i + n0 - bite) % n0]; }
            let (mut i, mut last, mut ap, mut apx) = (0usize, 0.0f32, 0.0f32, 0.0f32);
            let c = (1.0 - part) / (1.0 + part);
            let loss = 10f32.powf(-3.0 / (hz * (5.5 * (220.0 / hz).powf(0.45)).clamp(1.6, 7.0)));
            t.add(0.0, 3.6, |_| { let x = line[i]; let avg = (x * 0.5 + last * 0.5) * loss; last = x; let y = c * avg + apx - c * ap; apx = avg; ap = y; line[i] = y; i = (i + 1) % n0; x });
            t.done(0.6, 1.2)
        }
        Strings => {
            let hz = note_of(s, take);
            // One wave of a bowed string, dull enough to lie behind everything else.
            let wave = table(|h| { let k = hz * h as f32; if k > 9000.0 { 0.0 } else { 1.0 / h as f32 / (1.0 + (k / 1500.0).powi(2)).sqrt() / (1.0 + (k / 4200.0).powi(2)) } });
            let mut t = Tape::new(9.0);
            for p in 0..7 {
                let (off, rate, wait, depth) = ((p as f32 - 3.0) * 0.0011 + r.range(-0.0004, 0.0004), r.range(4.6, 6.1), r.range(0.3, 1.0), r.range(0.0014, 0.0028));
                let (mut ph, turn) = (r.f(), r.f());
                t.add(0.0, 9.0, |x| { ph = (ph + hz * (1.0 + off + depth * ((x * rate + turn) * TAU).sin() * (x / wait).min(1.0)) / SR).fract(); look(&wave, ph) });
            }
            t.shape(|x, v| v * mundarium_sim::util::smooth(0.0, 0.9, x) * (0.94 + 0.06 * (x * 1.7).sin()));
            t.done(0.6, 1.6)
        }
        Flute => {
            let hz = note_of(s, take);
            let wave = table(|h| [0.0, 1.0, 0.34, 0.13, 0.05, 0.02].get(h).copied().unwrap_or(0.0));
            let mut t = Tape::new(4.0);
            let mut ph = 0.0f32;
            t.add(0.0, 4.0, |x| { let v = (x * TAU * 5.1).sin() * mundarium_sim::util::smooth(0.35, 1.1, x); ph = (ph + hz * (1.0 + 0.0035 * v - 0.012 * (-x * 30.0).exp()) / SR).fract(); let e = mundarium_sim::util::smooth(0.0, 0.10, x) * (1.0 + 0.10 * v); (look(&wave, ph) + f.run(n.n(), tune(hz * 2.0), 0.5)[1] * (0.05 + 0.25 * (-x * 24.0).exp())) * e });
            t.done(0.6, 0.6)
        }
    }
}
fn note_of(s: Snd, take: usize) -> f32 { let (low, step) = s.zone().unwrap(); pitch(low + step * take as f32) }
/// One period of a wave made of overtones.
fn table(amp: impl Fn(usize) -> f32) -> Vec<f32> { (0..2049).map(|i| (1..64).map(|h| { let a = amp(h); if a == 0.0 { 0.0 } else { a * (i as f32 / 2048.0 * TAU * h as f32).sin() } }).sum()).collect() }
#[inline] fn look(t: &[f32], ph: f32) -> f32 { let x = ph * 2048.0; let i = (x as usize).min(2047); t[i] + (t[i + 1] - t[i]) * (x - i as f32) }

/// An explosion; `size` from a hand grenade (0) to a whole arsenal (1).
fn blast(size: f32, seed: u32, crack: f32) -> Vec<i16> {
    let (mut r, mut n) = (Rnd::new(seed), Rnd::new(seed ^ 0xb00));
    let (mut f, mut q) = (Svf::default(), Svf::default());
    let mut t = Tape::new(1.4 + size * 6.0);
    let len = t.secs();
    t.add(0.0, 0.3, |x| n.n() * blow(x, 0.0004, 0.010 + size * 0.02) * 1.5 * crack);
    let mut ph = 0.0f32;
    let (hi, lo) = (128.0 - 60.0 * size, 40.0 - 14.0 * size);
    t.add(0.0, len, |x| { ph += (lo + (hi - lo) * (-x * (11.0 - 7.0 * size)).exp()) / SR; (ph * TAU).sin() * blow(x, 0.004, 0.14 + size * 0.75) * 1.5 });
    t.add(0.0, len, |x| { let c = 5200.0 * (-x * (9.0 - 6.0 * size)).exp() + 150.0 - size * 50.0; let v = f.run(n.n(), tune(c), 1.1)[0]; squash(q.run(v, tune(c * 1.6), 1.3)[0] * blow(x, 0.002, 0.16 + size * 1.15) * (4.0 + size * 2.0)) });
    // Things that were thrown up come down again.
    for i in 0..(6.0 + size * 60.0) as u32 { let at = r.range(0.25, 0.7) * len * r.f().sqrt(); t.strike(at, &[(r.range(300.0, 1500.0), r.range(0.02, 0.14), r.range(0.004, 0.015))], 1.0 - at / len, seed + i); }
    t.shape(|_, v| squash(v * 0.9));
    t.done(0.96, len * 0.4)
}

/// Small birds, each with its own phrase; one is a cuckoo.
fn bird(take: usize, seed: u32) -> Vec<i16> {
    let mut r = Rnd::new(seed);
    let mut t = Tape::new(2.4);
    let mut call = |at: f32, len: f32, a: f32, b: f32, c: f32, loud: f32, reed: f32| { let mut ph = 0.0f32; t.add(at, len, |x| { let k = x / len; let hz = if k < 0.5 { a + (b - a) * k * 2.0 } else { b + (c - b) * (k * 2.0 - 1.0) }; ph += hz / SR; let w = ph * TAU; (w.sin() + reed * (2.0 * w).sin()) * loud * (k * std::f32::consts::PI).sin().max(0.0).powf(0.7) }) };
    match take {
        0 => { call(0.0, 0.26, 690.0, 668.0, 655.0, 1.0, 0.12); call(0.42, 0.34, 545.0, 528.0, 520.0, 0.9, 0.12); }
        1 => { for i in 0..5 { let k = i as f32 * 0.19; call(k, 0.075, 4300.0, 5100.0, 4500.0, 0.8, 0.0); call(k + 0.09, 0.07, 3300.0, 3500.0, 3250.0, 0.7, 0.0); } }
        2 => { let mut at = 0.0; for _ in 0..7 { let (a, l) = (r.range(1900.0, 3100.0), r.range(0.08, 0.22)); call(at, l, a, a * r.range(0.85, 1.2), a * r.range(0.8, 1.1), 0.9, 0.08); at += l + r.range(0.02, 0.09); } }
        3 => { for i in 0..12 { let a = 5200.0 - i as f32 * 190.0; call(i as f32 * 0.062, 0.05, a, a * 1.12, a * 0.94, 0.4 + i as f32 * 0.05, 0.0); } call(0.80, 0.22, 2900.0, 3900.0, 2600.0, 1.0, 0.05); }
        4 => { for i in 0..3 { call(i as f32 * 0.34, 0.12, 3100.0, 4200.0, 3600.0, 0.9, 0.03); call(i as f32 * 0.34 + 0.13, 0.10, 3500.0, 2700.0, 2500.0, 0.8, 0.03); } }
        5 => { for i in 0..9 { let k = i as f32 * 0.115; call(k, 0.07, 3900.0, 4600.0 + 160.0 * (i % 3) as f32, 4100.0, 0.7, 0.0); } }
        6 => { call(0.0, 0.30, 2300.0, 2550.0, 2450.0, 0.9, 0.05); call(0.36, 0.12, 2900.0, 3100.0, 2900.0, 0.8, 0.03); call(0.52, 0.12, 2500.0, 2650.0, 2300.0, 0.8, 0.03); call(0.70, 0.42, 2050.0, 2150.0, 1850.0, 0.9, 0.06); }
        7 => { for i in 0..2 { call(i as f32 * 0.55, 0.34, 4700.0, 5600.0, 3800.0, 0.6, 0.0); } }
        _ => { let mut at = 0.0; for i in 0..6 { let a = [2600.0, 2600.0, 3450.0, 2900.0, 3900.0, 2300.0][i]; call(at, 0.11, a, a * 1.04, a * 0.96, 0.9, 0.05); at += [0.14, 0.16, 0.13, 0.15, 0.20, 0.2][i]; } }
    }
    t.done(0.4, 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_sound_is_audible_clean_and_ends_quietly() {
        for s in Snd::ALL { for i in 0..s.takes() {
            let t = make(s, i);
            let top = t.iter().map(|v| (*v as i32).abs()).max().unwrap();
            assert!(top > 5000 && top < 32_767, "{s:?} {i}: {top}");
            assert!(t[0].abs() < 900 && t[t.len() - 1].abs() < 60, "{s:?} {i} clicks: {} {}", t[0], t[t.len() - 1]);
        } }
    }
    #[test]
    fn instruments_play_the_notes_they_are_asked_for() {
        // Counts how often the wave starts anew in a quiet stretch of the note.
        for (s, note) in [(Tine, 79.0f32), (Harp, 62.0), (Glass, 72.0), (Strings, 60.0), (Flute, 74.0)] {
            let (take, rate) = s.key(note);
            let t = make(s, take);
            let part: Vec<f32> = t[RATE..RATE * 2].iter().map(|v| *v as f32).collect();
            // Best match of the wave with itself, close to the expected period.
            let want = SR / pitch(note) * rate;
            let fit = |lag: f32| -> f32 { let (i, k) = (lag as usize, lag.fract()); (0..20_000).map(|j| part[j] * (part[j + i] * (1.0 - k) + part[j + i + 1] * k)).sum() };
            let best = (-60..=60).map(|i| want * (1.0 + i as f32 * 0.0008)).max_by(|a, b| fit(*a).total_cmp(&fit(*b))).unwrap();
            assert!((best / want - 1.0).abs() < 0.006, "{s:?} is off by {:.1} cents", 1200.0 * (best / want).log2());
        }
    }
}
