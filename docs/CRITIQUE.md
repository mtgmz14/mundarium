# Rundy samokrytyki

Każdą rundę prowadzi osobny subagent, który nie widział kodu ani dokumentacji. Dostaje gotową grę, zapisane światy,
narzędzie do klikania i robienia zdjęć oraz kryteria ze zlecenia. Gra jak wymagający gracz i oddaje listę najgorszych
rzeczy ze zdjęciami i sposobem powtórzenia. Potem naprawiam, sprawdzam na zdjęciach i liczbach, a następna runda
zaczyna się od ponownego sprawdzenia tego, co było zgłoszone.

## Runda 1 (24 grudnia 2026, wersja między beta 2 a beta 3)

Około 2,5 godziny gry, własny świat do roku 295, dwa dostarczone zapisy i nowe światy z innych ziaren. Bez awarii.
Dobre: widok osad z bliska i całej mapy z daleka, cztery różne kultury, katastrofy i ich skutki, oddziaływanie mocy na
siebie, wojny z powodami, kompletny i czytelny interfejs.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Ziemia składa się z prostokątów pamiętających inną porę dnia i roku | Światło i pora roku zmieniają się na wszystkich widocznych obrazach ziemi razem, także po uderzeniu meteorytu (D51) |
| 2 | poważny | Z większej odległości ludzie, zwierzęta i wojska zamieniają się w kolorowe prostokąty | Z daleka widać małe obrazki malowane z tych samych modeli, w kilku wielkościach i ustawieniach (D43), a cały obraz jest tkany w pełnej ostrości (D44) |
| 3 | średni | Podpis obserwatora nie zgadza się z tym, co widać (9 z 40 kadrów); bitwa niewidoczna pod drzewami | Podpis pojawia się na miejscu i tylko wtedy, gdy zdarzenie trwa i jest w kadrze (D41). Drzewa na linii wzroku maleją, kamera omija wzgórza (D48), a oddziały niosą nocą pochodnie (D49) |
| 4 | średni | Zaraza i drapieżniki prawie bez skutków (529 chorych, 12 zgonów) | Zaraza zabija, dopóki nie ma medycyny, a wilki i niedźwiedzie atakują samotnych. Pilnują tego testy `a_plague_is_deadly_until_medicine_is_known` i `a_pack_is_a_danger_to_people` |
| 5 | średni | Pierwsze 25 lat świata jest puste | Zwiadowcy, pierwsze spotkania ludów, podpatrzone rzemiosło (D39). Pierwsze spotkania wypadają w latach 1–11, pierwsze starcia 11–14 |
| 6 | średni | Wielki świat (12,7 tys. osób) nie trzyma 60 FPS na procesorze, ostrość stale na minimum | Tkanie obrazu zamiast zmniejszonej ostrości (D44–D46), szybsze rzeczy z daleka, a kraj nie puchnie już do kilkunastu tysięcy (D63). Przy 6,2 tys. osób 57–60 kl./s w pełnej ostrości |
| 7 | średni | Jesienny las na początku zimy robi się na chwilę zielony | Drzewa zmieniają się razem z ziemią, a liście najpierw żółkną, potem opadają |
| 8 | średni | Woda ucięta ścianą w kraterze, tafle na skałach, dom wiszący na stromej ścianie ze stanem 100% | Rzeki trzymają się terenu: tworzą jeziora albo szukają nowego koryta (D47). Dom na osuniętym gruncie się wali, co sprawdza test `a_house_falls_when_the_ground_under_it_is_torn` |
| 9 | średni | Kamera wchodzi do wnętrza góry | Kamera zna najwyższy punkt pod sobą także wtedy, gdy góra rośnie między klatkami (D48) |
| 10 | średni | Kronika podaje nieprawdziwe powody: wulkan po meteorycie, „ze starości” w wieku 28 lat | Wpis bierze powód z miejsca w symulacji, które zdarzenie wywołało (D40) |
| – | drobny | Samouczek nie zalicza kliknięcia w nazwę osady | Zalicza |
| – | drobny | W oknie 480×270 karta zasłania pasek mocy, a menu jest ucięte | Skala interfejsu zależy od okna (D56) |
| – | drobny | Pięć łask wygląda prawie tak samo | Każda łaska i klątwa ma własny wygląd i dźwięk (D57) |
| – | drobny | Ludzie brodzą środkiem rzeki | Osady kładą kładki, a droga omija wodę (D54). W wodzie jest 0,5–1,2 % ludzi, głównie rybacy |
| – | drobny | Kronika otwiera się na starym przewinięciu | Otwiera się na najnowszym wpisie, tak samo lista zapisów |
| – | drobny | O wielkim tornadzie w mieście kronika milczy, szkody są znikome | Wielkie tornado burzy 22–31 budynków, a kronika podaje nazwę osady (D64) |
| – | drobny | Ponad połowa wielkiego miasta to zbieracze, wyrobów prawie nie ma | Pola są naprawdę zbierane, a rzemiosło ma ręce do pracy (D60) |
| – | drobny | Jelenie z daleka przypominają długoszyje dinozaury | Każdy gatunek ma własną sylwetkę i sierść (D58) |

