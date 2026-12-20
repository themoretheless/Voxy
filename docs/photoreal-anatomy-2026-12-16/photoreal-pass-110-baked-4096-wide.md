# Pass 110 — BSNN 4096² wide (добивка 4096-набора)

Дата: 2026-12-21. В pass 101 на 4096² снимался только macro; теперь снят wide
на том же hi4096-наборе, те же камера/свет/post pass 100 wide.

- Рендер: `scan_chest_baked_scene.py --view wide --resx 1200 --resy 1500
  --samples 64 --maps-dir assets/anatomy/we-are-beautiful/derived/hi4096` —
  55.9 с CPU.
- [scan_breast_pass101_baked4096_wide.png](scan_breast_pass101_baked4096_wide.png);
  сравнение: [comparison_breast_pass101_baked4096_wide.png](comparison_breast_pass101_baked4096_wide.png)
  (pass99 procedural | pass100 baked 2048 | pass101 baked 4096).
- Метрики к pass99 wide:
  | | 2048 (pass 100) | 4096 (pass 101) |
  |---|---|---|
  | MAE | 1.364 | **0.983** |
  | PSNR | 38.971 dB | **41.614 dB** |
  | SSIM(luma) | 0.9644 | **0.9820** |
  | luma corr | 0.9991 | **0.9995** |
- Вывод: 4096 улучшает и wide (+2.64 dB, +0.018 SSIM), не только macro.
  Это baked-эвристика; не фотореализм и не new best-of.
