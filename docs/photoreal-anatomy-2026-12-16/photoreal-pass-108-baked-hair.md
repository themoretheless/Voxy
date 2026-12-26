# Pass 108 — baked 4096 + clumped hair (кандидат scan-пути)

Дата: 2026-12-21. Комбинация лучших элементов: hi4096 baked-материал
(pass 104, SSS clamp fix) + clumped curly pubic hair (pass 107), добавленный
опцией `--clumped-hair` в `scan_pelvis_baked_scene.py`.

- Механика: `scan_clumped_hair.add_clumped_hair` после baked-материала;
  маска mucosa считается из scan-геометрии (`sp.scan_masks`); 2400/900/850
  strands, `dx=0.007`, те же clumps/curl.
- Рендер: `scan_pelvis_baked_scene.py --view close --resx 1200 --resy 1800
  --samples 64 --maps-dir assets/anatomy/we-are-beautiful/derived/hi4096
  --clumped-hair`; 108.2 с CPU; post pass 99 close.
- Результат: [scan_vulva_pass108_baked4096_clumped.png](scan_vulva_pass108_baked4096_clumped.png);
  A/B с pass 104 (без волос): [comparison_vulva_pass108_hair.png](comparison_vulva_pass108_hair.png).
- **Оценка:** лучший комбинированный scan-кандидат с волосами; всё ещё не
  new best-of (старый процедурный pass94/98 богаче по анатомии/свету), и не
  фотореализм: волосы пятнами, baked-карты эвристические. `--clumped-hair`
  default off — поведение pass 100/101/104 не изменено.
