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
- [x] Trzy moce: kształtowanie terenu, deszcz, meteoryt
- [x] Zrzuty obejrzane i ocenione

## Etap 3. Symulacja i moce
Świat
- [x] Ustawienia mapy: seed, rozmiar, typ, klimat, surowce
- [x] Pory roku, pogoda, epoki klimatu, susze
- [x] Rośliny: wzrost, rozsiewanie, wycinka, pożary
- [x] Zwierzęta: roślinożercy, drapieżniki, rozmnażanie, polowania; na morzu wieloryby i delfiny (D149)

Cywilizacje
- [x] Cztery ludy o różnym zachowaniu (Halmar, Tazgar, Yrven, Skarn)
- [x] Mieszkańcy: potrzeby, wiek, cechy, rodziny, zawody
- [x] Osady: planowanie, budowa, magazyny, pola, warsztaty, mury
- [x] Drogi wydeptywane i brukowane, handel karawanami, łodzie
- [x] Wiedza i pięć epok, możliwy regres
- [x] Epoka pary i później: koleje z pociągami, telegraf, elektryczne latarnie, sterowce (D140, D145), skutek każdego wynalazku (D141)
- [x] Państwa: władcy, relacje z pamięcią krzywd, sojusze, wojny, pokój
- [x] Armie, bitwy, oblężenia, podboje, najazdy
- [x] Bunty, secesje, upadki, ruiny, migracje
- [x] Pamięć świata: rekordy, żałoba, zdobycze i wielkie dzieła, do których wraca kronika

Moce
- [x] Ziemia: podnoszenie, obniżanie, wygładzanie, źródło rzeki
- [x] Życie: cztery ludy, las, stada, drapieżniki
- [x] Łaski: zdrowie, urodzaj, natchnienie, pojednanie, oczyszczenie
- [x] Klątwy: niezgoda, jałowość, zaraza, susza
- [x] Żywioły: deszcz, burza, piorun, ogień, powódź, tornado, trzęsienie ziemi, wulkan, meteoryt
- [x] Broń: bomba, bomba atomowa, lanca słoneczna, czarna mgła
- [x] Wzajemne oddziaływania (ogień–deszcz, lawa–woda, powódź–pola, skażenie–migracje, meteoryt w morzu–tsunami)

## Etap 4. Drugi ekran, UI, dźwięk, zapisy
- [x] Tryb obserwatora z reżyserem kamery
- [x] Kronika z przeskokiem do miejsca
- [x] Okno, pełny ekran bez ramki, małe okno zawsze na wierzchu, wybór monitora
- [x] Tryb oszczędny, gdy okno nie jest aktywne
- [x] Menu, nowy świat z podglądem, ustawienia (grafika, dźwięk, sterowanie), samouczek
- [x] Karty mieszkańca, osady i państwa, wykresy, nakładki mapy
- [x] Polski i angielski, skalowanie 1080p–4K (25 ekranów obejrzanych po polsku w 1080p i po angielsku w 4K)
- [x] Muzyka generatywna, otoczenie, efekty mocy
- [x] Zapisy: wiele miejsc, autozapis, miniatury, wersjonowany format

## Etap 5. Balans, wydajność, dopracowanie
- [x] 20+ seedów przez setki lat bez grafiki, raport (24 światy po 400 i po 1000 lat, docs/BALANCE.md)
- [x] 60 FPS w 1080p przy 5000+ mieszkańców, pomiar trybu oszczędnego (docs/PERFORMANCE.md)
- [x] Godzinny test z pomiarem pamięci i FPS (65,9 minuty wersji 1.0.0, docs/PERFORMANCE.md)
- [x] Minimum 5 rund krytyki przez osobnego subagenta (było dwanaście, docs/CRITIQUE.md)

## Etap 6. Wydanie
- [x] Ikona, README ze zrzutami, LICENSE, CREDITS, CHANGELOG
- [x] GitHub Actions: testy na czterech systemach, budowanie i sprawdzanie wydań
- [x] Windows: instalator + ZIP; Linux; macOS
- [x] Instalator z Releases: instalacja, uruchomienie, zapis, wczytanie, odinstalowanie (Windows Server 2022 i 2025)
- [x] Sumy SHA-256, opis SmartScreen
- [x] 1.0.0 (https://github.com/mtgmz14/mundarium/releases/tag/v1.0.0)

## Definicja ukończenia
- [x] Wszystkie funkcje z planu działają albo są jawnie wycięte
- [x] Testy przechodzą, build z czystego klona się udaje
- [x] Cele wydajności zmierzone i spełnione, godzinny test bez awarii i wycieku
- [x] Minimum 5 rund krytyki; ostatnia znalazła jeden poważny błąd, ten sam krytyk potwierdził naprawę i nie zostawił żadnego
- [x] Instalator z GitHub Releases zainstalowany i sprawdzony
- [x] README, licencje i zrzuty aktualne
