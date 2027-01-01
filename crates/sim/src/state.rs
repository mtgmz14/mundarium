//! States: who rules, what they learn, whom they trust, why they fight and how they come apart.
use crate::chronicle::{Cause, Fact, Fate};
use crate::culture::*;
use crate::model::*;
use crate::util::*;
use crate::world::World;
use glam::Vec2;

const PLAN: u64 = 60;
const PER_YEAR: f32 = YEAR as f32 / PLAN as f32;
/// Colours that states bear, as 0xRRGGBB, far enough from each other and from rock, sand and grass to be told apart on a map. A state keeps the number of its colour for as long as it stands.
pub const COLOURS: [u32; 24] = [
    0xb8372f, 0x1f78b0, 0xcf9416, 0x3f8f5a, 0x7d4a9c, 0xe0dccf, 0xf28877, 0xc75f8f, 0x4fb3b3, 0x8fae3a, 0xec6236, 0x5a5fdc, 0x1c8c24, 0x9fd0ea, 0xf0d25a, 0x6b1f3a, 0x1f5a4e, 0xd9a6c4, 0x5cd468, 0xa39aee, 0x3a3f7a, 0xc46ed6, 0x7ae0b4,
    0x9a2f6a,
];
/// How different two of them look, from 0 for the same to several hundred. Below 120 they are hard to tell apart on a map.
pub fn apart(a: usize, b: usize) -> f32 {
    let part = |v: u32, i: u32| (v >> (16 - 8 * i) & 255) as i32;
    let [r, g, b] = [0, 1, 2].map(|i| (part(COLOURS[a], i), part(COLOURS[b], i)));
    let (warm, d) = ((r.0 + r.1) / 2, [r, g, b].map(|c| (c.0 - c.1).pow(2)));
    ((((512 + warm) * d[0]) >> 8) as f32 + (4 * d[1]) as f32 + (((767 - warm) * d[2]) >> 8) as f32).sqrt()
}
/// Study needed for an idea of each age.
const COST: [f32; EPOCHS] = [48.0, 230.0, 800.0, 2200.0, 4600.0];
/// People needed to keep an age going.
const KEEPERS: [f32; EPOCHS] = [0.0, 26.0, 70.0, 140.0, 240.0];
pub const WEAPON: [f32; EPOCHS] = [1.0, 1.3, 1.7, 2.1, 2.7];

impl World {
    pub(crate) fn state_step(&mut self) {
        for s in 1..self.states.slots() {
            let Some(id) = self.states.id_at(s) else { continue };
            if self.tick >= self.states[id].next_plan { self.states[id].next_plan = self.tick + PLAN; self.plan_state(id); }
        }
        if self.tick % PLAN == 7 { self.talks(); self.watch_plague(); }
    }

    // ---- birth and death of states -----------------------------------------------------------------------

    /// A colour for a state that is born at `pos`: none of those borne around, nor one that looks like them.
    fn new_colour(&mut self, pos: Vec2) -> u8 {
        let others: Vec<(usize, f32)> = self.states.iter().map(|(_, s)| (s.hue as usize % COLOURS.len(), s.towns.iter().filter_map(|&t| self.towns.get(t)).map(|t| t.pos.distance(pos)).fold(400.0, f32::min))).collect();
        // The neighbours count most. Beyond a certain difference one colour is as good as the other.
        let worth: Vec<f32> = (0..COLOURS.len()).map(|h| others.iter().map(|&(o, far)| (apart(h, o).min(200.0) + 10.0) * (1.0 + far / 80.0)).fold(1e6, f32::min)).collect();
        let best = worth.iter().fold(0.0f32, |a, b| a.max(*b));
        let good: Vec<usize> = (0..COLOURS.len()).filter(|h| worth[*h] >= best * 0.85).collect();
        good[self.rng.below(good.len())] as u8
    }
    /// A name for a town or a state that nobody mixes up with one in use. States meet in every other line of the chronicle,
    /// so theirs have to differ most, then those of towns close by.
    pub(crate) fn new_name(&mut self, culture: Culture, pos: Vec2, state: bool) -> String {
        let mut dice = Rng::new(self.rng.next());
        let used: Vec<(&str, f32)> = self.states.iter().map(|(_, s)| (s.name.as_str(), if state { 8.0 } else { 3.0 }))
            .chain(self.towns.iter().map(|(_, t)| (t.name.as_str(), if state { 3.0 } else { 1.0 + 4.0 * smooth(120.0, 30.0, t.pos.distance(pos)) }))).collect();
        let mut best = (f32::MAX, String::new());
        for _ in 0..48 {
            let name = culture.place_name(dice.next() as u32);
            let worse: f32 = used.iter().map(|&(n, k)| k * [0.0, 1.0, 12.0, 500.0][alike(n, &name) as usize]).sum();
            if worse < best.0 { best = (worse, name); }
            if best.0 == 0.0 { break; }
        }
        best.1
    }
    pub fn new_state(&mut self, culture: Culture, leader: Id) -> Id {
        let pos = self.people.get(leader).map_or(Vec2::ZERO, |p| p.pos);
        let hue = self.new_colour(pos);
        let name = self.new_name(culture, pos, true);
        let mut known = Known::default();
        for t in match culture { Culture::Halmar => [Tech::Farming, Tech::Pottery], Culture::Tazgar => [Tech::Herding, Tech::Carpentry], Culture::Yrven => [Tech::Healing, Tech::Carpentry], Culture::Skarn => [Tech::Farming, Tech::Herding] } { known.add(t); }
        let emblem = self.rng.next() as u16;
        let id = self.states.add(State {
            name, culture, hue, emblem, capital: Id::NONE, leader: Id::NONE, towns: vec![], known, learning: None, study: 0.0, epoch: 0, founded: self.tick, relations: vec![], weariness: 0.0, stability: 1.0, people: 0,
            decline: 0.0, broken: self.tick, next_plan: self.tick + 11, reign: self.tick, horror: 0.0, heirs: vec![], line: 0, peak: 1,
        });
        self.crown(id, leader, false);
        id
    }

    fn fall(&mut self, id: Id) {
        let s = &self.states[id];
        let years = ((self.tick - s.founded) / YEAR) as u32;
        let (name, peak) = (s.name.clone(), s.peak);
        let pos = self.chronicle.entries.iter().rev().find(|e| e.state == id).map(|e| e.pos).unwrap_or_default();
        self.note(pos, if peak >= 5 || years > 220 { 4 } else if peak >= 2 || years > 60 { 3 } else { 2 }, id, Fact::StateFell { state: name, years });
        self.tally.fallen += 1;
        self.dissolve(id);
    }
    /// Erases a state that no longer has any town.
    fn dissolve(&mut self, id: Id) {
        self.wars.retain(|w| w.a != id && w.b != id);
        let parties: Vec<Id> = self.parties.iter().filter(|(_, p)| p.state == id).map(|(i, _)| i).collect();
        for p in parties { self.disband(p); }
        for (_, s) in self.states.iter_mut() { s.relations.retain(|r| r.with != id); }
        self.states.remove(id);
    }

    // ---- the council of state ----------------------------------------------------------------------------

