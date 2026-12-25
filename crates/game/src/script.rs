//! Playing the game from a file or from the standard input, for tests and pictures: one command per line.
//!
//! wait SECONDS · move X Y · click X Y [left|right|middle] · drag X Y X2 Y2 [button] [SECONDS] · wheel X Y STEPS · key NAME · text WORDS
//! shot FILE [clean] · size W H · speed 0..4 · look X Y DISTANCE [YAW] · fly X Y DISTANCE [YAW] · town N [DISTANCE] · state N · person · building KIND · cast POWER X Y [SIZE] [X2 Y2]
//! casttown POWER N [SIZE] · observe on|off · focus on|off · new SEED [SIZE] · load FILE [paused] · save FILE · print · day 0..1 · name TEXT · set KEY VALUE · until YEAR · say · quit
//! lose (the graphics card goes away, as when its driver starts anew) · crash (the game breaks down)
use std::io::BufRead;
use std::sync::mpsc::{Receiver, channel};

pub struct Script { lines: Receiver<String>, pub wait: f32, pub until: Option<u32> }
impl Script {
    /// `-` reads the standard input, so that another program can lead the game step by step.
    pub fn open(from: &str) -> Result<Script, String> {
        let (tx, lines) = channel();
        let source: Box<dyn BufRead + Send> = if from == "-" { Box::new(std::io::BufReader::new(std::io::stdin())) } else { Box::new(std::io::BufReader::new(std::fs::File::open(from).map_err(|e| format!("{from}: {e}"))?)) };
        std::thread::spawn(move || { for l in source.lines() { let Ok(l) = l else { return }; if tx.send(l).is_err() { return; } } });
        Ok(Script { lines, wait: 0.0, until: None })
    }
    /// The next command, when the last one has been waited for.
    pub fn next(&mut self, dt: f32, year: u32) -> Option<Vec<String>> {
        if let Some(y) = self.until { if year < y { return None; } self.until = None; }
        self.wait -= dt;
        if self.wait > 0.0 { return None; }
        loop {
            let l = self.lines.try_recv().ok()?;
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') { continue; }
            return Some(l.split_whitespace().map(str::to_string).collect());
        }
    }
}
