//! What the world remembers: losses are counted and told, towns mourn what really happened to them, hunger kills, and an old
//! world still has something to tell.
use glam::{Vec2, vec2};
use mundarium_sim::{chronicle::*, map::*, model::*, power::*, util::Id, world::*};

fn world(seed: u64, size: u16) -> World { World::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, disasters: 0, ..Default::default() }) }
fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
fn biggest(w: &World) -> (Id, Vec2) { w.towns.iter().max_by_key(|(_, t)| t.people.len()).map(|(i, t)| (i, t.pos)).unwrap() }
/// Holds the button down for a while, as a player does with everything that is poured.
fn pour(w: &mut World, power: Power, at: Vec2, size: u8, ticks: usize) { for _ in 0..ticks { let _ = w.cast(power, at, at, size); run(w, 1); } }
/// Tolls told since `from` for one kind of danger: the dead and the ruins.
fn tolls(w: &World, from: u64, what: Peril) -> Vec<(u32, u32)> {
    w.chronicle.entries.iter().filter(|e| e.tick >= from).filter_map(|e| match &e.fact { Fact::Disaster { peril, dead, .. } if *peril == what => Some((*dead, 0)), Fact::Havoc { peril, dead, ruins, .. } if *peril == what => Some((*dead, *ruins)), _ => None }).collect()
}

#[test]
fn black_mist_is_told_and_mourned() {
    let (mut dead, mut told) = (0, 0);
    for seed in [5, 7, 9] {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 22);
        let (id, p) = biggest(&w);
        let (from, before, mood) = (w.tick, w.tally.by_peril, w.towns[id].mood);
        // Raiders may set a house on fire in these years. Who dies there is no victim of the mist, and who has died there
        // before it came is not counted at all.
        let mut others = std::collections::BTreeMap::new();
        let mut note = |w: &World| for l in w.lore.losses.iter().filter(|l| l.peril != Peril::Gas) {
            let e = others.entry((l.town, l.since, format!("{:?}", l.peril))).or_insert((if w.tick == from { l.dead } else { 0 }, 0));
            e.1 = l.dead;
        };
        note(&w);
        let mut run = |w: &mut World, ticks: u64| for _ in 0..ticks { run(w, 1); note(w); };
        pour(&mut w, Power::Mist, p, 2, 20);
        run(&mut w, YEAR);
        let n = w.tally.by_peril - before;
        let list = tolls(&w, from, Peril::Gas);
        if n > 5 && w.towns.has(id) {
            assert!(!list.is_empty(), "{n} people died in the mist and nobody wrote it down");
            let t = &w.towns[id];
            assert_eq!(t.scar, Some(Peril::Gas), "the town of {} mourns something else", t.name);
            assert!(t.dread > 0.2, "{n} dead of {} and the dread is only {}", t.people.len() as u32 + n, t.dread);
            assert!(t.mood < mood - 0.05, "moods went from {mood} to {}", t.mood);
        }
        // In a hollow the mist may lie for two years and take one who comes too near; those are told a little later.
        run(&mut w, YEAR * 3);
        dead += w.tally.by_peril - before - others.values().map(|(was, now)| now - was).sum::<u32>();
        told += tolls(&w, from, Peril::Gas).iter().map(|x| x.0).sum::<u32>();
    }
    assert!(dead > 20, "only {dead} victims of three mists");
    assert_eq!(dead, told, "the chronicle counts every victim once");
}

#[test]
fn fire_and_flood_leave_a_line_with_their_toll() {
    for (power, peril) in [(Power::Fire, Peril::Fire), (Power::Flood, Peril::Flood)] {
        let mut told = 0;
        for seed in [5, 7, 9, 11] {
            let mut w = world(seed, 192);
            run(&mut w, YEAR * 20 + YEAR / 3);
            let (id, _) = biggest(&w);
            let homes: Vec<Vec2> = w.towns[id].buildings.iter().filter_map(|&b| w.buildings.get(b)).filter(|b| b.kind == Kind::House).map(|b| b.pos).collect();
            let (from, stood) = (w.tick, w.buildings.iter().filter(|(_, b)| b.ruin == 0 && b.done >= 1.0).count());
            for q in homes.iter().step_by(3).take(4) { pour(&mut w, power, *q, 2, 15); }
            run(&mut w, YEAR);
            println!("{peril:?} {seed}: dead {} open {:?} told {:?}", w.tally.by_peril, w.lore.losses, tolls(&w, from, peril));
            let list = tolls(&w, from, peril);
            told += list.len();
            assert!(list.iter().all(|x| x.0 + x.1 > 0 && x.1 < stood as u32), "{list:?}");
        }
        assert!(told > 0, "{peril:?} in four towns, and not a line about it");
    }
}

