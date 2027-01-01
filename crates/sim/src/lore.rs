//! What the world remembers besides its chronicle: griefs, losses that are still being counted, the age the climate is in, and
//! everything that has already been seen for the first time.
use crate::chronicle::{Clime, Fact, Fate, Peril};
use crate::model::*;
use crate::util::*;
use crate::world::World;
use glam::Vec2;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Losses to something that creeps rather than strikes: fire, water, gas. They are counted until it has been quiet for a while
/// and then told as one event.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loss { pub town: Id, pub peril: Peril, pub pos: Vec2, pub since: u64, pub last: u64, pub dead: u32, pub ruins: u32 }

/// Stands at the very end of a saved world, so that worlds from before it existed still open.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Lore {
    pub losses: Vec<Loss>,
    /// What every town mourns, and how much of it is left.
    pub grief: BTreeMap<Id, Vec<(Peril, f32)>>,
    /// Towns with famine: since when, and how many have starved.
    pub hunger: BTreeMap<Id, (u64, u32)>,
    /// When a town was last plundered or taken.
    pub looted: BTreeMap<Id, u64>,
    /// Kinds of buildings and other things the world has already seen, one bit each.
    pub firsts: u32,
    /// The largest town and the largest population written about so far.
    pub town: u32,
    pub crowd: u32,
    /// The most people there have been since the last great dying.
    pub peak: u32,
    /// The age the climate is in, and when it began.
    pub clime: Option<(Clime, u64)>,
}

/// Bits of [`Lore::firsts`] above those of the buildings.
pub const FIRST_CHILD: u32 = 1 << 30;
pub const FIRST_HARVEST: u32 = 1 << 31;
const TOWN_MARKS: [u32; 7] = [50, 100, 200, 350, 500, 750, 1000];
const CROWD_MARKS: [u32; 10] = [500, 1000, 2000, 3000, 5000, 7500, 10_000, 15_000, 20_000, 30_000];
/// Buildings whose first appearance is worth a line.
const NOVEL: [Kind; 9] = [Kind::Granary, Kind::Smithy, Kind::Market, Kind::Shrine, Kind::School, Kind::Dock, Kind::Mill, Kind::Gate, Kind::Factory];

impl World {
    /// Fills in what a world saved before there was a memory must have seen.
    pub(crate) fn recall(&mut self) {
        for (_, b) in self.buildings.iter() { if b.done >= 1.0 { self.lore.firsts |= 1 << b.kind as u32; } }
        if self.tally.births > 0 { self.lore.firsts |= FIRST_CHILD; }
        if self.year() > 1 { self.lore.firsts |= FIRST_HARVEST; }
        self.lore.town = self.towns.iter().map(|(_, t)| t.people.len() as u32).max().unwrap_or(0);
        self.lore.crowd = self.people.len() as u32;
        self.lore.peak = self.people.len() as u32;
        let old: Vec<(Id, Peril, f32)> = self.towns.iter().filter_map(|(i, t)| t.scar.map(|p| (i, p, t.dread))).collect();
        for (t, p, v) in old { self.lore.grief.insert(t, vec![(p, v)]); }
    }
    pub(crate) fn forget_town(&mut self, id: Id) {
        self.lore.grief.remove(&id);
        self.lore.hunger.remove(&id);
        self.lore.looted.remove(&id);
    }

    // ---- grief -------------------------------------------------------------------------------------------

