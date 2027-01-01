//! What every power leaves behind, and how powers and the world act on each other.
use glam::{Vec2, vec2};
use mundarium_sim::{chronicle::*, map::*, model::*, power::*, util::Id, world::*};

fn cfg(seed: u64, size: u16) -> WorldCfg { WorldCfg { map: MapCfg { seed, size, ..Default::default() }, disasters: 0, ..Default::default() } }
fn empty(seed: u64, size: u16) -> World { World::new(WorldCfg { tribes: [0; 4], newcomers: false, ..cfg(seed, size) }) }
fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
/// The first cell for which everything within `r` satisfies the condition, away from the edges.
fn place(w: &World, r: f32, ok: impl Fn(&World, usize) -> bool) -> Vec2 {
    let far = r + 12.0;
    (0..w.map.len()).map(|c| w.map.center(c)).filter(|p| p.x > far && p.y > far && p.x < w.map.w as f32 - far && p.y < w.map.h as f32 - far)
        .find(|&p| w.map.disc(p, r).iter().all(|x| ok(w, x.0))).expect("no such place on this map")
}
fn trees(w: &World, p: Vec2, r: f32) -> usize { w.map.disc(p, r).iter().filter(|x| w.map.tree[x.0] != 0 && w.map.tree[x.0] != Tree::Dead as u8).count() }
/// A town with houses to lose.
fn settled(seed: u64, years: u64) -> (World, Id, Vec2) {
    let mut w = World::new(cfg(seed, 192));
    run(&mut w, YEAR * years);
    let (id, p) = w.towns.iter().max_by_key(|(_, t)| t.buildings.len()).map(|(i, t)| (i, t.pos)).unwrap();
    assert!(w.towns[id].buildings.len() >= 5, "the town is too small for the test");
    (w, id, p)
}

/// A lake that has come to stay takes the houses in it, and nothing but landing stages is left standing in the water.
#[test]
fn no_house_stands_in_a_new_lake() {
    let mut all = 0;
    for seed in [7, 9, 11, 13] {
        let (mut w, id, p) = settled(seed, 40);
        let cells: Vec<usize> = w.map.disc(p, 9.0).into_iter().map(|x| x.0).collect();
        let level = cells.iter().map(|&c| w.map.height[c]).fold(f32::MIN, f32::max) + 0.5;
        for &c in &cells { w.map.water[c] = level; }
        let inside = |w: &World| w.buildings.iter().filter(|(_, b)| b.ruin == 0 && !matches!(b.kind, Kind::Dock | Kind::Mine) && cells.contains(&w.map.cell(b.pos)) && w.map.water[w.map.cell(b.pos)] - w.map.height[w.map.cell(b.pos)] > 0.2).count();
        let before = inside(&w);
        // Water runs off where it can; what stays is what counts.
        run(&mut w, YEAR * 3);
        let left = inside(&w);
        println!("{before} houses in the lake at first, {left} after three years; the town still stands: {}", w.towns.has(id));
        assert!(left == 0, "{left} of {before} houses stand in the water");
        all += before;
    }
    assert!(all >= 32, "{all} houses are too few to tell");
}

/// Whoever joins their own kind is not the first of it.
#[test]
fn only_the_first_of_a_people_are_told_as_the_first() {
    let mut w = empty(5, 192);
    let land = |w: &World, c: usize| w.map.depth(c) <= 0.0 && w.map.slope(c) < 0.5 && w.map.occ[c] == 0;
    let told = |w: &World| (w.chronicle.entries.iter().filter(|e| matches!(e.fact, Fact::Arrival { .. })).count(), w.chronicle.entries.iter().filter(|e| matches!(e.fact, Fact::Newcomers { .. })).count());
    let p = place(&w, 6.0, land);
    w.cast(Power::Halmar, p, p, 1).unwrap();
    run(&mut w, 5);
    assert_eq!(told(&w), (1, 0));
    let q = (0..w.map.len()).map(|c| w.map.center(c)).filter(|q| q.distance(p) > 30.0 && q.min_element() > 20.0 && q.max_element() < 170.0).find(|&q| w.map.disc(q, 5.0).iter().all(|x| land(&w, x.0))).expect("room for a second town");
    w.cast(Power::Halmar, q, q, 1).unwrap();
    run(&mut w, 5);
    assert_eq!(told(&w), (1, 1));
}

