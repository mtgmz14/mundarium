//! Screens around the game: title, new world, saved worlds, settings, about.
use crate::hud::SPEEDS;
use crate::keys::Action;
use crate::store::{Entry, Mode, Renderer, Settings, Store};
use crate::story::{self, Lang, folk, say, t};
use crate::ui::*;
use glam::vec2;
use mundarium_sim::culture::Culture;
use mundarium_sim::map::*;
use mundarium_sim::util::Rng;
use mundarium_sim::world::WorldCfg;
use mundarium_sim::worldgen::generate;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use winit::keyboard::KeyCode;

/// Width of the title on the left side of the window.
pub const PANEL: f32 = 430.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen { Title, Pause, New, Load, Settings, About }

/// What the menus want from the game.
#[derive(Clone, Debug)]
pub enum Order { Resume, /** A new world, and the years that pass before anybody looks. */ Start(Box<WorldCfg>, u32), Load(PathBuf), Save, ToTitle, Quit, Tour }

/// Facts about the game that settings show.
pub struct Facts { pub renderer: String, pub why: Option<String>, pub monitors: Vec<String>, pub fps: f32, pub newest: Option<(String, u32)> }

struct Preview { id: u64, side: usize, rgba: Vec<u8>, land: f32, ore: usize }

pub struct Menu {
    pub stack: Vec<Screen>,
    past: u32, cfg: WorldCfg, seed: String,
    made: u64, wanted: u64, busy: bool, stir: f32, inbox: Option<Receiver<Preview>>, land: f32, ore: usize, shown: bool,
    saves: Vec<Entry>, picked: usize, doomed: Option<PathBuf>, anew: bool,
    tab: usize,
    pub binding: Option<Action>,
}

const PREVIEW: u64 = id("preview", 0);
/// Name of the picture that belongs to a saved world.
fn thumb(e: &Entry) -> u64 { e.path.to_string_lossy().bytes().fold(id("thumb", e.head.as_ref().map_or(0, |h| h.saved_at)), |a, b| (a ^ b as u64).wrapping_mul(0x100_0000_01b3)) }
pub const SIZES: [u16; 4] = [256, 384, 512, 640];
/// Years of history a new world can have before the player comes.
const PASTS: [u32; 3] = [0, 50, 100];

/// Pronounceable names for new worlds.
pub fn world_name(seed: u64) -> String {
    let mut r = Rng::new(seed ^ 0x51ed_270b);
    let (a, b, c) = (["Or", "Tal", "Ven", "Mir", "Kal", "Es", "Ar", "Lun", "Sol", "Ner", "Bel", "Dor", "Ael", "Tor", "Ys", "Ram", "Hal", "Cer", "Ost", "Vel"], ["a", "e", "o", "i", "u", "ae", "ia", "ei"], ["dor", "mar", "ven", "th", "ria", "nis", "lune", "gard", "mere", "ros", "vale", "tis", "land", "wen", "ra", "dia"]);
    let mut s = String::from(a[r.below(a.len())]);
    s += b[r.below(b.len())];
    if r.chance(0.35) { s += ["l", "r", "n", "m"][r.below(4)]; s += b[r.below(5)]; }
    s += c[r.below(c.len())];
    s
}
fn fresh_seed() -> u64 { let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64); Rng::new(t).next() % 1_000_000 }

impl Default for Menu { fn default() -> Self { Self::new() } }
impl Menu {
    pub fn new() -> Menu {
        Menu { stack: vec![], cfg: WorldCfg::default(), past: 0, seed: String::new(), made: 0, wanted: 0, busy: false, stir: 0.0, inbox: None, land: 0.0, ore: 0, shown: false, saves: vec![], picked: 0, doomed: None, anew: false, tab: 0, binding: None }
    }
    pub fn top(&self) -> Option<Screen> { self.stack.last().copied() }
    pub fn open(&mut self, s: Screen, store: &Store) {
        if s == Screen::Load { self.saves = store.saves(); self.picked = 0; self.doomed = None; }
        // Lists and long pages start at their top again.
        self.anew = true;
        if s == Screen::New && self.seed.is_empty() { self.roll(true); }
        if s == Screen::New { self.shown = false; self.wanted += 1; self.stir = 0.0; }
        self.stack.push(s);
    }
    pub fn back(&mut self) { self.doomed = None; self.binding = None; if self.stack.len() > 1 || self.stack.last() != Some(&Screen::Title) { self.stack.pop(); } }
    fn roll(&mut self, name: bool) {
        let s = fresh_seed();
        self.seed = s.to_string();
        self.cfg.map.seed = s;
        if name { self.cfg.name = world_name(s); }
        self.wanted += 1; self.stir = 0.0;
    }

    pub fn draw(&mut self, u: &mut Ui, set: &mut Settings, store: &Store, facts: &Facts) -> Option<Order> {
        let s = self.top()?;
        let behind = self.stack.first() == Some(&Screen::Title);
        let all = u.screen();
        u.block(all);
        if s != Screen::Title { u.p.fill(all, 0.0, [8, 7, 9, if behind { 130 } else { 150 }]); }
        if u.input.edit.contains(&Edit::Escape) && u.focus == 0 && self.binding.is_none() && s != Screen::Title { u.input.edit.clear(); if s == Screen::Pause { self.stack.clear(); return Some(Order::Resume); } self.back(); return None; }
        match s { Screen::Title => self.title(u, store, facts), Screen::Pause => self.pause(u, store), Screen::New => self.new_world(u), Screen::Load => self.load(u, store), Screen::Settings => { self.settings(u, set, facts); None } Screen::About => { self.about(u); None } }
    }