Sam znalazłem i naprawiłem przy tym jeszcze: płatki śniegu w lecie, dachy białe przy gołej ziemi, przepalone południe na
stepie, mury w oderwanych kawałkach (D59), trzy takie same wpisy o uchodźcach z jednego miejsca, bezdomnych śpiących na rynku
(D61), prawie czarne lasy w cieniu gór (D62), płaskie pasiaste ruiny i domy znikające po zawaleniu bez śladu (D65), a po
bombie atomowej ludzi na pogawędkach w skażonym kraterze.

## Runda 2 (25 grudnia 2026, wersja między beta 2 a beta 3)

Nowy krytyk, cztery światy z lat 45–330, własne światy do 128 lat, 100 zdjęć jako dowody. Z uwag z rundy 1 uznał za
naprawione: postacie z daleka, zarazę i drapieżniki, zielony las zimą, kamerę w górze, łaski, okno 480×270, kronikę
tornada, zawody i jelenie. Reszta wróciła na listę.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Gra zawiesza się przy wczytaniu świata z listy | Miejsca na obrazy ziemi zostawały zajęte przez poprzedni świat, a gra czekała na wolne bez końca. Wczytanie zwalnia je teraz wszystkie |
| 2 | poważny | Ziemia i woda zmieniają się prostokątami: loty obserwatora, wulkan, powódź, 4K | Stare światło tylko tam, gdzie pasuje (D68), zmiany terenu falami (D70), fala tylko w całości i malowana co do pola (D83) |
| 3 | średni | Ustawienia nie przetrwały ponownego uruchomienia | Start z `--cpu` lub `--gpu` nie wyłącza już zapisu ustawień |
| 4 | średni | Późny świat stoi: od roku 228 nic nowego, w kółko te same miasta | Wieki klimatu i susze (D73), wielkie dzieła (D74), kruszenie się starych państw, łupieżcy zawracają (D75), miasta znów budują (D84) |
| 5 | średni | Cichy początek, „Klęski: często” niewiele daje | Pierwsze razy i progi wzrostu w kronice (D71), klęski częściej i tam, gdzie mieszkają ludzie (D73) |
| 6 | średni | Kronika i mieszkańcy nie reagują: 52 zabitych bez wpisu, głód bez ofiar | Liczenie strat, żałoba osady (D71), głód, który naprawdę zabija (D72) |
| 7 | średni | Obraz w ruchu: siatka, rozmazane krawędzie, choinki jak papierowe piramidy, wypalony śnieg | Poprawki tkania (D82), śnieg z odcieniami (D68) |
| 8 | średni | Obserwator przy 5× pokazuje pustą łąkę i stare wydarzenia, śpiących nie widać | Kolumny trzymają się razem, kamera patrzy na ludzi, znak wskazuje osobę, czas zwalnia (D69, D79) |
| 9 | średni | Przystanie na rafach, 13 lat w budowie; bruk po urwisku; tafla wody na stoku | Budowle w zasięgu nóg (D76), źródło na stoku jest strumieniem z białą wodą (D80) |
| 10 | drobne | Nazwy państw na cudzej ziemi, jedno państwo z dwiema nazwami, ucięty kreator w 480×270, dymki na samouczku, ciemne dachy po wczytaniu | Nazwa od ludu rządzącego, na każdym kawałku kraju (D78), przewijany kreator, karta samouczka wyżej, cienie gotowe od razu (D81) |
| – | drobny | Kliknięcie nazwy osady nie zalicza kroku samouczka | Zalicza, sprawdzone na zdjęciu |
| – | drobny | Ludzie po pierś w nurcie, pole na zalanym pasie | W głębokiej wodzie się płynie (D80), pola nie powstają na łachach (D76) |
| – | drobny | Ucieczki z powodu trzęsienia sprzed 21–31 lat | Osada podaje najcięższy żal, który jeszcze pamięta (D71) |

Przy sprawdzaniu znalazłem jeszcze: ogłaszanie tych samych pomników jako ukończonych po raz drugi, twarde ukośne krawędzie
cieni gór (D81), drzwi zastawione sąsiednim domem i przebudowy, które blokowały nowe budowy (D84), pole uprawne pod lawą i
ludzi stojących w wodzie głębszej niż oni sami.

## Runda 3 (25 grudnia 2026, wersja 0.9.0-beta.3)

