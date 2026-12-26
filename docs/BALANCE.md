# Równowaga światów

Mundarium ma być ciekawe przez wiele godzin, więc świat nie może ani szybko wymrzeć, ani zastygnąć. Tego nie da się ocenić po
jednej rozgrywce. Dlatego każda zmiana zasad przechodziła przez serię 24 światów rozwijanych bez grafiki przez 400 lat, czyli
przez 6 godzin i 40 minut gry z normalną prędkością.

## Jak mierzę
- Światy o ziarnach 201–224, po kilka z każdej z pięciu krain, mapa 384 × 384, ustawienia domyślne, bez udziału gracza.
- Symulacja jest deterministyczna: to samo ziarno daje na każdym komputerze ten sam świat (sprawdza to zadanie `tests` na
  czterech systemach), więc każdą liczbę można odtworzyć.
- Liczy je zadanie [`balance`](../.github/workflows/balance.yml) na sześciu maszynach GitHuba: 400 lat w ok. 8 minut, 1000 lat w ok.
  23. Lokalnie:

      cargo run --release -p mundarium-lab -- batch --from 201 --to 224 --years 400 --size 384 --rows seria.rows
      cargo run --release -p mundarium-lab -- gather --dir . --save worlds.txt --table table.md --chart people.svg

## Wynik
24 światy po 400 lat, [zadanie 51928798796](https://github.com/mtgmz14/mundarium/actions/runs/51928798796).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 400 latach mieszka w nim średnio 5301 ludzi (od 3079 do 7402), a po pierwszym stuleciu nigdy nie było ich mniej niż 1827 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 27 %, Tazgar 22 %, Yrven 28 %, Skarn 23 %; w ostatnim roku najliczniejsi są Halmarowie w 8 światach, Tazgarzy w 4, Yrvenowie w 7, Skarnowie w 5 |
| Czy jakiś lud znika? | nie, wszystkie cztery żyją do końca w każdym świecie; mniej niż 5 % ludzi ma na końcu któryś lud w 3 z 24 światów (202, 215, 222) |
| Kiedy przychodzą epoki? | 1: rok 58 (49–65), 2: rok 108 (93–124), 3: rok 161 (137–181), 4: rok 234 (187–327); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 26,4 wojny, 100 bitew, 40 zdobytych miast, 6,7 buntu, 1,6 rozłamu, 3,5 upadku państwa, 8,5 sojuszu; wojna trwa przez 74 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 2,9 roku (od 2 do 6) |
| Z czego umierają ludzie? | wiek 52 %, choroby 27 %, bitwy 19 %, dzikie zwierzęta 1 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 12,3 (od 6,5 do 19,5) |

![Liczebność czterech ludów w 24 światach](pictures/people.svg)

## Tysiąc lat
Te same ziarna przez 1000 lat, [zadanie 51928801618](https://github.com/mtgmz14/mundarium/actions/runs/51928801618).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 1000 lat mieszka w nim średnio 5367 ludzi (od 2996 do 7104), a po pierwszym stuleciu nigdy nie było ich mniej niż 1827 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 25 %, Tazgar 26 %, Yrven 25 %, Skarn 25 %; w ostatnim roku najliczniejsi są Halmarowie w 5 światach, Tazgarzy w 9, Yrvenowie w 4, Skarnowie w 6 |
| Czy jakiś lud znika? | w świecie 202 wymarli Tazgarzy, w pozostałych wszystkie cztery żyją do końca; mniej niż 5 % ludzi ma na końcu któryś lud w 5 z 24 światów (202, 211, 215, 220, 222) |
| Kiedy przychodzą epoki? | 1: rok 58 (49–65), 2: rok 108 (93–124), 3: rok 161 (137–181), 4: rok 234 (187–327); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 29,3 wojny, 101 bitew, 45 zdobytych miast, 5,9 buntu, 1,5 rozłamu, 3,1 upadku państwa, 8,7 sojuszu; wojna trwa przez 66 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 3,6 roku (od 2 do 7) |
| Z czego umierają ludzie? | wiek 56 %, choroby 25 %, bitwy 16 %, dzikie zwierzęta 1 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 12,6 (od 8,0 do 19,6) |

## Od pierwszej serii do ostatniej
Średnie z 24 światów po 400 lat; wojny, bunty i upadki na 100 lat, choroby jako udział w zgonach, cisza w latach.

| Seria | ludzie na końcu | Halmar / Tazgar / Yrven / Skarn | wojny | bunty | upadki państw | choroby | najdłuższa cisza |
|---|---|---|---|---|---|---|---|
| pierwsza seria | 4245 (2383–6246) | 35 / 22 / 32 / 11 % | 13,7 | 2,5 | 2,4 | 0 % | 15,1 |
| po rundzie krytyki 1 | 5039 (3229–6623) | 27 / 22 / 31 / 20 % | 11,4 | 1,0 | 1,5 | 29 % | 8,8 |
| pola obsiewane co roku | 8616 (3955–14 269) | 40 / 16 / 18 / 26 % | 11,6 | 1,0 | 1,3 | 30 % | 8,1 |
| kraj się zapełnia | 4770 (2631–6825) | 31 / 18 / 21 / 29 % | 15,6 | 0,5 | 1,1 | 27 % | 7,8 |
| końcowa | 5301 (3079–7402) | 27 / 22 / 28 / 23 % | 26,4 | 6,7 | 3,5 | 27 % | 2,9 |

## Co pokazały serie i co z tym zrobiłem
| Zauważone | Przyczyna | Zmiana |
|---|---|---|
| Skarnowie mieli 11 % ludzi, a w trzech światach prawie zniknęli | pełne składy kamienia i puste spichlerze | doliny z glebą pod skałą, nawożone tarasy, wcześniejszy handel (D21) |
| Ludność spadała o połowę po 60–100 latach | wyjałowione pola | ugory, płodozmian, zasiewy i żniwa co roku (D21, D37) |
| Nikt nie umierał na choroby, 83 % zgonów „ze starości” | zaraza prawie nie zabijała | choroby zabijają, dopóki nie ma medycyny (runda krytyki 1) |
| Lasy znikały | rzemieślnicy zużywali drewno bez umiaru | drwale sadzą, późne epoki budują z cegły i żelaza (D21) |
| Do 15 lat ciszy w kronice | w pierwszym wieku działo się za mało | zwiadowcy, pierwsze spotkania, wynalazki, dzikie zwierzęta (D39) |
| Do 14 tysięcy ludzi, miasta zlane w jeden pas domów | nic nie hamowało wzrostu | w ciasnym kraju rodzi się mniej dzieci, a osadnicy idą dalej (D63) |
| 0,5 buntu na 100 lat przy 42 zdobytych miastach | obce panowanie prawie nie przeszkadzało | podbite miasto pamięta, kto je zdobył (D67) |
| Po tysiącu lat Yrvenowie mieli 6 % ludzi | żyją 84 lata, ale rodzili tylko do 44. roku życia | każdy lud ma własny kres wieku rodzenia (D105) |
| Po tysiącu lat Tazgarzy mieli w co trzecim świecie mniej niż 5 % ludzi | za mało dzieci jak na krótkie życie i ciągłe najazdy | większa płodność, wybrana z trzech wariantów (D125) |

## Wszystkie światy
| Ziarno | Kraina | Ludzie po ¼ | po ½ | po ¾ | na końcu | Osady | Państwa | Początek epok | Wojny | Zdobyte miasta | Upadki | Zarazy | Klęski głodu | Najdłuższa cisza | Odcisk |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 201 | dwa lądy | 2577 | 4620 | 4237 | 4754 | 40 | 14 | 56 · 117 · 164 · 271 | 73 | 115 | 17 | 2 | 38 | 4 | `01e191c1191b26f8` |
| 202 | archipelag | 2570 | 4165 | 3291 | 3568 | 35 | 8 | 65 · 102 · 145 · 193 | 46 | 124 | 10 | 3 | 30 | 3 | `1aff2b35dcfa3876` |
| 203 | morze w środku | 3351 | 6005 | 5085 | 5936 | 38 | 12 | 58 · 114 · 162 · 247 | 75 | 80 | 14 | 5 | 16 | 3 | `90a95e0bf7f01aa3` |
| 204 | góry | 2660 | 7031 | 6454 | 5692 | 58 | 10 | 62 · 103 · 149 · 193 | 109 | 180 | 17 | 1 | 25 | 2 | `e569f3f81a418db3` |
| 205 | kontynent | 3339 | 7021 | 6379 | 6641 | 50 | 19 | 58 · 103 · 142 · 215 | 185 | 299 | 11 | 5 | 30 | 3 | `75cdf9134a0e10e2` |
| 206 | dwa lądy | 2904 | 4922 | 6463 | 5659 | 51 | 17 | 59 · 107 · 172 · 246 | 172 | 234 | 19 | 3 | 45 | 2 | `c35cf7b0fa09e189` |
| 207 | archipelag | 1861 | 3460 | 4072 | 3787 | 32 | 11 | 58 · 106 · 181 · 327 | 35 | 45 | 4 | 2 | 12 | 4 | `d78bce71898ea17d` |
| 208 | morze w środku | 3092 | 5906 | 4947 | 5449 | 32 | 11 | 52 · 93 · 137 · 190 | 37 | 54 | 7 | 3 | 9 | 3 | `43248b31b13abbb5` |
| 209 | góry | 3194 | 6720 | 6478 | 5539 | 52 | 14 | 60 · 101 · 147 · 202 | 97 | 173 | 15 | 3 | 49 | 3 | `103944ebcb9c6f96` |
| 210 | kontynent | 2702 | 6895 | 6678 | 6701 | 53 | 14 | 64 · 115 · 160 · 206 | 176 | 279 | 27 | 3 | 27 | 3 | `5f1945bfc2579dc7` |
| 211 | dwa lądy | 2560 | 5829 | 5923 | 5866 | 54 | 15 | 53 · 114 · 163 · 235 | 134 | 227 | 16 | 4 | 32 | 3 | `4c625a0fc2d65ff7` |
| 212 | archipelag | 2195 | 3808 | 3625 | 3342 | 26 | 6 | 53 · 98 · 165 · 263 | 54 | 148 | 10 | 3 | 18 | 4 | `a4736678f671d7a0` |
| 213 | morze w środku | 3884 | 5609 | 4991 | 5591 | 39 | 9 | 57 · 104 · 161 · 239 | 76 | 122 | 6 | 2 | 24 | 2 | `37ce5ca84995cba9` |
| 214 | góry | 2655 | 5495 | 5259 | 5258 | 43 | 13 | 49 · 101 · 153 · 215 | 132 | 184 | 22 | 3 | 42 | 2 | `5161489787819ad5` |
| 215 | kontynent | 2690 | 6636 | 5324 | 7402 | 59 | 19 | 59 · 102 · 153 · 210 | 259 | 351 | 23 | 3 | 40 | 2 | `94d5df0cce5c8a0b` |
| 216 | dwa lądy | 2462 | 5449 | 4561 | 4557 | 39 | 10 | 56 · 107 · 159 · 232 | 70 | 97 | 6 | 2 | 16 | 3 | `f381ae2d243e74d9` |
| 217 | archipelag | 1827 | 3697 | 3925 | 4269 | 32 | 9 | 61 · 124 · 180 · 247 | 17 | 27 | 3 | 2 | 18 | 6 | `5e0f52a064c366a4` |
| 218 | morze w środku | 3163 | 5659 | 4964 | 5300 | 47 | 13 | 57 · 109 · 167 · 245 | 148 | 201 | 17 | 3 | 45 | 2 | `8e658b421b385f4f` |
| 219 | góry | 2506 | 5068 | 5781 | 6132 | 52 | 15 | 57 · 108 · 179 · 259 | 192 | 269 | 33 | 4 | 48 | 3 | `247785fb64aba8e5` |
| 220 | kontynent | 2622 | 7031 | 5775 | 5309 | 56 | 16 | 54 · 101 · 143 · 187 | 178 | 231 | 25 | 5 | 41 | 2 | `3492b94d26172d6a` |
| 221 | dwa lądy | 1997 | 5337 | 5728 | 5704 | 51 | 14 | 61 · 120 · 174 · 230 | 109 | 145 | 14 | 2 | 44 | 2 | `e3749ad8d2308a6e` |
| 222 | archipelag | 2134 | 3174 | 3325 | 3079 | 21 | 9 | 61 · 116 · 174 · 293 | 34 | 51 | 5 | 2 | 8 | 4 | `91c9eaf4a58b41ea` |
| 223 | morze w środku | 2297 | 4417 | 5384 | 4886 | 40 | 10 | 55 · 124 · 175 · 255 | 53 | 68 | 8 | 3 | 18 | 2 | `27993cfda033d603` |
| 224 | góry | 2703 | 6049 | 6340 | 6797 | 46 | 11 | 62 · 112 · 155 · 219 | 82 | 105 | 12 | 2 | 14 | 2 | `bcb733a3de0eee06` |

## Czego serie nie mówią
- Liczą światy bez gracza. Jedna bomba atomowa potrafi zmienić historię całego kontynentu i tak ma być.
- Małe wyspy zostają małe: na archipelagu mieszka około połowy tego, co na kontynencie, i później dochodzi się tam do kolejnych
  epok.
