//! Pictures without a window: grows a world (or loads one), places the camera and saves what it sees.
//! `mundarium studio --seed 3 --years 80 --views "far;town:0,60;at:120,200,30" --out dir`
use crate::gfx::{cam::{Camera, View}, env::Env, fx::Fx, gpu::*, ground::Ground, scene::*, soft::{Soft, blaze::Blaze, finish::double}, whales};
use glam::{Vec2, vec2};
use mundarium_sim::{map::*, model::*, power::Power, save, view::*, world::*};

pub fn arg(k: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == k).and_then(|i| a.get(i + 1).cloned()) }
pub fn num<T: std::str::FromStr>(k: &str, d: T) -> T { arg(k).and_then(|v| v.parse().ok()).unwrap_or(d) }

pub fn save_png(path: &str, w: u32, h: u32, rgba: &[u8]) {
    let f = std::io::BufWriter::new(std::fs::File::create(path).expect("cannot write the picture"));
    let mut e = png::Encoder::new(f, w, h);
    e.set_color(png::ColorType::Rgb);
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
}

pub fn world() -> World {
    let mut w = if let Some(p) = arg("--load") { save::read(&mut std::io::BufReader::new(std::fs::File::open(p).unwrap())).unwrap_or_else(|_| panic!("damaged save")).1 } else { grown() };
    if let Some(p) = arg("--store") {
        // Whoever opens it finds it on a summer morning.
        while !((0.27..0.29).contains(&w.day) && (0.10..0.30).contains(&w.season())) { w.tick(); w.fx.clear(); }
        let h = save::header_of(&w); save::write(&w, &h, &mut std::fs::File::create(p).unwrap()).unwrap_or_else(|_| panic!("cannot store"));
        println!("stored in year {} with {} people", w.tick / YEAR, w.people.len());
    }
    w
}
fn grown() -> World {
    let mut c = WorldCfg { map: MapCfg { seed: num("--seed", 1), size: num("--size", 384), shape: Shape::ALL[num("--shape", 0usize) % 5], ..Default::default() }, ..Default::default() };
    if let Some(t) = arg("--tribes") { for (i, v) in t.split(',').enumerate() { c.tribes[i] = v.parse().unwrap(); } }
    let mut w = World::new(c);
    for _ in 0..num("--years", 40u64) * YEAR { w.tick(); w.fx.clear(); }
    w
}

