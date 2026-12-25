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
    // A script has nobody who could close a message.
    let alone = o.script.is_some();
    if let Some(b) = bad { tell(&format!("Unknown option: {b}\n\n{HELP}"), alone); std::process::exit(2); }
    match std::panic::catch_unwind(|| mundarium::app::run(o)) {
        Ok(Ok(())) => {}
        Ok(Err(e)) => { tell(&e, alone); std::process::exit(1); }
        Err(_) => { tell(mundarium::story::t("Gra zatrzymała się z powodu błędu. Świat został zapisany, jeśli to było możliwe. Szczegóły są w pliku crash.txt w folderze z zapisami.", "The game stopped because of an error. The world has been saved if that was possible. The details are in the file crash.txt in the folder with your saves."), alone); std::process::exit(3); }
    }
}

/// Says why the game cannot go on. On Windows nobody sees the standard output of a program with a window.
fn tell(text: &str, alone: bool) {
    eprintln!("Mundarium: {text}");
    #[cfg(windows)]
    if !alone {
        #[link(name = "user32")]
        unsafe extern "system" { fn MessageBoxW(owner: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32; }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        // Both texts live until the call returns, and 0x10 asks for the sign of an error.
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Mundarium").as_ptr(), 0x10); }
    }
    #[cfg(not(windows))]
    let _ = alone;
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