    /// Adds to what a town is afraid of. The heaviest memory is the one its people name when they are asked.
    pub(crate) fn fear(&mut self, town: Id, peril: Peril, amount: f32) {
        let Some(t) = self.towns.get_mut(town) else { return };
        t.dread = (t.dread + amount).min(1.0);
        let list = self.lore.grief.entry(town).or_default();
        match list.iter_mut().find(|g| g.0 == peril) { Some(g) => g.1 = (g.1 + amount).min(1.0), None => list.push((peril, amount)) }
        t.scar = heaviest(list);
    }
    /// Fear fades over the years; what is forgotten no longer explains anything.
    pub(crate) fn heal(&mut self, town: Id, keep: f32) {
        let Some(t) = self.towns.get_mut(town) else { return };
        t.dread *= keep;
        let Some(list) = self.lore.grief.get_mut(&town) else { if t.dread < 0.03 { t.scar = None; } return };
        for g in list.iter_mut() { g.1 *= keep; }
        list.retain(|g| g.1 > 0.02);
        t.scar = if t.dread < 0.03 { None } else { heaviest(list) };
        if list.is_empty() { self.lore.grief.remove(&town); }
    }
    /// A death that came too early weighs on the whole town, the more the smaller it is.
    pub(crate) fn mourn(&mut self, town: Id, fate: Fate) {
        let (w, peril) = match fate {
            Fate::Peril(p) => (2.7, p), Fate::Hunger => (2.5, Peril::Famine), Fate::Illness => (1.5, Peril::Plague), Fate::Battle | Fate::Wound => (0.8, Peril::War),
            Fate::Age | Fate::Birth | Fate::Sudden | Fate::Beast => return,
        };
        let Some(t) = self.towns.get(town) else { return };
        self.fear(town, peril, w / (t.people.len() as f32 + 10.0));
    }

    // ---- losses ------------------------------------------------------------------------------------------

    /// Counts what fire, water, gas, frost and the like take outside the great calamities, which keep their own count.
    pub(crate) fn lose(&mut self, peril: Peril, pos: Vec2, dead: u32, ruins: u32) {
        // Lava belongs to the mountain it comes from.
        if peril == Peril::Volcano && let Some(Hazard::Volcano { dead: toll, .. }) = self.hazards.iter_mut().find(|h| matches!(h, Hazard::Volcano { pos: v, .. } if v.distance(pos) < 60.0)) { toll.add(dead, ruins); return; }
        // A house that the torn ground brings down while the earth still shakes belongs to the earthquake.
        if peril == Peril::Quake && let Some(Hazard::Quake { dead: toll, .. }) = self.hazards.iter_mut().find(|h| matches!(h, Hazard::Quake { pos: q, power, .. } if q.distance(pos) < 18.0 + 22.0 * power)) { toll.add(dead, ruins); return; }
        let town = self.host(pos, 30.0).unwrap_or(Id::NONE);
        let now = self.tick;
        match self.lore.losses.iter_mut().find(|l| l.town == town && l.peril == peril && (town.some() || l.pos.distance(pos) < 30.0)) {
            Some(l) => { l.last = now; l.dead += dead; l.ruins += ruins; }
            None => self.lore.losses.push(Loss { town, peril, pos, since: now, last: now, dead, ruins }),
        }
    }
    /// Tells the toll of everything that has come to an end.
    pub(crate) fn reckon(&mut self) {
        if self.lore.losses.is_empty() { return; }
        let now = self.tick;
        // Radiation and frost kill slowly; a fire is over once nothing has burnt down for a while.
        let over = |l: &Loss| { let (quiet, most) = match l.peril { Peril::Radiation | Peril::Frost => (YEAR / 2, YEAR * 3), _ => (YEAR / 6, YEAR * 2) }; now - l.last > quiet || now - l.since > most };
        let (done, rest): (Vec<Loss>, Vec<Loss>) = std::mem::take(&mut self.lore.losses).into_iter().partition(over);
        self.lore.losses = rest;
        for l in done {
            let least = match l.peril { Peril::Gas | Peril::Volcano => 1, Peril::Radiation | Peril::Frost => 4, _ => 3 };
            if l.dead * 2 + l.ruins < least { continue; }
            // Whoever reads that a town was left in flames needs no second line about the fire.
            if l.peril == Peril::Fire && self.lore.looted.get(&l.town).is_some_and(|&t| t + YEAR > l.since && t < l.last + YEAR / 2) { continue; }
            let state = self.towns.get(l.town).map_or(Id::NONE, |t| t.state);
            let near = if self.towns.has(l.town) { self.town_name(l.town) } else { self.near_name(l.pos) };
            self.note(l.pos, Self::gravity(l.dead, l.ruins), state, Self::outcome(l.peril, near, l.dead, l.ruins));
            self.fear(l.town, l.peril, 0.08 + ((l.dead as f32 + l.ruins as f32 * 0.7) / 60.0).min(0.5));
        }
    }

