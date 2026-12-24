# Wydajność

## Maszyna
KVM („QEMU Virtual CPU version 2.5+”), 4 vCPU ok. 3,9 GHz (SSE4.2, bez AVX, L2 4 MB na rdzeń, L3 16 MB), 7,8 GB RAM, bez karty graficznej (llvmpipe, Mesa 25.0.7), Debian 13. Cztery vCPU dają łącznie moc około dwóch rdzeni.

## Renderer CPU, 1920×1080, 4 wątki
Świat: seed 1, mapa 384, rok 90. 200 klatek z sunącą kamerą i bez innego obciążenia, profil `fast`. Mediana / 95. centyl w ms.

| Krok | cały świat | miasto 250 | 120 | 60 | 26 | 12 |
|---|---|---|---|---|---|---|
| pierwsza wersja | 19,6 / 26,8 | 37,3 / 52,1 | 41,1 / 56,5 | 40,1 / 56,7 | 36,7 / 53,8 | 27,7 / 36,0 |
| ziemia w blokach SIMD, wygładzanie tylko na rzeczach | 12,8 | 26,4 | 33,7 | 30,7 | 30,5 | 23,6 |
| ziemia rysowana całymi czworokątami | 11,6 | 19,4 | 25,7 | 26,1 | 28,0 | 22,0 |
| wykrywanie krawędzi w SIMD | 10,4 | 18,7 | 23,4 | 22,8 | 23,5 | 18,0 |
| trójkąty w SIMD, światło tylko dla widocznych rogów | 9,3 | 17,2 | 22,4 | 22,2 | 22,1 | 15,9 |
| siatki per kawałek, praca w tle w puli rysowania | 8,4 | 14,4 | 15,9 | 17,1 | 15,2 | 12,4 |
| winieta w świetle, odrzucanie tylnych ścian | **8,3 / 12,3** | **12,9 / 16,9** | **14,9 / 21,2** | **16,4 / 23,2** | **14,3 / 19,5** | **12,5 / 17,1** |

Dla porównania ta sama scena przez llvmpipe: 204 ms.

Zmierzone osobno: ziemia 2,9–5,5 ns na piksel zależnie od wielkości czworokąta, woda 6,6–9,0 ns. Wielkość kafla (od 128×120 do 384×120) nie ma znaczenia.

## Symulacja: szukanie drogi
Seed 21, mapa 384, profil `release`, obok działała seria innych światów. Podział czasu mierzy cecha `laps` (wynik symulacji jest z nią identyczny: ten sam skrót `54e33107c82a7d50`).

| | ludzi | ms na krok | w tym szukanie drogi |
|---|---|---|---|
| przed | 1829 | 2,91 | 2,46 |
| po | 2404 | 1,25 | 0,75 |

Przed zmianą nieudane wyszukiwania odwiedzały średnio 2246 pól, udane 92, więc ponad połowa pracy szła na drogi, których nie ma.
