//! Whole worlds left to themselves: do people really live, trade, quarrel and differ from each other?
use glam::{Vec2, vec2};
use mundarium_sim::{culture::*, map::*, model::*, util::{Id, m}, view::*, world::*};

fn world(seed: u64, size: u16, tribes: [u8; 4]) -> World { World::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, tribes, disasters: 0, ..Default::default() }) }
fn run(w: &mut World, years: u64) { for _ in 0..years * YEAR { w.tick(); w.fx.clear(); } }

#[test]
fn generations_of_ordinary_life() {
    // How fast a single world grows depends on its plagues and wars, so three of them count together.
    const WORLDS: usize = 3;
    let (mut start, mut now, mut traders, mut roads, mut paths) = (0, 0, 0, 0, 0);
    let (mut births, mut aged, mut starved, mut deaths, mut founded, mut trades) = (0, 0, 0, 0, 0, 0);
    let (mut jobs, mut kinds, mut acts) = ([0u32; JOBS], [0u32; Kind::ALL.len()], std::collections::BTreeSet::new());
    for seed in 2..2 + WORLDS as u64 {
        let mut w = world(seed, 256, [2; 4]);
        start += w.people.len();
        for _ in 0..140 {
            run(&mut w, 1);
            for (_, p) in w.people.iter() { jobs[p.job as usize] += 1; acts.insert(p.act as u8); }
            for (_, b) in w.buildings.iter() { kinds[b.kind as usize] += 1; }
            traders += w.people.iter().filter(|(_, p)| p.plan == Plan::Trade).count();
        }
        let t = &w.tally;
        now += w.people.len();
        births += t.births as usize; aged += t.by_age as usize; starved += t.by_hunger as usize; deaths += t.deaths as usize; founded += t.founded as usize; trades += t.trades as usize;
        roads += w.map.road.iter().filter(|&&r| r > 0).count();
        paths += w.map.wear.iter().filter(|&&r| r > 120).count();
    }
    println!("{start} people became {now}; {births} births, {aged} died of age and {starved} of {deaths} of hunger; {founded} colonies, {trades} deals, {roads} cells of road, {paths} of paths");
    assert!(now > start * 2, "{start} people became {now}");
    assert!(births > 300 * WORLDS && aged > 80 * WORLDS, "{births} births, {aged} deaths of age");
    assert!(starved * 4 < deaths, "{starved} of {deaths} died of hunger");
    assert!(jobs.iter().filter(|&&n| n > 0).count() >= 13, "jobs {jobs:?}");
    assert!(kinds.iter().filter(|&&n| n > 0).count() >= 10, "buildings {kinds:?}");
    assert!(acts.len() >= 8, "people do only {} different things", acts.len());
    assert!(founded >= 4 * WORLDS, "{founded} colonies");
    assert!(traders > 0 && trades > 0, "{traders} on the road, {trades} deals");
    assert!(roads > 60 * WORLDS, "{roads} cells of road");
    assert!(paths > 60 * WORLDS, "{paths} cells of paths");
}
#[test]
fn the_four_peoples_live_differently() {
    #[derive(Default)]
    struct Ways { farmed: f32, beasts: f32, woods: f32, height: f32, miners: f32, moves: f32, people: usize }
    // Each people alone on eight maps, so that the lie of one valley does not decide.
    let look = |k: usize, seed: u64| {
        let mut tribes = [0; 4];
        tribes[k] = 3;
        let mut w = world(seed, 256, tribes);
        run(&mut w, 45);
        let n = w.people.len().max(1);
        let near = |f: &dyn Fn(usize) -> f32| w.towns.iter().map(|(_, t)| { let d = w.map.disc(t.pos, 9.0); d.iter().map(|x| f(x.0)).sum::<f32>() / d.len() as f32 }).sum::<f32>() / w.towns.len().max(1) as f32;
        Ways {
            farmed: w.fields.iter().map(|(_, f)| f.cells.len()).sum::<usize>() as f32 / n as f32,
            beasts: w.beasts.iter().filter(|(_, b)| !b.town.none()).count() as f32 / n as f32,
            woods: near(&|c| (w.map.tree[c] != 0) as u8 as f32),
            height: near(&|c| w.map.height[c]),
            miners: w.people.iter().filter(|(_, p)| p.job == Job::Miner).count() as f32 / n as f32,
            moves: w.tally.moves as f32,
            people: w.people.len(),
        }
    };
    let ways: Vec<Ways> = std::thread::scope(|all| {
        let each: Vec<_> = (0..4).map(|k| all.spawn(move || {
            let seen = [21, 22, 23, 24, 25, 26, 27, 28].map(|seed| look(k, seed));
            let mean = |f: &dyn Fn(&Ways) -> f32| seen.iter().map(f).sum::<f32>() / seen.len() as f32;
            Ways { farmed: mean(&|w| w.farmed), beasts: mean(&|w| w.beasts), woods: mean(&|w| w.woods), height: mean(&|w| w.height), miners: mean(&|w| w.miners), moves: mean(&|w| w.moves), people: seen.iter().map(|w| w.people).min().unwrap() }
        })).collect();
        each.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (c, w) in Culture::ALL.iter().zip(&ways) { println!("{c:?}: fields {:.2}, beasts {:.2}, woods {:.2}, height {:.1}, miners {:.3}, moves {:.1}, at least {} people", w.farmed, w.beasts, w.woods, w.height, w.miners, w.moves, w.people); }
    let [h, t, y, s] = [Culture::Halmar, Culture::Tazgar, Culture::Yrven, Culture::Skarn].map(|c| &ways[c as usize]);
    for w in &ways { assert!(w.people > 40, "a people of {} alone on the map", w.people); }
    assert!(h.farmed > t.farmed * 2.0 && h.farmed > y.farmed * 1.3 && h.farmed > s.farmed, "Halmar are the farmers: {} {} {} {}", h.farmed, t.farmed, y.farmed, s.farmed);
    assert!(t.beasts > h.beasts * 2.0 && t.beasts > y.beasts * 2.0, "Tazgar live off their herds: {} {} {} {}", h.beasts, t.beasts, y.beasts, s.beasts);
    assert!(t.moves > h.moves && t.moves > s.moves, "and wander: {} {} {} {}", h.moves, t.moves, y.moves, s.moves);
    assert!(y.woods > h.woods * 1.5 && y.woods > t.woods, "Yrven live among trees: {} {} {} {}", h.woods, t.woods, y.woods, s.woods);
    assert!(s.height > h.height && s.height > t.height && s.miners > h.miners, "Skarn dig in the hills: {} {} {} {}, miners {} {} {} {}", h.height, t.height, y.height, s.height, h.miners, t.miners, y.miners, s.miners);
}

/// Nights are short: the world is meant to be looked at.
#[test]
fn the_young_of_small_places_marry_into_the_next_town() {
    // One camp has only women, the others only men: whoever wants a family has to look further.
    let mut w = world(21, 256, [0, 3, 0, 0]);
    let first = w.towns.iter().next().unwrap().0;
    for i in w.people.iter().map(|x| x.0).collect::<Vec<_>>() { let p = w.people.get_mut(i).unwrap(); p.female = p.town == first; p.spouse = Id::NONE; }
    run(&mut w, 5);
    let pairs: Vec<(Id, Id)> = w.people.iter().filter_map(|(_, p)| w.people.get(p.spouse).map(|s| (p.town, s.town))).collect();
    assert!(pairs.len() >= 12, "only {} people found someone", pairs.len());
    assert!(pairs.iter().filter(|(a, b)| a != b).count() <= pairs.len() / 10, "couples live apart: {pairs:?}");
    assert!(w.people.iter().filter(|(_, p)| p.age(w.tick) < 4.0).count() >= 3, "no children");
}
#[test]
fn nights_take_a_fifth_of_the_time() {
    let mut w = World::new(WorldCfg { map: MapCfg { seed: 3, size: 96, ..Default::default() }, ..Default::default() });
    let (mut dark, mut days, mut last) = (0, 0, w.day);
    for _ in 0..12_000 { w.tick(); dark += (w.night() > 0.5) as i32; days += (w.day < last) as i32; last = w.day; }
    let share = dark as f32 / 12_000.0;
    assert!((0.12..0.28).contains(&share), "dark for {share} of the time");
    assert!((5..=7).contains(&days), "{days} days in twenty minutes");
}
/// Towns lie on rivers, and still people keep their feet dry: planks are laid where many wade.
#[test]
fn towns_bridge_their_streams() {
    let mut w = world(16, 256, [3; 4]);
    run(&mut w, 90);
    let (mut out, mut wet) = (0, 0);
    for _ in 0..120 {
        for _ in 0..20 { w.tick(); w.fx.clear(); }
        for (_, p) in w.people.iter() {
            let c = w.map.cell(p.pos);
            if p.inside || matches!(p.act, Act::Sail | Act::Fish) { continue; }
            out += 1;
            wet += (w.map.depth(c) > 0.2 && w.map.flood[c] < 0.05 && !w.map.on_road(p.pos)) as usize;
        }
    }
    let planks = (0..w.map.len()).filter(|&c| w.map.road[c] != 0 && w.map.is_water(c) && w.map.depth(c) > 0.15).count();
    println!("{planks} cells of bridges, {wet} of {out} in the water ({:.2} %)", 100.0 * wet as f32 / out as f32);
    assert!(planks > 20, "only {planks} cells of bridges");
    assert!(wet * 200 < out, "{wet} of {out} stand or walk in the water");
    // Who crosses a deep river on a bridge walks and does not sit in a boat.
    for c in 0..w.map.len() { if w.map.is_water(c) && w.map.disc(w.map.center(c), 2.0).iter().any(|x| w.map.road[x.0] != 0) { w.map.height[c] = w.map.water[c] - 1.0; } }
    let (mut over, mut rowing) = (0, 0);
    for _ in 0..240 {
        for _ in 0..10 { w.tick(); w.fx.clear(); }
        for (_, p) in w.people.iter() { let c = w.map.cell(p.pos); if w.map.road[c] != 0 && w.map.water[c] - w.map.height[c] > 0.6 { over += 1; rowing += (p.act == Act::Sail) as usize; } }
    }
    println!("{over} times somebody was above deep water on a bridge, {rowing} times in a boat");
    assert!(over > 200 && rowing * 20 < over, "{rowing} of {over} row over the bridge");
}
/// Soldiers of a scattered army and people cut off by water do not stand where they are until they die.
#[test]
fn the_lost_find_a_home() {
    let mut w = world(16, 256, [3; 4]);
    run(&mut w, 20);
    // As far from home as the same land reaches, dry, and nobody else's.
    let (town, home) = w.towns.iter().max_by_key(|(_, t)| t.people.len()).map(|(i, t)| (i, t.pos)).unwrap();
    let start = w.map.cell(home);
    let far = (0..w.map.len()).filter(|&c| w.land[c] == w.land[start] && w.land[c] != 0 && w.map.depth(c) < 0.02 && w.map.owner[c] == 0).map(|c| w.map.center(c)).max_by(|a, b| a.distance(home).total_cmp(&b.distance(home))).unwrap();
    let lost: Vec<_> = w.towns[town].people.iter().copied().filter(|&p| (16.0..40.0).contains(&w.people[p].age(w.tick)) && w.people[p].party.none()).take(8).collect();
    for (i, &p) in lost.iter().enumerate() { let q = &mut w.people[p]; q.pos = far + Vec2::splat(i as f32 * 0.1); q.path.clear(); q.plan = Plan::None; q.inside = false; }
    println!("{} people, {:.0} from home", lost.len(), far.distance(home));
    assert!(lost.len() >= 5 && far.distance(home) > 70.0);
    // Somebody on foot gets about 80 cells further in a year. Wolves and rivers may cost them half as much again.
    let limit = (far.distance(home) / 80.0 * 1.5 * YEAR as f32) as u64;
    // What happens to them once they are home is another story: a war may call them up the day after.
    let (mut back, mut idle, mut took) = (vec![false; lost.len()], vec![0; lost.len()], 0);
    for t in 0..limit {
        w.tick();
        w.fx.clear();
        for ((b, idle), &p) in back.iter_mut().zip(&mut idle).zip(&lost) {
            let Some(q) = w.people.get(p) else { continue };
            if *b { continue; }
            *b = w.towns.get(q.town).is_some_and(|t| t.pos.distance(q.pos) < t.radius + 8.0);
            *idle += (q.act == Act::Stand && q.path.is_empty()) as u64;
            took = t;
        }
    }
    println!("the last one was on the way for {took} of {limit} ticks, they stood about for {idle:?}");
    assert!(idle.iter().all(|&n| n < limit / 10), "somebody stands about: {idle:?} of {limit} ticks");
    let gone = back.iter().zip(&lost).filter(|(b, p)| !**b && w.people.get(**p).is_none()).count();
    let back = back.iter().filter(|b| **b).count();
    println!("{back} came home, {gone} died on the way");
    assert!(gone <= 2 && back + gone == lost.len(), "{back} of {} came home, {gone} died", lost.len());
}

/// Whoever is cut off by a river with neither bridge nor ford swims home. Across a wide water nobody can, and after a while
/// those left behind live on their own.
#[test]
fn water_does_not_part_people_for_ever() {
    const ISLE: f32 = 11.0;
    for wide in [5.0, 24.0] {
        let mut w = world(16, 256, [3; 4]);
        run(&mut w, 14);
        // A place in the middle of nowhere, within reach of a town that can spare a few people.
        let grown = |w: &World, t: Id| -> Vec<Id> { w.towns[t].people.iter().copied().filter(|&p| (16.0..40.0).contains(&w.people[p].age(w.tick)) && w.people[p].party.none()).take(8).collect() };
        let from = |w: &World, p: Vec2| w.towns.iter().map(|(_, t)| t.pos.distance(p)).fold(1e9, f32::min);
        let far = (0..w.map.len()).filter(|&c| w.map.depth(c) < 0.02 && w.map.owner[c] == 0 && w.map.slope(c) < 0.3).map(|c| w.map.center(c)).filter(|&p| from(&w, p) > wide + ISLE + 9.0 && p.min_element() > 40.0 && p.max_element() < 216.0)
            .filter(|&p| w.nearest_town(p, 1e9).is_some_and(|t| grown(&w, t).len() == 8)).min_by(|a, b| from(&w, *a).total_cmp(&from(&w, *b))).unwrap();
        let level = w.map.height[w.map.cell(far)];
        for (c, d) in w.map.disc(far, ISLE + wide) { if d > ISLE { (w.map.height[c], w.map.water[c]) = (level - 2.0, level - 0.3); w.map.flow[c] = [0; 2]; w.map.tree[c] = 0; w.map.road[c] = 0; } else { w.map.height[c] = level; } }
        w.land = mundarium_sim::path::label_land(&w.map);
        let home = w.nearest_town(far, 1e9).unwrap();
        let lost = grown(&w, home);
        for (i, &p) in lost.iter().enumerate() { let q = &mut w.people[p]; q.pos = far + Vec2::splat(i as f32 * 0.1); q.path.clear(); q.plan = Plan::None; q.inside = false; }
        let (mut back, mut swam, mut rowed, mut own) = (vec![false; lost.len()], 0, 0, 0);
        for _ in 0..3 * YEAR {
            w.tick();
            w.fx.clear();
            for (b, &p) in back.iter_mut().zip(&lost) { if let Some(q) = w.people.get(p) {
                *b |= q.pos.distance(far) > ISLE + wide + 1.0;
                if q.party.none() && !w.map.on_road(q.pos) && w.map.depth(w.map.cell(q.pos)) > 1.0 { swam += 1; rowed += (q.act == Act::Sail) as usize; }
            } }
            own = own.max(w.towns.iter().filter(|(_, t)| t.pos.distance(far) < ISLE).count());
        }
        let back = back.iter().filter(|b| **b).count();
        let ring: Vec<usize> = w.map.disc(far, ISLE + wide).iter().filter(|x| x.1 > ISLE + 0.5).map(|x| x.0).collect();
        let wet = ring.iter().filter(|&&c| w.map.depth(c) > 0.3).count();
        assert!(wet * 100 > ring.len() * 97, "of {} cells of water {wet} are left", ring.len());
        println!("{wide} cells of water, a town at {:.0}: {back} of {} came home, {swam} steps in the water, {rowed} of them in a boat, {own} towns on the island", from(&w, far), lost.len());
        assert!(lost.len() >= 6 && rowed == 0);
        if wide < 10.0 { assert!(back + 2 >= lost.len() && swam > 0, "only {back} of {} swam home", lost.len()); } else { assert!(back == 0 && own > 0, "{back} crossed {wide} cells of water, {own} towns on the island"); }
    }
}

/// A shoal with deep water all around is no place to stay. Whoever has ended up there swims ashore, however far that is from
/// the town.
#[test]
fn nobody_stands_on_a_shoal_for_years() {
    let mut w = world(16, 256, [3; 4]);
    run(&mut w, 10);
    let mut stood = 0;
    for town in w.towns.iter().map(|x| x.0).collect::<Vec<Id>>() {
        // Some hamlets are given up in the meantime.
        let Some(pos) = w.towns.get(town).map(|t| t.pos) else { continue };
        // Out in the water, some way from the land.
        let Some((c, _)) = w.map.disc(pos, 45.0).into_iter().filter(|&(c, _)| w.map.depth(c) > 1.2 && w.map.water[c] == 0.0 && { let near = w.map.disc(w.map.center(c), 9.0); near.iter().any(|n| w.map.depth(n.0) < 0.02) && near.iter().all(|n| n.1 > 5.5 || w.map.depth(n.0) > 0.7) }).min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
        let at = w.map.center(c);
        for (n, _) in w.map.disc(at, 1.6) { w.map.height[n] = -0.35; }
        let lost: Vec<Id> = w.towns[town].people.iter().copied().filter(|&p| w.people[p].party.none() && !w.people[p].inside).take(4).collect();
        for &p in &lost { let q = &mut w.people[p]; (q.pos, q.prev, q.plan, q.stage) = (at, at, Plan::None, 0); q.path.clear(); }
        w.land = mundarium_sim::path::label_land(&w.map);
        run(&mut w, 2);
        for p in lost { let Some(q) = w.people.get(p) else { continue }; stood += 1; assert!(q.pos.distance(at) > 3.0, "{} still stands in the water off the town at {pos}: {:?}, {:?}", q.name(), q.plan, q.act); }
    }
    println!("{stood} people swam ashore");
    assert!(stood >= 6, "only {stood} people to look at");
}
/// From a shoal far out at sea nobody can swim home. They build a boat, and are not seen standing in the water for years.
#[test]
fn castaways_come_home_by_boat() {
    let (mut saved, mut sailed) = (0, false);
    for seed in [16, 22, 31] {
        let mut w = world(seed, 256, [3; 4]);
        run(&mut w, 12);
        // The place in the open sea that is farthest from any land within reach.
        let dry: Vec<Vec2> = (0..w.map.len()).filter(|&c| w.map.depth(c) < 0.3).map(|c| w.map.center(c)).collect();
        let off = |p: Vec2| dry.iter().map(|d| d.distance(p)).fold(f32::MAX, f32::min);
        let Some(town) = w.towns.iter().filter(|(_, t)| t.people.len() >= 12 && !t.moving).map(|x| x.0).next() else { continue };
        let heart = w.towns[town].pos;
        let Some(at) = (0..w.map.len()).map(|c| w.map.center(c)).filter(|p| p.x > 6.0 && p.y > 6.0 && p.x < 250.0 && p.y < 250.0 && p.distance(heart) < 110.0 && (19.0..30.0).contains(&off(*p))).min_by(|a, b| a.distance(heart).total_cmp(&b.distance(heart))) else { continue };
        for (n, _) in w.map.disc(at, 2.2) { w.map.height[n] = -0.4; }
        w.land = mundarium_sim::path::label_land(&w.map);
        let lost: Vec<Id> = w.towns[town].people.iter().copied().filter(|&p| w.people[p].party.none() && !w.people[p].inside).take(6).collect();
        for &p in &lost { let q = &mut w.people[p]; (q.pos, q.prev, q.plan, q.stage) = (at, at, Plan::None, 0); q.path.clear(); }
        for _ in 0..YEAR { w.tick(); w.fx.clear(); sailed |= lost.iter().any(|&p| w.people.get(p).is_some_and(|p| p.plan == Plan::Raft && p.act == Act::Sail)); }
        for p in lost { let Some(q) = w.people.get(p) else { continue }; saved += 1; assert!(q.pos.distance(at) > 4.0, "world {seed}: {} is still out there: {:?}, {:?}", q.name(), q.plan, q.act); }
    }
    println!("{saved} castaways came home");
    assert!(saved >= 6 && sailed, "{saved} castaways, in boats: {sailed}");
}
/// Towns lie by rivers, and yet hardly anybody is ever seen in the water: they live, work and meet on dry ground and cross by the
/// bridge. Neither do cattle and game stand in it. Boats and planks do not count, nor does whoever steps over a brook now and
/// then.
#[test]
fn people_and_animals_keep_their_feet_dry() {
    let (mut all, mut wet, mut beasts, mut soaked) = (0u64, 0u64, 0u64, 0u64);
    // Where deer like to drink there are more of them by the water, so six different worlds count together.
    for (seed, shape) in [(16, Shape::Continent), (33, Shape::Archipelago), (21, Shape::Highlands), (5, Shape::Continent), (8, Shape::Twins), (12, Shape::InnerSea)] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape, ..Default::default() }, tribes: [2; 4], disasters: 0, ..Default::default() });
        run(&mut w, 70);
        for t in 0..3 * YEAR {
            w.tick();
            w.fx.clear();
            if t % 10 != 0 { continue; }
            let m = &w.map;
            let planks = |p: Vec2| { let c = m.cell(p); m.road[c] != 0 || m.neighbors8(c).any(|n| m.road[n] != 0 && m.depth(n) > 0.0 && m.center(n).distance(p) < 0.95) };
            let in_water = |p: Vec2| m.depth(m.cell(p)) > 0.02 && !planks(p);
            for (_, p) in w.people.iter().filter(|(_, p)| !p.inside) {
                all += 1;
                let boat = p.act == Act::Sail || p.act == Act::Fish && m.depth(m.cell(p.pos)) > 0.6;
                wet += (!boat && in_water(p.pos)) as u64;
            }
            for (_, b) in w.beasts.iter() { beasts += 1; soaked += in_water(b.pos) as u64; }
        }
    }
    let (people, animals) = (wet as f64 * 100.0 / all as f64, soaked as f64 * 100.0 / beasts as f64);
    println!("{wet} of {all} people ({people:.3} %) and {soaked} of {beasts} animals ({animals:.3} %) in the water");
    assert!(all > 200_000 && beasts > 40_000, "too few to judge: {all} and {beasts}");
    assert!(people < 0.15, "{people:.3} % of the people are in the water");
    assert!(animals < 0.15, "{animals:.3} % of the animals are in the water");
}
/// Those who sail put to sea together and land together. Nobody swims after the ships, and nobody turns back into the sea
/// for a path begun on the other shore.
#[test]
fn a_crew_lands_together() {
    let (mut voyages, mut deep, mut astray, mut steps, mut slow) = (0, 0, 0, 0, 0);
    for (seed, shape) in [(16, Shape::Continent), (33, Shape::Archipelago), (35, Shape::Twins), (12, Shape::InnerSea)] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape, ..Default::default() }, tribes: [2; 4], disasters: 0, ..Default::default() });
        run(&mut w, 45);
        let towns: Vec<Id> = w.towns.iter().map(|(id, _)| id).collect();
        for from in towns {
            let Some(t) = w.towns.get(from) else { continue };
            let (pos, state) = (t.pos, t.state);
            let men: Vec<Id> = t.people.iter().copied().filter(|&p| w.people[p].age(w.tick) > 16.0 && w.people[p].party.none()).take(26).collect();
            if men.len() < 18 || !w.states.has(state) { continue; }
            w.states[state].known.add(Tech::Sailing);
            // The nearest shore that can be reached by sea only.
            let here = w.land[w.map.cell(pos)];
            let mut far: Vec<usize> = (0..w.map.len()).filter(|&c| w.land[c] != 0 && w.land[c] != here && w.map.owner[c] == 0 && w.map.occ[c] == 0 && w.map.neighbors8(c).all(|n| w.map.depth(n) < 0.02)).collect();
            far.sort_by(|a, b| w.map.center(*a).distance(pos).total_cmp(&w.map.center(*b).distance(pos)));
            let Some(&goal) = far.get(40) else { continue };
            let Some(id) = w.start_party(Errand::Settle, state, from, Id::NONE, goal, men) else { continue };
            let (mut landed, mut back) = (None, false);
            for _ in 0..4 * YEAR {
                let before = w.parties.get(id).is_some_and(|p| p.afloat);
                w.tick();
                w.fx.clear();
                let Some(p) = w.parties.get(id) else { break };
                if p.afloat {
                    landed = None;
                    for &m in &p.men { if let Some(q) = w.people.get(m) && q.plan == Plan::Party && w.map.depth(w.map.cell(q.pos)) > 0.7 { steps += 1; astray += (q.pos.distance(p.pos) > 4.0) as u32; } }
                } else {
                    if before { voyages += 1; landed = Some(w.tick); }
                    if let Some(t) = landed {
                        let wet = p.men.iter().filter(|&&m| w.people.get(m).is_some_and(|q| q.plan == Plan::Party && w.map.depth(w.map.cell(q.pos)) > 0.7 && !w.map.on_road(q.pos))).count();
                        deep += wet;
                        if w.tick == t + 60 { slow += wet; if !back { back = true; w.go_home(id); } }
                    }
                }
            }
        }
    }
    println!("{voyages} voyages: {astray} of {steps} steps at sea away from the ships, {deep} in deep water after a landing, {slow} men still there after six seconds");
    assert!(voyages >= 8, "only {voyages} voyages");
    assert!(astray * 100 < steps, "{astray} of {steps} steps at sea away from the ships");
    assert!(slow == 0, "{slow} men stay in deep water after a landing");
}

