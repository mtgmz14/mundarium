# Decyzje

Każdy wpis: co postanowiono, dlaczego i co odrzucono. Najnowsze na dole.

## D1. Nazwa: Mundarium
Łacińskie *mundus* (świat) + *-arium* (jak terrarium): świat w gablocie. Krótkie, brzmi tak samo po polsku i angielsku.
Sprawdzone 2026-12-24: brak gry o tej nazwie w wyszukiwarkach Steam, itch.io i App Store oraz w wynikach wyszukiwania w sieci. Na GitHubie są tylko niezwiązane, puste repozytoria.
Odrzucone: Tellurion (istnieje aplikacja-tarcza zegarka o tej nazwie), Eonarium (marka wystaw multimedialnych).

## D2. Tożsamość: gablota z żywą makietą
Świat jest modelem na ciemnym, drewnianym cokole z mosiężną tabliczką. Interfejs to etykiety muzealne: atramentowe tło, kość słoniowa, mosiądz. Czas pokazuje tarcza przypominająca tellurium (pora dnia + pora roku). To odróżnia grę od punktu odniesienia i spina grafikę, UI i dźwięk (pozytywka, szkło, struny).

## D3. Maszyna, na której powstaje gra
Wirtualka KVM: 4 vCPU (SSE4.2, bez AVX), 7,8 GB RAM, **bez karty graficznej**, bez monitora. Grafika 3D działa tu wyłącznie programowo (llvmpipe). Sudo wymaga hasła, więc narzędzia instaluję lokalnie w `.tools/` (poza repo).

## D4. Stack: Rust + wgpu, własny silnik
| Kryterium | **Rust + wgpu + winit** | Godot 4 | Web (three.js + Electron/Tauri) |
|---|---|---|---|
| Tysiące jednostek | symulacja natywna, instancing | GDScript za wolny, trzeba C++/C# | JS/WASM, narzut kopii i GC |
| Światło, woda, teren | własne shadery WGSL, pełna kontrola | dobre, ale „wygląd silnika” do nadpisania | WebGPU zależne od przeglądarki |
| Praca z linii poleceń | cargo; zrzuty offscreen bez okna | możliwe, wymaga eksportu i wirtualnego ekranu | wymaga przeglądarki headless |
| Instalator | jeden plik exe, kilkanaście MB | ~70–100 MB z runtime | Electron ~80+ MB |
| Licencja | MIT/Apache-2.0 | MIT | MIT |

Rozstrzygnęły: pełna kontrola nad wyglądem, jeden mały plik wykonywalny, deterministyczna symulacja jako osobna biblioteka i brak zależności od edytora.

### Prototyp najbardziej ryzykownej części (duża mapa + tysiące jednostek)
Mapa 512×512, 1920×1080, 10 000 ruchomych jednostek, 30 000 drzew. Mediana czasu klatki na maszynie z D3:

| Wariant | Czas |
|---|---|
| wgpu na llvmpipe: samo skopiowanie obrazu 1080p | 9,5 ms |
| wgpu na llvmpipe: teren (pełny shader) | 132 ms |
| wgpu na llvmpipe: wszystko | 204 ms (5 FPS) |
| własny rasteryzer CPU (SSE, 4 wątki): teren | 10,1 ms (99 FPS) |
| własny rasteryzer CPU: teren + 10 000 jednostek | 12,2 ms (82 FPS) |
| własny rasteryzer CPU: teren + jednostki + 30 000 drzew (bez LOD) | 30,9 ms |

## D5. Dwa moduły rysujące ten sam opis sceny
- **GPU (wgpu: DX12/Vulkan/Metal)**: pełna jakość, domyślny na komputerach z kartą graficzną.
- **CPU (własny rasteryzer)**: dla maszyn bez GPU, zdalnych pulpitów i wirtualek. Bez niego cel 60 FPS w 1080p na tej maszynie jest fizycznie nieosiągalny: samo wyświetlenie obrazu przez llvmpipe zjada ponad połowę budżetu klatki.

Oba dostają z gry identyczną scenę (kamera, światło, siatki, instancje, cząsteczki, UI), więc styl jest wspólny. Wybór jest automatyczny, można go zmienić w ustawieniach.

## D6. Symulacja oddzielona od grafiki
Osobna biblioteka bez zależności od okna i GPU. Stały krok 0,1 s, jeden ziarnisty generator losowy, brak `HashMap` o losowej kolejności, funkcje trygonometryczne z `libm` (identyczne na każdym systemie). Działa we własnym wątku i wysyła migawki do rysowania.

