//! Everything that lies over the world during play: plaque, tray of powers, cards, chronicle, labels.
use crate::director::{Caption, Mark};
use crate::gfx::scene::hue;
use crate::keys::Action;
use crate::stage::{Layer, Stage, ore_colour, ramp};
use crate::store::Settings;
use crate::story::{self, GROUPS, count, epoch, folk, number, realm, say, t, years};
use crate::ui::*;
use glam::{Vec2, vec2, vec3};
use mundarium_sim::chronicle::Entry;
use mundarium_sim::culture::Tech;
use mundarium_sim::map::{Biome, Ore, Tree};
use mundarium_sim::model::*;
use mundarium_sim::power::Power;
use mundarium_sim::util::{Id, smooth};
use mundarium_sim::view::*;
use std::collections::VecDeque;

pub const SPEEDS: [f32; 4] = [1.0, 2.0, 5.0, 10.0];

/// What the interface wants from the game.
#[derive(Clone, Debug)]
pub enum Wish { Speed(usize), Pause, Observer(bool), Skip, Menu, Mini, Window, Select(Focus), Go(Vec2, f32), Follow(bool), Favourite(Id, bool), Records, Close }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page { #[default] None, Chronicle, Realms, Charts }

/// What the interface has to know about the game.
pub struct Now<'a> { pub set: &'a mut Settings, pub speed: usize, pub paused: bool, pub observer: Option<&'a Caption>, /** Whom it speaks about. */ pub mark: Option<Mark>, /** The observer leads the camera. */ pub watching: bool, pub left: f32, pub mini: bool, /** Seconds since the last touch of the mouse. */ pub quiet: f32, pub following: bool }

struct Toast { entry: Entry, age: f32 }
struct Row { index: usize, icon: Icon, col: Col, year: u32, lines: Vec<String>, h: f32 }

#[derive(Default)]
pub struct Hud {
    pub group: Option<usize>,
    pub power: Option<Power>,
    pub size: u8,
    pub page: Page, last_page: Page,
    pub focus: Focus,
    /// Cards opened before this one.
    past: Vec<Focus>,
    /// Whether the card of a state describes everything that is known there.
    all_lore: bool,
    pub ground: Option<Vec2>,
    pub shelves: [bool; 3],
    toasts: VecDeque<Toast>, news: usize,
    pub message: Option<(String, Icon, f32)>,
    rows: Vec<Row>, rows_for: (usize, u32, u8, u8), rows_len: usize,
    card_h: f32,
    /// Where the tray of powers stands in this picture.
    shelf: Rect,
    pub records: Option<Box<Records>>, records_age: f32,
    /// Where an aimed power started.
    pub aim: Option<Vec2>,
    pub lesson: Option<u32>,
    pub hidden: bool,
    /// The hand of the year, which glides after the season.
    hand: Option<f32>,
    /// The map shown over the land, and the one asked for by the menu of maps.
    pub layer_now: Layer, layer_last: Layer, pub want_layer: Option<Layer>, layers_open: bool,
    /// Whose card was seen last.
    read: Focus,
}
impl Hud {
    /// Folds up the list of maps. Says whether it was open.
    pub fn fold(&mut self) -> bool { std::mem::take(&mut self.layers_open) }
}

/// Height of a line in the menu of maps.
const MAPS_ROW: f32 = 30.0;
/// What the mouse does with a power.
fn how(p: Power) -> &'static str { if p.aimed() { t("przeciągnij, żeby wskazać kierunek", "drag to set the direction") } else if p.brush() { t("przytrzymaj i maluj", "hold and paint") } else { t("kliknij świat", "click the world") } }
fn layer_name(l: Layer) -> &'static str {
    match l { Layer::None => t("Bez mapy", "No map layer"), Layer::Realms => t("Państwa", "Realms"), Layer::Fertility => t("Żyzność", "Fertility"), Layer::Warmth => t("Ciepło", "Warmth"), Layer::Wet => t("Wilgoć", "Moisture"), Layer::Ore => t("Złoża", "Ore"), Layer::Radiation => t("Skażenie", "Radiation") }
}

/// Coat of arms in the colours of a state.
pub fn arms(u: &mut Ui, r: Rect, h: u8, emblem: u16) {
    let k = if h == 255 { [130, 124, 112] } else { hue(h) };
    let base = [k[0], k[1], k[2], 255];
    let light = k[0] as u32 * 3 + k[1] as u32 * 6 + k[2] as u32 > 1300;
    u.p.shield(r, emblem, base, blend(base, if light { rgb(0x2a2018) } else { rgb(0xf3ead4) }, 0.62), if light { rgb(0x1c150e) } else { rgb(0xfbf4e2) });
}
fn round(v: f32) -> u32 { v.round().max(0.0) as u32 }

impl Hud {
    pub fn new() -> Hud { Hud { size: 1, shelves: [true; 3], group: Some(0), ..Default::default() } }
    /// A new world: nothing chosen, nothing to tell.
    pub fn reset(&mut self, s: &Stage) {
        // What is just fading away has to know for a moment longer what it was.
        let (size, last_page, layer_last) = (self.size, self.last_page, self.layer_last);
        *self = Hud { size, last_page, layer_last, news: s.news.len(), ..Hud::new() };
    }
    pub fn say(&mut self, text: String, icon: Icon) { self.message = Some((text, icon, 0.0)); }
    pub fn select(&mut self, f: Focus) { if f != self.focus { if self.focus != Focus::None && f != Focus::None { self.past.push(self.focus); if self.past.len() > 30 { self.past.remove(0); } } if f == Focus::None { self.past.clear(); } self.focus = f; } self.ground = None; }
    /// The new entries of the chronicle, shown for a moment at the edge.
    pub fn feed(&mut self, s: &Stage) {
        if self.news > s.news.len() { self.news = s.news.len(); }
        for e in &s.news[self.news..] { if e.weight >= 3 && s.just_now(e) { self.toasts.push_back(Toast { entry: e.clone(), age: 0.0 }); } }
        while self.toasts.len() > 4 { self.toasts.pop_front(); }
        self.news = s.news.len();
    }

    pub fn draw(&mut self, u: &mut Ui, s: &Stage, n: &mut Now) -> Vec<Wish> {
        let mut w = vec![];
        self.records_age += u.dt;
        if n.mini { self.mini(u, s, n, &mut w); return w; }
        if self.hidden { if let Some(c) = n.observer { caption(u, c, 1.0, n.left); } return w; }
        let watching = n.watching;
        // The interface steps back while the observer leads and nobody touches the mouse.
        let awake = u.ease(id("awake", 0), if watching && n.quiet > 3.5 { 0.0 } else { 1.0 }, 6.0);
        self.labels(u, s, n, &mut w);
        if let Some(m) = n.mark { point(u, s, m); }
        if !watching { self.cursor(u, s); }
        if let Some(c) = n.observer { caption(u, c, 1.0, n.left); }
        if awake > 0.0 {
            u.p.fade = awake;
            let slide = (1.0 - awake) * u.u(24.0);
            self.plaque(u, s, -slide, &mut w);
            self.controls(u, n, -slide, &mut w);
            if !watching { self.legend(u, s); self.tray(u, slide); self.panel(u, s, n, &mut w); if self.page != Page::Chronicle { self.toasts(u, &mut w); } self.card(u, s, n, &mut w); self.lesson(u, n); }
            u.p.fade = 1.0;
        }
        w
    }