    fn plan_state(&mut self, id: Id) {
        let towns: Vec<Id> = self.states[id].towns.iter().copied().filter(|&t| self.towns.get(t).is_some_and(|t| t.state == id)).collect();
        if towns.is_empty() {
            self.states[id].towns.clear();
            if !self.parties.iter().any(|(_, p)| p.state == id && p.errand == Errand::Settle) { self.fall(id); }
            return;
        }
        let people: usize = towns.iter().map(|&t| self.towns[t].people.len()).sum();
        let calm = towns.iter().map(|&t| 1.0 - self.towns[t].unrest).sum::<f32>() / towns.len() as f32;
        let biggest = *towns.iter().max_by_key(|&&t| (self.towns[t].people.len(), std::cmp::Reverse(t))).unwrap();
        let s = &mut self.states[id];
        s.peak = s.peak.max(towns.len() as u16);
        s.people = people as u32;
        s.stability = calm.clamp(0.0, 1.0);
        s.weariness = (s.weariness - 0.075 / PER_YEAR).max(0.0);
        s.horror = (s.horror - 0.022 / PER_YEAR).max(0.0);
        if !towns.contains(&s.capital) { s.capital = biggest; }
        s.towns = towns;
        // Nobody rules for long from a place that its people have left.
        let seat = self.states[id].capital;
        let (few, many) = (self.towns[seat].people.len(), self.towns[biggest].people.len());
        if seat != biggest && many > 24 && (few * 4 < many && self.rng.chance(0.04) || few < 12 && self.rng.chance(0.25)) {
            self.states[id].capital = biggest;
            let (state, from, to, pos) = (self.states[id].name.clone(), self.towns[seat].name.clone(), self.towns[biggest].name.clone(), self.towns[biggest].pos);
            self.note(pos, if self.notable(id, 3) { 3 } else { 2 }, id, Fact::SeatMoved { state, from, to });
        }

        self.succession(id);
        if !self.states.has(id) { return; }
        if self.take_shelter(id) { return; }
        self.learn(id);
        self.age_of(id);
        self.judge(id);
        self.act(id);
        self.explore(id);
        self.plan_rails(id);
        self.plan_air(id);
    }

    /// A handful of people is no state. After a while they ask the neighbour whom they trust most to take them in.
    fn take_shelter(&mut self, id: Id) -> bool {
        let s = &self.states[id];
        // A handful gives up soon. A village that calls itself a state has a generation to grow, and where few others are left the
        // world would be poorer without it.
        let age = self.tick - s.founded;
        let weak = s.people < 12 && age > YEAR * 10 || s.people < 20 && age > YEAR * 30 && self.states.len() > 4;
        if !weak || !self.rng.chance(0.03) { return false; }
        let s = &self.states[id];
        let Some(home) = self.towns.get(s.capital).map(|t| t.pos) else { return false };
        let trust = |r: &Relation| -> Option<(Id, f32)> {
            let o = self.states.get(r.with)?;
            let far = o.towns.iter().filter_map(|&t| self.towns.get(t)).map(|t| t.pos.distance(home)).fold(f32::MAX, f32::min);
            (o.people > 60 && far < 120.0 && !self.at_war(id, r.with)).then(|| (r.with, r.opinion - far * 0.4 + if o.culture == s.culture { 80.0 } else { 0.0 }))
        };
        let Some((big, _)) = s.relations.iter().filter_map(trust).max_by(|a, b| a.1.total_cmp(&b.1)) else { return false };
        self.unite(big, id);
        true
    }

    // ---- rulers ------------------------------------------------------------------------------------------

    pub fn crown(&mut self, id: Id, who: Id, announce: bool) {
        let year = self.year();
        let now = self.tick;
        let Some(p) = self.people.get_mut(who) else { return };
        p.job = Job::Leader;
        p.renown = p.renown.saturating_add(25);
        p.story.push((year, Life::Crowned));
        let (name, female, line, pos) = (p.name(), p.female, p.line, p.pos);
        let old = self.states[id].leader;
        if let Some(o) = self.people.get_mut(old) && old != who { o.job = Job::None; }
        let s = &mut self.states[id];
        s.leader = who; s.reign = now; s.line = line; s.heirs.clear();
        let (state, rule) = (s.name.clone(), s.culture.traits().rule);
        // Whoever has read of the death of a ruler knows that there will be another one.
        if announce { self.note(pos, 1, id, Fact::Crowned { name, female, state, rule }); }
    }
    /// Whether a state is among the first few of the world by the number of its people.
    pub(crate) fn notable(&self, id: Id, places: usize) -> bool { let n = self.states.get(id).map_or(0, |s| s.people); self.states.iter().filter(|(i, s)| *i != id && s.people > n).count() < places }

    fn succession(&mut self, id: Id) {
        let s = &self.states[id];
        let (leader, capital) = (s.leader, s.capital);
        if self.people.get(leader).is_some_and(|p| self.towns.get(p.town).is_some_and(|t| t.state == id)) {
            // While the ruler lives, remember who would follow.
            let p = &self.people[leader];
            let mut heirs: Vec<Id> = p.kids.iter().copied().filter(|&k| self.people.has(k)).collect();
            heirs.sort_by_key(|&k| self.people[k].born);
            let s = &mut self.states[id];
            s.heirs = heirs;
            if self.people[leader].party.none() && self.people[leader].town != capital && self.towns.has(capital) { self.move_in(leader, capital); self.people[leader].job = Job::Leader; }
            return;
        }
        let s = &self.states[id];
        let (rule, line, culture, towns, heirs) = (s.culture.traits().rule, s.line, s.culture, s.towns.clone(), s.heirs.clone());
        let now = self.tick;
        let folk: Vec<Id> = towns.iter().flat_map(|&t| self.towns[t].people.iter().copied()).filter(|&p| self.people.get(p).is_some_and(|p| p.age(now) >= 16.0)).collect();
        let Some(&any) = folk.first() else {
            if let Some(&p) = self.towns[capital].people.first() { self.crown(id, p, false); }
            return;
        };
        let score = |f: &dyn Fn(&Person) -> f32| folk.iter().copied().map(|p| (p, f(&self.people[p]))).max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map_or(any, |x| x.0);
        let b = |p: &Person, t: u16, v: f32| if p.is(t) { v } else { 0.0 };
        let mut crisis = 0.0;
        let next = match rule {
            Rule::Dynasty => {
                let heir = heirs.iter().copied().find(|&h| self.people.get(h).is_some_and(|p| p.age(now) >= 12.0)).or_else(|| folk.iter().copied().filter(|&p| self.people[p].line == line).max_by_key(|&p| (-self.people[p].born, p)));
                match heir { Some(h) => { crisis = 0.05; h } None => { crisis = 0.60; score(&|p| p.renown as f32 + b(p, tr::AMBITIOUS, 20.0) + b(p, tr::CHARMING, 12.0) + p.purse) } }
            }
            Rule::Horde => {
                let h = score(&|p| { let a = p.age(now); p.kills as f32 * 3.0 + p.renown as f32 * 0.5 + b(p, tr::BRAVE, 14.0) + b(p, tr::HARDY, 6.0) + b(p, tr::AMBITIOUS, 10.0) + b(p, tr::WRATHFUL, 5.0) - (a - 32.0).abs() * 0.6 });
                crisis = if self.people[h].is(tr::CHARMING) { 0.10 } else { 0.42 };
                h
            }
            Rule::Council => score(&|p| { let a = p.age(now); (a - 20.0).min(48.0) * 0.5 + b(p, tr::CLEVER, 12.0) + b(p, tr::KIND, 9.0) + b(p, tr::CALM, 8.0) + b(p, tr::DEVOUT, 4.0) + p.renown as f32 * 0.2 }),
            Rule::Guild => { crisis = 0.12; score(&|p| p.purse * 3.0 + b(p, tr::GREEDY, 3.0) + b(p, tr::CLEVER, 5.0) + p.renown as f32 * 0.2) }
        };
        let _ = culture;
        self.crown(id, next, true);
        // A realm that has just been put together, or has just come apart, holds for a generation.
        let firm = self.tick - self.states[id].broken < YEAR * 24;
        if towns.len() >= 4 && !firm && self.rng.chance(crisis * (0.6 + (1.0 - self.states[id].stability))) { self.split(id); }
    }

