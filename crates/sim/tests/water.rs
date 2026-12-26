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
    let (mut seen, mut lakes) = (0, vec![]);
    for seed in 1..=9 {
        let mut w = world(seed, 256, [0; 4]);
        let Some((r, i, p)) = midstream(&w) else { continue };
        let path = w.map.rivers[r].path.clone();
        let level = w.map.water[path[i - 12] as usize];
        // Where a river is dammed close to the sea there is no telling its lake from others.
        if level < 1.5 { continue; }
        seen += 1;
        // A ridge across the valley.
        let (a, b) = (w.map.center(path[i - 3] as usize), w.map.center(path[i + 3] as usize));
        let side = (b - a).perp().normalize_or_zero();
        for k in 0..200 { let q = p + side * ((k % 25) as f32 - 12.0); let _ = w.cast(Power::Raise, q, q, 0); if k % 25 == 24 { run(&mut w, 1); } }
        // Still water about as high as the river was.
        let lake = |w: &World| (0..w.map.len()).filter(|&c| w.map.flow[c] == [0, 0] && w.map.water[c] > level - 1.0 && w.map.center(c).distance(p) < 40.0).count();
        let before = lake(&w);
        let (mut most, mut jump, mut last) = (before, 0.0f32, level);
        for _ in 0..400 {
            run(&mut w, 8);
            most = most.max(lake(&w));
            let now = w.map.water[path[i - 12] as usize];
            jump = jump.max(now - last);
            last = now;
        }
        assert!(whole(&w), "seed {seed}: a river leads nowhere");
        assert!(jump < 0.45, "seed {seed}: the water rises by {jump} at once");
        lakes.push(most - before);
    }
    println!("cells of lakes behind {seen} dams: {lakes:?}");
    assert!(seen >= 4 && lakes.iter().filter(|&&n| n >= 8).count() * 2 >= seen && lakes.iter().any(|&n| n > 40), "lakes behind {seen} dams: {lakes:?}");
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

/// The largest lake of a world: its level and its cells.
fn great_lake(w: &World) -> Option<(f32, Vec<usize>)> {
    let still = |c: usize| w.map.flow[c] == [0, 0] && w.map.water[c] > 0.02;
    let mut seen = vec![false; w.map.len()];
    let mut best: Vec<usize> = vec![];
    for c in 0..w.map.len() {
        if seen[c] || !still(c) { continue; }
        let mut cells = vec![c];
        seen[c] = true;
        let mut k = 0;
        while k < cells.len() { for q in w.map.neighbors4(cells[k]) { if !seen[q] && still(q) && w.map.water[q] == w.map.water[c] { seen[q] = true; cells.push(q); } } k += 1; }
        if cells.len() > best.len() { best = cells; }
    }
    (best.len() > 60).then(|| (w.map.water[best[0]], best))
}
/// Sinks the ground of these cells to a height, like an earthquake or a spade.
fn sink(w: &mut World, cells: &[usize], h: f32) { for &c in cells { if w.map.height[c] > h { w.set_height(c, h); } } w.resettle_water(cells); }

/// A piece of shore that sinks becomes part of the lake. The rest of the lake stays where it is.
#[test]
fn a_lake_fills_its_sunken_shore() {
    let mut seen = 0;
    for seed in 1..=30 {
        let mut w = world(seed, 256, [0; 4]);
        let Some((level, lake)) = great_lake(&w) else { continue };
        let dry = |w: &World, c: usize| w.map.water[c] <= NO_WATER;
        // A dry place by the lake with nothing but higher ground around it.
        let near = |w: &World, c: usize, r: f32| w.map.disc(w.map.center(c), r);
        let shore = lake.iter().flat_map(|&c| w.map.neighbors4(c)).find(|&c| dry(&w, c) && near(&w, c, 5.0).iter().all(|&(q, _)| w.map.inside(w.map.center(q)) && if dry(&w, q) { w.map.height[q] > level } else { w.map.water[q] == level }));
        let Some(shore) = shore else { continue };
        seen += 1;
        let hole: Vec<usize> = near(&w, shore, 2.3).iter().map(|x| x.0).filter(|&c| dry(&w, c)).collect();
        sink(&mut w, &hole, level - 1.0);
        let now = w.map.water[lake[0]];
        let less = hole.len() as f32 / (lake.len() + hole.len()) as f32;
        assert!((level - less - 0.03..=level).contains(&now), "seed {seed}: the lake falls from {level} to {now} because of {} cells beside {}", hole.len(), lake.len());
        assert!(hole.iter().all(|&c| w.map.water[c] == now), "seed {seed}: the hole stays dry");
        run(&mut w, 700);
        let left = lake.iter().filter(|&&c| w.map.depth(c) > 0.0 && w.map.water[c] > NO_WATER).count();
        assert!(left * 20 >= lake.len() * 19, "seed {seed}: {left} of {} cells of the lake are left", lake.len());
        assert!(whole(&w));
    }
    assert!(seen >= 8, "only {seen} lakes");
}

