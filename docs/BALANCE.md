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
24 światy po 400 lat, [zadanie 53130112341](https://github.com/mtgmz14/mundarium/actions/runs/53130112341).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 400 latach mieszka w nim średnio 5667 ludzi (od 3524 do 7797), a po pierwszym stuleciu nigdy nie było ich mniej niż 1866 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 30 %, Tazgar 20 %, Yrven 29 %, Skarn 21 %; w ostatnim roku najliczniejsi są Halmarowie w 11 światach, Tazgarzy w 2, Yrvenowie w 9, Skarnowie w 2 |
| Czy jakiś lud znika? | nie, wszystkie cztery żyją do końca w każdym świecie; mniej niż 5 % ludzi ma na końcu któryś lud w 1 z 24 światów (207) |
| Kiedy przychodzą epoki? | 1: rok 51 (44–60), 2: rok 102 (91–119), 3: rok 159 (139–195), 4: rok 237 (195–313); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 21,6 wojny, 72 bitwy, 24 zdobyte miasta, 4,5 buntu, 1,6 rozłamu, 2,3 upadku państwa, 7,4 sojuszu; wojna trwa przez 55 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 2,8 roku (od 1 do 5) |
| Z czego umierają ludzie? | wiek 54 %, choroby 28 %, bitwy 13 %, dzikie zwierzęta 3 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 12,5 (od 7,4 do 17,9) |

![Liczebność czterech ludów w 24 światach](pictures/people.svg)

## Tysiąc lat
Te same ziarna przez 1000 lat, [zadanie 53130115156](https://github.com/mtgmz14/mundarium/actions/runs/53130115156).

| Pytanie | Wynik |
|---|---|
| Czy jakiś świat wymarł? | nie; po 1000 lat mieszka w nim średnio 5878 ludzi (od 3683 do 7643), a po pierwszym stuleciu nigdy nie było ich mniej niż 1866 |
| Czy ludy są równe? | udziały w drugiej połowie dziejów: Halmar 28 %, Tazgar 25 %, Yrven 26 %, Skarn 21 %; w ostatnim roku najliczniejsi są Halmarowie w 7 światach, Tazgarzy w 9, Yrvenowie w 4, Skarnowie w 4 |
| Czy jakiś lud znika? | nie, wszystkie cztery żyją do końca w każdym świecie; mniej niż 5 % ludzi ma na końcu któryś lud w 3 z 24 światów (201, 215, 217) |
| Kiedy przychodzą epoki? | 1: rok 51 (44–60), 2: rok 102 (91–119), 3: rok 159 (139–195), 4: rok 237 (195–313); do ostatniej doszły wszystkie światy |
| Czy coś się dzieje? | na 100 lat: 24,9 wojny, 69 bitew, 24 zdobyte miasta, 3,0 buntu, 1,3 rozłamu, 1,5 upadku państwa, 7,2 sojuszu; wojna trwa przez 46 % lat |
| Jak długo bywa cicho? | najdłuższa przerwa między ważnymi wpisami kroniki to średnio 3,6 roku (od 2 do 7) |
| Z czego umierają ludzie? | wiek 60 %, choroby 26 %, bitwy 11 %, dzikie zwierzęta 2 %, katastrofy 0 %, głód 1 % |
| Ile jest państw? | średnio 11,9 (od 6,0 do 20,5) |

## Od pierwszej serii do ostatniej
Średnie z 24 światów po 400 lat; wojny, bunty i upadki na 100 lat, choroby jako udział w zgonach, cisza w latach.

| Seria | ludzie na końcu | Halmar / Tazgar / Yrven / Skarn | wojny | bunty | upadki państw | choroby | najdłuższa cisza |
|---|---|---|---|---|---|---|---|
| pierwsza seria | 4245 (2383–6246) | 35 / 22 / 32 / 11 % | 13,7 | 2,5 | 2,4 | 0 % | 15,1 |
| po rundzie krytyki 1 | 5039 (3229–6623) | 27 / 22 / 31 / 20 % | 11,4 | 1,0 | 1,5 | 29 % | 8,8 |
| pola obsiewane co roku | 8616 (3955–14 269) | 40 / 16 / 18 / 26 % | 11,6 | 1,0 | 1,3 | 30 % | 8,1 |
| kraj się zapełnia | 4770 (2631–6825) | 31 / 18 / 21 / 29 % | 15,6 | 0,5 | 1,1 | 27 % | 7,8 |
| końcowa | 5667 (3524–7797) | 30 / 20 / 29 / 21 % | 21,6 | 4,5 | 2,3 | 28 % | 2,8 |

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
| 201 | dwa lądy | 3316 | 4227 | 4476 | 4404 | 31 | 12 | 50 · 91 · 144 · 230 | 50 | 65 | 3 | 4 | 26 | 2 | `6df64507e18b01e2` |
| 202 | archipelag | 2193 | 3980 | 3903 | 4105 | 33 | 8 | 59 · 104 · 160 · 239 | 33 | 46 | 2 | 2 | 14 | 4 | `e17756600fbed18c` |
| 203 | morze w środku | 2869 | 6162 | 6131 | 6373 | 45 | 13 | 54 · 91 · 177 · 224 | 32 | 24 | 2 | 5 | 17 | 4 | `5bbbbddd23f287e9` |
| 204 | góry | 2753 | 6147 | 6761 | 7011 | 54 | 11 | 55 · 105 · 153 · 232 | 102 | 135 | 12 | 4 | 50 | 2 | `a32bcd870f600e22` |
| 205 | kontynent | 3368 | 7349 | 7774 | 7797 | 50 | 12 | 58 · 104 · 148 · 200 | 62 | 83 | 13 | 4 | 10 | 3 | `3623b7b1f8dce79e` |
| 206 | dwa lądy | 3727 | 5621 | 5974 | 6295 | 51 | 17 | 44 · 96 · 154 · 276 | 122 | 121 | 11 | 4 | 31 | 2 | `aff3ddaae2352132` |
| 207 | archipelag | 2516 | 3613 | 3658 | 3847 | 29 | 8 | 50 · 116 · 173 · 271 | 18 | 12 | 1 | 1 | 15 | 3 | `c5782ff959f901d8` |
| 208 | morze w środku | 3022 | 5312 | 4613 | 4942 | 38 | 9 | 50 · 98 · 154 · 208 | 94 | 95 | 12 | 3 | 33 | 3 | `57ce5c70d8b249e6` |
| 209 | góry | 2651 | 5154 | 7181 | 5444 | 57 | 17 | 47 · 92 · 146 · 200 | 174 | 155 | 14 | 3 | 73 | 2 | `80fc2d71d078c3c3` |
| 210 | kontynent | 2597 | 6372 | 6610 | 6657 | 63 | 11 | 52 · 101 · 150 · 199 | 157 | 170 | 14 | 6 | 28 | 1 | `368fb2c41f3068ff` |
| 211 | dwa lądy | 2480 | 5822 | 5543 | 5856 | 55 | 16 | 60 · 118 · 165 · 236 | 215 | 197 | 20 | 1 | 40 | 2 | `374251134638ec87` |
| 212 | archipelag | 2236 | 3381 | 3410 | 3785 | 28 | 8 | 49 · 104 · 187 · 260 | 27 | 22 | 5 | 4 | 7 | 5 | `80690ceca7867901` |
| 213 | morze w środku | 3473 | 5924 | 5803 | 6166 | 39 | 13 | 48 · 97 · 143 · 229 | 45 | 47 | 3 | 5 | 11 | 3 | `87658885c5e314dd` |
| 214 | góry | 3220 | 6787 | 6412 | 6643 | 57 | 15 | 50 · 97 · 153 · 205 | 110 | 114 | 13 | 5 | 28 | 3 | `a6480a5c5739a3c2` |
| 215 | kontynent | 2808 | 6401 | 7015 | 6669 | 55 | 20 | 50 · 96 · 145 · 231 | 156 | 156 | 15 | 5 | 31 | 2 | `09a0481549f46a51` |
| 216 | dwa lądy | 2757 | 4728 | 5270 | 5583 | 42 | 15 | 50 · 119 · 179 · 313 | 93 | 118 | 10 | 2 | 26 | 2 | `5450a2de6dd5a810` |
| 217 | archipelag | 2078 | 3623 | 3642 | 3630 | 33 | 10 | 55 · 111 · 195 · 310 | 38 | 37 | 4 | 1 | 25 | 3 | `2e901ea8cea30f33` |
| 218 | morze w środku | 3463 | 4704 | 5338 | 5539 | 45 | 16 | 47 · 95 · 145 · 256 | 147 | 145 | 17 | 3 | 51 | 2 | `13cd67dfe6d29e5f` |
| 219 | góry | 3277 | 6400 | 6379 | 6716 | 49 | 13 | 46 · 91 · 146 · 204 | 72 | 64 | 8 | 3 | 15 | 3 | `21a64a14e1182b71` |
| 220 | kontynent | 1866 | 4917 | 6439 | 6807 | 51 | 12 | 56 · 100 · 158 · 207 | 77 | 92 | 10 | 4 | 69 | 2 | `517d540505f86973` |
| 221 | dwa lądy | 2846 | 5658 | 5963 | 5917 | 47 | 14 | 50 · 101 · 139 · 195 | 78 | 103 | 8 | 4 | 43 | 3 | `20468e8964356ddd` |
| 222 | archipelag | 1899 | 3455 | 3901 | 3524 | 26 | 8 | 53 · 112 · 184 · 297 | 45 | 58 | 2 | 1 | 11 | 5 | `28df32070c9cfc86` |
| 223 | morze w środku | 3332 | 4778 | 4860 | 5541 | 42 | 10 | 52 · 96 · 165 · 265 | 37 | 56 | 6 | 4 | 12 | 3 | `02cd98c3269629e4` |
| 224 | góry | 3077 | 6821 | 6183 | 6766 | 56 | 12 | 50 · 101 · 151 · 210 | 97 | 165 | 12 | 4 | 40 | 2 | `b5250a850e83963b` |

## Czego serie nie mówią
- Liczą światy bez gracza. Jedna bomba atomowa potrafi zmienić historię całego kontynentu i tak ma być.
- Małe wyspy zostają małe: na archipelagu mieszka około połowy tego, co na kontynencie, i później dochodzi się tam do kolejnych
  epok.