    fn title(&mut self, u: &mut Ui, store: &Store, facts: &Facts) -> Option<Order> {
        let w = u.u(PANEL);
        let r = rect(0.0, 0.0, w, u.size.y);
        u.p.shadow(r, 0.0, u.u(40.0), [0, 0, 0, 150], r);
        u.p.grade(r, 0.0, [30, 32, 39, 238], [17, 18, 22, 246]);
        u.p.fill(rect(r.right() - u.k.max(1.0) * 1.5, 0.0, u.k.max(1.0) * 1.5, r.h), 0.0, alpha(BRASS, 0.75));
        u.p.fill(rect(r.right() - u.u(7.0), 0.0, u.k.max(1.0), r.h), 0.0, alpha(BRASS, 0.25));
        let x = u.u(56.0);
        let top = (u.size.y * 0.5 - u.u(300.0)).max(u.u(24.0));
        crate::emblem::draw(u, vec2(x + u.u(44.0), top + u.u(44.0)), u.u(44.0));
        u.write_tracked(rect(x, top + u.u(106.0), w, u.u(54.0)), Face::Light, 44.0, 0.085, IVORY, Align::Left, "Mundarium");
        u.write(rect(x + u.u(2.0), top + u.u(160.0), w, u.u(22.0)), Face::Slant, 15.5, rgb(0xc7b68c), Align::Left, t("Żywa makieta świata na Twoim biurku", "A living diorama of a world on your desk"));
        u.p.fill(rect(x, top + u.u(200.0), u.u(56.0), u.u(2.0)), 0.0, BRASS);
        let mut y = top + u.u(228.0);
        let bw = u.u(318.0);
        let mut order = None;
        let mut item = |u: &mut Ui, n: u64, look: Look, icon: Icon, s: &str, h: f32| { let r = rect(x, y, bw, u.u(h)); y += u.u(h + 10.0); u.button(id("title", n), r, look, Some(icon), s) };
        if let Some((name, year)) = &facts.newest {
            let y = year + 1;
            if item(u, 0, Look::Brass, Icon::Play, &say!("Kontynuuj: {name}, rok {y}", "Continue: {name}, year {y}"), 50.0) { order = Some(Order::Resume); }
            if item(u, 1, Look::Plain, Icon::Globe, t("Nowy świat", "New world"), 44.0) { self.open(Screen::New, store); }
        } else {
            if item(u, 1, Look::Brass, Icon::Globe, t("Stwórz nowy świat", "Create a new world"), 50.0) { self.open(Screen::New, store); }
            if item(u, 0, Look::Plain, Icon::Eye, t("Obejrzyj ten, który tu stoi", "Look at the one on the table"), 44.0) { order = Some(Order::Tour); }
        }
        if item(u, 2, Look::Plain, Icon::Folder, t("Wczytaj świat", "Load a world"), 44.0) { self.open(Screen::Load, store); }
        if item(u, 3, Look::Plain, Icon::Gear, t("Ustawienia", "Settings"), 44.0) { self.open(Screen::Settings, store); }
        if item(u, 4, Look::Quiet, Icon::Info, t("O grze", "About"), 38.0) { self.open(Screen::About, store); }
        if item(u, 5, Look::Quiet, Icon::Door, t("Zakończ", "Quit"), 38.0) { order = Some(Order::Quit); }
        u.write(rect(x, u.size.y - u.u(34.0), bw, u.u(18.0)), Face::Text, 12.0, FAINT, Align::Left, &format!("{} {}", t("Wersja", "Version"), env!("CARGO_PKG_VERSION")));
        order
    }
    fn pause(&mut self, u: &mut Ui, store: &Store) -> Option<Order> {
        let r = u.screen().centre(u.u(360.0), u.u(452.0));
        u.panel(r);
        let mut q = r.grow(-u.u(28.0));
        u.write(q.top(u.u(30.0)), Face::Bold, 21.0, IVORY, Align::Mid, t("Świat się zatrzymał", "The world stands still"));
        q.top(u.u(16.0));
        let mut order = None;
        let mut item = |u: &mut Ui, n: u64, look: Look, icon: Icon, s: &str| { let r = q.top(u.u(44.0)); q.top(u.u(8.0)); u.button(id("pause menu", n), r, look, Some(icon), s) };
        if item(u, 0, Look::Brass, Icon::Play, t("Wróć do świata", "Back to the world")) { order = Some(Order::Resume); }
        if item(u, 1, Look::Plain, Icon::Save, t("Zapisz", "Save")) { order = Some(Order::Save); }
        if item(u, 2, Look::Plain, Icon::Folder, t("Wczytaj świat", "Load a world")) { self.open(Screen::Load, store); }
        if item(u, 3, Look::Plain, Icon::Globe, t("Nowy świat", "New world")) { self.open(Screen::New, store); }
        if item(u, 4, Look::Plain, Icon::Gear, t("Ustawienia", "Settings")) { self.open(Screen::Settings, store); }
        if item(u, 5, Look::Quiet, Icon::Back, t("Zapisz i wróć do ekranu tytułowego", "Save and return to the title")) { order = Some(Order::ToTitle); }
        if item(u, 6, Look::Quiet, Icon::Door, t("Zapisz i zakończ", "Save and quit")) { order = Some(Order::Quit); }
        order
    }
    /// Panel with a heading and a way back. Returns the room inside.
    fn page(&mut self, u: &mut Ui, w: f32, h: f32, title: &str) -> Rect {
        let r = u.screen().centre(u.u(w).min(u.size.x - u.u(24.0)), u.u(h).min(u.size.y - u.u(24.0)));
        u.panel(r);
        let mut q = r.grow(-u.u(24.0));
        let mut head = q.top(u.u(34.0));
        let b = head.left(u.u(34.0));
        if u.icon_button(id("back", 0), b, Icon::Back, false, t("Wróć", "Back"), "Esc") { self.back(); }
        head.left(u.u(10.0));
        u.write(head, Face::Bold, 21.0, IVORY, Align::Left, title);
        q.top(u.u(16.0));
        q
    }

