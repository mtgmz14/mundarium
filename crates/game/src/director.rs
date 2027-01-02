//! The observer: finds interesting places by itself, flies there and tells in a line what is to be seen.
use crate::gfx::{cam::Camera, whales::Swimmer};
use crate::stage::Stage;
use crate::story::{self, count, epoch, folk, realm, say, t, tell, years};
use crate::ui::Icon;
use glam::{Vec2, vec2};
use mundarium_sim::chronicle::{Entry, Fact};
use mundarium_sim::model::*;
use mundarium_sim::util::{Id, Rng, smooth};
use mundarium_sim::view::*;
use std::collections::VecDeque;

/// What the camera keeps in the middle.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Subject { World, Spot(Vec2), Town(Id), Person(Id), Beast(Id), Party(Id), /** The train of a line. */ Train(Id), Airship(Id), Tornado, /** Whales or dolphins; the number tells which. */ School(u64) }

/// Label under the picture.
#[derive(Clone, Debug)]
pub struct Caption { pub icon: Icon, pub title: String, pub text: String, /** Colours and sign of the state. */ pub arms: Option<(u8, u16)>, pub place: Vec2 }

/// Points at the person or at the party that the line under the picture speaks about.
#[derive(Clone, Copy, Debug)]
pub struct Mark { pub at: Vec2, /** Seconds since the camera came to rest here. */ pub age: f32, pub party: Option<Id> }

#[derive(Clone, Debug)]
struct Shot { subject: Subject, key: u64, at: Vec2, dist: f32, /** How high it stands: the eye looks at the middle of it. */ tall: f32, turn: f32, grow: f32, time: f32, age: f32, weight: f32, pace: f32, caption: Caption, /** Slow time down to look closely. */ slow: bool, wide: u8, /** How much more steeply than usual the eye looks down. */ tilt: f32, proof: Proof, /** A building whose state the caption tells. */ site: Option<Id>, way: Way }
/// Height of a great work, as tall as they come.
const GIANT: f32 = 7.0;
/// How the camera walks round a house that has come between it and a person: seconds until it looks again, where it wants to go, and how fast it goes now.
#[derive(Clone, Copy, Debug, Default)]
struct Way { look: f32, want: f32, go: f32 }

/// What has to be in the picture for the line under it to be true.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Proof { Nothing, Fire(Vec2), Fight(Id), Party(Id), Wild(Id), /** Somebody who can be seen. */ Out(Id), /** A calamity or what it has left behind. */ Peril(Vec2) }
impl Proof {
    /// What to call it when it has just ended.
    fn after(self) -> Option<&'static str> { match self { Proof::Fire(_) => Some(t("Po pożarze", "After the fire")), Proof::Fight(_) => Some(t("Po bitwie", "After the battle")), _ => None } }
    fn holds(self, s: &Stage) -> bool {
        let Some(f) = s.frame() else { return true };
        match self {
            Proof::Nothing => true,
            // A house burns on for a while after the ground around it has gone out.
            Proof::Fire(p) => flames(s, f, p) >= 3 || f.buildings.iter().any(|b| b.burning && b.ruin == 0 && b.pos.distance_squared(p) < 11.0 * 11.0),
            Proof::Fight(id) => f.parties.iter().any(|p| p.id == id && p.fighting),
            Proof::Party(id) => f.parties.iter().any(|p| p.id == id && gathered(p)),
            Proof::Peril(p) => f.hazards.iter().any(|h| h.pos().distance(p) < 40.0) || flames(s, f, p) >= 3 || !lonely(s, f, p),
            Proof::Out(id) => f.people.iter().find(|p| p.id == id).is_some_and(up),
            Proof::Wild(id) => f.beasts.iter().find(|b| b.id == id).is_some_and(|b| in_the_wild(f, b.pos)),
        }
    }
}
/// What is told of a building site, or of what has become of it: the line under the picture goes on with the work.
fn progress(b: &BuildingView, town: Option<&TownView>) -> String {
    let p = ((b.done * 100.0).floor()).min(99.0);
    match (b.done < 1.0, town.map(|t| &t.name)) {
        (true, Some(n)) => say!("{n} · w budowie, {p}%", "{n} · under construction, {p}%"),
        (true, None) => say!("w budowie, {p}%", "under construction, {p}%"),
        (false, Some(n)) => n.clone(),
        (false, None) => String::new(),
    }
}
/// Burning cells around a place.
fn flames(s: &Stage, f: &Frame, p: Vec2) -> usize { let w = s.ground.map.w; f.fires.iter().filter(|c| { let c = c.0 as usize; vec2((c % w) as f32, (c / w) as f32).distance_squared(p) < 6.5 * 6.5 }).count() }
/// The open sea far from any town, where nothing is left to be seen a moment later.
fn lonely(s: &Stage, f: &Frame, p: Vec2) -> bool { let m = &s.ground.map; m.depth(m.cell(p)) > 0.8 && f.towns.iter().all(|t| t.pos.distance(p) > t.radius + 24.0) }
/// Enough of them walk together for a picture of a journey.
fn gathered(p: &PartyView) -> bool { p.close > 0 && p.close as u32 * 5 >= p.n.min(20) as u32 * 2 }
/// Neither asleep nor behind a wall: a roof with somebody under it is no picture of a person.
fn up(p: &PersonView) -> bool { p.flags & pf::INSIDE == 0 && p.plan != Plan::Sleep && !matches!(p.act, Act::Lie | Act::Fall) }
/// How many times faster or slower than the player asked (`chosen`) time should run. What is worth a close look would be over
/// in a second at ten times the speed, and quiet years of a slow world may pass a little faster.
fn haste(chosen: f32, slow: bool) -> f32 { if slow { (2.0 / chosen).min(1.0) } else { (5.0 / chosen).clamp(1.0, 2.4) } }
/// In a field or at its edge.
fn farmland(s: &Stage, p: Vec2) -> bool { let m = &s.ground.map; let c = m.cell(p); m.crop[c] > 0 || m.neighbors4(c).any(|n| m.crop[n] > 0) }
fn in_the_wild(f: &Frame, p: Vec2) -> bool { f.towns.iter().all(|t| t.pos.distance(p) > t.radius + 3.0) }

struct Fresh { entry: Entry, born: f32, shown: bool }
/// What was shown and when; the sign of the caption tells the kind of picture.
struct Seen { key: u64, sign: Icon, at: Vec2, when: f32 }