/// A troop at war stays a troop: its men do not stand on each other's feet, its banner is always in somebody's hand, and
/// nobody in the picture is stuck in the wall of a house.
#[test]
fn a_troop_keeps_its_order() {
    let mut w = world(9, 256, [3; 4]);
    run(&mut w, 60);
    let mut frame = Frame::default();
    let (mut men, mut tight, mut seen, mut stuck, mut banners, mut battles) = (0, 0, 0, 0, 0, 0);
    // Six years, and longer where the troops have hardly met.
    for t in 0..18 * YEAR {
        if t >= 6 * YEAR && battles > 50 { break; }
        if t % YEAR == 0 {
            // Everybody against everybody, year after year.
            let all: Vec<Id> = w.states.iter().map(|s| s.0).collect();
            for (i, &a) in all.iter().enumerate() { for &b in &all[i + 1..] { if !w.at_war(a, b) { w.declare(a, b, mundarium_sim::chronicle::Cause::Discord); } } }
        }
        w.tick();
        w.fx.clear();
        if t % 5 != 0 { continue; }
        w.frame(Focus::None, 0, &mut frame);
        for (_, p) in w.parties.iter().filter(|(_, p)| !p.afloat && p.mustered && matches!(p.errand, Errand::Conquer | Errand::Raid | Errand::Defend)) {
            battles += (p.fighting > 0) as u32;
            let at: Vec<(Id, Vec2)> = p.men.iter().filter_map(|&m| w.people.get(m).map(|q| (m, q))).filter(|(_, q)| !q.inside && matches!(q.plan, Plan::Party | Plan::Fight) && q.pos.distance(p.pos) < 12.0).map(|(m, q)| (m, q.pos)).collect();
            men += at.len();
            tight += at.iter().enumerate().filter(|(i, a)| at.iter().enumerate().any(|(j, b)| j != *i && b.1.distance(a.1) < 0.16)).count();
            let held = frame.people.iter().filter(|q| q.flags & pf::BEARER != 0 && at.iter().any(|m| m.0 == q.id)).count();
            assert!(at.is_empty() || (1..=4).contains(&held), "{held} banners over {} men", at.len());
            banners += held;
        }
        for q in &frame.people {
            seen += 1;
            stuck += frame.buildings.iter().filter(|b| b.ruin == 0 && b.done >= 1.0 && b.pos.distance_squared(q.pos) < 4.0).any(|b| b.kind.walls().is_some_and(|(ahead, half)| {
                let (front, d) = (vec2(m::cos(b.angle), m::sin(b.angle)), q.pos - b.pos);
                (d.dot(front) - ahead).abs() < half.x - 0.05 && d.dot(front.perp()).abs() < half.y - 0.05
            })) as usize;
        }
    }
    println!("{men} men in {battles} moments of battle, {banners} banners; {tight} on somebody's feet; {stuck} of {seen} in a wall");
    assert!(men > 2000 && battles > 50, "{men} men, {battles} moments of battle");
    assert!(tight * 100 < men * 9, "{tight} of {men} men stand on somebody's feet");
    assert!(stuck * 1000 < seen, "{stuck} of {seen} people stand in a wall");
}

