# Postęp

## Teraz
Etap 5, runda krytyki 1 z co najmniej 5. Praca przerwana 24 grudnia 2026 w połowie zmiany sposobu rysowania na procesorze.
Gałąź `tkanie` zawiera tę zmianę: buduje się i przechodzi `tools/check.sh`, ale nie jest gotowa na `main`.

Tkanie (`gfx/soft/loom.rs`): zamiast obrazu o ułamkowej ostrości rysowany jest co drugi punkt, a pełny obraz składa się z
kolejnych klatek. Ludzie, zwierzęta i statki idą na wierzch punkt po punkcie. Zmierzone w 1080p przy 5,5 tys. mieszkańców:
gęste miasto 58,5–59,4 kl./s (12,7–13,1 ms na klatkę), zbliżenie na tłum tylko 49–52 kl./s (około 18 ms), czyli poniżej celu.

Od czego zacząć:
1. Zbliżenia: `things.rs::place` liczy każdą pozę dwa razy, a barwy ludzi co klatkę; można je pamiętać tak jak barwy domów
   (`Tints`). Do tego prostszy model człowieka dla średnich odległości.
2. Dobór gęstości tkania (1–4) w `app.rs::adapt` z histerezą. Gęstości 3 i 4 nie były jeszcze ani razu uruchomione.
3. W pauzie rysowanie ustaje, zanim obraz się dotka: trzeba dorysować jeszcze `Canvas::whole()` klatek.
4. Smugi deszczu, śniegu i iskier są kropkowane.
5. Testy krosna: obraz w spoczynku dochodzi do pełnego, wersje SSE i zwykła dają to samo. Pomiar z kamerą w ruchu i w 4K.
6. Potem reszta rundy 1: grzbiet zasłaniający temat ujęcia, ciemne bitwy nocą, schodkowe brzegi lodu z daleka, woda przy
   urwiskach i w kraterach, drobne uwagi. Uzupełnić kolumnę „Co zrobiłem” w `CRITIQUE.md` i decyzje od D37.

Wyniki do przeniesienia do `PERFORMANCE.md` i `BALANCE.md`:
- Godzina na Windowsie, 0.9.0-beta.2 (zadanie 51573899566): 64,9 minuty pomiaru bez awarii, średnio 59,9 kl./s, 99 % klatek do
  17,4 ms, pamięć 304 MB na początku i 326 MB na końcu, najdłuższa klatka 386 ms (zapis i wczytanie). Powtórzyć z wersją końcową.
- 24 światy po 400 lat, commit 80f8740 (zadanie 51597298915): żaden nie wymarł, na końcu 3229–6623 mieszkańców i 7–15 państw,
  12–106 wojen, 1–12 upadków, najdłuższa cisza w kronice 3–16 lat. Udziały ludów jeszcze nieocenione.

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Etap 2 i 3: generator świata, natura z ekosystemem, cztery ludy, osady, państwa, wojny, pięć epok, 32 moce i ich
  wzajemne oddziaływania. Determinizm, zapis z wersją i sumą kontrolną, testy.
- Etap 4: dwa sposoby rysowania (karta i sam procesor) z tym samym obrazem, ekran tytułowy, nowy świat z podglądem, zapisy z
  miniaturami, ustawienia, kronika, karty, wykresy, nakładki, obserwator, tryby okna na dwóch monitorach, tryb oszczędny,
  dźwięk i muzyka.
- Wydajność: 58,5–59,8 klatki na sekundę w 1080p przy 5,5 tys. mieszkańców na maszynie bez karty graficznej; w tle zużycie
  procesora spada o 64 %.
- Beta 1 na prawdziwych systemach: instalator i wersja przenośna na Windows 2022 i 2025, Linux i macOS. Wykryła awarię przy
  przejściu do mniejszego świata (naprawiona, z testem) i błędne modele na wirtualnych Macach (naprawione w becie 2).
- Pierwsza seria 24 światów po 400 lat: żaden nie wymarł i żaden nie zastygł, za słabi byli tylko Skarnowie.

## Do zrobienia
- Końcowa seria światów po zamrożeniu symulacji i raport z balansu.
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`); beta 2 przeszła go na Windowsie.
- Co najmniej pięć rund krytyki przez osobnego subagenta.
- Świeże zrzuty do README, budowanie z czystego klona, wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Przy najniższej ostrości (45 % na słabym procesorze) krawędzie z bliska są miękkie.
- Dwie równoległe drogi przez rzekę dają dwa mosty obok siebie.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
