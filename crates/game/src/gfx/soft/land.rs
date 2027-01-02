//! Keeps pictures of the ground at eight levels of sharpness, chooses which to show and turns them into a net of squares.
use super::super::cam::{Ahead, View};
use super::super::Overlay;
use super::super::env::Env;
use super::super::ground::*;
use super::super::scene::Scene;
use super::art::*;
use super::bake::*;
use super::finish::{corner, fade};
use super::raster::*;
use super::shade::Shade;
use super::simd::F4;
use crate::pool::{Pool, Split};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::CHUNK;
use mundarium_sim::util::{lerp, smooth};
use std::sync::Arc;
use std::time::Instant;

/// Pictures kept in memory; each takes about 400 kB.
const SLOTS: usize = 420;
const NONE: u16 = u16::MAX;
/// Side of a chunk in steps of the fine net, and its logarithm.
const SIDE: usize = CHUNK * FINE;
const TOPE: usize = SIDE.trailing_zeros() as usize;
/// For how many seconds slow changes of the land are gathered.
const PATIENCE: f32 = 1.2;
/// The same for what changes so slowly that nobody sees it happen: trees that grow, grass that is trodden down. Something of
/// that kind changes in every picture all the time, and laying it once is cheaper than laying it six times.
const DRIFT: f32 = 7.0;
/// Every so many seconds the picture shows how the crops have grown, in all fields at once.
const GROWTH: f32 = 5.0;
/// For how many seconds more the coarse pictures of places out of sight may lag behind.
const STALE: f32 = 8.0;
/// So many pictures get new light often enough while years go by in seconds.
const SWIFT: usize = 64;
/// Rows of a picture painted in one go. After each a worker looks whether its time is up, and puts the picture aside if so:
/// between two frames there is hardly ever time for a whole one.
const STRIP: usize = 22;
/// Urgency of work that has to be done at once, whatever time there is.
const URGENT: f32 = -10.0;

/// A picture put aside half painted: what has to be painted, the first row still to do, and the light laid so far, that of
/// now and that of the next moment, if any.
#[derive(Clone, Copy, Debug)]
struct Part { rect: [usize; 4], row: usize, id: u32, next: u32 }
/// The smallest box around two others.
fn around(a: Option<[usize; 4]>, b: [usize; 4]) -> [usize; 4] { a.map_or(b, |a| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]) }

#[derive(Default)]
struct Pic { part: Option<Part>, lv: usize, tx: usize, tz: usize, paint: Paint, lit: Vec<u32>, lit_id: u32, /** Light for which it was lit. */ was: Shine, /** Samples to a cell of the shadows on it, 0 for those of the whole map. */ fine: f32, next: Vec<u32>, next_id: u32, next_fine: f32, used: u64, /** Frame in which it was on the screen. */ shown: u64, full: bool, busy: bool, dirty: Option<[usize; 4]>, /** The part of it that has changed so much that everybody sees where it ends. */ bold: Option<[usize; 4]>, /** Time from which the changed part should be painted. */ due: f32, /** The part that is painted, but laid only in the next light: it will be shown together with that. */ ahead: Option<[usize; 4]>, /** Belongs to the wave of changes that is being painted, see `gather`. */ wave: bool, /** What it will show together with the others of its wave. */ hold: Vec<u32>, held: bool }

/// A part of a picture: which one, and where it lies on the land.
type Place = (u16, [f32; 4]);
/// Which pictures have a part among the `late` that meets one of the `first` in another picture, directly or through each other.
fn joined(mut first: Vec<Place>, late: &[Place]) -> Vec<u16> {
    /// Boxes in pictures side by side end at the same line, but for the rounding.
    const NEAR: f32 = 0.05;
    let (mut left, mut all) = (late.to_vec(), vec![]);
    while let Some((of, a)) = first.pop() {
        left.retain(|&(k, b)| {
            let meet = k != of && a[0] <= b[2] + NEAR && b[0] <= a[2] + NEAR && a[1] <= b[3] + NEAR && b[1] <= a[3] + NEAR;
            if meet { all.push(k); first.push((k, b)); }
            !meet
        });
    }
    all
}

impl Pic {
    /// Where a part of the picture lies on the land: from corner to corner, in cells.
    fn on_land(&self, r: [usize; 4]) -> [f32; 4] {
        let (t, x, z) = (texels(self.lv), (self.tx * span(self.lv)) as f32, (self.tz * span(self.lv)) as f32);
        [x + r[0] as f32 / t, z + r[1] as f32 / t, x + r[2] as f32 / t, z + r[3] as f32 / t]
    }
    /// The next light will not come, or came without this picture: what has been painted for it has yet to be shown.
    fn fall_back(&mut self) { if let Some(r) = self.ahead.take() { self.soil(r); } }
    /// A part has to be painted again, and may look very different.
    fn soil(&mut self, r: [usize; 4]) { self.dirty = Some(around(self.dirty, r)); self.bold = Some(around(self.bold, r)); }
}

/// A square of land to draw with a picture that covers it. Place and size in cells, `n` squares along each side.
#[derive(Clone, Copy, Debug)]
pub struct Item { slot: u16, x: usize, z: usize, size: usize, n: usize, first: usize, /** Where the light over it was kept in the last frame, if that is still good. */ old: Option<u32>, bbox: [i32; 4], px: f32 }

/// Light over a corner of a net against the light in the picture, before mist and dark corners; see `Knot`. It takes longer
/// to find out than all the rest and changes slowly, so it is kept for a few frames.
#[derive(Clone, Copy, Default, Debug)]
struct Gain { by: [f32; 3], pale: [f32; 3], off: f32 }
/// Where the light over a net was put in the last frame, for which picture, and in which frame it was found.
#[derive(Clone, Copy, Default, Debug)]
struct Trace { place: [u16; 4], slot: u16, was: Shine, frame: u64, first: u32, made: u64 }
/// Nets remembered from one frame to the next; two that share a place are only worked out more often.
const TRACES: usize = 4096;
/// Smaller than so many pixels per cell, water shows no ripples at all.
const LEAST: f32 = 3.0;
/// Every net gets the light of now once in so many frames.
const TURNS: usize = 4;

/// Moment for which pictures are lit, with everything needed to do it.
struct Moment { light: Light, ready: bool, /** Another map lies over the land: nothing lit before may be shown any more. */ recast: bool }

/// Work on the ground that may go on while a frame is being put together.
pub struct Desk { slot: usize, lv: usize, tx: usize, tz: usize, job: Job, paint: Paint, lit: Vec<u32>, next: Vec<u32>, rect: [usize; 4], /** The first row to be painted, and the first one that is left when it is put aside. */ rows: [usize; 2], /** A picture that has not been there before. */ fresh: bool, /** The one on the screen stays until this is ready. */ both: bool, /** The light of the next moment is laid along with that of this one. */ twin: bool, table: Option<Shade>, pub ms: f32 }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job { /** Something new or changed on the land. */ Paint, /** Light of the next moment. */ Relight, /** The same with what has changed on the land. */ Renew, /** Shadows over the whole map. */ Wide, /** Sharp shadows around the eye. */ Near, /** The same for the light of now, when the eye has moved on. */ Side }
/// Where sharp shadows are needed: corner and size of the table, samples to a cell, and the part that must not be missing.
struct Stead { at: Vec2, size: Vec2, res: f32, core: [Vec2; 2] }
/// All that the workers need.
pub struct Shop<'a> { pub g: &'a Ground, pub art: &'a Art, pub pal: [[f32; 4]; PALETTE], pub casters: &'a (dyn Fn(&mut Shade) + Sync), next: Option<Moment> }