#[test]
fn a_volcano_rises_from_the_sea_and_its_lava_becomes_rock() {
    let mut w = empty(3, 192);
    let p = place(&w, 5.0, |w, c| w.map.water[c] == 0.0 && w.map.height[c] < -0.4);
    let sea: Vec<usize> = w.map.disc(p, 14.0).into_iter().map(|x| x.0).filter(|&c| w.map.is_water(c)).collect();
    w.cast(Power::Volcano, p, p, 2).unwrap();
    let mut molten = 0;
    for _ in 0..60 { run(&mut w, 40); molten = molten.max(w.molten.len()); }
    assert!(molten > 20, "only {molten} cells of lava");
    let land = sea.iter().filter(|&&c| !w.map.is_water(c)).count();
    assert!(land > 60, "only {land} cells of new land");
    assert!(w.map.ground(p) > 3.0, "a cone stands above the sea");
    assert!(w.gloom > 0.0, "ash dims the sun");
}
/// A town that has lost houses to a volcano looks for other ground as long as the mountain spits fire.
#[test]
fn nobody_builds_on_an_erupting_volcano() {
    let mut built = 0;
    for seed in [5, 7, 9, 12] {
        let (mut w, id, p) = settled(seed, 45);
        // It rises beside the town, so that the people stay and need room.
        let to = (0..16).map(|i| p + Vec2::from_angle(i as f32 * 0.393) * 13.0).filter(|&q| w.map.disc(q, 6.0).iter().all(|x| !w.map.is_water(x.0))).max_by_key(|&q| w.buildings.iter().filter(|(_, b)| b.pos.distance(q) < 7.0).count());
        let Some(to) = to else { continue };
        w.cast(Power::Volcano, to, to, 0).unwrap();
        let start = w.tick;
        for _ in 0..90 {
            run(&mut w, 10);
            let Some((r, live)) = w.hazards.iter().find_map(|h| if let Hazard::Volcano { r, age, erupt, .. } = h { Some((*r, *age <= 75 || *erupt > 0)) } else { None }) else { break };
            if !live { continue; }
            for (_, b) in w.buildings.iter().filter(|(_, b)| b.since > start + 80) {
                assert!(b.pos.distance(to) > r, "seed {seed}: a {:?} was begun {:.1} cells from the crater", b.kind, b.pos.distance(to));
                built += (b.town == id) as usize;
            }
        }
    }
    assert!(built > 0, "no town built anything, so nothing was tested");
}
#[test]
fn a_meteor_in_the_sea_sends_a_wave_over_the_shore() {
    let mut w = empty(4, 192);
    // Deep water with a coast not far away.
    let p = (0..w.map.len()).map(|c| w.map.center(c)).find(|&p| p.x > 30.0 && p.y > 30.0 && p.x < 160.0 && p.y < 160.0 && w.map.disc(p, 6.0).iter().all(|x| w.map.depth(x.0) > 1.2)
        && w.map.disc(p, 22.0).iter().filter(|x| !w.map.is_water(x.0)).count() > 60).expect("a bay");
    let dry: Vec<usize> = w.map.disc(p, 50.0).into_iter().map(|x| x.0).filter(|&c| !w.map.is_water(c)).collect();
    w.cast(Power::Meteor, p, p, 2).unwrap();
    let (mut wave, mut wet) = (false, 0);
    for _ in 0..30 { run(&mut w, 10); wave |= w.hazards.iter().any(|h| matches!(h, Hazard::Wave { .. })); wet = wet.max(dry.iter().filter(|&&c| w.map.flood[c] > 0.1).count()); }
    assert!(wave, "no wave started");
    assert!(wet > 15, "the wave reached only {wet} cells of land");
    run(&mut w, YEAR);
    assert!(dry.iter().filter(|&&c| w.map.flood[c] > 0.1).count() * 4 < wet, "the water runs off");
}
#[test]
fn a_meteor_on_land_leaves_a_crater() {
    let mut w = empty(6, 192);
    let p = place(&w, 9.0, |w, c| !w.map.is_water(c) && w.map.height[c] > 1.5);
    let h = w.map.ground(p);
    w.cast(Power::Meteor, p, p, 1).unwrap();
    run(&mut w, 120);
    assert!(w.map.ground(p) < h - 0.8, "{h} -> {}", w.map.ground(p));
    assert!(w.map.disc(p, 5.0).iter().filter(|x| w.map.scorch[x.0] > 80).count() > 20, "burnt ground around it");
}
#[test]
fn a_tornado_tears_down_what_stands_in_its_way() {
    // It wanders as it likes and may only graze a town, so several of them count together.
    let (mut hp, mut now) = (0.0, 0.0);
    for seed in [5, 7, 11, 12] {
        let (mut w, id, p) = settled(seed, 14);
        let all: Vec<Id> = w.towns[id].buildings.clone();
        let sum = |w: &World| all.iter().filter_map(|&b| w.buildings.get(b)).filter(|b| b.ruin == 0).map(|b| b.hp).sum::<f32>();
        let before = sum(&w);
        w.cast(Power::Tornado, p - vec2(6.0, 0.0), p + vec2(20.0, 0.0), 2).unwrap();
        assert!(w.hazards.iter().any(|h| matches!(h, Hazard::Tornado { .. })));
        run(&mut w, 260);
        assert!(sum(&w) < before * 0.97, "world {seed}: {before} -> {}", sum(&w));
        hp += before; now += sum(&w);
    }
    assert!(now < hp * 0.8, "{hp} -> {now}");
}
#[test]
fn a_great_tornado_ruins_more_than_a_small_one_and_is_told_by_the_name_of_the_town() {
    let (mut down, mut named, mut tried) = ([0u32; 2], 0, 0);
    for seed in [7, 9, 11, 12, 15, 16] {
        for (k, size) in [0u8, 2].into_iter().enumerate() {
            let (mut w, id, p) = settled(seed, 40);
            let (name, r, start) = (w.town_name(id), w.towns[id].radius, w.tick);
            let houses: Vec<Id> = w.towns[id].buildings.iter().copied().filter(|&b| w.buildings[b].ready()).collect();
            // Through the middle of the town, from one edge to the other.
            w.cast(Power::Tornado, p - vec2(r * 0.7, 0.0), p, size).unwrap();
            // What is lost later has other reasons: towns leave empty houses to the weather.
            let mut blown = 0;
            while w.hazards.iter().any(|h| matches!(h, Hazard::Tornado { .. })) && blown < 1500 { run(&mut w, 1); blown += 1; }
            let lost = houses.iter().filter(|&&b| w.buildings.get(b).is_none_or(|b| b.ruin > 0)).count();
            run(&mut w, 1500 - blown);
            let told: Vec<(&String, u32)> = w.chronicle.entries.iter().filter(|e| e.tick >= start).filter_map(|e| match &e.fact { Fact::Havoc { peril: Peril::Tornado, near, ruins, .. } => Some((near, *ruins)), _ => None }).collect();
            println!("seed {seed} size {size}: {name} lost {lost} of {} buildings, told {told:?}", houses.len());
            down[k] += told.iter().map(|t| t.1).sum::<u32>();
            // A hamlet with a few huts may come off lightly, and then the houses next door are the news.
            if size == 2 && lost > 1 { tried += 1; if told.iter().any(|t| *t.0 == name) { named += 1; } }
        }
    }
    assert!(down[1] >= 12 && down[1] > down[0] * 2, "ruins: small {}, great {}", down[0], down[1]);
    assert!(tried >= 4 && named == tried, "only {named} of {tried} towns found in the chronicle");
}
#[test]
fn an_earthquake_brings_houses_down_and_moves_the_land() {
    // How many houses give way depends on where they happen to stand and what they are made of, so many towns are shaken.
    let (mut all, mut gone, mut fresh, mut later, mut empty, mut towns) = (0, 0, 0, 0, 0, 0);
    for seed in 5..33 {
        let mut w = World::new(cfg(seed, 192));
        run(&mut w, YEAR * 14);
        let (id, p) = w.towns.iter().max_by_key(|(_, t)| t.buildings.len()).map(|(i, t)| (i, t.pos)).unwrap();
        // Too small to say anything.
        if w.towns[id].buildings.len() < 5 { continue; }
        towns += 1;
        // Four pegs in the ground are no house yet.
        let houses: Vec<Id> = w.towns[id].buildings.iter().copied().filter(|&b| w.buildings[b].done > 0.3).collect();
        let n = houses.len();
        let before = w.map.height.clone();
        w.cast(Power::Quake, p, p + vec2(8.0, 5.0), 2).unwrap();
        // Every house that comes down does so with a crash. One that a shrinking town leaves to the weather in the same days does not,
        // and if the quake brings down what is left of it, no house is lost.
        let places: Vec<Vec2> = houses.iter().map(|&b| w.buildings[b].pos).collect();
        let mut fallen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            let whole: Vec<bool> = houses.iter().map(|&b| w.buildings.get(b).is_some_and(|b| b.ruin == 0)).collect();
            w.tick();
            for x in w.fx.drain(..) { if let Fx::Crash(at, _) = x { fallen.extend(places.iter().position(|q| *q == at).filter(|&i| whole[i])); } }
        }
        // Herders whose great tent has come down pack up the others and move on. What they take along is not lost.
        if w.towns.get(id).is_none_or(|t| t.moving) { continue; }
        let left = n - fallen.len();
        let moved = w.map.height.iter().zip(&before).filter(|(a, b)| (**a - **b).abs() > 0.15).count();
        assert!(moved > 20, "only {moved} cells moved");
        // Every house is accounted for: written down with the earthquake, or still being counted, as when a fire has started.
        let told = w.chronicle.entries.iter().filter_map(|e| if let Fact::Havoc { peril: Peril::Quake, ruins, .. } = e.fact { Some(ruins) } else { None }).max().unwrap_or(0);
        let counted: u32 = w.lore.losses.iter().map(|l| l.ruins).sum();
        assert!((told + counted) as usize >= n - left && (left == n || told > 0), "{} houses are gone, the chronicle knows of {told}, {counted} are being counted", n - left);
        // The rubble stays for a while, but not where people live. Houses that fall into decay later are none of it.
        let rubble: Vec<Id> = w.buildings.iter().filter(|(_, b)| b.ruin > 0 && b.pos.distance(p) < 22.0).map(|x| x.0).collect();
        run(&mut w, YEAR * 8);
        let people = w.towns.get(id).map_or(0, |t| t.people.len());
        let still = rubble.iter().filter(|&&b| w.buildings.get(b).is_some_and(|b| b.ruin > 0)).count();
        println!("{} of {n} buildings gone, {} ruins, {still} of them eight years later, {people} people", n - left, rubble.len());
        all += n; gone += n - left; fresh += rubble.len();
        // Where nobody is left nobody clears it away.
        if people == 0 { empty += 1; } else { later += still; }
    }
    assert!(towns >= 24, "only {towns} towns are large enough");
    assert!(empty * 6 <= towns, "{empty} of {towns} towns died out within eight years");
    assert!(gone * 5 >= all, "only {gone} of {all} buildings gave way");
    assert!(fresh * 4 >= gone && fresh >= 12 && later * 4 <= fresh, "{fresh} ruins of {gone} buildings, {later} eight years later");
}
/// Whoever lights a fire that cannot last is told why.
#[test]
fn a_fire_that_goes_out_has_a_reason() {
    let mut w = empty(3, 192);
    let mild = |w: &World, c: usize| w.map.height[c] > 1.0 && !w.map.is_water(c) && w.map.water[c] < w.map.height[c] && w.map.grass[c] > 90 && w.celsius_now(c) > 5.0;
    let p = place(&w, 5.0, mild);
    assert_eq!(w.cast(Power::Fire, p, p, 1), Ok(()));
    let q = place(&w, 5.0, |w, c| mild(w, c) && w.map.center(c).distance(p) > 30.0);
    for (c, _) in w.map.disc(q, 9.0) { w.map.grass[c] = 0; w.map.tree[c] = 0; w.map.crop[c] = 0; }
    assert_eq!(w.cast(Power::Fire, q, q, 1), Err(Refusal::Bare));
    let r = place(&w, 5.0, |w, c| mild(w, c) && w.map.center(c).distance(p) > 30.0 && w.map.center(c).distance(q) > 30.0);
    w.cast(Power::Rain, r, r, 1).unwrap();
    run(&mut w, 60);
    assert_eq!(w.cast(Power::Fire, r, r, 1), Err(Refusal::Rain));
    let sea = place(&w, 4.0, |w, c| w.map.is_water(c));
    assert_eq!(w.cast(Power::Fire, sea, sea, 1), Err(Refusal::Water));
    for (c, _) in w.map.disc(p, 9.0) { w.map.temp[c] = 0; }
    assert_eq!(w.cast(Power::Fire, p, p, 1), Err(Refusal::Snow));
}
/// One touch of fire in the thick of a town of wood and thatch costs it houses, although everybody runs with buckets.
#[test]
fn one_touch_of_fire_takes_houses() {
    let (mut towns, mut fell, mut spared) = (0, 0, 0);
    for seed in [7, 9, 11, 13, 16, 21, 24, 27] {
        let (mut w, _, p) = settled(seed, 45);
        let homes: Vec<Vec2> = w.buildings.iter().filter(|(_, b)| b.ruin == 0 && b.pos.distance(p) < 14.0).map(|(_, b)| b.pos).collect();
        let at = *homes.iter().max_by_key(|p| homes.iter().filter(|q| q.distance(**p) < 4.2).count()).unwrap();
        if w.cast(Power::Fire, at, at, 2).is_err() { continue; }
        let mut lost = 0;
        for _ in 0..500 { w.tick(); lost += w.fx.iter().filter(|x| matches!(x, Fx::Crash(q, _) if q.distance(at) < 20.0)).count(); w.fx.clear(); }
        println!("seed {seed}: {lost} of {} houses, epoch {}", homes.len(), w.towns.iter().map(|x| x.1.epoch).max().unwrap());
        towns += 1; fell += lost; spared += (lost == 0) as usize;
    }
    assert!(towns >= 5 && fell >= towns * 2 && spared * 3 <= towns, "{fell} houses in {towns} towns, {spared} of them lost none");
}
/// What a bomb has brought down lies there as rubble, black from the fire. Survivors stay away from the poisoned middle of
/// their town.
#[test]
fn a_bombed_town_lies_in_ruins_and_nobody_gathers_in_the_crater() {
    let (mut idle, mut all) = (0, 0);
    let (mut stood, mut left, mut whole, mut towns) = (0, 0, 0, 0);
    for seed in [16, 21, 9, 11, 13, 15, 17] {
        let (mut w, id, p) = settled(seed, 70);
        // Large towns reach further than the smallest bomb, so only what stands within its reach counts.
        // Nor do the first stones of a wall, or whatever is begun anew afterwards.
        let stand = |w: &World| w.buildings.iter().filter(|(_, b)| b.ready() && b.pos.distance(p) < 15.0).count();
        let houses = stand(&w);
        // Of ten houses three ruins tell nothing. All proper towns of these seven count.
        if houses < 20 { continue; }
        towns += 1;
        let near = |w: &World, r: f32| w.buildings.iter().filter(|(_, b)| b.ruin > 0 && b.pos.distance(p) < r).count();
        let before = near(&w, 15.0);
        w.cast(Power::Atom, p, p, 0).unwrap();
        run(&mut w, 200);
        let ruins = near(&w, 15.0) - before;
        println!("{houses} buildings, {ruins} ruins, {} whole, {} people left", stand(&w), w.towns.get(id).map_or(0, |t| t.people.len()));
        assert!(stand(&w) * 3 <= houses * 2, "{} of {houses} buildings still stand", stand(&w));
        // How many it is in one town is a matter of luck: of twenty-four towns every second house lay in ruins, but in one
        // of them only every seventh. So there must be some everywhere, and many in all of them together.
        assert!(ruins * 8 >= houses && ruins >= 5, "{ruins} ruins of {houses} buildings");
        (stood, left, whole) = (stood + houses, left + ruins, whole + stand(&w));
        assert!(w.buildings.iter().any(|(_, b)| b.ruin > 0 && b.hp < 0.2), "and some are burnt");
        // A ruin belongs to nobody and leaves its ground free, and nothing stands where the ground itself has gone.
        for (i, b) in w.buildings.iter().filter(|(_, b)| b.ruin > 0 && b.pos.distance(p) < 15.0) {
            assert!(b.town.none() && !b.ready());
            assert!(w.towns.iter().all(|(_, t)| !t.buildings.contains(&i)));
        }
        assert_eq!(near(&w, 2.5), 0, "a house in the crater");
        // Nobody meets friends or gathers for a journey in the crater.
        for _ in 0..60 {
            run(&mut w, 30);
            for (_, q) in w.people.iter() { if q.town == id { all += 1; idle += (q.pos.distance(p) < 4.0 && matches!(q.plan, Plan::Meet | Plan::Stroll | Plan::Party)) as u32; } }
        }
        println!("{idle} of {all} idle in the crater so far");
    }
    println!("TOTAL {whole} whole and {left} ruins of {stood} in {towns} towns");
    assert!(whole * 5 <= stood * 3, "{whole} of {stood} buildings still stand");
    assert!(towns >= 5 && left * 3 >= stood, "{left} ruins of {stood} buildings in {towns} towns");
    assert!(all > 500 && idle * 200 < all, "{idle} of {all}");
}
#[test]
fn the_lance_burns_a_line_and_nothing_else() {
    let mut w = empty(8, 192);
    let p = place(&w, 16.0, |w, c| !w.map.is_water(c));
    let to = p + vec2(14.0, 0.0);
    for c in w.map.disc(p, 40.0) { w.map.tree[c.0] = 0; w.map.grass[c.0] = 0; }
    w.cast(Power::Lance, p, to, 0).unwrap();
    run(&mut w, 200);
    let burnt = |d: Vec2| w.map.scorch[w.map.cell(p + d)] > 90;
    assert!((1..12).filter(|&i| burnt(vec2(i as f32, 0.0))).count() > 8, "the line is burnt");
    assert!((1..12).all(|i| !burnt(vec2(i as f32, 8.0))), "what lies aside is not");
}
/// The chronicle knows of everybody a blow has killed, those in the light of the bomb and in its crater as well.
#[test]
fn the_chronicle_counts_all_victims() {
    let mut all = 0;
    for (power, peril) in [(Power::Atom, Peril::Atom), (Power::Bomb, Peril::Bomb), (Power::Meteor, Peril::Meteor)] {
        let (mut w, _, p) = settled(16, 60);
        let (before, news) = (w.tally.by_peril, w.chronicle.entries.len());
        w.cast(power, p, p, 2).unwrap();
        let told = |w: &World| w.chronicle.entries[news.min(w.chronicle.entries.len())..].iter().find_map(|e| match &e.fact { Fact::Havoc { peril: q, dead, .. } | Fact::Disaster { peril: q, dead, .. } if *q == peril => Some(*dead), _ => None });
        for _ in 0..400 { if told(&w).is_some() { break; } run(&mut w, 1); }
        let (dead, told) = (w.tally.by_peril - before, told(&w).expect("not a word about it"));
        println!("{power:?}: {dead} dead, {told} in the chronicle");
        // Fires that spread meanwhile have an entry of their own.
        assert!(told <= dead && told * 10 >= dead * 9, "{power:?}: {dead} dead, {told} in the chronicle");
        all += dead;
    }
    assert!(all > 40, "only {all} victims, which proves nothing");
}
/// The lance through a town is written about under its own name, and nobody flees from a volcano that does not exist.
#[test]
fn the_lance_is_not_mistaken_for_a_volcano() {
    for seed in [9, 16] {
        let (mut w, id, p) = settled(seed, 40);
        let from = w.tick;
        w.cast(Power::Lance, p - vec2(9.0, 0.0), p + vec2(9.0, 0.0), 2).unwrap();
        w.cast(Power::Lance, p - vec2(0.0, 9.0), p + vec2(0.0, 9.0), 2).unwrap();
        run(&mut w, 300);
        let c = w.map.cell(w.towns.get(id).map_or(p, |t| t.pos));
        for (c, _) in w.map.disc(p, 7.0) { w.map.biome[c] = Biome::Ash as u8; }
        assert!(w.map.biome[c] == Biome::Ash as u8);
        run(&mut w, YEAR * 3);
        let news: Vec<&Entry> = w.chronicle.entries.iter().filter(|e| e.tick >= from).collect();
        assert!(news.iter().any(|e| e.weight >= 2 && matches!(e.fact, Fact::Havoc { peril: Peril::Beam, .. } | Fact::Disaster { peril: Peril::Beam, .. })), "not a word about the lance");
        let blamed = news.iter().filter(|e| matches!(e.fact, Fact::Exodus { peril: Peril::Volcano, .. } | Fact::Havoc { peril: Peril::Volcano, .. } | Fact::Disaster { peril: Peril::Volcano, .. } | Fact::TownLost { peril: Some(Peril::Volcano), .. })).count();
        let fled = news.iter().filter(|e| matches!(e.fact, Fact::Exodus { peril: Peril::Beam, .. })).count();
        println!("seed {seed}: {fled} waves fled from the lance, {blamed} from a volcano that never was");
        assert_eq!(blamed, 0);
    }
}
#[test]
fn the_black_mist_kills_and_then_drifts_away() {
    let (mut w, id, p) = settled(9, 12);
    let folk = w.towns[id].people.len();
    for _ in 0..25 { w.cast(Power::Mist, p, p, 2).unwrap(); run(&mut w, 2); }
    assert!(w.gassed.len() > 40);
    run(&mut w, 300);
    let left = w.towns.get(id).map_or(0, |t| t.people.len());
    assert!(left * 10 < folk * 8, "{folk} -> {left}");
    run(&mut w, YEAR * 5);
    assert!(w.gassed.is_empty(), "the air clears in time");
}
#[test]
fn a_spring_feeds_a_river_that_reaches_the_sea() {
    let mut w = empty(10, 192);
    let p = place(&w, 13.0, |w, c| !w.map.is_water(c));
    let (n, wet) = (w.map.rivers.len(), (0..w.map.len()).filter(|&c| w.map.is_water(c)).count());
    w.cast(Power::Spring, p, p, 1).unwrap();
    assert_eq!(w.map.rivers.len(), n + 1);
    let r = w.map.rivers.last().unwrap();
    for q in r.path.windows(2) { let (a, b) = (w.map.center(q[0] as usize), w.map.center(q[1] as usize)); assert!(a.distance(b) < 1.5, "the river is not broken"); }
    let end = *r.path.last().unwrap() as usize;
    assert!(w.map.neighbors8(end).chain([end]).any(|c| w.map.is_water(c)), "it flows into some water");
    assert!((0..w.map.len()).filter(|&c| w.map.is_water(c)).count() > wet + 10);
}
#[test]
fn a_planted_wood_grows_and_spreads() {
    let mut w = empty(11, 192);
    // Open grassland where trees can live.
    let p = place(&w, 7.0, |w, c| !w.map.is_water(c) && w.map.tree[c] == 0 && w.map.moist[c] > 70 && w.map.celsius(c) > 4.0);
    for _ in 0..40 { w.cast(Power::Forest, p, p, 1).unwrap(); }
    let n = trees(&w, p, 5.5);
    assert!(n > 25, "only {n} trees took root");
    let size: u32 = w.map.disc(p, 5.5).iter().map(|x| w.map.tree_size[x.0] as u32).sum();
    run(&mut w, YEAR * 25);
    let later: u32 = w.map.disc(p, 5.5).iter().map(|x| w.map.tree_size[x.0] as u32).sum();
    assert!(later > size * 5 / 4, "trees grow: {size} -> {later}");
}
#[test]
fn a_flood_drowns_and_breaks_but_runs_off() {
    // How many are caught depends on whether the town lies by the river or up a slope: six towns tell more than one.
    let (mut folk, mut lost, mut before, mut after) = (0, 0, 0.0, 0.0);
    for seed in 3..9 {
        let (mut w, _, at) = settled(seed, 45);
        let r = Power::Flood.radius(2);
        let sound = |w: &World| w.buildings.iter().filter(|(_, b)| b.pos.distance(at) < r * 1.5).map(|(_, b)| b.hp.max(0.0)).sum::<f32>();
        let (here, walls, drowned) = (w.people.iter().filter(|(_, p)| p.pos.distance(at) < r).count(), sound(&w), w.tally.by_peril);
        for _ in 0..20 { w.cast(Power::Flood, at, at, 2).unwrap(); run(&mut w, 1); }
        let deep = w.map.disc(at, r).iter().map(|x| w.map.flood[x.0]).fold(0.0, f32::max);
        println!("seed {seed}: {here} people under {deep:.1} of water");
        assert!(deep > 1.0, "only {deep} of water");
        run(&mut w, 60);
        folk += here;
        lost += (w.tally.by_peril - drowned) as usize;
        before += walls;
        after += sound(&w);
        run(&mut w, 540);
        let wet = w.map.flood.iter().filter(|&&d| d > 0.0).count();
        assert!(wet < 10, "after a minute {wet} cells are still under water");
    }
    println!("{lost} of {folk} drowned, {:.2} of the houses is left", after / before);
    assert!(folk > 180, "six towns of {folk} people");
    assert!(lost * 6 > folk && lost * 4 < folk * 3, "{lost} of {folk} drowned");
    assert!((0.3..0.9).contains(&(after / before)), "{} of the houses is left", after / before);
}