    /// The realm falls apart between rival claimants around its larger towns.
    pub fn split(&mut self, id: Id) {
        let s = &self.states[id];
        let (capital, culture, known, name, epoch) = (s.capital, s.culture, s.known, s.name.clone(), s.epoch);
        let mut seats: Vec<Id> = s.towns.iter().copied().filter(|&t| t != capital).collect();
        let home = self.towns[capital].pos;
        // Far and large towns break away first.
        seats.sort_by(|&a, &b| { let f = |t: Id| self.towns[t].people.len() as f32 + self.towns[t].pos.distance(home) * 0.8; f(b).total_cmp(&f(a)).then(a.cmp(&b)) });
        let parts = if s.towns.len() >= 7 { 3 } else { 2 };
        let seats: Vec<Id> = seats.into_iter().take(parts - 1).collect();
        let mut camps = vec![(id, home)];
        for seat in seats {
            let Some(chief) = self.chief(seat) else { continue };
            let n = self.new_state(culture, chief);
            let s = &mut self.states[n];
            s.known = known; s.epoch = epoch; s.capital = seat;
            self.introduce(n, id);
            camps.push((n, self.towns[seat].pos));
        }
        if camps.len() < 2 { return; }
        self.states[id].broken = self.tick;
        for t in self.states[id].towns.clone() {
            if t == capital { continue; }
            let p = self.towns[t].pos;
            let to = camps.iter().min_by(|a, b| a.1.distance(p).total_cmp(&b.1.distance(p))).unwrap().0;
            if to != id { self.hand_over(t, to); }
        }
        self.tally.splits += 1;
        self.note(home, 4, id, Fact::Split { state: name, parts: camps.len() as u8 });
        for i in 0..camps.len() { for j in 0..camps.len() { if i != j { self.remember(camps[i].0, camps[j].0, Cause::Betrayal, -16.0); } } }
    }
    /// The most respected adult of a town.
    pub fn chief(&self, town: Id) -> Option<Id> {
        let now = self.tick;
        self.towns.get(town)?.people.iter().copied().filter(|&p| self.people.get(p).is_some_and(|p| p.age(now) >= 15.0 && p.job != Job::Leader)).max_by_key(|&p| (self.people[p].renown as i32 + if self.people[p].is(tr::AMBITIOUS) { 20 } else { 0 }, p))
    }
    /// Moves a town under another state without judging how that came about.
    pub fn hand_over(&mut self, town: Id, to: Id) {
        let Some(t) = self.towns.get_mut(town) else { return };
        let from = t.state;
        if from == to { return; }
        t.state = to; t.held = 0;
        let epoch = self.states[to].epoch;
        if let Some(s) = self.states.get_mut(from) { s.towns.retain(|&x| x != town); if s.capital == town { s.capital = Id::NONE; } }
        let s = &mut self.states[to];
        if !s.towns.contains(&town) { s.towns.push(town); }
        if s.capital.none() { s.capital = town; }
        let _ = epoch;
    }

    // ---- learning ----------------------------------------------------------------------------------------

    /// Study needed now: ideas already known by neighbours are far cheaper to copy than to invent.
    pub fn price_of(&self, id: Id, t: &TechInfo) -> f32 {
        let s = &self.states[id];
        let mut k = 1.0f32;
        for (o, u) in self.states.iter() {
            if o == id || !u.known.has(t.tech) { continue; }
            let near = s.relations.iter().find(|r| r.with == o);
            k = k.min(match near { Some(r) if r.pact == Pact::Ally => 0.32, Some(r) if r.trade > 2.0 || r.pact == Pact::Trade => 0.42, Some(r) if r.border > 0.0 => 0.62, _ => 0.92 });
        }
        COST[t.epoch as usize] * t.cost * k
    }
    fn learn(&mut self, id: Id) {
        let s = &self.states[id];
        let k = s.culture.traits().learning * if self.people.get(s.leader).is_some_and(|p| p.is(tr::CLEVER)) { 1.2 } else { 1.0 };
        let gain = 0.0058 * m::pow(s.people as f32, 0.72) * k;
        let culture = s.culture as usize;
        let known = s.known;
        self.states[id].study += gain;
        if self.states[id].learning.is_none_or(|t| known.has(t)) {
            // Islanders look at the horizon sooner than others.
            let shore = self.towns.get(self.states[id].capital).is_some_and(|t| t.shore.len() > 5);
            let home = self.towns.get(self.states[id].capital).map_or(0, |t| self.land[self.map.cell(t.pos)]);
            let isle = shore && self.land.iter().filter(|&&l| l == home).count() < self.map.len() / 9;
            let taste = |t: &TechInfo| t.taste[culture] * if isle && matches!(t.tech, Tech::Sailing | Tech::Navigation) { 4.0 } else { 1.0 };
            let open: Vec<(&TechInfo, f32)> = TECHS.iter().filter(|t| !known.has(t.tech) && (t.epoch == 0 || known.count(t.epoch - 1) >= 4) && t.tech.needs().iter().all(|&n| known.has(n))).map(|t| (t, taste(t) * COST[t.epoch as usize] * t.cost / self.price_of(id, t) / (1.0 + t.epoch as f32 * 0.8))).collect();
            let sum: f32 = open.iter().map(|o| o.1 * o.1).sum();
            if sum <= 0.0 { return; }
            let mut x = self.rng.f() * sum;
            for (t, w) in &open { x -= w * w; if x <= 0.0 { self.states[id].learning = Some(t.tech); break; } }
            // What has been thought about other things, and for want of anything to find out, helps only so far.
            if let Some(t) = self.states[id].learning { let most = self.price_of(id, &TECHS[t as usize]) * 0.5; let s = &mut self.states[id]; s.study = s.study.min(most); }
        }
        let Some(t) = self.states[id].learning else { return };
        let info = &TECHS[t as usize];
        let price = self.price_of(id, info);
        let s = &mut self.states[id];
        if s.study < price { return; }
        s.study -= price; s.known.add(t); s.learning = None;
        let (state, capital) = (s.name.clone(), s.capital);
        let first = !self.states.iter().any(|(i, s)| i != id && s.known.has(t)) && !self.chronicle.since(0, |f| matches!(f, Fact::Idea { tech, .. } if *tech == t));
        // In the first ages every craft picked up from a neighbour is news.
        let from = if first || info.epoch > 1 { None } else { self.states[id].relations.iter().filter(|r| (r.pact == Pact::Ally || r.pact == Pact::Trade || r.trade > 1.0 || r.border > 0.0) && self.states.get(r.with).is_some_and(|s| s.known.has(t))).max_by(|a, b| (a.trade + a.border).total_cmp(&(b.trade + b.border)).then(b.with.cmp(&a.with))).map(|r| self.state_name(r.with)) };
        if first || from.is_some() { let pos = self.towns.get(capital).map(|t| t.pos).unwrap_or_default(); self.note(pos, if first { 2 + (info.epoch > 2) as u8 } else { 1 }, id, Fact::Idea { state, tech: t, from }); }
    }

    /// Ages come and, when too few remain to carry the knowledge, go.
    fn age_of(&mut self, id: Id) {
        let s = &self.states[id];
        let (e, old, people) = (s.known.epoch(), s.epoch, s.people as f32);
        let need = KEEPERS[old as usize];
        if people < need * 0.6 {
            self.states[id].decline += 1.0 / PER_YEAR;
            if self.states[id].decline > 14.0 {
                let top: Vec<Tech> = TECHS.iter().filter(|t| t.epoch == old && self.states[id].known.has(t.tech)).map(|t| t.tech).collect();
                if !top.is_empty() { let t = top[self.rng.below(top.len())]; self.states[id].known.drop(t); }
                self.states[id].decline = 9.0;
            }
        } else { let s = &mut self.states[id]; s.decline = (s.decline - 0.25).max(0.0); }
        if e == old { return; }
        let s = &mut self.states[id];
        s.epoch = e;
        let (name, capital, big) = (s.name.clone(), s.capital, s.towns.len() > 3);
        let pos = self.towns[capital].pos;
        if e > old {
            let first = e > self.best_epoch;
            if first { self.best_epoch = e; }
            self.fx.push(Fx::Epoch(pos, e));
            self.note(pos, if first { 5 } else if big { 3 } else { 2 }, id, Fact::Epoch { state: name, epoch: e, first });
        } else {
            self.tally.dark += 1;
            self.note(pos, 3, id, Fact::DarkAge { state: name, epoch: e });
        }
    }