Nowy krytyk grał 2 godziny i 20 minut w czterech światach z lat 55–350 i w pięciu własnych. Z rundy 2 za naprawione uznał
zawieszenie przy wczytaniu, ustawienia, późny świat, obserwatora, przystanie, nazwy państw, kreator w małym oknie i ucieczki z
dawnych powodów. Prostokąty w obrazie i cichy początek wróciły na listę.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Gdy w kadrze jest krawędź świata, po kilkunastu sekundach pojawiają się prostokąty, pasy i jaskrawe plamy | Trzy błędy światła na procesorze: woda, brzeg tablicy cieni i grzbiety gór (D92). Światło zmienia się teraz raz na sekundę także przy krawędzi, a wcześniej nie zmieniało się wcale |
| 2 | średni | Mapy (klawisz L) w niektórych ujęciach bez kolorów | Ta sama przyczyna. Mapa pojawia się i znika w 0,2 s |
| 3 | średni | Mury w kawałkach i w stosach | Mur widziany ze środka miasta stoi w każdym kierunku raz (D93) |
| 4 | średni | Obraz w ruchu: nieostry teren, siatka punktów w burzy, 48 kl./s przy 7,7 tys. mieszkańców | Błysk kładziony na gotowy obraz (D97). Obok gry krytyka działały moje kompilacje. Na spokojnej maszynie ten sam obserwator ma średnio 57–58 kl./s przy 5,5–8,5 tys. mieszkańców. Rysowanie w połowie rozdzielczości podczas lotu sprawdziłem i odrzuciłem, bo wygląda gorzej |
| 5 | średni | Kronika: 80 ofiar bomby zamiast 180, „wybuch wulkanu” po lancy, lanca bez wpisu | Wszystkie ofiary jednej katastrofy w jednym wpisie, prawdziwa przyczyna, wpis o każdej broni użytej w osadzie (D94) |
| 6 | średni | „Klęski: często”, a przez pierwsze 27 lat nic się nie dzieje | Pierwsze klęski w latach 9–11, a drobne wieści wypełniają ciche lata (D94) |
| 7 | średni | Bruk na urwisku, okręty na plaży, oddział w rzece obok mostu, ratusz w poprzek rzeki | Wszystko na swoim miejscu (D95) |
| 8 | drobny | Kronikę zasypują następstwa tronu | Są drobną wieścią, w kronice bliźniaczego świata jest 168 wpisów zamiast 241 (D94) |
| 9 | drobny | Kałuże jak odłamki, cień pełnej korony pod nagim drzewem, kolorowe punkty na graniach, świecąca ściana morza w nocy | Wszystkie cztery naprawione (D92, D96) |
| 10 | drobny | Komunikaty zasłaniają menu map, puste miniatury, dwa zielone państwa obok siebie, „Jurta” przy murowanym domu, Escape otwiera menu zamiast zdjąć mapę | Naprawione, barwy państw wybierane są tak, żeby się różniły (D96) |
| – | drobny | „Trwa bitwa, 15 osób”, a ludzi nie widać w małym oknie | Bitwa toczyła się w wodzie. Oddziały jej unikają, a w małym oknie kamera podchodzi bliżej |

Przy sprawdzaniu znalazłem jeszcze ludzi, których rzeka odcięła od osady i którzy bez końca szukali drogi do domu (D95), oraz
awarię rysowania, która zamrażała okno zamiast zapisać świat (D92).

## Runda 4 (26 grudnia 2026, wersja 0.9.0-beta.4)

Nowy krytyk grał 2 godziny i 10 minut w pięciu gotowych światach i dwóch własnych, w latach 1–325, z tego 16 minut patrzył na
samego obserwatora. Obejrzał też 34 widoki z karty graficznej. **Poważnych problemów nie znalazł.** Z 30 starych uwag 23 uznał za
naprawione, 6 za naprawione częściowo, a jedną (oddział w rzece obok mostu) widział nadal. Najbliżej poważnych były mury i mosty.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | średni | Mury w kawałkach, w rzece, przez domy, a na skale jak wiszące klocki | Mur szuka drogi wokół domów i wody, idzie wzdłuż stoku i powstaje dopiero, gdy może się zamknąć (D106). Całych murów po 20 latach jest 95 % zamiast 77 % w świecie krytyka i 97 % zamiast 83 % w drugim |
| 2 | średni | Mosty do połowy rzeki, kładki wzdłuż plaż | Most sięga brzegu, z którego prowadzi dalej droga, a wzdłuż wody nikt nie kładzie desek (D107) |
| 3 | średni | W przelotach rozmazany cały obraz | W locie prostszy jest sam grunt, a domy, drzewa i ludzie zachowują ostrość (D112). Płynność nie spadła: 56,8 → 57,4 kl./s w locie |
| 4 | średni | Domy na prawie pionowej skale, róg w powietrzu | Domy wybierają łagodniejsze miejsca i stoją na podmurówkach (D111) |
| 5 | średni | Wielkie miasta żyją ze zbieractwa | Pola idą za potrzebami, a późne miasta mają sady, warsztaty i łodzie rybackie (D109) |
| 6 | drobny | Bruk w płatach, na stromiźnie i pod wodą | Ulica jest linią, a bruk rośnie od środka miasta (D108) |
| 7 | drobny | Miasto z jednej formy, epoki pary nie widać | Sześć domów na lud i epokę, fabryka z kominami i zegarem (D116), dalekie modele zgodne z bliskimi (D117) |
| 8 | drobny | Kwadraty w dymie, para jak rura, mgła jak kałuża, pasy w błysku | Dym, para i mgła mają bryłę, a błysk zakrywa cały obraz naraz (D115) |
| 9 | drobny | Patyki w koronach, zwierzęta jak klocki, drzewo w nurcie | Nowe pnie, korony i zwierzęta z bliska, drzewa stoją na brzegu (D114) |
| 10 | drobny | Ogień na śniegu gaśnie bez słowa, Escape przy liście map, obserwator zabiera kamerę | Gra mówi, dlaczego nic nie płonie. Escape zamyka najpierw listę. Obserwator oddaje miejsce, z którego wziął kamerę, a klawisz działa od razu |

