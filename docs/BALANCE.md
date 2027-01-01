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
24 światy po 400 lat, [zadanie 53212617752](https://github.com/mtgmz14/mundarium/actions/runs/53212617752).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 400 latach mieszka w nim średnio 5554 ludzi (od 3320 do 7402), a po pierwszym stuleciu nigdy nie było ich mniej niż 1654 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 29 %, Tazgar 21 %, Yrven 28 %, Skarn 21 %; w ostatnim roku najliczniejsi są Halmarowie w 7 światach, Tazgarzy w 3, Yrvenowie w 8, Skarnowie w 6 |
| Czy jakiś lud znika? | nie, wszystkie cztery żyją do końca w każdym świecie; mniej niż 5 % ludzi ma na końcu któryś lud w 1 z 24 światów (207) |
| Kiedy przychodzą epoki? | 1: rok 52 (46–58), 2: rok 105 (93–127), 3: rok 167 (137–223), 4: rok 250 (181–351); do ostatniej doszło 23 z 24 światów |
| Czy coś się dzieje? | na 100 lat: 25,0 wojny, 84 bitwy, 26 zdobytych miast, 5,1 buntu, 1,8 rozłamu, 2,7 upadku państwa, 9,4 sojuszu; wojna trwa przez 61 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 2,5 roku (od 1 do 5) |
| Z czego umierają ludzie? | wiek 53 %, choroby 28 %, bitwy 15 %, dzikie zwierzęta 2 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 13,0 (od 8,2 do 18,1) |

![Liczebność czterech ludów w 24 światach](pictures/people.svg)

## Tysiąc lat
Te same ziarna przez 1000 lat, [zadanie 53212620624](https://github.com/mtgmz14/mundarium/actions/runs/53212620624).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 1000 lat mieszka w nim średnio 5774 ludzi (od 3655 do 7714), a po pierwszym stuleciu nigdy nie było ich mniej niż 1654 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 28 %, Tazgar 25 %, Yrven 27 %, Skarn 20 %; w ostatnim roku najliczniejsi są Halmarowie w 8 światach, Tazgarzy w 7, Yrvenowie w 6, Skarnowie w 3 |
| Czy jakiś lud znika? | nie, wszystkie cztery żyją do końca w każdym świecie; mniej niż 5 % ludzi ma na końcu któryś lud w 3 z 24 światów (205, 207, 210) |
| Kiedy przychodzą epoki? | 1: rok 52 (46–58), 2: rok 105 (93–127), 3: rok 167 (137–223), 4: rok 258 (181–449); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 25,5 wojny, 79 bitew, 25 zdobytych miast, 3,4 buntu, 1,5 rozłamu, 1,7 upadku państwa, 7,7 sojuszu; wojna trwa przez 49 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 3,7 roku (od 2 do 6) |
| Z czego umierają ludzie? | wiek 59 %, choroby 26 %, bitwy 13 %, dzikie zwierzęta 2 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 11,7 (od 8,0 do 15,8) |

## Od pierwszej serii do ostatniej
Średnie z 24 światów po 400 lat; wojny, bunty i upadki na 100 lat, choroby jako udział w zgonach, cisza w latach.

| Seria | ludzie na końcu | Halmar / Tazgar / Yrven / Skarn | wojny | bunty | upadki państw | choroby | najdłuższa cisza |
|---|---|---|---|---|---|---|---|
| pierwsza seria | 4245 (2383–6246) | 35 / 22 / 32 / 11 % | 13,7 | 2,5 | 2,4 | 0 % | 15,1 |
| po rundzie krytyki 1 | 5039 (3229–6623) | 27 / 22 / 31 / 20 % | 11,4 | 1,0 | 1,5 | 29 % | 8,8 |
| pola obsiewane co roku | 8616 (3955–14 269) | 40 / 16 / 18 / 26 % | 11,6 | 1,0 | 1,3 | 30 % | 8,1 |
| kraj się zapełnia | 4770 (2631–6825) | 31 / 18 / 21 / 29 % | 15,6 | 0,5 | 1,1 | 27 % | 7,8 |
| końcowa | 5554 (3320–7402) | 29 / 21 / 28 / 21 % | 25,0 | 5,1 | 2,7 | 28 % | 2,5 |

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
| 201 | dwa lądy | 3251 | 5294 | 4976 | 4661 | 33 | 10 | 56 · 97 · 157 · 261 | 23 | 42 | 3 | 3 | 20 | 5 | `1f36f8a51a8ec97b` |
| 202 | archipelag | 2696 | 3507 | 3310 | 4075 | 33 | 7 | 51 · 100 · 168 · 264 | 37 | 48 | 7 | 5 | 23 | 3 | `c2b564facc5eca2c` |
| 203 | morze w środku | 3467 | 5728 | 6102 | 5866 | 43 | 8 | 55 · 107 · 165 · 249 | 59 | 62 | 6 | 3 | 15 | 2 | `f0dc6880451c2506` |
| 204 | góry | 3692 | 6904 | 6718 | 6291 | 52 | 14 | 51 · 102 · 144 · 204 | 165 | 180 | 14 | 3 | 41 | 2 | `d75ce69b7c66d3e0` |
| 205 | kontynent | 3462 | 6974 | 6843 | 7039 | 57 | 9 | 54 · 102 · 144 · 181 | 78 | 108 | 14 | 3 | 25 | 2 | `9aec3aae92e287d4` |
| 206 | dwa lądy | 3958 | 5310 | 5739 | 5821 | 45 | 14 | 54 · 98 · 159 · 234 | 142 | 146 | 11 | 5 | 50 | 2 | `b8b06d6c496006c5` |
| 207 | archipelag | 1861 | 3321 | 3398 | 3320 | 32 | 7 | 47 · 101 · 185 · 312 | 55 | 45 | 4 | 4 | 31 | 3 | `bd91eb99ca5418b7` |
| 208 | morze w środku | 3853 | 5874 | 5255 | 5060 | 34 | 11 | 49 · 101 · 153 · 243 | 109 | 116 | 12 | 4 | 11 | 2 | `f141abb2354b63b9` |
| 209 | góry | 2444 | 5792 | 6528 | 6225 | 59 | 17 | 58 · 100 · 147 · 200 | 122 | 103 | 14 | 3 | 61 | 1 | `7eb36dce97598478` |
| 210 | kontynent | 3536 | 7111 | 7449 | 7402 | 54 | 15 | 48 · 106 · 155 · 210 | 179 | 172 | 13 | 5 | 38 | 2 | `769bdaeaab53ffd9` |
| 211 | dwa lądy | 3664 | 7081 | 6749 | 6060 | 54 | 15 | 50 · 110 · 163 · 240 | 143 | 169 | 16 | 3 | 40 | 1 | `5c862c5a5b716f82` |
| 212 | archipelag | 2528 | 3408 | 3675 | 3944 | 27 | 11 | 47 · 108 · 192 · 320 | 41 | 42 | 3 | 1 | 20 | 4 | `7c44470e55becab9` |
| 213 | morze w środku | 2673 | 5373 | 5922 | 5339 | 39 | 12 | 51 · 108 · 162 · 235 | 33 | 29 | 5 | 2 | 17 | 3 | `4fbb23bfaf79219f` |
| 214 | góry | 2349 | 5634 | 6801 | 6584 | 53 | 16 | 49 · 98 · 153 · 282 | 151 | 143 | 20 | 4 | 63 | 1 | `3048168563205414` |
| 215 | kontynent | 2603 | 5473 | 7065 | 6291 | 59 | 19 | 48 · 96 · 143 · 222 | 228 | 223 | 20 | 2 | 50 | 1 | `68e3ec6d0769ecab` |
| 216 | dwa lądy | 3108 | 4411 | 5524 | 5505 | 51 | 17 | 52 · 107 · 208 · 346 | 166 | 190 | 21 | 4 | 58 | 2 | `1f1bb2a60e4264e1` |
| 217 | archipelag | 1783 | 3285 | 3734 | 4106 | 34 | 12 | 47 · 127 · 212 · 351 | 33 | 30 | 7 | 4 | 28 | 3 | `cb521b1dd24118c6` |
| 218 | morze w środku | 4025 | 5556 | 5601 | 5655 | 47 | 12 | 51 · 100 · 150 · 229 | 194 | 172 | 11 | 4 | 55 | 2 | `d4325c1e8069bbcd` |
| 219 | góry | 3015 | 6339 | 6739 | 6557 | 51 | 15 | 46 · 103 · 149 · 193 | 56 | 53 | 2 | 4 | 16 | 3 | `746716b9b399f00e` |
| 220 | kontynent | 2781 | 5776 | 7216 | 6587 | 58 | 14 | 48 · 93 · 137 · 190 | 82 | 77 | 11 | 3 | 64 | 4 | `5c249f7b929024ee` |
| 221 | dwa lądy | 2732 | 5477 | 5776 | 5914 | 45 | 11 | 52 · 110 · 156 · 226 | 72 | 71 | 11 | 3 | 37 | 3 | `63dcefcf8e8926e9` |
| 222 | archipelag | 2357 | 3136 | 3620 | 3607 | 27 | 11 | 57 · 118 · 223 · – | 47 | 52 | 3 | 0 | 9 | 3 | `2217c400dcb5ff27` |
| 223 | morze w środku | 2448 | 4411 | 4756 | 4903 | 42 | 12 | 58 · 121 · 191 · 269 | 100 | 84 | 15 | 5 | 37 | 3 | `6054c01f84ff16a9` |
| 224 | góry | 3271 | 6526 | 6970 | 6490 | 47 | 15 | 57 · 116 · 198 · 279 | 93 | 101 | 13 | 5 | 41 | 3 | `03c3b298aa9a6e99` |

## Czego serie nie mówią
- Liczą światy bez gracza. Jedna bomba atomowa potrafi zmienić historię całego kontynentu i tak ma być.
- Małe wyspy zostają małe: na archipelagu mieszka około połowy tego, co na kontynencie, i później dochodzi się tam do kolejnych
  epok.
