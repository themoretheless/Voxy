# Pass 102 — VSNN baked 4096: финальный high-res close

Дата: 2026-12-20. Продолжение pass 101-baked-4096-vulva. **Фотореализм не
достигнут**; это финальный высокий рендер текущего baked-пути.

- `scan_pelvis_baked_scene.py --view close --resx 1600 --resy 2400 --samples 96
  --maps-dir assets/anatomy/we-are-beautiful/derived/hi4096`; 175.9 с CPU;
  post как pass 101 close.
- Результат: [scan_vulva_pass102_baked4096_close_1600.png](scan_vulva_pass102_baked4096_close_1600.png)
  (1600×2400, 96 spp; 4.8 МБ).
- Прирост к 1200×1800 не измерялся количественно; визуально микрорельеф и
  блики на 4096-картах держатся лучше на большом размере. Всё ещё baked-
  эвристика; без волос/капель/body-context и без фото-производных карт.
