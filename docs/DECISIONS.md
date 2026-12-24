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