    // Over the land
    fn labels(&mut self, u: &mut Ui, s: &Stage, n: &Now, w: &mut Vec<Wish>) {
        let Some(f) = s.frame() else { return };
        let k = u.k;
        let d = s.cam.dist;
        // Armies, so that a war can be read from afar.
        let far = smooth(42.0, 70.0, d);
        if far > 0.0 {
            for p in f.parties.iter().filter(|p| p.ready) {
                let Some(r) = sign(u, s, p, p.pos, far) else { continue };
                // With a power in the hand they are only something to aim at.
                if n.watching || self.power.is_some() || far < 0.5 { continue; }
                let mark = id("sign", p.id.0 as u64);
                let hit = u.touch(mark, r);
                if hit.warm > 0.0 { u.p.outline(r, r.h * 0.5, 1.6 * k, alpha(IVORY, hit.warm)); }
                if hit.hover {
                    let who = f.states.iter().find(|x| x.id == p.state).map(|x| format!("{}, ", x.name)).unwrap_or_default();
                    u.tip(mark, r, if p.fighting { t("Bitwa", "Battle") } else { story::errand(p.errand) }, &format!("{who}{}\n{}", story::folk(p.n as u64), t("Kliknij, żeby zobaczyć z bliska.", "Click to see it from close by.")), false);
                }
                if hit.click { u.ticks.push(Tick::Press); w.push(Wish::Go(p.heart, 26.0)); }
            }
        }
        if !n.set.names { return; }
        let mut taken: Vec<Rect> = vec![];
        if s.layer == Layer::Realms {
            for x in &f.states {
                // Every stretch of land of its own bears the name, the one with the most people first and in the largest letters.
                let mut left: Vec<&TownView> = f.towns.iter().filter(|t| t.state == x.id && t.people > 0).collect();
                let mut parts: Vec<Vec<&TownView>> = vec![];
                while let Some(first) = left.pop() {
                    let (mut part, mut i) = (vec![first], 0);
                    while i < part.len() {
                        let a = part[i];
                        let (near, far) = left.into_iter().partition(|b| a.pos.distance(b.pos) < a.radius + b.radius + 12.0);
                        part.extend::<Vec<_>>(near);
                        left = far;
                        i += 1;
                    }
                    parts.push(part);
                }
                let heads = |p: &[&TownView]| p.iter().map(|t| t.people).sum::<u32>();
                parts.sort_by_key(|p| std::cmp::Reverse(heads(p)));
                for own in &parts {
                    // It stands where most of the people live close together, and never on the land of somebody else.
                    let pull = |a: &TownView| own.iter().map(|b| b.people as f32 / (12.0 + a.pos.distance(b.pos))).sum::<f32>();
                    let Some(heart) = own.iter().max_by(|a, b| pull(a).total_cmp(&pull(b))) else { continue };
                    let (sum, n) = own.iter().filter(|t| t.pos.distance(heart.pos) < 55.0).fold((Vec2::ZERO, 0.0), |s, t| (s.0 + t.pos * t.people as f32, s.1 + t.people as f32));
                    let mid = sum / n;
                    let g = &s.ground.map;
                    let at = g.owner[g.cell(mid)];
                    let p = if at != 0 && own.iter().any(|t| t.id.slot() == at as usize) || own.iter().all(|t| f.towns.iter().all(|o| o.state == x.id || o.pos.distance(mid) > t.pos.distance(mid))) { mid } else { heart.pos };
                    let Some((q, _)) = s.view.project(vec3(p.x, s.ground.surface(p) + 1.0, p.y)) else { continue };
                    let size = (11.0 + (heads(own) as f32).sqrt() * 0.42).min(26.0);
                    let name = x.name.to_uppercase();
                    let w = u.p.width(Face::Bold, size * k, 0.22, &name);
                    let r = rect(q.x - w * 0.5, q.y - size * k, w, size * k * 1.6);
                    if u.covered(r) || taken.iter().any(|o| o.cut(r).w > 0.0 && o.cut(r).h > 0.0) { continue; }
                    taken.push(r);
                    u.write_tracked(r.moved(0.0, k), Face::Bold, size, 0.22, [0, 0, 0, 190], Align::Left, &name);
                    u.write_tracked(r, Face::Bold, size, 0.22, rgb(0xfff6e2), Align::Left, &name);
                }
            }
            return;
        }
        let near = smooth(23.0, 26.0, d);
        if near <= 0.0 { return; }
        let mut order: Vec<&TownView> = f.towns.iter().collect();
        order.sort_by_key(|t| std::cmp::Reverse((t.capital, t.people)));
        let most = if d > 400.0 { 14 } else { 60 };
        for t in order.into_iter().take(most) {
            let p = t.pos;
            let Some((q, _)) = s.view.project(vec3(p.x, s.ground.surface(p) + 1.6 + t.radius * 0.16, p.y)) else { continue };
            if q.x < -100.0 || q.y < -30.0 || q.x > u.size.x + 100.0 || q.y > u.size.y + 30.0 { continue; }
            let size = if t.capital { 13.5 } else { 12.0 };
            let face = if t.capital { Face::Bold } else { Face::Text };
            let people = number(t.people as u64);
            let (a, b) = (u.text_width(face, size, &t.name), u.text_width(Face::Text, 11.0, &people));
            let (h, sh, gap) = (u.u(22.0), u.u(16.0), u.u(6.0));
            let tw = sh + gap + a + gap + b + u.u(14.0);
            let r = rect((q.x - tw * 0.5).round(), (q.y - h - u.u(6.0)).round(), tw, h);
            if u.covered(r) || taken.iter().any(|o| { let c = o.cut(r.grow(u.u(2.0))); c.w > 0.0 && c.h > 0.0 }) { continue; }
            taken.push(r);
            let hit = u.touch(id("town", t.id.0 as u64), r);
            u.p.fill(r, h * 0.5, alpha(INK, (0.58 + 0.3 * hit.warm) * near));
            if self.focus == Focus::Town(t.id) || hit.warm > 0.0 { u.p.outline(r, h * 0.5, k.max(1.0), alpha(GOLD, 0.8 * near * if self.focus == Focus::Town(t.id) { 1.0 } else { hit.warm })); }
            u.p.line2(vec2(q.x, r.bottom()), vec2(q.x, q.y + u.u(2.0)), k.max(1.0), alpha(IVORY, 0.7 * near), alpha(IVORY, 0.15 * near));
            let x = r.x + u.u(6.0);
            if near > 0.5 { arms(u, rect(x, r.y + (h - sh) * 0.5, sh, sh), t.hue, t.emblem); }
            let c = if t.famine || t.sick { rgb(0xf2b48a) } else { IVORY };
            u.write(rect(x + sh + gap, r.y, a, h), face, size, alpha(c, near), Align::Left, &t.name);
            u.write(rect(x + sh + gap * 2.0 + a, r.y, b, h), Face::Text, 11.0, alpha(rgb(0xd2c9b4), near), Align::Left, &people);
            // From afar one wants to go there, from close by only to know more.
            if hit.click { self.select(Focus::Town(t.id)); if d > 100.0 { w.push(Wish::Go(t.pos, 52.0)); } }
        }
    }
    /// Reach of the chosen power on the ground.
    fn cursor(&mut self, u: &mut Ui, s: &Stage) {
        let Some(p) = self.power else { return };
        if u.over() || !u.input.inside { return; }
        let Some(at) = s.under(u.input.mouse) else { return };
        let col = story::group(p.group()).2;
        let r = p.radius(self.size);
        let from = self.aim.unwrap_or(at);
        let n = 72;
        let edge: Vec<Option<Vec2>> = (0..=n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; let q = from + vec2(a.cos(), a.sin()) * r; s.view.project(vec3(q.x, s.ground.surface(q) + 0.06, q.y)).map(|v| v.0) }).collect();
        let turn = (u.time * 6.0) as usize;
        for (i, w) in edge.windows(2).enumerate() { if let (Some(a), Some(b)) = (w[0], w[1]) { u.p.line(a + vec2(0.0, u.k), b + vec2(0.0, u.k), u.u(2.4), [0, 0, 0, 80]); let on = !(i + turn / 2).is_multiple_of(6); u.p.line(a, b, u.u(2.0), alpha(col, if on { 0.95 } else { 0.35 })); } }
        if p.aimed() {
            let to = if self.aim.is_some() { at } else { from + vec2(1.0, 0.0) * r };
            let dir = (to - from).normalize_or(Vec2::X);
            let len = (to - from).length().max(r);
            let pt = |q: Vec2| s.view.project(vec3(q.x, s.ground.surface(q) + 0.08, q.y)).map(|v| v.0);
            let steps = 24;
            let line: Vec<Option<Vec2>> = (0..=steps).map(|i| pt(from + dir * len * i as f32 / steps as f32)).collect();
            for w in line.windows(2) { if let (Some(a), Some(b)) = (w[0], w[1]) { u.p.line(a, b, u.u(2.4), alpha(col, 0.9)); } }
            let side = vec2(-dir.y, dir.x);
            let tip = from + dir * len;
            for q in [tip - dir * (r * 0.22 + 0.4) + side * (r * 0.14 + 0.3), tip - dir * (r * 0.22 + 0.4) - side * (r * 0.14 + 0.3)] { if let (Some(a), Some(b)) = (pt(tip), pt(q)) { u.p.line(a, b, u.u(2.4), alpha(col, 0.9)); } }
        }
    }

    // Top left
    fn plaque(&mut self, u: &mut Ui, s: &Stage, dy: f32, w: &mut Vec<Wish>) {
        let Some(f) = s.frame() else { return };
        let k = u.k;
        let ink = rgb(0x21190c);
        let (year, now) = s.date();
        let line = format!("{} · {}", story::year(1 + year), story::season(now).0);
        let name = u.p.fit(Face::Bold, 18.0 * k, u.u(300.0), &s.cfg.name);
        let tw = u.text_width(Face::Bold, 18.0, &name).max(u.text_width(Face::Text, 13.0, &line)).max(u.text_width(Face::Text, 13.0, epoch(f.epoch))).max(u.u(120.0));
        let r = rect(u.u(16.0), u.u(14.0) + dy, u.u(78.0) + tw + u.u(22.0), u.u(74.0));
        u.block(r);
        u.plate(r);
        // The dial: a year around, a day inside.
        let c = vec2(r.x + u.u(40.0), r.mid().y);
        u.p.disc(c + vec2(0.0, k), u.u(29.5), [40, 28, 10, 120]);
        u.p.disc(c, u.u(29.0), rgb(0x17140f));
        for (i, q) in [rgb(0x9dbb74), rgb(0xe2b94f), rgb(0xc56f3b), rgb(0xb4c8d6)].into_iter().enumerate() { u.p.arc(c, u.u(25.0), u.u(4.0), i as f32 * 0.25 + 0.008, 0.234, alpha(q, if (now * 4.0) as usize == i { 1.0 } else { 0.42 })); }
        let night = f.night;
        u.p.disc(c, u.u(20.0), blend(rgb(0x86b4cf), rgb(0x1c2542), night));
        let a = (f.day - 0.5) * std::f32::consts::TAU;
        let orbit = |a: f32| c + vec2(a.sin(), -a.cos()) * u.u(12.5);
        let (sun, moon) = (orbit(a), orbit(a + std::f32::consts::PI));
        u.p.disc(sun, u.u(5.4), alpha(rgb(0xffd873), 1.0 - night * 0.75));
        u.p.disc(moon, u.u(4.2), alpha(rgb(0xe8ecf4), 0.25 + night * 0.75));
        let mut hand = self.hand.unwrap_or(now);
        hand = (hand + ((now - hand + 0.5).rem_euclid(1.0) - 0.5) * (1.0 - (-u.dt * 6.0).exp())).rem_euclid(1.0);
        self.hand = Some(hand);
        let h = hand * std::f32::consts::TAU;
        let dir = vec2(h.sin(), -h.cos());
        u.p.line(c + dir * u.u(20.5), c + dir * u.u(29.0), u.u(2.4), rgb(0xfff4d8));
        let x = r.x + u.u(80.0);
        u.write(rect(x, r.y + u.u(9.0), tw, u.u(22.0)), Face::Bold, 18.0, ink, Align::Left, &name);
        u.write(rect(x, r.y + u.u(31.0), tw, u.u(16.0)), Face::Text, 13.0, alpha(ink, 0.88), Align::Left, &line);
        u.write(rect(x, r.y + u.u(47.0), tw, u.u(16.0)), Face::Text, 13.0, alpha(ink, 0.72), Align::Left, epoch(f.epoch));
        // Numbers of the world
        let q = [(Icon::People, number(f.total as u64), t("Mieszkańcy świata", "People of the world"), Page::Charts), (Icon::Town, number(f.towns.len() as u64), t("Osady", "Towns"), Page::Realms), (Icon::Banner, number(f.states.len() as u64), t("Państwa", "States"), Page::Realms), (Icon::Swords, number(f.wars.len() as u64), t("Trwające wojny", "Wars going on"), Page::Chronicle)];
        let mut strip = rect(r.x, r.bottom() + u.u(6.0), 0.0, u.u(30.0));
        let widths: Vec<f32> = q.iter().map(|x| u.text_width(Face::Bold, 13.5, &x.1) + u.u(34.0)).collect();
        strip.w = widths.iter().sum::<f32>() + u.u(8.0);
        u.block(strip);
        u.sheet(strip, 0.86);
        let mut x = strip.x + u.u(4.0);
        for (i, ((icon, text, tip, page), cw)) in q.into_iter().zip(widths).enumerate() {
            let c = rect(x, strip.y, cw, strip.h);
            let h = u.touch(id("sum", i as u64), c);
            let hot = i == 3 && !f.wars.is_empty();
            u.p.icon(icon, rect(x + u.u(7.0), c.y + u.u(7.0), u.u(16.0), u.u(16.0)), blend(MUTED, IVORY, h.warm), if hot { RUST } else { BRASS });
            u.write(rect(x + u.u(27.0), c.y, cw, c.h), Face::Bold, 13.5, blend(rgb(0xd9d0bc), IVORY, h.warm), Align::Left, &text);
            if h.hover { u.tip(id("sum", i as u64), c, tip, "", true); }
            if h.click { u.ticks.push(Tick::Press); self.page = if self.page == page { Page::None } else { page }; if page == Page::Charts { w.push(Wish::Records); } }
            x += cw;
        }
    }

    // Top right
    fn controls(&mut self, u: &mut Ui, n: &mut Now, dy: f32, w: &mut Vec<Wish>) {
        let b = u.u(36.0);
        let pad = u.u(4.0);
        let gap = u.u(9.0);
        let watching = n.watching;
        let sw = u.u(34.0);
        let times = b + 4.0 * sw;
        let tools = if watching { 3.0 } else { 7.0 };
        let r = rect(u.size.x - u.u(16.0) - (times + gap + tools * b + 2.0 * pad), u.u(14.0) + dy, times + gap + tools * b + 2.0 * pad, b + 2.0 * pad);
        u.block(r);
        u.sheet(r, 0.92);
        let mut q = r.grow(-pad);
        let key = |n: &Now, a: Action| n.set.keys.label(a).to_string();
        let (kp, hint) = (key(n, Action::Pause), key(n, Action::Observer));
        if u.icon_button(id("pause", 0), q.left(b), if n.paused { Icon::Play } else { Icon::Pause }, n.paused, if n.paused { t("Wznów", "Resume") } else { t("Pauza", "Pause") }, &kp) { w.push(Wish::Pause); }
        for i in 0..4 {
            let c = q.left(sw);
            let h = u.touch(id("speed", i as u64), c);
            let on = !n.paused && n.speed == i;
            let lit = u.ease(id("speed on", i as u64), on as u8 as f32, 14.0);
            if h.warm + lit > 0.0 { u.p.fill(c.inset(u.u(1.0), 0.0), u.u(5.0), alpha(BRASS, 0.14 * h.warm + 0.24 * lit)); }
            u.write(c, Face::Bold, 13.5, blend(blend(MUTED, IVORY, h.warm), GOLD, lit), Align::Mid, &format!("{}×", SPEEDS[i] as u32));
            if h.hover { let a = [Action::Speed1, Action::Speed2, Action::Speed3, Action::Speed4][i]; let k = key(n, a); u.tip(id("speed", i as u64), c, a.name(), &k, true); }
            if h.click { u.ticks.push(Tick::Press); w.push(Wish::Speed(i)); }
        }
        let l = q.left(gap);
        u.p.fill(rect(l.mid().x.round(), l.y + u.u(7.0), u.k.max(1.0), l.h - u.u(14.0)), 0.0, alpha(BRASS, 0.3));
        if u.icon_button(id("observer", 0), q.left(b), Icon::Eye, watching, t("Tryb obserwatora: kamera sama szuka ciekawych miejsc", "Observer mode: the camera finds interesting places by itself"), &hint) { w.push(Wish::Observer(!watching)); }
        if watching {
            if u.icon_button(id("skip", 0), q.left(b), Icon::Right, false, t("Pokaż coś innego", "Show something else"), "") { w.push(Wish::Skip); }
        } else {
            let names = Layer::ALL.map(layer_name);
            let c = q.left(b);
            let at = Layer::ALL.iter().position(|l| *l == self.layer_now).unwrap_or(0);
            let k = key(n, Action::Layers);
            if u.icon_button(id("layers", 0), c, Icon::Layers, at > 0, if self.layers_open { "" } else { t("Mapy nałożone na teren", "Maps laid over the land") }, &k) { self.layers_open = !self.layers_open; }
            if self.layers_open {
                let m = rect(c.right() - u.u(180.0), r.bottom() + u.u(6.0), u.u(180.0), u.u(MAPS_ROW) * names.len() as f32 + u.u(8.0));
                u.panel(m);
                let mut m2 = m.grow(-u.u(4.0));
                for (i, name) in names.iter().enumerate() {
                    let row = m2.top(u.u(MAPS_ROW));
                    let h = u.touch(id("layer", i as u64), row);
                    if h.warm > 0.0 || i == at { u.p.fill(row, u.u(4.0), alpha(BRASS, 0.12 * h.warm + if i == at { 0.2 } else { 0.0 })); }
                    u.write(row.inset(u.u(12.0), 0.0), if i == at { Face::Bold } else { Face::Text }, 13.5, if i == at { GOLD } else { blend(rgb(0xd0c7b3), IVORY, h.warm) }, Align::Left, name);
                    if h.click { u.ticks.push(Tick::Press); self.want_layer = Some(Layer::ALL[i]); self.layers_open = false; }
                }
                if u.input.pressed[0] && !m.has(u.input.mouse) && !c.has(u.input.mouse) { self.layers_open = false; }
            }
            for (i, (page, icon, a)) in [(Page::Realms, Icon::Banner, Action::Realms), (Page::Charts, Icon::Chart, Action::Charts), (Page::Chronicle, Icon::Book, Action::Chronicle)].into_iter().enumerate() {
                let k = key(n, a);
                if u.icon_button(id("page", i as u64), q.left(b), icon, self.page == page, a.name(), &k) { self.page = if self.page == page { Page::None } else { page }; if page == Page::Charts { w.push(Wish::Records); } }
            }
            let k = key(n, Action::Mini);
            if u.icon_button(id("mini", 0), q.left(b), Icon::Mini, false, t("Małe okno zawsze na wierzchu", "Small window, always on top"), &k) { w.push(Wish::Mini); }
        }
        if u.icon_button(id("menu", 0), q.left(b), Icon::Menu, false, t("Menu", "Menu"), "Esc") { w.push(Wish::Menu); }
    }

    // Bottom: the tray of powers
    /// What the colours of the map over the land mean.
    fn legend(&mut self, u: &mut Ui, s: &Stage) {
        let show = u.ease(id("legend", 0), (self.layer_now != Layer::None) as u8 as f32, 10.0);
        if self.layer_now != Layer::None { self.layer_last = self.layer_now; }
        let l = self.layer_last;
        if show <= 0.0 || l == Layer::None { return; }
        let name = layer_name(l);
        let (few, many) = match l {
            Layer::Fertility => (t("jałowa", "barren"), t("żyzna", "rich")), Layer::Warmth => (t("mróz", "frost"), t("upał", "heat")),
            Layer::Wet => (t("sucho", "dry"), t("mokro", "wet")), Layer::Radiation => (t("słabe", "weak"), t("zabójcze", "deadly")), _ => ("", ""),
        };
        let ores: Vec<(String, [u8; 3])> = if l == Layer::Ore { Ore::ALL[1..].iter().map(|o| (story::ore(*o).to_string(), ore_colour(*o))).collect() } else { vec![] };
        // Without any poison in the world the map would only look broken.
        let note = match l { Layer::Realms => t("barwy i granice państw", "colours and borders of the realms"), Layer::Radiation if !s.tainted => t("nigdzie nie ma skażenia", "there is none in the world"), _ => "" };
        let bar = if note.is_empty() && ores.is_empty() { u.u(132.0) } else { 0.0 };
        let (tn, gap, box_) = (u.text_width(Face::Bold, 13.5, name), u.u(10.0), u.u(10.0));
        let (fw, mw, nw) = (u.text_width(Face::Text, 12.5, few), u.text_width(Face::Text, 12.5, many), u.text_width(Face::Text, 12.5, note));
        let ow: f32 = ores.iter().map(|o| box_ + u.u(6.0) + u.text_width(Face::Text, 12.5, &o.0) + gap * 1.4).sum();
        let inner = tn + gap * 1.6 + if bar > 0.0 { fw + gap + bar + gap + mw } else if !ores.is_empty() { ow - gap * 1.4 } else { nw };
        let b = u.u(28.0);
        let w = u.u(16.0) + inner + gap + b + u.u(6.0);
        let h = u.u(38.0);
        // Between the plaque and the buttons when there is room, one row lower when there is not.
        let (from, to) = (u.u(300.0), u.size.x - u.u(480.0));
        let r = if to - from >= w { rect(((from + to - w) * 0.5).round(), u.u(17.0) - (1.0 - show) * u.u(12.0), w, h) } else { rect(((u.size.x - w) * 0.5).round(), u.u(66.0) - (1.0 - show) * u.u(12.0), w, h) };
        let was = u.p.fade;
        u.p.fade = was * show;
        u.block(r);
        u.sheet(r, 0.92);
        let mut x = r.x + u.u(16.0);
        u.write(rect(x, r.y, tn, r.h), Face::Bold, 13.5, IVORY, Align::Left, name);
        x += tn + gap * 1.6;
        if bar > 0.0 {
            u.write(rect(x, r.y, fw, r.h), Face::Text, 12.5, MUTED, Align::Left, few);
            x += fw + gap;
            let (n, bh) = (44, u.u(9.0));
            for i in 0..n { let c = ramp((i as f32 + 0.5) / n as f32, l.scale()); let (a, e) = ((x + bar * i as f32 / n as f32).round(), (x + bar * (i + 1) as f32 / n as f32).round()); u.p.fill(rect(a, (r.mid().y - bh * 0.5).round(), e - a, bh), 0.0, [c[0], c[1], c[2], 255]); }
            x += bar + gap;
            u.write(rect(x, r.y, mw, r.h), Face::Text, 12.5, MUTED, Align::Left, many);
        } else if ores.is_empty() {
            u.write(rect(x, r.y, nw, r.h), Face::Text, 12.5, MUTED, Align::Left, note);
        }
        for (text, c) in &ores {
            u.p.fill(rect(x, r.mid().y - box_ * 0.5, box_, box_), u.u(2.0), [c[0], c[1], c[2], 255]);
            let tw = u.text_width(Face::Text, 12.5, text);
            u.write(rect(x + box_ + u.u(6.0), r.y, tw, r.h), Face::Text, 12.5, rgb(0xd9d0bc), Align::Left, text);
            x += box_ + u.u(6.0) + tw + gap * 1.4;
        }
        if u.icon_button(id("legend off", 0), rect(r.right() - b - u.u(6.0), r.y + (h - b) * 0.5, b, b), Icon::Close, false, t("Zdejmij mapę", "Take the map off"), "") { self.want_layer = Some(Layer::None); }
        u.p.fade = was;
    }

    fn tray(&mut self, u: &mut Ui, dy: f32) {
        let k = u.k;
        let (tab, b, pad) = (vec2(u.u(98.0), u.u(38.0)), u.u(52.0), u.u(6.0));
        let open = u.ease(id("tray", 0), self.group.is_some() as u8 as f32, 13.0);
        let w = tab.x * 6.0 + pad * 2.0;
        let h = tab.y + pad * 2.0 + (b + pad) * open;
        let r = rect(((u.size.x - w) * 0.5).round(), (u.size.y - u.u(14.0) - h + dy).round(), w, h);
        self.shelf = r;
        u.block(r);
        u.sheet(r, 0.94);
        let mut q = r.grow(-pad);
        let tabs = q.low(tab.y);
        for (i, g) in GROUPS.iter().enumerate() {
            let c = rect(tabs.x + i as f32 * tab.x, tabs.y, tab.x, tab.y).inset(k, 0.0);
            let (name, icon, col) = story::group(*g);
            let hit = u.touch(id("group", i as u64), c);
            let on = self.group == Some(i);
            let lit = u.ease(id("group on", i as u64), on as u8 as f32, 14.0);
            if hit.warm + lit > 0.0 { u.p.fill(c, u.u(5.0), alpha(col, 0.10 * hit.warm + 0.20 * lit)); }
            let tw = u.text_width(Face::Bold, 13.5, name);
            let x = c.x + (c.w - tw - u.u(24.0)) * 0.5;
            u.p.icon(icon, rect(x, c.y + (c.h - u.u(18.0)) * 0.5, u.u(18.0), u.u(18.0)), blend(rgb(0xcfc7b4), IVORY, hit.warm.max(lit)), col);
            u.write(rect(x + u.u(24.0), c.y, tw, c.h), Face::Bold, 13.5, blend(MUTED, IVORY, hit.warm.max(lit)), Align::Left, name);
            if hit.click { u.ticks.push(Tick::Press); self.group = if on { None } else { Some(i) }; if self.power.is_some_and(|p| Some(GROUPS.iter().position(|x| *x == p.group()).unwrap()) != self.group) { self.power = None; } }
        }
        let Some(g) = self.group else { return };
        if open < 0.5 { return; }
        let was = u.p.fade;
        u.p.fade = was * (open * 2.0 - 1.0);
        let col = story::group(GROUPS[g]).2;
        let list: Vec<Power> = Power::ALL.iter().copied().filter(|p| p.group() == GROUPS[g]).collect();
        let sizes = u.u(108.0);
        let room = r.w - pad * 2.0 - sizes;
        let step = (room / list.len() as f32).min(u.u(62.0));
        let mut x = q.x + (room - step * list.len() as f32) * 0.5;
        for p in &list {
            let c = rect(x + (step - b) * 0.5, q.y, b, b).inset(k, k);
            x += step;
            let hit = u.touch(id("power", *p as u64), c);
            let on = self.power == Some(*p);
            let lit = u.ease(id("power on", *p as u64), on as u8 as f32, 14.0);
            u.p.fill(c, u.u(6.0), alpha(blend(rgb(0x0c0d10), col, 0.14 * hit.warm + 0.30 * lit), 0.85));
            u.p.outline(c, u.u(6.0), k.max(1.0) * (1.0 + lit), alpha(blend(BRASS, col, lit), 0.22 + 0.4 * hit.warm + 0.6 * lit));
            let i = c.centre(u.u(30.0), u.u(30.0)).moved(0.0, if hit.held { k } else { 0.0 });
            u.p.icon(story::power_icon(*p), i, blend(rgb(0xe3dac6), rgb(0xfffaf0), hit.warm.max(lit)), col);
            let (name, text) = story::power(*p);
            // The strip that says what to do with the chosen power stays in sight.
            if hit.hover { let above = if self.power.is_some() { q.y - r.y + u.u(38.0) } else { 0.0 }; u.tip(id("power", *p as u64), rect(c.x, c.y - above, c.w, c.h + above), name, &format!("{text}\n{}.", story::upper(how(*p))), false); }
            if hit.click { u.ticks.push(Tick::Press); self.power = if on { None } else { Some(*p) }; self.aim = None; }
        }
        // Three sizes
        let c = rect(q.right() - sizes, q.y, sizes, b);
        u.p.fill(rect(c.x, c.y + u.u(8.0), k.max(1.0), c.h - u.u(16.0)), 0.0, alpha(BRASS, 0.25));
        for i in 0..3u8 {
            let q = rect(c.x + u.u(6.0) + i as f32 * u.u(34.0), c.y, u.u(34.0), c.h);
            let hit = u.touch(id("size", i as u64), q);
            let lit = u.ease(id("size on", i as u64), (self.size == i) as u8 as f32, 14.0);
            let rad = u.u([5.0, 8.5, 12.5][i as usize]);
            u.p.disc(q.mid(), rad, alpha(col, 0.16 + 0.12 * hit.warm + 0.5 * lit));
            u.p.ring(q.mid(), rad, u.u(1.6), blend(blend(FAINT, IVORY, hit.warm), GOLD, lit));
            if hit.hover { u.tip(id("size", i as u64), q, [t("Mały zasięg", "Small"), t("Średni zasięg", "Medium"), t("Duży zasięg", "Large")][i as usize], "", false); }
            if hit.click { self.size = i; u.ticks.push(Tick::Toggle); }
        }
        u.p.fade = was;
        // What the chosen power does with the mouse
        if let Some(p) = self.power {
            let end = t("prawy przycisk kończy", "right button to finish");
            let name = story::power(p).0;
            let rest = format!("{} · {end}", how(p));
            let (a, b) = (u.text_width(Face::Bold, 13.5, name), u.text_width(Face::Text, 13.5, &rest));
            let c = rect((u.size.x - a - b - u.u(36.0)) * 0.5, r.y - u.u(38.0), a + b + u.u(36.0), u.u(28.0));
            u.p.fill(c, u.u(14.0), alpha(INK, 0.72));
            u.write(rect(c.x + u.u(13.0), c.y, a, c.h), Face::Bold, 13.5, blend(col, IVORY, 0.35), Align::Left, name);
            u.write(rect(c.x + u.u(23.0) + a, c.y, b, c.h), Face::Text, 13.5, MUTED, Align::Left, &rest);
        }
    }

    /// How far down something standing between `x0` and `x1` may reach: in a narrow window it ends above the tray.
    fn floor(&self, u: &Ui, x0: f32, x1: f32) -> f32 { if x1 > self.shelf.x && x0 < self.shelf.right() { self.shelf.y - u.u(8.0) } else { u.size.y - u.u(14.0) } }

    // Right: chronicle, realms, charts
    fn panel(&mut self, u: &mut Ui, s: &Stage, n: &Now, w: &mut Vec<Wish>) {
        let open = u.ease(id("panel", 0), (self.page != Page::None) as u8 as f32, 13.0);
        if self.page != Page::None { self.last_page = self.page; }
        // Who opens a list wants to see its beginning, not where somebody was looking the last time.
        if open <= 0.0 { u.forget(id("chronicle", 0)); u.forget(id("realms", 0)); return; }
        let pw = u.u(if self.last_page == Page::Charts { 420.0 } else { 352.0 });
        let top = u.u(14.0 + 44.0 + 10.0);
        let x = u.size.x - pw - u.u(16.0);
        let r = rect(u.size.x - (pw + u.u(16.0)) * open, top, pw, self.floor(u, x, x + pw) - top);
        u.panel(r);
        let mut q = r.grow(-u.u(14.0));
        let mut head = q.top(u.u(28.0));
        let x = head.far(u.u(28.0));
        if u.icon_button(id("panel close", 0), x, Icon::Close, false, t("Zamknij", "Close"), "") { self.page = Page::None; }
        let title = match self.last_page { Page::Realms => t("Państwa", "Realms"), Page::Charts => t("Wykresy", "Charts"), _ => t("Kronika", "Chronicle") };
        u.write(head, Face::Bold, 18.0, IVORY, Align::Left, title);
        q.top(u.u(8.0));
        match self.last_page { Page::Realms => self.realms(u, s, q, w), Page::Charts => self.charts(u, s, q, w), _ => self.chronicle(u, s, n, q, w) }
    }
    fn chronicle(&mut self, u: &mut Ui, s: &Stage, _n: &Now, mut q: Rect, w: &mut Vec<Wish>) {
        // What to show
        let mut bar = q.top(u.u(30.0));
        let cw = bar.w / 3.0;
        for (i, (icon, name)) in [(Icon::Swords, t("Wojny", "Wars")), (Icon::Volcano, t("Klęski", "Calamities")), (Icon::Town, t("Ludy", "Peoples"))].into_iter().enumerate() {
            let c = bar.left(cw).inset(u.u(2.0), 0.0);
            let h = u.touch(id("shelf", i as u64), c);
            let lit = u.ease(id("shelf on", i as u64), self.shelves[i] as u8 as f32, 14.0);
            u.p.fill(c, u.u(5.0), alpha(BRASS, 0.05 + 0.08 * h.warm + 0.15 * lit));
            u.p.outline(c, u.u(5.0), u.k.max(1.0), alpha(BRASS, 0.18 + 0.4 * lit));
            let tw = u.text_width(Face::Bold, 12.5, name);
            let x = c.x + (c.w - tw - u.u(21.0)) * 0.5;
            let col = blend(FAINT, IVORY, lit);
            u.p.icon(icon, rect(x, c.y + u.u(7.5), u.u(15.0), u.u(15.0)), col, blend(FAINT, BRASS, lit));
            u.write(rect(x + u.u(21.0), c.y, tw, c.h), Face::Bold, 12.5, col, Align::Left, name);
            if h.click { self.shelves[i] = !self.shelves[i]; u.ticks.push(Tick::Toggle); }
        }
        q.top(u.u(8.0));
        self.remember(u, s, q.w - u.u(44.0));
        if self.rows.is_empty() { u.para(q, Face::Slant, 14.0, FAINT, t("Świat dopiero pisze swoją historię.", "The world is only beginning to write its history.")); return; }
        let list = id("chronicle", 0);
        let mut y = u.begin_scroll(list, q);
        let mut go = None;
        for (i, row) in self.rows.iter().enumerate().rev() {
            let c = rect(q.x, y, q.w - u.u(8.0), row.h);
            y += row.h;
            if c.bottom() < q.y || c.y > q.bottom() { continue; }
            let h = u.touch(id("entry", i as u64), c);
            if h.warm > 0.0 { u.p.fill(c, u.u(4.0), alpha(BRASS, 0.12 * h.warm)); }
            u.p.fill(rect(c.x, c.y + u.u(8.0), u.u(2.0), c.h - u.u(16.0)), u.u(1.0), alpha(row.col, 0.85));
            u.p.icon(row.icon, rect(c.x + u.u(10.0), c.y + u.u(9.0), u.u(18.0), u.u(18.0)), rgb(0xe3dac6), row.col);
            let x = c.x + u.u(36.0);
            let lh = (13.5 * u.k * 1.38).round();
            u.write(rect(x, c.y + u.u(6.0), c.w, u.u(15.0)), Face::Text, 11.5, FAINT, Align::Left, &story::year(row.year));
            for (j, l) in row.lines.iter().enumerate() { u.write(rect(x, c.y + u.u(21.0) + j as f32 * lh, c.w, lh), Face::Text, 13.5, blend(rgb(0xd9d0bc), IVORY, h.warm), Align::Left, l); }
            if h.click { go = Some(row.index); }
        }
        u.end_scroll(list, q, y);
        if let Some(e) = go.and_then(|i| s.news.get(i)) { u.ticks.push(Tick::Press); w.push(Wish::Go(e.pos, 38.0)); }
    }
    /// Keeps the lines of the chronicle broken and measured, because there may be thousands.
    fn remember(&mut self, u: &mut Ui, s: &Stage, width: f32) {
        let shelf = self.shelves.iter().enumerate().map(|(i, v)| (*v as u8) << i).sum();
        let what = (s.era as usize, (width * 8.0) as u32, shelf, story::polish() as u8);
        if what != self.rows_for || s.news.len() < self.rows_len { u.forget(id("chronicle", 0)); self.rows.clear(); self.rows_len = 0; self.rows_for = what; }
        let (old, mut more) = (self.rows.len(), 0.0);
        for (i, e) in s.news.iter().enumerate().skip(self.rows_len) {
            if e.weight < 2 || !self.shelves[story::shelf(&e.fact) as usize] { continue; }
            let (icon, text) = story::tell(e);
            let lines = u.p.wrap(Face::Text, 13.5 * u.k, width, &text);
            let h = u.u(21.0) + lines.len() as f32 * (13.5 * u.k * 1.38).round() + u.u(8.0);
            self.rows.push(Row { index: i, icon, col: story::mood(&e.fact), year: 1 + (e.tick / YEAR) as u32, lines, h });
            more += h;
        }
        self.rows_len = s.news.len();
        // New entries come at the top; what is being read stays where it is.
        if old > 0 && more > 0.0 { u.lengthen(id("chronicle", 0), more); }
    }
    fn realms(&mut self, u: &mut Ui, s: &Stage, q: Rect, w: &mut Vec<Wish>) {
        let Some(f) = s.frame() else { return };
        let mut l: Vec<&StateView> = f.states.iter().collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.people));
        if l.is_empty() { u.para(q, Face::Slant, 14.0, FAINT, t("Nie ma jeszcze żadnego państwa.", "There is no state yet.")); return; }
        let most = l[0].people.max(1) as f32;
        let list = id("realms", 0);
        let mut y = u.begin_scroll(list, q);
        for x in l {
            let c = rect(q.x, y, q.w - u.u(8.0), u.u(62.0));
            y += c.h + u.u(2.0);
            if c.bottom() < q.y || c.y > q.bottom() { continue; }
            let h = u.touch(id("realm", x.id.0 as u64), c);
            let on = self.focus == Focus::State(x.id);
            if h.warm > 0.0 || on { u.p.fill(c, u.u(4.0), alpha(BRASS, 0.12 * h.warm + if on { 0.14 } else { 0.0 })); }
            arms(u, rect(c.x + u.u(4.0), c.y + u.u(10.0), u.u(34.0), u.u(34.0)), x.hue, x.emblem);
            let tx = c.x + u.u(48.0);
            let tw = c.right() - tx - u.u(6.0);
            let name = u.p.fit(Face::Bold, 14.5 * u.k, tw - u.u(24.0), &realm(x.culture, &x.name));
            u.write(rect(tx, c.y + u.u(5.0), tw, u.u(20.0)), Face::Bold, 14.5, IVORY, Align::Left, &name);
            if x.wars > 0 { u.p.icon(Icon::Swords, rect(c.right() - u.u(22.0), c.y + u.u(7.0), u.u(16.0), u.u(16.0)), RUST, RUST); }
            let line = format!("{} · {} · {}", folk(x.people as u64), count(x.towns as u64, ["osada", "osady", "osad"], ["town", "towns"]), epoch(x.epoch));
            let line = u.p.fit(Face::Text, 12.5 * u.k, tw, &line);
            u.write(rect(tx, c.y + u.u(25.0), tw, u.u(17.0)), Face::Text, 12.5, MUTED, Align::Left, &line);
            let k = hue(x.hue);
            u.p.fill(rect(tx, c.y + u.u(48.0), tw, u.u(4.0)), u.u(2.0), rgb(0x0b0c0f));
            u.p.fill(rect(tx, c.y + u.u(48.0), tw * (x.people as f32 / most).max(0.01), u.u(4.0)), u.u(2.0), [k[0], k[1], k[2], 255]);
            if h.click { u.ticks.push(Tick::Press); self.select(Focus::State(x.id)); w.push(Wish::Select(Focus::State(x.id))); if let Some(t) = s.town(x.capital) { w.push(Wish::Go(t.pos, 70.0)); } }
        }
        u.end_scroll(list, q, y);
    }
    fn charts(&mut self, u: &mut Ui, s: &Stage, q: Rect, w: &mut Vec<Wish>) {
        if self.records.is_none() || self.records_age > 3.0 { self.records_age = 0.0; w.push(Wish::Records); }
        let Some(rec) = self.records.take() else { u.para(q, Face::Slant, 14.0, FAINT, t("Zbieram dane…", "Collecting data…")); return };
        crate::charts::draw(u, s, &rec, q);
        self.records = Some(rec);
    }

    // Right edge: news that has just come
    fn toasts(&mut self, u: &mut Ui, w: &mut Vec<Wish>) {
        if self.page != Page::None { return; }
        let tw = u.u(330.0);
        // News waits below the open menu of maps, or it would cover the names there and take the click.
        let down = u.ease(id("news down", 0), if self.layers_open { MAPS_ROW * Layer::ALL.len() as f32 + 12.0 } else { 0.0 }, 14.0);
        let mut y = u.u(14.0 + 44.0 + 10.0 + down);
        let mut gone = None;
        for (i, x) in self.toasts.iter_mut().enumerate() {
            let show = smooth(0.0, 0.35, x.age) * smooth(9.0, 8.0, x.age);
            let (icon, text) = story::tell(&x.entry);
            let lines = u.p.wrap(Face::Text, 13.5 * u.k, tw - u.u(52.0), &text);
            let lh = (13.5 * u.k * 1.38).round();
            let h = lines.len() as f32 * lh + u.u(18.0);
            let r = rect(u.size.x - u.u(16.0) - tw + (1.0 - show) * u.u(20.0), y, tw, h);
            y += (h + u.u(6.0)) * smooth(9.0, 8.4, x.age);
            let hit = u.touch(id("toast", x.entry.tick ^ (x.entry.pos.x.to_bits() as u64) << 20), r);
            if hit.warm < 0.5 { x.age += u.dt; }
            let was = u.p.fade;
            u.p.fade = was * show;
            u.sheet(r, 0.88);
            let col = story::mood(&x.entry.fact);
            if hit.warm > 0.0 { u.p.fill(r, u.u(7.0), alpha(BRASS, 0.10 * hit.warm)); }
            u.p.fill(rect(r.x + u.u(5.0), r.y + u.u(9.0), u.u(2.0), r.h - u.u(18.0)), u.u(1.0), col);
            u.p.icon(icon, rect(r.x + u.u(15.0), r.y + u.u(9.0), u.u(20.0), u.u(20.0)), rgb(0xe3dac6), col);
            for (j, l) in lines.iter().enumerate() { u.write(rect(r.x + u.u(44.0), r.y + u.u(9.0) + j as f32 * lh, tw, lh), Face::Text, 13.5, IVORY, Align::Left, l); }
            u.p.fade = was;
            if hit.click { u.ticks.push(Tick::Press); w.push(Wish::Go(x.entry.pos, 38.0)); x.age = x.age.max(8.2); }
            if x.age > 9.0 { gone = Some(i); }
        }
        if let Some(i) = gone { self.toasts.remove(i); }
    }

    // Left: the card of the chosen thing
    fn card(&mut self, u: &mut Ui, s: &Stage, n: &Now, w: &mut Vec<Wish>) {
        let Some(f) = s.frame() else { return };
        let fresh = match (&f.detail, self.focus) { (Detail::Person(d), Focus::Person(i)) => d.id == i, (Detail::Town(d), Focus::Town(i)) => d.id == i, (Detail::State(d), Focus::State(i)) => d.id == i, (Detail::Building(d), Focus::Building(i)) => d.id == i, (Detail::Beast(d), Focus::Beast(i)) => d.id == i, (Detail::Line(d), Focus::Line(i)) => d.id == i, (Detail::Airship(d), Focus::Airship(i)) => d.id == i, _ => false };
        if matches!(f.detail, Detail::Gone) && self.focus != Focus::None { self.past.retain(|p| *p != self.focus); self.focus = self.past.pop().unwrap_or_default(); w.push(Wish::Select(self.focus)); return; }
        if !fresh && self.ground.is_none() { return; }
        let (cw, k) = (u.u(330.0), u.k.round().max(1.0));
        let top = u.u(14.0 + 74.0 + 6.0 + 30.0 + 10.0);
        let most = self.floor(u, u.u(16.0), u.u(16.0) + cw) - top;
        let h = self.card_h.clamp(u.u(60.0), most);
        let r = rect(u.u(16.0), top, cw, h);
        u.panel(r);
        let pad = u.u(16.0);
        let inner = r.grow(-pad);
        let scroll = id("card", 0);
        // Another card begins at its top, however it has been opened.
        if self.read != self.focus { self.read = self.focus; u.forget(scroll); }
        let y0 = u.begin_scroll(scroll, rect(r.x, r.y + u.u(4.0), r.w - u.u(4.0), r.h - u.u(8.0)));
        let mut c = Card { x: inner.x, w: inner.w, y: y0 + pad - u.u(4.0), jump: None, name: String::new() };
        if let Some(p) = self.ground.filter(|_| self.focus == Focus::None) { ground_card(u, s, &mut c, p); }
        else { match &f.detail { Detail::Person(d) => person_card(u, s, &mut c, d, n, w), Detail::Town(d) => town_card(u, &mut c, d), Detail::State(d) => state_card(u, &mut c, d, &mut self.all_lore), Detail::Building(d) => building_card(u, &mut c, d), Detail::Beast(d) => beast_card(u, &mut c, d), Detail::Line(d) => line_card(u, &mut c, d, n, w), Detail::Airship(d) => airship_card(u, &mut c, d, n, w), _ => {} } }
        self.card_h = c.y - y0 + pad + u.u(4.0);
        u.end_scroll(scroll, rect(r.x, r.y + u.u(4.0), r.w - u.u(4.0), r.h - u.u(8.0)), c.y + pad - u.u(4.0));
        // Back and close. When the card has been moved up, its name stays with them.
        let b = u.u(26.0);
        let up = smooth(u.u(14.0), u.u(34.0), r.y + u.u(4.0) - y0);
        if up > 0.0 {
            let (top, rad) = (rect(r.x + k, r.y + k, r.w - 2.0 * k, b + u.u(13.0)), u.u(6.0));
            u.block(top);
            let ground = alpha(rgb(0x20232b), up);
            u.p.fill(rect(top.x, top.y, top.w, top.h - rad), rad, ground);
            u.p.fill(rect(top.x, top.y + rad, top.w, top.h - rad), 0.0, ground);
            u.p.fill(rect(top.x, top.bottom(), top.w, k), 0.0, alpha(BRASS, 0.42 * up));
            let name = u.p.fit(Face::Bold, 15.0 * u.k, inner.w - 2.0 * b - u.u(8.0), &c.name);
            u.write(rect(inner.x, r.y + u.u(8.0), inner.w, b), Face::Bold, 15.0, alpha(IVORY, up), Align::Left, &name);
        }
        if u.icon_button(id("card close", 0), rect(r.right() - b - u.u(8.0), r.y + u.u(8.0), b, b), Icon::Close, false, t("Zamknij", "Close"), "") { self.select(Focus::None); w.push(Wish::Select(Focus::None)); }
        else if !self.past.is_empty() && u.icon_button(id("card back", 0), rect(r.right() - 2.0 * b - u.u(10.0), r.y + u.u(8.0), b, b), Icon::Back, false, t("Poprzednia karta", "Previous card"), "") { self.focus = self.past.pop().unwrap(); w.push(Wish::Select(self.focus)); }
        if let Some(j) = c.jump { u.ticks.push(Tick::Press); u.forget(scroll); self.select(j); w.push(Wish::Select(j)); if let Some(p) = s.place(j) { let d = match j { Focus::Person(_) | Focus::Beast(_) => 14.0, Focus::Building(_) => 20.0, Focus::State(_) => 90.0, Focus::Line(_) => 26.0, Focus::Airship(_) => 34.0, _ => 42.0 }; w.push(Wish::Go(p, d)); } }
    }

    /// One piece of advice at a time, gone as soon as it is followed.
    fn lesson(&mut self, u: &mut Ui, n: &mut Now) {
        if !n.set.hints { self.lesson = None; return; }
        let k = |a: Action| n.set.keys.label(a);
        let all: [(Icon, String); 5] = [
            (Icon::Globe, { let (a, b, c, d) = (k(Action::North), k(Action::West), k(Action::South), k(Action::East)); say!("Przeciągnij prawym przyciskiem albo użyj {a} {b} {c} {d}, żeby przesunąć widok. Kółko przybliża i oddala.", "Drag with the right button or use {a} {b} {c} {d} to move around. The wheel zooms.") }),
            (Icon::Person, t("Kliknij osobę, dom albo nazwę osady, żeby poznać szczegóły.", "Click a person, a house or the name of a town to learn more.").into()),
            (Icon::Element, t("Wybierz moc z tacy na dole i użyj jej na świecie.", "Pick a power from the tray below and use it on the world.").into()),
            (Icon::Clock, { let (a, b) = (k(Action::Pause), k(Action::Speed3)); say!("{a} zatrzymuje czas, a {b} mocno go przyspiesza.", "{a} stops time, {b} makes it run fast.") }),
            (Icon::Eye, { let a = k(Action::Observer); say!("{a} włącza obserwatora: kamera sama znajdzie ciekawe miejsca.", "{a} starts the observer: the camera finds interesting places by itself.") }),
        ];
        let Some(i) = (0..all.len()).find(|i| n.set.learnt & (1 << i) == 0) else { n.set.hints = false; return };
        self.lesson = Some(i as u32);
        let (icon, text) = &all[i];
        let w = u.u(430.0);
        let show = u.appear(id("lesson", i as u64), 1.0, 5.0);
        let th = u.para_height(w - u.u(110.0), Face::Text, 14.0, text);
        let h = (th + u.u(24.0)).max(u.u(52.0));
        // Room is left for the notes that explain the powers of an open group.
        let up = u.u(14.0 + 50.0 + 14.0) + if self.group.is_some() { u.u(58.0 + 94.0) } else { 0.0 };
        let up = u.ease(id("lesson up", 0), up, 12.0);
        let r = rect((u.size.x - w) * 0.5, u.size.y - up - h + (1.0 - show) * u.u(10.0), w, h);
        let was = u.p.fade;
        u.p.fade = was * show;
        u.block(r);
        u.sheet(r, 0.93);
        u.p.icon(*icon, rect(r.x + u.u(16.0), r.y + (h - u.u(24.0)) * 0.5, u.u(24.0), u.u(24.0)), IVORY, BRASS);
        u.para(rect(r.x + u.u(54.0), r.y + (h - th) * 0.5, w - u.u(110.0), th), Face::Text, 14.0, IVORY, text);
        let b = u.u(28.0);
        if u.icon_button(id("lesson done", i as u64), rect(r.right() - b - u.u(12.0), r.y + (h - b) * 0.5, b, b), Icon::Check, false, t("Rozumiem", "Got it"), "") { n.set.learnt |= 1 << i; }
        // Small marks show how many are left.
        for j in 0..all.len() { u.p.disc(vec2(r.mid().x + (j as f32 - 2.0) * u.u(9.0), r.bottom() - u.u(6.0)), u.u(1.8), alpha(if j == i { GOLD } else { BRASS }, if j <= i { 0.9 } else { 0.3 })); }
        u.p.fade = was;
    }
    pub fn message(&mut self, u: &mut Ui) {
        let Some((text, icon, age)) = &mut self.message else { return };
        *age += u.dt;
        // Long enough to be read.
        let last = 3.0 + (text.chars().count() as f32 - 30.0).max(0.0) * 0.06;
        let show = smooth(0.0, 0.15, *age) * smooth(last, last - 0.5, *age);
        if *age > last { self.message = None; return; }
        let w = u.text_width(Face::Bold, 14.5, text) + u.u(58.0);
        let r = rect((u.size.x - w) * 0.5, u.u(74.0), w, u.u(38.0));
        u.p.fade = show;
        u.sheet(r, 0.94);
        u.p.icon(*icon, rect(r.x + u.u(12.0), r.y + u.u(9.0), u.u(20.0), u.u(20.0)), IVORY, BRASS);
        u.write(rect(r.x + u.u(42.0), r.y, r.w, r.h), Face::Bold, 14.5, IVORY, Align::Left, text);
        u.p.fade = 1.0;
    }

    /// The small window: a picture with one line and, under the mouse, a few buttons.
    fn mini(&mut self, u: &mut Ui, s: &Stage, n: &mut Now, w: &mut Vec<Wish>) {
        let hover = u.ease(id("mini hover", 0), (u.input.inside && n.quiet < 2.5) as u8 as f32, 12.0);
        if let (true, Some(f)) = (n.watching || n.observer.is_some(), s.frame()) {
            let h = u.u(46.0);
            u.p.grade(rect(0.0, u.size.y - h * 1.5, u.size.x, h * 1.5), 0.0, [0, 0, 0, 0], [0, 0, 0, 190]);
            let year = story::year(1 + (f.tick / YEAR) as u32);
            let yw = u.text_width(Face::Text, 11.5, &year);
            let x = u.u(10.0);
            let room = u.size.x - x * 2.0;
            let mut tx = x;
            if let Some(c) = n.observer {
            if let Some((h2, e)) = c.arms { arms(u, rect(x, u.size.y - u.u(35.0), u.u(24.0), u.u(24.0)), h2, e); } else { u.p.icon(c.icon, rect(x, u.size.y - u.u(34.0), u.u(22.0), u.u(22.0)), IVORY, GOLD); }
            tx += u.u(32.0);
            let title = u.p.fit(Face::Bold, 13.5 * u.k, room - u.u(40.0) - yw, &c.title);
            u.write(rect(tx, u.size.y - u.u(38.0), room, u.u(17.0)), Face::Bold, 13.5, IVORY, Align::Left, &title);
            let text = u.p.fit(Face::Text, 11.5 * u.k, room - u.u(32.0), &c.text);
            u.write(rect(tx, u.size.y - u.u(22.0), room, u.u(15.0)), Face::Text, 11.5, rgb(0xcfc7b4), Align::Left, &text);
            }
            u.write(rect(x, u.size.y - u.u(38.0), room, u.u(17.0)), Face::Text, 11.5, rgb(0xcfc7b4), Align::Right, &year);
        }
        if hover > 0.0 {
            u.p.fade = hover;
            let b = u.u(30.0);
            let r = rect(u.size.x - 4.0 * b - u.u(12.0), u.u(6.0), 4.0 * b + u.u(6.0), b + u.u(6.0));
            u.block(r);
            u.sheet(r, 0.90);
            let mut q = r.grow(-u.u(3.0));
            if u.icon_button(id("mini pause", 0), q.left(b), if n.paused { Icon::Play } else { Icon::Pause }, n.paused, if n.paused { t("Wznów", "Resume") } else { t("Pauza", "Pause") }, "") { w.push(Wish::Pause); }
            if u.icon_button(id("mini skip", 0), q.left(b), Icon::Right, false, t("Pokaż coś innego", "Show something else"), "") { w.push(Wish::Skip); }
            if u.icon_button(id("mini back", 0), q.left(b), Icon::Window, false, t("Zwykłe okno", "Normal window"), "") { w.push(Wish::Window); }
            if u.icon_button(id("mini close", 0), q.left(b), Icon::Close, false, t("Zapisz i zamknij", "Save and close"), "") { w.push(Wish::Close); }
            // Corner to pull at
            for i in 0..3 { let d = u.u(5.0 + i as f32 * 4.0); u.p.line(vec2(u.size.x - d, u.size.y - u.u(2.0)), vec2(u.size.x - u.u(2.0), u.size.y - d), u.k.max(1.0), alpha(IVORY, 0.5)); }
            u.p.fade = 1.0;
        }
    }
}

