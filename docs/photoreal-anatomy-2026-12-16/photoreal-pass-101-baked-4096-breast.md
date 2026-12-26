# Pass 101 — BSNN 4096² baked maps (macro resolution follow-up)

Дата: 2026-12-20. Продолжение pass 100-baked-pbr-breast. Цель — проверить, что
4096²-карты снимают основное ограничение macro-кадра (5.94 px/mm на 2048²).
**Фотореализм не достигнут**; это улучшение существующего baked-материала.

## Что сделано

- Повторный bake BSNN тем же `bake_scan_chest_pbr.py` с `--res 4096`
  (154.25 с CPU, 6 карт). UV/манифест/все карты — в
  `assets/anatomy/we-are-beautiful/derived/hi4096/`:
  - `bsn_865997_albedo_4096.png` (5.9 МБ), `roughness` (4.0 МБ),
    `normal` (26 МБ), `ao` (4.7 МБ), `sss_mask` (155 КБ), `wet` (156 КБ),
    `bsn_865997_uv.npz`, `bsn_865997_manifest.json`.
  - verify: **124/124 PASS** (`--derived .../hi4096 --prefix bsn_865997`).
  - Дефолтный 2048²-набор остаётся в `derived/` без изменений.
- Рендер тем же `scan_chest_baked_scene.py --view macro --resx 1200 --resy 1500
  --samples 64`, `--maps-dir assets/anatomy/we-are-beautiful/derived/hi4096`,
  post как pass 99: [scan_breast_pass101_baked4096_macro.png](scan_breast_pass101_baked4096_macro.png).
  Время рендера 42.2 с CPU (короче, т.к. на машине не было другой нагрузки).
- A/B: [comparison_breast_pass101_baked4096.png](comparison_breast_pass101_baked4096.png).
- Метрики против pass 99 macro (тот же кадр/свет/post):
  | | 2048² (pass 100) | 4096² (pass 101) |
  |---|---|---|
  | MAE | 3.837 | **2.780** |
  | PSNR | 31.056 dB | **33.283 dB** |
  | SSIM(luma) | 0.88584 | **0.93923** |
  | luma corr | 0.96687 | **0.98093** |

## Честный итог

- 4096² заметно сокращает разрыв на macro: PSNR +2.23 dB, SSIM +0.053, MAE
  −1.06; зернистость нормали/тона в 100%-кропе уменьшается.
- Это всё ещё baked-эвристика (не измеренные PBR/SSS), не новый best-of и не
  фотореализм; 4096² стоит +87 МБ в репо (отдельный `hi4096/`); wide-кадр на
  4096² не переснимался; толщины/height-карт всё ещё нет; breast ornament
  остаётся рубец-геометрией.
- Следующий шаг: решить, оставлять ли 4096² как основной набор (или только
  normal 4096 + albedo/roughness 2048); thickness/height map; 4096² для VSNN;
  body-context.