    // ---- opinions ----------------------------------------------------------------------------------------

    pub fn relation(&mut self, a: Id, b: Id) -> Option<&mut Relation> {
        if a == b || !self.states.has(b) { return None; }
        let s = self.states.get_mut(a)?;
        if !s.relations.iter().any(|r| r.with == b) { s.relations.push(Relation { with: b, opinion: 0.0, pact: Pact::None, until: 0, memory: vec![], goodwill: 0.0, trade: 0.0, border: 0.0, common: 0.0 }); }
        s.relations.iter_mut().find(|r| r.with == b)
    }
    /// Whether the two know of each other at all.
    pub fn met(&self, a: Id, b: Id) -> bool { a == b || self.states.get(a).is_some_and(|s| s.relations.iter().any(|r| r.with == b)) }
    /// How strangers are received: decided by custom and by the tempers of both rulers.
    pub(crate) fn greet(&mut self, a: Id, b: Id) -> bool {
        let mut p = 0.86;
        for s in [a, b] {
            let Some(s) = self.states.get(s) else { continue };
            p -= (s.culture.traits().aggression - 0.8) * 0.32;
            let temper = self.people.get(s.leader).map_or(0, |p| p.traits);
            for (t, v) in [(tr::KIND, 0.12), (tr::CHARMING, 0.10), (tr::CURIOUS, 0.08), (tr::WRATHFUL, -0.24), (tr::TIMID, -0.10)] { if temper & t != 0 { p += v; } }
        }
        if self.states.get(a).map(|s| s.culture) == self.states.get(b).map(|s| s.culture) { p += 0.12; }
        self.rng.chance(p.clamp(0.08, 0.96))
    }
    /// Two states get to know each other. The first impression lasts for a generation.
    pub(crate) fn meet(&mut self, a: Id, b: Id, at: Vec2, friendly: bool) {
        if self.met(a, b) || !self.states.has(a) || !self.states.has(b) { return; }
        for (x, y) in [(a, b), (b, a)] { if let Some(r) = self.relation(x, y) { r.goodwill += if friendly { 7.0 } else { -7.0 }; if friendly { r.trade += 1.2; } } }
        let (na, nb) = (self.state_name(a), self.state_name(b));
        let early = self.states[a].epoch.max(self.states[b].epoch) == 0;
        self.note(at, if early { 2 } else { 1 }, a, Fact::Contact { a: na, b: nb, friendly });
    }
    /// A state that broke away knows everybody its old rulers knew.
    fn introduce(&mut self, new: Id, old: Id) {
        let known: Vec<Id> = self.states.get(old).map(|s| s.relations.iter().map(|r| r.with).collect()).unwrap_or_default();
        for o in known.into_iter().chain([old]) { if o != new { self.relation(new, o); self.relation(o, new); } }
    }
    /// Sends a few curious people to find out whose smoke that is behind the hills.
    fn explore(&mut self, id: Id) {
        let s = &self.states[id];
        if s.people < 14 || !self.rng.chance(0.045) || self.parties.iter().any(|(_, p)| p.state == id && p.errand == Errand::Scout) { return; }
        let s = &self.states[id];
        let seat = s.capital;
        let Some(t) = self.towns.get(seat) else { return };
        if t.moving || t.hunger > 0.3 { return; }
        let (pos, here, now) = (t.pos, self.land[self.map.cell(t.pos)], self.tick);
        let goal = self.towns.iter().filter(|(_, u)| u.state != id && !u.moving && !s.relations.iter().any(|r| r.with == u.state) && self.land[self.map.cell(u.pos)] == here).map(|(i, u)| (i, u.pos.distance(pos))).filter(|x| x.1 < 150.0).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((goal, _)) = goal else { return };
        let mut v: Vec<(i32, Id)> = t.people.iter().copied().filter_map(|p| {
            let q = &self.people[p];
            let a = q.age(now);
            if q.party.some() || !(16.0..46.0).contains(&a) || q.job == Job::Leader || q.sick > 0 || q.hp < 70.0 { return None; }
            Some((if q.is(tr::CURIOUS) { 24 } else { 0 } + if q.is(tr::BRAVE) { 12 } else { 0 } + if q.is(tr::CHARMING) { 10 } else { 0 } + if q.job == Job::Hunter { 6 } else { 0 } - if q.is(tr::TIMID) { 24 } else { 0 } - (a - 26.0).abs() as i32 / 3, p))
        }).collect();
        if v.len() < 5 { return; }
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let men = v.into_iter().take(3).map(|x| x.1).collect();
        let cell = self.map.cell(self.towns[goal].pos);
        self.start_party(Errand::Scout, id, seat, goal, cell, men);
    }
    pub fn opinion(&self, a: Id, b: Id) -> f32 { self.states.get(a).and_then(|s| s.relations.iter().find(|r| r.with == b)).map_or(0.0, |r| r.opinion) }
    pub fn pact(&self, a: Id, b: Id) -> Pact { self.states.get(a).and_then(|s| s.relations.iter().find(|r| r.with == b)).map_or(Pact::None, |r| r.pact) }
    fn set_pact(&mut self, a: Id, b: Id, pact: Pact, until: u64) { for (x, y) in [(a, b), (b, a)] { if let Some(r) = self.relation(x, y) { r.pact = pact; r.until = until; } } }
    /// State `a` will not forget what `b` did.
    pub fn remember(&mut self, a: Id, b: Id, cause: Cause, v: f32) {
        let Some(r) = self.relation(a, b) else { return };
        match r.memory.iter_mut().find(|m| m.0 == cause) { Some(m) => m.1 = (m.1 + v).clamp(-58.0, 40.0), None => r.memory.push((cause, v.clamp(-58.0, 40.0))) }
    }
    pub(crate) fn traded(&mut self, a: Id, b: Id, pay: f32) {
        if !self.met(a, b) { let at = self.states.get(b).and_then(|s| self.towns.get(s.capital)).map(|t| t.pos).unwrap_or_default(); self.meet(a, b, at, true); }
        for (x, y) in [(a, b), (b, a)] { if let Some(r) = self.relation(x, y) { r.trade = (r.trade + 0.35 + pay * 0.010).min(22.0); } }
    }
    /// Felling a living tree in or beside a grove of the forest people is remembered for a very long time.
    pub(crate) fn anger_forest(&mut self, cell: usize, by: Id) {
        let owner = self.map.owner[cell] as usize;
        let (hurt, v) = if owner != 0 { match self.towns.at(owner) { Some(t) if t.culture == Culture::Yrven && t.state != by => (t.state, -1.2), _ => return } } else {
            let p = self.map.center(cell);
            match self.towns.iter().find(|(_, t)| t.culture == Culture::Yrven && t.state != by && t.pos.distance_squared(p) < (t.radius + 9.0).powi(2)) { Some((_, t)) => (t.state, -0.35), None => return }
        };
        if self.states.get(by).is_none_or(|s| s.culture == Culture::Yrven) { return; }
        self.remember(hurt, by, Cause::Forest, v);
    }

