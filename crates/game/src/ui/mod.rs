//! A small immediate-mode interface in the style of museum labels: ink, ivory and brass.
pub mod icons;
pub mod paint;
pub mod soft;

use glam::{Vec2, vec2};
pub use icons::Icon;
pub use paint::{Col, Face, Paint, Rect, alpha, blend, rect, rgb};
use std::collections::HashMap;

// The palette of the interface.
pub const INK: Col = rgb(0x14161b);
pub const INK2: Col = rgb(0x1d2027);
pub const INK3: Col = rgb(0x2a2e37);
pub const IVORY: Col = rgb(0xf0e8d6);
pub const MUTED: Col = rgb(0xada692);
pub const FAINT: Col = rgb(0x7d786b);
pub const BRASS: Col = rgb(0xc9a35b);
pub const GOLD: Col = rgb(0xecd49a);
pub const RUST: Col = rgb(0xd9694a);
pub const MOSS: Col = rgb(0x93b67c);
pub const SEA: Col = rgb(0x74a9c2);
pub const VIOLET: Col = rgb(0xa48bc4);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align { Left, Mid, Right }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look { Brass, Plain, Quiet, Danger }
/// Small sounds asked for by the interface.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick { Hover, Press, Toggle, Refuse }

/// Keys that text fields and menus understand; everything else goes to the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edit { Back, Delete, Left, Right, Home, End, Enter, Escape }
impl Edit {
    /// By the name that the key has everywhere, in scripts as well.
    pub fn named(key: &str) -> Option<Edit> {
        Some(match key { "Backspace" => Edit::Back, "Delete" => Edit::Delete, "ArrowLeft" => Edit::Left, "ArrowRight" => Edit::Right, "Home" => Edit::Home, "End" => Edit::End, "Enter" => Edit::Enter, "Escape" => Edit::Escape, _ => return None })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub mouse: Vec2,
    /// False when the pointer has left the window.
    pub inside: bool,
    pub down: [bool; 3], pub pressed: [bool; 3], pub released: [bool; 3],
    pub wheel: f32,
    pub text: String,
    pub edit: Vec<Edit>,
}
impl Input { pub fn next_frame(&mut self) { self.pressed = [false; 3]; self.released = [false; 3]; self.wheel = 0.0; self.text.clear(); self.edit.clear(); } }

#[derive(Clone, Copy, Default)]
struct Scroll { at: f32, to: f32, len: f32 }
#[derive(Clone, Copy, Debug, Default)]
pub struct Touch { pub hover: bool, pub held: bool, pub click: bool, /** 0..1, follows the pointer smoothly. */ pub warm: f32 }

struct Tip { by: Rect, title: String, text: String, below: bool }

pub struct Ui {
    pub p: Paint,
    pub size: Vec2,
    /// Pixels per unit of the design.
    pub k: f32,
    pub input: Input,
    pub dt: f32,
    pub time: f32,
    hot: u64, next_hot: u64, active: u64,
    pub focus: u64,
    caret: usize,
    anim: HashMap<u64, f32>,
    scrolls: HashMap<u64, Scroll>,
    grab: f32,
    tip: Option<Tip>, tip_for: u64, tip_age: f32,
    pub ticks: Vec<Tick>,
    /// Where panels lie now, and where they lay in the last picture.
    panels: Vec<Rect>, covers: Vec<Rect>,
}
impl Default for Ui { fn default() -> Self { Self::new() } }

pub const fn id(s: &str, n: u64) -> u64 {
    let (b, mut h, mut i) = (s.as_bytes(), 0xcbf2_9ce4_8422_2325u64 ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15), 0);
    while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1; }
    h | 1
}

impl Ui {
    pub fn new() -> Ui { Ui { p: Paint::new(), size: vec2(1280.0, 720.0), k: 1.0, input: Input::default(), dt: 0.016, time: 0.0, hot: 0, next_hot: 0, active: 0, focus: 0, caret: 0, anim: HashMap::new(), scrolls: HashMap::new(), grab: 0.0, tip: None, tip_for: 0, tip_age: 0.0, ticks: vec![], panels: vec![], covers: vec![] } }
    #[inline] pub fn u(&self, v: f32) -> f32 { v * self.k }
    pub fn start(&mut self, size: Vec2, k: f32, dt: f32) {
        self.size = size; self.k = k; self.dt = dt; self.time += dt;
        self.hot = if self.input.inside || self.active != 0 { self.next_hot } else { 0 };
        self.next_hot = 0;
        self.tip = None;
        self.p.start(size.x, size.y);
        self.covers = std::mem::take(&mut self.panels);
        if self.input.pressed[0] && self.focus != 0 && self.hot != self.focus { self.focus = 0; }
    }
    pub fn finish(&mut self) {
        self.draw_tip();
        if !self.input.down[0] { self.active = 0; }
    }
    /// The pointer is over the interface, so the world must not react.
    pub fn over(&self) -> bool { self.hot != 0 || self.next_hot != 0 || self.active != 0 }
    pub fn screen(&self) -> Rect { rect(0.0, 0.0, self.size.x, self.size.y) }

