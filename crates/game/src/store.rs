//! Files of the player: settings, saved worlds and pictures.
use crate::keys::Keys;
use crate::story::Lang;
use mundarium_sim::save::{self, Header};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer { #[default] Auto, Card, Processor }
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Window, Full, Mini }

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Chosen by the player; otherwise the language of the system decides.
    pub lang: Option<Lang>,
    pub renderer: Renderer,
    /// 0 plain, 1 balanced, 2 fine, 3 finest.
    pub quality: u8,
    /// Share of the window's resolution at which the world is drawn.
    pub sharpness: f32,
    /// Lowers the resolution by itself when frames take too long.
    pub adapt: bool,
    pub vsync: bool,
    /// Pictures per second, 0 without limit.
    pub fps: u32,
    /// Size of the interface, 0 fits the window.
    pub ui: f32,
    pub names: bool,
    pub shake: bool,
    pub mode: Mode,
    pub monitor: String,
    pub on_top: bool,
    pub size: [u32; 2], pub place: Option<[i32; 2]>,
    pub mini_size: [u32; 2], pub mini_place: Option<[i32; 2]>,
    /// Pictures per second while another window is in use, 0 as many as always.
    pub idle_fps: u32,
    pub idle_mute: bool,
    pub volume: f32, pub music: f32, pub ambience: f32, pub effects: f32,
    pub pan: f32, pub zoom: f32, pub edge: bool,
    pub keys: Keys,
    /// Minutes between automatic saves, 0 never.
    pub autosave: u32,
    /// Seconds without a touch after which the camera starts to wander by itself, 0 never.
    pub observer: u32,
    /// The observer lets time run faster when little happens.
    pub tempo: bool,
    /// Go straight into the last world.
    pub resume: bool,
    pub hints: bool,
    /// Lessons already learnt, one bit each.
    pub learnt: u32,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: None, renderer: Renderer::Auto, quality: 2, sharpness: 1.0, adapt: true, vsync: true, fps: 60, ui: 0.0, names: true, shake: true, mode: Mode::Window, monitor: String::new(), on_top: false, size: [1440, 810], place: None, mini_size: [480, 270], mini_place: None,
            idle_fps: 24, idle_mute: false, volume: 0.8, music: 0.55, ambience: 0.7, effects: 0.8, pan: 1.0, zoom: 1.0, edge: false, keys: Keys::default(), autosave: 5, observer: 90, tempo: true, resume: false, hints: true, learnt: 0,
        }
    }
}
impl Settings {
    pub fn language(&self) -> Lang { self.lang.unwrap_or_else(|| if sys_locale::get_locale().is_some_and(|l| l.to_lowercase().starts_with("pl")) { Lang::Pl } else { Lang::En }) }
    /// As they should be written down when the game was started with the renderer `asked`, which is meant for this time only,
    /// while the file said `own`.
    pub fn lasting(&self, asked: Option<Renderer>, own: Renderer) -> Settings { Settings { renderer: if asked == Some(self.renderer) { own } else { self.renderer }, ..self.clone() } }
    /// Repairs values that a careless hand may have written into the file.
    fn sane(mut self) -> Self {
        self.quality = self.quality.min(3);
        self.sharpness = self.sharpness.clamp(0.4, 1.0);
        if self.fps != 0 { self.fps = self.fps.clamp(10, 1000); }
        if self.idle_fps != 0 { self.idle_fps = self.idle_fps.clamp(1, 240); }
        if self.ui != 0.0 { self.ui = self.ui.clamp(0.6, 3.0); }
        for v in [&mut self.volume, &mut self.music, &mut self.ambience, &mut self.effects] { *v = v.clamp(0.0, 1.0); }
        for v in [&mut self.pan, &mut self.zoom] { *v = v.clamp(0.2, 3.0); }
        self.size = [self.size[0].clamp(640, 16384), self.size[1].clamp(360, 16384)];
        self.mini_size = [self.mini_size[0].clamp(240, 4096), self.mini_size[1].clamp(135, 4096)];
        self.keys.complete();
        self
    }
}

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// The folder where programs of this system keep the things of their users.
fn usual_place() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(windows) { var("APPDATA").map(|d| d.join("Mundarium")) }
    else if cfg!(target_os = "macos") { var("HOME").map(|d| d.join("Library/Application Support/Mundarium")) }
    else { var("XDG_DATA_HOME").or_else(|| var("HOME").map(|d| d.join(".local/share"))).map(|d| d.join("mundarium")) }
}

