# Pass 101 — VSNN 4096² baked maps (vulva close follow-up)

Дата: 2026-12-20. Продолжение pass 100-baked-pbr (VSNN) и 4096²-варианта для
груди. **Фотореализм не достигнут**; это улучшение baked-пути на 1200×1800 close.

## Что сделано

- Повторный bake VSNN тем же `bake_scan_pbr.py` с `--res 4096`
  (118.5 с CPU, 6 карт); UV npz (тот же UV, 260 островов) перезаписан.
  Файлы вместе с BSNN лежат в
  `assets/anatomy/we-are-beautiful/derived/hi4096/`:
  `vsn_865997_{albedo,roughness,normal,ao,sss_mask,wet}_4096.png`,
  `vsn_865997_uv.npz`, `vsn_865997_manifest.json`.
- Verify: **124/124 PASS** (`--derived .../hi4096 --prefix vsn_865997 --mesh
  /private/tmp/voxy-photoreal/mesh/scan_vulva_pass99.json`).
- Рендер тем же `scan_pelvis_baked_scene.py --view close --resx 1200 --resy
  1800 --samples 64 --maps-dir .../hi4096` (63.6 с CPU), post как pass 99 close:
  [scan_vulva_pass101_baked4096_close.png](scan_vulva_pass101_baked4096_close.png).
- A/B: [comparison_vulva_pass101_baked4096.png](comparison_vulva_pass101_baked4096.png).
- Метрики против pass 99 close (тот же кадр/свет/post):
  | | 2048² (pass 100) | 4096² (pass 101) |
  |---|---|---|
  | MAE | 1.971 | **1.420** |
  | PSNR | 37.49 dB | **39.674 dB** |
  | SSIM(luma) | 0.9584 | **0.9787** |
  | luma corr | 0.99381 | **0.99634** |

## Честный итог

- 4096² даёт +2.18 dB PSNR и +0.020 SSIM на close: baked-путь теперь почти
  неотличим от procedural pass 99 close в этом кадре.
- Это по-прежнему baked-эвристика, не измеренные PBR/SSS и не новый best-of;
  оба 4096-набора теперь лежат в `hi4096/` (VSNN+BSNN; ~154 МБ файлов по ls), UV-острова не менялись (260), thickness/
  height-карт нет, hair/droplets/body-context не добавлены.
- Следующий шаг: решить основной набор (hi4096 vs 2048), thickness/height,
  body-context и честный A/B против pass 94.