Z drobiazgów w dodatku: granice z kół i barwy państw jak podłoże (D118, D119), słabe światła miast z daleka (D120), podobne nazwy
(D110), puste morze (łodzie rybackie), przystań w wodzie z pomostem wzdłuż plaży (pomost musi teraz kończyć się na głębokiej,
stojącej wodzie, a dom stać na suchym), podpis „Pożar” nad zgaszonym ogniem i zegar o rok za kroniką. Spadek do 48 kl./s przy
całym świecie i 10× miał głębszą przyczynę: ziemia malowała się bez końca i pora roku na niej stała (D121).

Przy sprawdzaniu znalazłem jeszcze, że Yrvenowie powoli znikali przez tysiąc lat (D105), że obserwator patrzył na dachy zamiast na
ludzi (D104) i na stopy wielkich dzieł (D113).

## Runda 5 (26 grudnia 2026, wersja 0.9.0-beta.5)

Nowy krytyk grał 3 godziny i 17 minut: we własnym świecie od pierwszego roku, w pięciu gotowych i w sześciu innych ziarnach.
Policzył urwane mosty i rozsunięte mury na 108 widokach miast, 13 minut patrzył na samego obserwatora i obejrzał ponad 50 ujęć z
karty graficznej. **Poważnych problemów nie znalazł.** Z 36 starych uwag 23 uznał za naprawione, 12 za naprawione częściowo, a
jedną (podobne nazwy osad) widział nadal. Na oba zdania zamawiającego, że grę ciekawie się ogląda bez dotykania i że w każdej
chwili można wejść i coś stworzyć albo zniszczyć, odpowiedział „tak”.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | średni | Mury części miast rozpadają się na zakrętach | Obraz rysuje cały mur jako jedną linię, od wieży do wieży (D129), a sprzątanie resztek nie rozbiera już właściwego muru (D126, D144) |
| 2 | średni | Mosty, kładki i drogi donikąd | Most jest wąski i łączy dwa prawdziwe brzegi, a nieużywana droga znika w całości (D130). W starych zapisach kilka takich miejsc zostaje, dopóki miasto ich nie uprzątnie |
| 3 | średni | Wojsko psuje sceny bitew: chorągwie bez ludzi, jeden żołnierz w drugim, ziemia jasna w nocy | Każdą chorągiew ktoś niesie, a ludzie trzymają odstęp (D131). Światło nocnej bitwy zmalało |
| 4 | średni | Po 200 latach nic nowego, „koleje” bez pokrycia, panel nie mówi, co daje wynalazek | Prawdziwe tory i pociągi (D140), skutki wszystkich wynalazków i ich opis w panelu (D141), a później telegraf, elektryczność i sterowce (D145) |
| 5 | średni | Powolny początek przy 1× | Więcej osad i wcześniejsze wyprawy, a nowy świat może zacząć się po 50 lub 100 latach (D133) |
| 6 | średni | Woda i brzeg miejscami się nie zgadzają | Prąd rzeki gaśnie w morzu, pola kończą się przed wodą (D132), rzeki nie płyną po groblach (D127) |
| 7 | drobny | Widok z bardzo bliska odstaje od reszty | Okrągłe kamienie w rzece, cieńsze krople, gęstsze gałęzie wierzb i lżejszy śnieg na wielkich drzewach. Grunt tuż przy kamerze nadal jest miękki, gdy rysuje go sam procesor |
| 8 | drobny | Domy, zwierzęta i ludzie w złych miejscach | Dom ma wszystkie rogi na suchym gruncie, zwierzęta obchodzą ściany i nie stoją w głębokiej wodzie (D138, D143) |
| 9 | drobny | Stolica z siedmioma mieszkańcami, brak drewna przy kilkudziesięciu drwalach | Stolica idzie za ludźmi (D135), leśnicy sadzą nowe lasy (D134) |
| 10 | drobny | Cztery takie same parowce w równej kratce | Obok nowych statków pływają starsze, a każdy kapitan trzyma własny odstęp i kurs. Z daleka morze nadal jest dość puste |

