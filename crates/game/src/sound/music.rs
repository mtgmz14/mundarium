//! Quiet music that is never twice the same: a small composer for music box, harp, glass, flute and strings.
//! It writes one bar at a time: chords with smooth voices, a bass, a broken chord and a tune made of two motifs.
use super::bank::Snd;
use super::mixer::Chime;
use super::synth::Rnd;

/// What the music should fit.
#[derive(Clone, Copy, Default, Debug)]
pub struct Mood { pub night: f32, pub tense: f32, pub cold: f32 }
/// A note to be played `at` seconds from now.
#[derive(Clone, Copy, Debug)]
pub struct Note { pub at: f32, pub snd: Snd, pub note: f32, pub loud: f32, pub hold: f32, pub pan: f32, pub room: f32 }

/// Lengths in eighths and steps to the next note of the scale.
type Motif = Vec<(u8, i32)>;
struct Piece { root: i32, scale: [i32; 7], chords: Vec<i32>, eighth: f32, bars: usize, bar: usize, tunes: [Motif; 2], leads: [Snd; 2], figure: usize, voices: [i32; 3], step: i32, tense: bool }

pub struct Music { r: Rnd, piece: Option<Piece>, left: f32 }

const MAJOR: [[i32; 7]; 3] = [[0, 2, 4, 5, 7, 9, 11], [0, 2, 4, 6, 7, 9, 11], [0, 2, 4, 5, 7, 9, 10]];
const MINOR: [[i32; 7]; 2] = [[0, 2, 3, 5, 7, 9, 10], [0, 2, 3, 5, 7, 8, 10]];
const DARK: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];
const BRIGHT_WAYS: [&[i32]; 7] = [&[0, 5, 3, 4], &[0, 3, 0, 4], &[0, 4, 5, 3], &[3, 0, 4, 5], &[0, 2, 3, 3], &[0, 1, 0, 4], &[0, 5, 1, 4]];
const SAD_WAYS: [&[i32]; 6] = [&[0, 5, 2, 6], &[0, 3, 6, 2], &[0, 6, 5, 6], &[0, 2, 3, 6], &[0, 3, 0, 6], &[0, 6, 3, 0]];
const DARK_WAYS: [&[i32]; 3] = [&[0, 1, 0, 6], &[0, 5, 1, 0], &[0, 0, 5, 1]];
const RHYTHMS: [&[u8]; 9] = [&[4, 2, 2], &[3, 1, 4], &[2, 2, 4], &[6, 2], &[2, 1, 1, 4], &[3, 3, 2], &[2, 2, 2, 2], &[4, 4], &[1, 1, 2, 4]];

impl Music {
    pub fn new(seed: u32) -> Music { Music { r: Rnd::new(seed), piece: None, left: 4.0 } }
    /// Moves on by `secs` and adds the notes of a new bar when its time has come.
    pub fn step(&mut self, secs: f32, mood: Mood, out: &mut Vec<Note>) {
        self.left -= secs;
        if self.left > 0.0 { return; }
        let late = -self.left;
        let Some(mut p) = self.piece.take() else { self.piece = Some(self.begin(mood)); self.left = 0.01; return };
        if p.bar == p.bars { self.left = self.r.range(28.0, 75.0); return; }
        self.write(&mut p, late, out);
        self.left += p.eighth * 8.0;
        p.bar += 1;
        self.piece = Some(p);
    }
    /// A signal for great news that fits what is being played.
    pub fn chime(&mut self, c: Chime, out: &mut Vec<Note>) {
        let (root, scale) = self.piece.as_ref().map_or((62, MAJOR[0]), |p| (p.root, p.scale));
        let tone = |s: i32| (root + 12 * s.div_euclid(7) + scale[s.rem_euclid(7) as usize]) as f32;
        let (snd, steps, gap, loud): (Snd, &[i32], f32, f32) = match c {
            Chime::War => { out.push(Note { at: 0.0, snd: Snd::Horn, note: 60.0, loud: 0.30, hold: 4.0, pan: -0.3, room: 0.6 }); (Snd::Drum, &[0, 0, 0], 0.55, 0.30) }
            Chime::Peace => (Snd::Harp, &[0, 2, 4, 7, 9, 11], 0.11, 0.17),
            Chime::Loss => (Snd::Glass, &[9, 7, 4], 0.62, 0.17),
            Chime::Rise => (Snd::Tine, &[7, 9, 11, 14], 0.15, 0.17),
        };
        for (i, s) in steps.iter().enumerate() { let mut n = tone(*s); let (lo, hi) = match snd { Snd::Tine => (72.0, 97.0), Snd::Glass => (62.0, 86.0), _ => (52.0, 84.0) }; while n < lo { n += 12.0; } while n > hi { n -= 12.0; } out.push(Note { at: i as f32 * gap + if c == Chime::War { 0.35 } else { 0.0 }, snd, note: n, loud: loud * (1.0 - 0.06 * i as f32), hold: 4.0, pan: -0.2 + 0.12 * i as f32, room: 0.6 }); }
    }

