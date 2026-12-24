//! For whoever cannot hear: sounds as files, as numbers and as pictures of their spectrum.
use super::bank::{Bank, Snd};
use super::mixer::*;
use super::synth::*;
use crate::canvas::write_png;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::{Arc, OnceLock, mpsc::sync_channel};

/// A stereo file with 16 bits, written as it grows.
pub struct Wav { f: std::io::BufWriter<std::fs::File>, n: u32 }
impl Wav {
    pub fn create(p: &Path) -> std::io::Result<Wav> { let mut f = std::io::BufWriter::new(std::fs::File::create(p)?); f.write_all(&head(0))?; Ok(Wav { f, n: 0 }) }
    pub fn add(&mut self, v: &[f32]) { for x in v { let _ = self.f.write_all(&((x.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes()); } self.n += v.len() as u32 * 2; }
    pub fn close(mut self) -> std::io::Result<()> { self.f.seek(SeekFrom::Start(0))?; self.f.write_all(&head(self.n))?; self.f.flush() }
}
fn head(n: u32) -> [u8; 44] {
    let mut h = [0u8; 44];
    h[..4].copy_from_slice(b"RIFF"); h[4..8].copy_from_slice(&(n + 36).to_le_bytes()); h[8..16].copy_from_slice(b"WAVEfmt ");
    h[16..20].copy_from_slice(&16u32.to_le_bytes()); h[20..22].copy_from_slice(&1u16.to_le_bytes()); h[22..24].copy_from_slice(&2u16.to_le_bytes());
    h[24..28].copy_from_slice(&(RATE as u32).to_le_bytes()); h[28..32].copy_from_slice(&(RATE as u32 * 4).to_le_bytes()); h[32..34].copy_from_slice(&4u16.to_le_bytes()); h[34..36].copy_from_slice(&16u16.to_le_bytes());
    h[36..40].copy_from_slice(b"data"); h[40..44].copy_from_slice(&n.to_le_bytes());
    h
}
/// Strength of the frequencies of a piece whose length is a power of two.
fn spectrum(x: &[f32]) -> Vec<f32> {
    let n = x.len();
    let mut re: Vec<f32> = x.iter().enumerate().map(|(i, v)| v * (0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())).collect();
    let mut im = vec![0.0f32; n];
    let mut j = 0;
    for i in 1..n { let mut b = n >> 1; while j & b != 0 { j ^= b; b >>= 1; } j |= b; if i < j { re.swap(i, j); } }
    let mut len = 2;
    while len <= n {
        for s in (0..n).step_by(len) { for k in 0..len / 2 { let (c, d) = { let a = -TAU * k as f32 / len as f32; (a.cos(), a.sin()) }; let (a, b) = (s + k, s + k + len / 2); let (r, i) = (re[b] * c - im[b] * d, re[b] * d + im[b] * c); re[b] = re[a] - r; im[b] = im[a] - i; re[a] += r; im[a] += i; } }
        len *= 2;
    }
    (0..n / 2).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt() * 4.0 / n as f32).collect()
}
/// Time to the right, pitch upwards on a logarithmic scale from 30 Hz to 20 kHz, 80 dB from black to white. The wave lies below.
pub fn picture(path: &Path, mono: &[f32], w: usize) -> std::io::Result<()> {
    let (hi, lo) = (420usize, 90usize);
    let h = hi + lo;
    let mut px = vec![0u8; w * h * 4];
    for p in px.chunks_mut(4) { p[3] = 255; }
    const N: usize = 4096;
    let hop = mono.len() as f32 / w as f32;
    for x in 0..w {
        let at = (x as f32 * hop) as usize;
        let part: Vec<f32> = (0..N).map(|i| mono.get((at + i).wrapping_sub(N / 2)).copied().unwrap_or(0.0)).collect();
        let s = spectrum(&part);
        for y in 0..hi {
            let hz = |y: f32| 30.0 * (20_000.0f32 / 30.0).powf(1.0 - y / hi as f32);
            let (a, b) = (hz(y as f32 + 1.0) * N as f32 / SR, hz(y as f32) * N as f32 / SR);
            let v = if b - a > 1.0 { s[a as usize..=(b as usize).min(N / 2 - 1)].iter().fold(0.0f32, |m, v| m.max(*v)) } else { let i = (a as usize).min(N / 2 - 2); s[i] + (s[i + 1] - s[i]) * a.fract() };
            let k = ((20.0 * v.max(1e-9).log10() + 80.0) / 80.0).clamp(0.0, 1.0);
            let c = [(k * 1.8 - 0.35).clamp(0.0, 1.0), (k * 1.9 - 0.9).clamp(0.0, 1.0), ((k * 3.0).min(1.0) * 0.5 + (k * 4.0 - 3.0).max(0.0) * 0.5).clamp(0.0, 1.0)];
            for i in 0..3 { px[(y * w + x) * 4 + i] = (c[i] * 255.0) as u8; }
        }
        let part = &mono[at.min(mono.len() - 1)..((at as f32 + hop) as usize + 1).min(mono.len())];
        let (a, b) = part.iter().fold((0.0f32, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v)));
        for y in 0..lo { let v = 1.0 - 2.0 * (y as f32 + 0.5) / lo as f32; if v >= a - 0.02 && v <= b + 0.02 { let i = ((hi + y) * w + x) * 4; px[i..i + 3].copy_from_slice(&[120, 200, 160]); } }
    }
    // Lines at 100 Hz, 1 kHz and 10 kHz.
    for hz in [100.0f32, 1000.0, 10_000.0] { let y = ((1.0 - (hz / 30.0).ln() / (20_000.0f32 / 30.0).ln()) * hi as f32) as usize; for x in (0..w).step_by(6) { let i = (y * w + x) * 4; px[i..i + 3].copy_from_slice(&[90, 90, 90]); } }
    write_png(path, w as u32, h as u32, &px).map_err(std::io::Error::other)
}
fn numbers(v: &[f32]) -> (f32, f32, f32) { let n = v.len().max(1) as f32; let top = v.iter().fold(0.0f32, |a, x| a.max(x.abs())); let dc = v.iter().sum::<f32>() / n; ((v.iter().map(|x| x * x).sum::<f32>() / n).sqrt(), top, dc) }
/// Loudness in decibels.
fn db(x: f32) -> f32 { 20.0 * x.max(1e-6).log10() }