    // A new world
    fn new_world(&mut self, u: &mut Ui) -> Option<Order> {
        let mut q = self.page(u, 1000.0, 732.0, t("Nowy świat", "New world"));
        let mut right = q.far(u.u(420.0).min(q.w * 0.48));
        q.far(u.u(28.0));
        // In a small window the choices are longer than the page; the bar goes into the gap beside them.
        let list = id("new world", 0);
        if std::mem::take(&mut self.anew) { u.forget(list); }
        let seen = rect(q.x - u.u(3.0), q.y, q.w + u.u(17.0), q.h);
        q = rect(q.x, u.begin_scroll(list, seen), q.w, 1e5);
        let before = self.cfg.clone();
        let label = |u: &mut Ui, r: Rect, s: &str| { u.write(r, Face::Text, 13.5, rgb(0xd0c7b3), Align::Left, s); };
        let mut line = |u: &mut Ui, h: f32| -> (Rect, Rect) { let mut r = q.top(u.u(h)); q.top(u.u(8.0)); let a = r.left(u.u(118.0)); (a, r) };
        let (a, r) = line(u, 34.0);
        label(u, a, t("Nazwa", "Name"));
        u.field(id("name", 0), r, &mut self.cfg.name, 24, t("Nazwa świata", "Name of the world"));
        let (a, mut r) = line(u, 34.0);
        label(u, a, t("Ziarno", "Seed"));
        let dice = r.far(u.u(34.0)); r.far(u.u(6.0));
        if u.icon_button(id("dice", 0), dice, Icon::Dice, false, t("Wylosuj inny świat", "Roll another world"), "") { self.roll(true); }
        u.field(id("seed", 0), r, &mut self.seed, 20, "12345");
        self.cfg.map.seed = self.seed.trim().parse().unwrap_or_else(|_| self.seed.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)));
        let (a, r) = line(u, 32.0);
        label(u, a, t("Wielkość", "Size"));
        let mut v = SIZES.iter().position(|s| *s == self.cfg.map.size).unwrap_or(2);
        if u.choice(id("size choice", 0), r, &[t("Mała", "Small"), t("Średnia", "Medium"), t("Duża", "Large"), t("Ogromna", "Huge")], &mut v) { self.cfg.map.size = SIZES[v]; }
        let (a, r) = line(u, 32.0);
        label(u, a, t("Kształt", "Shape"));
        let mut v = Shape::ALL.iter().position(|s| *s == self.cfg.map.shape).unwrap_or(0);
        let names = Shape::ALL.map(story::shape);
        if u.choice(id("shape", 0), r, &[names[0], names[1], names[2]], &mut v) { self.cfg.map.shape = Shape::ALL[v]; }
        let (_, r) = line(u, 32.0);
        let mut v2 = v.wrapping_sub(3);
        if u.choice(id("shape", 9), rect(r.x, r.y - u.u(4.0), r.w, r.h), &[names[3], names[4]], &mut v2) { self.cfg.map.shape = Shape::ALL[v2 + 3]; }
        for (i, name) in [t("Ląd", "Land"), t("Góry", "Mountains"), t("Ciepło", "Warmth"), t("Opady", "Rainfall"), t("Złoża", "Ore")].into_iter().enumerate() {
            let (a, r) = line(u, 24.0);
            label(u, a, name);
            let m = &mut self.cfg.map;
            let (v, lo, hi) = match i { 0 => (&mut m.land, 0.2, 0.7), 1 => (&mut m.relief, 0.0, 1.0), 2 => (&mut m.warmth, 0.0, 1.0), 3 => (&mut m.wet, 0.0, 1.0), _ => (&mut m.ore, 0.0, 1.0) };
            u.slider(id("map", i as u64), r, v, lo, hi, 0.01);
        }
        // Peoples
        let (a, _) = line(u, 18.0);
        u.caps(rect(a.x, a.y, u.u(300.0), a.h), 11.0, BRASS, Align::Left, t("Ludy na początek i liczba plemion", "Peoples at the start, in tribes"));
        for row in 0..2 {
            let mut r = q.top(u.u(34.0)); q.top(u.u(4.0));
            for c in 0..2 {
                let k = row * 2 + c;
                let cu = Culture::from_u8(k as u8);
                let mut b = r.left(r.w / (2 - c) as f32);
                if c == 0 { b.far(u.u(10.0)); }
                let full = b;
                let col = story::culture_col(cu);
                u.p.icon(story::culture_icon(cu), rect(b.x, b.y + u.u(6.0), u.u(22.0), u.u(22.0)), blend(col, IVORY, 0.25), col);
                b.left(u.u(30.0));
                let plus = b.far(u.u(26.0)); let n = b.far(u.u(22.0)); let minus = b.far(u.u(26.0));
                u.write(b, Face::Bold, 13.5, IVORY, Align::Left, story::culture(cu));
                let v = self.cfg.tribes[k];
                let total: u8 = self.cfg.tribes.iter().sum();
                if u.icon_button(id("less", k as u64), minus.centre(u.u(24.0), u.u(24.0)), Icon::Minus, false, t("Mniej plemion", "Fewer tribes"), "") && v > 0 && total > 1 { self.cfg.tribes[k] -= 1; }
                u.write(n, Face::Bold, 14.5, if v == 0 { FAINT } else { GOLD }, Align::Mid, &v.to_string());
                if u.icon_button(id("more", k as u64), plus.centre(u.u(24.0), u.u(24.0)), Icon::Plus, false, t("Więcej plemion", "More tribes"), "") && v < 5 { self.cfg.tribes[k] += 1; }
                let name = rect(full.x, full.y, full.w - u.u(78.0), full.h);
                if u.touch(id("people", k as u64), name).hover { u.tip(id("people", k as u64), name, story::culture(cu), story::culture_line(cu), false); }
            }
        }
        q.top(u.u(6.0));
        let mut r = q.top(u.u(32.0)); q.top(u.u(8.0));
        let a = r.left(u.u(118.0));
        label(u, a, t("Klęski", "Calamities"));
        let mut v = self.cfg.disasters as usize;
        if u.choice(id("disasters", 0), r, &[t("Nigdy", "Never"), t("Czasem", "Sometimes"), t("Często", "Often")], &mut v) { self.cfg.disasters = v as u8; }
        let mut r = q.top(u.u(32.0)); q.top(u.u(8.0));
        let a = r.left(u.u(118.0));
        label(u, a, t("Początek", "Beginning"));
        let whole = rect(a.x, a.y, a.w + r.w, a.h);
        if u.touch(id("beginning", 0), whole).hover { u.tip(id("beginning", 0), whole, t("Początek", "Beginning"), t("Z pierwszymi osadnikami świat zaczyna się spokojnie, od kilku wiosek. Po 50 albo 100 latach od razu czekają miasta, państwa i wojny.", "With the first settlers the world begins quietly, with a few villages. After 50 or 100 years towns, states and wars are already there."), false); }
        let mut v = PASTS.iter().position(|y| *y == self.past).unwrap_or(0);
        if u.choice(id("past", 0), r, &[t("Pierwsi osadnicy", "First settlers"), t("50 lat później", "50 years later"), t("100 lat później", "100 years later")], &mut v) { self.past = PASTS[v]; }
        let r = q.top(u.u(26.0));
        label(u, r, t("Wymarłe ludy mogą kiedyś przypłynąć zza morza", "Lost peoples may one day return from over the sea"));
        u.switch(id("newcomers", 0), r, &mut self.cfg.newcomers);
        u.end_scroll(list, seen, r.bottom());
        if (&before.map, before.map.seed) != (&self.cfg.map, self.cfg.map.seed) { self.wanted += 1; self.stir = 0.0; }

        // The map
        self.make(u);
        let side = right.w.min(right.h - u.u(110.0));
        let f = right.top(side);
        let f = rect(f.x + (f.w - side) * 0.5, f.y, side, side);
        u.p.fill(f.grow(u.u(3.0)), u.u(5.0), rgb(0x0b0c0f));
        if self.shown { u.p.image(PREVIEW, f, u.u(3.0), [255, 255, 255, if self.busy || self.made != self.wanted { 150 } else { 255 }]); }
        u.p.outline(f.grow(u.u(3.0)), u.u(5.0), u.k.max(1.0), alpha(BRASS, 0.6));
        if self.busy || self.made != self.wanted { let a = u.time * 0.9; u.p.arc(f.mid(), u.u(16.0), u.u(3.0), a, 0.3, GOLD); u.p.ring(f.mid(), u.u(16.0), u.u(1.0), alpha(GOLD, 0.3)); }
        right.top(u.u(10.0));
        let line = right.top(u.u(20.0));
        if self.shown { let (l, n, o) = ((self.land * 100.0).round() as u32, self.cfg.map.size, self.ore); u.write(line, Face::Text, 13.0, MUTED, Align::Mid, &say!("{n} × {n} pól · ląd {l}% · pola ze złożami: {o}", "{n} × {n} cells · land {l}% · cells with ore: {o}")); }
        let go = right.low(u.u(50.0));
        let ok = !self.cfg.name.trim().is_empty();
        if u.button_if(id("create", 0), go, Look::Brass, Some(Icon::Globe), t("Stwórz świat", "Create the world"), ok) { let mut c = self.cfg.clone(); c.name = c.name.trim().to_string(); self.seed.clear(); return Some(Order::Start(Box::new(c), self.past)); }
        None
    }
    /// Draws the map in the background; only the last wish counts.
    fn make(&mut self, u: &mut Ui) {
        if let Some(p) = self.inbox.as_ref().and_then(|i| i.try_recv().ok()) {
            self.busy = false; self.inbox = None;
            u.p.keep_image(PREVIEW, p.side, p.side, &p.rgba);
            (self.made, self.land, self.ore, self.shown) = (p.id, p.land, p.ore, true);
        }
        self.stir += u.dt;
        if self.busy || self.made == self.wanted || self.stir < 0.2 { return; }
        let (tx, rx) = channel();
        self.inbox = Some(rx);
        self.busy = true;
        let (cfg, n) = (self.cfg.map.clone(), self.wanted);
        std::thread::spawn(move || {
            let m = generate(&cfg);
            let land = (0..m.len()).filter(|&c| !m.is_water(c)).count() as f32 / m.len() as f32;
            let ore = m.ore.iter().filter(|o| **o != 0).count();
            let side = 400;
            let _ = tx.send(Preview { id: n, side, rgba: chart(&m, side), land, ore });
        });
    }

    // Saved worlds
    fn load(&mut self, u: &mut Ui, store: &Store) -> Option<Order> {
        let q = self.page(u, 860.0, 640.0, t("Zapisane światy", "Saved worlds"));
        if self.saves.is_empty() { u.para(q, Face::Slant, 15.0, MUTED, t("Nie ma tu jeszcze żadnego zapisu. Świat zapisuje się sam co kilka minut, a także wtedy, gdy z niego wychodzisz.", "There are no saves yet. A world saves itself every few minutes and whenever you leave it.")); return None; }
        // A list opened anew starts with the latest world.
        if std::mem::take(&mut self.anew) { u.forget(id("saves", 0)); }
        let list = id("saves", 0);
        let mut y = u.begin_scroll(list, q);
        // Pictures of the rows in sight. There is room for a dozen and a half at a time, not for all of a long list.
        let row = |i: usize| rect(q.x, y + i as f32 * u.u(100.0), q.w - u.u(12.0), u.u(92.0));
        let seen: Vec<&Entry> = self.saves.iter().enumerate().filter(|(i, _)| { let r = row(*i); r.bottom() >= q.y && r.y <= q.bottom() }).map(|x| x.1).collect();
        for _ in 0..2 { for e in &seen { if let Ok(h) = &e.head { let (w, hh, px) = &h.thumb; if *w > 0 && px.len() == *w as usize * *hh as usize * 3 && !u.p.has_image(thumb(e)) { u.p.keep_image(thumb(e), *w as usize, *hh as usize, &px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect::<Vec<u8>>()); } } } }
        let mut order = None;
        let mut gone = None;
        let now = crate::store::now();
        for (i, e) in self.saves.iter().enumerate() {
            let r = rect(q.x, y, q.w - u.u(12.0), u.u(92.0));
            y += r.h + u.u(8.0);
            if r.bottom() < q.y || r.y > q.bottom() { continue; }
            u.p.fill(r, u.u(6.0), alpha(rgb(0x0b0c0f), 0.55));
            u.p.outline(r, u.u(6.0), u.k.max(1.0), alpha(BRASS, 0.22));
            let pic = rect(r.x + u.u(8.0), r.y + u.u(8.0), u.u(135.0), u.u(76.0));
            u.p.fill(pic, u.u(3.0), rgb(0x1c1a18));
            if u.p.has_image(thumb(e)) { u.p.image(thumb(e), pic, u.u(3.0), [255; 4]); } else { let c = pic.centre(u.u(28.0), u.u(28.0)); u.p.icon(Icon::Globe, c, FAINT, FAINT); }
            let x = pic.right() + u.u(16.0);
            let buttons = u.u(170.0);
            let w = r.right() - buttons - x;
            match &e.head {
                Ok(h) => {
                    let name = u.p.fit(Face::Bold, 17.0 * u.k, w, &h.name);
                    let nw = u.write(rect(x, r.y + u.u(10.0), w, u.u(24.0)), Face::Bold, 17.0, IVORY, Align::Left, &name);
                    if h.auto { let c = rect(x + nw + u.u(10.0), r.y + u.u(13.0), u.u(82.0), u.u(18.0)); u.p.fill(c, c.h * 0.5, alpha(BRASS, 0.18)); u.write(c, Face::Bold, 11.0, GOLD, Align::Mid, t("autozapis", "autosave")); }
                    let line = format!("{} · {} · {}", story::year(h.year + 1), story::epoch(h.epoch), folk(h.people as u64));
                    u.write(rect(x, r.y + u.u(36.0), w, u.u(18.0)), Face::Text, 13.5, rgb(0xd0c7b3), Align::Left, &line);
                    // A file made by a tool bears no date.
                    let (s, n) = (h.size, if h.saved_at == 0 { t("bez daty", "no date").to_string() } else { ago(now.saturating_sub(h.saved_at)) });
                    u.write(rect(x, r.y + u.u(56.0), w, u.u(18.0)), Face::Text, 12.5, FAINT, Align::Left, &say!("{n} · mapa {s} × {s}", "{n} · map {s} × {s}"));
                }
                Err(why) => { u.write(rect(x, r.y + u.u(10.0), w, u.u(24.0)), Face::Bold, 15.0, rgb(0xe2a07e), Align::Left, t("Nie da się odczytać tego pliku", "This file cannot be read")); let f = e.path.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default(); let l = u.p.fit(Face::Text, 12.5 * u.k, w, &format!("{f}: {why}")); u.write(rect(x, r.y + u.u(38.0), w, u.u(18.0)), Face::Text, 12.5, FAINT, Align::Left, &l); }
            }
            let bx = r.right() - buttons + u.u(8.0);
            if self.doomed.as_ref() == Some(&e.path) {
                u.write(rect(bx, r.y + u.u(8.0), buttons - u.u(18.0), u.u(22.0)), Face::Bold, 13.0, IVORY, Align::Mid, t("Usunąć na zawsze?", "Delete for good?"));
                if u.button(id("sure", i as u64), rect(bx, r.y + u.u(40.0), u.u(72.0), u.u(34.0)), Look::Danger, None, t("Usuń", "Delete")) { gone = Some(e.path.clone()); }
                if u.button(id("spare", i as u64), rect(bx + u.u(80.0), r.y + u.u(40.0), u.u(72.0), u.u(34.0)), Look::Plain, None, t("Zostaw", "Keep")) { self.doomed = None; break; }
            } else {
                if e.head.is_ok() && u.button(id("load", i as u64), rect(bx, r.y + u.u(28.0), u.u(108.0), u.u(36.0)), Look::Brass, None, t("Wczytaj", "Load")) { order = Some(Order::Load(e.path.clone())); }
                if u.icon_button(id("delete", i as u64), rect(bx + u.u(116.0), r.y + u.u(28.0), u.u(36.0), u.u(36.0)), Icon::Trash, false, t("Usuń zapis", "Delete this save"), "") { self.doomed = Some(e.path.clone()); break; }
            }
        }
        u.end_scroll(list, q, y);
        if let Some(p) = gone { store.remove(&p); self.saves = store.saves(); self.doomed = None; }
        order
    }

    // Settings
    fn settings(&mut self, u: &mut Ui, set: &mut Settings, facts: &Facts) {
        let mut q = self.page(u, 760.0, 640.0, t("Ustawienia", "Settings"));
        let tabs = q.top(u.u(36.0));
        u.choice(id("tabs", 0), tabs, &[t("Obraz", "Picture"), t("Okno", "Window"), t("Dźwięk", "Sound"), t("Sterowanie", "Controls"), t("Gra", "Game")], &mut self.tab);
        q.top(u.u(16.0));
        let list = id("settings", self.tab as u64);
        let y0 = u.begin_scroll(list, q);
        let mut l = Lines { r: rect(q.x, y0, q.w - u.u(16.0), 1e6), n: self.tab as u64 * 100 };
        match self.tab {
            0 => {
                let mut v = set.renderer as usize;
                if l.choice(u, t("Obraz liczy", "Drawn by"), "", &[t("Automatycznie", "Automatic"), t("Karta graficzna", "Graphics card"), t("Procesor", "Processor")], &mut v) { set.renderer = [Renderer::Auto, Renderer::Card, Renderer::Processor][v]; }
                let now = &facts.renderer;
                l.note(u, &match &facts.why { Some(w) if set.renderer != Renderer::Processor => say!("Teraz: {now}. Karta graficzna niedostępna: {w}", "Now: {now}. No graphics card: {w}"), _ => say!("Teraz: {now}", "Now: {now}") });
                let mut v = set.quality as usize;
                if l.choice(u, t("Jakość", "Quality"), t("Cienie, wygładzanie krawędzi, poświata i liczba drobiazgów na ziemi.", "Shadows, smooth edges, glow and the amount of small things on the ground."), &[t("Prosta", "Plain"), t("Średnia", "Medium"), t("Dobra", "Good"), t("Najlepsza", "Best")], &mut v) { set.quality = v as u8; }
                l.toggle(u, t("Sama dobiera ostrość", "Adjusts sharpness by itself"), t("Gdy komputer nie nadąża, w każdym obrazie odświeża tylko część punktów. Napisy zostają ostre.", "When the computer cannot keep up, every frame renews only some of the points. Text stays sharp."), &mut set.adapt);
                l.slide(u, t("Ostrość", "Sharpness"), &mut set.sharpness, 0.4, 1.0, 0.05, &|v| format!("{}%", (v * 100.0).round()));
                let mut v = [30, 60, 120, 0].iter().position(|f| *f == set.fps).unwrap_or(1);
                if l.choice(u, t("Obrazy na sekundę", "Frames per second"), "", &["30", "60", "120", t("bez limitu", "no limit")], &mut v) { set.fps = [30, 60, 120, 0][v]; }
                let mut v = [10, 24, 30, 0].iter().position(|f| *f == set.idle_fps).unwrap_or(1);
                if l.choice(u, t("Gdy używasz innego okna", "While you use another window"), t("Mniej obrazów na sekundę to mniejsze zużycie procesora i karty.", "Fewer frames per second mean less work for the processor and the card."), &["10", "24", "30", t("bez zmian", "unchanged")], &mut v) { set.idle_fps = [10, 24, 30, 0][v]; }
                l.toggle(u, t("Synchronizacja z ekranem", "Synchronise with the screen"), t("Działa z kartą graficzną.", "Works with a graphics card."), &mut set.vsync);
                l.toggle(u, t("Drżenie obrazu przy wybuchach", "Shaking at explosions"), "", &mut set.shake);
                let f = facts.fps.round();
                l.note(u, &say!("Teraz: {f} obrazów na sekundę", "Now: {f} frames per second"));
            }
            1 => {
                let mut v = set.mode as usize;
                if l.choice(u, t("Tryb", "Mode"), t("Małe okno nie ma ramki i zostaje na wierzchu.", "The small window has no frame and stays on top."), &[t("Okno", "Window"), t("Pełny ekran", "Full screen"), t("Małe okno", "Small window")], &mut v) { set.mode = [Mode::Window, Mode::Full, Mode::Mini][v]; }
                if !facts.monitors.is_empty() {
                    let names: Vec<String> = facts.monitors.iter().enumerate().map(|(i, m)| { let i = i + 1; format!("{i}. {m}") }).collect();
                    let names: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
                    let mut v = facts.monitors.iter().position(|m| *m == set.monitor).unwrap_or(0);
                    if l.choice(u, "Monitor", t("Na którym ekranie ma stać gra.", "Which screen the game should use."), &names, &mut v) { set.monitor = facts.monitors[v].clone(); }
                }
                l.toggle(u, t("Zwykłe okno zawsze na wierzchu", "Keep the normal window on top"), "", &mut set.on_top);
                let mut auto = set.ui == 0.0;
                if l.toggle(u, t("Wielkość interfejsu dopasowana do okna", "Interface size fits the window"), "", &mut auto) { set.ui = if auto { 0.0 } else { u.k.clamp(0.6, 3.0) }; }
                if !auto { l.slide(u, t("Wielkość interfejsu", "Interface size"), &mut set.ui, 0.6, 3.0, 0.05, &|v| format!("{}%", (v * 100.0).round())); }
                l.toggle(u, t("Nazwy osad na mapie", "Names of towns on the map"), "", &mut set.names);
            }
            2 => {
                for (name, v) in [(t("Całość", "Everything"), &mut set.volume), (t("Muzyka", "Music"), &mut set.music), (t("Otoczenie", "Ambience"), &mut set.ambience), (t("Moce i wydarzenia", "Powers and events"), &mut set.effects)] { l.slide(u, name, v, 0.0, 1.0, 0.05, &|v| format!("{}%", (v * 100.0).round())); }
                l.toggle(u, t("Cisza, gdy używasz innego okna", "Silence while you use another window"), "", &mut set.idle_mute);
            }
            3 => {
                l.slide(u, t("Szybkość przesuwania", "Speed of panning"), &mut set.pan, 0.2, 3.0, 0.1, &|v| format!("{v:.1}"));
                l.slide(u, t("Szybkość przybliżania", "Speed of zooming"), &mut set.zoom, 0.2, 3.0, 0.1, &|v| format!("{v:.1}"));
                l.toggle(u, t("Przesuwanie przy krawędzi ekranu", "Move at the edge of the screen"), t("Tylko na pełnym ekranie.", "Full screen only."), &mut set.edge);
                l.note(u, t("Mysz: lewy przycisk wybiera i używa mocy, prawy przesuwa, środkowy obraca, kółko przybliża.", "Mouse: the left button selects and uses powers, the right one moves, the middle one turns, the wheel zooms."));
                for &a in Action::ALL {
                    let r = l.row(u, 30.0);
                    u.write(r, Face::Text, 13.5, rgb(0xd9d0bc), Align::Left, a.name());
                    let b = rect(r.right() - u.u(150.0), r.y + u.u(1.0), u.u(150.0), r.h - u.u(2.0));
                    let on = self.binding == Some(a);
                    if u.button(id("bind", a as u64), b, if on { Look::Brass } else { Look::Plain }, None, if on { t("naciśnij klawisz", "press a key") } else { set.keys.label(a) }) { self.binding = if on { None } else { Some(a) }; }
                }
                let r = l.row(u, 44.0);
                if u.button(id("keys reset", 0), rect(r.right() - u.u(220.0), r.y + u.u(6.0), u.u(220.0), u.u(34.0)), Look::Quiet, Some(Icon::Back), t("Przywróć domyślne", "Restore defaults")) { set.keys = Default::default(); set.keys.complete(); }
            }
            _ => {
                let mut v = (set.language() == Lang::En) as usize;
                if l.choice(u, t("Język", "Language"), "", &["Polski", "English"], &mut v) { set.lang = Some([Lang::Pl, Lang::En][v]); story::set_lang(set.language()); }
                let all = [0u32, 2, 5, 10];
                let mut v = all.iter().position(|a| *a == set.autosave).unwrap_or(2);
                if l.choice(u, t("Autozapis", "Autosave"), t("Trzy ostatnie zapisy każdego świata wymieniają się po kolei.", "The last three saves of every world take turns."), &[t("nigdy", "never"), "2 min", "5 min", "10 min"], &mut v) { set.autosave = all[v]; }
                let all = [0u32, 30, 90, 300];
                let mut v = all.iter().position(|a| *a == set.observer).unwrap_or(2);
                if l.choice(u, t("Obserwator włącza się sam", "The observer starts by itself"), t("Po takim czasie bez dotykania gry kamera zaczyna sama szukać ciekawych miejsc.", "After this time without a touch the camera starts looking for interesting places."), &[t("nigdy", "never"), "30 s", "90 s", "5 min"], &mut v) { set.observer = all[v]; }
                l.toggle(u, t("Obserwator dobiera tempo czasu", "The observer sets the pace of time"), t("W spokojnych chwilach czas płynie szybciej, przy wydarzeniach zwalnia.", "Time runs faster when all is calm and slows down for events."), &mut set.tempo);
                l.toggle(u, t("Po starcie od razu ostatni świat", "Open the last world at start"), "", &mut set.resume);
                let mut hints = set.hints;
                if l.toggle(u, t("Podpowiedzi dla początkujących", "Hints for beginners"), "", &mut hints) { set.hints = hints; if hints { set.learnt = 0; } }
            }
        }
        let end = l.r.y;
        u.end_scroll(list, q, end + u.u(8.0));
        let _ = SPEEDS;
    }
    /// A key pressed while a shortcut waits for a new one.
    pub fn key(&mut self, k: KeyCode, set: &mut Settings) -> bool {
        let Some(a) = self.binding else { return false };
        if k != KeyCode::Escape { set.keys.set(a, k); }
        self.binding = None;
        true
    }

    fn about(&mut self, u: &mut Ui) {
        let mut q = self.page(u, 700.0, 430.0, t("O grze", "About"));
        let e = q.top(u.u(104.0));
        crate::emblem::draw(u, vec2(e.x + u.u(48.0), e.y + u.u(48.0)), u.u(44.0));
        u.write_tracked(rect(e.x + u.u(116.0), e.y + u.u(18.0), e.w, u.u(40.0)), Face::Light, 32.0, 0.08, IVORY, Align::Left, "Mundarium");
        u.write(rect(e.x + u.u(118.0), e.y + u.u(58.0), e.w, u.u(20.0)), Face::Text, 13.5, MUTED, Align::Left, &format!("{} {}", t("Wersja", "Version"), env!("CARGO_PKG_VERSION")));
        for (f, c, s) in [
            (Face::Text, IVORY, t("Świat w gablocie, który żyje sam. Ludzie rodzą się, zakładają osady, handlują, uczą się i wojują, a Ty możesz tylko patrzeć albo włożyć rękę do środka.", "A world in a cabinet that lives by itself. People are born, found towns, trade, learn and wage war, and you may just watch or reach inside.")),
            (Face::Text, rgb(0xd0c7b3), t("Teren, budynki, postacie, ikony, efekty, dźwięki i muzyka powstają w samej grze, z własnego kodu. Nie ma w niej gotowych modeli ani nagrań.", "Terrain, buildings, figures, icons, effects, sounds and music are made by the game itself, from its own code. There are no ready-made models or recordings.")),
            (Face::Text, rgb(0xd0c7b3), t("Krój pisma: Aileron, Sora Sagano, CC0. Program napisany w języku Rust z bibliotekami wgpu, winit, softbuffer, cpal, glam i innymi. Pełna lista jest w pliku CREDITS.", "Typeface: Aileron by Sora Sagano, CC0. Written in Rust with wgpu, winit, softbuffer, cpal, glam and others. The full list is in the CREDITS file.")),
            (Face::Text, rgb(0xd0c7b3), t("Kod gry jest dostępny na licencji MIT.", "The code of the game is available under the MIT licence.")),
        ] { let h = u.para(q, f, 14.5, c, s); q.top(h + u.u(12.0)); }
    }
}
fn ago(s: u64) -> String {
    let n = |n: u64, pl: [&'static str; 3], en: [&'static str; 2]| { let c = story::count(n, pl, en); say!("{c} temu", "{c} ago") };
    match s { 0..60 => t("przed chwilą", "just now").into(), 60..3600 => n(s / 60, ["minutę", "minuty", "minut"], ["minute", "minutes"]), 3600..86400 => n(s / 3600, ["godzinę", "godziny", "godzin"], ["hour", "hours"]), _ => n(s / 86400, ["dzień", "dni", "dni"], ["day", "days"]) }
}

