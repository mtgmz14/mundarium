//! Whole-world tests: repeatability, saving, the effects of powers.
use glam::{Vec2, vec2};
use mundarium_sim::{map::*, power::*, save, view::*, world::*};

fn cfg(seed: u64, size: u16) -> WorldCfg { WorldCfg { map: MapCfg { seed, size, ..Default::default() }, ..Default::default() } }
fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
/// Uses powers in the middle of the run, so that player input is covered as well.
fn play(w: &mut World, ticks: u64) {
    for _ in 0..ticks {
        if w.tick % 97 == 40 {
            let k = (w.tick / 97) as usize;
            let p = Power::ALL[k % Power::ALL.len()];
            let at = w.towns.iter().nth(k % w.towns.len().max(1)).map_or(vec2(64.0, 64.0), |t| t.1.pos) + vec2((k % 9) as f32 - 4.0, (k % 7) as f32 - 3.0);
            let _ = w.cast(p, at, at + vec2(9.0, 4.0), (k % 2) as u8);
        }
        w.tick();
        w.fx.clear();
    }
}

#[test]
fn same_seed_same_history() {
    let (mut a, mut b) = (World::new(cfg(7, 160)), World::new(cfg(7, 160)));
    assert_eq!(a.digest(), b.digest());
    play(&mut a, 6000);
    // Taking snapshots must not influence anything.
    let mut f = Frame::default();
    for _ in 0..60 {
        play(&mut b, 100);
        let focus = b.people.iter().next().map_or(Focus::None, |(id, _)| Focus::Person(id));
        b.frame(focus, 0, &mut f);
        assert_eq!(f.total as usize, b.people.len());
        f.chunks.clear();
        f.fx.clear();
    }
    assert_eq!(a.tick, b.tick);
    assert_eq!(a.digest(), b.digest());
}
#[test]
fn identical_calls_give_identical_digests() {
    let mut d = vec![];
    for _ in 0..2 { let mut w = World::new(cfg(11, 160)); play(&mut w, 5000); d.push(w.digest()); }
    assert_eq!(d[0], d[1]);
}
#[test]
fn loading_continues_the_same_history() {
    let mut a = World::new(cfg(3, 160));
    play(&mut a, 4000);
    let mut file = vec![];
    let head = save::header_of(&a);
    save::write(&a, &head, &mut file).unwrap();
    let (h, mut b) = save::read(&mut file.as_slice()).unwrap();
    assert_eq!(h, head);
    assert_eq!(a.digest(), b.digest(), "a loaded world equals the saved one");
    play(&mut a, 4000);
    play(&mut b, 4000);
    assert_eq!(a.digest(), b.digest(), "and goes on exactly as the original would");
}
/// What a player would miss if it came back different: the land, the people with their families, and the towns with their goods.
fn essence(w: &World) -> u64 {
    let mut f = mundarium_sim::util::Fnv::default();
    f.bytes(format!("{} {} {:?}", w.cfg.map.seed, w.tick, w.map.h).as_bytes());
    for (id, p) in w.people.iter() { f.bytes(format!("{id:?} {:?} {} {} {} {:?} {:?} {:?} {:?} {:?} {}", p.pos, p.born, p.seed, p.line, p.culture, p.town, p.spouse, p.kids, p.job, p.hp).as_bytes()); }
    for (id, t) in w.towns.iter() { f.bytes(format!("{id:?} {} {:?} {:?} {} {:?} {}", t.name, t.pos, t.state, t.founded, t.stock, t.buildings.len()).as_bytes()); }
    f.0
}
/// A world kept by version 1.0 of the game. This file never changes: when the stored data take another shape, `VERSION` rises and
/// `read` learns to convert, so that nobody loses a world to an update.
#[test]
fn worlds_of_the_first_format_still_open() {
    let file = include_bytes!("data/format-1.mun");
    let (head, mut w) = save::read(&mut &file[..]).expect("a world saved by version 1.0 no longer opens");
    assert_eq!((head.year, head.size, head.seed), (70, 128, 5));
    assert_eq!((w.people.len(), w.towns.len(), w.states.len()), (head.people as usize, head.towns as usize, head.states as usize));
    assert_eq!(format!("{:016x}", essence(&w)), include_str!("data/format-1.txt").trim());
    // It comes from a time before worlds had a memory: what it must have seen is filled in, and not told again.
    assert!(w.lore.firsts != 0 && w.lore.crowd as usize == w.people.len() && w.lore.town > 0);
    let told = w.chronicle.count;
    run(&mut w, 1200);
    assert!(!w.chronicle.entries.iter().rev().take((w.chronicle.count - told) as usize).any(|e| matches!(e.fact, mundarium_sim::chronicle::Fact::FirstChild { .. } | mundarium_sim::chronicle::Fact::FirstHarvest { .. })), "an old world has no first child");
    assert!(!w.people.is_empty());
}

