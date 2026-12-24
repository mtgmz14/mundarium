//! Rivers belong to the land: they run downhill, they lead somewhere, and they look for another way when their bed is gone.
use glam::Vec2;
use mundarium_sim::{chronicle::Fact, map::*, model::YEAR, power::Power, util::Rng, world::*};

fn world(seed: u64, size: u16, tribes: [u8; 4]) -> World { World::new(WorldCfg { map: MapCfg { seed, size, ..Default::default() }, tribes, disasters: 0, newcomers: false, ..Default::default() }) }
fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
fn whole(w: &World) -> bool { (0..w.map.rivers.len()).all(|r| w.river_breaks(r).is_none()) }
/// Running water beside dry ground that lies lower than any water around: it would have to run down there.
fn hanging(w: &World) -> f32 {
    let m = &w.map;
    (0..m.len()).filter(|&c| m.water[c] > NO_WATER && m.flow[c] != [0, 0]).filter_map(|c| {
        let low = m.disc(m.center(c), 3.0).iter().map(|q| m.water[q.0]).filter(|w| *w > NO_WATER).fold(m.water[c], f32::min);
        m.neighbors4(c).filter(|&n| m.water[n] <= NO_WATER).map(|n| low - m.height[n]).max_by(f32::total_cmp)
    }).fold(0.0, f32::max)
}
/// Cells with running water far from the course of any river.
fn stray(w: &World) -> usize {
    let m = &w.map;
    (0..m.len()).filter(|&c| m.water[c] > NO_WATER && m.flow[c] != [0, 0]).filter(|&c| !m.rivers.iter().any(|v| v.path.iter().any(|&q| m.center(q as usize).distance(m.center(c)) < 5.5))).count()
}
/// The longest river and a place in the middle of its course.
fn midstream(w: &World) -> Option<(usize, usize, Vec2)> {
    let r = (0..w.map.rivers.len()).max_by_key(|&r| w.map.rivers[r].path.len())?;
    let p = &w.map.rivers[r].path;
    if p.len() < 40 { return None; }
    let i = p.len() / 2;
    Some((r, i, w.map.center(p[i] as usize)))
}

#[test]
fn a_new_world_has_sound_rivers() {
    let mut rivers = 0;
    for seed in 1..=24 {
        let mut w = world(seed, 256, [0; 4]);
        rivers += w.map.rivers.len();
        for r in 0..w.map.rivers.len() { assert_eq!(w.river_breaks(r), None, "river {r} of seed {seed} breaks at once"); }
        assert!(hanging(&w) < 0.35, "in seed {seed} water stands {} above dry ground", hanging(&w));
        // And nobody has to look after them.
        let before = (w.map.water.clone(), w.map.height.clone());
        run(&mut w, 100);
        assert!(before == (w.map.water.clone(), w.map.height.clone()), "the rivers of seed {seed} change on their own");
    }
    assert!(rivers > 200, "only {rivers} rivers in 24 worlds");
}

#[test]
fn a_river_finds_its_way_after_a_crater_and_a_ridge() {
    let mut seen = 0;
    for seed in 1..=8 {
        for power in [Power::Meteor, Power::Atom, Power::Raise, Power::Lower] {
            let mut w = world(seed, 256, [0; 4]);
            let Some((r, i, p)) = midstream(&w) else { continue };
            seen += 1;
            let spring = w.map.rivers[r].path[0];
            let upper = w.map.rivers[r].path[i / 2];
            if matches!(power, Power::Raise | Power::Lower) { for _ in 0..24 { w.cast(power, p, p, 1).unwrap(); run(&mut w, 1); } } else { w.cast(power, p, p, 1).unwrap(); }
            run(&mut w, 1500);
            assert!(whole(&w), "{power:?} in seed {seed} leaves a river that leads nowhere");
            assert!(hanging(&w) < 0.35, "{power:?} in seed {seed} leaves water {} above dry ground", hanging(&w));
            assert_eq!(stray(&w), 0, "{power:?} in seed {seed} leaves puddles of a river on the slopes");
            if !matches!(power, Power::Atom) { assert!(w.map.rivers.iter().any(|v| v.path[0] == spring) && w.map.water[upper as usize] > NO_WATER, "{power:?} in seed {seed} dries up what lies above"); }
        }
    }
    assert!(seen > 24);
}

