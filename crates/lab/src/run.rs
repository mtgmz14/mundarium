//! Long runs without graphics: a table of one history, or statistics over many.
use crate::{arg, num, preview, save_png};
use mundarium_sim::{chronicle::Fact, culture::{Culture, Tech}, map::*, model::*, util::{Id, Rng}, world::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    let hue = |h: u8| { let a = h as f32 * 0.618_034 * std::f32::consts::TAU; [140.0 + 110.0 * a.cos(), 140.0 + 110.0 * (a + 2.1).cos(), 140.0 + 110.0 * (a + 4.2).cos()] };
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

/// What decides over the growth of every people: food, rooms, families.
fn folk(w: &World) {
    for c in Culture::ALL {
        let towns: Vec<_> = w.towns.iter().filter(|(_, t)| t.culture == c).collect();
        let all: Vec<_> = w.people.iter().filter(|(_, p)| p.culture == c).collect();
        if towns.is_empty() || all.is_empty() { continue; }
        let n = all.len() as f32;
        let share = |f: &dyn Fn(&Person) -> bool| all.iter().filter(|(_, p)| f(p)).count() as f32 / n;
        let mean = |f: &dyn Fn(Id, &Town) -> f32| towns.iter().map(|(i, t)| f(*i, t) * t.people.len() as f32).sum::<f32>() / towns.iter().map(|(_, t)| t.people.len() as f32).sum::<f32>().max(1.0);
        let (now, wife) = (w.tick, |p: &Person| p.female && (17.0..43.0).contains(&p.age(w.tick)));
        println!("     {c:?}: {n} in {} towns, store {:.2} years, hunger {:.2}, rooms {:+.2} each, mood {:.2}, unrest {:.2} | children {:.0}%, old {:.0}%, women 17-43 {:.0}%, of them married {:.0}% | trees in reach {:.0}%, meadow {:.0}% | food in {:.1} each",
            towns.len(), mean(&|_, t| t.stock[0] / (t.people.len() as f32 * mundarium_sim::people::RATION).max(1.0)), mean(&|_, t| t.hunger), mean(&|i, t| w.free_rooms(i) as f32 / t.people.len().max(1) as f32), mean(&|_, t| t.mood), mean(&|_, t| t.unrest),
            share(&|p| p.age(now) < 14.0) * 100.0, share(&|p| p.age(now) > 50.0) * 100.0, share(&wife) * 100.0, share(&|p| wife(p) && p.spouse.some()) / share(&wife).max(0.001) * 100.0,
            mean(&|_, t| { let d = w.map.disc(t.pos, t.radius); d.iter().filter(|x| w.map.tree[x.0] != 0).count() as f32 / d.len() as f32 * 100.0 }), mean(&|_, t| { let d = w.map.disc(t.pos, t.radius); d.iter().map(|x| w.map.grass[x.0] as f32).sum::<f32>() / d.len() as f32 / 2.55 }),
            mean(&|_, t| t.food_in[1] / t.people.len().max(1) as f32));
    }
}

/// What has become of land where woods grow by nature.
fn woods(w: &World) {
    let m = &w.map;
    let mut n = [0u32; 9];
    for c in 0..m.len() {
        if m.is_water(c) || m.natural_tree(c).1 < 0.5 { continue; }
        let k = if m.tree[c] == Tree::Dead as u8 { 1 } else if m.tree[c] != 0 { 0 } else if m.crop[c] != 0 { 2 } else if m.occ[c] != 0 { 3 } else if m.road[c] != 0 { 4 } else if m.wear[c] > 60 { 5 } else if m.scorch[c] > 150 { 6 } else if w.towns.iter().any(|(_, t)| t.pos.distance(m.center(c)) < t.radius) { 7 } else { 8 };
        n[k] += 1;
    }
    let all = n.iter().sum::<u32>().max(1) as f32;
    println!("     woodland {:.0}% of the land: {}", all / (0..m.len()).filter(|c| !m.is_water(*c)).count().max(1) as f32 * 100.0, ["trees", "dead", "fields", "houses", "roads", "trodden", "burnt", "open near towns", "open elsewhere"].iter().zip(n).map(|(k, v)| format!("{k} {:.0}%", v as f32 / all * 100.0)).collect::<Vec<_>>().join(", "));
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
            if num("--folk", 0) == 1 { folk(&w); woods(&w); }
            #[cfg(feature = "laps")]
            { let l = laps::take(); println!("       {}", (0..laps::PARTS).filter(|&i| l[i] > 0.0).map(|i| format!("{} {:.3}", laps::NAMES[i], l[i] / (every * YEAR) as f64)).collect::<Vec<_>>().join("  ")); }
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
    if let Some(p) = arg("--store") { mundarium_sim::save::write(&w, &mundarium_sim::save::header_of(&w), &mut std::fs::File::create(p).unwrap()).unwrap(); }
    println!("digest {:016x}", w.digest());
}

/// What changes the look of an old world.
const GREAT: [Tech; 6] = [Tech::Steam, Tech::Factories, Tech::Railways, Tech::Telegraph, Tech::Electricity, Tech::Airships];
/// What one long history was like, as numbers that can be compared between worlds. Kept in small files, so that worlds
/// may be simulated on many computers and put together later.
#[derive(Serialize, Deserialize)]
struct Tale { seed: u64, shape: String, size: u16, years: Vec<YearStat>, /** News worth telling in every year. */ told: Vec<u16>, /** How often each kind of news was told. */ facts: BTreeMap<String, u32>, /** Year in which anybody first knew each of the great inventions of the last age. */ great: BTreeMap<String, u32>, /** Railways opened, trains lost, airships flown and lost, raids from the air, settlers they brought. */ iron: [u32; 6], tally: Tally, /** Fingerprint of the world at the end. */ digest: u64, ms: f32, worst: f32 }
impl Tale {
    fn live(seed: u64, years: u64) -> Tale {
        let t = Instant::now();
        let mut w = World::new(cfg(seed));
        let (mut worst, mut seen, mut told, mut facts, mut great) = (0.0f32, w.chronicle.count, vec![], BTreeMap::<String, u32>::new(), BTreeMap::<String, u32>::new());
        for _ in 0..years {
            let t = Instant::now();
            for _ in 0..YEAR { w.tick(); w.fx.clear(); }
            worst = worst.max(t.elapsed().as_secs_f32() * 1000.0 / YEAR as f32);
            let fresh = (w.chronicle.count - seen) as usize;
            seen = w.chronicle.count;
            told.push(w.chronicle.entries.iter().rev().take(fresh).filter(|e| e.weight >= 2).count() as u16);
            for e in w.chronicle.entries.iter().rev().take(fresh) { *facts.entry(word(&e.fact)).or_default() += 1; }
            for t in GREAT { if w.states.iter().any(|(_, s)| s.known.has(t)) { let y = w.year(); great.entry(format!("{t:?}")).or_insert(y); } }
        }
        if let Some(dir) = arg("--shots") { save_png(&format!("{dir}/end-{seed}.png"), w.map.w, w.map.h, &picture(&w)); }
        let iron = [w.rails.opened, w.rails.lost, w.fleet.flown, w.fleet.lost, w.fleet.raids, w.fleet.settled];
        Tale { seed, shape: format!("{:?}", w.cfg.map.shape), size: w.cfg.map.size, years: w.years.clone(), told, facts, great, iron, tally: w.tally.clone(), digest: w.digest(), ms: t.elapsed().as_secs_f32() * 1000.0 / (years * YEAR) as f32, worst }
    }
    fn end(&self) -> &YearStat { self.years.last().unwrap() }
    /// Kind of land, in the language of the documents.
    fn land(&self) -> &str { match self.shape.as_str() { "Continent" => "kontynent", "Twins" => "dwa lądy", "Archipelago" => "archipelag", "InnerSea" => "morze w środku", "Highlands" => "góry", s => s } }
    /// People in year `y`.
    fn people(&self, y: usize) -> u32 { self.years[(y.max(1) - 1).min(self.years.len() - 1)].people.iter().sum() }
    /// Mean over the second half, when the world is grown up.
    fn late(&self, f: impl Fn(&YearStat) -> f32) -> f32 { let l = &self.years[self.years.len() / 2..]; l.iter().map(f).sum::<f32>() / l.len() as f32 }
    fn kind(&self, k: usize) -> f32 { self.late(|y| y.people[k] as f32) }
    fn mean(&self) -> f32 { self.late(|y| y.people.iter().sum::<u32>() as f32) }
    fn epoch(&self, e: u8) -> Option<u32> { self.years.iter().find(|y| y.epoch >= e).map(|y| y.year) }
    /// Longest stretch of years without any news worth telling.
    fn dull(&self) -> u32 { let (mut now, mut most) = (0, 0); for &n in &self.told { now = if n == 0 { now + 1 } else { 0 }; most = most.max(now); } most }
    /// The same after the first two centuries, when an old world may fall asleep.
    fn dull_late(&self) -> u32 { let (mut now, mut most) = (0, 0); for &n in self.told.iter().skip(200) { now = if n == 0 { now + 1 } else { 0 }; most = most.max(now); } most }
    /// How far the number of people swings once the world is grown up: the highest against the lowest.
    fn swing(&self) -> f32 { let l: Vec<f32> = self.years[self.years.len() / 2..].iter().map(|y| y.people.iter().sum::<u32>() as f32).collect(); l.iter().copied().fold(0.0, f32::max) / l.iter().copied().fold(f32::MAX, f32::min).max(1.0) }
    fn news(&self) -> f32 { self.told.iter().map(|&n| n as f32).sum::<f32>() / self.told.len() as f32 }
    fn line(&self) -> String {
        let (y, a, n) = (self.end(), &self.tally, self.years.len());
        let curve: Vec<u32> = (1..=8).map(|i| self.people(n * i / 8)).collect();
        let epochs: Vec<String> = (1..=4).map(|e| self.epoch(e).map_or("-".into(), |e| e.to_string())).collect();
        format!("{:>3} {:<11} | {curve:?} | {:>4}/{:>4}/{:>4}/{:>4} towns {:>3} states {:>2} | epochs {} | wars {:>3} battles {:>4} raids {:>3} taken {:>3} sacked {:>2} revolts {:>3} splits {:>2} unions {:>2} allies {:>2} fallen {:>3} dark {:>2} plagues {:>2} famines {:>3} moves {:>3} lost {:>3} trades {:>4} | news {:.1}/yr dull {} | dead: age {} hunger {} illness {} battle {} peril {} beasts {}",
            self.seed, self.shape, y.people[0], y.people[1], y.people[2], y.people[3], y.towns, y.states, epochs.join(" "), a.wars, a.battles, a.raids, a.taken, a.sacked, a.revolts, a.splits, a.unions, a.alliances, a.fallen, a.dark, a.plagues, a.famines, a.moves, a.lost, a.trades, self.news(), self.dull(),
            a.by_age, a.by_hunger, a.by_illness, a.by_battle, a.by_peril, a.by_beast)
    }
}

/// Simulates many worlds side by side. `--rows FILE` keeps the numbers for [`gather`].
pub fn batch() {
    let (from, to, years) = (num("--from", 1u64), num("--to", 20u64), num("--years", 400u64));
    let next = std::sync::atomic::AtomicU64::new(from);
    let rows = std::sync::Mutex::new(Vec::<Tale>::new());
    std::thread::scope(|s| for _ in 0..num("--jobs", 4) {
        s.spawn(|| loop {
            let seed = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if seed > to { break; }
            let t = Tale::live(seed, years);
            println!("{}", t.line());
            rows.lock().unwrap().push(t);
        });
    });
    let mut r = rows.into_inner().unwrap();
    r.sort_by_key(|t| t.seed);
    if let Some(p) = arg("--rows") { std::fs::write(p, postcard::to_stdvec(&r).unwrap()).unwrap(); }
    report(&r);
}
/// Puts together what several computers have simulated: `gather --dir FOLDER_WITH_ROWS`.
pub fn gather() {
    let mut r: Vec<Tale> = vec![];
    let mut files: Vec<_> = std::fs::read_dir(arg("--dir").expect("--dir FOLDER")).unwrap().map(|f| f.unwrap().path()).filter(|p| p.is_file()).collect();
    files.sort();
    for f in files { r.extend(postcard::from_bytes::<Vec<Tale>>(&std::fs::read(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()))); }
    r.sort_by_key(|t| t.seed);
    report(&r);
}

/// Prints the statistics; `--save` keeps them, `--table` writes the rows of a Markdown table, `--chart` draws the peoples.
fn report(r: &[Tale]) {
    let n = r.len().max(1) as f32;
    let years = r.first().map_or(1, |t| t.years.len()) as f32;
    let avg = |f: &dyn Fn(&Tale) -> f32| r.iter().map(f).sum::<f32>() / n;
    let span = |f: &dyn Fn(&Tale) -> f32| { let v: Vec<f32> = r.iter().map(f).collect(); format!("{:.1} ({:.1} to {:.1})", v.iter().sum::<f32>() / n, v.iter().copied().fold(f32::MAX, f32::min), v.iter().copied().fold(f32::MIN, f32::max)) };
    let per = |f: &dyn Fn(&Tally) -> u32| span(&|t| f(&t.tally) as f32 * 100.0 / years);
    let mut out: Vec<String> = r.iter().map(|t| t.line()).collect();
    out.push(format!("{} worlds, {years} years each", r.len()));
    out.push(format!("people at the end {}, mean of the second half {}", span(&|t| t.people(t.years.len()) as f32), span(&|t| t.mean())));
    out.push(format!("fewest people after the first century {}", span(&|t| (100..=t.years.len()).map(|y| t.people(y)).min().unwrap_or(0) as f32)));
    for (k, c) in Culture::ALL.iter().enumerate() { out.push(format!("{c:?}: share {:.0}%, present in {:.0}% of worlds (over 40 people), largest people in {:.0}%", avg(&|t| t.kind(k) / t.mean().max(1.0)) * 100.0, avg(&|t| (t.kind(k) > 40.0) as u8 as f32) * 100.0, avg(&|t| (0..4).all(|j| t.kind(k) >= t.kind(j)) as u8 as f32) * 100.0)); }
    for e in 1..=4u8 {
        let v: Vec<u32> = r.iter().filter_map(|t| t.epoch(e)).collect();
        out.push(match (v.iter().min(), v.iter().max()) {
            (Some(a), Some(b)) => format!("epoch {e}: reached in {} worlds, first in year {:.0} on average ({a} to {b})", v.len(), v.iter().sum::<u32>() as f32 / v.len() as f32),
            _ => format!("epoch {e}: reached in no world"),
        });
    }
    for t in GREAT.map(|t| format!("{t:?}")) {
        let v: Vec<u32> = r.iter().filter_map(|x| x.great.get(&t).copied()).collect();
        if let (Some(a), Some(b)) = (v.iter().min(), v.iter().max()) { out.push(format!("{t}: known in {} worlds, first in year {:.0} on average ({a} to {b})", v.len(), v.iter().sum::<u32>() as f32 / v.len() as f32)); }
    }
    let iron = |i: usize| span(&|t| t.iron[i] as f32);
    out.push(format!("in a whole history: railways opened {}, trains lost {}, airships flown {}, airships lost {}, raids from the air {}, settlers brought by air {}", iron(0), iron(1), iron(2), iron(3), iron(4), iron(5)));
    out.push(format!("per 100 years: wars {}, battles {}, towns taken {}, revolts {}, splits {}, fallen states {}, alliances {}, plagues {}, famines {}", per(&|a| a.wars), per(&|a| a.battles), per(&|a| a.taken), per(&|a| a.revolts), per(&|a| a.splits), per(&|a| a.fallen), per(&|a| a.alliances), per(&|a| a.plagues), per(&|a| a.famines)));
    for (k, c) in Culture::ALL.iter().enumerate() { out.push(format!("{c:?} per 100 years: wars begun {}, towns taken {}, towns lost {}, fallen in battle {}", per(&|a| a.began[k]), per(&|a| a.took[k]), per(&|a| a.gave[k]), per(&|a| a.slain[k]))); }
    out.push(format!("deaths: age {:.0}%, hunger {:.0}%, illness {:.0}%, battle {:.0}%, disasters {:.0}%, beasts {:.0}%", part(r, |a| a.by_age), part(r, |a| a.by_hunger), part(r, |a| a.by_illness), part(r, |a| a.by_battle), part(r, |a| a.by_peril), part(r, |a| a.by_beast)));
    out.push(format!("states {}, years with a war {:.0}%, news per year {}, longest silence {} years", span(&|t| t.late(|y| y.states as f32)), avg(&|t| t.late(|y| (y.wars > 0) as u8 as f32)) * 100.0, span(&|t| t.news()), span(&|t| t.dull() as f32)));
    out.push(format!("longest silence after year 200 {} years, people at the height against the low point {}", span(&|t| t.dull_late() as f32), span(&|t| t.swing())));
    let mut all = BTreeMap::<&str, u32>::new();
    for t in r { for (k, v) in &t.facts { *all.entry(k).or_default() += v; } }
    out.push(format!("news per 100 years: {}", all.iter().map(|(k, v)| format!("{k} {:.1}", *v as f32 * 100.0 / years / n)).collect::<Vec<_>>().join(", ")));
    out.push(format!("ms per tick {}, slowest year {}", span(&|t| t.ms), span(&|t| t.worst)));
    for l in &out[r.len()..] { println!("{l}"); }
    if let Some(p) = arg("--save") { std::fs::write(p, out.join("\n") + "\n").unwrap(); }
    if let Some(p) = arg("--table") {
        let rows: Vec<String> = r.iter().map(|t| {
            let (y, a, n) = (t.end(), &t.tally, t.years.len());
            let epochs: Vec<String> = (1..=4).map(|e| t.epoch(e).map_or("–".into(), |e| e.to_string())).collect();
            format!("| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | `{:016x}` |", t.seed, t.land(), t.people(n / 4), t.people(n / 2), t.people(n * 3 / 4), t.people(n), y.towns, y.states, epochs.join(" · "), a.wars, a.taken, a.fallen, a.plagues, a.famines, t.dull(), t.digest)
        }).collect();
        std::fs::write(p, rows.join("\n") + "\n").unwrap();
    }
    if let Some(p) = arg("--chart") { std::fs::write(p, chart(r)).unwrap(); }
}
/// Name of a piece of news, with the detail that tells two kinds of it apart.
fn word(f: &Fact) -> String {
    let s = format!("{f:?}");
    let name = s[..s.find([' ', '(']).unwrap_or(s.len())].to_string();
    match f { Fact::ClimeBegan { clime, .. } => format!("{name}-{clime:?}"), Fact::Disaster { peril, .. } | Fact::Havoc { peril, .. } | Fact::Exodus { peril, .. } => format!("{name}-{peril:?}"), _ => name }
}
fn part(r: &[Tale], f: impl Fn(&Tally) -> u32) -> f32 { r.iter().map(|t| f(&t.tally) as f32).sum::<f32>() * 100.0 / r.iter().map(|t| t.tally.deaths as f32).sum::<f32>().max(1.0) }

/// One small chart per world: how many people of every kind lived in every year. All share the same scale.
fn chart(r: &[Tale]) -> String {
    use std::fmt::Write;
    const INK: [&str; 4] = ["#c98f1f", "#c8492f", "#3f9e6e", "#5b86d0"];
    let (cols, pw, ph, gap, left, top) = (6usize, 180.0f32, 104.0f32, 20.0f32, 52.0f32, 78.0f32);
    let rows = r.len().div_ceil(cols);
    let years = r.iter().map(|t| t.end().year).max().unwrap_or(1) as f32;
    let most = r.iter().flat_map(|t| t.years.iter().flat_map(|y| y.people)).max().unwrap_or(1) as f32;
    let step = [500.0f32, 1000.0, 2000.0, 5000.0].into_iter().find(|s| most / s <= 4.0).unwrap_or(10000.0);
    let high = (most / step).ceil() * step;
    let (w, h) = (left + cols as f32 * (pw + gap) + 4.0, top + rows as f32 * (ph + 36.0) + 24.0);
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" font-family=\"system-ui, 'Segoe UI', Helvetica, Arial, sans-serif\">\n<rect width=\"{w}\" height=\"{h}\" rx=\"10\" fill=\"#1a1c22\"/>\n");
    let _ = writeln!(s, "<text x=\"{left}\" y=\"32\" fill=\"#f2ead8\" font-size=\"17\" font-weight=\"600\">Liczebność czterech ludów w {} światach przez {years} lat</text>", r.len());
    for (k, c) in Culture::ALL.iter().enumerate() { let x = left + k as f32 * 104.0; let _ = writeln!(s, "<line x1=\"{x}\" y1=\"52\" x2=\"{}\" y2=\"52\" stroke=\"{}\" stroke-width=\"3\" stroke-linecap=\"round\"/><text x=\"{}\" y=\"56.5\" fill=\"#d9d0bc\" font-size=\"13\">{c:?}</text>", x + 18.0, INK[k], x + 26.0); }
    for (i, t) in r.iter().enumerate() {
        let (x, y) = (left + (i % cols) as f32 * (pw + gap), top + (i / cols) as f32 * (ph + 36.0) + 14.0);
        let _ = writeln!(s, "<text x=\"{x}\" y=\"{}\" fill=\"#b8ae99\" font-size=\"12\">{} · {}</text>", y - 5.0, t.seed, t.land());
        for g in 0..=(high / step) as u32 {
            let v = y + ph - ph * g as f32 * step / high;
            let _ = writeln!(s, "<line x1=\"{x}\" y1=\"{v:.1}\" x2=\"{}\" y2=\"{v:.1}\" stroke=\"#fff\" stroke-opacity=\"{}\"/>", x + pw, if g == 0 { 0.28 } else { 0.08 });
            if i % cols == 0 { let _ = writeln!(s, "<text x=\"{}\" y=\"{:.1}\" fill=\"#8f8674\" font-size=\"11\" text-anchor=\"end\">{}</text>", x - 7.0, v + 4.0, g as f32 * step); }
        }
        if i / cols == rows - 1 || i + cols >= r.len() { for q in [0.0f32, 0.5, 1.0] { let _ = writeln!(s, "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"#8f8674\" font-size=\"11\" text-anchor=\"{}\">{}</text>", x + pw * q, y + ph + 15.0, if q == 0.0 { "start" } else if q == 1.0 { "end" } else { "middle" }, (years * q) as u32); } }
        for (k, ink) in INK.iter().enumerate() {
            let line: Vec<String> = t.years.iter().step_by(4).map(|a| format!("{:.1},{:.1}", x + pw * a.year as f32 / years, y + ph - ph * a.people[k] as f32 / high)).collect();
            let _ = writeln!(s, "<polyline points=\"{}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"1.8\" stroke-linejoin=\"round\"/>", line.join(" "));
        }
    }
    s + "</svg>\n"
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

/// Lights single trees in empty worlds and measures how far each fire gets by itself.
pub fn fires() {
    let mut all: Vec<(usize, u32, Biome)> = vec![];
    for seed in num("--from", 1u64)..=num("--to", 10u64) {
        let map = MapCfg { seed, size: num("--size", 384), shape: Shape::ALL[seed as usize % 5], ..Default::default() };
        let mut w = World::new(WorldCfg { map, name: "Fires".into(), tribes: [0; 4], disasters: 0, newcomers: false });
        let mut rng = Rng::new(seed ^ 0xf1e5);
        for _ in 0..num("--tries", 16) {
            for _ in 0..rng.int(60, 420) { w.tick(); }
            let Some(c) = (0..4000).map(|_| rng.below(w.map.len())).find(|&c| w.map.tree[c] != 0 && w.map.scorch[c] < 60) else { continue };
            if !w.ignite(c, 1.0) { continue; }
            let (biome, from) = (w.map.biome(c), w.tick);
            let mut burnt = vec![false; w.map.len()];
            while !w.burning.is_empty() && w.tick - from < 9000 { for &c in &w.burning { burnt[c as usize] = true; } w.tick(); }
            all.push((burnt.iter().filter(|&&b| b).count(), (w.tick - from) as u32, biome));
        }
    }
    let line = |name: &str, mut v: Vec<(usize, u32)>| {
        if v.is_empty() { return; }
        v.sort_unstable();
        let q = |k: f32| v[((v.len() - 1) as f32 * k) as usize].0;
        println!("{name:9} {:4} fires | cells burnt: median {:5} p75 {:5} p90 {:5} max {:5} mean {:6.0} | ticks mean {:5.0}", v.len(), q(0.5), q(0.75), q(0.9), q(1.0), v.iter().map(|x| x.0).sum::<usize>() as f32 / v.len() as f32, v.iter().map(|x| x.1 as f32).sum::<f32>() / v.len() as f32);
    };
    line("all", all.iter().map(|x| (x.0, x.1)).collect());
    for b in [Biome::Forest, Biome::Taiga, Biome::Jungle, Biome::Savanna, Biome::Steppe, Biome::Meadow, Biome::Swamp] { line(&format!("{b:?}"), all.iter().filter(|x| x.2 == b).map(|x| (x.0, x.1)).collect()); }
}
