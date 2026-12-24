//! Long runs without graphics: a table of one history, or statistics over many.
use crate::{arg, num, preview, save_png};
use mundarium_sim::{culture::Culture, map::*, model::*, util::Id, world::*};
use std::time::Instant;

fn cfg(seed: u64) -> WorldCfg {
    let shape = arg("--shape").and_then(|s| s.parse::<usize>().ok()).unwrap_or(seed as usize % 5);
    let mut c = WorldCfg { map: MapCfg { seed, size: num("--size", 384), shape: Shape::ALL[shape], ..Default::default() }, ..Default::default() };
    if let Some(t) = arg("--tribes") { for (i, v) in t.split(',').enumerate() { c.tribes[i] = v.parse().unwrap(); } }
    c.disasters = num("--disasters", 1);
    c
}

/// Map with territories, houses, roads and people drawn on top.
pub fn picture(w: &World) -> Vec<u8> {
    let mut p = preview(&w.map);
    let hue = |h: u8| { let a = h as f32 * 0.618_034 * 6.283; [140.0 + 110.0 * a.cos(), 140.0 + 110.0 * (a + 2.1).cos(), 140.0 + 110.0 * (a + 4.2).cos()] };
    for c in 0..w.map.len() {
        let mut k = [p[c * 3] as f32, p[c * 3 + 1] as f32, p[c * 3 + 2] as f32];
        if let Some(t) = w.towns.at(w.map.owner[c] as usize) { let s = w.states.get(t.state).map_or([0.0; 3], |s| hue(s.hue)); let edge = w.map.neighbors4(c).any(|n| w.towns.at(w.map.owner[n] as usize).map(|u| u.state) != Some(t.state)); let a = if edge { 0.75 } else { 0.18 }; for i in 0..3 { k[i] = k[i] * (1.0 - a) + s[i] * a; } }
        if w.map.crop[c] > 0 { k = [205.0, 180.0, 70.0]; }
        if w.map.road[c] > 0 { k = [165.0, 140.0, 110.0]; }
        if w.map.road[c] > 1 { k = [90.0, 80.0, 75.0]; }
        if w.map.scorch[c] > 40 { let a = w.map.scorch[c] as f32 / 300.0; for v in &mut k { *v *= 1.0 - a; } }
        if w.map.occ[c] != 0 { k = match w.buildings.at(w.map.occ[c] as usize) { Some(b) if b.ruin > 0 => [95.0; 3], Some(b) if b.kind == Kind::Hall => [255.0, 60.0, 60.0], Some(b) if b.kind == Kind::House => [250.0, 240.0, 225.0], Some(b) if matches!(b.kind, Kind::Wall | Kind::Tower) => [60.0; 3], _ => [255.0, 190.0, 90.0] }; }
        if w.map.flood[c] > 0.1 { k = [90.0, 150.0, 220.0]; }
        if w.map.lava[c] > 0.0 { k = [255.0, 90.0, 0.0]; }
        if w.map.fire[c] > 0 { k = [255.0, 160.0, 0.0]; }
        if w.map.rad[c] > 20 { k[1] = 255.0; }
        for i in 0..3 { p[c * 3 + i] = k[i].clamp(0.0, 255.0) as u8; }
    }
    let mut dot = |q: glam::Vec2, k: [u8; 3]| { let c = w.map.cell(q); p[c * 3..c * 3 + 3].copy_from_slice(&k); };
    for (_, a) in w.beasts.iter() { dot(a.pos, if a.kind.hunter() { [120, 0, 0] } else { [70, 45, 20] }); }
    for (_, q) in w.people.iter().filter(|(_, q)| !q.inside) { dot(q.pos, if q.party.some() { [255, 0, 255] } else { [0, 0, 0] }); }
    p
}