    /// Smoothly follows a target; one value per number.
    pub fn ease(&mut self, id: u64, to: f32, speed: f32) -> f32 {
        let v = self.anim.entry(id).or_insert(to);
        *v += (to - *v) * (1.0 - (-self.dt * speed).exp());
        if (*v - to).abs() < 0.002 { *v = to; }
        *v
    }
    /// Like [`Ui::ease`], but a new value starts from zero.
    pub fn appear(&mut self, id: u64, to: f32, speed: f32) -> f32 { self.anim.entry(id).or_insert(0.0); self.ease(id, to, speed) }
    pub fn forget(&mut self, id: u64) { self.anim.remove(&id); self.scrolls.remove(&id); }

    /// Area that swallows the pointer.
    pub fn block(&mut self, r: Rect) { if r.cut(self.p.clip()).has(self.input.mouse) { self.next_hot = 1; } }
    pub fn touch(&mut self, id: u64, r: Rect) -> Touch {
        let inside = self.input.inside && r.cut(self.p.clip()).has(self.input.mouse);
        if inside && (self.active == 0 || self.active == id) { self.next_hot = id; }
        let hover = self.hot == id && inside;
        if hover && self.input.pressed[0] { self.active = id; }
        let held = self.active == id && self.input.down[0];
        let click = self.active == id && self.input.released[0] && inside;
        if hover && self.anim.get(&id).copied().unwrap_or(0.0) == 0.0 && self.active == 0 { self.ticks.push(Tick::Hover); }
        let warm = self.appear(id, if hover || held { 1.0 } else { 0.0 }, 16.0);
        Touch { hover, held, click, warm }
    }

    // Writing
    pub fn write(&mut self, r: Rect, f: Face, size: f32, c: Col, al: Align, s: &str) -> f32 { self.write_tracked(r, f, size, 0.0, c, al, s) }
    #[allow(clippy::too_many_arguments)]
    pub fn write_tracked(&mut self, r: Rect, f: Face, size: f32, track: f32, c: Col, al: Align, s: &str) -> f32 {
        let px = size * self.k;
        let w = if al == Align::Left { 0.0 } else { self.p.width(f, px, track, s) };
        let x = match al { Align::Left => r.x, Align::Mid => r.x + (r.w - w) * 0.5, Align::Right => r.right() - w };
        // Capitals are about 0.71 of the size tall; this puts their middle in the middle of the box.
        let y = r.y + r.h * 0.5 + px * 0.355;
        self.p.text(vec2(x, y), f, px, track, c, s) - x
    }
    /// Small capitals with air between them: headings of groups.
    pub fn caps(&mut self, r: Rect, size: f32, c: Col, al: Align, s: &str) -> f32 { let s = s.to_uppercase(); self.write_tracked(r, Face::Bold, size, 0.13, c, al, &s) }
    /// Wrapped text; returns its height.
    pub fn para(&mut self, r: Rect, f: Face, size: f32, c: Col, s: &str) -> f32 {
        let px = size * self.k;
        let lines = self.p.wrap(f, px, r.w, s);
        let lh = (px * 1.38).round();
        for (i, l) in lines.iter().enumerate() { self.write(rect(r.x, r.y + i as f32 * lh, r.w, lh), f, size, c, Align::Left, l); }
        lines.len() as f32 * lh
    }
    pub fn para_height(&mut self, w: f32, f: Face, size: f32, s: &str) -> f32 { let px = size * self.k; self.p.wrap(f, px, w, s).len() as f32 * (px * 1.38).round() }
    pub fn text_width(&mut self, f: Face, size: f32, s: &str) -> f32 { let px = size * self.k; self.p.width(f, px, 0.0, s) }