    // ---- hunger ------------------------------------------------------------------------------------------

    pub(crate) fn famine_begins(&mut self, id: Id) {
        self.lore.hunger.insert(id, (self.tick, 0));
        self.towns[id].famine = true;
    }
    /// Empty bowls are nobody's history until somebody dies of them.
    pub(crate) fn starved(&mut self, id: Id) {
        let Some(h) = self.lore.hunger.get_mut(&id) else { return };
        h.1 += 1;
        if h.1 != 1 { return; }
        self.tally.famines += 1;
        let t = &self.towns[id];
        let (pos, state, town, n) = (t.pos, t.state, t.name.clone(), t.people.len());
        if n > 24 { self.note(pos, 2, state, Fact::Famine { town }); }
    }
    pub(crate) fn famine_ends(&mut self, id: Id) {
        let t = &mut self.towns[id];
        t.famine = false;
        let (pos, state, town) = (t.pos, t.state, t.name.clone());
        let Some((_, dead)) = self.lore.hunger.remove(&id) else { return };
        if dead > 2 { self.note(pos, Self::gravity(dead, 0), state, Fact::FamineEnded { town, dead }); }
    }

    // ---- the climate -------------------------------------------------------------------------------------

    /// What the climate of these years leaves of a harvest.
    pub fn yield_of_the_year(&self) -> f32 { 1.0 - 0.34 * smooth(0.30, 1.0, -self.warm) - 0.20 * smooth(0.30, 1.0, -self.wet) + 0.08 * smooth(0.30, 1.0, self.warm) }
    /// How much a place suffers from drought, `0..1`.
    pub fn parched(&self, p: Vec2) -> f32 {
        self.hazards.iter().map(|h| match h { Hazard::Drought { pos, r, .. } => smooth(*r, *r * 0.72, pos.distance(p)), _ => 0.0 }).fold(0.0, f32::max)
    }
    /// Long swings of the climate become history once every barn can feel them.
    pub(crate) fn clime_step(&mut self) {
        if self.year() < 9 { return; }
        let strength = |w: &World, k: Clime| match k { Clime::Cold => -w.warm, Clime::Warm => w.warm, Clime::Dry => -w.wet, Clime::Wet => w.wet };
        match self.lore.clime {
            None => {
                let Some(k) = [Clime::Cold, Clime::Dry, Clime::Warm, Clime::Wet].into_iter().find(|&k| strength(self, k) > 0.62) else { return };
                self.lore.clime = Some((k, self.tick));
                let pos = self.touched(k);
                self.note(pos, 3, Id::NONE, Fact::ClimeBegan { clime: k });
            }
            Some((k, since)) if strength(self, k) < 0.36 => {
                self.lore.clime = None;
                let (pos, years) = (self.touched(k), ((self.tick - since) / YEAR) as u16);
                self.note(pos, 1, Id::NONE, Fact::ClimeEnded { clime: k, years });
            }
            _ => {}
        }
    }
    /// The town that feels an age of the climate the most.
    fn touched(&self, k: Clime) -> Vec2 {
        let v = |t: &Town| { let c = self.map.cell(t.pos); match k { Clime::Cold => -self.map.celsius(c), Clime::Warm => self.map.celsius(c), Clime::Dry => -(self.map.moist[c] as f32), Clime::Wet => self.map.moist[c] as f32 } };
        self.towns.iter().max_by(|a, b| v(a.1).total_cmp(&v(b.1)).then(b.0.cmp(&a.0))).map_or(Vec2::new(self.map.w as f32, self.map.h as f32) * 0.5, |t| t.1.pos)
    }

