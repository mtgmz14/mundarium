# Credits / Autorstwo

Mundarium: code, pictures, models, sounds, music, icon and texts were made for this game and are under the
[MIT licence](LICENSE), copyright (c) 2026 mtgmz14. The game was designed and written with Claude Code (Anthropic).

Kod, obrazy, modele, dźwięki, muzyka, ikona i teksty powstały dla tej gry i są na licencji MIT.

## Nothing here is a downloaded picture, model or recording

- **Land, water, buildings, people, animals, clouds and effects** are built by the program from formulas
  (`crates/game/src/gfx`).
- **Icons and coats of arms** are drawn by the program (`crates/game/src/ui`), the application icon by
  `crates/game/src/emblem.rs`; the files in `assets/icon` were exported from it.
- **Sounds and music** are synthesised while the game runs (`crates/game/src/sound`).

## The one outside asset

| What | Author | Source | Licence |
|---|---|---|---|
| Typeface Aileron 0.102 (Light, Regular, SemiBold, Italic) in `crates/game/assets/fonts` | Sora Sagano, dotcolon | https://dotcolon.net/fonts/aileron | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), "No Rights Reserved" |

## Libraries

The program uses free libraries for Rust, among them wgpu, winit, softbuffer, cpal, glam, serde, postcard and lz4_flex.
Every one of them, with its version and the full text of its licence, is listed in
[THIRD-PARTY.txt](THIRD-PARTY.txt), which also comes with every package of the game.

Installers for Windows are made with [Inno Setup](https://jrsoftware.org/isinfo.php) by Jordan Russell.