    // Surfaces
    pub fn panel(&mut self, r: Rect) { self.block(r); self.sheet(r, 0.94); }
    /// Whether a good part of this lies below a panel. What is written on the world would shine through it.
    pub fn covered(&self, r: Rect) -> bool { self.covers.iter().any(|c| { let o = c.cut(r); o.w * o.h > r.w * r.h * 0.25 }) }
    /// Dark glass with a brass rim. Nothing that is written on the world shines through it.
    pub fn sheet(&mut self, r: Rect, a: f32) { self.panels.push(r.cut(self.p.clip())); self.glass(r, a); }
    fn glass(&mut self, r: Rect, a: f32) {
        let rad = self.u(7.0);
        self.p.shadow(r.moved(0.0, self.u(3.0)), rad, self.u(14.0), [0, 0, 0, 120], r);
        self.p.grade(r, rad, alpha(rgb(0x20232b), a), alpha(rgb(0x15171c), a));
        self.p.outline(r, rad, 1.0f32.max(self.k.round()), alpha(BRASS, 0.42));
        let i = r.inset(rad, 0.0);
        self.p.fill(rect(i.x, r.y + self.k.round(), i.w, 1.0f32.max(self.k.round())), 0.0, alpha(IVORY, 0.07));
    }
    pub fn rule(&mut self, r: Rect) { let h = 1.0f32.max(self.k.round()); let w = r.w * 0.5; self.p.fill(rect(r.x, r.y, w * 2.0, h), 0.0, alpha(BRASS, 0.22)); }
    /// Brass plate with engraved letters.
    pub fn plate(&mut self, r: Rect) {
        let rad = self.u(4.0);
        self.p.shadow(r.moved(0.0, self.u(2.0)), rad, self.u(9.0), [0, 0, 0, 140], r);
        self.p.grade(r, rad, rgb(0xe3c98b), rgb(0xae8a4c));
        self.p.outline(r, rad, self.k.max(1.0), alpha(rgb(0x5d4522), 0.8));
        self.p.outline(r.grow(-self.u(2.5)), rad * 0.6, 1.0f32.max(self.k * 0.8), alpha(rgb(0x6e5328), 0.45));
    }