/// The observer's line at the bottom of the picture.
/// Sign of a party over its people, and where it is.
fn sign(u: &mut Ui, s: &Stage, p: &PartyView, at: Vec2, show: f32) -> Option<Rect> {
    let k = u.k;
    let icon = match p.errand { Errand::Conquer | Errand::Defend => Icon::Swords, Errand::Raid => Icon::Beast, Errand::Settle => Icon::Town, Errand::Refuge => Icon::People, Errand::Move => Icon::Tazgar, Errand::Scout => Icon::Person, Errand::Home => return None };
    let (q, _) = s.view.project(vec3(at.x, s.ground.surface(at) + 1.3, at.y))?;
    let r = 10.5 * k;
    if u.covered(rect(q.x, q.y, 0.0, 0.0).grow(r)) { return None; }
    let c = if p.hue == 255 { [150, 140, 120] } else { hue(p.hue) };
    let beat = if p.fighting { 1.0 + 0.12 * (u.time * 7.0).sin() } else { 1.0 };
    u.p.disc(q + vec2(0.0, k), r * beat + 1.5 * k, [0, 0, 0, (110.0 * show) as u8]);
    u.p.disc(q, r * beat, alpha([c[0], c[1], c[2], 255], show));
    u.p.icon(icon, rect(q.x - r * 0.68, q.y - r * 0.68, r * 1.36, r * 1.36), alpha(rgb(0xfff8e8), show), alpha(rgb(0xfff8e8), show));
    Some(rect(q.x, q.y, 0.0, 0.0).grow(r * beat + k))
}
/// Shows whom the observer speaks about: clearly at first, then only faintly.
fn point(u: &mut Ui, s: &Stage, m: Mark) {
    let show = smooth(0.0, 0.7, m.age) * (0.35 + 0.65 * smooth(9.0, 5.0, m.age));
    if let Some(p) = m.party.and_then(|i| s.frame()?.parties.iter().find(|p| p.id == i)) { sign(u, s, p, m.at, show); return; }
    let Some((q, _)) = s.view.project(vec3(m.at.x, s.ground.surface(m.at) + 0.62, m.at.y)) else { return };
    let q = q - vec2(0.0, u.u(5.0) + u.u(1.5) * (u.time * 2.2).sin());
    let (a, b) = (vec2(q.x - u.u(7.0), q.y - u.u(6.5)), vec2(q.x + u.u(7.0), q.y - u.u(6.5)));
    let d = vec2(0.0, u.u(1.0));
    for (c, w, d) in [(alpha([0, 0, 0, 170], show), 5.0, d), (alpha(rgb(0xf2cf7c), show), 2.8, Vec2::ZERO)] { u.p.line2(a + d, q + d, u.u(w), c, c); u.p.line2(q + d, b + d, u.u(w), c, c); }
}
fn caption(u: &mut Ui, c: &Caption, show: f32, left: f32) {
    let h = u.u(150.0);
    let mark = id(&c.title, 77);
    let come = u.appear(mark, 1.0, 3.5) * smooth(0.0, 0.8, left);
    u.p.grade(rect(0.0, u.size.y - h, u.size.x, h), 0.0, [0, 0, 0, 0], [0, 0, 0, (150.0 * show * come) as u8]);
    let was = u.p.fade;
    u.p.fade = was * show * come;
    let x = u.u(30.0) + (1.0 - come) * u.u(14.0);
    let y = u.size.y - u.u(84.0);
    let s = u.u(46.0);
    if let Some((hue, e)) = c.arms { arms(u, rect(x, y, s, s), hue, e); } else { u.p.icon(c.icon, rect(x + u.u(3.0), y + u.u(3.0), u.u(40.0), u.u(40.0)), IVORY, GOLD); }
    let tx = x + u.u(62.0);
    let room = u.size.x - tx - u.u(40.0);
    let title = u.p.fit(Face::Bold, 25.0 * u.k, room, &c.title);
    let text = u.p.fit(Face::Text, 16.0 * u.k, room, &c.text);
    for (d, a, b) in [(vec2(0.0, u.u(1.5)), [0, 0, 0, 170], [0, 0, 0, 170]), (Vec2::ZERO, IVORY, rgb(0xd6cdb9))] {
        u.write(rect(tx + d.x, y - u.u(3.0) + d.y, room, u.u(30.0)), Face::Bold, 25.0, a, Align::Left, &title);
        u.write(rect(tx + d.x, y + u.u(27.0) + d.y, room, u.u(20.0)), Face::Text, 16.0, b, Align::Left, &text);
    }
    u.p.fade = was;
}

