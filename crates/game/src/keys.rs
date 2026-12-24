//! Keyboard shortcuts that the player can change.
use crate::story::t;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use winit::keyboard::KeyCode;

macro_rules! actions { ($($n:ident $id:literal $key:ident $pl:literal $en:literal)*) => {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub enum Action { $($n),* }
    impl Action {
        pub const ALL: &'static [Action] = &[$(Action::$n),*];
        pub fn id(self) -> &'static str { match self { $(Action::$n => $id),* } }
        fn usual(self) -> KeyCode { match self { $(Action::$n => KeyCode::$key),* } }
        pub fn name(self) -> &'static str { match self { $(Action::$n => t($pl, $en)),* } }
    }
} }
actions! {
    Pause "pause" Space "Pauza" "Pause"
    Speed1 "speed1" Digit1 "Zwykłe tempo" "Normal speed"
    Speed2 "speed2" Digit2 "Szybko" "Fast"
    Speed3 "speed3" Digit3 "Bardzo szybko" "Very fast"
    Speed4 "speed4" Digit4 "Najszybciej" "Fastest"
    North "north" KeyW "Kamera do przodu" "Camera forward"
    South "south" KeyS "Kamera do tyłu" "Camera back"
    West "west" KeyA "Kamera w lewo" "Camera left"
    East "east" KeyD "Kamera w prawo" "Camera right"
    TurnLeft "turn_left" KeyQ "Obrót w lewo" "Turn left"
    TurnRight "turn_right" KeyE "Obrót w prawo" "Turn right"
    Nearer "nearer" KeyR "Przybliż" "Zoom in"
    Farther "farther" KeyF "Oddal" "Zoom out"
    Observer "observer" KeyO "Tryb obserwatora" "Observer mode"
    Chronicle "chronicle" KeyC "Kronika" "Chronicle"
    Realms "realms" KeyB "Państwa" "Realms"
    Charts "charts" KeyG "Wykresy" "Charts"
    Layers "layers" KeyL "Następna mapa" "Next map layer"
    Smaller "smaller" BracketLeft "Mniejszy zasięg mocy" "Smaller power"
    Larger "larger" BracketRight "Większy zasięg mocy" "Larger power"
    Hide "hide" KeyH "Ukryj interfejs" "Hide interface"
    Full "full" F11 "Pełny ekran" "Full screen"
    Mini "mini" F10 "Małe okno" "Small window"
    Save "save" F5 "Szybki zapis" "Quick save"
    Picture "picture" F12 "Zrzut ekranu" "Screenshot"
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Keys(BTreeMap<String, String>);
impl Keys {
    /// Fills in shortcuts missing from the file and drops unknown ones.
    pub fn complete(&mut self) {
        self.0.retain(|k, v| Action::ALL.iter().any(|a| a.id() == k) && code(v).is_some());
        for a in Action::ALL { self.0.entry(a.id().into()).or_insert_with(|| name(a.usual()).into()); }
    }
    pub fn of(&self, a: Action) -> KeyCode { self.0.get(a.id()).and_then(|v| code(v)).unwrap_or(a.usual()) }
    pub fn find(&self, k: KeyCode) -> Option<Action> { Action::ALL.iter().copied().find(|&a| self.of(a) == k) }
    /// Gives a key to an action; the action that had it before takes over the old key, so nothing is left without one.
    pub fn set(&mut self, a: Action, k: KeyCode) {
        if name(k).is_empty() { return; }
        let old = self.of(a);
        if let Some(b) = self.find(k) && b != a { self.0.insert(b.id().into(), name(old).into()); }
        self.0.insert(a.id().into(), name(k).into());
    }
    pub fn label(&self, a: Action) -> &'static str { label(self.of(a)) }
}

macro_rules! table { ($($k:ident $l:literal)*) => { const TABLE: &[(KeyCode, &str, &str)] = &[$((KeyCode::$k, stringify!($k), $l)),*]; } }
table! {
    KeyA "A" KeyB "B" KeyC "C" KeyD "D" KeyE "E" KeyF "F" KeyG "G" KeyH "H" KeyI "I" KeyJ "J" KeyK "K" KeyL "L" KeyM "M" KeyN "N" KeyO "O" KeyP "P" KeyQ "Q" KeyR "R" KeyS "S" KeyT "T" KeyU "U" KeyV "V" KeyW "W" KeyX "X" KeyY "Y" KeyZ "Z"
    Digit0 "0" Digit1 "1" Digit2 "2" Digit3 "3" Digit4 "4" Digit5 "5" Digit6 "6" Digit7 "7" Digit8 "8" Digit9 "9"
    F1 "F1" F2 "F2" F3 "F3" F4 "F4" F5 "F5" F6 "F6" F7 "F7" F8 "F8" F9 "F9" F10 "F10" F11 "F11" F12 "F12"
    Space "Space" Tab "Tab" Backquote "`" Minus "-" Equal "=" BracketLeft "[" BracketRight "]" Backslash "\\" Semicolon ";" Quote "'" Comma "," Period "." Slash "/" Insert "Ins" Home "Home" End "End" PageUp "PgUp" PageDown "PgDn"
    Numpad0 "Num 0" Numpad1 "Num 1" Numpad2 "Num 2" Numpad3 "Num 3" Numpad4 "Num 4" Numpad5 "Num 5" Numpad6 "Num 6" Numpad7 "Num 7" Numpad8 "Num 8" Numpad9 "Num 9" NumpadAdd "Num +" NumpadSubtract "Num -" NumpadMultiply "Num *" NumpadDivide "Num /"
}
pub fn label(k: KeyCode) -> &'static str { if k == KeyCode::Space { return t("Spacja", "Space"); } TABLE.iter().find(|e| e.0 == k).map_or("?", |e| e.2) }
fn name(k: KeyCode) -> &'static str { TABLE.iter().find(|e| e.0 == k).map_or("", |e| e.1) }
pub fn code(s: &str) -> Option<KeyCode> { TABLE.iter().find(|e| e.1 == s).map(|e| e.0) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_action_keeps_a_key_of_its_own() {
        let mut k = Keys::default();
        k.complete();
        k.set(Action::Pause, KeyCode::KeyC);
        assert_eq!((k.find(KeyCode::KeyC), k.find(KeyCode::Space)), (Some(Action::Pause), Some(Action::Chronicle)));
        let mut all: Vec<_> = Action::ALL.iter().map(|&a| k.of(a)).collect();
        all.sort(); all.dedup();
        assert_eq!(all.len(), Action::ALL.len());
        k.set(Action::Pause, KeyCode::Escape);
        assert_eq!(k.of(Action::Pause), KeyCode::KeyC, "keys without a name cannot be used");
    }
}