    pub fn power(&self, id: Id) -> f32 {
        let Some(s) = self.states.get(id) else { return 0.0 };
        let t = s.culture.traits();
        s.people as f32 * WEAPON[s.epoch as usize] * (t.melee + t.ranged) * 0.5 * if self.people.get(s.leader).is_some_and(|p| p.is(tr::BRAVE)) { 1.1 } else { 1.0 }
    }

    fn judge(&mut self, id: Id) {
        let yearly = (self.tick / PLAN) % PER_YEAR as u64 == id.slot() as u64 % PER_YEAR as u64;
        let others: Vec<Id> = self.states.iter().map(|(i, _)| i).filter(|&i| i != id).collect();
        let all = self.people.len().max(200) as f32;
        let (my_culture, my_power, my_towns, sail) = { let s = &self.states[id]; (s.culture, self.power(id), s.towns.clone(), s.known.has(Tech::Sailing)) };
        let temper = self.people.get(self.states[id].leader).map_or(0, |p| p.traits);
        for o in others {
            if yearly || !self.states[id].relations.iter().any(|r| r.with == o) {
                let mut d = f32::MAX;
                for &a in &my_towns { let p = self.towns[a].pos; for &b in &self.states[o].towns { if let Some(t) = self.towns.get(b) { d = d.min(t.pos.distance(p)); } } }
                // Neighbours cannot miss each other; everybody else has to be found first, by land or by sea.
                let sight = if sail { 150.0 } else { 40.0 };
                if !self.met(id, o) {
                    if d > sight { continue; }
                    let warm = self.greet(id, o);
                    let at = self.towns.get(self.states[o].capital).map(|t| t.pos).unwrap_or_default();
                    self.meet(id, o, at, warm);
                }
                if d > if sail { 190.0 } else { 105.0 } { if let Some(r) = self.states[id].relations.iter_mut().find(|r| r.with == o) { r.border = 0.0; } continue; }
                // Nothing brings two states together like a third one they both dislike.
                let hated: Vec<Id> = self.states[id].relations.iter().filter(|r| r.with != o && r.opinion < -14.0).map(|r| r.with).collect();
                let common = hated.into_iter().filter(|&h| self.opinion(o, h) < -14.0).count() as f32;
                if let Some(r) = self.relation(id, o) { r.border = smooth(75.0, 22.0, d); r.common = common; }
            }
            let foes = self.wars.iter().filter(|w| (w.a == id && self.at_war(w.b, o)) || (w.b == id && self.at_war(w.a, o))).count() as f32;
            let (theirs, their_culture) = (self.power(o), self.states[o].culture);
            // A state that holds a great part of the world frightens everybody else.
            let grip = (self.states[o].people as f32 / all - 0.20).max(0.0);
            let charm = self.people.get(self.states[o].leader).is_some_and(|p| p.is(tr::CHARMING));
            let war = self.at_war(id, o);
            let forget = my_culture.traits().forget / PER_YEAR * 1.6;
            let Some(r) = self.relation(id, o) else { continue };
            for m in &mut r.memory { m.1 *= 1.0 - forget; }
            r.memory.retain(|m| m.1.abs() > 0.8);
            r.goodwill *= 0.996;
            r.trade *= 0.982;
            let want = r.memory.iter().map(|m| m.1).sum::<f32>() + r.goodwill + r.trade * 0.9 + if my_culture == their_culture { 9.0 } else { -3.0 } + match r.pact { Pact::Ally => 16.0, Pact::Trade => 6.0, _ => 0.0 } - r.border * 17.0
                + (foes * 13.0).min(26.0) + (r.common * 5.0).min(15.0) - ((theirs / my_power.max(1.0) - 1.4) * 7.0).clamp(0.0, 13.0) - (grip * 60.0).min(15.0) + if charm { 6.0 } else { 0.0 } + if temper & tr::KIND != 0 { 5.0 } else { 0.0 } - if temper & tr::WRATHFUL != 0 { 8.0 } else { 0.0 } - if war { 22.0 } else { 0.0 };
            r.opinion += (want - r.opinion) * 0.14;
        }
    }

    // ---- decisions ---------------------------------------------------------------------------------------