#[test]
fn a_town_names_its_heaviest_grief_and_forgets_in_time() {
    let (mut named, mut forgot) = (0, 0);
    for seed in 7..=18 {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 24);
        let (id, p) = biggest(&w);
        w.cast(Power::Quake, p + vec2(3.0, 0.0), p + vec2(9.0, 0.0), 1).unwrap();
        run(&mut w, YEAR);
        if !w.towns.has(id) { continue; }
        let first = (w.towns[id].scar, w.towns[id].dread);
        assert_eq!(first.0, Some(Peril::Quake), "seed {seed}");
        // Something worse takes its place in memory at once.
        for d in [vec2(1.0, 1.0), vec2(-4.0, 3.0)] { w.cast(Power::Bomb, p + d, p, 1).unwrap(); run(&mut w, 60); }
        run(&mut w, YEAR / 2);
        if !w.towns.has(id) { continue; }
        // Two bombs that hit gardens are less than an earthquake that took half of the houses, and then that one stays in memory.
        let grief = |p: Peril| w.lore.grief.get(&id).and_then(|l| l.iter().find(|g| g.0 == p)).map_or(0.0, |g| g.1);
        let (shaken, bombed) = (grief(Peril::Quake), grief(Peril::Bomb));
        assert!(bombed > 0.1, "seed {seed}: nobody minds two bombs");
        if bombed <= shaken { assert_eq!(w.towns[id].scar, Some(Peril::Quake), "seed {seed}: {shaken} {bombed}"); continue; }
        assert_eq!(w.towns[id].scar, Some(Peril::Bomb), "seed {seed}: after {first:?} came bombs, and dread is {}", w.towns[id].dread);
        named += 1;
        let deep = w.towns[id].dread;
        // A later war or famine is a grief of its own. Where none came, the bombs have to be half forgotten.
        let (mut low, mut fresh) = (deep, false);
        for _ in 0..25 * 10 {
            run(&mut w, YEAR / 10);
            let Some(t) = w.towns.get(id) else { fresh = true; break };
            fresh |= t.dread > low + 0.02;
            low = t.dread;
        }
        println!("seed {seed}: dread {deep:.2}, 25 years later {low:.2} {:?}, new grief {fresh}", w.towns.get(id).map(|t| t.scar));
        if w.towns.has(id) { assert_ne!(w.towns[id].scar, Some(Peril::Quake), "seed {seed}"); }
        if !fresh { assert!(low < deep * 0.5, "seed {seed}: 25 years later: {deep} {low}"); }
        // Whatever else may have happened since, the bombs themselves are half forgotten.
        if w.towns.has(id) { let now = w.lore.grief.get(&id).and_then(|l| l.iter().find(|g| g.0 == Peril::Bomb)).map_or(0.0, |g| g.1); assert!(now < bombed * 0.5, "seed {seed}: the bombs weighed {bombed}, and {now} after 25 years"); forgot += 1; }
    }
    assert!(named >= 6 && forgot >= 3, "{named} towns named the bombs, {forgot} had time to forget");
}

/// Empties the barns of a town and lets no rain fall on it.
fn starve(w: &mut World, id: Id, years: f32) {
    let p = w.towns[id].pos;
    w.towns[id].stock[Good::Food as usize] = 0.0;
    w.start_drought(p, 24.0, years * YEAR as f32);
}
#[test]
fn famine_kills_and_its_end_is_told() {
    let (mut starved, mut hard, mut ended) = (0, 0, 0);
    for seed in [3, 5, 7, 9, 11, 13, 16, 21] {
        let mut w = world(seed, 192);
        run(&mut w, YEAR * 40);
        let (id, _) = biggest(&w);
        let (from, before) = (w.tick, w.tally.by_hunger);
        starve(&mut w, id, 1.8);
        // Some towns take years to recover, others are left; either way there comes a day without famine, and it is told.
        let mut known: std::collections::BTreeMap<Id, (String, u32)> = Default::default();
        for half in 0..27 {
            run(&mut w, YEAR / 2);
            if half < 3 && w.towns.has(id) { w.towns[id].stock[Good::Food as usize] *= 0.2; }
            for (&t, h) in &w.lore.hunger { if h.1 > 2 && let Some(x) = w.towns.get(t) { known.insert(t, (x.name.clone(), h.1)); } }
            for t in known.keys().copied().filter(|t| !w.lore.hunger.contains_key(t)).collect::<Vec<_>>() {
                let (name, n) = known.remove(&t).unwrap();
                let end = w.chronicle.entries.iter().filter(|e| e.tick >= from).find_map(|e| match &e.fact { Fact::FamineEnded { town, dead } if *town == name => Some(*dead), Fact::TownLost { town, .. } if *town == name => Some(0), _ => None });
                println!("seed {seed}: {n} starved in {name}, {}", match end { Some(0) => "the town is gone".into(), Some(d) => format!("the chronicle says {d}"), None => "nobody knows".to_string() });
                assert!(end.is_some_and(|d| d == 0 || d >= n), "{n} people starved in {name} and the chronicle says {end:?}");
                hard += 1;
                if end != Some(0) { ended += 1; }
            }
            if half > 8 && w.lore.hunger.is_empty() { break; }
        }
        assert!(known.is_empty(), "still hungry after thirteen years: {known:?}");
        starved += w.tally.by_hunger - before;
        assert!(w.people.len() > 40, "one famine is not the end of the world");
        assert!(w.chronicle.entries.iter().any(|e| e.tick >= from && matches!(e.fact, Fact::DroughtEnded { rain: false, .. })), "the drought came to an end");
    }
    println!("{starved} starved, {hard} hard famines, {ended} of them survived");
    assert!(starved >= 16, "only {starved} people starved in eight famines");
    assert!(hard >= 2 && ended >= 1, "{hard} hard famines, {ended} survived");
}

