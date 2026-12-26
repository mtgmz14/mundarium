//! World generation: plates, noise, erosion, climate, rivers, soil, plants and ore.
use crate::map::*;
use crate::util::*;
use glam::{Vec2, vec2};
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::BinaryHeap;

/// Orders heights inside a binary heap without floating point comparisons.
#[inline] fn key(h: f32) -> i32 { (h * 4096.0) as i32 }

pub fn generate(cfg: &MapCfg) -> Map {
    let n = cfg.size as usize;
    let mut map = Map::new(n, n);
    let mut rng = Rng::new(cfg.seed);
    let s = (cfg.seed ^ (cfg.seed >> 32)) as u32;
    elevation(&mut map, cfg, &mut rng, s);
    erode(&mut map, &mut rng, s);
    hollows(&mut map, &mut rng, s);
    settle_slopes(&mut map, 36, s);
    sea(&mut map);
    breach(&mut map);
    climate(&mut map, cfg, s);
    rivers(&mut map);
    soil(&mut map, s);
    for c in 0..map.len() { map.classify(c); }
    plants(&mut map, &mut rng, s);
    ores(&mut map, cfg, s);
    map
}

fn elevation(map: &mut Map, cfg: &MapCfg, rng: &mut Rng, s: u32) {
    let (w, h) = (map.w, map.h);
    let size = w as f32;
    // Plates: mountains rise where some of them meet.
    let k = 6 + (size / 90.0) as usize;
    let sites: Vec<Vec2> = (0..k).map(|_| vec2(rng.f(), rng.f()) * size).collect();
    let strength: Vec<f32> = (0..k * k).map(|_| if rng.chance(0.55) { rng.range(0.45, 1.0) } else { 0.0 }).collect();
    let twin = rng.range(0.0, std::f32::consts::TAU);
    let axis = vec2(m::cos(twin), m::sin(twin));

    let mut field = vec![0.0f32; w * h];
    let mut warped = vec![Vec2::ZERO; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = vec2(x as f32, y as f32);
            let q = p + vec2(fbm(p.x / 105.0, p.y / 105.0, 5, s), fbm(p.x / 105.0 + 31.0, p.y / 105.0, 5, s ^ 0x55)) * 84.0;
            warped[y * w + x] = q;
            let u = q / size * 2.0 - Vec2::ONE;
            let edge = {
                // Distance to the frame, unwarped, so that no land is cut off by it.
                // Corners are rounded, otherwise continents come out square.
                let e = (p / size * 2.0 - Vec2::ONE).abs();
                let box_r = m::pow(m::pow(e.x, 3.2) + m::pow(e.y, 3.2), 1.0 / 3.2);
                smooth(1.0, 0.82, box_r + fbm(p.x / 40.0, p.y / 40.0, 3, s ^ 0x8888) * 0.11)
            };
            let r = u.length();
            let detail = fbm(q.x / 95.0, q.y / 95.0, 5, s ^ 0x1234);
            // Bays and headlands on the scale of the whole map keep outlines different from seed to seed.
            let grand = fbm(q.x / size * 3.1 + 7.7, q.y / size * 3.1, 2, s ^ 0x9e3);
            let v = match cfg.shape {
                Shape::Continent => 1.0 - r * 1.05 + detail * 0.9 + grand * 1.5,
                Shape::Twins => { let a = u.dot(axis); 0.75 - (a.abs() - 0.55).abs() * 1.5 - (r - 0.5).max(0.0) * 0.8 + detail * 0.8 - (1.0 - smooth(0.02, 0.22, a.abs())) * 0.6 + grand * 0.7 }
                Shape::Archipelago => detail * 0.8 + 1.1 * gnoise(p.x / 46.0, p.y / 46.0, s ^ 0x99) + 0.5 * gnoise(p.x / 21.0, p.y / 21.0, s ^ 0x98) - r * 0.25,
                Shape::InnerSea => 0.55 - (r - 0.64).abs() * 1.6 + detail * 0.7 + grand * 0.8,
                Shape::Highlands => 1.0 - r * 0.95 + detail * 0.8 + grand * 1.0,
            };
            field[y * w + x] = (v + 2.0) * edge - 2.0;
        }
    }
    // The land share asked for decides where the shoreline falls.
    let mut sorted = field.clone();
    let share = cfg.land.clamp(0.08, 0.85) * match cfg.shape { Shape::Archipelago => 0.66, Shape::InnerSea => 0.86, _ => 1.0 };
    let cut = ((1.0 - share) * (sorted.len() - 1) as f32) as usize;
    let (_, &mut thr, _) = sorted.select_nth_unstable_by(cut, f32::total_cmp);
    let top = field.iter().fold(f32::MIN, |a, &b| a.max(b)) - thr;

    let relief = 0.35 + 1.3 * cfg.relief + if cfg.shape == Shape::Highlands { 0.35 } else { 0.0 };
    for (c, &q) in warped.iter().enumerate() {
        let l = field[c] - thr;
        let (x, y) = ((c % w) as f32, (c / w) as f32);
        map.height[c] = if l > 0.0 {
            let inland = sat(l / top);
            let (mut d1, mut d2, mut a, mut b) = (f32::MAX, f32::MAX, 0, 0);
            for (i, &p) in sites.iter().enumerate() {
                let d = p.distance(q);
                if d < d1 { (d2, b, d1, a) = (d1, a, d, i); } else if d < d2 { (d2, b) = (d, i); }
            }
            let seam = strength[a.min(b) * k + a.max(b)];
            let near = d2 - d1;
            let belt = smooth(1.0, 0.0, near / (30.0 + 26.0 * seam)) * seam;
            let crest = ridged(q.x / 64.0, q.y / 64.0, 5, s ^ 0x77);
            let mountain = belt * (0.28 + 0.72 * crest) * 32.0 * smooth(0.02, 0.22, inland);
            // Foothills reach far beyond the range itself, so that no mountain stands on a table.
            let foot = smooth(1.0, 0.0, near / (58.0 + 44.0 * seam)) * seam * (0.40 + 0.80 * ridged(q.x / 27.0, q.y / 27.0, 3, s ^ 0x2121)) * 6.5 * smooth(0.04, 0.26, inland);
            let hill = m::pow(sat(fbm(q.x / 48.0, q.y / 48.0, 4, s ^ 0x3131) + 0.45), 1.7) * 8.0 * smooth(0.04, 0.35, inland);
            let roll = fbm(x / 22.0, y / 22.0, 3, s ^ 0x4242) * 0.9 + fbm(x / 47.0 + 9.0, y / 47.0, 2, s ^ 0x4243) * 1.5;
            let plain = m::pow(inland, 0.75) * 4.2 + 0.25 + roll * smooth(0.0, 0.14, inland);
            plain + (hill + foot + mountain) * relief
        } else {
            let d = -l;
            -0.35 - m::pow(sat(d / 0.9), 0.8) * 13.0 + fbm(x / 30.0, y / 30.0, 3, s ^ 0x777) * 1.4 * smooth(0.0, 0.15, d)
        };
    }
}