/// A world kept in the second format, with a great work half built, a drought, an age of the climate and three towns in mourning.
#[test]
fn worlds_of_the_second_format_still_open() {
    use mundarium_sim::model::{Hazard, Kind, YEAR};
    let file = include_bytes!("data/format-2.mun");
    let (head, mut w) = save::read(&mut &file[..]).expect("a world saved in the second format no longer opens");
    assert_eq!((head.size, head.seed, head.year), (128, 35, (w.tick / YEAR) as u32));
    assert_eq!((w.people.len(), w.towns.len(), w.states.len()), (head.people as usize, head.towns as usize, head.states as usize));
    let mut f = mundarium_sim::util::Fnv::default();
    f.bytes(format!("{:016x} {:?} {} {:?}", essence(&w), w.lore, w.chronicle.count, w.states.iter().map(|(i, s)| (i, &s.name, s.culture, s.capital)).collect::<Vec<_>>()).as_bytes());
    assert_eq!(format!("{:016x}", f.0), include_str!("data/format-2.txt").trim());
    let work = |w: &World| w.buildings.iter().find(|(_, b)| b.kind == Kind::Wonder && b.ruin == 0).map(|(_, b)| b.done);
    let before = work(&w).expect("the great work is gone");
    assert!(before < 1.0 && w.lore.grief.len() == 3 && w.lore.clime.is_some() && w.hazards.iter().any(|h| matches!(h, Hazard::Drought { .. })));
    // And it goes on: the work grows, and the drought ends one day.
    run(&mut w, 6 * YEAR);
    assert!(!w.people.is_empty() && work(&w).is_none_or(|v| v > before), "{before} {:?}", work(&w));
    assert!(!w.hazards.iter().any(|h| matches!(h, Hazard::Drought { .. })), "it is still dry after six years");
}

/// A world kept in the fourth format: a train on its way with a load and a passenger, a laden airship in the air, and what is
/// left of another that was struck by lightning. No release has ever written the third format.
#[test]
fn worlds_of_the_fourth_format_still_open() {
    use mundarium_sim::model::YEAR;
    let file = include_bytes!("data/format-4.mun");
    let (head, mut w) = save::read(&mut &file[..]).expect("a world saved in the fourth format no longer opens");
    assert_eq!((head.size, head.seed, head.year), (160, 1, (w.tick / YEAR) as u32));
    let ships: Vec<_> = w.fleet.ships.iter().map(|(i, a)| (i, a.name.clone(), a.state, a.from, a.to, a.pos, a.high, a.trips, a.freight.iter().map(|f| (f.good, f.n)).collect::<Vec<_>>(), a.riders.clone())).collect();
    let trains: Vec<_> = w.rails.lines.iter().map(|(i, l)| (i, l.state, l.course.clone(), l.bed.clone(), l.laid.clone(), l.train.as_ref().map(|t| (t.at, t.speed, t.trips, t.freight.len(), t.riders.len())))).collect();
    let mut f = mundarium_sim::util::Fnv::default();
    f.bytes(format!("{:016x} {ships:?} {trains:?} {:?} {:?}", essence(&w), w.fleet.wrecks, w.states.iter().map(|(i, s)| (i, s.known)).collect::<Vec<_>>()).as_bytes());
    assert_eq!(format!("{:016x}", f.0), include_str!("data/format-4.txt").trim());
    // And it goes on: the ship and the train arrive and set out again, and the wreck is carried off.
    let (ship, trips) = (ships[0].0, ships[0].7);
    let (line, runs) = trains.iter().find_map(|t| Some((t.0, t.5?.2))).expect("the train is gone");
    assert!(w.fleet.ships[ship].to.some() && w.fleet.wrecks.len() == 1);
    run(&mut w, 4 * YEAR);
    assert!(w.fleet.wrecks.is_empty() && w.fleet.ships.get(ship).is_none_or(|a| a.trips > trips));
    assert!(w.rails.lines.get(line).is_none_or(|l| l.train.as_ref().is_none_or(|t| t.trips > runs)));
}