pub fn run() {
    if std::env::args().any(|a| a == "--help") {
        println!("mundarium studio --out FOLDER [--views \"far;town:0,40;at:X,Y,DIST[,YAW[,TILT]];train:0,DIST;air:0,DIST;pod:0,DIST,SECONDS;power:INDEX,SIZE,TICKS,DIST;sheet:EPOCH\"] [--soft [--threads N]] [--bench FRAMES] [--weave GRAIN [--half] [--pan SPEED] [--frames N]] [--from DAY]\n    [--load FILE | --seed N --size N --shape N --years N --tribes N] [--store FILE] [--day D] [--season S] [--w W --h H] [--icons] [--emblem FOLDER] [--hear FILE]\nDraws pictures without a window into the folder: 00.png, 01.png and so on.");
        return;
    }
    if std::env::args().any(|a| a == "--icons") { return icons(); }
    if let Some(d) = arg("--emblem") { for n in [16u32, 24, 32, 48, 64, 128, 256, 512, 1024] { 
        let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(format!("{d}/emblem-{n}.png")).unwrap()), n, n);
        e.set_color(png::ColorType::Rgba);
        e.write_header().unwrap().write_image_data(&crate::emblem::pixels(n as usize)).unwrap();
    } return; }
    if let Some(f) = arg("--hear") { if let Err(e) = crate::sound::look::hear(f.as_ref(), arg("--out").unwrap_or("sound.png".into()).as_ref()) { eprintln!("{e}"); } return; }
    if let Some(d) = arg("--sounds") { if let Err(e) = crate::sound::look::all(std::path::Path::new(&d), num("--secs", 180.0)) { eprintln!("{e}"); } return; }
    let mut w = world();
    let (sw, sh): (u32, u32) = (num("--w", 1600), num("--h", 900));
    let t = std::time::Instant::now();
    let lib = Library::new();
    println!("models: {} meshes, {} vertices in {:.0} ms", lib.meshes.len(), lib.meshes.iter().map(|m| m.verts.len()).sum::<usize>(), t.elapsed().as_secs_f32() * 1000.0);
    let q = Quality { msaa: num("--msaa", 4), shadow: num("--shadow", 2048), ..Default::default() };
    let mut soft = std::env::args().any(|a| a == "--soft").then(|| Soft::new(&lib, num("--threads", 4)));
    let mut gpu = if soft.is_some() { None } else { let g = Gpu::new(None, (sw, sh), q, &lib, true).expect("no graphics"); println!("{}", g.name); Some(g) };
    if let Some(d) = arg("--day") { w.day = d.parse().unwrap(); }
    if let Some(s) = arg("--season") { let s: f32 = s.parse().unwrap(); w.tick = w.tick / YEAR * YEAR + (s * YEAR as f32) as u64; }
    let mut towns: Vec<(u32, Vec2)> = w.towns.iter().map(|(_, t)| (t.people.len() as u32, t.pos)).collect();
    towns.sort_by_key(|t| std::cmp::Reverse(t.0));
    let mut ground = Ground::new(w.map.w, w.map.h);
    let mut frame = Frame::default();
    let mut scene = Scene::default();
    let mut fx = Fx::new(w.tick as f32 * 0.1, w.wind * w.tick as f32);
    let halo = if soft.is_some() { crate::canvas::HALO } else { 0.45 };
    let out = arg("--out").unwrap_or(".".into());
    // --grid N puts all views into one picture, N in a row.
    let grid: usize = num("--grid", 0);
    let mut cells: Vec<Vec<u8>> = vec![];
    for (i, v) in arg("--views").unwrap_or("far".into()).split(';').enumerate() {
        let size = vec2(w.map.w as f32, w.map.h as f32);
        let mut cam = Camera::new(size);
        let (kind, rest) = v.split_once(':').unwrap_or((v, ""));
        let n: Vec<f32> = rest.split(',').filter_map(|x| x.parse().ok()).collect();
        // How much later than the world itself the picture is taken.
        let mut later = 0.0;
        match kind {
            "town" => { let t = towns.get(n[0] as usize).copied().unwrap_or((0, size * 0.5)); cam.at = t.1; cam.dist = n[1]; cam.yaw = n.get(2).copied().unwrap_or(0.0); cam.tilt = n.get(3).copied().unwrap_or(0.0); }
            "at" => { cam.at = vec2(n[0], n[1]); cam.dist = n[2]; cam.yaw = n.get(3).copied().unwrap_or(0.0); cam.tilt = n.get(4).copied().unwrap_or(0.0); }
            // train:index follows one of the trains
            "train" => { w.frame(Focus::None, 0, &mut frame); if frame.trains.is_empty() { println!("{i} {v}: there is no train in this world"); continue; } let t = &frame.trains[n[0] as usize % frame.trains.len()]; (cam.at, cam.dist) = (t.pos, n[1]); cam.yaw = n.get(2).copied().unwrap_or(0.0); cam.tilt = n.get(3).copied().unwrap_or(0.0); }
            // air:index the same with the airships, at their height
            "air" => { w.frame(Focus::None, 0, &mut frame); ground.update(&frame.chunks); if frame.airships.is_empty() { println!("{i} {v}: there is no airship in this world"); continue; } let a = &frame.airships[n[0] as usize % frame.airships.len()]; (cam.at, cam.dist, cam.chest) = (a.pos, n[1], a.high - ground.surface(a.pos)); cam.yaw = n.get(2).copied().unwrap_or(0.0); cam.tilt = n.get(3).copied().unwrap_or(0.0); }
            // pod:index,distance,seconds follows a school of whales or dolphins so long after it has come up
            "pod" => {
                w.frame(Focus::None, 0, &mut frame); ground.update(&frame.chunks);
                let (now, k) = (w.tick as f32 * 0.1 % 4000.0, n[0] as usize);
                let all: Vec<_> = whales::pods(&ground, now).collect();
                if all.is_empty() { println!("{i} {v}: there is no sea for whales or dolphins in this world"); continue; }
                println!("{} schools, {} of them whales; this one is at {:.0}, {:.0} s after it came up", all.len(), all.iter().filter(|p| p.what == whales::Swimmer::Whale).count(), all[k % all.len()].at, all[k % all.len()].up);
                later = (n[2] - all[k % all.len()].up).rem_euclid(all[k % all.len()].what.round());
                (cam.at, cam.dist) = (whales::pods(&ground, now + later).nth(k % all.len()).unwrap().at, n[1]); cam.yaw = n.get(3).copied().unwrap_or(0.0); cam.tilt = n.get(4).copied().unwrap_or(0.0);
            }
            // power:index,size,ticks,distance uses a power next to the largest town
            "power" => { if std::env::args().any(|a| a == "--fresh") { w = world(); w.frame(Focus::None, 0, &mut frame); if let Some(d) = arg("--day") { w.day = d.parse().unwrap(); } if let Some(s) = arg("--season") { let s: f32 = s.parse().unwrap(); w.tick = w.tick / YEAR * YEAR + (s * YEAR as f32) as u64; } } let t = towns.first().map_or(size * 0.5, |t| t.1) + vec2(4.0, 2.0); fx.clear(); if let Err(e) = w.cast(Power::ALL[n[0] as usize], t, t + vec2(12.0, 6.0), n[1] as u8) { println!("refused: {e:?}"); } fx.feed(&std::mem::take(&mut w.fx)); let p = Power::ALL[n[0] as usize]; for i in 0..n[2] as u32 { if p.brush() && i < 25 { let _ = w.cast(p, t, t, n[1] as u8); } w.tick(); fx.step(0.1, w.wind); fx.feed(&std::mem::take(&mut w.fx)); } /* What moves away is followed. */ cam.at = w.hazards.iter().find_map(|h| if let Hazard::Tornado { pos, .. } = h { Some(*pos) } else { None }).unwrap_or(t); cam.dist = n[3]; }
            // sheet:epoch shows every building of an age, people and animals on a bare plain
            "sheet" => { sheet(&lib, gpu.as_mut().expect("sheets need the other renderer"), n[0] as u8, &format!("{out}/{i:02}.png"), (sw, sh), n.get(1).copied().unwrap_or(0.0), n.get(2).copied()); continue; }
            _ => {}
        }
        w.frame(Focus::None, 0, &mut frame);
        ground.update(&frame.chunks);
        frame.chunks.clear();
        ground.molten(&frame.lava);
        ground.lay(&frame.tracks);
        for _ in 0..60 { cam.settle(&ground, 0.2); }
        let time = w.tick as f32 * 0.1 % 4000.0 + later;
        let gloom = (frame.gloom + Fx::overcast(&frame.clouds, cam.at, cam.dist)).min(0.8);
        let lit = Env::new(time, frame.day, frame.season, frame.heat, frame.warm, gloom, frame.wind, fx.drift, fx.flash);
        // The processor lays lightning over the finished picture.
        let env = if soft.is_some() { lit.calm() } else { lit };
        let view = cam.view(vec2(sw as f32, sh as f32));
        scene.clear(&lib);
        let t = std::time::Instant::now();
        scene.build(&Shot { frame: &frame, ground: &ground, lib: &lib, env: &env, soil: &env, view: &view, alpha: 1.0, clock: time, calm: time, focus: Focus::None, zoom: cam.zoom(), detail: q.detail, halo, over: soft.is_some(), glade: None }, &fx, None);
        let t1 = t.elapsed();
        let px: Vec<u8> = if let Some(r) = &mut soft {
            // Pictures of the ground arrive bit by bit; wait for the last one. Shadows laid for another view would lack things.
            r.reset();
            let mut n = 0;
            let mut px = vec![0u32; (sw * sh) as usize];
            r.glare = Blaze::new(&lit, &view, &scene.lamps.glints).map(std::sync::Arc::new);
            // --from 0.7 shows the ground as it was lit at that time of the day, before it is lit anew.
            if let Some(d) = arg("--from").and_then(|d| d.parse().ok()) {
                let then = Env::new(time, d, frame.season, frame.heat, frame.warm, gloom, frame.wind, fx.drift, fx.flash);
                for _ in 0..12 { r.sync(&mut ground, None); r.draw(&mut px, (sw, sh), &ground, &scene, &lib, &then, &view, None, None, cam.zoom(), 0.0, 0.0); }
                r.draw(&mut px, (sw, sh), &ground, &scene, &lib, &env, &view, None, None, cam.zoom(), 16.6, 0.0);
                save_png(&format!("{out}/{i:02}-from.png"), sw, sh, &px.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect::<Vec<u8>>());
            }
            loop { r.sync(&mut ground, None); r.draw(&mut px, (sw, sh), &ground, &scene, &lib, &env, &view, None, None, cam.zoom(), 0.0, 0.0); n += 1; if (r.land.stats.missing == 0 && n > 8) || n > 200 { break; } }
            if let Some(b) = r.glare.take() { b.whole(&mut px, (sw as usize, sh as usize), r.pool()); }
            println!("{n} frames, {:?} {:?}", r.times, r.land.stats);
            // --weave 4 lets the camera glide and the world run, and compares the woven picture with a whole one.
            if let Some(n) = arg("--weave").and_then(|n| n.parse::<usize>().ok()) {
                let (a, b) = woven(r, &mut w, &mut ground, &mut scene, &mut fx, &mut frame, &lib, cam, (sw, sh), n);
                let bytes = |p: &[u32]| -> Vec<u8> { p.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect() };
                save_png(&format!("{out}/{i:02}-whole.png"), sw, sh, &bytes(&b));
                // Where they differ, four times as bright.
                let off: Vec<u32> = a.iter().zip(&b).map(|(a, b)| [0, 8, 16].into_iter().map(|s| ((a >> s & 255).abs_diff(b >> s & 255) * 4).min(255) << s).sum()).collect();
                save_png(&format!("{out}/{i:02}-off.png"), sw, sh, &bytes(&off));
                px = a;
            }
            if let Some(n) = arg("--bench").and_then(|n| n.parse::<usize>().ok()) { bench(r, &mut ground, &mut scene, &mut fx, &frame, &lib, cam, (sw, sh), time, n); }
            px.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect()
        } else {
            let gpu = gpu.as_mut().unwrap();
            gpu.sync(&mut ground, &mut scene, None);
            gpu.draw((sw, sh), &ground, &scene, &lib, &env, &view, cam.zoom(), 0.0, true, None, None).unwrap();
            gpu.pixels().unwrap()
        };
        println!("{i} {v} at {:.0},{:.0}: scene {:.1} ms, all {:.0} ms, {:?}", cam.at.x, cam.at.y, t1.as_secs_f32() * 1000.0, t.elapsed().as_secs_f32() * 1000.0, scene.drawn);
        if grid > 0 { cells.push(px); } else { save_png(&format!("{out}/{i:02}.png"), sw, sh, &px); }
        frame.fx.clear(); frame.news.clear();
    }
    if !cells.is_empty() {
        let (w, h) = (sw as usize, sh as usize);
        let rows = cells.len().div_ceil(grid);
        let mut all = vec![0u8; w * grid * h * rows * 4];
        for (i, c) in cells.iter().enumerate() { for y in 0..h { let o = ((i / grid * h + y) * w * grid + i % grid * w) * 4; all[o..o + w * 4].copy_from_slice(&c[y * w * 4..(y + 1) * w * 4]); } }
        save_png(&format!("{out}/grid.png"), (w * grid) as u32, (h * rows) as u32, &all);
    }
}