Z drobiazgów w dodatku: podobne nazwy (D136), kwadratowy ślad na granicy obrazów terenu (D137), żółty kłąb oderwany od grzyba
atomowego, czarny pasek na czarnym tle na liście państw, poręcz w poprzek mostu, hałda węgla jak czarna dziura i dymek zasłaniający
pasek podpowiedzi.
Ząbki na dachach w 4K bez karty graficznej zostają jako znane ograniczenie.

Przy sprawdzaniu znalazłem jeszcze jeziora wysychające po zapadnięciu się brzegu (D127), czarny obraz na wirtualnym Macu (D128),
pola gnijące, zanim ktoś je zebrał (D139), obraz bez cieni po skoku kamery (D142) i niedźwiedzia, który umarł z głodu przed ścianą
domu (D143). Na karcie graficznej w południe odblask słońca zasypywał morze i jeziora białymi plamami. Teraz to miękka poświata z
drobnymi iskrami.

## Runda 6 (27 grudnia 2026, wersja z `main` po becie 6)

Nowy krytyk grał 2 godziny i 20 minut w pięciu światach od roku 70 do 443, obejrzał 289 zdjęć z dowodami i 41 ujęć z karty
graficznej. **Znalazł trzy poważne problemy**, wszystkie w miejscach, w których nowe koleje, stare mosty i mury spotykają się ze
sobą. Z 39 sprawdzonych starych uwag 20 uznał za naprawione, 10 za naprawione częściowo, a 9 widział nadal. Najbardziej podobał mu
się nalot sterowca, moce ze skutkami, ludzie z życiorysami i start po 100 latach.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Pociągi przejeżdżają przez mury | Mur trzyma się z dala od torów, a w miejscu przecięcia stoi brama z łukiem albo wiadukt (D151) |
| 2 | poważny | Mosty, które nie łączą brzegów | Każdy most prowadzi od suchego brzegu do suchego, także na obrazie. W dziesięciu światach policzonych testem nie ma ani jednego błędnego (D150) |
| 3 | poważny | Mury na stokach rozpadają się na płyty | Na zbyt stromym zboczu muru nie ma, a skalne garby znikają spod budowli (D151) |
| 4 | średni | Wojsko, ludzie i bydło w wodzie | Walczą na suchym albo na moście, rozbitkowie płyną do brzegu, zwierzęta odpoczywają na suchym (D153) |
| 5 | średni | Budowany sterowiec leży poszyciem na ziemi | Poszycie przybywa odcinek po odcinku, a miejsce musi być suche i wolne (D152) |
| 6 | średni | Znaczniki bitew i uchodźców nic nie robią | Mówią, kto to jest, i prowadzą na miejsce (D155) |
| 7 | średni | Piana na rzekach jak plama | Pasma i nitki płynące z prądem (D154) |
| 8 | średni | 36–42 kl./s z daleka w świecie z 11,5 tys. mieszkańców, bez karty graficznej | Zostaje jako znane ograniczenie: cel dotyczył 5000 mieszkańców i jest spełniony |
| 9 | średni | Powódź, czarna mgła i spadający sterowiec bez skutków | Powódź wzbiera i niszczy domy, mgła jest gęsta, sterowiec podpala sąsiednie budynki (D157) |
| 10 | średni | Późny świat przestaje się rozwijać | Państwa z kilkoma osobami przyłączają się do sąsiadów, a wojny sojuszników kończą się razem z główną (D158). Wynalazki nadal kończą się około roku 400, a ludność się wyrównuje |

Z drobiazgów: karta państwa opisuje wszystkie wynalazki i po przewinięciu zachowuje nazwę oraz przycisk zamykania, kliknięcie nazwy
miasta z daleka prowadzi do niego, drzewa nie rosną na placach budowy, domy palą się dłużej, pierwsi osadnicy nie mają „narodzin w
roku 1”, a obserwator zapowiada cel już w połowie lotu (D159). Zostają: podobne nazwy przy ponad stu osadach, powtórzone barwy, gdy
państw jest więcej niż 24, i kilka prostych krawędzi bruku oraz zboża.

Przy sprawdzaniu znalazłem jeszcze pamięć rosnącą bez karty graficznej o 12 MB na godzinę (D156) i to, że spóźniona klatka mieszała
na nowo kolory postaci, zamiast oszczędzać czas.

## Runda 7 (1 stycznia 2027, beta 7)

