//! What the interface is made of: a list of simple shapes, letters and icons. Both renderers draw the same list.
use super::icons::{self, Icon};
use ab_glyph::{Font as _, FontRef, Glyph, Point, PxScale, ScaleFont};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
use std::collections::HashMap;

/// Colour with opacity, 0..255.
pub type Col = [u8; 4];
pub const fn rgb(c: u32) -> Col { [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255] }
pub fn alpha(c: Col, a: f32) -> Col { [c[0], c[1], c[2], (c[3] as f32 * a.clamp(0.0, 1.0)) as u8] }
pub fn blend(a: Col, b: Col, k: f32) -> Col { std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * k.clamp(0.0, 1.0)) as u8) }

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect { Rect { x, y, w, h } }
impl Rect {
    pub fn right(&self) -> f32 { self.x + self.w }
    pub fn bottom(&self) -> f32 { self.y + self.h }
    pub fn mid(&self) -> Vec2 { vec2(self.x + self.w * 0.5, self.y + self.h * 0.5) }
    pub fn has(&self, p: Vec2) -> bool { p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom() }
    pub fn grow(&self, d: f32) -> Rect { rect(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d) }
    pub fn inset(&self, dx: f32, dy: f32) -> Rect { rect(self.x + dx, self.y + dy, (self.w - 2.0 * dx).max(0.0), (self.h - 2.0 * dy).max(0.0)) }
    pub fn moved(&self, x: f32, y: f32) -> Rect { rect(self.x + x, self.y + y, self.w, self.h) }
    /// Takes a strip off one side and returns it.
    pub fn top(&mut self, h: f32) -> Rect { let r = rect(self.x, self.y, self.w, h); self.y += h; self.h -= h; r }
    pub fn low(&mut self, h: f32) -> Rect { self.h -= h; rect(self.x, self.y + self.h, self.w, h) }
    pub fn left(&mut self, w: f32) -> Rect { let r = rect(self.x, self.y, w, self.h); self.x += w; self.w -= w; r }
    pub fn far(&mut self, w: f32) -> Rect { self.w -= w; rect(self.x + self.w, self.y, w, self.h) }
    pub fn cut(&self, o: Rect) -> Rect { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); rect(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0)) }
    pub fn centre(&self, w: f32, h: f32) -> Rect { rect(self.x + (self.w - w) * 0.5, self.y + (self.h - h) * 0.5, w, h) }
}

/// Kinds of shapes. What `par` and `uv` mean depends on the kind.
pub mod kind {
    /// Rounded box with a vertical gradient. par: radius.
    pub const FILL: f32 = 0.0;
    /// Its outline. par: radius, width.
    pub const LINE: f32 = 1.0;
    /// Letter or icon; uv is a place in the picture of masks.
    pub const MASK: f32 = 2.0;
    /// Coloured picture; par: radius.
    pub const IMAGE: f32 = 3.0;
    /// Straight stroke from uv.xy to uv.zw. par: half of the width.
    pub const STROKE: f32 = 4.0;
    /// Part of a ring around uv.xy. par: radius, half of the width; uv.zw: start and length in turns.
    pub const ARC: f32 = 5.0;
    /// Soft shadow of a rounded box. par: radius, softness.
    pub const SHADOW: f32 = 6.0;
}
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Debug)]
pub struct Quad {
    /// Left, top, right, bottom in pixels.
    pub rect: [f32; 4],
    pub uv: [f32; 4],
    /// Colour at the top and at the bottom.
    pub col: [u8; 4], pub col2: [u8; 4],
    pub par: [f32; 2],
    pub kind: f32, pub pad: f32,
    pub clip: [f32; 4],
}

