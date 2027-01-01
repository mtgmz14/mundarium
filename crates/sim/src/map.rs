//! The land itself: one array per property, one entry per cell. A cell is one world unit wide.
use crate::util::*;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Marks a cell without standing water.
pub const NO_WATER: f32 = -1000.0;
/// Stage of a crop that the frost has caught before anybody brought it in: pale straw until winter takes it.
pub const WITHERED: u8 = 255;
/// Side of a square block of cells that is reported to the renderer as one changed piece.
pub const CHUNK: usize = 16;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Biome { Deep, Sea, Lake, River, Beach, Meadow, Steppe, Savanna, Desert, Forest, Taiga, Jungle, Swamp, Tundra, Rock, Snow, Ash }
impl Biome {
    pub const ALL: [Biome; 17] = [Biome::Deep, Biome::Sea, Biome::Lake, Biome::River, Biome::Beach, Biome::Meadow, Biome::Steppe, Biome::Savanna,
        Biome::Desert, Biome::Forest, Biome::Taiga, Biome::Jungle, Biome::Swamp, Biome::Tundra, Biome::Rock, Biome::Snow, Biome::Ash];
    #[inline] pub fn from_u8(v: u8) -> Biome { Self::ALL[(v as usize).min(16)] }
    #[inline] pub fn water(self) -> bool { (self as u8) <= Biome::River as u8 }
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Tree { None, Oak, Birch, Pine, Palm, Jungle, Acacia, Cactus, Willow, Dead }
impl Tree {
    pub const ALL: [Tree; 10] = [Tree::None, Tree::Oak, Tree::Birch, Tree::Pine, Tree::Palm, Tree::Jungle, Tree::Acacia, Tree::Cactus, Tree::Willow, Tree::Dead];
    #[inline] pub fn from_u8(v: u8) -> Tree { Self::ALL[(v as usize).min(9)] }
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Ore { None, Copper, Iron, Coal, Gold, Star }
impl Ore {
    pub const ALL: [Ore; 6] = [Ore::None, Ore::Copper, Ore::Iron, Ore::Coal, Ore::Gold, Ore::Star];
    #[inline] pub fn from_u8(v: u8) -> Ore { Self::ALL[(v as usize).min(5)] }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Shape { Continent, Twins, Archipelago, InnerSea, Highlands }
impl Shape { pub const ALL: [Shape; 5] = [Shape::Continent, Shape::Twins, Shape::Archipelago, Shape::InnerSea, Shape::Highlands]; }

/// Everything the player chooses before a world is made. Values are `0..1` unless noted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MapCfg {
    pub seed: u64,
    pub size: u16,
    pub shape: Shape,
    pub land: f32,
    pub relief: f32,
    pub warmth: f32,
    pub wet: f32,
    pub ore: f32,
}
impl Default for MapCfg {
    fn default() -> Self { MapCfg { seed: 1, size: 512, shape: Shape::Continent, land: 0.52, relief: 0.5, warmth: 0.5, wet: 0.5, ore: 0.5 } }
}

/// A watercourse, kept so that it can find a new bed when the land around it changes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct River { pub path: Vec<u32>, pub flow: f32 }

/// Half of the width of a train, and how far from the middle of the rails people wait until it has passed.
pub const CLEAR: f32 = 0.36;
pub const APART: f32 = 0.55;
/// A cell that a town wall closes.
pub const SHUT: u8 = 1;
/// A cell that a train is in or about to pass: a point of its rails near the middle of the cell, and the direction off them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Busy { pub cell: u32, pub at: Vec2, pub out: Vec2 }
impl Busy { /** How far beside the middle of the rails a place is, on the one side or the other. */ pub fn off(&self, p: Vec2) -> f32 { (p - self.at).dot(self.out) } }

pub const DIRTY_SHAPE: u8 = 1;
pub const DIRTY_GROUND: u8 = 2;
pub const DIRTY_TREES: u8 = 4;

#[derive(Clone, Serialize, Deserialize)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    /// Ground elevation at the cell centre; the sea lies at 0.
    pub height: Vec<f32>,
    /// Surface elevation of seas, lakes and rivers, or [`NO_WATER`].
    pub water: Vec<f32>,
    /// Depth of moving flood water lying on top of the ground.
    pub flood: Vec<f32>,
    /// Direction of river flow, for the renderer.
    pub flow: Vec<[i8; 2]>,
    pub biome: Vec<u8>,
    /// Mean yearly temperature, see [`Map::celsius`].
    pub temp: Vec<u8>,
    pub moist: Vec<u8>,
    pub fert: Vec<u8>,
    /// Fertility the soil returns to when it is left to rest.
    pub soil: Vec<u8>,
    pub grass: Vec<u8>,
    pub tree: Vec<u8>,
    pub tree_size: Vec<u8>,
    pub ore: Vec<u8>,
    pub ore_left: Vec<u8>,
    /// How trodden the cell is; high values show as paths.
    pub wear: Vec<u8>,
    /// 0 none, 1 dirt, 2 paved, 3 modern.
    pub road: Vec<u8>,
    pub scorch: Vec<u8>,
    pub rad: Vec<u8>,
    pub fire: Vec<u8>,
    pub lava: Vec<f32>,
    pub gas: Vec<f32>,
    /// Growing crop: 0 none, 1..=250 growth stage.
    pub crop: Vec<u8>,
    /// Random number shared by the cells of one field: direction of the furrows and kind of crop.
    pub plot: Vec<u8>,
    /// Settlement slot that claims the cell, 0 for none.
    pub owner: Vec<u16>,
    /// Building slot standing on the cell, 0 for none.
    pub occ: Vec<u32>,
    pub rivers: Vec<River>,
    #[serde(skip)]
    pub dirty: Vec<u8>,
    /// Slot of the railway line whose strip the cell belongs to, 0 for none. Known from the lines themselves.
    #[serde(skip)]
    pub rail: Vec<u16>,
    /// What town walls do to the cell: nothing, [`SHUT`], or the way through a gate (see [`Map::gateway`]). Known from the pieces
    /// themselves.
    #[serde(skip)]
    pub fence: Vec<u8>,
    /// Cells where a train passes in this moment or in the next, in order.
    #[serde(skip)]
    pub busy: Vec<Busy>,
}

impl Map {
    pub fn new(w: usize, h: usize) -> Map {
        let n = w * h;
        Map {
            w, h, height: vec![0.0; n], water: vec![NO_WATER; n], flood: vec![0.0; n], flow: vec![[0; 2]; n], biome: vec![0; n], temp: vec![0; n],
            moist: vec![0; n], fert: vec![0; n], soil: vec![0; n], grass: vec![0; n], tree: vec![0; n], tree_size: vec![0; n], ore: vec![0; n], ore_left: vec![0; n],
            wear: vec![0; n], road: vec![0; n], scorch: vec![0; n], rad: vec![0; n], fire: vec![0; n], lava: vec![0.0; n], gas: vec![0.0; n],
            crop: vec![0; n], plot: vec![0; n], owner: vec![0; n], occ: vec![0; n], rivers: vec![], dirty: vec![0xff; w.div_ceil(CHUNK) * h.div_ceil(CHUNK)], rail: vec![0; n], fence: vec![0; n], busy: vec![],
        }
    }
    /// Where the train runs that is in a cell or about to pass it.
    pub fn train_at(&self, c: usize) -> Option<&Busy> { self.busy.binary_search_by_key(&(c as u32), |b| b.cell).ok().map(|i| &self.busy[i]) }
    /// Whether somebody would step in front of a train. Who is between the rails already goes on.
    pub fn train_comes(&self, from: Vec2, to: Vec2) -> bool {
        self.train_at(self.cell(to)).is_some_and(|b| { let (was, is) = (b.off(from).abs(), b.off(to).abs()); is < was && is < APART && was >= CLEAR })
    }
    /// Restores what is not stored in saves.
    pub fn after_load(&mut self) { self.dirty = vec![0xff; self.w.div_ceil(CHUNK) * self.h.div_ceil(CHUNK)]; self.rail = vec![0; self.len()]; self.fence = vec![0; self.len()]; }