/// Saves hold the numbers of things, not their names. Whatever is new may only stand at the end of its list, or old worlds
/// would open with other things in them.
#[test]
fn stored_names_keep_their_numbers() {
    use mundarium_sim::{chronicle::*, culture::*, model::*};
    fn names<T: serde::de::DeserializeOwned + std::fmt::Debug>() -> String {
        let one = |n: u8| { let mut b = [0u8; 96]; b[0] = n; postcard::from_bytes::<T>(&b).ok() };
        (0..100).map_while(one).map(|v| { let s = format!("{v:?}"); s[..s.find([' ', '(']).unwrap_or(s.len())].to_string() }).collect::<Vec<_>>().join(" ")
    }
    let list = [
        ("fact", names::<Fact>(), "Arrival TownFounded TownMoved TownLost TownTaken TownSacked TownFreed StateFell Epoch DarkAge Crowned LeaderDied Split United War Peace Alliance AllianceBroken Battle Raid Revolt Coup PlagueBegan PlagueEnded Famine Exodus Disaster Memorial Genius PeopleGone Eruption Miracle Contact Idea Mauled Havoc RiverTurned ClimeBegan ClimeEnded DroughtBegan DroughtEnded FamineEnded First FirstChild FirstHarvest Grown Crowd Waned WonderBegun WonderDone WonderLost SeatMoved Seceded RailOpened TrainLost AirshipFlew AirshipLost AirRaid Newcomers"),
        ("cause", names::<Cause>(), "Border Raid Forest Hunger Conquest Betrayal Liberation Revenge Ore Discord Slain Alliance"),
        ("peril", names::<Peril>(), "Fire Flood Tsunami Storm Tornado Quake Volcano Meteor Plague Famine Bomb Atom Beam Gas Radiation Frost War Drought"),
        ("clime", names::<Clime>(), "Cold Warm Dry Wet"),
        ("fate", names::<Fate>(), "Age Hunger Illness Battle Wound Peril Beast Birth Sudden"),
        ("culture", names::<Culture>(), "Halmar Tazgar Yrven Skarn"),
        ("rule", names::<Rule>(), "Dynasty Horde Council Guild"),
        ("tech", names::<Tech>(), "Farming Herding Pottery Carpentry Healing Bronze Wheel Writing Sailing Masonry Iron Rotation Mills Law Medicine Powder Printing Banking Bastions Navigation Steam Factories Fertiliser Vaccines Railways Telegraph Electricity Airships"),
        ("biome", names::<Biome>(), "Deep Sea Lake River Beach Meadow Steppe Savanna Desert Forest Taiga Jungle Swamp Tundra Rock Snow Ash"),
        ("tree", names::<Tree>(), "None Oak Birch Pine Palm Jungle Acacia Cactus Willow Dead"),
        ("ore", names::<Ore>(), "None Copper Iron Coal Gold Star"),
        ("shape", names::<Shape>(), "Continent Twins Archipelago InnerSea Highlands"),
        ("job", names::<Job>(), "None Farmer Forager Hunter Fisher Herder Woodcutter Miner Builder Smith Artisan Trader Scholar Healer Soldier Leader"),
        ("act", names::<Act>(), "Stand Walk Run Carry Chop Dig Hammer Hoe Fish Talk Pray Fight Shoot Sail Fall Graze Lie"),
        ("good", names::<Good>(), "Food Wood Stone Ore Tools Wares"),
        ("plan", names::<Plan>(), "None Stroll Sleep Work Haul Fight Flee Party Join Trade Meet Pray Douse Swim Net Ride"),
        ("life", names::<Life>(), "Born Married Child Moved Founded Crowned Fought Slew Survived Widowed Genius Healed"),
        ("beast", names::<Beast>(), "Deer Bison Goat Boar Wolf Bear Sheep Cattle Horse"),
        ("kind", names::<Kind>(), "Hall House Granary Smithy Craft Market Barracks Shrine School Dock Mine Mill Tower Wall Gate Factory Monument Wonder Station"),
        ("pact", names::<Pact>(), "None Truce Trade Ally"),
        ("errand", names::<Errand>(), "Conquer Raid Defend Settle Move Refuge Home Scout"),
        ("sky", names::<Sky>(), "Rain Storm Snow Ash"),
        ("hazard", names::<Hazard>(), "Tornado Quake Volcano Meteor Bomb Blast Wave Beam Fallout Drought"),
    ];
    for (what, now, before) in list { assert!(now.starts_with(before), "{what}: {now}"); }
}
#[test]
fn damaged_and_foreign_files_are_refused() {
    let w = World::new(cfg(1, 128));
    let mut f = vec![];
    save::write(&w, &save::header_of(&w), &mut f).unwrap();
    assert!(matches!(save::read(&mut &b"PNG and so on"[..]), Err(save::SaveError::NotASave)));
    let mut broken = f.clone();
    let n = broken.len();
    broken[n - 100] ^= 0x55;
    assert!(matches!(save::read(&mut broken.as_slice()), Err(save::SaveError::Broken)));
    assert!(matches!(save::read(&mut &f[..n / 2]), Err(save::SaveError::Broken)));
    let mut newer = f.clone();
    newer[4..8].copy_from_slice(&(save::VERSION + 1).to_le_bytes());
    assert!(matches!(save::read(&mut newer.as_slice()), Err(save::SaveError::TooNew(_))));
    assert_eq!(save::read_header(&mut f.as_slice()).unwrap().size, 128);
}