/// Rows of a page of settings.
struct Lines { r: Rect, n: u64 }
impl Lines {
    fn row(&mut self, u: &mut Ui, h: f32) -> Rect { self.r.top(u.u(h)) }
    /// Name with an explanation below; returns the room for the control.
    fn name(&mut self, u: &mut Ui, name: &str, about: &str, room: f32) -> Rect {
        self.n += 1;
        let w = self.r.w - u.u(room) - u.u(16.0);
        let h = if about.is_empty() { 0.0 } else { u.para_height(w, Face::Text, 12.0, about) };
        let r = self.r.top(u.u(34.0).max(u.u(26.0) + h) + u.u(6.0));
        let y = if about.is_empty() { u.u(6.0) } else { u.u(2.0) };
        u.write(rect(r.x, r.y + y, w, u.u(20.0)), Face::Text, 14.0, IVORY, Align::Left, name);
        if !about.is_empty() { u.para(rect(r.x, r.y + u.u(22.0), w, h), Face::Text, 12.0, FAINT, about); }
        rect(r.right() - u.u(room), r.y + u.u(1.0), u.u(room), u.u(30.0))
    }
    fn choice(&mut self, u: &mut Ui, name: &str, about: &str, names: &[&str], v: &mut usize) -> bool { let r = self.name(u, name, about, 380.0); u.choice(id("set", self.n), r, names, v) }
    fn toggle(&mut self, u: &mut Ui, name: &str, about: &str, v: &mut bool) -> bool { let r = self.name(u, name, about, 60.0); u.switch(id("set", self.n), r, v) }
    #[allow(clippy::too_many_arguments)]
    fn slide(&mut self, u: &mut Ui, name: &str, v: &mut f32, lo: f32, hi: f32, step: f32, show: &dyn Fn(f32) -> String) -> bool {
        let mut r = self.name(u, name, "", 380.0);
        let n = r.far(u.u(56.0));
        let c = u.slider(id("set", self.n), r, v, lo, hi, step);
        u.write(n, Face::Bold, 13.5, IVORY, Align::Right, &show(*v));
        c
    }
    fn note(&mut self, u: &mut Ui, s: &str) { let h = u.para(rect(self.r.x, self.r.y, self.r.w, 0.0), Face::Slant, 12.5, MUTED, s); self.r.top(h + u.u(10.0)); }
}

