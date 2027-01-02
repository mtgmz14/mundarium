<img src="assets/icon/mundarium-256.png" width="96" align="right" alt="">

# Mundarium

**Żywa makieta świata na Twoim biurku.** Mundarium to symulator boga: cztery ludy same zakładają osady, handlują,
kłócą się, wynajdują i upadają, a Ty patrzysz albo w dowolnej chwili sięgasz do środka i coś tworzysz lub niszczysz.
Gra jest pomyślana na drugi ekran: kamera obserwatora sama znajduje to, co warto zobaczyć.

[English version](README.en.md) · [Pobierz](https://github.com/mtgmz14/mundarium/releases) · [Historia zmian](CHANGELOG.md) · [Autorstwo](CREDITS.md)

![Hartenwick, stolica Halmarów w epoce prochu, z murem i bramami](docs/pictures/town.jpg)

| | |
|---|---|
| ![Świat w gablocie](docs/pictures/world.jpg) Świat w gablocie | ![Mapa państw](docs/pictures/realms.jpg) Mapa państw |
| ![Zima w mieście nad rzeką](docs/pictures/winter.jpg) Zima i statki na rzece | ![Noc w stolicy](docs/pictures/night.jpg) Noc w stolicy |
| ![Miasto Skarnów](docs/pictures/skarn.jpg) Górnicze miasto Skarnów | ![Osada Yrvenów](docs/pictures/yrven.jpg) Leśna osada Yrvenów |
| ![Pociągi na stacji](docs/pictures/train.jpg) Pociągi w mieście Tazgarów | ![Sterowiec nad wielorybami](docs/pictures/airship.jpg) Sterowiec nad wielorybami |
| ![Wybuch atomowy](docs/pictures/atom.jpg) Bomba atomowa | ![Obserwator](docs/pictures/observer.jpg) Obserwator znalazł nocną bitwę na moście |
| ![Wykresy](docs/pictures/charts.jpg) Karta osady i wykresy | |

Wszystkie obrazy to zrzuty z działającej gry na komputerze bez karty graficznej.

## Co tu żyje

- **Świat** z rzekami, klimatem, porami roku, złożami, lasami, stadami i drapieżnikami. Każdy powstaje z ziarna i ustawień, a
  zaczyna się od pierwszych ognisk albo po 50 lub 100 latach historii.
- **Ludzie**, każdy z imieniem, wiekiem, cechami, rodziną, zawodem i potrzebami. Osady rosną w miasta, miasta tworzą
  państwa, a te handlują, zawierają pokój, najeżdżają się, buntują i upadają. Pięć epok, od ognisk po przemysł.
- **Cztery ludy**, które naprawdę żyją inaczej: rolni Halmarowie, koczowniczy Tazgarzy, leśni Yrvenowie i górniczy Skarnowie.
- **28 wynalazków**, od uprawy ziemi po sterowce. Każdy coś zmienia, a karta państwa mówi co. Pociągi wożą towary i pasażerów po
  torach, które państwo samo ułożyło, latarnie rozjaśniają ulice, a sterowiec przelatuje nad górami, dopóki nie trafi go piorun.
- **33 moce** w sześciu grupach: ziemia, życie, łaski, klątwy, żywioły i broń. Działają na świat i na siebie nawzajem:
  ogień się rozchodzi, deszcz go gasi i łamie susze, powódź niszczy pola, a skażenie wygania ludzi.
- **Wielkie dzieła**, które lud wznosi latami: katedra, kolosalny rumak, drzewo pełne domów i kamienny strażnik.
- **Kronika**, w której każdy wpis wynika z symulacji. Kliknięcie przenosi kamerę na miejsce.

## Pobieranie i instalacja

Gotowe pliki są na stronie [Releases](https://github.com/mtgmz14/mundarium/releases).

| System | Plik |
|---|---|
| Windows 10/11 | `mundarium-…-windows-x64-setup.exe` (instalator ze skrótami i deinstalatorem) |
| Windows 10/11 bez instalacji | `mundarium-…-windows-x64-portable.zip` |
| Debian, Ubuntu, Mint | `mundarium-…-linux-x64.deb` |
| inny Linux | `mundarium-…-linux-x64.tar.gz` |
| macOS 11 lub nowszy | `mundarium-…-macos-universal.zip` |

### Ostrzeżenie Windows SmartScreen

Instalator nie jest podpisany płatnym certyfikatem, więc przy pierwszym uruchomieniu Windows pokaże niebieskie okno
„System Windows ochronił ten komputer”. Kliknij **Więcej informacji**, a potem **Uruchom mimo to**.
Zanim to zrobisz, możesz sprawdzić, czy plik jest tym z tej strony. W PowerShellu:

```powershell
Get-FileHash .\mundarium-*-setup.exe -Algorithm SHA256
```

Wynik ma być taki sam jak w pliku `SHA256SUMS.txt` obok wydania. Instalator działa bez uprawnień administratora.

### macOS

Program też nie jest podpisany certyfikatem Apple. Po próbie uruchomienia otwórz *Ustawienia systemowe → Prywatność
i ochrona* i wybierz *Otwórz mimo to*.

### Gdzie są zapisy

Windows: `%APPDATA%\Mundarium`, Linux: `~/.local/share/mundarium`, macOS: `~/Library/Application Support/Mundarium`.
Gdy obok programu leży plik `portable.txt`, wszystko trafia do folderu `data` obok niego. Odinstalowanie nie usuwa
światów bez pytania.

## Sterowanie

| | |
|---|---|
| przesuwanie | prawy przycisk myszy lub `W` `A` `S` `D` |
| przybliżanie, obrót | kółko, `Q` i `E` |
| wybór mieszkańca, osady, zwierzęcia, pociągu, sterowca | lewy przycisk |
| moce | dolny pasek, potem lewy przycisk na świecie; `[` i `]` zmieniają rozmiar |
| pauza, prędkość | `Spacja`, `1`–`4` |
| obserwator | `O` |
| kronika, państwa, wykresy, nakładki | `C`, `B`, `G`, `L` |
| pełny ekran bez ramki, małe okno | `F11`, `F10` |
| szybki zapis, zrzut ekranu, ukrycie interfejsu | `F5`, `F12`, `H` |

Wszystkie klawisze można zmienić w ustawieniach.

## Drugi ekran

- **Obserwator** (`O`) prowadzi kamerę od bitwy przez pożar do nowej osady i podpisuje, co widać. Włącza się też sam po
  chwili bezczynności.
- **Małe okno** (`F10`) nie ma ramki i zostaje nad innymi oknami.
- W ustawieniach wybierzesz **monitor**, tryb okna i język.
- Gdy pracujesz w innym oknie, gra zwalnia do 24 klatek na sekundę i zużywa około jednej trzeciej tego, co na pierwszym
  planie. Pomiary są w [docs/PERFORMANCE.md](docs/PERFORMANCE.md).

## Wymagania

Karta graficzna z DirectX 12, Vulkanem lub Metalem **albo** żadna: gra ma drugi, własny sposób rysowania samym
procesorem i wybiera go, gdy karty nie ma. Procesor 64-bitowy z SSE4.2 (praktycznie każdy od 2009 roku) lub Apple
Silicon. Pamięć: około 500 MB, a w dużym świecie bez karty graficznej do 1 GB. Internet nie jest potrzebny, gra niczego nie wysyła.

### Na czym sprawdzono

Każde wydanie jest po publikacji pobierane z tej strony i próbowane na czystych maszynach: sumy kontrolne, instalacja, nowy
świat, moce, zapis, wczytanie, awaria na żądanie i odinstalowanie.

| System | Stan |
|---|---|
| Windows Server 2025 i 2022 (ta sama rodzina co Windows 11 i 10) | sprawdzone, instalator i wersja przenośna |
| Ubuntu 22.04 i 24.04 | sprawdzone, pakiet i archiwum |
| Debian 13 | tu gra powstawała |
| macOS 15 na procesorze Intela i na Apple Silicon | sprawdzone |
| zwykły Windows 10 i 11, starsze macOS, inne Linuksy | **nieprzetestowane** |
| prawdziwa karta graficzna | **nieprzetestowana**: DirectX 12 i Vulkan sprawdzono na sterownikach programowych, a Metal na karcie wirtualnej |

Gdyby obraz z karty był zły, w *Ustawienia → Obraz → Obraz liczy* można wybrać *Procesor*.

## Znane wady

- Rozwój kończy się na epoce pary. Potem dalej zmieniają się granice, wojny i ludzie, ale nie pojawia się nic nowego.
- Rzeki widziane z daleka mają długie proste odcinki.
- Bez karty graficznej obraz traci ostrość w ruchu, a w 4K ma 15–58 klatek na sekundę, zależnie od świata i miejsca. W 1080p jest płynnie.
- Na skałach zostają czasem krótkie kawałki muru, a niektóre mosty dochodzą do muru bez bramy.
- W najmniejszym oknie (480×300) interfejs zasłania ponad połowę obrazu. Pomaga tryb obserwatora albo `H`.

Pełniejsza lista jest w [docs/PROGRESS.md](docs/PROGRESS.md).

## Budowanie ze źródeł

Potrzebny jest [Rust](https://rustup.rs) 1.100 lub nowszy, a na Linuksie pakiety `libasound2-dev` i `pkg-config`.

```sh
git clone https://github.com/mtgmz14/mundarium
cd mundarium
cargo run --release -p mundarium      # gra
cargo test --workspace --profile fast # testy
```

Bez biblioteki dźwięku: `cargo run --release -p mundarium --no-default-features`.

| Folder | Zawartość |
|---|---|
| `crates/sim` | symulacja: stały krok, ziarno, pełny determinizm, bez grafiki |
| `crates/game` | gra: dwa sposoby rysowania, interfejs, dźwięk, zapisy |
| `crates/lab` | symulacje wielu światów bez grafiki i raporty |
| `packaging` | instalatory i ich sprawdzanie |
| `docs` | [decyzje](docs/DECISIONS.md), [plan](docs/PLAN.md), [postęp](docs/PROGRESS.md), [wydajność](docs/PERFORMANCE.md), [balans na 24 światach](docs/BALANCE.md), [rundy krytyki](docs/CRITIQUE.md) |

```sh
cargo run --release -p mundarium-lab -- run --seed 7 --years 300 --every 25   # jeden świat w liczbach
cargo run --release -p mundarium-lab -- batch --from 1 --to 20 --years 400    # dwadzieścia światów
```

## Licencja

[MIT](LICENSE). Krój pisma Aileron (Sora Sagano) jest na licencji CC0, a biblioteki są wypisane w
[THIRD-PARTY.txt](THIRD-PARTY.txt).