/// Pictures woven one after the other while the camera glides and the world runs; the last one, and the same moment drawn whole.
#[allow(clippy::too_many_arguments)]
fn woven(r: &mut Soft, w: &mut World, ground: &mut Ground, scene: &mut Scene, fx: &mut Fx, frame: &mut Frame, lib: &Library, mut cam: Camera, size: (u32, u32), grain: usize) -> (Vec<u32>, Vec<u32>) {
    let has = |s: &str| std::env::args().any(|a| a == s);
    let (pan, frames, half): (f32, usize, bool) = (num("--pan", 0.05), num("--frames", 90), has("--half"));
    // --glance makes the last picture as if there had been no time for it.
    let hasty = has("--glance");
    let mut small = vec![];
    let n = (size.0 * size.1) as usize;
    let (mut out, mut whole) = (vec![0u32; n], vec![0u32; n]);
    let start = w.tick as f32 * 0.1;
    let (mut spent, mut weaving, mut parts) = (0.0, 0.0, [0.0f32; 5]);
    for i in 0..frames {
        // Ten steps of the world and sixty pictures a second.
        if i % 6 == 0 { w.tick(); w.frame(Focus::None, 0, frame); ground.update(&frame.chunks); frame.chunks.clear(); ground.molten(&frame.lava); ground.lay(&frame.tracks); }
        let t = start + i as f32 / 60.0;
        let env = Env::new(t, frame.day, frame.season, frame.heat, frame.warm, frame.gloom, frame.wind, fx.drift, fx.flash);
        cam.at += vec2(0.8, 0.6) * cam.dist / 60.0 * pan;
        cam.yaw += 0.02 / 60.0 * pan * 20.0;
        cam.settle(ground, 1.0 / 60.0);
        let view = cam.view(vec2(size.0 as f32, size.1 as f32));
        // --half puts the picture together with every other row and column and then enlarges it.
        let cloth = if half { View { fine: 1.0, land: 1.0, ..view.every(2, Vec2::splat(0.5)) } } else { view };
        let mesh = (cloth.size.x as u32, cloth.size.y as u32);
        small.resize(if half { (mesh.0 * mesh.1) as usize } else { 0 }, 0);
        scene.clear(lib);
        scene.build(&Shot { frame, ground, lib, env: &env, soil: &env, view: &cloth, alpha: (i % 6) as f32 / 6.0, clock: t, calm: t, focus: Focus::None, zoom: cam.zoom(), detail: 0.6, halo: crate::canvas::HALO, over: true, glade: None }, fx, None);
        fx.step(1.0 / 60.0, frame.wind);
        r.sync(ground, None);
        let to: &mut [u32] = if half { &mut small } else { &mut out };
        let before = std::time::Instant::now();
        if grain > 1 {
            let again = hasty && i + 1 == frames && r.loom.serves(mesh, grain, &cloth);
            if !again { r.loom.set(mesh, grain); }
            let g = r.loom.grain(grain, &cloth);
            let drawn = cloth.every(g.n, vec2(g.at.0 as f32, g.at.1 as f32));
            let inner = (drawn.size.x as u32, drawn.size.y as u32);
            if again { r.glance(inner, ground, scene, lib, &env, &drawn, &cloth, cam.zoom()); println!("  the last one is a glance"); } else {
                let mut low = std::mem::take(&mut r.loom.low);
                r.draw(&mut low, inner, ground, scene, lib, &env, &drawn, Some(&cloth), None, cam.zoom(), 0.0, 0.0);
                r.loom.low = low;
            }
            let begun = std::time::Instant::now();
            r.weave(&cloth, to, again, &|_, _| {});
            weaving += begun.elapsed().as_secs_f32() * 1000.0;
            for (p, s) in parts.iter_mut().zip(r.loom.spent) { *p += s; }
        } else { r.draw(to, mesh, ground, scene, lib, &env, &cloth, None, None, cam.zoom(), 0.0, 0.0); }
        if half { double(&small, &mut out, (size.0 as usize, size.1 as usize), r.pool(), &|_, _| {}); }
        spent += before.elapsed().as_secs_f32() * 1000.0;
        if i + 1 == frames { r.draw(&mut whole, size, ground, scene, lib, &env, &view, None, None, cam.zoom(), 0.0, 0.0); }
    }
    let off = |a: u32, b: u32| [0, 8, 16].into_iter().map(|s| (a >> s & 255).abs_diff(b >> s & 255)).max().unwrap();
    let (mut sum, mut much, mut most) = (0u64, 0usize, 0usize);
    for (a, b) in out.iter().zip(&whole) { let d = off(*a, *b); sum += d as u64; much += (d > 20) as usize; most += (d > 50) as usize; }
    println!("  woven one of {grain}{}: {:.2} off on average, {:.2} % of the points by more than 20, {:.3} % by more than 50; {:.1} ms a picture", if half { " in halves" } else { "" }, sum as f64 / n as f64, much as f64 * 100.0 / n as f64, most as f64 * 100.0 / n as f64, spent / frames as f32);
    if grain > 1 { println!("  weaving alone {:.2} ms; processor: moving {:.2}, looking {:.2}, joining {:.2}, handing over {:.2}", weaving / frames as f32, parts[0] / frames as f32, parts[1] / frames as f32, parts[2] / frames as f32, parts[3] / frames as f32); }
    (out, whole)
}