/// The map as an old atlas would show it.
pub fn chart(m: &Map, side: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(side * side * 4);
    let tone = |c: usize| -> [f32; 3] {
        let (x, y) = m.xy(c);
        let h = |a: i32, b: i32| m.idx(x + a, y + b).map_or(m.height[c], |i| m.surface(i));
        let l = (0.94 + (h(1, 0) - h(-1, 0) + h(0, 1) - h(0, -1)) * -0.15).clamp(0.5, 1.3);
        let mut k: [f32; 3] = match m.biome(c) {
            Biome::Deep => [38., 66., 84.], Biome::Sea => [62., 104., 120.], Biome::Lake => [78., 128., 142.], Biome::River => [84., 138., 152.],
            Biome::Beach => [205., 188., 146.], Biome::Meadow => [134., 152., 86.], Biome::Steppe => [176., 164., 104.], Biome::Savanna => [188., 166., 96.],
            Biome::Desert => [214., 186., 134.], Biome::Forest => [98., 126., 70.], Biome::Taiga => [94., 116., 86.], Biome::Jungle => [72., 118., 62.],
            Biome::Swamp => [98., 110., 80.], Biome::Tundra => [162., 158., 138.], Biome::Rock => [142., 132., 122.], Biome::Snow => [232., 232., 228.], Biome::Ash => [84., 78., 76.],
        };
        if m.tree[c] != 0 { k = k.map(|v| v * 0.76); }
        k.map(|v| (v * l).min(255.0))
    };
    for y in 0..side { for x in 0..side {
        // Large maps are averaged, small ones repeat their cells.
        let (x0, x1) = (x * m.w / side, ((x + 1) * m.w).div_ceil(side).min(m.w));
        let (y0, y1) = (y * m.h / side, ((y + 1) * m.h).div_ceil(side).min(m.h));
        let (mut s, mut n) = ([0.0f32; 3], 0.0);
        for j in y0..y1 { for i in x0..x1 { let k = tone(j * m.w + i); for c in 0..3 { s[c] += k[c]; } n += 1.0; } }
        out.extend([(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8, 255]);
    } }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_worlds_can_be_written_and_differ() {
        let all: std::collections::BTreeSet<String> = (0..200).map(world_name).collect();
        assert!(all.len() > 150, "{}", all.len());
        assert!(all.iter().all(|n| (4..=14).contains(&n.chars().count()) && n.is_ascii()), "{all:?}");
    }
    #[test]
    fn chart_covers_the_whole_map() { let m = generate(&MapCfg { size: 128, ..Default::default() }); for s in [100, 128, 400] { assert_eq!(chart(&m, s).len(), s * s * 4); } }
}