// ---- cards ---------------------------------------------------------------------------------------------------

/// Column of rows; `jump` is another thing chosen inside the card.
struct Card { x: f32, w: f32, y: f32, jump: Option<Focus>, name: String }
impl Card {
    fn row(&mut self, h: f32) -> Rect { let r = rect(self.x, self.y, self.w, h); self.y += h; r }
    fn title(&mut self, u: &mut Ui, s: &str, sub: &str, sign: Option<(u8, u16)>, icon: Icon) {
        self.name = s.into();
        let a = u.u(40.0);
        let r = self.row(u.u(46.0));
        if let Some((h, e)) = sign { arms(u, rect(r.x - u.u(2.0), r.y + u.u(2.0), a, a), h, e); } else { u.p.icon(icon, rect(r.x, r.y + u.u(4.0), u.u(34.0), u.u(34.0)), IVORY, BRASS); }
        let x = r.x + u.u(50.0);
        let w = r.w - u.u(50.0);
        let t = u.p.fit(Face::Bold, 18.0 * u.k, w - u.u(56.0), s);
        u.write(rect(x, r.y + u.u(1.0), w, u.u(24.0)), Face::Bold, 18.0, IVORY, Align::Left, &t);
        let t = u.p.fit(Face::Text, 13.0 * u.k, w, sub);
        u.write(rect(x, r.y + u.u(24.0), w, u.u(18.0)), Face::Text, 13.0, MUTED, Align::Left, &t);
        self.y += u.u(4.0);
    }
    fn head(&mut self, u: &mut Ui, s: &str) { self.y += u.u(10.0); let r = self.row(u.u(18.0)); u.caps(r, 11.0, BRASS, Align::Left, s); let w = u.p.width(Face::Bold, 11.0 * u.k, 0.13, &s.to_uppercase()); u.rule(rect(r.x + w + u.u(10.0), r.mid().y, r.w - w - u.u(10.0), 1.0)); self.y += u.u(3.0); }
    fn line(&mut self, u: &mut Ui, icon: Icon, a: &str, b: &str) {
        let r = self.row(u.u(22.0));
        u.p.icon(icon, rect(r.x, r.y + u.u(3.0), u.u(16.0), u.u(16.0)), MUTED, BRASS);
        u.write(rect(r.x + u.u(24.0), r.y, r.w, r.h), Face::Text, 13.5, rgb(0xd0c7b3), Align::Left, a);
        let w = u.text_width(Face::Text, 13.5, a) + u.u(34.0);
        let b = u.p.fit(Face::Bold, 13.5 * u.k, r.w - w, b);
        u.write(r, Face::Bold, 13.5, IVORY, Align::Right, &b);
    }
    /// Line leading to another card.
    fn link(&mut self, u: &mut Ui, icon: Icon, a: &str, b: &str, to: Focus, sign: Option<(u8, u16)>) {
        let r = self.row(u.u(24.0));
        let key = match to { Focus::Person(i) => i.0 as u64, Focus::Town(i) => 1 << 40 | i.0 as u64, Focus::State(i) => 2 << 40 | i.0 as u64, Focus::Building(i) => 3 << 40 | i.0 as u64, Focus::Beast(i) => 4 << 40 | i.0 as u64, Focus::Line(i) => 5 << 40 | i.0 as u64, Focus::Airship(i) => 6 << 40 | i.0 as u64, Focus::None => 0 };
        let h = u.touch(id("link", key ^ (self.y as u64) << 45), r.inset(-u.u(6.0), 0.0));
        if h.warm > 0.0 { u.p.fill(r.inset(-u.u(6.0), 0.0), u.u(4.0), alpha(BRASS, 0.14 * h.warm)); }
        if let Some((hue, e)) = sign { arms(u, rect(r.x - u.u(1.0), r.y + u.u(3.0), u.u(18.0), u.u(18.0)), hue, e); } else { u.p.icon(icon, rect(r.x, r.y + u.u(4.0), u.u(16.0), u.u(16.0)), MUTED, BRASS); }
        let bw = u.text_width(Face::Text, 12.5, b);
        let name = u.p.fit(Face::Bold, 13.5 * u.k, r.w - u.u(30.0) - bw, a);
        u.write(rect(r.x + u.u(24.0), r.y, r.w, r.h), Face::Bold, 13.5, blend(rgb(0xe6ddc9), GOLD, h.warm), Align::Left, &name);
        u.write(r, Face::Text, 12.5, MUTED, Align::Right, b);
        if h.click { self.jump = Some(to); }
    }
    /// Line that unfolds something or folds it up. Says whether it has been clicked.
    fn fold(&mut self, u: &mut Ui, key: &str, text: &str) -> bool {
        let r = self.row(u.u(24.0));
        let h = u.touch(id(key, 0), r.inset(-u.u(6.0), 0.0));
        if h.warm > 0.0 { u.p.fill(r.inset(-u.u(6.0), 0.0), u.u(4.0), alpha(BRASS, 0.14 * h.warm)); }
        u.write(rect(r.x + u.u(24.0), r.y, r.w, r.h), Face::Bold, 12.5, blend(BRASS, GOLD, h.warm), Align::Left, text);
        if h.click { u.ticks.push(Tick::Press); }
        h.click
    }
    /// Share from 0 to 1 as a bar; green when high is good.
    fn bar(&mut self, u: &mut Ui, icon: Icon, name: &str, v: f32, good: bool, value: &str) {
        let r = self.row(u.u(22.0));
        u.p.icon(icon, rect(r.x, r.y + u.u(3.0), u.u(16.0), u.u(16.0)), MUTED, BRASS);
        let name = u.p.fit(Face::Text, 13.0 * u.k, r.w * 0.58, name);
        u.write(rect(r.x + u.u(24.0), r.y, r.w, r.h), Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, &name);
        // Long names push the bar to the right instead of running into it.
        let x = r.x + u.u(122.0).max(u.u(24.0 + 12.0) + u.text_width(Face::Text, 13.0, &name));
        let vw = if value.is_empty() { 0.0 } else { u.u(56.0) };
        let b = rect(x, r.y + u.u(8.5), r.right() - x - vw, u.u(5.0));
        let v = v.clamp(0.0, 1.0);
        let k = if good { v } else { 1.0 - v };
        let col = if k < 0.5 { blend(RUST, BRASS, k * 2.0) } else { blend(BRASS, MOSS, k * 2.0 - 1.0) };
        u.p.fill(b, b.h * 0.5, rgb(0x0b0c0f));
        if v > 0.01 { u.p.fill(rect(b.x, b.y, (b.w * v).max(b.h), b.h), b.h * 0.5, col); }
        if vw > 0.0 { u.write(r, Face::Bold, 12.5, IVORY, Align::Right, value); }
    }
    fn chips(&mut self, u: &mut Ui, l: &[(String, Col)]) {
        if l.is_empty() { return; }
        self.y += u.u(4.0);
        let h = u.u(22.0);
        let mut x = self.x;
        for (s, c) in l {
            let w = u.text_width(Face::Bold, 12.0, s) + u.u(16.0);
            if x + w > self.x + self.w && x > self.x { x = self.x; self.y += h + u.u(4.0); }
            let r = rect(x, self.y, w, h);
            u.p.fill(r, h * 0.5, alpha(*c, 0.17));
            u.p.outline(r, h * 0.5, u.k.max(1.0), alpha(*c, 0.45));
            u.write(r, Face::Bold, 12.0, blend(*c, IVORY, 0.45), Align::Mid, s);
            x += w + u.u(5.0);
        }
        self.y += h + u.u(4.0);
    }
    /// A name with a sentence about it below, set in from the icons.
    fn note(&mut self, u: &mut Ui, name: &str, s: &str) {
        let x = u.u(24.0);
        if !name.is_empty() { let r = self.row(u.u(20.0)); u.write(rect(r.x + x, r.y, r.w - x, r.h), Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, name); }
        let h = u.para(rect(self.x + x, self.y, self.w - x, 0.0), Face::Text, 12.0, MUTED, s);
        self.y += h + u.u(3.0);
    }
    fn text(&mut self, u: &mut Ui, f: Face, c: Col, s: &str) { let h = u.para(rect(self.x, self.y, self.w, 0.0), f, 13.0, c, s); self.y += h; }
}