/// Time per frame while the camera glides, the clock runs and people walk.
#[allow(clippy::too_many_arguments)]
fn bench(r: &mut Soft, ground: &mut Ground, scene: &mut Scene, fx: &mut Fx, frame: &Frame, lib: &Library, mut cam: Camera, size: (u32, u32), time: f32, n: usize) {
    let mut all = vec![];
    let mut px = vec![0u32; (size.0 * size.1) as usize];
    let mut sum = [0.0f32; 17];
    for i in 0..n {
        let t = time + i as f32 / 60.0;
        let env = Env::new(t, frame.day + i as f32 / 60.0 / 200.0, frame.season, frame.heat, frame.warm, frame.gloom, frame.wind, fx.drift, fx.flash);
        cam.at += vec2(0.7, 0.45) * cam.dist / 60.0 * 0.05;
        cam.yaw += 0.0005;
        cam.settle(ground, 1.0 / 60.0);
        let view = cam.view(vec2(size.0 as f32, size.1 as f32));
        let t0 = std::time::Instant::now();
        scene.clear(lib);
        scene.build(&Shot { frame, ground, lib, env: &env, soil: &env, view: &view, alpha: 1.0, clock: t, calm: t, focus: Focus::None, zoom: cam.zoom(), detail: 0.6, halo: crate::canvas::HALO, over: true, glade: None }, fx, None);
        fx.step(1.0 / 60.0, frame.wind);
        let t1 = t0.elapsed().as_secs_f32() * 1000.0;
        r.sync(ground, None);
        r.draw(&mut px, size, ground, scene, lib, &env, &view, None, None, cam.zoom(), 16.6, 0.0);
        all.push(t0.elapsed().as_secs_f32() * 1000.0);
        for (s, v) in sum.iter_mut().zip([t1, r.times.land, r.times.trees, r.times.things, r.times.puffs, r.times.raster, r.land.stats.painted as f32, r.times.parts[0], r.times.parts[1], r.times.parts[2], r.times.parts[3], r.times.parts[4], r.land.stats.ms[0], r.land.stats.ms[1], r.land.stats.ms[2], r.land.stats.ms[3], r.times.parts[5]]) { *s += v; }
    }
    all.sort_by(|a, b| a.total_cmp(b));
    let s = sum.map(|v| v / n as f32);
    println!("  bench {n}: median {:.2} ms, p95 {:.2}, p99 {:.2}, max {:.2} | scene {:.2} land {:.2} (plan {:.2} choose {:.2} net {:.2} water {:.2}) trees {:.2} things {:.2} puffs {:.2} raster {:.2} | cpu: things {:.1} ground {:.1} late {:.1} puffs {:.1} finish {:.1} chores {:.1} | quads {} painted {:.1} per frame, tris {}, late {}, people {}", all[n / 2], all[n * 95 / 100], all[n * 99 / 100], all[n - 1], s[0], s[1], s[12], s[13], s[14], s[15], s[2], s[3], s[4], s[5], s[7], s[8], s[9], s[10], s[11], s[16], r.land.stats.quads, s[6], r.times.tris, r.times.late, scene.drawn.people);
}

