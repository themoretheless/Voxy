# Pass 91 — капли влаги стали плоскими «сидячими» (вместо бусин-сфер)

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 91: после pass 87/89 оставался заметный «битый» элемент — капли
выглядели как бусины-сферы. Сделал их плоскими каплями с контактным углом.

## Что изменено (`female_pelvis_scene.py`, `add_droplets`; side-сцена пересобрана из неё)

- радиус: 0.00022…0.00100 → **0.00024…0.00106**;
- нормальная ось: r·0.62 → **r·(0.40–0.50)** (плоская линза);
- центр: root + 0.20r·n → **root + 0.09r·n** (выше смачивание, меньше «шарик»);
- тангенциальный масштаб: **r·(0.90–1.10)**; случайный наклон ±0.16 рад;
- число капель 18 (как было), материал воды без изменений.
- Пересняты soft (камера/грейд pass 58) и side/window (сцена/грейд pass 59); 1200×1800, 192 spp.
- **Цифры:** soft **0.773/0.584/0.506** (sat 0.335, luma 0.632, p10/p90 0.426/0.760);
  side **0.729/0.537/0.447** (0.377, 0.582, 0.368/0.769).
- Сравнения: [`comparison_labia_droplets_pass91.jpg`](comparison_labia_droplets_pass91.jpg)
  (100%-кроп капель), [`comparison_labia_photoreal_pass91.png`](comparison_labia_photoreal_pass91.png),
  [`comparison_labia_photoreal_pass91_side.png`](comparison_labia_photoreal_pass91_side.png).

## Честный итог pass 91

**Лучше:** капли читаются как плоские влажные капли/мазки, а не как стеклянные бусины;
меньше ярких круглых бликов; на 100%-кропе разница с pass 87 видна. **Остаётся:** капли
по-прежнему UV-сферы (деформированные), без настоящей жидкости/поверхностного натяжения;
волосы процедурные; геометрия/кожа процедурные. **Фотореализм не достигнут.**

## Файлы pass 91

- [`labia_photoreal_pass91_soft.png`](labia_photoreal_pass91_soft.png), [`labia_photoreal_pass91_side.png`](labia_photoreal_pass91_side.png)
- [`comparison_labia_droplets_pass91.jpg`](comparison_labia_droplets_pass91.jpg), [`comparison_labia_photoreal_pass91.png`](comparison_labia_photoreal_pass91.png), [`comparison_labia_photoreal_pass91_side.png`](comparison_labia_photoreal_pass91_side.png), [`current-best-set_pass91.png`](current-best-set_pass91.png)
- Скрипты: `female_pelvis_scene.py`, `female_pelvis_side_scene.py`
