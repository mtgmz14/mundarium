//! The renderer's own copy of the land, with everything derived from it: smooth heights, water surface, roads and the
//! mixture of materials in every cell. Both renderers draw from these tables and objects stand on the same surface.
use super::bridges::{self, Deck, Span};
use super::trains::{EDGE, RISE, level};
use glam::{Vec2, Vec3, vec2, vec3};
use mundarium_sim::map::*;
use mundarium_sim::rail::{Track, YARD, track};
use mundarium_sim::util::{hash01, lerp, sat, smooth};
use mundarium_sim::view::Chunk;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Samples of the smooth surface per cell, along each axis.
pub const FINE: usize = 2;
/// Texels of the road picture per cell.
pub const ROAD: usize = 4;
/// Signs in the road picture for nothing, trodden earth and the two kinds of paving. The stones under rails have 0, so that
/// everything between two signs is something between both. The painters know these numbers.
const KINDS: [u8; 4] = [90, 90, 190, 255];
/// Depth reported where there is no water at all.
pub const DRY: f32 = -8.0;
/// Greatest depth that is told apart when looking for deep water near a shore.
pub const SOUND: f32 = 3.0;
/// So many cells the water of a river runs on into the sea before nobody can tell it any more.
const PLUME: i32 = 8;

pub struct Ground {
    pub map: Map,
    /// Water surface per cell, continued a little under the shore so that the coastline is cut by the terrain itself.
    pub level: Vec<f32>,
    /// Current per cell. That of a river does not stop where the sea begins but dies away in it.
    drift: Vec<[f32; 2]>,
    /// Chunks with running water.
    runs: Vec<bool>,
    /// Size of the fine grid; it has a sample on every border.
    pub fw: usize,
    pub fh: usize,
    /// Elevation of the visible surface.
    pub fine: Vec<f32>,
    /// Water surface, depth below it (negative on land), direction of the current.
    pub wet: Vec<[f32; 4]>,
    /// Normal x and z, openness to the sky, and the depth of the deepest water within six cells, of `SOUND`.
    pub norm: Vec<[u8; 4]>,
    /// grass, lushness, sand, rock | forest floor, mud, temperature, scorch | soil, crop stage, radiation, ash
    pub mats: [Vec<[u8; 4]>; 3],
    /// plot number, owner (low byte), ore, unused
    pub cell: Vec<[u8; 4]>,
    /// Road profile (255 in the middle) and what it is made of, see [`KINDS`].
    pub road: Vec<[u8; 2]>,
    /// Cells of the map with any of that.
    pub ways: Vec<u8>,
    /// Changes whenever anything that can be seen in a chunk has changed.
    pub stamp: Vec<u32>,
    /// Chunks that look different since this list was last emptied, and which of their cells.
    pub stale: Vec<u32>,
    marks: Vec<Cells>,
    /// Those among them that have changed so much that an edge between old and new would be seen.
    bold: Vec<Cells>,
    /// How they have changed, see [`HASTE`] and [`MOVED`].
    pub news: Vec<u8>,
    lava: Vec<(u32, u8)>,
    /// The railways as they were painted last, their lengths on the ground by the cells they touch, and their platforms.
    tracks: Vec<Arc<Track>>,
    gravel: HashMap<u32, Vec<(Vec2, Vec2)>>,
    platforms: Vec<Platform>,
    /// The bridges of every chunk, whether planks lie over a cell, and which ones.
    pub spans: Vec<Span>,
    planks: Vec<bool>,
    boards: HashMap<u32, Vec<Deck>>,
    /// Where houses, walls, roads and rails are.
    firm: Vec<u8>,
    /// Whether fields ripen in the picture all at once every few seconds, and what has changed on them meanwhile. Where the ground
    /// is painted piece by piece, each in its own time, half a field would be yellow and the other half still green.
    pub held: bool,
    /// The same for all that happens to them, reaping and ploughing too.
    pub whole: bool,
    sprouts: BTreeMap<u32, u8>,
    clock: u32,
    /// Chunks that have come at least once.
    known: Vec<bool>,
    /// Work of one update: what has to be done in every cell, and in which cells there is anything to do.
    todo: Vec<u8>,
    cells: Vec<u32>,
}

/// Cells of a chunk: a row of bits along x for every z.
pub type Cells = [u16; CHUNK];
/// The one bit of a cell given by its place in the chunk.
pub(super) fn cell(x: usize, y: usize) -> Cells { let mut c = [0; CHUNK]; c[y] = 1 << x; c }
/// The cell on which a fine point of a chunk lies; those on the far border count for the last one.
fn mark(m: &mut Cells, i: usize, j: usize) { m[(j / FINE).min(CHUNK - 1)] |= 1 << (i / FINE).min(CHUNK - 1); }

/// How far a value may drift before the picture follows, in the order of `Chunk::bytes`. Slow values (moisture, grass,
/// growth, wear, scorch) change everywhere all the time; differences this small cannot be seen, and painting them would
/// take more time than everything else together.
const SLACK: [u8; 15] = [0, 3, 10, 14, 14, 0, 18, 0, 14, 0, 12, 6, 0, 0, 0];
/// The same for a change that leaps to the eye.
const LEAP: [u8; 15] = [0, 255, 80, 255, 64, 0, 90, 0, 80, 0, 0, 40, 36, 0, 255];
/// Where the crop stands in these lists.
const CROP: usize = 12;
/// Marks of one update: materials to mix, road to lay, trees or anything else that is drawn from the map itself.
const MIX: u8 = 1;
const LAY: u8 = 2;
const SEEN: u8 = 4;
/// Change of a chunk that has to be seen at once: land that moved, roads, felled trees, burnt ground. Grass that grows and
/// paths that wear in can wait a moment.
pub const HASTE: u8 = 8;
/// The surface itself has moved.
pub const MOVED: u8 = 16;
/// It can wait, but it is not a slow drift that nobody notices: a field that has been reaped, a border that has moved. What is
/// done in haste is always as plain as that.
pub const BOLD: u8 = 32;
/// Beside the marks of the simulation: roads, ground that has just been burnt, trees that have grown a little, and ground on
/// which something has been built or taken down.
const ROADS: u8 = 128;
const FIRM: u8 = 8;
const BURNT: u8 = 64;
const GROWN: u8 = 16;

/// Cubic B-spline weights at the two positions the fine grid needs.
const AT: [[f32; 4]; 2] = [[1.0 / 48.0, 23.0 / 48.0, 23.0 / 48.0, 1.0 / 48.0], [1.0 / 6.0, 4.0 / 6.0, 1.0 / 6.0, 0.0]];

fn lattice(x: f32, y: f32, s: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let h = |a: i32, b: i32| hash01(ix as i32 + a, iy as i32 + b, s);
    lerp(lerp(h(0, 0), h(1, 0), u), lerp(h(0, 1), h(1, 1), u), v)
}