/// Places between two neighbouring pieces of a town's wall where anybody could walk in: dry and without a house.
fn breaches(w: &World, town: Id) -> (usize, usize) {
    let t = &w.towns[town];
    let mut ring: Vec<_> = t.buildings.iter().filter_map(|&b| w.buildings.get(b)).filter(|b| matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate)).map(|b| { let d = b.pos - t.pos; (m::atan2(d.y, d.x), b.pos, b.kind.half()) }).collect();
    ring.sort_by(|a, b| a.0.total_cmp(&b.0));
    let open = (0..ring.len()).filter(|&i| {
        let ((_, a, ra), (_, b, rb)) = (ring[i], ring[(i + 1) % ring.len()]);
        // Houses that stand in the gap close it as well as a wall does.
        let (d, n) = (a.distance(b), ((a.distance(b) - ra - rb).max(0.0) / 0.25) as usize);
        let free = (0..n).filter(|&k| { let c = w.map.cell(a.lerp(b, (ra + (k as f32 + 0.5) * 0.25) / d)); w.map.depth(c) < 0.05 && w.map.occ[c] == 0 }).count();
        free as f32 * 0.25 > 0.9
    }).count();
    (open, ring.len())
}
/// Walls close around a town, and what a war or a disaster has torn down is put up again.
#[test]
fn walls_close_and_are_mended() {
    let mut w = world(16, 256, [2, 0, 0, 6]);
    run(&mut w, 110);
    let walled: Vec<Id> = w.towns.iter().filter(|(_, t)| t.walled && t.ring.is_empty()).map(|x| x.0).collect();
    let (open, parts) = walled.iter().map(|&t| breaches(&w, t)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    println!("{} walled towns, {parts} pieces, {open} breaches", walled.len());
    assert!(walled.len() >= 2 && open * 25 < parts, "{open} breaches in {parts} pieces of {} walls", walled.len());
    // Five pieces next to each other fall, far from the houses and the water, which would close the gap as well as the wall did.
    let town = walled.iter().copied().max_by_key(|&t| breaches(&w, t).1).unwrap();
    let t = &w.towns[town];
    let wall = |b: &&Building| matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate);
    let lonely = |p: Vec2| w.buildings.iter().map(|x| x.1).filter(|b| !wall(b)).map(|b| b.pos.distance(p) - b.kind.half()).fold(f32::MAX, f32::min);
    let dry = |p: Vec2| w.map.disc(p, 5.0).iter().all(|x| w.map.depth(x.0) <= 0.0);
    let gate = t.buildings.iter().copied().filter(|&b| w.buildings[b].kind == Kind::Wall && dry(w.buildings[b].pos)).max_by(|&a, &b| lonely(w.buildings[a].pos).total_cmp(&lonely(w.buildings[b].pos))).unwrap();
    let at = w.buildings[gate].pos;
    let mut near: Vec<Id> = t.buildings.iter().copied().filter(|&b| matches!(w.buildings[b].kind, Kind::Wall | Kind::Tower | Kind::Gate)).collect();
    near.sort_by(|&a, &b| w.buildings[a].pos.distance(at).total_cmp(&w.buildings[b].pos.distance(at)));
    let there = |w: &World| w.towns[town].buildings.iter().filter(|&&b| matches!(w.buildings[b].kind, Kind::Wall | Kind::Tower | Kind::Gate) && w.buildings[b].pos.distance(at) < 5.0).count();
    let (before, whole) = (there(&w), breaches(&w, town).0);
    for &b in &near[..5] { w.remove_building(b); }
    let (torn, open) = (there(&w), breaches(&w, town).0);
    assert!(torn + 5 == before && open > whole, "{open} breaches after five pieces have fallen, {whole} before");
    w.towns[town].stock[Good::Stone as usize] = 300.0;
    run(&mut w, 8);
    // The new stretch may take a shorter way around the houses than the old one, but it must be closed.
    let (now, left) = (there(&w), breaches(&w, town).0);
    println!("pieces there: {before} before, {torn} torn down to, {now} after eight years; breaches {whole}, {open}, {left}");
    assert!(now > torn && left <= whole, "{before} -> {torn} -> {now} pieces, {whole} -> {open} -> {left} breaches");
}

