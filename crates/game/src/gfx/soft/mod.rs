//! Renderer for computers without a graphics card. It draws the same scene as the other one, on all processor cores, and
//! gets its speed from remembering: the ground and the trees are painted rarely and only put together in every frame.
pub mod art;
pub mod bake;
pub mod crowd;
pub mod grove;
pub mod land;
pub mod raster;
pub mod shade;
pub mod simd;
pub mod things;
pub mod finish;
mod stand;

use super::cam::{Ahead, View};
use super::env::Env;
use super::ground::Ground;
use super::scene::{Library, Scene, Sort, Sprite};
use crate::pool::{Pool, Split};
use art::*;
use crowd::Crowd;
use glam::{Vec3, Vec3A, vec2, vec3};
use grove::Grove;
use land::Land;
use raster::*;
use shade::Shade;
use things::*;

pub struct Soft {
    pool: Pool,
    art: Art,
    models: Vec<Model>,
    sorts: Vec<Sort>,
    casts: Vec<Cast>,
    pub land: Land,
    grove: Grove,
    crowd: Crowd,
    stand: stand::Stand,
    outs: Vec<Out>,
    tiles: Vec<Tile>,
    puffs: Vec<Puff>,
    puff_bins: Vec<Vec<u32>>,
    pub smooth_edges: bool,
    pub times: Times,
    /// Milliseconds of processor time that work in the background still has to get.
    owed: f32,
    /// How many usual frames the last one took. Slow pictures must not hold up the light and the season.
    pace: f32,
}
/// Shape of a thing for its shadow.
enum Cast { None, Solid(Vec<[Vec3; 3]>), Crown { r: f32, h: f32, sharp: f32 } }
/// Milliseconds spent in the last frame.
#[derive(Default, Clone, Copy, Debug)]
pub struct Times { /** Processor time of the last step: things, ground, late things, particles, finishing, work in the background. */ pub parts: [f32; 6], pub land: f32, pub trees: f32, pub things: f32, pub puffs: f32, pub raster: f32, pub all: f32, pub tris: usize, pub late: usize, /** Work in the background, counted since the start: pictures of the ground painted and lit anew, pictures of trees, changes of light. */ pub done: [usize; 4], /** Pictures shown with ground lit for another moment, and with ground less sharp than it should be. */ pub flaws: [usize; 2], /** Milliseconds spent between frames since the start. */ pub rest: f32 }

impl Soft {
    pub fn new(lib: &Library, threads: usize) -> Soft {
        let pool = Pool::new(threads);
        let n = lib.meshes.len();
        let mut models: Vec<Option<Model>> = (0..n).map(|_| None).collect();
        { let s = Split::new(&mut models); pool.run(n, |_, i| unsafe { *s.at(i) = Some(Model::new(&lib.meshes[i])) }); }
        let sorts: Vec<Sort> = (0..n).map(|i| lib.sort(i)).collect();
        let casts = (0..n).map(|i| {
            let m = &lib.meshes[i];
            if m.index.is_empty() { return Cast::None; }
            match sorts[i] {
                Sort::House | Sort::HouseFar | Sort::Ship | Sort::Misc => { let at = |i: u32| Vec3::from_array(m.verts[i as usize].pos); Cast::Solid(m.index.chunks_exact(3).map(|t| [at(t[0]), at(t[1]), at(t[2])]).filter(|t| (t[1] - t[0]).cross(t[2] - t[0]).length() > 0.03).collect()) }
                Sort::Tree(k, _) => Cast::Crown { r: m.radius * 0.88, h: m.height, sharp: if k == 3 { 1.0 } else { 0.0 } },
                _ => Cast::None,
            }
        }).collect();
        let outs = (0..pool.size()).map(|_| Out::default()).collect();
        let tiles = (0..pool.size()).map(|_| Tile::new()).collect();
        Soft { pool, art: Art::new(), models: models.into_iter().map(|m| m.unwrap()).collect(), sorts, casts, land: Land::new(), grove: Grove::new(), crowd: Crowd::new(), stand: stand::Stand::default(), outs, tiles, puffs: vec![], puff_bins: vec![], smooth_edges: true, times: Times::default(), owed: 0.0, pace: 1.0 }
    }
    /// Another world is coming.
    pub fn reset(&mut self) { self.land.reset(); self.stand.clear(); }
    /// Takes over what has changed on the land. `over` is a map to be laid over it and whether it shows something new.
    pub fn sync(&mut self, g: &mut Ground, over: Option<(&[[u8; 4]], bool)>) {
        if let Some((o, other)) = over { self.land.veil(o, other); }
        if !g.stale.is_empty() { self.stand.stale = true; }
        self.land.soil(g);
    }