Nowy krytyk grał około 108 minut w pięciu światach z lat 90–468 i w dwóch nowych, obejrzał ponad 35 zdjęć z karty graficznej, 4K i
małe okna. **Nie znalazł poważnych problemów.** Trzy poważne uwagi z rundy 6 uznał za naprawione w całości (pociągi, mosty) albo w
większości (mury na stokach). Chwalił cztery rozpoznawalne kultury, katastrofy ze skutkami, obserwatora i interfejs.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | średni | Ludzie stoją i „śpią” po pas w potokach | Brodzenie kosztuje od pierwszej wody, bezczynni wychodzą na brzeg, a w płytkim potoku mokną tylko kostki (D162) |
| 2 | średni | Bramy otwierają się na rzekę, most kończy się w wieży | Brama musi mieć przed sobą ląd albo most, a przy moście jest zawsze. Stare mury poprawiają się same (D163) |
| 3 | średni | Oderwane kawałki muru na stokach | Krótki kawałek staje tylko przy tym, co już stoi (D163) |
| 4 | średni | Późny świat stoi w miejscu, jedno miasto trzy razy zmienia właściciela | Zdobyte miasto ma spokój, a armie szukają innych celów (D166). Wynalazki nadal kończą się około roku 400 |
| 5 | średni | Rozmyte strome skały, ludzie na pionowych ścianach, iglice z mocy „Podnieś ląd”, las na urwiskach | Nowy ląd ma stok, drzewa i kamieniarze trzymają się z dala od urwisk (D164). Rozmycie skał bez karty graficznej zostaje: lepszy rysunek kosztowałby płynność |
| 6 | drobny | Peron w wieży, trzy dworce obok siebie, ruina na torze | Mur i peron trzymają odstęp, gruzy znikają z torów (D163). Każda linia nadal ma własny dworzec |
| 7 | drobny | Państwo z sześcioma osobami | Szuka opieki wcześniej (D166) |
| 8 | drobny | 40–54 kl./s z daleka przy prędkości 10× w wielkim świecie | Zostaje: przy 1× jest 57–60 |
| 9 | drobny | Jasna noc, słabe lampy | Ciemniejsza noc i mocniejsze światło okien i latarni (D167) |
| 10 | drobny | Dymki mówią dwa razy to samo, panel pamięta przewinięcie, pusty nagłówek „Życie”, dwie etykiety „Turgkul 52” | Wszystko naprawione. Druga etykieta była śladem błędu w rysowaniu: gdy napis wyjeżdżał z pasa ekranu, a reszta pasa stała w miejscu, stary napis zostawał. Test pokazuje ten błąd na starym kodzie |

Poza dziesiątką: kalendarz cofał się po zmianie prędkości z 10× na 1× (D165). Zostają: mały z daleka grzyb atomowy i lej tornada,
biała piana ze średniej odległości i susza, po której przez kilkanaście sekund nic nie widać.

## Runda 8 (1 stycznia 2027, wersja po poprawkach z rundy 7)

Nowy krytyk grał około 87 minut: trzy nowe światy, pięć gotowych, 12 minut obserwatora, 4K i małe okno. Potwierdził naprawę 11 z
wcześniejszych uwag, między innymi iglic, peronów w wieżach, nocy i kalendarza. **Znalazł jeden poważny problem**: ludzie i zwierzęta
nadal stoją w wodzie. Dlatego po tej rundzie potrzebna jest następna.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Ludzie i zwierzęta w wodzie, także obok mostu i w nowym świecie | Naprawione od przyczyny: drzwi, cele, rogi ścieżek, wypas. Ludzi w wodzie jest 5–9 razy mniej, pilnuje tego nowy test (D168) |
| 2 | średni | Mosty prowadzą w pełny mur, mury urywają się bez wieży | Brama staje tam, gdzie kończy się droga z mostu, a wolny koniec muru dostaje wieżę (D169). W starych światach część zostaje |
| 3 | średni | Późny świat przestaje się rozwijać | Zostaje, zapisane w znanych wadach |
| 4 | średni | Państwa po 13–18 osób | Kto po trzydziestu latach ma mniej niż dwadzieścia osób, przyłącza się do sąsiada (D170) |
| 5 | średni | Pola i mury na stromym zboczu po „Podnieś ląd” | Pola są porzucane, mury pękają jak domy (D170) |
| 6 | średni | Wojny źle się ogląda, podpis „Najeźdźcy w drodze” w środku osady | Podpis mówi teraz o plądrowaniu albo wkraczaniu do osady. Bitwy z góry nadal są małe |
| 7 | średni | 10× nad całym kontynentem 30–57 kl./s, 4K bez karty 15–21 | Zostaje, zapisane w znanych wadach |
| 8 | średni | Rozmyte strome skały bez karty graficznej | Zostaje: lepszy rysunek kosztowałby płynność |
| 9 | drobny | Tornado i dzienny grzyb atomowy małe z daleka | Zostaje |
| 10 | drobny | Etykiety pod panelami, otwarty panel po wczytaniu świata, autozapisy o tej samej nazwie, kwiaty w śniegu, szpary w moście | Wszystkie pięć naprawione (autozapisy: D171). Interfejs w oknie 480×300 nadal zajmuje połowę obrazu, poza trybem obserwatora |