/// Pieces of all walls: how many there are, how many stand in heaps, how many beside the wall of another town, how many alone.
fn untidy(w: &World) -> [usize; 4] {
    let pieces: Vec<(Id, Vec2)> = w.buildings.iter().map(|x| x.1).filter(|b| matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate) && b.ruin == 0 && b.town.some()).map(|b| (b.town, b.pos)).collect();
    let count = |f: &dyn Fn(&(Id, Vec2)) -> bool| pieces.iter().filter(|p| f(p)).count();
    let own = |p: &(Id, Vec2), r: f32| pieces.iter().filter(|q| q.0 == p.0 && q.1.distance(p.1) < r).count();
    [pieces.len(), count(&|p| own(p, 1.45) > 4), count(&|p| pieces.iter().any(|q| q.0 != p.0 && q.1.distance(p.1) < 1.1)), count(&|p| own(p, 1.8) < 2)]
}
/// Trees are felled where something is built, and none grows so close to a house or a wall that its branches come through.
#[test]
fn no_branch_grows_through_a_wall() {
    let near = |w: &World| (0..w.map.len()).filter(|&c| w.map.tree[c] != 0 && w.map.by_house(c)).count();
    let mut w = world(16, 256, [2; 4]);
    run(&mut w, 45);
    let (houses, trees) = (w.buildings.len(), w.map.tree.iter().filter(|t| **t != 0).count());
    println!("{} trees beside {houses} buildings, {trees} trees in all", near(&w));
    assert!(houses > 150 && trees > 2000 && near(&w) * 50 <= houses);
    // In worlds that are older than this rule they stand everywhere.
    for c in 0..w.map.len() { if w.map.by_house(c) && w.map.occ[c] == 0 && w.map.road[c] == 0 && !w.map.is_water(c) { (w.map.tree[c], w.map.tree_size[c]) = (Tree::Oak as u8, 200); } }
    let planted = near(&w);
    run(&mut w, 6);
    println!("{planted} planted, {} left", near(&w));
    assert!(planted > 300 && near(&w) * 10 < planted);
}
/// Every town is surrounded by one line of wall. Lines of neighbours do not cross, and years of mending do not pile stones up.
#[test]
fn walls_stand_in_line() {
    let grown = |seed: u64| { let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, ..Default::default() }, ..Default::default() }); run(&mut w, 110); w };
    // Two worlds, or as many as it takes until there are enough walled towns to look at.
    let mut worlds: Vec<World> = vec![];
    for seed in [5, 4, 8, 3, 7, 10] {
        if worlds.len() >= 2 && worlds.iter().map(|w| w.towns.iter().filter(|(_, t)| t.walled && t.ring.is_empty()).count()).sum::<usize>() >= 5 { break; }
        worlds.push(grown(seed));
    }
    let found: Vec<[usize; 4]> = worlds.iter().map(untidy).collect();
    let [all, heaps, crossed, alone]: [usize; 4] = std::array::from_fn(|i| found.iter().map(|f| f[i]).sum());
    println!("{:?} pieces of walls, {heaps} in heaps, {crossed} beside the wall of others, {alone} alone", found.iter().map(|f| f[0]).collect::<Vec<_>>());
    assert!(all > 300 && heaps * 100 <= all && crossed * 100 <= all && alone * 50 <= all, "{all} pieces: {heaps} in heaps, {crossed} beside the wall of others, {alone} alone");
    // Rows of old wall in the middle of a town are cleared away, and the wall around it stays as whole and as closed as it was.
    let stands = |w: &World, b: Id, t: Id| w.buildings.get(b).is_some_and(|b| b.town == t && matches!(b.kind, Kind::Wall | Kind::Tower | Kind::Gate));
    let (mut thrown, mut piled, mut ring, mut kept, mut left, mut open, mut now) = (0, 0, 0, 0, 0, 0, 0);
    for mut w in worlds {
        let mut towns = vec![];
        for town in w.towns.iter().filter(|(_, t)| t.walled && t.ring.is_empty()).map(|x| x.0).collect::<Vec<Id>>() {
            let (at, culture, epoch) = (w.towns[town].pos, w.towns[town].culture, w.towns[town].epoch);
            let own: Vec<Id> = w.towns[town].buildings.iter().copied().filter(|&b| stands(&w, b, town)).collect();
            let near = own.iter().map(|&b| w.buildings[b].pos.distance(at)).fold(13.5, f32::min) - 2.5;
            let free: Vec<Vec2> = (0..900).map(|i| at + Vec2::new((i % 30) as f32 - 14.5, (i / 30) as f32 - 14.5)).filter(|&p| { let c = w.map.cell(p); w.map.inside(p) && w.map.occ[c] == 0 && w.map.depth(c) < 0.05 && w.map.crop[c] == 0 && p.distance(at) < near }).take(60).collect();
            open += breaches(&w, town).0;
            // A wall that does not even go two thirds of the way around shuts nobody out, and a town may decide to take it down.
            let around = (0..90).filter(|&k| own.iter().any(|&b| { let b = &w.buildings[b]; let d = b.pos - at; (m::atan2(d.y, d.x) - k as f32 / 90.0 * std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU).min((k as f32 / 90.0 * std::f32::consts::TAU - m::atan2(d.y, d.x)).rem_euclid(std::f32::consts::TAU)) * d.length() < b.kind.half() + 0.35 })).count();
            for &p in &free { w.add_building(Kind::Wall, town, p, 0.0, culture, epoch, 1.0); }
            (thrown, ring) = (thrown + free.len(), ring + own.len());
            towns.push((town, own, around * 3 < 90 * 2));
        }
        piled += untidy(&w)[1];
        run(&mut w, 4);
        left += untidy(&w)[1];
        for (town, own, patchy) in towns {
            // A town that is no more has no wall to keep.
            if !w.towns.has(town) { ring -= own.len(); continue; }
            if patchy && !w.towns[town].walled { println!("{} has given up {} pieces", w.town_name(town), own.len()); ring -= own.len(); continue; }
            kept += own.iter().filter(|&&b| stands(&w, b, town)).count();
            now += breaches(&w, town).0;
        }
    }
    println!("{thrown} pieces thrown into towns with {ring}: {piled} in heaps, after four years {left} in heaps, {kept} of {ring} still stand; breaches {open} -> {now}");
    assert!(thrown >= 120 && piled > 60 && ring > 250 && left * 100 <= ring && kept * 100 >= ring * 93 && now <= open + 2, "{thrown} pieces thrown into towns with {ring}: {piled} in heaps, after four years {left} in heaps, {kept} of {ring} still stand; breaches {open} -> {now}");
}

