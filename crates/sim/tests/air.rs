//! Airships: they are built and fly between towns, keep clear of the land, burn when they are struck, and take part in wars.
use glam::Vec2;
use mundarium_sim::{air::*, chronicle::*, culture::*, map::*, model::*, power::*, save, util::Id, view::*, world::*};

fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
/// A world with several states whose towns have grown, and that know everything there is to know.
fn grown(seed: u64) -> World {
    let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 256, ..Default::default() }, disasters: 0, ..Default::default() });
    run(&mut w, YEAR * 80);
    for s in w.states.iter().map(|s| s.0).collect::<Vec<_>>() { w.states[s].known = Known((1 << TECHS.len()) - 1); }
    w
}
/// Builds a ship in the greatest town that has somewhere to go.
fn built(w: &mut World) -> Id {
    let mut towns: Vec<(usize, Id)> = w.towns.iter().filter(|(_, t)| !t.moving && w.states.has(t.state)).map(|(i, t)| (t.people.len(), i)).collect();
    towns.sort_unstable_by(|a, b| b.cmp(a));
    for (_, town) in towns {
        let (state, pos) = (w.towns[town].state, w.towns[town].pos);
        if w.towns.iter().any(|(i, t)| i != town && t.state == state && t.people.len() >= 20 && (30.0..200.0).contains(&t.pos.distance(pos))) && let Some(id) = w.build_airship(town) { return id; }
    }
    panic!("nobody had room for an airship, or anywhere to go");
}
/// Ground or water below a ship.
fn land(w: &World, p: Vec2) -> f32 { w.map.surface(w.map.cell(p)) }
/// Runs until the ship is well on its way.
fn aloft(w: &mut World, id: Id) {
    for _ in 0..YEAR * 8 {
        run(w, 1);
        let a = w.fleet.ships.get(id).expect("the ship is lost before it flew");
        if a.to.some() && a.speed > 0.2 && a.high - land(w, a.pos) > 5.0 { return; }
    }
    panic!("it never set out");
}
fn last(w: &World, is: impl Fn(&Fact) -> bool) -> Option<&Entry> { w.chronicle.entries.iter().rev().find(|e| is(&e.fact)) }
/// Whoever is on board of nothing any more must not be left in the air.
fn nobody_is_lost(w: &World) {
    for (i, p) in w.people.iter() {
        if p.plan != Plan::Ride || !p.inside { continue; }
        let aboard = w.fleet.ships.iter().any(|(_, a)| a.riders.contains(&i)) || w.rails.lines.iter().any(|(_, l)| l.train.as_ref().is_some_and(|t| t.riders.iter().any(|r| r.who == i)));
        assert!(aboard, "{} rides on nothing", p.name());
    }
}