## D7. Czcionka: Aileron (CC0)
Komplet polskich znaków w 16 odmianach, licencja CC0 potwierdzona na stronie autora. Większość popularnych krojów ma OFL, która jest dopuszczalna, ale zadanie prosi o CC0 lub własne zasoby.

## D8. Budowa renderera na procesor
Wirtualka z D3 daje w praktyce moc około dwóch pełnych rdzeni (ten sam test liczbowy: 1,10 ns na krok w jednym wątku, 2,13 ns w czterech). Dlatego liczy się koszt pojedynczego piksela, a nie samo dzielenie pracy na wątki. Renderer oszczędza, zapamiętując:
- **Ziemia** to obrazy 130×130 tekseli w ośmiu skalach (1–128 tekseli na pole). Materiał i światło są osobno, więc zmiana pory dnia nie wymaga malowania od nowa.
- **Siatka terenu** ma dla każdego kawałka 16×16 własną gęstość i płynnie przechodzi między gęstościami, bez pęknięć i przeskoków.
- **Drzewa** są obrazami malowanymi z prawdziwych modeli dla bieżącego kąta kamery i światła.
- **Praca w tle** (nowe obrazy, przeliczanie światła, cienie) idzie w tej samej puli wątków co rysowanie i ma limit czasu na klatkę, więc nie powoduje zacięć.
- **Wygładzanie krawędzi** działa tylko tam, gdzie zmienia się numer powierzchni.

Odrzucone: rozdzielczość dynamiczna jako podstawowy sposób na płynność (rozmywa obraz; zostaje jako ostateczność), pełne MSAA (za drogie na procesorze).

## D9. Zestaw instrukcji x86-64-v2
`.cargo/config.toml` ustawia `target-cpu=x86-64-v2` (SSE4.2), bo ma go każdy procesor od około 2009 roku i ta wirtualka. Celowo bez AVX i FMA: FMA zmienia zaokrąglenia, a symulacja ma dawać ten sam świat na każdym komputerze.

## D10. Własna warstwa interfejsu
Interfejs to jedna lista prostokątów o zaokrąglonych rogach, liter i kresek, którą malują oba renderery. Gotowe biblioteki (egui, iced) odpadły: narzucają wygląd „narzędzia programisty”, a tryb CPU i tak potrzebowałby własnego malarza. Cały interfejs kosztuje ok. 0,1 ms układania i ok. 1 ms malowania w 1080p.

## D11. Sterowanie grą ze skryptu
`--script plik` (albo `-` dla wejścia standardowego) klika, steruje kamerą, rzuca moce, robi zrzuty i wypisuje stan. `--blind` robi to samo bez okna. Dzięki temu testy, zrzuty do README, godzinny test i niezależny krytyk używają prawdziwej gry, a nie osobnej makiety.

## D12. Ostrość dopasowana do komputera
Gdy obraz nie nadąża za wybraną liczbą klatek, renderer CPU maluje świat w mniejszej skali (najniżej 45%) i powiększa go filtrem Catmulla-Roma; interfejs zawsze ma pełną rozdzielczość. Można to wyłączyć w ustawieniach. Zmiana względem D8: pomiary pokazały, że bez tego gęste widoki miasta nie mieszczą się w 16,7 ms na maszynie z D3.

## D13. Tempo czasu
1×, 2×, 5×, 10× i pauza. Rok trwa 60 s przy 1×. Obserwator sam zwalnia, gdy dzieje się coś ważnego, i przyspiesza, gdy jest spokojnie (można wyłączyć), bo na drugim ekranie liczy się, żeby co chwilę coś się działo.

## D14. Światło zawsze z boku
Słońce wędruje po niskim łuku z lewej strony na prawą i zachodzi za sceną. Prawdziwe południe spłaszczało rzeźbę terenu, a makieta ma wyglądać jak oświetlona lampą w gablocie.

## D15. Góry z pogórzem
Pierwsza wersja dawała pojedyncze stożki na płaskiej równinie. Teraz pasma mają szerokie pogórze, a nachylenie ogranicza twardość skały (osuwanie do kąta od 36° do 58°), więc powstają doliny, grzbiety i turnie.

## D16. Barwy wykresów
Cztery ludy mają stałe barwy sprawdzone narzędziem pod kątem ślepoty barw na ciemnym tle: `#c98f1f`, `#c8492f`, `#3f9e6e`, `#5b86d0`. Barwa nigdy nie jest jedynym oznaczeniem: obok stoi godło ludu i wartość.

