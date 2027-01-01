//! Renderer for computers without a graphics card. It draws the same scene as the other one, on all processor cores, and
//! gets its speed from remembering: the ground and the trees are painted rarely and only put together in every frame.
pub mod art;
pub mod bake;
pub mod crowd;
pub mod grove;
pub mod land;
pub mod blaze;
pub mod loom;
pub mod raster;
pub mod shade;
pub mod simd;
pub mod things;
pub mod finish;
mod stand;

use super::cam::{Ahead, View};
use super::Overlay;
use super::env::Env;
use super::ground::Ground;
use super::scene::{Library, Misc, Scene, Sort, Sprite};
use super::airships::Flyer;
use super::trains::Piece;
use crate::pool::{Pool, Split};
use art::*;
use blaze::Blaze;
use crowd::Crowd;
use glam::{Vec3, Vec3A, vec2, vec3};
use mundarium_sim::map::Tree;
use grove::Grove;
use land::Land;
use raster::*;
use shade::Shade;
use std::sync::OnceLock;
use things::*;

pub struct Soft {
    pool: Pool,
    art: Art,
    /// Made when they are first seen: no world shows more than a part of them.
    models: Vec<OnceLock<Model>>,
    sorts: Vec<Sort>,
    casts: Vec<OnceLock<Cast>>,
    /// Which meshes move by themselves.
    alive: Vec<bool>,
    tints: Tints,
    pub land: Land,
    grove: Grove,
    crowd: Crowd,
    stand: stand::Stand,
    outs: Vec<Out>,
    /// Whatever moves by itself, in points of the window, when the rest is woven.
    actors: Vec<Out>,
    tiles: Vec<Tile>,
    /// Time spent on every tile of the last picture.
    weight: Vec<f32>,
    puffs: Vec<Puff>,
    puff_bins: Vec<Vec<u32>>,
    /// The flash that will be laid over the picture when it is finished.
    pub glare: Option<std::sync::Arc<Blaze>>,
    pub smooth_edges: bool,
    pub loom: loom::Loom,
    pub times: Times,
    /// Milliseconds of processor time that work in the background still has to get.
    owed: f32,
    /// How many usual frames the last one took. Slow pictures must not hold up the light and the season.
    pace: f32,
}
/// Shape of a thing for its shadow.
enum Cast { None, /** Triangles, and how far the building has to be until each is there. */ Solid(Vec<([Vec3; 3], f32)>), Crown { r: f32, h: f32, sharp: f32, /** Branches of a tree that may stand without leaves. */ twigs: Vec<(Vec3, Vec3, f32)>, /** Never has any. */ dead: bool } }
/// Milliseconds spent in the last frame.
#[derive(Default, Clone, Copy, Debug)]
pub struct Times { /** Processor time of the last step: things, ground, late things, particles, finishing, work in the background. */ pub parts: [f32; 6], pub land: f32, pub trees: f32, pub things: f32, pub puffs: f32, pub raster: f32, pub all: f32, pub tris: usize, pub late: usize, /** Work in the background, counted since the start: pictures of the ground painted and lit anew, pictures of trees, changes of light. */ pub done: [usize; 4], /** Pictures shown with ground lit for another moment, with ground less sharp than it should be, with squares of another season, and with all of it behind the season. */ pub flaws: [usize; 4], /** Milliseconds spent between frames since the start. */ pub rest: f32 }

impl Soft {
    /// Memory kept for the next pictures, in bytes: ground, tables of shadows, trees, people from afar, colours of things.
    pub fn weight(&self) -> [usize; 5] { let [ground, tables] = self.land.weight(); [ground, tables, self.grove.weight(), self.crowd.weight(), self.tints.weight()] }
    pub fn new(lib: &Library, threads: usize) -> Soft {
        let pool = Pool::new(threads);
        let n = lib.meshes.len();
        let sorts: Vec<Sort> = (0..n).map(|i| lib.sort(i)).collect();
        let moving = [Misc::Boat, Misc::Cart, Misc::Cannon, Misc::Standard, Misc::Bomb, Misc::Rock, Misc::Whale, Misc::Dolphin].map(|m| lib.misc(m));
        let alive = (0..n).map(|i| matches!(sorts[i], Sort::Person | Sort::PersonFar | Sort::Beast | Sort::Ship) || moving.contains(&i) || Piece::ALL.iter().any(|p| p.fine() && lib.rail(*p) == i) || Flyer::all().any(|f| lib.flyer(f) == i)).collect();
        let outs = (0..pool.size()).map(|_| Out::default()).collect();
        let actors = (0..pool.size()).map(|_| Out::default()).collect();
        let tiles = (0..pool.size()).map(|_| Tile::new()).collect();
        Soft { pool, art: Art::new(), models: (0..n).map(|_| OnceLock::new()).collect(), sorts, casts: (0..n).map(|_| OnceLock::new()).collect(), alive, tints: Tints::new(), loom: loom::Loom::default(), land: Land::new(), grove: Grove::new(), crowd: Crowd::new(), stand: stand::Stand::default(), outs, actors, weight: vec![], tiles, puffs: vec![], puff_bins: vec![], glare: None, smooth_edges: true, times: Times::default(), owed: 0.0, pace: 1.0 }
    }
    /// Another world is coming.
    pub fn reset(&mut self) { self.land.reset(); self.stand.clear(); self.loom.forget(); }
    /// Takes over what has changed on the land. `over` is a map to be laid over it and whether it shows something new.
    pub fn sync(&mut self, g: &mut Ground, over: Option<(&Overlay, bool)>) {
        if let Some((o, other)) = over { self.land.veil(o, other); }
        if !g.stale.is_empty() { self.stand.stale = true; }
        self.land.soil(g);
    }