pub struct Land {
    slots: Vec<Pic>,
    index: Vec<Vec<u16>>,
    pub items: Vec<Item>,
    pub nodes: Vec<Knot>,
    /// Light over the corners in this frame and in the last one, and where to find it.
    gains: Vec<Gain>, before: Vec<Gain>, traces: Vec<Trace>,
    /// How bright the ground was in the last frames where it is level, turned to the sun, or slopes to one of four sides.
    bright: [[Vec3; 6]; TURNS],
    /// Pictures asked for and not ready: urgency, level, column, row, and whether the eye misses them now.
    wanted: Vec<(f32, usize, usize, usize, bool)>,
    /// How many pictures the view needs, and how much of the usual sharpness they get so that all fit in memory.
    needed: usize,
    ease: f32,
    /// Finer pictures than needed that are shown because they are at hand, and how many of them there may be.
    finer: usize, most_finer: usize,
    /// Coarse pictures that have to be shown and still have the light of another season.
    tardy: Vec<u16>,
    /// Pictures that change together, and since when they are being painted.
    wave: Vec<u16>, risen: Instant, /** When the last picture of the wave was finished. */ pushed: Instant,
    /// Room for light, left over from pictures that have changed.
    spare: Vec<Vec<u32>>,
    frame: u64,
    /// Seconds since the start, for changes that may wait.
    born: Instant, clock: f32, grown: Instant,
    /// Since when the world rushes past without a pause, if it does.
    rushing: Option<f32>,
    /// What the eye looks at and from how far, and whether it stays there.
    eye: (Vec2, f32), still: bool,
    now: Option<Moment>, /** Its light. */ shine: Shine,
    next: Option<Moment>,
    next_id: u32,
    /// The moment gone by, kept for its large tables.
    past: Option<Moment>,
    /// Tables of shadows that nobody uses any more, for the next ones.
    room: Option<Shades>,
    /// Sharp shadows of the present moment for a new place, while they are being laid, chunks that have moved since they were
    /// begun, and room for the next ones.
    side: Option<Shade>, astir: Vec<u32>, idle: Shade,
    /// When the light last changed.
    turned: Instant, /** Seconds from one change of the light to the next, as it has been lately. */ stay: f32,
    /// The land has moved since the last shadows were begun. They fall far beyond the place that moved.
    shifted: bool,
    /// Number of the first moment with the map that lies over the land now. Pictures lit before it must not be shown.
    since: u32, recast: bool, /** The last light for which pictures side by side were compared, see `unlike`. */ alike: u32,
    /// Something laid over the land has changed and has to be shown; the second is set while the player waits for it.
    asked: bool,
    pub hasty: bool,
    /// The ground has jumped, as when a bomb falls, or its surface has moved: the next wave of changes is in a hurry, and may
    /// take this much more time of every frame (in milliseconds of all threads together).
    heaved: bool, stirred: bool, /** The wave that is being painted follows such a jump. */ leap: bool,
    /// Years go by in seconds.
    swift: bool,
    /// The light with which the fields were shown as they are, while they go by like that.
    reaped: u32,
    /// For how many seconds changes of the land wait where the eye may go next.
    lax: f32,
    pub press: f32,
    /// Pictures that wait for the next light with more to be painted than fits between two frames.
    pub heavy: usize,
    /// Waves so far, the milliseconds they took, and how many were shown before they were complete.
    pub waves: [usize; 3],
    /// Lowest and highest point of every chunk, and how far the land departs from nets with squares of 1, 2, 4... fine steps.
    bounds: Vec<[f32; 2]>,
    /// Fingerprint of the shape of every chunk, and chunks that moved while the next shadows were being laid.
    prints: Vec<u64>,
    moved: Vec<u32>,
    rough: Vec<[f32; TOPE + 1]>,
    /// Net of every chunk: squares of `1 << e` fine steps, and how far it has moved on from the net twice as coarse.
    form: Vec<(u8, f32)>,
    /// How far the drawn surface of every chunk lies from the true one.
    dips: Vec<Dip>,
    /// Sharpness of the picture that covers every block of 4x4 cells.
    pub cover: Vec<u8>,
    over: Option<Arc<Overlay>>,
    pub sea: Sea,
    pub mist: Vec3,
    /// How ripples and foam come out with nearness, see `Turf::far` and `Turf::shore`.
    haze: [[f32; 2]; 2],
    /// How high the eye is above the sea.
    high: f32,
    seen: (Vec2, f32),
    pub stats: LandStats,
    /// Milliseconds that it takes to paint one picture, and to light it.
    cost: [f32; 2],
}
/// The drawn surface of a chunk against the true one in every fine point, in parts of `UNIT`: first with a net twice as coarse
/// as `of`, then with `of` itself. What is drawn lies between the two.
#[derive(Clone)]
struct Dip { of: u8, by: Vec<[i16; 2]> }
impl Default for Dip { fn default() -> Dip { Dip { of: u8::MAX, by: vec![] } } }
impl Dip {
    const UNIT: f32 = 1024.0;
    fn fill(&mut self, g: &Ground, x: usize, z: usize, e: u8) {
        let mut t = [[0.0f32; SIDE + 1]; SIDE + 1];
        for (j, row) in t.iter_mut().enumerate() { for (i, v) in row.iter_mut().enumerate() { *v = Land::face(g, x + i, z + j); } }
        self.of = e;
        self.by.clear();
        for j in 0..=SIDE { for i in 0..=SIDE {
            self.by.push([e as usize + 1, e as usize].map(|e| {
                let q = 1usize << e.min(TOPE);
                let (a, b) = ((i & !(q - 1)).min(SIDE - q), (j & !(q - 1)).min(SIDE - q));
                let (u, v) = ((i - a) as f32 / q as f32, (j - b) as f32 / q as f32);
                ((lerp(lerp(t[b][a], t[b][a + q], u), lerp(t[b + q][a], t[b + q][a + q], u), v) - t[j][i]) * Self::UNIT).round().clamp(-16000.0, 16000.0) as i16
            }));
        } }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct LandStats { pub items: usize, pub quads: usize, pub painted: usize, pub lit: usize, /** Pictures that had to be lit again to match those beside them. */ pub unlike: usize, /** Pictures in view that are not there in the sharpness they should have. */ pub missing: usize, /** Pictures in view that were lit for another moment. */ pub stale: usize, /** The same for the view that comes next. */ pub coming: usize, /** The light has just changed. */ pub turned: bool, /** How far apart the seasons of two pictures in view are, and how far that of all is behind the time, see `Shine::turned`. */ pub odd: f32, pub late: f32, /** Milliseconds: planning, choosing pictures, the net, water. */ pub ms: [f32; 4] }

fn stream(x: f32) -> f32 { x - x.floor() }
/// Puts a used buffer aside. A few dozen are enough for the largest wave.
fn keep(spare: &mut Vec<Vec<u32>>, v: Vec<u32>) { if v.capacity() > 0 && spare.len() < 48 { spare.push(v); } }
/// As much of the light of a moment as is needed to tell how a picture lit in it would look in that of another.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Shine { dir: Vec3, sun: Vec3, sky: Vec3, low: Vec3, fog: Vec3, heat: f32, season: f32 }
impl Shine {
    fn of(e: &Env) -> Shine { Shine { dir: e.sun, sun: e.sun_col, sky: e.sky, low: e.low, fog: e.fog, heat: e.heat, season: e.season } }
    /// Light on ground that faces `n` where `vis` of the sun gets through, as in `bake::light`. In the morning a slope
    /// turned to the sun has many times the light of the plain at its foot.
    #[inline(always)]
    fn on(&self, n: Vec3, vis: f32) -> Vec3 {
        // Bumps catch a little sun even where the slope as a whole just misses it.
        let d = n.dot(self.dir);
        let direct = (d + (d * d + 0.004).sqrt()) * 0.5 * vis;
        self.sun * (direct + self.dir.y * 0.055 * (1.0 - n.y * 0.6)) + self.low + (self.sky - self.low) * (n.y * 0.5 + 0.5)
    }
    /// Light that comes from water of the colour `tone`, as in `bake::light`: it is level, whatever its bed is like, and shows
    /// some of the sky. Counted like the light above, for ground that is grey.
    #[inline(always)]
    fn off_water(&self, tone: Vec3, vis: f32, lamp: Vec3) -> Vec3 {
        (tone * (self.sun * (self.dir.y.max(0.0) * 0.85 * vis) + self.sky * 0.95 + lamp * 0.8) + (self.fog * 1.15 + self.sky * 0.5) * 0.075) / 0.18
    }
    /// How different the light is on open level ground: 0 the same, 0.7 half or twice as much of some colour.
    fn apart(&self, o: &Shine) -> f32 {
        let (a, b) = (self.on(Vec3::Y, 1.0) + 0.01, o.on(Vec3::Y, 1.0) + 0.01);
        let q = a / b;
        q.max(1.0 / q).max_element().ln()
    }
    /// How different the land looks at another time of the year: 1 where snow would lie on one picture and not on the next.
    fn turned(&self, o: &Shine) -> f32 { ((self.heat - o.heat).abs() / 2.0).max(((self.season - o.season + 0.5).rem_euclid(1.0) - 0.5).abs() / 0.07) }
    /// Whether a picture lit in the light `o` may be shown in this one.
    fn suits(&self, o: &Shine) -> bool { self.turned(o) < 1.0 && self.apart(o) < 0.8 }
    /// Whether it may stay as it is even though it stands in for all that is missing.
    fn close(&self, o: &Shine) -> bool { self.turned(o) < 0.5 && self.apart(o) < 0.2 }
}

impl Land {
    pub fn new() -> Land {
        Land { slots: vec![], index: vec![], items: vec![], nodes: vec![], gains: vec![], before: vec![], traces: vec![Trace::default(); TRACES], bright: [[Vec3::ZERO; 6]; TURNS], wanted: vec![], needed: 0, ease: 1.0, finer: 0, most_finer: 0, tardy: vec![], wave: vec![], risen: Instant::now(), pushed: Instant::now(), spare: vec![], frame: 0, born: Instant::now(), clock: 0.0, grown: Instant::now(), rushing: None, eye: (Vec2::ZERO, 0.0), still: false, now: None, shine: Shine::default(), next: None, next_id: 1, past: None, room: None, turned: Instant::now(), stay: 1.0, side: None, astir: vec![], idle: Shade::default(), shifted: false, since: 0, recast: false, alike: 0, asked: false, hasty: false, heaved: false, stirred: false, leap: false, swift: false, reaped: 0, lax: 0.0, press: 0.0, heavy: 0, waves: [0; 3], bounds: vec![], prints: vec![], moved: vec![], rough: vec![], form: vec![], dips: vec![], cover: vec![], over: None, sea: Sea::new(), mist: Vec3::ZERO, haze: [[0.0, -1.0]; 2], high: 0.0, seen: (Vec2::ZERO, 0.0), stats: LandStats::default(), cost: [3.0, 1.2] }
    }
    /// Forgets everything: another world is coming.
    pub fn reset(&mut self) {
        for s in &mut self.slots { (s.full, s.busy, s.lit_id, s.next_id, s.used, s.shown, s.dirty, s.bold, s.ahead, s.wave, s.held, s.part) = (false, false, 0, 0, 0, 0, None, None, None, false, false, None); }
        self.wave.clear();
        // Places of the old world may not exist in the new one.
        (self.index, self.bounds, self.items, self.wanted, self.moved) = (vec![], vec![], vec![], vec![], vec![]);
        (self.now, self.next, self.past, self.room, self.over, self.side) = (None, None, None, None, None, None);
        (self.asked, self.hasty, self.heaved, self.stirred, self.leap, self.shifted, self.recast) = (false, false, false, false, false, false, false);
        self.press = 0.0;
    }
    /// The coarse pictures, which stand in for all others, are not there yet.
    pub fn blank(&self, g: &Ground) -> bool { self.now.is_none() || (0..2).any(|lv| (0..g.map.h.div_ceil(span(lv))).any(|tz| (0..Self::cols(g, lv)).any(|tx| self.ready(g, lv, tx, tz).is_none()))) }
    /// What was drawn last is no longer needed, so every picture may give up its place to a new one.
    pub fn turn(&mut self) { self.frame += 1; }
    fn cols(g: &Ground, lv: usize) -> usize { g.map.w.div_ceil(span(lv)) }

    /// Lays a map over the land; `other` when it shows something else than the one before.
    pub fn veil(&mut self, o: &Overlay, other: bool) {
        if self.over.as_ref().is_some_and(|v| **v == *o) { return; }
        self.over = Some(Arc::new(o.clone()));
        self.asked = true;
        if other { self.recast = true; self.drop_next(); }
    }
    fn free(&mut self, c: Arc<Shades>) { if let Some(c) = Arc::into_inner(c).filter(|c| c.wide.w > 1) { self.room = Some(c); } }
    /// Changes the shadows of now, and those of the next moment if `both`. The two may be the same.
    fn alter(&mut self, both: bool, mut f: impl FnMut(&mut Shades)) {
        let shared = matches!((&self.now, &self.next), (Some(a), Some(b)) if Arc::ptr_eq(&a.light.cast, &b.light.cast));
        if shared { self.next.as_mut().unwrap().light.cast = Arc::default(); }
        if let Some(c) = self.now.as_mut().and_then(|n| Arc::get_mut(&mut n.light.cast)) { f(c); }
        if shared { self.next.as_mut().unwrap().light.cast = self.now.as_ref().unwrap().light.cast.clone(); }
        else if both && let Some(c) = self.next.as_mut().and_then(|n| Arc::get_mut(&mut n.light.cast)) { f(c); }
    }
    /// Gives up the light that is being prepared: something else is wanted by now.
    fn drop_next(&mut self) {
        self.hasty = true;
        if let Some(mut n) = self.next.take() { self.recast |= n.recast; self.free(std::mem::take(&mut n.light.cast)); self.past.get_or_insert(n); }
        for s in &mut self.slots { s.fall_back(); }
    }
    /// Notes which pictures no longer agree with the land.
    pub fn soil(&mut self, g: &mut Ground) {
        let chunks = g.cols() * g.rows();
        if self.index.is_empty() || self.bounds.len() != chunks {
            self.index = (0..LEVELS).map(|lv| vec![NONE; Self::cols(g, lv) * g.map.h.div_ceil(span(lv))]).collect();
            for s in &mut self.slots { (s.full, s.part, s.ahead) = (false, None, None); }
            self.bounds = vec![[0.0; 2]; chunks];
            self.prints = vec![0; chunks];
            self.rough = vec![[0.0; TOPE + 1]; chunks];
            self.form = vec![(0, 1.0); chunks];
            self.dips = vec![Dip::default(); chunks];
            self.cover = vec![0; (g.map.w / 4) * (g.map.h / 4)];
            g.renew();
        }
        // When years go by in seconds no picture is painted for a field alone: what has happened to them, reaping and ploughing
        // too, comes with the next light. All of them change before the first picture gets that light and none afterwards, or a
        // square of ripe grain would stand in a field that has long been ploughed where two pictures meet.
        let laid = self.next.as_ref().filter(|n| n.ready).map_or(0, |n| n.light.id);
        let at_once = self.swift && laid != 0 && self.reaped != laid;
        let over = std::mem::replace(&mut g.whole, self.swift) && !self.swift;
        g.held = true;
        if at_once { self.reaped = laid; }
        if at_once || over || !self.swift && self.grown.elapsed().as_secs_f32() > GROWTH { g.ripen(); self.grown = Instant::now(); }
        let mut jumps = 0;
        for (i, cells, bold, how) in g.fresh() {
            let due = if at_once && how & BOLD != 0 { 0.0 } else { self.born.elapsed().as_secs_f32() + if how & HASTE != 0 { 0.0 } else if how & BOLD != 0 { PATIENCE } else { DRIFT } };
            let (cx, cz) = (i % g.cols() * CHUNK, i / g.cols() * CHUNK);
            let was = self.bounds[i];
            if how & MOVED != 0 && self.measure(g, i, cx, cz) {
                self.dips[i].of = u8::MAX;
                let b = self.bounds[i];
                if was != [0.0; 2] && ((b[0] - was[0]).abs() > 1.0 || (b[1] - was[1]).abs() > 1.0) { jumps += 1; }
                // Shadows laid before the land moved would leave it in the dark.
                self.alter(true, |c| c.mend(g, cx, cz));
                self.moved.push(i as u32);
                if self.side.is_some() { self.astir.push(i as u32); }
                (self.shifted, self.stirred) = (true, true);
            }
            // Smallest box around the changed cells among those inside a frame, and two more cells on every side: what a cell is
            // made of shows a little beyond it, too.
            let inside = |cells: &Cells, x0: i32, z0: i32, x1: i32, z1: i32| -> Option<[f32; 4]> {
                let c = |v: i32| v.clamp(0, CHUNK as i32) as usize;
                let row = ((1u32 << c(x1)) - (1u32 << c(x0)).min(1u32 << c(x1))) as u16;
                let (mut first, mut last, mut all) = (CHUNK, 0, 0u16);
                for (v, bits) in cells.iter().enumerate().take(c(z1)).skip(c(z0)) { let b = bits & row; if b != 0 { first = first.min(v); last = v + 1; all |= b; } }
                (all != 0).then(|| [(cx + all.trailing_zeros() as usize) as f32 - 2.0, (cz + first) as f32 - 2.0, (cx + CHUNK - all.leading_zeros() as usize) as f32 + 2.0, (cz + last) as f32 + 2.0])
            };
            let Some([x0, z0, x1, z1]) = inside(&cells, 0, 0, CHUNK as i32, CHUNK as i32) else { continue };
            let plain = bold != [0; CHUNK];
            for lv in 0..LEVELS {
                let (s, t) = (span(lv), texels(lv));
                let cols = Self::cols(g, lv);
                let lim = |v: f32, n: usize| ((v / s as f32).floor().max(0.0) as usize).min(n - 1);
                for tz in lim(z0, g.map.h.div_ceil(s))..=lim(z1, g.map.h.div_ceil(s)) { for tx in lim(x0, cols)..=lim(x1, cols) {
                    let k = self.index[lv][tz * cols + tx];
                    if k == NONE { continue; }
                    let (ox, oz) = ((tx * s) as f32, (tz * s) as f32);
                    let (px, pz) = ((tx * s) as i32 - cx as i32, (tz * s) as i32 - cz as i32);
                    let part = |cells: &Cells| inside(cells, px - 2, pz - 2, px + s as i32 + 2, pz + s as i32 + 2).map(|[x0, z0, x1, z1]| {
                        let q = |v: f32| (v * t).clamp(0.0, LAND as f32) as usize;
                        [q(x0 - ox), q(z0 - oz), (q(x1 - ox) + 1).min(LAND), (q(z1 - oz) + 1).min(LAND)]
                    });
                    let Some(r) = part(&cells) else { continue };
                    let s = &mut self.slots[k as usize];
                    s.due = if s.dirty.is_some() { s.due.min(due) } else { due };
                    s.dirty = Some(around(s.dirty, r));
                    if plain && let Some(r) = part(&bold) { s.bold = Some(around(s.bold, r)); if at_once && s.next_id == laid { s.next_id = 0; } }
                } }
            }
        }
        if jumps > 1 && self.now.is_some() { self.heaved = true; }
    }
    #[inline(always)]
    fn face(g: &Ground, i: usize, j: usize) -> f32 { let o = j.min(g.fh - 1) * g.fw + i.min(g.fw - 1); g.fine[o] + g.wet[o][1].max(0.0) }
    /// Returns true if the shape has changed.
    fn measure(&mut self, g: &Ground, k: usize, cx: usize, cz: usize) -> bool {
        let mut f = [[0.0f32; SIDE + 1]; SIDE + 1];
        let (mut lo, mut hi) = (1e9f32, -1e9f32);
        for (j, row) in f.iter_mut().enumerate() { for (i, v) in row.iter_mut().enumerate() { *v = Self::face(g, cx * FINE + i, cz * FINE + j); lo = lo.min(*v); hi = hi.max(*v); } }
        self.bounds[k] = [lo, hi];
        let print = f.iter().flatten().fold(1u64, |h, v| (h.rotate_left(7) ^ v.to_bits() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let moved = std::mem::replace(&mut self.prints[k], print) != print;
        for (e, out) in self.rough[k].iter_mut().enumerate() {
            let q = 1usize << e;
            let mut worst = 0.0f32;
            for j in 0..SIDE { for i in 0..SIDE {
                let (a, b) = (i & !(q - 1), j & !(q - 1));
                let (u, v) = ((i - a) as f32 / q as f32, (j - b) as f32 / q as f32);
                let h = lerp(lerp(f[b][a], f[b][a + q], u), lerp(f[b + q][a], f[b + q][a + q], u), v);
                worst = worst.max((h - f[j][i]).abs());
            } }
            *out = worst;
        }
        moved
    }

    // ---- shape of the net --------------------------------------------------------------------------------------
    //
    // The drawn surface depends only on the place and on the nets of the chunks around it, never on how the squares are
    // cut. That is why no gaps open between pictures of different sharpness and nothing jumps when the eye comes closer.

    fn shape(&mut self, g: &Ground, v: &View) {
        let c = g.cols();
        let far = self.seen.1 / 0.35;
        // A square has its price too, however few of its points are drawn anew.
        let least = 21.0 * v.fine.sqrt();
        for (i, f) in self.form.iter_mut().enumerate() {
            let b = self.bounds[i];
            let mid = vec3(((i % c) * CHUNK) as f32 + 8.0, (b[0] + b[1]) * 0.5, ((i / c) * CHUNK) as f32 + 8.0);
            let px = v.scale * v.fine / ((mid - v.eye).dot(v.fwd) - 8.0).max(far * 0.5).max(v.near);
            // Larger squares may depart further from the truth, and very small ones are not worth their cost.
            let off = |e: usize| { let s = (1 << e) as f32 / FINE as f32 * px; let k = least / s; self.rough[i][e] * px / (s * 0.10).clamp(1.2, 2.6).max(2.6 * k * k * k * k) };
            let mut e = 0;
            while e < TOPE && off(e + 1) <= 1.0 { e += 1; }
            *f = (e as u8, if e == TOPE { 1.0 } else { ((off(e + 1) - 1.0) / 0.6).clamp(0.0, 1.0) });
        }
    }
    /// Height of the drawn surface over a corner of the fine net.
    fn lay(&self, g: &Ground, x: usize, z: usize) -> f32 {
        let (cols, rows) = (g.cols(), g.rows());
        let (cx, cz) = (x / SIDE, z / SIDE);
        let mut e = usize::MAX;
        let mut f = 1.0f32;
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            if (dx == 1 && x % SIDE != 0) || (dz == 1 && z % SIDE != 0) || cx < dx || cz < dz || cx - dx >= cols || cz - dz >= rows { continue; }
            let (a, b) = self.form[(cz - dz) * cols + cx - dx];
            // Where nets meet, the coarser one rules.
            if e == usize::MAX || a as usize > e { e = a as usize; f = b; } else if a as usize == e { f = f.min(b); }
        }
        let q = 1usize << e;
        let (x0, z0) = (x & !(q - 1), z & !(q - 1));
        let (u, v) = ((x - x0) as f32 / q as f32, (z - z0) as f32 / q as f32);
        let k = |x: usize, z: usize| Self::knot(g, x, z, e, f);
        match (u > 0.0, v > 0.0) { (false, false) => k(x, z), (true, false) => lerp(k(x0, z), k(x0 + q, z), u), (false, true) => lerp(k(x, z0), k(x, z0 + q), v), _ => lerp(lerp(k(x0, z0), k(x0 + q, z0), u), lerp(k(x0, z0 + q), k(x0 + q, z0 + q), u), v) }
    }
    /// Corner of a net between the place it had in the coarser net and the true one.
    #[inline(always)]
    fn knot(g: &Ground, x: usize, z: usize, e: usize, f: f32) -> f32 {
        let t = Self::face(g, x, z);
        if f >= 1.0 || e >= TOPE { return t; }
        let q = 2usize << e;
        let (x0, z0) = (x & !(q - 1), z & !(q - 1));
        let h = match (x0 != x, z0 != z) {
            (false, false) => return t,
            (true, false) => (Self::face(g, x0, z) + Self::face(g, x0 + q, z)) * 0.5,
            (false, true) => (Self::face(g, x, z0) + Self::face(g, x, z0 + q)) * 0.5,
            _ => (Self::face(g, x0, z0) + Self::face(g, x0 + q, z0) + Self::face(g, x0, z0 + q) + Self::face(g, x0 + q, z0 + q)) * 0.25,
        };
        lerp(h, t, f)
    }
    /// How far the drawn surface lies above the true one, so that things can stand on it.
    #[inline]
    pub fn sag(&self, g: &Ground, x: f32, z: f32) -> f32 {
        let (x, z) = (x * FINE as f32, z * FINE as f32);
        if x < 0.0 || z < 0.0 || x >= (g.fw - 1) as f32 || z >= (g.fh - 1) as f32 { return 0.0; }
        let (ix, iz) = (x as usize, z as usize);
        let c = iz / SIDE * g.cols() + ix / SIDE;
        let ((e, f), d) = (self.form[c], &self.dips[c]);
        if e == 0 && f >= 1.0 || d.of != e { return 0.0; }
        let o = iz % SIDE * (SIDE + 1) + ix % SIDE;
        let at = |o: usize| { let b = d.by[o]; b[0] as f32 + (b[1] - b[0]) as f32 * f };
        lerp(lerp(at(o), at(o + 1), x - ix as f32), lerp(at(o + SIDE + 1), at(o + SIDE + 2), x - ix as f32), z - iz as f32) * (1.0 / Dip::UNIT)
    }
    /// Works out anew what `sag` has to know of the chunks in view.
    fn sink(&mut self, g: &Ground, v: &View, pool: &Pool) {
        let cols = g.cols();
        let form = &self.form;
        let todo: Vec<usize> = (0..form.len()).filter(|&i| {
            let ((e, f), b) = (form[i], self.bounds[i]);
            !(e == 0 && f >= 1.0) && self.dips[i].of != e && v.sees(vec3((i % cols * CHUNK) as f32 + 8.0, (b[0] + b[1]) * 0.5, (i / cols * CHUNK) as f32 + 8.0), 24.0)
        }).collect();
        let dips = Split::new(&mut self.dips);
        pool.run(todo.len(), |_, j| { let i = todo[j]; unsafe { dips.at(i) }.fill(g, i % cols * SIDE, i / cols * SIDE, form[i].0); });
    }

    // ---- choosing pictures -------------------------------------------------------------------------------------

    fn range(&self, g: &Ground, lv: usize, tx: usize, tz: usize) -> [f32; 2] {
        let s = span(lv);
        let c = g.cols();
        let (x0, z0) = (tx * s / CHUNK, tz * s / CHUNK);
        let (x1, z1) = (((tx + 1) * s).div_ceil(CHUNK).min(c), ((tz + 1) * s).div_ceil(CHUNK).min(g.rows()));
        let mut o = [1e9f32, -1e9];
        for z in z0..z1 { for x in x0..x1 { let b = self.bounds[z * c + x]; o[0] = o[0].min(b[0]); o[1] = o[1].max(b[1]); } }
        o
    }
    fn ready(&self, g: &Ground, lv: usize, tx: usize, tz: usize) -> Option<u16> {
        let k = self.index[lv][tz * Self::cols(g, lv) + tx];
        let id = self.now.as_ref()?.light.id;
        if k == NONE { return None; }
        let s = &self.slots[k as usize];
        // Light that is a few seconds old does less harm than a blurred picture; it is renewed as soon as the eye comes back.
        // A picture from the night is of no use by day, though, nor one of winter in summer.
        (s.lit_id != 0 && (s.lit_id == id || (s.lit_id >= self.since && (lv < 2 || s.was.suits(&self.shine))))).then_some(k)
    }
    /// Whether a picture needs the light with this number: those in view always, the coarsest ones only when `all` have to
    /// follow. They stand in for all others and get the light of now at the moment when they are needed, see `catch_up`.
    fn wants(s: &Pic, id: u32, frame: u64, all: bool) -> bool { s.full && s.next_id != id && (s.used + 2 > frame || (s.lv < 2 && all)) }
    fn seen(v: &View, a: Vec3, b: Vec3) -> bool { v.planes.iter().all(|p| p.x * if p.x > 0.0 { b.x } else { a.x } + p.y * if p.y > 0.0 { b.y } else { a.y } + p.z * if p.z > 0.0 { b.z } else { a.z } + p.w > 0.0) }
    fn visit(&mut self, g: &Ground, v: &View, lv: usize, tx: usize, tz: usize, over: Option<(u16, usize)>) {
        let Some((a, b)) = self.sight(g, v, lv, tx, tz) else { return };
        let mid = (a + b) * 0.5;
        let px = Self::near(v, a, b);
        let have = self.ready(g, lv, tx, tz).map(|k| (k, lv)).or(over);
        if texels(lv) < px * v.land * 0.62 * self.ease && lv < LEVELS - 1 {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] { self.visit(g, v, lv + 1, tx * 2 + dx, tz * 2 + dz, have); }
            return;
        }
        self.needed += 1;
        // The eye has moved away, or rushes on and is content with plainer ground: what it has seen up to now is finer than what
        // it should get, and better than any stopgap. It stays until the right picture is there. What is missing comes first.
        if have.is_none_or(|h| h.1 != lv) && self.finer < self.most_finer && self.at_hand(g, v, lv, tx, tz, 2) {
            self.wanted.push((vec2(mid.x, mid.z).distance(self.seen.0) / (self.seen.1 + 1.0) + 2.0, lv, tx, tz, false));
            self.keep_finer(g, v, lv, tx, tz);
            return;
        }
        let id = self.now.as_ref().map_or(0, |m| m.light.id);
        let new = have.is_none_or(|h| h.1 != lv);
        // Light of another hour beside that of this one makes an ugly seam, and it is soon laid: that comes before everything.
        let stale = !new && self.slots[self.index[lv][tz * Self::cols(g, lv) + tx] as usize].lit_id != id;
        let dull = !new && !stale && self.now.as_ref().is_some_and(|m| Self::dull(&m.light, g, lv, tx, tz, self.slots[self.index[lv][tz * Self::cols(g, lv) + tx] as usize].fine));
        if new || stale || dull || { let s = &self.slots[self.index[lv][tz * Self::cols(g, lv) + tx] as usize]; s.dirty.is_some() && s.due <= self.clock } {
            let c = vec2(mid.x, mid.z).distance(self.seen.0) / (self.seen.1 + 1.0);
            self.wanted.push((if stale { URGENT + c.min(4.0) } else if dull { c * 0.1 - 2.5 } else if new { c } else { c + 0.6 }, lv, tx, tz, new));
            // Where there is nothing but the coarsest, one of middling sharpness comes first: it covers sixteen of these.
            if new && have.map_or(0, |h| h.1) + 2 < lv { self.wanted.push((c - 2.0, lv - 2, tx / 4, tz / 4, false)); }
        }
        if let Some(have) = have { self.show(g, v, have, lv, tx, tz, px); }
    }
    /// Whether everything in view of a square is there in finer pictures, up to so many steps down.
    fn at_hand(&self, g: &Ground, v: &View, lv: usize, tx: usize, tz: usize, steps: usize) -> bool {
        lv + 1 < LEVELS && steps > 0 && [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().all(|(dx, dz)| {
            let (lv, tx, tz) = (lv + 1, tx * 2 + dx, tz * 2 + dz);
            self.sight(g, v, lv, tx, tz).is_none() || self.ready(g, lv, tx, tz).is_some() || self.at_hand(g, v, lv, tx, tz, steps - 1)
        })
    }
    /// Shows the finer pictures of a square for which `at_hand` is true.
    fn keep_finer(&mut self, g: &Ground, v: &View, lv: usize, tx: usize, tz: usize) {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (lv, tx, tz) = (lv + 1, tx * 2 + dx, tz * 2 + dz);
            let Some((a, b)) = self.sight(g, v, lv, tx, tz) else { continue };
            match self.ready(g, lv, tx, tz) {
                Some(k) => { self.finer += 1; self.show(g, v, (k, lv), lv, tx, tz, Self::near(v, a, b)); }
                None => self.keep_finer(g, v, lv, tx, tz),
            }
        }
    }
    /// Lowest and highest corner of a square of the map, if any of it can be in view.
    fn sight(&self, g: &Ground, v: &View, lv: usize, tx: usize, tz: usize) -> Option<(Vec3, Vec3)> {
        let s = span(lv) as f32;
        let (x, z) = (tx as f32 * s, tz as f32 * s);
        if x >= g.map.w as f32 || z >= g.map.h as f32 { return None; }
        let [lo, hi] = self.range(g, lv, tx, tz);
        let (a, b) = (vec3(x, lo, z), vec3(x + s, hi, z + s));
        Self::seen(v, a, b).then_some((a, b))
    }
    /// Covers a square of the map with a picture of its own or with part of a coarser one. A cell is `px` points wide.
    #[allow(clippy::too_many_arguments)]
    fn show(&mut self, g: &Ground, v: &View, (slot, shown): (u16, usize), lv: usize, tx: usize, tz: usize, px: f32) {
        (self.slots[slot as usize].used, self.slots[slot as usize].shown) = (self.frame, self.frame);
        if shown < 2 && !self.slots[slot as usize].was.close(&self.shine) { self.tardy.push(slot); }
        // Every chunk has a net of its own; pictures smaller than a chunk take their share of it.
        let c = g.cols();
        let part = span(lv).min(CHUNK);
        let (x0, z0) = (tx * span(lv), tz * span(lv));
        for z in (z0..(z0 + span(lv)).min(g.map.h)).step_by(part) { for x in (x0..(x0 + span(lv)).min(g.map.w)).step_by(part) {
            let k = z / CHUNK * c + x / CHUNK;
            if part < span(lv) { let b = self.bounds[k]; if !Self::seen(v, vec3(x as f32, b[0], z as f32), vec3((x + part) as f32, b[1], (z + part) as f32)) { continue; } }
            let n = (part * FINE >> self.form[k].0).max(if part as f32 * px > 110.0 { 2 } else { 1 }).min(part * FINE);
            self.items.push(Item { slot, x, z, size: part, n, first: 0, old: None, bbox: [0; 4], px: px * v.fine });
        } }
        let bw = g.map.w / 4;
        // Trees large enough to be told apart stand on a coarse picture as well, over the crowns painted there.
        let shown = if px * v.fine * 0.62 * self.ease > texels(2) { shown.max(3) } else { shown };
        for z in z0 / 4..((z0 + span(lv)).div_ceil(4)).min(g.map.h / 4) { for x in x0 / 4..((x0 + span(lv)).div_ceil(4)).min(bw) { self.cover[z * bw + x] = shown as u8; } }
    }

    /// Asks for the pictures that the next view will need, and keeps those that are there already.
    fn foresee(&mut self, g: &Ground, a: &(View, Vec2, f32), haste: f32, lv: usize, tx: usize, tz: usize, room: &mut usize) {
        let (v, at, dist) = a;
        let Some((p, q)) = self.sight(g, v, lv, tx, tz) else { return };
        let px = Self::near(v, p, q);
        if texels(lv) < px * v.land * 0.62 * self.ease && lv < LEVELS - 1 {
            for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] { self.foresee(g, a, haste, lv + 1, tx * 2 + dx, tz * 2 + dz, room); }
            return;
        }
        if *room == 0 { return; }
        *room -= 1;
        let k = self.index[lv][tz * Self::cols(g, lv) + tx];
        let id = self.now.as_ref().map_or(0, |m| m.light.id);
        if k != NONE {
            let frame = self.frame;
            let s = &mut self.slots[k as usize];
            if s.used == frame { return; }
            s.used = frame;
            if s.full && s.lit_id == id && s.part.is_none() && (s.dirty.is_none() || s.due + self.lax > self.clock) { return; }
        }
        self.stats.coming += 1;
        self.wanted.push((haste + (vec2(p.x + q.x, p.z + q.z) * 0.5).distance(*at) / (dist * 0.35 + 1.0), lv, tx, tz, false));
    }
    /// Points for one cell in the middle of a box and its closest corner.
    fn near(v: &View, a: Vec3, b: Vec3) -> f32 {
        let mid = (a + b) * 0.5;
        let deep = |p: Vec3| (p - v.eye).dot(v.fwd);
        let close = [vec3(a.x, mid.y, a.z), vec3(b.x, mid.y, a.z), vec3(a.x, mid.y, b.z), vec3(b.x, mid.y, b.z)].into_iter().map(deep).fold(1e9f32, f32::min).max(v.near);
        v.scale / ((close + deep(mid)) * 0.5).max(v.near)
    }

    /// Everything about the ground that has to be known before things are placed on it.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, g: &Ground, scene: &Scene, env: &Env, view: &View, ahead: Option<&Ahead>, art: &Art, pool: &Pool, focus: Vec2, dist: f32, fog: (f32, f32)) {
        let mut last = Instant::now();
        let mut lap = || { let n = Instant::now(); let d = (n - last).as_secs_f32() * 1000.0; last = n; d };
        self.frame += 1;
        self.clock = self.born.elapsed().as_secs_f32();
        self.swift = env.pace > 0.05;
        self.rushing = if ahead.is_some_and(|a| a.rush) { self.rushing.or(Some(self.clock)) } else { None };
        self.seen = (focus, dist * 0.35);
        self.shape(g, view);
        self.sink(g, view, pool);
        self.items.clear();
        self.wanted.clear();
        let (cols, rows) = (Self::cols(g, 0), g.map.h.div_ceil(span(0)));
        // The coarsest pictures of the whole land always stay. If the view needs more than there is room for beside them, all
        // get a little less sharp; otherwise pictures would drive each other out for ever.
        let room = SLOTS - (0..2).map(|lv| Self::cols(g, lv) * g.map.h.div_ceil(span(lv))).sum::<usize>().min(SLOTS / 2);
        (self.finer, self.most_finer) = (0, (room * 80 / 100).saturating_sub(self.needed));
        self.needed = 0;
        for tz in 0..rows { for tx in 0..cols { self.visit(g, view, 0, tx, tz, None); } }
        // When years go by in seconds, new light has to be laid all the time, and only plainer ground can keep up with it.
        let (most, few) = (room * 90 / 100, room * 62 / 100);
        let least: f32 = if self.swift && self.needed <= most { 0.5 } else { 0.25 };
        if self.needed > if self.swift { SWIFT } else { most } { self.ease = (self.ease * 0.92).max(least.min(self.ease)); } else if self.needed < if self.swift { SWIFT * 5 / 8 } else { few } { self.ease = (self.ease * 1.02).min(1.0); }
        self.gather();
        self.stats = LandStats { items: self.items.len(), missing: self.wanted.iter().filter(|w| w.4).count(), stale: self.wanted.iter().filter(|w| w.0 < URGENT + 5.0).count(), quads: self.items.iter().map(|i| i.n * i.n).sum(), ..Default::default() };
        self.catch_up(g, art, pool);
        self.stats.odd = self.items.iter().map(|i| self.slots[i.slot as usize].was.turned(&self.shine)).fold(0.0, f32::max);
        self.stats.late = self.shine.turned(&Shine::of(env));
        if let Some(a) = ahead {
            let mut room = (room * 95 / 100).saturating_sub(self.needed);
            // Beyond the edge of a view that stands still nobody sees how the fields ripen.
            self.lax = if a.still { STALE } else if self.swift { 1.5 } else { 0.0 };
            // What the way there will show comes before what is seen at its end.
            for (view, haste) in [(a.way, 0.15), (Some((a.view, a.at, a.dist)), 0.5)] { if let Some(v) = &view { for tz in 0..rows { for tx in 0..cols { self.foresee(g, v, haste, 0, tx, tz, &mut room); } } } }
        }
        self.stats.ms[1] = lap();
        self.weave(g, scene, env, view, art, pool, fog);
        self.stats.ms[2] = lap();
        self.water(env, art, pool);
        self.stats.ms[3] = lap();
    }