/// One-channel or coloured picture that grows shelf by shelf.
pub struct Atlas { pub side: usize, pub px: Vec<u8>, pub deep: usize, shelf: (usize, usize, usize), /** Rows changed since they were last sent to the card. */ pub dirty: Option<(usize, usize)>, /** Raised when everything was thrown away. */ pub round: u32 }
impl Atlas {
    pub(super) fn new(side: usize, deep: usize) -> Atlas { Atlas { side, px: vec![0; side * side * deep], deep, shelf: (1, 1, 0), dirty: Some((0, side)), round: 0 } }
    fn place(&mut self, w: usize, h: usize) -> Option<(usize, usize)> {
        let (mut x, mut y, mut tall) = self.shelf;
        if x + w + 1 > self.side { x = 1; y += tall + 1; tall = 0; }
        if y + h + 1 > self.side || w + 2 > self.side { return None; }
        self.shelf = (x + w + 1, y, tall.max(h));
        self.dirty = Some(self.dirty.map_or((y, y + h), |d| (d.0.min(y), d.1.max(y + h))));
        Some((x, y))
    }
    fn wipe(&mut self) { self.px.fill(0); self.shelf = (1, 1, 0); self.dirty = Some((0, self.side)); self.round += 1; }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Face { Light, Text, Bold, Slant }
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Key { Glyph(Face, char, u16, u8), Icon(Icon, u16, u8), Shield(u16, u16, u8) }
#[derive(Clone, Copy)]
struct Spot { uv: [f32; 4], off: [f32; 2], size: [f32; 2] }
struct Type { font: FontRef<'static>, raw: ttf_parser::Face<'static>, kern: HashMap<(char, char), f32> }
impl Type {
    fn new(b: &'static [u8]) -> Type { Type { font: FontRef::try_from_slice(b).expect("built-in font"), raw: ttf_parser::Face::parse(b, 0).expect("built-in font"), kern: HashMap::new() } }
    /// Room that a letter takes. The space that holds a number together is a narrow one.
    fn step(&self, c: char, px: f32) -> f32 {
        let of = |c: char| self.font.as_scaled(px_scale(&self.font, px)).h_advance(self.font.glyph_id(c));
        if c == '\u{a0}' { of(' ') * 0.7 } else { of(c) }
    }
    /// Distance correction between two letters, in parts of the size.
    fn kern(&mut self, a: char, b: char) -> f32 {
        if let Some(k) = self.kern.get(&(a, b)) { return *k; }
        let k = self.pair(a, b).unwrap_or(0) as f32 / self.raw.units_per_em() as f32;
        self.kern.insert((a, b), k);
        k
    }
    fn pair(&self, a: char, b: char) -> Option<i16> {
        use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
        let (l, r) = (self.raw.glyph_index(a)?, self.raw.glyph_index(b)?);
        for look in self.raw.tables().gpos?.lookups {
            for sub in look.subtables.into_iter::<PositioningSubtable>() {
                let PositioningSubtable::Pair(p) = sub else { continue };
                let Some(i) = p.coverage().get(l) else { continue };
                let v = match p { PairAdjustment::Format1 { sets, .. } => sets.get(i).and_then(|s| s.get(r)).map(|v| v.0.x_advance), PairAdjustment::Format2 { classes, matrix, .. } => matrix.get((classes.0.get(l), classes.1.get(r))).map(|v| v.0.x_advance) };
                if let Some(v) = v { return Some(v); }
            }
        }
        None
    }
}

pub struct Paint {
    pub list: Vec<Quad>,
    pub masks: Atlas,
    pub images: Atlas,
    spots: HashMap<Key, Spot>,
    pics: HashMap<u64, [f32; 4]>,
    types: [Type; 4],
    clips: Vec<Rect>,
    /// Everything drawn is multiplied by this opacity.
    pub fade: f32,
    full: bool,
}
impl Default for Paint { fn default() -> Self { Self::new() } }

impl Paint {
    pub fn new() -> Paint {
        Paint {
            list: vec![], masks: Atlas::new(2048, 1), images: Atlas::new(1024, 4), spots: HashMap::new(), pics: HashMap::new(),
            types: [Type::new(include_bytes!("../../assets/fonts/Aileron-Light.otf")), Type::new(include_bytes!("../../assets/fonts/Aileron-Regular.otf")), Type::new(include_bytes!("../../assets/fonts/Aileron-SemiBold.otf")), Type::new(include_bytes!("../../assets/fonts/Aileron-Italic.otf"))],
            clips: vec![], fade: 1.0, full: false,
        }
    }
    pub fn start(&mut self, w: f32, h: f32) {
        self.list.clear();
        self.clips.clear();
        self.clips.push(rect(0.0, 0.0, w, h));
        self.fade = 1.0;
        // Out of room: forget all letters and start again; they come back as they are needed.
        if self.full { self.full = false; self.masks.wipe(); self.spots.clear(); }
    }
    pub fn clip(&self) -> Rect { *self.clips.last().unwrap() }
    pub fn push_clip(&mut self, r: Rect) { let c = self.clip().cut(r); self.clips.push(c); }
    pub fn pop_clip(&mut self) { self.clips.pop(); }

