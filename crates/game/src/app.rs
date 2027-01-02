//! The window, the main loop and everything that ties the parts of the game together.
use crate::canvas::{Canvas, Craft, thumbnail, write_png};
use crate::director::Director;
use crate::gfx::cam::Camera;
use crate::hud::{Hud, Now, Page, SPEEDS, Wish};
use crate::keys::Action;
use crate::link::{Cmd, Link, Note, SaveJob};
use crate::menu::{Facts, Menu, Order, Screen, world_name};
use crate::pace::{Pace, Share, Step};
use crate::script::Script;
use crate::sound::{self, Sound, Touch};
use crate::stage::{Layer, Stage};
use crate::store::{Mode, Renderer, Settings, Store, now};
use crate::story::{self, say, t};
use crate::ui::*;
use glam::{Vec2, vec2};
use mundarium_sim::model::YEAR;
use mundarium_sim::power::Power;
use mundarium_sim::view::Focus;
use mundarium_sim::world::WorldCfg;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, PhysicalKey};
use winit::window::{Fullscreen, ResizeDirection, Window, WindowId, WindowLevel};

/// The world on the title screen of someone who has not made one yet.
static DEMO: &[u8] = include_bytes!("../assets/demo.mun");

#[derive(Clone, Debug, Default)]
pub struct Args { pub data: Option<PathBuf>, pub load: Option<PathBuf>, pub script: Option<String>, pub size: Option<(u32, u32)>, /** No window; pictures stay in memory. */ pub blind: bool, pub renderer: Option<Renderer>, pub threads: usize, pub log: Option<PathBuf>, pub play: bool, pub observe: bool, pub mute: bool, /** Records the sound into a file instead of playing it. */ pub wav: Option<PathBuf> }

#[derive(Clone, Copy)]
struct Drag { button: usize, from: Vec2, last: Vec2, moved: bool, /** Whoever was under the hand when it came down: at high speed they are gone before it is lifted. */ hit: Focus }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Keep { Manual, Auto, Leave }

pub struct App {
    args: Args,
    /// The renderer in the file of settings; the one shown may have been asked for on the command line.
    own: Renderer,
    store: Store,
    set: Settings, kept: Settings,
    link: Link,
    stage: Stage,
    canvas: Option<Canvas>,
    window: Option<Arc<Window>>,
    ui: Ui, hud: Hud, menu: Menu, director: Director, sound: Sound,
    playing: bool, observer: bool,
    paused: bool, speed: usize, sent: f32,
    following: bool,
    focus_sent: Focus,
    /// Seconds without a move of the mouse and without any touch at all.
    quiet: f32, idle: f32,
    /// What was in view when the observer began by itself, and since when it leads.
    before: Option<(Instant, Camera, Focus)>,
    held: HashSet<KeyCode>, shift: bool,
    drag: Option<Drag>, brush: f32,
    /// `pinned`: a script says whether the window is in front.
    focused: bool, hidden: bool, pinned: bool,
    last: Instant, next: Instant,
    /// What the last picture showed; the same picture need not be drawn again.
    drawn: u64, stale: bool,
    file: Option<PathBuf>, name: String,
    keep: Option<Keep>, picture: Option<(PathBuf, bool)>, /** A screenshot on its way to the disk. */ filing: Option<std::thread::JoinHandle<(PathBuf, Result<(), String>)>>, leaving: Option<Instant>, exit: bool,
    since_auto: f32,
    waiting: bool, curtain: f32, /** Seconds since a new world stands ready behind the curtain. */ behind: f32,
    newest: Option<(String, u32)>,
    mode: Mode, monitors: Vec<String>, monitor: String,
    /// When the graphics card failed last, and why it is not used any more.
    failed: Option<Instant>, refused: Option<String>,
    pace: Pace, /** Time since the last new picture. */ lately: f32,
    scale: f32, share: Share, /** How late the picture in the making is, in milliseconds. */ tardy: f32, /** Pictures still to come until one at rest is as sharp as it gets. */ blunt: usize, /** Points of the window. */ area: f32, fps: f32, count: u32, since: f32,
    script: Option<Script>, puppet: Vec<Puppet>,
    log: Log,
}
impl Drop for App {
    /// When the game breaks down, the world lives on in a thread of its own. It is saved before it goes.
    fn drop(&mut self) {
        if !std::thread::panicking() || !self.playing || self.waiting || !self.link.alive() { return; }
        let job = SaveJob { path: self.store.auto_path(&self.name, self.stage.cfg.map.seed), name: self.name.clone(), auto: true, stamp: now(), thumb: (0, 0, vec![]) };
        while self.link.notes.try_recv().is_ok() {}
        self.link.send(Cmd::Save(Box::new(job)));
        let end = Instant::now() + std::time::Duration::from_secs(15);
        while let Ok(n) = self.link.notes.recv_timeout(end.saturating_duration_since(Instant::now())) { if matches!(n, Note::Saved { .. } | Note::SaveFailed(_)) { break; } }
    }
}
/// Movements of the mouse played by a script.
enum Puppet { Move(Vec2), Press(usize), Release(usize), Glide(Vec2, Vec2, f32, f32), Pause }

#[derive(Default)]
struct Log { file: Option<std::fs::File>, frames: Vec<f32>, work: Vec<f32>, age: f32, total: f32, /** Milliseconds of the parts of a round: simulation picture and camera, interface, composing, bringing changes, drawing, finishing. */ laps: [f32; 6], pictures: u32, /** Those that only moved the one before, and the milliseconds spent on them. */ glances: u32, light: f32, /** The same for the canvas and for the renderer without a card. */ draw: [f32; 4], soft: [f32; 11], weave: [f32; 5], /** Work done in the background up to the last line, and triangles drawn. */ done: [usize; 4], flaws: [usize; 4], waves: [usize; 3], rest: f32, tris: usize }

pub fn run(args: Args) -> Result<(), String> {
    let store = Store::open(args.data.clone());
    let root = store.root.clone();
    let usual = std::panic::take_hook();
    // One fault may bring others with it, and the first tells the most.
    let again = std::sync::atomic::AtomicBool::new(false);
    std::panic::set_hook(Box::new(move |i| {
        let more = again.swap(true, std::sync::atomic::Ordering::Relaxed);
        let file = std::fs::OpenOptions::new().create(true).write(true).append(more).truncate(!more).open(root.join("crash.txt"));
        if let Ok(mut f) = file { let _ = std::io::Write::write_all(&mut f, format!("Mundarium {}\n{i}\n{}\n", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::force_capture()).as_bytes()); }
        usual(i);
    }));
    let mut app = App::new(args, store)?;
    if app.args.blind { return app.run_blind(); }
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    el.run_app(&mut app).map_err(|e| e.to_string())
}

impl App {
    fn new(args: Args, store: Store) -> Result<App, String> {
        let mut set = store.load();
        let own = set.renderer;
        if let Some(r) = args.renderer { set.renderer = r; }
        story::set_lang(set.language());
        let script = args.script.as_deref().map(Script::open).transpose()?;
        let link = Link::start();
        let newest = store.saves().into_iter().find_map(|e| e.head.ok().map(|h| (e.path, h.name, h.year)));
        let mut menu = Menu::new();
        let go = args.load.clone().or(newest.as_ref().map(|n| n.0.clone()));
        let playing = args.load.is_some() || args.play || (set.resume && newest.is_some());
        if !playing { menu.open(Screen::Title, &store); }
        match &go { Some(p) => link.send(Cmd::Load(p.clone())), None => link.send(Cmd::Open(DEMO)) }
        let log = Log { file: args.log.as_ref().map(std::fs::File::create).transpose().map_err(|e| e.to_string())?, ..Default::default() };
        let seed = crate::store::now() as u32;
        let sound = match &args.wav { Some(p) => Sound::record(seed, p).map_err(|e| e.to_string())?, None if args.mute || args.blind => Sound::none(), None => Sound::start(seed) };
        let now = Instant::now();
        let file = args.load.as_ref().and_then(|p| store.own(p));
        Ok(App { own, sound,
            observer: args.observe, mode: set.mode, monitor: set.monitor.clone(), kept: set.clone(), set, store, link, stage: Stage::new(), canvas: None, window: None, ui: Ui::new(), hud: Hud::new(), menu, director: Director::new(crate::store::now()), playing, paused: false, speed: 0, sent: 1.0, following: false, focus_sent: Focus::None,
            quiet: 0.0, idle: 0.0, before: None, held: HashSet::new(), shift: false, drag: None, brush: 0.0, focused: true, hidden: false, last: now, next: now, drawn: 0, stale: true, file, name: String::new(), keep: None, picture: None, filing: None, leaving: None, exit: false, since_auto: 0.0, waiting: true, curtain: 1.0, behind: 0.0,
            newest: newest.map(|n| (n.1, n.2)), monitors: vec![], failed: None, refused: None, pace: Pace::default(), lately: 0.0, scale: 1.0, share: Share::new(1.0, 4), tardy: 0.0, blunt: 0, area: 0.0, fps: 0.0, count: 0, since: 0.0, pinned: false, script, puppet: vec![], log, args,
        })
    }

    // ---- window ------------------------------------------------------------------------------------------------