    // Controls
    pub fn button(&mut self, id: u64, r: Rect, look: Look, icon: Option<Icon>, s: &str) -> bool { self.button_if(id, r, look, icon, s, true) }
    pub fn button_if(&mut self, id: u64, r: Rect, look: Look, icon: Option<Icon>, s: &str, on: bool) -> bool {
        let t = if on { self.touch(id, r) } else { self.block(r); Touch::default() };
        let rad = self.u(5.0);
        let q = if t.held { r.moved(0.0, self.k) } else { r };
        let (mut text, w) = (IVORY, t.warm);
        match look {
            Look::Brass => { self.p.grade(q, rad, blend(rgb(0xd8b66f), rgb(0xf0d79c), w), blend(rgb(0xae8748), rgb(0xcaa25c), w)); self.p.outline(q, rad, self.k.max(1.0), alpha(rgb(0x4e3a1b), 0.7)); text = rgb(0x1a1509); }
            Look::Plain => { self.p.grade(q, rad, alpha(blend(INK3, rgb(0x4a4437), w), 0.95), alpha(blend(INK2, rgb(0x393326), w), 0.95)); self.p.outline(q, rad, self.k.max(1.0), alpha(BRASS, 0.35 + 0.45 * w)); }
            Look::Quiet => { if w > 0.0 { self.p.fill(q, rad, alpha(BRASS, 0.16 * w)); } text = blend(MUTED, IVORY, 0.35 + 0.65 * w); }
            Look::Danger => { self.p.grade(q, rad, alpha(blend(rgb(0x4a2a24), rgb(0x8c3e2c), w), 0.95), alpha(blend(rgb(0x371f1b), rgb(0x6e2f22), w), 0.95)); self.p.outline(q, rad, self.k.max(1.0), alpha(RUST, 0.5 + 0.4 * w)); }
        }
        if !on { text = alpha(text, 0.35); }
        let size = 14.5;
        let tw = self.text_width(Face::Bold, size, s);
        let iw = if icon.is_some() { self.u(18.0) } else { 0.0 };
        let gap = if icon.is_some() && !s.is_empty() { self.u(8.0) } else { 0.0 };
        let mut x = q.x + (q.w - tw - iw - gap) * 0.5;
        if let Some(i) = icon { self.p.icon(i, rect(x, q.y + (q.h - iw) * 0.5, iw, iw), text, if look == Look::Brass { text } else { alpha(BRASS, text[3] as f32 / 255.0) }); x += iw + gap; }
        self.write(rect(x, q.y, tw, q.h), Face::Bold, size, text, Align::Left, s);
        if t.click { self.ticks.push(Tick::Press); }
        t.click
    }
    /// Round button with an icon only; `on` keeps it lit.
    pub fn icon_button(&mut self, id: u64, r: Rect, icon: Icon, on: bool, tip: &str, hint: &str) -> bool {
        let t = self.touch(id, r);
        let lit = self.ease(id ^ 0x55, on as u8 as f32, 14.0);
        let rad = self.u(5.0);
        if t.warm + lit > 0.0 { self.p.fill(r, rad, alpha(BRASS, 0.16 * t.warm + 0.24 * lit)); }
        if lit > 0.0 { self.p.outline(r, rad, self.k.max(1.0), alpha(BRASS, 0.7 * lit)); }
        let i = r.centre(r.h * 0.62, r.h * 0.62).moved(0.0, if t.held { self.k } else { 0.0 });
        self.p.icon(icon, i, blend(blend(rgb(0xcfc7b4), IVORY, t.warm), GOLD, lit), blend(BRASS, GOLD, t.warm.max(lit)));
        if t.hover && !tip.is_empty() { self.tip(id, r, tip, hint, false); }
        if t.click { self.ticks.push(Tick::Press); }
        t.click
    }
    pub fn switch(&mut self, id: u64, r: Rect, v: &mut bool) -> bool {
        let t = self.touch(id, r);
        let (w, h) = (self.u(40.0), self.u(21.0));
        let q = rect(r.right() - w, r.y + (r.h - h) * 0.5, w, h);
        let k = self.ease(id ^ 0x77, *v as u8 as f32, 16.0);
        self.p.fill(q, h * 0.5, blend(rgb(0x0d0e12), rgb(0x8a6c36), k));
        self.p.outline(q, h * 0.5, self.k.max(1.0), alpha(BRASS, 0.4 + 0.4 * t.warm.max(k)));
        self.p.disc(vec2(q.x + h * 0.5 + (w - h) * k, q.y + h * 0.5), h * 0.5 - self.u(3.5), blend(MUTED, IVORY, k.max(t.warm)));
        if t.click { *v = !*v; self.ticks.push(Tick::Toggle); }
        t.click
    }
    /// Value from `lo` to `hi`; returns true while it is being changed.
    pub fn slider(&mut self, id: u64, r: Rect, v: &mut f32, lo: f32, hi: f32, step: f32) -> bool {
        let t = self.touch(id, r);
        let pad = self.u(8.0);
        let (x0, x1) = (r.x + pad, r.right() - pad);
        let old = *v;
        if t.held { let k = ((self.input.mouse.x - x0) / (x1 - x0)).clamp(0.0, 1.0); *v = lo + (hi - lo) * k; if step > 0.0 { *v = lo + ((*v - lo) / step).round() * step; } }
        if t.hover && self.input.wheel != 0.0 { let s = if step > 0.0 { step } else { (hi - lo) / 20.0 }; *v = (*v + s * self.input.wheel.signum()).clamp(lo, hi); self.input.wheel = 0.0; }
        let k = ((*v - lo) / (hi - lo)).clamp(0.0, 1.0);
        let y = r.mid().y;
        let h = self.u(4.0);
        self.p.fill(rect(x0, y - h * 0.5, x1 - x0, h), h * 0.5, rgb(0x0b0c0f));
        self.p.fill(rect(x0, y - h * 0.5, (x1 - x0) * k, h), h * 0.5, blend(rgb(0x9c7b3e), BRASS, t.warm));
        let c = vec2(x0 + (x1 - x0) * k, y);
        self.p.disc(c, self.u(7.5) + self.u(1.0) * t.warm, rgb(0x15171c));
        self.p.disc(c, self.u(6.0) + self.u(1.0) * t.warm, blend(BRASS, GOLD, t.warm));
        *v != old
    }
    /// A row of choices of which one is taken, or none if the one taken is in another row.
    pub fn choice(&mut self, id: u64, r: Rect, names: &[&str], v: &mut usize) -> bool {
        let rad = self.u(5.0);
        self.p.fill(r, rad, alpha(rgb(0x0b0c0f), 0.75));
        self.p.outline(r, rad, self.k.max(1.0), alpha(BRASS, 0.28));
        let w = r.w / names.len() as f32;
        let on = *v < names.len();
        let lit = self.ease(id ^ 0x98, on as u8 as f32, 18.0);
        // The mark slides within its row and appears where it is needed after it was gone.
        if on && lit < 0.35 { self.forget(id ^ 0x99); }
        let slide = if on { self.ease(id ^ 0x99, *v as f32, 18.0) } else { self.anim.get(&(id ^ 0x99)).copied().unwrap_or(0.0) };
        let q = rect(r.x + slide * w, r.y, w, r.h).grow(-self.u(2.0));
        if lit > 0.0 { self.p.grade(q, rad * 0.8, alpha(rgb(0x6d5730), lit), alpha(rgb(0x534222), lit)); }
        let mut changed = false;
        for (i, n) in names.iter().enumerate() {
            let c = rect(r.x + i as f32 * w, r.y, w, r.h);
            let t = self.touch(id.wrapping_add(i as u64 * 2 + 2), c);
            let s = self.p.fit(Face::Bold, 13.0 * self.k, w - self.u(8.0), n);
            self.write(c, Face::Bold, 13.0, if *v == i { IVORY } else { blend(MUTED, IVORY, t.warm) }, Align::Mid, &s);
            if t.click && *v != i { *v = i; changed = true; self.ticks.push(Tick::Toggle); }
        }
        changed
    }
    /// Line of text that can be edited. Returns true when Enter was pressed.
    pub fn field(&mut self, id: u64, r: Rect, s: &mut String, limit: usize, hint: &str) -> bool {
        let t = self.touch(id, r);
        let rad = self.u(5.0);
        let on = self.focus == id;
        self.p.fill(r, rad, alpha(rgb(0x0b0c0f), 0.85));
        self.p.outline(r, rad, self.k.max(1.0), alpha(if on { GOLD } else { BRASS }, if on { 0.9 } else { 0.3 + 0.4 * t.warm }));
        let mut done = false;
        let mut chars: Vec<char> = s.chars().collect();
        let px = 15.0 * self.k;
        let x = r.x + self.u(10.0);
        if t.hover && self.input.pressed[0] {
            self.focus = id;
            let m = self.input.mouse.x - x;
            self.caret = (0..=chars.len()).min_by_key(|&i| { let h: String = chars[..i].iter().collect(); (self.p.width(Face::Text, px, 0.0, &h) - m).abs() as i32 }).unwrap_or(0);
        }
        if self.focus == id {
            self.caret = self.caret.min(chars.len());
            for c in std::mem::take(&mut self.input.text).chars() { if !c.is_control() && chars.len() < limit { chars.insert(self.caret, c); self.caret += 1; } }
            for e in std::mem::take(&mut self.input.edit) {
                match e {
                    Edit::Back => if self.caret > 0 { self.caret -= 1; chars.remove(self.caret); },
                    Edit::Delete => if self.caret < chars.len() { chars.remove(self.caret); },
                    Edit::Left => self.caret = self.caret.saturating_sub(1), Edit::Right => self.caret = (self.caret + 1).min(chars.len()),
                    Edit::Home => self.caret = 0, Edit::End => self.caret = chars.len(),
                    Edit::Enter => { done = true; self.focus = 0; }
                    Edit::Escape => self.focus = 0,
                }
            }
            *s = chars.iter().collect();
        }
        self.p.push_clip(r.inset(self.u(6.0), 0.0));
        let c = rect(x, r.y, r.w - self.u(20.0), r.h);
        if s.is_empty() && !on { self.write(c, Face::Slant, 15.0, FAINT, Align::Left, hint); } else { self.write(c, Face::Text, 15.0, IVORY, Align::Left, s); }
        if on && (self.time * 1.6).fract() < 0.6 { let h: String = chars[..self.caret.min(chars.len())].iter().collect(); let cx = (x + self.p.width(Face::Text, px, 0.0, &h)).round(); self.p.fill(rect(cx, r.y + r.h * 0.24, self.k.max(1.0), r.h * 0.52), 0.0, GOLD); }
        self.p.pop_clip();
        done
    }