pub struct Store { pub root: PathBuf }
#[derive(Clone, Debug)]
pub struct Entry { pub path: PathBuf, pub head: Result<Header, String>, pub bytes: u64 }

impl Store {
    /// The folder given on the command line, next to a portable copy, or the usual place of the system.
    pub fn open(given: Option<PathBuf>) -> Store {
        let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).filter(|d| d.join("portable.txt").exists()).map(|d| d.join("data"));
        let root = given.or(beside).or_else(usual_place).unwrap_or_else(|| PathBuf::from("mundarium-data"));
        let _ = std::fs::create_dir_all(root.join("saves"));
        Store { root }
    }
    pub fn load(&self) -> Settings { std::fs::read_to_string(self.root.join("settings.toml")).ok().and_then(|s| toml::from_str::<Settings>(&s).ok()).unwrap_or_default().sane() }
    pub fn keep(&self, s: &Settings) { if let Ok(t) = toml::to_string_pretty(s) { let p = self.root.join("settings.toml"); let tmp = p.with_extension("part"); if std::fs::write(&tmp, t).is_ok() { let _ = std::fs::rename(&tmp, p); } } }

    pub fn saves(&self) -> Vec<Entry> {
        let mut v: Vec<Entry> = std::fs::read_dir(self.root.join("saves")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "mun")).map(|path| {
            let head = std::fs::File::open(&path).map_err(|e| e.to_string()).and_then(|f| save::read_header(&mut std::io::BufReader::new(f)).map_err(|e| e.to_string()));
            Entry { bytes: std::fs::metadata(&path).map_or(0, |m| m.len()), head, path }
        }).collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.head.as_ref().map_or(0, |h| h.saved_at)));
        v
    }
    pub fn newest(&self) -> Option<PathBuf> { self.saves().into_iter().find(|e| e.head.is_ok()).map(|e| e.path) }
    pub fn remove(&self, p: &Path) { if p.starts_with(&self.root) { let _ = std::fs::remove_file(p); } }
    /// Name for a new file of this world.
    pub fn save_path(&self, name: &str, stamp: u64) -> PathBuf { self.root.join("saves").join(format!("{}-{stamp}.mun", slug(name))) }
    /// Where saving again puts a world that was opened from `path`: nowhere yet for automatic saves, which take turns, and
    /// for files from elsewhere, which would be missing on the list of worlds.
    pub fn own(&self, path: &std::path::Path) -> Option<PathBuf> {
        let inside = path.parent().and_then(|d| d.canonicalize().ok()).is_some_and(|d| self.root.join("saves").canonicalize().is_ok_and(|s| s == d));
        (inside && !path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("auto-"))).then(|| path.to_path_buf())
    }
    /// Automatic saves take turns in three places, so that the last one is never the only one. Two worlds may bear the same name,
    /// and neither must take the places of the other.
    pub fn auto_path(&self, name: &str, seed: u64) -> PathBuf { self.auto_path_beside(name, seed, None) }
    /// The same, but never `spared`: whoever goes back to an automatic save must not find it overwritten by the world just left.
    pub fn auto_path_beside(&self, name: &str, seed: u64, spared: Option<&Path>) -> PathBuf {
        let at = |i: usize| self.root.join("saves").join(format!("auto-{}-{seed:x}-{i}.mun", slug(name)));
        let age = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        let spared = spared.and_then(|p| p.canonicalize().ok());
        (1..=3).map(at).filter(|p| spared.is_none() || p.canonicalize().ok() != spared).min_by_key(age).unwrap()
    }
    pub fn picture_path(&self, stamp: u64) -> PathBuf { let d = self.root.join("pictures"); let _ = std::fs::create_dir_all(&d); d.join(format!("mundarium-{stamp}.png")) }
}
/// Letters and digits only, so that every system accepts the file name.
fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', c => c };
        if c.is_ascii_alphanumeric() { o.push(c); } else if !o.ends_with('-') && !o.is_empty() { o.push('-'); }
        if o.len() >= 40 { break; }
    }
    let o = o.trim_end_matches('-').to_string();
    if o.is_empty() { "world".into() } else { o }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(n: &str) -> Store { let d = std::env::temp_dir().join(format!("mundarium-store-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); Store::open(Some(d)) }
    #[test]
    fn settings_survive_and_damage_is_forgiven() {
        let s = temp("a");
        let mut v = s.load();
        assert_eq!(v, Settings::default().sane());
        v.quality = 1; v.lang = Some(Lang::En); v.monitor = "HDMI \"2\"".into(); v.mini_place = Some([-1200, 40]);
        s.keep(&v);
        assert_eq!(s.load(), v);
        std::fs::write(s.root.join("settings.toml"), "quality = 9\nvolume = -4.0\nnew_thing = true\n").unwrap();
        let w = s.load();
        assert_eq!((w.quality, w.volume), (3, 0.0));
        std::fs::write(s.root.join("settings.toml"), "][").unwrap();
        assert_eq!(s.load(), Settings::default().sane());
        std::fs::remove_dir_all(&s.root).unwrap();
    }
    #[test]
    fn a_renderer_for_once_does_not_cost_the_settings() {
        let s = temp("d");
        let own = s.load().renderer;
        let asked = if own == Renderer::Processor { Renderer::Card } else { Renderer::Processor };
        // Started with --cpu or --gpu, then the player turns the hints off.
        let set = Settings { renderer: asked, hints: false, ..s.load() };
        s.keep(&set.lasting(Some(asked), own));
        assert_eq!((s.load().hints, s.load().renderer), (false, own));
        // Whoever chooses a renderer in the menu means it.
        s.keep(&Settings { renderer: Renderer::Auto, ..set.clone() }.lasting(Some(asked), own));
        assert_eq!(s.load().renderer, Renderer::Auto);
        s.keep(&set.lasting(None, own));
        assert_eq!(s.load().renderer, asked);
        std::fs::remove_dir_all(&s.root).unwrap();
    }
    #[test]
    fn worlds_from_elsewhere_get_a_place_of_their_own() {
        let s = temp("c");
        let (mine, auto, other) = (s.save_path("Świat", 5), s.auto_path("Świat", 9), s.root.join("other.mun"));
        for p in [&mine, &auto, &other] { std::fs::write(p, "x").unwrap(); }
        assert_eq!(s.own(&mine), Some(mine.clone()));
        assert_eq!((s.own(&auto), s.own(&other), s.own(std::path::Path::new("nowhere/x.mun"))), (None, None, None));
        std::fs::remove_dir_all(&s.root).unwrap();
    }
    #[test]
    fn automatic_saves_rotate() {
        let s = temp("b");
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..7 { let p = s.auto_path("Żółty Świat!", 26); std::fs::write(&p, "x").unwrap(); seen.insert(p); std::thread::sleep(std::time::Duration::from_millis(15)); }
        assert_eq!(seen.len(), 3);
        assert!(seen.iter().next().unwrap().ends_with("auto-zolty-swiat-1a-1.mun"));
        assert!(!seen.contains(&s.auto_path("Żółty Świat!", 27)), "another world of this name");
        // The oldest is next, unless it is the one that is being opened.
        let next = s.auto_path("Żółty Świat!", 26);
        let other = s.auto_path_beside("Żółty Świat!", 26, Some(&next));
        assert!(seen.contains(&next) && seen.contains(&other) && next != other, "{next:?} would be lost");
        assert_eq!(s.auto_path_beside("Żółty Świat!", 26, Some(&other)), next);
        assert_eq!(s.saves().len(), 3, "broken files are listed, so that they can be removed");
        assert!(s.newest().is_none());
        std::fs::remove_dir_all(&s.root).unwrap();
    }
}