    /// Gives the light of now to coarse pictures that stand in for others after a long time out of sight. There are few of
    /// them, and a square of winter in the middle of summer would be worse than a frame that comes a little late.
    fn catch_up(&mut self, g: &Ground, art: &Art, pool: &Pool) {
        let mut todo = std::mem::take(&mut self.tardy);
        if let Some(now) = self.now.as_ref().filter(|_| !todo.is_empty()) {
            todo.sort_unstable();
            todo.dedup();
            let slots = Split::new(&mut self.slots);
            pool.run(todo.len(), |_, i| {
                let s = unsafe { slots.at(todo[i] as usize) };
                light(g, art, &s.paint, &now.light, s.lv, s.tx, s.tz, [0, 0, LAND, LAND], &mut s.lit);
                (s.lit_id, s.was, s.wave, s.held) = (now.light.id, self.shine, false, false);
            });
            self.stats.lit += todo.len();
        }
        todo.clear();
        self.tardy = todo;
    }

    /// Chooses what has changed in view. One by one the pictures would show as squares of the old land beside the new, and
    /// while water rises those in the middle would be painted over and over before the outer ones have their turn. So nothing
    /// of a wave is shown until all of it is painted, and what changes meanwhile waits for the next one.
    fn gather(&mut self) {
        if !self.wave.is_empty() { return; }
        // On the way to somewhere else nobody notices that a field is a little riper. New ground is worth more then.
        if !self.heaved && !self.stirred && self.hurries() { return; }
        // Where a new light is on its way, whatever changes slowly comes with it and is laid only once. When years go by in
        // seconds everything changes all the time: seasons would stand still if waves were painted beside them.
        let soon = self.next.is_some() || self.turned.elapsed().as_secs_f32() < 0.8;
        if !self.heaved && (self.swift || soon && !self.stirred && self.stay < 3.0) { return; }
        let (frame, clock) = (self.frame, self.clock);
        // What crosses from one picture to the next comes with both at once, even if the turn of one has not come yet. Until then
        // it would end in a sharp edge between them. Grass that is trodden down a little shows no edge: if it counted, a wave
        // would carry every picture of a busy town with it.
        let (mut first, mut late) = (vec![], vec![]);
        for (k, s) in self.slots.iter().enumerate() {
            if s.dirty.is_none() || !s.full || s.shown != frame { continue; }
            let bold = s.bold.map(|r| (k as u16, s.on_land(r)));
            if s.due <= clock { self.wave.push(k as u16); first.extend(bold); } else { late.extend(bold); }
        }
        if self.wave.is_empty() { return; }
        self.wave.append(&mut joined(first, &late));
        for &k in &self.wave { self.slots[k as usize].wave = true; }
        self.risen = Instant::now();
        self.pushed = self.risen;
        let (jump, stir) = (std::mem::take(&mut self.heaved), std::mem::take(&mut self.stirred));
        // Water should seem to flow, not to step: a wave of any size is meant to be ready in half a second. Whatever else has
        // changed may take a little longer.
        let load = (self.cost[0] + self.cost[1]) * self.wave.len() as f32;
        self.leap = jump;
        self.press = if jump { 60.0 } else if stir { (load / 24.0).clamp(12.0, 34.0) } else { (load / 60.0 - 3.0).clamp(0.0, 14.0) };
    }
    /// Whether a wave is being painted. The land should not change again before it is shown.
    pub fn busy(&self) -> bool { !self.wave.is_empty() }
    /// Whether all of the ground in view is there and shows everything that has happened to it.
    pub fn settled(&self) -> bool { !self.busy() && self.stats.missing == 0 && self.slots.iter().all(|s| s.shown != self.frame || s.dirty.is_none() && s.part.is_none()) }
    /// Shows a wave that is painted. One that does not get on, or that something greater overtakes, is shown as far as it is.
    fn reveal(&mut self, now: bool) {
        let frame = self.frame;
        let open = |s: &Pic| s.wave && !s.held && s.shown + 2 > frame;
        let (since, still) = (self.risen.elapsed().as_secs_f32(), self.pushed.elapsed().as_secs_f32());
        if self.wave.is_empty() || !now && since < 4.0 && still < 0.6 && self.wave.iter().any(|&k| open(&self.slots[k as usize])) { return; }
        self.waves[0] += 1;
        self.waves[1] += self.risen.elapsed().as_millis() as usize;
        self.waves[2] += self.wave.iter().any(|&k| open(&self.slots[k as usize])) as usize;
        self.press = 0.0;
        for k in std::mem::take(&mut self.wave) {
            let s = &mut self.slots[k as usize];
            if s.held { std::mem::swap(&mut s.lit, &mut s.hold); }
            if s.full && let Some(p) = s.part.take() { s.soil(p.rect); }
            (s.wave, s.held) = (false, false);
            keep(&mut self.spare, std::mem::take(&mut s.hold));
        }
    }