    /// Starts a list longer than its window; draw from the returned y and close with [`Ui::end_scroll`].
    pub fn begin_scroll(&mut self, id: u64, r: Rect) -> f32 {
        let mut s = self.scrolls.get(&id).copied().unwrap_or_default();
        if r.has(self.input.mouse) && self.input.wheel != 0.0 && self.input.inside && (self.hot != 0 || self.next_hot != 0) { s.to -= self.input.wheel * self.u(64.0); self.input.wheel = 0.0; }
        s.to = s.to.clamp(0.0, (s.len - r.h).max(0.0));
        s.at += (s.to - s.at) * (1.0 - (-self.dt * 18.0).exp());
        if (s.at - s.to).abs() < 0.5 { s.at = s.to; }
        self.scrolls.insert(id, s);
        self.p.push_clip(r);
        r.y - s.at.round()
    }
    pub fn end_scroll(&mut self, id: u64, r: Rect, end: f32) {
        self.p.pop_clip();
        let mut s = self.scrolls[&id];
        s.len = end - r.y + s.at.round();
        if s.len > r.h + 1.0 {
            let w = self.u(4.0);
            let track = rect(r.right() - w, r.y, w, r.h);
            let h = (r.h * r.h / s.len).max(self.u(24.0));
            let y = r.y + (r.h - h) * (s.at / (s.len - r.h)).clamp(0.0, 1.0);
            let t = self.touch(id ^ 0xbb, track.grow(self.u(4.0)));
            if t.hover && self.input.pressed[0] { self.grab = self.input.mouse.y - y; if self.grab < 0.0 || self.grab > h { self.grab = h * 0.5; } }
            if t.held { s.to = ((self.input.mouse.y - self.grab - r.y) / (r.h - h).max(1.0)).clamp(0.0, 1.0) * (s.len - r.h); s.at = s.to; }
            self.p.fill(rect(track.x, y, w, h), w * 0.5, alpha(BRASS, 0.35 + 0.4 * t.warm));
        }
        self.scrolls.insert(id, s);
    }
    /// Something was added at the top of a list: whoever has scrolled down goes on seeing the same.
    pub fn lengthen(&mut self, id: u64, by: f32) { if let Some(s) = self.scrolls.get_mut(&id) && s.to > 0.0 { s.to += by; s.at += by; s.len += by; } }