#[test]
fn an_airship_is_built_and_flies_from_town_to_town() {
    let (mut trips, mut settled, mut traded, mut over, mut brushed) = (0, 0, 0, 0, 0);
    for seed in [3u64, 8] {
        let mut w = grown(seed);
        let id = built(&mut w);
        let before = w.tally.trades;
        let mut was: Option<(Vec2, f32, Vec2, Id)> = None;
        for t in 0..YEAR * 14 {
            run(&mut w, 1);
            let Some(a) = w.fleet.ships.get(id) else { break };
            if a.down.is_some() { break; }
            let deep = land(&w, a.pos);
            if let Some((p, high, dir, to)) = was {
                assert!(p.distance(a.pos) < 0.31, "it leapt by {} cells in tick {t}", p.distance(a.pos));
                assert!((a.high - high).abs() < 0.21, "it rose by {} in tick {t}", a.high - high);
                assert!(dir.angle_to(a.dir).abs() < 0.03, "it turned by {} in tick {t}", dir.angle_to(a.dir));
                if to.some() && a.to.none() {
                    // It has arrived. Nothing stands below its hull, and it hangs over dry land.
                    let lies = w.map.cell(a.pos);
                    assert!(!w.map.is_water(lies) && w.map.occ[lies] == 0, "seed {seed} tick {t}: it is moored over a house or over water: depth {} occ {:?} at {:?}", w.map.depth(lies), w.buildings.at(w.map.occ[lies] as usize).map(|b| (b.kind, b.done, b.ruin, b.pos)), a.pos);
                    assert!(w.towns[a.from].pos.distance(a.pos) < w.towns[a.from].radius.max(4.0) * 1.7 + 1.0, "it is moored outside the town");
                }
            }
            // Its gondola never touches the land, whatever lies on the way, and on the way it brushes no roof.
            assert!(a.high - deep > KEEL + 0.1, "it is only {} above the land in tick {t}", a.high - deep);
            if a.to.some() && a.speed > 0.05 {
                for x in -3..=3i32 {
                    let c = w.map.cell(a.pos + a.dir * x as f32);
                    let Some(b) = w.buildings.at(w.map.occ[c] as usize).filter(|_| w.map.occ[c] != 0) else { continue };
                    let gap = a.high - w.map.surface(c) - roof(b.kind) - if x.abs() < 2 { KEEL } else { 1.0 };
                    if gap < 0.0 { brushed += 1; println!("tick {t}: {gap:.2} above a {:?}, speed {:.2}", b.kind, a.speed); }
                    over += 1;
                }
            }
            was = Some((a.pos, a.high, a.dir, a.to));
            if t % 200 == 0 { nobody_is_lost(&w); }
        }
        trips += w.fleet.ships.get(id).map_or(0, |a| a.trips);
        settled += w.fleet.settled;
        traded += w.tally.trades - before;
        assert!(last(&w, |f| matches!(f, Fact::AirshipFlew { .. })).is_some(), "nobody wrote about the first flight");
    }
    assert!(trips >= 8 && settled > 0 && traded > 0, "{trips} journeys, {settled} settlers, {traded} loads");
    assert!(over > 50 && brushed == 0, "it brushed {brushed} of {over} roofs on its way");
}
/// Something is built where a ship was to moor while it is on its way. It looks for another place.
#[test]
fn it_does_not_moor_on_a_new_wall() {
    let mut w = grown(3);
    let id = built(&mut w);
    aloft(&mut w, id);
    let (to, p) = (w.fleet.ships[id].to, w.fleet.ships[id].berth);
    let (state, culture) = (w.towns[to].state, w.states[w.towns[to].state].culture);
    w.add_building(Kind::Tower, to, p, 0.0, culture, 2, 1.0);
    for _ in 0..YEAR * 3 { run(&mut w, 1); let a = &w.fleet.ships[id]; if a.to.none() || a.to != to { break; } }
    let a = &w.fleet.ships[id];
    assert!(w.states.has(state) && a.to.none() && a.from == to, "it never arrived");
    assert!(a.pos.distance(p) > 1.0 && w.map.occ[w.map.cell(a.pos)] == 0, "it hangs over the new tower");
}
/// Trestles stand on firm ground. Where a town has none, no ship is begun, however much people would like one.
#[test]
fn it_is_built_on_dry_and_open_ground() {
    let (mut begun, mut towns) = (0, 0);
    for seed in [3u64, 8] {
        let mut w = grown(seed);
        for town in w.towns.iter().filter(|(_, t)| w.states.has(t.state)).map(|x| x.0).collect::<Vec<_>>() {
            towns += 1;
            let Some(id) = w.build_airship(town) else { continue };
            begun += 1;
            let a = &w.fleet.ships[id];
            for x in -4..=4i32 { for z in -1..=1i32 {
                let c = w.map.cell(a.pos + a.dir * x as f32 + a.dir.perp() * z as f32);
                assert!(w.map.depth(c) < 0.05 && w.map.occ[c] == 0 && w.map.rail[c] == 0, "seed {seed}: water, a house or rails under a new airship");
            } }
        }
    }
    println!("{begun} ships in {towns} towns");
    assert!(begun * 3 > towns, "only {begun} of {towns} towns have room for one");
}
/// Lightning sets it on fire. It sinks and is lost, and those who were aboard are either dead or stand on the ground.
#[test]
fn lightning_brings_it_down() {
    let mut w = grown(3);
    let id = built(&mut w);
    aloft(&mut w, id);
    let p = w.fleet.ships[id].pos;
    w.cast(Power::Lightning, p, p, 1).unwrap();
    assert!(w.fleet.ships[id].down.is_some(), "it does not burn");
    let (mut high, mut ticks) = (w.fleet.ships[id].high, 0);
    while let Some(a) = w.fleet.ships.get(id) {
        assert!(a.high <= high + 1e-4, "a burning ship rises");
        high = a.high;
        ticks += 1;
        assert!(ticks < YEAR, "it burns for ever");
        run(&mut w, 1);
    }
    assert!(ticks > 25, "it fell like a stone, in {ticks} ticks");
    let e = last(&w, |f| matches!(f, Fact::AirshipLost { .. })).expect("nobody wrote about it");
    assert!(matches!(e.fact, Fact::AirshipLost { peril: Peril::Storm, .. }) && e.pos.distance(p) < 40.0, "{e:?}");
    assert_eq!((w.fleet.ships.has(id), w.fleet.lost), (false, 1));
    nobody_is_lost(&w);
}
/// Nobody's house stays whole beside a burning airship.
#[test]
fn it_falls_among_houses_and_hurts_them() {
    let mut w = grown(3);
    let id = built(&mut w);
    aloft(&mut w, id);
    // The house with most others around it.
    let near = |w: &World, p: Vec2| w.buildings.iter().filter(|(_, b)| b.ready() && b.ruin == 0 && b.pos.distance(p) < 3.4).map(|(i, b)| (i, b.hp)).collect::<Vec<_>>();
    let p = w.buildings.iter().map(|(_, b)| b.pos).max_by_key(|&p| near(&w, p).len()).unwrap();
    let before = near(&w, p);
    let high = w.map.surface(w.map.cell(p)) + 1.0;
    let a = &mut w.fleet.ships[id];
    (a.pos, a.high, a.speed, a.down) = (p, high, 0.0, Some(Peril::Storm));
    while w.fleet.ships.has(id) { run(&mut w, 1); }
    let hurt = before.iter().filter(|(i, hp)| w.buildings.get(*i).is_none_or(|b| b.ruin > 0 || b.hp < hp - 0.10)).count();
    println!("{hurt} of {} houses", before.len());
    assert!(before.len() >= 3 && hurt * 3 >= before.len() * 2, "{hurt} of {} houses around it are hurt", before.len());
}
/// What is left of it lies where it fell until it has been carried off, or until water or a new house takes its place.
#[test]
fn its_wreck_is_carried_off() {
    let mut w = grown(3);
    let id = built(&mut w);
    run(&mut w, FILL / 2);
    let p = w.fleet.ships[id].pos;
    w.cast(Power::Lightning, p, p, 1).unwrap();
    for _ in 0..YEAR { if w.fleet.ships.has(id) { run(&mut w, 1); } }
    let [x] = &w.fleet.wrecks[..] else { panic!("{} wrecks are left of one ship", w.fleet.wrecks.len()) };
    let (at, dir, fell) = (x.pos, x.dir, x.since);
    assert!(at.distance(p) < 6.0, "it hung at {p} and lies at {at}");
    let left = |w: &mut World| { let mut f = Frame::default(); w.frame(Focus::None, 0, &mut f); f.wrecks.iter().find(|x| x.pos.distance(at) < 0.1).map(|x| x.left) };
    let mut was = 1.0;
    while let Some(now) = left(&mut w) {
        assert!(now <= was, "it grows again");
        assert!(w.tick - fell <= REMAINS + 20, "it lies there for ever");
        was = now;
        run(&mut w, 20);
    }
    let taken = (-3..=3).any(|k| { let c = w.map.cell(at + dir * (k as f32 * 1.1)); w.map.is_water(c) || w.map.rail[c] != 0 || w.buildings.id_at(w.map.occ[c] as usize).is_some_and(|b| w.buildings[b].since > fell) });
    assert!(w.tick - fell >= REMAINS || taken, "it is gone after {} ticks, and nothing is in its place", w.tick - fell);

    // In the sea there is none. One below a house that was built later has been carried off. One that fell on a house stays.
    let sea = (0..w.map.w * w.map.h).find(|&c| w.map.is_water(c)).unwrap();
    let dry = |p: Vec2| w.map.disc(p, 5.0).iter().all(|&(c, _)| !w.map.is_water(c) && w.map.rail[c] == 0);
    let (house, built) = w.buildings.iter().filter(|(_, b)| dry(b.pos) && w.map.occ[w.map.cell(b.pos)] != 0).map(|(_, b)| (b.pos, b.since)).max_by_key(|b| b.1).unwrap();
    let wreck = |pos: Vec2, since: u64| Wreck { pos, dir: Vec2::X, hue: 0, since };
    let now = w.tick;
    w.fleet.wrecks = vec![wreck(w.map.center(sea), now), wreck(house, built - 1), wreck(house, now)];
    run(&mut w, 21);
    assert_eq!(w.fleet.wrecks.iter().map(|x| (x.pos, x.since)).collect::<Vec<_>>(), [(house, now)]);
}
/// A fire in the town below a moored ship is enough, even before it has flown.
#[test]
fn a_fire_below_it_is_enough() {
    let mut w = grown(3);
    let id = built(&mut w);
    run(&mut w, FILL - 320);
    let mut ticks = 0;
    while w.fleet.ships.get(id).is_some_and(|a| a.down.is_none()) {
        let a = &w.fleet.ships[id];
        assert!(a.to.none(), "it left before it burnt");
        for (c, _) in w.map.disc(a.pos, 1.6) { w.map.fire[c] = 200; }
        run(&mut w, 1);
        ticks += 1;
        assert!(ticks < 310, "it hangs above the flames as if they were nothing");
    }
}
/// In a war it drops its bombs on a town of the enemy, and goes home.
#[test]
fn it_bombs_a_town_of_the_enemy() {
    for seed in [3u64, 8, 5] {
        let mut w = grown(seed);
        let id = built(&mut w);
        let state = w.fleet.ships[id].state;
        let home = w.fleet.ships[id].pos;
        let Some(foe) = w.towns.iter().filter(|(_, t)| t.state != state && w.states.has(t.state) && t.people.len() > 30).min_by(|a, b| a.1.pos.distance(home).total_cmp(&b.1.pos.distance(home))).map(|(_, t)| t.state) else { continue };
        // Guns on the ground may bring it down before it has dropped anything. Here nobody else has any.
        for s in w.states.iter().map(|s| s.0).filter(|&s| s != state).collect::<Vec<_>>() { w.states[s].known.drop(Tech::Powder); }
        // Other states have ships of their own by now, and wars.
        let name = w.fleet.ships[id].name.clone();
        let (mut shells, mut raided) = (0, false);
        for t in 0..YEAR * 25 {
            if t % 60 == 0 && w.states.has(foe) && w.states.has(state) && !w.at_war(state, foe) { w.declare(state, foe, Cause::Border); }
            // Neither of them grows tired of it here.
            for s in [state, foe] { if let Some(s) = w.states.get_mut(s) { s.weariness = 0.0; } }
            let before = w.fleet.raids;
            w.tick();
            raided |= w.fleet.raids > before && last(&w, |f| matches!(f, Fact::AirRaid { name: n, .. } if *n == name)).is_some();
            let up = w.fleet.ships.get(id).is_some_and(|a| a.bombs > 0 || a.drop.is_some() || a.toll != (0, 0));
            if let Some(a) = w.fleet.ships.get(id) { shells += w.fx.iter().filter(|x| matches!(x, Fx::Shell(from, _, high) if from.distance(a.pos) < 1.0 && (high - a.high).abs() < 0.1)).count(); }
            assert!(shells == 0 || up || raided || w.fleet.ships.get(id).is_none_or(|a| a.down.is_some()), "bombs fall and nobody has any");
            w.fx.clear();
            if raided || !w.fleet.ships.has(id) { break; }
        }
        if !raided { continue; }
        assert!(shells > 0 && shells <= BOMBS as usize, "{shells} bombs from a ship that carries {BOMBS}");
        let e = last(&w, |f| matches!(f, Fact::AirRaid { name: n, .. } if *n == name)).expect("nobody wrote about the raid");
        let Fact::AirRaid { town, .. } = &e.fact else { unreachable!() };
        assert!(w.towns.iter().any(|(_, t)| &t.name == town && t.state != state), "it bombed {town}");
        if let Some(a) = w.fleet.ships.get(id).filter(|a| a.down.is_none()) { assert!(a.bombs == 0 && a.to.some() && w.towns[a.to].state == state, "it does not go home"); }
        return;
    }
    panic!("no ship ever bombed anybody");
}
/// A world that is saved while a ship is in the air goes on in exactly the same way.
#[test]
fn a_save_keeps_it_in_the_air() {
    let mut w = grown(8);
    let id = built(&mut w);
    aloft(&mut w, id);
    let mut raw = vec![];
    save::write(&w, &save::header_of(&w), &mut raw).unwrap();
    let (_, mut v) = save::read(&mut &raw[..]).unwrap();
    assert_eq!(w.digest(), v.digest());
    for i in 0..6 { run(&mut w, 150); run(&mut v, 150); assert_eq!(w.digest(), v.digest(), "after {} ticks", (i + 1) * 150); }
    assert_eq!(w.fleet.ships.get(id).map(|a| (a.pos, a.name.clone())), v.fleet.ships.get(id).map(|a| (a.pos, a.name.clone())));
}
