//! Sharpness for a graphics card. A card does not say how long it takes, only that its pictures come late. So it gets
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

#[cfg(test)]
mod tests {
    use super::Pace;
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