/// Draws and measures a recording made by [`Wav`].
pub fn hear(file: &Path, png: &Path) -> Result<(), String> {
    let b = std::fs::read(file).map_err(|e| e.to_string())?;
    let v: Vec<f32> = b.get(44..).unwrap_or(&[]).chunks_exact(4).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32 + i16::from_le_bytes([c[2], c[3]]) as f32) / 65_536.0).collect();
    if v.is_empty() { return Err("no sound in it".into()); }
    let (rms, top, dc) = numbers(&v);
    println!("{:.1} s, rms {:.1} dB, peak {:.1} dB, dc {dc:.5}", v.len() as f32 / SR, db(rms), db(top));
    println!("every second: {}", v.chunks(RATE).map(|c| format!("{:.0}", db(numbers(c).0))).collect::<Vec<_>>().join(" "));
    picture(png, &v, 1600).map_err(|e| e.to_string())
}
/// Writes everything there is to hear into a folder.
pub fn all(dir: &Path, secs: f32) -> Result<(), String> {
    let fail = |e: std::io::Error| e.to_string();
    let t = std::time::Instant::now();
    let bank = Bank::new();
    println!("bank made in {:.0} ms, {:.1} MB", t.elapsed().as_secs_f32() * 1000.0, bank.bytes() as f32 / 1048576.0);
    let mut row = vec![];
    for s in Snd::ALL {
        for i in 0..s.takes() {
            let v: Vec<f32> = bank.get(s, i).iter().map(|v| *v as f32 / 32_768.0).collect();
            let (rms, top, dc) = numbers(&v);
            println!("{s:?} {i}: {:.2} s, rms {:.1} dB, peak {top:.2}, dc {dc:.5}", v.len() as f32 / SR, db(rms));
            if i == 0 { row.extend(&v); row.extend(vec![0.0; RATE / 5]); }
        }
    }
    // Three rows are easier to look at than one endless one.
    for (i, part) in row.chunks(row.len() / 4 + 1).enumerate() { picture(&dir.join(format!("bank{i}.png")), part, 1600).map_err(fail)?; }
    let mut w = Wav::create(&dir.join("bank.wav")).map_err(fail)?;
    w.add(&row.iter().flat_map(|v| [*v, *v]).collect::<Vec<_>>());
    w.close().map_err(fail)?;
    let shared = Arc::new(OnceLock::new());
    let _ = shared.set(bank);
    // Every layer alone, at the usual settings.
    let one = |air: Air| { let (tx, rx) = sync_channel(64); let mut m = Mixer::new(shared.clone(), rx, 3); let _ = tx.send(Msg::Levels(Levels { all: 0.64, music: 0.0, air: 0.7, fx: 0.8 })); let _ = tx.send(Msg::Air(air)); let mut out = vec![0.0f32; RATE * 2 * 24]; m.render(&mut out); let v = &out[RATE * 8..]; let (rms, top, _) = numbers(v); (db(rms), db(top)) };
    let o = Air::default();
    for (n, a) in [("wind", Air { wind: 1.0, ..o }), ("sea", Air { sea: 1.0, ..o }), ("river", Air { river: 1.0, ..o }), ("rain", Air { rain: 1.0, ..o }), ("fire", Air { fire: 1.0, ..o }), ("rumble", Air { rumble: 1.0, ..o }), ("howl", Air { howl: 1.0, ..o }), ("town", Air { town: 1.0, ..o }), ("work", Air { work: 1.0, ..o }), ("woods", Air { woods: 1.0, ..o }), ("night", Air { meadow: 1.0, night: 1.0, ..o })] { let (r, t) = one(a); println!("layer {n}: rms {r:.1} dB, peak {t:.1} dB"); }
    let calm = Air { wind: 0.25, ..Default::default() };
    let scenes: [(&str, bool, Air); 10] = [
        ("music-day", true, Air::default()), ("music-night", true, Air { night: 1.0, cold: 0.7, ..Default::default() }), ("music-war", true, Air { tense: 1.0, ..Default::default() }),
        ("coast", false, Air { sea: 0.9, wind: 0.4, ..calm }), ("woods-day", false, Air { woods: 1.0, meadow: 0.4, river: 0.6, ..calm }), ("meadow-night", false, Air { meadow: 1.0, woods: 0.5, night: 1.0, ..calm }),
        ("town", false, Air { town: 0.9, work: 1.0, meadow: 0.3, ..calm }), ("battle", false, Air { fight: 1.0, tense: 0.8, ..calm }), ("storm", false, Air { rain: 1.0, wind: 0.8, ..calm }), ("doom", false, Air { howl: 0.8, rumble: 0.9, fire: 1.0, ..calm }),
    ];
    for (name, music, air) in scenes {
        let (tx, rx) = sync_channel(4096);
        let mut m = Mixer::new(shared.clone(), rx, 11);
        let _ = tx.send(Msg::Levels(Levels { all: 0.64, music: if music { 0.55 } else { 0.0 }, air: if music { 0.0 } else { 0.7 }, fx: 0.8 }));
        let _ = tx.send(Msg::Air(air));
        if name == "battle" { let mut r = Rnd::new(4); for i in 0..240 { let s = [Snd::Clash, Snd::Clash, Snd::Arrow, Snd::Shot, Snd::Cannon][r.below(5)]; let _ = tx.send(Msg::Play { snd: s, loud: r.range(0.05, 0.3), pan: r.n(), far: r.range(0.1, 0.8), rate: 1.0, wait: i as f32 * 0.12 }); } }
        if name == "storm" { for i in 0..5 { let _ = tx.send(Msg::Play { snd: Snd::Thunder, loud: 0.3 + 0.15 * i as f32, pan: 0.0, far: 0.8 - 0.15 * i as f32, rate: 1.0, wait: 2.0 + i as f32 * 5.0 }); } }
        let len = if music { secs } else { 30.0 };
        let mut out = vec![0.0f32; (len * SR) as usize * 2];
        let t = std::time::Instant::now();
        for c in out.chunks_mut(1024) { m.render(c); }
        let cost = t.elapsed().as_secs_f32() / len * 100.0;
        let (rms, top, dc) = numbers(&out);
        println!("{name}: rms {:.1} dB, peak {:.1} dB, dc {dc:.5}, {cost:.2}% of one core", db(rms), db(top));
        let mut w = Wav::create(&dir.join(format!("{name}.wav"))).map_err(fail)?;
        w.add(&out);
        w.close().map_err(fail)?;
        picture(&dir.join(format!("{name}.png")), &out.chunks(2).map(|s| (s[0] + s[1]) * 0.5).collect::<Vec<_>>(), 1600).map_err(fail)?;
    }
    Ok(())
}
