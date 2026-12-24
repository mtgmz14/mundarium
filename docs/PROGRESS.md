# Postęp

## Teraz
Etap 5: rundy krytyki, seria światów i godzinny test. Etap 6 idzie równolegle, bo tylko maszyny GitHub Actions mają Windows i
macOS: wydania beta sprawdzają paczki na prawdziwych systemach.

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
- Godzinny test prawdziwej gry (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`).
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
