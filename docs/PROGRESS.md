# Postęp

## Teraz
Etap 6 zaczęty wcześniej, niż przewidywał plan: tylko maszyny GitHub Actions mają Windows i macOS, więc wydanie beta służy do
sprawdzenia paczek na prawdziwych systemach. Równolegle trwa etap 5: seria 20+ światów, godzinny test, rundy krytyki.

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Etap 2 i 3: generator świata, natura z ekosystemem, cztery ludy, osady, państwa, wojny, pięć epok, 32 moce i ich
  wzajemne oddziaływania. Determinizm, zapis z wersją i sumą kontrolną, testy.
- Etap 4: dwa sposoby rysowania (karta i sam procesor) z tym samym obrazem, ekran tytułowy, nowy świat z podglądem, zapisy z
  miniaturami, ustawienia, kronika, karty, wykresy, nakładki, obserwator, tryby okna na dwóch monitorach, tryb oszczędny,
  dźwięk i muzyka.
- Wydajność: 58,5–59,8 klatki na sekundę w 1080p przy 5,5 tys. mieszkańców na maszynie bez karty graficznej; w tle zużycie
  procesora spada o 64 %.

## Do zrobienia
- Końcowa seria 20+ światów przez setki lat i raport z balansu.
- Godzinny test prawdziwej gry z pomiarem pamięci i klatek.
- Co najmniej pięć rund krytyki przez osobnego subagenta.
- Interfejs w 4K i angielska kronika obejrzane na zrzutach.
- Sprawdzenie instalatora pobranego z Releases, potem 1.0.0.

## Znane problemy
- Mosty złożone z dwóch części stykają się pod kątem.
- Przy najniższej ostrości (45 % na słabym procesorze) krawędzie z bliska są miękkie.
- W mieście płytki strumień zaczyna się ciemną smugą.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