    fn act(&mut self, id: Id) {
        let s = &self.states[id];
        let (culture, weary, horror, people, sail) = (s.culture, s.weariness, s.horror, s.people as f32, s.known.has(Tech::Sailing));
        let temper = self.people.get(s.leader).map_or(0, |p| p.traits);
        let mine: Vec<(Id, f32, Pact, u64, f32, f32)> = s.relations.iter().map(|r| (r.with, r.opinion, r.pact, r.until, r.border, r.trade)).collect();
        let capital = self.towns[s.capital].pos;
        let land = self.land[self.map.cell(capital)];
        let hungry = s.towns.iter().map(|&t| self.towns[t].hunger).sum::<f32>() / s.towns.len() as f32;
        let wars = self.wars.iter().filter(|w| w.a == id || w.b == id).count();
        let power = self.power(id);
        let bold = culture.traits().aggression * if temper & tr::WRATHFUL != 0 { 1.4 } else { 1.0 } * if temper & tr::AMBITIOUS != 0 { 1.45 } else { 1.0 } * if temper & (tr::KIND | tr::CALM) != 0 { 0.6 } else { 1.0 } * if temper & tr::TIMID != 0 { 0.6 } else { 1.0 };

        for (o, op, pact, until, border, trade) in mine {
            let Some(u) = self.states.get(o) else { continue };
            if self.at_war(id, o) { continue; }
            let back = self.opinion(o, id);
            let theirs = self.power(o);
            let their_land = self.towns.get(u.capital).map_or(0, |t| self.land[self.map.cell(t.pos)]);
            let same = u.culture == culture;
            if pact == Pact::Truce && self.tick > until { self.set_pact(id, o, Pact::None, 0); }
            if pact == Pact::Ally && (op < -4.0 || back < -8.0) {
                self.set_pact(id, o, Pact::None, 0);
                let (a, b) = (self.state_name(id), self.state_name(o));
                let w = 1 + (self.notable(id, 5) && self.notable(o, 5)) as u8;
                self.note(capital, w, id, Fact::AllianceBroken { a, b });
                continue;
            }
            if pact == Pact::Trade && op < -14.0 { self.set_pact(id, o, Pact::None, 0); }
            if pact == Pact::None && op > 9.0 && back > 5.0 && trade > 2.5 { self.set_pact(id, o, Pact::Trade, 0); }
            if matches!(pact, Pact::None | Pact::Trade) && op > 17.0 && back > 14.0 && self.rng.chance(0.05) {
                self.set_pact(id, o, Pact::Ally, 0);
                self.tally.alliances += 1;
                let (a, b) = (self.state_name(id), self.state_name(o));
                let w = 1 + (self.notable(id, 5) && self.notable(o, 5)) as u8;
                self.note(capital, w, id, Fact::Alliance { a, b });
                continue;
            }
            // Kin join a stronger relative of their own accord.
            let small = self.states[o].towns.len() <= 2 && self.states[o].people < 170;
            if same && small && wars == 0 && self.states[id].horror < 0.5 && self.tick - self.states[o].founded > YEAR * 25 {
                let charm = temper & tr::CHARMING != 0;
                let p = if culture == Culture::Tazgar { if op > -6.0 && power > theirs * 1.9 { 0.0045 } else { 0.0 } } else if op > 16.0 && back > 12.0 && power > theirs * 2.4 { 0.0030 } else { 0.0 };
                if (self.states[id].towns.len() as f32) < culture.traits().reach * 1.1 && self.rng.chance(p * if charm { 2.5 } else { 1.0 }) { self.unite(id, o); continue; }
            }
            // War.
            if pact == Pact::Truce || pact == Pact::Ally || weary > 0.32 || wars >= 2 || people < 42.0 || (their_land != land && !sail) { continue; }
            let ratio = power / theirs.max(1.0);
            let peace = (1.0 - horror * 1.6).max(0.0) * (1.0 - weary * 2.0).max(0.0);
            let mut p = 0.0;
            let mut cause = Cause::Border;
            if op < -29.0 { p = 0.013 * ((-op - 24.0) / 22.0).min(2.2); cause = self.reason(id, o); }
            if hungry > 0.28 && border > 0.25 && p < 0.006 { p = 0.006; cause = Cause::Hunger; }
            if temper & tr::AMBITIOUS != 0 && op < 9.0 && border > 0.2 && ratio > 1.5 && p < 0.006 { p = 0.0048; cause = Cause::Conquest; }
            if culture == Culture::Skarn && op < 6.0 && border > 0.3 && p < 0.003 && self.lacks_ore(id) && !self.lacks_ore(o) { p = 0.003; cause = Cause::Ore; }
            p *= bold * smooth(0.40, 1.25, ratio) * peace;
            if self.rng.chance(p) { self.declare(id, o, cause); return; }
        }
        self.campaign(id, bold);
        self.raid(id, hungry, bold * (1.0 - horror).max(0.0));
    }
    fn lacks_ore(&self, id: Id) -> bool { !self.states[id].towns.iter().any(|&t| self.towns.get(t).is_some_and(|t| t.quarry.iter().any(|&c| self.map.ore[c as usize] != 0 && self.map.ore_left[c as usize] > 0))) }
    /// The heaviest grievance.
    fn reason(&self, a: Id, b: Id) -> Cause {
        self.states[a].relations.iter().find(|r| r.with == b).and_then(|r| r.memory.iter().filter(|m| m.1 < -3.0).min_by(|x, y| x.1.total_cmp(&y.1))).map_or(Cause::Border, |m| if m.0 == Cause::Conquest { Cause::Revenge } else { m.0 })
    }
    pub fn declare(&mut self, a: Id, b: Id, cause: Cause) {
        if a == b || self.at_war(a, b) || !self.states.has(a) || !self.states.has(b) { return; }
        // Fought over the enemy town closest to the attacker.
        let home = self.towns.get(self.states[a].capital).map(|t| t.pos).unwrap_or_default();
        let over = self.states[b].towns.iter().copied().filter_map(|t| self.towns.get(t).map(|u| (t, u.pos.distance(home)))).min_by(|x, y| x.1.total_cmp(&y.1)).map_or(Id::NONE, |x| x.0);
        self.wars.push(War { a, b, since: self.tick, cause, over, score: 0.0, dead: [0; 2], calm: self.tick });
        self.set_pact(a, b, Pact::None, 0);
        self.remember(b, a, Cause::Conquest, -14.0);
        self.tally.wars += 1;
        self.tally.began[self.states[a].culture as usize] += 1;
        let (na, nb, no) = (self.state_name(a), self.state_name(b), self.town_name(over));
        let at = self.towns.get(over).map_or(home, |t| t.pos);
        let big = self.states[a].people + self.states[b].people > 600;
        if cause != Cause::Alliance { self.note(home.lerp(at, 0.6), if big { 4 } else { 3 }, a, Fact::War { a: na, b: nb, cause, over: no }); }
        if cause == Cause::Alliance { return; }
        // Friends of the victim are asked for help; some keep their word.
        let friends: Vec<Id> = self.states[b].relations.iter().filter(|r| r.pact == Pact::Ally).map(|r| r.with).collect();
        for f in friends {
            if f == a || self.pact(f, a) == Pact::Ally { continue; }
            if self.states.get(f).is_some_and(|s| s.weariness < 0.4) && self.rng.chance(0.7) { self.declare(f, a, Cause::Alliance); }
            else { self.remember(b, f, Cause::Betrayal, -9.0); }
        }
    }

    fn unite(&mut self, big: Id, small: Id) {
        let (state, joined) = (self.state_name(big), self.state_name(small));
        let pos = self.towns.get(self.states[small].capital).map(|t| t.pos).unwrap_or_default();
        let known = self.states[small].known;
        for t in self.states[small].towns.clone() { self.hand_over(t, big); }
        // Knowledge is pooled.
        for t in &TECHS { if known.has(t.tech) && t.epoch <= self.states[big].epoch && self.rng.chance(0.5) { self.states[big].known.add(t.tech); } }
        if let Some(l) = self.people.get_mut(self.states[small].leader) { l.job = Job::None; }
        self.tally.unions += 1;
        self.note(pos, 3, big, Fact::United { state, joined });
        self.dissolve(small);
    }

    /// Sends an army against the enemy when there is a reasonable chance.
    fn campaign(&mut self, id: Id, bold: f32) {
        let foes: Vec<Id> = self.wars.iter().filter_map(|w| if w.a == id { Some(w.b) } else if w.b == id { Some(w.a) } else { None }).collect();
        if foes.is_empty() { return; }
        self.states[id].weariness = (self.states[id].weariness + 0.045 / PER_YEAR).min(1.0);
        if self.states[id].weariness > 0.72 || !self.rng.chance(0.09 + 0.05 * bold) { return; }
        let out = self.parties.iter().filter(|(_, p)| p.state == id && p.errand == Errand::Conquer).count();
        if out > self.states[id].towns.len() / 5 { return; }
        let sail = self.states[id].known.has(Tech::Sailing);
        let mut best: Option<(f32, Id, Id)> = None;
        for &f in &foes {
            for &t in &self.states[f].towns {
                let Some(u) = self.towns.get(t) else { continue };
                if u.moving { continue; }
                // Where everything has just been carried off there is nothing to fetch.
                let rest = self.lore.looted.get(&t).map_or(f32::MAX, |&x| (self.tick - x) as f32 / YEAR as f32);
                if rest < if self.states[id].culture == Culture::Tazgar { 4.0 } else { 3.0 } { continue; }
                for &m in &self.states[id].towns {
                    let v = &self.towns[m];
                    if v.people.len() < 24 || v.hunger > 0.5 || v.moving { continue; }
                    let across = self.land[self.map.cell(v.pos)] != self.land[self.map.cell(u.pos)];
                    if across && !sail { continue; }
                    let mut s = u.pos.distance(v.pos) + u.people.len() as f32 * 0.22 + if u.walled { 16.0 } else { 0.0 } + if across { 45.0 } else { 0.0 } - v.people.len() as f32 * 0.10;
                    if u.culture == self.states[id].culture && u.state != id { s -= 6.0; }
                    // Nor does a town go to and fro between two armies, as long as there is another one.
                    s += 45.0 * smooth(12.0, 3.0, rest.min(12.0));
                    if best.is_none_or(|b| s < b.0) { best = Some((s, m, t)); }
                }
            }
        }
        let Some((_, from, target)) = best else { return };
        let levy = if self.states[id].culture == Culture::Tazgar { 0.20 } else { 0.17 };
        let mut men = self.levy(from, levy, 46);
        // Neighbouring garrisons of the same state join in.
        let home = self.towns[from].pos;
        let more: Vec<Id> = self.states[id].towns.iter().copied().filter(|&t| t != from && self.towns[t].pos.distance(home) < 46.0 && !self.towns[t].moving).collect();
        for t in more { if men.len() < 70 { men.extend(self.levy(t, levy * 0.6, 20)); } }
        let guard = { let u = &self.towns[target]; (u.jobs[Job::Soldier as usize] as f32 + u.people.len() as f32 * 0.16) * if !u.walled { 1.0 } else if self.knows(u.state, Tech::Bastions) { 1.6 } else { 1.35 } * WEAPON[self.states[u.state].epoch as usize] };
        let force = men.len() as f32 * WEAPON[self.states[id].epoch as usize];
        if men.len() < 8 || force < guard * 0.72 / bold.clamp(0.8, 1.6) { return; }
        let cell = self.map.cell(self.towns[target].pos);
        self.start_party(Errand::Conquer, id, from, target, cell, men);
    }
    /// Picks fighters from a town: soldiers first, then whoever can hold a spear.
    pub fn levy(&self, town: Id, share: f32, most: usize) -> Vec<Id> {
        let now = self.tick;
        let t = &self.towns[town];
        let mut v: Vec<(i32, Id)> = t.people.iter().copied().filter_map(|p| {
            let q = &self.people[p];
            let a = q.age(now);
            // Nobody is called up who is still on the way home from far away: the others would wait for them in vain.
            if q.pos.distance(t.pos) > t.radius + 45.0 { return None; }
            if q.party.some() || !(16.0..56.0).contains(&a) || q.job == Job::Leader || q.sick > 0 || q.hp < 60.0 || q.dose > 0.5 { return None; }
            Some((if q.job == Job::Soldier { 100 } else { 0 } + if q.is(tr::BRAVE) { 22 } else { 0 } + if q.is(tr::HARDY) { 10 } else { 0 } + if q.job == Job::Hunter { 16 } else { 0 } - if q.is(tr::TIMID) { 30 } else { 0 } - if q.female { 6 } else { 0 } - (a - 28.0).abs() as i32 / 2, p))
        }).collect();
        v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let n = ((t.people.len() as f32 * share) as usize).max(v.iter().filter(|x| x.0 > 70).count()).min(most);
        v.into_iter().take(n).map(|x| x.1).collect()
    }

