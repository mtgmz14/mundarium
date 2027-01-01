//! Railways: a line is laid, opened and used, it keeps to its rules, it breaks where it is hit and is mended, and it comes
//! through a save.
use glam::Vec2;
use mundarium_sim::{chronicle::*, culture::*, map::*, model::*, power::*, rail::*, save, util::Id, world::*};

fn run(w: &mut World, ticks: u64) { for _ in 0..ticks { w.tick(); w.fx.clear(); } }
/// Everybody has what it takes to build.
fn supply(w: &mut World) {
    for id in w.towns.iter().map(|t| t.0).collect::<Vec<_>>() { let s = &mut w.towns[id].stock; for g in [Good::Wood, Good::Stone, Good::Ore, Good::Tools] { s[g as usize] = s[g as usize].max(120.0); } s[Good::Food as usize] = s[Good::Food as usize].max(400.0); }
}
/// A world with towns of one people that knows how to build railways, and a line planned between two of them.
fn planned() -> (World, Id) {
    for seed in [5u64, 21, 30, 7, 9, 12, 14, 2, 17, 23, 26, 33, 38, 41] {
        let mut w = World::new(WorldCfg { map: MapCfg { seed, size: 192, ..Default::default() }, disasters: 0, ..Default::default() });
        run(&mut w, YEAR * 75);
        for (s, state) in w.states.iter().map(|(i, s)| (i, s.towns.clone())).collect::<Vec<_>>() {
            for (i, &a) in state.iter().enumerate() { for &b in &state[i + 1..] {
                let d = w.towns[a].pos.distance(w.towns[b].pos);
                if !(20.0..75.0).contains(&d) || w.towns[a].people.len().min(w.towns[b].people.len()) < 34 { continue; }
                supply(&mut w);
                w.states[s].known = Known((1 << TECHS.len()) - 1);
                // They try another place for the stations every time.
                for _ in 0..12 { if let Some(line) = w.build_line(s, a, b) { return (w, line); } }
            } }
        }
    }
    panic!("no two towns could be joined in any of the worlds");
}
/// The same, with the first train already on its way.
fn opened() -> (World, Id) {
    let (mut w, line) = planned();
    for _ in 0..60 { supply(&mut w); run(&mut w, 100); if w.rails.opened > 0 && w.rails.lines.get(line).is_some_and(|l| l.train.is_some()) { return (w, line); } }
    panic!("nothing was opened in ten years: {:?}", w.rails.lines.get(line).map(|l| (l.laid.clone(), l.stops.clone())));
}
fn count(w: &World, line: Id, kind: u8) -> usize { w.rails.lines[line].laid.iter().filter(|&&l| l == kind).count() }

