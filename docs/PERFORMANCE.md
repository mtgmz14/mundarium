# Wydajność

## Maszyna
KVM („QEMU Virtual CPU version 2.5+”), 4 vCPU ok. 3,9 GHz (SSE4.2, bez AVX), 7,8 GB RAM, bez karty graficznej (llvmpipe, Mesa 25.0.7), Debian 13. Cztery vCPU dają łącznie moc około 2,4 jednego.

Wielkości pamięci podręcznych, które podaje QEMU (L2 4 MB, L3 16 MB), nie są prawdziwe. Zmierzone: gdy pracują cztery wątki, każdy ma około 512 kB szybkiej pamięci, a z RAM czyta się 14 GB/s jednym wątkiem i 25 GB/s czterema razem.

## Wersja 1.0.0 w skrócie
Program zbudowany jak do wydania (`cargo build --release --locked`), ustawienia nowego gracza, 1920×1080, bez karty graficznej, nic innego nie
działa. Świat z ziarna 16, mapa 512 × 512 („Duża”), rok 155, **6,0 tys. mieszkańców** w 88 osadach. Drugi świat ma tę samą mapę, 9,6 tys.
mieszkańców i 102 osady. Liczby z kolejnych 10-sekundowych okien, bez pierwszych 10 sekund po wczytaniu (wtedy 49–51 kl./s).

| Widok | 6,0 tys. mieszkańców | 9,6 tys. mieszkańców |
|---|---|---|
| gęste miasto z odległości 60 | 59,8 kl./s | 60,0 |
| tłum z odległości 26 | 57,3–58,7 | 59,8–59,9 |
| okolica z odległości 200 | 59,2–60,0 | 59,0–59,9 |
| cały świat (420) | 59,6–59,7 | 49,9–58,3 |
| **wszystkie widoki, średnio / najgorsze 10 s** | **59,4 / 57,3** | 58,2 / 49,9 |
| trzy minuty obserwatora, średnio / najgorsze 10 s | **59,8 / 58,0** | – |

3840×2160, pierwszy świat: miasto 47–50 kl./s, okolica 58. Krytyk w rundzie 12 zmierzył w innych światach 15–22.

## Renderer CPU, 1920×1080, 4 wątki
Świat: seed 1, mapa 384, rok 90. 200 klatek z sunącą kamerą i bez innego obciążenia, profil `fast`. Mediana / 95. centyl w ms.

| Krok | cały świat | miasto 250 | 120 | 60 | 26 | 12 |
|---|---|---|---|---|---|---|
| pierwsza wersja | 19,6 / 26,8 | 37,3 / 52,1 | 41,1 / 56,5 | 40,1 / 56,7 | 36,7 / 53,8 | 27,7 / 36,0 |
| ziemia w blokach SIMD, wygładzanie tylko na rzeczach | 12,8 | 26,4 | 33,7 | 30,7 | 30,5 | 23,6 |
| ziemia rysowana całymi czworokątami | 11,6 | 19,4 | 25,7 | 26,1 | 28,0 | 22,0 |
| wykrywanie krawędzi w SIMD | 10,4 | 18,7 | 23,4 | 22,8 | 23,5 | 18,0 |
| trójkąty w SIMD, światło tylko dla widocznych rogów | 9,3 | 17,2 | 22,4 | 22,2 | 22,1 | 15,9 |
| siatki per kawałek, praca w tle w puli rysowania | 8,4 | 14,4 | 15,9 | 17,1 | 15,2 | 12,4 |
| winieta w świetle, odrzucanie tylnych ścian | **8,3 / 12,3** | **12,9 / 16,9** | **14,9 / 21,2** | **16,4 / 23,2** | **14,3 / 19,5** | **12,5 / 17,1** |

Dla porównania ta sama scena przez llvmpipe: 204 ms.

Zmierzone osobno: ziemia 2,9–5,5 ns na piksel zależnie od wielkości czworokąta, woda 6,6–9,0 ns. Wielkość kafla (od 128×120 do 384×120) nie ma znaczenia.

