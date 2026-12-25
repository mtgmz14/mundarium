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