fn row(w: &World, ms: f32) -> String {
    let y = w.years.last().unwrap();
    let pop: u32 = y.people.iter().sum();
    let ages: Vec<String> = Culture::ALL.iter().map(|&c| w.states.iter().filter(|(_, s)| s.culture == c).map(|(_, s)| s.epoch).max().map_or("-".into(), |e| e.to_string())).collect();
    let hunger = w.people.iter().map(|(_, p)| p.hunger).sum::<f32>() / pop.max(1) as f32;
    let store: f32 = w.towns.iter().map(|(_, t)| t.stock[0]).sum::<f32>() / (pop.max(1) as f32 * 12.0);
    format!("{:>4} | {:>5} {:>5} {:>5} {:>5} = {:>5} | towns {:>3} states {:>3} wars {:>2} party {:>2} | epochs {} | hunger {:.2} store {:.2} | wild {:>4} trees {:>3}% | {:.2} ms/tick", y.year, y.people[0], y.people[1], y.people[2], y.people[3], pop, y.towns, y.states, y.wars, w.parties.len(), ages.join(""), hunger, store, y.beasts, y.trees * 100 / w.map.len() as u32, ms)
}

pub fn one() {
    let seed = num("--seed", 1u64);
    let (years, every) = (num("--years", 200u64), num("--every", 10u64));
    let mut w = World::new(cfg(seed));
    println!("{}", row(&w, 0.0));
    let mut t = Instant::now();
    let shots = arg("--shots");
    for y in 1..=years {
        for _ in 0..YEAR { w.tick(); w.fx.clear(); }
        if y % every == 0 {
            println!("{}", row(&w, t.elapsed().as_secs_f32() * 1000.0 / (every * YEAR) as f32));
            t = Instant::now();
            if let Some(dir) = &shots { save_png(&format!("{dir}/{seed}-{y:04}.png"), w.map.w, w.map.h, &picture(&w)); }
        }
    }
    println!("{:?}", w.tally);
    if let Some(p) = arg("--out") { save_png(&p, w.map.w, w.map.h, &picture(&w)); }
    let n = num("--news", 25usize);
    for e in w.chronicle.entries.iter().filter(|e| e.weight >= num("--weight", 2u8)).rev().take(n).collect::<Vec<_>>().into_iter().rev() { println!("{:>4} [{}] {:?}", e.tick / YEAR, e.weight, e.fact); }
    if num("--towns", 0) == 1 { for (_, t) in w.towns.iter() {
        let s = w.states.get(t.state);
        println!("{:<14} {:?} of {:<12} pop {:>3} houses {:>2} fields {:>2} herd {:>3} | food {:>5.0} in {:>5.0} out {:>5.0} wood {:>4.0} stone {:>4.0} ore {:>3.0} tools {:>3.0} wares {:>3.0} | mood {:.2} unrest {:.2} hunger {:.2} r {:.0} | jobs {:?}", t.name, t.culture, s.map_or("?", |s| &s.name), t.people.len(), t.buildings.iter().filter(|&&b| w.buildings.get(b).is_some_and(|b| b.kind == Kind::House)).count(), t.fields.len(), t.herd,
            t.stock[0], t.food_in[1], t.food_out[1], t.stock[1], t.stock[2], t.stock[3], t.stock[4], t.stock[5], t.mood, t.unrest, t.hunger, t.radius, &t.jobs[1..]);
    } }
    println!("digest {:016x}", w.digest());
}