## Prawdziwe okno gry, 1920×1080, renderer CPU
Mierzy sama gra (`--log plik`), z interfejsem, symulacją w osobnym wątku i prezentacją obrazu przez X11 (Xvfb). Widok gęstego miasta z odległości 60, prędkość 1×. Pierwszych 10 s po wczytaniu nie liczę, bo wtedy malują się obrazy ziemi. Dwie wartości: seed 16 i seed 18, mapa 512, rok 190, ok. 9,4–9,6 tys. mieszkańców, 93–110 miast.

| Krok | FPS | klatka, mediana | 95. centyl | 99. centyl | ostrość |
|---|---|---|---|---|---|
| przed | 25,6 / 26,3 | 21,1 / 20,7 ms | 74,2 / 81,0 | 84,6 / 99,0 | 0,45 |
| zmiany ziemi pole po polu, nie całymi kawałkami | 51,0 / 51,9 | 18,7 / 18,3 | 25,6 / 25,8 | 31,0 / 31,4 | 0,45 |
| interfejs malowany razem z powiększaniem, pomijanie niewidocznych kawałków, budżet pracy w tle | 58,3 / 58,3 | 16,7 / 16,6 | 22,6 / 22,8 | 27,1 / 28,6 | 0,45–0,48 |
| światło układane na nowo tylko wtedy, gdy trzeba | 57,8 / 57,6 | 16,7 / 16,7 | 23,7 / 23,3 | 30,2 / 28,4 | 0,45–0,53 |
| praca w tle równo rozłożona, wątek świata ustępuje rysowaniu | 58,7 / 58,6 | 16,7 / 16,7 | 21,5 / 21,7 | 24,9 / 26,2 | 0,48–0,53 |

Świat docelowy (seed 16, mapa 512, rok 125–127, **5,5 tys. mieszkańców**, 79 miast, 11 państw), po przeniesieniu pracy w tle w przerwy między klatkami:

| Widok | FPS | praca nad klatką, mediana | klatka, 95. centyl | 99. centyl |
|---|---|---|---|---|
| gęste miasto z odległości 60 | 58,5–59,4 | 13,5 ms | 20,5–21,8 | 24,6–27,4 |
| cały świat | 59,3–59,8 | 11,0 ms | 17,9–18,7 | 22,8–23,8 |
| miasto z bliska (28) | 59,1–59,3 | 10,7–11,6 ms | 18,3–19,6 | 22,4–24,8 |

Co przeszkadzało najbardziej: po każdym kroku symulacji gra liczyła od nowa 265 całych kawałków ziemi (35,8 ms), choć zmieniało się kilkadziesiąt pól. Porównanie pole po polu z małym progiem niewidocznych zmian zajmuje 0,52 ms.

Pozostałe spóźnione klatki przychodzą seriami. W tym samym czasie `/proc/stat` pokazuje, że gospodarz maszyny wirtualnej zabiera ok. 7% czasu procesora, więc na tę część nie mam wpływu.

## Tkanie obrazu na samym procesorze
Do bety 2 gra na słabym procesorze rysowała świat w mniejszej liczbie punktów (45 % boku) i powiększała obraz. Klatek było
dość, ale krawędzie wyglądały jak pixel art. Teraz w każdej klatce rysowany jest co drugi, trzeci albo czwarty punkt w obu
kierunkach, za każdym razem inny, a pełny obraz składa się z kolejnych klatek (`gfx/soft/loom.rs`). Stary obraz przesuwa się
razem z kamerą. Ludzie, zwierzęta, statki, iskry i deszcz są rysowane w pełnej ostrości w każdej klatce.

Ten sam świat (5,5 tys. mieszkańców), 1920×1080, 4 wątki, pomiar z `--log`:

| Widok | przed: ostrość 0,45 | pierwsza wersja tkania | teraz | praca nad klatką teraz, mediana / 95. centyl |
|---|---|---|---|---|
| gęste miasto z odległości 60 | 59,5 kl./s | 58,5–59,4 | **58,9–59,8** | 11,3 / 20,0 ms |
| tłum z odległości 26, ok. 300 osób w kadrze | 59,1–59,3 | 49–52 | **57–60** | 14,6 / 22 ms |
| okolica z odległości 200 | – | 59 | **59,1–60,0** | 9,9 / 14,6 ms |
| cały świat (460) | 59,3–59,8 | 56 | **57–59** | 13,7 / 21,2 ms |
| dwie minuty przelotów obserwatora | 44–57 | 57 | **58,1–59,8** | 11,5 / 20,6 ms |