/// Droplet erosion: thousands of raindrops carry soil downhill and carve valleys.
fn erode(map: &mut Map, rng: &mut Rng, s: u32) {
    let (w, h) = (map.w, map.h);
    // Soft and hard ground side by side keep the valleys from lining up like the teeth of a comb.
    let soft: Vec<f32> = (0..w * h).map(|c| { let (x, y) = ((c % w) as f32, (c / w) as f32); 0.10 + 1.5 * smooth(-0.30, 0.42, fbm(x / 26.0, y / 26.0, 3, s ^ 0x50f7)) }).collect();
    const SCALE: f32 = 36.0;
    let mut e: Vec<f32> = map.height.iter().map(|v| v / SCALE).collect();
    const R: i32 = 2;
    let brush: Vec<(i32, i32, f32)> = {
        let mut b = vec![];
        for y in -R..=R { for x in -R..=R { let d = ((x * x + y * y) as f32).sqrt(); if d <= R as f32 { b.push((x, y, R as f32 + 0.5 - d)); } } }
        let t: f32 = b.iter().map(|v| v.2).sum();
        b.into_iter().map(|(x, y, k)| (x, y, k / t)).collect()
    };
    for _ in 0..(w * h) * 5 / 4 {
        let mut p = vec2(rng.range(3.0, w as f32 - 4.0), rng.range(3.0, h as f32 - 4.0));
        if e[p.y as usize * w + p.x as usize] <= 0.0 { continue; }
        let (mut dir, mut speed, mut water, mut soil) = (Vec2::ZERO, 1.0f32, 1.0f32, 0.0f32);
        for _ in 0..34 {
            let (x, y) = (p.x as usize, p.y as usize);
            let c = y * w + x;
            let (u, v) = (p.x - x as f32, p.y - y as f32);
            let (a, b, d, f) = (e[c], e[c + 1], e[c + w], e[c + w + 1]);
            let grad = vec2(lerp(b - a, f - d, v), lerp(d - a, f - b, u));
            let here = lerp(lerp(a, b, u), lerp(d, f, u), v);
            dir = dir * 0.06 - grad * 0.94;
            let l = dir.length();
            if l < 1e-7 { break; }
            dir /= l;
            p += dir;
            if p.x < 3.0 || p.y < 3.0 || p.x > w as f32 - 4.0 || p.y > h as f32 - 4.0 { break; }
            let (nx, ny) = (p.x as usize, p.y as usize);
            let nc = ny * w + nx;
            let (nu, nv) = (p.x - nx as f32, p.y - ny as f32);
            let next = lerp(lerp(e[nc], e[nc + 1], nu), lerp(e[nc + w], e[nc + w + 1], nu), nv);
            let dh = next - here;
            let cap = (-dh * speed * water * 5.0).max(0.004);
            if soil > cap || dh > 0.0 {
                let put = if dh > 0.0 { soil.min(dh) } else { (soil - cap) * 0.3 };
                soil -= put;
                e[c] += put * (1.0 - u) * (1.0 - v); e[c + 1] += put * u * (1.0 - v);
                e[c + w] += put * (1.0 - u) * v; e[c + w + 1] += put * u * v;
            } else {
                let take = ((cap - soil) * 0.3).min(-dh) * soft[c];
                for &(bx, by, k) in &brush {
                    let i = (y as i32 + by) as usize * w + (x as i32 + bx) as usize;
                    e[i] -= take * k;
                }
                soil += take;
            }
            speed = (speed * speed - dh * 4.0).max(0.0).sqrt();
            water *= 0.985;
            if next < -0.02 { break; }
        }
    }
    for (o, v) in map.height.iter_mut().zip(&e) { *o = v * SCALE; }
}