/// One click is all that most people ever do.
#[test]
fn one_great_wave_leaves_its_mark() {
    let (mut worn, mut long) = (0, 0);
    for seed in 3..9 {
        let (mut w, _, at) = settled(seed, 45);
        let r = Power::Flood.radius(2);
        let hp: Vec<(Id, f32)> = w.buildings.iter().filter(|(_, b)| b.pos.distance(at) < r * 1.5 && b.ruin == 0 && b.ready()).map(|(i, b)| (i, b.hp)).collect();
        w.cast(Power::Flood, at, at, 2).unwrap();
        let mut last = 0;
        for t in 0..60 { run(&mut w, 10); if w.map.disc(at, r * 1.5).iter().filter(|x| w.map.flood[x.0] > 0.05).count() > 20 { last = t; } }
        let hurt = hp.iter().filter(|(i, h)| w.buildings.get(*i).is_none_or(|b| b.ruin > 0 || b.hp < h - 0.05)).count();
        println!("seed {seed}: {hurt} of {} houses bear marks, water for {last} s", hp.len());
        worn += hurt; long += last;
    }
    assert!(worn >= 12, "only {worn} houses in six towns bear marks");
    assert!(long >= 6 * 8, "the water stayed for {} seconds on average", long / 6);
}
#[test]
fn floods_put_fires_out_and_lava_lights_them() {
    let mut w = empty(9, 160);
    w.clouds.clear();
    let p = (0..w.map.len()).step_by(7).max_by_key(|&c| trees(&w, w.map.center(c), 8.0)).map(|c| w.map.center(c)).unwrap();
    for (c, _) in w.map.disc(p, 2.0) { w.add_lava(c, 0.6); }
    run(&mut w, 60);
    assert!(!w.burning.is_empty(), "lava sets a wood on fire");
    let burning: Vec<usize> = w.burning.iter().map(|&c| c as usize).collect();
    for &c in &burning { w.add_flood(c, 1.0); }
    run(&mut w, 12);
    assert!(burning.iter().all(|&c| w.map.fire[c] == 0 || w.map.flood[c] < 0.05), "under water nothing burns");
}
#[test]
fn herds_and_hunters_keep_each_other_in_check() {
    let mut alive = 0;
    for seed in [1, 2, 3] {
        let mut w = empty(seed, 224);
        let start = w.beasts.len();
        let (mut least, mut most) = (usize::MAX, 0);
        for year in 0..100 { run(&mut w, YEAR); if year > 20 { least = least.min(w.beasts.len()); most = most.max(w.beasts.len()); } }
        let wild = w.beasts.iter().filter(|(_, a)| !a.kind.hunter()).count();
        assert!(wild > 20, "seed {seed}: {start} animals became {wild}");
        assert!(most < w.map.len() / 60, "seed {seed}: {most} animals are a plague");
        assert!(least > 10 && least * 20 > most, "seed {seed}: from {least} to {most}");
        alive += w.beasts.iter().any(|(_, a)| a.kind.hunter()) as usize;
    }
    assert!(alive >= 2, "hunters live on in only {alive} worlds of 3");
}
#[test]
fn summers_are_warm_winters_are_cold_and_ash_chills_the_world() {
    let mut w = empty(5, 160);
    let c = w.map.cell(vec2(80.0, 80.0));
    let mut t = vec![];
    for _ in 0..12 { run(&mut w, YEAR / 12); t.push(w.celsius_now(c)); }
    let (cold, warm) = (t.iter().cloned().fold(99.0, f32::min), t.iter().cloned().fold(-99.0, f32::max));
    assert!(warm - cold > 12.0, "{cold} to {warm} degrees");
    let heat = w.season_heat();
    w.gloom = 1.0;
    assert!(w.season_heat() < heat - 5.0);
    run(&mut w, YEAR * 10);
    assert!(w.gloom < 0.55, "the sky clears slowly, for a whole generation: {}", w.gloom);
}
/// Whoever lets a mountain grow under a town finds no fields on its flanks a year later, and no wall that climbs them unharmed.
#[test]
fn nobody_ploughs_the_flank_of_a_new_mountain() {
    let (mut before, mut lost) = (0, 0);
    for seed in [3, 5, 8] {
        let (mut w, _, _) = settled(seed, 90);
        // Where most fields lie close together.
        let p = w.fields.iter().map(|(_, f)| f.pos).max_by_key(|p| w.fields.iter().filter(|(_, f)| f.pos.distance(*p) < 9.0).count()).expect("no fields");
        let steep = |w: &World, c: usize| w.map.slope(c) > 1.0;
        let old: Vec<Id> = w.fields.iter().filter(|(_, f)| f.pos.distance(p) < 9.0).map(|x| x.0).collect();
        before += old.len();
        for _ in 0..110 { w.cast(Power::Raise, p, p, 2).unwrap(); run(&mut w, 1); }
        run(&mut w, YEAR);
        for (_, f) in w.fields.iter() {
            let n = f.cells.iter().filter(|&&c| steep(&w, c as usize)).count();
            assert!(n * 3 <= f.cells.len(), "world {seed}: {n} of {} cells of a field hang on a slope", f.cells.len());
        }
        lost += old.iter().filter(|&&f| !w.fields.has(f)).count();
    }
    println!("{lost} of {before} fields were given up");
    assert!(before >= 6 && lost * 3 > before, "{lost} of {before} fields were given up");
}
#[test]
fn radiation_can_be_cleansed() {
    let mut w = empty(12, 160);
    let p = place(&w, 8.0, |w, c| !w.map.is_water(c));
    w.cast(Power::Atom, p, p, 0).unwrap();
    run(&mut w, 200);
    let dirt = |w: &World| w.map.disc(p, 8.0).iter().map(|x| w.map.rad[x.0] as u32).sum::<u32>();
    let n = dirt(&w);
    assert!(n > 5000);
    for _ in 0..30 { w.cast(Power::Cleanse, p, p, 2).unwrap(); }
    assert!(dirt(&w) * 5 < n);
}
/// A closed sky is a slow curse: the grass goes first, then the harvest, and only rain sent from above ends it early.
#[test]
fn a_drought_withers_the_land_until_rain_is_sent() {
    // Herders fold their tents and leave a parched land behind, so not every town is still there when the rain comes.
    let stayed = [16, 3, 5].into_iter().filter(|&seed| withers_until_rain(seed)).count();
    assert!(stayed >= 2, "only {stayed} of three towns waited for the rain");
}
/// Says whether the town was still in its place at the end.
fn withers_until_rain(seed: u64) -> bool {
    let (mut w, town, p) = settled(seed, 40);
    let r = Power::Drought.radius(1);
    let grass = |w: &World| { let v: Vec<f32> = w.map.disc(p, r * 0.6).iter().filter(|x| !w.map.is_water(x.0)).map(|x| w.map.grass[x.0] as f32).collect(); v.iter().sum::<f32>() / v.len() as f32 };
    let droughts = |w: &World| w.hazards.iter().filter(|h| matches!(h, Hazard::Drought { .. })).count();
    let before = grass(&w);
    w.cast(Power::Drought, p, p, 1).unwrap();
    assert_eq!(droughts(&w), 1);
    assert!(w.parched(p) > 0.9, "the town lies in the middle of it");
    run(&mut w, YEAR / 2);
    let after = grass(&w);
    assert!(after < before * 0.6, "the grass was {before} and is {after}");
    // The same curse over the same place makes it longer, and there is an end to that.
    w.cast(Power::Drought, p, p, 1).unwrap();
    assert_eq!(droughts(&w), 1);
    let mut refused = false;
    for _ in 0..6 { refused |= w.cast(Power::Drought, p, p, 1) == Err(Refusal::Enough); }
    assert!(refused, "it can be made longer without end");
    let mut sent = 0;
    while droughts(&w) > 0 && sent < 8 { w.cast(Power::Rain, p, p, 2).unwrap(); sent += 1; run(&mut w, 400); }
    assert!(droughts(&w) == 0 && sent <= 5, "{sent} rains did not end it");
    assert!(w.chronicle.entries.iter().any(|e| matches!(e.fact, Fact::DroughtEnded { rain: true, .. })), "nobody noticed who sent the rain");
    let stays = w.towns.get(town).is_some_and(|t| t.pos == p);
    assert!(!stays || w.towns[town].awe > 0.2, "no gratitude for the rain");
    // The sea does not dry up.
    let sea = place(&w, 3.0, |w, c| w.map.water[c] == 0.0 && w.map.height[c] < -0.4);
    assert_eq!(w.cast(Power::Drought, sea, sea, 1), Err(Refusal::NeedsLand));
    stays
}
