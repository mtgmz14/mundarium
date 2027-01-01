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
24 światy po 400 lat, [zadanie 53156221314](https://github.com/mtgmz14/mundarium/actions/runs/53156221314).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 400 latach mieszka w nim średnio 5557 ludzi (od 3006 do 7823), a po pierwszym stuleciu nigdy nie było ich mniej niż 1866 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 31 %, Tazgar 21 %, Yrven 28 %, Skarn 21 %; w ostatnim roku najliczniejsi są Halmarowie w 9 światach, Tazgarzy w 6, Yrvenowie w 6, Skarnowie w 3 |
| Czy jakiś lud znika? | wymarli: Skarnowie (210); w pozostałych światach wszystkie cztery żyją do końca; mniej niż 5 % ludzi ma na końcu któryś lud w 1 z 24 światów (210) |
| Kiedy przychodzą epoki? | 1: rok 51 (44–60), 2: rok 101 (90–116), 3: rok 156 (140–188), 4: rok 233 (195–305); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 20,6 wojny, 69 bitew, 23 zdobyte miasta, 4,1 buntu, 1,5 rozłamu, 2,4 upadku państwa, 6,6 sojuszu; wojna trwa przez 55 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 2,7 roku (od 1 do 5) |
| Z czego umierają ludzie? | wiek 55 %, choroby 28 %, bitwy 12 %, dzikie zwierzęta 2 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 12,0 (od 7,5 do 15,2) |

![Liczebność czterech ludów w 24 światach](pictures/people.svg)

## Tysiąc lat
Te same ziarna przez 1000 lat, [zadanie 53156224251](https://github.com/mtgmz14/mundarium/actions/runs/53156224251).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 1000 lat mieszka w nim średnio 5862 ludzi (od 3354 do 7606), a po pierwszym stuleciu nigdy nie było ich mniej niż 1866 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 27 %, Tazgar 26 %, Yrven 27 %, Skarn 20 %; w ostatnim roku najliczniejsi są Halmarowie w 5 światach, Tazgarzy w 11, Yrvenowie w 5, Skarnowie w 3 |
| Czy jakiś lud znika? | na końcu w każdym świecie żyją wszystkie cztery, ale w świecie 210 Skarnowie wymarli około roku 375 i wrócili później zza morza; mniej niż 5 % ludzi ma na końcu któryś lud w 3 z 24 światów (210, 217, 222) |
| Kiedy przychodzą epoki? | 1: rok 51 (44–60), 2: rok 101 (90–116), 3: rok 156 (140–188), 4: rok 233 (195–305); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 24,7 wojny, 69 bitew, 24 zdobyte miasta, 2,7 buntu, 1,1 rozłamu, 1,5 upadku państwa, 6,4 sojuszu; wojna trwa przez 46 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 3,8 roku (od 2 do 10) |
| Z czego umierają ludzie? | wiek 60 %, choroby 26 %, bitwy 11 %, dzikie zwierzęta 2 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 11,8 (od 6,1 do 17,1) |

## Od pierwszej serii do ostatniej
Średnie z 24 światów po 400 lat; wojny, bunty i upadki na 100 lat, choroby jako udział w zgonach, cisza w latach.

| Seria | ludzie na końcu | Halmar / Tazgar / Yrven / Skarn | wojny | bunty | upadki państw | choroby | najdłuższa cisza |
|---|---|---|---|---|---|---|---|
| pierwsza seria | 4245 (2383–6246) | 35 / 22 / 32 / 11 % | 13,7 | 2,5 | 2,4 | 0 % | 15,1 |
| po rundzie krytyki 1 | 5039 (3229–6623) | 27 / 22 / 31 / 20 % | 11,4 | 1,0 | 1,5 | 29 % | 8,8 |
| pola obsiewane co roku | 8616 (3955–14 269) | 40 / 16 / 18 / 26 % | 11,6 | 1,0 | 1,3 | 30 % | 8,1 |
| kraj się zapełnia | 4770 (2631–6825) | 31 / 18 / 21 / 29 % | 15,6 | 0,5 | 1,1 | 27 % | 7,8 |
| końcowa | 5557 (3006–7823) | 31 / 21 / 28 / 21 % | 20,6 | 4,1 | 2,4 | 28 % | 2,7 |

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
| 201 | dwa lądy | 3316 | 4530 | 4200 | 4418 | 35 | 12 | 50 · 91 · 143 · 218 | 34 | 45 | 5 | 2 | 25 | 3 | `6b330325e4a296bf` |
| 202 | archipelag | 2202 | 3577 | 3540 | 4084 | 35 | 7 | 59 · 104 · 168 · 242 | 51 | 71 | 4 | 2 | 32 | 5 | `3eb7a361c0f30738` |
| 203 | morze w środku | 3180 | 5944 | 5773 | 6217 | 45 | 11 | 54 · 93 · 140 · 208 | 35 | 37 | 6 | 3 | 30 | 4 | `20ef3314cac934df` |
| 204 | góry | 2605 | 6845 | 6491 | 6072 | 55 | 15 | 55 · 104 · 158 · 227 | 100 | 139 | 13 | 3 | 42 | 2 | `5f2f7f5b0d25fb74` |
| 205 | kontynent | 3354 | 7123 | 7422 | 7823 | 47 | 15 | 58 · 104 · 144 · 198 | 86 | 79 | 7 | 6 | 9 | 2 | `f94f168f2bfb46ca` |
| 206 | dwa lądy | 3690 | 5525 | 5744 | 5711 | 51 | 11 | 44 · 96 · 145 · 222 | 83 | 102 | 10 | 4 | 27 | 2 | `7fb2de64f6d84b04` |
| 207 | archipelag | 2516 | 3706 | 3761 | 3715 | 28 | 6 | 50 · 116 · 178 · 274 | 23 | 23 | 7 | 4 | 12 | 4 | `2a15cb273997d78b` |
| 208 | morze w środku | 2950 | 5327 | 4853 | 5068 | 38 | 11 | 50 · 97 · 164 · 245 | 109 | 106 | 10 | 3 | 44 | 3 | `f9bfc0c0c0979e54` |
| 209 | góry | 2952 | 5620 | 6494 | 5934 | 52 | 16 | 47 · 93 · 145 · 211 | 129 | 132 | 17 | 4 | 53 | 2 | `a69d41991a4eaf9e` |
| 210 | kontynent | 2590 | 7009 | 7489 | 6968 | 58 | 14 | 52 · 103 · 147 · 204 | 107 | 155 | 11 | 4 | 22 | 1 | `be9e4f6a4aea1540` |
| 211 | dwa lądy | 2555 | 5922 | 6310 | 5913 | 54 | 15 | 60 · 115 · 169 · 223 | 139 | 170 | 16 | 2 | 37 | 3 | `301ba838cd3ed862` |
| 212 | archipelag | 2185 | 3393 | 4005 | 4588 | 30 | 11 | 49 · 101 · 180 · 273 | 27 | 18 | 7 | 4 | 23 | 4 | `10d79948f73d120c` |
| 213 | morze w środku | 3559 | 5838 | 5617 | 5586 | 37 | 13 | 48 · 97 · 146 · 215 | 60 | 68 | 8 | 1 | 19 | 2 | `cb4e373bcc3c26b0` |
| 214 | góry | 3327 | 6708 | 6518 | 7151 | 55 | 14 | 50 · 98 · 146 · 205 | 99 | 119 | 12 | 3 | 34 | 2 | `f35f018c239bff19` |
| 215 | kontynent | 2769 | 5244 | 6786 | 6690 | 57 | 19 | 50 · 96 · 142 · 235 | 164 | 172 | 24 | 3 | 46 | 2 | `d3819ef6b4a801db` |
| 216 | dwa lądy | 2776 | 4929 | 5461 | 4704 | 47 | 14 | 50 · 113 · 188 · 296 | 136 | 152 | 6 | 3 | 38 | 2 | `dfafeb7123ccb589` |
| 217 | archipelag | 2078 | 3348 | 3145 | 3109 | 28 | 6 | 55 · 111 · 184 · 303 | 35 | 31 | 4 | 2 | 21 | 4 | `e16ecf6827681a60` |
| 218 | morze w środku | 3651 | 5248 | 6064 | 5394 | 48 | 16 | 47 · 92 · 151 · 251 | 151 | 152 | 11 | 3 | 38 | 2 | `5e520cdbff0b5d85` |
| 219 | góry | 2805 | 6162 | 6766 | 6618 | 53 | 14 | 46 · 90 · 141 · 210 | 53 | 55 | 6 | 7 | 12 | 2 | `6bc88b4efa139ab2` |
| 220 | kontynent | 1866 | 5184 | 7145 | 6848 | 58 | 14 | 56 · 100 · 153 · 198 | 93 | 83 | 18 | 2 | 48 | 3 | `d3549c54ae6f1c36` |
| 221 | dwa lądy | 2701 | 5424 | 6334 | 5657 | 47 | 11 | 50 · 104 · 140 · 195 | 55 | 71 | 12 | 2 | 36 | 3 | `da00f4d4b005822f` |
| 222 | archipelag | 2504 | 3040 | 3416 | 3006 | 24 | 9 | 53 · 105 · 169 · 305 | 48 | 47 | 3 | 0 | 10 | 2 | `813c987b038adcb0` |
| 223 | morze w środku | 3395 | 4503 | 5233 | 5495 | 41 | 15 | 52 · 100 · 155 · 243 | 49 | 49 | 10 | 3 | 15 | 3 | `a8a8e14e3fe96681` |
| 224 | góry | 3224 | 6846 | 6849 | 6594 | 53 | 14 | 50 · 102 · 146 · 196 | 115 | 97 | 8 | 3 | 29 | 2 | `81e37093a1557ec6` |

## Czego serie nie mówią
- Liczą światy bez gracza. Jedna bomba atomowa potrafi zmienić historię całego kontynentu i tak ma być.
- Małe wyspy zostają małe: na archipelagu mieszka około połowy tego, co na kontynencie, i później dochodzi się tam do kolejnych
  epok.
