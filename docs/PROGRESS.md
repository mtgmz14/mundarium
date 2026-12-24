# Postęp

## Teraz
Etap 3: balans na nowym terenie (seria 20+ seedów), potem reszta etapu 4 (tryby okna, samouczek, oszczędzanie, 4K) i wydajność.

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Symulacja (`crates/sim`): generator świata, natura, cztery ludy, osady, państwa, wojny, 32 moce, kataklizmy, migawki, zapis z wersją i sumą kontrolną. 19 testów, w tym determinizm i zgodność świata wczytanego z zapisu.
- Narzędzie `mundarium-lab`: mapy, przebiegi bez grafiki, serie wielu seedów.
- Renderer GPU (wgpu) i renderer CPU z tym samym obrazem.
- Gra w oknie: ekran tytułowy, nowy świat z podglądem mapy, zapisy z miniaturami, ustawienia, kronika, karty mieszkańca/osady/państwa, wykresy, obserwator, małe okno, moce, nakładki.
- Dźwięk: odgłosy, otoczenie wokół kamery, muzyka komponowana na bieżąco, sygnały wielkich wydarzeń.

## Znane problemy
- Balans po pierwszej serii (20 seedów, 400 lat, stary teren): żaden świat nie wymarł, końcowa populacja 658–3858, wojen 1–102, upadłych państw 0–30. Tazgar są o wiele za silni (pasterz daje 48,9 porcji rocznie, rolnik Halmar 19,8), Skarn prawie wszędzie wymierają, Yrven są słabi, sojusze nie powstają, późne epoki przychodzą za wcześnie, świat-archipelag jest zbyt spokojny.
- Państwa dzielą się za często („rozpada się na 2/3 części” co rok lub dwa).
- Noworodek ma opis „Spaceruje, bez zajęcia”; karta państwa podaje podejrzanie długi czas panowania; opis technologii nachodzi na pasek.
- Wygląd: pas miedzy wchodzi do rzeki, żółte plamy trawy na skale, morze z daleka jest nudne, ludzie ze średniej odległości wyglądają jak ciemne szpilki.
- Miasta Yrven i Skarn nie były jeszcze oglądane w prawdziwym świecie.

## Jeszcze nie sprawdzone w oknie
Moce z paska, nakładki, małe okno, pełny ekran, wybór monitora, zmiana klawiszy, wczytywanie przez menu, 4K, dłuższa praca obserwatora.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna.
- `.tools/sysroot` zawiera nagłówki ALSA i Xvfb rozpakowane bez roota; `. .tools/env.sh` ustawia budowanie z ALSA.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