    /// Explains the thing under the pointer after a moment.
    pub fn tip(&mut self, id: u64, by: Rect, title: &str, text: &str, below: bool) {
        if self.tip_for != id { self.tip_for = id; self.tip_age = 0.0; }
        self.tip_age += self.dt;
        if self.tip_age > 0.32 && self.active == 0 { self.tip = Some(Tip { by, title: title.into(), text: text.into(), below }); }
    }
    fn draw_tip(&mut self) {
        let Some(t) = self.tip.take() else { if self.hot == 0 { self.tip_for = 0; } return };
        let pad = self.u(10.0);
        let max = self.u(270.0);
        let tw = self.text_width(Face::Bold, 14.0, &t.title);
        let w = if t.text.is_empty() { tw } else { let (lines, px) = (self.p.wrap(Face::Text, 13.0 * self.k, max, &t.text), 13.0 * self.k); lines.iter().map(|l| self.p.width(Face::Text, px, 0.0, l)).fold(tw, f32::max) };
        let th = self.u(18.0);
        let body = if t.text.is_empty() { 0.0 } else { self.para_height(w + 1.0, Face::Text, 13.0, &t.text) + self.u(3.0) };
        let (bw, bh) = (w + 2.0 * pad, th + body + pad * 1.5);
        let gap = self.u(8.0);
        let mut r = rect(t.by.mid().x - bw * 0.5, if t.below { t.by.bottom() + gap } else { t.by.y - gap - bh }, bw, bh);
        if r.y < gap { r.y = t.by.bottom() + gap; }
        if r.bottom() > self.size.y - gap { r.y = t.by.y - gap - bh; }
        r.x = r.x.clamp(gap, (self.size.x - bw - gap).max(gap)).round(); r.y = r.y.round();
        self.p.fade = ((self.tip_age - 0.32) * 8.0).clamp(0.0, 1.0);
        self.glass(r, 0.97);
        self.write(rect(r.x + pad, r.y + pad * 0.7, w, th), Face::Bold, 14.0, IVORY, Align::Left, &t.title);
        if !t.text.is_empty() { self.para(rect(r.x + pad, r.y + pad * 0.7 + th + self.u(3.0), w + 1.0, 0.0), Face::Text, 13.0, MUTED, &t.text); }
        self.p.fade = 1.0;
    }
}