/// Sinks a few shallow basins into the lowlands; rain later turns them into lakes.
fn hollows(map: &mut Map, rng: &mut Rng, s: u32) {
    for _ in 0..map.len() / 5200 {
        let p = vec2(rng.f() * map.w as f32, rng.f() * map.h as f32);
        let e = map.height[map.cell(p)];
        if !(0.9..7.0).contains(&e) { continue; }
        let (r, deep) = (rng.range(3.0, 9.5), rng.range(0.9, 2.2));
        for (c, d) in map.disc(p, r * 1.6) {
            let (x, y) = map.xy(c);
            let k = d / r + fbm(x as f32 / 7.0, y as f32 / 7.0, 3, s ^ 0x1a4e) * 0.8;
            map.height[c] -= deep * smooth(1.0, 0.35, k) * smooth(0.2, 1.2, map.height[c]);
        }
    }
}

/// Lets material slide until slopes are as steep as their rock can bear: soft in one place, hard cliffs in another.
fn settle_slopes(map: &mut Map, rounds: usize, s: u32) {
    let (w, h) = (map.w, map.h);
    let bear: Vec<f32> = (0..w * h).map(|c| { let (x, y) = ((c % w) as f32, (c / w) as f32); 0.72 + 0.85 * smooth(-0.05, 0.42, fbm(x / 34.0, y / 34.0, 3, s ^ 0x7a1)) }).collect();
    for _ in 0..rounds {
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let c = y * w + x;
                for n in [c + 1, c + w] {
                    let (d, max) = (map.height[c] - map.height[n], bear[c]);
                    if d.abs() > max { let k = (d.abs() - max) * 0.25 * d.signum(); map.height[c] -= k; map.height[n] += k; }
                }
            }
        }
    }
}

