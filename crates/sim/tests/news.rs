//! What the chronicle says has to be true, and what happens in the world has to matter.
use glam::{Vec2, vec2};
use mundarium_sim::{chronicle::*, culture::*, map::*, model::*, power::*, util::Id, world::*};

fn world(seed: u64, size: u16) -> World { World::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, disasters: 0, ..Default::default() }) }
fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
fn biggest(w: &World) -> (Id, Vec2) { w.towns.iter().max_by_key(|(_, t)| t.people.len()).map(|(i, t)| (i, t.pos)).unwrap() }

#[test]
fn strangers_meet_and_remember_each_other() {
    let mut w = world(302, 256);
    let mut scouts = 0;
    for _ in 0..25 * 15 { run(&mut w, 40); scouts = scouts.max(w.parties.iter().filter(|(_, p)| p.errand == Errand::Scout).count()); }
    let met: Vec<(String, String)> = w.chronicle.entries.iter().filter_map(|e| if let Fact::Contact { a, b, .. } = &e.fact { Some((a.clone(), b.clone())) } else { None }).collect();
    assert!(scouts > 0, "nobody went to look");
    assert!(met.len() >= 4, "only {met:?} in 25 years");
    let by_name = |n: &str| w.states.iter().find(|(_, s)| s.name == n).map(|x| x.0);
    for (a, b) in &met {
        let (Some(a), Some(b)) = (by_name(a), by_name(b)) else { continue };
        assert!(w.met(a, b) && w.met(b, a), "both sides know of the meeting");
    }
    let mut pairs: Vec<(String, String)> = met.iter().map(|(a, b)| if a < b { (a.clone(), b.clone()) } else { (b.clone(), a.clone()) }).collect();
    let n = pairs.len(); pairs.sort(); pairs.dedup();
    assert_eq!(n, pairs.len(), "a first meeting happens once");
    assert!(w.parties.iter().all(|(_, p)| p.errand != Errand::Scout || w.tick - p.since < YEAR * 6), "scouts come home");
}

/// Share of the sick who die, with and without what later ages know.
fn deadly(known: bool) -> f32 {
    let (mut ill, mut dead) = (0, 0);
    // Where medicine is known few fall ill at all, so it takes many towns to learn how many of them die.
    for seed in [5, 7, 9, 11, 13, 15, 17, 19, 21, 23, 25, 27] {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 16);
        if known { let all: Vec<Id> = w.states.iter().map(|x| x.0).collect(); for s in all { for t in Tech::ALL { w.states[s].known.add(t); } } }
        let (_, p) = biggest(&w);
        w.cast(Power::Plague, p, p, 1).unwrap();
        // Only those whom this plague has taken: people also die suddenly, or old.
        let (mut seen, mut taken) = (std::collections::BTreeSet::new(), 0);
        for _ in 0..YEAR * 3 { run(&mut w, 1); seen.extend(w.people.iter().filter(|(_, p)| p.sick > 0).map(|x| x.0)); taken = w.plague.as_ref().map_or(taken, |p| taken.max(p.dead)); }
        ill += seen.len();
        dead += taken;
    }
    println!("{ill} fell ill, {dead} died");
    assert!(ill > 60, "only {ill} fell ill");
    dead as f32 / ill as f32
}
#[test]
fn a_plague_is_deadly_until_medicine_is_known() {
    let (early, late) = (deadly(false), deadly(true));
    assert!((0.12..0.60).contains(&early), "{early} of the sick die in the first age");
    assert!(late < early * 0.6, "{early} before medicine, {late} after");
}

#[test]
fn people_flee_from_what_really_happened() {
    let mut told = 0;
    for (seed, power, peril) in [(5, Power::Meteor, Peril::Meteor), (7, Power::Bomb, Peril::Bomb)] {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 20);
        let (_, p) = biggest(&w);
        w.cast(power, p + vec2(3.0, 2.0), p, 1).unwrap();
        run(&mut w, YEAR * 5);
        for e in &w.chronicle.entries {
            if let Fact::Exodus { peril: q, .. } | Fact::TownLost { peril: Some(q), .. } = &e.fact { told += 1; assert_ne!(*q, Peril::Volcano, "there is no volcano here"); if matches!(q, Peril::Meteor | Peril::Bomb) { assert_eq!(*q, peril); } }
        }
    }
    assert!(told > 0, "nobody left after a catastrophe");
}

#[test]
fn a_house_falls_when_the_ground_under_it_is_torn() {
    let mut w = world(7, 192);
    run(&mut w, YEAR * 14);
    let (id, _) = biggest(&w);
    let (b, p) = w.towns[id].buildings.iter().filter_map(|&b| w.buildings.get(b).filter(|x| x.kind == Kind::House && x.ready()).map(|x| (b, x.pos))).next().unwrap();
    assert!(w.relief(Kind::House, p) < 1.5, "it was built on fairly level ground");
    // A hill is raised at one corner until the plot is as steep as a wall.
    let stands = |w: &World| w.buildings.get(b).is_some_and(|b| b.ruin == 0);
    for _ in 0..60 { if !stands(&w) { break; } let _ = w.cast(Power::Raise, p + vec2(1.6, 1.0), p, 0); run(&mut w, 2); }
    let steep = w.relief(Kind::House, p);
    assert!(steep > 1.9, "the slope is only {steep}");
    run(&mut w, YEAR * 3);
    assert!(!stands(&w), "the house still stands on a slope of {steep}");
}

#[test]
fn a_pack_is_a_danger_to_people() {
    let mut dead = 0;
    for seed in [5, 7, 9] {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 12);
        let (_, p) = biggest(&w);
        let before = w.tally.by_beast;
        for d in [vec2(9.0, 0.0), vec2(-9.0, 2.0), vec2(1.0, 9.0)] { let _ = w.cast(Power::Pack, p + d, p, 2); }
        run(&mut w, YEAR * 3);
        let n = w.tally.by_beast - before;
        if n > 0 { assert!(w.chronicle.entries.iter().any(|e| matches!(e.fact, Fact::Mauled { .. })), "and people talk about it"); }
        dead += n;
        assert!(w.people.len() > 60, "but it does not wipe a town out");
    }
    assert!(dead >= 2, "only {dead} victims of nine packs");
}

#[test]
fn old_age_comes_late() {
    let mut w = world(301, 256);
    run(&mut w, YEAR * 60);
    let mut n = 0;
    for e in &w.chronicle.entries { if let Fact::LeaderDied { age, fate, .. } = &e.fact { n += 1; if *fate == Fate::Age { assert!(*age >= 42, "somebody died of old age at {age}"); } } }
    assert!(n > 5, "only {n} rulers died in 60 years");
}
