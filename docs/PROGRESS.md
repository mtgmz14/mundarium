# Postęp

## Teraz
Etap 6, przygotowanie wydania. Ostatnie wydanie to 0.9.0-beta.7. Runda 11 znalazła jeden poważny błąd (zamknięcie gry przy otwieraniu
innego świata z włączoną nakładką). Jest naprawiony, tak jak większość pozostałych uwag (`CRITIQUE.md`, D178).

**Koniec ulepszeń.** Zostało: runda 12, po której naprawiam tylko poważne błędy, obie serie światów na tych zasadach, końcowe pomiary
programu zbudowanego jak do wydania (klatki, tryb oszczędny, godzina z pomiarem pamięci), README, budowanie z czystego klona i 1.0.0.

Ostatnie wyniki: seria 400 lat na zasadach po rundzie 9
([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/53156221314)): udziały ludów 31/21/28/21 %, w jednym z 24 światów
wymarli Skarnowie (w serii 1000 lat wracają), najdłuższa cisza 5 lat. Pięć godzin bety 7 na Windowsie bez błędu, 59,9 kl./s, pamięć przez ostatnie cztery godziny stoi na 463–465 MB. Przeloty nad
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
- Runda 12. Naprawiane są tylko poważne błędy, reszta trafia do znanych problemów.
- Końcowe serie 400 i 1000 lat po zamrożeniu symulacji i nowy `BALANCE.md` (`bal/doc.py` umie już wiersz o wynalazkach).
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`), pomiar FPS i trybu oszczędnego
  programem zbudowanym profilem `release`.
- Świeże zrzuty README, także pociąg i sterowiec, budowanie z czystego klona, przegląd historii pod kątem prywatnych danych,
  wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Rzeki widziane z daleka mają długie proste odcinki i przypominają kanały.
- Rozwój kończy się na epoce pary. Od około roku 250 zmieniają się granice i ludzie, ale nie pojawia się nic nowego.
- W jednym z 24 światów serii 1000 lat (ziarno 207, archipelag) na końcu nie było Skarnów. Przyczyna nie jest zbadana.
- Na skałach zostają krótkie kawałki muru, a pojedyncze mosty dochodzą do muru bez bramy.
- W oknie 480×300 interfejs zasłania ponad połowę obrazu. Tryb obserwatora w tym oknie jest czysty.
- Skały z bliska są rozmyte.
- Bez karty graficznej w światach z ponad 11 tysiącami mieszkańców widok z daleka ma 33–42 kl./s.
- Bez karty graficznej w oknie 4K jest 25–48 kl./s, w 1080p około 56–60.
- Bez karty grunt tuż przed kamerą jest miękki, a krawędzie dachów w 4K mają ząbki.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