    fn put(&mut self, r: Rect, kind: f32, par: [f32; 2], uv: [f32; 4], a: Col, b: Col) {
        let (a, b) = (alpha(a, self.fade), alpha(b, self.fade));
        if a[3] == 0 && b[3] == 0 { return; }
        let c = self.clip();
        if r.right() <= c.x || r.x >= c.right() || r.bottom() <= c.y || r.y >= c.bottom() { return; }
        self.list.push(Quad { rect: [r.x, r.y, r.right(), r.bottom()], uv, col: a, col2: b, par, kind, pad: 0.0, clip: [c.x, c.y, c.right(), c.bottom()] });
    }
    pub fn fill(&mut self, r: Rect, radius: f32, c: Col) { self.put(r, kind::FILL, [radius, 0.0], [0.0; 4], c, c); }
    pub fn grade(&mut self, r: Rect, radius: f32, a: Col, b: Col) { self.put(r, kind::FILL, [radius, 0.0], [0.0; 4], a, b); }
    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, c: Col) { self.put(r, kind::LINE, [radius, width], [0.0; 4], c, c); }
    /// Soft shadow of a box. Nothing is drawn below `over`, the box that lies on top and hides it anyway.
    pub fn shadow(&mut self, r: Rect, radius: f32, soft: f32, c: Col, over: Rect) {
        let k = radius * 0.3 + 1.0;
        self.put(r.grow(soft), kind::SHADOW, [radius, soft], [over.x + k, over.y + k, over.x + over.w - k, over.y + over.h - k], c, c);
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, c: Col) { self.line2(a, b, width, c, c); }
    pub fn line2(&mut self, a: Vec2, b: Vec2, width: f32, c: Col, d: Col) {
        let h = width * 0.5 + 1.0;
        let (lo, hi) = (a.min(b) - h, a.max(b) + h);
        self.put(rect(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y), kind::STROKE, [width * 0.5, 0.0], [a.x, a.y, b.x, b.y], c, d);
    }
    /// Part of a ring; `from` and `len` in turns, clockwise from the top.
    pub fn arc(&mut self, at: Vec2, r: f32, width: f32, from: f32, len: f32, c: Col) {
        let h = r + width * 0.5 + 1.0;
        self.put(rect(at.x - h, at.y - h, 2.0 * h, 2.0 * h), kind::ARC, [r, width * 0.5], [at.x, at.y, from.rem_euclid(1.0), len.clamp(0.0, 1.0)], c, c);
    }
    pub fn ring(&mut self, at: Vec2, r: f32, width: f32, c: Col) { self.arc(at, r, width, 0.0, 1.0, c); }
    pub fn disc(&mut self, at: Vec2, r: f32, c: Col) { self.fill(rect(at.x - r, at.y - r, 2.0 * r, 2.0 * r), r, c); }

