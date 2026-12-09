# Baseline critique (main at 9297080, native Qt 6.11.2, Metal, 1920x1080)

Captures: `captures/base-{light,dark}/x-<pos>-t{1,3}.png` (gitignored), nine
chase positions (the approved moment and 0–875 m of the second lap), Medium
and Ultra. Numbers are pixel statistics from the PNGs (8-bit sRGB, alpha 255
everywhere); judgements are mine and say so.

## Distance bands (camera at r ≈ 32.6 m)

| Band | What is there | Measured | Judgement |
| --- | --- | --- | --- |
| Near, < 15 m | water, buoys, hero | water fills ~45 % of the frame | Matte grey-blue. The tiled normal map shows as large bright sheen patches (lap500, lap625) and nothing but the probe is reflected: no bank, tower or tree ever appears in the water. |
| Mid, 15–60 m | outer bank (r ≥ 35), pontoons, tower, bridge, boards, island | — | Uniform saturated lawn; the shoreline is a hard, even line with no wet band, foam or stones. Structures are plain white with flat shading and, at Low/Medium (no shadows), no contact darkening: pontoons and the tower float. Reeds are sparse sticks. |
| Far, 60–200 m | campus (r 57–74), woodland (r 118–181), parkland trees | — | Trees are lumpy single-tone blobs of three or four silhouettes; the woodland belt does not separate from the trees in front of it. Campus buildings read as white boxes. |
| Horizon, > 200 m | far bank (r 236–680), sky | sky top 12 %: luminance 211–214 (light), spread 0.8 where nothing intrudes (lap750) | The far bank is two-tone smooth hills with no treeline. The fog colour (#c7cdd1) is darker than the sky's horizon (#d8dddc is the probe's horizon radiance in sRGB) and saturates at 0.35 beyond 180 m, so hills turn grey-green instead of dissolving into the sky. The sky is a structureless gradient. |

## Zones

- Campus, launch and finish (8–56°): the busiest views (tower, office,
  boathouse). Best composition; suffers most from the flat white materials and
  missing contact shadows.
- Woodland banks (56–300°, bridge 148°, boards 142°/232°, coaching pontoon
  264°): long stretches of empty lawn between the shore and the tree line;
  the most repetitive band of the lap.
- Wetland (300–358°, 750 board 322°): the boardwalk and reeds are the only
  near-bank detail; reeds read as sticks.

## Blue hour

- The sky is pale and bright: top-of-frame luminance 197–200 of 255 (light:
  211–214). It reads as daylight with a blue filter, not dusk.
- The lawn goes near-black while the sky stays bright; no warm light anywhere
  (windows unlit, no lamps), no afterglow toward the key light.

## Frame time (GPU, Metal timestamps, 1080p, Apple M5)

Light: Low ≈ 3.6, Medium ≈ 3.3–3.8, High ≈ 5.5–6.1, Ultra ≈ 5.2–6.0 ms median.
Dark: Medium 4.0–4.65, Ultra 5.6–6.0 ms. Every tier is far under 8.33 ms
(120 Hz). Run-to-run variance is about ±15 % (clock scaling), so experiments
are compared inside one run with interleaved windows.