    #[inline] pub fn len(&self) -> usize { self.w * self.h }
    pub fn is_empty(&self) -> bool { self.len() == 0 }
    #[inline] pub fn idx(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize)
    }
    #[inline] pub fn xy(&self, c: usize) -> (i32, i32) { ((c % self.w) as i32, (c / self.w) as i32) }
    #[inline] pub fn center(&self, c: usize) -> Vec2 { vec2((c % self.w) as f32 + 0.5, (c / self.w) as f32 + 0.5) }
    /// Cell under a position; positions outside the map are clamped to its edge.
    #[inline] pub fn cell(&self, p: Vec2) -> usize {
        (p.y.clamp(0.0, self.h as f32 - 1.0) as usize) * self.w + p.x.clamp(0.0, self.w as f32 - 1.0) as usize
    }
    /// Whether a town wall stands between two places. Whoever is on the wall already may get down on either side.
    pub fn walled_off(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) * 3.0).ceil().max(1.0);
        self.fence[self.cell(a)] != SHUT && (1..=n as usize).any(|k| self.fence[self.cell(a.lerp(b, k as f32 / n))] == SHUT)
    }
    /// Whether nobody can simply walk in here, because of a house or a wall. Below a gate everybody can.
    #[inline] pub fn solid(&self, c: usize) -> bool { match self.fence[c] { 0 => self.occ[c] != 0, f => f == SHUT } }
    /// Where in this cell the way through a gate runs, as far as its middle is from that of the cell.
    #[inline] pub fn gateway(&self, c: usize) -> Option<Vec2> { let f = self.fence[c]; (f > SHUT).then(|| vec2((f >> 3 & 7) as f32 - 3.5, (f & 7) as f32 - 3.5) / 8.0) }
    /// Opens a cell for the way through a gate, which passes at this place.
    pub(crate) fn open_gate(&mut self, c: usize, at: Vec2) {
        let d = ((at - self.center(c)) * 8.0 + 3.5).round().clamp(Vec2::ZERO, Vec2::splat(7.0));
        self.fence[c] = 0x40 | (d.x as u8) << 3 | d.y as u8;
    }
    #[inline] pub fn inside(&self, p: Vec2) -> bool { p.x >= 0.0 && p.y >= 0.0 && p.x < self.w as f32 && p.y < self.h as f32 }
    #[inline] pub fn mark(&mut self, c: usize, bits: u8) {
        let (x, y) = (c % self.w, c / self.w);
        self.dirty[(y / CHUNK) * self.w.div_ceil(CHUNK) + x / CHUNK] |= bits;
    }
    /// Marks the cell and, when it sits on a border, the neighbouring blocks that blend with it.
    pub fn mark_wide(&mut self, c: usize, bits: u8) {
        let (x, y) = self.xy(c);
        for (dx, dy) in [(0, 0), (-2, 0), (2, 0), (0, -2), (0, 2)] {
            if let Some(i) = self.idx(x + dx, y + dy) { self.mark(i, bits); }
        }
    }

    /// Ground elevation at any point, interpolated between cell centres.
    pub fn ground(&self, p: Vec2) -> f32 {
        let (x, y) = ((p.x - 0.5).clamp(0.0, self.w as f32 - 1.001), (p.y - 0.5).clamp(0.0, self.h as f32 - 1.001));
        let (i, j) = (x as usize, y as usize);
        let (u, v) = (x - i as f32, y - j as f32);
        let c = j * self.w + i;
        lerp(lerp(self.height[c], self.height[c + 1], u), lerp(self.height[c + self.w], self.height[c + self.w + 1], u), v)
    }
    #[inline] pub fn is_water(&self, c: usize) -> bool { self.water[c] > self.height[c] }
    /// How many of the eight cells around lie under water.
    pub fn shores(&self, c: usize) -> usize { self.neighbors8(c).filter(|&n| self.depth(n) > 0.02).count() }
    /// Whether something is built right beside a cell.
    pub fn by_house(&self, c: usize) -> bool { self.neighbors4(c).any(|n| self.occ[n] != 0) }
    /// Whether a place is on a road, or on the way across the corner between two cells of a road that touch only there:
    /// bridges run from corner to corner as well.
    pub fn on_road(&self, p: Vec2) -> bool {
        let c = self.cell(p);
        if self.road[c] != 0 { return true; }
        let (x, y) = self.xy(c);
        let (u, v) = (p.x - x as f32 - 0.5, p.y - y as f32 - 0.5);
        if u.abs() + v.abs() < 0.45 { return false; }
        let road = |dx: i32, dy: i32| self.idx(x + dx, y + dy).is_some_and(|n| self.road[n] != 0);
        road(if u > 0.0 { 1 } else { -1 }, 0) && road(0, if v > 0.0 { 1 } else { -1 })
    }
    /// Standing plus flood water above the ground.
    #[inline] pub fn depth(&self, c: usize) -> f32 { (self.water[c] - self.height[c]).max(0.0) + self.flood[c] }
    /// Elevation of whatever a boat or a foot would rest on.
    #[inline] pub fn surface(&self, c: usize) -> f32 { self.height[c].max(self.water[c]) + self.flood[c] }
    /// Steepest height difference to a direct neighbour.
    pub fn slope(&self, c: usize) -> f32 {
        let (x, y) = self.xy(c);
        let h = self.height[c];
        [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter_map(|&(a, b)| self.idx(x + a, y + b)).map(|n| (self.height[n] - h).abs()).fold(0.0, f32::max)
    }
    /// How steep the way over a cell is for feet and wheels: the bed of a river does not count, its water does.
    pub fn pitch(&self, c: usize) -> f32 { let h = self.surface(c); self.neighbors4(c).map(|n| (self.surface(n) - h).abs()).fold(0.0, f32::max) }
    #[inline] pub fn celsius(&self, c: usize) -> f32 { self.temp[c] as f32 * 0.25 - 22.0 }
    #[inline] pub fn biome(&self, c: usize) -> Biome { Biome::from_u8(self.biome[c]) }
    /// Visits cells whose centres lie within `r` of `p`, in row order. The closure gets the index and the distance.
    pub fn disc(&self, p: Vec2, r: f32) -> Vec<(usize, f32)> {
        let mut v = Vec::with_capacity((r * r * 3.3) as usize + 4);
        let (x0, x1) = ((p.x - r).floor().max(0.0) as i32, (p.x + r).ceil().min(self.w as f32 - 1.0) as i32);
        let (y0, y1) = ((p.y - r).floor().max(0.0) as i32, (p.y + r).ceil().min(self.h as f32 - 1.0) as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = vec2(x as f32 + 0.5, y as f32 + 0.5).distance(p);
                if d <= r { v.push((y as usize * self.w + x as usize, d)); }
            }
        }
        v
    }
    #[inline] pub fn neighbors4(&self, c: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.xy(c);
        [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().filter_map(move |(a, b)| self.idx(x + a, y + b))
    }
    #[inline] pub fn neighbors8(&self, c: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.xy(c);
        [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().filter_map(move |(a, b)| self.idx(x + a, y + b))
    }

    /// Recomputes the biome from climate, height and water. Called after the land changes.
    pub fn classify(&mut self, c: usize) {
        let (h, t, m) = (self.height[c], self.celsius(c), self.moist[c] as f32 / 255.0);
        let (x, y) = self.xy(c);
        let n = hash01(x, y, 77) - 0.5;
        let near_sea = || self.disc(self.center(c), 2.3).iter().any(|&(i, _)| self.water[i] == 0.0);
        let s = self.slope(c);
        let b = if self.is_water(c) {
            if self.water[c] == 0.0 { if h < -5.0 { Biome::Deep } else { Biome::Sea } }
            else if self.flow[c] != [0, 0] { Biome::River } else { Biome::Lake }
        } else if self.biome[c] == Biome::Ash as u8 && self.fert[c] < 60 { Biome::Ash }
        else if h < 0.75 + n * 0.5 && s < 0.5 && t > -4.0 && near_sea() { Biome::Beach }
        else if t < -7.0 + n * 2.0 && s < 1.6 { Biome::Snow }
        else if s > 1.05 + n * 0.3 || h > 18.5 + n * 4.0 { Biome::Rock }
        else if t < -0.5 + n { Biome::Tundra }
        else if m > 0.74 + n * 0.1 && s < 0.18 && h < 6.0 && t > 3.0 { Biome::Swamp }
        else if t < 6.0 + n { if m > 0.36 + n * 0.1 { Biome::Taiga } else { Biome::Steppe } }
        else if t < 18.5 + n { if m > 0.52 + n * 0.1 { Biome::Forest } else if m > 0.30 + n * 0.06 { Biome::Meadow } else { Biome::Steppe } }
        else if m > 0.64 + n * 0.1 { Biome::Jungle }
        else if m > 0.42 + n * 0.08 { Biome::Meadow }
        else if m > 0.25 + n * 0.06 { Biome::Savanna }
        else { Biome::Desert };
        self.biome[c] = b as u8;
    }
    /// Whether a wood is still thick enough here to lose a tree: those who fell leave half of it, so that it seeds itself anew.
    pub fn thick(&self, c: usize) -> bool {
        let (x, y) = ((c % self.w) as i32, (c / self.w) as i32);
        let mut n = 0;
        for dy in -2..=2 { for dx in -2..=2 {
            let (u, v) = (x + dx, y + dy);
            if u >= 0 && v >= 0 && u < self.w as i32 && v < self.h as i32 { let t = self.tree[v as usize * self.w + u as usize]; n += (t != 0 && t != Tree::Dead as u8) as i32; }
        } }
        n as f32 > (self.natural_tree(c).1 * 12.5).max(1.5)
    }
    /// Species that would naturally grow in the cell, with the share of cells it covers.
    pub fn natural_tree(&self, c: usize) -> (Tree, f32) {
        let (x, y) = self.xy(c);
        let k = hash01(x, y, 991);
        let near_water = self.moist[c] > 165;
        match self.biome(c) {
            Biome::Forest => (if near_water && k < 0.12 { Tree::Willow } else if k < 0.30 { Tree::Birch } else if k < 0.42 { Tree::Pine } else { Tree::Oak }, 0.70),
            Biome::Taiga => (if k < 0.12 { Tree::Birch } else { Tree::Pine }, 0.66),
            Biome::Jungle => (if k < 0.18 { Tree::Palm } else { Tree::Jungle }, 0.74),
            Biome::Swamp => (if k < 0.6 { Tree::Willow } else { Tree::Birch }, 0.20),
            Biome::Meadow => (if near_water && k < 0.5 { Tree::Willow } else if k < 0.7 { Tree::Oak } else { Tree::Birch }, 0.045),
            Biome::Savanna => (Tree::Acacia, 0.05),
            Biome::Steppe => (if k < 0.5 { Tree::Birch } else { Tree::Oak }, 0.008),
            Biome::Tundra => (Tree::Pine, 0.02),
            Biome::Desert => (if self.moist[c] > 60 { Tree::Palm } else { Tree::Cactus }, 0.012),
            Biome::Beach => (if self.celsius(c) > 17.0 { Tree::Palm } else { Tree::None }, 0.035),
            _ => (Tree::None, 0.0),
        }
    }
    /// How lush the ground cover gets when left alone, `0..255`.
    pub fn natural_grass(&self, c: usize) -> u8 {
        let m = self.moist[c] as f32 / 255.0;
        let f = 0.35 + 0.65 * self.fert[c] as f32 / 255.0;
        (match self.biome(c) {
            Biome::Meadow => 235.0, Biome::Forest => 190.0, Biome::Jungle => 215.0, Biome::Swamp => 180.0, Biome::Taiga => 135.0,
            Biome::Savanna => 150.0, Biome::Steppe => 160.0, Biome::Tundra => 80.0, Biome::Beach => 18.0, Biome::Desert => 8.0,
            Biome::Rock => 26.0, _ => 0.0,
        } * (0.6 + 0.4 * m) * f) as u8
    }
}
