# Postęp

## Teraz
Etap 5. Runda krytyki 5 (beta 5, ponad trzy godziny gry) nie znalazła poważnych problemów. Jej uwagi są naprawione w `main`
(D126–D144: mury, mosty, drogi, woda, bitwy, koleje, skutki wszystkich wynalazków), ale sama runda nie jest jeszcze opisana w
`CRITIQUE.md`. Od zmian po becie 5 nikt z zewnątrz nie oceniał gry.

Niedokończone, na gałęzi `bal-air`, nie w `main`: trzy ostatnie wynalazki, czyli telegraf (słupy i druty wzdłuż torów), elektryczność
(latarnie na ulicach) i sterowce (budowa, loty, naloty, pożary, karta, śledzenie, dźwięk). Format zapisu rośnie tam do 4.
Sprawdzone: pięć testów `crates/sim/tests/air.rs` przechodzi, zrzuty w dzień i w nocy obejrzane, karta i śledzenie działają w
grze. Niesprawdzone: pełny zestaw testów, obraz na karcie graficznej, pożar i nalot na zrzutach, dźwięk silników, ujęcia
obserwatora, wydajność. Seria 400 lat z tej gałęzi: [zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51987756158); ma pokazać, kiedy te wynalazki
pojawiają się w zwykłych światach i czy balans się trzyma.

Ostatnie wyniki: testy `3f0c45a` przeszły na wszystkich systemach ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51983519915)). Seria 400 lat z
kolejami ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51983544570)): udziały ludów 28/21/28/23 %, żaden nie zanikł, najdłuższa cisza 4 lata. Pięć godzin
bety 5 na Windowsie bez błędu, 60,0 kl./s (`PERFORMANCE.md`).

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Etap 2 i 3: generator świata, natura z ekosystemem, cztery ludy, osady, państwa, wojny, pięć epok, 33 moce i ich
  wzajemne oddziaływania. Determinizm, zapis z wersją i sumą kontrolną, testy.
- Etap 4: dwa sposoby rysowania (karta i sam procesor) z tym samym obrazem, ekran tytułowy, nowy świat z podglądem, zapisy z
  miniaturami, ustawienia, kronika, karty, wykresy, nakładki, obserwator, tryby okna na dwóch monitorach, tryb oszczędny,
  dźwięk i muzyka.
- Wydajność: 57–60 klatek na sekundę w 1080p przy 5,5 tys. mieszkańców na maszynie bez karty graficznej, w pełnej ostrości
  dzięki tkaniu; w tle zużycie procesora spada o 64 %.
- Beta 1 na prawdziwych systemach: instalator i wersja przenośna na Windows 2022 i 2025, Linux i macOS. Wykryła awarię przy
  przejściu do mniejszego świata (naprawiona, z testem) i błędne modele na wirtualnych Macach (naprawione w becie 2).
- Pierwsza seria 24 światów po 400 lat: żaden nie wymarł i żaden nie zastygł, za słabi byli tylko Skarnowie.
- Beta 3: godzina na Windowsie bez błędu przy 59,9 kl./s. Gra przeżywa ponowne uruchomienie sterownika karty, sprawdzone na
  Windowsie (DX12) i macOS (Metal).

## Do zrobienia
- Dokończyć i sprawdzić gałąź `bal-air` (albo ją jawnie wyciąć), D145, wpis w CHANGELOG, dane testowe formatu 3 i 4, pełny zestaw testów.
- Opisać rundę 5 w `CRITIQUE.md` i zlecić kolejną rundę osobnemu subagentowi na nowej wersji.
- Końcowe serie 400 i 1000 lat po zamrożeniu symulacji i nowy `BALANCE.md`.
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`), pomiar FPS i trybu oszczędnego.
- Świeże zrzuty i tekst README, budowanie z czystego klona, przegląd historii pod kątem prywatnych danych, wydanie 1.0.0 i
  sprawdzenie jego instalatora.

## Znane problemy
- Bez karty graficznej w oknie 4K jest 34–48 kl./s, w 1080p około 58–60.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