/// Most fields carry grain every year and most of it reaches the barns; land that is given up turns back into grass.
/// Nobody begins a house on the far bank of a river as long as there is no way over it that is worth the name.
#[test]
fn builders_can_walk_to_their_work() {
    let (mut sites, mut far) = (0, vec![]);
    for (seed, shape) in [(1, Shape::Continent), (2, Shape::InnerSea), (3, Shape::Highlands), (4, Shape::Twins)] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape, ..Default::default() }, disasters: 0, ..Default::default() });
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..40 * 5 {
            for _ in 0..YEAR / 5 { w.tick(); w.fx.clear(); }
            let new: Vec<_> = w.buildings.iter().filter(|(i, b)| b.done < 1.0 && b.ruin == 0 && !matches!(b.kind, Kind::Dock | Kind::Wall | Kind::Tower | Kind::Gate | Kind::Station) && w.towns.has(b.town) && seen.insert(*i)).map(|(_, b)| (b.kind, b.pos, w.towns[b.town].pos)).collect();
            for (kind, pos, town) in new {
                sites += 1;
                let long = mundarium_sim::path::Pather::default().find(&w.map, w.map.cell(town), w.map.cell(pos), mundarium_sim::path::Way::Foot, 20_000).map_or(999, |p| p.len());
                if long as f32 > town.distance(pos) * 2.4 + 12.0 { far.push((seed, kind, pos, town, long)); }
            }
        }
    }
    println!("{sites} sites, too far: {far:?}");
    assert!(sites > 600 && far.len() * 200 <= sites, "{} of {sites} sites are out of reach: {far:?}", far.len());
}