fn person_card(u: &mut Ui, s: &Stage, c: &mut Card, d: &PersonDetail, n: &Now, w: &mut Vec<Wish>) {
    let who = if d.leader { story::ruler(d.culture, d.female) } else { story::calling(d) };
    let sub = format!("{who} · {}", years(d.age as u64));
    c.title(u, &d.name, &sub, None, story::culture_icon(d.culture));
    c.text(u, Face::Slant, rgb(0xe3cf9f), story::doing(d));
    let mut l: Vec<(String, Col)> = story::traits(d.traits, d.female).into_iter().map(|t| (t.to_string(), BRASS)).collect();
    if d.sick { l.push((if d.female { t("chora", "ill") } else { t("chory", "ill") }.into(), rgb(0x9cc05a))); }
    if d.dose > 0.5 { l.push((t("choroba popromienna", "radiation sickness").into(), rgb(0xd8e04a))); }
    c.chips(u, &l);
    c.y += u.u(4.0);
    c.bar(u, Icon::Heart, t("Zdrowie", "Health"), d.hp / 100.0, true, "");
    c.bar(u, Icon::Food, t("Sytość", "Fed"), 1.0 - d.hunger, true, "");
    c.bar(u, if d.mood < 0.4 { Icon::Sad } else { Icon::Mood }, t("Nastrój", "Mood"), d.mood, true, "");
    c.bar(u, Icon::Moon, t("Siły", "Energy"), 1.0 - d.tired, true, "");
    c.y += u.u(4.0);
    if let Some((i, name)) = &d.town { c.link(u, Icon::Town, name, "", Focus::Town(*i), None); }
    if let Some((i, name, h, e, cu)) = &d.state { c.link(u, Icon::Banner, &realm(*cu, name), "", Focus::State(*i), Some((*h, *e))); }
    if d.spouse.is_some() || !d.parents.is_empty() || !d.kids.is_empty() {
        c.head(u, t("Rodzina", "Family"));
        if let Some(k) = &d.spouse { c.link(u, Icon::Heart, &k.name, if d.female { t("mąż", "husband") } else { t("żona", "wife") }, Focus::Person(k.id), None); }
        for k in &d.parents { c.link(u, Icon::Person, &k.name, t("rodzic", "parent"), Focus::Person(k.id), None); }
        for k in d.kids.iter().take(6) { c.link(u, Icon::Person, &k.name, t("dziecko", "child"), Focus::Person(k.id), None); }
    }
    // The first settlers came into this world grown up.
    let grown = |e: &(u32, Life)| e.1 == Life::Born && d.age > 1.5 && e.0 == 0;
    if d.story.iter().any(|e| !grown(e)) {
        c.head(u, t("Życie", "Life"));
        for (y, e) in d.story.iter().rev().filter(|e| !grown(e)).take(7) {
            let r = c.row(u.u(20.0));
            u.write(rect(r.x, r.y, u.u(64.0), r.h), Face::Text, 12.0, FAINT, Align::Left, &story::year(1 + *y));
            let l = u.p.fit(Face::Text, 13.0 * u.k, r.w - u.u(66.0), &story::life(*e, d.female));
            u.write(rect(r.x + u.u(66.0), r.y, r.w, r.h), Face::Text, 13.0, rgb(0xd9d0bc), Align::Left, &l);
        }
    }
    c.y += u.u(10.0);
    let r = c.row(u.u(32.0));
    let half = (r.w - u.u(8.0)) * 0.5;
    let on = n.following;
    if u.button(id("follow", 0), rect(r.x, r.y, half, r.h), if on { Look::Brass } else { Look::Plain }, Some(Icon::Target), if on { t("Śledzę", "Following") } else { t("Śledź", "Follow") }) { w.push(Wish::Follow(!on)); }
    if u.button(id("favourite", 0), rect(r.x + half + u.u(8.0), r.y, half, r.h), if d.favourite { Look::Brass } else { Look::Plain }, Some(Icon::Star), if d.favourite { t("Ważna osoba", "Marked") } else { t("Oznacz", "Mark") }) { w.push(Wish::Favourite(d.id, !d.favourite)); }
    let _ = s;
}
fn town_card(u: &mut Ui, c: &mut Card, d: &TownDetail) {
    let sub = format!("{} · {}", if d.capital { t("Stolica", "Capital") } else { t("Osada", "Town") }, story::culture(d.culture));
    c.title(u, &d.name, &sub, Some((d.hue, d.emblem)), Icon::Town);
    let mut l: Vec<(String, Col)> = vec![];
    if d.siege { l.push((t("oblężenie", "under siege").into(), RUST)); }
    if d.famine { l.push((t("głód", "famine").into(), RUST)); }
    if d.sick > 0 { let n = d.sick; l.push((say!("chorzy: {n}", "ill: {n}"), rgb(0x9cc05a))); }
    if d.blessed { l.push((t("urodzaj", "bounty").into(), GOLD)); }
    if d.inspired { l.push((t("natchnienie", "inspired").into(), GOLD)); }
    if d.discord { l.push((t("niezgoda", "discord").into(), VIOLET)); }
    if d.walled { l.push((t("mury", "walls").into(), SEA)); }
    if d.dread > 0.4 { l.push((t("trwoga", "dread").into(), VIOLET)); } else if d.awe > 0.4 { l.push((t("wiara w cuda", "faith in miracles").into(), GOLD)); }
    c.chips(u, &l);
    if d.state.some() { c.link(u, Icon::Banner, &realm(d.state_culture, &d.state_name), "", Focus::State(d.state), Some((d.hue, d.emblem))); }
    c.line(u, Icon::People, t("Mieszkańcy", "People"), &number(d.people as u64));
    c.line(u, Icon::Person, t("W tym dzieci", "Children"), &number(d.children as u64));
    let others = d.people.saturating_sub(d.mix[d.culture as usize]);
    if others > 0 { c.line(u, Icon::Globe, t("Obcego pochodzenia", "Of foreign origin"), &number(others as u64)); }
    let y = d.founded + 1;
    c.line(u, Icon::Clock, t("Założona", "Founded"), &say!("rok {y}", "year {y}"));
    c.y += u.u(4.0);
    let left = d.years_of_food.clamp(0.0, 9.9);
    c.bar(u, Icon::Food, t("Zapasy", "Stores"), left / 2.0, true, &{ let v = format!("{left:.1}"); let c = v.replace('.', ","); say!("{c} roku", "{v} years") });
    c.bar(u, if d.mood < 0.4 { Icon::Sad } else { Icon::Mood }, t("Nastroje", "Mood"), d.mood, true, "");
    c.bar(u, Icon::Fire, t("Niepokoje", "Unrest"), d.unrest, false, "");
    c.head(u, t("Magazyn", "Storehouse"));
    let half = c.w * 0.5;
    for row in 0..3 {
        let r = c.row(u.u(22.0));
        for i in 0..2 {
            let g = row * 2 + i;
            let (name, icon) = story::good(Good::ALL[g]);
            let q = rect(r.x + i as f32 * (half + u.u(6.0)), r.y, half - u.u(6.0), r.h);
            u.p.icon(icon, rect(q.x, q.y + u.u(3.0), u.u(16.0), u.u(16.0)), MUTED, BRASS);
            u.write(rect(q.x + u.u(22.0), q.y, q.w, q.h), Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, name);
            u.write(q, Face::Bold, 13.0, IVORY, Align::Right, &number(round(d.stock[g]) as u64));
        }
    }
    c.head(u, t("Zajęcia", "Trades"));
    let mut jobs: Vec<(usize, u16)> = d.jobs.iter().copied().enumerate().filter(|j| j.1 > 0 && j.0 != Job::None as usize).collect();
    jobs.sort_by_key(|j| std::cmp::Reverse(j.1));
    let most = jobs.first().map_or(1, |j| j.1) as f32;
    for (j, n) in jobs.iter().take(6) {
        let r = c.row(u.u(20.0));
        u.write(r, Face::Text, 13.0, rgb(0xd0c7b3), Align::Left, story::trade(Job::ALL[*j], d.culture, d.orchards));
        let b = rect(r.x + u.u(122.0), r.y + u.u(7.5), (r.w - u.u(162.0)) * *n as f32 / most, u.u(5.0));
        u.p.fill(b, u.u(2.5), alpha(BRASS, 0.85));
        u.write(r, Face::Bold, 12.5, IVORY, Align::Right, &n.to_string());
    }
    if !d.buildings.is_empty() {
        c.head(u, t("Budynki", "Buildings"));
        let mut l: Vec<(&str, u16)> = vec![];
        for &(k, c, e, n) in d.buildings.iter().filter(|b| !matches!(b.0, Kind::Wall | Kind::Gate)) { let name = story::building(k, c, e); match l.iter_mut().find(|x| x.0 == name) { Some(x) => x.1 += n, None => l.push((name, n)) } }
        l.sort_by_key(|b| (std::cmp::Reverse(b.1), b.0));
        let text: Vec<String> = l.iter().map(|b| if b.1 > 1 { format!("{} ×{}", b.0, b.1) } else { b.0.to_string() }).collect();
        c.text(u, Face::Text, rgb(0xd0c7b3), &text.join(", "));
    }
    rail_links(u, c, &d.lines);
    ship_links(u, c, &d.ships);
}
fn state_card(u: &mut Ui, c: &mut Card, d: &StateDetail, all_lore: &mut bool) {
    c.title(u, &realm(d.culture, &d.name), &format!("{} · {}", story::culture(d.culture), epoch(d.epoch)), Some((d.hue, d.emblem)), Icon::Banner);
    if let Some((i, name, age, _, female)) = &d.leader { let a = *age; c.link(u, Icon::Crown, name, &format!("{}, {}", story::ruler(d.culture, *female).to_lowercase(), years(a as u64)), Focus::Person(*i), None); }
    if d.leader.is_some() { c.line(u, Icon::Clock, t("Panuje od", "Has ruled for"), &if d.reign > 0 { years(d.reign as u64) } else { t("niedawna", "less than a year").to_string() }); }
    c.line(u, Icon::People, t("Mieszkańcy", "People"), &number(d.people as u64));
    let y = d.founded + 1;
    c.line(u, Icon::Star, t("Powstanie", "Founded"), &say!("rok {y}", "year {y}"));
    c.y += u.u(4.0);
    c.bar(u, Icon::Wall, t("Stabilność", "Stability"), d.stability, true, "");
    if d.weariness > 0.05 { c.bar(u, Icon::Swords, t("Zmęczenie wojną", "War weariness"), d.weariness, false, ""); }
    lore(u, c, d, all_lore);
    ship_links(u, c, &d.ships);
    if !d.ties.is_empty() {
        c.head(u, t("Sąsiedzi", "Neighbours"));
        let mut l: Vec<&Tie> = d.ties.iter().collect();
        l.sort_by(|a, b| b.war.cmp(&a.war).then((b.pact as u8).cmp(&(a.pact as u8))).then(b.opinion.abs().total_cmp(&a.opinion.abs())));
        for x in l.into_iter().take(8) {
            let what = if x.war { t("wojna", "at war") } else { match x.pact { Pact::Ally => t("sojusz", "allies"), Pact::Truce => t("rozejm", "truce"), Pact::Trade => t("handel", "trade"), Pact::None if x.trade => t("handel", "trade"), Pact::None => match x.opinion { o if o < -28.0 => t("wrogość", "hostile"), o if o < -9.0 => t("niechęć", "wary"), o if o > 14.0 => t("przyjaźń", "friendly"), _ => t("spokój", "calm") } } };
            c.link(u, Icon::Banner, &x.name, what, Focus::State(x.id), Some((x.hue, x.emblem)));
        }
    }
    c.head(u, t("Osady", "Towns"));
    let mut l: Vec<&(Id, String, u32, bool)> = d.towns.iter().collect();
    l.sort_by_key(|t| std::cmp::Reverse(t.2));
    for x in l.into_iter().take(12) { c.link(u, if x.3 { Icon::Crown } else { Icon::Town }, &x.1, &number(x.2 as u64), Focus::Town(x.0), None); }
}
/// What a state knows, what it is about to learn and what that is good for.
fn lore(u: &mut Ui, c: &mut Card, d: &StateDetail, all: &mut bool) {
    let (known, lacks): (Vec<Tech>, Vec<Tech>) = Tech::ALL.iter().partition(|k| d.known.has(**k));
    c.head(u, t("Wiedza", "Knowledge"));
    let (n, sum) = (known.len(), Tech::ALL.len());
    let r = rect(c.x, c.y, c.w, u.u(22.0));
    c.line(u, Icon::Skill, t("Poznane wynalazki", "Inventions known"), &say!("{n} z {sum}", "{n} of {sum}"));
    if u.touch(id("lore", 0), r).hover {
        let list = |l: &[Tech]| story::upper(&l.iter().map(|&k| story::lower(story::tech(k))).collect::<Vec<_>>().join(", "));
        let mut s = format!("{}.", list(&known));
        if known.is_empty() { s = t("Jeszcze żadnych.", "None yet.").into(); }
        if !lacks.is_empty() { let l = story::lower(&list(&lacks)); s += &say!("\nJeszcze nieznane: {l}.", "\nNot yet known: {l}."); }
        u.tip(id("lore", 0), r, t("Poznane wynalazki", "Inventions known"), &s, true);
    }
    if let Some((k, v)) = d.learning {
        let v = v.clamp(0.0, 1.0);
        c.bar(u, Icon::Clock, story::tech(k), v, true, &format!("{}%", round(v * 100.0)));
        c.note(u, "", story::gives(k));
    }
    // The newest ones, and what all the others are good for if anybody asks.
    let first = if d.learning.is_some() { 2 } else { 3 };
    for &k in known.iter().rev().take(if *all { sum } else { first }) { c.note(u, story::tech(k), story::gives(k)); }
    if n > first && c.fold(u, "all lore", if *all { t("Pokaż tylko najnowsze", "Show the newest only") } else { t("Pokaż wszystkie", "Show all") }) { *all = !*all; }
}
fn building_card(u: &mut Ui, c: &mut Card, d: &BuildingDetail) {
    let sub = if d.ruin > 0 {
        let (n, y) = (d.ruin, years(d.ruin as u64));
        let pl = if n == 1 { "roku".into() } else { format!("{n} lat") };
        // Collapsed in a disaster, or left to the weather.
        if d.hp < 0.7 { say!("W gruzach od {pl}", "In rubble for {y}") } else { say!("W ruinie od {pl}", "In ruins for {y}") }
    } else if d.done < 1.0 { let p = round(d.done * 100.0); say!("W budowie, {p}%", "Under construction, {p}%") } else { let y = d.since + 1; say!("Od roku {y}", "Since year {y}") };
    c.title(u, story::building(d.kind, d.culture, d.epoch), &sub, None, match d.kind { Kind::House => Icon::Town, Kind::Wonder => Icon::Wonder, Kind::Smithy => Icon::Tools, Kind::Market => Icon::Wares, Kind::Barracks | Kind::Tower => Icon::Swords, Kind::Granary | Kind::Mill => Icon::Food, Kind::Mine => Icon::Ore, Kind::Dock => Icon::Boat, Kind::Station => Icon::Train, Kind::School => Icon::Book, Kind::Shrine => Icon::Favour, Kind::Monument => Icon::Grave, Kind::Wall | Kind::Gate => Icon::Wall, _ => Icon::Town });
    if let Some((i, name)) = &d.town { c.link(u, Icon::Town, name, "", Focus::Town(*i), None); }
    if d.ruin == 0 { c.bar(u, Icon::Wall, t("Stan", "Condition"), d.hp, true, ""); }
    if !d.tenants.is_empty() { c.head(u, t("Mieszkają tu", "Living here")); for k in d.tenants.iter().take(8) { c.link(u, Icon::Person, &k.name, "", Focus::Person(k.id), None); } }
    rail_links(u, c, &d.lines);
}
/// Railways that stop here.
fn rail_links(u: &mut Ui, c: &mut Card, l: &[(Id, String)]) {
    if l.is_empty() { return; }
    c.head(u, t("Kolej", "Railways"));
    for (i, name) in l { c.link(u, Icon::Train, name, "", Focus::Line(*i), None); }
}
/// Airships that hang here or belong to somebody.
fn ship_links(u: &mut Ui, c: &mut Card, l: &[(Id, String)]) {
    if l.is_empty() { return; }
    c.head(u, t("Sterowce", "Airships"));
    for (i, name) in l { c.link(u, Icon::Airship, name, "", Focus::Airship(*i), None); }
}
fn airship_card(u: &mut Ui, c: &mut Card, d: &AirDetail, n: &Now, w: &mut Vec<Wish>) {
    let y = d.since + 1;
    c.title(u, &d.name, &say!("Sterowiec · od roku {y}", "Airship · since year {y}"), d.state.as_ref().map(|s| (s.2, s.3)), Icon::Airship);
    let (from, to) = (d.from.as_ref().map_or("", |x| &x.1), d.to.as_ref().map_or("", |x| &x.1));
    let doing = match (d.full < 1.0, d.down, d.bombs, d.to.is_some()) {
        (true, ..) => say!("Powstaje w osadzie {from}", "Being built in {from}"),
        (_, true, ..) => t("Płonie i spada", "On fire and falling").into(),
        (_, _, Some(_), _) => say!("Leci z bombami na {to}", "Carries bombs to {to}"),
        (.., true) => say!("Leci: {from} – {to}", "Flying from {from} to {to}"),
        _ => say!("Cumuje w osadzie {from}", "Moored in {from}"),
    };
    c.text(u, Face::Slant, rgb(0xe3cf9f), &doing);
    c.y += u.u(4.0);
    if d.full < 1.0 { c.bar(u, Icon::Tools, t("Budowa", "Building"), d.full, true, &format!("{}%", (d.full * 100.0).floor())); }
    if let Some((i, name, h, e, cu)) = &d.state { c.link(u, Icon::Banner, &realm(*cu, name), "", Focus::State(*i), Some((*h, *e))); }
    if let Some((i, name)) = &d.from { c.link(u, Icon::Town, name, if d.to.is_some() { t("skąd", "from") } else { "" }, Focus::Town(*i), None); }
    if let Some((i, name)) = &d.to { c.link(u, Icon::Town, name, t("dokąd", "to"), Focus::Town(*i), None); }
    if d.full < 1.0 || d.down { return; }
    c.head(u, t("Na pokładzie", "On board"));
    if d.load.is_empty() && d.riders.is_empty() && d.bombs.is_none() { c.text(u, Face::Text, MUTED, t("Pusto", "Nothing")); }
    if let Some(k) = d.bombs { c.line(u, Icon::Bomb, t("Bomby", "Bombs"), &number(k as u64)); }
    for &(g, n) in &d.load { let (name, icon) = story::good(g); c.line(u, icon, name, &number(round(n).max(1) as u64)); }
    for k in d.riders.iter().take(8) { c.link(u, Icon::Person, &k.name, "", Focus::Person(k.id), None); }
    c.line(u, Icon::Clock, t("Loty", "Flights"), &number(d.trips as u64));
    c.y += u.u(10.0);
    let r = c.row(u.u(32.0));
    let on = n.following;
    if u.button(id("follow", 0), r, if on { Look::Brass } else { Look::Plain }, Some(Icon::Target), if on { t("Śledzę", "Following") } else { t("Śledź", "Follow") }) { w.push(Wish::Follow(!on)); }
}
fn line_card(u: &mut Ui, c: &mut Card, d: &LineDetail, n: &Now, w: &mut Vec<Wish>) {
    let (Some(a), Some(b)) = (d.stops.first(), d.stops.last()) else { return };
    let y = d.since + 1;
    c.title(u, &format!("{} – {}", a.1, b.1), &say!("Linia kolejowa · od roku {y}", "Railway line · since year {y}"), d.state.as_ref().map(|s| (s.2, s.3)), Icon::Train);
    let to = d.train.as_ref().and_then(|t| d.stops.get(t.next)).map_or("", |s| &s.1);
    let doing = match &d.train {
        Some(t_) if t_.stands => say!("Pociąg stoi na stacji {to}", "The train stands at {to}"),
        Some(_) => say!("Pociąg jedzie na stację {to}", "The train is on its way to {to}"),
        None if d.missing > 0 => t("Robotnicy układają tory", "Workers are laying the track").into(),
        None => t("Linia czeka na pociąg", "The line is waiting for a train").into(),
    };
    c.text(u, Face::Slant, rgb(0xe3cf9f), &doing);
    c.y += u.u(4.0);
    if d.missing > 0 && d.long > 0 { let v = 1.0 - d.missing as f32 / d.long as f32; c.bar(u, Icon::Tools, t("Ułożone tory", "Track laid"), v, true, &format!("{}%", (v * 100.0).floor())); }
    if let Some((i, name, h, e, cu)) = &d.state { c.link(u, Icon::Banner, &realm(*cu, name), "", Focus::State(*i), Some((*h, *e))); }
    c.head(u, t("Przystanki", "Stops"));
    for (i, (id, name, reached)) in d.stops.iter().enumerate() {
        let what = match &d.train { _ if !reached => t("w budowie", "being built"), Some(t_) if t_.next == i => if t_.stands { t("pociąg", "train") } else { t("następna", "next") }, _ => "" };
        c.link(u, Icon::Town, name, what, Focus::Town(*id), None);
    }
    let Some(tr) = &d.train else { return };
    c.head(u, t("W wagonach", "In the wagons"));
    if tr.load.is_empty() && tr.riders.is_empty() { c.text(u, Face::Text, MUTED, t("Pusto", "Nothing")); }
    for &(g, n) in &tr.load { let (name, icon) = story::good(g); c.line(u, icon, name, &number(round(n).max(1) as u64)); }
    for (k, to) in tr.riders.iter().take(8) { c.link(u, Icon::Person, &k.name, &say!("jedzie do: {to}", "bound for {to}"), Focus::Person(k.id), None); }
    c.line(u, Icon::Clock, t("Przejechane odcinki", "Runs so far"), &number(tr.trips as u64));
    c.y += u.u(10.0);
    let r = c.row(u.u(32.0));
    let on = n.following;
    if u.button(id("follow", 0), r, if on { Look::Brass } else { Look::Plain }, Some(Icon::Target), if on { t("Śledzę", "Following") } else { t("Śledź", "Follow") }) { w.push(Wish::Follow(!on)); }
}
fn beast_card(u: &mut Ui, c: &mut Card, d: &BeastDetail) {
    let sub = match &d.owner { Some((_, n)) => say!("Należy do osady {n}", "Belongs to {n}"), None => t("Dzikie zwierzę", "Wild animal").into() };
    c.title(u, story::beast(d.kind), &sub, None, if matches!(d.kind, Beast::Wolf | Beast::Bear) { Icon::Pack } else { Icon::Herd });
    let a = d.age.max(0.0);
    c.line(u, Icon::Clock, t("Wiek", "Age"), &years(a as u64));
    c.bar(u, Icon::Heart, t("Zdrowie", "Health"), d.hp / 100.0, true, "");
    c.bar(u, Icon::Food, t("Sytość", "Fed"), d.food, true, "");
    if let Some((i, n)) = &d.owner { c.link(u, Icon::Town, n, "", Focus::Town(*i), None); }
}
fn ground_card(u: &mut Ui, s: &Stage, c: &mut Card, p: Vec2) {
    let m = &s.ground.map;
    let i = m.cell(p);
    let b = m.biome(i);
    let water = matches!(b, Biome::Deep | Biome::Sea | Biome::Lake | Biome::River);
    let owner = s.frame().and_then(|f| f.towns.iter().find(|t| t.id.slot() == m.owner[i] as usize && m.owner[i] != 0));
    c.title(u, story::biome(b), &owner.map_or_else(|| t("Ziemia niczyja", "No one's land").to_string(), |t| { let n = &t.name; say!("Ziemie osady {n}", "Land of {n}") }), owner.map(|t| (t.hue, t.emblem)), if water { Icon::Drop } else { Icon::Land });
    let d = m.depth(i).max(0.0);
    if water { c.line(u, Icon::Drop, t("Głębokość", "Depth"), &format!("{} m", round(d * 12.0))); } else { c.line(u, Icon::Volcano, t("Wysokość", "Height"), &format!("{} m", round(m.height[i].max(0.0) * 90.0))); }
    c.line(u, Icon::Temp, t("Średnia temperatura", "Mean temperature"), &format!("{}°C", m.celsius(i).round() as i32));
    if !water { c.bar(u, Icon::Harvest, t("Żyzność", "Fertility"), m.fert[i] as f32 / 220.0, true, ""); c.bar(u, Icon::Drop, t("Wilgoć", "Moisture"), m.moist[i] as f32 / 230.0, true, ""); }
    if m.tree[i] != 0 { c.line(u, Icon::Forest, t("Drzewo", "Tree"), story::tree(Tree::from_u8(m.tree[i]))); }
    if m.ore[i] != 0 { c.line(u, Icon::Ore, t("Złoże", "Deposit"), story::ore(Ore::from_u8(m.ore[i]))); }
    if m.rad[i] > 2 { c.bar(u, Icon::Radiation, t("Skażenie", "Radiation"), m.rad[i] as f32 / 200.0, false, ""); }
    if let Some(o) = owner { c.link(u, Icon::Town, &o.name, "", Focus::Town(o.id), Some((o.hue, o.emblem))); }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The legend of a map fades away while the next world already stands on the table, without any map over it.
    #[test]
    fn a_legend_fades_away_after_its_world() {
        for l in Layer::ALL {
            let (mut u, mut h, s) = (Ui::new(), Hud::new(), Stage::new());
            let mut turn = |h: &mut Hud, l: Layer| { u.start(vec2(1280.0, 720.0), 1.0, 0.016); h.layer_now = l; let before = u.p.list.len(); h.legend(&mut u, &s); let drawn = u.p.list.len() > before; u.finish(); drawn };
            for _ in 0..30 { turn(&mut h, l); }
            assert_eq!(turn(&mut h, l), l != Layer::None, "{l:?}");
            h.reset(&s);
            assert_eq!(turn(&mut h, Layer::None), l != Layer::None, "{l:?} is gone at once");
            for _ in 0..90 { turn(&mut h, Layer::None); }
            assert!(!turn(&mut h, Layer::None), "{l:?} stays for ever");
        }
    }
}