/// Through a channel to lower ground a lake runs out as far as the channel is deep, and no further.
#[test]
fn a_lake_runs_out_down_to_the_pass() {
    let mut seen = 0;
    for seed in 1..=70 {
        let mut w = world(seed, 256, [0; 4]);
        let Some((level, lake)) = great_lake(&w) else { continue };
        let deep = |w: &World, h: f32| lake.iter().filter(|&&c| w.map.height[c] < h).count();
        if level < 0.9 || deep(&w, level - 0.9) < 20 { continue; }
        // The shortest way to the sea over dry land without a river beside it.
        let clean = |c: usize| w.map.water[c] <= NO_WATER && w.map.neighbors8(c).all(|q| w.map.flow[q] == [0, 0]);
        let mut before = vec![usize::MAX; w.map.len()];
        for &c in &lake { before[c] = c; }
        let mut open: std::collections::VecDeque<usize> = lake.iter().copied().collect();
        let mut end = None;
        while let Some(c) = open.pop_front() {
            if w.map.water[c] == 0.0 { end = Some(c); break; }
            for q in w.map.neighbors4(c) { if before[q] == usize::MAX && (clean(q) || w.map.water[q] == 0.0) { before[q] = c; open.push_back(q); } }
        }
        let Some(mut c) = end else { continue };
        let mut channel = vec![];
        while before[c] != c { c = before[c]; if w.map.water[c] <= NO_WATER { channel.push(c); } }
        seen += 1;
        sink(&mut w, &channel, level - 0.6);
        let now = lake.iter().map(|&c| w.map.water[c]).fold(NO_WATER, f32::max);
        assert!((level - 0.7..level - 0.3).contains(&now), "seed {seed}: the channel is 0.6 deep and the lake falls from {level} to {now}");
        assert!(channel.iter().any(|&c| w.map.flood[c] > 0.05), "seed {seed}: nothing runs through the channel");
        run(&mut w, 900);
        let left = lake.iter().filter(|&&c| w.map.water[c] > NO_WATER).count();
        assert!(left >= 20, "seed {seed}: {left} of {} cells of the lake are left", lake.len());
    }
    assert!(seen >= 5, "only {seen} lakes");
}

/// A river that meets a dry hollow below the level of the sea runs down into it and fills it. It does not cross it on a dam.
#[test]
fn a_river_runs_down_into_a_deep_hollow() {
    let mut seen = 0;
    for seed in 1..=8 {
        let mut w = world(seed, 256, [0; 4]);
        let Some((r, i, p)) = midstream(&w) else { continue };
        let sea = |w: &World| w.map.disc(p, 16.0).iter().any(|x| w.map.water[x.0] == 0.0);
        if sea(&w) { continue; }
        seen += 1;
        let spring = w.map.rivers[r].path[0];
        for (c, d) in w.map.disc(p, 10.0) { let h = -7.0 + d * d * 0.05; if w.map.height[c] > h { w.set_height(c, h); } w.map.water[c] = NO_WATER; w.map.flow[c] = [0; 2]; }
        let hole: Vec<usize> = w.map.disc(p, 10.0).iter().map(|x| x.0).collect();
        w.resettle_water(&hole);
        let before = w.map.height.clone();
        run(&mut w, 400);
        let inside = w.map.disc(p, 7.5);
        let raised = inside.iter().map(|&(c, _)| w.map.height[c] - before[c]).fold(0.0, f32::max);
        assert!(raised < 1.2, "seed {seed}: a dam of {raised} in the hollow");
        run(&mut w, 6000);
        let level = w.map.water[w.map.cell(p)];
        assert!(level > -2.0, "seed {seed}: the hollow has filled up only to {level}");
        assert!(w.map.rivers.iter().any(|v| v.path[0] == spring) && whole(&w), "seed {seed}: the river {r} broken at {i} is lost");
    }
    assert!(seen >= 5, "only {seen} rivers");
}