/// Fills everything below sea level that touches the frame; enclosed basins stay dry for now.
fn sea(map: &mut Map) {
    let mut open: Vec<usize> = (0..map.len()).filter(|&c| { let (x, y) = map.xy(c); (x == 0 || y == 0 || x as usize == map.w - 1 || y as usize == map.h - 1) && map.height[c] < 0.0 }).collect();
    for &c in &open { map.water[c] = 0.0; }
    while let Some(c) = open.pop() {
        let next: Vec<usize> = map.neighbors4(c).filter(|&n| map.water[n] != 0.0 && map.height[n] < 0.0).collect();
        for n in next { map.water[n] = 0.0; open.push(n); }
    }
}

fn climate(map: &mut Map, cfg: &MapCfg, s: u32) {
    let (w, h) = (map.w, map.h);
    // Westerly wind picks up moisture over water and drops it on rising ground.
    let mut rain = vec![0.0f32; w * h];
    let slant = (hash01(3, 7, s) - 0.5) * 0.9;
    for y in 0..h {
        let mut air = 0.75f32;
        let mut last = 0.0f32;
        for x in 0..w {
            let yy = (y as f32 + (x as f32 - w as f32 * 0.5) * slant).rem_euclid(h as f32) as usize % h;
            let c = yy * w + x;
            let e = map.height[c].max(0.0);
            if map.water[c] == 0.0 { air = (air + 0.018).min(1.0); }
            else {
                let lift = (e - last).max(0.0);
                let fall = air * (0.0026 + lift * 0.045).min(0.4);
                air = (air - fall + 0.0014).max(0.20);
                rain[c] = air * 0.74 + fall * 7.0;
            }
            last = last + (e - last) * 0.35;
        }
    }
    let rain = blur(&rain, w, h, 7);
    for c in 0..map.len() {
        let (x, y) = ((c % w) as f32, (c / w) as f32);
        let lat = y / h as f32 + fbm(x / 140.0, y / 140.0, 3, s ^ 0xabc) * 0.16;
        let t = -3.5 + 31.0 * lat + (cfg.warmth - 0.5) * 20.0 - map.height[c].max(0.0) * 0.52;
        map.temp[c] = ((t + 22.0) * 4.0).clamp(0.0, 255.0) as u8;
        let m = rain[c] + fbm(x / 78.0, y / 78.0, 4, s ^ 0xdef) * 0.55 + (cfg.wet - 0.5) * 0.75 - smooth(17.0, 31.0, t) * 0.13 + 0.13;
        map.moist[c] = (sat(m) * 255.0) as u8;
    }
}

fn blur(src: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let pass = |src: &[f32], w: usize, h: usize| {
        // Blurs rows and transposes; two passes cover both axes.
        let mut out = vec![0.0; w * h];
        for y in 0..h {
            let row = &src[y * w..(y + 1) * w];
            let mut sum: f32 = row[0] * r as f32 + row[..=r].iter().sum::<f32>();
            for x in 0..w {
                out[x * h + y] = sum / (2 * r + 1) as f32;
                sum += row[(x + r + 1).min(w - 1)] - row[x.saturating_sub(r)];
            }
        }
        out
    };
    let a = pass(src, w, h);
    pass(&a, h, w)
}