    /// Whether some pictures have the next light but not a change of the land that others beside them already show in it. They
    /// get it again. Once is enough for every light: while seconds pass there is always something new.
    fn unlike(&mut self, id: u32) -> bool {
        if self.swift || std::mem::replace(&mut self.alike, id) == id { return false; }
        let (frame, mut first, mut late) = (self.frame, vec![], vec![]);
        for (k, s) in self.slots.iter().enumerate().filter(|(_, s)| s.full && s.next_id == id && s.shown + 2 > frame && s.lv >= 2) {
            if let Some(r) = s.ahead { first.push((k as u16, s.on_land(r))); }
            if let Some(r) = s.bold { late.push((k as u16, s.on_land(r))); }
        }
        let again = joined(first, &late);
        for &k in &again { let s = &mut self.slots[k as usize]; (s.next_id, s.due) = (0, 0.0); }
        self.stats.unlike += again.len();
        !again.is_empty()
    }

    // ---- work in the background --------------------------------------------------------------------------------

    /// Whether the eye is on a way that will soon be over.
    fn hurries(&self) -> bool { self.rushing.is_some_and(|t| self.clock - t < 6.0) }
    /// Whether the eye now sees things which it did not see when these shadows were laid.
    fn left(&self, c: &Shades) -> bool { self.eye.0.distance(c.eye.0) > c.eye.1 * 0.40 + 9.0 || self.eye.1 > c.eye.1 * 1.5 + 6.0 }
    /// Whether the light is worth laying anew. Colours follow the hour on their own; this is about where shadows fall.
    fn due(&self, env: &Env, over: f32) -> bool {
        let Some(now) = &self.now else { return true };
        let (l, since) = (&now.light, self.turned.elapsed().as_secs_f32());
        // The eye has come to another place, and there are trees and houses that nobody had seen.
        if self.still && since > 0.35 && !self.hurries() && self.left(&l.cast) { return true; }
        if self.asked || (l.over - over).abs() > 0.01 { return true; }
        if self.shifted && since > if self.hurries() { 3.0 } else { 0.25 } { return true; }
        let e = &l.env;
        let env = &env.not_before(e);
        let pale = ((e.sun_col - env.sun_col).length() + (e.sky - env.sky).length()) / (e.sun_col.length() + e.sky.length() + 0.1);
        // Shadows may stay a few degrees behind, and leaves a few days, while everything moves anyway.
        let [turned, paled, degrees, days] = if self.hurries() { [0.9903, 0.20, 6.0, 0.10] } else { [0.99994, 0.02, 0.4, 0.02] };
        if e.sun.dot(env.sun) < turned || pale > paled { return since > 0.35; }
        // Time has leapt, or the weather has changed.
        if (e.heat - env.heat).abs() > degrees || ((e.season - env.season + 0.5).rem_euclid(1.0) - 0.5).abs() > days { return since > 0.35; }
        // New houses and trees, lamps that are lit or put out.
        e.time != env.time && since > 3.0
    }

