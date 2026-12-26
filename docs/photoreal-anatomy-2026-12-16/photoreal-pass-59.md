# Pass 59 — боковой вариант (side/window) переснят на актуальном скульпте/материале

Дата: 2026-12-16. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 59: боковой/оконный close-up (pass 34) пересобран из текущей сцены
(pass 57 material, pass 49 sculpt, pass 32 hair, pass 24 droplets) + боковой свет/грейд pass 19.

## Что сделано

- **Сцена:** `female_pelvis_side_scene.py` пересобран из текущего `female_pelvis_scene.py`
  (pass 57: mucosa micro-cobble; pass 49 mesh; волосы pass 32; 18 капель) + боковой свет
  pass 19: key (−0.160, −0.125, 0.115) 1.02×KEY_E, 0.09 м; fill (0.130, −0.160, 0.020) 0.085 W;
  env 0.095; exposure 0.42 (в pass 34 было 0.43); остальное — мягкий ключ/DOF f/8.
- **Камера:** eye (0.030, −0.1615, 0.0406), target (0, −0.0605, 0.030), lens 55, f/8 DOF;
  1200×1800, 192 spp.
- **Грейд:** exp 1.09, contrast 1.11, pivot 0.56, sat 1.05, warmth 0.013, bloom 0.08,
  vignette 0.25, grain 0.009, sharpen 0.45, CA 0.0010, distort −0.003, halation 0.07,
  clarity 0.12, edge_blur 6.0.
- **Цифры:** медиана **0.733 / 0.537 / 0.451**, насыщенность 0.376, яркость 0.584,
  p10/p90 0.367/0.772 (pass 34: 0.733/0.537/0.451, 0.376, 0.583, 0.369/0.773 — совпадает).

## Честный итог pass 59

**Лучше:** боковой вариант согласован с актуальным скульптом/материалом (мягкий капюшон,
нерегулярные minora, микрорельеф мукозы); боковой свет/тени/DOF сохранены. Pass 59 заменил
pass 34 в текущем сете. **Остаётся:** вульва — процедурный скульпт; капли — сферы; кожа без
измеренных PBR/SSS-карт. **Не фотореализм.**

## Файлы pass 59

- [`labia_photoreal_pass59_side_current.png`](labia_photoreal_pass59_side_current.png) — 1200×1800, 192 spp
- [`comparison_labia_photoreal_pass59.png`](comparison_labia_photoreal_pass59.png) — pass 34 → pass 59
- [`current-best-set_pass59.png`](current-best-set_pass59.png) — обновлённый сет