/// A platform: its middle on the track, the way along it with its side on the left hand, and how high it is at both ends.
#[derive(Clone, Copy, Debug)]
struct Platform { mid: Vec2, along: Vec2, high: [f32; 2] }
impl Platform {
    /// How high it is under a point, if it reaches there.
    fn at(&self, p: Vec2) -> Option<f32> {
        let (u, v) = ((p - self.mid).dot(self.along) / YARD as f32, (p - self.mid).dot(self.along.perp()));
        (u.abs() <= 1.0 && (EDGE[0]..=EDGE[1]).contains(&v)).then(|| lerp(self.high[0], self.high[1], u * 0.5 + 0.5))
    }
}
/// How far above the water something has to grow. Depths of dry land are negative.
const BANK: f32 = -0.05;
/// Less water than this over a cell wets nobody's feet.
const SHOAL: f32 = 0.02;
/// What is found at one point of the land.
#[derive(Clone, Copy)]
pub struct Here { land: f32, /** Water surface and depth. */ level: f32, deep: f32, /** Depth that the world itself knows of. */ ford: f32, /** How high the planks of a bridge are that leads over it. */ deck: Option<f32> }
/// Feet sink into the planks by this much, or a gap would be seen under them.
const TREAD: f32 = 0.015;
/// So deep feet sink into water that is only to be walked through.
const ANKLE: f32 = 0.07;
impl Here {
    /// Where feet or keels rest: ground, water or the deck of a bridge.
    pub fn surface(self) -> f32 { if let Some(y) = self.deck { self.land.max(y - TREAD) } else if self.deep < 0.35 { self.land } else { self.level } }
    /// Where a boat rests, also below a bridge.
    pub fn afloat(self) -> f32 { if self.deep > 0.0 { self.level } else { self.land } }
    /// Whether one gets more than the soles wet here.
    pub fn wades(self) -> bool { self.deck.is_none() && self.deep > 0.05 }
    /// The same for a body that can swim: in deep water it sinks in by `draught`. Also says whether it swims.
    pub fn footing(self, draught: f32) -> (f32, bool) {
        if let Some(y) = self.deck { return (self.land.max(y - TREAD), false); }
        if self.deep <= 0.0 { return (self.land, false); }
        // The picture digs a bed for every brook, or nobody would see it. Who crosses one steps from stone to stone all the same.
        let deep = self.deep.min(self.ford.max(ANKLE));
        (self.land.max(self.level - deep.min(draught)), deep > draught)
    }
}
impl Ground {
    pub fn new(w: usize, h: usize) -> Ground {
        let n = w * h;
        let chunks = w.div_ceil(CHUNK) * h.div_ceil(CHUNK);
        let (fw, fh) = (w * FINE + 1, h * FINE + 1);
        Ground { map: Map::new(w, h), level: vec![NO_WATER; n], drift: vec![[0.0; 2]; n], runs: vec![false; chunks], fw, fh, fine: vec![0.0; fw * fh], wet: vec![[0.0, DRY, 0.0, 0.0]; fw * fh], norm: vec![[127, 127, 255, 0]; fw * fh], mats: std::array::from_fn(|_| vec![[0; 4]; n]), cell: vec![[0; 4]; n], road: vec![[0; 2]; n * ROAD * ROAD], ways: vec![0; n], known: vec![false; chunks], todo: vec![0; n], cells: vec![], marks: vec![[0; CHUNK]; chunks], bold: vec![[0; CHUNK]; chunks], news: vec![0; chunks], stamp: vec![0; chunks], stale: vec![], lava: vec![], tracks: vec![], gravel: HashMap::new(), platforms: vec![], spans: vec![Span::default(); chunks], planks: vec![false; n], boards: HashMap::new(), firm: vec![0; n], held: false, whole: false, sprouts: BTreeMap::new(), clock: 0 }
    }
    pub fn cols(&self) -> usize { self.map.w.div_ceil(CHUNK) }
    pub fn rows(&self) -> usize { self.map.h.div_ceil(CHUNK) }
    /// Chunk under a point.
    #[inline]
    pub fn chunk_at(&self, p: Vec2) -> usize { (p.y.max(0.0) as usize / CHUNK).min(self.rows() - 1) * self.cols() + (p.x.max(0.0) as usize / CHUNK).min(self.cols() - 1) }

    /// Takes over changed pieces and refreshes what depends on them. Returns true if the shape of the land changed.
    pub fn update(&mut self, chunks: &[Chunk]) -> bool {
        if chunks.is_empty() { return false; }
        self.clock += 1;
        let (cols, rows) = (self.cols(), self.rows());
        let (w, h) = (self.map.w, self.map.h);
        // Chunks whose surface has to be raised anew, and those that only need new slopes. The third bit: their roads have changed.
        let mut shape = vec![0u8; cols * rows];
        let mut moved = false;
        for k in chunks {
            let (cx, cy) = (k.index as usize % cols * CHUNK, k.index as usize / cols * CHUNK);
            let first = !std::mem::replace(&mut self.known[k.index as usize], true);
            let mut i = 0;
            for y in cy..(cy + CHUNK).min(h) { for x in cx..(cx + CHUNK).min(w) {
                let what = self.accept(y * w + x, k, i, first);
                i += 1;
                if what == 0 { continue; }
                if what & DIRTY_SHAPE != 0 {
                    moved = true;
                    self.note(x, y, 2, MIX | LAY);
                    if !first && self.map.water[y * w + x].abs() < 0.2 { self.note(x, y, PLUME as usize, MIX); }
                    for (r, bit) in [(3, 1u8), (9, 2)] {
                        for b in y.saturating_sub(r) / CHUNK..=(y + r).min(h - 1) / CHUNK { for a in x.saturating_sub(r) / CHUNK..=(x + r).min(w - 1) / CHUNK { shape[b * cols + a] |= bit; } }
                    }
                }
                if what & DIRTY_GROUND != 0 { self.note(x, y, 0, MIX | SEEN | what & BOLD); }
                if what & BURNT != 0 { self.note(x, y, 0, HASTE); }
                if what & DIRTY_TREES != 0 { self.note(x, y, 1, MIX); self.note(x, y, 0, SEEN | HASTE); }
                if what & GROWN != 0 { self.note(x, y, 1, MIX); self.note(x, y, 0, SEEN | what & BOLD); }
                if what & ROADS != 0 {
                    self.note(x, y, 2, LAY);
                    self.note(x, y, 0, SEEN | HASTE);
                    shape[k.index as usize] |= 4;
                }
                // Beside water a road lies on a bank of its own, and whatever people build stands on ground without crags.
                if !first && (what & ROADS != 0 && self.level[y * w + x] > NO_WATER || what & FIRM != 0 && self.rocky(x, y)) {
                    moved = true;
                    for b in y.saturating_sub(3) / CHUNK..=(y + 3).min(h - 1) / CHUNK { for a in x.saturating_sub(3) / CHUNK..=(x + 3).min(w - 1) / CHUNK { shape[b * cols + a] |= 3; } }
                }
            } }
        }
        let cells = std::mem::take(&mut self.cells);
        for &c in &cells {
            let (x, y) = (c as usize % w, c as usize / w);
            if self.todo[c as usize] & MIX != 0 && self.derive(x, y) { self.todo[c as usize] |= SEEN; }
        }
        // One cell that has changed is felt far around, but mostly by less than an eye can see.
        for i in 0..shape.len() { if shape[i] & 1 != 0 { let m = self.raise(i % cols * CHUNK, i / cols * CHUNK); self.touch(i, m, HASTE | MOVED); } }
        for i in 0..shape.len() { if shape[i] != 0 { let m = self.slopes(i % cols * CHUNK, i / cols * CHUNK); self.touch(i, m, HASTE | MOVED); } }
        for &c in &cells {
            let (x, y) = (c as usize % w, c as usize / w);
            let what = std::mem::take(&mut self.todo[c as usize]);
            let paved = what & LAY != 0 && self.pave(x, y);
            if paved || what & SEEN != 0 { self.touch(y / CHUNK * cols + x / CHUNK, cell(x % CHUNK, y % CHUNK), what & (HASTE | BOLD)); }
        }
        self.cells = cells;
        self.cells.clear();
        self.bridge(&shape);
        moved
    }
    /// Shows how far the crops have come since the last time.
    pub fn ripen(&mut self) {
        if self.sprouts.is_empty() { return; }
        self.clock += 1;
        for (c, v) in std::mem::take(&mut self.sprouts) {
            self.map.crop[c as usize] = v;
            let (x, y) = (c as usize % self.map.w, c as usize / self.map.w);
            self.derive(x, y);
            self.touch(y / CHUNK * self.cols() + x / CHUNK, cell(x % CHUNK, y % CHUNK), BOLD);
        }
    }
    /// Finds the bridges and crossings anew where a road, the land, the water or a railway has changed. They reach into the
    /// chunks next to it.
    fn bridge(&mut self, shape: &[u8]) {
        let (cols, rows) = (self.cols(), self.rows());
        let mut other = false;
        for i in 0..shape.len() {
            let (a, b) = (i % cols, i / cols);
            if !(b.saturating_sub(1)..=(b + 1).min(rows - 1)).any(|b| (a.saturating_sub(1)..=(a + 1).min(cols - 1)).any(|a| shape[b * cols + a] & 5 != 0)) { continue; }
            let new = bridges::span(self, i);
            if new != self.spans[i] { self.spans[i] = new; self.stamp[i] = self.clock; other = true; }
        }
        if !other { return; }
        for (c, _) in self.boards.drain() { self.planks[c as usize] = false; }
        let n = self.planks.len();
        for d in self.spans.iter().flat_map(|s| s.walks()) { for c in d.cells(self.map.w).into_iter().filter(|&c| (c as usize) < n) { self.planks[c as usize] = true; self.boards.entry(c).or_default().push(*d); } }
    }
    /// Whether there is bare rock close to a cell.
    fn rocky(&self, x: usize, y: usize) -> bool { (y.saturating_sub(2)..=(y + 2).min(self.map.h - 1)).any(|b| (x.saturating_sub(2)..=(x + 2).min(self.map.w - 1)).any(|a| self.mats[0][b * self.map.w + a][3] > 12)) }
    /// Remembers what has to be done around a cell.
    #[inline]
    fn note(&mut self, x: usize, y: usize, r: usize, what: u8) {
        for b in y.saturating_sub(r)..=(y + r).min(self.map.h - 1) { for a in x.saturating_sub(r)..=(x + r).min(self.map.w - 1) {
            let c = b * self.map.w + a;
            if self.todo[c] == 0 { self.cells.push(c as u32); }
            self.todo[c] |= what;
        } }
    }
    pub(super) fn touch(&mut self, i: usize, cells: Cells, how: u8) {
        if cells == [0; CHUNK] { return; }
        self.news[i] |= how;
        let m = &mut self.marks[i];
        if *m == [0; CHUNK] { self.stale.push(i as u32); }
        for (a, b) in m.iter_mut().zip(cells) { *a |= b; }
        if how & (HASTE | BOLD) != 0 { for (a, b) in self.bold[i].iter_mut().zip(cells) { *a |= b; } }
        self.stamp[i] = self.clock;
    }
    /// Everything has to be drawn again.
    pub fn renew(&mut self) { for i in 0..self.marks.len() { self.touch(i, [u16::MAX; CHUNK], HASTE | MOVED); } }
    /// Hands over the list of what looks different and starts a new one: the chunk, its cells, those that differ boldly, and how.
    pub fn fresh(&mut self) -> Vec<(usize, Cells, Cells, u8)> { let (marks, bold, news) = (&mut self.marks, &mut self.bold, &mut self.news); self.stale.drain(..).map(|i| i as usize).map(|i| (i, std::mem::take(&mut marks[i]), std::mem::take(&mut bold[i]), std::mem::take(&mut news[i]))).collect() }

