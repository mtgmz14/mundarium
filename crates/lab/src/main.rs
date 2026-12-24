mod jpeg;
mod run;
use mundarium_sim::{worldgen::generate, map::*, util::*};
use std::time::Instant;

pub fn arg(name: &str) -> Option<String> { let a: Vec<String> = std::env::args().collect(); a.iter().position(|x| x == name).and_then(|i| a.get(i + 1)).cloned() }
pub fn num<T: std::str::FromStr>(name: &str, d: T) -> T { arg(name).and_then(|s| s.parse().ok()).unwrap_or(d) }

pub fn save_png(path: &str, w: usize, h: usize, rgb: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}

pub fn preview(m: &Map) -> Vec<u8> {
    let mut out = Vec::with_capacity(m.len() * 3);
    for c in 0..m.len() {
        let (x, y) = m.xy(c);
        let h = |a: i32, b: i32| m.idx(x + a, y + b).map_or(m.height[c], |i| m.surface(i));
        let l = (0.9 + (h(1, 0) - h(-1, 0) + h(0, 1) - h(0, -1)) * -0.22).clamp(0.45, 1.35);
        let mut k: [f32; 3] = match m.biome(c) {
            Biome::Deep => [22., 58., 96.], Biome::Sea => [44., 104., 140.], Biome::Lake => [62., 124., 160.], Biome::River => [74., 140., 178.],
            Biome::Beach => [214., 200., 152.], Biome::Meadow => [124., 158., 74.], Biome::Steppe => [170., 164., 98.], Biome::Savanna => [186., 168., 88.],
            Biome::Desert => [222., 196., 138.], Biome::Forest => [92., 134., 62.], Biome::Taiga => [92., 122., 84.], Biome::Jungle => [62., 124., 50.],
            Biome::Swamp => [92., 112., 74.], Biome::Tundra => [158., 158., 138.], Biome::Rock => [140., 132., 124.], Biome::Snow => [238., 242., 246.], Biome::Ash => [80., 76., 74.],
        };
        if m.tree[c] != 0 { k = k.map(|v| v * 0.68); }
        if num::<u8>("--ore", 0) == 1 { match Ore::from_u8(m.ore[c]) { Ore::Copper => k = [255., 120., 40.], Ore::Iron => k = [200., 30., 30.], Ore::Coal => k = [10., 10., 10.], Ore::Gold => k = [255., 230., 0.], _ => {} } }
        for v in k { out.push((v * l).min(255.0) as u8); }
    }
    out
}

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    match cmd.as_str() {
        "maps" => {
            // Contact sheet: one row per shape, one column per seed.
            let (size, cols) = (num("--size", 384usize), num("--cols", 4usize));
            let mut sheet = vec![0u8; size * size * cols * 5 * 3];
            for (r, shape) in Shape::ALL.into_iter().enumerate() {
                for k in 0..cols {
                    let t = Instant::now();
                    let cfg = MapCfg { seed: num("--seed", 1u64) + k as u64, size: size as u16, shape, ..Default::default() };
                    let m = generate(&cfg);
                    let land = (0..m.len()).filter(|&c| !m.is_water(c)).count() as f32 / m.len() as f32;
                    let top = m.height.iter().fold(0.0f32, |a, &b| a.max(b));
                    println!("{shape:?} seed {} : {:.0} ms, land {:.0}%, peak {top:.1}, rivers {}, trees {}, lake cells {}", cfg.seed, t.elapsed().as_secs_f32() * 1000.0, land * 100.0, m.rivers.len(),
                        m.tree.iter().filter(|&&t| t != 0).count(), m.biome.iter().filter(|&&b| b == Biome::Lake as u8).count());
                    let p = preview(&m);
                    for y in 0..size { let o = ((r * size + y) * size * cols + k * size) * 3; sheet[o..o + size * 3].copy_from_slice(&p[y * size * 3..(y + 1) * size * 3]); }
                }
            }
            save_png(&arg("--out").unwrap_or("maps.png".into()), size * cols, size * 5, &sheet);
        }
        "map" => {
            let cfg = MapCfg { seed: num("--seed", 1), size: num("--size", 512), ..Default::default() };
            let m = generate(&cfg);
            save_png(&arg("--out").unwrap_or("map.png".into()), m.w, m.h, &preview(&m));
            for r in m.rivers.iter().take(8) { let (a, b) = (m.center(r.path[0] as usize), m.center(r.path[r.path.len() / 2] as usize)); println!("river {} cells, flow {:.0}, from {:.0},{:.0} by {:.0},{:.0}", r.path.len(), r.flow, a.x, a.y, b.x, b.y); }
            let mut f = Fnv::default();
            for h in &m.height { f.bytes(&h.to_bits().to_le_bytes()); }
            println!("height hash {:016x}", f.0);
        }
        "biomes" => {
            let mut sum = [0usize; 17]; let mut land = 0;
            for k in 0..12 { let m = generate(&MapCfg { seed: 100 + k, size: num("--size", 512), shape: Shape::ALL[k as usize % 5], ..Default::default() }); for c in 0..m.len() { if !m.is_water(c) { land += 1; sum[m.biome[c] as usize] += 1; } } }
            for b in Biome::ALL { if !b.water() { print!("{b:?} {:.1}%  ", sum[b as usize] as f32 / land as f32 * 100.0); } }
            println!();
        }
        "run" => run::one(),
        "fires" => run::fires(),
        "batch" => run::batch(),
        "gather" => run::gather(),
        "time" => run::time_use(),
        "jpeg" => jpeg::run(),
        _ => eprintln!("usage: mundarium-lab maps|map|biomes|run|batch|gather|fires|time|jpeg [--seed N] [--size N] [--years N] [--out file.png]"),
    }
}