    /// Riders of the steppe take what they lack from those who have it.
    fn raid(&mut self, id: Id, hungry: f32, bold: f32) {
        let s = &self.states[id];
        if s.culture != Culture::Tazgar && hungry < 0.45 { return; }
        // In the first age it is a custom of the young, later a matter of state.
        let custom = match (s.culture, s.epoch) { (Culture::Tazgar, 0) => 0.034, (Culture::Tazgar, _) => 0.018, _ => 0.0 };
        let p = (custom + hungry * if custom > 0.0 { 0.05 } else { 0.010 }) * bold;
        if s.weariness > 0.6 || !self.rng.chance(p) { return; }
        let from = s.towns[self.rng.below(s.towns.len())];
        let v = &self.towns[from];
        if v.people.len() < 20 || v.moving || self.parties.iter().any(|(_, p)| p.from == from) { return; }
        let (pos, here) = (v.pos, self.land[self.map.cell(v.pos)]);
        let target = self.towns.iter().filter(|(i, t)| t.state != id && t.stock[0] > 50.0 && !t.moving && self.lore.looted.get(i).is_none_or(|&x| self.tick - x > YEAR * 2) && self.land[self.map.cell(t.pos)] == here && !matches!(self.pact(id, t.state), Pact::Ally | Pact::Trade | Pact::Truce) && self.opinion(id, t.state) < 12.0)
            .map(|(i, t)| (i, t.pos.distance(pos) + if t.walled { 30.0 } else { 0.0 } - (t.stock[0] * 0.02).min(20.0) + if t.culture == Culture::Tazgar { 20.0 } else { 0.0 })).filter(|x| x.1 < 120.0).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((target, _)) = target else { return };
        let men = self.levy(from, 0.24, 18);
        if men.len() < 5 { return; }
        let cell = self.map.cell(self.towns[target].pos);
        self.start_party(Errand::Raid, id, from, target, cell, men);
    }

    // ---- peace -------------------------------------------------------------------------------------------

    fn talks(&mut self) {
        let mut i = 0;
        while i < self.wars.len() {
            let w = self.wars[i].clone();
            let (Some(a), Some(b)) = (self.states.get(w.a), self.states.get(w.b)) else { self.wars.remove(i); self.stand_down(&w); continue };
            let years = (self.tick - w.since) as f32 / YEAR as f32;
            let quiet = (self.tick - w.calm) as f32 / YEAR as f32;
            let tired = a.weariness.min(b.weariness) + a.weariness.max(b.weariness) * 0.4 + (a.horror + b.horror) * 0.7;
            let ruin = (a.people as f32).min(b.people as f32) < 30.0;
            // Whoever has what the war was about sees no reason to go on.
            let won = w.cause != Cause::Alliance && self.towns.get(w.over).is_some_and(|t| t.state == w.a);
            let p = 0.004 + if tired > 0.45 { 0.10 * (tired - 0.30) } else { 0.0 } + smooth(3.0, 9.0, quiet) * 0.09 + smooth(8.0, 26.0, years) * 0.05 + if w.score.abs() > 45.0 { 0.03 } else { 0.0 } + if ruin { 0.02 } else { 0.0 } + if won { 0.06 } else { 0.0 };
            if years > 1.5 && self.rng.chance(p) { self.wars.remove(i); self.make_peace(&w); continue; }
            i += 1;
        }
    }
    /// Friends who came to help have nothing left to fight for once the war they joined is over.
    fn stand_down(&mut self, over: &War) {
        if over.cause == Cause::Alliance { return; }
        let helps = |w: &War| w.cause == Cause::Alliance && w.b == over.a && w.since == over.since;
        let done: Vec<War> = self.wars.iter().filter(|w| helps(w)).cloned().collect();
        self.wars.retain(|w| !helps(w));
        for w in done { if self.states.has(w.a) && self.states.has(w.b) { self.make_peace(&w); } }
    }
    pub fn make_peace(&mut self, w: &War) {
        self.stand_down(w);
        let until = self.tick + YEAR * 14;
        self.set_pact(w.a, w.b, Pact::Truce, until);
        let (a, b) = (self.state_name(w.a), self.state_name(w.b));
        let winner = if w.score > 14.0 { Some(a.clone()) } else if w.score < -14.0 { Some(b.clone()) } else { None };
        let years = ((self.tick - w.since) / YEAR) as u16;
        let dead = w.dead[0] + w.dead[1];
        let pos = { let x = self.towns.get(self.states[w.a].capital).map(|t| t.pos).unwrap_or_default(); let y = self.towns.get(self.states[w.b].capital).map(|t| t.pos).unwrap_or(x); x.lerp(y, 0.5) };
        for (x, y, k) in [(w.a, w.b, 0), (w.b, w.a, 1)] { if w.dead[k] > 6 { self.remember(x, y, Cause::Slain, -(w.dead[k] as f32 * 0.35).min(16.0)); } }
        // Armies in the field turn around.
        let back: Vec<Id> = self.parties.iter().filter(|(_, p)| p.errand == Errand::Conquer && ((p.state == w.a && self.towns.get(p.town).is_none_or(|t| t.state == w.b)) || (p.state == w.b && self.towns.get(p.town).is_none_or(|t| t.state == w.a)))).map(|(i, _)| i).collect();
        for p in back { self.go_home(p); }
        if w.cause != Cause::Alliance { self.note(pos, if dead > 60 { 3 } else { 2 }, w.a, Fact::Peace { a, b, winner, years, dead }); }
    }
    /// Adds the outcome of a fight to the running war.
    pub fn score(&mut self, winner: Id, loser: Id, v: f32) {
        let now = self.tick;
        if let Some(w) = self.wars.iter_mut().find(|w| (w.a == winner && w.b == loser) || (w.b == winner && w.a == loser)) { w.score += if w.a == winner { v } else { -v }; w.calm = now; }
    }

    // ---- unrest ------------------------------------------------------------------------------------------

