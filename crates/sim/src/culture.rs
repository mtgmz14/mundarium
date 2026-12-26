//! The four peoples. Differences here are rules of behaviour, not just numbers: what they eat, where they
//! settle, how they build, what starts their wars and how their states fall apart.
use crate::map::{Biome, Map};
use crate::util::*;
use serde::{Deserialize, Serialize};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Culture { Halmar, Tazgar, Yrven, Skarn }

/// How a people chooses who rules, and therefore how its states break.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Rule {
    /// Eldest child inherits; without an heir the realm may split.
    Dynasty,
    /// The strongest leads; when a great khan dies, the horde divides.
    Horde,
    /// A council of elders; slow to act, never in a succession crisis.
    Council,
    /// The richest smith is elected; loyal while trade flows.
    Guild,
}

/// Shape of a settlement on the ground.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout { Streets, Rings, Scattered, Terraces }

pub struct Traits {
    pub rule: Rule,
    pub layout: Layout,
    /// Expected span of life in years.
    pub lifespan: f32,
    /// Children per couple and year relative to the average.
    pub fertility: f32,
    /// Age of a mother at her last child. Those who live long have children less often, but for many more years.
    pub bears: f32,
    /// Share of yearly opinion that is forgotten. Low values mean long grudges.
    pub forget: f32,
    /// Inclination to attack when a reason exists.
    pub aggression: f32,
    /// How many towns a state of this people can hold before distance breeds unrest.
    pub reach: f32,
    /// Speed of learning.
    pub learning: f32,
    /// Distance they like to keep between towns.
    pub spacing: f32,
    pub walk: f32,
    pub melee: f32,
    pub ranged: f32,
}

impl Culture {
    pub const ALL: [Culture; 4] = [Culture::Halmar, Culture::Tazgar, Culture::Yrven, Culture::Skarn];
    pub fn from_u8(v: u8) -> Culture { Self::ALL[(v & 3) as usize] }