/// Side by side they would look like one field that is ripe on one half only.
#[test]
fn neighbouring_fields_can_be_told_apart() {
    let mut pairs = 0;
    for seed in [5, 6, 7] {
        let mut w = world(seed, 256, [2; 4]);
        run(&mut w, 60);
        let mut of = vec![0usize; w.map.len()];
        for (k, (_, f)) in w.fields.iter().enumerate() { for &c in &f.cells { of[c as usize] = k + 1; } }
        for c in (0..of.len()).filter(|&c| of[c] != 0) { for n in w.map.neighbors8(c).filter(|&n| of[n] > of[c]) { pairs += 1; assert_ne!(w.map.plot[c], w.map.plot[n], "seed {seed}: two fields at {:?} look like one", w.map.xy(c)); } }
    }
    assert!(pairs > 400, "only {pairs} cells side by side");
}

#[test]
fn grain_is_sown_and_brought_in() {
    let mut w = world(16, 256, [6, 0, 0, 0]);
    run(&mut w, 60);
    while w.tick % YEAR != 0 { w.tick(); w.fx.clear(); }
    let mut before: Vec<f32> = vec![0.0; w.fields.slots() + 400];
    let (mut fields, mut brought, mut lost) = (0, 0, 0);
    for t in 0..YEAR * 4 {
        if t % YEAR == 0 { fields += w.fields.iter().count(); }
        w.tick();
        w.fx.clear();
        for (id, f) in w.fields.iter() {
            let Some(old) = before.get_mut(id.slot()) else { continue };
            if *old - f.grown > 0.2 { if w.season() > 0.94 { lost += 1; } else { brought += 1; } }
            *old = f.grown;
        }
    }
    println!("{fields} fields in four years, {brought} harvests, {lost} lost to the frost");
    assert!(fields > 100 && brought * 10 > fields * 6 && lost * 3 < fields, "{brought} harvests and {lost} lost of {fields}");
    let tilled: std::collections::BTreeSet<u32> = w.fields.iter().flat_map(|(_, f)| f.cells.iter().copied()).collect();
    let furrows = w.map.crop.iter().filter(|&&c| c != 0).count();
    assert!(furrows <= tilled.len(), "{furrows} cells look like fields, only {} are", tilled.len());
}