/// Floods the land inwards from the sea. Returns the surface on which water gathers, the neighbour each cell drains to
/// and all cells in the order in which the water reached them.
fn drainage(map: &Map) -> (Vec<f32>, Vec<usize>, Vec<usize>) {
    let (w, h) = (map.w, map.h);
    let n = w * h;
    let salt = hash2(map.w as i32, (map.height[n / 2 + w / 2] * 100.0) as i32, 5);
    let bend: Vec<f32> = (0..n).map(|c| { let (x, y) = ((c % w) as f32, (c / w) as f32); fbm(x / 11.0, y / 11.0, 3, salt) * 0.9 + (hash01(x as i32, y as i32, salt) - 0.5) * 0.10 }).collect();
    let mut fill: Vec<f32> = map.height.iter().zip(&bend).map(|(h, b)| if *h > 0.0 { (h + b * smooth(6.0, 0.5, *h) + b * 0.25).max(0.02) } else { *h }).collect();
    let mut to = vec![usize::MAX; n];
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    let mut heap = BinaryHeap::new();
    for c in 0..n {
        let (x, y) = map.xy(c);
        if map.water[c] == 0.0 || x == 0 || y == 0 || x as usize == w - 1 || y as usize == h - 1 { heap.push(Reverse((key(fill[c]), c))); seen[c] = true; }
    }
    while let Some(Reverse((_, c))) = heap.pop() {
        order.push(c);
        for i in map.neighbors8(c) {
            if seen[i] { continue; }
            seen[i] = true;
            to[i] = c;
            fill[i] = fill[i].max(fill[c] + 0.0004);
            heap.push(Reverse((key(fill[i]), i)));
        }
    }
    // Drainage is known; from here on work with the real surface, made to fall towards the sea.
    fill.copy_from_slice(&map.height);
    for &c in &order { if to[c] != usize::MAX { fill[c] = fill[c].max(fill[to[c]] + 0.0004); } }
    (fill, to, order)
}
/// Cells of the basin around `c` that would fill with water.
fn basin(map: &Map, fill: &[f32], tag: &mut [u8], c: usize) -> Vec<usize> {
    let (mut cells, mut i) = (vec![c], 0);
    tag[c] = 1;
    while i < cells.len() {
        let more: Vec<usize> = map.neighbors4(cells[i]).filter(|&j| tag[j] == 0 && map.water[j] != 0.0 && fill[j] - map.height[j] >= 0.12).collect();
        for j in more { tag[j] = 1; cells.push(j); }
        i += 1;
    }
    cells
}
/// Great basins would drown whole valleys. Their outflow has long since cut a gorge through the rim, and only a lake
/// of moderate size is left at the bottom.
fn breach(map: &mut Map) {
    let most = map.len() / 420;
    for _ in 0..3 {
        let (fill, to, _) = drainage(map);
        let mut tag = vec![0u8; map.len()];
        let mut again = false;
        for c in 0..map.len() {
            if tag[c] != 0 || map.water[c] == 0.0 || fill[c] - map.height[c] < 0.12 { continue; }
            let mut cells = basin(map, &fill, &mut tag, c);
            if cells.len() <= most { continue; }
            again = true;
            cells.sort_by(|&a, &b| map.height[a].total_cmp(&map.height[b]).then(a.cmp(&b)));
            let mut level = map.height[cells[most * 2 / 3]].max(0.12);
            // Down along the way the water takes, through the rim and to where the land lies lower anyway.
            let (mut k, mut path) = (cells[0], vec![]);
            while to[k] != usize::MAX && map.water[k] != 0.0 { path.push(k); k = to[k]; }
            for &k in &path {
                level = (level - 0.012).max(0.06);
                if map.height[k] < level - 1.2 { continue; }
                let mid = map.center(k);
                for (i, d) in map.disc(mid, 9.0) { if map.water[i] != 0.0 { map.height[i] = map.height[i].min(level + (d - 1.2).max(0.0) * (0.62 + d * 0.05)); } }
            }
        }
        if !again { return; }
    }
}