    /// Where sharp shadows are needed for what the eye sees, with room for a moving camera and for shadows from outside.
    /// Nothing for a view so wide that the table of the whole map will do.
    fn stead(g: &Ground, view: &View, focus: Vec2, dist: f32) -> Option<Stead> {
        let half = (dist * 0.62).clamp(14.0, 128.0);
        let c = focus + vec2(view.fwd.x, view.fwd.z) * dist * 0.12;
        let (a, b) = ((c - half).max(Vec2::ZERO).floor(), (c + half).min(vec2(g.map.w as f32, g.map.h as f32)).ceil());
        let core = [(c - half * 0.72).max(a), (c + half * 0.72).min(b)];
        (half < 127.0 && b.x > a.x + 4.0 && b.y > a.y + 4.0).then_some(Stead { at: a, size: b - a, res: (512.0 / half).clamp(4.0, 24.0), core })
    }
    /// Whether the light has sharp shadows for all that has to have them.
    fn serves(l: &Light, s: &Stead) -> bool { l.cast.near.iter().any(|t| t.holds(s.core[0], s.core[1]) && t.res > s.res * 0.7) }
    /// Whether a picture with shadows of `fine` samples to a cell could have sharper ones by now.
    fn dull(l: &Light, g: &Ground, lv: usize, tx: usize, tz: usize, fine: f32) -> bool { lv >= 2 && fine < texels(lv) * 0.7 && l.cast.grain(g, lv, tx, tz) > fine * 1.5 }
    fn moment(&mut self, old: Option<Moment>, g: &Ground, scene: &Scene, env: &Env, stead: Option<&Stead>, over: f32) -> Moment {
        self.next_id += 1;
        self.asked = false;
        self.moved.clear();
        // Large tables of the moments gone by are used again.
        let mut lamps = old.map(|m| m.light.lamps).unwrap_or_default();
        // Years may fly past, but the sun creeps, and with it all shadows: for a while those of now are as good as new ones.
        let same = self.now.as_ref().map(|n| &n.light.cast).filter(|c| self.swift && !self.heaved && !self.leap && self.clock - c.laid < 3.0 && c.wide.sun.dot(env.sun) > 0.998 && !self.left(c)).cloned();
        let ready = same.is_some();
        let cast = same.unwrap_or_else(|| {
            self.shifted = false;
            let size = vec2(g.map.w as f32, g.map.h as f32);
            let mut c = self.room.take().unwrap_or_default();
            (c.laid, c.last, c.eye) = (self.clock, 0, self.eye);
            // Coarse enough to be made at once.
            c.hills.begin(Vec2::ZERO, size, 0.5, env.sun, 0.0);
            c.hills.land(g, 0, c.hills.h);
            while !c.hills.sweep(64, None) {}
            c.wide.begin(Vec2::ZERO, size, 2.0, env.sun, env.bare());
            for t in &mut c.near { t.w = 0; }
            if let Some(s) = stead { c.near[0].begin(s.at, s.size, s.res, env.sun, env.bare()); }
            Arc::new(c)
        });
        let recast = std::mem::take(&mut self.recast) || self.now.as_ref().is_none_or(|n| (n.light.over - over).abs() > 0.01);
        // By day, with nothing on fire, nobody asks for them.
        let dark = env.night > 0.02 || scene.lamps.burn();
        if dark { scene.lamps.steady(&mut lamps); } else { lamps.clear(); }
        Moment { light: Light { id: self.next_id, env: *env, pal: palette(env.season, env.warm), lamps, dark, cast, map: self.over.clone(), over }, ready, recast }
    }
    /// Decides what the workers should do besides drawing. `spare` is processor time in milliseconds, `most` the time after
    /// which work that can be put aside is, and `longest` what a piece that cannot may take.
    #[allow(clippy::too_many_arguments)]
    pub fn plan<'a>(&mut self, g: &'a Ground, scene: &Scene, casters: &'a (dyn Fn(&mut Shade) + Sync), env: &Env, view: &View, art: &'a Art, focus: Vec2, dist: f32, over: f32, spare: f32, most: f32, longest: f32) -> (Shop<'a>, Vec<Desk>) {
        let t0 = Instant::now();
        (self.stats.painted, self.stats.lit, self.stats.turned) = (0, 0, false);
        self.heavy = 0;
        let mut desks = vec![];
        let desk = |slot: usize, job: Job| Desk { slot, lv: 0, tx: 0, tz: 0, job, paint: Paint::default(), lit: vec![], next: vec![], rect: [0, 0, LAND, LAND], rows: [0; 2], fresh: false, both: false, twin: false, table: None, ms: 0.0 };
        if self.next.as_ref().is_some_and(|n| (n.light.over - over).abs() > 0.01) { self.drop_next(); }
        if self.now.as_ref().is_some_and(|n| (n.light.over - over).abs() > 0.01) { self.hasty = true; }
        self.still = focus.distance(self.eye.0) < dist * 0.0015;
        self.eye = (focus, dist);
        let stead = Self::stead(g, view, focus, dist);
        // A new light would have to be laid on everything that flies past. As long as the old one will do, it waits until the
        // eye has arrived.
        let rest = self.hurries() && self.now.is_some() && !self.due(env, over);
        if self.next.is_none() && self.due(env, over) {
            let old = self.past.take();
            // It will be shown when it is ready, and until the next one is: that is the hour and the season it is made for.
            let then = env.later(self.stay * 1.5);
            let then = self.now.as_ref().map_or(then, |n| then.not_before(&n.light.env));
            let m = self.moment(old, g, scene, &then, stead.as_ref(), over);
            self.next = Some(m);
        }
        if self.next.as_ref().is_some_and(|n| n.ready) && !self.moved.is_empty() {
            self.moved.sort_unstable();
            self.moved.dedup();
            // Those shared with the light of now have been mended at once.
            let moved = std::mem::take(&mut self.moved);
            if let Some(c) = Arc::get_mut(&mut self.next.as_mut().unwrap().light.cast) { for i in moved { c.mend(g, i as usize % g.cols() * CHUNK, i as usize / g.cols() * CHUNK); } }
        }
        // The eye has moved on, and sharp shadows follow it, those of now as well as those of the next light.
        if self.now.is_some() && self.side.as_ref().is_some_and(Shade::done) && let Some(mut t) = self.side.take() {
            self.astir.sort_unstable();
            self.astir.dedup();
            for i in self.astir.drain(..) { t.mend(g, i as usize % g.cols() * CHUNK, i as usize / g.cols() * CHUNK, CHUNK); }
            self.alter(false, |c| { c.last = 1 - c.last; std::mem::swap(&mut c.near[c.last], &mut t); });
            self.idle = t;
        }
        if let Some(s) = &stead {
            // Those shared with the light of now get what is laid for that.
            if let Some(n) = self.next.as_mut().filter(|n| n.ready && !rest && !Self::serves(&n.light, s)) && let Some(c) = Arc::get_mut(&mut n.light.cast) {
                c.last = 1 - c.last;
                let e = &n.light.env;
                c.near[c.last].begin(s.at, s.size, s.res, e.sun, e.bare());
                n.ready = false;
            }
            if self.side.is_none() && let Some(n) = self.now.as_ref().filter(|n| !Self::serves(&n.light, s)) {
                let mut t = std::mem::take(&mut self.idle);
                t.begin(s.at, s.size, s.res, n.light.env.sun, n.light.env.bare());
                self.astir.clear();
                self.side = Some(t);
            }
        }
        // When every picture in view has the new light, all change at once.
        let frame = self.frame;
        if let Some((id, all, was)) = self.next.as_ref().filter(|n| n.ready && !rest).map(|n| (n.light.id, n.recast, Shine::of(&n.light.env))) {
            if (self.wave.is_empty() || all) && !self.slots.iter().any(|s| Self::wants(s, id, frame, all)) && !self.unlike(id) {
                self.reveal(true);
                if all { self.since = id; }
                for s in &mut self.slots { if s.next_id == id { std::mem::swap(&mut s.lit, &mut s.next); s.lit_id = id; s.was = was; s.fine = s.next_fine; s.next_id = 0; s.ahead = None; } else { s.fall_back(); } }
                if let Some(t) = self.side.take() { self.idle = t; }
                if let Some(mut o) = std::mem::replace(&mut self.now, self.next.take()) { self.free(std::mem::take(&mut o.light.cast)); self.past = Some(o); }
                self.stay += (self.turned.elapsed().as_secs_f32().min(4.0) - self.stay) * 0.4;
                self.turned = Instant::now();
                self.stats.turned = true;
                if self.now.as_ref().is_some_and(|n| n.light.over == over) && !self.asked { self.hasty = false; }
            }
        }
        self.shine = self.now.as_ref().map_or_else(Shine::default, |n| Shine::of(&n.light.env));
        let (ready, id, all) = self.next.as_ref().map_or((false, 0, false), |n| (n.ready && !rest, n.light.id, n.recast));
        if let Some(next) = self.next.as_ref().filter(|n| !n.ready && !rest && spare > 0.0) { if !next.light.cast.wide.done() { desks.push(desk(0, Job::Wide)); } else if next.light.cast.near.iter().any(|t| t.w > 1 && !t.done()) { desks.push(desk(0, Job::Near)); } }
        if spare > 0.0 && let Some(t) = self.side.take() { desks.push(Desk { table: Some(t), ..desk(0, Job::Side) }); }
        let mut time = spare - if desks.is_empty() { 0.0 } else { 3.0 };
        // Most urgent pictures first; what is already on the screen can wait a little.
        let mut want = self.wanted.clone();
        for lv in 0..2 { for tz in 0..g.map.h.div_ceil(span(lv)) { for tx in 0..Self::cols(g, lv) {
            // Those that stand in for others may be needed at any time, so they must not remember a land of long ago.
            match self.ready(g, lv, tx, tz).map(|k| &self.slots[k as usize]) { None => want.push((-1.0, lv, tx, tz, true)), Some(s) if s.dirty.is_some() && s.shown != self.frame && s.due + STALE < self.clock => want.push((60.0, lv, tx, tz, false)), _ => {} }
        } } }
        // After a jump the changed land comes before everything, and water that flows before most of the rest. Other changes wait
        // for what is missing: they never end, and a corner would stay blurred for good.
        let rush = self.press > 0.0;
        let turn = if self.leap { -3.0 } else if rush { 0.3 } else { 4.0 };
        want.extend(self.wave.iter().map(|&k| &self.slots[k as usize]).filter(|s| s.wave && !s.held).map(|s| (turn, s.lv, s.tx, s.tz, false)));
        // What has been begun is finished first.
        want.extend(self.slots.iter().filter(|s| s.part.is_some() && s.full && !s.wave).map(|s| (-2.5, s.lv, s.tx, s.tz, false)));
        want.sort_by(|a, b| a.0.total_cmp(&b.0));
        let part = |r: Option<[usize; 4]>| r.map_or(0.0, |d| 0.1 + 0.9 * ((d[2] - d[0]) * (d[3] - d[1])) as f32 / (LAND * LAND) as f32);
        let mut must = 12;
        // Changes of the land may not hold up the light: seasons and hours would stand still where much is going on. Under a
        // camera that never rests something new is always missing, too, and at a high speed a blurred corner does less harm
        // than a winter that lasts into the summer.
        let lag = self.shine.turned(&Shine::of(env));
        let late = lag > 0.4 || self.turned.elapsed().as_secs_f32() > 1.2;
        let keep = if ready && self.slots.iter().any(|s| Self::wants(s, id, frame, all)) { time * if lag > 0.8 { 0.85 } else { 0.5 } } else { 0.0 };
        if self.now.is_some() { for (urgency, lv, tx, tz, blur) in want {
            if time <= 0.0 && (urgency > URGENT + 5.0 || must == 0) { break; }
            let i = tz * Self::cols(g, lv) + tx;
            let mut k = self.index[lv][i];
            let first = rush && (self.leap || !late) && k != NONE && self.slots[k as usize].wave;
            if time <= keep && (!blur || late) && urgency > URGENT + 5.0 && !first { continue; }
            must = (must - 1).max(0);
            if k == NONE { let Some(free) = self.take(g, lv, tx, tz) else { break }; k = free; self.index[lv][i] = k; }
            let s = &mut self.slots[k as usize];
            s.used = frame;
            if s.busy { continue; }
            let whole = !s.full || self.now.as_ref().is_some_and(|m| m.light.id != s.lit_id || Self::dull(&m.light, g, lv, tx, tz, s.fine));
            // A picture put aside before the light has changed has to be begun again.
            let now_id = self.now.as_ref().map_or(0, |m| m.light.id);
            if let Some(p) = s.part.take_if(|p| p.id != now_id || s.full && whole) && s.full { s.soil(p.rect); s.hold.clear(); }
            if s.part.is_none() && !whole && (s.dirty.is_none() || s.held || s.shown == frame && !s.wave) { continue; }
            let left = s.part.map(|p| [p.rect[0], p.row, p.rect[2], p.rect[3]]);
            let soiled = if left.is_some() { part(left) } else if s.full { part(s.dirty) } else { 1.0 };
            let cost = self.cost[0] * soiled + self.cost[1] * (if whole && s.full { 1.0 } else { soiled } + if ready && !s.full { soiled } else { 0.0 });
            // Only a picture that is shown until it is ready can be put aside.
            let cost = if whole && s.full { if cost > longest { continue; } cost } else {
                let rows = if s.full { left.or(s.dirty).map_or(1, |r| r[3] - r[1]) } else { left.map_or(LAND, |r| r[3] - r[1]) };
                let strip = cost * (STRIP as f32 / rows.max(1) as f32).min(1.0);
                if strip > longest { continue; }
                cost.min(most.max(strip))
            };
            let mut d = desk(k as usize, Job::Paint);
            (d.lv, d.tx, d.tz) = (lv, tx, tz);
            d.fresh = !s.full;
            if let Some(p) = s.part {
                // Where it was left.
                (d.rect, d.both) = (p.rect, s.full);
                d.rows[0] = p.row;
                d.lit = std::mem::take(if s.full { &mut s.hold } else { &mut s.lit });
                if p.next != 0 && p.next == id && ready { d.next = std::mem::take(&mut s.next); }
            } else {
                // What waits for the next light has to be laid in that of now as well.
                let ahead = s.ahead.take().filter(|_| !whole);
                s.bold = None;
                if !s.full { s.dirty = None; } else if let Some(r) = s.dirty.take() { d.rect = around(ahead, r); } else { d.rect = [0; 4]; }
                d.rows[0] = d.rect[1];
                if whole { d.both = false; } else { d.lit = self.spare.pop().unwrap_or_default(); d.lit.clone_from(&s.lit); d.both = true; }
                // Light for the next moment is only kept in step when it has already been laid. What is new gets both at once, or
                // the change would have to wait for it.
                d.twin = ready && !s.full;
                if s.next_id == id && ready && s.full { d.next.clone_from(&s.next); } else { s.next_id = 0; }
            }
            d.paint = std::mem::take(&mut s.paint);
            s.busy = true;
            time -= cost;
            self.stats.painted += 1;
            desks.push(d);
        } }
        // Of a year that lasts a few seconds, two or three states of the fields are enough.
        let wait = if self.swift { 1.5 } else { 0.0 };
        if ready && self.cost[1] <= longest && (!self.swift || self.reaped == id) {
            // What has to be painted as well comes first: it does not fit in everywhere, and the rest does.
            let clock = self.clock;
            let changed = |s: &Pic| !s.wave && s.dirty.is_some() && s.due + wait <= clock;
            let (first, last): (Vec<usize>, Vec<usize>) = (0..self.slots.len()).filter(|&k| { let s = &self.slots[k]; !s.busy && s.part.is_none() && Self::wants(s, id, frame, all) }).partition(|&k| changed(&self.slots[k]));
            for k in first.into_iter().chain(last) {
                if time <= 0.0 { break; }
                let s = &mut self.slots[k];
                let mut d = desk(k, Job::Relight);
                if changed(s) && let Some(r) = s.dirty {
                    let more = self.cost[0] * part(Some(r));
                    if self.cost[1] + more <= longest { (d.job, d.rect, s.dirty, s.bold) = (Job::Renew, r, None, None); time -= more; }
                    // Without it the picture would not match those beside it. The next frame will make room for it.
                    else if s.bold.is_some() { self.heavy += 1; continue; }
                }
                (d.lv, d.tx, d.tz) = (s.lv, s.tx, s.tz);
                d.paint = std::mem::take(&mut s.paint);
                d.next = std::mem::take(&mut s.next);
                s.busy = true;
                time -= self.cost[1];
                self.stats.lit += 1;
                desks.push(d);
            }
        }
        self.stats.ms[0] = t0.elapsed().as_secs_f32() * 1000.0;
        (Shop { g, art, pal: palette(0.35, 0.0), casters, next: self.next.take() }, desks)
    }
    /// One piece of work, done by any thread.
    /// # Safety
    /// `next` must point to the moment in the shop. Pieces of one plan may run side by side, each at most once.
    pub unsafe fn work(&self, d: &mut Desk, shop: &Shop, next: &Split<Moment_>, most: f32) {
        let t = Instant::now();
        match d.job {
            // The sharp table needs the finished wide one, so they are never worked on at the same time.
            // Tables that are not ready yet belong to the next moment alone.
            Job::Wide => if let Some(c) = Arc::get_mut(unsafe { &mut next.at(0).0.light.cast }) { c.wide.advance(shop.g, shop.casters, None, most) },
            Job::Near => if let Some(c) = Arc::get_mut(unsafe { &mut next.at(0).0.light.cast }) { for t in c.near.iter_mut().filter(|t| t.w > 1) { t.advance(shop.g, shop.casters, Some(&c.wide), most); } },
            Job::Side => { let now = &self.now.as_ref().unwrap().light; d.table.as_mut().unwrap().advance(shop.g, shop.casters, Some(&now.cast.wide), most) }
            Job::Paint => {
                let now = &self.now.as_ref().unwrap().light;
                let painter = Painter { g: shop.g, art: shop.art, pal: &shop.pal };
                let then = (d.twin || !d.next.is_empty()).then(|| unsafe { &next.at(0).0.light });
                let (first, end) = (d.rows[0], d.rect[3]);
                let mut goes = 0.0;
                loop {
                    let row = d.rows[0];
                    let to = if d.fresh || d.both { if end - row < STRIP * 3 / 2 { end } else { row + STRIP } } else { end };
                    let r = [d.rect[0], row, d.rect[2], to];
                    if d.rect[2] > d.rect[0] { painter.paint(d.lv, d.tx, d.tz, r, &mut d.paint); }
                    let all = if d.fresh || d.both { r } else { [0, 0, LAND, LAND] };
                    light(shop.g, shop.art, &d.paint, now, d.lv, d.tx, d.tz, all, &mut d.lit);
                    if let Some(l) = then { light(shop.g, shop.art, &d.paint, l, d.lv, d.tx, d.tz, r, &mut d.next); }
                    d.rows[0] = to;
                    goes += 1.0;
                    if to >= end || t.elapsed().as_secs_f32() * 1000.0 * (goes + 1.0) / goes > most { break; }
                }
                d.rows[1] = d.rows[0] - first;
            }
            Job::Relight | Job::Renew => { let n = unsafe { &next.at(0).0 }; if d.job == Job::Renew { Painter { g: shop.g, art: shop.art, pal: &shop.pal }.paint(d.lv, d.tx, d.tz, d.rect, &mut d.paint); } light(shop.g, shop.art, &d.paint, &n.light, d.lv, d.tx, d.tz, [0, 0, LAND, LAND], &mut d.next); }
        }
        d.ms = t.elapsed().as_secs_f32() * 1000.0;
    }
    /// Takes finished work back.
    pub fn collect(&mut self, g: &Ground, next: Option<Moment_>, desks: Vec<Desk>) {
        self.next = next.map(|n| n.0);
        let id = self.next.as_ref().map_or(0, |n| n.light.id);
        for d in desks {
            match d.job {
                Job::Wide | Job::Near => {}
                Job::Side => self.side = d.table,
                Job::Paint => {
                    let s = &mut self.slots[d.slot];
                    s.paint = d.paint; s.busy = false;
                    if d.rect[2] - d.rect[0] == LAND && d.rows[1] >= STRIP {
                        let all = d.ms * LAND as f32 / d.rows[1] as f32 - self.cost[1] * if d.next.is_empty() { 1.0 } else { 2.0 };
                        self.cost[0] += (all - self.cost[0]).max(-self.cost[0] * 0.5) * 0.1;
                    }
                    if d.rows[0] < d.rect[3] {
                        let next = if d.next.is_empty() { 0 } else { s.next = d.next; id };
                        s.part = Some(Part { rect: d.rect, row: d.rows[0], id: self.now.as_ref().map_or(0, |n| n.light.id), next });
                        if d.both { s.hold = d.lit; } else { s.lit = d.lit; }
                        s.next_id = 0;
                        if s.wave { self.pushed = Instant::now(); }
                        continue;
                    }
                    s.part = None;
                    s.full = true;
                    if d.both && s.wave { s.hold = d.lit; s.held = true; self.pushed = Instant::now(); } else { keep(&mut self.spare, std::mem::replace(&mut s.lit, d.lit)); (s.wave, s.held) = (false, false); }
                    s.lit_id = self.now.as_ref().map_or(0, |n| n.light.id);
                    if let Some(n) = &self.now { s.was = Shine::of(&n.light.env); if !d.both { s.fine = n.light.cast.grain(g, d.lv, d.tx, d.tz); } }
                    if !d.next.is_empty() { s.next = d.next; s.next_id = id; if d.fresh && let Some(n) = &self.next { s.next_fine = n.light.cast.grain(g, d.lv, d.tx, d.tz); } }
                }
                Job::Relight | Job::Renew => {
                    let s = &mut self.slots[d.slot];
                    s.paint = d.paint; s.next = d.next; s.next_id = id; s.busy = false;
                    s.next_fine = self.next.as_ref().map_or(0.0, |n| n.light.cast.grain(g, d.lv, d.tx, d.tz));
                    if d.job == Job::Renew { s.ahead = Some(around(s.ahead, d.rect)); } else { self.cost[1] += (d.ms - self.cost[1]) * 0.1; }
                }
            }
        }
        self.reveal(false);
        if let Some(n) = &mut self.next && !n.ready && n.light.cast.wide.done() && n.light.cast.near.iter().all(|t| t.w < 2 || t.done()) {
            n.ready = true;
            // Pictures that already have the next light, but not its sharp shadows, get it once more.
            for s in &mut self.slots { if s.next_id == id && Self::dull(&n.light, g, s.lv, s.tx, s.tz, s.next_fine) { s.next_id = 0; } }
            if self.now.is_none() { self.now = self.next.take(); }
        }
    }
    /// Finds room for a picture, throwing away the one not used for the longest time. Nothing if all are needed right now.
    fn take(&mut self, g: &Ground, lv: usize, tx: usize, tz: usize) -> Option<u16> {
        let k = if self.slots.len() < SLOTS { self.slots.push(Pic::default()); self.slots.len() - 1 } else { (0..self.slots.len()).filter(|&i| !self.slots[i].busy && self.slots[i].used < self.frame && (self.slots[i].lv > 1 || !self.slots[i].full)).min_by_key(|&i| self.slots[i].used)? };
        let s = &mut self.slots[k];
        if s.full || s.used > 0 { let old = s.tz * Self::cols(g, s.lv) + s.tx; if let Some(e) = self.index[s.lv].get_mut(old) { if *e == k as u16 { *e = NONE; } } }
        (s.lv, s.tx, s.tz, s.full, s.lit_id, s.next_id, s.shown, s.dirty, s.bold, s.ahead, s.wave, s.held, s.part) = (lv, tx, tz, false, 0, 0, 0, None, None, None, false, false, None);
        (s.fine, s.next_fine) = (0.0, 0.0);
        Some(k as u16)
    }

    /// How much of the sun reaches a point.
    pub fn sun(&self, p: Vec3) -> f32 { self.now.as_ref().map_or(1.0, |m| m.light.cast.sun(p)) }
    /// Whether shadows are sharp there. Those of the whole map are wider than what throws them.
    pub fn crisp(&self, p: Vec3) -> bool { let p = vec2(p.x, p.z); self.now.as_ref().is_some_and(|m| m.light.cast.near.iter().any(|t| t.holds(p, p))) }
    /// Colours for which the pictures in use were lit.
    pub fn lit_for(&self) -> Option<&Env> { self.now.as_ref().map(|m| &m.light.env) }

    // ---- the net -----------------------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn weave(&mut self, g: &Ground, scene: &Scene, env: &Env, view: &View, art: &Art, pool: &Pool, fog: (f32, f32)) {
        if self.now.is_none() { self.items.clear(); return; }
        let shine = Shine::of(env);
        // Light that changes by less than a shade of grey does so unseen. Dusk is faster than that, and so is lightning.
        let bright = [Vec3::Y, env.sun, vec3(0.6, 0.8, 0.0), vec3(-0.6, 0.8, 0.0), vec3(0.0, 0.8, 0.6), vec3(0.0, 0.8, -0.6)].map(|n| shine.on(n, 1.0) + 0.01);
        let turn = |f: u64| (f % TURNS as u64) as usize;
        self.bright[turn(self.frame)] = bright;
        let good: [bool; TURNS] = std::array::from_fn(|age| self.frame >= age as u64 && bright.iter().zip(&self.bright[turn(self.frame - age as u64)]).all(|(a, b)| (*a - *b).abs().cmple(*a * 0.01).all()));
        let mut total = 0;
        for it in &mut self.items {
            it.first = total;
            total += (it.n + 1) * (it.n + 1);
            let (place, was) = ([it.x as u16, it.z as u16, it.size as u16, it.n as u16], self.slots[it.slot as usize].was);
            // Places are multiples of a power of two, which a mere remainder would crowd into a few rooms.
            let k = (((it.x + it.z * 1021 + it.size) as u32).wrapping_mul(0x9E37_79B1) >> 20) as usize % TRACES;
            let t = &mut self.traces[k];
            let same = t.frame + 1 == self.frame && t.place == place && t.slot == it.slot && t.was == was;
            it.old = (same && !(k + self.frame as usize).is_multiple_of(TURNS) && good.get((self.frame - t.made) as usize) == Some(&true) && !scene.lamps.flashes(vec2(it.x as f32, it.z as f32), it.size as f32)).then_some(t.first);
            *t = Trace { place, slot: it.slot, was, frame: self.frame, first: it.first as u32, made: if it.old.is_some() { t.made } else { self.frame } };
        }
        std::mem::swap(&mut self.gains, &mut self.before);
        let (mut gains_, before) = (std::mem::take(&mut self.gains), std::mem::take(&mut self.before));
        gains_.resize(total, Gain::default());
        let mut nodes_ = std::mem::take(&mut self.nodes);
        let mut items_ = std::mem::take(&mut self.items);
        nodes_.resize(total, Knot::default());
        let Some(now) = self.now.as_ref().map(|n| &n.light) else { return };
        let lamps_now = env.night > 0.02 || now.dark || scene.lamps.shine();
        let reach = vec2(env.sun.x, env.sun.z) / env.sun.y.max(0.25) * 16.0;
        let cloudy = scene.cloud.len() == 128 * 128 && scene.cloud.iter().any(|c| *c > 3);
        let cloud = |p: Vec2| -> f32 {
            if !cloudy { return 1.0; }
            let q = (p + reach) / vec2(g.map.w as f32, g.map.h as f32) * 128.0 - 0.5;
            let (x, y) = (q.x.clamp(0.0, 126.99), q.y.clamp(0.0, 126.99));
            let o = y as usize * 128 + x as usize;
            let c = &scene.cloud;
            1.0 - 0.62 / 255.0 * lerp(lerp(c[o] as f32, c[o + 1] as f32, x.fract()), lerp(c[o + 128] as f32, c[o + 129] as f32, x.fract()), y.fract())
        };
        // How three colours of light look on the screen.
        let curve = |v: Vec3| -> [f32; 3] {
            let t = (F4::new(v.x, v.y, v.z, 0.0).max(F4::all(0.0)) * F4::all(0.18)).sqrt() * F4::all(TONE as f32 / TONE_TOP);
            let t = t.arr();
            std::array::from_fn(|k| { let i = (t[k] as usize).min(TONE - 1); lerp(art.curve[i], art.curve[i + 1], (t[k] - i as f32).min(1.0)) })
        };
        let light = &scene.lamps.light;
        let [shallow, deep] = [17, 18].map(|i| { let c = now.pal[i]; vec3(c[0], c[1], c[2]) });
        let nodes = Split::new(&mut nodes_);
        let gains = Split::new(&mut gains_);
        let items = Split::new(&mut items_);
        let land = &*self;
        const PART: usize = 8;
        let count = items_.len();
        pool.run(count.div_ceil(PART), |_, p| for i in p * PART..((p + 1) * PART).min(count) {
            let it = unsafe { items.at(i) };
            let n = it.n;
            let step = it.size * FINE / n;
            let shown = &land.slots[it.slot as usize];
            // A picture lit a while ago gets the brightness and the colours of now; only its shadows are old.
            let old = shown.was;
            // As long as the light has hardly changed, sun and shade have changed by the same little bit.
            let steady = old.apart(&shine) < 0.03;
            let tpc = texels(shown.lv) * 65536.0;
            let (px, pz) = ((shown.tx * span(shown.lv)) as f32, (shown.tz * span(shown.lv)) as f32);
            let out = unsafe { nodes.range(it.first, (n + 1) * (n + 1)) };
            let gain = unsafe { gains.range(it.first, (n + 1) * (n + 1)) };
            if let Some(o) = it.old { gain.copy_from_slice(&before[o as usize..][..(n + 1) * (n + 1)]); }
            let mut bb = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
            for j in 0..=n { for i in 0..=n {
                let (fx, fz) = (it.x * FINE + i * step, it.z * FINE + j * step);
                let (x, z) = (fx as f32 / FINE as f32, fz as f32 / FINE as f32);
                let p = vec3(x, land.lay(g, fx, fz), z);
                let light_on = &mut gain[j * (n + 1) + i];
                if it.old.is_none() {
                    let o = fz.min(g.fh - 1) * g.fw + fx.min(g.fw - 1);
                    let (face, wet) = (g.norm[o], g.wet[o]);
                    let (nx, nz) = (face[0] as f32 / 127.5 - 1.0, face[1] as f32 / 127.5 - 1.0);
                    let up = vec3(nx, (1.0 - nx * nx - nz * nz).max(0.0).sqrt(), nz);
                    // What lies in the shade of a hill has only the light of the sky, and no cloud makes it darker.
                    let over = cloud(vec2(x, z));
                    let sunny = if steady && over > 0.99 { 1.0 } else { now.cast.hills.sun(p + Vec3::Y * 0.3).unwrap_or(1.0) };
                    let lamp = |l: &[[f32; 3]]| if l.len() == g.map.len() { Vec3::from_array(lamp_at(l, g.map.w, g.map.h, x, z)) } else { Vec3::ZERO };
                    let (glow, glowed) = if lamps_now { (lamp(light), lamp(&now.lamps)) } else { (Vec3::ZERO, Vec3::ZERO) };
                    let (b, was) = if wet[1] > 0.0 {
                        let degrees = g.mats[1][g.map.cell(vec2(x, z))][2] as f32 * (80.0 / 255.0) - 40.0 + old.heat;
                        let tone = water_tone(wet[1], (wet[2] * wet[2] + wet[3] * wet[3]).sqrt(), shallow, deep, degrees);
                        (shine.off_water(tone, sunny * over, glow), old.off_water(tone, sunny, glowed))
                    } else { (shine.on(up, sunny * over) + glow, old.on(up, sunny) + glowed) };
                    let (b, was) = (curve(b), curve(was));
                    light_on.off = 0.0;
                    for i in 0..3 {
                        // Grey, seen through the film: how bright it is in the picture and how bright it should be.
                        let v0 = was[i].max(0.004);
                        let v1 = b[i].min(v0 * 7.0);
                        let (p, q) = (v0 * (1.0 - v1), v1 * (1.0 - v0));
                        light_on.by[2 - i] = v1 / v0;
                        light_on.pale[2 - i] = (p * 0.9 + q * 0.1) / (p * 0.1 + q * 0.9);
                        light_on.off = light_on.off.max((v1 / v0 - 1.0).abs());
                    }
                }
                let c = view.vp * p.extend(1.0);
                let o = &mut out[j * (n + 1) + i];
                if c.w < view.near { *o = Knot { y: f32::NAN, ..Knot::default() }; bb = [i32::MIN / 2, i32::MIN / 2, i32::MAX / 2, i32::MAX / 2]; continue; }
                let w = 1.0 / c.w;
                let (sx, sy) = ((c.x * w * 0.5 + 0.5) * view.size.x, (0.5 - c.y * w * 0.5) * view.size.y);
                bb = [bb[0].min(sx as i32 - 1), bb[1].min(sy as i32 - 1), bb[2].max(sx as i32 + 1), bb[3].max(sy as i32 + 1)];
                let m = ((1.0 - fade(c.w * fog.0 * 0.0011)) + fog.1 * fade(p.y.max(0.0) * 0.55)).clamp(0.0, 0.85);
                let dim = corner(sx / view.size.x, sy / view.size.y) * GAIN;
                let all = dim * (1.0 - m);
                let (b, c) = (light_on.by, light_on.pale);
                *o = Knot { a: [sx, w, (x - px) * tpc, (z - pz) * tpc], b: [b[0] * all, b[1] * all, b[2] * all, m * dim], c: [c[0] * all, c[1] * all, c[2] * all, all], y: sy, off: light_on.off };
            } }
            it.bbox = bb;
        });
        self.nodes = nodes_;
        self.items = items_;
        (self.gains, self.before) = (gains_, before);
        self.high = view.eye.y;
        // Ripples come out slowly between 3 and 9 pixels per cell, foam between 2.5 and 6.
        self.haze = [[LEAST, 9.0], [2.5, 6.0]].map(|[from, to]| [view.scale * view.fine / (to - from), from / (to - from)]);
        self.mist = Vec3::from_array(art.show(env.fog).map(|v| v as f32));
    }
    fn water(&mut self, env: &Env, art: &Art, pool: &Pool) {
        let Some(was) = self.now.as_ref().map(|n| n.light.env) else { return };
        let t = env.time;
        // Trains of ripples in three sizes go different ways. Added up once, looked up for every pixel.
        let spark = (env.sun_col.x * 5.0).min(14.0) as i16;
        let ways = [vec2(-2.8, -4.0), vec2(2.5, -1.3), vec2(-4.1, 3.1)];
        let [whole, half, small] = &mut self.sea.ripple;
        let (whole, half, small) = (Split::new(whole), Split::new(half), Split::new(small));
        pool.run(RIPPLE / 32, |_, k| {
            let mut sums = [[0i16; RIPPLE]; 2];
            for y in k * 32..(k + 1) * 32 {
                let sum = &mut sums[y & 1];
                *sum = [0; RIPPLE];
                for ((&n, src), way) in CHOP.iter().zip(&art.chop).zip(ways) {
                    // Place in 1/16 of a texel. Every row stands there twice, so nothing has to turn round at its end.
                    let at = |v: f32| ((v * t).rem_euclid(n as f32) * 16.0) as usize % (n * 16);
                    let (sx, sy) = (at(way.x), at(way.y));
                    let row = |j: usize| &src[(j & (n - 1)) * 2 * n + (sx >> 4)..][..n + 1];
                    let (a, b, fx, fy) = (row(y + (sy >> 4)), row(y + (sy >> 4) + 1), (sx & 15) as i16, (sy & 15) as i16);
                    let mut line = [0i16; RIPPLE + 1];
                    for ((o, a), b) in line.iter_mut().zip(a).zip(b) { *o = *a as i16 * (16 - fy) + *b as i16 * fy; }
                    for part in sum.chunks_exact_mut(n) { for (o, w) in part.iter_mut().zip(line.windows(2)) { *o += (w[0] * (16 - fx) + w[1] * fx) >> 8; } }
                }
                // Steep crests throw back the sun.
                for v in sum.iter_mut() { *v = (*v + ((*v - 44).max(0) * spark >> 3)).clamp(-127, 127); }
                for (o, v) in unsafe { whole.range(y * RIPPLE, RIPPLE) }.iter_mut().zip(&*sum) { *o = *v as i8; }
                // Smaller and smaller ones, made of four points each.
                if y & 1 == 1 {
                    let to = unsafe { half.range(y / 2 * (RIPPLE / 2), RIPPLE / 2) };
                    let [a, b] = &sums;
                    for ((o, a), b) in to.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) { *o = ((a[0] + a[1] + b[0] + b[1] + 2) >> 2) as i8; }
                }
                if y & 3 == 3 {
                    let to = unsafe { small.range(y / 4 * (RIPPLE / 4), RIPPLE / 4) };
                    let (a, b) = unsafe { half.range((y / 2 - 1) * (RIPPLE / 2), RIPPLE) }.split_at(RIPPLE / 2);
                    for ((o, a), b) in to.iter_mut().zip(a.chunks_exact(2)).zip(b.chunks_exact(2)) { *o = ((a[0] as i16 + a[1] as i16 + b[0] as i16 + b[1] as i16 + 2) >> 2) as i8; }
                }
            }
        });
        if self.sea.sway != art.sway { (self.sea.lace, self.sea.sway) = (art.lace.clone(), art.sway.clone()); }
        // Lines of foam roll towards the shore.
        self.sea.roll = (stream(t * 0.085) * 256.0) as i32;
        self.sea.drift = [(stream(t * 0.012) * (LACE * 256) as f32) as i32, (stream(t * 0.010) * (LACE * 256) as f32) as i32];
        let windy = (0.55 + env.wind.length() * 6.0).min(1.2);
        for c in 0..128 {
            let d = c as f32 / 50.0;
            // Rivers are smoother than the open water.
            let power = if c > DEEPEST { 32.0 } else { (0.35 + 0.65 * smooth(0.1, 1.6, d)) * windy * 52.0 * smooth(-0.02, 0.10, d) };
            self.sea.code[255 - c] = power as u32 | if d < 1.45 { (c as u32 + 1) << 16 } else { 0 };
        }
        let foam = art.show(palette(env.season, 0.0)[19].map(|v| v).into_iter().take(3).collect::<Vec<_>>().try_into().map(|c: [f32; 3]| Vec3::from_array(c) * (was.sun_col * was.sun.y.max(0.15) * 0.80 + was.sky)).unwrap());
        self.sea.white = [foam[2] as i16, foam[1] as i16, foam[0] as i16];
        let sky = art.show(was.fog * 1.15 + was.sky * 0.5);
        self.sea.sky = [sky[2] as i16, sky[1] as i16, sky[0] as i16];
    }

    /// Paints the part of the land that falls into one tile of the screen.
    pub fn draw(&self, t: &mut Tile) {
        let clip = [t.x, t.y, t.x + t.w, t.y + t.h];
        for it in &self.items {
            let b = it.bbox;
            if b[0] >= clip[2] || b[1] >= clip[3] || b[2] <= clip[0] || b[3] <= clip[1] { continue; }
            let s = &self.slots[it.slot as usize];
            let n = it.n;
            // Ripples shrink to nothing for an eye above the clouds.
            let wave = (it.px > LEAST).then(|| Wave::new([(s.tx * span(s.lv)) as f32, (s.tz * span(s.lv)) as f32], texels(s.lv), (it.px < 15.0) as usize + (it.px < 7.5) as usize));
            let f = Turf { tex: &s.lit, mist: [self.mist.z as i16, self.mist.y as i16, self.mist.x as i16], wave, far: self.haze[0], shore: self.haze[1], high: self.high, sea: &self.sea };
            for j in 0..n { for i in 0..n {
                let o = it.first + j * (n + 1) + i;
                let k = [&self.nodes[o], &self.nodes[o + 1], &self.nodes[o + n + 2], &self.nodes[o + n + 1]];
                let (ax, bx) = (k[0].a[0].min(k[1].a[0]).min(k[2].a[0]).min(k[3].a[0]), k[0].a[0].max(k[1].a[0]).max(k[2].a[0]).max(k[3].a[0]));
                let (ay, by) = (k[0].y.min(k[1].y).min(k[2].y).min(k[3].y), k[0].y.max(k[1].y).max(k[2].y).max(k[3].y));
                if bx < clip[0] as f32 || by < clip[1] as f32 || ax > clip[2] as f32 || ay > clip[3] as f32 { continue; }
                if k.iter().any(|n| n.y.is_nan()) { continue; }
                ground(t, k, &f);
            } }
        }
    }
}
/// The moment under preparation, handed to the workers.
pub struct Moment_(Moment);
impl Shop<'_> { pub fn moment(&mut self) -> Vec<Moment_> { self.next.take().map(Moment_).into_iter().collect() } }
impl Default for Land { fn default() -> Self { Self::new() } }
impl Land {
    /// Memory in use by pictures of the ground and by tables of shadows, in bytes.
    pub fn weight(&self) -> [usize; 2] {
        let light = |v: &Vec<u32>| v.capacity() * 4;
        let ground = self.slots.iter().map(|s| s.paint.weight() + light(&s.lit) + light(&s.next) + light(&s.hold)).sum::<usize>() + self.spare.iter().map(light).sum::<usize>();
        let shared = matches!((&self.now, &self.next), (Some(a), Some(b)) if Arc::ptr_eq(&a.light.cast, &b.light.cast));
        let tables = [self.now.as_ref(), self.next.as_ref().filter(|_| !shared)].into_iter().flatten().map(|m| m.light.cast.weight()).sum::<usize>() + self.room.as_ref().map_or(0, Shades::weight) + self.side.as_ref().map_or(0, Shade::weight) + self.idle.weight();
        [ground, tables]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::cam::Camera;
    use crate::gfx::scene::Library;
    use crate::gfx::soft::Soft;
    /// A large world opened while the last one filled all the room there is for pictures of the ground is drawn like any other.
    #[test]
    fn another_world_finds_room_for_its_ground() {
        let lib = Library::default();
        let mut soft = Soft::new(&lib, 3);
        let scene = Scene::default();
        let env = Env::new(0.0, 0.5, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
        let size = (1920u32, 1080u32);
        let mut frame = vec![0u32; (size.0 * size.1) as usize];
        let mut show = |soft: &mut Soft, side: usize| {
            let mut g = Ground::new(side, side);
            soft.reset();
            soft.sync(&mut g, None);
            let mid = Vec2::splat(side as f32 * 0.5);
            let eye = |at: Vec2, dist: f32| { let mut c = Camera::new(Vec2::splat(side as f32)); (c.at, c.dist) = (at, dist); c.settle(&g, 10.0); c.view(vec2(size.0 as f32, size.1 as f32)) };
            // The next view lies elsewhere, so that its pictures are needed beside those of this one.
            let ahead = Ahead { view: eye(mid * 1.5, 60.0), at: mid * 1.5, dist: 60.0, way: None, soon: false, still: false, rush: false };
            // In a test, drawing fails when the coarse pictures of the ground cannot all be painted.
            for _ in 0..3 { soft.draw(&mut frame, size, &g, &scene, &lib, &env, &eye(mid * 0.5, 60.0), None, Some(&ahead), 1.0, 0.0, 0.0); }
        };
        show(&mut soft, 384);
        let taken = soft.land.slots.iter().filter(|s| s.used >= soft.land.frame).count();
        assert!(taken + 125 > SLOTS, "only {taken} pictures of the old world in use, which proves nothing");
        for side in [640, 256, 640] { show(&mut soft, side); }
    }
    /// Pictures of the ground painted in many short goes look like those painted at once, and nobody sees them half done.
    #[test]
    fn a_picture_put_aside_is_finished_later() {
        let (art, scene, pool) = (Art::new(), Scene::default(), Pool::new(2));
        let env = Env::new(0.0, 0.4, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
        let nothing = |_: &mut Shade| {};
        let run = |most: f32| {
            let mut g = Ground::new(96, 96);
            let shape = |g: &mut Ground, sea: f32| for j in 0..g.fh { for i in 0..g.fw { let (x, y) = (i as f32 * 0.21, j as f32 * 0.17); let o = j * g.fw + i; g.fine[o] = (x.sin() + (y * 1.3).cos()) * 2.0; g.wet[o] = [sea, sea - g.fine[o], 0.0, 0.0]; } };
            shape(&mut g, -1.2);
            let mut land = Land::new();
            let mut cam = Camera::new(vec2(96.0, 96.0));
            (cam.at, cam.dist) = (vec2(48.0, 48.0), 40.0);
            cam.settle(&g, 10.0);
            let v = cam.view(vec2(1280.0, 720.0));
            // One round of work. Tells how many pictures were put aside, and whether there was anything to do.
            let round = |land: &mut Land, g: &mut Ground| -> (usize, bool) {
                land.soil(g);
                land.prepare(g, &scene, &env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
                let (mut shop, mut desks) = land.plan(g, &scene, &nothing, &env, &v, &art, cam.at, cam.dist, 0.0, 1e6, most, 1e6);
                let mut next = shop.moment();
                { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, most) } } }
                drop(shop);
                let aside = desks.iter().filter(|d| d.job == Job::Paint && d.rows[0] < d.rect[3]).count();
                let idle = desks.is_empty();
                land.collect(g, next.pop(), desks);
                (aside, idle)
            };
            let look = |land: &Land| -> Vec<((usize, usize, usize), u64)> {
                let mut all: Vec<_> = land.slots.iter().filter(|s| s.full && s.shown == land.frame).map(|s| { let mut f = mundarium_sim::util::Fnv::default(); for c in &s.lit { f.bytes(&c.to_le_bytes()); } ((s.lv, s.tx, s.tz), f.0) }).collect();
                all.sort_unstable();
                all
            };
            // How much is done in a round depends on how busy the machine is.
            let (mut aside, mut rest) = (0, 0);
            for _ in 0..20_000 { let (a, idle) = round(&mut land, &mut g); aside += a; rest = if idle { rest + 1 } else { 0 }; if rest > 3 { break; } }
            assert!(rest > 3, "there is no end of work");
            let before = look(&land);
            assert!(before.len() > 10 && before.iter().all(|b| b.0.0 >= 2), "nothing sharp to be seen: {}", before.len());
            // The sea rises. Until all that is in view is ready, everything stays as it was.
            shape(&mut g, 0.0);
            g.renew();
            let (mut waited, mut after) = (0, vec![]);
            rest = 0;
            while rest < 4 {
                let (a, idle) = round(&mut land, &mut g);
                (aside, rest) = (aside + a, if idle { rest + 1 } else { 0 });
                after = look(&land);
                // Higher land may come into view at the edges.
                let same: Vec<bool> = before.iter().filter_map(|b| after.iter().find(|a| a.0 == b.0).map(|a| a.1 == b.1)).collect();
                assert!(same.len() * 10 > before.len() * 9, "other pictures are shown");
                if same.iter().all(|s| *s) { waited += 1; } else { assert!(same.iter().all(|s| !*s), "old land beside the new"); }
            }
            (before, after, aside, waited)
        };
        let (a, b) = (run(1e6), run(0.02));
        assert!(a.2 == 0 && b.2 > 100 && b.3 > a.3, "put aside {} and {}, waited {} and {}", a.2, b.2, a.3, b.3);
        assert!(a.0 == b.0, "pictures differ before the flood");
        assert!(a.1 == b.1, "pictures differ after the flood");
    }
    /// Something that lies across the border of two pictures is seen in both or in none, whether it comes in a wave or with a new
    /// light, and no matter when the turn of either picture comes.
    #[test]
    fn what_crosses_a_border_is_seen_on_both_sides() {
        let box_ = |x: f32, z: f32| [x, z, x + 2.0, z + 2.0];
        let late = [(1, box_(2.0, 0.0)), (2, box_(4.0, 1.0)), (3, box_(9.0, 0.0)), (4, box_(0.0, 5.0))];
        assert_eq!(joined(vec![(0, box_(0.0, 0.0))], &late), [1, 2], "from one to the next");
        assert!(joined(vec![(3, box_(9.0, 0.0))], &late).is_empty(), "a picture does not wait for itself");

        let (art, scene, pool) = (Art::new(), Scene::default(), Pool::new(2));
        let env = Env::new(0.0, 0.45, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
        // The third time the change is one that nobody would notice: then a picture does not wait for the one beside it.
        for (with_light, how) in [(false, BOLD), (true, HASTE), (false, 0)] {
            let mut g = Ground::new(96, 96);
            // Dry land.
            for w in &mut g.wet { *w = [-3.0, -3.0, 0.0, 0.0]; }
            let mut cam = Camera::new(vec2(96.0, 96.0));
            (cam.at, cam.dist) = (vec2(48.0, 48.0), 40.0);
            cam.settle(&g, 10.0);
            let v = cam.view(vec2(1280.0, 720.0));
            let mut land = Land::new();
            let round = |land: &mut Land, g: &mut Ground, spare: f32| -> bool {
                land.soil(g);
                land.prepare(g, &scene, &env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
                let (mut shop, mut desks) = land.plan(g, &scene, &|_: &mut Shade| {}, &env, &v, &art, cam.at, cam.dist, 0.0, spare, 1e6, 1e6);
                let mut next = shop.moment();
                { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, 1e6) } } }
                drop(shop);
                let idle = desks.is_empty() && next.is_empty();
                land.collect(g, next.pop(), desks);
                idle
            };
            let mut rest = 0;
            for _ in 0..20_000 { rest = if round(&mut land, &mut g, 1e6) { rest + 1 } else { 0 }; if rest > 3 { break; } }
            assert!(rest > 3, "there is no end of work");
            // Two pictures side by side in the middle of the view.
            let at = |land: &Land, x: usize, z: usize| (0..LEVELS).rev().find_map(|lv| { let k = land.index[lv][z / span(lv) * Land::cols(&g, lv) + x / span(lv)]; (k != NONE && land.slots[k as usize].full && land.slots[k as usize].shown == land.frame).then_some(k as usize) });
            let (a, b, x) = (40..56).find_map(|x| { let (a, b) = (at(&land, x, 48)?, at(&land, x + 1, 48)?); (a != b && land.slots[a].lv == land.slots[b].lv && land.slots[a].lv < 7).then_some((a, b, x)) }).expect("no two pictures side by side");
            let print = |land: &Land, k: usize| { let mut f = mundarium_sim::util::Fnv::default(); for c in &land.slots[k].lit { f.bytes(&c.to_le_bytes()); } f.0 };
            let before = [print(&land, a), print(&land, b)];
            let rock = |g: &mut Ground, x: usize, how: u8| { let c = 48 * 96 + x; g.mats[0][c] = [0, 0, 0, 255]; g.touch(48 / CHUNK * g.cols() + x / CHUNK, cell(x % CHUNK, 48 % CHUNK), how); };
            let (mut seen, mut apart) = (0, 0);
            let mut look = |land: &Land| {
                let new = [print(land, a) != before[0], print(land, b) != before[1]];
                assert!(how == 0 || new[0] == new[1], "a sharp edge between two pictures, light: {with_light}");
                seen += new[0] as usize;
                apart += (new[0] != new[1]) as usize;
            };
            if with_light {
                // Nothing flows, so what changes waits for the light.
                (land.asked, land.stirred, land.heaved) = (true, false, false);
                // As soon as one of them has the next light and the other has not, the land changes on the border.
                let half = (0..20_000).any(|_| { round(&mut land, &mut g, 1.0); look(&land); (land.slots[a].next_id != 0) != (land.slots[b].next_id != 0) });
                assert!(half, "both pictures were lit at the same time, which proves nothing");
                rock(&mut g, x, how);
                rock(&mut g, x + 1, how);
                for _ in 0..200 { round(&mut land, &mut g, 1.0); look(&land); }
            } else {
                // The first one changes somewhere else before both change on their border: its turn comes earlier.
                rock(&mut g, x + 1 - span(land.slots[a].lv).min(4), how);
                let (wait, end) = if how == 0 { (DRIFT * 0.06, DRIFT * 1.2) } else { (PATIENCE * 0.6, PATIENCE * 2.2) };
                let t = Instant::now();
                let mut both = false;
                while t.elapsed().as_secs_f32() < end {
                    if !both && t.elapsed().as_secs_f32() > wait { rock(&mut g, x, how); rock(&mut g, x + 1, how); both = true; }
                    round(&mut land, &mut g, 1e6);
                    look(&land);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            assert!(seen > 0, "the change was never seen, light: {with_light}");
            assert!((apart > 0) == (how == 0), "a drift took the picture beside it along");
        }
    }
    /// While years go by in seconds, changes of the land come with the next light and not in waves of their own. None may get lost
    /// on the way, not even when a light that has been prepared is given up. In the end the land looks as if painted at once.
    #[test]
    fn nothing_that_comes_with_the_light_is_lost() {
        let (art, scene, pool) = (Art::new(), Scene::default(), Pool::new(2));
        let mut g = Ground::new(96, 96);
        for j in 0..g.fh { for i in 0..g.fw { let (x, y) = (i as f32 * 0.21, j as f32 * 0.17); let o = j * g.fw + i; g.fine[o] = (x.sin() + (y * 1.3).cos()) * 2.0; g.wet[o] = [-3.0, -3.0 - g.fine[o], 0.0, 0.0]; } }
        let mut cam = Camera::new(vec2(96.0, 96.0));
        (cam.at, cam.dist) = (vec2(48.0, 48.0), 60.0);
        cam.settle(&g, 10.0);
        let v = cam.view(vec2(1280.0, 720.0));
        let round = |land: &mut Land, g: &mut Ground, env: &Env, spare: f32| -> bool {
            land.soil(g);
            land.prepare(g, &scene, env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
            let (mut shop, mut desks) = land.plan(g, &scene, &|_: &mut Shade| {}, env, &v, &art, cam.at, cam.dist, 0.0, spare, 1.0, 1e6);
            let mut next = shop.moment();
            { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, 1.0) } } }
            drop(shop);
            let idle = desks.is_empty() && next.is_empty();
            land.collect(g, next.pop(), desks);
            idle
        };
        let air = |season: f32, pace: f32| Env { pace, ..Env::new(0.0, 0.45, season, 9.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0) };
        let settle = |land: &mut Land, g: &mut Ground, env: &Env| {
            // The land gets back its sharpness step by step.
            for _ in 0..60 { round(land, g, env, 1e6); }
            let (from, mut rest) = (Instant::now(), 0);
            while rest < 6 && from.elapsed().as_secs_f32() < 30.0 { rest = if round(land, g, env, 1e6) { rest + 1 } else { 0 }; if rest > 0 { std::thread::sleep(std::time::Duration::from_millis(120)); } }
            assert!(rest >= 6, "there is no end of work");
        };
        let mut land = Land::new();
        settle(&mut land, &mut g, &air(0.3, 0.0));
        let before = land.waves[0];
        let (from, mut turns, mut k) = (Instant::now(), 0, 7u32);
        // Everything stops at a moment when some changes are painted and wait for a light that will not come any more.
        loop {
            let t = from.elapsed().as_secs_f32();
            let waiting = land.slots.iter().filter(|s| s.ahead.is_some() && s.shown == land.frame).count();
            if t > 5.0 && turns > 3 && waiting > 3 { break; }
            assert!(t < 60.0, "the light does not go on");
            let mut roll = || { k = k.wrapping_mul(0x9E37_79B1).rotate_left(9) ^ 0x51; k };
            // What changes is told at once, or the land could not know of it.
            if roll() % 5 == 0 {
                for _ in 0..150 { let k = roll(); let c = k as usize % (96 * 96); g.mats[0][c] = k.to_be_bytes(); g.mats[1][c] = k.rotate_left(13).to_be_bytes(); }
                g.renew();
            }
            round(&mut land, &mut g, &air((0.3 + t * 0.167).fract(), 0.167), 14.0);
            turns += land.stats.turned as usize;
            // Now and then somebody lays a map over the land.
            if k % 211 == 0 { land.drop_next(); }
        }
        assert_eq!(land.waves[0], before, "waves were painted beside it");
        land.drop_next();
        let (end, mut new) = (Env { pace: 0.0, ..*land.lit_for().unwrap() }, Land::new());
        settle(&mut land, &mut g, &end);
        settle(&mut new, &mut g, &end);
        let mut same = 0;
        for a in land.slots.iter().filter(|s| s.full && s.shown == land.frame) {
            let b = new.slots.iter().find(|b| b.full && (b.lv, b.tx, b.tz) == (a.lv, a.tx, a.tz)).expect("another choice of pictures");
            // Both have the same light, but its shadows may have been laid for the sun as it stood a moment before. So the paint is
            // compared with that of the new land, and what is seen with the same paint in the light that has remained.
            let other = |x: &Vec<[u8; 4]>, y: &Vec<[u8; 4]>| x.iter().zip(y).filter(|(x, y)| x != y).count();
            let unpainted = other(&a.paint.a, &b.paint.a) + other(&a.paint.b, &b.paint.b) + other(&a.paint.c, &b.paint.c);
            let mut lit = vec![];
            light(&g, &art, &a.paint, &land.now.as_ref().unwrap().light, a.lv, a.tx, a.tz, [0, 0, LAND, LAND], &mut lit);
            let unlit = lit.iter().zip(&a.lit).filter(|(x, y)| x != y).count();
            assert!(unpainted == 0 && unlit == 0, "level {} at {}, {}: {unpainted} points were not painted, {unlit} not lit", a.lv, a.tx, a.tz);
            same += 1;
        }
        assert!(same > 10, "nothing to be seen: {same}");
    }
    /// While years go by in seconds, grain grows, is reaped and ploughed in all pictures with the same light, however much there is
    /// to do and whenever the turn of a picture comes: no square of ripe grain is left standing in a ploughed field.
    #[test]
    fn a_field_is_reaped_in_all_pictures_at_once() {
        use mundarium_sim::{map::{DIRTY_GROUND, MapCfg}, world::{World, WorldCfg}};
        let (art, scene, pool) = (Art::new(), Scene::default(), Pool::new(2));
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 4, size: 128, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        for c in 0..w.map.len() { (w.map.height[c], w.map.water[c], w.map.tree[c]) = (4.0, mundarium_sim::map::NO_WATER, 0); w.map.mark(c, 0xff); }
        let field: Vec<usize> = (56..72).flat_map(|y| (54..74).map(move |x| y * 128 + x)).collect();
        for &c in &field { (w.map.crop[c], w.map.grass[c]) = (1, 0); }
        let mut out = mundarium_sim::view::Frame::default();
        let mut g = Ground::new(128, 128);
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        g.update(&out.chunks);
        let mut cam = Camera::new(vec2(128.0, 128.0));
        (cam.at, cam.dist) = (vec2(64.0, 64.0), 26.0);
        cam.settle(&g, 10.0);
        let v = cam.view(vec2(1280.0, 720.0));
        let mut round = |land: &mut Land, w: &mut World, g: &mut Ground, env: &Env, grain: u8, spare: f32, longest: f32| {
            if w.map.crop[field[0]] != grain {
                for &c in &field { w.map.crop[c] = grain; w.map.mark(c, DIRTY_GROUND); }
                out.chunks.clear();
                w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
                g.update(&out.chunks);
            }
            land.soil(g);
            land.prepare(g, &scene, env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
            let (mut shop, mut desks) = land.plan(g, &scene, &|_: &mut Shade| {}, env, &v, &art, cam.at, cam.dist, 0.0, spare, longest, longest);
            let mut next = shop.moment();
            { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, longest) } } }
            drop(shop);
            land.collect(g, next.pop(), desks);
        };
        // How yellow every picture shows its part of the field, in its middle.
        let yellow = |land: &Land| -> Vec<f32> {
            land.slots.iter().filter(|s| s.full && s.shown == land.frame).filter_map(|s| {
                let [x0, z0, x1, z1] = s.on_land([0, 0, LAND, LAND]);
                let (a, b) = ([x0.max(56.0), z0.max(58.0)], [x1.min(72.0), z1.min(70.0)]);
                if b[0] - a[0] < 1.0 || b[1] - a[1] < 1.0 { return None; }
                let (t, mut sum) = (texels(s.lv), [0.0f32; 3]);
                for j in 0..12 { for i in 0..12 {
                    let at = |k: usize, n: usize, o: f32| (((lerp(a[k], b[k], (n as f32 + 0.5) / 12.0) - o) * t) as usize).min(LAND - 1);
                    let c = s.lit[at(1, j, z0) * LAND + at(0, i, x0)].to_le_bytes();
                    for q in 0..3 { sum[q] += c[q] as f32; }
                } }
                let (lo, hi) = (sum[0].min(sum[2]), sum[0].max(sum[2]));
                Some((hi.min(sum[1]) - lo) / (hi + sum[1] + lo + 1.0) + hi.max(sum[1]) / (12.0 * 12.0 * 255.0))
            }).collect()
        };
        let air = |season: f32, pace: f32| Env { pace, ..Env::new(0.0, 0.45, season, 16.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0) };
        let mut land = Land::new();
        let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
        let mut still = [0.0; 2];
        for (k, grain) in [1u8, 242].into_iter().enumerate() {
            let t = Instant::now();
            while t.elapsed().as_secs_f32() < 4.0 { round(&mut land, &mut w, &mut g, &air(0.55, 0.0), grain, 1e6, 1e6); }
            still[k] = mean(&yellow(&land));
        }
        assert!(still[1] > still[0] * 1.3, "ripe and ploughed look alike: {still:?}");
        let half = (still[0] + still[1]) * 0.5;
        let (from, mut turns, mut odd, mut seen, mut last) = (Instant::now(), 0, 0, [0; 2], false);
        let (mut k, mut begun) = (0, false);
        while from.elapsed().as_secs_f32() < 24.0 {
            let t = from.elapsed().as_secs_f32();
            // A year of five seconds: bare until spring, green, ripe, and reaped in one moment.
            let year = (t / 5.0).fract();
            let grain = if !(0.25..0.75).contains(&year) { 1 } else { 2 + ((year - 0.25) / 0.35 * 240.0).min(240.0) as u8 };
            k += 1;
            // Most pieces of work have little time, a few all they need.
            round(&mut land, &mut w, &mut g, &air((0.55 + t * 0.02).fract(), 0.2), grain, 5.0, if k % 5 == 0 { 1e6 } else { 2.0 });
            turns += land.stats.turned as usize;
            let all = yellow(&land);
            let ripe = all.iter().filter(|&&y| y > half).count();
            // Time has only just begun to rush: the pictures still show what was there before, each until its own turn comes. How
            // many lights that takes depends on the machine, but it is over soon.
            if !begun {
                begun = turns >= 2 && (ripe == 0 || ripe == all.len());
                assert!(begun || t < 5.0, "after {t} seconds {ripe} of {} pictures still show the field of the time before", all.len());
                if !begun { continue; }
            }
            assert!(all.len() > 3, "the field lies in {} pictures only", all.len());
            // Green fields pass the middle between both, each picture a little sooner or later.
            if all.iter().any(|&y| (y - half).abs() < (still[1] - still[0]) * 0.2) { continue; }
            odd += (ripe != 0 && ripe != all.len()) as usize;
            let now = ripe == all.len();
            if now != last { seen[now as usize] += 1; last = now; }
        }
        println!("{turns} lights, ripe {} and reaped {} times, {odd} of {k} pictures of the field in pieces", seen[1], seen[0]);
        assert!(seen[0] >= 2 && seen[1] >= 2, "the field was seen ripe and reaped too seldom: {seen:?}");
        assert!(odd == 0, "in {odd} of {k} frames the field was ripe in one square and reaped in the next");
    }
    /// The light goes on wherever the eye rests, at the edge of the world as well: there is an end of the work, and an hour later
    /// the land is lit for that hour.
    #[test]
    fn light_goes_on_at_the_edge_of_the_world() {
        let (art, scene, pool) = (Art::new(), Scene::default(), Pool::new(2));
        let mut g = Ground::new(224, 160);
        for (i, h) in g.fine.iter_mut().enumerate() { *h = ((i % g.fw) as f32 * 0.21).sin() * 2.0; }
        for (at, dist) in [(vec2(223.0, 159.0), 60.0), (vec2(223.0, 80.0), 95.0), (vec2(110.0, 159.0), 130.0), (vec2(1.0, 1.0), 75.0), (vec2(110.0, 80.0), 110.0), (vec2(200.0, 150.0), 171.0)] {
            let mut land = Land::new();
            let mut cam = Camera::new(vec2(224.0, 160.0));
            (cam.at, cam.dist) = (at, dist);
            cam.settle(&g, 10.0);
            let v = cam.view(vec2(1280.0, 720.0));
            let mut show = |land: &mut Land, day: f32| -> (bool, f32) {
                let env = Env::new(0.0, day, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
                let (from, mut turned, mut rest) = (Instant::now(), false, 0);
                while rest < 4 && from.elapsed().as_secs_f32() < 20.0 {
                    land.soil(&mut g);
                    land.prepare(&g, &scene, &env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
                    let (mut shop, mut desks) = land.plan(&g, &scene, &|_: &mut Shade| {}, &env, &v, &art, cam.at, cam.dist, 0.0, 1e6, 1e6, 1e6);
                    let mut next = shop.moment();
                    { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, 1e6) } } }
                    drop(shop);
                    rest = if desks.is_empty() && next.is_empty() { rest + 1 } else { 0 };
                    land.collect(&g, next.pop(), desks);
                    turned |= land.stats.turned;
                    // The light is laid anew only some time after it was laid last.
                    if rest > 0 { std::thread::sleep(std::time::Duration::from_millis(120)); }
                }
                assert!(rest >= 4, "there is no end of work at {at}, {dist} away");
                (turned, land.shine.turned(&Shine::of(&env)))
            };
            show(&mut land, 0.40);
            let (turned, off) = show(&mut land, 0.55);
            assert!(turned && off < 0.05, "at {at}, {dist} away, the light is still that of hours ago ({turned}, {off})");
        }
    }
    /// Light over the land is kept for some frames. Even while the sun goes down at the highest speed that makes no difference
    /// that could be seen, and lightning is there at once.
    #[test]
    fn light_that_is_kept_is_as_good_as_new() {
        let (art, pool) = (Art::new(), Pool::new(2));
        let mut scene = Scene::default();
        let mut g = Ground::new(96, 96);
        for j in 0..g.fh { for i in 0..g.fw { let (x, y) = (i as f32 * 0.21, j as f32 * 0.17); let o = j * g.fw + i; g.fine[o] = (x.sin() + (y * 1.3).cos()) * 2.0; g.norm[o] = [(127.0 + 60.0 * x.cos()) as u8, (127.0 + 60.0 * y.sin()) as u8, 255, 0]; } }
        scene.lamps.light = vec![[0.0; 3]; 96 * 96];
        let mut land = Land::new();
        let mut cam = Camera::new(vec2(96.0, 96.0));
        (cam.at, cam.dist) = (vec2(48.0, 48.0), 40.0);
        cam.settle(&g, 10.0);
        let v = cam.view(vec2(1280.0, 720.0));
        let (mut kept, mut off) = (0, 0.0f32);
        for k in 0..400 {
            // Twenty seconds for a day, sixty pictures in a second.
            let t = k as f32 / 60.0;
            let env = Env::new(t, 0.62 + t / 20.0, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, if k == 200 { 0.8 } else { 0.0 });
            scene.cloud = (0..128 * 128).map(|i| (120.0 + 100.0 * ((i % 128) as f32 * 0.09 + t * 0.2).sin()) as u8).collect();
            land.soil(&mut g);
            land.prepare(&g, &scene, &env, &v, None, &art, &pool, cam.at, cam.dist, (0.0, 0.0));
            if k > 60 {
                kept += land.items.iter().filter(|i| i.old.is_some()).count();
                // The same once more, with nothing kept. After that everything is put back.
                let was = (land.nodes.clone(), land.gains.clone(), land.before.clone(), land.traces.clone());
                land.traces.fill(Trace::default());
                land.weave(&g, &scene, &env, &v, &art, &pool, (0.0, 0.0));
                assert!(was.0.len() == land.nodes.len() && !was.0.is_empty());
                for (a, b) in was.0.iter().zip(&land.nodes) { if a.y.is_nan() { continue; } for i in 0..3 { off = off.max((a.b[i] - b.b[i]).abs() / b.b[i].max(0.2 * GAIN)); } }
                (land.nodes, land.gains, land.before, land.traces) = was;
            }
            let (mut shop, mut desks) = land.plan(&g, &scene, &|_: &mut Shade| {}, &env, &v, &art, cam.at, cam.dist, 0.0, 20.0, 1e6, 1e6);
            let mut next = shop.moment();
            { let (n, k) = (Split::new(&mut next), Split::new(&mut desks)); for i in 0..k.len() { unsafe { land.work(k.at(i), &shop, &n, 1e6) } } }
            drop(shop);
            land.collect(&g, next.pop(), desks);
        }
        assert!(kept > 1000, "nothing was kept: {kept}");
        assert!(off < 0.02, "kept light is off by {off}");
    }
    /// Water that is still shown as it was lit an hour ago looks as if it were lit now: level, whatever lies below it, in
    /// shallow places and in deep ones.
    #[test]
    fn old_light_fits_the_water() {
        let lib = Library::default();
        let mut soft = Soft::new(&lib, 2);
        let side = 96;
        let mut scene = Scene::default();
        scene.lamps.light = vec![[0.0; 3]; side * side];
        let mut g = Ground::new(side, side);
        soft.reset();
        soft.sync(&mut g, None);
        // A sea with steep walls and wide flats below it.
        for j in 0..g.fh { for i in 0..g.fw {
            let (x, y) = (i as f32 * 0.16, j as f32 * 0.13);
            let bed = -2.6 - 2.4 * ((x.sin() + (y * 1.3).cos()) * 3.0).tanh();
            let slope = [(x.cos() * 0.8 * 127.0 + 127.5) as u8, ((y * 1.3).sin() * -0.8 * 127.0 + 127.5) as u8];
            let o = j * g.fw + i;
            (g.fine[o], g.wet[o], g.norm[o]) = (bed, [0.0, -bed, 0.0, 0.0], [slope[0], slope[1], 255, 0]);
        } }
        g.map.temp.fill(180);
        for m in &mut g.mats[1] { m[2] = 180; }
        g.renew();
        let size = (960u32, 540u32);
        let mut cam = Camera::new(Vec2::splat(side as f32));
        (cam.at, cam.dist) = (Vec2::splat(side as f32 * 0.5), 34.0);
        cam.settle(&g, 10.0);
        let v = cam.view(vec2(size.0 as f32, size.1 as f32));
        let mut show = |day: f32, aim: f32, times: usize| {
            let env = Env::new(0.0, day, 0.4, 0.0, 0.0, 0.0, Vec2::ZERO, Vec2::ZERO, 0.0);
            let mut frame = vec![0u32; (size.0 * size.1) as usize];
            // With a limit of time and nothing owed, a picture is drawn from what is there.
            soft.owed = 0.0;
            // Without one everything is laid anew, at once and not only when the last light has been there for a while.
            soft.land.asked |= aim <= 0.0;
            for _ in 0..times { soft.draw(&mut frame, size, &g, &scene, &lib, &env, &v, None, None, 1.0, aim, 0.0); }
            assert!(aim > 0.0 || soft.land.lit_for().unwrap().day == day);
            frame
        };
        for (from, to) in [(0.62, 0.69), (0.30, 0.36), (0.70, 0.735)] {
            show(from, 0.0, 12);
            let (old, new) = (show(to, 16.6, 1), show(to, 0.0, 12));
            let (mut sum, mut far) = (0u64, 0usize);
            for (a, b) in old.iter().zip(&new) { let d = [0, 8, 16].into_iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).max().unwrap(); sum += d as u64; far += (d > 12) as usize; }
            let mean = sum as f32 / old.len() as f32;
            // Lit by the slope of the sea bed, as it once was, two thirds of the points were off by that much.
            assert!(mean < 4.0 && far * 100 < old.len(), "light of {from} does not fit {to}: off by {mean:.2} on average, {far} points by a lot");
        }
    }
    /// Things stand exactly on the surface that is drawn, however coarse its net is.
    #[test]
    fn things_stand_on_the_drawn_land() {
        let mut g = Ground::new(96, 96);
        for j in 0..g.fh { for i in 0..g.fw { let (x, y) = (i as f32 * 0.21, j as f32 * 0.17); let o = j * g.fw + i; g.fine[o] = (x.sin() + (y * 1.3).cos()) * 2.0 + (x * 2.7 + y).sin() * 0.5; g.wet[o][1] = if (x + y).sin() > 0.6 { 0.4 } else { -0.3 }; } }
        let mut land = Land::new();
        land.soil(&mut g);
        let pool = Pool::new(2);
        let mut seen = [0; 2];
        for dist in [40.0, 90.0, 160.0, 260.0] {
            let mut cam = Camera::new(vec2(96.0, 96.0));
            (cam.at, cam.dist) = (vec2(48.0, 48.0), dist);
            cam.settle(&g, 10.0);
            let v = cam.view(vec2(1280.0, 720.0));
            land.shape(&g, &v);
            land.sink(&g, &v, &pool);
            for j in 0..190 { for i in 0..190 {
                let (x, z) = (i as f32 * 0.5 + 0.11, j as f32 * 0.5 + 0.37);
                if !v.sees(vec3(x, 1.0, z), 0.0) { continue; }
                // Right over a corner of the fine net the drawn height is known by another way. Between chunks the coarser net rules.
                let (a, b) = (i + 1, j + 1);
                if a % SIDE == 0 || b % SIDE == 0 { continue; }
                let c = b / SIDE * g.cols() + a / SIDE;
                let want = land.lay(&g, a, b) - Land::face(&g, a, b);
                let got = land.sag(&g, a as f32 / FINE as f32, b as f32 / FINE as f32);
                assert!((want - got).abs() < 0.002, "{want} and {got} at {a} {b} with the net {:?}", land.form[c]);
                seen[(want.abs() > 0.05) as usize] += 1;
            } }
        }
        assert!(seen[1] > 2000, "the land is too flat to tell: {seen:?}");
    }
}