## Runda 9 (1 stycznia 2027, wersja po poprawkach z rundy 8)

Nowy krytyk grał około 100 minut: trzy światy powstałe w całości w tej wersji, pięć starszych, 20 minut obserwatora, 4K, małe okno i 27
zdjęć z karty graficznej. **Nie znalazł poważnych problemów** i nie widział niczego, przez co wstrzymałby wydanie 1.0. Radził zacząć
od ludzi w wodzie i bram na rzekę. Chwalił widok miast, katastrofy z bliska i to, że ich skutki zostają w historii.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | średni | Ludzie i zwierzęta w wodzie, mosty kończące się na środku rzeki | Winny był obraz: zalewał suche brzegi i wąskie pasy ziemi między potokami. Ludzi, których widać w wodzie, jest 3–6 razy mniej (D175) |
| 2 | średni | Dwie bramy obok siebie, brama na rzekę, mur urwany bez wieży | Par bram jest 9 zamiast 26, luźnych końców 52 zamiast 117 (pięć światów, D175). Część bram nadal wychodzi na wodę, a część mostów na mur |
| 3 | średni | Pierwsze kilkanaście lat w trybie obserwatora jest monotonne | Nowe ujęcia: budowy i praca w polu. Wieloryby i małe potyczki rzadziej |
| 4 | średni | 10× nad całym starym kontynentem 17–41 kl./s bez karty | Zostaje, zapisane w znanych wadach |
| 5 | średni | Stare światy stoją w miejscu od około roku 200 | Zostaje, zapisane w znanych wadach |
| 6 | średni | Po „Obniż ląd” i trzęsieniu dom i kawałki muru stoją w rzece | Co stoi na stałe w wodzie, rozpada się. Mur pęka na łagodniejszym zboczu niż dotąd (D175) |
| 7 | drobny | Strome skały jak rozciągnięta smuga | Zostaje |
| 8 | drobny | Pomyłki obserwatora i kroniki | Wojsko we własnym mieście ma własny podpis, a kolejni przybysze nie są już „pierwszą osadą”. Delfiny bywają pod wodą, a śledzona osoba za domem |
| 9 | drobny | Proste krawędzie na polach | Częściowo: sąsiednie pola zawsze się różnią. Krawędź między kawałkami ziemi malowanymi w różnym czasie zostaje |
| 10 | drobny | Etykiety pod panelami, okno 480×300 | Etykiety znikają pod każdym panelem. Interfejs w małym oknie zostaje, poza trybem obserwatora |

Poza dziesiątką zostają: tornado niewidoczne z daleka, kwadraty na morzu w błysku atomowym, ogień gasnący wiosną w mokrym lesie i
niedźwiedzie między domami.

## Runda 10 (1 stycznia 2027, wersja po poprawkach z rundy 9)

Nowy krytyk grał około 97 minut: siedem gotowych światów, trzy własne, 115 zdjęć z karty graficznej i 206 próbek z trybu obserwatora.
**Nie znalazł poważnych problemów** i nie wstrzymałby wersji 1.0. Jako najpilniejsze wskazał rzeczy 1 i 2. Potwierdził naprawę mostów
urwanych na środku rzeki, murów bez wieży, monotonnych pierwszych lat, wraków w rzece i nazw pod panelami.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | średni | Wąskie potoki rwą się na kawałki | Skutek uboczny poprawki z rundy 9. Potok jest znów ciągły, także płynący na ukos (D177) |
| 2 | średni | Ludzie brodzą przez potok w mieście, obok mostu | Nie przechodzą już na ukos za darmo: idą mostem albo powstaje kładka (D177) |
| 3 | średni | Bramy i mury przy rzekach bez sensu, samotna brama na cyplu | Samotne krótkie kawałki muru znikają. Podana tu wcześniej liczba luźnych końców (40 zamiast 61) pochodziła z odrzuconej wersji reguły. Dalsza naprawa jest w rundzie 11 |
| 4 | średni | Świat stoi w miejscu od około roku 200 | Zostaje, zapisane w znanych wadach |
| 5 | średni | Stary świat bez karty graficznej powolny albo rozmyty | Zostaje, zapisane w znanych wadach |
| 6 | średni | Plac budowy za rzeką stoi na 2 % przez 30 lat | Osada buduje tylko tam, dokąd da się dojść (D177) |
| 7 | drobny | Rzeki z daleka jak proste kanały, cztery kwadratowe wysepki | Wysepki są teraz jedną ławą żwiru. Proste odcinki rzek zostają |
| 8 | drobny | Podpisy obserwatora niezgodne z obrazem | Naprawione cztery wskazane: sen, praca w polu, plądrowanie, bitwa (D177) |
| 9 | drobny | Prostokąty na polach | Pole dojrzewa na obrazie w całości (D177) |
| 10 | drobny | Rozmyte skały, nakładka mapy w trybie obserwatora, nazwa państwa pod wiadomością, okno 480×300 | Nakładka i nazwa naprawione. Skały i małe okno zostają |

