# Pass 104 — фикс clamp у Subsurface Scale (baked vulva)

Дата: 2026-12-20. Найдено в pass 103 (thickness): в `scan_pelvis_baked_scene.py`
узел `Subsurface Scale = 0.85 + 0.45·sss_mask` был собран через `math(..., clamp=True)`,
поэтому фактически масштаб был зажат в **0.85..1.0**, а не 0.85..1.30, как
заявлено в докстринге/отчётах pass 100–101.

## Изменение

- В `scan_pelvis_baked_scene.py` снят `clamp=True` только с ADD-узла
  `Subsurface Scale` (SSS Weight остаётся clamp [0,1]).
- Дефолтный граф теперь соответствует документации: максимум 1.30 на
  sss_mask=1. Прошлые pass 100/101 отчёты/цифры — исторические (с зажатым
  scale); новый baseline — pass 104.

## Проверка

- Рендер: `scan_pelvis_baked_scene.py --view close --resx 1200 --resy 1800
  --samples 64 --maps-dir assets/anatomy/we-are-beautiful/derived/hi4096`
  71.1 с CPU, post как pass 101 close → [scan_vulva_pass104_sss_unclamped.png](scan_vulva_pass104_sss_unclamped.png).
- Метрики vs pass 99 close:
  | | pass 101 (clamped) | pass 104 (fixed) |
  |---|---|---|
  | MAE | 1.420 | **1.405** |
  | PSNR | 39.674 dB | **39.742 dB** |
  | SSIM(luma) | 0.9787 | 0.9787 |
  | luma corr | 0.99634 | 0.99636 |
- pass 104 vs pass 101: MAE 0.0789, PSNR **56.95 dB**, SSIM 0.9994, corr 1.0000 —
  разница маленькая и локализована на влажной mucosa (тонкий SSS-контур).
- Эффект: небольшой, но корректный; фотореализм не достигнут.