#[test]
fn a_dammed_river_makes_a_lake_that_rises_slowly() {
    let mut w = world(5, 256, [0; 4]);
    let (r, i, p) = midstream(&w).unwrap();
    let path = w.map.rivers[r].path.clone();
    let level = w.map.water[path[i - 12] as usize];
    // A ridge across the valley.
    let (a, b) = (w.map.center(path[i - 3] as usize), w.map.center(path[i + 3] as usize));
    let side = (b - a).perp().normalize_or_zero();
    for k in 0..200 { let q = p + side * ((k % 25) as f32 - 12.0); let _ = w.cast(Power::Raise, q, q, 0); if k % 25 == 24 { run(&mut w, 1); } }
    let lake = |w: &World| (0..w.map.len()).filter(|&c| w.map.flow[c] == [0, 0] && w.map.water[c] > 0.0 && w.map.center(c).distance(p) < 40.0).count();
    let before = lake(&w);
    let (mut most, mut jump, mut last) = (before, 0.0f32, level);
    for _ in 0..400 {
        run(&mut w, 8);
        most = most.max(lake(&w));
        let now = w.map.water[path[i - 12] as usize];
        jump = jump.max(now - last);
        last = now;
    }
    assert!(whole(&w));
    assert!(most > before + 12, "no lake behind the dam: {before} cells before, {most} after");
    assert!(jump < 0.45, "the water rises by {jump} at once");
}

#[test]
fn rivers_survive_whatever_befalls_the_land() {
    let many: u64 = std::env::var("MANY").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    for seed in 101..101 + many {
        let mut w = world(seed, 256, [0; 4]);
        let mut rng = Rng::new(seed * 77);
        for k in 0..14 {
            // Near water it hurts most.
            let r = rng.below(w.map.rivers.len().max(1));
            let clamp = |p: Vec2| p.clamp(Vec2::splat(4.0), Vec2::splat(252.0));
            let p = clamp(w.map.rivers.get(r).map_or(Vec2::splat(128.0), |v| w.map.center(v.path[rng.below(v.path.len())] as usize)) + Vec2::new(rng.range(-3.0, 3.0), rng.range(-3.0, 3.0)));
            let to = p + Vec2::new(rng.range(-30.0, 30.0), rng.range(-30.0, 30.0));
            let power = [Power::Meteor, Power::Atom, Power::Bomb, Power::Raise, Power::Lower, Power::Quake, Power::Volcano, Power::Smooth, Power::Spring][k % 9];
            if matches!(power, Power::Raise | Power::Lower | Power::Smooth) { for i in 0..40 { let q = clamp(p.lerp(to, i as f32 / 40.0)); let _ = w.cast(power, q, q, 1 + (k / 9) as u8); run(&mut w, 1); } } else { let _ = w.cast(power, p, to, 1); }
            run(&mut w, if power == Power::Volcano { 1200 } else { 260 });
        }
        // The last lake may still be rising.
        for _ in 0..200 { if whole(&w) { break; } run(&mut w, 16); }
        assert!(whole(&w), "a river of seed {seed} leads nowhere");
        assert_eq!(stray(&w), 0);
        assert!(hanging(&w) < 1.6, "in seed {seed} water stands {} above dry ground", hanging(&w));
    }
}

#[test]
fn people_notice_when_their_river_leaves() {
    let mut told = 0;
    for seed in [3, 5, 8] {
        let mut w = world(seed, 192, [2, 2, 2, 2]);
        run(&mut w, YEAR * 6);
        // The river nearest to a town, broken by a meteor some way off.
        let near = w.towns.iter().flat_map(|(_, t)| w.map.rivers.iter().flat_map(move |v| v.path.iter().skip(8)).map(move |&c| (c, t.pos))).map(|(c, t)| (w.map.center(c as usize), t)).filter(|(c, t)| c.distance(*t) > 14.0).min_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1)));
        let Some((p, t)) = near else { continue };
        if p.distance(t) > 40.0 { continue; }
        w.cast(Power::Meteor, p, p, 1).unwrap();
        run(&mut w, 400);
        told += w.chronicle.entries.iter().any(|e| matches!(e.fact, Fact::RiverTurned { .. })) as u32;
    }
    assert!(told > 0, "nobody speaks of it");
}