/// Roads wind up a mountain instead of climbing its walls, and a harbour stands where its builders can walk to.
#[test]
fn roads_and_harbours_are_within_reach() {
    let (mut paved, mut steep, mut stages, mut waiting) = (0, 0, 0, 0);
    for (seed, shape) in [(31, Shape::Highlands), (33, Shape::Archipelago), (35, Shape::Twins), (36, Shape::Twins)] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape, ..Default::default() }, ..Default::default() });
        run(&mut w, 90);
        for c in 0..w.map.len() { if w.map.road[c] != 0 && w.map.depth(c) <= 0.0 { paved += 1; steep += (w.map.pitch(c) > 1.9) as u32; } }
        let docks: Vec<Building> = w.buildings.iter().filter(|(_, b)| b.kind == Kind::Dock && b.town.some()).map(|x| x.1.clone()).collect();
        for b in docks {
            stages += 1;
            waiting += (b.done < 1.0 && w.tick > b.since + YEAR * 5) as u32;
            let (home, c) = (w.towns[b.town].pos, w.map.cell(b.pos));
            assert!(w.route(home, c, false, true).is_some(), "nobody can walk to the landing stage at {}", b.pos);
        }
    }
    println!("{steep} of {paved} road cells are steep, {waiting} of {stages} landing stages were never finished");
    assert!(paved > 1500 && steep * 100 < paved, "{steep} of {paved} road cells are steep");
    assert!(stages > 5 && waiting == 0, "{waiting} of {stages}");
}

/// Nothing a town begins is forgotten, houses keep up with the times, and nobody has to walk through a neighbour's parlour.
#[test]
fn every_site_is_finished_and_every_door_opens() {
    let wall = |k: Kind| matches!(k, Kind::Wall | Kind::Tower | Kind::Gate);
    let (mut all, mut shut, mut open, mut old) = (0, 0, 0, 0);
    for seed in [31, 34] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, ..Default::default() }, ..Default::default() });
        run(&mut w, 110);
        let list: Vec<(Id, Building)> = w.buildings.iter().filter(|(_, b)| b.town.some() && b.ruin == 0 && !wall(b.kind)).map(|(i, b)| (i, b.clone())).collect();
        for (i, b) in &list {
            all += 1;
            let a = if b.kind == Kind::Dock { b.angle + std::f32::consts::PI } else { b.angle };
            let front = w.map.occ[w.map.cell(b.pos + vec2(m::cos(a), m::sin(a)) * (b.kind.half() + 0.75))];
            shut += (front != 0 && front != i.slot() as u32) as u32;
            if b.done < 1.0 && b.kind != Kind::Wonder { open += 1; old += (w.tick > b.since + YEAR * 6) as u32; }
            let door = w.door(*i).unwrap();
            let c = w.map.cell(door);
            assert!(w.map.occ[c] == 0 || w.map.occ[c] == i.slot() as u32, "the door at {door} is inside another house");
        }
    }
    println!("{all} buildings, {shut} with a wall before the front door; {open} sites, {old} of them older than six years");
    assert!(all > 500 && shut * 40 < all, "{shut} of {all} front doors are blocked");
    assert!(old * 50 < all && old * 4 <= open.max(4), "{old} of {open} sites are forgotten");
}

#[test]
fn a_lost_hall_is_built_again() {
    let mut w = world(5, 224, [1; 4]);
    run(&mut w, 45);
    let hall = |w: &World, t: Id| w.towns[t].buildings.iter().copied().find(|&b| w.buildings.get(b).is_some_and(|b| b.kind == Kind::Hall));
    let dry = |w: &World, b: Id| { let b = &w.buildings[b]; w.footprint(b.kind, b.pos).into_iter().all(|c| w.map.depth(c) < 0.1) };
    for (id, t) in w.towns.iter().filter(|x| !x.1.moving) { if let Some(b) = hall(&w, id) { assert!(dry(&w, b), "the hall of {} stands in water", t.name); } }
    // A hamlet of a dozen needs none. Elsewhere a fire or a war may just have taken it, but then it is built again.
    let bare: Vec<Id> = w.towns.iter().filter(|x| !x.1.moving && x.1.people.len() > 12 && hall(&w, x.0).is_none()).map(|x| x.0).collect();
    assert!(bare.len() * 4 <= w.towns.iter().count(), "{} towns have no hall", bare.len());
    // The greatest town that has no wish to move on loses its hall.
    let id = w.towns.iter().filter(|x| x.1.culture != Culture::Tazgar).max_by_key(|x| x.1.people.len()).unwrap().0;
    let old = hall(&w, id).unwrap();
    w.remove_building(old);
    let years = (1..=15).find(|_| { run(&mut w, 1); hall(&w, id).is_some_and(|b| w.buildings[b].ready() && dry(&w, b)) });
    assert!(years.is_some(), "fifteen years later {} still has no hall", w.towns[id].name);
    run(&mut w, 15 - years.unwrap());
    for id in bare { if let Some(t) = w.towns.get(id).filter(|t| !t.moving && t.people.len() > 12) { assert!(hall(&w, id).is_some(), "fifteen years later {} still has no hall", t.name); } }
}