fn land(w: &World) -> Vec2 { let t = w.towns.iter().next().unwrap().1; t.pos }
fn free_land(w: &World) -> Vec2 {
    (0..w.map.len()).map(|c| w.map.center(c)).filter(|p| p.x > 20.0 && p.y > 20.0 && p.x < w.map.w as f32 - 20.0 && p.y < w.map.h as f32 - 20.0)
        .find(|&p| w.map.disc(p, 7.0).iter().all(|x| !w.map.is_water(x.0) && w.map.owner[x.0] == 0) && w.towns.iter().all(|(_, t)| t.pos.distance(p) > 16.0)).expect("some free land")
}

#[test]
fn an_atom_bomb_scars_the_land_and_drives_people_away() {
    let mut w = World::new(cfg(5, 192));
    run(&mut w, 600 * 25);
    let p = land(&w);
    let before = w.people.iter().filter(|(_, q)| q.pos.distance(p) < 15.0).count();
    let h = w.map.ground(p);
    w.cast(Power::Atom, p, p, 1).unwrap();
    run(&mut w, 200);
    let after = w.people.iter().filter(|(_, q)| q.pos.distance(p) < 15.0).count();
    assert!(before >= 8 && after * 3 < before, "{before} -> {after}");
    assert!(w.map.ground(p) < h - 1.0, "a crater remains");
    assert!(w.map.rad[w.map.cell(p + vec2(6.0, 0.0))] > 60, "the ground is poisoned");
    assert!(w.states.iter().all(|(_, s)| s.horror > 0.8), "the world is shocked");
    run(&mut w, 600 * 4);
    assert!(w.map.rad[w.map.cell(p + vec2(6.0, 0.0))] > 20, "poison stays for years");
}
#[test]
fn rain_puts_out_fire_and_fire_spreads_without_it() {
    let burn = |rain: bool| {
        let mut w = World::new(cfg(9, 160));
        w.clouds.clear();
        // The densest wood on the map.
        let p = (0..w.map.len()).step_by(7).max_by_key(|&c| w.map.disc(w.map.center(c), 8.0).iter().filter(|x| w.map.tree[x.0] != 0).count()).map(|c| w.map.center(c)).unwrap();
        w.cast(Power::Fire, p, p, 2).unwrap();
        run(&mut w, 40);
        let start = w.map.fire.iter().filter(|&&f| f > 0).count();
        assert!(start > 5);
        if rain { w.cast(Power::Rain, p, p, 2).unwrap(); }
        run(&mut w, 260);
        (0..w.map.len()).filter(|&c| w.map.scorch[c] > 80).count()
    };
    let (dry, wet) = (burn(false), burn(true));
    assert!(dry as f32 > wet as f32 * 1.5, "burnt {dry} without rain, {wet} with it");
}
#[test]
fn flood_ruins_fields() {
    let mut w = World::new(WorldCfg { tribes: [4, 0, 0, 0], ..cfg(4, 192) });
    run(&mut w, 600 * 12);
    let (id, f) = w.fields.iter().map(|(i, f)| (i, f.pos)).next().expect("farmers have fields");
    let n = w.fields[id].cells.len();
    for _ in 0..30 { w.cast(Power::Flood, f, f, 1).unwrap(); }
    run(&mut w, 40);
    assert!(w.fields.get(id).is_none_or(|g| g.cells.len() < n), "water must take crops away");
}
#[test]
fn raising_the_sea_floor_makes_land_and_lowering_lets_the_sea_in() {
    let mut w = World::new(cfg(2, 160));
    let sea = (0..w.map.len()).map(|c| w.map.center(c)).find(|&p| p.x > 20.0 && p.y > 20.0 && p.x < 140.0 && p.y < 140.0 && w.map.disc(p, 6.0).iter().all(|x| w.map.water[x.0] == 0.0 && w.map.height[x.0] > -7.0)).expect("shallow sea");
    for _ in 0..70 { w.cast(Power::Raise, sea, sea, 1).unwrap(); }
    assert!(!w.map.is_water(w.map.cell(sea)));
    // The mountain has a foot of its own now, and the water has to find a way through that.
    for k in 0..360 { let q = sea + Vec2::new((k % 4) as f32 * 4.0, 0.0); w.cast(Power::Lower, q, q, 1).unwrap(); }
    assert!(w.map.is_water(w.map.cell(sea)), "a hole next to the sea fills with water");
}
#[test]
fn blessings_help_and_curses_harm() {
    let mut w = World::new(cfg(6, 160));
    run(&mut w, 600 * 8);
    // The largest town: a plague may well pass by somebody who lives alone.
    let (id, p) = w.towns.iter().max_by_key(|(_, t)| t.people.len()).map(|(i, t)| (i, t.pos)).unwrap();
    let folk = w.towns[id].people.clone();
    for &f in &folk { w.people[f].hp = 40.0; }
    w.cast(Power::Heal, p, p, 1).unwrap();
    assert!(folk.iter().filter(|&&f| w.people[f].hp == 100.0).count() * 2 > folk.len());
    assert!(w.towns[id].awe > 0.2);
    w.cast(Power::Plague, p, p, 1).unwrap();
    assert!(w.plague.is_some() && w.people.iter().any(|(_, p)| p.sick > 0));
    w.cast(Power::Discord, p, p, 1).unwrap();
    assert!(w.towns[id].unrest > 0.2);
    w.cast(Power::Reconcile, p, p, 1).unwrap();
    assert!(w.towns[id].unrest < 0.05);
}
#[test]
fn peoples_can_be_placed_only_where_they_can_live() {
    let mut w = World::new(cfg(8, 192));
    let p = free_land(&w);
    let n = w.people.len();
    w.cast(Power::Skarn, p, p, 0).unwrap();
    assert!(w.people.len() > n);
    assert_eq!(w.cast(Power::Halmar, p, p, 0), Err(Refusal::Crowded));
    let sea = (0..w.map.len()).find(|&c| w.map.depth(c) > 2.0).map(|c| w.map.center(c)).unwrap();
    assert_eq!(w.cast(Power::Halmar, sea, sea, 0), Err(Refusal::Water));
    assert_eq!(w.cast(Power::Heal, sea, sea, 0), Err(Refusal::Nobody));
}
#[test]
fn a_rebel_town_leaves_and_an_empty_state_disappears() {
    let mut w = World::new(cfg(12, 192));
    run(&mut w, 600 * 5);
    let s = w.states.iter().next().unwrap().0;
    let folk: Vec<_> = w.states[s].towns.iter().flat_map(|&t| w.towns[t].people.clone()).collect();
    for f in folk { w.kill(f, mundarium_sim::chronicle::Fate::Age); }
    run(&mut w, 600);
    assert!(!w.states.has(s));
    assert!(w.states.iter().all(|(_, x)| x.relations.iter().all(|r| r.with != s)));
}
#[test]
fn a_coup_that_costs_the_ruler_their_life_leaves_the_town_in_order() {
    let mut w = World::new(cfg(14, 192));
    run(&mut w, 600 * 9);
    // Capitals on the edge of revolt for years: rulers are overthrown, some of them killed.
    let caps: Vec<_> = w.states.iter().map(|(_, s)| s.capital).collect();
    let before = w.tally.revolts;
    for _ in 0..400 {
        for &c in &caps { if let Some(t) = w.towns.get_mut(c) { t.unrest = 1.2; t.mood = 0.0; } }
        run(&mut w, 30);
    }
    assert!(w.tally.revolts > before, "nobody was overthrown");
    for (id, t) in w.towns.iter() { for &p in &t.people { assert_eq!(w.people[p].town, id); } }
}
#[test]
fn every_power_runs_without_breaking_the_world() {
    let mut w = World::new(cfg(13, 192));
    run(&mut w, 600 * 10);
    for (i, p) in Power::ALL.into_iter().enumerate() {
        for size in 0..3 {
            let at = w.towns.iter().nth(i % w.towns.len().max(1)).map_or(vec2(90.0, 90.0), |t| t.1.pos);
            let _ = w.cast(p, at, at + vec2(12.0, 3.0), size);
            run(&mut w, 25);
            // The very edge of the map must be safe as well.
            let _ = w.cast(p, vec2(0.2, 0.2), vec2(5.0, 5.0), size);
            run(&mut w, 5);
        }
    }
    run(&mut w, 1500);
    for (_, p) in w.people.iter() { assert!(p.pos.is_finite() && w.map.inside(p.pos)); }
    for c in 0..w.map.len() { assert!(w.map.height[c].is_finite() && w.map.flood[c] >= 0.0 && w.map.lava[c] >= 0.0 && w.map.gas[c] >= 0.0); }
}

