# Postęp

## Teraz
Etap 5. Rundy krytyki 1, 2, 3 i 4 z co najmniej 5 są zamknięte: każda uwaga ma w `CRITIQUE.md` opis poprawki. Poprawki z rundy 4 i
to, co znalazłem sam (D104–D126), są w wydaniu 0.9.0-beta.5, sprawdzonym po publikacji na dwóch Windowsach, dwóch Ubuntu i macOS.
Na nim trwa runda 5. Od tego wydania naprawione: jeziora, które wysychały po zapadnięciu się brzegu, i rzeki na groblach (D127).

Pięć godzin na Windowsie na becie 4 ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51865815390)): bez błędu, 60,0
kl./s w każdej godzinie, pamięć 455, 466, 460, 458 i 449 MB, najwyżej 525 MB. Dawniej rosła bez końca, bo zostawały obrazki dawno
niewidzianych rzeczy (D100).

Symulacja jest gotowa. Serie 24 światów po 400 i po 1000 lat pokazały, że Tazgarzy z czasem zanikają; poprawka jest w D125. Z
ostatnich serii powstaje `BALANCE.md`.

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
- Końcowa seria światów po zamrożeniu symulacji i raport z balansu.
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`); beta 2 i 3 przeszły go na Windowsie.
- Co najmniej pięć rund krytyki przez osobnego subagenta.
- Świeże zrzuty do README, budowanie z czystego klona, wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Bez karty graficznej w oknie 4K jest 34–48 kl./s, w 1080p około 58–60.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
