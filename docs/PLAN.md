# Plan

Stan: `[ ]` do zrobienia, `[x]` działa i sprawdzone, `[-]` wycięte (powód w DECISIONS.md).

## Etap 1. Prototyp i stack
- [x] Rozpoznanie maszyny
- [x] Prototyp: duża mapa + tysiące jednostek, pomiary
- [x] Wybór stacku, nazwy, stylu

## Etap 2. Wycinek gry w docelowej jakości
- [x] Generator świata: kontynenty, erozja, rzeki, klimat, biomy, surowce
- [x] Rysowanie terenu, wody, drzew, światła, cieni, dnia i nocy
- [x] Jedna cywilizacja: ludzie, domy, pola, drogi
- [ ] Trzy moce: kształtowanie terenu, deszcz, meteoryt
- [ ] Zrzuty obejrzane i ocenione

## Etap 3. Symulacja i moce
Świat
- [ ] Ustawienia mapy: seed, rozmiar, typ, klimat, surowce
- [ ] Pory roku, pogoda, wahania klimatu
- [ ] Rośliny: wzrost, rozsiewanie, wycinka, pożary
- [ ] Zwierzęta: roślinożercy, drapieżniki, rozmnażanie, polowania

Cywilizacje
- [ ] Cztery ludy o różnym zachowaniu (Halmar, Tazgar, Yrven, Skarn)
- [ ] Mieszkańcy: potrzeby, wiek, cechy, rodziny, zawody
- [ ] Osady: planowanie, budowa, magazyny, pola, warsztaty, mury
- [ ] Drogi wydeptywane i brukowane, handel karawanami, łodzie
- [ ] Wiedza i pięć epok, możliwy regres
- [ ] Państwa: władcy, relacje z pamięcią krzywd, sojusze, wojny, pokój
- [ ] Armie, bitwy, oblężenia, podboje, najazdy
- [ ] Bunty, secesje, upadki, ruiny, migracje

Moce
- [ ] Ziemia: podnoszenie, obniżanie, wygładzanie, źródło rzeki
- [ ] Życie: cztery ludy, las, stada, drapieżniki
- [ ] Łaski: zdrowie, urodzaj, natchnienie, pojednanie, oczyszczenie
- [ ] Klątwy: niezgoda, jałowość, zaraza
- [ ] Żywioły: deszcz, burza, piorun, ogień, powódź, tornado, trzęsienie ziemi, wulkan, meteoryt
- [ ] Broń: bomba, bomba atomowa, lanca słoneczna, czarna mgła
- [ ] Wzajemne oddziaływania (ogień–deszcz, lawa–woda, powódź–pola, skażenie–migracje, meteoryt w morzu–tsunami)

## Etap 4. Drugi ekran, UI, dźwięk, zapisy
- [ ] Tryb obserwatora z reżyserem kamery
- [ ] Kronika z przeskokiem do miejsca
- [ ] Okno, pełny ekran bez ramki, małe okno zawsze na wierzchu, wybór monitora
- [ ] Tryb oszczędny, gdy okno nie jest aktywne
- [ ] Menu, nowy świat z podglądem, ustawienia (grafika, dźwięk, sterowanie), samouczek
- [ ] Karty mieszkańca, osady i państwa, wykresy, nakładki mapy
- [ ] Polski i angielski, skalowanie 1080p–4K
- [ ] Muzyka generatywna, otoczenie, efekty mocy
- [ ] Zapisy: wiele miejsc, autozapis, miniatury, wersjonowany format

## Etap 5. Balans, wydajność, dopracowanie
- [ ] 20+ seedów przez setki lat bez grafiki, raport
- [ ] 60 FPS w 1080p przy 5000+ mieszkańców, pomiar trybu oszczędnego
  - domy i większe postacie jako zapamiętane obrazy (malowane w tle dla bieżącego kąta i światła, jak drzewa)
  - zmarszczki wody co drugi piksel, wyższy próg szczegółów dla ludzi, mniej wybudzeń puli wątków
  - pomiar na profilu `release`; skala renderowania zmieniana tylko w ostateczności
- [ ] Godzinny test z pomiarem pamięci i FPS
- [ ] Minimum 5 rund krytyki przez osobnego subagenta

## Etap 6. Wydanie
- [ ] Ikona, README ze zrzutami, LICENSE, CREDITS, CHANGELOG
- [ ] GitHub Actions: testy i budowanie wydań
- [ ] Windows: instalator + ZIP; Linux; macOS
- [ ] Instalator z Releases: instalacja, uruchomienie, zapis, wczytanie, odinstalowanie
- [ ] Sumy SHA-256, opis SmartScreen
- [ ] 1.0.0

## Definicja ukończenia
- [ ] Wszystkie funkcje z planu działają albo są jawnie wycięte
- [ ] Testy przechodzą, build z czystego klona się udaje
- [ ] Cele wydajności zmierzone i spełnione, godzinny test bez awarii i wycieku
- [ ] Minimum 5 rund krytyki, ostatnia bez poważnych problemów
- [ ] Instalator z GitHub Releases zainstalowany i sprawdzony
- [ ] README, licencje i zrzuty aktualne
