# Postęp

## Teraz
Etap 6, przygotowanie wydania 1.0.0. Runda 12 znalazła jeden poważny błąd (porzucony świat ginął bez zapisu). Jest naprawiony, a ten sam
krytyk to potwierdził (`CRITIQUE.md`, D179).

**Koniec ulepszeń.** Zostały końcowe pomiary programu zbudowanego jak do wydania (klatki, tryb oszczędny, godzina z pomiarem pamięci),
zdjęcia w README, budowanie z czystego klona, wydanie i sprawdzenie jego instalatora.

Ostatnie wyniki: serie na zasadach końcowych (`BALANCE.md`). Po 400 latach udziały ludów to 29/21/28/21 %, po 1000 latach
28/25/27/20 %, żaden lud nie wymarł, najdłuższa cisza to 5 i 6 lat. Pięć godzin bety 7 na Windowsie bez błędu, 59,9 kl./s, pamięć przez ostatnie cztery godziny stoi na 463–465 MB. Przeloty nad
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
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`), pomiar FPS i trybu oszczędnego
  programem zbudowanym profilem `release`.
- Świeże zrzuty README, także pociąg i sterowiec, budowanie z czystego klona, przegląd historii pod kątem prywatnych danych,
  wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Rzeki widziane z daleka mają długie proste odcinki i przypominają kanały.
- Rozwój kończy się na epoce pary. Od około roku 250 zmieniają się granice i ludzie, ale nie pojawia się nic nowego.
- Na zatłoczonym archipelagu jeden lud potrafi zostać z garstką ludzi: w świecie 207 po tysiącu lat żyje 36 Skarnów.
- Na skałach zostają krótkie kawałki muru, a pojedyncze mosty dochodzą do muru bez bramy.
- W oknie 480×300 interfejs zasłania ponad połowę obrazu. Tryb obserwatora w tym oknie jest czysty.
- Ucięty plik zapisu wygląda na liście normalnie, a po wczytaniu gra wraca do tytułu bez komunikatu. „Kontynuuj” otwiera wtedy inny
  świat, choć obok leżą starsze, zdrowe autozapisy.
- Ogień prawie nie szkodzi miastom z cegły i kamienia.
- Obserwator przy „Spotykają się po raz pierwszy” i „Trwa bitwa” pokazuje czasem tylko jedną stronę, a podpis bywa szybszy od kamery.
- Brama potrafi stanąć nad stromym brzegiem albo na cyplu, a trzy bramy blisko siebie.
- Na polach trafiają się łaty o prostych bokach, a cienie chmur na morzu mają schodkowe brzegi. Po skoku kamery przez około sekundę widać
  kwadrat ostrzejszej ziemi.
- „Fala tsunami” zdarza się na małym jeziorze, a sterowce potrafią się przenikać.
- Na małej mapie z ośmiu wybranych plemion pojawia się czasem 6 albo 7, bez informacji. Kreator nie ma przycisku ustawień domyślnych.
- Skały z bliska są rozmyte.
- Bez karty graficznej w światach z ponad 11 tysiącami mieszkańców widok z daleka ma 33–42 kl./s.
- Bez karty graficznej w oknie 4K jest 15–48 kl./s zależnie od miejsca, w 1080p około 56–60.
- Bez karty grunt tuż przed kamerą jest miękki, a krawędzie dachów w 4K mają ząbki.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