pub struct Director {
    shot: Option<Shot>,
    fresh: Vec<Fresh>,
    recent: VecDeque<Seen>,
    clock: f32,
    think: f32,
    last_world: f32, last_wide: u8,
    rng: Rng,
    news: usize,
    /// Speed of time wanted by the observer.
    pub tempo: f32,
    /// The camera has arrived, and the line under the picture speaks about what is in it.
    there: bool, /** At least half of the way is done. */ near: bool, since: f32,
    /// What was to be seen here until just now, and what it was called: a house may catch fire again.
    ended: Option<(Proof, String)>,
    /// How far to the right of the middle things are shown, as a part of the width of the window: the title covers the left side.
    pub aside: f32,
}

fn key(a: u64, b: u64) -> u64 { a << 40 ^ b.wrapping_mul(0x9e37_79b9) }
fn place_key(p: Vec2) -> u64 { key(1, (p.x / 14.0) as u64 * 1000 + (p.y / 14.0) as u64) }

impl Director {
    pub fn new(seed: u64) -> Director { Director { shot: None, fresh: vec![], recent: VecDeque::new(), clock: 0.0, think: 0.0, last_world: -1e3, last_wide: 0, rng: Rng::new(seed), news: 0, tempo: 1.0, there: false, near: false, since: 0.0, ended: None, aside: 0.0 } }
    /// Starts from the present view when the player hands the camera over.
    pub fn begin(&mut self, s: &Stage) { self.shot = None; self.think = 0.0; self.news = s.news.len(); self.fresh.clear(); self.tempo = 1.0; self.there = false; self.near = false; self.ended = None; }
    /// The first picture behind the title: a great town at once, without a flight from far away. The largest one is not taken
    /// every time, or every evening would begin the same way.
    pub fn open(&mut self, s: &mut Stage) {
        self.begin(s);
        let all = self.weigh(s);
        let Some(f) = s.frame() else { return };
        let g = &s.ground.map;
        let charm = |k: &Shot, luck: f32| {
            let Some(t) = f.towns.iter().find(|t| k.subject == Subject::Town(t.id)) else { return f32::MIN };
            // A shore or a river belongs to the picture, but not a sea around a few huts, nor a wood that hides them.
            let share = |r: f32, is: &dyn Fn(usize) -> bool| { let d = g.disc(t.pos, r); d.iter().filter(|c| is(c.0)).count() as f32 / d.len().max(1) as f32 };
            let (wet, wood) = (share(t.radius * 1.7 + 6.0, &|c| g.depth(c) > 0.3), share(t.radius, &|c| g.tree[c] != 0));
            (t.people as f32).max(1.0).ln() * 5.0 + smooth(0.02, 0.22, wet) * 5.0 - smooth(0.45, 0.75, wet) * 5.0 - smooth(0.12, 0.40, wood) * 8.0 + luck * 6.0
        };
        let scored: Vec<(f32, Shot)> = all.into_iter().map(|k| (charm(&k, self.rng.f()), k)).collect();
        let Some((v, k)) = scored.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) else { return };
        if v == f32::MIN { return; }
        self.cut_to(s, Shot { time: 24.0, ..k });
        if let Some(f) = s.flight.take() { s.cam = f.goal().0; s.want = s.cam; }
    }
    /// Where the camera has to look so that `at` stands in the middle of what is free of the title.
    fn aim(&self, s: &Stage, at: Vec2, dist: f32, yaw: f32) -> Vec2 { at - vec2(yaw.cos(), yaw.sin()) * self.aside * dist * s.view.size.x / s.view.scale }
    /// Nothing while the camera is on its way: a line about one place under a picture of another would be a lie.
    /// Halfway there it already says where the journey goes: a long way over the sea without a word looks like a mistake.
    pub fn caption(&self) -> Option<&Caption> { self.shot.as_ref().filter(|_| self.there || self.near).map(|s| &s.caption) }
    /// Who is meant by the line under the picture, as long as anybody is there to be pointed at.
    pub fn mark(&self, s: &Stage) -> Option<Mark> {
        let (k, f) = (self.shot.as_ref().filter(|_| self.there)?, s.frame()?);
        let party = match k.subject {
            Subject::Person(i) => { if !f.people.iter().any(|p| p.id == i && p.flags & pf::INSIDE == 0) { return None; } None }
            Subject::Party(i) => Some(f.parties.iter().find(|p| p.id == i && p.close > 0)?.id),
            _ => return None,
        };
        Some(Mark { at: k.at, age: self.since, party })
    }
    pub fn age(&self) -> f32 { self.shot.as_ref().map_or(0.0, |s| s.age) }
    pub fn left(&self) -> f32 { self.shot.as_ref().map_or(0.0, |s| s.time - s.age) }
    /// Whose details the simulation should send along.
    pub fn focus(&self) -> Focus { match self.shot.as_ref().map(|s| s.subject) { Some(Subject::Person(i)) => Focus::Person(i), Some(Subject::Beast(i)) => Focus::Beast(i), _ => Focus::None } }
    /// Moves on to something else at once.
    pub fn skip(&mut self) { if let Some(s) = &mut self.shot { s.time = 0.0; s.weight = 0.0; } self.think = 0.0; }

    /// Leads the camera. `moving` is false while time stands still, `chosen` the speed that the player has set.
    pub fn step(&mut self, s: &mut Stage, dt: f32, moving: bool, chosen: f32) {
        self.clock += dt;
        // News may have been cut from the front of the list.
        if self.news > s.news.len() { self.news = s.news.len(); }
        for e in &s.news[self.news..] { if e.weight >= 2 && moving && s.just_now(e) { self.fresh.push(Fresh { entry: e.clone(), born: self.clock, shown: false }); } }
        self.news = s.news.len();
        let now = self.clock;
        // When time runs fast, news grows old in seconds. Great things may still be shown after a year or two.
        let year = s.frame().map_or(0, |f| f.tick);
        self.fresh.retain(|f| now - f.born < 40.0 && !f.shown && year.saturating_sub(f.entry.tick) < YEAR * if f.entry.weight >= 4 { 2 } else { 1 });
        self.recent.retain(|r| now - r.when < 420.0);

        self.lead(s, dt);
        self.there |= s.flight.as_ref().is_none_or(|f| f.left() < 0.10);
        self.near |= s.flight.as_ref().is_none_or(|f| f.left() < 0.55);
        self.since = if self.there { self.since + dt } else { 0.0 };
        if let Some(k) = &mut self.shot && let Some((proof, title)) = self.ended.take_if(|(p, _)| p.holds(s)) { (k.proof, k.caption.title) = (proof, title); }
        if let Some(k) = &mut self.shot && !k.proof.holds(s) {
            // Too late: whatever was to be seen there is over. Still on the way, the camera turns to something else at once.
            // The line under the picture must not speak of flames when there are none.
            if self.there { k.time = k.time.min(k.age + 3.0); if let Some(t) = k.proof.after() { self.ended = Some((k.proof, std::mem::replace(&mut k.caption.title, t.into()))); } } else { k.time = 0.0; k.weight = 0.0; self.think = 0.0; }
            k.proof = Proof::Nothing;
        }
        // Trees make room for a figure or a small scene, not for a view over a town.
        let of = self.shot.as_ref().filter(|k| k.dist < 34.0 && !matches!(k.subject, Subject::Town(_) | Subject::World)).map(|k| {
            // Many need more room than one.
            let crowd = match k.subject { Subject::Party(i) => s.frame().and_then(|f| f.parties.iter().find(|p| p.id == i)).map_or(0, |p| p.close), _ => 1 };
            (k.at, ((crowd as f32).sqrt() * 0.62 - 0.62).clamp(0.0, 5.0))
        });
        s.clear_view(of, dt);
        let want = haste(chosen.max(1.0), self.shot.as_ref().is_some_and(|k| k.slow));
        self.tempo += (want - self.tempo) * (1.0 - (-dt * 1.6).exp());
        if (self.tempo - want).abs() < 0.02 { self.tempo = want; }
        self.think -= dt;
        let over = self.shot.as_ref().is_none_or(|k| k.age >= k.time);
        if self.think > 0.0 && !over { return; }
        self.think = 0.7;
        let (weight, age) = self.shot.as_ref().map_or((0.0, 1e3), |k| (k.weight * smooth(1.6, 0.6, k.age / k.time.max(1.0)), k.age));
        let Some(best) = self.choose(s) else { return };
        // A strong event may interrupt a calm picture, but nobody likes a restless camera.
        if over || (best.weight > weight + 26.0 && age > 5.0) { self.cut_to(s, best); }
    }

    fn cut_to(&mut self, s: &mut Stage, mut k: Shot) {
        self.ended = None;
        self.recent.push_back(Seen { key: k.key, sign: k.caption.icon, at: k.at, when: self.clock });
        if k.subject == Subject::World { self.last_world = self.clock; }
        self.last_wide = k.wide;
        // In a small window the camera comes closer, or people would be specks of two or three points.
        let small = (s.view.size.y / 900.0).clamp(0.2, 1.0);
        match k.subject { Subject::World => {} Subject::Town(_) => k.dist *= small.powf(0.15), _ if k.tall > 0.0 => {} _ if k.dist < 60.0 => k.dist = (k.dist * small.powf(0.35)).max(Camera::NEAR), _ => {} }
        // Whatever happened here has now been seen.
        for f in &mut self.fresh { if f.entry.pos.distance(k.at) < 12.0 { f.shown = true; } }
        let yaw = s.cam.yaw * 0.6 + (self.rng.f() - 0.5) * 0.9 * (1.0 - smooth(120.0, 400.0, k.dist));
        // In a wood or between houses the eye looks down more steeply, or it would see nothing but crowns and roofs.
        if k.dist < 34.0 && let Some(f) = s.frame() {
            let g = &s.ground.map;
            let near = g.disc(k.at, 3.4);
            let trees = near.iter().filter(|c| g.tree[c.0] != 0).count() as f32 / near.len().max(1) as f32;
            let houses = f.buildings.iter().filter(|b| b.pos.distance(k.at) < 4.0).count() as f32;
            k.tilt = (0.46 * smooth(0.05, 0.30, trees)).max(0.30 * smooth(0.0, 4.0, houses));
        }
        // From the side where no mountain stands in the way, if that is not too far round.
        // The same goes for the houses around a small scene.
        let blind = |turn: f32| {
            let c = Camera { at: k.at, dist: k.dist, yaw: yaw + turn, tilt: k.tilt, rise: 0.0, over: 0.0, ..s.cam };
            c.hidden(&s.ground) + if k.dist < 24.0 { s.behind(&c) * 1.6 } else { 0.0 } + turn.abs() * 0.16
        };
        let yaw = yaw + [0.0, 0.45, -0.45, 0.9, -0.9, 1.4, -1.4].into_iter().min_by(|a, b| blind(*a).total_cmp(&blind(*b))).unwrap_or(0.0);
        (self.there, self.near) = (false, false);
        s.fly_over(self.aim(s, k.at, k.dist, yaw), k.dist, yaw, k.tilt, k.tall * 0.44, k.pace);
        self.shot = Some(k);
    }

    /// Slow movement that keeps a still picture alive.
    fn lead(&mut self, s: &mut Stage, dt: f32) {
        let Some(mut k) = self.shot.take() else { return };
        self.stay(s, &mut k, dt);
        self.shot = Some(k);
    }
    fn stay(&self, s: &mut Stage, k: &mut Shot, dt: f32) {
        // The way there is a part of the picture, but the place itself should be seen long enough.
        k.age += dt * if s.flight.is_some() { 0.6 } else { 1.0 };
        let at = match k.subject {
            Subject::World | Subject::Spot(_) => Some(k.at),
            Subject::Town(i) => s.town(i).map(|t| t.pos.lerp(k.at, 0.5)),
            Subject::Person(i) => s.place(Focus::Person(i)),
            Subject::Beast(i) => s.place(Focus::Beast(i)),
            Subject::Train(i) => s.goes(Focus::Line(i)),
            Subject::Airship(i) => s.place(Focus::Airship(i)),
            Subject::Party(i) => s.frame().and_then(|f| f.parties.iter().find(|p| p.id == i)).map(|p| p.heart),
            Subject::School(i) => s.school(i),
            Subject::Tornado => s.frame().and_then(|f| f.hazards.iter().find_map(|h| if let Hazard::Tornado { pos, .. } = h { Some(*pos) } else { None })),
        };
        match at {
            // People join a party and leave it, and its middle jumps a little every time.
            Some(p) if matches!(k.subject, Subject::Party(_)) && p.distance(k.at) < 6.0 => k.at = k.at.lerp(p, 1.0 - (-dt * 5.0).exp()),
            Some(p) => k.at = p,
            None => k.time = k.time.min(k.age + 2.5),
        }
        // So does the line about a building: nobody is told that a house is half done which stands there finished.
        if let Some(i) = k.site {
            match s.frame().and_then(|f| f.buildings.iter().find(|b| b.id == i && b.ruin == 0)) { Some(b) => k.caption.text = progress(b, s.town_at(b.pos, 40.0)), None => { k.time = k.time.min(k.age + 2.5); k.site = None; } }
        }
        // The line about a person follows what the person does.
        if let (Subject::Person(i), Some(Detail::Person(d))) = (k.subject, s.frame().map(|f| &f.detail)) { if d.id == i { k.caption = portrait(d, k.at); } }
        if let Some(c) = s.flight.as_ref().map(|f| f.goal().0) { let p = self.aim(s, k.at, c.dist, c.yaw); if let Some(f) = &mut s.flight { f.follow(p); } return; }
        let ease = smooth(0.0, 2.5, k.age);
        if let Subject::Person(_) = k.subject {
            k.way.look -= dt;
            if k.way.look <= 0.0 {
                k.way.look = 0.4;
                let hides = |turn: f32| s.behind(&Camera { at: k.at, yaw: s.cam.yaw + turn, ..s.cam }) > 0.04;
                let side = if hides(0.0) { [0.3, -0.3, 0.6, -0.6, 0.9, -0.9, 1.3, -1.3, 1.7, -1.7].into_iter().find(|t| !hides(*t)) } else { None };
                k.way.want = side.map_or(0.0, |t| f32::signum(t) * 0.30);
                // And it does not turn back afterwards.
                if side.is_some() { k.turn = k.turn.abs().copysign(k.way.want); }
            }
            k.way.go += (k.way.want - k.way.go) * (1.0 - (-dt * 1.4).exp());
        }
        let at = self.aim(s, k.at, s.want.dist, s.want.yaw);
        // An airship rises and sinks on its way.
        if let Subject::Airship(i) = k.subject { let high = s.lofty(Focus::Airship(i)); s.want.chest += (high * 0.8 - s.want.chest) * (dt * 0.8).min(1.0); }
        let w = &mut s.want;
        // Whoever walks through the picture should stay in the middle of it.
        let keen = if matches!(k.subject, Subject::Person(_) | Subject::Beast(_) | Subject::Party(_) | Subject::Train(_) | Subject::Airship(_) | Subject::Tornado) { 2.8 } else if matches!(k.subject, Subject::School(_)) { 0.5 } else { 1.2 };
        w.at = w.at.lerp(at, 1.0 - (-dt * keen).exp());
        w.yaw += (k.turn + k.way.go) * dt * ease;
        w.dist = (w.dist * (k.grow * dt * ease).exp()).clamp(Camera::NEAR, w.farthest());
        w.tilt += (k.tilt - w.tilt) * (dt * 0.5).min(1.0);
    }

    fn choose(&mut self, s: &Stage) -> Option<Shot> { self.weigh(s).into_iter().max_by(|a, b| a.weight.total_cmp(&b.weight)) }
    /// Weighs everything that could be shown now.
    fn weigh(&mut self, s: &Stage) -> Vec<Shot> {
        let Some(f) = s.frame() else { return vec![] };
        let mut all: Vec<Shot> = vec![];
        let r = &mut self.rng;
        let big = s.cam.size.max_element();
        let swing = |r: &mut Rng, v: f32| if r.chance(0.5) { v } else { -v };
        let arms = |id: Id| f.states.iter().find(|x| x.id == id).map(|x| (x.hue, x.emblem));
        let still = Shot { subject: Subject::World, key: 0, at: Vec2::ZERO, dist: 60.0, tall: 0.0, turn: 0.0, grow: 0.0, time: 12.0, age: 0.0, weight: 0.0, pace: 0.8, caption: Caption { icon: Icon::Globe, title: String::new(), text: String::new(), arms: None, place: Vec2::ZERO }, slow: false, wide: 1, tilt: 0.0, proof: Proof::Nothing, site: None, way: Way::default() };

        // What has just happened
        for e in &self.fresh {
            let e = (&e.entry, self.clock - e.born);
            let (icon, title) = tell(e.0);
            let (dist, extra, slow) = match &e.0.fact {
                Fact::Battle { .. } | Fact::TownSacked { .. } => (30.0, 10.0, true),
                Fact::TownTaken { .. } | Fact::Raid { .. } => (34.0, 4.0, true),
                Fact::Disaster { .. } | Fact::Havoc { .. } | Fact::Eruption { .. } => (46.0, 16.0, true),
                Fact::War { .. } | Fact::Peace { .. } | Fact::Alliance { .. } | Fact::AllianceBroken { .. } | Fact::United { .. } | Fact::Split { .. } => (120.0, 2.0, false),
                Fact::Epoch { .. } | Fact::DarkAge { .. } | Fact::StateFell { .. } => (62.0, 4.0, false),
                Fact::TownFounded { .. } | Fact::Arrival { .. } | Fact::Newcomers { .. } | Fact::TownMoved { .. } | Fact::SeatMoved { .. } | Fact::Seceded { .. } => (24.0, 6.0, false),
                Fact::Contact { .. } | Fact::Idea { .. } => (24.0, 2.0, false),
                // People gather in the square.
                Fact::Revolt { .. } | Fact::TownFreed { .. } | Fact::Coup { .. } => (21.0, 8.0, true),
                Fact::Crowned { .. } | Fact::LeaderDied { .. } | Fact::Genius { .. } | Fact::Miracle { .. } => (26.0, -4.0, false),
                Fact::PlagueBegan { .. } | Fact::Famine { .. } | Fact::Exodus { .. } => (32.0, 4.0, false),
                Fact::WonderDone { .. } => (19.0, 12.0, true),
                Fact::RailOpened { .. } => (20.0, 12.0, true),
                Fact::TrainLost { .. } => (22.0, 10.0, true),
                Fact::AirshipFlew { .. } => (30.0, 12.0, true),
                Fact::AirshipLost { .. } => (26.0, 14.0, true),
                Fact::AirRaid { .. } => (34.0, 14.0, true),
                Fact::WonderBegun { .. } | Fact::WonderLost { .. } => (21.0, 4.0, false),
                Fact::First { .. } | Fact::FirstHarvest { .. } => (19.0, 4.0, false),
                Fact::FirstChild { .. } => (15.0, 4.0, false),
                Fact::FamineEnded { .. } => (28.0, 0.0, false),
                Fact::DroughtBegan { .. } | Fact::DroughtEnded { .. } => (50.0, 4.0, false),
                // Something that touches everybody is shown from above.
                Fact::ClimeBegan { .. } | Fact::ClimeEnded { .. } | Fact::Crowd { .. } | Fact::Waned { .. } => (150.0, 0.0, false),
                _ => (44.0, 0.0, false),
            };
            let mut w = [0.0, 8.0, 24.0, 46.0, 72.0, 100.0][e.0.weight.min(5) as usize] + extra - e.1 * if slow { 2.2 } else { 1.0 } - f.tick.saturating_sub(e.0.tick) as f32 / YEAR as f32 * 12.0;
            // A battle that is over is told through those who fought it. An empty field says nothing.
            let men = if matches!(e.0.fact, Fact::Battle { .. }) { f.parties.iter().filter(|p| p.heart.distance(e.0.pos) < 16.0 && gathered(p)).max_by_key(|p| p.close) } else { None };
            if matches!(e.0.fact, Fact::Battle { .. }) && men.is_none() { w -= 60.0; }
            if matches!(e.0.fact, Fact::Disaster { .. } | Fact::Havoc { .. } | Fact::Eruption { .. }) && lonely(s, f, e.0.pos) { w -= 60.0; }
            // Two who meet have to be there, both of them. A street like any other is no picture of it.
            if matches!(e.0.fact, Fact::Contact { .. }) { let mut hues = f.people.iter().filter(|p| up(p) && p.hue != 255 && p.pos.distance_squared(e.0.pos) < 81.0).map(|p| p.hue); let one = hues.next(); if !hues.any(|h| Some(h) != one) { w -= 60.0; } }
            let (subject, dist) = men.map_or((Subject::Spot(e.0.pos), dist), |p| (Subject::Party(p.id), 21.0));
            let tall = if matches!(e.0.fact, Fact::WonderDone { .. } | Fact::WonderBegun { .. }) { GIANT } else { 0.0 };
            all.push(Shot { subject, key: place_key(e.0.pos), at: men.map_or(e.0.pos, |p| p.heart), dist, tall, turn: swing(r, 0.022), grow: -0.012, time: 10.0 + e.0.weight as f32, weight: w, pace: 1.0, caption: Caption { icon, title, text: story::year(1 + (e.0.tick / YEAR) as u32), arms: arms(e.0.state), place: e.0.pos }, slow, wide: (dist > 90.0) as u8 + 1, ..still.clone() });
        }
        // What is going on
        let near = |p: Vec2| s.town_at(p, 60.0).map(|t| { let n = &t.name; say!("Najbliżej: {n}", "Near {n}") }).unwrap_or_default();
        for h in &f.hazards {
            let (p, icon, name, dist, w) = match h {
                Hazard::Tornado { pos, .. } => (*pos, Icon::Tornado, t("Tornado", "Tornado"), 34.0, 92.0),
                Hazard::Volcano { pos, erupt, r, .. } if *erupt > 0 => (*pos, Icon::Volcano, t("Wulkan wybucha", "The volcano erupts"), 46.0 + r * 2.0, 84.0),
                Hazard::Blast { pos, atom: true, r, .. } => (*pos, Icon::Atom, t("Wybuch atomowy", "Atomic blast"), 60.0 + r * 2.2, 130.0),
                Hazard::Meteor { pos, r, .. } => (*pos, Icon::Meteor, t("Nadlatuje meteoryt", "A meteorite is coming"), 46.0 + r * 2.0, 125.0),
                Hazard::Wave { pos, .. } => (*pos, Icon::Flood, t("Fala nadciąga na brzeg", "A wave heads for the shore"), 90.0, 90.0),
                Hazard::Surge { pos, r, .. } => (*pos, Icon::Flood, t("Powódź", "A flood"), 30.0 + r * 2.0, 86.0),
                // Lasts for a year or two: worth a look now and then, seen from its nearest town.
                Hazard::Drought { pos, r, age, .. } if *age > 200 => (f.towns.iter().map(|t| t.pos).filter(|p| p.distance(*pos) < *r).min_by(|a, b| a.distance_squared(*pos).total_cmp(&b.distance_squared(*pos))).unwrap_or(*pos), Icon::Drought, t("Susza", "Drought"), 38.0, 27.0),
                Hazard::Quake { pos, .. } => (*pos, Icon::Quake, t("Ziemia drży", "The earth shakes"), 60.0, 88.0),
                _ => continue,
            };
            let (subject, tall) = match h { Hazard::Tornado { .. } => (Subject::Tornado, 9.0), Hazard::Volcano { .. } => (Subject::Spot(p), 8.0), _ => (Subject::Spot(p), 0.0) };
            let w = if lonely(s, f, p) { w * 0.4 } else { w };
            all.push(Shot { subject, proof: Proof::Peril(p), key: key(2, place_key(p)), at: p, dist, tall, turn: swing(r, 0.03), time: 15.0, weight: w, pace: 2.0, caption: Caption { icon, title: name.into(), text: near(p), arms: None, place: p }, slow: !matches!(h, Hazard::Drought { .. }), wide: 1, ..still.clone() });
        }
        for p in f.parties.iter().filter(|p| gathered(p)) {
            let name = f.states.iter().find(|x| x.id == p.state).map(|x| realm(x.culture, &x.name)).unwrap_or_default();
            let n = folk(p.n as u64);
            // They have arrived once they stand between the houses of somebody else.
            let houses = f.buildings.iter().filter(|b| b.ruin == 0 && !b.kind.barrier() && b.pos.distance_squared(p.heart) < 81.0).count();
            let inside = houses > 2 && f.towns.iter().any(|t| t.state != p.state && t.people > 0 && t.pos.distance(p.heart) < t.radius * 0.9);
            // Those who are still at home have only just taken up their arms.
            let home = f.towns.iter().any(|t| t.state == p.state && t.people > 0 && t.pos.distance(p.heart) < t.radius * 1.1);
            // It takes two to make a battle: those who beat against a wall or look for somebody who has run away do not fight one.
            let foes = f.people.iter().filter(|x| x.hue != p.hue && x.flags & pf::INSIDE == 0 && (x.plan == Plan::Fight || x.flags & pf::PARTY != 0) && x.pos.distance_squared(p.heart) < 196.0).count();
            let battle = p.fighting && foes > 1;
            let (icon, title, w) = match p.errand {
                // A handful of people with sticks is worth a look, but not every time.
                _ if battle => (Icon::Swords, t("Trwa bitwa", "A battle rages"), 32.0 + 26.0 * smooth(6.0, 24.0, p.n as f32) + p.n as f32 * 0.5),
                Errand::Conquer if p.ready && home => (Icon::Swords, t("Armia wyrusza w pole", "An army sets out"), 32.0 + p.n as f32 * 0.4),
                Errand::Conquer if p.ready && inside => (Icon::Swords, t("Armia wkracza do osady", "An army enters the town"), 40.0 + p.n as f32 * 0.4),
                Errand::Conquer if p.ready => (Icon::Swords, t("Armia w marszu", "An army on the march"), 34.0 + p.n as f32 * 0.4),
                Errand::Raid if p.ready && inside => (Icon::Beast, t("Najeźdźcy plądrują osadę", "Raiders plunder the town"), 38.0),
                Errand::Raid if p.ready && home => (Icon::Beast, t("Wojownicy ruszają po łupy", "Warriors set out for plunder"), 27.0),
                Errand::Raid if p.ready => (Icon::Beast, t("Najeźdźcy w drodze", "Raiders on their way"), 30.0),
                Errand::Settle if p.ready => (Icon::Town, t("Osadnicy szukają nowego domu", "Settlers look for a new home"), 32.0),
                Errand::Refuge => (Icon::People, t("Uchodźcy szukają schronienia", "Refugees seek shelter"), 34.0),
                Errand::Scout if p.ready => (Icon::Person, t("Zwiadowcy szukają obcych ludów", "Scouts look for other peoples"), 20.0),
                Errand::Move if p.ready => (Icon::Tazgar, t("Obóz wędruje na nowe pastwiska", "The camp moves to new pastures"), 30.0),
                _ => continue,
            };
            all.push(Shot { subject: Subject::Party(p.id), key: key(3, p.id.0 as u64), at: p.heart, dist: if battle { 15.0 + (p.n as f32).min(60.0) * 0.14 } else { 22.0 }, turn: swing(r, 0.035), time: 14.0, weight: w - if battle { 0.0 } else { f.night * 9.0 }, proof: if battle { Proof::Fight(p.id) } else { Proof::Party(p.id) }, pace: 1.0, caption: Caption { icon, title: title.into(), text: if name.is_empty() { n } else { format!("{name} · {n}") }, arms: arms(p.state), place: p.heart }, slow: true, wide: 0, ..still.clone() });
        }
        // Fires that reach houses.
        if f.fires.len() > 5 {
            let cell = |c: usize| { let w = s.ground.map.w; vec2((c % w) as f32 + 0.5, (c / w) as f32 + 0.5) };
            // The heart of the fire: of a few places the one with the most flames around, houses counting double.
            let best = (0..10).map(|_| cell(f.fires[r.below(f.fires.len())].0 as usize)).map(|p| { let close = f.towns.iter().any(|t| t.pos.distance(p) < t.radius + 4.0); (flames(s, f, p) * if close { 2 } else { 1 }, close, p) }).max_by_key(|x| x.0);
            if let Some((n, close, p)) = best && n >= 6 {
                all.push(Shot { subject: Subject::Spot(p), key: key(4, place_key(p)), at: p, dist: 23.0, turn: swing(r, 0.02), time: 12.0, weight: 32.0 + (n as f32).sqrt() * 2.0 + if close { 14.0 } else { 0.0 }, caption: Caption { icon: Icon::Fire, title: t("Pożar", "Fire").into(), text: near(p), arms: None, place: p }, slow: true, proof: Proof::Fire(p), ..still.clone() });
            }
        }

        // Everyday life
        let biggest = f.towns.iter().map(|t| t.people).max().unwrap_or(0);
        for tw in &f.towns {
            let state = f.states.iter().find(|x| x.id == tw.state);
            let mut line = vec![folk(tw.people as u64)];
            if tw.capital { line.push(state.map(|x| { let n = realm(x.culture, &x.name); say!("stolica: {n}", "capital of {n}") }).unwrap_or_default()); } else if let Some(x) = state { line.push(realm(x.culture, &x.name)); }
            if tw.people == biggest && biggest >= 80 && f.towns.len() > 3 { line.push(t("największe miasto świata", "the largest town in the world").into()); }
            if tw.famine { line.push(t("głoduje", "starving").into()); } else if tw.sick { line.push(t("trwa zaraza", "struck by plague").into()); } else if tw.held { line.push(t("pod obcą władzą", "under foreign rule").into()); }
            let caption = Caption { icon: Icon::Town, title: tw.name.clone(), text: line.join(" · "), arms: arms(tw.state), place: tw.pos };
            let size = (tw.people as f32).max(1.0).ln() * 2.2;
            let glow = if f.night > 0.5 { 2.0 + tw.epoch as f32 * 1.5 } else { 0.0 };
            let trouble = if tw.famine || tw.sick { 8.0 } else { 0.0 };
            // From above the roofs, or down in the street.
            all.push(Shot { subject: Subject::Town(tw.id), key: key(5, tw.id.0 as u64), at: tw.pos, dist: (tw.radius * 3.6 + 16.0).clamp(24.0, 72.0), turn: swing(r, 0.020), grow: swing(r, 0.006), time: 15.0, weight: 9.0 + size + glow + trouble + if tw.capital { 3.0 } else { 0.0 } + r.f() * 9.0, caption: caption.clone(), wide: 1, ..still.clone() });
            if tw.people > 14 { let a = r.f() * std::f32::consts::TAU; let at = tw.pos + vec2(a.cos(), a.sin()) * tw.radius * 0.35 * r.f(); all.push(Shot { subject: Subject::Spot(at), key: key(6, tw.id.0 as u64), at, dist: 13.0 + r.f() * 5.0, turn: swing(r, 0.028), grow: 0.01, time: 14.0, weight: 8.0 + size + trouble + r.f() * 9.0 - f.night * 3.0, caption, wide: 0, ..still.clone() }); }
        }
        // Houses going up and people in the fields: what there is most to see of while a world is young.
        let fresh = 7.0 * smooth(45.0, 12.0, f.tick as f32 / YEAR as f32) - f.night * 10.0;
        let crew = |p: Vec2, far: f32, act: Act| f.people.iter().filter(|x| x.act == act && x.flags & pf::INSIDE == 0 && x.pos.distance_squared(p) < far * far).count();
        let sites: Vec<&BuildingView> = f.buildings.iter().filter(|b| b.ruin == 0 && (0.08..0.9).contains(&b.done) && !b.kind.barrier() && b.kind != Kind::Wonder).collect();
        for _ in 0..sites.len().min(4) {
            let b = sites[r.below(sites.len())];
            let n = crew(b.pos, b.kind.half() + 1.6, Act::Hammer);
            let Some(town) = s.town_at(b.pos, 30.0) else { continue };
            if n == 0 { continue; }
            all.push(Shot { subject: Subject::Spot(b.pos), site: Some(b.id), key: key(15, b.id.0 as u64), at: b.pos, dist: 11.0 + b.kind.half() * 2.5 + 2.0 * r.f(), turn: swing(r, 0.030), time: 14.0, weight: 11.0 + fresh + (n as f32).min(4.0) + if b.kind == Kind::House { 0.0 } else { 3.0 } + r.f() * 9.0, caption: Caption { icon: Icon::Tools, title: story::building(b.kind, b.culture, b.epoch).into(), text: progress(b, Some(town)), arms: arms(town.state), place: b.pos }, slow: true, wide: 0, ..still.clone() });
        }
        for _ in 0..f.people.len().min(40) {
            let x = &f.people[r.below(f.people.len())];
            // Herdsmen and those who pick berries bend down in the same way.
            if x.act != Act::Hoe || x.flags & pf::INSIDE != 0 || !farmland(s, x.pos) { continue; }
            let n = f.people.iter().filter(|o| o.act == Act::Hoe && o.flags & pf::INSIDE == 0 && o.pos.distance_squared(x.pos) < 36.0 && farmland(s, o.pos)).count();
            let Some(town) = s.town_at(x.pos, 40.0).filter(|_| n >= 3) else { continue };
            let (name, who) = (&town.name, count(n as u64, ["osoba", "osoby", "osób"], ["person", "people"]));
            all.push(Shot { subject: Subject::Spot(x.pos), key: key(16, town.id.0 as u64), at: x.pos, dist: 14.0 + 4.0 * r.f(), turn: swing(r, 0.026), time: 14.0, weight: 10.0 + fresh + (n as f32).min(8.0) * 0.5 + r.f() * 9.0, caption: Caption { icon: Icon::Harvest, title: t("Praca w polu", "Work in the fields").into(), text: format!("{name} · {who}"), arms: arms(town.state), place: x.pos }, slow: true, wide: 0, ..still.clone() });
        }
        // Great works, standing or growing.
        for b in f.buildings.iter().filter(|b| b.kind == Kind::Wonder && b.ruin == 0) {
            let town = s.town_at(b.pos, 40.0);
            let text = progress(b, town);
            all.push(Shot { subject: Subject::Spot(b.pos), site: Some(b.id), key: key(10, b.id.0 as u64), at: b.pos, dist: 17.5 + 4.0 * r.f(), tall: GIANT, turn: swing(r, 0.040), time: 15.0, weight: 13.0 + r.f() * 9.0, pace: 0.9, caption: Caption { icon: Icon::Wonder, title: story::wonder(b.culture).into(), text, arms: town.and_then(|t| arms(t.state)), place: b.pos }, ..still.clone() });
        }
        // Trains, best of all by day and with somebody in them.
        for tr in &f.trains {
            let load = tr.load.iter().filter(|l| **l > 0).count();
            let mut line = vec![];
            if tr.riders > 0 { line.push(count(tr.riders as u64, ["pasażer", "pasażerów", "pasażerów"], ["passenger", "passengers"])); }
            if load > 0 { let mut l: Vec<String> = vec![]; for g in tr.load.iter().filter(|l| **l > 0) { let g = story::good(Good::ALL[*g as usize - 1]).0.to_lowercase(); if !l.contains(&g) { l.push(g); } } line.push(l.join(", ")); }
            if line.is_empty() { line.push(t("puste wagony", "empty wagons").into()); }
            let (a, b) = (s.town(tr.from).map_or("", |t| &t.name), s.town(tr.to).map_or("", |t| &t.name));
            if a.is_empty() || b.is_empty() { continue; }
            all.push(Shot { subject: Subject::Train(tr.line), key: key(11, tr.line.0 as u64), at: tr.pos, dist: 14.0 + 10.0 * r.f(), turn: swing(r, 0.030), time: 18.0, weight: 12.0 + r.f() * 9.0 + (tr.riders > 0) as u8 as f32 * 2.0 + load as f32 * 0.5 - if tr.stands { 5.0 } else { 0.0 } - f.night * 3.0, caption: Caption { icon: Icon::Train, title: say!("Pociąg {a} – {b}", "The {a} – {b} train"), text: line.join(" · "), arms: f.states.iter().find(|x| x.hue == tr.hue).map(|x| (x.hue, x.emblem)), place: tr.pos }, ..still.clone() });
        }
        // Airships, above all when they are on their way.
        for a in f.airships.iter().filter(|a| a.full >= 1.0) {
            let (from, to) = (s.town(a.from).map_or("", |t| &t.name), s.town(a.to).map_or("", |t| &t.name));
            let mut line = vec![];
            if a.down { line.push(t("płonie i spada", "on fire and falling").to_string()); }
            else if a.raids { line.push(say!("leci z bombami na {to}", "carries bombs to {to}")); }
            else if a.moored { line.push(say!("cumuje w osadzie {from}", "moored in {from}")); }
            else { line.push(format!("{from} – {to}")); }
            if a.riders > 0 { line.push(count(a.riders as u64, ["pasażer", "pasażerów", "pasażerów"], ["passenger", "passengers"])); }
            let weight = 13.0 + r.f() * 9.0 + if a.down { 40.0 } else if a.raids { 15.0 } else if a.moored { -5.0 } else { 0.0 } - f.night * 3.0;
            all.push(Shot { subject: Subject::Airship(a.id), key: key(13, a.id.0 as u64), at: a.pos, dist: 20.0 + 14.0 * r.f(), tall: (a.high - s.ground.surface(a.pos)).max(0.0) * 0.8 / 0.44, turn: swing(r, 0.028), time: 20.0, weight, caption: Caption { icon: Icon::Airship, title: t("Sterowiec", "Airship").into(), text: line.join(" · "), arms: arms(a.state), place: a.pos }, ..still.clone() });
        }
        // A few people taken at random, those with something to do first.
        if !f.people.is_empty() {
            for _ in 0..14 {
                let p = &f.people[r.below(f.people.len())];
                if !up(p) { continue; }
                let tell_ = match p.job { Job::Leader => 8.0, Job::Trader => 6.0, Job::Soldier => 4.0, Job::Smith | Job::Hunter | Job::Fisher | Job::Miner => 4.0, _ => 1.0 } + if p.load > 0 { 1.5 } else { 0.0 } + if p.flags & pf::FAVOURITE != 0 { 9.0 } else { 0.0 } + match p.plan { Plan::Work | Plan::Haul | Plan::Trade | Plan::Meet => 4.0, Plan::Sleep | Plan::None => -6.0, _ => 0.0 };
                all.push(Shot { subject: Subject::Person(p.id), proof: Proof::Out(p.id), key: key(7, p.id.0 as u64), at: p.pos, dist: 11.0 + r.f() * 3.0, turn: swing(r, 0.035), time: 16.0, weight: 10.0 + tell_ + r.f() * 9.0 - f.night * 11.0, caption: Caption { icon: Icon::Person, title: story::culture(p.culture).into(), text: { let (j, a) = (story::job(p.job, p.flags & pf::FEMALE != 0, p.culture, p.epoch > 2), years(p.age as u64)); format!("{j}, {a}") }, arms: None, place: p.pos }, slow: true, wide: 0, ..still.clone() });
            }
        }
        if !f.beasts.is_empty() {
            for _ in 0..5 {
                let b = &f.beasts[r.below(f.beasts.len())];
                if b.owned || !in_the_wild(f, b.pos) { continue; }
                let hunter = matches!(b.kind, Beast::Wolf | Beast::Bear);
                let n = f.beasts.iter().filter(|o| o.kind == b.kind && o.pos.distance(b.pos) < 12.0).count();
                // A herd at the shore belongs to the land behind it, not to the sea.
                let m = &s.ground.map;
                let place = f.beasts.iter().filter(|o| o.kind == b.kind && o.pos.distance(b.pos) < 12.0).map(|o| m.cell(o.pos)).find(|c| m.depth(*c) < 0.05).map_or(t("Przeprawa przez wodę", "Crossing the water"), |c| story::biome(m.biome(c)));
                all.push(Shot { subject: Subject::Beast(b.id), key: key(8, place_key(b.pos)), at: b.pos, dist: 15.0 + n as f32 * 0.5, turn: swing(r, 0.03), time: 12.0, weight: 9.0 + (n as f32).min(12.0) * 0.6 + if hunter { 4.0 } else { 0.0 } + if b.act == Act::Run { 5.0 } else { 0.0 } + r.f() * 9.0 - f.night * 12.0, proof: Proof::Wild(b.id), caption: Caption { icon: Icon::Herd, title: if n > 2 { herd(b.kind, n) } else { story::beast(b.kind).into() }, text: place.into(), arms: None, place: b.pos }, slow: true, wide: 0, ..still.clone() });
            }
        }
        // Whales out at sea, and dolphins.
        for (what, k, p) in s.schools() {
            let whales = what == Swimmer::Whale;
            let text = if s.town_at(p, 40.0).is_some() { near(p) } else { t("na otwartym morzu", "on the open sea").into() };
            all.push(Shot { subject: Subject::School(k), key: key(14, k), at: p, dist: if whales { 19.0 } else { 13.0 } + 5.0 * r.f(), turn: swing(r, 0.022), /* Until they go down, with their flukes in the air. */ time: if whales { 23.0 } else { 17.0 }, weight: if whales { 7.5 } else { 6.5 } + r.f() * 9.0 - f.night * 14.0, caption: Caption { icon: Icon::Whale, title: if whales { t("Wieloryby", "Whales") } else { t("Delfiny", "Dolphins") }.into(), text, arms: None, place: p }, ..still.clone() });
        }
        // From time to time a step back to see the whole.
        let since = self.clock - self.last_world;
        all.push(Shot { subject: Subject::World, key: key(9, 0), at: s.cam.size * 0.5, dist: big * (1.5 + r.f() * 0.5), turn: swing(r, 0.012), time: 13.0, weight: 2.0 + (since / 9.0).min(26.0), pace: 0.8, caption: world_line(s, f), wide: 2, ..still.clone() });
        for k in &mut all {
            // Close to the rim half of the picture is frame and table.
            if k.dist < 60.0 { let rim = k.at.min(s.cam.size - k.at).min_element(); k.weight -= 12.0 * smooth(22.0, 8.0, rim); }
            // Even a war gets dull when nothing else is shown, and so does one corner of the world.
            for x in &self.recent {
                let ago = self.clock - x.when;
                if x.key == k.key { k.weight -= 46.0 * (-ago / 150.0).exp(); }
                if x.sign == k.caption.icon { k.weight -= 22.0 * (-ago / 110.0).exp(); }
                // The sea looks the same everywhere, and whales are best seen seldom.
                if matches!(k.subject, Subject::School(_)) && matches!(x.sign, Icon::Whale) { k.weight -= 14.0 * (-ago / 400.0).exp(); }
                if k.subject != Subject::World && x.at.distance(k.at) < 24.0 { k.weight -= 7.0 * (-ago / 90.0).exp(); }
            }
            // Near and far pictures should take turns.
            if k.wide == self.last_wide && k.weight < 30.0 { k.weight -= 5.0; }
        }
        all
    }
}
fn herd(b: Beast, n: usize) -> String {
    let what = match b { Beast::Deer => t("Stado jeleni", "Herd of deer"), Beast::Bison => t("Stado bizonów", "Herd of bison"), Beast::Goat => t("Stado kozic", "Herd of mountain goats"), Beast::Boar => t("Wataha dzików", "Sounder of boars"), Beast::Wolf => t("Wataha wilków", "Wolf pack"), Beast::Bear => t("Niedźwiedzie", "Bears"), Beast::Sheep => t("Stado owiec", "Flock of sheep"), Beast::Cattle => t("Stado bydła", "Herd of cattle"), Beast::Horse => t("Tabun koni", "Herd of horses") };
    format!("{what} ({n})")
}
/// One line about the whole world.
pub fn world_line(s: &Stage, f: &Frame) -> Caption {
    let lead = f.states.iter().max_by_key(|x| x.people);
    let mut l = vec![folk(f.total as u64), count(f.towns.len() as u64, ["osada", "osady", "osad"], ["town", "towns"]), count(f.states.len() as u64, ["państwo", "państwa", "państw"], ["state", "states"])];
    if let Some(x) = lead { let n = realm(x.culture, &x.name); l.push(say!("najsilniejsze: {n}", "strongest: {n}")); }
    if !f.wars.is_empty() { let n = f.wars.len(); l.push(say!("wojny: {n}", "wars: {n}")); }
    Caption { icon: Icon::Globe, title: s.cfg.name.clone(), text: format!("{}, {} · {}", story::year(1 + s.year()), epoch(f.epoch), l.join(" · ")), arms: None, place: s.cam.size * 0.5 }
}
/// Who this is and the most telling thing about the life so far.
pub fn portrait(d: &PersonDetail, at: Vec2) -> Caption {
    let who = if d.leader { story::ruler(d.culture, d.female) } else { story::job(d.job, d.female, d.culture, d.orchards) };
    let mut l = vec![format!("{who}, {}", years(d.age as u64)), story::doing(d).to_string()];
    let past = d.story.iter().rev().find(|x| matches!(x.1, Life::Survived(_) | Life::Founded | Life::Genius | Life::Widowed | Life::Slew | Life::Fought | Life::Crowned));
    if let Some((y, e)) = past { l.push(format!("{} ({})", story::life(*e, d.female), story::year(1 + y).to_lowercase())); }
    else if d.born_kids > 1 { l.push(count(d.born_kids as u64, ["dziecko", "dzieci", "dzieci"], ["child", "children"])); }
    Caption { icon: if d.leader { Icon::Crown } else { Icon::Person }, title: d.name.clone(), text: l.join(" · "), arms: d.state.as_ref().map(|x| (x.2, x.3)), place: at }
}