## Runda 11 (1 stycznia 2027, wersja po poprawkach z rundy 10)

Nowy krytyk grał 95 minut: siedem gotowych światów, własny świat przez 103 lata, 16 zdjęć z karty graficznej i 19 minut trybu obserwatora.
**Znalazł jeden poważny problem:** gra zamykała się z błędem, gdy otwierało się inny świat przy włączonej nakładce mapy. To był skutek
mojej poprawki z rundy 10, którą sprawdziłem tylko na zdjęciach, bez testu. Błąd jest naprawiony i pilnują go dwa testy.

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | Otwarcie innego świata przy włączonej nakładce zamyka grę | Naprawione, dwa nowe testy |
| 2 | średni | Droga wchodzi w lity mur, ludzie przechodzą przez ścianę, brama nad przepaścią | Mury naprawdę zamykają, bramy stoją na ulicach, żadna nad urwiskiem (D178). Krótkie kawałki muru na skałach zostają |
| 3 | średni | Przerwany potok w nowym świecie | Naprawione: potok płynie też na ukos między dwiema ścieżkami |
| 4 | średni | Jedno kliknięcie ogniem prawie nic nie robi | Dom, na który spadnie ogień, pali się cały (D178) |
| 5 | średni | Rzeki z daleka jak proste kanały | Zostaje, zapisane w znanych wadach |
| 6 | średni | Świat kończy się na epoce pary | Zostaje, zapisane w znanych wadach |
| 7 | średni | Bez karty graficznej obraz się maże w ruchu, a w 4K zwalnia | Zostaje, zapisane w znanych wadach |
| 8 | drobny | „W budowie” przy gotowym budynku, dwa inne niepasujące podpisy | Naprawione, z testem (D178) |
| 9 | drobny | Kwadratowe łaty na polach, dojrzałe zboże w śniegu | Naprawione (D178) |
| 10 | drobny | W oknie 480×300 interfejs zasłania ponad połowę obrazu | Zostaje. Tryb obserwatora w tym oknie jest czysty |

Z drobniejszych uwag poprawiłem jeszcze średnią powódź, kopalnię, która wyglądała jak bryła, znikającą za wcześnie czarną mgłę i nagłówek w
kreatorze świata.

## Runda 12 (2 stycznia 2027, wersja po poprawkach z rundy 11)

Nowy krytyk grał półtorej godziny: siedem gotowych światów, około dziesięciu własnych, 32 zdjęcia z karty graficznej, ponad 20 minut trybu
obserwatora i około 260 rund losowego klikania i wczytywania bez awarii. Potwierdził naprawę awarii z rundy 11, murów, potoków, powodzi i
podpisu „w budowie”. **Znalazł jeden poważny problem**, który jest naprawiony. Zgodnie z decyzją zamawiającego po tej rundzie naprawiam
tylko poważne błędy, a pozostałe uwagi trafiają do znanych problemów (`PROGRESS.md`).

| # | Waga | Problem | Co zrobiłem |
|---|---|---|---|
| 1 | poważny | „Wczytaj świat” i „Nowy świat” porzucają bieżący świat bez zapisu | Naprawione: gra najpierw go zapisuje (D179), nowy test |
| 2 | średni | Uszkodzony zapis wyrzuca do tytułu bez komunikatu | Zostaje. Świat, w którym się grało, nie ginie już dzięki naprawie 1 |
| 3 | średni | Ogień prawie nie działa na murowane miasto | Zostaje |
| 4 | średni | 4K bez karty graficznej: 15–22 kl./s | Zostaje |
| 5 | średni | Rozwój kończy się na epoce pary | Zostaje |
| 6 | średni | „Spotykają się po raz pierwszy” i „Trwa bitwa” czasem nie pokazują obu stron | Zostaje |
| 7 | drobny | Proste rzeki i równoległe potoki | Zostaje |
| 8 | drobny | Brama nad stromym brzegiem i na cyplu, samotne kawałki muru na skałach | Zostaje |
| 9 | drobny | Proste krawędzie na polach, kwadrat szczegółów przez sekundę po skoku kamery | Zostaje |
| 10 | drobny | Okno 480×300 z otwartym panelem | Zostaje |

Ten sam krytyk sprawdził naprawę punktu 1 w wersji 1.0.0, myszą przez menu: młody świat porzucony przez „Wczytaj świat” i przez „Nowy świat”,
autozapis ustawiony na „nigdy”, powrót do najstarszego autozapisu tego samego świata i ucięty plik. Za każdym razem porzucony świat był na
liście i dał się wczytać, a wczytywany plik pozostał nietknięty. **Nie został żaden poważny problem.** Po uszkodzonym pliku „Kontynuuj”
na ekranie tytułowym pokazuje nieaktualny wpis, co jest w znanych problemach.