/// Finds where rain gathers, turns basins into lakes and carves river beds.
fn rivers(map: &mut Map) {
    let n = map.len();
    let (mut fill, to, order) = drainage(map);
    let mut acc: Vec<f32> = map.moist.iter().map(|&m| { let m = m as f32 / 255.0; 0.12 + m * m * 1.5 }).collect();
    for &c in order.iter().rev() { if to[c] != usize::MAX { let a = acc[c]; acc[to[c]] += a; } }

    // Lakes: basins deep and large enough to be worth keeping.
    let mut tag = vec![0u8; n];
    let mut far = vec![0u16; n];
    for c in 0..n {
        if tag[c] != 0 || map.water[c] == 0.0 || fill[c] - map.height[c] < 0.12 { continue; }
        let cells = basin(map, &fill, &mut tag, c);
        let deep = cells.iter().map(|&k| fill[k] - map.height[k]).fold(0.0, f32::max);
        let level = cells.iter().map(|&k| fill[k]).fold(f32::MAX, f32::min);
        if cells.len() >= 14 && deep > 0.40 {
            // The bed falls away from the shore, otherwise the lake would look like a flooded meadow.
            for &k in &cells { tag[k] = 2; }
            let mut open: std::collections::VecDeque<usize> = cells.iter().copied().filter(|&k| map.neighbors4(k).any(|j| tag[j] != 2)).collect();
            for &k in &open { far[k] = 1; }
            while let Some(k) = open.pop_front() { for j in map.neighbors4(k) { if tag[j] == 2 && far[j] == 0 { far[j] = far[k] + 1; open.push_back(j); } } }
            for &k in &cells { map.water[k] = level; map.height[k] = map.height[k].min(level - (0.14 + 0.21 * (far[k].max(1) - 1) as f32).min(1.2)); }
        } else {
            for &k in &cells { map.height[k] = fill[k]; }
        }
    }

    let thr = 74.0 + n as f32 / 9000.0;
    let river = |c: usize| acc[c] > thr && map.water[c] != 0.0;
    let mut fed = vec![false; n];
    for c in 0..n { if river(c) && to[c] != usize::MAX { fed[to[c]] = true; } }
    let mut paths: Vec<River> = vec![];
    let mut taken = vec![false; n];
    // Longest first, so that tributaries end at the main stream.
    let mut heads: Vec<usize> = (0..n).filter(|&c| river(c) && !fed[c]).collect();
    let length = |mut c: usize| { let mut k = 0; while c != usize::MAX && map.water[c] != 0.0 { k += 1; c = to[c]; } k };
    heads.sort_by_key(|&c| (Reverse(length(c)), c));
    for c in heads {
        let (mut path, mut k) = (vec![], c);
        loop {
            path.push(k as u32);
            if taken[k] || map.water[k] == 0.0 || to[k] == usize::MAX { break; }
            taken[k] = true;
            k = to[k];
        }
        if path.len() >= 13 { let f = acc[path[path.len() / 2] as usize]; paths.push(River { path, flow: f }); }
        else { for &p in &path[..path.len() - 1] { taken[p as usize] = false; } }
    }
    let base = std::mem::take(&mut fill);
    for r in &paths { carve(map, &r.path, 0, |c| acc[c], |c| base[c]); }
    map.rivers = paths;
}

/// Half the width of a river at the `i`th cell of its course: it begins as a trickle and takes twenty steps to find its width.
pub fn girth(flow: f32, i: usize) -> f32 { lerp(0.50, (0.62 + flow.sqrt() * 0.034).min(2.4), smooth(0.0, 20.0, i as f32 + 1.0)) }
/// Digs a bed along `path`, from its cell number `skip` on, and fills it with water that never runs uphill.
pub fn carve(map: &mut Map, path: &[u32], skip: usize, flow: impl Fn(usize) -> f32, base: impl Fn(usize) -> f32) {
    let mut level = f32::MAX;
    // Banks belong to the nearest stretch of the river: a torrent must not be undermined by what flows further down.
    let mut banks: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
    for i in skip..path.len() {
        let c = path[i] as usize;
        level = level.min(base(c) - 0.16);
        if map.water[c] == 0.0 { break; }
        // What leaves a lake is no higher than the lake.
        if map.water[c] > NO_WATER && map.flow[c] == [0, 0] { level = level.min(map.water[c]); }
        // Near the coast it stays above the sea; in a hollow that lies lower it runs down to the bottom.
        if base(c) > -0.1 { level = level.max(0.02); }
        let (rad, deep) = (girth(flow(c), i), lerp(0.05, (0.32 + flow(c).sqrt() * 0.014).min(1.3), smooth(0.0, 20.0, i as f32 + 1.0)));
        let a = map.center(path[i.saturating_sub(2)] as usize);
        let b = map.center(path[(i + 2).min(path.len() - 1)] as usize);
        let dir = (b - a).normalize_or_zero();
        // Smoothed centre line hides the eight directions of the grid.
        let mid = (map.center(c) * 2.0 + a + b) * 0.25;
        for (k, d) in map.disc(mid, rad + 3.0) {
            if map.water[k] == 0.0 { continue; }
            let lake = map.water[k] > NO_WATER && map.flow[k] == [0, 0];
            // The stream never breaks off between two cells of its own course.
            let d = if k == c { d.min(rad) } else { d };
            if d <= rad {
                if lake { continue; }
                map.height[k] = map.height[k].min(level - deep * (1.0 - 0.6 * (d / rad) * (d / rad)));
                map.water[k] = if map.water[k] > NO_WATER { map.water[k].min(level) } else { level };
                map.flow[k] = [(dir.x * 100.0) as i8, (dir.y * 100.0) as i8];
            } else {
                let near = banks.entry(k).or_insert((d - rad, level));
                if d - rad < near.0 { *near = (d - rad, level); }
            }
        }
    }
    for (k, (d, level)) in banks {
        if map.water[k] > NO_WATER { continue; }
        // Never below the water, and gentle where a flood plain would form.
        let bank = level + 0.10 + d * 0.16;
        let cur = map.height[k];
        map.height[k] = if cur < bank { cur.max(level + 0.08) } else { lerp(bank, cur, smooth(0.0, 3.0, d)) };
    }
}

