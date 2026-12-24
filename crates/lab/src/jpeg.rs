//! Smaller copies of screenshots for the README.
use crate::num;

/// `mundarium-lab jpeg IN.png OUT.jpg [--width N] [--quality N]`
pub fn run() {
    let a: Vec<String> = std::env::args().skip(2).collect();
    let mut r = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(&a[0]).unwrap())).read_info().unwrap();
    let mut b = vec![0; r.output_buffer_size().unwrap()];
    let i = r.next_frame(&mut b).unwrap();
    let (w, h, n) = (i.width as usize, i.height as usize, i.color_type.samples());
    let tw = num("--width", w).min(w);
    let th = (h * tw + w / 2) / w;
    // Every new point is the mean of the area it covers, weighted at the edges.
    let span = |k: usize, to: usize, from: usize| { let (a, b) = (k as f32 * from as f32 / to as f32, (k + 1) as f32 * from as f32 / to as f32); (a.floor() as usize..(b.ceil() as usize).min(from)).map(move |i| (i, (b.min(i as f32 + 1.0) - a.max(i as f32)).max(0.0))) };
    let mut o = Vec::with_capacity(tw * th * 3);
    for y in 0..th { for x in 0..tw {
        let (mut s, mut t) = ([0.0f32; 3], 0.0);
        for (j, wy) in span(y, th, h) { for (i, wx) in span(x, tw, w) { let k = wx * wy; t += k; for c in 0..3 { s[c] += b[(j * w + i) * n + c] as f32 * k; } } }
        o.extend(s.map(|v| (v / t).round() as u8));
    } }
    let mut e = jpeg_encoder::Encoder::new_file(&a[1], num("--quality", 88u8)).unwrap();
    e.set_progressive(true);
    e.encode(&o, tw as u16, th as u16, jpeg_encoder::ColorType::Rgb).unwrap();
    println!("{} {tw}x{th} {} kB", a[1], std::fs::metadata(&a[1]).unwrap().len() / 1024);
}
