//! What happened, stored as facts rather than sentences, so that the game can tell it in any language.
use crate::culture::{Culture, Rule, Tech};
use crate::model::Kind;
use crate::util::Id;
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// Why a state holds a grudge or goes to war.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Cause { Border, Raid, Forest, Hunger, Conquest, Betrayal, Liberation, Revenge, Ore, Discord, Slain, Alliance }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Peril { Fire, Flood, Tsunami, Storm, Tornado, Quake, Volcano, Meteor, Plague, Famine, Bomb, Atom, Beam, Gas, Radiation, Frost, War, Drought }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Fate { Age, Hunger, Illness, Battle, Wound, Peril(Peril), Beast, Birth, /** Of a short illness or an accident, long before old age. */ Sudden }

/// An age of the climate that lasts for a generation.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Clime { Cold, Warm, Dry, Wet }

/// Saves hold the number of a fact, so new ones go to the end.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Fact {
    /// The first people of a kind appear.
    Arrival { culture: Culture, town: String },
    TownFounded { town: String, state: String, culture: Culture, colony: bool },
    TownMoved { town: String },
    TownLost { town: String, peril: Option<Peril> },
    TownTaken { town: String, by: String, from: String },
    TownSacked { town: String, by: String },
    TownFreed { town: String, state: String, from: String },
    StateFell { state: String, years: u32 },
    Epoch { state: String, epoch: u8, first: bool },
    DarkAge { state: String, epoch: u8 },
    Crowned { name: String, female: bool, state: String, rule: Rule },
    LeaderDied { name: String, female: bool, state: String, age: u16, fate: Fate },
    Split { state: String, parts: u8 },
    United { state: String, joined: String },
    War { a: String, b: String, cause: Cause, over: String },
    Peace { a: String, b: String, winner: Option<String>, years: u16, dead: u32 },
    Alliance { a: String, b: String },
    AllianceBroken { a: String, b: String },
    Battle { near: String, winner: String, loser: String, dead: u32 },
    Raid { by: String, town: String, food: u32 },
    Revolt { town: String, state: String },
    Coup { state: String, name: String, female: bool },
    PlagueBegan { town: String },
    PlagueEnded { dead: u32 },
    Famine { town: String },
    Exodus { town: String, count: u32, peril: Peril },
    Disaster { peril: Peril, near: String, dead: u32 },
    Memorial { town: String, peril: Peril },
    Genius { name: String, female: bool, town: String },
    PeopleGone { culture: Culture },
    Eruption { near: String },
    Miracle { town: String },
    /// Two states look each other in the face for the first time.
    Contact { a: String, b: String, friendly: bool },
    /// A state masters something new: the first in the world to do so, or taught by a neighbour.
    Idea { state: String, tech: Tech, from: Option<String> },
    /// Wild animals kill somebody from a town.
    Mauled { town: String, bear: bool },
    /// A calamity that also brought houses down.
    Havoc { peril: Peril, near: String, dead: u32, ruins: u32 },
    /// A river has to look for another way, or rises behind what blocks it.
    RiverTurned { near: String, lake: bool },
    /// The swing of the climate can be felt in every barn, or is over.
    ClimeBegan { clime: Clime },
    ClimeEnded { clime: Clime, years: u16 },
    /// No rain over a region for months, and how it ended.
    DroughtBegan { near: String },
    DroughtEnded { near: String, dead: u32, rain: bool },
    FamineEnded { town: String, dead: u32 },
    /// Seen for the first time in this world.
    First { kind: Kind, town: String },
    FirstChild { name: String, female: bool, town: String },
    FirstHarvest { town: String },
    /// No town, and no world, had so many people before.
    Grown { town: String, people: u32 },
    Crowd { people: u32 },
    /// The world has lost a great part of its people.
    Waned { from: u32, to: u32 },
    /// The great work of a people: begun, finished, lost.
    WonderBegun { town: String, culture: Culture },
    WonderDone { town: String, culture: Culture, years: u16 },
    WonderLost { town: String, culture: Culture, peril: Option<Peril> },
    /// The ruler moves from a town that its people have left to the greatest of the state.
    SeatMoved { state: String, from: String, to: String },
    /// Settlers far from home choose a head of their own.
    Seceded { town: String, state: String, from: String },
    /// The first train runs between two towns, or the first one of all.
    RailOpened { from: String, to: String, state: String, first: bool },
    /// A train on the line between two towns has met with a calamity.
    TrainLost { from: String, to: String, near: String, dead: u32, peril: Option<Peril> },
    /// An airship sets out for the first time, or the first one of all does.
    AirshipFlew { state: String, name: String, from: String, to: String, first: bool },
    AirshipLost { state: String, name: String, near: String, dead: u32, peril: Peril },
    /// A town is bombed from the air.
    AirRaid { by: String, name: String, town: String, dead: u32, ruins: u32 },
    /// More people of a kind that lives here already.
    Newcomers { culture: Culture, town: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub tick: u64,
    pub pos: Vec2,
    /// 1 local news, 5 changes the world.
    pub weight: u8,
    pub fact: Fact,
    /// State whose colours the entry carries, if any.
    pub state: Id,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Chronicle {
    pub entries: Vec<Entry>,
    /// Total ever recorded; lets a viewer notice new entries after old ones were dropped.
    pub count: u64,
}
impl Chronicle {
    const MAX: usize = 1600;
    /// Whether something of the kind has been written down since the given tick.
    pub fn since(&self, tick: u64, what: impl Fn(&Fact) -> bool) -> bool { self.entries.iter().rev().take_while(|e| e.tick >= tick).any(|e| what(&e.fact)) }
    pub fn add(&mut self, e: Entry) {
        self.count += 1;
        self.entries.push(e);
        if self.entries.len() > Self::MAX {
            // Forget old local news first; world events stay.
            let half = self.entries.len() / 2;
            let mut i = 0;
            let mut drop = self.entries.len() - Self::MAX + 200;
            for w in 1..=3u8 {
                i = 0;
                self.entries.retain(|e| { i += 1; if drop > 0 && i < half && e.weight <= w { drop -= 1; false } else { true } });
                if drop == 0 { break; }
            }
            let _ = i;
            if self.entries.len() > Self::MAX { self.entries.drain(..200); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_trifles_are_forgotten_before_great_events() {
        let mut c = Chronicle::default();
        for i in 0..5000u64 {
            let weight = if i % 100 == 0 { 5 } else { 1 };
            c.add(Entry { tick: i, pos: Vec2::ZERO, weight, fact: Fact::PlagueEnded { dead: 0 }, state: Id::NONE });
        }
        assert!(c.entries.len() <= Chronicle::MAX);
        assert_eq!(c.count, 5000);
        assert_eq!(c.entries.iter().filter(|e| e.weight == 5).count(), 50);
    }
}
