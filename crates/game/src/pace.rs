//! How much there is to draw. A card does not say how long it takes, only that its pictures come late. So it gets
//! less to draw after a second and a half of late pictures, and a little more after a quiet while. A try that fails
//! makes the next one wait longer, and when less work does not help at all, the card was not the slow part.

pub struct Pace { /** Mean time between pictures. */ mean: f32, slow: f32, fast: f32, /** Seconds of quiet before the next try upwards. */ patience: f32, /** Since the last step up, and the sharpness before it. */ since: f32, back: f32, /** Mean and sharpness when the descent began. */ start: Option<(f32, f32)>, /** No more steps for so long. */ rest: f32 }
impl Default for Pace { fn default() -> Self { Pace { mean: 0.0, slow: 0.0, fast: 0.0, patience: 6.0, since: 1e6, back: 1.0, start: None, rest: 0.0 } } }
impl Pace {
    pub const LEAST: f32 = 0.45;
    /// One picture came `dt` seconds after the last, `wanted` would have been in time. Returns a new sharpness when it should change.
    pub fn turn(&mut self, dt: f32, wanted: f32, scale: f32) -> Option<f32> {
        // One long wait says nothing: the window was dragged, or a world was loaded.
        let dt = dt.min(0.25);
        if self.mean == 0.0 { self.mean = dt; }
        self.mean += (dt - self.mean) * (dt * 2.5).min(0.5);
        self.since += dt; self.rest -= dt;
        if self.rest > 0.0 { return None; }
        if self.mean > wanted * 1.12 { self.slow += dt; self.fast = 0.0; } else if self.mean < wanted * 1.05 { self.fast += dt; self.slow = 0.0; self.start = None; } else { self.slow = 0.0; self.fast = 0.0; }
        if self.slow > 1.5 {
            self.slow = 0.0;
            if self.since < 10.0 { self.patience = (self.patience * 2.0).min(240.0); self.since = 1e6; return Some(self.back); }
            let (before, from) = *self.start.get_or_insert((self.mean, scale));
            if scale > Self::LEAST { return Some((scale * 0.82).max(Self::LEAST)); }
            // At the end of the way: was it worth it?
            self.rest = 60.0;
            if self.mean > before * 0.9 && from > scale { self.start = None; return Some(from); }
        }
        if self.fast > self.patience && scale < 1.0 { (self.fast, self.since, self.back) = (0.0, 0.0, scale); return Some(if scale * 1.15 > 0.97 { 1.0 } else { scale * 1.15 }); }
        None
    }
    /// Another window size or another world: what was learnt no longer holds.
    pub fn forget(&mut self) { *self = Pace::default(); }
}

/// Work of the processor, which knows how long it takes: it draws every point of the window itself, or one of four, of
/// nine or of sixteen, and the pictures before supply the rest. The number tried here is the side of such a square.
pub struct Share { /** Mean time of a picture, how far pictures depart from it, and the part that grows with the points. */ work: f32, stray: f32, points: f32, slow: f32, fast: f32, patience: f32, since: f32 }
impl Default for Share { fn default() -> Self { Share { work: 0.0, stray: 1.5, points: 0.0, slow: 0.0, fast: 0.0, patience: 3.0, since: 1e6 } } }
impl Share {
    pub const MOST: usize = 4;
    /// Where to start with a window of so many points.
    pub fn first(points: f32, threads: usize) -> usize { ((points / (150_000.0 * threads.max(2) as f32)).sqrt().ceil() as usize).clamp(1, Self::MOST) }
    pub fn work(&self) -> f32 { self.work }
    /// One picture took `work` milliseconds, `points` of them for drawing points, and one that comes `dt` seconds after the
    /// last may take `budget`. With `climb` there may be more to draw than now. Returns a new side when it should change.
    pub fn turn(&mut self, work: f32, points: f32, dt: f32, budget: f32, side: usize, climb: bool) -> Option<usize> {
        if self.work == 0.0 { (self.work, self.points) = (work, points); }
        self.work += (work - self.work) * 0.08;
        self.points += (points - self.points) * 0.05;
        self.stray += ((work - self.work).abs() - self.stray) * 0.05;
        self.since += dt;
        // Four pictures out of five should come in time; a late one is made up for by the next.
        let load = self.work + self.stray;
        let square = |n: usize| (n * n) as f32;
        // Fewer points are no help where something else takes the time.
        let late = load > budget * 0.97 && side < Self::MOST && self.points * (1.0 - square(side) / square(side + 1)) > load * 0.06;
        let room = climb && side > 1 && load + self.points * (square(side) / square(side - 1) - 1.0) < budget * 0.92;
        (self.slow, self.fast) = if late { (self.slow + dt, 0.0) } else if room { (0.0, self.fast + dt) } else { ((self.slow - dt).max(0.0), 0.0) };
        if self.since > 40.0 { self.patience = 3.0; }
        let to = if self.slow > 1.0 {
            // What has just been tried in vain is not tried again so soon.
            if self.since < 15.0 { self.patience = (self.patience * 2.0).min(60.0); }
            side + 1
        } else if self.fast > self.patience { self.since = 0.0; side - 1 } else { return None };
        let less = square(side) / square(to);
        self.work += self.points * (less - 1.0);
        self.points *= less;
        (self.slow, self.fast) = (0.0, 0.0);
        Some(to)
    }
    /// Another window or another world.
    pub fn forget(&mut self) { *self = Share::default(); }
}