W pierwszych 10 sekundach po wczytaniu świata jest 50 kl./s, bo wtedy malują się obrazy ziemi.

3840×2160 na tym samym procesorze (świat w połowie wielkości, napisy w pełnej ostrości):

| | przed | tkanie wszystkich 8 mln punktów | teraz |
|---|---|---|---|
| gęste miasto | 13–20 kl./s | 19,5–25 | **34–38** |
| okolica z odległości 200 | – | 34 | **42–48** |

Co dały poszczególne kroki w widoku tłumu: prostsze modele ludzi i zwierząt na średnią odległość 49–52 → 56,9 kl./s, dobór
gęstości według obciążenia → 59,0, przesuwanie starego obrazu 4,2 → 3,0 ms na jednym wątku, drobniejsze łaty 8×8 przy
łączeniu i rzadsza siatka terenu ok. 1 ms na klatkę.

### Późny, zaludniony świat z daleka
Pomiary powyżej są ze świata z roku 125. Kontynent z roku 300 (6,2 tys. mieszkańców, 58 miast, 3 tys. budynków w kadrze) był
trudniejszy: z daleka 51–57 kl./s. `perf` w maszynie wirtualnej nie działa, więc napisałem na chwilę próbnik na sygnale
`SIGPROF`, który zapisuje adres wykonywanej instrukcji. Co pokazał i co z tym zrobiłem:

| Co kosztowało | przed | po | jak |
|---|---|---|---|
| daleki dom | 3,1 µs | 1,8 µs | cztery trójkąty naraz; barwy i światło liczone tylko wtedy, gdy są potrzebne; dwa miejsca w pamięci barw zamiast jednego |
| mała postać na gotowym obrazie | 653 ns | 282 ns | odległości czytane raz na postać, liczby całkowite zamiast zmiennoprzecinkowych |
| „o ile uproszczony teren leży nad prawdziwym” | 7 % całej pracy | poniżej 1 % | tabela na kawałek mapy zamiast liczenia dla każdej rzeczy w każdej klatce |
| układanie sceny | 2,4 ms | 1,3–1,5 ms | ludzie dzieleni między dwa wątki, listy ułożone według miejsca na mapie |

Obraz się przy tym nie zmienił: dziewięć widoków porównanych punkt po punkcie przed i po.

| Widok (6,2 tys. mieszkańców, 1920×1080) | przed | po | praca nad klatką po, mediana / 95. centyl |
|---|---|---|---|
| okolica z odległości 200 | 55–58 kl./s | **59,2–59,8** | 11,9 / 19,1 ms |
| cały świat (370) | 51–56 | **57–59** | 13,4 / 22 ms |

W świecie z roku 125 (5,5 tys.) jest teraz: miasto 60,0, tłum z bliska 59,5, okolica 59,9, cały świat 59,1 kl./s.

### Praca w tle po kawałku
Poprawki obrazu po drugiej rundzie krytyki (zmiany pokazywane całą falą, białe progi rzek, miękkie cienie) spowolniły dalekie
widoki i przeloty. Co z tym zrobiłem, opisuje D87. Pomiar: 1920×1080, ostrość na stałe 0,40, dwa przebiegi po kolei.
„Przed” to wersja sprzed tych poprawek obrazu, która rysuje mniej i ma starsze zasady świata.

| Widok | przed | z poprawkami obrazu | teraz | praca nad klatką teraz, mediana / 95. centyl |
|---|---|---|---|---|
| góry z roku 250, odległość 120, 1× | 58,5 i 59,3 | 56,9–58,7 | **59,2 i 58,7** | 12,8 / 19,7 ms |
| to samo, 5× | 53,9 i 52,3 | – | **57,6 i 57,0** | 15,4 / 22,8 ms |
| góry, odległość 40, 1× | 60,0 i 60,0 | 59,8–60,0 | **60,0 i 60,0** | 8,4 / 12,3 ms |
| gęste miasto (dense3), 60, 1× | 60,0 i 59,0 | – | **59,9 i 59,9** | 11,1 / 16,8 ms |
| to samo, 5× | 56,5 i 58,0 | – | **58,3 i 57,0** | 14,9 / 22,7 ms |
| największe miasto (big16), 60, 1× | 56,8 i 59,0 | – | **57,7 i 59,8** | 13,6 / 21,1 ms |
| to samo, 5× | 51,6 i 51,9 | – | **52,2 i 47,6** | 18,6 / 29,2 ms |
| 3840×2160, góry, odległość 120, ostrość dobierana | 39,6–41,8 | – | **40,8–42,3** | 22,5 / 32,2 ms |