    pub fn traits(self) -> &'static Traits {
        match self {
            // Farmers of the river plains: many children, granaries, roads, wars over land.
            Culture::Halmar => &Traits { rule: Rule::Dynasty, layout: Layout::Streets, lifespan: 58.0, fertility: 1.04, bears: 44.0, forget: 0.055, aggression: 0.85, reach: 9.0, learning: 1.0, spacing: 24.0, walk: 1.0, melee: 1.0, ranged: 0.9 },
            // Herders of the steppe: move when the grass is gone, raid when they are hungry.
            Culture::Tazgar => &Traits { rule: Rule::Horde, layout: Layout::Rings, lifespan: 54.0, fertility: 1.09, bears: 44.0, forget: 0.09, aggression: 1.45, reach: 5.5, learning: 0.80, spacing: 25.0, walk: 1.45, melee: 1.08, ranged: 1.15 },
            // Keepers of the forest: few, long-lived, never fell a living grove, never forgive those who do.
            Culture::Yrven => &Traits { rule: Rule::Council, layout: Layout::Scattered, lifespan: 84.0, fertility: 0.84, bears: 50.0, forget: 0.03, aggression: 0.60, reach: 7.0, learning: 0.94, spacing: 23.0, walk: 1.08, melee: 0.95, ranged: 1.55 },
            // Smiths of the mountains: hungry, walled in, rich in metal, with a long memory.
            Culture::Skarn => &Traits { rule: Rule::Guild, layout: Layout::Terraces, lifespan: 66.0, fertility: 1.06, bears: 44.0, forget: 0.018, aggression: 0.80, reach: 6.0, learning: 1.12, spacing: 23.0, walk: 0.92, melee: 1.3, ranged: 1.0 },
        }
    }

    /// How much this people would like to live on a cell, `0..1`.
    pub fn site(self, map: &Map, c: usize) -> f32 {
        let (f, g, h) = (map.fert[c] as f32 / 255.0, map.grass[c] as f32 / 255.0, map.height[c]);
        let t = map.celsius(c);
        let warm = smooth(-4.0, 3.0, t) * smooth(36.0, 28.0, t);
        let b = map.biome(c);
        warm * match self {
            Culture::Halmar => f * 1.15 * if matches!(b, Biome::Meadow | Biome::Forest | Biome::Swamp) { 1.0 } else { 0.8 },
            Culture::Tazgar => g * match b { Biome::Steppe => 1.5, Biome::Savanna => 1.35, Biome::Meadow => 0.95, Biome::Tundra => 0.7, Biome::Desert => 0.4, _ => 0.25 },
            Culture::Yrven => match b { Biome::Forest => 1.0, Biome::Taiga => 0.85, Biome::Jungle => 0.95, Biome::Swamp => 0.55, Biome::Meadow => 0.25, _ => 0.08 },
            // A valley with good soil below rock that is worth digging.
            Culture::Skarn => smooth(2.0, 7.0, h) * smooth(24.0, 15.0, h) * (0.45 + f * 0.40) + if map.ore[c] != 0 { 1.3 } else { 0.0 } + f * 0.25,
        }
    }

    pub fn person_name(self, seed: u32, female: bool) -> String {
        let mut r = Rng::new(seed as u64 ^ 0xaa55);
        let (a, b, f, x): (&[&str], &[&str], &[&str], &[&str]) = match self {
            Culture::Halmar => (&["Al", "Ber", "Dor", "El", "Hal", "Is", "Lor", "Mar", "Nel", "Or", "Ros", "Tam", "Vel", "Wen", "Jo", "Kas"], &["", "", "de", "li", "ma", "ri", "vi", "na"], &["a", "ena", "ina", "ia", "ela"], &["an", "en", "is", "or", "ric", "win"]),
            Culture::Tazgar => (&["Ba", "Che", "Du", "Ga", "Jo", "Kha", "Mu", "No", "Ot", "Qa", "Sa", "Ta", "Tu", "Ur", "Yes", "Zo"], &["", "ra", "ga", "lu", "ti", "sh"], &["khai", "lun", "ra", "sa", "ye"], &["gan", "dai", "kur", "mur", "tar", "zuk"]),
            Culture::Yrven => (&["Ae", "Cel", "Eli", "Fae", "Ily", "Lae", "Mire", "Ny", "Oro", "Syl", "Thae", "Uly", "Wyn", "Yv"], &["", "", "la", "re", "th", "ve"], &["wen", "riel", "ne", "lis", "ya"], &["dor", "las", "nor", "ven", "ion"]),
            Culture::Skarn => (&["Bro", "Dag", "Dur", "Gor", "Grim", "Hag", "Kor", "Mor", "Rag", "Skor", "Stur", "Thor", "Ulf", "Var"], &["", "", "ga", "ma", "ni", "da"], &["da", "hild", "na", "run", "ga"], &["din", "grim", "nar", "rik", "gar", "mund"]),
        };
        let end = if female { f } else { x };
        format!("{}{}{}", a[r.below(a.len())], b[r.below(b.len())], end[r.below(end.len())])
    }

    /// Surname carried by everyone of one line.
    pub fn family_name(self, line: u32) -> String {
        let mut r = Rng::new(line as u64 ^ 0x1234_5678);
        let (a, b): (&[&str], &[&str]) = match self {
            Culture::Halmar => (&["Ald", "Bram", "Cor", "Dorn", "Esk", "Fair", "Hol", "Lin", "Mar", "Nor", "Oak", "Red", "Sel", "Thor", "Wal", "Wick"], &["bury", "combe", "er", "field", "ley", "low", "man", "mere", "ric", "son", "well"]),
            Culture::Tazgar => (&["Ar", "Bor", "Chag", "Dar", "Ils", "Kar", "Mon", "Nog", "Or", "Sul", "Tem", "Ulus", "Yag"], &["agat", "bai", "chin", "dan", "gol", "jin", "lar", "tai", "ur"]),
            Culture::Yrven => (&["Ash", "Brook", "Dew", "Elder", "Fern", "Hazel", "Leaf", "Moss", "Rain", "Rowan", "Silver", "Thorn", "Willow"], &["bough", "fall", "glade", "light", "root", "shade", "song", "wake", "whisper"]),
            Culture::Skarn => (&["Black", "Bronze", "Coal", "Deep", "Flint", "Grey", "Hammer", "Iron", "Rune", "Salt", "Slate", "Stone", "Under"], &["anvil", "beard", "brow", "delve", "fist", "forge", "gate", "hand", "helm", "vein"]),
        };
        format!("{}{}", a[r.below(a.len())], b[r.below(b.len())])
    }

    pub fn place_name(self, seed: u32) -> String {
        let mut r = Rng::new(seed as u64 ^ 0x77aa);
        let (a, m, b): (&[&str], &[&str], &[&str]) = match self {
            Culture::Halmar => (&["Alder", "Ash", "Bel", "Bram", "Cor", "Cress", "Dal", "Elm", "Ember", "Fal", "Hal", "Hart", "Jor", "Kes", "Lark", "Lin", "Marl", "Mel", "Nor", "Old", "Pel", "Quill", "Ros", "Sel", "Stan", "Thorn", "Tor", "Upp", "Ves", "Wex", "Wil",
                "Ard", "Birch", "Cald", "Dray", "East", "Gil", "Hazel", "Ivel", "Ken", "Lam", "Moss", "Nether", "Oak", "Pem", "Rush", "Sher", "Tam", "Wal", "Whit", "Yew"], &["", "", "a", "e", "i", "en"],
                &["ford", "mar", "ton", "wick", "holm", "by", "sted", "dale", "mere", "bridge", "field", "haven", "hurst", "stow", "worth", "well"]),
            Culture::Tazgar => (&["Akm", "Alt", "Bar", "Bek", "Chag", "Dar", "Dzun", "Erd", "Gur", "Ils", "Jal", "Kar", "Kesh", "Khur", "Kyz", "Nog", "Oir", "Ork", "Qad", "Sar", "Sham", "Tab", "Tar", "Tem", "Tog", "Ulan", "Urg", "Yar", "Zam",
                "Arag", "Bat", "Chim", "Dash", "Elt", "Han", "Irt", "Jur", "Merk", "Nar", "Suk", "Tul", "Turg", "Us", "Zhar"], &["", "a", "u", "o"],
                &["dai", "gan", "khot", "gur", "tash", "zar", "bulak", "tai", "bash", "kent", "kul", "mir", "sarai", "tau"]),
            Culture::Yrven => (&["Ael", "Bryn", "Cael", "Cer", "Dyf", "Eir", "Elw", "Fael", "Fen", "Glyn", "Gwyl", "Hel", "Ilm", "Llyr", "Lor", "Myr", "Naer", "Nim", "Orl", "Oth", "Pen", "Rhos", "Sil", "Tal", "Ven", "Yth",
                "Aer", "Cory", "Drys", "Esyl", "Fir", "Gael", "Ith", "Kel", "Mael", "Nant", "Oel", "Ryn", "Tyl", "Una", "Wen"], &["", "a", "e", "ia", "y"],
                &["dwen", "lith", "mor", "ros", "thel", "vanna", "wyn", "nor", "gwen", "loth", "meth", "nael", "rhil", "saen", "veth"]),
            Culture::Skarn => (&["Bal", "Bolm", "Brak", "Drav", "Dun", "Eld", "Fjal", "Garn", "Grim", "Ham", "Hrod", "Jarn", "Kald", "Kol", "Krag", "Lund", "Mol", "Orn", "Rand", "Rok", "Skar", "Stal", "Steg", "Thrum", "Ulv", "Vard",
                "Aln", "Bjar", "Dorn", "Eik", "Fros", "Geir", "Hvit", "Isen", "Jot", "Kvern", "Lang", "Mjor", "Odr", "Rag", "Sig", "Svar", "Tyr", "Vind"], &["", "", "a", "u"],
                &["berg", "dal", "fast", "gard", "heim", "holt", "nir", "stad", "tind", "borg", "fell", "haug", "mark", "ness", "skog", "vik", "voll"]),
        };
        format!("{}{}{}", a[r.below(a.len())], m[r.below(m.len())], b[r.below(b.len())])
    }
}