#[test]
fn a_line_is_laid_and_used_and_its_trains_do_not_leap() {
    let (mut w, line) = opened();
    let (mut at, mut stood, mut trips, mut farthest): (Option<(f32, f32)>, u64, u32, f32) = (None, 0, 0, 0.0);
    for t in 0..YEAR * 12 {
        if t % 100 == 0 { supply(&mut w); }
        run(&mut w, 1);
        let Some(l) = w.rails.lines.get(line) else { break };
        let Some(train) = &l.train else { at = None; continue };
        if let Some((was, speed)) = at {
            let step = train.at - was;
            assert!(step.abs() < 0.45, "it leapt by {step} cells");
            assert!((train.speed - speed).abs() < 0.03 || train.speed == 0.0, "from {speed} to {} cells a tick", train.speed);
            farthest = farthest.max(step.abs());
            // Under a moving train there are rails.
            if step != 0.0 { assert!(matches!(l.laid[(train.at as usize).min(l.laid.len() - 1)], track::GROUND | track::PIERS), "it runs where nothing is laid"); }
        }
        if train.trips > trips { trips = train.trips; assert!(l.stops.iter().any(|s| s.at as f32 == train.at), "it stops somewhere else than in a station"); stood = 0; }
        if train.speed == 0.0 { stood += 1; } else { if stood > 0 && trips > 0 { assert!(stood >= 60, "it waited for only {stood} ticks"); } stood = 0; }
        at = Some((train.at, train.speed));
    }
    assert!(trips > 8 && farthest > 0.35, "{trips} journeys, at most {farthest} cells a tick");
    assert!(w.rails.hauled > 0.0 && w.rails.rode > 0, "{} units and {} people carried", w.rails.hauled, w.rails.rode);
}
/// A train climbs only gently and does not turn on the spot, and nothing grows or stands where it passes.
#[test]
fn the_way_is_even_and_clear() {
    let (mut w, line) = opened();
    run(&mut w, YEAR * 3);
    let l = &w.rails.lines[line];
    for i in 0..l.laid.len() {
        let (a, b) = (l.course[i], l.course[i + 1]);
        assert!((0.8..1.25).contains(&a.distance(b)), "length {i} is {} cells long", a.distance(b));
        assert!((l.bed[i + 1] - l.bed[i]).abs() < GRADE + 0.02, "it climbs {} at {i}", l.bed[i + 1] - l.bed[i]);
        if i > 0 { let turn = (a - l.course[i - 1]).angle_to(b - a).abs(); assert!(turn < 0.45, "it turns by {turn} at {i}"); }
        let mid = (a + b) * 0.5;
        let c = w.map.cell(mid);
        if l.laid[i] == track::GROUND { assert!(!w.map.is_water(c), "rails lie in the water at {mid}"); assert!((w.map.ground(mid) - (l.bed[i] + l.bed[i + 1]) * 0.5).abs() < 0.45, "the ground is {} above the rails at {mid}", w.map.ground(mid) - l.bed[i]); }
        assert!(w.map.tree[c] == 0 && w.map.crop[c] == 0, "something grows on the rails at {mid}");
        assert!(w.buildings.at(w.map.occ[c] as usize).is_none_or(|b| b.ruin > 0), "a house stands on the rails at {mid}");
    }
    // Nor on a platform, whose house looks at the rails.
    for s in &l.stops {
        let (at, on) = l.place(s.at as f32);
        let out = on.perp() * s.side;
        for k in -9..=9 { for q in [0.7, 1.2] {
            let p = at + on * (k as f32 * 0.5) + out * q;
            let c = w.map.cell(p);
            assert!(w.map.tree[c] == 0 && w.map.crop[c] == 0, "something grows on a platform at {p}");
            assert!((w.map.ground(p) - l.bed[s.at as usize]).abs() < 0.40, "the platform at {p} is {} off the ground", w.map.ground(p) - l.bed[s.at as usize]);
        } }
        let b = &w.buildings[s.house];
        assert!(b.kind == Kind::Station && Vec2::from_angle(b.angle).dot(out) < -0.95 && (b.pos - at).dot(out) > 1.4, "the house at {} turns its back on the rails at {at}", b.pos);
    }
}
#[test]
fn what_a_bomb_tears_is_mended_and_no_train_runs_over_the_gap() {
    let (mut w, line) = opened();
    run(&mut w, YEAR / 2);
    let l = &w.rails.lines[line];
    let far = |i: usize| l.stops.iter().map(|s| (s.at as f32 - i as f32).abs()).fold(f32::MAX, f32::min).min(l.train.as_ref().map_or(99.0, |t| (t.at - i as f32).abs()));
    let i = (0..l.laid.len()).max_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap();
    let mid = l.course[i];
    w.cast(Power::Bomb, mid, mid, 0).unwrap();
    run(&mut w, 30);
    assert!(w.rails.lines.get(line).is_some_and(|_| count(&w, line, track::WRECK) > 0), "the rails are whole after a bomb");
    let (mut mended, mut trips) = (None, 0);
    for t in 0..YEAR * 14 {
        if t % 100 == 0 { supply(&mut w); }
        run(&mut w, 1);
        let Some(l) = w.rails.lines.get(line) else { panic!("the line was given up") };
        let gaps = l.laid.iter().filter(|&&k| k == track::WRECK || k == track::NONE).count();
        if let Some(t) = &l.train { if gaps > 0 { let k = (t.at as usize).min(l.laid.len() - 1); assert!(matches!(l.laid[k], track::GROUND | track::PIERS), "a train stands in the gap"); } if mended.is_some() { trips = trips.max(t.trips); } }
        if gaps == 0 && mended.is_none() { mended = Some(l.train.as_ref().map_or(0, |t| t.trips)); }
        if let Some(before) = mended && trips > before + 2 { return; }
    }
    panic!("mended: {mended:?}, journeys since then: {trips}");
}
#[test]
fn a_train_that_is_hit_is_lost() {
    let (mut w, line) = opened();
    for t in 0..YEAR * 20 {
        if t % 100 == 0 { supply(&mut w); }
        run(&mut w, 1);
        let Some(train) = w.rails.lines.get(line).and_then(|l| l.train.clone()) else { continue };
        if train.speed < 0.3 || train.riders.is_empty() { continue; }
        let p = w.rails.lines[line].place(train.at).0;
        for r in &train.riders { assert!(w.people[r.who].pos.distance(p) < 0.6, "somebody in the train is {} cells away from it", w.people[r.who].pos.distance(p)); }
        w.cast(Power::Bomb, p, p, 0).unwrap();
        run(&mut w, 30);
        assert_eq!(w.rails.lost, 1);
        assert!(w.rails.lines[line].train.is_none());
        // Whoever comes out alive does not come out whole, and does not sit in a train that is no more.
        assert!(train.riders.iter().all(|r| w.people.get(r.who).is_none_or(|p| p.hp < 90.0 && !p.inside)), "somebody has got off without a scratch");
        let told = |e: &Entry| matches!(&e.fact, Fact::TrainLost { peril: Some(Peril::Bomb), .. });
        assert!(w.chronicle.entries.iter().any(told), "nobody tells of it");
        // One day there is another.
        for _ in 0..80 { supply(&mut w); run(&mut w, 100); if w.rails.lines.get(line).is_some_and(|l| l.train.as_ref().is_some_and(|t| t.trips > 0)) { return; } }
        panic!("no other train in thirteen years");
    }
    panic!("in twenty years nobody took the train");
}
/// Whoever wants to cross waits until the train has passed, and no animal grazes between the rails.
#[test]
fn people_and_animals_keep_off_the_rails() {
    let (mut w, line) = opened();
    run(&mut w, YEAR);
    let (mut hit, mut seen, mut lying, mut beside) = (0, 0, 0, 0);
    for t in 0..YEAR * 5 {
        if t % 100 == 0 { supply(&mut w); }
        run(&mut w, 1);
        let Some(l) = w.rails.lines.get(line) else { break };
        let Some(train) = l.train.as_ref().filter(|t| t.speed > 0.05) else { continue };
        seen += 1;
        let (p, _) = l.place(train.at);
        let under = |q: Vec2| q.distance_squared(p) < 36.0 && (0..=16).any(|k| { let (a, on) = l.place(train.at + (k as f32 / 8.0 - 1.0) * 4.0); let d = q - a; d.dot(on).abs() < 0.3 && d.dot(on.perp()).abs() < 0.28 });
        hit += w.people.iter().filter(|(_, q)| !q.inside && q.plan != Plan::Ride && under(q.pos)).count();
        hit += w.beasts.iter().filter(|(_, b)| under(b.pos)).count();
        if t % 20 == 0 { for (_, b) in w.beasts.iter().filter(|(_, b)| b.goal.distance(b.pos) < 0.3 && w.map.rail[w.map.cell(b.pos)] != 0) {
            let off = l.course.windows(2).map(|x| (b.pos - x[0]).project_onto_normalized((x[1] - x[0]).normalize()).clamp_length_max(1.0).distance(b.pos - x[0])).fold(9.0, f32::min);
            if off < 0.5 { lying += 1; } else { beside += 1; }
        } }
    }
    assert!(seen > 500, "the train ran for only {seen} ticks");
    assert!(hit * 200 < seen, "somebody stood under the train in {hit} of {seen} moments");
    assert!(lying <= 1, "{lying} times an animal lay between the rails");
    assert!(beside <= 9, "{beside} times an animal rested on a platform or beside the rails");
}
#[test]
fn a_journey_goes_on_after_a_save() {
    let (mut a, line) = opened();
    for t in 0..YEAR * 10 { if t % 100 == 0 { supply(&mut a); } run(&mut a, 1); if a.rails.lines[line].train.as_ref().is_some_and(|t| t.speed > 0.2 && !t.riders.is_empty()) { break; } }
    assert!(a.rails.lines[line].train.as_ref().is_some_and(|t| !t.riders.is_empty()), "nobody took the train");
    let mut file = vec![];
    save::write(&a, &save::header_of(&a), &mut file).unwrap();
    let (_, mut b) = save::read(&mut &file[..]).unwrap();
    assert_eq!(a.digest(), b.digest());
    run(&mut a, YEAR * 2);
    run(&mut b, YEAR * 2);
    assert_eq!(a.digest(), b.digest(), "the loaded world went another way");
    let place = |w: &World| w.rails.lines.get(line).and_then(|l| l.train.as_ref()).map(|t| (t.at, t.trips));
    assert_eq!(place(&a), place(&b));
}