- Światło w narożnikach siatki ziemi: 1,8 → 1,0 ms na klatkę.
- Malowanie ziemi wewnątrz klatek: 2,6–3,5 → 1,6–1,8 ms procesora. Reszta mieści się teraz w przerwach.
- Najtrudniejsze chwile bez zmian: pięć powodzi naraz 29–44 kl./s, wybuch wulkanu 50 kl./s.

### Woda z falami i miękkie boki cieni
Zmiany D81 i D88 rysują więcej niż wersja przed nimi. Pomiar jak wyżej: 1920×1080, ostrość na stałe 0,40, 1×, dwa przebiegi.

| Widok | przed | teraz | praca nad klatką przed → teraz, mediana / 95. centyl |
|---|---|---|---|
| morze i góry, odległość 90 | 60,0 i 60,0 | **60,0 i 59,7** | 7,9 / 11,5 → 8,4 / 11,8 ms |
| wyspy, odległość 200 | 60,0 i 60,0 | **60,0 i 59,6** | – |
| brzeg z bliska, odległość 34 | 60,0 i 60,0 | **60,0 i 59,9** | – |

- Tabela cieni całej mapy: 2 ms ze starą, twardą krawędzią. Pierwsza wersja z miękkimi bokami potrzebowała 18 ms, a po
  przepisaniu na cztery miejsca naraz 5 ms. Liczy się w tle, co kilka sekund.
- Ostre cienie po skoku kamery są gotowe po ok. 0,25 s, wcześniej po 4,5 s.
- Pamięć w gęstym świecie: 409 → 396 MB, bo modele dla procesora powstają dopiero wtedy, gdy coś pierwszy raz pojawia się
  w scenie (D65).

### Obserwator w dużych światach
Trzy minuty lotów obserwatora z ustawieniami, jakie dostaje nowy gracz, 1920×1080, nic innego nie działa. Pierwszych 10 s po
wczytaniu nie liczę.

| Świat | średnio | najgorsze 10 s | krok świata, średnio |
|---|---|---|---|
| kontynent 640×640, 5,5–5,9 tys. mieszkańców, przed zmianą szukania drogi (D95) | 57,3 kl./s | 54,4 | 7–33 ms |
| ten sam po zmianie | **58,1** | 54,3 | 4–7 ms |
| 512×512, 8,2–8,5 tys. mieszkańców, przed zmianą | 57,1 | 52,9 | – |
| burza nad miastem, 230 osób w kadrze | 53,0 | 49,0 | – |

Sam krok świata bez rysowania obok, średnio / najdłużej z 2000 kroków:

| Mieszkańcy | 5,6 tys. (kontynent) | 8,3 tys. | 10,4 tys. | 9,3 tys. (big16) | 5,4 tys. (wyspy) |
|---|---|---|---|---|---|
| ms | 2,0–3,5 / 21 | 2,5–3,5 / 18 | 3,3–4,3 / 16 | 3,5–6,1 / 23 | 2,0–3,2 / 15 |

Przy prędkości 10× na krok jest 10 ms, więc każdy z tych światów nadąża.

W świecie z 39 obmurowanymi miastami (10,6 tys. mieszkańców) najdłuższe kroki brały się ze sprzątania murów. Po zmianie (D126) co
setny krok trwa ponad 10,0 ms zamiast ponad 19,2, a najdłuższy z 3000 trwa 28 ms zamiast 49.

Koleje, telegraf i sterowce porównałem z becią 5 na tym samym kontynencie (5,9–6,0 tys. mieszkańców), obie wersje na zmianę. Nowa
malowała w tle za dużo terenu po każdym skoku kamery, co naprawia D146. Program z nowościami był tu zbudowany profilem `fast`, bez
optymalizacji całości, a beta 5 profilem wydania:

| Wersja | średnio | najgorsze 10 s | malowanie w tle, na sekundę |
|---|---|---|---|
| beta 5, trzy przebiegi | 58,0 / 57,4 / 57,2 kl./s | 53,5 / 52,6 / 52,4 | 256–275 ms pracy procesora |
| z nowościami, przed poprawką | 56,0 | 51,4 | 377 ms |
| z nowościami, łączą się tylko wyraźne zmiany, dwa przebiegi | 57,0 / 56,0 | 53,4 / 53,0 | 298–310 ms |

Potem powolne zmiany zaczęły zbierać się przez 7 sekund. Pomiar z chwili, gdy cała maszyna była wolniejsza: nowa 54,9 kl./s
(najgorsze 10 s 50,4), beta 5 zaraz po niej 55,3 (49,3). Przy nieruchomej kamerze nad miastem widać oszczędność lepiej:

| Wersja | obrazy terenu malowane w sekundzie | malowanie w tle, na sekundę |
|---|---|---|
| beta 5 | 53 | 145 ms |
| z nowościami, przed poprawką | 84 | 180 ms |
| łączą się tylko wyraźne zmiany | 66 | 175 ms |
| i powolne zbierają się przez 7 s | 51 | 134 ms |

### Przeloty kamery
Czternaście zapisanych przelotów nad kontynentem (5,5–5,9 tys. mieszkańców), po dwie albo trzy rundy na wersję, 1920×1080,
ustawienia nowego gracza. „Spóźnione” to klatki, na które praca trwała ponad 16,7 ms.

| Wersja | w locie | spóźnione | praca | w spoczynku | spóźnione |
|---|---|---|---|---|---|
| przed zmianami | 55,9–56,6 kl./s | 37–39 % | 15,8–16,1 ms | 59,2–59,4 kl./s | 8–10 % |
| w locie czeka to, czego nie widać | 56,6–56,7 | 33–36 % | 15,4–15,5 ms | 59,8 | 5 % |
| szybsze malowanie gruntu | 57,5 | 28 % | 14,9 ms | 59,5 | 6 % |
| szybsze składanie obrazu z klatek | 58,9 | 18 % | 13,3 ms | 59,6 | 6,5 % |
| światło lamp liczone kawałkami | **58,4** | 20 % | 13,5 ms | **59,7** | 5 % |

Rundy różnią się między sobą o około 0,5 kl./s, więc dwa ostatnie wiersze są w locie równe. Światło lamp przeszkadzało głównie
w nocy: co siódma część sekundy zajmowało jeden wątek na 4,5 ms, a przy błyskach 2,5–3 ms w każdej klatce. Teraz najdłuższy
taki krok trwa 1–2 ms.

Same części, mierzone osobno: malowanie obrazka gruntu 1,81 → 1,63 ms, składanie obrazu przy szybkości przelotu
4,72 → 3,88 ms.

Obserwator przez trzy minuty, te same warunki:

| Świat | przed zmianami | po zmianach | najgorsze 10 s po zmianach |
|---|---|---|---|
| kontynent, 5,5–5,9 tys. mieszkańców | 58,1–58,6 kl./s | **59,2–59,4** | 57,4–58,3 |
| bliźniaki, 10 tys. mieszkańców | – | 57,2–57,6 | 50,0–55,2 |

Wygładzanie krawędzi w ruchu (D124) kosztuje 1,9 ms pracy procesora na obraz. Kontynent (5,7–5,8 tys. mieszkańców) z nim: średnio
58,5 kl./s, najgorsze 10 s 56,5, w żadnych nie mniej niż 50.

W wersji beta 4 obraz w przelotach był rozmazany, bo gra ratowała płynność mniejszą ostrością wszystkiego. Teraz prostszy jest
sam grunt (D112). Ten sam zestaw przelotów, obie wersje na przemian: w locie 56,8 → 57,4 kl./s, w spoczynku 59,3 → 59,5, razem
58,0 → 58,4.

### Spóźnione klatki
Od D147 klatka, która zaczyna się z wyraźnym opóźnieniem, przesuwa poprzedni obraz za kamerą i rysuje od nowa tylko to, co żyje, oraz
interfejs. Trwa 8,7 ms zamiast średnio 15. Kontynent ma 5,5–5,9 tys. mieszkańców, bliźniaki około 10 tys. Obie wersje mierzone na
zmianę, 1920×1080, profil `fast`:

