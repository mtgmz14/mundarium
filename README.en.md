<img src="assets/icon/mundarium-256.png" width="96" align="right" alt="">

# Mundarium

**A living diorama of a world on your desk.** Mundarium is a god simulator: four peoples found settlements, trade,
quarrel, invent and fall on their own, while you watch, or reach in at any moment to create or destroy something.
It is made for a second screen: the observer camera finds what is worth watching by itself.

[Wersja polska](README.md) · [Download](https://github.com/mtgmz14/mundarium/releases) · [Changelog](CHANGELOG.md) · [Credits](CREDITS.md)

![Hartenwick, a capital of the Halmar in the age of gunpowder, with its wall and gates](docs/pictures/town.jpg)

| | |
|---|---|
| ![The world in its cabinet](docs/pictures/world.jpg) The world in its cabinet | ![Map of realms](docs/pictures/realms.jpg) Map of realms |
| ![Winter in a town by a river](docs/pictures/winter.jpg) Winter, and ships on the river | ![Night in the capital](docs/pictures/night.jpg) Night in the capital |
| ![A town of the Skarn](docs/pictures/skarn.jpg) A mining town of the Skarn | ![A town of the Yrven](docs/pictures/yrven.jpg) A forest town of the Yrven |
| ![Trains at a station](docs/pictures/train.jpg) Trains in a town of the Tazgar | ![An airship above whales](docs/pictures/airship.jpg) An airship above whales |
| ![Atomic blast](docs/pictures/atom.jpg) An atomic bomb | ![Observer](docs/pictures/observer.jpg) The observer has found a battle on a bridge at night |
| ![Charts](docs/pictures/charts.jpg) The card of a town, and charts | |

All pictures are screenshots of the running game, here with the Polish interface, on a computer without a graphics card.

## What lives here

- **A world** with rivers, climate, seasons, ores, forests, herds and hunters, grown from a seed and a few settings. It begins
  with the first camp fires, or after 50 or 100 years of history.
- **People**, each with a name, age, traits, family, trade and needs. Settlements grow into towns, towns form states, and
  states trade, make peace, invade each other, revolt and fall. Five epochs, from hearths to industry.
- **Four peoples** that really live differently: farming Halmar, roaming Tazgar, forest Yrven and mining Skarn.
- **28 inventions**, from farming to airships. Every one changes something, and the card of a state says what. Trains carry goods
  and passengers on rails the state has laid itself, lamps light up the streets, and an airship crosses the mountains until
  lightning strikes it.
- **33 powers** in six groups: land, life, favours, curses, elements and weapons. They act on the world and on each
  other: fire spreads, rain puts it out and breaks droughts, floods ruin fields, and poisoned land drives people away.
- **Great works** that take a people years to raise: a cathedral, a colossal steed, a tree full of houses, a stone guardian.
- **A chronicle** in which every line comes from the simulation. A click takes the camera there.

## Download and installation

Ready files are on the [Releases](https://github.com/mtgmz14/mundarium/releases) page.

| System | File |
|---|---|
| Windows 10/11 | `mundarium-…-windows-x64-setup.exe` (installer with shortcuts and an uninstaller) |
| Windows 10/11 without installation | `mundarium-…-windows-x64-portable.zip` |
| Debian, Ubuntu, Mint | `mundarium-…-linux-x64.deb` |
| other Linux | `mundarium-…-linux-x64.tar.gz` |
| macOS 11 or newer | `mundarium-…-macos-universal.zip` |

### The Windows SmartScreen warning

The installer is not signed with a paid certificate, so Windows shows a blue window, "Windows protected your PC", at the
first start. Click **More info** and then **Run anyway**. Before that you can check that the file is the one from this
page. In PowerShell:

```powershell
Get-FileHash .\mundarium-*-setup.exe -Algorithm SHA256
```

The result has to be the same as in `SHA256SUMS.txt` next to the release. The installer needs no administrator rights.

### macOS

The program is not signed with an Apple certificate either. After the first try to start it, open *System Settings →
Privacy & Security* and choose *Open Anyway*.

### Where the saves are

Windows: `%APPDATA%\Mundarium`, Linux: `~/.local/share/mundarium`, macOS: `~/Library/Application Support/Mundarium`.
With a file called `portable.txt` next to the program everything goes to the folder `data` beside it. Uninstalling never
removes your worlds without asking.

## Controls

| | |
|---|---|
| move | right mouse button or `W` `A` `S` `D` |
| zoom, turn | wheel, `Q` and `E` |
| select a person, town, animal, train or airship | left button |
| powers | the bar below, then the left button in the world; `[` and `]` change the size |
| pause, speed | `Space`, `1`–`4` |
| observer | `O` |
| chronicle, realms, charts, layers | `C`, `B`, `G`, `L` |
| borderless full screen, small window | `F11`, `F10` |
| quick save, screenshot, hide the interface | `F5`, `F12`, `H` |

Every key can be changed in the settings.

## Second screen

- **The observer** (`O`) leads the camera from a battle to a fire to a new settlement and says what you see. It also
  starts by itself after a while without input.
- **The small window** (`F10`) has no frame and stays above the others.
- The settings let you choose the **monitor**, the kind of window and the language.
- While you work in another window the game slows down to 24 pictures a second and uses about a third of what it uses in
  the foreground. The measurements are in [docs/PERFORMANCE.md](docs/PERFORMANCE.md) (in Polish).

## Requirements

A graphics card with DirectX 12, Vulkan or Metal, **or** none: the game has a second renderer of its own that uses only
the processor, and chooses it when there is no card. A 64-bit processor with SSE4.2 (practically every one since 2009) or
Apple Silicon. Memory: about 500 MB, and up to 1 GB in a large world without a graphics card. No internet is needed; the game sends nothing anywhere.

### What it was tried on

After it is published, every release is downloaded from this page and tried on clean machines: checksums, installation, a new
world, powers, saving, loading, a crash on purpose and removal.

| System | State |
|---|---|
| Windows Server 2025 and 2022 (the family of Windows 11 and 10) | tried, installer and portable version |
| Ubuntu 22.04 and 24.04 | tried, package and archive |
| Debian 13 | the game was made on it |
| macOS 15 on Intel and on Apple Silicon | tried |
| ordinary Windows 10 and 11, older macOS, other Linuxes | **untested** |
| a real graphics card | **untested**: DirectX 12 and Vulkan were tried with software drivers, Metal with a virtual card |

Should the picture from your card be wrong, choose *Processor* under *Settings → Picture → Drawn by*.

## Known flaws

- Progress ends with the age of steam. Borders, wars and people go on changing, but nothing new appears.
- Rivers seen from afar have long straight stretches.
- Without a graphics card the picture loses sharpness in motion, and in 4K it runs at 15–58 frames a second, depending on the world and the place. In 1080p it is smooth.
- Short pieces of wall sometimes remain on rocks, and some bridges end at a wall without a gate.
- In the smallest window (480×300) the interface covers more than half of the picture. The observer or `H` helps.

A fuller list (in Polish) is in [docs/PROGRESS.md](docs/PROGRESS.md).

## Building from source

You need [Rust](https://rustup.rs) 1.100 or newer, and on Linux the packages `libasound2-dev` and `pkg-config`.

```sh
git clone https://github.com/mtgmz14/mundarium
cd mundarium
cargo run --release -p mundarium      # the game
cargo test --workspace --profile fast # the tests
```

Without the sound library: `cargo run --release -p mundarium --no-default-features`.

| Folder | What it holds |
|---|---|
| `crates/sim` | the simulation: fixed step, seed, fully deterministic, no graphics |
| `crates/game` | the game: two renderers, interface, sound, saves |
| `crates/lab` | many worlds without graphics, with reports |
| `packaging` | installers and the scripts that try them |
| `docs` | [decisions](docs/DECISIONS.md), [plan](docs/PLAN.md), [progress](docs/PROGRESS.md), [performance](docs/PERFORMANCE.md), [balance in 24 worlds](docs/BALANCE.md) and [rounds of criticism](docs/CRITIQUE.md) (in Polish) |

## Licence

[MIT](LICENSE). The typeface Aileron (Sora Sagano) is CC0; the libraries are listed in
[THIRD-PARTY.txt](THIRD-PARTY.txt).
