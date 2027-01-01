//! Plain data describing everything that lives, stands or moves in the world.
use crate::chronicle::{Cause, Peril};
use crate::culture::{Culture, Known, Tech};
use crate::util::Id;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Simulation steps per second at normal speed.
pub const TICKS_PER_SEC: f32 = 10.0;
/// Steps in one year; a season lasts a quarter of it.
pub const YEAR: u64 = 600;
/// Real seconds from one sunrise to the next, whatever the speed of time.
pub const DAY_SECONDS: f32 = 200.0;

pub mod tr {
    pub const BRAVE: u16 = 1; pub const TIMID: u16 = 2; pub const DILIGENT: u16 = 4; pub const LAZY: u16 = 8;
    pub const CLEVER: u16 = 16; pub const KIND: u16 = 32; pub const CRUEL: u16 = 64; pub const AMBITIOUS: u16 = 128;
    pub const GREEDY: u16 = 256; pub const DEVOUT: u16 = 512; pub const HARDY: u16 = 1024; pub const FRAIL: u16 = 2048;
    pub const CHARMING: u16 = 4096; pub const CURIOUS: u16 = 8192; pub const WRATHFUL: u16 = 16384; pub const CALM: u16 = 32768;
    /// Traits that cannot live in one person.
    pub const OPPOSED: [(u16, u16); 5] = [(BRAVE, TIMID), (DILIGENT, LAZY), (KIND, CRUEL), (HARDY, FRAIL), (WRATHFUL, CALM)];
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Job { None, Farmer, Forager, Hunter, Fisher, Herder, Woodcutter, Miner, Builder, Smith, Artisan, Trader, Scholar, Healer, Soldier, Leader }
pub const JOBS: usize = 16;
impl Job {
    pub const ALL: [Job; JOBS] = [Job::None, Job::Farmer, Job::Forager, Job::Hunter, Job::Fisher, Job::Herder, Job::Woodcutter, Job::Miner,
        Job::Builder, Job::Smith, Job::Artisan, Job::Trader, Job::Scholar, Job::Healer, Job::Soldier, Job::Leader];
}

/// What a body is visibly doing.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Act { #[default] Stand, Walk, Run, Carry, Chop, Dig, Hammer, Hoe, Fish, Talk, Pray, Fight, Shoot, Sail, Fall, Graze, Lie }

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Good { Food, Wood, Stone, Ore, Tools, Wares }
pub const GOODS: usize = 6;
impl Good { pub const ALL: [Good; GOODS] = [Good::Food, Good::Wood, Good::Stone, Good::Ore, Good::Tools, Good::Wares]; }

/// The errand a person is currently on.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Plan { #[default] None, Stroll, Sleep, Work, Haul, Fight, Flee, Party, Join, Trade, Meet, Pray, Douse, /** Through a river, because there is no other way. */ Swim, /** Fishing out on the water, from a boat. */ Net, /** By train to another town and back, see [`crate::rail::ride`]. */ Ride, /** Home over the sea, in a boat made of driftwood. */ Raft }
impl Plan {
    /// Whoever is about this takes a boat where the water is deep.
    pub fn sails(self) -> bool { matches!(self, Plan::Trade | Plan::Net | Plan::Raft) }
}

/// Lines of a personal life story.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Life { Born, Married, Child, Moved, Founded, Crowned, Fought, Slew, Survived(Peril), Widowed, Genius, Healed }

#[derive(Clone, Serialize, Deserialize)]
pub struct Person {
    pub pos: Vec2,
    pub prev: Vec2,
    /// Where the last picture showed them; lets the viewer glide between pictures.
    #[serde(skip)]
    pub seen: Vec2,
    pub dir: Vec2,
    pub born: i64,
    pub seed: u32,
    /// Family line, inherited; two people with the same line share a surname.
    pub line: u32,
    pub female: bool,
    pub culture: Culture,
    pub town: Id,
    pub home: Id,
    pub mother: Id,
    pub father: Id,
    pub spouse: Id,
    pub kids: Vec<Id>,
    pub born_kids: u8,
    pub job: Job,
    pub traits: u16,
    pub hp: f32,
    pub hunger: f32,
    pub tired: f32,
    pub mood: f32,
    /// 0 healthy; otherwise ticks of illness left.
    pub sick: u16,
    pub immune_until: u64,
    /// Accumulated radiation.
    pub dose: f32,
    pub plan: Plan,
    pub stage: u8,
    pub cell: u32,
    pub goal: Id,
    pub until: u64,
    pub path: Vec<u32>,
    pub load: Option<(Good, f32)>,
    pub party: Id,
    pub inside: bool,
    pub act: Act,
    pub renown: u16,
    pub kills: u16,
    /// Wealth in personal hands; decides guild elections.
    pub purse: f32,
    pub story: Vec<(u32, Life)>,
    pub favourite: bool,
}
impl Person {
    #[inline] pub fn is(&self, t: u16) -> bool { self.traits & t != 0 }
    #[inline] pub fn age(&self, now: u64) -> f32 { (now as i64 - self.born) as f32 / YEAR as f32 }
    pub fn name(&self) -> String { self.culture.person_name(self.seed, self.female) }
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Beast { Deer, Bison, Goat, Boar, Wolf, Bear, Sheep, Cattle, Horse }
impl Beast {
    pub const ALL: [Beast; 9] = [Beast::Deer, Beast::Bison, Beast::Goat, Beast::Boar, Beast::Wolf, Beast::Bear, Beast::Sheep, Beast::Cattle, Beast::Horse];
    pub fn hunter(self) -> bool { matches!(self, Beast::Wolf | Beast::Bear) }
    pub fn tame(self) -> bool { matches!(self, Beast::Sheep | Beast::Cattle | Beast::Horse) }
    pub fn meat(self) -> f32 { match self { Beast::Bison | Beast::Cattle => 60.0, Beast::Horse => 48.0, Beast::Bear => 42.0, Beast::Wolf => 12.0, Beast::Sheep | Beast::Goat => 28.0, _ => 38.0 } }
    pub fn speed(self) -> f32 { match self { Beast::Deer | Beast::Horse => 0.24, Beast::Wolf => 0.29, Beast::Goat => 0.18, Beast::Boar => 0.17, Beast::Bear => 0.22, Beast::Bison => 0.16, _ => 0.12 } }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Animal {
    pub kind: Beast,
    pub pos: Vec2,
    pub prev: Vec2,
    #[serde(skip)]
    pub seen: Vec2,
    pub dir: Vec2,
    pub goal: Vec2,
    pub born: i64,
    pub food: f32,
    pub hp: f32,
    pub seed: u32,
    /// Town that owns it, for livestock.
    pub town: Id,
    /// Animals sharing a herd number stay together.
    pub herd: u32,
    pub until: u64,
    pub run: bool,
    pub act: Act,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Kind { Hall, House, Granary, Smithy, Craft, Market, Barracks, Shrine, School, Dock, Mine, Mill, Tower, Wall, Gate, Factory, Monument, /** The great work of a people. There is one of each in the world at most. */ Wonder, /** Beside the tracks. */ Station }
impl Kind {
    pub const ALL: [Kind; 19] = [Kind::Hall, Kind::House, Kind::Granary, Kind::Smithy, Kind::Craft, Kind::Market, Kind::Barracks, Kind::Shrine, Kind::School,
        Kind::Dock, Kind::Mine, Kind::Mill, Kind::Tower, Kind::Wall, Kind::Gate, Kind::Factory, Kind::Monument, Kind::Wonder, Kind::Station];
    /// Pieces of a town wall.
    pub fn barrier(self) -> bool { matches!(self, Kind::Wall | Kind::Tower | Kind::Gate) }
    /// Half of the ground side, in cells.
    pub fn half(self) -> f32 {
        match self { Kind::Hall => 1.5, Kind::House => 0.95, Kind::Granary | Kind::Smithy | Kind::Craft | Kind::Shrine | Kind::Mill | Kind::Mine | Kind::Dock | Kind::Station => 1.05, Kind::Market | Kind::Barracks | Kind::School => 1.4,
            Kind::Factory => 1.6, Kind::Tower => 0.6, Kind::Wall | Kind::Gate => 0.5, Kind::Monument => 0.9, Kind::Wonder => 2.4 }
    }
    /// Walls of a finished building as seen from above: how far their middle lies before that of its ground, and half their depth
    /// and width. `None` for whatever one walks over, under or through.
    pub fn walls(self) -> Option<(f32, Vec2)> {
        Some(match self {
            Kind::House => (-0.06, vec2(0.65, 0.77)), Kind::Hall => (-0.12, vec2(1.01, 1.15)), Kind::Granary => (0.0, vec2(0.66, 0.74)), Kind::Smithy => (-0.30, vec2(0.51, 0.75)), Kind::Craft => (-0.18, vec2(0.60, 0.80)),
            Kind::Barracks => (-0.50, vec2(0.55, 1.20)), Kind::Shrine => (-0.25, vec2(0.48, 0.65)), Kind::School => (-0.25, vec2(0.78, 1.05)), Kind::Mine => (-0.35, vec2(0.66, 0.90)), Kind::Mill => (0.0, vec2(0.50, 0.50)),
            Kind::Tower => (0.0, vec2(0.48, 0.48)), Kind::Factory => (-0.15, vec2(0.98, 1.23)), Kind::Monument => (0.0, vec2(0.53, 0.53)), Kind::Station => (-0.30, vec2(0.52, 1.00)),
            Kind::Market | Kind::Dock | Kind::Wall | Kind::Gate | Kind::Wonder => return None,
        })
    }
    /// Years a ruin of it can still be seen.
    pub fn lasts(self, epoch: u8) -> u8 { [9, 16, 34, 40, 44][epoch as usize & 7] + match self { Kind::Monument => 60, Kind::Wonder => 160, _ => 0 } }
    /// Wood, stone and labour (ticks) needed.
    pub fn cost(self, epoch: u8) -> (f32, f32, f32) {
        let e = epoch as f32;
        let (w, s, l) = match self {
            Kind::Hall => (18.0, 8.0, 420.0), Kind::House => (8.0, 1.5, 200.0), Kind::Granary => (11.0, 4.0, 240.0), Kind::Smithy => (8.0, 9.0, 260.0), Kind::Craft => (11.0, 3.0, 250.0),
            Kind::Market => (12.0, 6.0, 280.0), Kind::Barracks => (13.0, 9.0, 320.0), Kind::Shrine => (7.0, 11.0, 320.0), Kind::School => (11.0, 11.0, 360.0), Kind::Dock => (15.0, 2.0, 240.0),
            Kind::Mine => (9.0, 2.0, 220.0), Kind::Mill => (13.0, 6.0, 280.0), Kind::Tower => (3.0, 10.0, 220.0), Kind::Wall => (0.5, 3.0, 60.0), Kind::Gate => (3.0, 5.0, 110.0),
            Kind::Factory => (14.0, 24.0, 460.0), Kind::Monument => (2.0, 18.0, 520.0), Kind::Wonder => (60.0, 70.0, 17000.0), Kind::Station => (12.0, 12.0, 300.0),
        };
        // Brick, iron and concrete take over from timber.
        (w * [1.0, 1.1, 1.0, 0.7, 0.5][epoch.min(4) as usize], s * (0.35 + e * 0.45), l * (1.0 + e * 0.12))
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Building {
    pub kind: Kind,
    pub town: Id,
    pub pos: Vec2,
    /// Orientation in radians; the front faces this way.
    pub angle: f32,
    pub culture: Culture,
    pub epoch: u8,
    pub seed: u16,
    /// Construction progress `0..1`.
    pub done: f32,
    pub hp: f32,
    pub fire: f32,
    pub tenants: u8,
    /// Years since it was abandoned; 0 while in use.
    pub ruin: u8,
    pub since: u64,
}
impl Building {
    #[inline] pub fn ready(&self) -> bool { self.done >= 1.0 && self.ruin == 0 }
    pub fn room(&self) -> u8 { if self.kind != Kind::House { return 0; } match self.culture { Culture::Tazgar => 6 + self.epoch, _ => [5, 6, 7, 9, 12][self.epoch as usize & 7] } }
}

/// A tended patch of ground, irregular like real strips of land.
#[derive(Clone, Serialize, Deserialize)]
pub struct Field { pub town: Id, pub cells: Vec<u32>, pub pos: Vec2, pub grown: f32, pub sown: bool, pub worked: u64, pub idle: u8 }

#[derive(Clone, Serialize, Deserialize)]
pub struct Town {
    pub name: String,
    pub culture: Culture,
    pub state: Id,
    pub pos: Vec2,
    pub founded: u64,
    pub people: Vec<Id>,
    pub buildings: Vec<Id>,
    pub fields: Vec<Id>,
    pub stock: [f32; GOODS],
    pub wealth: f32,
    pub jobs: [u16; JOBS],
    pub want: [u16; JOBS],
    pub radius: f32,
    pub angle: f32,
    pub epoch: u8,
    pub mood: f32,
    pub unrest: f32,
    /// Fear left by catastrophes and gratitude left by miracles, both fading over years.
    pub dread: f32,
    pub awe: f32,
    pub scar: Option<Peril>,
    /// Average hunger of the inhabitants, 0..1.
    pub hunger: f32,
    pub next_plan: u64,
    pub claimed: u64,
    pub ruler: Id,
    /// Food gathered and eaten during the running year and the last full one.
    pub food_in: [f32; 2],
    pub food_out: [f32; 2],
    pub near: Vec<Id>,
    pub near_at: u64,
    pub walled: bool,
    pub shore: Vec<u32>,
    pub quarry: Vec<u32>,
    pub sick: u16,
    pub famine: bool,
    /// Ticks an enemy has held the centre unopposed.
    pub held: u16,
    pub blight: f32,
    pub blessed: u64,
    pub inspired: u64,
    pub discord: u64,
    /// Milk, wool and meat waiting to be collected from the herds.
    pub milk: f32,
    pub herd: u16,
    pub alarm: u64,
    pub settled: u64,
    /// Wall pieces and road cells still to be laid.
    pub ring: Vec<(Vec2, f32, Kind)>,
    pub roadwork: Vec<(u32, u8)>,
    pub stats_dead: u32,
    /// The whole camp is on its way to a new place.
    pub moving: bool,
}
impl Town {
    /// Timber that may go into a wall in place of stone: all of it where there are no rocks, elsewhere what is left over.
    pub fn spare_timber(&self) -> f32 { let wood = self.stock[Good::Wood as usize]; if self.quarry.is_empty() { wood } else { (wood - 40.0 - self.people.len() as f32 * 0.5).max(0.0) } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pact { None, Truce, Trade, Ally }

#[derive(Clone, Serialize, Deserialize)]
pub struct Relation {
    pub with: Id,
    /// Sum of memories and circumstances, roughly `-100..100`.
    pub opinion: f32,
    pub pact: Pact,
    pub until: u64,
    /// Things that were done and are remembered.
    pub memory: Vec<(Cause, f32)>,
    pub goodwill: f32,
    pub trade: f32,
    pub border: f32,
    /// Neighbours both of them fear or hate.
    pub common: f32,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct State {
    pub name: String,
    pub culture: Culture,
    /// Index into the palette of banner colours.
    pub hue: u8,
    pub emblem: u16,
    pub capital: Id,
    pub leader: Id,
    pub towns: Vec<Id>,
    pub known: Known,
    pub learning: Option<Tech>,
    pub study: f32,
    pub epoch: u8,
    pub founded: u64,
    pub relations: Vec<Relation>,
    pub weariness: f32,
    pub stability: f32,
    pub people: u32,
    /// Years spent with too few people to keep the current age going.
    pub decline: f32,
    /// When it was founded or last came apart.
    pub broken: u64,
    pub next_plan: u64,
    pub reign: u64,
    /// Shared horror after a weapon of the gods; suppresses wars while it lasts.
    pub horror: f32,
    /// Living children of the ruler, eldest first, and the family that holds the throne.
    pub heirs: Vec<Id>,
    pub line: u32,
    /// Most towns it ever held; tells how great a fall is.
    pub peak: u16,
}
impl State {
    /// The age their weapons come from. Whoever has never heard of gunpowder goes to war with bows and swords, even with steam at home.
    pub fn arms(&self) -> u8 { if self.epoch >= 3 && !self.known.has(Tech::Powder) { 2 } else { self.epoch } }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct War { pub a: Id, pub b: Id, pub since: u64, pub cause: Cause, pub over: Id, pub score: f32, pub dead: [u32; 2], pub calm: u64 }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Errand { Conquer, Raid, Defend, Settle, Move, Refuge, Home, Scout }

/// A group travelling together: army, raiders, settlers or refugees.
#[derive(Clone, Serialize, Deserialize)]
pub struct Party {
    pub errand: Errand,
    pub state: Id,
    pub from: Id,
    pub town: Id,
    pub cell: u32,
    pub men: Vec<Id>,
    pub start: u32,
    pub pos: Vec2,
    pub dir: Vec2,
    pub path: Vec<u32>,
    pub since: u64,
    pub mustered: bool,
    pub fighting: u16,
    pub loot: f32,
    pub afloat: bool,
    pub stuck: u8,
    /// Fallen in the current battle.
    pub lost: u32,
    pub quiet: u16,
}

/// Lives and houses a calamity has taken so far. Both share one number, so worlds saved before houses were counted still open.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Toll(u32);
impl Toll {
    pub fn add(&mut self, dead: u32, ruins: u32) { self.0 = (self.ruins() + ruins).min(0xffff) << 16 | (self.dead() + dead).min(0xffff); }
    pub fn dead(self) -> u32 { self.0 & 0xffff }
    pub fn ruins(self) -> u32 { self.0 >> 16 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sky { Rain, Storm, Snow, Ash }
#[derive(Clone, Serialize, Deserialize)]
pub struct Cloud { pub kind: Sky, pub pos: Vec2, pub vel: Vec2, pub r: f32, pub power: f32, pub age: u32, pub life: u32, pub divine: bool }

/// Calamities that act over many ticks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Hazard {
    Tornado { pos: Vec2, vel: Vec2, r: f32, age: u32, life: u32, fire: f32, dead: Toll },
    Quake { pos: Vec2, axis: Vec2, power: f32, age: u32, dead: Toll, sea: bool },
    Volcano { pos: Vec2, age: u32, r: f32, peak: f32, erupt: u32, next: u64, dead: Toll, base: f32 },
    Meteor { pos: Vec2, r: f32, fuse: u32 },
    Bomb { pos: Vec2, fuse: u32, atom: bool, r: f32 },
    Blast { pos: Vec2, r: f32, front: f32, atom: bool, dead: Toll },
    Wave { pos: Vec2, front: f32, reach: f32, power: f32, dead: Toll },
    Beam { pos: Vec2, to: Vec2, age: u32, dead: Toll },
    Fallout { pos: Vec2, vel: Vec2, r: f32, age: u32, power: f32 },
    /// A region without rain. `left` runs out by itself, and faster when it does rain.
    Drought { pos: Vec2, r: f32, age: u32, left: f32, /** How much of it was taken away by rain. */ rained: f32, dead: Toll },
    /// Water that wells up out of the ground for `left` more ticks.
    Surge { pos: Vec2, r: f32, left: u32 },
}
impl Hazard {
    /// Where it is, or where it strikes.
    pub fn pos(&self) -> Vec2 {
        match self {
            Hazard::Beam { to, .. } => *to,
            Hazard::Tornado { pos, .. } | Hazard::Quake { pos, .. } | Hazard::Volcano { pos, .. } | Hazard::Meteor { pos, .. } | Hazard::Bomb { pos, .. } | Hazard::Blast { pos, .. } | Hazard::Wave { pos, .. } | Hazard::Fallout { pos, .. } | Hazard::Drought { pos, .. } | Hazard::Surge { pos, .. } => *pos,
        }
    }
}

/// Momentary happenings for the eye and the ear. Never affects the simulation and is not saved.
#[derive(Clone, Copy, Debug)]
pub enum Fx {
    Hit(Vec2), Arrow(Vec2, Vec2), Shot(Vec2, Vec2), Cannon(Vec2, Vec2), Built(Vec2, f32), Fell(Vec2, u8), Splash(Vec2, f32), Lightning(Vec2), Ignite(Vec2),
    Steam(Vec2), Crash(Vec2, f32), Impact(Vec2, f32), Flash(Vec2, f32), Atom(Vec2, f32), Bless(Vec2, f32, u8), Curse(Vec2, f32, u8), Birth(Vec2), Death(Vec2), Cheer(Vec2), LavaBomb(Vec2, Vec2),
    Tremor(Vec2, f32), Coin(Vec2), Wed(Vec2), Epoch(Vec2, u8), Whirl(Vec2), /** Sleepers and rails are laid. */ Rail(Vec2),
    /** A bomb falls from an airship above the first place, so high above the sea, onto the second. */ Shell(Vec2, Vec2, f32),
    /** A hull full of gas strikes the ground. */ Burst(Vec2, f32),
}