/// How easily two names are mixed up: 0 not at all, 1 when they begin alike, 2 when no more than two letters set them apart,
/// 3 when they are the same.
pub fn alike(a: &str, b: &str) -> u8 {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut slant = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() { let old = row[j + 1]; row[j + 1] = (old + 1).min(row[j] + 1).min(slant + (x != y) as usize); slant = old; }
    }
    match row[b.len()] { 0 => 3, 1 | 2 => 2, _ => (a.len() > 2 && b.len() > 2 && a[..3] == b[..3]) as u8 }
}

/// Ages of a civilisation. A people can fall back when too few remain to keep the knowledge alive.
pub const EPOCHS: usize = 5;

/// Things a state can learn, in the order of [`TECHS`].
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub enum Tech {
    Farming, Herding, Pottery, Carpentry, Healing,
    Bronze, Wheel, Writing, Sailing, Masonry,
    Iron, Rotation, Mills, Law, Medicine,
    Powder, Printing, Banking, Bastions, Navigation,
    Steam, Factories, Fertiliser, Vaccines, Railways,
    Telegraph, Electricity, Airships,
}
impl Tech {
    /// What has to be known already, besides most of the age before.
    pub fn needs(self) -> &'static [Tech] {
        match self { Tech::Telegraph => &[Tech::Railways], Tech::Electricity => &[Tech::Steam, Tech::Factories, Tech::Telegraph], Tech::Airships => &[Tech::Electricity], _ => &[] }
    }
    pub const ALL: [Tech; 28] = [Tech::Farming, Tech::Herding, Tech::Pottery, Tech::Carpentry, Tech::Healing, Tech::Bronze, Tech::Wheel, Tech::Writing, Tech::Sailing, Tech::Masonry, Tech::Iron, Tech::Rotation, Tech::Mills, Tech::Law, Tech::Medicine, Tech::Powder, Tech::Printing, Tech::Banking, Tech::Bastions, Tech::Navigation, Tech::Steam, Tech::Factories, Tech::Fertiliser, Tech::Vaccines, Tech::Railways, Tech::Telegraph, Tech::Electricity, Tech::Airships];
}
pub struct TechInfo { pub tech: Tech, pub epoch: u8, pub cost: f32, /** Appeal to Halmar, Tazgar, Yrven, Skarn. */ pub taste: [f32; 4] }
const fn t(tech: Tech, epoch: u8, cost: f32, taste: [f32; 4]) -> TechInfo { TechInfo { tech, epoch, cost, taste } }
pub const TECHS: [TechInfo; 28] = [
    t(Tech::Farming, 0, 1.0, [3.0, 0.4, 1.0, 1.4]), t(Tech::Herding, 0, 1.0, [1.0, 3.0, 0.6, 1.0]), t(Tech::Pottery, 0, 0.9, [1.6, 0.8, 1.0, 1.0]), t(Tech::Carpentry, 0, 1.1, [1.2, 1.0, 1.8, 0.9]), t(Tech::Healing, 0, 1.0, [0.8, 0.8, 2.4, 0.6]),
    t(Tech::Bronze, 1, 1.0, [1.0, 1.2, 0.5, 3.0]), t(Tech::Wheel, 1, 0.9, [1.5, 2.2, 0.8, 1.0]), t(Tech::Writing, 1, 1.0, [1.6, 0.6, 1.8, 1.0]), t(Tech::Sailing, 1, 1.0, [1.4, 0.7, 1.0, 0.7]), t(Tech::Masonry, 1, 1.1, [1.2, 0.5, 0.6, 2.2]),
    t(Tech::Iron, 2, 1.1, [1.1, 1.4, 0.6, 3.0]), t(Tech::Rotation, 2, 1.0, [2.4, 0.6, 1.4, 1.0]), t(Tech::Mills, 2, 1.0, [1.8, 0.6, 1.0, 1.2]), t(Tech::Law, 2, 0.9, [1.4, 0.9, 1.6, 1.4]), t(Tech::Medicine, 2, 1.0, [1.0, 0.7, 2.4, 0.8]),
    t(Tech::Powder, 3, 1.1, [1.0, 1.4, 0.5, 2.4]), t(Tech::Printing, 3, 1.0, [1.6, 0.7, 2.0, 1.2]), t(Tech::Banking, 3, 1.0, [1.5, 0.9, 0.8, 1.9]), t(Tech::Bastions, 3, 1.0, [1.1, 0.5, 0.9, 2.0]), t(Tech::Navigation, 3, 1.0, [1.7, 0.8, 1.0, 0.7]),
    t(Tech::Steam, 4, 1.2, [1.2, 0.9, 0.5, 2.6]), t(Tech::Factories, 4, 1.1, [1.3, 0.8, 0.5, 2.0]), t(Tech::Fertiliser, 4, 1.0, [2.2, 0.9, 1.2, 0.9]), t(Tech::Vaccines, 4, 1.0, [1.2, 1.0, 2.4, 1.0]), t(Tech::Railways, 4, 1.1, [1.5, 1.6, 0.6, 1.5]),
    t(Tech::Telegraph, 4, 0.6, [1.3, 0.9, 1.0, 1.4]), t(Tech::Electricity, 4, 0.7, [1.4, 0.7, 1.2, 2.0]), t(Tech::Airships, 4, 0.75, [1.2, 1.9, 1.5, 0.9]),
];
/// Set of known techs, one bit each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Known(pub u32);
impl Known {
    #[inline] pub fn has(self, t: Tech) -> bool { self.0 >> t as u32 & 1 != 0 }
    pub fn add(&mut self, t: Tech) { self.0 |= 1 << t as u32; }
    pub fn drop(&mut self, t: Tech) { self.0 &= !(1 << t as u32); }
    pub fn count(self, epoch: u8) -> usize { TECHS.iter().filter(|i| i.epoch == epoch && self.has(i.tech)).count() }
    /// How much more a field gives than in the first age.
    pub fn farm(self) -> f32 { 1.0 + if self.has(Tech::Mills) { 0.25 } else { 0.0 } + if self.has(Tech::Rotation) { 0.22 } else { 0.0 } + if self.has(Tech::Iron) { 0.12 } else { 0.0 } + /* Seeds from beyond the sea. */ if self.has(Tech::Navigation) { 0.28 } else { 0.0 } + if self.has(Tech::Steam) { 0.55 } else { 0.0 } + if self.has(Tech::Fertiliser) { 1.25 } else { 0.0 } }
    /// How much more there is to pick around a town that has learned to graft, to keep bees and to plant hedges.
    pub fn orchard(self) -> f32 { 1.0 + if self.has(Tech::Rotation) { 0.12 } else { 0.0 } + if self.has(Tech::Printing) { 0.16 } else { 0.0 } + if self.has(Tech::Fertiliser) { 0.30 } else { 0.0 } }
    /// What a fisher brings home from the bank; a boat brings more.
    pub fn catch(self) -> f32 { 23.0 + if self.has(Tech::Sailing) { 4.0 } else { 0.0 } + if self.has(Tech::Navigation) { 6.0 } else { 0.0 } + if self.has(Tech::Steam) { 12.0 } else { 0.0 } }
    /// How much more a forest feeds those who tend it instead of ploughing: the same discoveries that help fields, used under trees.
    pub fn garden(self) -> f32 { 1.0 + if self.has(Tech::Mills) { 0.12 } else { 0.0 } + if self.has(Tech::Rotation) { 0.18 } else { 0.0 } + if self.has(Tech::Fertiliser) { 0.35 } else { 0.0 } }
    /// An age begins once most of the previous one is understood.
    pub fn epoch(self) -> u8 {
        let mut e = 0;
        while (e as usize) < EPOCHS - 1 && self.count(e) >= 4 && self.count(e + 1) >= 1 { e += 1; }
        e
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_that_sound_alike_are_told_apart() {
        for (a, b, k) in [("Karugan", "Karagur", 1), ("Dunudal", "Dununir", 1), ("Tarabulak", "Sarobulak", 2), ("Orgur", "Urgur", 2), ("Belby", "Belby", 3), ("Karugan", "Zamabulak", 0), ("Haliholm", "Emberford", 0), ("Brakgard", "Garnufast", 0)] { assert_eq!(alike(a, b), k, "{a} and {b}"); }
    }
    #[test]
    fn epochs_need_foundations() {
        let mut k = Known::default();
        assert_eq!(k.epoch(), 0);
        k.add(Tech::Bronze);
        assert_eq!(k.epoch(), 0, "one advanced idea does not make an age");
        for t in [Tech::Farming, Tech::Herding, Tech::Pottery, Tech::Carpentry] { k.add(t); }
        assert_eq!(k.epoch(), 1);
        k.drop(Tech::Farming);
        assert_eq!(k.epoch(), 0, "losing the basics means falling back");
    }
    #[test]
    fn names_are_stable_and_nonempty() {
        for c in Culture::ALL { for s in 0..50 {
            assert_eq!(c.person_name(s, true), c.person_name(s, true));
            assert!(c.place_name(s).len() >= 4);
        } }
    }
}