    fn motif(&mut self) -> Motif {
        let k = RHYTHMS[self.r.below(RHYTHMS.len())];
        k.iter().map(|&n| (n, [-2, -1, -1, 1, 1, 2, 3, -3][self.r.below(8)])).collect()
    }
    fn begin(&mut self, m: Mood) -> Piece {
        let tense = m.tense > 0.45;
        let sad = tense || self.r.f() < 0.22 + m.night * 0.38 + m.cold * 0.20;
        let (scale, ways) = if tense && self.r.chance(0.6) { (DARK, &DARK_WAYS[..]) } else if sad { (MINOR[self.r.below(2)], &SAD_WAYS[..]) } else { (MAJOR[self.r.below(3)], &BRIGHT_WAYS[..]) };
        let (a, b) = (ways[self.r.below(ways.len())], ways[self.r.below(ways.len())]);
        // Eight bars: the same way twice with another ending, or two ways after each other.
        let chords = if self.r.chance(0.5) { [a, b].concat() } else { let mut c = [a, a].concat(); c[7] = if sad { 6 } else { 4 }; c };
        let bpm = if tense { self.r.range(50.0, 58.0) } else { self.r.range(54.0, 68.0) - m.night * 6.0 };
        let leads = if tense { [Snd::Glass, Snd::Harp] } else if m.cold > 0.5 || self.r.chance(0.35) { [Snd::Tine, Snd::Glass] } else if self.r.chance(0.5) { [Snd::Tine, Snd::Flute] } else { [Snd::Harp, Snd::Flute] };
        let root = 57 + self.r.below(8) as i32 - if tense { 4 } else { 0 };
        Piece { root, scale, chords, eighth: 30.0 / bpm, bars: 4 + 8 * (2 + self.r.below(2)) + 4, bar: 0, tunes: [self.motif(), self.motif()], leads, figure: self.r.below(4), voices: [root - 5, root, root + 4], step: 9, tense }
    }