fn soil(map: &mut Map, s: u32) {
    // Rivers and lakes water their surroundings.
    let mut near = vec![0.0f32; map.len()];
    let mut open: std::collections::VecDeque<(usize, u8)> = (0..map.len()).filter(|&c| map.water[c] > 0.0).map(|c| (c, 0)).collect();
    for &(c, _) in &open { near[c] = 1.0; }
    while let Some((c, d)) = open.pop_front() {
        if d >= 9 { continue; }
        let next: Vec<usize> = map.neighbors4(c).filter(|&i| near[i] == 0.0 && map.water[i] != 0.0).collect();
        for i in next { near[i] = 1.0 - (d + 1) as f32 / 10.0; open.push_back((i, d + 1)); }
    }
    for c in 0..map.len() {
        let (x, y) = ((c % map.w) as f32, (c / map.w) as f32);
        let m = sat(map.moist[c] as f32 / 255.0 + near[c] * 0.26);
        map.moist[c] = (m * 255.0) as u8;
        let t = map.celsius(c);
        let mild = smooth(-3.0, 9.0, t) * smooth(37.0, 25.0, t);
        let flat = smooth(1.1, 0.15, map.slope(c));
        let f = (0.18 + 0.62 * smooth(0.12, 0.62, m) + near[c] * 0.24 + fbm(x / 26.0, y / 26.0, 3, s ^ 0x5011) * 0.35) * mild * flat * smooth(20.0, 9.0, map.height[c]);
        map.fert[c] = (sat(f) * 255.0) as u8;
        map.soil[c] = map.fert[c];
    }
}

fn plants(map: &mut Map, rng: &mut Rng, s: u32) {
    for c in 0..map.len() {
        map.grass[c] = map.natural_grass(c);
        let (kind, cover) = map.natural_tree(c);
        if kind == Tree::None || map.is_water(c) { continue; }
        let (x, y) = ((c % map.w) as f32, (c / map.w) as f32);
        // Clearings and thickets instead of an even spread.
        let clump = fbm(x / 13.0, y / 13.0, 3, s ^ 0xf0f0);
        if rng.chance(cover * smooth(-0.42, 0.22, clump + (cover - 0.4) * 0.55) * 1.35) {
            map.tree[c] = kind as u8;
            map.tree_size[c] = rng.range(70.0, 255.0) as u8;
        }
    }
}

fn ores(map: &mut Map, cfg: &MapCfg, s: u32) {
    for c in 0..map.len() {
        if map.is_water(c) { continue; }
        let (x, y) = ((c % map.w) as f32, (c / map.w) as f32);
        let hills = smooth(5.0, 13.0, map.height[c]) + smooth(0.45, 1.0, map.slope(c)) * 0.5;
        if hills < 0.12 { continue; }
        let rich = 0.86 - cfg.ore * 0.32;
        for (kind, scale, hard, salt) in [(Ore::Gold, 11.0, 0.13, 0x601d), (Ore::Iron, 15.0, 0.02, 0xfe), (Ore::Coal, 17.0, 0.02, 0xc0a1), (Ore::Copper, 14.0, -0.03, 0xc0)] {
            let v = gnoise(x / scale, y / scale, s ^ salt) * 0.75 + gnoise(x / 3.1, y / 3.1, s ^ salt ^ 9) * 0.32;
            if v * hills.min(1.0) > rich * 0.62 + hard {
                map.ore[c] = kind as u8;
                map.ore_left[c] = 255;
                break;
            }
        }
    }
}