    fn open_window(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let icon = |n: usize| winit::window::Icon::from_rgba(crate::emblem::pixels(n), n as u32, n as u32).ok();
        let mut a = Window::default_attributes().with_title("Mundarium").with_window_icon(icon(if cfg!(windows) { 32 } else { 128 })).with_visible(false);
        #[cfg(windows)]
        { a = winit::platform::windows::WindowAttributesExtWindows::with_taskbar_icon(a, icon(128)); }
        // The name by which desktops find the icon and the entry in their menus.
        #[cfg(target_os = "linux")]
        { a = winit::platform::x11::WindowAttributesExtX11::with_name(a, "mundarium", "mundarium"); a = winit::platform::wayland::WindowAttributesExtWayland::with_name(a, "mundarium", "mundarium"); }
        // The first window takes four fifths of the screen and stands in its middle; later ones open where they were left.
        let screen = el.primary_monitor().or_else(|| el.available_monitors().next()).map(|m| (m.position(), m.size()));
        let fresh = self.set.place.is_none() && self.args.size.is_none();
        if fresh && let Some((_, z)) = screen { let s = first_size((z.width, z.height)); self.set.size = [s.0, s.1]; }
        let size = self.args.size.unwrap_or((self.set.size[0], self.set.size[1]));
        a = a.with_inner_size(PhysicalSize::new(size.0, size.1));
        if fresh { if let Some((o, z)) = screen { a = a.with_position(PhysicalPosition::new(o.x + (z.width.saturating_sub(size.0) / 2) as i32, o.y + (z.height.saturating_sub(size.1) / 3) as i32)); } }
        else if let Some(p) = self.set.place && self.args.size.is_none() { a = a.with_position(PhysicalPosition::new(p[0], p[1])); }
        let w = Arc::new(el.create_window(a).map_err(|e| e.to_string())?);
        self.monitors = w.available_monitors().enumerate().map(|(i, m)| m.name().unwrap_or_else(|| { let i = i + 1; say!("Ekran {i}", "Screen {i}") })).collect();
        if self.set.monitor.is_empty() && let Some(m) = w.current_monitor().and_then(|m| m.name()) { self.set.monitor = m; self.monitor = self.set.monitor.clone(); }
        // Never open where no screen is any more.
        if let Ok(p) = w.outer_position() && !w.available_monitors().any(|m| { let (o, s) = (m.position(), m.size()); p.x + 80 > o.x && p.y + 40 > o.y && p.x < o.x + s.width as i32 - 80 && p.y < o.y + s.height as i32 - 40 }) && w.available_monitors().next().is_some() { w.set_outer_position(PhysicalPosition::new(60, 60)); }
        self.window = Some(w.clone());
        self.apply_mode(true);
        w.set_visible(true);
        self.open_canvas()
    }
    fn open_canvas(&mut self) -> Result<(), String> {
        let size = self.window.as_ref().map_or(self.args.size.unwrap_or((1280, 720)), |w| { let s = w.inner_size(); (s.width.max(1), s.height.max(1)) });
        self.canvas = None;
        let threads = if self.args.threads > 0 { self.args.threads } else { std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16) };
        let craft = self.craft();
        let want = if self.refused.is_some() { Renderer::Processor } else { self.set.renderer };
        let mut c = Canvas::open(self.window.clone(), size, want, craft, &self.stage, threads)?;
        if self.refused.is_some() { c.why = self.refused.clone(); }
        // A processor cannot fill a very large window in time; start lower and climb if there is room.
        self.area = size.0 as f32 * size.1 as f32;
        (self.scale, self.share) = (1.0, Share::new(self.area, threads));
        self.pace.forget();
        self.stage.ground.renew();
        self.canvas = Some(c);
        // Letters and pictures have to be sent to the new card.
        self.ui.p.masks.dirty = Some((0, self.ui.p.masks.side)); self.ui.p.images.dirty = Some((0, self.ui.p.images.side));
        self.stale = true;
        Ok(())
    }
    /// Points drawn anew in every picture for one of the window, in a row or in a column.
    fn fineness(&self) -> f32 { let c = self.craft(); c.sharpness * if c.half { 0.5 } else { 1.0 } }
    fn craft(&self) -> Craft {
        // Nobody asked yet what draws the pictures: then it does not matter either.
        let card = self.canvas.as_ref().is_none_or(|c| c.card());
        let step = if card || !self.set.adapt { Step { side: 1, half: false } } else { self.share.step() };
        // Share of the points that are drawn anew in every picture, along a row or a column. A card has a number of its own for
        // it, the processor leaves out whole rows and columns.
        let sharpness = self.set.sharpness * if self.set.adapt { self.scale / step.side as f32 } else { 1.0 };
        Craft { quality: self.set.quality, sharpness: sharpness.clamp(0.25, 1.0), half: step.half, vsync: self.set.vsync }
    }

    /// Turns the window into a normal one, a full screen or a small one on top.
    fn apply_mode(&mut self, first: bool) {
        let Some(w) = self.window.clone() else { return };
        let was = self.mode;
        self.mode = self.set.mode;
        self.monitor = self.set.monitor.clone();
        let screen = w.available_monitors().enumerate().find(|(i, m)| m.name().unwrap_or_else(|| self.monitors.get(*i).cloned().unwrap_or_default()) == self.set.monitor).map(|m| m.1).or_else(|| w.current_monitor()).or_else(|| w.available_monitors().next());
        if !first && was != Mode::Full { self.remember_place(was); }
        match self.mode {
            Mode::Full => { w.set_window_level(WindowLevel::Normal); w.set_fullscreen(Some(Fullscreen::Borderless(screen))); }
            Mode::Window => {
                w.set_fullscreen(None);
                w.set_min_inner_size(Some(LogicalSize::new(640.0, 360.0)));
                w.set_decorations(true);
                w.set_resizable(true);
                w.set_window_level(if self.set.on_top { WindowLevel::AlwaysOnTop } else { WindowLevel::Normal });
                if !first { let _ = w.request_inner_size(PhysicalSize::new(self.set.size[0], self.set.size[1])); if let Some(p) = self.set.place { w.set_outer_position(PhysicalPosition::new(p[0], p[1])); } }
            }
            Mode::Mini => {
                w.set_fullscreen(None);
                w.set_min_inner_size(Some(LogicalSize::new(240.0, 135.0)));
                w.set_decorations(false);
                w.set_window_level(WindowLevel::AlwaysOnTop);
                let s = self.set.mini_size;
                let _ = w.request_inner_size(PhysicalSize::new(s[0], s[1]));
                let p = self.set.mini_place.unwrap_or_else(|| screen.map_or([40, 40], |m| { let (o, z) = (m.position(), m.size()); [o.x + z.width as i32 - s[0] as i32 - 24, o.y + z.height as i32 - s[1] as i32 - 64] }));
                w.set_outer_position(PhysicalPosition::new(p[0], p[1]));
                if !self.observer { self.watch(true); }
            }
        }
        self.stale = true;
    }
    fn remember_place(&mut self, mode: Mode) {
        let Some(w) = &self.window else { return };
        if self.hidden { return; }
        let (s, p) = (w.inner_size(), w.outer_position().ok().map(|p| [p.x, p.y]));
        match mode { Mode::Window if !w.is_maximized() => { self.set.size = [s.width.max(640), s.height.max(360)]; if p.is_some() { self.set.place = p; } } Mode::Mini => { self.set.mini_size = [s.width, s.height]; if p.is_some() { self.set.mini_place = p; } } _ => {} }
    }
    fn change_monitor(&mut self) {
        let Some(w) = self.window.clone() else { return };
        self.monitor = self.set.monitor.clone();
        let Some(m) = w.available_monitors().enumerate().find(|(i, m)| m.name().unwrap_or_else(|| self.monitors.get(*i).cloned().unwrap_or_default()) == self.set.monitor).map(|m| m.1) else { return };
        if self.mode == Mode::Full { w.set_fullscreen(Some(Fullscreen::Borderless(Some(m)))); return; }
        let (o, z, s) = (m.position(), m.size(), w.outer_size());
        if self.mode == Mode::Mini { w.set_outer_position(PhysicalPosition::new(o.x + z.width as i32 - s.width as i32 - 24, o.y + z.height as i32 - s.height as i32 - 64)); return; }
        w.set_outer_position(PhysicalPosition::new(o.x + (z.width as i32 - s.width as i32).max(0) / 2, o.y + (z.height as i32 - s.height as i32).max(0) / 2));
    }

    // ---- orders ------------------------------------------------------------------------------------------------

    fn watch(&mut self, on: bool) {
        if on && !self.observer { self.director.begin(&self.stage); self.hud.power = None; self.hud.select(Focus::None); self.following = false; }
        let before = self.before.take();
        // The observer shows the world itself; whoever wants a map over it can still lay one.
        if on && !self.observer { self.stage.layer_before = std::mem::take(&mut self.stage.layer); }
        if !on && self.observer {
            let l = std::mem::take(&mut self.stage.layer_before);
            if self.stage.layer == Layer::None { self.stage.layer = l; }
            self.stage.want = self.stage.cam; self.stage.flight = None;
            // Whoever was only looking on when the observer took the camera away gets the place back.
            if let Some((since, c, f)) = before && since.elapsed().as_secs() < 10 { self.stage.fly_over(c.at, c.dist, c.yaw, c.tilt, 0.0, 2.1); self.hud.select(f); self.wish(Wish::Select(f)); }
        }
        self.observer = on;
        self.idle = 0.0;
    }
    fn order(&mut self, o: Order) {
        match o {
            Order::Resume | Order::Tour => { self.menu.stack.clear(); if !self.playing { self.playing = true; self.watch(matches!(o, Order::Tour)); self.since_auto = 0.0; } self.idle = 0.0; }
            Order::Start(c, past) => { self.put_away(None); self.menu.stack.clear(); self.playing = true; self.file = None; self.paused = false; self.speed = 0; self.observer = false; self.wait_for(Cmd::New(c, past)); }
            Order::Load(p) => { self.put_away(Some(&p)); self.menu.stack.clear(); self.playing = true; self.file = self.store.own(&p); self.paused = false; self.observer = false; self.wait_for(Cmd::Load(p)); }
            Order::Save => { self.keep = Some(Keep::Manual); self.menu.stack.clear(); }
            Order::ToTitle => { self.keep = Some(Keep::Auto); self.playing = false; self.menu.stack = vec![Screen::Title]; self.newest = Some((self.name.clone(), self.stage.year())); self.hud.reset(&self.stage); self.observer = false; self.paused = false; }
            Order::Quit => self.leave(),
        }
    }
    /// Whoever leaves a world for another one finds it among the automatic saves, just as after going back to the title. The
    /// simulation does one thing after the other, so it has written the old world down before the new one comes.
    fn put_away(&mut self, coming: Option<&std::path::Path>) {
        if !self.playing || self.waiting || self.stage.parcel.is_none() || !self.link.alive() { return; }
        let path = self.store.auto_path_beside(&self.name, self.stage.cfg.map.seed, coming);
        self.link.send(Cmd::Save(Box::new(SaveJob { path, name: self.name.clone(), auto: true, stamp: now(), thumb: (0, 0, vec![]) })));
    }
    fn wait_for(&mut self, c: Cmd) { self.waiting = true; self.curtain = 1.0; self.behind = 0.0; self.stage.parcel = None; self.link.send(c); }
    /// How many years a new world is to have when the curtain opens, and how many it has by now.
    fn passing(&self) -> Option<(u32, u32)> {
        use std::sync::atomic::Ordering::Relaxed;
        let (years, year) = (self.link.past.years.load(Relaxed), self.link.past.year.load(Relaxed));
        (self.waiting && years > 0 && year > 0).then_some((years, year))
    }
    /// Behind the curtain: how far the history of a new world has come, and a way to go in at once.
    fn years_pass(&mut self, y: f32) {
        use std::sync::atomic::Ordering::Relaxed;
        let Some((years, year)) = self.passing() else { return };
        let past = self.link.past.clone();
        let u = &mut self.ui;
        let (w, k) = (u.size.x, u.u(1.0));
        let bar = rect((w - 300.0 * k) * 0.5, y, 300.0 * k, 4.0 * k);
        u.p.fill(bar, 2.0 * k, alpha(rgb(0xd8c79c), 0.18));
        u.p.fill(rect(bar.x, bar.y, bar.w * (year as f32 / years as f32).min(1.0), bar.h), 2.0 * k, rgb(0xd8a94a));
        let (towns, people) = (past.towns.load(Relaxed) as u64, past.people.load(Relaxed) as u64);
        let line = format!("{} · {} · {}", story::year(year + 1), story::count(towns, ["osada", "osady", "osad"], ["town", "towns"]), story::folk(people));
        u.write(rect(0.0, y + 14.0 * k, w, 22.0 * k), Face::Text, 14.0, rgb(0xb9ab8c), Align::Mid, &line);
        if u.button(crate::ui::id("enough", 0), rect((w - 190.0 * k) * 0.5, y + 54.0 * k, 190.0 * k, 38.0 * k), crate::ui::Look::Plain, None, t("Wejdź już teraz", "Go in now")) { past.enough.store(true, Relaxed); }
    }
    fn leave(&mut self) { if self.playing && self.stage.parcel.is_some() && self.leaving.is_none() { self.keep = Some(Keep::Leave); self.leaving = Some(Instant::now()); } else { self.exit = true; } }
    fn wish(&mut self, w: Wish) {
        match w {
            Wish::Speed(i) => { self.speed = i.min(SPEEDS.len() - 1); self.paused = false; self.learn(3); }
            Wish::Pause => { self.paused = !self.paused; self.learn(3); }
            Wish::Observer(on) => { self.watch(on); self.learn(4); }
            Wish::Skip => self.director.skip(),
            Wish::Menu => { self.menu.open(Screen::Pause, &self.store); }
            Wish::Mini => { self.set.mode = Mode::Mini; self.learn(4); }
            Wish::Window => { self.set.mode = Mode::Window; }
            Wish::Close => self.leave(),
            Wish::Select(f) => { self.following = false; self.focus_sent = f; self.link.send(Cmd::Focus(f)); if f != Focus::None { self.learn(1); } }
            Wish::Go(p, d) => { self.following = false; self.stage.fly(p, d, self.stage.cam.yaw, 2.0); }
            Wish::Follow(on) => { self.following = on; if on && let Some(p) = self.stage.goes(self.hud.focus) { let high = self.stage.lofty(self.hud.focus); let most = if high > 0.0 { 27.0 } else { 18.0 }; self.stage.fly_over(p, self.stage.cam.dist.min(most), self.stage.cam.yaw, 0.0, high, 2.1); } }
            Wish::Favourite(i, on) => self.link.send(Cmd::Favourite(i, on)),
            Wish::Records => self.link.send(Cmd::Records),
        }
    }
    fn learn(&mut self, i: u32) { self.set.learnt |= 1 << i; }
    fn act(&mut self, a: Action) {
        // The interface sleeps while the observer leads. A key wakes it, so that one sees what it has done.
        let asleep = self.observer && self.quiet > 3.5 && !self.hud.hidden;
        if !matches!(a, Action::Picture) { self.quiet = 0.0; }
        match a {
            Action::Pause => self.wish(Wish::Pause),
            Action::Speed1 | Action::Speed2 | Action::Speed3 | Action::Speed4 => self.wish(Wish::Speed(a as usize - Action::Speed1 as usize)),
            // It may have begun by itself while the finger was on its way to the key.
            Action::Observer => if self.before.as_ref().is_some_and(|b| b.0.elapsed().as_secs() < 3) { self.before = None; } else { self.wish(Wish::Observer(!self.observer)); },
            Action::Chronicle | Action::Realms | Action::Charts => { let p = match a { Action::Chronicle => Page::Chronicle, Action::Realms => Page::Realms, _ => Page::Charts }; self.hud.page = if self.hud.page == p { Page::None } else { p }; if self.observer { self.watch(false); } if p == Page::Charts { self.link.send(Cmd::Records); } }
            Action::Layers => { let i = Layer::ALL.iter().position(|l| *l == self.stage.layer).unwrap_or(0); self.stage.layer = Layer::ALL[(i + 1) % Layer::ALL.len()]; }
            Action::Smaller => self.hud.size = self.hud.size.saturating_sub(1),
            Action::Larger => self.hud.size = (self.hud.size + 1).min(2),
            Action::Hide => self.hud.hidden = !self.hud.hidden && !asleep,
            Action::Full => self.set.mode = if self.set.mode == Mode::Full { Mode::Window } else { Mode::Full },
            Action::Mini => self.set.mode = if self.set.mode == Mode::Mini { Mode::Window } else { Mode::Mini },
            Action::Save => self.keep = Some(Keep::Manual),
            Action::Picture => self.picture = Some((self.store.picture_path(now()), true)),
            Action::North | Action::South | Action::West | Action::East | Action::TurnLeft | Action::TurnRight | Action::Nearer | Action::Farther => { if self.observer { self.watch(false); } self.following = false; self.learn(0); }
        }
    }

    // ---- input -------------------------------------------------------------------------------------------------

    fn key(&mut self, code: KeyCode, down: bool, repeat: bool) {
        if !down { self.held.remove(&code); return; }
        self.idle = 0.0;
        if repeat { return; }
        if self.menu.key(code, &mut self.set) { return; }
        if self.ui.focus != 0 { return; }
        if code == KeyCode::Escape {
            // One step back at a time: power, observer, card, page, map, menu.
            if self.menu.top().is_some() { self.ui.input.edit.push(Edit::Escape); }
            else if self.hud.hidden { self.hud.hidden = false; }
            else if self.hud.fold() {}
            else if self.hud.power.is_some() { self.hud.power = None; self.hud.aim = None; }
            else if self.observer && self.mode != Mode::Mini { self.watch(false); }
            else if self.hud.focus != Focus::None || self.hud.ground.is_some() { self.hud.select(Focus::None); self.wish(Wish::Select(Focus::None)); }
            else if self.hud.page != Page::None { self.hud.page = Page::None; }
            else if self.stage.layer != Layer::None && self.mode != Mode::Mini { self.hud.want_layer = Some(Layer::None); }
            else if self.mode == Mode::Mini { self.set.mode = Mode::Window; }
            else { self.menu.open(Screen::Pause, &self.store); }
            return;
        }
        let Some(a) = self.set.keys.find(code) else { return };
        // The window obeys everywhere, the world only while it is in front.
        if !matches!(a, Action::Full | Action::Mini | Action::Picture) && (self.menu.top().is_some() || !self.playing) { return; }
        self.held.insert(code);
        self.act(a);
    }
    fn button(&mut self, b: usize, down: bool) {
        self.idle = 0.0; self.quiet = 0.0;
        let i = &mut self.ui.input;
        i.down[b] = down;
        if down { i.pressed[b] = true; } else { i.released[b] = true; }
    }
    /// The hand over the world: everything the mouse does outside the interface.
    fn hand(&mut self, dt: f32) {
        let i = self.ui.input.clone();
        let m = i.mouse;
        let over = self.ui.over();
        let free = self.playing && self.menu.top().is_none() && self.stage.parcel.is_some();
        if !free { self.drag = None; self.hud.aim = None; return; }
        if i.wheel != 0.0 && !over && i.inside {
            if self.observer { self.watch(false); }
            let under = self.stage.under(m).filter(|_| !self.following);
            self.stage.zoom(i.wheel * self.set.zoom, under);
            self.learn(0);
        }
        for b in 0..3 {
            if i.pressed[b] && !over && i.inside {
                if self.mode == Mode::Mini && b == 0 {
                    let corner = self.ui.size - m;
                    if let Some(w) = &self.window { let _ = if corner.x + corner.y < self.ui.u(28.0) { w.drag_resize_window(ResizeDirection::SouthEast) } else { w.drag_window() }; }
                    self.ui.input.down[0] = false;
                    return;
                }
                let hit = if b == 0 && self.hud.power.is_none() { self.stage.pick(m, self.ui.k) } else { Focus::None };
                self.drag = Some(Drag { button: b, from: m, last: m, moved: false, hit });
                self.brush = 0.0;
                if b == 0 && let Some(p) = self.hud.power { if p.aimed() { self.hud.aim = self.stage.under(m); } else { self.cast(p, None); } }
            }
        }
        let Some(mut d) = self.drag else { return };
        if !i.down[d.button] {
            self.drag = None;
            let Some(p) = self.hud.power.filter(|_| d.button == 0) else {
                if !d.moved { self.tap(d.button, m, d.hit); }
                return;
            };
            if let Some(a) = self.hud.aim.take() { let to = self.stage.under(m).unwrap_or(a); self.link.send(Cmd::Cast { power: p, pos: a, to, size: self.hud.size }); self.learn(2); }
            return;
        }
        if d.from.distance(m) > 5.0 * self.ui.k.max(1.0) { d.moved = true; }
        let by = m - d.last;
        match (d.button, self.hud.power) {
            (0, Some(p)) => if p.brush() { self.brush += dt; if self.brush > 0.08 { self.brush = 0.0; self.cast(p, None); } },
            (2, _) => if by != Vec2::ZERO { if self.observer { self.watch(false); } self.stage.turn(by.x * 0.005, by.y * 0.004); },
            _ => if d.moved && by != Vec2::ZERO {
                if self.observer { self.watch(false); }
                self.following = false;
                // The ground stays under the finger.
                match (self.stage.under(d.last), self.stage.under(m)) { (Some(a), Some(b)) if a.distance(b) < self.stage.cam.dist => { self.stage.flight = None; self.stage.want.at += (a - b) * self.set.pan.clamp(0.5, 2.0); } _ => self.stage.pan(-by) }
                self.learn(0);
            },
        }
        d.last = m;
        self.drag = Some(d);
    }
    /// A click without a drag.
    fn tap(&mut self, b: usize, m: Vec2, hit: Focus) {
        if self.mode == Mode::Mini { return; }
        let watched = self.observer;
        if watched { self.before = None; self.watch(false); if b != 0 { return; } }
        match b {
            0 => {
                let f = if hit != Focus::None { hit } else { self.stage.pick(m, self.ui.k) };
                // The click that ends the observer takes hold of whoever it hits; open country is no answer to it.
                if watched && f == Focus::None { return; }
                self.hud.select(f);
                if f == Focus::None { self.hud.ground = self.stage.under(m).filter(|p| self.stage.ground.map.inside(*p)); }
                self.wish(Wish::Select(f));
                self.ui.ticks.push(Tick::Press);
            }
            1 => { if self.hud.power.is_some() { self.hud.power = None; self.hud.aim = None; } else { self.hud.select(Focus::None); self.wish(Wish::Select(Focus::None)); } }
            _ => {}
        }
    }
    fn cast(&mut self, p: Power, at: Option<Vec2>) {
        let Some(pos) = at.or_else(|| self.stage.struck(p, self.ui.input.mouse, self.ui.k)) else { return };
        self.link.send(Cmd::Cast { power: p, pos, to: pos, size: self.hud.size });
        // The hand is heard at once; everything greater has a sound of its own when it happens.
        use Power::*;
        match p { Raise | Lower | Smooth | Barren => self.sound.touch(Touch::Earth), Halmar | Tazgar | Yrven | Skarn | Forest | Herd | Pack => self.sound.touch(Touch::Life), Rain | Storm | Tornado => self.sound.touch(Touch::Rain), Fire => self.sound.touch(Touch::Fire), _ => {} }
        self.learn(2);
    }
    /// Keys that move the camera while they are held.
    fn steer(&mut self, dt: f32) {
        if !self.playing || self.menu.top().is_some() || self.observer { return; }
        let k = |a: Action| self.held.contains(&self.set.keys.of(a)) as u8 as f32;
        let mut v = vec2(k(Action::East) - k(Action::West), k(Action::South) - k(Action::North));
        if self.set.edge && self.mode == Mode::Full && self.ui.input.inside && self.drag.is_none() { let (m, s) = (self.ui.input.mouse, self.ui.size); if m.x < 2.0 { v.x -= 1.0; } if m.x > s.x - 3.0 { v.x += 1.0; } if m.y < 2.0 { v.y -= 1.0; } if m.y > s.y - 3.0 { v.y += 1.0; } }
        let (turn, zoom) = (k(Action::TurnRight) - k(Action::TurnLeft), k(Action::Nearer) - k(Action::Farther));
        if v != Vec2::ZERO { self.stage.pan(v.normalize() * self.ui.size.y * 0.95 * dt * self.set.pan * if self.shift { 2.5 } else { 1.0 }); }
        if turn != 0.0 { self.stage.turn(turn * dt * 1.4, 0.0); }
        if zoom != 0.0 { self.stage.zoom(zoom * dt * 9.0 * self.set.zoom, None); }
        if v != Vec2::ZERO || turn != 0.0 || zoom != 0.0 { self.idle = 0.0; self.stale = true; }
    }

    // ---- one step ----------------------------------------------------------------------------------------------

    fn notes(&mut self) {
        while let Ok(n) = self.link.notes.try_recv() {
            match n {
                Note::Ready { era, w, h, cfg, year } => {
                    self.name = if cfg.name.is_empty() { world_name(cfg.map.seed) } else { cfg.name.clone() };
                    let mut cfg = *cfg;
                    cfg.name = self.name.clone();
                    self.stage.open(era, w, h, cfg);
                    if let Some(c) = &mut self.canvas { c.reset(); }
                    self.hud.reset(&self.stage);
                    self.director = Director::new(now());
                    self.waiting = false; self.since_auto = 0.0; self.focus_sent = Focus::None; self.following = false;
                    self.sent = -1.0;
                    if self.observer || !self.playing { self.director.begin(&self.stage); }
                    let _ = year;
                }
                Note::Refused(p, r) => { self.hud.say(story::refusal(p, r), Icon::Warn); self.ui.ticks.push(Tick::Refuse); }
                Note::Saved { auto, path } => { if self.leaving.is_some() { self.exit = true; } else if auto { self.hud.say(t("Świat zapisany automatycznie", "World saved automatically").into(), Icon::Save); } else { self.file = Some(path); self.hud.say(t("Świat zapisany", "World saved").into(), Icon::Save); } }
                Note::SaveFailed(e) => { self.leaving = None; self.hud.say(say!("Nie udało się zapisać: {e}", "Saving failed: {e}"), Icon::Warn); }
                Note::LoadFailed(e) => {
                    self.hud.say(say!("Nie udało się wczytać: {e}", "Loading failed: {e}"), Icon::Warn);
                    // Back to something that surely works.
                    self.playing = false; self.menu.stack = vec![Screen::Title];
                    self.link.send(Cmd::Open(DEMO));
                }
                Note::Records(r) => self.hud.records = Some(r),
                Note::Print { tick, digest } => println!("world tick {tick} print {digest:016x}"),
            }
        }
        if !self.link.alive() {
            // A fault in the simulation must not take the evening's work with it.
            self.link = Link::start();
            self.hud.say(t("Symulacja się przewróciła. Wracam do ostatniego zapisu.", "The simulation stumbled. Going back to the last save.").into(), Icon::Warn);
            let c = self.store.newest().map_or(Cmd::Open(DEMO), Cmd::Load);
            self.wait_for(c);
        }
    }
    /// Everything between two pictures. Returns false when there is nothing new to draw.
    fn step(&mut self, dt: f32) {
        self.notes();
        self.play_script(dt);
        self.quiet += dt; self.idle += dt;
        let in_menu = self.menu.top().is_some();
        let stop = self.paused || (in_menu && self.playing) || self.leaving.is_some();
        // Left alone for a while, the game starts to look around by itself.
        if self.playing && !in_menu && !self.observer && self.set.observer > 0 && self.idle > self.set.observer as f32 && self.focused_or_seen() && !self.paused && !self.following {
            let old = (Instant::now(), self.stage.cam, self.hud.focus);
            self.watch(true);
            (self.before, self.quiet) = (Some(old), 60.0);
            // Whoever is new here would wonder where everything has gone.
            if self.set.hints { self.hud.say(t("Kamera rozgląda się teraz sama. Ruch myszy pokaże przyciski, a kliknięcie odda ci kamerę.", "The camera looks around by itself now. Move the mouse for the buttons, click to take it back.").into(), Icon::Eye); }
        }
        let leads = self.observer || !self.playing;
        let speed = if stop { 0.0 } else if !self.playing { 1.0 } else { SPEEDS[self.speed] * if self.observer && self.set.tempo { self.director.tempo } else { 1.0 } };
        if (speed - self.sent).abs() > 0.02 || (speed == 0.0) != (self.sent == 0.0) { self.sent = speed; self.link.send(Cmd::Speed(speed)); }
        self.stage.busy = self.canvas.as_ref().is_some_and(Canvas::busy);
        self.director.aside = if self.playing { 0.0 } else { (self.ui.u(crate::menu::PANEL) / self.ui.size.x.max(1.0) * 0.5).min(0.25) };
        if self.stage.follow(&self.link, dt, speed) { self.hud.feed(&self.stage); if self.stage.fresh == 1 { self.first_look(); } }
        // The curtain opens when the ground is painted, but nobody has to wait long for the last corner.
        if self.stage.parcel.is_some() && !self.waiting { self.behind += dt; if self.curtain < 1.0 || (self.stage.fresh > 1 && self.canvas.as_ref().is_none_or(|c| c.missing() == 0)) || self.behind > 1.5 { self.curtain = (self.curtain - dt * 1.6).max(0.0); } }
        if leads && self.stage.parcel.is_some() { self.director.step(&mut self.stage, dt, speed > 0.0, SPEEDS[self.speed]); }
        else { let of = if self.following { self.stage.goes(self.hud.focus).map(|p| (p, 0.0)) } else { None }; self.stage.clear_view(of, dt); }
        if self.following { match self.stage.goes(self.hud.focus) { Some(p) => { let high = self.stage.lofty(self.hud.focus); if let Some(f) = &mut self.stage.flight { f.follow(p); } else { self.stage.want.at = p; self.stage.want.chest += (high - self.stage.want.chest) * (dt * 1.5).min(1.0); } } None => self.following = false } }
        let focus = if leads { self.director.focus() } else { self.hud.focus };
        if focus != self.focus_sent { self.focus_sent = focus; self.link.send(Cmd::Focus(focus)); if !leads && focus != Focus::None { self.learn(1); } }
        self.steer(dt);
        self.stage.move_camera(dt);
        if self.playing && !in_menu && !stop { self.since_auto += dt; if self.set.autosave > 0 && self.since_auto > self.set.autosave as f32 * 60.0 && self.keep.is_none() { self.keep = Some(Keep::Auto); self.since_auto = 0.0; } }
    }
    fn focused_or_seen(&self) -> bool { !self.hidden }
    /// The view on opening a world: above the largest town, or above everything when it is still empty.
    fn first_look(&mut self) {
        let Some((p, tick)) = self.stage.frame().and_then(|f| f.towns.iter().max_by_key(|t| t.people).map(|t| (t.pos, f.tick))) else { return };
        let c = &mut self.stage.cam;
        c.at = c.size * 0.5; c.dist = c.farthest() * 0.72;
        self.stage.want = self.stage.cam;
        if !self.playing { self.director.open(&mut self.stage); }
        else if !self.observer { self.stage.fly(p, if tick < 100 { 58.0 } else { 74.0 }, 0.0, 0.75); }
    }

    /// Builds the interface and draws the picture. Returns false if the last picture is still right.
    fn draw(&mut self, dt: f32) -> Result<bool, String> {
        let Some(size) = self.canvas.as_ref().map(|c| c.size()) else { return Ok(false) };
        let mut lap = Instant::now();
        let mut mark = |l: &mut Log, i: usize| { l.laps[i] += lap.elapsed().as_secs_f32() * 1000.0; lap = Instant::now(); };
        let (w, h) = (size.0 as f32, size.1 as f32);
        let k = if self.mode == Mode::Mini { (h / 270.0).clamp(0.8, 2.2) } else {
            // Small letters are hard to read, but menus and cards have to fit into the smallest window.
            let k = if self.set.ui > 0.0 { self.set.ui } else { (h / 1000.0).min(w / 1500.0).clamp(0.72, 3.0) };
            k.min(h / 540.0).min(w / 900.0).max(0.4)
        };
        let craft = self.craft();
        if let Some(c) = &mut self.canvas { c.set(craft); }
        let canvas = self.canvas.as_ref().unwrap();
        self.stage.look(vec2(w, h), canvas.half(), &|v| canvas.grain(v), self.set.shake);
        self.ui.start(vec2(w, h), k, dt);
        let world = self.stage.parcel.is_some();
        if self.playing && world && (!self.hud.hidden || self.observer) {
            let (caption, mark) = if self.observer { (self.director.caption().cloned(), self.director.mark(&self.stage)) } else { (None, None) };
            self.hud.layer_now = self.stage.layer;
            let mut n = Now { set: &mut self.set, speed: self.speed, paused: self.paused, observer: caption.as_ref(), mark, watching: self.observer, left: self.director.left(), mini: self.mode == Mode::Mini, quiet: self.quiet, following: self.following };
            let wishes = self.hud.draw(&mut self.ui, &self.stage, &mut n);
            if let Some(l) = self.hud.want_layer.take() { self.stage.layer = l; }
            for w in wishes { self.wish(w); }
        }
        if self.curtain > 0.0 { let a = self.curtain; let s = self.ui.screen(); self.ui.p.fill(s, 0.0, alpha(rgb(0x0a0706), a)); if self.menu.top() != Some(Screen::Title) { self.ui.p.fade = a; let c = s.mid(); let r = self.ui.u(46.0); crate::emblem::draw(&mut self.ui, c - vec2(0.0, r), r); self.ui.write(rect(0.0, c.y + r * 0.5, w, r), Face::Slant, 17.0, rgb(0xd8c79c), Align::Mid, t("Układam świat na stole…", "Setting the world on the table…")); self.years_pass(c.y + r * 1.6); self.ui.p.fade = 1.0; } }
        if self.menu.top().is_some() && self.mode != Mode::Mini {
            let facts = Facts { renderer: self.canvas.as_ref().map(|c| c.name.clone()).unwrap_or_default(), why: self.canvas.as_ref().and_then(|c| c.why.clone()), monitors: self.monitors.clone(), fps: self.fps, newest: self.newest.clone() };
            if let Some(o) = self.menu.draw(&mut self.ui, &mut self.set, &self.store, &facts) { self.order(o); }
        }
        if self.hud.message.is_some() { self.hud.message(&mut self.ui); }
        if self.leaving.is_some() { let s = self.ui.screen(); self.ui.p.fill(s, 0.0, [8, 6, 5, 150]); self.ui.write(s, Face::Bold, 20.0, IVORY, Align::Mid, t("Zapisuję świat…", "Saving the world…")); }
        self.ui.finish();
        self.hand(dt);
        self.settle();

        mark(&mut self.log, 1);
        let new_veil = self.stage.lay(dt);
        let snap = match (&self.picture, self.keep) { (Some((_, ui)), _) => Some(*ui), (None, Some(_)) if world => Some(false), _ => None };
        // The same picture again would only warm the room.
        let print = self.fingerprint();
        let same = print == self.drawn && new_veil.is_none() && !self.stale;
        // Or it would make it sharper, if the last ones have each drawn only some of its points.
        self.blunt = if same { self.blunt.saturating_sub(1) } else { self.canvas.as_ref().unwrap().whole() + 1 };
        if self.blunt == 0 && snap.is_none() { return Ok(false); }
        self.drawn = print; self.stale = false;
        // Behind the closed curtain a picture may take as long as it needs.
        let aim = if self.curtain >= 1.0 { 0.0 } else { 1000.0 / self.wanted_fps().clamp(20.0, 60.0) };
        // A late picture may be a light one, unless somebody wants to keep it.
        let hurry = self.set.adapt && self.set.fps > 0 && !same && snap.is_none() && self.curtain <= 0.0 && self.share.hurries(self.tardy, 1000.0 / self.wanted_fps());
        let c = self.canvas.as_mut().unwrap();
        let focus = if self.observer || !self.playing { Focus::None } else { self.hud.focus };
        if world { self.stage.compose(focus, craft.detail(), c.halo(), !c.card(), c.pool()); mark(&mut self.log, 2); c.sync(&mut self.stage, new_veil); mark(&mut self.log, 3); }
        let drawn = c.draw(&self.stage, world, &mut self.ui.p, aim, snap, hurry);
        if let Err(e) = drawn {
            if !self.canvas.as_ref().is_some_and(|c| c.card()) { return Err(e); }
            self.recover(e)?;
            return Ok(true);
        }
        if !drawn.unwrap_or(false) { self.stale = true; return Ok(false); }
        mark(&mut self.log, 4);
        self.stage.laid = c.laid();
        for i in 0..4 { self.log.draw[i] += c.laps[i]; }
        if let Some(w) = c.weaving() { for (a, b) in self.log.weave.iter_mut().zip(w) { *a += b; } }
        if let Some(t) = c.times() { for (a, b) in self.log.soft.iter_mut().zip([t.land, t.trees, t.things, t.puffs, t.raster].into_iter().chain(t.parts)) { *a += b; } self.log.tris += t.tris; }
        if let Some(shot) = c.shot() { self.take(shot); mark(&mut self.log, 5); }
        Ok(true)
    }
    /// The card is gone. A driver that starts anew takes it along for a moment, so it gets another chance; when it fails again
    /// within five minutes, the processor draws until the game ends. The setting stays as the player left it.
    fn recover(&mut self, e: String) -> Result<(), String> {
        if self.failed.replace(Instant::now()).is_some_and(|t| t.elapsed().as_secs() < 300) { self.refused = Some(e.clone()); }
        self.open_canvas()?;
        let back = self.canvas.as_ref().is_some_and(|c| c.card());
        if self.script.is_some() { println!("card lost ({e}), {}", if back { "opened again" } else { "the processor goes on" }); }
        self.hud.say(if back { t("Sterownik karty graficznej zaczął od nowa, gra idzie dalej", "The graphics driver started anew, the game goes on").into() } else { say!("Karta graficzna zawiodła, rysuje procesor: {e}", "The graphics card failed, the processor draws now: {e}") }, Icon::Warn);
        Ok(())
    }
    /// What becomes of a picture that was kept: a screenshot or the small image of a save.
    fn take(&mut self, shot: (u32, u32, Vec<u8>)) {
        if let Some((path, _)) = self.picture.take() {
            // Packing a big picture takes longer than drawing it, so the game goes on meanwhile.
            self.filed(true);
            self.filing = std::thread::Builder::new().name("screenshot".into()).spawn(move || { crate::pool::give_way(); let r = write_png(&path, shot.0, shot.1, &shot.2); (path, r) }).ok();
            return;
        }
        let Some(k) = self.keep.take() else { return };
        let stamp = now();
        let path = match k { Keep::Manual => self.file.clone().unwrap_or_else(|| self.store.save_path(&self.name, stamp)), _ => self.store.auto_path(&self.name, self.stage.cfg.map.seed) };
        self.link.send(Cmd::Save(Box::new(SaveJob { path, name: self.name.clone(), auto: k != Keep::Manual, stamp, thumb: thumbnail(&shot, 270, 152) })));
    }
    /// Tells what became of the last screenshot, once it is known.
    fn filed(&mut self, wait: bool) {
        if !self.filing.as_ref().is_some_and(|f| wait || f.is_finished()) { return; }
        let Some(Ok((path, r))) = self.filing.take().map(|f| f.join()) else { return };
        if self.script.is_some() { println!("picture {} {}", path.display(), if r.is_ok() { "ok" } else { "failed" }); return; }
        match r {
            Ok(()) => { let n = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(); self.hud.say(say!("Zrzut ekranu: {n}", "Screenshot: {n}"), Icon::Camera); }
            Err(e) => self.hud.say(say!("Nie udało się zapisać obrazu: {e}", "The picture could not be saved: {e}"), Icon::Warn),
        }
    }
    /// A number that changes whenever the picture would.
    fn fingerprint(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01b3).rotate_left(23);
        for w in bytemuck::cast_slice::<_, u32>(&self.ui.p.list) { add(*w as u64); }
        let s = &self.stage;
        for v in s.view.vp.to_cols_array() { add(v.to_bits() as u64); }
        for v in [s.env.time, s.env.day, s.alpha, s.veil_on, s.env.flash, s.view.size.x, s.view.size.y] { add(v.to_bits() as u64); }
        add(s.tick()); add(s.fresh as u64); add(s.layer as u64); add(self.set.quality as u64);
        h
    }
    /// Notices changed settings.
    fn settle(&mut self) {
        if self.set == self.kept { return; }
        if self.set.renderer != self.kept.renderer {
            (self.failed, self.refused) = (None, None);
            if let Err(e) = self.open_canvas() { self.hud.say(e, Icon::Warn); }
        }
        if self.set.mode != self.mode || (self.set.on_top != self.kept.on_top && self.mode == Mode::Window) { self.apply_mode(false); }
        if self.set.monitor != self.monitor { self.change_monitor(); }
        // Files are written once things have calmed down, not on every step of a slider.
        if !self.ui.input.down[0] { self.kept = self.set.clone(); self.write_down(); }
    }
    fn write_down(&self) { self.store.keep(&self.set.lasting(self.args.renderer, self.own)); }
    /// Whether the window lies in the background and should need little.
    fn saving(&self) -> bool { !self.focused && self.set.idle_fps > 0 }
    fn wanted_fps(&self) -> f32 {
        let mut f = if self.set.fps == 0 { 1000.0 } else { self.set.fps as f32 };
        if self.saving() { f = f.min(self.set.idle_fps as f32); }
        f
    }
    /// Finds out how many points the processor can draw in time.
    fn adapt(&mut self, work: f32, dt: f32) {
        if !self.set.adapt || self.stage.parcel.is_none() || self.curtain > 0.0 { return; }
        let Some((times, laps)) = self.canvas.as_ref().and_then(|c| Some((c.times()?, c.laps))) else { return };
        // Part of the drawing costs the same however few points there are (measured with every side).
        let side = self.share.step().side;
        let points = times.raster / (1.0 + 0.086 * (side * side) as f32) + times.land * 0.25;
        // In the background there is more time for a picture, but no reason to use it.
        let saving = self.saving();
        let budget = 1000.0 / if saving { self.wanted_fps() } else if self.set.fps == 0 { 60.0 } else { (self.set.fps as f32).clamp(30.0, 144.0) };
        self.share.turn(work, (points, laps[1]), dt, budget, !saving);
    }

    /// The same for a graphics card, see [`Pace`].
    fn adapt_card(&mut self, since: f32) {
        if !self.set.adapt || self.stage.parcel.is_none() || self.curtain > 0.0 || self.saving() || self.hidden { return; }
        let screen = self.window.as_ref().and_then(|w| w.current_monitor()).and_then(|m| m.refresh_rate_millihertz()).map_or(60.0, |r| r as f32 / 1000.0);
        let fps = if self.set.fps == 0 { 60.0 } else { (self.set.fps as f32).clamp(30.0, 144.0) }.min(screen.max(30.0));
        if let Some(to) = self.pace.turn(since, 1.0 / fps, self.scale) { self.scale = to; }
    }

    /// A window of another size gets as many points as the one before.
    fn resharpen(&mut self, size: (u32, u32)) {
        let area = size.0 as f32 * size.1 as f32;
        if self.canvas.as_ref().is_none_or(|c| c.card()) { if self.area > 0.0 { self.scale = (self.scale * (self.area / area).sqrt()).clamp(Pace::LEAST, 1.0); } }
        else if self.area != area { self.share = Share::new(area, self.canvas.as_ref().and_then(|c| c.pool()).map_or(4, |p| p.size())); }
        self.area = area;
        self.pace.forget();
    }

    /// One round: everything that happened, then a picture. Returns the time until the next one.
    fn round(&mut self) -> Result<Duration, String> {
        if let Some(c) = &mut self.canvas { c.ready(); }
        let begin = Instant::now();
        let real = (begin - self.last).as_secs_f32();
        if let Some(c) = &self.canvas { c.save(self.saving()); }
        self.last = begin;
        self.tardy = begin.saturating_duration_since(self.next).as_secs_f32() * 1000.0;
        let dt = real.min(0.1);
        self.filed(false);
        self.step(dt);
        self.log.laps[0] += begin.elapsed().as_secs_f32() * 1000.0;
        let filed = self.log.laps[5];
        let new = if self.hidden && self.keep.is_none() { false } else { self.draw(dt)? };
        self.ui.input.next_frame();
        let silent = self.hidden || self.set.idle_mute && !self.focused;
        self.sound.turn(&self.stage, &self.set, sound::Now { paused: self.paused || (self.playing && self.menu.top().is_some()), silent, ticks: &self.ui.ticks }, dt);
        self.ui.ticks.clear();
        let work = begin.elapsed().as_secs_f32() * 1000.0;
        self.lately += real;
        if new {
            let since = std::mem::take(&mut self.lately);
            if self.canvas.as_ref().is_some_and(|c| c.card()) { self.adapt_card(since); }
            // Writing a screenshot to the disk says nothing about the next picture, and neither does a picture without a new world.
            else if !self.canvas.as_ref().is_some_and(|c| c.glanced) { self.adapt(work - (self.log.laps[5] - filed), dt); }
        }
        // Pictures are counted over half a second.
        self.count += new as u32; self.since += real;
        if self.since >= 0.5 { self.fps = self.count as f32 / self.since; self.count = 0; self.since = 0.0; }
        self.note(real, work, new);
        if self.leaving.is_some_and(|t| t.elapsed().as_secs() > 20) { self.exit = true; }
        // A still picture is checked less often; a hidden window hardly ever.
        let every = if self.hidden { 0.1 } else { 1.0 / self.wanted_fps().min(if new || self.quiet < 1.0 { 1e4 } else { 24.0 }) };
        let every = Duration::from_secs_f32(every);
        self.next = (self.next + every).max(Instant::now().checked_sub(every).unwrap_or(begin));
        if new { if let Some(c) = &mut self.canvas { c.rest(&self.stage, self.next); } }
        Ok(self.next.saturating_duration_since(Instant::now()))
    }

    // ---- without a window ----------------------------------------------------------------------------------------

    fn run_blind(&mut self) -> Result<(), String> {
        self.open_canvas()?;
        self.ui.input.inside = true;
        while !self.exit { let d = self.round()?; std::thread::sleep(d); }
        self.finish();
        Ok(())
    }
    fn finish(&mut self) { self.filed(true); self.remember_place(self.mode); self.write_down(); }

    // ---- script --------------------------------------------------------------------------------------------------

    fn play_script(&mut self, dt: f32) {
        // First the movements of the last command, one for every picture, as a hand would make them.
        if !self.puppet.is_empty() {
            match &mut self.puppet[0] {
                Puppet::Move(p) => { self.ui.input.mouse = *p; self.ui.input.inside = true; self.quiet = 0.0; self.puppet.remove(0); }
                Puppet::Press(b) => { let b = *b; self.puppet.remove(0); self.button(b, true); }
                Puppet::Release(b) => { let b = *b; self.puppet.remove(0); self.button(b, false); }
                Puppet::Glide(a, b, t, len) => { *t += dt; let k = (*t / *len).min(1.0); self.ui.input.mouse = a.lerp(*b, k); self.ui.input.inside = true; self.quiet = 0.0; if k >= 1.0 { self.puppet.remove(0); } }
                Puppet::Pause => { self.puppet.remove(0); }
            }
            return;
        }
        if self.picture.is_some() || self.filing.is_some() || self.keep.is_some() { return; }
        // A script waits for a new world to be ready, unless its first years are passing and the player could go in at once.
        if (self.waiting || self.stage.parcel.is_none()) && self.passing().is_none() { return; }
        let year = self.stage.year();
        let Some(c) = self.script.as_mut().and_then(|s| s.next(dt, year)) else { return };
        println!("> {}", c.join(" "));
        let num = |i: usize| c.get(i).and_then(|v| v.parse::<f32>().ok());
        let xy = |i: usize| Some(vec2(num(i)?, num(i + 1)?));
        let word = |i: usize| c.get(i).map(String::as_str).unwrap_or("");
        let button = |s: &str| match s { "right" => 1, "middle" => 2, _ => 0 };
        let power = |s: &str| { let p = Power::ALL.iter().copied().find(|p| format!("{p:?}").eq_ignore_ascii_case(s)); if p.is_none() { println!("no power called {s}"); } p };
        let mut towns: Vec<(u32, Vec2, mundarium_sim::util::Id)> = self.stage.frame().map(|f| f.towns.iter().map(|t| (t.people, t.pos, t.id)).collect()).unwrap_or_default();
        towns.sort_by_key(|t| std::cmp::Reverse(t.0));
        match word(0) {
            "wait" => if let Some(s) = &mut self.script { s.wait = num(1).unwrap_or(1.0); },
            "until" => if let Some(s) = &mut self.script { s.until = Some(num(1).unwrap_or(0.0) as u32); },
            "move" => if let Some(p) = xy(1) { self.puppet.push(Puppet::Move(p)); },
            "click" => if let Some(p) = xy(1) { let b = button(word(3)); self.puppet = vec![Puppet::Move(p), Puppet::Pause, Puppet::Press(b), Puppet::Pause, Puppet::Release(b)]; },
            "drag" => if let (Some(a), Some(z)) = (xy(1), xy(3)) { let b = button(word(5)); self.puppet = vec![Puppet::Move(a), Puppet::Pause, Puppet::Press(b), Puppet::Glide(a, z, 0.0, num(6).unwrap_or(0.5)), Puppet::Pause, Puppet::Release(b)]; },
            "wheel" => if let Some(p) = xy(1) { self.ui.input.mouse = p; self.ui.input.inside = true; self.ui.input.wheel += num(3).unwrap_or(1.0); self.quiet = 0.0; self.idle = 0.0; },
            "key" => if let (true, Some(e)) = (self.ui.focus != 0, Edit::named(word(1))) { self.ui.input.edit.push(e); } else if word(1) == "Escape" { self.key(KeyCode::Escape, true, false); } else if let Some(k) = crate::keys::code(word(1)) { self.key(k, true, false); self.held.remove(&k); } else { println!("no key called {}", word(1)); },
            "text" => self.ui.input.text += &c[1..].join(" "),
            "shot" => self.picture = Some((PathBuf::from(word(1)), word(2) != "clean")),
            "size" => if let (Some(w), Some(h)) = (num(1), num(2)) { if let Some(x) = &self.window { let _ = x.request_inner_size(PhysicalSize::new(w as u32, h as u32)); } else if let Some(x) = &mut self.canvas { x.resize(w as u32, h as u32); self.stale = true; } },
            "speed" => { let i = num(1).unwrap_or(1.0) as usize; self.paused = i == 0; self.speed = i.max(1) - 1; }
            "look" => if let (Some(p), Some(d)) = (xy(1), num(3)) { self.watch(false); let cam = Camera { at: p, dist: d, yaw: num(4).unwrap_or(0.0), tilt: 0.0, ..self.stage.cam }; self.stage.flight = None; self.stage.cam = cam; self.stage.want = cam; },
            "fly" => if let (Some(p), Some(d)) = (xy(1), num(3)) { self.watch(false); self.stage.fly(p, d, num(4).unwrap_or(0.0), 1.0); },
            "town" => if let Some(x) = towns.get(num(1).unwrap_or(0.0) as usize) { self.watch(false); let cam = Camera { at: x.1, dist: num(2).unwrap_or(45.0), yaw: num(3).unwrap_or(0.0), tilt: 0.0, ..self.stage.cam }; self.stage.flight = None; self.stage.cam = cam; self.stage.want = cam; self.hud.select(Focus::Town(x.2)); },
            "state" => { let f = self.stage.frame().and_then(|f| { let mut v: Vec<_> = f.states.iter().collect(); v.sort_by_key(|s| std::cmp::Reverse(s.people)); v.get(num(1).unwrap_or(0.0) as usize).map(|s| s.id) }); if let Some(i) = f { self.hud.select(Focus::State(i)); } }
            "airship" => { let f = self.stage.frame().and_then(|f| f.airships.get(num(1).unwrap_or(0.0) as usize).map(|a| (a.id, a.pos))); if let Some((i, at)) = f {
                self.watch(false);
                let cam = Camera { at, dist: num(2).unwrap_or(24.0), yaw: num(3).unwrap_or(0.0), tilt: 0.0, chest: self.stage.lofty(Focus::Airship(i)), ..self.stage.cam };
                (self.stage.flight, self.stage.cam, self.stage.want) = (None, cam, cam);
                self.hud.select(Focus::Airship(i));
                self.wish(Wish::Select(Focus::Airship(i)));
                self.following = true;
            } }
            "person" => { let at = self.stage.cam.at; let f = self.stage.frame().and_then(|f| f.people.iter().min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at))).map(|p| p.id)); if let Some(i) = f { self.hud.select(Focus::Person(i)); } }
            "building" => { let at = self.stage.cam.at; let f = self.stage.frame().and_then(|f| f.buildings.iter().filter(|b| word(1).is_empty() || format!("{:?}", b.kind).eq_ignore_ascii_case(word(1))).min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at))).map(|p| (p.id, p.pos)));
                // With a distance the camera goes there instead of asking about it.
                match (f, num(2)) { (Some((_, p)), Some(d)) => { self.watch(false); let cam = Camera { at: p, dist: d, yaw: num(3).unwrap_or(0.0), tilt: 0.0, ..self.stage.cam }; self.stage.flight = None; self.stage.cam = cam; self.stage.want = cam; } (Some((i, _)), None) => self.hud.select(Focus::Building(i)), _ => {} } }
            "cast" => if let (Some(p), Some(at)) = (power(word(1)), xy(2)) { let to = xy(5).unwrap_or(at); self.link.send(Cmd::Cast { power: p, pos: at, to, size: num(4).unwrap_or(1.0) as u8 }); },
            "casttown" => if let (Some(p), Some(x)) = (power(word(1)), towns.get(num(2).unwrap_or(0.0) as usize)) { self.link.send(Cmd::Cast { power: p, pos: x.1, to: x.1 + Vec2::X * 9.0, size: num(3).unwrap_or(1.0) as u8 }); },
            "observe" => self.watch(word(1) != "off"),
            "focus" => { self.pinned = true; self.focused = word(1) != "off"; }
            "new" => { let mut cfg = WorldCfg::default(); cfg.map.seed = num(1).unwrap_or(1.0) as u64; if let Some(s) = num(2) { cfg.map.size = s as u16; } cfg.name = world_name(cfg.map.seed); self.order(Order::Start(Box::new(cfg), num(3).unwrap_or(0.0) as u32)); }
            // A world opened with a pause stays exactly as it was saved.
            "load" => { self.order(Order::Load(PathBuf::from(word(1)))); self.paused = word(2) == "paused"; }
            "lose" => if let Some(c) = &self.canvas { c.lose(); },
            "waste" => if let Some(c) = &mut self.canvas { c.waste(); },
            "crash" => panic!("on purpose"),
            "print" => self.link.send(Cmd::Print),
            "day" => self.link.send(Cmd::Day(num(1).unwrap_or(0.5))),
            "save" => { if !word(1).is_empty() { self.file = Some(PathBuf::from(word(1))); } self.keep = Some(Keep::Manual); }
            "name" => { self.name = c[1..].join(" "); self.stage.cfg.name = self.name.clone(); }
            "set" => {
                // Values are written as in the settings file; a word on its own needs no quotes.
                let value = c[2..].join(" ");
                let table = format!("{} = {value}", word(1)).parse::<toml::Table>().or_else(|_| format!("{} = {value:?}", word(1)).parse::<toml::Table>());
                let set = toml::Value::try_from(&self.set).ok().and_then(|v| match v { toml::Value::Table(t) => Some(t), _ => None }).zip(table.ok()).filter(|(all, new)| new.keys().all(|k| all.contains_key(k) || ["lang", "monitor", "place", "mini_place"].contains(&k.as_str())));
                match set.map(|(mut all, new)| { all.extend(new); toml::Value::Table(all).try_into::<Settings>() }) { Some(Ok(v)) => { self.set = v; story::set_lang(self.set.language()); } _ => println!("cannot set {} to {value}", word(1)) }
            }
            "say" => { let f = self.stage.frame(); let rate = self.stage.parcel.as_ref().map_or(0.0, |p| p.rate); println!("year {} season {:.2} day {:.2} flash {:.2} people {} towns {} states {} wars {} at {:.1} {:.1} dist {:.1} fps {:.1} steps {rate:.1}/s work {:.1} ms sharpness {:.2} drawn by {} sound {} caption {:?}", year + 1, self.stage.env.season, self.stage.env.day, self.stage.env.flash, f.map_or(0, |f| f.total), f.map_or(0, |f| f.towns.len()), f.map_or(0, |f| f.states.len()), f.map_or(0, |f| f.wars.len()), self.stage.cam.at.x, self.stage.cam.at.y, self.stage.cam.dist, self.fps, self.share.work(), self.fineness(), self.canvas.as_ref().map_or("nobody", |c| &c.name), if self.sound.alive() { "on" } else { "off" }, self.director.caption().filter(|_| self.observer).map(|c| format!("{} | {}", c.title, c.text))); }
            "quit" => self.leave(),
            other => println!("unknown command: {other}"),
        }
    }

    /// Numbers for long tests: one line every ten seconds.
    fn note(&mut self, real: f32, work: f32, new: bool) {
        use std::io::Write;
        let sharp = self.fineness();
        let (done, rest, flaws) = self.canvas.as_ref().and_then(|c| c.times()).map_or(([0; 4], 0.0, [0; 4]), |t| (t.done, t.rest, t.flaws));
        let waves = self.canvas.as_ref().map_or([0; 3], Canvas::waves);
        let light = self.canvas.as_ref().is_some_and(|c| c.glanced);
        let kept = if self.log.age + real < 10.0 { [0.0; 5] } else { self.canvas.as_ref().map_or([0.0; 5], Canvas::kept) };
        let l = &mut self.log;
        let Some(f) = &mut l.file else { return };
        l.frames.push(real * 1000.0);
        if new { l.work.push(work); l.pictures += 1; if light { l.glances += 1; l.light += work; } }
        l.age += real; l.total += real;
        if l.age < 10.0 { return; }
        let part = |v: &mut Vec<f32>, q: f32| -> f32 { if v.is_empty() { return 0.0; } v.sort_unstable_by(f32::total_cmp); v[((v.len() - 1) as f32 * q) as usize] };
        let n = l.frames.len();
        let (p50, p95, p99, top) = (part(&mut l.frames, 0.5), part(&mut l.frames, 0.95), part(&mut l.frames, 0.99), part(&mut l.frames, 1.0));
        let (w50, w95) = (part(&mut l.work, 0.5), part(&mut l.work, 0.95));
        let (cost, rate, people, year) = self.stage.parcel.as_ref().map_or((0.0, 0.0, 0, 0), |p| (p.cost, p.rate, p.frame.total, p.frame.tick / YEAR + 1));
        let share = |i: usize| flaws[i].saturating_sub(l.flaws[i]) as f32 / l.pictures.max(1) as f32;
        let _ = writeln!(f, "t={:.0} fps={:.1} frame50={p50:.1} frame95={p95:.1} frame99={p99:.1} worst={top:.1} work50={w50:.1} work95={w95:.1} sharpness={:.2} rss_mb={:.1} kept_mb={} people={people} year={year} tick_ms={cost:.2} ticks_per_s={rate:.1} pictures_per_s={:.1} glances={:.2} glance_ms={:.1} laps={} draw={} soft={} background_per_s={} rest={:.2} old_light={:.2} blurred={:.2} odd_squares={:.3} late_season={:.2} waves={} triangles={} weaving={}", l.total, n as f32 / l.age, sharp, memory(), list(&kept, 1), l.pictures as f32 / l.age, l.glances as f32 / l.pictures.max(1) as f32, l.light / l.glances.max(1) as f32, list(&l.laps, n), list(&l.draw, l.pictures as usize), list(&l.soft, l.pictures as usize), list(&done.iter().zip(l.done).map(|(a, b)| a.saturating_sub(b) as f32).collect::<Vec<_>>(), 10), (rest - l.rest) / l.pictures.max(1) as f32, share(0), share(1), share(2), share(3), { let n = |i: usize| waves[i].saturating_sub(l.waves[i]); format!("{}/{}/{}", n(0), n(1) / n(0).max(1), n(2)) }, l.tris / (l.pictures as usize).max(1), list(&l.weave, l.pictures as usize));
        l.done = done; l.rest = rest; l.flaws = flaws; l.waves = waves; l.tris = 0;
        l.frames.clear(); l.work.clear(); l.age = 0.0; l.pictures = 0; l.glances = 0; l.light = 0.0; l.laps = [0.0; 6]; l.draw = [0.0; 4]; l.soft = [0.0; 11]; l.weave = [0.0; 5];
    }
}
/// Four fifths of a screen, never wider than a film and with room for the title and the taskbar.
fn first_size(screen: (u32, u32)) -> (u32, u32) {
    let (w, h) = (screen.0 as f32, screen.1 as f32);
    let tall = (h * 0.8).min(h - 110.0).max(360.0);
    let wide = (w * 0.8).min(tall * 16.0 / 9.0).max(640.0);
    // Phone-shaped screens get a window that is not a tower.
    (wide.round() as u32, tall.min(wide * 0.75).round() as u32)
}
fn list(v: &[f32], n: usize) -> String { v.iter().map(|v| format!("{:.2}", v / n.max(1) as f32)).collect::<Vec<_>>().join("/") }
/// Megabytes in use by this process.
#[cfg(windows)]
fn memory() -> f32 {
    #[repr(C)]
    #[derive(Default)]
    struct Use { bytes: u32, faults: u32, top: usize, now: usize, pools: [usize; 4], paged: usize, paged_top: usize }
    unsafe extern "system" { fn GetCurrentProcess() -> *mut std::ffi::c_void; fn K32GetProcessMemoryInfo(process: *mut std::ffi::c_void, out: *mut Use, bytes: u32) -> i32; }
    let mut u = Use { bytes: size_of::<Use>() as u32, ..Default::default() };
    // SAFETY: the system fills a record of the size it is told.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut u, u.bytes) } == 0 { return 0.0; }
    u.now as f32 / 1048576.0
}
/// Megabytes in use by this process.
#[cfg(not(windows))]
fn memory() -> f32 { std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1).and_then(|v| v.parse::<f32>().ok())).map_or(0.0, |p| p * 4096.0 / 1048576.0) }

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() { return; }
        if let Err(e) = self.open_window(el) { eprintln!("Mundarium: {e}"); self.exit = true; el.exit(); }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        match e {
            WindowEvent::CloseRequested => { if !self.playing { self.exit = true; el.exit(); } else { self.leave(); } }
            WindowEvent::Resized(s) => { if s.width > 0 && s.height > 0 { if let Some(c) = &mut self.canvas { c.resize(s.width, s.height); } self.stale = true; self.resharpen((s.width, s.height)); } self.hidden = s.width == 0 || s.height == 0; }
            WindowEvent::Occluded(o) => { self.hidden = o; self.stale = true; }
            WindowEvent::Focused(f) => { if !self.pinned { self.focused = f; } if !f { self.held.clear(); self.ui.input.down = [false; 3]; self.shift = false; } self.next = Instant::now(); }
            WindowEvent::RedrawRequested => { self.stale = true; }
            WindowEvent::CursorMoved { position, .. } => { let p = vec2(position.x as f32, position.y as f32); if p.distance(self.ui.input.mouse) > 1.5 { self.quiet = 0.0; self.idle = self.idle.min(self.set.observer as f32 * 0.5); } self.ui.input.mouse = p; self.ui.input.inside = true; }
            WindowEvent::CursorEntered { .. } => self.ui.input.inside = true,
            WindowEvent::CursorLeft { .. } => self.ui.input.inside = false,
            WindowEvent::MouseWheel { delta, .. } => { self.ui.input.wheel += match delta { MouseScrollDelta::LineDelta(_, y) => y, MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0 }; self.idle = 0.0; self.quiet = 0.0; }
            WindowEvent::MouseInput { state, button, .. } => { let b = match button { MouseButton::Left => 0, MouseButton::Right => 1, MouseButton::Middle => 2, _ => return }; self.button(b, state == ElementState::Pressed); }
            WindowEvent::ModifiersChanged(m) => self.shift = m.state().shift_key(),
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } => {
                let down = event.state == ElementState::Pressed;
                if down && self.ui.focus != 0 {
                    let edit = if let Key::Named(n) = &event.logical_key { Edit::named(&format!("{n:?}")) } else { None };
                    if let Some(e) = edit { self.ui.input.edit.push(e); } else if let Some(t) = &event.text { self.ui.input.text += t; }
                    self.idle = 0.0;
                    return;
                }
                if let PhysicalKey::Code(c) = event.physical_key { self.key(c, down, event.repeat); }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        if self.canvas.is_none() { if self.exit { el.exit(); } return; }
        if Instant::now() < self.next && !self.exit { el.set_control_flow(ControlFlow::WaitUntil(self.next)); return; }
        match self.round() {
            Ok(d) => el.set_control_flow(if d.is_zero() { ControlFlow::Poll } else { ControlFlow::WaitUntil(self.next) }),
            Err(e) => { eprintln!("Mundarium: {e}"); self.exit = true; }
        }
        if self.exit { self.finish(); el.exit(); }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_window_fits_every_screen() {
        for (screen, want) in [((1920, 1080), (1536, 864)), ((3840, 2160), (3072, 1728)), ((1366, 768), (1092, 614)), ((3440, 1440), (2048, 1152)), ((1080, 1920), (864, 648)), ((1024, 768), (819, 614))] {
            let s = super::first_size(screen);
            assert_eq!(s, want, "on a screen of {screen:?}");
            assert!(s.0 <= screen.0 && s.1 + 100 <= screen.1, "{s:?} does not fit {screen:?}");
        }
    }
    /// The world behind the title is an ordinary save; a change of the format must not leave the game without it.
    #[test]
    fn the_world_behind_the_title_opens() {
        let (head, mut w) = mundarium_sim::save::read(&mut &super::DEMO[..]).expect("assets/demo.mun does not fit the save format");
        assert!(w.people.len() > 300 && w.towns.len() > 6, "{} people in {} towns", w.people.len(), w.towns.len());
        assert_eq!(head.people as usize, w.people.len());
        for _ in 0..50 { w.tick(); }
    }
}
