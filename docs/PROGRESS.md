# Postęp

## Teraz
Etap 5, runda krytyki 1 z co najmniej 5: poprawki po niej są prawie skończone.

Zostało z rundy 1: grzbiet zasłaniający temat ujęcia, ciemne bitwy nocą, schodkowe brzegi lodu z daleka, woda przy urwiskach i w
kraterach, drobne uwagi. Potem uzupełnić kolumnę „Co zrobiłem” w `CRITIQUE.md` i zlecić rundę 2.

Balans 24 światów po 400 lat, commit 80f8740 ([zadanie](https://github.com/mtgmz14/mundarium/actions/runs/51597298915)): żaden nie
wymarł, na końcu 3229–6623 mieszkańców i 7–15 państw, 12–106 wojen, 1–12 upadków, najdłuższa cisza w kronice 3–16 lat. Udziały
ludów jeszcze nieocenione; w jednym świecie Yrven mieli 68 % mieszkańców w roku 250.

## Zrobione
- Etap 1: rozpoznanie maszyny, prototypy obu dróg rysowania, wybór stacku, nazwa.
- Etap 2 i 3: generator świata, natura z ekosystemem, cztery ludy, osady, państwa, wojny, pięć epok, 32 moce i ich
  wzajemne oddziaływania. Determinizm, zapis z wersją i sumą kontrolną, testy.
- Etap 4: dwa sposoby rysowania (karta i sam procesor) z tym samym obrazem, ekran tytułowy, nowy świat z podglądem, zapisy z
  miniaturami, ustawienia, kronika, karty, wykresy, nakładki, obserwator, tryby okna na dwóch monitorach, tryb oszczędny,
  dźwięk i muzyka.
- Wydajność: 57–60 klatek na sekundę w 1080p przy 5,5 tys. mieszkańców na maszynie bez karty graficznej, w pełnej ostrości
  dzięki tkaniu; w tle zużycie procesora spada o 64 %.
- Beta 1 na prawdziwych systemach: instalator i wersja przenośna na Windows 2022 i 2025, Linux i macOS. Wykryła awarię przy
  przejściu do mniejszego świata (naprawiona, z testem) i błędne modele na wirtualnych Macach (naprawione w becie 2).
- Pierwsza seria 24 światów po 400 lat: żaden nie wymarł i żaden nie zastygł, za słabi byli tylko Skarnowie.

## Do zrobienia
- Końcowa seria światów po zamrożeniu symulacji i raport z balansu.
- Godzinny test wersji końcowej (`tools/soak.py`), tutaj i na Windowsie (zadanie `endurance`); beta 2 przeszła go na Windowsie.
- Co najmniej pięć rund krytyki przez osobnego subagenta.
- Świeże zrzuty do README, budowanie z czystego klona, wydanie 1.0.0 i sprawdzenie jego instalatora.

## Znane problemy
- Bez karty graficznej w oknie 4K jest 34–48 kl./s, w 1080p około 58–60.
- Dwie równoległe drogi przez rzekę dają dwa mosty obok siebie.

## Lokalne środowisko (nie trafia do repo)
- `.tools/xvfb.sh :91 1920x1080` uruchamia wirtualny ekran do testów okna, `.tools/xorg.sh :92` i `two.sh` dwa monitory z
  menedżerem okien.
- `. .tools/env.sh` ustawia budowanie z biblioteką ALSA rozpakowaną bez uprawnień administratora.
- `ALSA_CONFIG_PATH=.tools/asound-null.conf` udaje kartę dźwiękową.