pub fn batch() {
    let (from, to) = (num("--from", 1u64), num("--to", 20u64));
    let years = num("--years", 400u64);
    let next = std::sync::atomic::AtomicU64::new(from);
    let rows = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| for _ in 0..num("--jobs", 4) {
        s.spawn(|| loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed > to { break; }
            let t = Instant::now();
            let mut w = World::new(cfg(seed));
            let (mut curve, mut worst) = (vec![], 0.0f32);
            for y in 1..=years { let t = Instant::now(); for _ in 0..YEAR { w.tick(); w.fx.clear(); } worst = worst.max(t.elapsed().as_secs_f32() * 1000.0 / YEAR as f32); if y % (years / 8).max(1) == 0 { curve.push(w.years.last().unwrap().people.iter().sum::<u32>()); } }
            let y = w.years.last().unwrap();
            let first = |e: u8| w.years.iter().find(|y| y.epoch >= e).map_or("-".into(), |y| y.year.to_string());
            let a = &w.tally;
            let line = format!("{seed:>3} {:<11} | {:?} | {:>4}/{:>4}/{:>4}/{:>4} towns {:>3} states {:>2} | epochs {} {} {} {} | wars {:>3} battles {:>4} raids {:>3} taken {:>3} sacked {:>2} revolts {:>3} splits {:>2} unions {:>2} fallen {:>3} dark {:>2} plagues {:>2} famines {:>3} moves {:>3} lost {:>3} | dead: age {} hunger {} ill {} battle {} peril {} beast {} | {:.2} ms/tick worst {:.2} | {:.0} s",
                format!("{:?}", w.cfg.map.shape), curve, y.people[0], y.people[1], y.people[2], y.people[3], y.towns, y.states, first(1), first(2), first(3), first(4), a.wars, a.battles, a.raids, a.taken, a.sacked, a.revolts, a.splits, a.unions, a.fallen, a.dark, a.plagues, a.famines, a.moves, a.lost,
                a.by_age, a.by_hunger, a.by_illness, a.by_battle, a.by_peril, a.by_beast, t.elapsed().as_secs_f32() * 1000.0 / (years * YEAR) as f32, worst, t.elapsed().as_secs_f32());
            println!("{line}");
            if let Some(dir) = arg("--shots") { save_png(&format!("{dir}/end-{seed}.png"), w.map.w, w.map.h, &picture(&w)); }
            rows.lock().unwrap().push((seed, line));
        });
    });
    if let Some(p) = arg("--save") { let mut r = rows.into_inner().unwrap(); r.sort(); std::fs::write(p, r.into_iter().map(|x| x.1 + "\n").collect::<String>()).unwrap(); }
}

/// How people of each trade spend their days, and what they bring home.
pub fn time_use() {
    let mut w = World::new(cfg(num("--seed", 1)));
    for _ in 0..num("--years", 30u64) * YEAR { w.tick(); w.fx.clear(); }
    let mut use_ = std::collections::BTreeMap::<(u8, Job), [u32; 14]>::new();
    let mut brought = std::collections::BTreeMap::<(u8, Job), (f32, u32)>::new();
    let mut loads = std::collections::BTreeMap::<Id, (Good, f32)>::new();
    let span = num("--span", 10u64) * YEAR;
    for _ in 0..span {
        w.tick(); w.fx.clear();
        for (i, p) in w.people.iter() {
            if p.age(w.tick) < 14.0 { continue; }
            let k = (p.culture as u8, p.job);
            use_.entry(k).or_default()[p.plan as usize] += 1;
            if p.plan == Plan::Work && p.path.is_empty() { use_.entry(k).or_default()[13] += 1; }
            match (loads.get(&i), p.load) { (None, Some(l)) => { loads.insert(i, l); } (Some(l), None) => { if l.0 == Good::Food { let b = brought.entry(k).or_default(); b.0 += l.1; b.1 += 1; } loads.remove(&i); } _ => {} }
        }
    }
    println!("{:<8} {:<11} {:>6} | none stroll sleep work(at it) haul fight flee party join trade meet pray douse | food per person-year, trips, food per trip", "", "job", "people");
    for ((c, j), u) in use_ {
        let n: u32 = u[..13].iter().sum();
        let b = brought.get(&(c, j)).copied().unwrap_or_default();
        let years = n as f32 / YEAR as f32;
        println!("{:<8} {:<11} {:>6.1} | {}  ({:.0}) | {:>5.1} {:>5.1} {:>5.1}", format!("{:?}", Culture::from_u8(c)), format!("{j:?}"), n as f32 / span as f32, u[..13].iter().map(|v| format!("{:>4.0}", *v as f32 * 100.0 / n as f32)).collect::<String>(), u[13] as f32 * 100.0 / n as f32, b.0 / years, b.1 as f32 / years, b.0 / b.1.max(1) as f32);
    }
}