    fn write(&mut self, p: &mut Piece, late: f32, out: &mut Vec<Note>) {
        let (e, bar) = (p.eighth, p.eighth * 8.0);
        let last = p.bar + 1 == p.bars;
        let body = p.bar >= 4 && p.bar + 4 < p.bars;
        let k = (p.bar % 8, p.chords[p.bar % 8]);
        let chord = if last { 0 } else { k.1 };
        // How full the music is: it opens slowly and closes the same way.
        let full = ((p.bar as f32 + 1.0) / 8.0).min(1.0) * ((p.bars - p.bar) as f32 / 6.0).min(1.0);
        let tone = |step: i32| p.root + 12 * step.div_euclid(7) + p.scale[step.rem_euclid(7) as usize];
        let t = |r: &mut Rnd, at: f32| (at * e - late + r.range(-0.010, 0.014)).max(0.0);
        let len = if last { bar * 1.6 } else { bar + 0.35 };

        // Chords: every voice goes to the nearest free note.
        let class = [chord, chord + 2, chord + 4].map(|s| tone(s).rem_euclid(12));
        let near = |v: i32, c: i32| (v - 6..=v + 6).filter(|n| n.rem_euclid(12) == c && (50..=74).contains(n)).min_by_key(|n| (n - v).abs());
        let mut best = (i32::MAX, p.voices);
        for o in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let v: Vec<i32> = (0..3).filter_map(|i| near(p.voices[i], class[o[i]])).collect();
            if v.len() < 3 || v[0] == v[1] || v[1] == v[2] || v[0] == v[2] { continue; }
            let way = (0..3).map(|i| (v[i] - p.voices[i]).abs()).sum::<i32>() + (v.iter().sum::<i32>() / 3 - 62).abs() / 2;
            if way < best.0 { best = (way, [v[0], v[1], v[2]]); }
        }
        p.voices = best.1;
        for (i, v) in p.voices.into_iter().enumerate() { out.push(Note { at: t(&mut self.r, 0.0), snd: Snd::Strings, note: v as f32, loud: 0.055 + 0.035 * full, hold: len, pan: (i as f32 - 1.0) * 0.45, room: 0.5 }); }
        // A softer fourth voice colours some chords.
        if full > 0.5 && self.r.chance(0.35) { out.push(Note { at: t(&mut self.r, 2.0), snd: Snd::Strings, note: tone(chord + 6 + 7) as f32, loud: 0.038, hold: len - e * 2.0, pan: 0.6, room: 0.6 }); }
        if p.bar >= 2 { let mut b = tone(chord) - 12; while b > 48 { b -= 12; } while b < 36 { b += 12; } out.push(Note { at: t(&mut self.r, 0.0), snd: Snd::Strings, note: b as f32, loud: 0.065 + 0.04 * full, hold: len, pan: -0.1, room: 0.3 }); }

        // Broken chords.
        let figure: &[(f32, i32)] = [&[(0.0, 0), (1.0, 2), (2.0, 4), (3.0, 7), (4.0, 9), (5.0, 7), (6.0, 4), (7.0, 2)][..], &[(0.0, 0), (2.0, 4), (4.0, 7), (6.0, 4)][..], &[(0.0, 0), (1.5, 4), (3.0, 7), (4.5, 9), (6.0, 7)][..], &[(0.0, 7), (2.0, 4), (3.0, 2), (4.0, 0), (6.0, 4)][..]][p.figure];
        if p.leads[(p.bar / 8) & 1] != Snd::Harp && !last {
            for &(at, s) in figure { if at > 0.0 && self.r.f() > 0.30 + 0.62 * full { continue; } let accent = if at == 0.0 { 0.03 } else { 0.0 }; out.push(Note { at: t(&mut self.r, at), snd: Snd::Harp, note: (tone(chord + s) - if p.tense { 12 } else { 0 }) as f32, loud: (0.075 + 0.10 * full + accent) * self.r.range(0.85, 1.1), hold: 3.0, pan: -0.35 + at * 0.06, room: 0.4 }); }
        }
        if p.tense && body { for (at, l) in [(0.0, 0.22), (3.0, 0.10), (4.0, 0.15)] { if at == 0.0 || self.r.chance(0.7) { out.push(Note { at: t(&mut self.r, at), snd: Snd::Drum, note: 60.0, loud: l * full, hold: 2.0, pan: 0.1, room: 0.5 }); } } }