| | beta 6 | teraz | lekkie klatki |
|---|---|---|---|
| 14 przelotów nad kontynentem, średnio | 55,9–56,4 kl./s | **58,9** | 10 % |
| te same przeloty, najgorsze 10 s | 51,0–53,4 | **55,4–55,7** | |
| obserwator nad kontynentem, trzy minuty | 56,0 | **59,3** | 13 % |
| obserwator nad kontynentem, najgorsze 10 s | 52,7 | **58,0** | |
| obserwator nad bliźniakami, trzy minuty | 49,3 | **55,6** | 19 % |
| obserwator nad bliźniakami, najgorsze 10 s | 41,4 | **47,5** | |
| przeloty w 4K | 34,3 | 34,9 | 0 % |

Bez ograniczenia z ostatniego akapitu D147 przeloty mają 59,1, a 4K 39,2 kl./s, ale w 4K lekka jest wtedy co druga klatka.

Źdźbła i ziarna na gruncie (D148) oraz wieloryby (D149) nie kosztują klatek. Dwie rundy na zmianę: przeloty nad kontynentem 59,4 i
59,2 bez nich, 59,0 i 59,4 z nimi; widoki na morze 59,4 i 59,1 bez nich, 59,6 i 58,8 z nimi.

Czego próbowałem wcześniej, żeby skrócić same klatki, i co wycofałem, bo nic nie dało (każdy pomiar na tej samej trasie):

| Próba | wynik |
|---|---|
| niższe pasy obrazu: 40, 32, 24, 16 wierszy | 56,4 / 55,9 / 56,6 / 57,0 kl./s, a przy 16 gorsze krawędzie |
| wolne wątki czekają na pracę 0, 60, 150 µs, zanim zasną | 56,1 / 55,8 / 55,6 |
| bez liczenia fal tam, gdzie nie widać otwartej wody | 55,8 → 56,0 |
| pobieranie danych gruntu z wyprzedzeniem | 56,0 → 55,6 |

### Cały świat, gdy lata mijają w sekundy
Najgorszy przypadek z rundy 4: cała mapa w kadrze i prędkość 10×, 1920×1080, bez karty graficznej. Ziemia malowała się wtedy bez
przerwy, 22 obrazki krajobrazu nigdy nie dostawały ostrości, a pora roku na ziemi stała w miejscu. Po zmianie (D121), stara i
nowa wersja na przemian:

| Świat | przed | po |
|---|---|---|
| kontynent 640×640, 5,9 tys. mieszkańców | 53,9–54,8 kl./s | **56,3–57,1** |
| góry 640×640, 8,4 tys. mieszkańców | 39–40 kl./s | 39–40 |
| malowań gruntu w tle | 84 na sekundę | **12** |
| zmian światła i pory roku na ziemi | 0,6 na sekundę | **1,4** |

W świecie górskim jeden cały rdzeń zajmuje symulacja (100 kroków na sekundę), a z reszty nie wystarcza na płynny obraz tylu
ludzi naraz. To znane ograniczenie. Ten sam świat z bliska trzyma przy 10× 59,7 kl./s, a w całości przy 1× 58,4 (pomiary
krytyka z rundy 4). Na prawdziwej karcie graficznej nie mierzyłem, bo ten komputer jej nie ma.

Mapa państw liczyła się od nowa w całości przy każdej zmianie granicy: 7–9 ms na mapie 640×640. Teraz tylko tam, gdzie granica
się przesunęła: ok. 1 ms.

## Tryb oszczędny
Świat docelowy (5,5 tys. mieszkańców), renderer CPU, czas procesora całej gry z `/proc/<pid>/stat` w procentach jednego rdzenia. Okno w tle rysuje 24 obrazy na sekundę połową wątków.

| | okno aktywne | okno w tle | spadek |
|---|---|---|---|
| 1920×1080, gęste miasto, prędkość 1× | 276% | **98%** | −64% |
| 1920×1080, pauza | 4,8% | **0,9%** | −81% |
| małe okno 480×270, obserwator | 91% | **52%** | −43% |

Wersja 1.0.0, świat z 6,0 tys. mieszkańców, pomiar przez 40 sekund:

| | okno aktywne | okno w tle | spadek |
|---|---|---|---|
| 1920×1080, gęste miasto, prędkość 1× | 260% | **97%** | −63% |
| 1920×1080, pauza | 208–225% | **1–2%** | −99% |
| małe okno 480×270, obserwator | 82% | **44%** | −46% |

