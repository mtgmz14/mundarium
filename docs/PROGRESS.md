# Postęp

## Teraz
Etap 6, przygotowanie wydania. Ostatnie wydanie to 0.9.0-beta.6. Runda krytyki 6 znalazła trzy poważne problemy: pociągi w murach,
mosty bez brzegów i mury na stokach. Są naprawione razem z resztą uwag (`CRITIQUE.md`, D150–D159) i czekają na ocenę nowego
krytyka w rundzie 7.

Runda 7 jest przygotowana (światy, gra, opis zadania), ale przerwana zaraz po starcie: trzeba ją zacząć od nowa. Obie serie światów
z obecnej wersji liczą się w chmurze (workflow `balance` na `main`) i czekają na wpisanie do `BALANCE.md`.

Zostało: runda 7 i poprawki po niej, wydanie 0.9.0-beta.7 z długim testem na Windows, końcowe pomiary programu zbudowanego jak do
wydania (klatki, tryb oszczędny, godzina z pomiarem pamięci), zdjęcia pociągu i sterowca w README, budowanie z czystego klona i
1.0.0.

Ostatnie wyniki: seria 400 lat z nowymi wynalazkami i nowymi cenami
([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51990348029)): udziały ludów 28/19/29/24 %, żaden nie spada poniżej 5 %, najdłuższa cisza 4
lata, sterowiec lata w 11 z 24 światów, średnio od roku 360. Pięć godzin bety 5 na Windowsie bez błędu, 60,0 kl./s. Przeloty nad
dużą mapą 58,9 kl./s zamiast 56, obserwator nad światem z 10 tysiącami mieszkańców 55,6 zamiast 49 (`PERFORMANCE.md`).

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
- Runda krytyki 7 i poprawki po niej, opis w `CRITIQUE.md`.
- Końcowe serie 400 i 1000 lat po zamrożeniu symulacji i nowy `BALANCE.md` (`bal/doc.py` umie już wiersz o wynalazkach).
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`), pomiar FPS i trybu oszczędnego
  programem zbudowanym profilem `release`.
- Świeże zrzuty README, także pociąg i sterowiec, budowanie z czystego klona, przegląd historii pod kątem prywatnych danych,
  wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Bez karty graficznej w światach z ponad 11 tysiącami mieszkańców widok z daleka ma 33–42 kl./s.
- Bez karty graficznej w oknie 4K jest 25–48 kl./s, w 1080p około 56–60.
- Bez karty grunt tuż przed kamerą jest miękki, a krawędzie dachów w 4K mają ząbki.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