#[test]
fn rain_from_above_breaks_a_drought() {
    let dry = |rain: bool| {
        let mut w = world(9, 192);
        run(&mut w, YEAR * 20 + 60);
        let (id, p) = biggest(&w);
        let awe = w.towns[id].awe;
        w.start_drought(p, 20.0, YEAR as f32 * 1.5);
        let at = w.tick;
        assert!(w.parched(p) > 0.99 && w.parched(p + vec2(60.0, 0.0)) == 0.0);
        run(&mut w, 200);
        if rain { for d in [vec2(0.0, 0.0), vec2(9.0, 0.0), vec2(-9.0, 4.0), vec2(0.0, -9.0)] { let _ = w.cast(Power::Rain, p + d, p, 2); } }
        while w.hazards.iter().any(|h| matches!(h, Hazard::Drought { .. })) && w.tick < at + YEAR * 3 { run(&mut w, 20); }
        let thanks = w.towns.get(id).map_or(0.0, |t| t.awe - awe);
        (w.tick - at, w.chronicle.entries.iter().rev().find_map(|e| if let Fact::DroughtEnded { rain, .. } = &e.fact { Some(*rain) } else { None }), thanks)
    };
    let (long, told, _) = dry(false);
    assert!((YEAR..=YEAR * 3 / 2 + 40).contains(&long) && told == Some(false), "without help it lasted {long} ticks, {told:?}");
    let (short, told, thanks) = dry(true);
    assert!(short < long * 2 / 3 && told == Some(true), "with rain it lasted {short} ticks instead of {long}, {told:?}");
    assert!(thanks > 0.1, "nobody was thankful: {thanks}");
}

#[test]
fn a_plundered_town_is_left_alone_for_a_while() {
    let (mut sacked, mut soon) = (0, vec![]);
    for seed in [201, 204] {
        let mut w = world(seed, 256);
        for _ in 0..150 { run(&mut w, YEAR); }
        let mut last: std::collections::BTreeMap<String, u64> = Default::default();
        for e in &w.chronicle.entries { if let Fact::TownSacked { town, .. } = &e.fact {
            sacked += 1;
            if let Some(t) = last.insert(town.clone(), e.tick) && e.tick - t < YEAR { soon.push((town.clone(), t / YEAR, e.tick / YEAR)); }
        } }
    }
    println!("{sacked} towns sacked");
    assert!(sacked > 0 && soon.is_empty(), "sacked twice within a year: {soon:?}");
}

#[test]
fn an_age_of_the_climate_begins_and_ends_and_barns_feel_it() {
    let (mut kinds, mut worst) = (std::collections::BTreeSet::new(), 1.0f32);
    for seed in 1..6 {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 128, ..Default::default() }, disasters: 0, ..Default::default() });
        let mut open: Option<Clime> = None;
        for _ in 0..110 { run(&mut w, YEAR); worst = worst.min(w.yield_of_the_year()); if w.people.is_empty() { break; } }
        for e in &w.chronicle.entries { match &e.fact {
            Fact::ClimeBegan { clime } => { assert!(open.is_none(), "{clime:?} began before {open:?} was over"); assert!(e.tick >= YEAR * 9); open = Some(*clime); kinds.insert(format!("{clime:?}")); }
            Fact::ClimeEnded { clime, years } => { assert_eq!(open.take(), Some(*clime)); assert!(*years >= 2, "an age of {years} years"); }
            _ => {}
        } }
    }
    assert!(kinds.len() >= 2, "only {kinds:?} in five worlds");
    assert!(worst < 0.9, "the worst harvest was {worst}");
}

/// A young world has its first times, and each of them only once.
#[test]
fn first_times_are_told_once() {
    let mut w = world(4, 192);
    run(&mut w, YEAR * 45);
    let mut seen = vec![];
    for e in &w.chronicle.entries { match &e.fact { Fact::First { kind, .. } => seen.push(format!("{kind:?}")), Fact::FirstChild { .. } => seen.push("child".into()), Fact::FirstHarvest { .. } => seen.push("harvest".into()), _ => {} } }
    let n = seen.len();
    println!("{seen:?}");
    seen.sort(); seen.dedup();
    assert_eq!(n, seen.len(), "something was new twice");
    assert!(n >= 5 && seen.contains(&"child".to_string()) && seen.contains(&"harvest".to_string()), "{seen:?}");
}