## D17. Dźwięk z syntezy
Wszystkie odgłosy (39 rodzajów), otoczenie i muzyka powstają w kodzie przy starcie gry (ok. 1,8 s w tle, 34 MB pamięci). Nie ma nagrań, więc nie ma obcych licencji, a instalator pozostaje mały. Mikser nie zna karty dźwiękowej: można go nagrać do pliku i zmierzyć bez niej. Kompozytor pisze takt po takcie (akordy z płynnym prowadzeniem głosów, bas, rozłożony akord, melodia z dwóch motywów), a po każdym utworze milczy 28–75 s, żeby nie męczyć. Biblioteka `cpal` jest opcjonalna (cecha `sound`), bo na Linuksie wymaga nagłówków ALSA.
Ograniczenie: na tej maszynie nie ma głośników. Dźwięk oceniałem na podstawie spektrogramów, pomiarów głośności i testów wysokości nut, nie słuchem.

## D18. Więcej lądu i odwodnione kotliny
Pierwszy generator dawał 18–37% lądu i ogromne jeziora w kotlinach, więc ludy miały mało miejsca. Teraz ląd zajmuje 24–46% mapy, sięga bliżej ramy, a kotliny większe niż 1/420 mapy przelewają się wąwozem i stają się dolinami rzek. Mniejsze jeziora mają prawdziwe dno, opadające od brzegu. Rzeka zaczyna się wąskim strumykiem i szerokość zyskuje po 20 polach.

## D19. Szukanie drogi z podpowiedzią
Połowę czasu symulacji zajmowało A* dla celów, do których nie da się dojść. Zwykłe sprawunki przerywają szukanie, gdy droga jest ponad 3,6 raza dłuższa niż w linii prostej, a koszt pola liczy się raz na wyszukiwanie. Wynik zapisany w PERFORMANCE.md.

## D20. Pożar zależny od wilgoci
Pomiar 160 pożarów od jednego drzewa: średnio 686 spalonych pól, najgorszy 16 337, czyli jedna iskra potrafiła zabić lud. Teraz siła rozchodzenia się ognia rośnie z kwadratem suchości, a wielki pożar tworzy nad sobą chmurę deszczową (tak jak w naturze). Średnia spadła do 174 pól. Duże pożary nadal się zdarzają, ale rzadko. Katastrofy naturalne zaczynają się dopiero po kilku latach, żeby kilkanaście chat miało szansę się przyjąć.

## D21. Równowaga ludów
Ludy różnią się tym, z czego żyją, więc to samo pole jest dla nich warte co innego. Wyniki serii bez grafiki zdecydowały o kilku regułach:
- Skarnowie wymierali: mieli pełne składy kamienia i puste spichlerze. Szukają teraz dolin z glebą pod skałą, nawożą tarasy, wcześniej handlują, a osadnicy wyruszają z mniejszych miast.
- Pola wyjałowiały się po 60–100 latach i ludność spadała o połowę. Zużyta ziemia odpoczywa teraz pod trawą, a miasto zaorywa lepszą.
- Lasy znikały, bo rzemieślnicy zużywali drewno bez umiaru. Drewna idzie mniej, od drugiej epoki drwale sadzą, a późne epoki budują z cegły i żelaza.
- Lęk przed potęgą: gdy jeden kraj ma ponad 20% ludzi, pozostali zaczynają się go bać i łączyć przeciw niemu.

## D22. Przyroda, która trwa
W pustych światach wilki głodowały obok jeleni: były niewiele szybsze od zdobyczy. Teraz drapieżniki są wyraźnie szybsze, tropią zdobycz z 70 pól, dzielą się łupem ze stadem, a niedźwiedzie żywią się też tym, co rośnie. Rozmnażanie zależy od najedzenia, wieku i tego, ilu pobratymców żyje w pobliżu, więc fale liczebności same gasną. Gdy drapieżników prawie nie ma, a zwierzyny jest dużo, nowe wychodzą z głębokich lasów. Osiem pustych światów przez 160 lat: roślinożercy 14–401, drapieżniki 1–44, bez wymarcia.

## D23. Ziemia zmienia się na obrazie dopiero wtedy, gdy widać różnicę
Trawa rośnie i gleba ubożeje bez przerwy, ale różnicy o jeden stopień z 255 nie widać. Obraz ziemi odświeża się dopiero, gdy pole odejdzie od narysowanego o tyle, że da się to zauważyć; zero jest zawsze traktowane dokładnie, a kształt terenu i ogień od razu. Światło układa się od nowa, gdy słońce się przesunie albo barwa zmieni się o ponad 2%. To one, a nie liczba mieszkańców, zajmowały połowę czasu klatki.

