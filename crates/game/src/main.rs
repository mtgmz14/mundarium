// No black console window next to the game on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use mundarium::app::Args;
use mundarium::store::Renderer;

fn main() {
    let mut a = std::env::args().skip(1).peekable();
    if a.peek().is_some_and(|x| x == "studio") { return mundarium::studio::run(); }
    let mut o = Args::default();
    let mut bad = None;
    while let Some(k) = a.next() {
        let mut value = || a.next().unwrap_or_default();
        match k.as_str() {
            "--data" => o.data = Some(value().into()),
            "--load" => o.load = Some(value().into()),
            "--script" => o.script = Some(value()),
            "--log" => o.log = Some(value().into()),
            "--size" => o.size = value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))),
            "--threads" => o.threads = value().parse().unwrap_or(0),
            "--blind" => o.blind = true,
            "--cpu" => o.renderer = Some(Renderer::Processor),
            "--gpu" => o.renderer = Some(Renderer::Card),
            "--play" => o.play = true,
            "--wav" => o.wav = Some(value().into()),
            "--mute" => o.mute = true,
            "--observe" => { o.play = true; o.observe = true; }
            "--version" => { println!("Mundarium {}", env!("CARGO_PKG_VERSION")); return; }
            "--help" | "-h" => { println!("{HELP}"); return; }
            other => bad = Some(other.to_string()),
        }
    }
    if let Some(b) = bad { eprintln!("Unknown option: {b}\n\n{HELP}"); std::process::exit(2); }
    if let Err(e) = mundarium::app::run(o) { eprintln!("Mundarium: {e}"); std::process::exit(1); }
}
const HELP: &str = "Mundarium, a living diorama of a world

  --load FILE       open a saved world at once
  --play            skip the title screen
  --observe         start in observer mode
  --cpu / --gpu     draw with the processor or the graphics card
  --size WxH        size of the window
  --data DIR        keep settings and saves in this folder
  --mute            open no sound device
  --wav FILE        record the sound of the game into a file instead of playing it
  --log FILE        write frame times and memory use every ten seconds
  --script FILE     play commands from a file, or from standard input with -
  --blind           run without a window
  --threads N       processor cores used for drawing
  --version";