#[cfg(test)]
mod tests {
    use super::{Pace, Share};
    /// Plays for `seconds` on a processor that needs `fixed` milliseconds for a picture and `all` for its points when it
    /// draws all of them. Returns the side of the squares at the end, the mean work of the last third and the number of changes.
    fn mill(fixed: impl Fn(f32) -> f32, all: f32, seconds: f32) -> (usize, f32, usize) {
        let (mut s, mut side, mut t, mut changes, mut late) = (Share::default(), 2, 0.0f32, 0, vec![]);
        let mut rng = mundarium_sim::util::Rng::new(4);
        while t < seconds {
            let points = all / (side * side) as f32;
            let work = (fixed(t) + points) * rng.range(0.9, 1.12);
            let dt = (work / 1000.0).max(1.0 / 60.0);
            t += dt;
            if t > seconds * 0.67 { late.push(work); }
            if let Some(n) = s.turn(work, points, dt, 1000.0 / 60.0, side, true) { assert!(n.abs_diff(side) == 1 && (1..=4).contains(&n)); side = n; changes += 1; }
        }
        (side, late.iter().sum::<f32>() / late.len() as f32, changes)
    }
    #[test]
    fn the_processor_takes_as_much_as_it_can_bear() {
        for (fixed, all, side) in [(2.0, 8.0, 1), (6.0, 24.0, 2), (8.0, 45.0, 3), (9.0, 90.0, 4), (30.0, 60.0, 4), (30.0, 8.0, 2)] {
            let (n, work, changes) = mill(|_| fixed, all, 120.0);
            assert_eq!(n, side, "{fixed} ms and {all} ms for points");
            assert!(changes <= 4 && (fixed > 20.0 || side == 4 || work < 16.0), "{changes} changes, {work} ms");
        }
    }
    /// When the work changes all the time, the picture does not jump to and fro with it.
    #[test]
    fn the_processor_does_not_waver() {
        let (_, _, changes) = mill(|t| if (t * 0.25).fract() < 0.5 { 5.0 } else { 10.5 }, 24.0, 600.0);
        assert!(changes < 45, "{changes} changes in ten minutes");
    }
    #[test]
    fn small_windows_start_with_every_point() { assert_eq!([Share::first(480.0 * 270.0, 4), Share::first(1920.0 * 1080.0, 4), Share::first(3840.0 * 2160.0, 4), Share::first(1920.0 * 1080.0, 16)], [1, 2, 4, 1]); }
    /// Plays for `seconds` on a card that needs `fixed + fill * sharpness²` seconds for a picture, on a screen with 60 pictures a second.
    /// Returns the sharpness at the end, the mean time between pictures of the last third, and how often the sharpness changed.
    fn play(fixed: f32, fill: f32, synced: bool, seconds: f32) -> (f32, f32, usize) {
        let (mut p, mut scale, mut t, mut changes, mut late) = (Pace::default(), 1.0f32, 0.0, 0, vec![]);
        while t < seconds {
            let need = fixed + fill * scale * scale;
            let dt = if synced { (need * 60.0 - 0.001).ceil().max(1.0) / 60.0 } else { need.max(1.0 / 60.0) };
            t += dt;
            if t > seconds * 0.67 { late.push(dt); }
            if let Some(s) = p.turn(dt, 1.0 / 60.0, scale) { scale = s; changes += 1; }
        }
        (scale, late.iter().sum::<f32>() / late.len() as f32, changes)
    }
    #[test]
    fn a_fast_card_is_left_alone() { for synced in [true, false] { assert_eq!(play(0.002, 0.006, synced, 120.0).2, 0); } }
    #[test]
    fn a_slow_card_finds_its_sharpness() {
        for synced in [true, false] {
            let (scale, dt, changes) = play(0.002, 0.030, synced, 600.0);
            assert!((0.5..0.75).contains(&scale), "sharpness {scale}");
            assert!(dt < 1.0 / 57.0, "{} pictures a second", 1.0 / dt);
            // It does not keep trying what has failed before.
            assert!(changes < 24, "{changes} changes in ten minutes");
        }
    }
    #[test]
    fn a_very_slow_card_gets_the_least() { assert_eq!(play(0.004, 0.200, true, 60.0).0, Pace::LEAST); }
    #[test]
    fn sharpness_is_not_wasted_when_the_card_is_not_the_slow_part() {
        let (scale, _, _) = play(0.040, 0.001, false, 40.0);
        assert_eq!(scale, 1.0);
    }
}