    /// Takes over one cell. Tells what is different enough to be seen.
    #[inline]
    fn accept(&mut self, c: usize, k: &Chunk, i: usize, first: bool) -> u8 {
        let m = &mut self.map;
        let mut what = if first { DIRTY_SHAPE | DIRTY_GROUND | DIRTY_TREES | ROADS } else { 0 };
        let ([h, l], f, o, b) = (k.shape[i], k.flow[i], k.owner[i], &k.bytes[i]);
        if first || (h - m.height[c]).abs() > 0.02 || (l - m.water[c]).abs() > 0.02 || f != m.flow[c] { (m.height[c], m.water[c], m.flow[c]) = (h, l, f); what |= DIRTY_SHAPE; if f != [0, 0] { self.runs[k.index as usize] = true; } }
        if o != m.owner[c] { m.owner[c] = o; what |= DIRTY_GROUND | BOLD; }
        let mut j = 0;
        let mut take = |v: &mut u8, bit: u8| {
            let (n, s) = (b[j], SLACK[j]);
            j += 1;
            // Nothing at all is always taken exactly, or a burnt place would never heal completely.
            if *v != n && (first || v.abs_diff(n) > s || n == 0) { if v.abs_diff(n) > LEAP[j - 1] { what |= BOLD; } *v = n; what |= bit; }
        };
        take(&mut m.biome[c], DIRTY_GROUND); take(&mut m.temp[c], DIRTY_GROUND); take(&mut m.moist[c], DIRTY_GROUND); take(&mut m.fert[c], 0); take(&mut m.grass[c], DIRTY_GROUND);
        take(&mut m.tree[c], DIRTY_TREES); take(&mut m.tree_size[c], GROWN); take(&mut m.ore[c], DIRTY_GROUND); take(&mut m.wear[c], DIRTY_GROUND); take(&mut m.road[c], ROADS);
        take(&mut m.scorch[c], DIRTY_GROUND | BURNT); take(&mut m.rad[c], DIRTY_GROUND);
        let (old, new) = (m.crop[c], b[CROP]);
        if self.held && !first && old != 0 && new != 0 && (self.whole || old.abs_diff(new) <= LEAP[CROP]) {
            // What has come back to what is shown need not be shown.
            if old != new { self.sprouts.insert(c as u32, new); } else { self.sprouts.remove(&(c as u32)); }
            take(&mut { new }, 0);
        }
        else { if !self.sprouts.is_empty() { self.sprouts.remove(&(c as u32)); } take(&mut m.crop[c], DIRTY_GROUND); }
         take(&mut m.plot[c], DIRTY_GROUND);
        take(&mut self.firm[c], FIRM);
        what
    }

    /// Mixes the materials of a cell. Returns true if it looks different now.
    fn derive(&mut self, x: usize, y: usize) -> bool {
        let m = &self.map;
        let c = y * m.w + x;
        let at = |dx: i32, dy: i32| ((y as i32 + dy).clamp(0, m.h as i32 - 1) as usize) * m.w + (x as i32 + dx).clamp(0, m.w as i32 - 1) as usize;
        let h = m.height[c];
        self.level[c] = if m.water[c] > NO_WATER { m.water[c] } else {
            let (mut s, mut n) = (0.0, 0.0);
            let mut near = 9.0f32;
            for dy in -2..=2i32 { for dx in -2..=2i32 { let k = m.water[at(dx, dy)]; if k > NO_WATER { let q = (dx * dx + dy * dy) as f32; s += k / q; n += 1.0 / q; near = near.min(q); } } }
            // Where the bank falls away below the stream, the surface dives just under the ground instead of ending in a step.
            if n > 0.0 { (s / n).min(h - 0.05 - 0.14 * (near.sqrt() - 1.0)) } else { NO_WATER }
        };
        self.drift[c] = self.pull(x as i32, y as i32);
        let m = &self.map;
        let slope = (m.height[at(1, 0)] - m.height[at(-1, 0)]).hypot(m.height[at(0, 1)] - m.height[at(0, -1)]) * 0.5;
        // Woodland darkens the floor below and around the trees.
        let mut wood = 0.0;
        for dy in -1..=1 { for dx in -1..=1 { let t = m.tree[at(dx, dy)]; if t != 0 && t != Tree::Dead as u8 && t != Tree::Cactus as u8 { wood += m.tree_size[at(dx, dy)] as f32 / 255.0 * if dx == 0 && dy == 0 { 0.30 } else { 0.0875 }; } } }
        let b = m.biome(c);
        let wet = m.moist[c] as f32 / 255.0;
        let sand = match b { Biome::Beach | Biome::Desert => 1.0, Biome::Sea | Biome::Deep => 0.72, Biome::River | Biome::Lake => 0.40, Biome::Savanna => 0.20, Biome::Steppe => 0.08, _ => 0.0 };
        let rock = match b { Biome::Rock => 0.70, Biome::Snow => 0.72, Biome::Ash => 0.35, Biome::Tundra => 0.18, _ => 0.0 } + smooth(0.62, 1.25, slope) * 0.75;
        let lush = match b { Biome::Jungle => 0.95, Biome::Swamp => 0.62, Biome::Forest => 0.80, Biome::Meadow => 0.72, Biome::Taiga => 0.52, Biome::Tundra => 0.22, Biome::Savanna => 0.12, Biome::Steppe => 0.20, _ => 0.15 } * 0.72 + wet * 0.30;
        let mud = match b { Biome::Swamp => 0.75, Biome::River | Biome::Lake => 0.55, _ => 0.0 };
        let q = |v: f32| (sat(v) * 255.0) as u8;
        let mats = [[m.grass[c], q(lush), q(sand), q(rock)], [q(wood), q(mud), q((m.celsius(c) + 40.0) / 80.0), m.scorch[c]], [if m.is_water(c) { 0 } else { q(smooth(40.0, 215.0, m.wear[c] as f32)) }, m.crop[c], m.rad[c], if b == Biome::Ash { 200 } else { 0 }]];
        let cell = [m.plot[c], (m.owner[c] & 255) as u8, m.ore[c], self.cell[c][3]];
        let new = self.cell[c] != cell || (0..3).any(|i| self.mats[i][c] != mats[i]);
        for i in 0..3 { self.mats[i][c] = mats[i]; }
        self.cell[c] = cell;
        new
    }

