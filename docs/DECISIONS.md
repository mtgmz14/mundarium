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
wolnej maszyny do ich sprawdzenia nie blokuje Windowsa i Linuksa. Sprawdzenie na Apple Silicon uruchamiam ręcznie; 26 grudnia
[przeszło](https://github.com/mtgmz14/mundarium/actions/runs/51922419198) dla 0.9.0-beta.4.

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

## D37. Lasy, które zostają, i jedzenie z ogrodów
W starszych światach drewno zjadało wszystkie lasy. Drwale zostawiają teraz połowę każdego lasu, żeby sam się odsiał, od
drugiej epoki sadzą młode drzewo w miejscu ściętego, a w epoce pary węgiel zastępuje drewno opałowe. Yrven żywią się z leśnych
ogrodów, a Skarn trzymają kozy, którym wystarcza mech i oset, więc żaden z tych ludów nie musi zamieniać okolicy w pola.

## D38. Miasta dalej od siebie, puste domy niszczeją, nieużywane drogi zarastają
Świat zapełniał się po trzystu latach tak, że nic nowego nie miało gdzie powstać. Nowe osady trzymają większy odstęp, domy
bez mieszkańców popadają w ruinę, a droga, którą nikt nie chodzi, wraca do trawy. Upadłe miasto naprawdę zwalnia miejsce.

## D39. Pierwsze stulecie z wydarzeniami
Krytyk nudził się przez pierwsze 25 lat. Osady wysyłają zwiadowców, pierwsze spotkanie dwóch ludów jest wydarzeniem i od razu
ustala ich stosunki, rzemiosło można podpatrzyć u sąsiada, a drapieżniki i zarazy są groźniejsze. W dwóch sprawdzonych światach
pierwsze spotkania przypadły na lata 1–11, a pierwsze starcia na lata 11–14.

## D40. Kronika mówi, dlaczego
Każdy wpis bierze powód z tego samego miejsca w symulacji, które zdarzenie wywołało. Klęski podają liczbę ofiar i zburzonych
domów, a opuszczenie miasta prawdziwą przyczynę. Nowe rodzaje wpisów są dopisywane na końcu listy, więc zapisy pierwszej
wersji formatu wciąż się otwierają.

## D41. Podpis obserwatora dopiero z dowodem
Obserwator podpisuje ujęcie po dotarciu na miejsce i tylko wtedy, gdy zapowiadane zdarzenie nadal trwa (ogień płonie, oddziały
walczą, wyprawa jest w kadrze). Drzewa na linii wzroku maleją, a kamera omija wzgórza.

## D42. Ziemia malowana przed kamerą
Kamera wie, dokąd leci, więc obrazy ziemi na trasie powstają wcześniej. Przy skoku w odległe miejsce zasłona czeka, aż ziemia
będzie gotowa, zamiast odsłaniać rozmytą. Praca w tle dostaje tyle czasu, ile zostaje po narysowaniu klatki.

## D43. Ludzie i zwierzęta z daleka jako małe obrazki
Z daleka byli kolorowymi prostokątami. Teraz z tych samych modeli malują się małe obrazki w kilku wielkościach, ustawieniach i
krokach (`crowd.rs`), a bardzo daleko zostają kropki.

## D44. Tkanie zamiast mniejszej ostrości
Na procesorze pełny obraz 1080p nie mieści się w 16 ms, a powiększanie mniejszego dawało schodki jak w pixel arcie. Rysowany
jest więc co drugi, trzeci lub czwarty punkt, w każdej klatce inny, i obraz dochodzi do pełnej ostrości w ułamku sekundy. Test
`a_still_picture_becomes_as_sharp_as_the_window` pilnuje, że w spoczynku wychodzi dokładnie ten sam obraz co z rysowania
wszystkiego naraz. Rzeczy ruchome są rysowane osobno i w całości, bo z kilku klatek zostawałyby po nich smugi. Zmiany światła
są śledzone osobno dla każdego małego pola, żeby zmierzch i cienie chmur nie zostawiały kratki.

Odrzucone: samo wygładzanie krawędzi po powiększeniu (nadal gubiło drobne rzeczy) i niższa liczba klatek.

## D45. Szczegółowość wynika z wielkości okna
Dokładność domów, terenu i trawy zależała od liczby rysowanych punktów, więc przy obciążeniu domy zmieniały wielkość, a trawa
znikała. Teraz zależy tylko od wielkości okna. Teren upraszcza się jedynie w szybkim przelocie, gdy i tak nie widać szczegółów.

## D46. Okna 4K na procesorze w połowie wielkości
Powyżej 5 mln punktów świat jest tkany w połowie szerokości i wysokości, a potem dokładnie dwa razy powiększany filtrem
sześciennym. Interfejs jest rysowany w pełnej ostrości. Daje to 34–48 kl./s zamiast 13–20. Z kartą graficzną 4K jest rysowane
w całości, a gdy karta nie nadąża, działa D28.

## D47. Rzeki trzymają się terenu
Po meteorycie, bombie albo usypaniu grzbietu woda wisiała na ścianach krateru, a dalszy bieg płynął znikąd. Teraz każda rzeka
musi prowadzić do morza, krawędzi mapy albo innej rzeki. Gdy coś przetnie koryto, dalszy odcinek wysycha, a woda szuka nowej
drogi w dół. Zagrodzona podnosi się stopniowo i tworzy jezioro, aż przeleje się przez najniższe miejsce albo po 9 jednostkach
głębokości przetnie zaporę. O zmianie koryta przy osadzie mówi kronika. Pomosty bez wody pod sobą niszczeją. Ta sama zasada
poprawiła generator map: rzeka wypływa z jeziora nie wyżej niż jego lustro, a potoki nie płyną już po grzbietach.

Sprawdzone na 24 nowych światach (362 rzeki) i 24 światach po 14 katastrof każdy (`crates/sim/tests/water.rs`).

## D48. Kamera widzi to, na co patrzy
Kamera unosi się, gdy wzgórze zasłania środek kadru, a obserwator wybiera stronę, z której zasłania go najmniej. Puste morze
liczy się dla niego mniej niż ląd, a naturalne meteoryty próbują trafić w ląd: uderzenie w ocean w nocy było chwilą, w której
nic nie widać.

## D49. Pochodnie nocą
Nocne bitwy były czarną plamą. Oddziały niosą w nocy pochodnie, które oświetlają ludzi i ziemię wokół. Mapa świateł przechodzi
płynnie między odświeżeniami, więc światło idzie razem z oddziałem.

## D50. Fale z dwóch warstw
Jedna powtarzana tekstura fal dawała na pełnym morzu widoczną kratę. Dwie warstwy, w tym jedna obrócona i większa, nie układają
się w powtarzalny wzór.

## D51. Po uderzeniu cały grunt zmienia się naraz
Obrazy ziemi były wymieniane po jednym, więc przez sekundę obok krateru stały prostokąty starej łąki, a na nim cienie drzew,
których już nie było. Gdy teren skacze o więcej niż jednostkę, wszystkie widoczne obrazy powstają w tej samej klatce, a cienie
z tego miejsca znikają. Trwa to chwilę dłużej niż zwykła klatka, ale zasłania to błysk. Ruchomy dym bierze kolor z najnowszej
klatki, bo sklejany z kilku miał na brzegach kratkę.

## D52. Siła trzęsienia ziemi ma znaczenie
Pomiar na czterech ziarnach i trzech epokach pokazał, że najsłabsze i najsilniejsze trzęsienie burzyły prawie tyle samo. Domy
mają teraz różną jakość, a straty rosną z siłą: w roku 130 to 8, 34 i 69 % budynków.

## D53. Numery w zapisach są przypięte testem
Zapis trzyma numery wariantów, a nie nazwy. Nowy wpis kroniki wstawiony w środek listy zepsułby cicho starsze zapisy. Test
`stored_names_keep_their_numbers` pozwala dopisywać tylko na końcu.

## D54. Kładki tam, gdzie ludzie brodzą
Krytyk zauważył ludzi chodzących rzeką. Szukanie drogi liczy teraz brodzenie drożej, a osada sama kładzie kładkę w miejscu, w
którym najwięcej osób moczy nogi. Potrzebuje na to zapasu drewna albo kamienia, a kładki trzymają odstęp, bo bez niego po
kilkudziesięciu latach zrastały się w place z desek. W trzech światach krytyka w wodzie jest 0,5–1,2 % ludzi na dworze zamiast
około 2 %, a większość z nich to rybacy.

Kto zostanie daleko od domu, po rozbitej armii albo odcięty wodą, wraca do swojej osady. Wcześniej kilkanaście osób potrafiło
stać w strumieniu latami. Pilnują tego testy `towns_bridge_their_streams` i `the_lost_find_a_home`.

## D55. Obrazy ziemi, które muszą zostać, liczą się do miejsca
Procesor trzyma gotowe obrazy kawałków ziemi w 420 szufladach, a ostrość dobiera tak, żeby się zmieściły. Nie liczył przy tym
grubych obrazów całej mapy, które zajmują szuflady zawsze. Przy bardzo dużym oknie potrzebne obrazy wyrzucały się nawzajem bez
końca: jedno pole zostawało nieostre, a 25 obrazów malowało się w każdej klatce. Teraz miejsce liczy się po odjęciu stałych, a
obraz użyty w bieżącej klatce nie może zostać wyrzucony. Pilnuje tego test `a_large_window_gets_all_its_ground`.

## D56. Małe okna pokazują całe menu
Skala interfejsu ma górną granicę zależną od okna, więc w 640×360 i 480×270 mieszczą się karty, kronika i wykresy. Najmniejszy
rozmiar jest osobny dla okna (640×360) i małego okna (240×135). Karty kończą się nad zasobnikiem mocy, jeśli by na niego weszły.

## D57. Każda łaska i klątwa wygląda i brzmi inaczej
Pięć łask było tym samym kręgiem światła w pięciu odcieniach, a trzy klątwy tym samym pierścieniem mgły. Zlecenie wprost tego
zabrania. Teraz uzdrowienie wspina się spiralą wokół każdego człowieka, urodzaj pada z nieba złotym deszczem, natchnienie
spada gwiazdą i rozlatuje się iskrami do domów, a z pojednaniem wzlatuje stado gołębi. Klątwy są ich odbiciem: z waśnią
zlatują się kruki i między sąsiadami skaczą czerwone iskry, jałowa ziemia pęka i pyli, a zaraza pełznie nisko między domami
razem z muchami. Do tego osobne dźwięki: krakanie, bzyczenie, deszcz ziaren i łopot skrzydeł.

## D58. Zwierzęta mają sylwetkę i różną sierść
Krytyk wziął jelenia za dinozaura: tułów, szyja i głowa były prostymi klockami. Teraz szyja zwęża się ku długiej głowie, są
kopyta, grzywy, ogony, poroża i brody, a każdy gatunek ma własne proporcje. Sierść dostaje jeden z kilku kolorów według
numeru zwierzęcia, więc stado nie jest zbiorem kopii. Kolor idzie tą samą drogą co kolor chorągwi, dlatego karta graficzna,
procesor i małe obrazki z daleka pokazują to samo zwierzę.

## D59. Mur zamyka się albo kończy wieżą
Mury powstawały po kawałku i omijały zajęte miejsca, więc stały jako luźne odcinki, a wojny wybijały w nich dziury na zawsze.
Teraz mur szuka miejsca obok domu, odcinek kończy się wieżą, przy wodzie albo pod skałą, a strzępy krótsze niż cztery części
nie powstają. Miasto z zapasem kamienia łata wyrwy. W świecie krytyka z 285 roku liczba suchych wyrw spadła przez 40 lat z 39
do 23, choć toczyły się wojny. Pilnuje tego test `walls_close_and_are_mended`.

## D60. Zboże, ziemia i ręce do pracy
Krytyk zauważył, że w epoce pary ponad połowa stolicy to zbieracze, a towarów prawie nie ma. Pomiar pokazał przyczyny:

- Z pól zbierano 18–39 % plonów. Rok gry trwa minutę, a dojście na pole zabiera jego dużą część, więc rolnik nie zdążał i
  zasiać, i zebrać. Teraz kto zebrał zboże, od razu sieje oziminę, siewca idzie od pola do pola, a w żniwa pomagają
  zbieracze. Zbierane jest 55–96 % pól.
- Pole porzucone przez osadę zostawało na zawsze oznaczone jako uprawne. W stolicy 437 komórek „uprawnych” należało do pięciu
  pól, a nowych nie było gdzie założyć. Ziemia wraca teraz do trawy, także w starszych zapisach.
- Rada osady liczyła plon od rolnika, a nie od ziemi, i przeceniała go kilkukrotnie.
- Para i nawozy podnoszą plony mocniej, osady późnych epok sięgają po ziemię dalej, a Tazgarzy w późnych epokach orzą step.
- Wyrobów zużywa się tyle, ile jest, zamiast stałej liczby większej niż produkcja, więc zapasy rosną z epoką.

Po 25 latach w świecie krytyka zbieracze to 39 % dorosłych w wielkich miastach Tazgarów (było 69 %), 14–17 % u Halmarów i
4–14 % u Skarnów. Yrveni zostają przy lesie, bo to ich sposób życia: gra nazywa ich ogrodnikami lasu.

## D61. Bezdomni śpią pod dachem
Kto nie miał domu, kładł się na środku rynku, także w dzień, i wyglądał jak ofiara zarazy. Teraz dostaje stały kąt u innych, w
sali albo w koszarach. Na ziemi śpi tylko nowy obóz. Pod gołym niebem leży 0,1 % ludzi zamiast 2,7 %.

## D62. Cień góry nie jest czarny
Drzewa i łąki w cieniu gór były na procesorze o około 27 % ciemniejsze niż na karcie graficznej, choć w słońcu oba obrazy
zgadzały się co do jedności. Przyczyny były dwie. Cień chmur przyciemniał też ziemię, na którą słońce i tak nie pada, a
drzewa malowane w pełnym słońcu były w cieniu mnożone przez jedną liczbę, więc ich ciemna strona ciemniała drugi raz. Teraz
chmura zabiera tylko słońce, które naprawdę dociera do ziemi (wie o tym mała tablica cieni samych wzgórz), a każdy obraz
drzewa pamięta, ile zostaje z jego barw bez słońca. Liście w obu silnikach dostają więcej światła nieba, bo przepuszczają je
do wnętrza korony. O dziewięciu porach dnia średnia jasność obu obrazów różni się najwyżej o 2 na 255, a płynność się nie
zmieniła.

## D63. Kraj się zapełnia, zamiast puchnąć
Po 400 latach na mapie średniej wielkości mieszkało od 4 do 14 tysięcy ludzi, a miasta zlewały się w jeden pas domów. Górny
limit liczby osad niczego nie rozwiązywał, bo rosły wtedy same miasta. Teraz ciasnota działa tak jak w życiu:

- Rodziny mają mniej dzieci, gdy osada jest większa, niż pozwala jej epoka, i gdy gęsto jest w całej okolicy (promień 55).
- Nowa osada nie powstaje tam, gdzie okolica jest już pełna. Stały limit zniknął.
- Tazgarzy wyruszają dalej (do 170) i wcześniej, więc jeźdźcy zajmują puste stepy zamiast tłoczyć się obok siebie.
- Halmarowie mają o 4 % mniej dzieci niż dotąd, bo w trzech światach na cztery byli najliczniejsi.

W 24 światach po 400 lat jest teraz 2,7–7,1 tysiąca mieszkańców, a udziały ludów to 31/18/22/29 % zamiast 40/16/18/26 %.
Żaden lud nie dominuje: Halmarowie i Skarnowie są najliczniejsi po 42 % światów, Tazgarzy i Yrveni po 8 %.

## D64. Tornado jest katastrofą, a nie wirem
Tornado było cienkim stożkiem, który zrywał kilka dachów. Teraz ma lej z obracających się smug, chmurę nad sobą, kłąb pyłu
albo wody u podstawy i unosi szczątki. Siła zależy od wielkości: małe burzy najwyżej kilka domów, wielkie 22–31. Kronika
podaje nazwę osady, przez którą naprawdę przeszło, a słaby wir nad polem nie jest wiadomością.

## D65. Po domu zostają gruzy
Dom w budowie i ruina były tym samym domem ściętym na pewnej wysokości. Z bliska ścięty dach mienił się przypadkowymi pasami,
bo wszystkie jego trójkąty leżały w jednej płaszczyźnie. Oba stany mają teraz własne modele dla każdego rodzaju budynku, ludu
i epoki (`gfx/shells.rs`). Powstają z jednego planu: podłoga, mury prawdziwej grubości i to, co na nich stoi. W budowie rosną
mury z otworami, potem krokwie, a dach pojawia się na końcu. W ruinie zostają poszarpane narożniki, komin, zwęglone belki
i kawałek dachu w kolorze ludu. Ruina z roku na rok zapada się w trawę i obrasta mchem.

Skoro ruiny wyglądają jak ruiny, zawalony dom nie znika już bez śladu. Gruzy leżą, dopóki ktoś nie potrzebuje miejsca albo ich
nie uprzątnie (w zamieszkanej osadzie średnio po czterech latach). Po ogniu i bombie są czarne. Bez śladu znika tylko to, co
trafiono wprost. Przy okazji bomba atomowa burzy też murowane kamienice, a nie tylko chaty: wcześniej domy z cegły stały
nietknięte tuż za krawędzią krateru.

Po wybuchu mieszkańcy umawiali się na pogawędki na dawnym placu, czyli w skażonym kraterze. Teraz zbierają się przy
najbliższym domu, w którym jest bezpiecznie. To samo dotyczy zalanego placu i lawy.

Biblioteka modeli urosła z 1544 do 3604 siatek, ale buduje się na wszystkich wątkach (55 ms zamiast 65), a modele dla
procesora powstają dopiero, gdy coś pierwszy raz pojawia się w scenie. Pamięci ubyło: 396 zamiast 409 MB w gęstym świecie.

## D66. Tkany obraz nie może być uboższy od pełnego
Porównałem obrazy tkane w ruchu z obrazami tej samej chwili narysowanymi w całości (`studio --soft --weave 4 --pan 0.05`
podaje różnicę i zapisuje jej mapę). Wyszły cztery wady:

- Cienie idących ludzi i zwierząt były tkane z ziemią i zostawiały za sobą kropkowaną smugę. Są teraz osobnym kształtem
  nakładanym w każdej klatce w całości, pod postaciami, i kładą się wzdłuż stoku.
- Wzory dachów i ścian brały wielkość z rzadkich punktów zamiast z okna, więc strzecha wyglądała jak szachownica. Błąd
  nieruchomego obrazu spadł z 3,6 do 2,0 na 255.
- Pomijane były części mniejsze niż dwa rzadkie punkty, czyli przy zmęczonym procesorze osiem punktów okna. Domy z
  większej odległości traciły okna i kosze. Próg liczy się teraz w punktach okna.
- Ruch każdego kawałka zaokrąglał się do 1/16 punktu zawsze w tę samą stronę i przy równym locie błąd rósł do pół punktu.
  Teraz zaokrągla się na przemian.

Odrzucone po pomiarze: ostrzejszy filtr przesuwania (błąd rósł z 6,4 do 7,5–12) i ruch krawędzi według rzeczy bliższej oka
(bez różnicy). Dachy Skarnów dostały wzór darni, dachy epoki prądu wzór blachy, a tynk i wojłok lekkie ziarno, takie samo w
obu silnikach. Płynność zmierzona na zmianę ze starą wersją: 58,2 i 59,0 kl./s.

## D67. Podbite miasto pamięta, kto je zdobył
W seriach światów bunty prawie zanikły (0,5 na 100 lat), choć miasta zmieniały właściciela 42 razy na stulecie. Pomiar na
trzech światach pokazał dlaczego: ludziom żyje się dziś lepiej niż na początku prac nad balansem, więc niepokój obcych miast
zatrzymywał się poniżej progu buntu (mediana 0,22–0,40 przy progu 0,60). Obce panowanie waży teraz więcej (0,32 zamiast
0,20), a miasto innego ludu zaraz po zdobyciu zaczyna od 0,55; miasto odbite przez swoich od 0,36. O tym, czy dojdzie do
buntu, dalej decydują głód, odległość od stolicy, liczba żołnierzy i charakter władcy.

Seria 24 światów po 400 lat: bunty 2,3, upadki państw 2,1 (było 1,1) na 100 lat, wojny 18,7 (było 15,6). Liczba mieszkańców i
udziały ludów bez zmian (31/18/20/31 %).

## D68. Stare światło tylko tam, gdzie pasuje
Obrazy ziemi są oświetlone na zapas, a nowe światło kładzie się w tle. Dotąd obraz oświetlony wcześniej był tylko
przemnażany przez jedną liczbę na barwę. Zimą dawało to wypalony śnieg (24–42 % punktów w pełnej bieli), a o świcie i po
szybkim przelocie wielkie jasne albo pomarańczowe prostokąty.
- Światło starego obrazu przelicza się dwiema prostymi na barwę, dobranymi do krzywej filmowej (błąd średni 0,4–2,4 z 255
  zamiast 1,9–11,7), a jego siła zależy od nachylenia ziemi. Kosztuje to 1 ns na punkt i tylko tam, gdzie światło się różni.
- Obraz z innej pory roku lub doby nie jest pokazywany wcale. Zastępuje go najgrubszy obraz, oświetlony na nowo w chwili, gdy
  jest potrzebny.
- Światło kładzie się na godzinę, o której będzie widoczne. Przy 5× i 10× krajobraz nadąża krokami, 0,6–0,9 raza na sekundę,
  a tabliczka z datą i wskazówka roku pokazują tę porę, którą widać na ziemi.

## D69. Obserwator zwalnia czas dla wydarzeń
Przy 10× bitwa trwa dwie sekundy, a wyprawa znika, zanim kamera doleci. Obserwator zwalnia więc świat najwyżej do 2× na czas
wydarzenia i do 5× w spokojnych ujęciach, a zmiana tempa jest płynna. Ustawienie „tempo” dalej to wyłącza.

## D70. Zmiany terenu pokazują się falami
Kafelki ziemi malowały się pojedynczo, a te na środku kadru w kółko od nowa, więc przy powodzi i wulkanie przez kilka sekund
stały obok siebie kwadraty starej i nowej ziemi. Teraz wszystko, co zmieniło się w kadrze, maluje się w tle i pokazuje w
jednej chwili, a kolejne zmiany z symulacji czekają na następną falę. Fala trwa zwykle 0,1–0,25 s, dla wulkanu i powodzi
dostaje więcej czasu procesora. Krytyk widział schodki przez 7 s w 1080p i ponad 20 s w 4K; po zmianie nie ma ich w żadnej z
18 klatek serii w obu rozdzielczościach.

## D71. Świat pamięta
Krytyk pokazał światy, w których czarna mgła zabrała 52 z 281 osób, a kronika milczała i nastroje zostały na 84 %. Straty od
rzeczy, które się skradają (ogień, woda, gaz, mróz, skażenie), liczą się teraz do czasu, aż się uspokoi, i trafiają do
kroniki jednym wpisem. Każda za wczesna śmierć zostaje w żałobie osady, tym cięższa, im osada mniejsza. Osada ma listę
żalów, które bledną z latami, i podaje najcięższy z nich. Zniknęły więc ucieczki „z powodu trzęsienia ziemi” sprzed
trzydziestu lat. Smutek przychodzi od razu, a radość wraca powoli.

Świat pamięta też, co widział po raz pierwszy: pierwsze dziecko, żniwa, targ, szkołę, młyn, osadę większą niż wszystkie
dotychczas, a także wielkie wymieranie. To najtańszy sposób na ciekawsze pierwsze stulecie: nic nie jest losowane, kronika
tylko zauważa to, co i tak się stało.

## D72. Głód zabija tych, dla których nie starczyło
Ludzie głodowali wszyscy po trochu, więc wpis o głodzie pojawiał się często, a umierało od niego 0–15 osób na tysiące. Teraz
połowa racji oznacza połowę głodu, a nie powolne konanie. Gdy spichlerz się kończy, z pustymi rękami odchodzą zawsze ci
sami, najpierw umierają dzieci i starzy, a wszyscy szukają korzeni, których szybko brakuje. Kronika pisze o głodzie dopiero
przy pierwszej ofierze i podaje na końcu, ilu ich było.

## D73. Klimat ma swoje wieki, a niebo swoje susze
Późny świat stał w miejscu między innymi dlatego, że nic z zewnątrz nie poruszało gospodarki. Wahania temperatury i opadów
już były, ale nikt ich nie czuł. Teraz zimny wiek zabiera do 34 % plonów, suchy do 20 %, a kronika nazywa ich początek i
koniec. Czasem nad jakąś krainą zamyka się niebo: chmury rozpraszają się, zanim dotrą, trawa żółknie, zboże więdnie, a pożary
wybuchają łatwiej. Deszcz zesłany z góry łamie suszę, a ludzie to pamiętają.

Z tego wzięła się 33. moc, klątwa suszy. Działa tak samo jak susza z natury i ma z czym się łączyć: z deszczem, burzą,
pożarem i głodem. Ustawienie „Klęski: często” uderza częściej (3,2 raza) i częściej tam, gdzie mieszkają ludzie.

## D74. Wielkie dzieła
Każdy lud może wznieść jedną wielką budowlę: Halmarowie katedrę, Tazgarzy kolosalnego rumaka, Yrveni drzewo z domami w
koronie, Skarnowie kamiennego strażnika. Zaczyna ją stolica państwa w pokoju, z pełnym spichlerzem i zadowolonymi
mieszkańcami, od trzeciej epoki. Budowa trwa 7–22 lat i widać ją z daleka jako rusztowanie. Ukończona podnosi nastroje i
szacunek sąsiadów, zniszczona zostaje ruiną i żałobą. Następną tego samego ludu wolno zacząć dopiero po 80 latach i w innym
mieście. Pomniki i wielkie dzieła nie są przebudowywane na styl nowej epoki, bo wtedy kronika ogłaszała je jako ukończone
po raz drugi.

## D75. Stare państwa się kruszą
Duże państwo (od czterech osad), które trwa ponad 70 lat bez rozłamu, z każdym pokoleniem słabiej trzyma prowincje. Łupieżcy
zawracają spod osady, którą w tym samym roku ktoś już złupił, a wojna o miasto kończy się szybciej, gdy miasto zmieniło
właściciela. Dzięki temu te same osady nie są w kółko palone i odbijane.

## D76. Budowle tylko tam, gdzie da się dojść
Przystań stawało się na rafie, do której nikt nie doniósł drewna, i stała tam 13 lat w stanie „2 %”. Miejsce na przystań musi
być teraz osiągalne lądem, a budowniczowie wchodzą od strony brzegu. Plac budowy, którego nikt nie tknął przez cztery lata,
wraca do magazynu z połową drewna. Dróg nie wytycza się po ścianach skalnych, wędrowcy wolą obejście, a bruk na takiej
ścianie się osypuje. Pola nie powstają na łachach otoczonych wodą, a te, które odcięła rzeka, wracają do natury. Strome
odcinki dróg dostały stopnie.

## D77. Zapis w wersji 2
Pamięć świata (D71) stoi na samym końcu zapisu. Zapis w wersji 1 dostaje przy otwarciu pustą pamięć, a potem uzupełnia ją z
tego, co widać w świecie: jakie budynki już stoją, ile jest ludzi, czego osady się boją. Pilnuje tego test, który otwiera
zachowany świat w pierwszym formacie.

## D78. Nazwa państwa pochodzi od ludu, który nim rządzi
To samo państwo nazywało się „Królestwo” w jednej osadzie i „Gildia” w drugiej, bo rodzaj brał się od ludu osady. Teraz bierze
się od ludu rządzącego. Na nakładce państw nazwa stoi na każdym oddzielnym kawałku ziemi, w jego środku, a nie na środku
całości, który bywał u sąsiada albo w morzu.

## D79. Obserwator patrzy tam, gdzie są ludzie
„Zwiadowcy” i „Najeźdźcy w drodze” pokazywały pustą łąkę, bo kamera leciała do punktu, w którym oddział jest według mapy,
a ludzie szli rozciągnięci daleko za nim. Czoło kolumny czeka teraz na maruderów, a kamera patrzy na najgęstszą grupę i
czeka z podpisem, aż będzie w kadrze. Złoty znak wskazuje osobę, o której mowa. Wydarzenia starsze niż rok lub dwa lata
świata nie są już pokazywane jako nowe, a bliskie ujęcia oddziałów i stad biegną najwyżej przy 2×.

## D80. Pływacy i bystrza
Na wodzie głębszej niż po pierś człowiek stał albo szedł jak po ziemi. Teraz płynie: leży na wodzie, pracuje rękami i zostawia
ślad. Rzeki o dużym spadku mają białą wodę: smugi wzdłuż nurtu, pianę płynącą w dół, głazy i mgiełkę pod progiem. Dotąd
spadek 3 jednostek wyglądał jak pochyła niebieska szyba.

## D81. Dalekie cienie są miękkie, a ostre idą za kamerą
Słońce ma tarczę, więc cień wieży u stóp jest ostry, a na końcu rozmyty. Tablice cieni pamiętają dwa promienie, spod górnego i
spod dolnego brzegu słońca, a między nimi leży półcień. Zniknęły twarde ukośne linie za górami. Ostre cienie przesuwają się
razem z kamerą w obrębie jednego światła: po skoku w inne miejsce są gotowe po około 0,25 s zamiast 4,5 s.
Uzupełnienie: półcień był tylko na końcu cienia, a jego boki biegły po wodzie ostrą ukośną linią. Tablica niesie teraz z wiersza
na wiersz także to, jaka część tarczy słońca jest zasłonięta. Test porównuje obie tablice z promieniami wysłanymi jeden po
drugim: średnia jasność różni się od prawdy najwyżej o 1,6 %.

## D82. Poprawki tkania w ruchu
- Kolejność rysowanych punktów idzie za przesunięciem obrazu, a punkty zza krawędzi okna liczą się jako nieznane. Wcześniej
  przy równym locie zostawały smugi i siatka.
- Światło gruntu i rzeczy przelicza się także podczas ruchu, a nie dopiero po zatrzymaniu.
- Ziemia pod cienką chmurą tka się jak każda inna, a ludzie pod zasłoną dymu mieszają się z tym, co dym przepuszcza.
- Obrazki drzew pochylają się tak jak ich najbliższe gałęzie. Ośnieżone choinki nie wyglądają już jak papierowe piramidy.

## D83. Fala zmian tylko w całości
Uzupełnienie D70. Przy powodzi z bliska fala miała 150–325 obrazów i po sekundzie pokazywała się „tak, jak jest”, czyli znów
kwadratami. Powód: każda zmiana wysokości wody oznaczała całe pole 16×16 jako zmienione. Teraz porównywane są wartości przed
i po, pole po polu, i maluje się tylko to, co się naprawdę zmieniło (o połowę mniej obrazów). Fala czeka, aż będzie gotowa,
a jej budżet rośnie z wielkością. Przy powodzi z odległości 30 fale trwają średnio 0,6 s i żadna nie pokazała się niepełna.

## D84. Późny świat stał, bo brakowało drewna i budowniczych
Pomiar w roku 160 pokazał miasta z 3718 jednostkami kamienia i zerem drewna: bez drewna nie dało się postawić ani przebudować
domu. Trzy zmiany:
- Tam, gdzie skończył się las, cegła i kamień zastępują drewno (dwa i pół za jedno). Odwrotnie było już wcześniej: bez
  kamieniołomu buduje się z drewna. Górnicy nie zwożą już kamienia, którego nikt nie potrzebuje.
- Przebudowa domu na styl nowej epoki liczyła się budowniczym od roku, w którym dom powstał, więc wyprzedzała wszystkie nowe
  budowy, a przystanie stały zaczęte po dziesięć lat. Teraz liczy się od dnia rozpoczęcia, najwyżej jedna naraz na stu
  mieszkańców. Gdy na plac nie da się dojść, budowniczy idzie na następny.
- 6–9 % drzwi w starych miastach wychodziło na ścianę sąsiada i ludzie przechodzili przez cudzy dom. Nowy dom staje tak, żeby
  jego drzwi były wolne i nie zasłaniał cudzych, a mur omija wejścia. Zostało 0,3–0,8 %, i tam wchodzi się bokiem.
- Uzupełnienie: mur też potrzebował belek, więc miasto bez lasu łatało wyłom dopiero po 14 latach mimo pełnego składu
  kamienia. Teraz wystarcza kamień i wyłom znika w ciągu roku.

## D85. Tazgarzy: zmiana zachowań zamiast mnożnika
Seria 24 światów po 400 lat dała Tazgarom 14 % ludności, a w sześciu światach mniej niż 5 %. Pomiar pierwszych 120 lat w ośmiu
światach wskazał trzy przyczyny (na tysiąc osób rocznie): 2,6 poległych w najazdach, 3,9 zabitych przez wilki (inni 0,6–3,3)
i mało małżeństw w małych obozach, bo wszyscy są tam rodziną (73 % zamężnych wobec 81–85 % u innych).
- Jeźdźcy jadą po ziarno, nie po chwałę: gdy wieś chwyci za broń, zawracają po pierwszych stratach (przy 80 % stanu, nie 58 %).
- Kto dorasta przy stadach, umie sobie radzić z wilkami.
- W osadach poniżej 60 osób młodzi szukają małżonka także w sąsiednich osadach swojego ludu i zamieszkują tam, gdzie jest
  więcej miejsca. Ta zasada obowiązuje wszystkie ludy.
Po zmianie w latach 80–120 jest średnio 444 Tazgarów zamiast 213, a śmiertelność spadła z 24 do 20 na tysiąc.

## D86. Linie światła bez przerw
Pierścienie mocy i pioruny składają się z odcinków, które bledną na końcach, więc wyglądały jak linia przerywana. Sąsiednie
odcinki zachodzą teraz na siebie tak, że jasność jest równa. Piorun ma drobno łamany przebieg, jasny rdzeń i odnogi.

## D87. Praca w tle po kawałku
Po poprawkach obrazu (D80–D83) widoki z daleka i przeloty zwolniły o 2–4 ms na klatkę. Profil pokazał dwie główne przyczyny.
- Jasność ziemi liczyła się od nowa w każdym z ok. 18 tys. narożników siatki, w każdej klatce, choć światło zmienia się
  powoli. Teraz wynik jest pamiętany i odświeżany co czwartą klatkę, a wcześniej, gdy jasność zmieni się o ponad 1 % albo coś
  w pobliżu błyśnie. Test porównuje światło zapamiętane z policzonym na nowo: różnica nie przekracza 2 %.
- Namalowanie jednego obrazu ziemi trwa 4–9 ms, więc nigdy nie mieściło się w przerwie między klatkami i zawsze trafiało w
  klatkę. Teraz idzie pasami po 22 wiersze i można je w każdej chwili odłożyć. Test pilnuje, że wynik jest ten sam i że nikt
  nie widzi obrazu gotowego w połowie.
Do tego trzy drobiazgi: gdy kamera stoi, ziemia za brzegiem okna nie ma pierwszeństwa; piana nad progami rzek pojawia się
dopiero z bliska; podczas ruchu cienie nadążają co drugą klatkę.

## D88. Woda na samym procesorze
Obok wersji z karty graficznej woda wyglądała jak dym: zmarszczki dodawały tyle samo jasności w słońcu, w cieniu i w nocy, a
piana leżała równym paskiem. Teraz:
- trzy ciągi fal o wydłużonych grzbietach płyną w różne strony, a ich tablica ma dwa razy więcej szczegółów (dla dalekich
  widoków jest mniejsza);
- fala zmienia jasność wody o część tego, co już jest, a grzbiet odbija trochę nieba, więc w ciemności fale prawie znikają;
- przybój nadciąga w stronę brzegu postrzępioną koronką i nie jest jaśniejszy, niż pozwala na to cień;
- rzeki mają własny numer głębokości, spokojniejsze fale i nie dostają przyboju przy ujściu.
Punkt wody kosztuje tyle samo co przedtem (10–12 ns), a punkt przyboju 18 ns, ale takich jest mało. Prostą wersję dla
procesorów ARM test porównuje z szybką.

## D89. Zwykły priorytet wątku świata na Windowsie
Wątek symulacji ustępował rysowaniu: na Linuksie przez `nice`, na Windowsie przez priorytet poniżej normalnego. Test „moc widać
po chwili” zaczął zawodzić na maszynach Windows z GitHuba. Pomiar na nich, obok ośmiu zajętych wątków innego programu: z niskim
priorytetem ten sam test trwa 12–14 s, ze zwykłym 6,7 s. Linux daje takiemu wątkowi mniejszy udział, a Windows nie daje nic,
dopóki wszystkie rdzenie są zajęte, i dopiero po kilku sekundach budzi go na chwilę. Świat na drugim ekranie zastygałby więc,
gdy na pierwszym coś się kompiluje. Na Windowsie wątek świata ma teraz zwykły priorytet.

## D90. Te same cienie na karcie graficznej i na procesorze
Porównałem oba sposoby rysowania obrazek po obrazku i wyrównałem to, co je różniło:
- **Cienie gór na karcie** miały ostrą krawędź niezależnie od odległości. Ziemia ma teraz osobną mapę głębokości. Karta szuka
  w niej 12 próbkami wzgórza stojącego dalej niż osiem pól i tym szerzej rozmywa krawędź (24 próbki), im dalej ono stoi. Domy i
  drzewa zostają w dokładniejszej mapie i mają ostre cienie, a cień pojedynczego drzewa z odległego grzbietu znika. Ustawienie
  „średnia jakość” pomija rozmywanie.
- **Szwy na skałach**: tam, gdzie faktura przeskakiwała z jednego rzutu na drugi, karta źle dobierała jej szczegółowość i
  zostawała kropkowana linia. Oba rzuty są teraz mieszane, a szczegółowość wynika z położenia.
- **Iskry na wodzie** pojawiały się wszędzie jak kurz. Zostały tylko wokół miejsca, w którym gładkie morze odbiłoby słońce.
- **Duże domy na procesorze** były w cieniu, choć stały w słońcu: gra pytała o światło w jednym punkcie przed domem, a gdy słońce
  świeciło na róg, ten punkt leżał w środku budynku. Teraz pyta przed obiema oświetlonymi ścianami, w odległości wynikającej z
  rozmiaru domu.

## D91. Karta graficzna, która nie nadąża albo znika
Gra ma działać godzinami na drugim ekranie, więc musi przetrwać kłopoty ze sterownikiem.
- **Kolejka obrazów.** Próba z programową kartą na Windowsie pokazała, że system wpuszcza do kolejki ponad sto obrazów: pamięć
  urosła z 319 do 844 MB, a zrzut ekranu czekał dwie minuty. Teraz gra zaczyna następny obraz dopiero wtedy, gdy karta skończy
  przedostatni. Szybkiej karcie to nie przeszkadza, a przy wolnej gracz widzi świat bez opóźnienia i dobór ostrości dostaje
  prawdziwe czasy.
- **Sterownik, który zaczyna od nowa** (aktualizacja, uśpienie komputera, przeciążenie) zabiera kartę wszystkim programom.
  Biblioteka wgpu kończyła wtedy grę awarią. Teraz gra otwiera kartę ponownie i gra dalej. Gdy karta zawiedzie drugi raz w ciągu
  pięciu minut, do końca gry rysuje procesor, ale ustawienie gracza zostaje bez zmian. Polecenie `lose` w skrypcie udaje taką
  awarię.
- **Dobór ostrości.** Jedno dłuższe zacięcie, na przykład przy zapisie, obniżało ostrość na kilka sekund. Teraz liczy się tylko
  czas, w którym spóźnia się większość obrazów. Karta, która potrzebuje więcej niż ćwierć sekundy na obraz, też dostaje
  mniejszą ostrość, wcześniej gra uznawała, że to nic nie daje.
- **Zrzut i miniatura zapisu** powstają również wtedy, gdy okno jest zasłonięte i nie przyjmuje obrazów.

## D92. Światło, które liczy się tak samo wszędzie
Krytyk rundy 3 znalazł przy krawędzi świata prostokąty, pasy i jaskrawe plamy. Złożyły się na to trzy błędy na samym procesorze:
- **Woda.** Siatka, która przelicza obraz ziemi z dawnego światła na obecne, traktowała wodę jak dno. Woda ma teraz własny
  rachunek, ten sam co przy malowaniu. Prawie czarne punkty schodziły poniżej zera i dawały pełną czerwień albo błękit, teraz
  zatrzymują się na zerze.
- **Krawędź mapy.** Tablica cieni kończyła się ułamek próbki za wcześnie, więc obrazy przy krawędzi nigdy nie dostawały nowego
  światła, a z nimi czekała cała reszta: światło i mapy (klawisz L) stały w miejscu. Teraz tablica sięga zawsze poza mapę.
- **Grzbiety.** Światło liczone raz na cztery punkty bierze się ze środka tych punktów, które naprawdę leżą na trójkącie. Na
  trójkącie cieńszym od punktu środek czwórki wypadał daleko obok i zostawały kolorowe kropki.
Przy okazji: błąd w wątku rysującym zamrażał okno. Teraz dochodzi do głównego wątku, a gra zapisuje świat, zanim się zamknie.

## D93. Mur widziany ze środka miasta
Mury planowane po kawałku nachodziły na siebie, a naprawy po wojnie sypały je na stos. Teraz obowiązuje jedna zasada: ze środka
miasta mur widać w każdym kierunku dokładnie raz. Nie może więc przeciąć sam siebie ani się nawarstwić. Do tego granica między
sąsiednimi osadami, za którą cudzy mur nie wchodzi, dodatkowy element na ostrym zakręcie i rozbiórka tego, co niczego nie
chroni. Stare zapisy porządkują się same. W czterech światach i w światach krytyka nie ma już ani jednego zwału.

## D94. Co jest wieścią
- Ofiary błysku, krateru i fali uderzeniowej liczą się jako jedna katastrofa, a pożar po lancy nie udaje wulkanu.
- Następca tronu jest drobną wieścią, bo kto czytał o śmierci władcy, ten wie, że przyjdzie nowy. Sojusze są ważne tylko między
  pięcioma największymi państwami.
- Gdy przez półtora roku nie zdarzy się nic ważnego, ważna staje się drobna wieść. Najdłuższa cisza w dwunastu światach skróciła
  się z 4–9 do 2–5 lat.
- Przy klęskach „często” pierwsze trzęsienia i wichury przychodzą od drugiego roku, a wulkan i meteoryt dopiero od piątego i z
  rosnącą siłą, bo garstka szałasów by ich nie przetrwała.

## D95. Wszystko na swoim miejscu
- **Ratusz** staje na suchym i równym gruncie pośrodku osady, a zniszczony jest odbudowywany. Wcześniej w starych światach
  brakowało go w co piętnastym mieście.
- **Oddział** idzie mostem, jeśli jest w pobliżu, i nie ustawia się do bitwy w wodzie. **Okręt** wypływa dopiero tam, gdzie ma
  wodę pod kilem. Kto idzie mostem nad głębiną, idzie, a nie płynie łódką.
- **Droga** na stoku kosztuje więcej, więc trawersuje, a na zboczu o nachyleniu ponad 0,9 nie ma płyt.
- **Odcięci od domu.** Tazgarowie przenieśli kiedyś obóz za rzekę i sześćdziesiąt osób zostało na cyplu bez drogi powrotu.
  Każda co kilka sekund szukała jej od nowa po całym kraju, przez co krok świata trwał do 115 ms, a w ich mieście nikt nic nie
  budował. Teraz kto nie ma drogi, przepływa do 14 pól głębokiej wody i traci przy tym siły. Gdy woda jest szersza, przyłącza
  się do kogoś po swojej stronie albo zakłada własną osadę. Szukanie drogi kończy się w zasięgu, który ma sens przy danej
  odległości. Średni krok tego świata skrócił się z 15,8 do 2,5 ms.

## D96. Drobne rzeczy z bliska
- **Kałuże** wyglądały jak odłamki szkła, bo miały morską pianę i proste brzegi. Ziemia wie teraz, jak głęboka jest najgłębsza
  woda w promieniu sześciu pól: bez głębi nie ma piany, a brzeg biegnie po nierównościach gruntu.
- **Nagie drzewa** rzucają cień konarów i lekką siatkę gałązek zamiast plamy pełnej korony.
- **Barwa państwa** wybierana jest tak, żeby różniła się od barw sąsiadów. W ośmiu światach przez 150 lat na 530 par sąsiadów
  siedem ma barwy, które trudno odróżnić.
- **Małe okno**: obserwator podchodzi bliżej, bo z odległości dobrej dla całego ekranu ludzie byli tam niewidoczni.

## D97. Błysk na gotowym obrazie
Na samym procesorze obraz składa się z kilku klatek, a błysk pioruna trwa ułamek sekundy. Rozjaśniał więc co czwarty punkt i
zostawiał siatkę. Teraz świat jest rysowany w spokojnym świetle, a błysk rozjaśnia gotowy obraz, wszystko jednakowo. Karta
graficzna rysuje każdy obraz w całości i dalej oświetla nim świat.

Sprawdziłem też rysowanie w połowie rozdzielczości podczas ruchu kamery, bo krytyk uznał przeloty za nieostre. Średni błąd
wobec pełnego obrazu był większy (7,2–17,4 zamiast 6,5–8,9 na 255), a obraz wyraźnie mniej ostry, więc zostaje tkanie.

## D98. Obraz podczas przelotu kamery
Bez karty graficznej w spoczynku jest 60 kl./s, ale w locie co trzecia klatka się spóźniała. Zmieniłem trzy rzeczy:
- **W locie czeka to, czego i tak nie widać**: nowe światło gruntu, zmiany na ziemi, dokładny kąt drzew i zbędna ostrość przy
  szybkim zbliżaniu. Po przylocie wszystko nadrabia się w kilka sekund.
- **Malowanie gruntu** liczy cztery miejsca naraz, a pól i dróg szuka tylko tam, gdzie są. Obraz jest identyczny co do bitu.
- **Składanie obrazu z klatek** dostaje ciągi sąsiednich pasów, więc wątek korzysta z tego, co sam przed chwilą policzył.
  Obraz nie zależy od liczby wątków.

Sprawdzone i odrzucone: przesuwanie starego obrazu w osobnym kroku i przeplatanie go z wykańczaniem (dane krążą między
rdzeniami i zjadają zysk) oraz łączenie sąsiednich kawałków w wiersze (1 % zysku). Pomiary są w `PERFORMANCE.md`.

## D99. Światło lamp liczone kawałkami
Światło wszystkich lamp i pożarów świata liczyło się od nowa siedem razy na sekundę, a przy błyskach w każdej klatce, chociaż w
kadrze jest zwykle parę procent mapy. Teraz każdy kawałek 16×16 pól ma swoją kolej: blisko kamery co 0,14 s, dalej w kadrze co
0,45 s, poza nim co 2 s, a ziemia bez lampy nie kosztuje nic. Błyski kładą się na wierzch i w następnej klatce są zdejmowane.
Karta graficzna dostaje tylko zmienione wiersze. Test porównuje wynik ze zwykłą sumą wszystkich świateł.

## D100. Pamięć podręczna, która zapomina
Obrazki drzew, ludzi z daleka i barw rzeczy zostawały w pamięci na zawsze. Obserwator przez wiele godzin odwiedza cały świat,
więc pamięć powoli rosła, choć nic nie wyciekało. Teraz znika to, czego nikt nie potrzebował przez 10 000 klatek (około trzech
minut). Dziennik (`--log`) podaje w polu `kept_mb`, ile waży każda z pamięci.

## D101. Płomień dodaje światło, a nie barwę
Procesor trzyma obraz w barwach ekranu, więc rzadki płomień był bladożółtą mgiełką, a na karcie, która liczy w skali światła,
czerwoną smugą. Krzywa filmu daje się dobrze przybliżyć wzorem 1,08·l/(l+0,47), a ten można odwrócić. Program odtwarza więc
światło punktu, dokłada do niego światło cząstki i jednym dzieleniem wraca do barwy ekranu. Tak samo mieszają się dym, deszcz i
chmury: osobny, prostszy sposób dla nich oszczędzał najwyżej 0,7 ms pracy procesora na klatkę, a stygnący dym zmieniałby się
skokiem w chwili przejścia. Poświaty lamp, rysowane dotąd na procesorze dwa razy mocniej dla wyrównania, mają teraz prawie tę
samą siłę co na karcie. Błysk pioruna rozjaśnia na procesorze gotowy obraz, razem z samym piorunem, więc jasne cząstki są
wcześniej przygaszane o tyle, ile błysk im doda.

## D102. Zimowy las jest ciemny
Świerk z daleka to na karcie dwa strome stożki, a z bliska cztery płaskie, więc z bliska znikał pod śniegiem, a z daleka zieleniał.
Procesor rysował zawsze ten bliższy i zimowe lasy wyglądały jak białe cętki. Teraz na igłach w obu sposobach i z każdej
odległości leży podobna ilość śniegu, a między nim widać zieleń; na gołych gałęziach śniegu jest niewiele. Odcień, którym różnią
się drzewa, nie barwi już śniegu, a wzór dachówek niknie pod grubą warstwą. Święte drzewo Yrvenów jest zielone cały rok: na karcie
gubiło liście, na procesorze nie. Zimozielone drzewa liściaste dostały własny materiał, bo wzór igieł robił z ich koron arbuzy.

## D103. Morze odbija niebo także na procesorze
Karta liczy odbicie nieba dla każdego punktu wody. Procesor miał tylko fale jako ciemniejsze i jaśniejsze pasma, cztery razy
słabsze, więc otwarte morze wyglądało jak gładka plansza, a piana przy brzegu znikała już ze średniej odległości. Rachunek na
wzorach karty pokazał, że widziane z góry fale zmieniają jasność tylko o 5%, a cała reszta to niebo: im niżej patrzymy i im
bardziej grzbiet odchyla się od oka, tym więcej go widać. Udział nieba w barwach ekranu to z dobrym przybliżeniem
1,13·t³ − 0,04, gdzie t = 1 − sinus kąta patrzenia + nachylenie fali, a sinus kąta to wysokość oka podzielona przez odległość.
Tak liczy teraz procesor. Fale mają trzecią, najmniejszą tablicę dla dalekich ujęć, a piana zanika później niż one. Zwykła woda
kosztuje tyle co przedtem (13 ns na punkt), woda przy brzegu o 5 ns więcej; nad samym morzem gra trzyma 59,5 kl./s jak przedtem.

## D104. Obserwator obchodzi domy
Kamera umiała już ominąć górę, która zasłania pokazywane miejsce, ale nie dom. Policzone dla wszystkich ludzi na dworze w czterech
światach: co siódmy portret zaczynał się za dachem (7–18 %). Teraz z siedmiu kierunków wygrywa ten, z którego nie zasłania ani
góra, ani dach, i zostaje 0,1–0,4 %. Gdy ktoś wejdzie za dom w trakcie ujęcia, kamera powoli obchodzi budynek krótszą stroną.

## D105. Wiek rodzenia idzie za długością życia
Yrvenowie żyją 84 lata, ale rodzili dzieci tylko do 44. roku życia, jak wszyscy. W seriach po 400 lat nic to nie znaczyło, w
seriach po 1000 lat (24 światy) ich udział spadał z 25 do 6 %. Teraz każdy lud ma własny kres wieku rodzenia (Yrvenowie 50 lat),
a ich płodność ustawiłem na 0,86 po porównaniu trzech wariantów: po tysiącu lat udziały wynoszą 30/13/29/28 % i wszystkie cztery
ludy żyją w każdym ze światów.

## D106. Mur, który niczego nie zamyka, nie powstaje
Miasta zaczynały mury na raty i zostawiały na lata pojedyncze baszty w polu, a nowe domy stawały w ich linii. Teraz osada sprawdza
najpierw, czy planowany pierścień razem z wodą i urwiskami naprawdę ją zamknie, zaczyna budowę dopiero, gdy ma ponad połowę
kamienia (albo zapas drewna, z którego powstają brakujące odcinki), trzyma linię muru wolną od domów i rozbiera kikuty. Po
dwudziestu latach gry zamkniętych jest 84–97 % pierścieni zamiast 77–88 %.

## D107. Most prowadzi z brzegu na brzeg
Pomosty powstawały pole po polu tam, gdzie ktoś brodził, więc mosty kończyły się na mieliźnie, zakręcały i zlewały w ośmiokątne
platformy. Teraz jest jedna definicja wody, przez którą trzeba przejść (także mielizna między dwiema głębiami), osada planuje cały
most do pięciu pól, niedokończony się rozpada, a na obrazie deski biegną jedną linią między najbardziej przeciwległymi brzegami.

## D108. Ulica jest linią, a bruk rośnie od środka
Kamienne płyty pojawiały się na każdym udeptanym polu, więc miasto wyglądało jak podwórko w łaty. Ścieżka zostaje tylko tam, gdzie
dokądś prowadzi, zbędne pola zarastają, bruk kładzie się od ratusza na zewnątrz i nie wchodzi na strome stoki, a pod wodą nie
maluje się go wcale.

## D109. Późne miasta żyją z pól, sadów, warsztatów i morza
W epokach prochu i pary co trzeci mieszkaniec dalej zbierał jagody, bo osada nie miała już wolnej ziemi pod pola. Teraz pola
wchodzą na łagodne stoki, zbieracze zmieniają się w sadowników i dają więcej, wolne ręce idą do warsztatów, a osady nad morzem
wysyłają łodzie z sieciami. Zbieraczy ubyło: u Tazgarów z 37 do 9 %, u Halmarów w epoce prochu z 42 do 21 %. Morze przestało też
być puste.

## D110. Nazwy, których nikt nie pomyli
W jednym świecie istniały obok siebie nazwy, które różniły się jedną literą. Teraz każdy lud ma większy zapas sylab, a nowa osada
lub państwo szuka nazwy, która od wszystkich używanych różni się co najmniej trzema literami i inaczej się zaczyna. Dopiero gdy
długo takiej nie znajdzie, wystarcza jej coraz mniejsza różnica.

## D111. Domy stoją na fundamentach, a mur idzie za stokiem
Na stromej skale rogi domów wisiały w powietrzu. Zamiast zabraniać budowy na stokach (górskie miasta straciłyby urok) każda
pionowa krawędź przy ziemi ciągnie się teraz ponad komórkę w dół, a namiot stoi na usypanej ziemi. Odcinek muru pochyla się
razem z gruntem między swoimi końcami, więc mury nie są już schodkami z dziurami.

## D112. W locie obraz jest prostszy, ale nie rozmazany
Runda 4: każdy przelot kamery mącił cały obraz. Powody były trzy: ziemia schodziła w locie do ćwiartki ostrości, drobne obrazy
ziemi ginęły, zanim powstały grubsze, które miały je zastąpić, a drzewa rysowane pojedynczo znikały razem z ostrą ziemią. Teraz
ziemia nie schodzi poniżej połowy ostrości, drobne obrazy zostają, dopóki nie ma właściwych, drzewa nie zależą od szczebla ziemi,
a gra maluje po drodze to, nad czym kamera będzie za chwilę. Loty obserwatora są spokojniejsze, a loty na życzenie gracza tak
szybkie jak dotąd. Zmierzone na przemian ze starą wersją: w locie 56,8 → 57,4 kl./s, w spoczynku 59,3 → 59,5. Próbowałem też
stopniować czas malowania i trzymać jeden wspólny obraz głębokiego morza; nie dało to nic mierzalnego i nie weszło.

## D113. Oko patrzy kolosowi w pierś
Wielkie dzieła, tornado i wulkan są kilka razy wyższe od domów, a kamera celowała w ich stopy, więc szczyt wypadał poza obrazem.
Ujęcie zna teraz wysokość tego, co pokazuje, i patrzy na środek tej wysokości.

## D114. Drzewo stoi na brzegu, a bystrze zaczyna się łagodnie
Pień dostaje miejsce w polu bez zaglądania do wody, więc na wąskich rzekach drzewa rosły w nurcie. Jedna funkcja przesuwa teraz
pień na suchą część pola i korzystają z niej oba miejsca, które rysują las. Biała woda bystrzy zależy od spadku liczonego z
sąsiednich poziomów, więc nie zaczyna się już ostrą krawędzią w poprzek rzeki. Kałuże płytkie w całości zostają w jednym kawałku,
bo nierówności gruntu wycinały z nich strzępy.

## D115. Dym ma brzuch i słoneczny bok, a błysk zakrywa wszystkich
Słupy pyłu, dymu i pary to teraz kłęby o wspólnej bryle: ciemne od spodu, jasne od słońca. Czarna mgła pełznie smugami i ma
grzbiety. Światło pioruna i wybuchu nakłada się na gotowy obraz jako światło, a nie jako duszek przed domami, i dociera do
każdego pasa obrazu w tej samej klatce. Ludzie rysowani są po obłokach, więc jasny błysk zakrywał domy, a ich nie; teraz blask
zapisuje w tym samym bajcie co dym, ile zasłania.

## D116. Sześć domów na lud i epokę, prawdziwa fabryka
Trzy warianty domu różniły się rozmiarem, więc miasto wyglądało jak odlane z jednej formy, a epoki pary prawie nie było widać.
Teraz każdy lud ma w każdej epoce sześć domów o różnej bryle (skrzydło, wieżyczka, podcień, ogród na dachu, dom wokół żywego
drzewa…) i własną gamę tynków, a w epoce pary dochodzą zbiorniki, wykusze i latarnie gazowe. Fabryka ma dach szedowy ze szkłem,
bramę z zegarem, hałdę węgla i kominy. Model sam zapisuje, gdzie ma wylot dymu, więc dym nie wychodzi już ze środka dachu.

## D117. Daleki model powstaje z tych samych miar co bliski
Uproszczone budynki do dalekich ujęć były osobną, starszą listą brył i spichlerz albo świątynia zmieniały się przy zbliżeniu w
inny budynek. Teraz osobny moduł liczy je z tych samych planów i kolorów, a arkusz porównawczy (`studio`, strona 7) pokazuje oba
obok siebie. Biblioteka trzyma tylko to, co ma warianty: 2125 modeli zamiast 3805, budowanych w 70–90 ms.

## D118. Ziemia miasta kończy się na rzece, urwisku i brzegu
Granice były kołami wokół ratuszy i na mapie państw wyglądały jak sklejone bańki. Zasięg liczy się teraz z trudności drogi:
stok, woda i las kosztują, droga i most nie, a dwa miasta dzieli linia, do której obu jest tak samo daleko. Miasto dostaje tyle
dobrej ziemi, ile dawało mu dawne koło, więc góry i zatoki nie głodzą nikogo: odebrane z jednej strony oddają doliny z drugiej.
Własne domy i pola należą do miasta zawsze. Liczenie jest bezstanowe, dlatego granica nie skacze, gdy nic się nie zmienia, i
kosztuje 1–2 ms na miasto raz na dwa lata.

## D119. Mapa państw ma linie i wyraźne barwy
Kolor państwa przykrywa ziemię mocno, granica jest gładką linią (udział własnych pól w kwadracie 5 × 5), a ziemia niczyja
ciemnieje. Trzy barwy podobne do trawy i piasku zamieniłem na zieleń, limonkę i orchideę wybrane rachunkiem odległości barw, a na
samej mapie czarny sztandar staje się stalą, a biały kością słoniową. Mapa przelicza tylko wiersze, w których coś się zmieniło:
ok. 1 ms zamiast 7–9 ms.

## D120. Z daleka nocą widać okna, a nie domy
Na procesorze szyba znikała już z 60 pól, bo z małych części modelu najpierw odpadają najmniejsze, a szyba jest odrobinę
mniejsza od swojej ramy. Szyba liczy się teraz jako większa. Z bardzo daleka, gdy okno jest mniejsze od punktu obrazu, dom ma
własną poświatę: jedne śpią, inne świecą jaśniej, i to one rysują nocą kształt miast.

## D121. Gdy lata mijają w sekundy, zmiany na ziemi przychodzą razem ze światłem
Przy 10× rok trwa 6 sekund. Pola i ścieżki zmieniały się bez przerwy, fale zmian miały pierwszeństwo przed światłem i z daleka
**pora roku na ziemi stała w miejscu**, a kawałki krajobrazu na brzegu kadru nie dostawały ostrości nigdy. Teraz zmiany malują się
od razu w następnym świetle i pokazują razem z nim. Od 5× ziemia jest odrobinę prostsza, kolejne światła dzielą tablice cieni,
dopóki słońce nie przesunie się o 3 stopnie, a ziemia poza stojącym kadrem czeka. Malowań w tle jest 12 na sekundę zamiast 84, a
światło i pora zmieniają się 1,4 raza na sekundę zamiast wcale. Fala po bombie i woda w ruchu nadal mają swoje pierwszeństwo.

## D122. Kto płynie, płynie i ląduje razem, a przystań stoi nad wodą
Żołnierze pamiętali ścieżkę zaczętą przed wejściem na statek. Po wylądowaniu, gdy zaczynała się bitwa, **wracali po nią wpław przez
morze**: w świecie wysp 3,3 % wojska stało w wodzie. Statek stawał też za ludźmi albo przed nimi, bo płynęło tylko czoło kolumny.
Teraz od wejścia na wodę wszyscy trzymają się statków, dawna ścieżka przepada, a do brzegu dobijają razem. Ze statku można
strzelać, ale nikt nie skacze w głębinę za wrogiem na plaży. W tym samym świecie w wodzie jest 1,2 % wojska, prawie zawsze w bitwie
na samym brzegu. W teście 74 rejsów z dala od statków jest 0,2 % kroków na morzu zamiast 78 %.

Statki nie znikają w chwili dobicia. Czekają przy plaży, dopóki oddział jest w pobliżu, najwyżej 50 sekund. To tylko obraz:
symulacja ich nie zna, więc format zapisu się nie zmienił. Przez rzekę ludzie przeprawiają się bez zostawiania statków.

Przystań wybiera sobie kierunek, w którym pomost kończy się w spokojnej, głębokiej wodzie, a szopa i dojście są suche. Wcześniej
bywało, że pomost leżał na piasku albo szopa stała w morzu.

## D123. Pierwszy obraz to wielkie miasto obok menu
Za ekranem tytułowym obserwator zaczynał od tego, co akurat wylosował, i pierwszy obraz gry bywał gołym zboczem z trzema
wędrowcami. Teraz pierwsze ujęcie jest wybierane osobno: duże miasto, najchętniej nad wodą, pokazane od razu, bez przelotu
z daleka. Nie zawsze największe, żeby każdy wieczór nie zaczynał się tak samo. Menu zakrywa lewą część okna, więc kamera
celuje obok i miasto stoi pośrodku tego, co widać. Po wejściu do świata przesuwa się na środek okna.

## D124. Kropki na krawędziach znikają w ostatniej chwili
Bez karty każdy obraz ma tylko co czwarty albo co szesnasty punkt, a reszta pochodzi z poprzednich. Gdy kamera się rusza, punkty
jednej krawędzi pamiętają różne chwile i mur wygląda, jakby był obszyty kropkami. U obserwatora kamera rusza się prawie zawsze.
Teraz tuż przed oddaniem obrazu do okna punkt, który różni się od obu sąsiadów wzdłuż krawędzi albo od wszystkich czterech, idzie w
połowie drogi do nich. Szachownica w dymie znika całkiem, a proste linie, rogi, dachówki i trawa zostają. Pamięć poprzednich
obrazów zachowuje swoje kropki, bo każda jest prawdziwa, tylko z innej chwili. W miejscach, gdzie nic się nie zmienia, wygładzanie
gaśnie w kilkanaście obrazów, więc nieruchomy obraz jest tak samo ostry jak dawniej. Kosztuje to 1,9 ms pracy procesora na obraz
1080p, czyli ok. 0,6 ms przy czterech wątkach.

## D125. Tazgarzy mają więcej dzieci, Yrvenowie trochę mniej
Po poprawkach granic, przystani i rejsów powtórzyłem serie. Po 400 latach Tazgarzy mieli 16 % ludzi, a po tysiącu w 8 z 24 światów
mniej niż 5 %. Porównałem dwa warianty płodności, każdy na 24 światach przez 400 i 1000 lat:

| Tazgar / Yrven | Udziały po 400 latach | po 1000 lat | Światy, w których któryś lud ma pod 5 % (po 400 / po 1000 lat) |
|---|---|---|---|
| 1,02 / 0,86 (dotąd) | 28 / 16 / 32 / 23 | 27 / 12 / 34 / 27 | 6 / 9 |
| 1,06 / 0,86 | 27 / 18 / 32 / 23 | 25 / 17 / 32 / 26 | 0 / 1 |
| **1,09 / 0,84** | 25 / 22 / 29 / 24 | 22 / 27 / 26 / 25 | 3 / 0 |

Wygrał trzeci: żaden lud nie słabnie z czasem. Najliczniejszy bywa w nim każdy lud, a liczba wojen, buntów i upadków oraz daty
epok prawie się nie zmieniły.

W ostatniej serii, już z poprawką murów (D126), po 400 latach jest 27 / 22 / 28 / 23 %, a po tysiącu 25 / 26 / 25 / 25 %. W 5 z 24
światów któryś lud ma po tysiącu lat mniej niż 5 % ludzi, ale nie zawsze ten sam: Halmarowie w jednym, Tazgarzy w jednym (tam
wymarli), Yrvenowie w dwóch, Skarnowie w jednym. To zostawiam, bo upadek całego ludu w jednym świecie na dwadzieścia parę jest
historią, a nie wadą zasad.

## D126. Mur zostaje w całości, a znika to, co do niego nie należy
Sprzątanie resztek dawnych murów brało kawałek po kawałku i pilnowało tylko tego, by sąsiednie trzymały się razem. Pierścień
trzyma się razem także po wyjęciu jednego kawałka, bo łączy się po drugiej stronie miasta. Przy większej liczbie resztek ginęła
więc nieraz jedna trzecia dobrego muru. Teraz gra szuka wprost najlepszej linii dookoła miasta: z najmniejszymi przerwami i z
największym miejscem w środku. Zostaje ta linia i to, co łączy jej uskoki. W teście 300 resztek rzuconych do ośmiu miast znika, a z
455 kawałków murów stoją dalej 434. Krok symulacji też na tym zyskał: w świecie z 39 obmurowanymi miastami najgorszy trwał 49 ms, a
trwa 28.

## D127. Jezioro nie znika, gdy zapadnie się kawałek brzegu
Gdy trzęsienie, krater albo gracz obniżyły brzeg jeziora choć w jednym miejscu, gra zamieniała całe jezioro w powódź, nawet jeśli
woda nie miała dokąd odpłynąć. Na mapach z morzem w środku mogło tak wyschnąć całe morze wewnętrzne, bo często jest jeziorem o
poziomie ledwie wyższym od oceanu. Potem rzeka przecinała suchą nieckę na usypanych wałach, które zostawały, gdy woda wróciła.
Znalazłem to na zdjęciu świata po 75 latach. Teraz:
- woda wchodzi w zagłębienie i zostaje tam, a jezioro opada o tyle, ile wody ubyło;
- jeśli ma którędy odpłynąć (do morza, za krawędź świata albo do niższej rzeki), opada do wysokości progu, a nadmiar wylewa się
  przez wyłom;
- to, co ktoś wykopie tuż przy rzece, wypełnia się wodą;
- rzeka, która trafia na suchą nieckę poniżej poziomu morza, spływa na dno i ją napełnia, a nie idzie przez nią groblą;
- do pustego koryta poniżej poziomu morza wchodzi morze.

## D128. Puls karty graficznej
Test na wirtualnym Macu raz na dziewięć przebiegów dostał od karty czarny obraz. W źródłach wgpu widać, że na macOS nikt nie
sprawdza, czy karta wykonała zleconą pracę: gdy Metal ją odrzuci, obraz zostaje czarny, a wysłany razem z nim teren przepada bez
komunikatu. Gracz zobaczyłby czarne okno albo dziurę w świecie, a gra nie wiedziałaby, że coś jest nie tak. Dlatego każdy obraz
kończy się skopiowaniem jego numeru w pamięci karty, a gra odczytuje te numery z opóźnieniem jednej lub dwóch klatek. Gdy numer
nie dotrze, karta jest otwierana od nowa razem z całym światem, tak samo jak po utracie sterownika, a przy drugim razie w ciągu
pięciu minut dalej rysuje procesor. Kosztuje to cztery bajty na klatkę. Test gubi obraz celowo i sprawdza, czy gra to zauważy.

## D129. Mur jest linią, a nie rzędem klocków
Krytyk piątej rundy zobaczył, że na zakrętach mury rozchodzą się w osobne kawałki. Symulacja pilnuje, żeby przerwy były mniejsze niż
krok człowieka, ale obraz rysował każdy kawałek prosto, tej samej długości i pod jego własnym kątem. Teraz rysunek najpierw
odtwarza całą linię: każdy kawałek sięga od wspólnego punktu z poprzednim do wspólnego punktu z następnym, a wieże i bramy
zostają na swoich miejscach. W zapisach nic się nie zmienia, więc stare światy też mają od razu równe mury. Ludzie obchodzą to,
co widać.

## D130. Most ma dwa brzegi, a droga znika w całości
Mosty kończyły się w połowie rzeki, bo zasada usuwania zbędnych desek oceniała most, zanim go zwęziła, i w szerokich kładkach
wycinała środek. Teraz most najpierw zostaje zwężony do jednej kratki, a dopiero potem gra sprawdza, czy łączy dwa prawdziwe
brzegi. Ławica w nurcie nie jest brzegiem. Jeśli ulica urywa się nad strumieniem, a po drugiej stronie biegnie dalej, miasto
dokłada most. Nieużywana droga zarasta od końców i od miejsc przerwanych, więc nie zostają po niej oderwane płaty bruku. Deski
leżą wszędzie tam, gdzie obraz zalewa drogę, także gdy przecina ona strumień po przekątnej.

## D131. Oddział wygląda jak oddział
W bitwach ludzie stali jeden w drugim, a chorągwie wisiały nad ziemią bez chorążego. Teraz każdy odsuwa się od sąsiada na długość
łokcia, chorągiew niesie konkretny człowiek z pierwszego szeregu (jeden na czternastu), a gdy padnie, bierze ją następny. W dwóch
wielkich bitwach odsetek ludzi stojących sobie na nogach spadł z 16,8 % i 19,3 % do 4,6 % i 3,3 %. Symulacja zna domy tylko z
dokładnością do kratki, więc ktoś idący wzdłuż ściany bywał w niej do połowy. To poprawia już sam obraz: postać stoi obok ściany, a
na moście między poręczami. Udział ludzi widocznych w ścianie spadł z 0,8 % do 0,03 %.

## D132. Rzeka kończy się w morzu, a pole przed wodą
Prąd rzeki urywał się na granicy ostatniej kratki i u ujścia był widoczny szew. Teraz gaśnie w morzu na długości ośmiu kratek, w tę
stronę, w którą płynęła rzeka. Pola blakną przy samej wodzie, zamiast wchodzić w nią prostokątem.

## D133. Pierwsze stulecia mają być żywsze, a kto nie chce czekać, zaczyna później
W pierwszych dwudziestu latach nowego świata stało osiem osad i nic się nie działo, a pierwsza wojna wybuchała około czterdziestego
roku, czyli po czterdziestu minutach przy prędkości 1×. Zmiany:
- lud zaczyna w 30 osób zamiast 22, a samotna osada szybciej zakłada drugą i trzecią;
- w dwóch pierwszych epokach osada założona daleko od stolicy może wybrać własną głowę. Im dalej, tym chętniej. W pięciu światach
  po 60 latach zrobiło tak 9 z 80 osad i jest 26 państw zamiast 19;
- wyprawy łupieskie są u Tazgarów pierwszej epoki zwyczajem młodych, nie tylko skutkiem głodu;
- dopóki osad jest mniej niż 40, o potyczkach i sojuszach mówi kronika i obserwator;
- przy tworzeniu świata można wybrać początek: od pierwszych ognisk albo po 50 lub 100 latach. Lata mijają za kurtyną, z licznikiem
  roku, osad i ludzi. W każdej chwili można wejść wcześniej. To zwykła symulacja, tylko nieoglądana, więc świat ma prawdziwą
  kronikę.

W sześciu sprawdzonych światach w dwudziestym roku stoi teraz 15-20 osad, a pierwsza bitwa wypada zwykle w pierwszych pięciu latach.

## D134. Leśnicy
Wielkie miasta miały po kilkudziesięciu drwali i puste składy drewna, bo w zasięgu nie zostało ani jedno duże drzewo. Drwale szli
wtedy zbierać jagody. Od drugiej epoki drwal bez drzew sadzi nowy las, najchętniej obok młodego zagajnika na skraju ziem miasta. W
teście, w którym wycinam wszystko wokół dwóch miast, po trzydziestu latach rosną tam 82 drzewa bez leśników i 655 z nimi, a w
składach zamiast zera jest kilkaset sztuk drewna.

## D135. Stolica idzie za ludźmi
Po wojnach stolicą wielkiego państwa bywała osada z siedmioma mieszkańcami. Teraz władca przenosi się do największego miasta, gdy
w starej stolicy zostanie mniej niż jedna czwarta jego ludności, a szybko, gdy zostanie w niej garstka. Zapisuje to kronika.

## D136. Nazwa jest najlepszą z czterdziestu ośmiu
Poprzednia zasada brała pierwszą nazwę, która nie była zbyt podobna, i z czasem obniżała wymagania. Przy wielu osadach
kończyło się to nazwami takimi jak Ulugan, Ulgur i Ulamar na jednej mapie. Teraz gra losuje 48 nazw i bierze tę, która najmniej przypomina używane.
Najbardziej liczą się państwa, potem osady w pobliżu. Każdy lud dostał też kilkanaście nowych rdzeni. W teście żadna z 660 par
państw nie różni się tylko dwiema literami.

## D137. Co przecina granicę obrazów terenu, pojawia się w obu naraz
Teren składa się z kwadratowych obrazów malowanych w tle, każdy w swojej kolejności. Gdy zmiana leżała na granicy dwóch, a jeden
miał odświeżyć się wcześniej, przez sekundę lub kilka widać było ciemny prostokąt z ostrą krawędzią. Teraz obrazy, których
zmienione części się stykają, wchodzą do jednej fali, a przed zmianą światła gra sprawdza, czy sąsiedzi pokazują to samo, i w razie
potrzeby doświetla jednego z nich ponownie. Test wykrywa obie wady w starej wersji. Kosztu nie widać: 57,8 klatki na sekundę wobec
57,2 przed zmianą, czyli różnica mieści się w rozrzucie.

## D138. Domy i zwierzęta stoją tam, gdzie mogłyby stać naprawdę
Dom musi mieć wszystkie cztery rogi na suchym gruncie, nie opiera się o mur miejski, a na gołej skale potrzebuje półki. Wcześniej
wystarczyło, że sucha była większość kratek. Wieże murów nadal mogą wyrastać z rzeki, bo pierścień musi się domknąć. Zwierzęta
wchodzą do wody najwyżej po kolana, chyba że uciekają. W trzech światach po 120 latach żaden z 912 domów nie stoi rogiem w wodzie.

## D139. Do żniw idzie cała osada
Test zbiorów przestał przechodzić po ożywieniu pierwszych stuleci. Zamiast ruszać próg, sprawdziłem, co się dzieje z polami. Co
czwarte pole dojrzewało i gniło, bo rolnicy nie zdążali przed mrozem. Teraz jesienią co drugi drwal, górnik, budowniczy, rzemieślnik,
kupiec, łowca i rybak idzie najpierw do dojrzałego zboża, a niedojrzałe ratuje się wcześniej, nie w ostatniej chwili. Kto nie
znajdzie drogi na pole, od razu zostawia je komuś z drugiego brzegu. W 32 młodych światach do stodół trafia 63 % pól zamiast 57 %,
a z głodu umiera o jedną ósmą mniej ludzi.

## D140. Kolej to prawdziwe tory, a nie ozdoba dróg
Krytyk zauważył, że wynalazek „koleje” niczego nie zmienia. Teraz państwo, które go zna, wybiera dwa swoje (lub zaprzyjaźnione)
miasta, wytycza trasę i układa ją odcinek po odcinku z drewna i żelaza. Zasady, które dają prawdopodobny obraz:
- Trasa to napięta wstęga po najtańszych kratkach, z ograniczonym łukiem i spadkiem. Omija domy, miejsca zaplanowane na mury i
  drzwi. Nad wodą i wąwozami idzie wiaduktem, a przy stacji jest prosta i pozioma.
- Pociąg wiezie towar tam, gdzie jest droższy, i zabiera pasażerów z peronu. Bezdomny może zostać w mieście, do którego dojechał.
- Nikt nie wchodzi pod pociąg. Pierwsza wersja zatrzymywała ludzi na granicy kratki, a kto stał na jej skraju, i tak wchodził pod
  koła. Teraz liczy się odległość od osi toru: kto jest obok, czeka, a kto jest między szynami, ucieka na bok.
- Tory pękają od bomb, trzęsień, lawy i powodzi, rozbiera je wrogie wojsko, a potem ekipa je naprawia lub prowadzi inną drogą.
- Sieć nie zapisuje się w mapie, tylko w liniach, z których mapa jest odtwarzana. Format zapisu ma numer 3, a starsze zapisy
  otwierają się bez kolei.

## D141. Każdy wynalazek coś robi i gra mówi co
Przejrzałem wszystkie 25 wynalazków. Trzy (ciesielstwo, bankowość, bastiony) tylko liczyły się do epoki, czyli były atrapami.
Dostały skutki: budowa idzie szybciej do 30 %, kupiec zabiera 1,6 raza większy ładunek, a obrońcy za murem tracą o ćwierć
mniej zdrowia niż dotąd. Strzelby wymagają teraz prochu, a nie samej epoki. Panel państwa pokazuje, czego państwo się uczy i co mu to da.

## D142. Po skoku kamery cienie liczone są od nowa
Ostre cienie drzew i domów liczy się tylko w okolicy kamery. Po skoku w inne miejsce część obrazu zostawała bez cieni, z prostą
krawędzią, aż do następnej zmiany światła, a w czasie pauzy na stałe. Teraz gra pamięta, dla jakiego miejsca policzyła cienie, i gdy
kamera stanie gdzie indziej, liczy je od nowa. Widać to przez najwyżej sekundę.

## D143. Zwierzęta obchodzą domy
Przy testach kolei wyszło, że zwierzę idzie do celu tylko po prostej. Niedźwiedź, który gonił kogoś za domem, stał przed ścianą
aż do śmierci głodowej. Teraz zwierzęta idą wzdłuż ściany, a drapieżnik nie poluje na to, co pasie się za rzeką. Na ośmiu seedach
po 160 lat liczba zwierząt się nie zmieniła: średnio 83 roślinożerców i 4 drapieżniki na mapie 256 × 256.

## D144. Zostaje ten mur, który chroni domy
Pełny sprawdzian po dodaniu kolei wykrył błąd starszy niż ona. Miasto porządkuje swoje mury: zostawia jedną linię wokół siebie, a
resztę rozbiera. Gdy mur miał szeroki otwór od strony wody, a w środku stały resztki starego, gra uznawała czasem te resztki za
lepszy mur i rozbierała prawdziwy (zostawało 16 z 54 elementów). Teraz każdy dom pozostawiony na zewnątrz liczy się tak jak dziura,
a początek linii szukany jest też wśród elementów najbardziej wysuniętych. W dwunastu światach, do których wrzuciłem po kilkadziesiąt
zbędnych kawałków muru na miasto, zostaje 98,8 % właściwych elementów (przedtem 91,6 %). Osada, w której mieszka mniej niż 40 osób,
nie zaczyna już budować muru od nowa. Trzy testy szukają teraz światów, na których naprawdę mają co sprawdzić, zamiast polegać na dwóch wybranych.

## D145. Co jest po kolejach
Krytyk miał rację, że po około 200 latach kończą się nowości. Koleje przesuwają ten koniec o sto lat, więc dochodzą jeszcze trzy
wynalazki, każdy widoczny i każdy ze skutkiem:
- **Telegraf** (po kolejach): słupy i druty wzdłuż torów. Kupcy znają ceny w 14 miastach w zasięgu 200 kratek zamiast w 9 w
  zasięgu 130, a dalekie prowincje rzadziej się buntują, bo rozkazy i wieści docierają od razu.
- **Elektryczność** (po parze, fabrykach i telegrafie): latarnie na brukowanych ulicach, warsztaty wydajniejsze o 40 %, uczeni o
  25 %, lepszy nastrój w mieście.
- **Sterowce** (po elektryczności): państwo buduje je na kozłach, od szkieletu po poszycie. Latają nad morzem i górami z towarem i
  osadnikami, cumują na łące przy mieście, a w czasie wojny zrzucają bomby. Wodór się pali: piorun, ostrzał z ziemi i pożar pod
  spodem kończą się kulą ognia i szkieletem, który dymi, a potem rdzewieje, aż ludzie go rozbiorą. Piorun gracza trafia w statek,
  w który się celuje.

Ceny tych wynalazków dobrałem na serii 24 światów. Przy pierwszych nikt nie doczekał się sterowca przed rokiem 400. Teraz pierwszy
startuje średnio w roku 360, najwcześniej w 323, a w ciągu 400 lat zdąża to zrobić 11 z 24 światów. Udziały ludów, liczba wojen i
upadków się nie zmieniły (28 / 19 / 29 / 24 % ludzi, żaden lud poniżej 5 %). Format zapisu ma numer 4, a starsze zapisy otwierają się
bez sterowców.

Statek wznosi się ponad dachy, zanim ruszy, a katedrę i inne wielkie dzieła omija górą. Wysokości budynków zna z tabeli, której
pilnuje test porównujący ją z modelami. Lecące na zachód trzymają się wyżej niż lecące na wschód, więc nie wpadają na siebie.

## D146. Tylko wyraźna zmiana łączy sąsiednie obrazy terenu
Od D137 obrazy terenu, przez których granicę przechodzi zmiana, odsłaniają się razem, żeby nie było widać ostrej krawędzi. Liczyła
się jednak każda zmiana, także trawa wydeptana o ledwo widoczny odcień. W ruchliwym mieście jedna fala pociągała za sobą wszystkie
obrazy w kadrze i po skoku kamery przez kilkanaście sekund malowało się trzy razy więcej niż w becie 5. Teraz łączą się tylko
zmiany, które widać: ogień, drogi, wycinka, zebrane pole, przesunięta granica, ruch ziemi. Powolne zmiany, czyli rosnące drzewa i
wydeptana trawa, czekają na swoją kolej osobno i zbierają się przez 7 sekund zamiast 1,2, bo w każdym obrazie zawsze coś takiego
się dzieje. Test sprawdza oba przypadki, a liczby są w PERFORMANCE.md.

## D147. Spóźniona klatka to poprzedni obraz przesunięty za kamerą
W przelotach nad dużym kontynentem praca nad jedną klatką trwa bez karty graficznej średnio 15 ms, ale co dwudziesta potrzebuje
24, a takie klatki przychodzą seriami. Nie dało się ich już wyraźnie skrócić (profil jest płaski, próby są w PERFORMANCE.md), więc
z 60 klatek zostawało 56. Teraz klatka, która zaczyna się z opóźnieniem większym niż 7 ms, nie rysuje świata od nowa. Bierze ostatni
gotowy obraz, przesuwa go razem z kamerą według odległości każdego kawałka, a na nim rysuje w pełnej ostrości ludzi, zwierzęta,
pojazdy, iskry i interfejs. Zajmuje to 8,7 ms i gra wraca do rytmu.

Zasady: nigdy dwa razy z rzędu; nie przy błyskach, na zrzutach ekranu ani po skoku kamery; nie wtedy, gdy obraz przesuwa się o
więcej niż 64 punkty. Pas wchodzący z brzegu, którego poprzedni obraz nie miał, jest jego lustrzanym przedłużeniem. Taka klatka
niczego po sobie nie zostawia: następna jest co do bitu taka sama, jak gdyby jej nie było (pilnuje tego test), więc obraz się od
tego nie rozmywa. Dziennik `--log` podaje ich udział i czas w polach `glances` i `glance_ms`, żeby pomiary były uczciwe.

Gdy procesor nie nadąża stale, a nie chwilami (w 4K każda klatka trwa 29 ms), lekkich klatek nie ma. Dałyby 39 zamiast 34 na
sekundę, ale na zmianę długie i krótkie, a taki ruch szarpie bardziej niż równy, choć wolniejszy. Granicą jest średnia praca
większa o 40 % niż czas klatki.

## D148. Grunt z bliska ma źdźbła i ziarna
Krytyk piątej rundy zauważył, że tuż przed kamerą ziemia jest rozmyta: łagodne plamy koloru bez niczego drobnego. Doszedł więc
drugi, gęsty wzór 256 × 256: w jednym kanale źdźbła, w drugim ziarna piasku i kamyki. Powtarza się co 1,9 kratki, a z daleka
znika w średniej, więc nie widać rastra. Każda powierzchnia bierze z niego coś innego: łąka źdźbła, ściółka jedno i drugie, pole i
polna droga ziarna, bruk i skała tylko trochę. Fugi bruku są z bliska ostrzejsze. Karta graficzna czyta ten sam wzór z wolnych
kanałów tekstury fal, bo limit szesnastu tekstur jest już wykorzystany. Malowanie najdokładniejszych obrazów terenu trwa o 4 %
dłużej, pozostałych tyle samo.

## D149. Wieloryby i delfiny
Otwarte morze było puste i to też wytknął krytyk. Teraz po głębokiej wodzie pływają stada wielorybów, a po płytszej delfiny.
Wynurzają się co 50 sekund na kilka oddechów: najpierw głowa i fontanna pary, potem grzbiet, na końcu ogon w górze. Co czwarty czy
piąty wieloryb zamiast nurkować wyskakuje z wody. Delfiny skaczą cały czas.

Symulacja nic o nich nie wie, tak jak o ptakach: gdzie są, wynika z samego zegara obrazu. Nie da się na nie polować, a zapis
świata ich nie zawiera. Omijają mielizny, lód, statki i skażoną wodę. Ciało wygięte jest po łuku i obraca się wokół punktu pod
powierzchnią, więc jeden prosty ruch daje całe wynurzenie. Obserwator pokazuje je mniej więcej co pięć minut i płynie razem ze
stadem, aż ogony znikną pod wodą. Z bliska słychać oddech.

Przy okazji na głębinie pojawiły się szerokie jaśniejsze i ciemniejsze płaty, a na karcie graficznej równe białe plamki piany
zamieniły się w cienkie grzywy, które wiatr goni pasmami.

Oddech stada liczy osobny zegar, który nigdy nie biegnie szybciej niż w rzeczywistości. Przy 5× i 10× wieloryb dalej płynie
spokojnie, zamiast podskakiwać jak korek.

## D150. Most prowadzi od suchego brzegu do suchego brzegu
Krytyk szóstej rundy znalazł mosty, które kończyły się w wodzie, przed brzegiem albo wracały na ten sam. Przyczyny były dwie.
Symulacja liczyła płytką wodę za brzeg, a obraz rysował przęsła z kratek, choć narysowany brzeg biegnie między nimi po łuku. Teraz
przez każdą wodę głębszą niż 2 cm prowadzi most, także przez strumień, a obraz szuka suchego gruntu tam, gdzie rysuje go ziemia.
Dziesięć światów przeliczonych testem `count_the_bridges` nie ma ani jednego mostu bez brzegu.

Drogi nie biegną już korytem strumienia: osada przekłada taki odcinek na brzeg, a kładki, do których nic nie prowadzi, znikają.
Droga obok wody dostaje własny nasyp. Kładka łączy też brzegi na ukos i tak samo chodzą po niej wszyscy.

## D151. Tory i mury ustępują sobie miejsca
Pociągi przejeżdżały przez mury miast. Mur nie staje już bliżej niż 1,10 kratki od torów, a tam, gdzie linia go przecina, stoi
brama z łukiem, pod którą mieści się komin parowozu. Wiadukt przechodzi nad murem. Bramy powstają tam, gdzie ulica naprawdę
wychodzi z miasta. Na przejeździe droga wspina się rampą na nasyp i schodzi po drugiej stronie.

Na zboczach stromszych niż 1,0 muru się nie buduje, bo rozpadał się tam na pojedyncze płyty. Skalne garby, które obraz dodaje na
nagiej skale, znikają tam, gdzie ktoś coś postawił.

## D152. Część budynku istnieje dopiero wtedy, gdy budowa do niej doszła
Niedokończony budynek był wyższym budynkiem przyciętym z góry, więc wszystko nad linią budowy leżało na niej płasko. Najgorzej
wyglądał sterowiec: jego poszycie leżało na ziemi jak dywan. Teraz każda połączona część modelu pojawia się, gdy linia dojdzie do
jej podstawy, a poszycie sterowca przybywa odcinek po odcinku. Sterowiec zaczyna się budować tylko na suchym, wolnym i równym
miejscu, a drzewa nie rosną przez ściany i place budowy.

## D153. Ludzie i zwierzęta w wodzie
Rozbitek na mieliźnie stał tam latami, bo wracać miał pieszo, a dookoła było głęboko. Teraz płynie do brzegu. Oddział nie walczy
w rzece: każdy szuka miejsca na suchym albo na moście, a dowódca nie prowadzi ludzi w nurt. Łodzi nikt nie spuszcza na wodę obok
mostu. Zwierzę odpoczywa tylko na suchym, przed głęboką wodą się zatrzymuje, a ścigane ucieka wzdłuż brzegu.

Pływający ma pianę przy ramionach i słaby ślad za sobą zamiast białej obręczy. Zwierzę zanurza się do połowy ciała.

## D154. Piana płynie z prądem
Bez karty graficznej piana na bystrzu była szarą plamą. Składa się teraz z pasm i nitek ciągnących się z nurtem, tak samo w obu
sposobach rysowania. Barwy miesza się tak, jak widzi je oko, a nie w liczbach ekranu, dlatego piana jest biała. Koniec fali
przybrzeżnej zostaje poszarpany i twardy: miękkie przejście rysowało cienkie białe linie.

## D155. Znacznik, który wygląda jak przycisk, jest przyciskiem
Okrągłe znaki bitew i uchodźców nic nie robiły. Pokazują teraz, kto idzie i dokąd, a kliknięcie prowadzi kamerę na miejsce. Tak
samo działa z daleka nazwa miasta. Przewinięta karta zachowuje u góry nazwę i przycisk zamykania, a karta państwa rozwija opis
wszystkich poznanych wynalazków.

## D156. Kolory rzeczy, które odeszły, są zapominane
Gra bez karty pamięta przez kilka klatek kolory narysowanych rzeczy. Tych, które zniknęły z kadru, nie zwalniała i w pięciogodzinnym
teście bety 6 przybywało przez to 12 MB na godzinę. Teraz miejsce odzyskuje się po kilku obrazach. Pilnuje tego test.
Spóźniona klatka (D147) bierze kolory takie, jakie są, i nie odświeża ich.

## D157. Każda katastrofa zostawia ślad
Jedno kliknięcie największej powodzi znikało po 2–6 sekundach i nie ruszało domów. Teraz woda napływa jeszcze przez 5–9 sekund,
więc na sześć miast w teście ślady nosi 109 ze 170 domów, a woda stoi średnio 17 sekund. W zagłębieniach zostaje staw. Czarna mgła
jest gęstsza, wyższa i szersza, bo wcześniej zabijała pięćdziesiąt osób, wyglądając jak cień. Spadający sterowiec uszkadza i
podpala także domy obok, a nie tylko te pod kadłubem. Budynek pali się prawie dwa razy dłużej niż trawa.

## D158. Garstka ludzi to nie państwo
Na mapie zostawały „państwa” z dwiema czy trzema osobami. Państwo starsze niż 20 lat, w którym żyje mniej niż 10 osób, prosi teraz
o opiekę sąsiada, któremu najbardziej ufa, a najchętniej własny lud. Nowe osady gracza mają więc czas urosnąć.

Kto przyszedł sojusznikowi z pomocą, kończy walkę razem z wojną, do której dołączył. Wcześniej takie wojny ciągnęły się osobno
przez lata i po dwóch stuleciach trwało ich kilkanaście naraz. Kronika nie pisze o nich, bo pisze o wojnie głównej, dlatego
Pojednanie kończyło sześć wojen, a zapisany był jeden pokój.

## D159. Podpis obserwatora przychodzi w połowie lotu
Krytyk uznał, że połowa ujęć nie ma podpisu: to były przeloty, bo podpis zjawiał się dopiero na miejscu. Teraz pojawia się w
połowie drogi. Ujęcia tuż przy krawędzi makiety są rzadsze, bo pół obrazu zajmuje tam rama.

## D160: Nikt nie spotyka się w potoku
W mieście, którego środek przecina strumień, mieszkańcy zbierali się w samym nurcie. Dla symulacji siedem centymetrów wody było
jeszcze suchym miejscem, a na obrazie wyglądało jak staw pełen ludzi. Przez taki potok wolno przejść, ale postój, spotkanie i
nocleg wymagają ziemi, na której wody nie widać. Gdy środek miasta jest mokry, ludzie schodzą się przy najbliższym domu.

## D161: Testy nie mogą zależeć od szczęścia
Po tej zmianie padły cztery testy statystyczne. Puściłem je w starej i nowej wersji przy dziewięciu różnych losowaniach: padały w
obu, więc winne były zbyt małe próby, a nie zmiana. Zamiast poluzować progi, powiększyłem próby: cztery ludy porównuję na ośmiu
mapach zamiast trzech, bitwy liczę dłużej, jeśli było ich mało, a ruiny po bombie także łącznie z siedmiu miast. Test ratusza pyta
teraz o to, co naprawdę obowiązuje: osada powyżej dwunastu osób, która go straciła, odbudowuje go. Przy okazji wyszło, że bomba
atomowa zostawiała w zasięgu ponad połowę domów, więc jej fala uderza o połowę mocniej.

## D162: W potoku moczy się najwyżej kostki
Strumień głęboki na cztery setne komórki kosztował tyle co suchy grunt, więc ludzie chodzili jego dnem, a obraz kopie każdemu
potokowi koryto na dwadzieścia setnych, bo inaczej nikt by go nie zauważył. Razem wyglądało to jak tłum stojący po pas w wodzie.
Brodzenie kosztuje teraz od pierwszej widocznej wody, kto nie ma nic do roboty, wychodzi na brzeg, a stopy zanurzają się tak, jak
głęboka jest woda w świecie, nie na obrazie. Chodzących po wodzie jest o 30 % mniej (0,31 → 0,22 % wszystkich chwil).

## D163: Brama prowadzi dokądś
Bramy stawały tam, gdzie mur przecina drogę, a co 34 kawałki także bez drogi, czasem prosto nad rzeką. Teraz przed bramą musi być
kilka kroków suchej ziemi albo most, a przy przyczółku mostu brama ma pierwszeństwo przed wieżą. Stare mury poprawiają się same:
bramę nad wodą się zamurowuje, a tam, gdzie mur stanął na końcu mostu, wybija się nową. Kawałek muru krótszy niż pięć części staje
tylko wtedy, gdy łączy się z tym, co już stoi. Mur i peron trzymają się od siebie z daleka, a gruzy znikają z torów. W czterech
światach z murami po trzech latach: bramy nad wodą 9 → 0, mosty kończące się w murze 19 → 7. Trzy z tych
siedmiu obejrzałem na planie: przylegają do końca muru i da się z nich zejść.

## D164: Podniesiony ląd ma stok
Moc „Podnieś ląd” robiła z morza iglice, bo każde przytrzymanie dodawało wysokość tylko pod kursorem. Teraz nowy ląd osuwa się, gdy
robi się stromszy niż 1,05 na komórkę, a jego wysokość ogranicza szerokość podstawy: większy pędzel daje większą górę. Stare klify
ustępują powoli. Drzewa nie zapuszczają korzeni w pionowej ścianie, kamień łamie się u stóp urwiska, a nie w jego ścianie, a droga
po stromiźnie kosztuje więcej. Dom pęka wcześniej, kiedy ziemia pod nim właśnie się rusza, bo łagodniejszy stok nie rozrywałby go
już wcale.

## D165: Kalendarz się nie cofa
Ziemia maluje się z wyprzedzeniem, na porę, która będzie, gdy obraz się skończy. Po przejściu z 10× na 1× świat nie dobiegał do tej
pory i data wraz ze śniegiem wracała o kwartał. Teraz pokazana pora roku czeka, aż świat ją dogoni, a wyprzedzenie nie przekracza
jednej ósmej roku.

## D166: Miasto nie przechodzi z rąk do rąk
Armie wybierały najbliższe miasto wroga, czyli zwykle to, które właśnie straciły. Po zdobyciu miasto ma trzy lata spokoju, a przez
dwanaście jest gorszym celem niż inne. W trzech późnych światach przez 60 lat miasta wracały w ciągu ośmiu lat 12 razy zamiast 34,
przy podobnej liczbie podbojów (172 i 183). Państwo poniżej dwunastu osób szuka opieki już po dziesięciu latach.

## D167: Ciemniejsza noc, mocniejsze lampy
Księżyc oświetlał miasto prawie tak samo jak lampy. Światło nocy jest słabsze o około jedną czwartą, okna świecą o połowę, a
latarnie o trzy czwarte mocniej, a ich kręgi są mniejsze, więc widać, gdzie ktoś mieszka.

## D168: Suche stopy, tym razem od przyczyny
Runda 8 znalazła ludzi i zwierzęta w wodzie mimo D160 i D162. Podniesienie kosztu brodzenia nie mogło pomóc, bo ludzie nie szli na
skróty, tylko do celu, który sam był mokry: drzwi domów otwierały się na staw, cele pracy i spacerów wypadały w wodzie, a ścieżka
ścinała róg obok mostu. Teraz drzwi wybierają suchą stronę, cel w wodzie przesuwa się na najbliższy suchy brzeg po tej samej
stronie rzeki, a róg wolno ściąć tylko po suchym. Do wody wchodzi, kto ma tam coś do zrobienia: rybak (w łodzi, gdy jest głęboko),
pływak, gaszący pożar. Zwierzęta pasą się do brzegu, pić podchodzą na skraj, a w głębszą wodę uciekają tylko przed śmiercią.
W pięciu światach w widocznej wodzie jest 0,04–0,09 % ludzi zamiast 0,34–0,55 %, a zwierząt 0,01–0,31 % zamiast 0,76–1,67 %. Pilnuje
tego test, który na poprzedniej wersji nie przechodzi.
Skutek uboczny wyłapał stary test mostów: miasto stawia kładkę tam, gdzie wielu brodzi, a gdy prawie nikt nie brodzi, kładek było o
40 % mniej. Brodzący liczy się teraz mocniej (14 zamiast 4). W 24 światach po 90 latach mostów jest tyle co dawniej (1,41 pola na sto
osób), a ludzi w wodzie mniej niż przy innych wagach.

## D169: Brama tam, gdzie kończy się droga z mostu
Miarka z D163 pytała, czy most dotyka muru, a nie widziała mostów, od których droga szła jeszcze krok lub dwa i dopiero wtedy
kończyła się na murze. Przyczółek liczy się teraz razem z tym kawałkiem drogi. Wolny koniec muru dostaje wieżę, więc nic nie urywa
się w pół cegły. Według ostrzejszej miarki mostów w mur jest po czterech latach 10 zamiast 26 w czterech światach.
Cztery z tych dziesięciu obejrzałem na zdjęciach: jeden ma bramę tuż obok, a trzy kończą się na brzegu pod murem, bez bramy w
pobliżu. Miarka pokazuje też cztery bramy nad wodą. Obejrzałem trzy i każda stoi przy moście. Resztę zostawiam: to stare mury, a
dalsze przesuwanie bram groziłoby tym, że popsują się dobre.

## D170: Strome zbocze nie jest polem ani fundamentem
Pole, którego ponad jedna trzecia leży na zboczu stromszym niż najbardziej stromy taras Skarnów, zostaje porzucone. Mur, wieża i brama
na ziemi, która rusza się pod mocą, pękają tak samo jak domy; dotąd były z tego wyłączone. Państwo, które po trzydziestu latach ma
mniej niż dwadzieścia osób, szuka opieki u sąsiada, tak jak dotąd garstka poniżej dwunastu po dziesięciu latach. Próg dwudziestu osób
od dziesiątego roku okazał się za ostry: w małych światach zostawało 5,8 państwa zamiast 6,9, a wojen było mniej.

## D171: Każdy świat ma własne miejsca na autozapis
Autozapisy rozróżniała tylko nazwa świata, więc dwa światy o tej samej nazwie wymieniały się tymi samymi trzema plikami i jeden mógł
skasować drugi. Nazwa pliku zawiera teraz także ziarno świata. Starsze autozapisy zostają na liście i nic ich nie nadpisze.

## D172: Peron nad wodą, straty po wstrząsie, większa próba
Pełne testy po rundzie 8 pokazały dwa prawdziwe błędy. Dworzec koło wody miał tor niżej niż ziemia, której nie wolno tam wykopać, bo
woda wlałaby się do środka, więc na końcu peronu zostawał pagórek. Teraz tor na takiej stacji leży wyżej. Drugi: dom, który osunął się
chwilę po trzęsieniu albo przez moc „Podnieś ląd”, nie trafiał do żadnego rachunku strat; teraz kronika go liczy.
Test trzęsienia ziemi sprawdzał dwanaście miast i uznał, że za dużo z nich wymiera. Na 96 miastach wymarły 4 w nowej i 2 w starej
wersji, a trzy z tych czterech były akurat na jego liście. Zgodnie z D161 test sprawdza teraz 24 miasta lub więcej, z tą samą granicą
(najwyżej co szóste).

## D173: Rozbitkowie wracają łodzią
W świeżym świecie, przygotowanym dla rundy 9, kilkanaście osób z ośmiu miast leżało latami na mieliźnie przy zatopionej osadzie. Do
domu można było iść albo płynąć wpław najwyżej czternaście komórek, a dalej nie prowadziło nic. Kto nie ma innej drogi, wraca teraz
łodzią. Przy okazji: miasto, któremu z muru zostało mniej niż czternaście części, przestawało go pilnować, więc resztki stały
zawsze. Teraz sprząta je każde miasto. Oddział wojska nie ustawia się już na torze przed nadjeżdżającym pociągiem, a sterowiec nie
cumuje nad kałużą.

## D174: Kronika pisze o właściwym mieście
Tornado, które zabrało miastu dwa domy i poszło dalej, trafiało do kroniki pod nazwą sąsiada, bo o stratach opowiadało dopiero od
trzech. Teraz wystarczą dwie. Test tornada liczył też domy, które miasto porzuciło z innych powodów w ciągu dwóch i pół roku, więc
liczy teraz zaraz po przejściu leja. Test pokoleń zbiera wyniki z trzech światów zamiast z jednego, z progami trzy razy wyższymi, a
test kolei szuka pasujących miast w czternastu światach zamiast w siedmiu. Kolej da się dziś poprowadzić między 22 % par miast,
przedtem między 19 %.

## D175: Suchy brzeg także na obrazie, jedna brama zamiast dwóch i dom, który nie stoi w jeziorze
Przez cztery rundy krytycy widzieli ludzi w wodzie, a mój pomiar mówił, że prawie nikogo tam nie ma. Obie strony miały rację:
pytałem symulację, a nie obraz. Rysunek zaokrąglał brzegi i zalewał suche komórki obok wody, więc wąski pas ziemi między dwoma
potokami znikał razem z ludźmi, którzy na nim stali. Nowy pomiar pyta o to, co widać: w wodzie stało na obrazie 0,45–0,80 % ludzi
i do 3,4 % zwierząt. Brzeg kończy się teraz tam, gdzie mokre komórki, i zostaje 0,12–0,15 % ludzi oraz 0,3–0,55 % zwierząt. Test
sprawdza pięć światów: żadna sucha komórka nie jest narysowana pod wodą, a każdy potok nadal widać.

Mury: brama staje na wprost drogi, dwie bramy obok siebie łączą się w jedną, a koniec muru dostaje wieżę także wtedy, gdy blisko stoi inna. Po sześciu
latach w pięciu światach par bram jest 9 zamiast 26, a luźnych końców 52 zamiast 117. Mostów, które trafiają w mur, nie ubyło: jest
ich 19, a było 15. Zostaje to w znanych wadach.

Poza kopalnią i przystanią nic nie stoi na stałe w wodzie, a budowle pękają na zboczu trochę wcześniej niż dotąd. Dwa pola obok
siebie nigdy nie mają tego samego numeru, bo wyglądały wtedy jak jedno, dojrzałe tylko w połowie. To był rzadki przypadek, 10 na
2254 pary w trzech światach. Częstsza przyczyna prostych krawędzi, czyli kawałki ziemi malowane w różnym czasie, zostaje.

Nowe wieże odsłoniły błąd sterowców: gdy statek był w drodze, w jego miejscu cumowania mogła stanąć wieża, a on i tak nad nią
zawisał. Szuka teraz innego miejsca. Test pamięci osady brał jedno miasto i przewracał się, gdy w ciągu 25 lat trafiła je jeszcze
wojna. Bierze teraz dwanaście światów i sprawdza zapominanie tam, gdzie nie przyszło nowe nieszczęście.

Kronika odróżnia pierwszą osadę ludu od następnych przybyszy. Obserwator pokazuje w młodym świecie budowy i pracę w polu, rzadziej
wieloryby i małe potyczki, a wojsko we własnym mieście nie nazywa się już najeźdźcami.

## D176: Wymarły lud wraca także na pełny kontynent
W jednym z 24 światów serii Skarnowie przez trzy wieki mieli jedno słabe miasto, wymarli około roku 375 i do roku 1000 nie wrócili,
choć przełącznik „Wymarłe ludy mogą kiedyś przypłynąć zza morza” był włączony. Przybysze szukali miejsca, od którego do najbliższej
osady jest co najmniej 40 pól, a na gęsto zasiedlonym kontynencie takiego nie ma. Teraz wystarcza im skrawek niczyjej ziemi, 20 pól od
sąsiadów. Pustka nadal ma pierwszeństwo, a początek świata się nie zmienił.

## D177: Potoki, place budowy i pola po rundzie 10
- **Potok to potok, choćby płytki.** Suche brzegi z D175 poszarpały wąskie strugi: gdzie woda miała kilka centymetrów, obraz pokazywał
  ląd. Komórka z nurtem jest teraz zawsze mokra, a struga płynąca na ukos nie przerywa się na rogach komórek. Odwrotnie działa to na
  środku rzeki, gdzie cienka ława żwiru zostaje w jednym kawałku, a nie w czterech kwadratowych plamkach.
- **Przez potok nie skacze się na ukos.** Przejście między dwiema mokrymi komórkami na skos nic nie kosztowało, więc ludzie brodzili w
  środku miasta obok mostu. Teraz idą mostem albo wydeptują bród, przy którym powstaje kładka.
- **Buduje się tam, dokąd da się dojść.** Osada mierzyła odległość w linii prostej, więc wybierała też plac za rzeką, a budowniczowie
  wracali z połowy drogi. W jednym świecie dom stał na 2 % przez trzydzieści lat. Teraz miejsce na budynek i pole liczy się krokami po
  lądzie. Poza zasięgiem jest 0 z 941 placów, wcześniej było 12.
- **Kawałek muru, który stoi sam, ma co najmniej 8 części.** Samotna brama z wieżami na cyplu nikogo nie broniła. Pierwsza wersja tej
  reguły liczyła tak każdy kawałek, także między domami, i niektóre miasta rozbierały przez nią cały mur. Wykrył to test. Kawałek, który
  ma ciąg dalszy bliżej niż 4 pola, wystarczy teraz jak dawniej od 5 części.
- **Pole dojrzewa na obrazie w całości.** Bez karty graficznej każdy kawałek ziemi maluje się we własnym czasie, więc na polu bywały
  prostokąty w dwóch kolorach. Wzrost zboża czeka teraz na wspólną chwilę co 5 sekund. Żniwa widać od razu. Karta rysuje pola jak dotąd.
- **Obserwator zdejmuje nakładkę mapy** i oddaje ją po wyjściu, a nowy albo wczytany świat zaczyna bez nakładki. Do bitwy potrzeba dwóch
  stron, do plądrowania domów, a do pracy w polu pola.
- **Nie powołuje się kogoś, kto dopiero wraca z daleka.** Wędrowcy stawali w drodze do domu, bo państwo wzywało ich do armii 150 pól
  dalej. Przestojów jest najwyżej 63 kroki zamiast 193.
- **Kolumna zbiera się na bezpiecznej ziemi.** Uchodźcy spod bomby ustawiali się tak, że ogon kolumny stał w kraterze. Zbiórka rusza
  teraz kawałek dalej. W kraterze stoi 1 na 19 994 sprawdzeń, a było 84 na 13 098.
- **Nowe jezioro zabiera wszystkie domy w ciągu roku.** Osada sprawdzała dotąd po jednym wylosowanym budynku, więc w większym mieście
  dom stał na dnie jeziora ponad dwanaście lat.
- **Dom, który rozdarty grunt zawali jeszcze w czasie trzęsienia, należy do trzęsienia.** Kronika gubiła takie pojedyncze domy.
## D178: Mury, które naprawdę zamykają, i reszta poprawek po rundzie 11
- **Przez mur nikt nie przechodzi.** Ścieżki liczyły mur jak zwykłą przeszkodę na jednej komórce, więc dało się przejść na ukos między
  dwiema częściami. W świecie `gory` było 1974 takich przejść w roku, jest 215, a ruch przez bramy wzrósł z 905 do 2673. Zostają miejsca,
  gdzie ludzie się wspinają.
- **Brama powstaje tam, gdzie mur przeciął ulicę albo gdzie ludzie się wspinają,** a żadna nie otwiera się nad urwiskiem. Bram jest przez
  to mniej więcej dwa razy tyle co dawniej.
- **Jeden dotyk ognia zabiera domy.** Dom, na który spadnie ogień z nieba, pali się od ściany do ściany. Wcześniej sąsiedzi gasili go,
  zanim coś się stało. Jedno kliknięcie w środku osady zabiera teraz od 0,2 do 3,2 domu, zależnie od rozmiaru i materiału.
- **Mała i średnia powódź są silniejsze,** największa zostaje jak była. Silniejsza największa nie spływała w minutę, co wykrył test.
- **Wszystkie pola zmieniają się na obrazie razem.** Bez karty graficznej przy szybkim czasie sąsiednie kawałki ziemi pokazywały różne
  miesiące. Zmiany czekają teraz na wspólne nowe światło. Niezgodnych kawałków jest 1 zamiast 407 w półtorej minuty, a klatek tyle samo.
- **Niezebrane zboże zimą więdnie,** zamiast stać złote w śniegu.
- **Podpis obserwatora odświeża się z każdym krokiem,** więc „w budowie” znika, gdy dom jest gotowy, a o spotkaniu ludów mówi się dopiero
  wtedy, gdy widać oba.
- **Nie buduje się na skażonej ziemi,** na której ludzie chorują.
- **Sterowiec rozgląda się na całą swoją szerokość.** Wypatrywał przeszkód co dwa pola w jednej linii i raz zahaczył o róg ratusza na
  szczycie wzgórza. Wykrył to istniejący test.
- **Na tym koniec ulepszeń przed 1.0.0** (decyzja zamawiającego). Po rundzie 12 naprawiam tylko poważne błędy, a resztę zapisuję w znanych
  wadach.

## D179: Porzucony świat trafia do autozapisów
- „Wczytaj świat” i „Nowy świat” w trakcie gry zostawiały bieżący świat bez zapisu i bez pytania. Świat młodszy niż pierwszy autozapis
  przepadał cały. To jedyny poważny błąd z rundy 12. Teraz gra najpierw zapisuje stary świat, tak jak przy powrocie do tytułu, także
  wtedy, gdy autozapis jest wyłączony.
- Zapis zamiast pytania: okno „czy na pewno?” przeszkadza za każdym razem, a zapis nie przeszkadza nigdy.
- Autozapisy wymieniają się w trzech miejscach. Plik, który gracz właśnie otwiera, jest z tej kolejki wyłączony, więc porzucony świat
  nie nadpisze tego wczytywanego.
- Taki zapis nie ma miniatury, tylko znak globusa. Obrazek wymagałby czekania na kolejną klatkę.

## D180: Podpis obserwatora wraca, gdy ogień wraca
- Test w chmurze (macOS) pokazał podpis „Po pożarze” przy płonącym domu. Podpis zmieniał się raz, gdy ogień zgasł, i nie wracał, jeśli w
  ciągu następnych trzech sekund obok zajął się kolejny dom. Teraz obserwator pamięta, co się skończyło, i oddaje dawny podpis.
  To samo dotyczy bitwy.
- To nie jest ulepszenie, tylko naprawa niezdanego testu. Test jest teraz ostrzejszy: co drugi raz podpala to samo miejsce ponownie. Bez
  poprawki znalazł 64 nieprawdziwe podpisy, z nią w pięciu przebiegach ani jednego.