Aktywne okno w czasie pauzy rysuje dalej i dopiero po około półtorej minuty przestaje (wtedy 0 ms pracy na klatkę). Tak samo robią beta 7 i
wersja z rundy 11, więc dawne 4,8% dotyczyło obrazu, który już się uspokoił.

Sam limit obrazów (30 na sekundę) dawał 151%. Połowa wątków obniżyła to do 120%, bo dwa wątki na jednym rdzeniu przeszkadzają sobie nawzajem, a 24 obrazy zamiast 30 do 98%.

## Godzina nieprzerwanej gry
### Wersja 1.0.0
Ten komputer, prawdziwe okno 1920×1080 bez karty graficznej, program jak do wydania, `tools/soak.py`. Świat z ziarna 16 (512 × 512), lata 156–322,
prędkość 2×. Co kilka minut klęska albo inna moc w środku miasta, otwieranie paneli, zmiany map, podróże, a co 15 minut zapis i wczytanie:

| | |
|---|---|
| czas pomiaru | 65,9 minuty, wyjście bez błędu |
| mieszkańcy | od 6067 do 9832 |
| klatki na sekundę | średnio 56,6; najgorsza dwudziesta część 47,8, najgorsze 10 s 32,3 (w czasie klęsk) |
| 99 % klatek | do 31,4 ms |
| pamięć | 652 MB w pierwszych pięciu minutach, 950 MB w ostatnich |
| najdłuższe klatki | 800–1054 ms, po jednej przy każdym z czterech wczytań świata; poza nimi najwyżej 97 ms |

Bez klęsk ten sam świat ma 59,4–59,8 kl./s (tabela na początku). Pamięć rosła, więc sprawdziłem, czy to wyciek:

| Próba | wynik |
|---|---|
| 40 lat tego świata przy prędkości 10×, bez wczytywania | 390 → 392 MB |
| to samo z wczytaniem co cztery lata | 396, 498, 558, 572, 573, 589, 589, 589, 606, 607 MB: przyrosty maleją |
| jeden świat wczytany 24 razy pod rząd | od 12. wczytania stoi na 521–522 MB |
| żyjący świat w 1080p, zapisany i wczytany **70 razy** | 631 → 727 MB, przez ostatnie 15 wczytań 727–734 MB, choć ludzi przybyło z 6 do 10 tysięcy |

To nie jest wyciek. Po wczytaniu w pamięci zostają dziury po starym świecie, które następne światy wypełniają, więc zużycie się ustala. Beta 7
na Linuksie zachowuje się tak samo, a na Windowsie przez pięć godzin z dwudziestoma wczytaniami trzymała 448–465 MB.

**Pięć godzin wersji 1.0.0 na Windowsie** ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/53258154570), Windows Server 2025, okno
1000×640, bez karty graficznej, program pobrany z Releases):

| | |
|---|---|
| czas pomiaru | 296,7 minuty, lata 125–887, wyjście bez błędu |
| mieszkańcy | od 6886 do 11 607 |
| klatki na sekundę | średnio 59,9; najgorsza dwudziesta część 59,4, najgorsze 10 s 53,5 |
| 99 % klatek | do 19,4 ms, najdłuższa 632 ms |
| pamięć w kolejnych godzinach | 452, 465, 466, 469, 468 MB; najwięcej 520 MB |

Od drugiej godziny pamięć stoi w miejscu, więc i tu wycieku nie ma.

### Wcześniejsze wersje
Windows Server 2025 na maszynie GitHub Actions (bez karty graficznej), wersja 0.9.0-beta.2, okno 1000×640, świat z seeda 16 od
roku 126 do 319, w tym zapisy i wczytania w trakcie ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51573899566)):

| | |
|---|---|
| czas pomiaru | 64,9 minuty, wyjście bez błędu |
| mieszkańcy | od 5813 do 14 324, na końcu 7278 |
| klatki na sekundę | średnio 59,9, najgorsza dwudziesta część 59,7, najgorsze 10 s 57,8 |
| 99 % klatek | do 17,4 ms |
| pamięć | 304 MB w pierwszych pięciu minutach, 326 MB w ostatnich, najwyżej 342 MB |
| najdłuższe klatki | 386, 380, 378 i 357 ms, wszystkie przy zapisie i wczytaniu |