    /// Current of the water in a cell. Before the mouth of a river it is what is left of the river's.
    fn pull(&self, x: i32, y: i32) -> [f32; 2] {
        let m = &self.map;
        let c = y as usize * m.w + x as usize;
        let own = m.flow[c].map(|v| v as f32);
        if m.water[c] != 0.0 || own != [0.0; 2] { return own; }
        let side = CHUNK as i32;
        let near = |v: i32, most: usize| (v - PLUME).max(0) / side..=((v + PLUME) / side).min(most as i32 - 1);
        if !near(y, self.rows()).any(|b| near(x, self.cols()).any(|a| self.runs[b as usize * self.cols() + a as usize])) { return own; }
        let (mut best, mut out) = (0.0, own);
        for dy in -PLUME..=PLUME { for dx in -PLUME..=PLUME {
            let far = (dx * dx + dy * dy) as f32;
            let (a, b) = (x - dx, y - dy);
            if far >= (PLUME * PLUME) as f32 || a < 0 || b < 0 || a >= m.w as i32 || b >= m.h as i32 { continue; }
            let n = b as usize * m.w + a as usize;
            // Only a river that has come down to the sea; one behind a dam or a spit of land lies higher.
            if m.flow[n] == [0, 0] || !(-0.2..0.2).contains(&m.water[n]) { continue; }
            let f = vec2(m.flow[n][0] as f32, m.flow[n][1] as f32);
            let ahead = vec2(dx as f32, dy as f32).dot(f) / (far.sqrt() * f.length());
            let k = (1.0 - far.sqrt() / PLUME as f32).powi(2) * (0.30 + 0.70 * smooth(-0.2, 0.7, ahead));
            if k > best { (best, out) = (k, [f.x * k, f.y * k]); }
        } }
        out
    }
    /// Smooth surface and water over one chunk. Returns the cells that look different now.
    fn raise(&mut self, cx: usize, cy: usize) -> Cells {
        let mut seen = [0; CHUNK];
        let (w, h) = (self.map.w as i32, self.map.h as i32);
        let idx = |x: i32, y: i32| (y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize;
        for j in cy * FINE..=((cy + CHUNK) * FINE).min(self.fh - 1) { for i in cx * FINE..=((cx + CHUNK) * FINE).min(self.fw - 1) {
            let (ix, iy) = ((i as i32 + 1) / 2 - 1, (j as i32 + 1) / 2 - 1);
            let (wx, wy) = (&AT[i & 1], &AT[j & 1]);
            let (mut s, mut rocky, mut firm, mut run, mut pool, mut road) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            let (mut ls, mut ln, mut lq, mut fx, mut fy) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for (b, wy) in wy.iter().enumerate() { for (a, wx) in wx.iter().enumerate() {
                let k = wx * wy;
                if k == 0.0 { continue; }
                let c = idx(ix + a as i32 - 1, iy + b as i32 - 1);
                s += k * self.map.height[c];
                rocky += k * self.mats[0][c][3] as f32;
                firm += k * self.firm[c] as f32;
                if self.map.water[c] > NO_WATER { pool += k; if self.map.flow[c] != [0, 0] { run += k; } }
                if self.map.road[c] != 0 && !self.map.is_water(c) { road += k; }
                if self.level[c] > NO_WATER { let l = self.level[c]; ls += k * l; lq += k * l * l; ln += k; fx += k * self.drift[c][0]; fy += k * self.drift[c][1]; }
            } }
            // Bare rock is broken up into crags and ledges, except where people have built something on it.
            let r = rocky / 255.0 * smooth(0.26, 0.02, firm);
            if r > 0.05 {
                let (x, y) = (i as f32 * 0.5, j as f32 * 0.5);
                let ridge = |k: f32, seed: u32| { let v = 1.0 - (lattice(x * k + y * 0.03, y * k, seed) * 2.0 - 1.0).abs(); v * v };
                s += (lattice(x * 0.62, y * 0.62, 5) + lattice(x * 1.3, y * 1.3, 9) * 0.5 - 0.75) * r * 0.62;
                s += (ridge(0.17, 21) * 2.1 + ridge(0.36, 22) * 1.0 - 1.15) * smooth(0.25, 0.95, r);
            }
            // A stream one cell wide would drown in the smoothed land: it keeps a bed of its own. The land beside it keeps its
            // ground, too: whoever stands on a dry cell must not seem to wade, be it on a strip between two brooks. So the bank
            // runs where the cells under water end. Where two of them touch at a corner the water goes on, and it reaches over the
            // edges beside that corner, or a brook that runs aslant would look like a row of puddles. However shallow it is, a
            // brook does not break off.
            let deep = |x: i32, y: i32| { let c = idx(x, y); let d = self.map.water[c] - self.map.height[c]; d > if self.map.flow[c] == [0, 0] { SHOAL } else { 0.0 } };
            let (x0, x1, y0, y1) = ((i as i32 - 1).div_euclid(2), i as i32 / 2, (j as i32 - 1).div_euclid(2), j as i32 / 2);
            let under = [deep(x0, y0), deep(x1, y0), deep(x0, y1), deep(x1, y1)];
            let bed = smooth(0.22, 0.46, run);
            let mut brook = false;
            // In the middle of a river it is the other way round: there the thin thing is a bar of gravel, and it is that which goes on.
            let bar = under[0] == under[3] && under[1] == under[2] && under[0] != under[1] && (-1..=2).flat_map(|b| (-1..=2).map(move |a| (a, b))).filter(|&(a, b)| deep(x0 + a, y0 + b)).count() > 8;
            if bar { s = s.max(ls / ln + 0.04); }
            else if under[0] && under[3] || under[1] && under[2] { if bed > 0.0 { s = lerp(s, s.min(ls / ln - 0.20), bed); brook = true; } }
            else if ln > 0.02 {
                let level = ls / ln;
                if under.contains(&true) {
                    let (a, b) = if x0 == x1 { ((1, 0), (x0, y0, y1)) } else { ((0, 1), (y0, x0, x1)) };
                    // Between a cell of the brook and a dry one: does it go on over a corner at one end of this edge?
                    let at = |u: i32, v: i32| if a.0 == 1 { deep(u, v) } else { deep(v, u) };
                    let aslant = pool < 0.52 && (x0 == x1) != (y0 == y1) && [-1, 1].into_iter().any(|k| { let (p, q) = (at(b.0, b.1), at(b.0 + k, b.1)); p != q && p == at(b.0 + k, b.2) && q == at(b.0, b.2) });
                    brook = aslant;
                    s = if aslant { lerp(s, s.min(level - 0.12), bed) } else { lerp(s, s.min(level), bed).max(level - 0.04) };
                } else { s = s.max(level + 0.06); }
            }
            // Nor does a road drown that runs along the water. But it fills up no brook that goes on between two paths.
            if road > 0.30 && ln > 0.02 && !brook { s = lerp(s, s.max(ls / ln + 0.07), smooth(0.30, 0.48, road)); }
            let o = j * self.fw + i;
            let wet = if ln > 0.02 {
                // Behind the crest of a bank the land may lie lower than the lake. No water gets there, and the damp earth
                // dries out towards the last cells that know of the water.
                let l = if pool < 0.02 { (ls / ln).min(s - 0.05) - 0.4 * (1.0 - ln / 100.0) } else { ls / ln };
                // The steeper the water, the faster it runs. Measured by how far the levels around depart from their mean, rapids
                // begin and end gently, not in a line across the river.
                let mean = ls / ln;
                let speed = (0.30 + (lq / ln - mean * mean).max(0.0).sqrt() * 3.2).min(1.25) / ln / 100.0;
                [l, (l - s).max(DRY), fx * speed, fy * speed]
            } else { [s - 4.0, DRY, 0.0, 0.0] };
            let old = self.wet[o];
            if (s - self.fine[o]).abs() > 0.004 || (wet[1].max(-0.6) - old[1].max(-0.6)).abs() > 0.006 || (wet[2] - old[2]).abs() + (wet[3] - old[3]).abs() > 0.03 { mark(&mut seen, i - cx * FINE, j - cy * FINE); }
            (self.fine[o], self.wet[o]) = (s, wet);
        } }
        seen
    }
    /// Which way every fine point of a chunk faces, and how open it is. Returns the cells that look different now.
    fn slopes(&mut self, cx: usize, cy: usize) -> Cells {
        let mut seen = [0; CHUNK];
        let (fw, fh) = (self.fw as i32, self.fh as i32);
        let f = &self.fine;
        let at = |x: i32, y: i32| f[(y.clamp(0, fh - 1) * fw + x.clamp(0, fw - 1)) as usize];
        for j in (cy * FINE) as i32..=((cy + CHUNK) * FINE).min(self.fh - 1) as i32 { for i in (cx * FINE) as i32..=((cx + CHUNK) * FINE).min(self.fw - 1) as i32 {
            let h = at(i, j);
            let n = vec3(at(i - 1, j) - at(i + 1, j), 1.0, at(i, j - 1) - at(i, j + 1)).normalize();
            let (mut wide, mut sea) = (0.0, 0.0f32);
            for (dx, dy) in [(5, 0), (-5, 0), (0, 5), (0, -5), (12, 0), (-12, 0), (0, 12), (0, -12)] {
                wide += at(i + dx, j + dy).max(-0.5);
                sea = sea.max(self.wet[((j + dy).clamp(0, fh - 1) * fw + (i + dx).clamp(0, fw - 1)) as usize][1]);
            }
            let near = (at(i + 2, j) + at(i - 2, j) + at(i, j + 2) + at(i, j - 2)) * 0.25 - h;
            let open = (1.0 - (wide / 8.0 - h.max(-0.5)).max(-0.8) * 0.16 - near * 0.55).clamp(0.40, 1.0);
            let o = (j * fw + i) as usize;
            let new = [((n.x * 0.5 + 0.5) * 255.0) as u8, ((n.z * 0.5 + 0.5) * 255.0) as u8, (open * 255.0) as u8, (sea.clamp(0.0, SOUND) * (255.0 / SOUND)) as u8];
            // What has only just been touched keeps its old value, so that small steps add up until they count.
            if new.iter().zip(self.norm[o]).all(|(a, b)| a.abs_diff(b) < 3) { continue; }
            mark(&mut seen, i as usize - cx * FINE, j as usize - cy * FINE);
            self.norm[o] = new;
        } }
        seen
    }

    /// Takes over the railways: broken stone lies under the rails, and there are platforms to walk on. Only what has changed is painted.
    pub fn lay(&mut self, tracks: &[Arc<Track>]) {
        if self.tracks.len() == tracks.len() && self.tracks.iter().zip(tracks).all(|(a, b)| Arc::ptr_eq(a, b)) { return; }
        let old = std::mem::replace(&mut self.tracks, tracks.to_vec());
        let lies = |l: u8| l == track::GROUND;
        let mut near: Vec<u32> = vec![];
        for (these, those) in [(&old[..], tracks), (tracks, &old[..])] {
            for t in these.iter().filter(|t| !those.iter().any(|o| Arc::ptr_eq(o, t))) {
                // Of a line that has only been built on, the greater part is as it was.
                let twin = those.iter().find(|o| o.id == t.id && o.course == t.course);
                for i in (0..t.laid.len()).filter(|&i| twin.is_none_or(|o| lies(o.laid[i]) != lies(t.laid[i]))) { near.extend(self.map.disc((t.course[i] + t.course[i + 1]) * 0.5, 1.6).iter().map(|c| c.0 as u32)); }
            }
        }
        self.gravel.clear();
        for c in self.platforms.drain(..).flat_map(|d| [0.45, 0.9, 1.35].into_iter().flat_map(move |v| (-10..=10).map(move |u| d.mid + d.along * (u as f32 * 0.5) + d.along.perp() * v))) { if self.map.inside(c) { let c = self.map.cell(c); self.map.rail[c] = 0; } }
        for t in tracks {
            for i in (0..t.laid.len()).filter(|&i| lies(t.laid[i])) {
                let (a, b) = (t.course[i], t.course[i + 1]);
                for (c, _) in self.map.disc((a + b) * 0.5, 1.6) { self.gravel.entry(c as u32).or_default().push((a, b)); }
            }
            for &(at, side) in &t.stops {
                let (a, b) = (at as usize - YARD, at as usize + YARD);
                let high = [level(t, self, a) + RISE, level(t, self, b) + RISE];
                let along = (t.course[b] - t.course[a]).normalize_or(Vec2::X) * side;
                let d = Platform { mid: (t.course[a] + t.course[b]) * 0.5, along, high: if side < 0.0 { [high[1], high[0]] } else { high } };
                self.platforms.push(d);
                let k = self.platforms.len() as u16;
                for v in [0.45, 0.9, 1.35] { for u in -10..=10 { let p = d.mid + d.along * (u as f32 * 0.5) + d.along.perp() * v; if self.map.inside(p) { let c = self.map.cell(p); self.map.rail[c] = k; } } }
            }
        }
        near.sort_unstable();
        near.dedup();
        let cols = self.cols();
        let mut roads = vec![0u8; self.stamp.len()];
        for &c in &near { if self.map.road[c as usize] != 0 { roads[c as usize / self.map.w / CHUNK * cols + c as usize % self.map.w / CHUNK] |= 4; } }
        for c in near {
            let (x, y) = (c as usize % self.map.w, c as usize / self.map.w);
            // Trees and bridges are where they were.
            if self.pave(x, y) { let i = y / CHUNK * cols + x / CHUNK; let t = self.stamp[i]; self.touch(i, cell(x % CHUNK, y % CHUNK), HASTE); self.stamp[i] = t; }
        }
        if roads.iter().any(|&r| r != 0) { self.clock += 1; self.bridge(&roads); }
    }
    /// Paints the roads of one cell as smooth bands instead of squares, and the stones under rails. Returns true if they look different now.
    fn pave(&mut self, cx: usize, cy: usize) -> bool {
        let m = &self.map;
        let has = |x: i32, y: i32| m.idx(x, y).is_some_and(|c| m.road[c] > 0);
        // Centre of the way inside a cell, moved off the grid a little.
        let hub = |x: i32, y: i32| { let k = m.idx(x, y).map_or(0, |c| m.road[c]); let j = if k == 1 { 0.34 } else { 0.18 }; vec2(x as f32 + 0.5 + (hash01(x, y, 61) - 0.5) * j, y as f32 + 0.5 + (hash01(x, y, 62) - 0.5) * j) };
        let row = m.w * ROAD;
        let stones = self.gravel.get(&((cy * m.w + cx) as u32));
        let (x, y) = (cx as i32, cy as i32);
        let mut new = false;
        {
            let mut segs: [(Vec2, Vec2, u8); 40] = [(Vec2::ZERO, Vec2::ZERO, 0); 40];
            let mut n = 0;
            let mut full = [false; 4];
            for b in -1..=1 { for a in -1..=1 {
                let (u, v) = (x + a, y + b);
                if !has(u, v) { continue; }
                let kind = m.road[(v as usize) * m.w + u as usize];
                let p = hub(u, v);
                let mut alone = true;
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1), (-1, 0), (0, -1), (-1, -1), (-1, 1)] {
                    if !has(u + dx, v + dy) || (dx != 0 && dy != 0 && (has(u + dx, v) || has(u, v + dy))) { continue; }
                    alone = false;
                    if n < 40 { segs[n] = (p, (p + hub(u + dx, v + dy)) * 0.5, kind); n += 1; }
                }
                if alone && n < 40 { segs[n] = (p, p, kind); n += 1; }
            } }
            // Squares are filled where four road cells meet.
            for (k, (dx, dy)) in [(-1, -1), (1, -1), (-1, 1), (1, 1)].into_iter().enumerate() { full[k] = has(x, y) && has(x + dx, y) && has(x, y + dy) && has(x + dx, y + dy); }
            for j in 0..ROAD { for i in 0..ROAD {
                let p = vec2(x as f32 + (i as f32 + 0.5) / ROAD as f32, y as f32 + (j as f32 + 0.5) / ROAD as f32);
                let (mut best, mut kind) = (9.0f32, 0u8);
                for &(a, b, k) in &segs[..n] {
                    let d = b - a;
                    let t = if d.length_squared() > 1e-6 { sat((p - a).dot(d) / d.length_squared()) } else { 0.0 };
                    let q = p.distance(a + d * t) - [0.0, 0.17, 0.27, 0.35][k as usize & 3];
                    if q < best { best = q; kind = k; }
                }
                if full[(i * 2 / ROAD) + (j * 2 / ROAD) * 2] { best = -0.2; kind = m.road[y as usize * m.w + x as usize]; }
                let c = (y as usize * ROAD + j) * row + x as usize * ROAD + i;
                let mut v = [(sat(0.5 - best * 2.6) * 255.0) as u8, KINDS[kind as usize & 3]];
                if let Some(l) = stones {
                    let far = l.iter().map(|&(a, b)| { let d = b - a; p.distance(a + d * sat((p - a).dot(d) / d.length_squared().max(1e-6))) }).fold(9.0, f32::min);
                    let k = (sat(0.5 - (far - 0.42) * 2.6) * 255.0) as u8;
                    if k >= v[0] { v = [k, 0]; }
                }
                new |= std::mem::replace(&mut self.road[c], v) != v;
            } }
        }
        self.ways[cy * m.w + cx] = (m.road[cy * m.w + cx] > 0 || stones.is_some()) as u8;
        new
    }

    #[inline]
    fn quad(&self, p: Vec2) -> (usize, usize, f32, f32) {
        let (x, y) = ((p.x * FINE as f32).clamp(0.0, self.fw as f32 - 1.001), (p.y * FINE as f32).clamp(0.0, self.fh as f32 - 1.001));
        (x as usize, y as usize, x.fract(), y.fract())
    }
    /// Elevation of the surface as it is drawn up close: two triangles per fine square.
    #[inline]
    /// Marks where rock is molten. Only pieces that look different afterwards are painted again.
    pub fn molten(&mut self, list: &[(u32, f32)]) {
        let shade = |v: f32| ((v.min(1.0) * 12.0).ceil() * 21.0) as u8;
        let mut now: Vec<(u32, u8)> = list.iter().filter(|l| l.1 > 0.01).map(|l| (l.0, shade(l.1))).collect();
        now.sort_unstable();
        if now == self.lava { return; }
        let cols = self.cols();
        let change = |g: &mut Ground, c: u32, v: u8| {
            let k = &mut g.cell[c as usize][3];
            if *k != v { *k = v; let (x, y) = (c as usize % g.map.w, c as usize / g.map.w); let (i, t) = (y / CHUNK * cols + x / CHUNK, g.stamp[y / CHUNK * cols + x / CHUNK]); g.touch(i, cell(x % CHUNK, y % CHUNK), HASTE); g.stamp[i] = t; }
        };
        let old = std::mem::take(&mut self.lava);
        for &(c, _) in &old { if now.binary_search_by_key(&c, |n| n.0).is_err() { change(self, c, 0); } }
        for &(c, v) in &now { change(self, c, v); }
        self.lava = now;
    }
    pub fn height(&self, p: Vec2) -> f32 {
        let (x, y, fx, fy) = self.quad(p);
        let o = y * self.fw + x;
        let (a, b, c, d) = (self.fine[o], self.fine[o + 1], self.fine[o + self.fw], self.fine[o + self.fw + 1]);
        if fx > fy { a + (b - a) * fx + (d - b) * fy } else { a + (c - a) * fy + (d - c) * fx }
    }
    /// Water surface and depth at a point; depth is negative on dry land.
    #[inline]
    pub fn water(&self, p: Vec2) -> (f32, f32) {
        let (x, y, fx, fy) = self.quad(p);
        let o = y * self.fw + x;
        let k = |i: usize| lerp(lerp(self.wet[o][i], self.wet[o + 1][i], fx), lerp(self.wet[o + self.fw][i], self.wet[o + self.fw + 1][i], fx), fy);
        (k(0), k(1))
    }
    /// Where the tree of a cell stands: somewhere in it, but not in the river beside it, whose banks are rounder than cells are.
    /// Nowhere if a narrow spit lies under water as a whole. A flood moves no trees.
    pub fn stem(&self, x: usize, y: usize) -> Option<Vec2> {
        let r = |k: u32| hash01(x as i32, y as i32, k) - 0.5;
        let mid = vec2(x as f32 + 0.5, y as f32 + 0.5);
        let p = mid + vec2(r(1), r(2)) * 0.62;
        if self.map.is_water(y * self.map.w + x) || self.water(p).1 < BANK { return Some(p); }
        let near = [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)];
        let (deep, q) = near.map(|(dx, dy)| { let q = mid + vec2(dx, dy) * 0.42; (self.water(q).1, q) }).into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
        (deep < BANK).then_some(q)
    }
    /// Whether nothing grows at a point: on a road, on the stones under rails, on a platform.
    pub fn bare(&self, p: Vec2) -> bool {
        let c = self.map.cell(p);
        let (x, y) = (((p.x * ROAD as f32) as usize).min(self.map.w * ROAD - 1), ((p.y * ROAD as f32) as usize).min(self.map.h * ROAD - 1));
        self.ways[c] != 0 && self.road[y * self.map.w * ROAD + x][0] > 80 || self.map.rail[c] != 0 && self.platforms[self.map.rail[c] as usize - 1].at(p).is_some()
    }
    /// The railways as they were laid last.
    pub fn tracks(&self) -> &[Arc<Track>] { &self.tracks }
    /// Whether rails lie on a cell or right beside it.
    pub fn railed(&self, c: usize) -> bool { self.gravel.contains_key(&(c as u32)) }
    /// Whether planks lie over some part of a cell, or a road runs there through water.
    pub fn planks(&self, c: usize) -> bool { self.planks[c] || bridges::wades(self, c) }
    /// How high the planks of a bridge are at a point, if there is one.
    fn deck(&self, p: Vec2) -> Option<f32> {
        let c = self.map.cell(p);
        if !self.planks[c] { return None; }
        self.boards.get(&(c as u32))?.iter().filter_map(|d| d.under(p)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
    }
    /// How deep the water is in the world, between the middles of its cells.
    fn ford(&self, p: Vec2) -> f32 {
        let (x, y) = ((p.x - 0.5).clamp(0.0, self.map.w as f32 - 1.001), (p.y - 0.5).clamp(0.0, self.map.h as f32 - 1.001));
        let (c, w) = (y as usize * self.map.w + x as usize, self.map.w);
        lerp(lerp(self.map.depth(c), self.map.depth(c + 1), x.fract()), lerp(self.map.depth(c + w), self.map.depth(c + w + 1), x.fract()), y.fract())
    }
    /// Ground and water at one point, for several questions about it.
    #[inline]
    pub fn here(&self, p: Vec2) -> Here {
        let (land, (level, deep)) = (self.height(p), self.water(p));
        // Whoever waits for a train stands on the platform.
        if let k @ 1.. = self.map.rail[self.map.cell(p)] && let Some(y) = self.platforms.get(k as usize - 1).and_then(|d| d.at(p)) { return Here { land: y, level, deep: DRY, ford: 0.0, deck: None }; }
        Here { land, level, deep, ford: if deep > 0.0 { self.ford(p) } else { 0.0 }, deck: self.deck(p) }
    }
    /// Where feet or keels rest: ground, water or the deck of a bridge.
    pub fn surface(&self, p: Vec2) -> f32 { self.here(p).surface() }
    pub fn normal(&self, p: Vec2) -> Vec3 { let e = 0.45; vec3(self.height(p - vec2(e, 0.0)) - self.height(p + vec2(e, 0.0)), 2.0 * e, self.height(p - vec2(0.0, e)) - self.height(p + vec2(0.0, e))).normalize() }
    pub fn place(&self, p: Vec2) -> Vec3 { vec3(p.x, self.surface(p), p.y) }
    /// First point where a ray meets the land or the water.
    pub fn hit(&self, from: Vec3, dir: Vec3) -> Option<Vec3> {
        let (w, h) = (self.map.w as f32, self.map.h as f32);
        let mut t = if dir.y < -1e-4 { ((from.y - 60.0) / -dir.y).max(0.0) } else { 0.0 };
        let mut last = t;
        for _ in 0..4000 {
            let p = from + dir * t;
            if p.y < -20.0 || t > 6000.0 { return None; }
            let q = vec2(p.x, p.z);
            let inside = q.x >= 0.0 && q.y >= 0.0 && q.x < w && q.y < h;
            let s = if inside { self.surface(q) } else { -20.0 };
            let gap = p.y - s;
            if gap <= 0.0 && inside {
                let (mut a, mut b) = (last, t);
                for _ in 0..14 { let m = (a + b) * 0.5; let p = from + dir * m; if p.y > self.surface(vec2(p.x, p.z)) { a = m; } else { b = m; } }
                return Some(from + dir * b);
            }
            last = t;
            t += (gap * 0.45).clamp(0.12, 12.0);
        }
        None
    }
    pub fn mean_level(&self, p: Vec2, r: f32) -> f32 { let mut s = 0.0; for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] { s += self.surface((p + vec2(dx, dy) * r).clamp(Vec2::splat(0.5), vec2(self.map.w as f32 - 0.5, self.map.h as f32 - 0.5))); } s / 5.0 }
}