    pub fn pool(&self) -> &Pool { &self.pool }
    /// Draws one picture into `frame`. `aim` is the time a frame should take, in milliseconds (0: as long as it needs);
    /// `veil` the strength of the map laid over the land, `ahead` what will be seen next.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &mut [u32], size: (u32, u32), g: &Ground, scene: &Scene, lib: &Library, env: &Env, view: &View, ahead: Option<&Ahead>, zoom: f32, aim: f32, veil: f32) {
        let t0 = std::time::Instant::now();
        let ms = |t: std::time::Instant| t.elapsed().as_secs_f32() * 1000.0;
        let (w, h) = (size.0 as usize, size.1 as usize);
        let calm = env.calm();
        assert_eq!(frame.len(), w * h);
        let fog = (env.air(zoom), env.dawn(zoom));
        let k = if view.fwd.y < -0.02 { view.eye.y / -view.fwd.y } else { 100.0 };
        let focus = vec2(view.eye.x + view.fwd.x * k, view.eye.z + view.fwd.z * k);
        let (lamp_at, lamp_dist, lamp_view) = ahead.filter(|a| a.soon).map_or((focus, k, view), |a| (a.at, a.dist, &a.view));
        let (casts, sorts) = (&self.casts, &self.sorts);
        let caster = casters(casts, sorts, scene);
        // The coarsest pictures have to be there before anything can be shown.
        while self.land.blank(g) {
            let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, view, &self.art, focus, k, veil, 1e6, 1e6);
            let mut next = shop.moment();
            { let (land, shop, d, n) = (&self.land, &shop, Split::new(&mut desks), Split::new(&mut next)); self.pool.run(d.len(), |_, i| unsafe { land.work(d.at(i), shop, &n, 1e6) }); }
            self.land.collect(next.pop(), desks);
        }
        self.land.prepare(g, scene, env, view, ahead, &self.art, &self.pool, focus, k, fog);
        // Work in the background belongs between frames, see `rest`. Beside drawing only what cannot wait any longer is done:
        // places seen for the first time are blurred until they are painted, which is worth a few slower frames.
        // After a jump almost everything is missing, and then a second of slower frames is better than three of blur.
        let missing = self.land.stats.missing;
        self.times.flaws[0] += (self.land.stats.stale > 0) as usize;
        self.times.flaws[1] += (missing > 0) as usize;
        let (fresh, blurred) = (missing > 60, missing + self.land.stats.coming > 5);
        let slow = self.pace;
        self.owed = (self.owed + (if blurred { 9.0 } else { 5.0 }) * slow).min(30.0 * slow);
        // Somebody who has just laid a map over the land is waiting for it.
        let spare = if aim <= 0.0 { 1e6 } else if self.land.hasty { 60.0 } else if fresh { 26.0 } else if self.owed > 14.0 { (if blurred { 9.0 } else { 4.0 }) * slow } else { 0.0 };
        let leafy = self.leafy(&calm);
        let mut seedlings = if spare > 0.0 { self.grove.plan(&leafy, view, spare * 0.35) } else { vec![] };
        // Nobody should be a mere patch of colour for longer than a moment.
        let pitch = (-view.fwd.y).clamp(-1.0, 1.0).asin();
        let mut sketches = self.crowd.plan(pitch, if aim <= 0.0 { 1e6 } else { 3.0 });
        let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, lamp_view, &self.art, lamp_at, lamp_dist, veil, if seedlings.is_empty() { spare } else { spare * 0.65 }, 1e6);
        let mut next = shop.moment();
        for (a, b) in self.times.done.iter_mut().zip([self.land.stats.painted, self.land.stats.lit, seedlings.len(), self.land.stats.turned as usize]) { *a += b; }
        self.times.land = ms(t0);

        // Things are shared out in small portions, so that no core waits long for another.
        let t = std::time::Instant::now();
        let grid = Grid::new(w, h);
        for o in &mut self.outs { o.clear(grid.tiles()); }
        let mut jobs: Vec<(usize, usize, usize)> = vec![];
        for (i, l) in scene.lists.iter().enumerate() {
            if l.is_empty() { continue; }
            let part = match sorts[i] { Sort::Tree(..) => 400, Sort::House | Sort::Person | Sort::Beast => 24, _ => 80 };
            for a in (0..l.len()).step_by(part) { jobs.push((i, a, (a + part).min(l.len()))); }
        }
        let foggy = self.art.show(env.fog);
        let sun = Sun { env, art: &self.art, view, fog: Vec3A::new(foggy[0] as f32, foggy[1] as f32, foggy[2] as f32), fogk: fog, autumn: leafy.autumn(), bare: leafy.bare(), clock: env.time };
        let clouds = &scene.cloud;
        let size_ = vec2(g.map.w as f32, g.map.h as f32);
        let reach = vec2(env.sun.x, env.sun.z) / env.sun.y.max(0.25) * 16.0;
        let cloud = |x: f32, z: f32| -> f32 { if clouds.len() != 128 * 128 { return 1.0; } let q = (vec2(x, z) + reach) / size_ * 128.0; 1.0 - 0.62 / 255.0 * clouds[(q.y.clamp(0.0, 127.0) as usize) * 128 + q.x.clamp(0.0, 127.0) as usize] as f32 };
        let lamps = &scene.light;
        let lamp = |x: f32, z: f32| -> Vec3A { if lamps.len() != g.map.w * g.map.h { Vec3A::ZERO } else { Vec3A::from_array(bake::lamp_at(lamps, g.map.w, g.map.h, x, z)) } };
        let curve = |v: f32| { let t = (v.max(0.0) * 0.18).sqrt() * (TONE as f32 / TONE_TOP); self.art.curve[(t as usize).min(TONE)] };
        let (land, grove, models, crowd) = (&self.land, &self.grove, &self.models, &self.crowd);
        let bw = g.map.w / 4;
        let bh = g.map.h / 4;
        let outs = Split::new(&mut self.outs);
        let aside = vec3(env.sun.x, 0.0, env.sun.z).normalize_or(Vec3::X);
        pool_run(&self.pool, jobs.len(), |id, j| {
            let out = unsafe { outs.at(id) };
            let (mesh, a, b) = jobs[j];
            let model = &models[mesh];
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
                        let Some(i) = grove.find(kind as usize, look, tall, k.tint[3] as f32 / 255.0) else { continue };
                        let im = grove.images[i].as_ref().unwrap();
                        let f = tall / im.ppu;
                        let (x0, y0) = (sx - im.foot.0 * f, sy - im.foot.1 * f);
                        let vis = land.sun(real + Vec3::Y * (model.height * k.scale * 1.04));
                        let was = grove.light_of(i);
                        let lm = lamp(at.x, at.z);
                        let here = env.sun_col * (0.62 * vis * cloud(at.x, at.z)) + env.sky * 0.85 + Vec3::from(lm);
                        let own = (0.90 + 0.22 * (k.extra[1] as f32 / 255.0)) * (1.0 - k.extra[0] as f32 / 255.0 * 0.8);
                        let warm = (k.anim[2] as f32 / 255.0 - 0.5) * 0.14;
                        let m = (1.0 - sun.mist_at(c.w, at.y) * 0.6) * sun.corner(sx, sy);
                        let tint = std::array::from_fn(|i| (curve(here[i]) / curve(was[i]).max(0.004) * own * m * (1.0 + warm * [1.0, 0.0, -1.0][i]) * 256.0).clamp(0.0, 2040.0) as u16);
                        let wind = env.wind.length();
                        let ph = env.time * (1.1 + wind * 3.0) + at.x * 0.55 + at.z * 0.35;
                        let bend = (0.012 + wind * 0.22) * (ph.sin() * 0.7 + (ph * 2.3).sin() * 0.3) * tall * 1.6;
                        let slope = (-view.fwd.y / (1.0 - view.fwd.y * view.fwd.y).sqrt().max(0.05)) * iw / view.scale;
                        let put = Put { x0, y0, x1: x0 + im.w as f32 * f, y1: y0 + im.h as f32 * f, z: iw - (im.h as f32 - im.foot.1) * f * slope, up: slope, bend, tint };
                        let n = out.late.len() as u32;
                        out.late.push(Late::Stamp { put, image: i as u32 });
                        let bins = &mut out.late_bins;
                        grid.touch(put.x0 - bend.abs(), put.y0, put.x1 + bend.abs(), put.y1, |b| bins[b].push((iw, n)));
                    }
                    s => {
                        let own = if matches!(s, Sort::House | Sort::HouseFar) { model.radius * 0.75 } else { 0.0 };
                        let vis = if own > 0.0 { [land.sun(real + aside * (own + 0.2) + Vec3::Y * (model.height * 0.30)), land.sun(real + Vec3::Y * (model.height * k.scale.max(1.0) * 1.03))] } else { [land.sun(real + Vec3::Y * 0.30); 2] };
                        let spot = Spot { sun: vis, lamps: lamp(at.x, at.z), shade: cloud(at.x, at.z) };
                        let small = s == Sort::PersonFar || s == Sort::Person && px < 24.0;
                        if small || s == Sort::Beast && px < 20.0 { if !sun.figure(crowd, lib.folk(mesh, k.extra[3]), k, spot, &grid, out) { sun.speck(model, k, spot, &grid, if small { 0.17 } else { 0.30 }, out); } }
                        else { sun.place(model, k, spot, &grid, px, out); }
                    }
                }
            }
        });
        self.stand.draw(g, env, view, &self.art, &sun_room(env), &grid, &mut self.outs[0]);
        self.times.things = ms(t);
        self.times.tris = self.outs.iter().map(|o| o.tris.len()).sum();
        self.times.late = self.outs.iter().map(|o| o.late.len()).sum();

        let t = std::time::Instant::now();
        particles(&mut self.puffs, &mut self.puff_bins, &self.art, scene, view, &grid);
        self.times.puffs = ms(t);

        // Put everything together, tile by tile.
        let t = std::time::Instant::now();
        let back = 0x0a0706;
        let (outs, land, art, grove, crowd, puffs, puff_bins) = (&self.outs, &self.land, &self.art, &self.grove, &self.crowd, &self.puffs, &self.puff_bins);
        let tiles = Split::new(&mut self.tiles);
        let frame = Split::new(frame);
        let edges = self.smooth_edges;
        let patience = if aim <= 0.0 { 1e6 } else { 2.5 };
        let planted = desks.len() + seedlings.len();
        let chores = planted + sketches.len();
        let (desk, moment, seedling, sketch, shop) = (Split::new(&mut desks), Split::new(&mut next), Split::new(&mut seedlings), Split::new(&mut sketches), &shop);
        let mut clocks = vec![[0.0f32; 6]; self.pool.size()];
        let clock = Split::new(&mut clocks);
        self.pool.run(chores + grid.tiles(), |id, j| {
            let t = unsafe { tiles.at(id) };
            let spent = unsafe { clock.at(id) };
            let mut last = std::time::Instant::now();
            // Long jobs go first, so that no core is left with one at the end.
            if j < desk.len() { unsafe { land.work(desk.at(j), shop, &moment, patience) }; spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            if j < planted { unsafe { seedling.at(j - desk.len()) }.grow(lib, art, &leafy, view); spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            if j < chores { unsafe { sketch.at(j - planted) }.draw(lib, art); spent[5] += last.elapsed().as_secs_f32() * 1000.0; return; }
            let j = j - chores;
            let mut mark = |i: usize| { let n = std::time::Instant::now(); spent[i] += (n - last).as_secs_f32() * 1000.0; last = n; };
            let (cx, cy) = ((j as i32 % grid.cols) * TW as i32, (j as i32 / grid.cols) * TH as i32);
            let (cw, ch) = ((TW as i32).min(grid.w - cx), (TH as i32).min(grid.h - cy));
            // Two pixels around the tile are drawn as well, for smoothing across the seam.
            t.start(cx - 2, cy - 2, cw + 4, ch + 4, back);
            for o in outs { for &i in &o.bins[j] { paint(t, &o.tris[i as usize], art); } }
            mark(0);
            land.draw(t);
            mark(1);
            let n: usize = outs.iter().map(|o| o.late_bins[j].len()).sum();
            if n > 0 {
                let mut late: Vec<(f32, u32, u32)> = Vec::with_capacity(n);
                for (w, o) in outs.iter().enumerate() { late.extend(o.late_bins[j].iter().map(|l| (l.0, w as u32, l.1))); }
                late.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                for (_, w, i) in late { match &outs[w as usize].late[i as usize] {
                    Late::Dot { x0, y0, x1, y1, z, c } => dot(t, *x0, *y0, *x1, *y1, *z, *c),
                    Late::Figure { put, picture } => { let p = crowd.pictures[*picture as usize].as_ref().unwrap(); figure(t, put, p.w, p.h, &p.body, &p.cloth); }
                    Late::Stamp { put, image } => { let im = grove.images[*image as usize].as_ref().unwrap(); stamp(t, put, &Stamp { tex: &im.tex, w: im.w, h: im.h }); }
                } }
            }
            mark(2);
            for &i in &puff_bins[j] { puff(t, &puffs[i as usize], &art.sheet); }
            mark(3);
            finish::done(t, cx as usize, cy as usize, cw as usize, ch as usize, w, edges, &frame);
            mark(4);
        });
        self.times.parts = std::array::from_fn(|i| clocks.iter().map(|c| c[i]).sum());
        self.owed = (self.owed - self.times.parts[5]).max(-20.0);
        self.land.collect(next.pop(), desks);
        self.grove.collect(seedlings);
        self.crowd.collect(sketches);
        self.times.raster = ms(t);
        self.times.all = ms(t0);
        if aim > 0.0 { self.pace += ((self.times.all / 16.7).clamp(1.0, 6.0) - self.pace) * 0.2; }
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
            if left < 1.2 || self.owed < -15.0 && self.land.stats.missing + self.land.stats.coming <= 5 { return; }
            // Two threads often share one core, so four of them do the work of a little more than two.
            let spare = (left * threads * share).min(24.0);
            let leafy = self.leafy(&calm);
            let mut seedlings = self.grove.plan(&leafy, view, spare * 0.35);
            let caster = casters(&self.casts, &self.sorts, scene);
            let (mut shop, mut desks) = self.land.plan(g, scene, &caster, &calm, lamp_view, &self.art, lamp_at, lamp_dist, veil, if seedlings.is_empty() { spare } else { spare * 0.65 }, left * 0.8);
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
            self.land.collect(next.pop(), desks);
            self.grove.collect(seedlings);
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            self.times.rest += ms;
            self.owed -= ms * threads * share;
            if n == 0 { return; }
        }
    }
}
fn particles(puffs: &mut Vec<Puff>, puff_bins: &mut Vec<Vec<u32>>, art: &Art, scene: &Scene, view: &View, grid: &Grid) {
    puffs.clear();
    puff_bins.resize_with(grid.tiles(), Vec::new);
    for b in &mut *puff_bins { b.clear(); }
    let mut order: Vec<(f32, u32)> = scene.sprites.iter().enumerate().map(|(i, s)| ((Vec3::from_array(s.pos) - view.eye).dot(view.fwd), i as u32)).filter(|s| s.0 > view.near).collect();
    order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i) in order {
        let s: &Sprite = &scene.sprites[i as usize];
        if s.col[3] < 0.004 || s.size <= 0.0 { continue; }
        let at = Vec3::from_array(s.pos);
        let (sn, cs) = s.spin.sin_cos();
        let mut q = [P::default(); 4];
        let mut ok = true;
        for (k, (x, y)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            let r = vec2(x * cs - y * sn, x * sn + y * cs) * s.size;
            let p = if s.mode < 0.5 { at + view.right * r.x + view.up * r.y } else if s.mode < 1.5 { at + vec3(r.x, 0.0, r.y) } else { let d = Vec3::from_array(s.dir); let side = d.cross(if s.mode > 2.5 { Vec3::Y } else { view.fwd }).normalize_or(view.right); at + side * x * s.size + d * y * s.size * s.long };
            // Upright puffs step towards the eye, so that the ground does not cut them in half.
            match view.project(p) { Some((v, w)) => q[k] = P { x: v.x, y: v.y, z: if s.mode < 0.5 { 1.0 / (w - s.size * 0.75).max(view.near) } else if s.mode < 1.5 || s.mode > 2.5 { 1.001 / w } else { 1.0 / w } }, None => ok = false }
        }
        let far = (at - view.eye).dot(view.fwd);
        let soft = if s.mode < 0.5 { s.size * 0.75 } else if s.mode < 1.5 || s.mode > 2.5 { far * 0.0004 } else { (s.size * 0.5).min(0.4) } / (far * far);
        if !ok { continue; }
        let c = art.show(vec3(s.col[0], s.col[1], s.col[2])).map(|v| v as f32);
        let id = puffs.len() as u32;
        let (x0, x1) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        let (y0, y1) = q.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.y), a.1.max(p.y)));
        puffs.push(Puff { q, pic: s.pic as usize, col: c, a: s.col[3].min(1.0), add: s.add, soft });
        let bins = &mut *puff_bins;
        grid.touch(x0, y0, x1, y1, |b| bins[b].push(id));
    }
}
/// Everything that throws a shadow on the ground, ready to be laid into a table.
fn casters<'a>(casts: &'a [Cast], sorts: &'a [Sort], scene: &'a Scene) -> impl Fn(&mut Shade) + Sync + 'a {
    move |s: &mut Shade| {
            for (i, list) in scene.lists.iter().enumerate() {
                if list.is_empty() || matches!(casts[i], Cast::None) { continue; }
                for k in list {
                    let at = Vec3::from_array(k.pos);
                    match &casts[i] {
                        Cast::Crown { r, h, sharp } => { let r = r * k.scale; if s.covers(vec2(at.x, at.z), r + 1.0) { s.crown(at, r, h * k.scale, *sharp); } }
                        Cast::Solid(t) => { if !matches!(sorts[i], Sort::House | Sort::HouseFar) || !s.covers(vec2(at.x, at.z), 4.0) { continue; } let top = if k.cut < 1e5 { k.cut } else { f32::MAX }; let q = |p: Vec3| { let p = p * k.scale; at + vec3(p.x * k.rot[0] - p.z * k.rot[1], p.y.min(top), p.x * k.rot[1] + p.z * k.rot[0]) }; for t in t { s.solid([q(t[0]), q(t[1]), q(t[2])]); } }
                        Cast::None => {}
                    }
                }
            }
    }
}
fn pool_run(p: &Pool, n: usize, f: impl Fn(usize, usize) + Sync) { p.run(n, f); }
/// The room with the cabinet has its own lamp.
fn sun_room(e: &Env) -> [Vec3; 2] { [e.sun_col * 0.35, e.sky * 0.6] }