/// The same hard times are borne under a ruler of one's own people, but not under a stranger who came over the wall.
#[test]
fn hard_times_under_strangers_end_in_a_rising() {
    let risen = |seed: u64, conquest: bool| {
        let mut w = World::new(cfg(seed, 256));
        run(&mut w, 600 * 110);
        let towns: Vec<_> = w.towns.iter().filter(|(i, t)| t.people.len() > 30 && w.states.get(t.state).is_some_and(|s| s.capital != *i && s.culture == t.culture)).map(|(i, t)| (i, t.culture, t.pos, t.state)).collect();
        if towns.len() < 4 { return None; }
        if conquest {
            for &(id, culture, pos, _) in &towns {
                let near = w.states.iter().filter(|(_, s)| s.culture != culture).filter_map(|(i, s)| w.towns.get(s.capital).map(|c| (i, c.pos.distance(pos)))).min_by(|a, b| a.1.total_cmp(&b.1));
                w.hand_over(id, near.expect("nobody else in the world").0);
                w.towns[id].unrest = 0.55;
            }
        }
        let under: Vec<_> = towns.iter().map(|t| (t.0, w.towns[t.0].state)).collect();
        for _ in 0..6 * 60 {
            for t in &towns { if let Some(t) = w.towns.get_mut(t.0) { t.dread = 1.0; t.stock[0] = t.stock[0].min(40.0); } }
            run(&mut w, 10);
        }
        Some((under.iter().filter(|(t, s)| w.towns.get(*t).is_some_and(|t| t.state != *s)).count(), towns.len()))
    };
    // Four worlds with at least four towns to take, because half a dozen towns more or less decide nothing.
    let mut seen: Vec<((usize, usize), (usize, usize))> = vec![];
    for seeds in [[20, 21, 22, 23], [16, 17, 18, 19], [24, 25, 26, 27]] {
        if seen.len() >= 4 { break; }
        seen.extend(std::thread::scope(|all| { let each = seeds.map(|seed| all.spawn(move || Some((risen(seed, false)?, risen(seed, true)?)))); each.map(|h| h.join().unwrap()) }).into_iter().flatten());
    }
    assert!(seen.len() >= 4, "only {} worlds have towns to take", seen.len());
    for ((own, _), (strange, all)) in &seen { println!("of {all} towns {strange} left a strange ruler and {own} one of their own"); }
    let (own, strange, all) = seen.iter().fold((0, 0, 0), |a, ((o, _), (s, n))| (a.0 + o, a.1 + s, a.2 + n));
    assert!(strange >= all / 2 && own * 2 <= strange, "of {all} towns {strange} left a strange ruler and {own} one of their own");
}

/// On the map of realms every state has a colour that differs from the others, not only a number of its own.
#[test]
fn colours_of_states_differ() {
    use mundarium_sim::{culture::Culture, state::apart};
    for seed in [5, 6, 7] {
        let mut w = World::new(cfg(seed, 256));
        let leader = w.people.iter().next().unwrap().0;
        while w.states.len() < 14 { w.new_state(Culture::Halmar, leader); }
        let hues: Vec<usize> = w.states.iter().map(|(_, s)| s.hue as usize).collect();
        for i in 0..hues.len() { for j in 0..i { assert!(apart(hues[i], hues[j]) > 95.0, "seed {seed}: colours {} and {} look alike", hues[i], hues[j]); } }
    }
}