    // Letters
    pub fn advance(&mut self, f: Face, px: f32, s: &str) -> f32 { self.width(f, px, 0.0, s) }
    /// `track` is extra room between letters, in parts of the size.
    pub fn width(&mut self, f: Face, px: f32, track: f32, s: &str) -> f32 {
        let t = &mut self.types[f as usize];
        let mut x = 0.0;
        let mut last = None;
        for c in s.chars() {
            if let Some(l) = last { x += t.kern(l, c) * px; }
            x += t.step(c, px) + track * px;
            last = Some(c);
        }
        if last.is_some() { x - track * px } else { 0.0 }
    }
    /// Writes one line; `p` is the start of its base line. Returns where it ends.
    pub fn text(&mut self, p: Vec2, f: Face, px: f32, track: f32, c: Col, s: &str) -> f32 {
        let mut x = p.x;
        let mut last = None;
        let y = p.y.round();
        for ch in s.chars() {
            if let Some(l) = last { x += self.types[f as usize].kern(l, ch) * px; }
            // Letters stand on quarters of a pixel, so that the rhythm of a line stays even.
            let q = ((x - x.floor()) * 4.0) as u8 & 3;
            if ch != ' ' && ch != '\u{a0}' {
                if let Some(s) = self.glyph(f, ch, px, q) { let r = rect(x.floor() + s.off[0], y + s.off[1], s.size[0], s.size[1]); self.put(r, kind::MASK, [0.0; 2], s.uv, c, c); }
            }
            x += self.types[f as usize].step(ch, px) + track * px;
            last = Some(ch);
        }
        x - if last.is_some() { track * px } else { 0.0 }
    }
    fn glyph(&mut self, f: Face, c: char, px: f32, sub: u8) -> Option<Spot> {
        let key = Key::Glyph(f, c, (px * 4.0).round() as u16, sub);
        if let Some(s) = self.spots.get(&key) { return (s.size[0] > 0.0).then_some(*s); }
        let t = &self.types[f as usize];
        let g = Glyph { id: t.font.glyph_id(c), scale: px_scale(&t.font, px), position: Point { x: sub as f32 * 0.25 + 0.0, y: 0.0 } };
        let mut spot = Spot { uv: [0.0; 4], off: [0.0; 2], size: [0.0; 2] };
        if let Some(o) = t.font.outline_glyph(g) {
            let b = o.px_bounds();
            let (w, h) = (b.width().ceil() as usize, b.height().ceil() as usize);
            let Some((x, y)) = self.masks.place(w, h) else { self.full = true; return None };
            let (side, px) = (self.masks.side, &mut self.masks.px);
            // Light letters on dark look thinner than they are; lift the soft edges a little.
            o.draw(|i, j, v| { if (i as usize) < w && (j as usize) < h { px[(y + j as usize) * side + x + i as usize] = (v.clamp(0.0, 1.0).powf(0.84) * 255.0 + 0.5) as u8; } });
            spot = Spot { uv: [x as f32, y as f32, (x + w) as f32, (y + h) as f32], off: [b.min.x, b.min.y], size: [w as f32, h as f32] };
        }
        self.spots.insert(key, spot);
        (spot.size[0] > 0.0).then_some(spot)
    }
    /// Cuts a text that does not fit and ends it with dots.
    pub fn fit(&mut self, f: Face, px: f32, width: f32, s: &str) -> String {
        if self.width(f, px, 0.0, s) <= width { return s.to_string(); }
        let mut t: String = s.to_string();
        while t.pop().is_some() { let u = format!("{}…", t.trim_end()); if self.width(f, px, 0.0, &u) <= width { return u; } }
        String::new()
    }
    /// Breaks a text into lines no wider than `width`.
    pub fn wrap(&mut self, f: Face, px: f32, width: f32, s: &str) -> Vec<String> {
        let mut out = vec![];
        for para in s.split('\n') {
            let mut line = String::new();
            for w in para.split(' ') {
                let t = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
                if self.width(f, px, 0.0, &t) <= width || line.is_empty() { line = t; } else {
                    // Short words do not stay alone at the end of a line.
                    let mut carry = String::new();
                    while let Some((head, tail)) = line.rsplit_once(' ') { if tail.chars().count() <= 1 && !head.is_empty() { carry = format!("{tail} {carry}"); line = head.to_string(); } else { break; } }
                    out.push(std::mem::replace(&mut line, format!("{carry}{w}")));
                }
            }
            out.push(line);
        }
        out
    }