fn sheet(lib: &Library, gpu: &mut Gpu, epoch: u8, path: &str, size: (u32, u32), page: f32, row: Option<f32>) {
    use mundarium_sim::culture::Culture;
    let mut g = Ground::new(96, 64);
    g.map.height.fill(1.0); g.map.grass.fill(90); g.map.biome.fill(Biome::Steppe as u8); g.map.temp.fill(130); g.map.moist.fill(110);
    let all: Vec<_> = (0..24).map(|i| g.map.chunk(i, 7)).collect();
    g.update(&all);
    let env = Env::new(100.0, num("--day", 0.45), num("--season", 0.35), 0.0, 0.0, 0.0, vec2(0.02, 0.01), Vec2::ZERO, 0.0);
    let mut cam = Camera::new(vec2(96.0, 64.0));
    cam.at = vec2(48.0, 33.0); cam.dist = 74.0; cam.tilt = -0.02;
    if let (Some(c), true) = (row, page == 5.0) { cam.dist = 25.0; cam.at = vec2(48.0, 8.6 + c * 14.0); cam.tilt = -0.02; }
    else if page == 7.0 { cam.dist = 38.0; cam.at = vec2(48.0, 28.5); cam.tilt = -0.02; }
    else if page == 8.0 { cam.dist = 20.0; cam.at = vec2(48.0, 28.5); cam.tilt = -0.02; }
    else if let (Some(c), true) = (row, page == 6.0) { cam.dist = 11.5; cam.at = vec2(47.0, 9.2 + c * 14.0); cam.tilt = -0.02; }
    else if let Some(c) = row { cam.dist = 34.0; cam.at = vec2(48.0, 11.0 + c * 14.0); cam.tilt = 0.0; }
    else if page > 0.0 && page < 3.0 { cam.dist = if page > 1.0 { 6.5 } else { 15.0 }; cam.at = vec2(48.0, 32.0); }
    for _ in 0..60 { cam.settle(&g, 0.2); }
    let view = cam.view(vec2(size.0 as f32, size.1 as f32));
    let mut s = Scene::default();
    s.clear(lib);
    let mut put = |id: usize, x: f32, z: f32, yaw: f32, scale: f32, act: Act, tool: u8, k: [u8; 3]| { let h = g.height(vec2(x, z)); s.lists[id].push(Inst { pos: [x, h, z], scale, rot: [yaw.cos(), yaw.sin()], cut: 1e6, phase: x * 0.7 + z, tint: [k[0], k[1], k[2], 0], anim: [act as u8, tool, (x * 37.0) as u8, 1], extra: [0, (z * 53.0 + x * 11.0) as u8, 0, 0] }); };
    if page == 5.0 {
        // Great works: whole, seen from afar, half built and fallen.
        use crate::gfx::shells::Way;
        for c in Culture::ALL {
            let k = mundarium_sim::model::Kind::Wonder;
            for (i, id) in [lib.building(k, c, 2, 0), lib.building_far(k, c, 2, 0), lib.shell(k, c, 2, 0, Way::Up), lib.shell(k, c, 2, 0, Way::Down)].into_iter().enumerate() {
                put(id, 38.5 + i as f32 * 6.4, 11.0 + c as u8 as f32 * 14.0, 0.95, 1.0, Act::Stand, 0, hue(c as u8 * 3));
            }
        }
    } else if page == 6.0 {
        // The houses of every people side by side, and a factory.
        for c in Culture::ALL {
            for v in 0..crate::gfx::models::VARIANTS { put(lib.building(Kind::House, c, epoch, v as u16), 38.0 + v as f32 * 2.9, 9.0 + c as u8 as f32 * 14.0 + (v % 2) as f32 * 0.4, 1.05, 1.0, Act::Stand, 0, hue(c as u8 * 3)); }
            put(lib.building(Kind::Factory, c, epoch, 0), 56.0, 9.6 + c as u8 as f32 * 14.0, 1.05, 1.0, Act::Stand, 0, hue(c as u8 * 3));
        }
    } else if page == 7.0 {
        // What stands in the middle distance beside what replaces it from afar: they have to look alike.
        let c = Culture::ALL[row.unwrap_or(0.0) as usize % 4];
        for (i, k) in Kind::ALL.iter().filter(|k| !matches!(k, Kind::Wonder | Kind::House)).enumerate() { for (r, id) in [lib.building(*k, c, epoch, 0), lib.building_far(*k, c, epoch, 0)].into_iter().enumerate() { put(id, 34.0 + (i % 8) as f32 * 4.0 + if i >= 8 { 1.0 } else { 0.0 }, 25.0 + (i / 8) as f32 * 7.6 + r as f32 * 3.6, 1.2, 1.0, Act::Stand, 0, hue(c as u8 * 3)); } }
        for v in 0..crate::gfx::models::VARIANTS { for (r, id) in [lib.building(Kind::House, c, epoch, v as u16), lib.building_far(Kind::House, c, epoch, v as u16)].into_iter().enumerate() { put(id, 34.0 + v as f32 * 5.0, 18.0 + r as f32 * 3.4, 1.2, 1.0, Act::Stand, 0, hue(c as u8 * 3)); } }
    } else if page == 8.0 {
        // Houses of one people: whole, rising and fallen.
        use crate::gfx::shells::Way;
        let c = Culture::ALL[row.unwrap_or(0.0) as usize % 4];
        for v in 0..crate::gfx::models::VARIANTS as u16 { for (r, id) in [lib.building(Kind::House, c, epoch, v), lib.shell(Kind::House, c, epoch, v, Way::Up), lib.shell(Kind::House, c, epoch, v, Way::Down)].into_iter().enumerate() { put(id, 40.0 + v as f32 * 3.2, 24.0 + r as f32 * 4.4, 1.05, 1.0, Act::Stand, 0, hue(c as u8 * 3)); } }
    } else if page >= 3.0 {
        // Buildings that are not whole: 3 rising, 4 fallen.
        use crate::gfx::shells::Way;
        for c in Culture::ALL { for (i, k) in Kind::ALL.iter().enumerate() {
            let id = lib.shell(*k, c, epoch, 0, if page == 4.0 { Way::Down } else { Way::Up });
            put(id, 8.0 + (i % 9) as f32 * 10.0 - if i >= 9 { -4.0 } else { 0.0 }, 8.0 + c as u8 as f32 * 14.0 + (i / 9) as f32 * 6.0, 1.2, 1.7, Act::Stand, 0, hue(c as u8 * 3));
        } }
    } else if page == 0.0 {
        for c in Culture::ALL { for (i, k) in Kind::ALL.iter().enumerate() { put(lib.building(*k, c, epoch, 0), 8.0 + (i % 9) as f32 * 10.0 - if i >= 9 { -4.0 } else { 0.0 }, 8.0 + c as u8 as f32 * 14.0 + (i / 9) as f32 * 6.0, 1.2, 1.7, Act::Stand, 0, hue(c as u8 * 3)); } }
    } else if page > 1.0 {
        // Animals alone: from nearby standing, walking and grazing, then the plainer ones used from afar.
        for (i, b) in Beast::ALL.iter().enumerate() { for (r, (act, px)) in [(Act::Stand, 200.0), (Act::Walk, 200.0), (Act::Graze, 200.0), (Act::Stand, 5.0)].into_iter().enumerate() { put(lib.beast(*b, px), 44.7 + i as f32 * 0.86 - r as f32 * 0.10, 30.3 + r as f32 * 1.05, 0.35, 1.0, act, 0, crate::gfx::models::coat(*b, r as u32 * 8)); } }
    } else {
        use crate::gfx::mesh::bone::*;
        for c in Culture::ALL {
            let y = 28.6 + c as u8 as f32 * 1.0;
            for (i, (act, tool, f)) in [(Act::Stand, 0, false), (Act::Walk, 0, false), (Act::Carry, SACK, false), (Act::Chop, AXE, false), (Act::Hoe, HOE, false), (Act::Hammer, HAMMER, false), (Act::Fish, ROD, false), (Act::Talk, STAFF, false), (Act::Pray, 0, false), (Act::Stand, BLADE, true), (Act::Fight, BLADE, true), (Act::Shoot, BOW, true), (Act::Shoot, GUN, true)].into_iter().enumerate() {
                put(lib.person(c, i % 2 == 1, f, epoch, 200.0), 43.0 + i as f32 * 0.82, y, 0.9, 1.0, act, tool, hue(c as u8 * 5));
            }
        }
        for (i, b) in Beast::ALL.iter().enumerate() { put(lib.beast(*b, 200.0), 43.2 + i as f32 * 1.15, 33.2, 0.7, 1.0, if i % 3 == 0 { Act::Graze } else { Act::Walk }, 0, crate::gfx::models::coat(*b, 0)); }
        for i in 0..4 { put(lib.misc + i, 43.6 + i as f32 * 1.5, 34.7, 0.5, 1.0, Act::Stand, 0, hue(2)); }
        for t in 1..10u8 { put(lib.tree(t, 0, false), 42.0 + t as f32 * 1.3, 26.6, 0.0, 1.0, Act::Stand, 0, hue(0)); }
    }
    gpu.sync(&mut g, &mut s, None);
    gpu.draw(size, &g, &s, lib, &env, &view, 0.1, 0.0, true, None, None).unwrap();
    save_png(path, size.0, size.1, &gpu.pixels().unwrap());
}

