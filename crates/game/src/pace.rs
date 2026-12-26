//! How much there is to draw. A card does not say how long it takes, only that its pictures come late. So it gets
//! less to draw after a second and a half of late pictures, and a little more after a quiet while. A try that fails
//! makes the next one wait longer, and when less work does not help at all, the card was not the slow part.

pub struct Pace { /** Mean time between pictures. */ mean: f32, slow: f32, fast: f32, /** Seconds of quiet before the next try upwards. */ patience: f32, /** Since the last step up, and the sharpness before it. */ since: f32, back: f32, /** Mean and sharpness when the descent began. */ start: Option<(f32, f32)>, /** No more steps for so long. */ rest: f32 }
impl Default for Pace { fn default() -> Self { Pace { mean: 0.0, slow: 0.0, fast: 0.0, patience: 6.0, since: 1e6, back: 1.0, start: None, rest: 0.0 } } }
impl Pace {
    pub const LEAST: f32 = 0.45;
    /// One picture came `dt` seconds after the last, `wanted` would have been in time. Returns a new sharpness when it should change.
    pub fn turn(&mut self, dt: f32, wanted: f32, scale: f32) -> Option<f32> {
        // One long wait says nothing: the window was dragged, or a world was loaded. A card that always takes so long is believed.
        let dt = dt.min((self.mean * 2.0).max(0.25));
        if self.mean == 0.0 { self.mean = dt; }
        self.mean += (dt - self.mean) * (dt * 2.5).min(0.5);
        self.since += dt; self.rest -= dt;
        if self.rest > 0.0 { return None; }
        // Pictures in time speak against a slow card, so that a pause which still weighs on the mean is soon forgotten.
        if self.mean > wanted * 1.12 { self.slow = (self.slow + if dt > wanted * 1.12 { dt } else { -dt }).max(0.0); self.fast = 0.0; } else if self.mean < wanted * 1.05 { self.fast += dt; self.slow = 0.0; self.start = None; } else { self.slow = 0.0; self.fast = 0.0; }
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

/// How much of a window the processor draws anew in every picture. The pictures before supply the rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step { /** One point out of so many in every row and in every column. */ pub side: usize, /** The world is put together with half of the rows and columns of the window, and then enlarged. */ pub half: bool }
impl Step {
    /// From the finest to the coarsest.
    const ALL: [Step; 7] = { const fn s(side: usize, half: bool) -> Step { Step { side, half } } [s(1, false), s(2, false), s(3, false), s(4, false), s(2, true), s(3, true), s(4, true)] };
    /// Number of the coarsest step. Only a window with more points than anyone can tell apart is ever put together in halves.
    fn last(area: f32) -> usize { if area > 5e6 { 6 } else { 3 } }
    /// Points drawn anew, as a part of all.
    fn dots(self) -> f32 { 1.0 / (self.side * self.side * if self.half { 4 } else { 1 }) as f32 }
    /// Work of putting the picture together, compared with a full one. Enlarging has a price as well.
    fn cloth(self) -> f32 { if self.half { 0.42 } else { 1.0 } }
}

/// Work of the processor, which knows how long it takes, and so can choose a [`Step`].
pub struct Share {
    now: usize, last: usize,
    /// Mean time of a picture, how far pictures depart from it, the part that grows with the points drawn anew, and the part
    /// that grows with the picture that is put together.
    work: f32, stray: f32, points: f32, cloth: f32,
    slow: f32, fast: f32, patience: f32, since: f32,
}
impl Share {
    /// Where to start with a window of so many points.
    pub fn new(area: f32, threads: usize) -> Share {
        let threads = threads.max(2) as f32;
        let last = Step::last(area);
        let fits = |s: &Step| s.dots() * area <= 150_000.0 * threads && s.cloth() * area <= 900_000.0 * threads;
        Share { now: Step::ALL[..=last].iter().position(fits).unwrap_or(last), last, work: 0.0, stray: 1.5, points: 0.0, cloth: 0.0, slow: 0.0, fast: 0.0, patience: 3.0, since: 1e6 }
    }
    pub fn step(&self) -> Step { Step::ALL[self.now] }
    pub fn work(&self) -> f32 { self.work }
    /// Whether a picture that begins `late` milliseconds behind its time had better be a light one, which only moves the last one
    /// along. That makes up for a slow picture now and then. Whoever is always too slow would only stumble from long pictures to
    /// short ones, and an even pace looks better.
    pub fn hurries(&self, late: f32, budget: f32) -> bool { late > budget * 0.42 && self.work < budget * 1.4 }
    /// By how much a picture would take longer with another step.
    fn change(&self, to: usize) -> f32 { let (a, b) = (self.step(), Step::ALL[to]); self.points * (b.dots() / a.dots() - 1.0) + self.cloth * (b.cloth() / a.cloth() - 1.0) }
    /// One picture took `work` milliseconds, `points` of them for drawing points and `cloth` for putting it together, and one that
    /// comes `dt` seconds after the last may take `budget`. With `climb` there may be more to draw than now. Tells whether the
    /// step has changed.
    pub fn turn(&mut self, work: f32, (points, cloth): (f32, f32), dt: f32, budget: f32, climb: bool) -> bool {
        if self.work == 0.0 { (self.work, self.points, self.cloth) = (work, points, cloth); }
        self.work += (work - self.work) * 0.08;
        self.points += (points - self.points) * 0.05;
        self.cloth += (cloth - self.cloth) * 0.05;
        self.stray += ((work - self.work).abs() - self.stray) * 0.05;
        self.since += dt;
        // Four pictures out of five should come in time; a late one is made up for by the next.
        let load = self.work + self.stray;
        // Less to draw is no help where something else takes the time.
        let late = load > budget * 0.97 && self.now < self.last && self.change(self.last) < load * -0.06;
        let room = climb && self.now > 0 && load + self.change(self.now - 1) < budget * 0.92;
        (self.slow, self.fast) = if late { (self.slow + dt, 0.0) } else if room { (0.0, self.fast + dt) } else { ((self.slow - dt).max(0.0), 0.0) };
        if self.since > 40.0 { self.patience = 3.0; }
        let to = if self.slow > 1.0 {
            // What has just been tried in vain is not tried again so soon.
            if self.since < 15.0 { self.patience = (self.patience * 2.0).min(60.0); }
            self.now + 1
        } else if self.fast > self.patience { self.since = 0.0; self.now - 1 } else { return false };
        let (a, b) = (self.step(), Step::ALL[to]);
        self.work += self.change(to);
        self.points *= b.dots() / a.dots();
        self.cloth *= b.cloth() / a.cloth();
        (self.slow, self.fast, self.now) = (0.0, 0.0, to);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Pace, Share, Step};
    /// Pictures that take too long now and then are made up for. A processor that is always too slow keeps its even pace.
    #[test]
    fn only_rare_slow_pictures_are_made_up_for() {
        let budget = 1000.0 / 60.0;
        // Pictures in a second, and the share of light ones.
        let play = |mean: f32, hurry: bool| -> (f32, f32) {
            let (mut s, mut rng) = (Share::new(1920.0 * 1080.0, 4), mundarium_sim::util::Rng::new(9));
            let (mut now, mut next, mut all, mut light, mut was) = (0.0f32, 0.0f32, 0, 0, false);
            while now < 60_000.0 {
                let glance = hurry && !was && s.hurries(now - next, budget);
                // For a third of every second there is more to do, as when new land comes into view.
                let work = mean * if glance { 0.5 } else if (now / 1000.0).fract() < 0.3 { rng.range(1.25, 1.6) } else { rng.range(0.72, 0.92) };
                if !glance { s.turn(work, (1.0, 1.0), budget / 1000.0, budget, false); }
                (was, all, light) = (glance, all + 1, light + glance as usize);
                now += work;
                next = (next + budget).max(now - budget);
                now = now.max(next);
            }
            (all as f32 * 1000.0 / now, light as f32 / all as f32)
        };
        let (plain, none) = play(14.8, false);
        let (fps, light) = play(14.8, true);
        println!("fast enough on average: {plain:.1} and {fps:.1} pictures a second, {:.0} % of them light", light * 100.0);
        assert!(none == 0.0 && plain < 58.0 && fps > 59.3 && light < 0.2, "{plain:.1} and {fps:.1} pictures a second, {light:.2} of them light");
        let (fps, light) = play(29.0, true);
        assert!(light < 0.01, "too slow: {fps:.1} pictures a second, {light:.2} of them light");
        // A quick one never needs any.
        assert!(play(7.0, true).1 == 0.0);
    }
    /// Plays for `seconds` on a processor that needs `fixed` milliseconds for a picture, `all` for its points when it draws all of
    /// them and `cloth` for putting it together. Returns the step at the end, the mean work of the last third and the number of changes.
    fn mill(area: f32, fixed: impl Fn(f32) -> f32, all: f32, cloth: f32, seconds: f32) -> (Step, f32, usize) {
        let (mut s, mut t, mut changes, mut late) = (Share::new(area, 4), 0.0f32, 0, vec![]);
        let mut rng = mundarium_sim::util::Rng::new(4);
        while t < seconds {
            let (points, cloth) = (all * s.step().dots(), cloth * s.step().cloth());
            let work = (fixed(t) + points + cloth) * rng.range(0.9, 1.12);
            let dt = (work / 1000.0).max(1.0 / 60.0);
            t += dt;
            if t > seconds * 0.67 { late.push(work); }
            let before = s.now;
            if s.turn(work, (points, cloth), dt, 1000.0 / 60.0, true) { assert!(s.now.abs_diff(before) == 1 && s.now <= s.last); changes += 1; }
        }
        (s.step(), late.iter().sum::<f32>() / late.len() as f32, changes)
    }
    #[test]
    fn the_processor_takes_as_much_as_it_can_bear() {
        for (fixed, all, side) in [(2.0, 8.0, 1), (6.0, 24.0, 2), (8.0, 45.0, 3), (9.0, 90.0, 4), (30.0, 60.0, 4), (30.0, 8.0, 2)] {
            let (n, work, changes) = mill(2e6, |_| fixed, all, 0.0, 120.0);
            assert_eq!(n, Step { side, half: false }, "{fixed} ms and {all} ms for points");
            assert!(changes <= 4 && (fixed > 20.0 || side == 4 || work < 16.0), "{changes} changes, {work} ms");
        }
    }
    /// Halves are taken when putting the picture together is what takes the time, and only in a very large window.
    #[test]
    fn halves_are_for_very_large_windows() {
        for (area, fixed, all, cloth, to) in [(8.3e6, 7.0, 150.0, 24.0, (4, true)), (8.3e6, 4.0, 50.0, 24.0, (3, true)), (8.3e6, 3.0, 40.0, 15.0, (2, true)), (8.3e6, 6.0, 70.0, 15.0, (3, true)), (8.3e6, 2.0, 40.0, 6.0, (3, false)), (8.3e6, 1.0, 5.0, 5.0, (1, false)), (3.7e6, 6.0, 40.0, 12.0, (4, false))] {
            let (n, _, changes) = mill(area, |_| fixed, all, cloth, 120.0);
            assert_eq!(n, Step { side: to.0, half: to.1 }, "{area} points, {fixed} ms, {all} ms and {cloth} ms");
            assert!(changes <= 8, "{changes} changes");
        }
    }
    /// When the work changes all the time, the picture does not jump to and fro with it.
    #[test]
    fn the_processor_does_not_waver() {
        let (_, _, changes) = mill(2e6, |t| if (t * 0.25).fract() < 0.5 { 5.0 } else { 10.5 }, 24.0, 0.0, 600.0);
        assert!(changes < 45, "{changes} changes in ten minutes");
    }
    #[test]
    fn small_windows_start_with_every_point() {
        let first = |w: f32, h: f32, threads| { let s = Share::new(w * h, threads).step(); (s.side, s.half) };
        assert_eq!([first(480.0, 270.0, 4), first(1920.0, 1080.0, 4), first(3840.0, 2160.0, 4), first(1920.0, 1080.0, 16), first(3840.0, 2160.0, 16)], [(1, false), (2, false), (2, true), (1, false), (2, false)]);
    }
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
    /// A card without a proper driver may need a second for a picture. Less to draw helps it more than any other.
    #[test]
    fn a_hopeless_card_gets_the_least_for_good() {
        let (scale, dt, changes) = play(0.1, 1.2, false, 600.0);
        // Five steps down and none back.
        assert_eq!((scale, changes), (Pace::LEAST, 5));
        assert!(dt < 0.36, "{dt} seconds for a picture");
    }
    /// A pause of some seconds while a world is loaded does not count as slowness.
    #[test]
    fn one_long_wait_changes_nothing() {
        let mut p = Pace::default();
        for i in 0..6000 { assert_eq!(p.turn(if i % 900 == 899 { 8.0 } else { 1.0 / 60.0 }, 1.0 / 60.0, 1.0), None, "picture {i}"); }
    }
    #[test]
    fn sharpness_is_not_wasted_when_the_card_is_not_the_slow_part() {
        let (scale, _, _) = play(0.040, 0.001, false, 40.0);
        assert_eq!(scale, 1.0);
    }
}