    // ---- firsts ------------------------------------------------------------------------------------------

    /// A building is finished.
    pub(crate) fn completed(&mut self, id: Id, begun: u64) {
        let Some(b) = self.buildings.get(id) else { return };
        let (kind, town, pos, culture) = (b.kind, b.town, b.pos, b.culture);
        if kind == Kind::Wonder {
            let Some(t) = self.towns.get_mut(town) else { return };
            t.awe = (t.awe + 0.5).min(1.0);
            let (state, town, years) = (t.state, t.name.clone(), ((self.tick - begun) / YEAR) as u16);
            self.fx.push(Fx::Cheer(pos));
            self.note(pos, 4, state, Fact::WonderDone { town, culture, years });
            // Even neighbours come to see it, and go home with respect.
            let others: Vec<Id> = self.states.iter().map(|x| x.0).filter(|&s| s != state).collect();
            for o in others { if self.met(o, state) && let Some(r) = self.relation(o, state) { r.goodwill += 6.0; } }
            return;
        }
        let bit = 1u32 << kind as u32;
        if self.lore.firsts & bit != 0 { return; }
        self.lore.firsts |= bit;
        if !NOVEL.contains(&kind) { return; }
        let Some(t) = self.towns.get(town) else { return };
        let (state, town) = (t.state, t.name.clone());
        self.note(pos, 2, state, Fact::First { kind, town });
    }
    pub(crate) fn first_child(&mut self, kid: Id, town: Id) {
        if self.lore.firsts & FIRST_CHILD != 0 { return; }
        self.lore.firsts |= FIRST_CHILD;
        let (Some(k), Some(t)) = (self.people.get(kid), self.towns.get(town)) else { return };
        let (pos, state, fact) = (k.pos, t.state, Fact::FirstChild { name: k.name(), female: k.female, town: t.name.clone() });
        self.note(pos, 2, state, fact);
    }
    pub(crate) fn first_harvest(&mut self, pos: Vec2, town: Id, state: Id) {
        if self.lore.firsts & FIRST_HARVEST != 0 { return; }
        self.lore.firsts |= FIRST_HARVEST;
        let town = self.town_name(town);
        self.note(pos, 2, state, Fact::FirstHarvest { town });
    }
    /// Notes when a town, or the whole world, has more people than ever before, and when the world has lost many of them.
    pub(crate) fn count_heads(&mut self) {
        let n = self.people.len() as u32;
        let Some((id, most)) = self.towns.iter().map(|(i, t)| (i, t.people.len() as u32)).max_by_key(|&(i, n)| (n, std::cmp::Reverse(i))) else { return };
        let (pos, state, town) = { let t = &self.towns[id]; (t.pos, t.state, t.name.clone()) };
        if let Some(&m) = TOWN_MARKS.iter().rev().find(|&&m| most >= m) && m > self.lore.town {
            self.lore.town = m;
            self.note(pos, if m >= 200 { 3 } else { 2 }, state, Fact::Grown { town, people: m });
        }
        if let Some(&m) = CROWD_MARKS.iter().rev().find(|&&m| n >= m) && m > self.lore.crowd { self.lore.crowd = m; self.note(pos, 2, Id::NONE, Fact::Crowd { people: m }); }
        self.lore.peak = self.lore.peak.max(n);
        let from = self.lore.peak;
        if from >= 400 && (n as f32) < from as f32 * 0.68 { self.lore.peak = n; self.note(pos, 4, Id::NONE, Fact::Waned { from, to: n }); }
    }
}