/// All icons in two sizes, coats of arms and samples of text.
fn icons() {
    use crate::ui::*;
    let (w, h) = (1600usize, 1000usize);
    let mut u = Ui::new();
    u.start(vec2(w as f32, h as f32), 1.0, 0.016);
    u.p.fill(rect(0.0, 0.0, w as f32, h as f32), 0.0, INK);
    for (i, icon) in Icon::ALL.iter().enumerate() {
        let (x, y) = (14.0 + (i % 18) as f32 * 88.0, 12.0 + (i / 18) as f32 * 96.0);
        u.p.icon(*icon, rect(x, y, 52.0, 52.0), IVORY, BRASS);
        u.p.icon(*icon, rect(x + 56.0, y + 26.0, 22.0, 22.0), IVORY, BRASS);
        u.write(rect(x, y + 56.0, 80.0, 16.0), Face::Text, 11.0, MUTED, Align::Left, &format!("{icon:?}"));
    }
    for e in 0..32u16 { let b = hue(e as u8); u.p.shield(rect(300.0 + e as f32 * 40.0, 610.0, 36.0, 36.0), e * 9 + 3, [b[0], b[1], b[2], 255], if e % 2 == 0 { IVORY } else { rgb(0x1a1d24) }, if e % 2 == 0 { rgb(0x20222a) } else { GOLD }); }
    u.panel(rect(20.0, 680.0, 420.0, 290.0));
    u.caps(rect(40.0, 694.0, 300.0, 20.0), 12.0, BRASS, Align::Left, "Kronika świata");
    u.write(rect(40.0, 716.0, 380.0, 40.0), Face::Light, 30.0, IVORY, Align::Left, "Belamar, Rok 214");
    u.para(rect(40.0, 764.0, 380.0, 0.0), Face::Text, 14.5, IVORY, "Zażółć gęślą jaźń. Belamar wypowiada wojnę państwu Kargan z powodu spalonego lasu; AVATAR, Ty, Wola, To, LT.");
    u.para(rect(40.0, 844.0, 380.0, 0.0), Face::Text, 13.0, MUTED, "The quick brown fox jumps over the lazy dog 0123456789. „Cudzysłów” – półpauza… 12 °C, 45%");
    u.button(id("a", 0), rect(40.0, 912.0, 130.0, 36.0), Look::Brass, Some(Icon::Play), "Zagraj");
    u.button(id("a", 1), rect(180.0, 912.0, 120.0, 36.0), Look::Plain, Some(Icon::Folder), "Wczytaj");
    u.button(id("a", 2), rect(310.0, 912.0, 110.0, 36.0), Look::Danger, None, "Usuń");
    u.panel(rect(470.0, 680.0, 420.0, 290.0));
    let mut v = 0.4; u.slider(id("s", 0), rect(490.0, 700.0, 240.0, 30.0), &mut v, 0.0, 1.0, 0.0);
    let mut b = true; u.switch(id("s", 1), rect(490.0, 740.0, 240.0, 30.0), &mut b);
    b = false; u.switch(id("s", 2), rect(490.0, 772.0, 240.0, 30.0), &mut b);
    let mut c = 1; u.choice(id("s", 3), rect(490.0, 812.0, 380.0, 34.0), &["Mała", "Średnia", "Duża", "Wielka"], &mut c);
    let mut t = String::from("Halmarford"); u.field(id("s", 4), rect(490.0, 860.0, 380.0, 36.0), &mut t, 30, "nazwa");
    for (i, k) in [Icon::Pause, Icon::Play, Icon::Fast, Icon::Faster, Icon::Eye, Icon::Gear].into_iter().enumerate() { u.icon_button(id("i", i as u64), rect(490.0 + i as f32 * 42.0, 916.0, 38.0, 38.0), k, i == 1, "", ""); }
    u.plate(rect(920.0, 680.0, 300.0, 84.0));
    u.write_tracked(rect(920.0, 690.0, 300.0, 40.0), Face::Bold, 22.0, 0.1, rgb(0x2a1f0c), Align::Mid, "MUNDARIUM");
    for i in 0..5 { u.p.arc(vec2(1300.0, 760.0), 30.0 + i as f32 * 9.0, 5.0, 0.1 * i as f32, 0.3 + 0.1 * i as f32, [BRASS, MOSS, SEA, RUST, IVORY][i]); u.p.line(vec2(1400.0, 700.0 + i as f32 * 20.0), vec2(1580.0, 690.0 + i as f32 * 47.0), 1.0 + i as f32 * 0.8, IVORY); }
    u.finish();
    let mut out = vec![0u32; w * h];
    let pool = crate::pool::Pool::new(4);
    for _ in 0..3 { crate::ui::soft::paint(&u.p.list, &u.p.masks, &u.p.images, &mut out, w, h, &pool); }
    for k in 0..7 {
        let part: Vec<_> = u.p.list.iter().filter(|q| q.kind == k as f32).copied().collect();
        let mut o = out.clone();
        let t = std::time::Instant::now();
        for _ in 0..20 { crate::ui::soft::paint(&part, &u.p.masks, &u.p.images, &mut o, w, h, &pool); }
        println!("kind {k}: {} shapes, {:.3} ms", part.len(), t.elapsed().as_secs_f32() * 50.0);
    }
    save_png(&format!("{}/icons.png", arg("--out").unwrap_or(".".into())), w as u32, h as u32, &out.iter().flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, *c as u8, 255]).collect::<Vec<u8>>());
}