    pub fn pool(&self) -> &Pool { &self.pool }
    /// Prepares the models of what is seen for the first time.
    fn meet(&self, scene: &Scene, lib: &Library) {
        let new: Vec<usize> = scene.lists.iter().enumerate().filter(|(i, l)| !l.is_empty() && self.models[*i].get().is_none()).map(|x| x.0).collect();
        self.pool.run(new.len(), |_, n| {
            let i = new[n];
            let m = &lib.meshes[i];
            self.models[i].get_or_init(|| Model::new(m));
            self.casts[i].get_or_init(|| match self.sorts[i] {
                _ if m.index.is_empty() => Cast::None,
                Sort::House | Sort::HouseFar | Sort::Ship | Sort::Misc => { let at = |i: u32| Vec3::from_array(m.verts[i as usize].pos); Cast::Solid(m.index.chunks_exact(3).map(|t| ([at(t[0]), at(t[1]), at(t[2])], m.verts[t[0] as usize].joint[3] as f32 / 16.0)).filter(|(t, _)| (t[1] - t[0]).cross(t[2] - t[0]).length_squared() > 1e-6).collect()) }
                Sort::Tree(k, v) => {
                    let (kind, far) = (Tree::from_u8(k), v == 3);
                    // From afar a tree has no branches. They are those of the same tree seen from close by.
                    let twigs = match kind { Tree::Oak | Tree::Birch | Tree::Willow | Tree::Dead => if far { lib.meshes[lib.tree(k, 0, false)].twigs.clone() } else { m.twigs.clone() }, _ => vec![] };
                    Cast::Crown { r: m.radius * 0.88, h: m.height, sharp: if kind == Tree::Pine { 1.0 } else { 0.0 }, twigs, dead: kind == Tree::Dead }
                }
                _ => Cast::None,
            });
        });
    }
    /// Draws one picture into `frame`, or only a coarse one if `whole` is how the entire window sees the world: then
    /// [`Soft::weave`] has to follow. `aim` is the time a frame should take, in milliseconds (0: as long as it needs);
    /// `veil` the strength of the map laid over the land, `ahead` what will be seen next.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &mut [u32], size: (u32, u32), g: &Ground, scene: &Scene, lib: &Library, env: &Env, view: &View, whole: Option<&View>, ahead: Option<&Ahead>, zoom: f32, aim: f32, veil: f32) {
        let t0 = std::time::Instant::now();
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.0;
        let (w, h) = (size.0 as usize, size.1 as usize);
        let calm = env.calm();
        assert_eq!(frame.len(), w * h);
        self.meet(scene, lib);
        let fog = (env.air(zoom), env.dawn(zoom));
        let k = if view.fwd.y < -0.02 { view.eye.y / -view.fwd.y } else { 100.0 };
        let focus = vec2(view.eye.x + view.fwd.x * k, view.eye.z + view.fwd.z * k);
        let (lamp_at, lamp_dist, lamp_view) = ahead.filter(|a| a.soon).map_or((focus, k, view), |a| (a.at, a.dist, &a.view));
        let (casts, sorts) = (&self.casts, &self.sorts);
        let caster = casters(casts, sorts, scene);
        // The coarsest pictures have to be there before anything can be shown. A few rounds are enough; should they ever not
        // be, a hole in the ground does less harm than a game that does not answer.
        if self.land.blank(g) { self.land.turn(); }
        for _ in 0..40 {
            if !self.land.blank(g) { break; }
            let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, view, &self.art, focus, k, veil, 1e6, 1e6, 1e6);
            let mut next = shop.moment();
            { let (land, shop, d, n) = (&self.land, &shop, Split::new(&mut desks), Split::new(&mut next)); self.pool.run(d.len(), |_, i| unsafe { land.work(d.at(i), shop, &n, 1e6) }); }
            self.land.collect(g, next.pop(), desks);
        }
        assert!(!cfg!(test) || !self.land.blank(g), "the ground does not get ready");
        self.land.prepare(g, scene, env, view, ahead, &self.art, &self.pool, focus, k, fog);
        // Work in the background belongs between frames, see `rest`. Beside drawing only what cannot wait any longer is done:
        // places seen for the first time are blurred until they are painted, which is worth a few slower frames.
        // After a jump almost everything is missing, and then a second of slower frames is better than three of blur.
        let missing = self.land.stats.missing;
        self.times.flaws[0] += (self.land.stats.stale > 0) as usize;
        self.times.flaws[1] += (missing > 0) as usize;
        self.times.flaws[2] += (self.land.stats.odd > 0.75) as usize;
        self.times.flaws[3] += (self.land.stats.late > 1.0) as usize;
        // What lies beyond the edge of the window is wanted soon only if the eye moves.
        if ahead.is_some_and(|a| a.still) { self.land.stats.coming = 0; }
        let (fresh, blurred) = (missing > 60, missing + self.land.stats.coming > 5);
        let slow = self.pace;
        self.owed = (self.owed + (if blurred { 9.0 } else { 5.0 }) * slow).min(30.0 * slow);
        // Somebody who has just laid a map over the land is waiting for it.
        let spare = if aim <= 0.0 { 1e6 } else if self.land.hasty { 60.0 } else if fresh || self.land.press > 26.0 { self.land.press.max(26.0) } else if self.land.press > 0.0 { self.land.press } else if self.land.heavy > 0 { 8.0 * slow } else if self.owed > 14.0 { (if blurred { 9.0 } else { 4.0 }) * slow } else { 0.0 };
        // After so many milliseconds work that can wait is put aside.
        let patience = if aim <= 0.0 { 1e6 } else { 2.5 };
        let leafy = self.leafy(&calm);
        let rush = ahead.is_some_and(|a| a.rush);
        let mut seedlings = if spare > 0.0 { self.grove.plan(&leafy, view, spare * 0.35, rush) } else { vec![] };
        // Nobody should be a mere patch of colour for longer than a moment.
        let pitch = (-view.fwd.y).clamp(-1.0, 1.0).asin();
        let mut sketches = self.crowd.plan(pitch, if aim <= 0.0 { 1e6 } else { 3.0 }, rush);
        let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, lamp_view, &self.art, lamp_at, lamp_dist, veil, if seedlings.is_empty() { spare } else { spare * 0.65 }, patience, 1e6);
        let mut next = shop.moment();
        for (a, b) in self.times.done.iter_mut().zip([self.land.stats.painted, self.land.stats.lit, seedlings.len(), self.land.stats.turned as usize]) { *a += b; }
        self.times.land = ms(t0);

        let crew = Crew { pool: &self.pool, art: &self.art, models: &self.models, sorts: &self.sorts, alive: &self.alive, land: &self.land, grove: &self.grove, crowd: &self.crowd, glare: self.glare.as_deref(), tints: &mut self.tints, stand: &mut self.stand, outs: &mut self.outs, actors: &mut self.actors, puffs: &mut self.puffs, bins: &mut self.puff_bins, times: &mut self.times };
        let grid = crew.set_out((w, h), g, scene, lib, env, &leafy, view, whole, fog, aim > 0.0, false);

        // Put everything together, tile by tile.
        let t = std::time::Instant::now();
        let back = 0x0a0706;
        let (outs, land, art, grove, crowd, puffs, puff_bins) = (&self.outs, &self.land, &self.art, &self.grove, &self.crowd, &self.puffs, &self.puff_bins);
        let tiles = Split::new(&mut self.tiles);
        let frame = Split::new(frame);
        // Things at rest get their smooth edges from weaving.
        let edges = self.smooth_edges && whole.is_none();
        let deep = Split::new(&mut self.loom.deep);
        let planted = desks.len() + seedlings.len();
        let chores = planted + sketches.len();
        let (desk, moment, seedling, sketch, shop) = (Split::new(&mut desks), Split::new(&mut next), Split::new(&mut seedlings), Split::new(&mut sketches), &shop);
        let mut clocks = vec![[0.0f32; 6]; self.pool.size()];
        let clock = Split::new(&mut clocks);
        // The tiles that took longest in the last picture go first, for the same reason.
        if self.weight.len() != grid.tiles() { self.weight = vec![0.0; grid.tiles()]; }
        let mut order: Vec<u32> = (0..grid.tiles() as u32).collect();
        order.sort_by(|a, b| self.weight[*b as usize].total_cmp(&self.weight[*a as usize]));
        let weight = Split::new(&mut self.weight);
        // Two pixels around a tile are drawn as well where edges are smoothed across the seam.
        let (tall, rim) = (grid.tall, if whole.is_some() { 0 } else { 2 });
        self.pool.run(chores + grid.tiles(), |id, j| {
            let t = unsafe { tiles.at(id) };
            let spent = unsafe { clock.at(id) };
            let mut last = std::time::Instant::now();
            // Long jobs go first, so that no core is left with one at the end.
            if j < desk.len() { unsafe { land.work(desk.at(j), shop, &moment, patience) }; spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            if j < planted { unsafe { seedling.at(j - desk.len()) }.grow(lib, art, &leafy, view); spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            if j < chores { unsafe { sketch.at(j - planted) }.draw(lib, art); spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            let j = order[j - chores] as usize;
            let start = last;
            let mut mark = |i: usize| { let n = std::time::Instant::now(); spent[i] += (n - last).as_secs_f32() * 1000.0; last = n; };
            let (cx, cy) = ((j as i32 % grid.cols) * TW as i32, (j as i32 / grid.cols) * tall);
            let (cw, ch) = ((TW as i32).min(grid.w - cx), tall.min(grid.h - cy));
            t.start(cx - rim, cy - rim, cw + 2 * rim, ch + 2 * rim, back);
            for o in outs { paint_all(t, o, j, art); }
            mark(0);
            land.draw(t);
            mark(1);
            small(t, outs, crowd, j, outs.iter().map(|o| o.late_bins[j].len()).sum(), |t, l| match l {
                Late::Dot { x0, y0, x1, y1, z, c } => dot(t, *x0, *y0, *x1, *y1, *z, *c),
                Late::Dash(d) => dash(t, d),
                Late::Blot(d) => blot(t, d),
                Late::Figure { put, picture } => figure(t, put, &crowd.pictures[*picture as usize].as_ref().unwrap().cut),
                Late::Stamp { put, image } => { let im = grove.images[*image as usize].as_ref().unwrap(); stamp(t, put, &Stamp { tex: &im.tex, w: im.w, h: im.h, rim: &im.rim }); }
            });
            mark(2);
            for &i in &puff_bins[j] { puff(t, &puffs[i as usize], &art.sheet); }
            mark(3);
            if whole.is_some() { finish::keep(t, cx as usize, cy as usize, cw as usize, ch as usize, w, &frame, &deep); }
            else { finish::done(t, cx as usize, cy as usize, cw as usize, ch as usize, w, edges, &frame); }
            mark(4);
            *unsafe { weight.at(j) } = start.elapsed().as_secs_f32();
        });
        self.times.parts = std::array::from_fn(|i| clocks.iter().map(|c| c[i]).sum());
        self.owed = (self.owed - self.times.parts[5]).max(-20.0);
        self.land.collect(g, next.pop(), desks);
        self.grove.collect(seedlings);
        self.crowd.collect(sketches);
        self.times.raster = ms(t);
        self.times.all = ms(t0);
        if aim > 0.0 { self.pace += ((self.times.all / 16.7).clamp(1.0, 6.0) - self.pace) * 0.2; }
    }
    /// There is no time for a new picture: then the last one will do, moved along with the eye, and only what lives is set out anew.
    /// [`Soft::weave`] has to follow, with `again`.
    #[allow(clippy::too_many_arguments)]
    pub fn glance(&mut self, size: (u32, u32), g: &Ground, scene: &Scene, lib: &Library, env: &Env, view: &View, whole: &View, zoom: f32) {
        self.meet(scene, lib);
        (self.times.parts, self.times.land, self.times.raster) = ([0.0; 6], 0.0, 0.0);
        let leafy = self.leafy(&env.calm());
        let crew = Crew { pool: &self.pool, art: &self.art, models: &self.models, sorts: &self.sorts, alive: &self.alive, land: &self.land, grove: &self.grove, crowd: &self.crowd, glare: self.glare.as_deref(), tints: &mut self.tints, stand: &mut self.stand, outs: &mut self.outs, actors: &mut self.actors, puffs: &mut self.puffs, bins: &mut self.puff_bins, times: &mut self.times };
        crew.set_out((size.0 as usize, size.1 as usize), g, scene, lib, env, &leafy, view, Some(whole), (env.air(zoom), env.dawn(zoom)), true, true);
        self.times.all = self.times.things + self.times.puffs;
    }
    /// Turns the coarse picture drawn into `loom.low` and the ones before it into one as fine as the window.
    /// With `again` there is no new coarse picture, see [`Soft::glance`].
    pub fn weave(&mut self, view: &View, out: &mut [u32], again: bool, then: &(dyn Fn(usize, &mut [u32]) + Sync)) {
        let Soft { loom, pool, tiles, actors, crowd, art, smooth_edges, .. } = self;
        let (w, edges) = (view.size.x as usize, *smooth_edges);
        let grid = Grid::new(w, view.size.y as usize, finish::BAND);
        let (tiles, actors, crowd, art) = (Split::new(tiles), &*actors, &*crowd, &*art);
        let over = |id: usize, b: usize, rows: &mut [u32], under: &loom::Under| {
            for j in 0..grid.cols as usize {
                let bin = b * grid.cols as usize + j;
                let late: usize = actors.iter().map(|o| o.late_bins[bin].len()).sum();
                let solid = actors.iter().any(|o| !o.bins[bin].is_empty());
                if late == 0 && !solid { continue; }
                let (cx, cy) = (j * TW, b * finish::BAND);
                let cw = TW.min(w - cx);
                fn one(t: &mut impl Floor, l: &Late, crowd: &crowd::Crowd) {
                    match l {
                        Late::Dot { x0, y0, x1, y1, z, c } => dot(t, *x0, *y0, *x1, *y1, *z, *c),
                        Late::Dash(d) => dash(t, d),
                        Late::Blot(d) => blot(t, d),
                        Late::Figure { put, picture } => figure(t, put, &crowd.pictures[*picture as usize].as_ref().unwrap().cut),
                        Late::Stamp { .. } => {}
                    }
                }
                // Small figures alone go straight onto the picture, from the farthest to the nearest.
                if !solid { small(&mut loom::Ledge::new(rows, w, (cx, cx + cw), cy, under), actors, crowd, bin, late, |t, l| one(t, l, crowd)); continue; }
                let mut p = finish::Patches::default();
                let (ox, oy) = (cx as f32, cy as f32);
                for o in actors {
                    for &i in &o.bins[bin] { let q = &o.tris[i as usize].p; p.touch(q[0].x.min(q[1].x).min(q[2].x) - ox, q[0].y.min(q[1].y).min(q[2].y) - oy, q[0].x.max(q[1].x).max(q[2].x) - ox, q[0].y.max(q[1].y).max(q[2].y) - oy); }
                    for &(_, i) in &o.late_bins[bin] { match &o.late[i as usize] {
                        Late::Dot { x0, y0, x1, y1, .. } => p.touch(x0 - ox, y0 - oy, x1 - ox, y1 - oy),
                        Late::Dash(d) => { let e = d.ends(); p.touch(e[0] - ox, e[1] - oy, e[2] - ox, e[3] - oy); }
                        Late::Blot(d) => { let e = d.ends(); p.touch(e[0] - ox, e[1] - oy, e[2] - ox, e[3] - oy); }
                        Late::Figure { put, picture } => { let c = &crowd.pictures[*picture as usize].as_ref().unwrap().cut; p.touch(put.x - ox, put.y - oy, put.x + c.w as f32 * put.f - ox, put.y + c.h as f32 * put.f - oy); }
                        Late::Stamp { .. } => {}
                    } }
                }
                let t = unsafe { tiles.at(id) };
                let hidden = finish::lay_out(t, rows, w, (cx, cy), cw, under, &p);
                for o in actors { paint_all(t, o, bin, art); }
                small(t, actors, crowd, bin, late, |t, l| one(t, l, crowd));
                finish::take_in(t, rows, w, (cx, cy), cw, edges, hidden.then_some(under), &p);
            }
            then(b, rows);
        };
        if again { loom.again(view, out, pool, &over); } else { loom.weave(view, out, pool, &over); }
    }
    /// The light of now in the season that the ground shows.
    fn leafy(&self, calm: &Env) -> Env { self.land.lit_for().map_or(*calm, |l| Env { season: l.season, heat: l.heat, ..*calm }) }
    /// Work in the background while nothing has to be drawn: new light, changed ground, trees seen from another side.
    /// Returns before `until`, or a little later if a piece of work took longer than expected.
    #[allow(clippy::too_many_arguments)]
    pub fn rest(&mut self, g: &Ground, scene: &Scene, lib: &Library, env: &Env, view: &View, ahead: Option<&Ahead>, veil: f32, until: std::time::Instant) {
        let calm = env.calm();
        let k = if view.fwd.y < -0.02 { view.eye.y / -view.fwd.y } else { 100.0 };
        let focus = vec2(view.eye.x + view.fwd.x * k, view.eye.z + view.fwd.z * k);
        let (lamp_at, lamp_dist, lamp_view) = ahead.filter(|a| a.soon).map_or((focus, k, view), |a| (a.at, a.dist, &a.view));
        let threads = self.pool.hands() as f32;
        let share = if self.pool.hands() < self.pool.size() { 0.9 } else { 0.6 };
        for _ in 0..12 {
            let left = until.saturating_duration_since(std::time::Instant::now()).as_secs_f32() * 1000.0 - 0.7;
            if left < 1.2 || self.owed < -15.0 && self.land.stats.missing + self.land.stats.coming <= 5 && self.land.press == 0.0 { return; }
            // Two threads often share one core, so four of them do the work of a little more than two.
            let spare = (left * threads * share).min(24.0);
            let leafy = self.leafy(&calm);
            let mut seedlings = self.grove.plan(&leafy, view, spare * 0.35, ahead.is_some_and(|a| a.rush));
            let caster = casters(&self.casts, &self.sorts, scene);
            let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, lamp_view, &self.art, lamp_at, lamp_dist, veil, if seedlings.is_empty() { spare } else { spare * 0.65 }, left * 0.8, left * 0.8);
            let mut next = shop.moment();
            for (a, b) in self.times.done.iter_mut().zip([self.land.stats.painted, self.land.stats.lit, seedlings.len(), self.land.stats.turned as usize]) { *a += b; }
            let n = desks.len() + seedlings.len();
            let t = std::time::Instant::now();
            {
                let land = &self.land;
                let (desk, moment, seedling, shop, art) = (Split::new(&mut desks), Split::new(&mut next), Split::new(&mut seedlings), &shop, &self.art);
                self.pool.run(n, |_, j| if j < desk.len() { unsafe { land.work(desk.at(j), shop, &moment, left * 0.8) } } else { unsafe { seedling.at(j - desk.len()) }.grow(lib, art, &leafy, view); });
            }
            drop(shop);
            self.land.collect(g, next.pop(), desks);
            self.grove.collect(seedlings);
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            self.times.rest += ms;
            self.owed -= ms * threads * share;
            if n == 0 { return; }
        }
    }
}
/// What it takes to find out where everything is to be seen.
struct Crew<'a> {
    pool: &'a Pool, art: &'a Art, models: &'a [OnceLock<Model>], sorts: &'a [Sort], alive: &'a [bool], land: &'a Land, grove: &'a Grove, crowd: &'a Crowd, glare: Option<&'a Blaze>,
    tints: &'a mut Tints, stand: &'a mut stand::Stand, outs: &'a mut Vec<Out>, actors: &'a mut Vec<Out>, puffs: &'a mut Vec<Puff>, bins: &'a mut Vec<Vec<u32>>, times: &'a mut Times,
}
impl Crew<'_> {
    /// Finds out where everything is to be seen, and shares it out over the tiles of the picture: what stands into `outs`, and what
    /// moves by itself into `actors`, if the rest is woven. With `lively` only the latter is asked for. If time is `limited`, some
    /// colours may be a little out of date.
    #[allow(clippy::too_many_arguments)]
    fn set_out(self, (w, h): (usize, usize), g: &Ground, scene: &Scene, lib: &Library, env: &Env, leafy: &Env, view: &View, whole: Option<&View>, fog: (f32, f32), limited: bool, lively: bool) -> Grid {
        // Things are shared out in small portions, so that no core waits long for another.
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.0;
        let t = std::time::Instant::now();
        let sorts = self.sorts;
        let grid = Grid::new(w, h, if whole.is_some() { TL } else { TH });
        for o in &mut *self.outs { o.clear(grid.tiles()); }
        let wide = whole.map(|v| Grid::new(v.size.x as usize, v.size.y as usize, finish::BAND));
        if let Some(g) = &wide { for o in &mut *self.actors { o.clear(g.tiles()); } }
        let mut jobs: Vec<(usize, usize, usize)> = vec![];
        for (i, l) in scene.lists.iter().enumerate() {
            if l.is_empty() || lively && !self.alive[i] && !self.models[i].get().is_some_and(|m| m.lively) { continue; }
            let part = match sorts[i] { Sort::Tree(..) => 400, Sort::House | Sort::Person | Sort::Beast => 24, _ => 80 };
            for a in (0..l.len()).step_by(part) { jobs.push((i, a, (a + part).min(l.len()))); }
        }
        let foggy = self.art.show(env.fog);
        let sun = Sun { env, art: self.art, view, fog: Vec3A::new(foggy[0] as f32, foggy[1] as f32, foggy[2] as f32), fogk: fog, autumn: leafy.autumn(), bare: leafy.bare(), clock: env.time };
        if lively { self.tints.hold(limited); } else { self.tints.turn(limited); }
        let tints = &*self.tints;
        let sun_whole = whole.map(|v| Sun { view: v, ..sun });
        let clouds = &scene.cloud;
        let size_ = vec2(g.map.w as f32, g.map.h as f32);
        let reach = vec2(env.sun.x, env.sun.z) / env.sun.y.max(0.25) * 16.0;
        let cloud = |x: f32, z: f32| -> f32 { if clouds.len() != 128 * 128 { return 1.0; } let q = (vec2(x, z) + reach) / size_ * 128.0; 1.0 - 0.62 / 255.0 * clouds[(q.y.clamp(0.0, 127.0) as usize) * 128 + q.x.clamp(0.0, 127.0) as usize] as f32 };
        let lamps = &scene.lamps.light;
        let lamp = |x: f32, z: f32| -> Vec3A { if lamps.len() != g.map.w * g.map.h { Vec3A::ZERO } else { Vec3A::from_array(bake::lamp_at(lamps, g.map.w, g.map.h, x, z)) } };
        let curve = |v: f32| { let t = (v.max(0.0) * 0.18).sqrt() * (TONE as f32 / TONE_TOP); self.art.curve[(t as usize).min(TONE)] };
        // Light on a tree in the open, and the share of it that is left without the sun.
        let open: [f32; 3] = std::array::from_fn(|i| curve(env.sun_col[i] * 0.62 + env.sky[i] * 0.85).max(0.004));
        let dusk: [f32; 3] = std::array::from_fn(|i| curve(env.sky[i] * 0.85) / open[i]);
        let (land, grove, models, crowd, alive) = (self.land, self.grove, self.models, self.crowd, self.alive);
        let bw = g.map.w / 4;
        let bh = g.map.h / 4;
        let outs = Split::new(&mut *self.outs);
        let actors = Split::new(&mut *self.actors);
        let aside = vec3(env.sun.x, 0.0, env.sun.z).normalize_or(Vec3::X);
        pool_run(self.pool, jobs.len(), |id, j| {
            let out = unsafe { outs.at(id) };
            let (mesh, a, b) = jobs[j];
            let model = models[mesh].get().unwrap();
            for k in &scene.lists[mesh][a..b] {
                let mut k = *k;
                // Shadows know the true lie of the land; the thing itself stands on the simplified one.
                let real = Vec3::from_array(k.pos);
                k.pos[1] += land.sag(g, k.pos[0], k.pos[2]);
                let k = &k;
                let at = Vec3::from_array(k.pos);
                let px = view.px(at);
                match sorts[mesh] {
                    Sort::Tree(kind, var) => {
                        // Trees painted into the ground need not stand on it.
                        let (bx, bz) = ((at.x / 4.0) as usize, (at.z / 4.0) as usize);
                        if bx >= bw || bz >= bh || land.cover[bz * bw + bx] < 3 { continue; }
                        let c = view.vp * at.extend(1.0);
                        if c.w < view.near { continue; }
                        let iw = 1.0 / c.w;
                        let (sx, sy) = ((c.x * iw * 0.5 + 0.5) * view.size.x, (0.5 - c.y * iw * 0.5) * view.size.y);
                        let tall = px * k.scale;
                        if sx < -tall * 1.5 || sy < -tall || sx > view.size.x + tall * 1.5 || sy > view.size.y + tall * 2.5 { continue; }
                        let var = if var == 3 { k.anim[2] % 3 } else { var } as usize;
                        let look = var + if k.extra[1] & 1 == 1 { 3 } else { 0 };
                        let Some(i) = grove.find(kind as usize, look, tall * view.fine, k.tint[3] as f32 / 255.0) else { continue };
                        let im = grove.images[i].as_ref().unwrap();
                        let f = tall / im.ppu;
                        let (x0, y0) = (sx - im.foot.0 * f, sy - im.foot.1 * f);
                        let vis = land.sun(real + Vec3::Y * (model.height * k.scale * 1.04));
                        let was = grove.light_of(i);
                        let lm = lamp(at.x, at.z);
                        let here = env.sun_col * (0.62 * vis * cloud(at.x, at.z)) + env.sky * 0.85 + Vec3::from(lm);
                        // The picture shows the tree in the sun; how much darker it is without was measured when it was painted.
                        let lit = |i: usize| { let (r, r0) = (curve(here[i]) / open[i], dusk[i]); if r0 > 0.97 { r } else { im.shade[i] + (r - r0) / (1.0 - r0) * (1.0 - im.shade[i]) } };
                        // Every tree is a little different, but the snow on all of them is white.
                        let vary = 1.0 - 0.85 * k.tint[3] as f32 / 255.0;
                        let own = (1.0 + (k.extra[1] as f32 / 255.0 * 0.22 - 0.10) * vary) * (1.0 - k.extra[0] as f32 / 255.0 * 0.8);
                        let warm = (k.anim[2] as f32 / 255.0 - 0.5) * 0.14 * vary;
                        let m = (1.0 - sun.mist_at(c.w, at.y) * 0.6) * sun.corner(sx, sy);
                        let tint = std::array::from_fn(|i| (lit(i).max(0.0) * open[i] / curve(was[i]).max(0.004) * own * m * (1.0 + warm * [1.0, 0.0, -1.0][i]) * 256.0).clamp(0.0, 2040.0) as u16);
                        let wind = env.wind.length();
                        let ph = env.time * (1.1 + wind * 3.0) + at.x * 0.55 + at.z * 0.35;
                        let bend = (0.012 + wind * 0.22) * (ph.sin() * 0.7 + (ph * 2.3).sin() * 0.3) * tall * 1.6;
                        let slope = im.lean.1 * iw / view.scale;
                        let put = Put { x0, y0, x1: x0 + im.w as f32 * f, y1: y0 + im.h as f32 * f, z: iw + iw * iw * im.lean.0 * k.scale - (im.h as f32 - im.foot.1) * f * slope, up: slope, bend, tint };
                        let n = out.late.len() as u32;
                        out.late.push(Late::Stamp { put, image: i as u32 });
                        let bins = &mut out.late_bins;
                        grid.touch(put.x0 - bend.abs(), put.y0, put.x1 + bend.abs(), put.y1, |b| bins[b].push((iw, n)));
                    }
                    s => {
                        // What encloses a place must not be measured in its own shade.
                        let round = mesh == lib.misc(Misc::Scaffold) || mesh == lib.misc(Misc::Scaffolding);
                        let house = matches!(s, Sort::House | Sort::HouseFar);
                        // Things at rest keep their colours for a while and rarely ask how bright it is.
                        let spot = || {
                            let gap = if land.crisp(real) { 0.2 } else { 1.1 };
                            let vis = if house || round {
                                let low = real + Vec3::Y * (model.height * 0.30);
                                let foot = if round { land.sun(low + aside * (model.radius * k.scale + gap)) } else {
                                    let [(a, wa), (b, wb)] = model.fronts(k.heading(), k.scale, aside, gap);
                                    (land.sun(low + a) * wa + land.sun(low + b) * wb) / (wa + wb)
                                };
                                [foot, land.sun(real + Vec3::Y * (model.height * k.scale.max(1.0) * 1.03))]
                            } else { [land.sun(real + Vec3::Y * 0.30); 2] };
                            Spot { sun: vis, lamps: lamp(at.x, at.z), shade: cloud(at.x, at.z) }
                        };
                        // What moves by itself is drawn point by point, the rest is woven.
                        let (sun, grid, out, px) = match (&sun_whole, &wide) { (Some(s), Some(g)) if alive[mesh] => (s, g, unsafe { actors.at(id) }, px * view.fine), _ => (&sun, &grid, &mut *out, px) };
                        let small = s == Sort::PersonFar || s == Sort::Person && px < NEAR;
                        if small || s == Sort::Beast && px < NEAR * 0.85 { if !sun.figure(crowd, lib.folk(mesh, k.extra[3]), k, spot(), grid, out) { sun.speck(model, k, spot(), grid, if small { 0.17 } else { 0.30 }, out); } }
                        else if let (Some(s), Some(g), false) = (&sun_whole, &wide, alive[mesh]) {
                            if !lively { sun.place(model, k, &spot, grid, px, Parts::Still, Some(tints), out); }
                            if model.lively { s.place(model, k, &spot, g, px * view.fine, Parts::Moving, Some(tints), unsafe { actors.at(id) }); }
                        } else { sun.place(model, k, &spot, grid, px, Parts::All, Some(tints), out); }
                    }
                }
            }
        });
        if !lively { self.stand.draw(g, env, view, self.art, &sun_room(env), &grid, &mut self.outs[0]); }
        self.times.things = ms(t);
        self.times.tris = self.outs.iter().map(|o| o.tris.len()).sum();
        self.times.late = self.outs.iter().map(|o| o.late.len()).sum();

        let t = std::time::Instant::now();
        let slight = match (whole, &wide) { (Some(v), Some(grid)) => Slight { view: v, grid, out: &mut self.actors[0], land: g, whole: false }, _ => Slight { view, grid: &grid, out: &mut self.outs[0], land: g, whole: true } };
        particles(self.puffs, self.bins, self.glare, scene, view, &grid, slight);
        self.times.puffs = ms(t);
        grid
    }
}
/// People drawn as small pictures become bodies with moving limbs from this many points of the window per unit on.
const NEAR: f32 = 53.0;
/// Draws the late things of one tile, the farthest first. They lie in the caches of other cores and all over the memory, so
/// they are asked for a little ahead.
fn small<T>(t: &mut T, outs: &[Out], crowd: &crowd::Crowd, bin: usize, n: usize, f: impl Fn(&mut T, &Late)) {
    if n == 0 { return; }
    let mut late: Vec<(f32, u32, u32)> = Vec::with_capacity(n);
    for (w, o) in outs.iter().enumerate() { late.extend(o.late_bins[bin].iter().map(|l| (l.0, w as u32, l.1))); }
    late.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let get = |i: usize| late.get(i).map(|&(_, w, i)| &outs[w as usize].late[i as usize]);
    let picture = |l: Option<&Late>| if let Some(Late::Figure { picture, .. }) = l { Some(&crowd.pictures[*picture as usize]) } else { None };
    for i in 0..9 { if let Some(l) = get(i) { soon(l); } }
    for i in 0..5 { if let Some(p) = picture(get(i)) { soon(p); } }
    for i in 0..late.len() {
        if let Some(l) = get(i + 9) { soon(l); }
        if let Some(p) = picture(get(i + 5)) { soon(p); }
        if let Some(Some(p)) = picture(get(i + 2)) { p.cut.soon(); }
        f(t, get(i).unwrap());
    }
}
/// Asks for something that will be needed in a moment.
#[inline(always)]
#[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))]
pub fn soon<T>(v: &T) {
    #[cfg(target_arch = "x86_64")]
    unsafe {
        use std::arch::x86_64::*;
        let at = v as *const T as *const i8;
        _mm_prefetch::<_MM_HINT_T0>(at);
        _mm_prefetch::<_MM_HINT_T0>(at.add(std::mem::size_of::<T>().max(1) - 1));
    }
}
/// How particles are shared out when the picture is woven: `out` takes those that are too thin and too quick for it, in
/// points of the window, and the land tells what floats high above it. In a `whole` picture only the shadows of the living
/// need such care, for they lie closer to the ground than anything else.
struct Slight<'a> { view: &'a View, grid: &'a Grid, out: &'a mut Out, land: &'a Ground, whole: bool }
impl Slight<'_> {
    /// Takes a particle if it is small enough.
    fn take(&mut self, s: &Sprite, at: Vec3, light: [f32; 3]) -> bool {
        if s.pic as u8 == crate::gfx::noise::Pic::Shadow as u8 { return self.blot(s, at); }
        let line = s.pic as u8 == crate::gfx::noise::Pic::Line as u8;
        if self.whole && !line { return false; }
        if s.mode > 0.5 && !(1.5..2.5).contains(&s.mode) { return false; }
        // The bright part of a picture is less than half as wide as the whole. A leaf is broader and much shorter.
        let (wide, long) = if line { (1.0, 1.0) } else if s.pic as u8 == crate::gfx::noise::Pic::Leaf as u8 { if s.mode < 0.5 { (0.48, 0.0) } else { (0.62, 0.33) } } else { (0.385, 0.92) };
        let half = s.size * self.view.px(at) * wide;
        if half > 3.0 && !line { return false; }
        let d = if s.mode < 0.5 { Vec3::ZERO } else { Vec3::from_array(s.dir) * (s.size * s.long * long) };
        let (Some((a, wa)), Some((b, wb))) = (self.view.project(at - d), self.view.project(at + d)) else { return true };
        let d = Dash { a: a.to_array(), b: b.to_array(), z: [1.0 / wa, 1.0 / wb], half: half.max(0.4), light, strength: s.col[3].min(1.0), add: s.add };
        let (id, e, w) = (self.out.late.len() as u32, d.ends(), 1.0 / wa.min(wb));
        self.out.late.push(Late::Dash(d));
        let bins = &mut self.out.late_bins;
        self.grid.touch(e[0], e[1], e[2], e[3], |b| bins[b].push((w, id)));
        true
    }
}
impl Slight<'_> {
    /// Shadows of those who walk go with them. Woven into the land they would leave a trail of dots behind.
    fn blot(&mut self, s: &Sprite, at: Vec3) -> bool {
        let (a, b) = if s.mode > 2.5 {
            // Across its length it leans with the land as well.
            let d = Vec3::from_array(s.dir);
            let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
            let (p, r) = (vec2(at.x, at.z), vec2(side.x, side.z) * s.size.max(0.2));
            let rise = (self.land.surface(p + r) - self.land.surface(p - r)) / (2.0 * s.size.max(0.2));
            (d * s.size * s.long, (side + Vec3::Y * rise.clamp(-1.5, 1.5)) * s.size)
        } else if s.mode > 0.5 && s.mode < 1.5 { (vec3(1.0, s.dir[0], 0.0) * s.size, vec3(0.0, s.dir[2], 1.0) * s.size) } else { return false };
        let (Some((c, w)), Some((pa, wa)), Some((pb, wb))) = (self.view.project(at), self.view.project(at + a), self.view.project(at + b)) else { return true };
        // The land drawn here is a little simpler than the true one, and a shadow must not sink into it.
        let z = 1.0015 / w;
        let d = Blot { c: c.to_array(), a: (pa - c).to_array(), b: (pb - c).to_array(), z: [z, 1.0015 / wa - z, 1.0015 / wb - z], dark: s.col[3].min(1.0) };
        let (id, e) = (self.out.late.len() as u32, d.ends());
        self.out.late.push(Late::Blot(d));
        let bins = &mut self.out.late_bins;
        // Everything else stands on the ground and comes later.
        self.grid.touch(e[0], e[1], e[2], e[3], |b| bins[b].push((-1.0, id)));
        true
    }
}
fn particles(puffs: &mut Vec<Puff>, puff_bins: &mut Vec<Vec<u32>>, glare: Option<&Blaze>, scene: &Scene, view: &View, grid: &Grid, mut slight: Slight) {
    puffs.clear();
    puff_bins.resize_with(grid.tiles(), Vec::new);
    for b in &mut *puff_bins { b.clear(); }
    let mut order: Vec<(f32, u32)> = scene.sprites.iter().enumerate().map(|(i, s)| ((Vec3::from_array(s.pos) - view.eye).dot(view.fwd), i as u32)).filter(|s| s.0 > view.near).collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i) in order {
        let s: &Sprite = &scene.sprites[i as usize];
        // Hardly a shade of grey: nobody sees it, but a large one costs as much as any other.
        if s.col[3] < 0.012 || s.size <= 0.0 { continue; }
        let at = Vec3::from_array(s.pos);
        let light = Vec3::new(s.col[0], s.col[1], s.col[2]);
        let light = match glare { Some(b) if s.add > 0.5 || light.max_element() > 1.5 => light * b.spare(at), _ => light }.to_array();
        if slight.take(s, at, light) { continue; }
        let (sn, cs) = s.spin.sin_cos();
        let mut q = [P::default(); 4];
        let mut ok = true;
        for (k, (x, y)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let r = vec2(x * cs - y * sn, x * sn + y * cs) * s.size;
            let p = if s.mode < 0.5 { at + view.right * r.x + view.up * r.y } else if s.mode < 1.5 { at + vec3(r.x, r.x * s.dir[0] + r.y * s.dir[2], r.y) } else { let d = Vec3::from_array(s.dir); let side = d.cross(if s.mode > 2.5 { Vec3::Y } else { view.fwd }).normalize_or(view.right); at + side * x * s.size + d * y * s.size * s.long };
            // Upright puffs step towards the eye, so that the ground does not cut them in half.
            match view.project(p) { Some((v, w)) => q[k] = P { x: v.x, y: v.y, z: if s.mode < 0.5 { 1.0 / (w - s.size * 0.75).max(view.near) } else if s.mode < 1.5 || s.mode > 2.5 { 1.001 / w } else { 1.0 / w } }, None => ok = false }
        }
        let far = (at - view.eye).dot(view.fwd);
        let soft = if s.mode < 0.5 { s.size * 0.75 } else if s.mode < 1.5 || s.mode > 2.5 { far * 0.0004 } else { (s.size * 0.5).min(0.4) } / (far * far);
        if !ok { continue; }
        let id = puffs.len() as u32;
        let (x0, x1) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        let (y0, y1) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        // Smoke hides whoever stands below it. The light of a blast hides everybody inside it.
        let veil = !slight.whole && if s.add < 0.5 { at.y > slight.land.height(vec2(at.x, at.z)) + 0.7 } else { s.size > 1.5 && light[0].max(light[1]) > 2.0 };
        puffs.push(Puff { q, pic: s.pic as usize, light, a: s.col[3].min(1.0), add: s.add, soft, veil });
        let bins = &mut *puff_bins;
        grid.touch(x0, y0, x1, y1, |b| bins[b].push(id));
    }
}
/// Everything that throws a shadow on the ground, ready to be laid into a table.
fn casters<'a>(casts: &'a [OnceLock<Cast>], sorts: &'a [Sort], scene: &'a Scene) -> impl Fn(&mut Shade) + Sync + 'a {
    move |s: &mut Shade| {
            for (i, list) in scene.lists.iter().enumerate() {
                let Some(cast) = casts[i].get().filter(|c| !list.is_empty() && !matches!(c, Cast::None)) else { continue };
                for k in list {
                    let at = Vec3::from_array(k.pos);
                    match cast {
                        Cast::Crown { r, h, sharp, twigs, dead } => {
                            let (r, tall, bare) = (r * k.scale, h * k.scale, if *dead { 1.0 } else if twigs.is_empty() { 0.0 } else { s.bare });
                            if s.last() { if bare > 0.0 && s.covers(vec2(at.x, at.z), r + 1.0 + tall * s.reach()) { s.branches(at, k.rot, k.scale, [r, tall], twigs, bare); } }
                            else if s.covers(vec2(at.x, at.z), r + 1.0) { s.crown(at, r, tall, *sharp, bare); }
                        }
                        Cast::Solid(_) if s.last() => {}
                        Cast::Solid(t) => { if !matches!(sorts[i], Sort::House | Sort::HouseFar) || !s.covers(vec2(at.x, at.z), 4.0) { continue; } let top = if k.cut < 1e5 { k.cut } else { f32::MAX }; let [cs, sn] = k.heading(); let q = |p: Vec3| { let p = p * k.scale; at + vec3(p.x * k.rot[0] - p.z * sn, p.y.min(top) + p.x * k.lean(), p.x * k.rot[1] + p.z * cs) }; for (t, _) in t.iter().filter(|t| t.1 * k.scale < top) { s.solid([q(t[0]), q(t[1]), q(t[2])]); } }
                        Cast::None => {}
                    }
                }
            }
    }
}
fn pool_run(p: &Pool, n: usize, f: impl Fn(usize, usize) + Sync) { p.run(n, f); }
/// The room with the cabinet has its own lamp.
fn sun_room(e: &Env) -> [Vec3; 2] { [e.sun_col * 0.35, e.sky * 0.6] }
