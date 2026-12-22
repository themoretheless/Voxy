# Pass 79 — доводка переделанного соска: мягче ключ на grazing, меньше «клина», мягче блик

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 79: после pass 78 (реальная геометрия + пересчёт нормалей) убраны
жёсткий блик на скользящем макро и излишняя «клиновидность».

## Что изменено

- **Геометрия (`prepare_female.py`):** асимметричный выступ 0.34→**0.22 мм**; борозды между
  долями 0.80→**0.64 мм**; кольцевая борозда у основания 0.58→**0.48 мм**; сглаживание
  нормалей 0.58/0.42→**0.52/0.48** (мягче рёбра складок).
- **Материал (`female_chest_scene.py`):** roughness соска 0.375→**0.395**; `Specular IOR Level`
  0.38→**0.34**; добавка coat 0.036→**0.030**.
- **Новый свет для grazing (`female_chest_graze_scene.py`):** key (−0.55, 0.36, 0.64)
  **9.5 W / 0.62 м** (ниже и мягче), fill 0.85 W, bounce 0.42 W, rim 4.2 W, env 0.060,
  exposure **0.22**; камера grazing: eye (−0.160, 0.352, 0.255), target (−0.080, 0.358, 0.160),
  lens 70, f/8; пост exp 1.00, contrast 1.10, sat 0.94, vignette 0.23.
- **Пересняты:** 3/4 (pass 61 камера), grazing (новый свет), мягкий фронтальный (pass 69 камера,
  `female_chest_soft_scene.py` пересобран из pass 79 сцены); 1400×1750, 192 spp.
- **Цифры:** 3/4 — **0.733/0.584/0.518** (sat 0.284, luma 0.620, p10/p90 0.505/0.728);
  grazing — **0.725/0.569/0.502** (0.293, 0.606, 0.527/0.699); soft frontal —
  **0.780/0.600/0.522** (0.330, 0.645, 0.432/0.762). Сравнение: 146-px кропы
  [`comparison_nipple_pass79_146px.png`](comparison_nipple_pass79_146px.png): старый pass 61 →
  pass 78 3/4 → pass 79 3/4 → pass 79 grazing; [`comparison_breasts_photoreal_pass79.png`](comparison_breasts_photoreal_pass79.png).

## Честный итог pass 79

**Лучше:** на grazing-макро блик стал мягче/серее (меньше «белой корки»), «клин» смягчён,
форма читается как складчатый сосок с щелью; 3/4 и soft-фронтал согласованы. **Остаётся:**
сосок всё ещё процедурный; на grazing верхний край остаётся светлым (хотя уже не белым);
папулы/моттлинг шумноваты; основа — CC0-манекен; PBR/SSS-карт нет. **Фотореализм не достигнут.**

## Файлы pass 79

- [`breasts_photoreal_pass79_sculpt_34.png`](breasts_photoreal_pass79_sculpt_34.png) — 1400×1750
- [`breasts_photoreal_pass79_grazing_soft.png`](breasts_photoreal_pass79_grazing_soft.png) — 1400×1750
- [`breasts_photoreal_pass79_soft_frontal.png`](breasts_photoreal_pass79_soft_frontal.png) — 1400×1750
- [`comparison_nipple_pass79_146px.png`](comparison_nipple_pass79_146px.png), [`comparison_breasts_photoreal_pass79.png`](comparison_breasts_photoreal_pass79.png), [`current-best-set_pass79.png`](current-best-set_pass79.png)
- Скрипты: `prepare_female.py`, `female_chest_scene.py`, `female_chest_soft_scene.py`, `female_chest_graze_scene.py`