## D24. Sam procesor także w tle: połowa wątków i 24 obrazy na sekundę
Gdy okno nie jest aktywne, gra rysuje domyślnie 24 obrazy na sekundę (do wyboru 10, 24, 30 lub bez zmian), a połowa wątków
śpi. Dziesięć obrazów wyglądało na zacięcie, 24 wciąż daje płynny ruch chmur i ludzi. Symulacji to nie spowalnia.

## D25. Krótsza i jaśniejsza noc
Noc zajmuje około jednej piątej doby (test `nights_take_a_fifth_of_the_time`). Gra jest do oglądania, a przez pół doby było
ciemno. Księżyc świeci mocniej i oświetla dachy, lampy oświetlają ściany i ulice.

## D26. Folder danych bez dodatkowej biblioteki
Położenie zapisów liczy własny kod (kilkanaście linii w `store.rs`). Popularna biblioteka `directories` wciągała kod na
licencji MPL-2.0; bez niej wszystkie zależności są na MIT, Apache-2.0, Zlib, BSD, ISC lub Unicode.

## D27. Instalator Windows: Inno Setup
Jest na maszynach GitHub Actions, pozwala na dowolne użycie, ma polskie tłumaczenie, instaluje bez uprawnień administratora
i sam robi deinstalator. NSIS wymagałby więcej własnego kodu, a MSI (WiX) nie daje nic, czego gra potrzebuje.

## D28. Ostrość na karcie graficznej
Karta nie mówi, ile czasu zajmuje jej obraz, więc gra patrzy, czy obrazy przychodzą na czas. Po półtorej sekundy spóźnień
zmniejsza rozdzielczość świata, po dłuższym spokoju próbuje ją podnieść, a nieudana próba wydłuża przerwę do następnej
(`pace.rs` z testami na udawanych kartach).

## D29. Wczesna beta
Wydanie 0.9.0-beta.1 powstaje przed rundami krytyki, bo instalator i wersje na Windows i macOS można uruchomić tylko na
maszynach GitHub Actions. Lepiej dowiedzieć się wcześnie, co tam nie działa.

## D30. Obraz sam mierzy opóźnienie i nadrabia
Symulacja liczy się w osobnym wątku, a obraz pokazuje ją z małym opóźnieniem, żeby ruch był płynny. Gdy opóźnienie rośnie
(na przykład po rzuceniu mocy przy dużym świecie), obraz przyspiesza o kilka procent, aż je odrobi, zamiast skakać. Dzięki
temu skutek mocy widać od razu (test `a_power_shows_within_moments`).

## D31. Serie światów na maszynach GitHuba
Seria 24 światów po 400 lat trwa tu godzinami i zagłusza pomiary wydajności. Symulacja jest deterministyczna i daje te same
odciski na czterech systemach, więc serię liczy zadanie `balance` na sześciu maszynach, w około kwadrans.

## D32. macOS budowany na maszynach z procesorem Intel i bez wstrzymywania wydania
Maszyny z Apple Silicon są w GitHub Actions często zajęte. Obie wersje dla macOS powstają więc na maszynie z Intelem, a brak
wolnej maszyny do ich sprawdzenia nie blokuje Windowsa i Linuksa.

## D33. Modele bez osobnego przesunięcia wierzchołków
Na wirtualnych Macach w miejscu ludzi i drzew pojawiały się domy: tamtejszy sterownik bierze tylko 16 bitów przesunięcia, a
wspólny bufor modeli ma więcej niż 65 535 wierzchołków. Numery wierzchołków liczą się teraz od początku bufora, więc
przesunięcie nie jest potrzebne na żadnym systemie.

## D34. Drogi planowane razem z mostami
Szukanie drogi zna trzy sposoby: pieszo, łodzią i budując. Budowniczy wolą obejść głęboką wodę, ale mogą ją przeciąć mostem
do czterech pól, a most powstaje od razu cały, bo niedokończone wyglądały jak błąd.

## D35. Złota godzina i zmierzch
Światło gasło równomiernie i najbrzydszy był moment tuż przed nocą. Niskie słońce jest teraz mocniejsze i cieplejsze, a po
zachodzie niebo świeci jeszcze chwilę na niebiesko.

## D36. Jak gra krytyk
Krytyk jest osobnym agentem. Nie widział kodu ani tych dokumentów, dostaje tylko grę, kryteria z zadania i skrypty, które
klikają, przewijają i robią zdjęcia. Po każdej rundzie dostaje nową wersję i sprawdza także to, co zgłosił poprzednio.