pub const PALETTE: usize = 20;
/// Colours of the ground for a moment of the year, in linear light. Index meaning is shared with the shader.
pub fn palette(season: f32, warm: f32) -> [[f32; 4]; PALETTE] {
    let c = |hex: u32| { let f = |s: u32| { let v = (hex >> s & 255) as f32 / 255.0; v.powf(2.2) }; vec3(f(16), f(8), f(0)) };
    // Weights of the four seasons, blended smoothly around the year.
    let w = |at: f32| { let d = ((season - at + 0.5).rem_euclid(1.0) - 0.5).abs(); smooth(0.25, 0.0, d) };
    let (sp, su, au, wi) = (w(0.10), w(0.35), w(0.62), w(0.88));
    let sum = sp + su + au + wi;
    let mix = |a: u32, b: u32, d: u32, e: u32| (c(a) * sp + c(b) * su + c(d) * au + c(e) * wi) / sum;
    let dry = sat(warm * 0.35);
    let lush = mix(0x788f54, 0x6c8449, 0x86854a, 0x74764e).lerp(c(0x959052), dry);
    let faded = mix(0x939a60, 0x9d9a66, 0xa28d5a, 0x918a66);
    // 0 dry soil, 1 wet soil, 2 lush grass, 3 faded grass, 4 forest floor, 5 sand, 6 pale rock, 7 dark rock, 8 snow, 9 scorch,
    // 10 canopy, 11 dirt road, 12 paving, 13 young crop, 14 ripe crop, 15 furrow, 16 stubble, 17 shallow water, 18 deep water, 19 foam
    let all = [c(0x9c8763), c(0x5b4836), lush, faded, mix(0x54552e, 0x4a4f29, 0x6b5230, 0x584b33), c(0xdcc89a), c(0xa19889), c(0x6b655e), c(0xf0f4f8), c(0x37332f), mix(0x57702f, 0x4c672b, 0x8a6a30, 0x5c5a38), c(0xb09870), c(0x9d978b),
        mix(0x86a04a, 0x8fa348, 0xa89a4a, 0x8a7d55), c(0xd3b054), c(0x75593f), c(0xb59a63), c(0x4fb0a8), c(0x0d3a52), c(0xf2f7f6)];
    all.map(|v| [v.x, v.y, v.z, 1.0])
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The dark, damp earth beside water fades away. It does not end in a line of squares where the land lies low.
    #[test]
    fn banks_dry_out_without_a_step() {
        use mundarium_sim::{map::MapCfg, map::Shape, world::{World, WorldCfg}};
        let mut edges = 0;
        for seed in 1..=5u64 {
            let w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape: Shape::ALL[seed as usize % 5], ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
            let mut g = Ground::new(w.map.w, w.map.h);
            let mut out = mundarium_sim::view::Frame::default();
            let mut w = w;
            w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
            g.update(&out.chunks);
            for j in 0..g.fh { for i in 0..g.fw - 1 {
                let (a, b) = (g.wet[j * g.fw + i][1], g.wet[j * g.fw + i + 1][1]);
                // The last point that knows of the water, beside one that does not.
                if (a > DRY) == (b > DRY) || a.max(b) > 0.0 { continue; }
                edges += 1;
                assert!(a.max(b) < -0.30, "seed {seed}: the earth is still damp ({}) at {}, {} and dry beside it", a.max(b), i as f32 * 0.5, j as f32 * 0.5);
            } }
        }
        println!("{edges} edges");
        assert!(edges > 5000, "only {edges} edges");
    }
    /// While the ground is painted piece by piece, grain that ripens waits until all fields are shown anew, whatever else changes
    /// beside it. What has been reaped is seen at once, and is not covered with the grain of yesterday afterwards.
    #[test]
    fn fields_ripen_all_at_once() {
        use mundarium_sim::{map::{DIRTY_GROUND, MapCfg}, world::{World, WorldCfg}};
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 4, size: 128, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        let mut out = mundarium_sim::view::Frame::default();
        let mut g = Ground::new(w.map.w, w.map.h);
        let field: Vec<usize> = (60..66).flat_map(|y| (60..70).map(move |x| y * 128 + x)).collect();
        let mut show = |w: &mut World, g: &mut Ground, v: &dyn Fn(usize) -> u8| {
            for &c in &field { w.map.crop[c] = v(c); w.map.mark(c, DIRTY_GROUND); }
            out.chunks.clear();
            w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
            g.update(&out.chunks);
            let all: Vec<u8> = field.iter().map(|&c| g.map.crop[c]).collect();
            (all, g.fresh().iter().map(|f| f.2.iter().map(|b| b.count_ones()).sum::<u32>()).sum::<u32>())
        };
        show(&mut w, &mut g, &|_| 100);
        g.held = true;
        let (seen, bold) = show(&mut w, &mut g, &|_| 124);
        assert!(seen.iter().all(|&v| v == 100) && bold == 0, "{seen:?}");
        g.ripen();
        let (seen, bold) = show(&mut w, &mut g, &|_| 124);
        assert!(seen.iter().all(|&v| v == 124) && bold == 60, "{bold} {seen:?}");
        // It ripens a little more, and then half of it is reaped.
        show(&mut w, &mut g, &|_| 148);
        let reaped = |c: usize| if c % 128 < 65 { 1 } else { 148 };
        let (seen, _) = show(&mut w, &mut g, &reaped);
        assert!(seen.iter().filter(|&&v| v == 1).count() == 30 && seen.iter().filter(|&&v| v == 124).count() == 30, "{seen:?}");
        g.ripen();
        let (seen, _) = show(&mut w, &mut g, &reaped);
        assert!(seen.iter().filter(|&&v| v == 1).count() == 30 && seen.iter().filter(|&&v| v == 148).count() == 30, "{seen:?}");
        // What grows and freezes back before it is shown stays as it is.
        show(&mut w, &mut g, &|_| 120);
        g.ripen();
        show(&mut w, &mut g, &|_| 140);
        show(&mut w, &mut g, &|_| 120);
        g.ripen();
        let (seen, _) = show(&mut w, &mut g, &|_| 120);
        assert!(seen.iter().all(|&v| v == 120), "{seen:?}");
        // While years rush by reaping waits as well.
        g.whole = true;
        let (seen, bold) = show(&mut w, &mut g, &|_| 1);
        assert!(seen.iter().all(|&v| v == 120) && bold == 0, "{seen:?}");
        g.ripen();
        let (seen, bold) = show(&mut w, &mut g, &|_| 1);
        assert!(seen.iter().all(|&v| v == 1) && bold == 60, "{bold} {seen:?}");
    }
    /// Whoever stands on a dry cell does not seem to wade, be it beside a stream or on a strip between two of them, and every
    /// stream can still be seen.
    #[test]
    fn dry_ground_is_drawn_dry() {
        use mundarium_sim::{map::{MapCfg, NO_WATER, Shape}, world::{World, WorldCfg}};
        let (mut banks, mut strips, mut wet, mut streams) = (0, 0, 0, 0);
        for seed in 1..=5u64 {
            let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape: Shape::ALL[seed as usize % 5], ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
            // Two brooks that run side by side aslant, a cell apart.
            let (x0, y0) = (100, 100);
            for y in y0..y0 + 30 { for x in x0..x0 + 40 { let c = w.map.idx(x, y).unwrap(); let wet = matches!(x - x0 - (y - y0) / 2 * 2 / 2, 3 | 5); (w.map.height[c], w.map.water[c]) = if wet { (5.6, 6.0) } else { (6.2, NO_WATER) }; w.map.flow[c] = if wet { [20, 40] } else { [0, 0] }; } }
            let mut g = Ground::new(w.map.w, w.map.h);
            let mut out = mundarium_sim::view::Frame::default();
            w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
            g.update(&out.chunks);
            for c in 0..w.map.len() {
                let (p, near) = (w.map.center(c), w.map.neighbors4(c).filter(|&n| w.map.depth(n) > SHOAL).count());
                let deep = g.water(p).1;
                if w.map.depth(c) <= 0.0 && near > 0 { banks += 1; strips += (near > 1) as u32; wet += (deep > 0.0) as u32; }
                if w.map.flow[c] != [0, 0] && w.map.depth(c) > 0.15 { streams += 1; assert!(deep > 0.05, "seed {seed}: no water to be seen in the stream at {p}"); }
            }
        }
        println!("{banks} cells of banks, {strips} of strips, {wet} of them drawn under water; {streams} of streams");
        assert!(banks > 5000 && strips > 500 && streams > 1000 && wet == 0, "{wet} of {banks} dry cells are drawn under water");
    }
    /// A brook that runs aslant goes on at the corners of its cells, also where paths come to a footbridge on both banks.
    #[test]
    fn a_brook_goes_on_between_two_paths() {
        use mundarium_sim::{map::{MapCfg, NO_WATER}, world::{World, WorldCfg}};
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 4, size: 128, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        for c in 0..w.map.len() {
            let (x, y) = w.map.xy(c);
            let wet = x == y;
            (w.map.height[c], w.map.water[c], w.map.flow[c]) = if wet { (1.9, 2.2, [70, 70]) } else { (2.3, NO_WATER, [0, 0]) };
            // Along one part of it paths run on both sides, and here and there one crosses it.
            (w.map.tree[c], w.map.tree_size[c], w.map.road[c]) = (0, 0, if x > 60 && ((x - y).abs() == 1 || x % 9 == 0 && (x - y).abs() < 6) { 1 } else { 0 });
        }
        let mut g = Ground::new(w.map.w, w.map.h);
        let mut out = mundarium_sim::view::Frame::default();
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        g.update(&out.chunks);
        for k in 20..108 { let p = vec2(k as f32, k as f32); assert!(g.water(p).1 > 0.03, "the brook breaks off at {p}: {:?}", g.water(p)); }
    }
    /// Whoever crosses a brook that is a hand deep gets wet feet, and does not stand in it up to the belt.
    #[test]
    fn a_brook_wets_only_the_feet() {
        use mundarium_sim::{map::MapCfg, world::{World, WorldCfg}};
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 4, size: 256, ..Default::default() }, tribes: [0; 4], disasters: 0, newcomers: false, ..Default::default() });
        let mut g = Ground::new(w.map.w, w.map.h);
        let mut out = mundarium_sim::view::Frame::default();
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        g.update(&out.chunks);
        let (mut brooks, mut lakes, mut swum) = (0, 0, 0);
        for c in 0..w.map.len() {
            let (p, d) = (w.map.center(c), w.map.depth(c));
            let here = g.here(p);
            let (y, swims) = here.footing(0.27);
            if d > 0.0 && d < 0.10 && w.map.flow[c] != [0, 0] { brooks += 1; assert!(!swims && here.level - y < 0.14, "{} deep in a brook of {d} at {p}", here.level - y); }
            // Here and there a crag of the picture rises from the bottom.
            if d > 1.5 { lakes += 1; swum += swims as u32; }
        }
        println!("{brooks} cells of brooks, {lakes} of deep water, {swum} of them to be swum through");
        assert!(brooks > 60 && lakes > 1000 && swum * 100 > lakes * 98);
    }
    /// How long changes of a grown world take. `MUN=file cargo test --profile fast -p mundarium ground_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn ground_speed() {
        let f = std::fs::File::open(std::env::var("MUN").expect("MUN=file")).unwrap();
        let mut w = mundarium_sim::save::read(&mut std::io::BufReader::new(f)).unwrap().1;
        let mut g = Ground::new(w.map.w, w.map.h);
        let mut out = mundarium_sim::view::Frame::default();
        w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
        let t = std::time::Instant::now();
        g.update(&out.chunks);
        println!("first {} chunks {:.1} ms", out.chunks.len(), t.elapsed().as_secs_f32() * 1000.0);
        g.fresh();
        let (mut ms, mut sent, mut seen, mut making) = (vec![], 0, 0, 0.0);
        for _ in 0..600 {
            w.tick(); w.fx.clear();
            out.chunks.clear(); out.fx.clear(); out.news.clear();
            let t = std::time::Instant::now();
            w.frame(mundarium_sim::view::Focus::None, 0, &mut out);
            making += t.elapsed().as_secs_f32();
            let t = std::time::Instant::now();
            g.update(&out.chunks);
            ms.push(t.elapsed().as_secs_f32() * 1000.0);
            sent += out.chunks.len(); seen += g.stale.len();
            g.fresh();
        }
        ms.sort_by(f32::total_cmp);
        println!("a year: {:.0} chunks sent and {:.0} repainted per step, snapshot {:.2} ms, update median {:.2} p95 {:.2} worst {:.2} ms", sent as f32 / 600.0, seen as f32 / 600.0, making / 0.6, ms[300], ms[570], ms[599]);
    }
}
