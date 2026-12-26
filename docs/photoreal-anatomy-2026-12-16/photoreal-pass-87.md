# Pass 87 — тоньше и нерегулярнее свободный край малых губ

Дата: 2026-12-19. Генерация с нуля; фото из `nyash` — только референсы; фото-пикселей в
материалах нет. Pass 87: край малых губ выглядел «толстой трубкой» — сжал краевую полосу
к центру и добавил нерегулярную бахрому.

## Что изменено (`sculpt_vulva.py`, после pass 86)

- **Сжатие краевой полосы к середине:** маска вдоль края (1.55σ) × сжатие по X на 8.5% →
  край тоньше, менее «сосиска».
- **Нерегулярная бахрома/выемки:** по Z модуляция X ±0.13 мм (две синусоиды с warped-фазой)
  и Y −0.06 мм — край волнистый, нерегулярный.
- Пересняты soft (камера/грейд pass 58) и side/window (сцена/грейд pass 59); 1200×1800, 192 spp.
- **Цифры:** soft **0.773/0.584/0.506** (sat 0.335, luma 0.632, p10/p90 0.426/0.760);
  side **0.729/0.533/0.447** (0.377, 0.581, 0.368/0.769).
- Сравнения: [`comparison_labia_edge_pass87.jpg`](comparison_labia_edge_pass87.jpg) (100%-кроп
  края, pass 86 → 87), [`comparison_labia_photoreal_pass87.png`](comparison_labia_photoreal_pass87.png),
  [`comparison_labia_photoreal_pass87_side.png`](comparison_labia_photoreal_pass87_side.png).

## Честный итог pass 87

**Лучше:** край малых губ тоньше и волнистее, меньше «толстая трубка»; на 100%-кропе
разница с pass 86 видна (правая губа особенно). **Остаётся:** форма в целом всё ещё
процедурная; капли — сферы; PBR/SSS нет. **Фотореализм не достигнут.**

## Файлы pass 87

- [`labia_photoreal_pass87_soft.png`](labia_photoreal_pass87_soft.png), [`labia_photoreal_pass87_side.png`](labia_photoreal_pass87_side.png)
- [`comparison_labia_edge_pass87.jpg`](comparison_labia_edge_pass87.jpg), [`comparison_labia_photoreal_pass87.png`](comparison_labia_photoreal_pass87.png), [`comparison_labia_photoreal_pass87_side.png`](comparison_labia_photoreal_pass87_side.png), [`current-best-set_pass87.png`](current-best-set_pass87.png)
- Скрипт: `sculpt_vulva.py`