    // Icons
    /// `main` and `accent` colour the two layers of an icon.
    pub fn icon(&mut self, i: Icon, r: Rect, main: Col, accent: Col) {
        let px = r.w.min(r.h).round().max(4.0);
        let at = vec2((r.mid().x - px * 0.5).round(), (r.mid().y - px * 0.5).round());
        for (layer, c) in [(0u8, main), (1, accent)] {
            let key = Key::Icon(i, px as u16, layer);
            if let Some(s) = self.mask(key, px as usize, |n| icons::render(i, n, layer)) { self.put(rect(at.x, at.y, px, px), kind::MASK, [0.0; 2], s.uv, c, c); }
        }
    }
    /// Coat of arms of a state.
    pub fn shield(&mut self, r: Rect, emblem: u16, base: Col, second: Col, sign: Col) {
        let px = r.w.min(r.h).round().max(6.0);
        let at = vec2((r.mid().x - px * 0.5).round(), (r.mid().y - px * 0.5).round());
        for (layer, c) in [(0u8, base), (1, second), (2, sign), (3, [12, 10, 8, 150])] {
            let key = Key::Shield(emblem, px as u16, layer);
            if let Some(s) = self.mask(key, px as usize, |n| icons::shield(emblem, n, layer)) { self.put(rect(at.x, at.y, px, px), kind::MASK, [0.0; 2], s.uv, c, c); }
        }
    }
    fn mask(&mut self, key: Key, n: usize, make: impl FnOnce(usize) -> Vec<u8>) -> Option<Spot> {
        if let Some(s) = self.spots.get(&key) { return (s.size[0] > 0.0).then_some(*s); }
        let m = make(n);
        let mut spot = Spot { uv: [0.0; 4], off: [0.0; 2], size: [0.0; 2] };
        if m.iter().any(|&v| v > 0) {
            let Some((x, y)) = self.masks.place(n, n) else { self.full = true; return None };
            for j in 0..n { let o = (y + j) * self.masks.side + x; self.masks.px[o..o + n].copy_from_slice(&m[j * n..(j + 1) * n]); }
            spot = Spot { uv: [x as f32, y as f32, (x + n) as f32, (y + n) as f32], off: [0.0; 2], size: [n as f32; 2] };
        }
        self.spots.insert(key, spot);
        (spot.size[0] > 0.0).then_some(spot)
    }

    // Coloured pictures
    pub fn has_image(&self, id: u64) -> bool { self.pics.contains_key(&id) }
    /// Keeps an RGBA picture under a number; an existing one of the same size is replaced.
    pub fn keep_image(&mut self, id: u64, w: usize, h: usize, rgba: &[u8]) {
        let at = match self.pics.get(&id) {
            Some(u) if (u[2] - u[0]) as usize == w && (u[3] - u[1]) as usize == h => { let y = u[1] as usize; self.images.dirty = Some(self.images.dirty.map_or((y, y + h), |d| (d.0.min(y), d.1.max(y + h)))); Some((u[0] as usize, y)) }
            _ => self.images.place(w, h).or_else(|| { self.drop_images(); self.images.place(w, h) }),
        };
        let Some((x, y)) = at else { return };
        for j in 0..h { let o = ((y + j) * self.images.side + x) * 4; self.images.px[o..o + w * 4].copy_from_slice(&rgba[j * w * 4..(j + 1) * w * 4]); }
        self.pics.insert(id, [x as f32, y as f32, (x + w) as f32, (y + h) as f32]);
    }
    pub fn drop_images(&mut self) { if !self.pics.is_empty() { self.pics.clear(); self.images.wipe(); } }
    pub fn image(&mut self, id: u64, r: Rect, radius: f32, tint: Col) { if let Some(&uv) = self.pics.get(&id) { self.put(r, kind::IMAGE, [radius, 0.0], uv, tint, tint); } }
}
fn px_scale(f: &FontRef, px: f32) -> PxScale {
    // The library measures by line height, the rest of the world by the size of the em square.
    let k = f.height_unscaled() / f.units_per_em().unwrap_or(1000.0);
    PxScale::from(px * k)
}