    pub(crate) fn stir(&mut self, id: Id, mood: f32, foreign: f32, weary: f32) {
        let t = &self.towns[id];
        let Some(s) = self.states.get(t.state) else { return };
        let lead = self.people.get(s.leader).map_or(0, |p| p.traits);
        let cap = s.capital == id;
        let dist = self.towns.get(s.capital).map_or(0.0, |c| c.pos.distance(t.pos));
        let reach = s.culture.traits().reach * (1.0 + s.epoch as f32 * 0.16 + if s.known.has(Tech::Law) { 0.2 } else { 0.0 } + if s.known.has(Tech::Railways) { 0.35 } else { 0.0 } + if s.known.has(Tech::Telegraph) { 0.25 } else { 0.0 });
        let over = ((s.towns.len() as f32 - reach) / reach).max(0.0) * 0.55;
        let far = smooth(40.0, 130.0, dist) * if s.known.has(Tech::Telegraph) { 0.12 } else { 0.20 };
        let alien = if t.culture != s.culture { 0.32 } else { 0.0 } + foreign * 0.08;
        let pop = t.people.len() as f32;
        let guard = (t.jobs[Job::Soldier as usize] as f32 / pop * 2.5).min(0.14);
        let rule = if lead & tr::CRUEL != 0 { 0.10 } else { 0.0 } - if lead & tr::KIND != 0 { 0.07 } else { 0.0 } - if lead & tr::CHARMING != 0 { 0.06 } else { 0.0 } + if s.culture == Culture::Skarn && t.wealth < 0.0 { 0.07 } else { 0.0 };
        // Large realms grow old: after a few generations nobody in the provinces remembers why they belong together.
        let age = self.tick.saturating_sub(s.broken) as f32 / YEAR as f32;
        let old = if s.towns.len() >= 4 { smooth(70.0, 190.0, age) * 0.12 } else { 0.0 };
        // After a disaster people cling to their own, but blame a stranger.
        let kin = if t.culture == s.culture { t.dread * 0.07 } else { 0.0 };
        let want = 0.60 * (1.0 - t.mood) + 0.18 * (0.6 - mood) + t.hunger * 0.28 - kin + if cap { 0.0 } else { far + over + alien + old } + weary * 0.14 + rule - guard - if s.known.has(Tech::Law) { 0.05 } else { 0.0 } + if t.discord > self.tick { 0.55 } else { 0.0 } - 0.06;
        let (state, pos, founded) = (t.state, t.pos, t.founded);
        let u = lerp(t.unrest, want.clamp(0.0, 1.2), 0.035);
        self.towns[id].unrest = u;
        if self.tick - founded < YEAR * 8 { return; }
        if cap { if u > 0.70 && pop > 20.0 && self.rng.chance(0.03) { self.coup(state, id, pos); } }
        else if u > 0.60 && pop > 22.0 && self.rng.chance(0.028 * (1.0 + (u - 0.6) * 5.0)) { self.revolt(id); }
    }
    fn coup(&mut self, state: Id, town: Id, pos: glam::Vec2) {
        let Some(new) = self.chief(town) else { return };
        let old = self.states[state].leader;
        self.crown(state, new, false);
        let p = &self.people[new];
        let (name, female) = (p.name(), p.female);
        if self.people.has(old) && self.rng.chance(0.6) { self.kill(old, Fate::Wound); }
        self.towns[town].unrest = 0.35;
        self.states[state].weariness *= 0.5;
        self.states[state].stability *= 0.6;
        let st = self.state_name(state);
        self.note(pos, 3, state, Fact::Coup { state: st, name, female });
        self.rally(town);
        self.tally.revolts += 1;
    }
    fn revolt(&mut self, id: Id) {
        let t = &self.towns[id];
        let (old, culture, pos, name) = (t.state, t.culture, t.pos, t.name.clone());
        let Some(chief) = self.chief(id) else { return };
        let from = self.state_name(old);
        // Fellow sufferers nearby rise as well.
        let more: Vec<Id> = self.states[old].towns.iter().copied().filter(|&t| t != id && t != self.states[old].capital && self.towns[t].unrest > 0.45 && self.towns[t].culture == culture && self.towns[t].pos.distance(pos) < 48.0).collect();
        self.tally.revolts += 1;
        // A people under foreign rule returns to its kin if there is a friendly state next door.
        let kin = if culture != self.states[old].culture { self.states.iter().filter(|(i, s)| *i != old && s.culture == culture).filter_map(|(i, s)| self.towns.get(s.capital).map(|c| (i, c.pos.distance(pos)))).filter(|x| x.1 < 75.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0) } else { None };
        let to = match kin {
            Some(k) if self.rng.chance(0.6) => { let st = self.state_name(k); self.note(pos, 3, k, Fact::TownFreed { town: name, state: st, from }); k }
            _ => {
                self.note(pos, 3, old, Fact::Revolt { town: name, state: from });
                let (known, epoch) = (self.states[old].known, self.states[old].epoch);
                let n = self.new_state(culture, chief);
                let s = &mut self.states[n];
                s.known = known; s.epoch = epoch;
                self.introduce(n, old);
                n
            }
        };
        // The strangers' men are driven out, and not every house survives that night.
        if culture != self.states[old].culture { self.torch(id); }
        for t in [id].into_iter().chain(more) { self.hand_over(t, to); self.towns[t].unrest = 0.15; self.rally(t); }
        self.states[old].stability *= 0.7;
        self.remember(old, to, Cause::Betrayal, -24.0);
        self.remember(to, old, Cause::Liberation, -20.0);
        if self.people.get(self.states[old].leader).is_none_or(|p| !p.is(tr::KIND)) && self.rng.chance(0.55) { self.declare(old, to, Cause::Betrayal); }
    }

    /// In the first ages a daughter town far from home soon obeys nobody: its people choose a head of their own.
    pub(crate) fn part_ways(&mut self, id: Id) {
        let t = &self.towns[id];
        let (old, culture, pos, town) = (t.state, t.culture, t.pos, t.name.clone());
        let Some(s) = self.states.get(old) else { return };
        if s.epoch > 1 || s.towns.len() < 3 { return; }
        let far = self.towns.get(s.capital).map_or(0.0, |c| c.pos.distance(pos));
        let free = match culture { Culture::Tazgar => 1.3, Culture::Yrven => 0.7, _ => 1.0 } * if s.epoch == 1 { 0.5 } else { 1.0 };
        let (known, epoch, from) = (s.known, s.epoch, s.name.clone());
        if !self.rng.chance((0.10 + 0.30 * smooth(24.0, 64.0, far)) * free) { return; }
        let Some(chief) = self.chief(id) else { return };
        let new = self.new_state(culture, chief);
        let s = &mut self.states[new];
        s.known = known; s.epoch = epoch;
        self.introduce(new, old);
        self.hand_over(id, new);
        self.remember(old, new, Cause::Betrayal, -9.0);
        let state = self.state_name(new);
        self.note(pos, 2, new, Fact::Seceded { town, state, from });
    }

    /// An epidemic is over when nobody carries it any more.
    fn watch_plague(&mut self) {
        let Some(p) = &self.plague else { return };
        if self.tick - p.since < YEAR / 2 { return; }
        let (dead, since) = (p.dead, p.since);
        let sick = self.people.iter().filter(|(_, p)| p.sick > 0).count();
        if sick > 0 { if let Some(p) = &mut self.plague { p.cases = sick as u32; } return; }
        self.plague = None;
        self.plagued_until = self.tick + YEAR * 22;
        let pos = self.chronicle.entries.iter().rev().find(|e| matches!(e.fact, Fact::PlagueBegan { .. }) && e.tick >= since).map(|e| e.pos).unwrap_or_default();
        if dead > 4 { self.note(pos, if dead > 120 { 4 } else { 3 }, Id::NONE, Fact::PlagueEnded { dead }); }
    }
}