        // The tune. A phrase has four bars: statement, answer, statement, rest.
        if last { for (i, s) in [0, 4, 7].into_iter().enumerate() { out.push(Note { at: t(&mut self.r, i as f32 * 0.9), snd: p.leads[0], note: self.high(p.leads[0], tone(s + 7)), loud: 0.18, hold: 4.0, pan: 0.2, room: 0.6 }); } return; }
        if !body && !(p.bar < 4 && p.bar & 1 == 1) { return; }
        let part = ((p.bar.max(4) - 4) / 8) & 1;
        let lead = p.leads[part];
        let motif = p.tunes[if p.bar & 1 == 0 { part } else { 1 - part }].clone();
        let near_chord = |s: i32| (s - 3..=s + 3).filter(|x| [0, 2, 4].contains(&(x - chord).rem_euclid(7))).min_by_key(|x| (x - s).abs()).unwrap_or(s);
        let (mut at, mut s) = (0u8, near_chord(p.step + self.r.below(3) as i32 - 1));
        let short = k.0 % 4 == 3 || !body;
        for (i, &(n, go)) in motif.iter().enumerate() {
            if i > 0 { s += go; if !(5..=16).contains(&s) { s -= go * 2; } }
            if n >= 3 || at % 4 == 0 { s = near_chord(s); }
            let n = if short && i == 0 { 8 } else { n };
            let loud = match lead { Snd::Tine => 0.26, Snd::Glass => 0.19, Snd::Flute => 0.115, _ => 0.27 } * (0.72 + 0.28 * full) * if at % 4 == 0 { 1.0 } else { 0.82 } * self.r.range(0.9, 1.08);
            out.push(Note { at: t(&mut self.r, at as f32), snd: lead, note: self.high(lead, tone(s)), loud, hold: if lead == Snd::Flute { n as f32 * e * 0.96 } else { 4.0 }, pan: if lead == Snd::Flute { 0.3 } else { 0.18 }, room: 0.55 });
            at += n;
            if short || at >= 8 { break; }
        }
        p.step = s.clamp(6, 14);
    }
    /// Octave in which an instrument sounds best.
    fn high(&self, s: Snd, note: i32) -> f32 { let (lo, hi) = match s { Snd::Tine => (72, 95), Snd::Glass => (67, 88), Snd::Flute => (64, 86), _ => (55, 81) }; let mut n = note; while n < lo { n += 12; } while n > hi { n -= 12; } n as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Plays an hour of music in many moods and checks what a listener would mind.
    #[test]
    fn an_hour_of_music_stays_in_key_and_rests_between_pieces() {
        for mood in [Mood::default(), Mood { night: 1.0, ..Default::default() }, Mood { tense: 1.0, cold: 1.0, night: 0.3 }] {
            let mut m = Music::new(9);
            let (mut quiet, mut longest, mut pieces, mut all) = (0.0f32, 0.0f32, 0, 0);
            let mut keys = vec![];
            for _ in 0..36_000 {
                let mut out = vec![];
                m.step(0.1, mood, &mut out);
                if out.is_empty() { quiet += 0.1; } else { longest = longest.max(quiet); quiet = 0.0; }
                if let Some(p) = &m.piece { if p.bar == 0 { pieces += 1; } let scale: Vec<i32> = p.scale.iter().map(|s| (s + p.root).rem_euclid(12)).collect(); for n in &out { if n.snd != Snd::Drum { assert!(scale.contains(&(n.note as i32).rem_euclid(12)), "{n:?} outside {scale:?}"); assert!((33.0..=97.0).contains(&n.note), "{n:?}"); } } if !keys.contains(&p.root) { keys.push(p.root); } }
                for n in &out { assert!(n.at >= 0.0 && n.at < 12.0 && n.loud > 0.0 && n.loud < 0.35); }
                assert!(out.iter().filter(|n| n.at < 0.05).count() < 12, "too much at once");
                all += out.len();
            }
            assert!((25.0..80.0).contains(&longest), "rest {longest}");
            assert!(pieces > 10 && keys.len() > 3 && all > 4000, "{pieces} pieces, {} keys, {all} notes", keys.len());
        }
    }
}