/// Nobody rules for ever from a place that its people have left.
#[test]
fn the_seat_follows_the_people() {
    let mut w = world(2, 256, [1; 4]);
    run(&mut w, 70);
    let (state, small, big) = w.states.iter().filter_map(|(id, s)| {
        let mut t: Vec<Id> = s.towns.clone();
        t.sort_by_key(|t| w.towns[*t].people.len());
        (t.len() > 1 && w.towns[*t.last()?].people.len() > 40).then(|| (id, t[0], *t.last().unwrap()))
    }).max_by_key(|x| w.towns[x.2].people.len()).expect("no state with two towns");
    // Hardly anybody is left in the old seat.
    w.states[state].capital = small;
    for p in w.towns[small].people.clone().into_iter().skip(5) { w.kill(p, mundarium_sim::chronicle::Fate::Age); }
    let mut left = 0;
    while w.states.get(state).is_some_and(|s| s.capital == small) && w.towns.has(small) && left < 12 { run(&mut w, 1); left += 1; }
    assert!(left < 12, "five people still rule over {}", w.towns[big].people.len());
    let Some(s) = w.states.get(state) else { return };
    assert!(w.towns[s.capital].people.len() > 20, "the new seat is no better");
}

/// Where the axe has been everywhere, a wood grows again: from the second age on people plant one.
#[test]
fn foresters_bring_the_wood_back() {
    let (mut before, mut after, mut wood) = (0, 0, vec![]);
    for seed in [2, 5] {
        let mut w = world(seed, 256, [1; 4]);
        run(&mut w, 110);
        let mut towns: Vec<Id> = w.towns.iter().filter(|(_, t)| t.epoch >= 1 && t.people.len() > 40).map(|t| t.0).collect();
        towns.sort_by_key(|t| std::cmp::Reverse(w.towns[*t].people.len()));
        let town = *towns.first().expect("no great town");
        let (pos, r) = (w.towns[town].pos, w.towns[town].radius + 14.0);
        let near = w.map.disc(pos, r);
        for &(c, _) in &near { w.map.tree[c] = 0; w.map.tree_size[c] = 0; }
        run(&mut w, 4);
        before += near.iter().filter(|(c, _)| w.map.tree[*c] != 0).count();
        run(&mut w, 26);
        after += near.iter().filter(|(c, _)| w.map.tree[*c] != 0).count();
        if let Some(t) = w.towns.get(town) { wood.push(t.stock[1]); }
    }
    println!("{before} trees after four years, {after} after thirty; wood {wood:?}");
    assert!(after > 300, "only {after} trees after thirty years");
}

/// In the first ages a daughter far from home soon has a head of her own, and the chronicle tells of it.
#[test]
fn daughters_go_their_own_way() {
    let (mut parted, mut towns, mut states) = (0, 0, 0);
    for seed in 1..=5 {
        let mut w = world(seed, 320, [1; 4]);
        run(&mut w, 60);
        parted += w.chronicle.entries.iter().filter(|e| matches!(e.fact, mundarium_sim::chronicle::Fact::Seceded { .. })).count();
        towns += w.towns.len(); states += w.states.len();
        for (id, s) in w.states.iter() { assert!(s.towns.contains(&s.capital) && s.towns.iter().all(|t| w.towns[*t].state == id), "a state in disorder"); }
    }
    println!("{parted} daughters went their own way; {towns} towns in {states} states");
    assert!(parted >= 3, "{parted} in five worlds");
    assert!(states * 4 > towns && towns > states * 5 / 4, "{towns} towns in {states} states");
}

/// Everybody can tell the states of a world apart by their names.
#[test]
fn no_two_states_sound_alike() {
    let (mut pairs, mut close) = (0, 0);
    for seed in 1..=4 {
        let mut w = world(seed, 256, [2; 4]);
        for _ in 0..6 {
            run(&mut w, 20);
            let names: Vec<&str> = w.states.iter().map(|(_, s)| s.name.as_str()).collect();
            for (i, a) in names.iter().enumerate() { for b in &names[i + 1..] { pairs += 1; let k = alike(a, b); assert!(k < 3, "two states called {a}"); close += (k == 2) as usize; } }
        }
    }
    println!("{close} of {pairs} pairs of states sound alike");
    assert!(pairs > 200 && close * 200 <= pairs, "{close} of {pairs} pairs of states sound alike");
}

/// A house stands on dry ground with all its corners, and apart from the wall of the town; animals drink from the bank.
#[test]
fn everything_stands_where_it_can() {
    let (mut wet, mut leaning, mut houses, mut deep, mut beasts) = (0, 0, 0, 0, 0);
    for (seed, shape) in [(3, Shape::Highlands), (4, Shape::InnerSea), (6, Shape::Archipelago)] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, shape, ..Default::default() }, tribes: [2; 4], disasters: 0, ..Default::default() });
        for _ in 0..12 {
            run(&mut w, 10);
            deep += w.beasts.iter().filter(|(_, a)| !a.run && w.map.depth(w.map.cell(a.pos)) > 0.3).count();
            beasts += w.beasts.len();
        }
        // Towers of the town wall may rise from a river: the ring has to close.
        for (_, b) in w.buildings.iter().filter(|(_, b)| b.ruin == 0 && !b.kind.barrier()) {
            let Some((ahead, half)) = b.kind.walls() else { continue };
            let front = vec2(m::cos(b.angle), m::sin(b.angle));
            houses += 1;
            wet += [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().any(|&(x, z)| { let q = b.pos + front * (ahead + x * half.x) + front.perp() * (z * half.y); w.map.depth(w.map.cell(q)) > 0.25 }) as usize;
            leaning += w.map.disc(b.pos, b.kind.half() + 0.3).iter().any(|(c, _)| w.buildings.at(w.map.occ[*c] as usize).is_some_and(|o| o.kind.barrier())) as usize;
        }
    }
    println!("{houses} houses, {wet} with a corner in the water, {leaning} against a wall; {deep} of {beasts} animals in deep water");
    assert!(houses > 400 && beasts > 2000, "{houses} houses, {beasts} animals");
    assert!(wet * 500 <= houses, "{wet} of {houses} houses stand in the water");
    assert!(leaning * 100 <= houses, "{leaning} of {houses} houses lean against a wall");
    assert!(deep * 100 <= beasts, "{deep} of {beasts} animals stand in deep water");
}