fn heaviest(list: &[(Peril, f32)]) -> Option<Peril> { list.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|g| g.0) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapCfg;
    use crate::world::WorldCfg;

    fn grown() -> World {
        let mut w = World::new(WorldCfg { map: MapCfg { seed: 5, size: 160, ..Default::default() }, disasters: 0, ..Default::default() });
        for _ in 0..YEAR * 18 { w.tick(); w.fx.clear(); }
        w
    }
    /// A finished great work is a feast at home and earns respect abroad; its fall is a blow, and the plot does not stay a town's pride.
    #[test]
    fn a_great_work_is_felt_everywhere() {
        let mut w = grown();
        let (town, pos, state, culture) = w.towns.iter().max_by_key(|(_, t)| t.people.len()).map(|(i, t)| (i, t.pos, t.state, t.culture)).unwrap();
        let other = w.states.iter().map(|x| x.0).find(|&s| s != state).expect("a neighbour");
        w.meet(state, other, pos, true);
        let (before, awe) = (w.relation(other, state).map_or(0.0, |r| r.goodwill), w.towns[town].awe);
        // Only the end of the work matters here, so it stands wherever there is room.
        let p = pos + glam::vec2(9.0, 3.0);
        let id = w.add_building(Kind::Wonder, town, p, 0.0, culture, 2, 1.0);
        w.completed(id, w.tick.saturating_sub(YEAR * 11));
        assert!(w.towns[town].awe > awe + 0.2 || w.towns[town].awe > 0.99);
        let now = w.relation(other, state).map_or(0.0, |r| r.goodwill);
        assert!(now > before + 5.0, "the goodwill of the neighbours is {now}, it was {before}");
        assert!(matches!(w.chronicle.entries.last().map(|e| (&e.fact, e.weight)), Some((Fact::WonderDone { years: 11, .. }, 4))));
        // The panels of the town and of the building know the newest kind of building as well.
        let mut f = crate::view::Frame::default();
        w.frame(crate::view::Focus::Town(town), 0, &mut f);
        assert!(matches!(&f.detail, crate::view::Detail::Town(d) if d.buildings.iter().any(|b| b.0 == Kind::Wonder)), "the panel leaves the great work out");
        w.frame(crate::view::Focus::Building(id), 0, &mut f);
        assert!(matches!(&f.detail, crate::view::Detail::Building(d) if d.kind == Kind::Wonder));
        for _ in 0..400 { if w.buildings.get(id).is_none_or(|b| b.ruin > 0) { break; } w.damage(id, 0.2); }
        assert!(w.chronicle.entries.iter().any(|e| matches!(e.fact, Fact::WonderLost { .. })), "its fall is told");
        assert!(w.towns[town].dread > 0.1);
    }
    /// Every kind of loss is counted for the town it belongs to, and told once it is over.
    #[test]
    fn losses_are_added_up_until_it_is_quiet() {
        let mut w = grown();
        let (town, pos) = w.towns.iter().next().map(|(i, t)| (i, t.pos)).unwrap();
        (w.towns[town].dread, w.towns[town].scar) = (0.0, None);
        // Nor has it just been plundered: then the fire would belong to that story.
        w.lore.grief.clear();
        w.lore.looted.clear();
        let told = |w: &World| w.chronicle.entries.iter().filter(|e| matches!(&e.fact, Fact::Havoc { peril: Peril::Fire, dead: 3, ruins: 4, .. })).count();
        for _ in 0..3 { w.lose(Peril::Fire, pos, 1, 1); w.tick += YEAR / 10; w.reckon(); }
        w.lose(Peril::Fire, pos, 0, 1);
        w.reckon();
        assert_eq!((told(&w), w.lore.losses.len()), (0, 1), "the fire is not over yet");
        w.tick += YEAR / 6 + 1;
        w.reckon();
        assert_eq!((told(&w), w.lore.losses.len()), (1, 0));
        assert_eq!(w.towns[town].scar, Some(Peril::Fire));
        // A single house is nobody's history.
        w.lose(Peril::Fire, pos, 0, 1);
        w.tick += YEAR;
        w.reckon();
        assert_eq!((told(&w), w.lore.losses.len()), (1, 0));
    }
}