Pamięć trzyma się około 320 MB i czasem spada, więc wycieku nie widać.

Wersja 0.9.0-beta.3, 65,4 minuty, ten sam świat od roku 125 do 292
([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51788186791)): średnio 59,9 kl./s, najgorsze 10 s 56,6, bez błędu.
Pamięć 448 MB w pierwszych pięciu minutach i 522 MB w ostatnich. Większość wzrostu to większy świat (od 3,3 do 8,9 tys.
mieszkańców). W ostatnich 25 minutach mieszkańców już nie przybywało, a najwyższe wartości leżały między 517 a 538 MB.

### Pięć godzin
Wersja 0.9.0-beta.4, Windows Server 2025 bez karty graficznej, okno 1000×640, świat z seeda 16 od roku 125 do 862
([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51865815390)). Po poprawce pamięci (D100) wzrostu nie ma:

| | |
|---|---|
| czas pomiaru | 296,4 minuty, wyjście bez błędu |
| mieszkańcy | od 5297 do 10 707 |
| klatki na sekundę | w każdej godzinie średnio 60,0; najgorsza dwudziesta część 59,9, najgorsze 10 s 57,2 |
| 99 % klatek | do 17,3 ms |
| pamięć, godzina po godzinie | 455, 466, 460, 458, 449 MB, najwyżej 525 MB |
| najdłuższe klatki | 371–424 ms, po jednej przy każdym z 20 wczytań świata; poza nimi najwyżej 79 ms |

To samo z wersją 0.9.0-beta.5, lata 126–869 ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51942728925)):

| | |
|---|---|
| czas pomiaru | 296,2 minuty, wyjście bez błędu |
| mieszkańcy | od 5007 do 11 543 |
| klatki na sekundę | w każdej godzinie średnio 60,0; najgorsza dwudziesta część 60,0, najgorsze 10 s 58,0 |
| 99 % klatek | do 17,2 ms |
| pamięć, godzina po godzinie | 466, 478, 468, 477, 469 MB, najwyżej 538 MB; po pierwszych dziesięciu minutach trend −0,1 MB na godzinę |
| najdłuższe klatki | 277–344 ms przy starcie i przy wczytaniach świata; poza nimi najwyżej 69 ms |

Beta 6, lata 126–882 ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/52013840627)), miała już wyciek:

| | |
|---|---|
| czas pomiaru | 296,4 minuty, wyjście bez błędu |
| mieszkańcy | od 6580 do 11 126 |
| klatki na sekundę | średnio 59,9; najgorsza dwudziesta część 59,8, najgorsze 10 s 56,5 |
| 99 % klatek | do 17,5 ms |
| pamięć | od 447 do 614 MB, najwyżej 716 MB; trend +16,3 MB na godzinę |
| najdłuższe klatki | 426–470 ms |

Większość przyrostu to zapamiętane kolory rzeczy, które dawno zniknęły z kadru (+12 MB na godzinę, chwilami 201 MB). Poprawka
jest opisana w D156.

Beta 7, lata 125–889 ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/53078601316)), już bez wycieku:

| | |
|---|---|
| czas pomiaru | 296,6 minuty, wyjście bez błędu |
| mieszkańcy | od 6822 do 10 939 |
| klatki na sekundę | średnio 59,9; najgorsza dwudziesta część 59,6, najgorsze 10 s 55,8 |
| 99 % klatek | do 18,4 ms |
| pamięć, godzina po godzinie | 448, 463, 464, 465, 463 MB, najwyżej 518 MB; trend +2,6 MB na godzinę, prawie cały z pierwszej godziny |
| najdłuższe klatki | 579–603 ms |

## Symulacja: szukanie drogi
Seed 21, mapa 384, profil `release`, obok działała seria innych światów. Podział czasu mierzy cecha `laps` (wynik symulacji jest z nią identyczny: ten sam skrót `54e33107c82a7d50`).

| | ludzi | ms na krok | w tym szukanie drogi |
|---|---|---|---|
| przed | 1829 | 2,91 | 2,46 |
| po | 2404 | 1,25 | 0,75 |

Przed zmianą nieudane wyszukiwania odwiedzały średnio 2246 pól, udane 92, więc ponad połowa pracy szła na drogi, których nie ma.
