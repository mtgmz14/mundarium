# Postęp

## Teraz
Etap 2: efekty, pogoda i chmury wspólne dla obu rendererów. Zaraz potem okno gry: wątek symulacji, kamera, interfejs.

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Symulacja (`crates/sim`): generator świata, natura, cztery ludy, osady, państwa, wojny, 32 moce, kataklizmy, migawki, zapis z wersją i sumą kontrolną. 18 testów, w tym determinizm i zgodność świata wczytanego z zapisu.
- Narzędzie `mundarium-lab`: mapy, przebiegi bez grafiki, seria 20 seedów po 400 lat (wyniki niżej).
- Renderer GPU (wgpu): teren, woda, cienie, HDR, poświata. Sprawdzany tu na llvmpipe.
- Renderer CPU: ten sam obraz bez karty graficznej, 8–16 ms na klatkę 1080p (docs/PERFORMANCE.md).

## Znane problemy
- Balans po pierwszej serii (20 seedów, 400 lat): żaden świat nie wymarł, końcowa populacja 658–3858, wojen 1–102, upadłych państw 0–30. Tazgar są o wiele za silni (pasterz daje 48,9 porcji rocznie, rolnik Halmar 19,8), Skarn prawie wszędzie wymierają, Yrven są słabi, sojusze nie powstają, późne epoki przychodzą za wcześnie, świat-archipelag jest zbyt spokojny.
- Wygląd: pas miedzy wchodzi do rzeki, cienie koron w rendererze CPU są zbyt twarde, góry to pojedyncze strome stożki na płaskiej równinie.
- Miasta Yrven i Skarn nie były jeszcze oglądane w prawdziwym świecie.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna.
- `.tools/sysroot` zawiera nagłówki ALSA i Xvfb rozpakowane bez roota.
