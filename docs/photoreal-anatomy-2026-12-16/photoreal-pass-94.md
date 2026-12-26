# Pass 94 — гуще пушок и щетина (stubble 1400, vellus 1100) + best-of

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 94: наружная кожа выглядела слишком гладкой/безволосой — добавил
щетину и пушок.

## Что изменено (`female_pelvis_scene.py`; side-сцена пересобрана из неё)

- `stubble_count` 900→**1400** (+56%), `vellus_count` 850→**1100** (+29%), `pubic_count` 2400
  без изменений; те же маски/материалы волос (pass 32).
- Пересняты soft (камера/грейд pass 58) и side/window (сцена/грейд pass 59); 1200×1800, 192 spp.
- **Цифры:** soft **0.769/0.580/0.502** (sat 0.340, luma 0.628, p10/p90 0.424/0.757);
  side **0.725/0.529/0.443** (0.382, 0.577, 0.365/0.765).
- Сравнения: [`comparison_labia_hair_pass94.jpg`](comparison_labia_hair_pass94.jpg) (кроп
  наружной кожи, pass 93 → 94), [`comparison_labia_photoreal_pass94.png`](comparison_labia_photoreal_pass94.png),
  [`comparison_labia_photoreal_pass94_side.png`](comparison_labia_photoreal_pass94_side.png).
- **best-of_pass94.png**, BEST-OF.md → pass 94; текущий сет — `current-best-set_pass94.png`.

## Честный итог pass 94

**Лучше:** больше короткой щетины и пушка на наружных губах/коже — поверхность выглядит
естественнее, не «выбритой в ноль»; на кропе разница с pass 93 видна. **Остаётся:** волосы
всё ещё процедурные кривые; геометрия/кожа процедурные; PBR/SSS нет. **Фотореализм не достигнут.**

## Файлы pass 94

- [`labia_photoreal_pass94_soft.png`](labia_photoreal_pass94_soft.png), [`labia_photoreal_pass94_side.png`](labia_photoreal_pass94_side.png), [`best-of_pass94.png`](best-of_pass94.png), [`current-best-set_pass94.png`](current-best-set_pass94.png)
- [`comparison_labia_hair_pass94.jpg`](comparison_labia_hair_pass94.jpg), [`comparison_labia_photoreal_pass94.png`](comparison_labia_photoreal_pass94.png), [`comparison_labia_photoreal_pass94_side.png`](comparison_labia_photoreal_pass94_side.png)
- Скрипты: `female_pelvis_scene.py`, `female_pelvis_side_scene.py`
